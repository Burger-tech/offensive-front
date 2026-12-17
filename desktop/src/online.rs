//! Native PeerJS-compatible signaling. Gameplay stays on ordered DTLS/SCTP channels;
//! the signaling service only carries SDP and ICE. No listening TCP port for online rooms.
use super::{io, mpsc, Client, Host, Wire, N};
use futures_util::{SinkExt, StreamExt};
use rand::Rng;
use serde_json::{json, Value};
use std::{
    collections::HashMap,
    sync::{
        atomic::{AtomicBool, AtomicI32, Ordering::Relaxed},
        Arc,
    },
    time::Duration,
};
use tokio::{
    sync::{mpsc as queue, oneshot},
    time::{interval, timeout, Instant},
};
use tokio_tungstenite::{connect_async, tungstenite::Message};
use webrtc::{
    api::APIBuilder,
    data_channel::RTCDataChannel,
    ice_transport::ice_server::RTCIceServer,
    peer_connection::{
        configuration::RTCConfiguration, peer_connection_state::RTCPeerConnectionState as State,
        RTCPeerConnection,
    },
};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;
const CHUNK: usize = 16384;
const WAIT: Duration = Duration::from_secs(30);

pub(super) struct Session {
    pub(super) incoming: mpsc::Receiver<Wire>,
    status: Arc<AtomicI32>,
    // Dropping the last handle cancels the room and its dedicated runtime.
    _stop: oneshot::Sender<()>,
}
struct Pipe {
    incoming: mpsc::SyncSender<Vec<u8>>,
    outgoing: queue::Receiver<Vec<u8>>,
}
fn pair() -> (Wire, Pipe) {
    let (tx, outgoing) = queue::channel(16);
    let (incoming, rx) = mpsc::sync_channel(32);
    (
        Wire {
            tx,
            rx,
            control: None,
            _online: None,
        },
        Pipe { incoming, outgoing },
    )
}
impl Session {
    fn start(code: String, guest: Option<Pipe>) -> io::Result<Self> {
        let (tx, incoming) = mpsc::sync_channel(N);
        let (stop, cancel) = oneshot::channel();
        let status = Arc::new(AtomicI32::new(0));
        let ready = status.clone();
        std::thread::Builder::new().name("crossplay".into()).spawn(move||{
            if let Ok(rt)=tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build(){
                rt.block_on(async {tokio::select!{
                    _=cancel=>{},
                    result=signal(code,guest,tx,&ready)=>if let Err(e)=result{eprintln!("Room connection ended: {e}")}
                }});
            }
            ready.store(-1,Relaxed);
        })?;
        Ok(Self {
            incoming,
            status,
            _stop: stop,
        })
    }
}
impl Host {
    pub fn online() -> io::Result<Self> {
        let address = rand::thread_rng()
            .gen_range(100_000_000_000u64..1_000_000_000_000)
            .to_string();
        Self::reopen(address)
    }
    pub fn reopen(address: String) -> io::Result<Self> {
        Ok(Self {
            online: Some(Session::start(address.clone(), None)?),
            address,
            ..Self::default()
        })
    }
    pub fn status(&self) -> i32 {
        self.online.as_ref().map_or(2, |s| s.status.load(Relaxed))
    }
}
impl Client {
    pub fn join_room(code: &str) -> io::Result<Self> {
        if code.len() != 12 || code.starts_with('0') || !code.bytes().all(|c| c.is_ascii_digit()) {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        let (mut wire, pipe) = pair();
        wire._online = Some(Session::start(code.into(), Some(pipe))?);
        Self::identify(wire, super::token(code.into()))
    }
}

// Match rooms.js: one big-endian size message followed by bounded binary chunks.
#[derive(Default)]
struct Decoder {
    size: usize,
    bytes: Vec<u8>,
}
impl Decoder {
    fn push(&mut self, chunk: &[u8], limit: usize) -> Result<Option<Vec<u8>>> {
        if self.size == 0 {
            let n = u32::from_be_bytes(chunk.try_into()?) as usize;
            if n == 0 || n > limit {
                return Err("invalid packet size".into());
            }
            self.size = n;
        } else {
            if chunk.len() != (self.size - self.bytes.len()).min(CHUNK) {
                return Err("incorrect chunk size".into());
            }
            self.bytes.extend_from_slice(chunk);
            if self.bytes.len() == self.size {
                self.size = 0;
                return Ok(Some(std::mem::take(&mut self.bytes)));
            }
        }
        Ok(None)
    }
}
fn attach(
    dc: Arc<RTCDataChannel>,
    mut pipe: Pipe,
    ended: Arc<AtomicBool>,
    host: Option<(Wire, mpsc::SyncSender<Wire>)>,
) {
    let limit = if host.is_some() { 4096 } else { 16_000_000 };
    let (done, mut closed) = queue::channel::<()>(1);
    let mut decoder = Decoder::default();
    let bad = done.clone();
    dc.on_message(Box::new(move |msg| {
        match decoder.push(&msg.data, limit) {
            Ok(Some(packet)) => {
                if pipe.incoming.try_send(packet).is_err() {
                    let _ = bad.try_send(());
                }
            }
            Err(_) => {
                let _ = bad.try_send(());
            }
            Ok(None) => {}
        }
        Box::pin(async {})
    }));
    dc.on_close(Box::new(move || {
        ended.store(true, Relaxed);
        let _ = done.try_send(());
        Box::pin(async {})
    }));
    let (open, opened) = oneshot::channel();
    dc.on_open(Box::new(move || {
        Box::pin(async move {
            let _ = open.send(());
        })
    }));
    tokio::spawn(async move {
        if !matches!(timeout(WAIT, opened).await, Ok(Ok(()))) {
            let _ = dc.close().await;
            return;
        }
        if let Some((wire, accept)) = host {
            if accept.try_send(wire).is_err() {
                let _ = dc.close().await;
                return;
            }
        }
        'send: loop {
            let packet = tokio::select! {_=closed.recv()=>break,p=pipe.outgoing.recv()=>match p{Some(p)=>p,None=>break}};
            if dc.buffered_amount().await > 16_000_000 || packet.len() > 16_000_000 {
                break;
            }
            if dc
                .send(&(packet.len() as u32).to_be_bytes().to_vec().into())
                .await
                .is_err()
            {
                break;
            }
            for part in packet.chunks(CHUNK) {
                if dc.send(&part.to_vec().into()).await.is_err() {
                    break 'send;
                }
            }
        }
        let _ = dc.close().await;
    });
}
struct Link {
    ended: Arc<AtomicBool>,
    pc: Arc<RTCPeerConnection>,
    started: Instant,
}
async fn negotiate(
    dst: &str,
    id: &str,
    offer: Option<&Value>,
    guest: Option<Pipe>,
    accept: mpsc::SyncSender<Wire>,
    out: queue::Sender<Value>,
) -> Result<Link> {
    let config = RTCConfiguration {
        ice_servers: vec![RTCIceServer {
            urls: vec!["stun:stun.l.google.com:19302".into()],
            ..Default::default()
        }],
        ..Default::default()
    };
    let pc = Arc::new(
        APIBuilder::new()
            .build()
            .new_peer_connection(config)
            .await?,
    );
    let mut payload = json!({"type":"data","connectionId":id});
    let (remote, connection, tx) = (dst.to_string(), id.to_string(), out.clone());
    pc.on_ice_candidate(Box::new(move|candidate|{
        if let Some(mut c)=candidate.and_then(|c|c.to_json().ok()){
            c.sdp_mid=None;
            let _=tx.try_send(json!({"type":"CANDIDATE","dst":remote,"payload":{"candidate":c,"type":"data","connectionId":connection}}));
        }
        Box::pin(async {})
    }));
    let ended = Arc::new(AtomicBool::new(false));
    let (kind, sdp) = if let Some(pipe) = guest {
        let dc = pc.create_data_channel(id, None).await?;
        attach(dc, pipe, ended.clone(), None);
        payload["label"] = json!(id);
        payload["serialization"] = json!("raw");
        payload["reliable"] = json!(true);
        ("OFFER", pc.create_offer(None).await?)
    } else {
        let mut seat = Some(accept);
        let ended = ended.clone();
        pc.on_data_channel(Box::new(move |dc| {
            if let Some(accept) = seat.take().filter(|_| dc.ordered()) {
                let (wire, pipe) = pair();
                attach(dc, pipe, ended.clone(), Some((wire, accept)));
            }
            Box::pin(async {})
        }));
        pc.set_remote_description(serde_json::from_value(offer.ok_or("missing SDP")?.clone())?)
            .await?;
        ("ANSWER", pc.create_answer(None).await?)
    };
    payload["sdp"] = serde_json::to_value(&sdp)?;
    out.try_send(json!({"type":kind,"dst":dst,"payload":payload}))?;
    pc.set_local_description(sdp).await?;
    Ok(Link {
        pc,
        ended,
        started: Instant::now(),
    })
}
async fn signal(
    code: String,
    mut guest: Option<Pipe>,
    accept: mpsc::SyncSender<Wire>,
    status: &AtomicI32,
) -> Result<()> {
    let host = guest.is_none();
    let target = format!("front-3d-v1-{code}");
    let name = if host {
        target.clone()
    } else {
        format!("guest-{:032x}", rand::random::<u128>())
    };
    let url = format!(
        "wss://0.peerjs.com/peerjs?key=peerjs&id={name}&token={:032x}&version=1.5.5",
        rand::random::<u128>()
    );
    let (mut ws, _) = timeout(WAIT, connect_async(url)).await??;
    let (out, mut outgoing) = queue::channel::<Value>(256);
    let mut links: HashMap<(String, String), Link> = HashMap::new();
    let mut beat = interval(Duration::from_secs(5));
    let start = Instant::now();
    loop {
        let input = tokio::select! {
            Some(msg) = outgoing.recv() => {
                ws.send(Message::Text(msg.to_string().into())).await?;
                continue;
            },
            _ = beat.tick() => None,
            input = ws.next() => match input {
                Some(Ok(Message::Text(text))) => Some(text),
                Some(Ok(Message::Close(_))) | None => return Ok(()),
                Some(Err(e)) => return Err(e.into()),
                _ => continue,
            }
        };
        let Some(text) = input else {
            if status.load(Relaxed) == 0 && start.elapsed() > WAIT {
                return Err("room unavailable".into());
            }
            let mut expired = vec![];
            for (key, l) in &links {
                let state = l.pc.connection_state();
                if l.ended.load(Relaxed)
                    || matches!(state, State::Failed | State::Closed)
                    || (state != State::Connected && l.started.elapsed() > WAIT)
                {
                    expired.push(key.clone());
                }
            }
            for key in expired {
                if let Some(l) = links.remove(&key) {
                    let _ = l.pc.close().await;
                }
                if !host {
                    return Ok(());
                }
            }
            ws.send(Message::Text(r#"{"type":"HEARTBEAT"}"#.into()))
                .await?;
            continue;
        };
        let msg: Value = serde_json::from_str(&text)?;
        let kind = msg["type"].as_str().unwrap_or("");
        if kind == "OPEN" {
            status.store(1, Relaxed);
            if let Some(pipe) = guest.take() {
                let id = format!("dc_{:016x}", rand::random::<u64>());
                let link =
                    negotiate(&target, &id, None, Some(pipe), accept.clone(), out.clone()).await?;
                links.insert((target.clone(), id), link);
            }
            continue;
        }
        if matches!(kind, "ID-TAKEN" | "ERROR" | "INVALID-KEY") || (!host && kind == "EXPIRE") {
            return Err("signaling rejected room".into());
        }
        let p = &msg["payload"];
        let (Some(src), Some(id)) = (msg["src"].as_str(), p["connectionId"].as_str()) else {
            continue;
        };
        if !host && src != target {
            continue;
        }
        let key = (src.to_owned(), id.to_owned());
        if host
            && kind == "OFFER"
            && p["type"] == "data"
            && p["serialization"] == "raw"
            && p["reliable"] == true
            && links.len() < N - 1
            && !links.contains_key(&key)
        {
            if let Ok(link) =
                negotiate(src, id, Some(&p["sdp"]), None, accept.clone(), out.clone()).await
            {
                links.insert(key, link);
            }
        } else if let Some(link) = links.get(&key) {
            if kind == "ANSWER" && !host {
                link.pc
                    .set_remote_description(serde_json::from_value(p["sdp"].clone())?)
                    .await?;
            }
            if kind == "CANDIDATE" {
                if let Ok(c) = serde_json::from_value(p["candidate"].clone()) {
                    let _ = link.pc.add_ice_candidate(c).await;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn framed_data_obeys_direction_and_packet_boundaries() {
        let mut d = Decoder::default();
        for n in [0u32, 4097, 16_000_001] {
            assert!(d.push(&n.to_be_bytes(), 4096).is_err());
        }
        let size = (CHUNK + 3) as u32;
        assert!(d.push(&size.to_be_bytes(), 16_000_000).unwrap().is_none());
        assert!(d.push(&[5; CHUNK], 16_000_000).unwrap().is_none());
        assert!(d.push(&[0; 4], 16_000_000).is_err());
        let data = d.push(&[1, 2, 3], 16_000_000).unwrap().unwrap();
        assert_eq!(&data[CHUNK..], &[1, 2, 3]);
        assert!(d.push(&[0, 0, 0, 1], 4096).unwrap().is_none());
        assert_eq!(d.push(&[42], 4096).unwrap(), Some(vec![42]));
    }
}

// The desktop host owns the simulation. A guest only sends orders for its assigned seat.
use crate::{game::*, trade::Exchange};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use std::{io, sync::mpsc};
#[cfg(not(target_arch = "wasm32"))]
use std::{
    io::{Read, Write},
    net::{Shutdown, SocketAddr, TcpListener, TcpStream, UdpSocket},
    sync::mpsc::Receiver,
    thread,
    time::Duration,
};
pub const PORT: u16 = 5175;
// A separate greeting prevents a pre-map client from parsing a delta against
// the baked board. Keep PeerJS discovery compatible so we can explain failure.
const HELLO: &[u8] =
    br#"{"protocol":2,"ifUnsupported":"Version mismatch. Update both games and rejoin."}"#;
pub const MISMATCH: &str = "Version mismatch. Update both games and rejoin.";
const INVALID: &str = "Invalid campaign data from host";

#[derive(Serialize, Deserialize)]
pub struct OrderMsg(pub String, pub usize, pub usize);
#[derive(Deserialize)]
pub struct State {
    pub replay: Option<crate::replay::Replay>,
    pub map: MapChoice,
    pub market: Exchange,
    pub difficulty: usize,
    pub eras: bool,
    pub seat: usize,
    pub realms: Vec<Realm>,
    pub steps: u64,
    pub speed: usize,
    pub paused: bool,
    pub winner: usize,
    pub humans: Vec<bool>,
    pub tiles: Vec<usize>,
    pub runs: Option<Vec<(usize, usize)>>,
    pub fresh: bool,
    pub rejected: bool,
    // Only the designated successor receives these one-way seat verifiers.
    pub recovery: Option<Recovery>,
}
// LAN and WebRTC (including wasm) share this snapshot decoder.
fn valid_diplomacy(realms: &[Realm], now: u64) -> bool {
    realms.iter().enumerate().all(|(i, r)| {
        r.allies.count_ones() <= 2
            && r.allies >> (N + 1) == 0
            && r.relations.iter().enumerate().all(|(j, m)| {
                let reverse = &realms[j];
                let pair = i != 0 && j != 0 && i != j;
                (-100..=100).contains(&m.goodwill)
                    && (pair
                        || (m.goodwill == 0
                            && m.nap_until == 0
                            && m.grace_until == 0
                            && m.betrayed_until == 0
                            && m.demand_after == 0
                            && !r.allied(j)))
                    && r.allied(j) == reverse.allied(i)
                    && m.nap_until == reverse.relations[i].nap_until
                    && m.grace_until == reverse.relations[i].grace_until
                    && (m.nap_until == 0
                        || (!r.allied(j)
                            && m.grace_until == 0
                            && m.nap_until > now
                            && m.nap_until - now <= NAP))
                    && m.grace_until <= now.saturating_add(crate::game::GRACE)
                    && m.betrayed_until <= now.saturating_add(DISTRUST)
                    && m.demand_after <= now.saturating_add(NAP)
            })
    })
}
#[cfg(not(target_arch = "wasm32"))]
struct Wire {
    tx: tokio::sync::mpsc::Sender<Vec<u8>>,
    rx: Receiver<Vec<u8>>,
    control: Option<TcpStream>,
    _online: Option<online::Session>,
}
#[cfg(not(target_arch = "wasm32"))]
impl Drop for Wire {
    fn drop(&mut self) {
        if let Some(socket) = &self.control {
            let _ = socket.shutdown(Shutdown::Both);
        }
    }
}
#[cfg(not(target_arch = "wasm32"))]
impl Wire {
    fn open(socket: TcpStream, max: usize) -> io::Result<Self> {
        // Winsock inherits the listener's nonblocking mode on accept.
        // The reader and writer threads use blocking read_exact/write_all.
        socket.set_nonblocking(false)?;
        socket.set_nodelay(true)?;
        socket.set_write_timeout(Some(Duration::from_secs(4)))?;
        socket.set_read_timeout(Some(Duration::from_secs(15)))?;
        let mut input = socket.try_clone()?;
        let mut output = socket.try_clone()?;
        let (incoming, rx) = mpsc::sync_channel(64);
        let (tx, mut outgoing) = tokio::sync::mpsc::channel::<Vec<u8>>(64);
        thread::spawn(move || {
            let mut length = [0; 4];
            while input.read_exact(&mut length).is_ok() {
                let n = u32::from_be_bytes(length) as usize;
                if n > max {
                    break;
                }
                let mut data = vec![0; n];
                if input.read_exact(&mut data).is_err() || incoming.send(data).is_err() {
                    break;
                }
            }
        });
        thread::spawn(move || {
            while let Some(data) = outgoing.blocking_recv() {
                if output
                    .write_all(&(data.len() as u32).to_be_bytes())
                    .and_then(|_| output.write_all(&data))
                    .is_err()
                {
                    break;
                }
            }
        });
        Ok(Self {
            tx,
            rx,
            control: Some(socket),
            _online: None,
        })
    }
}
#[cfg(not(target_arch = "wasm32"))]
impl Wire {
    fn receive(&self) -> Result<Vec<u8>, mpsc::TryRecvError> {
        if self.tx.is_closed() {
            return Err(mpsc::TryRecvError::Disconnected);
        }
        self.rx.try_recv()
    }
    fn send(&self, data: Vec<u8>) -> bool {
        self.tx.try_send(data).is_ok()
    }
}
#[cfg(target_arch = "wasm32")]
#[path = "rtc.rs"]
mod rtc;
#[cfg(target_arch = "wasm32")]
use rtc::Wire;
#[cfg(not(target_arch = "wasm32"))]
#[path = "online.rs"]
mod online;
const GRACE: f64 = 30.;
type Token = [u8; 16];
type Verifier = [u8; 32];
#[derive(Serialize, Deserialize, Clone, Default)]
pub struct Recovery([Option<(Verifier, f64)>; N + 1]);

#[cfg(not(target_arch = "wasm32"))]
fn now() -> f64 {
    static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    START
        .get_or_init(std::time::Instant::now)
        .elapsed()
        .as_secs_f64()
}
#[cfg(target_arch = "wasm32")]
fn now() -> f64 {
    rtc::now()
}

#[cfg(not(target_arch = "wasm32"))]
fn token(address: String) -> Token {
    // App resets on leave; keep identities for this process, scoped to each host.
    static TOKENS: std::sync::OnceLock<std::sync::Mutex<std::collections::HashMap<String, Token>>> =
        std::sync::OnceLock::new();
    *TOKENS
        .get_or_init(Default::default)
        .lock()
        .unwrap()
        .entry(address)
        .or_insert_with(rand::random)
}

struct Guest {
    sent_replay: bool,
    verifier: Option<Verifier>,
    wire: Wire,
    fresh: bool,
    rejected: bool,
}
#[derive(Default)]
pub struct Host {
    #[cfg(not(target_arch = "wasm32"))]
    listener: Option<TcpListener>,
    #[cfg(not(target_arch = "wasm32"))]
    online: Option<online::Session>,
    guests: [Option<Guest>; N + 1],
    pending: Vec<(Wire, f64, Option<Verifier>)>,
    holds: [Option<(Verifier, f64)>; N + 1],
    pub address: String,
}
impl Host {
    #[cfg(not(target_arch = "wasm32"))]
    pub fn bind(port: u16) -> io::Result<Self> {
        let listener = TcpListener::bind(("0.0.0.0", port))?;
        listener.set_nonblocking(true)?;
        let address = UdpSocket::bind("0.0.0.0:0")
            .and_then(|s| {
                s.connect("192.0.2.1:9")?;
                s.local_addr()
            })
            .map(|a| a.ip().to_string())
            .unwrap_or("Use LAN IP".into());
        Ok(Self {
            listener: Some(listener),
            address,
            ..Self::default()
        })
    }
    pub fn poll(&mut self, g: &mut Game, human: &mut [bool], market: &mut Exchange) -> bool {
        let mut mismatch = false;
        #[cfg(not(target_arch = "wasm32"))]
        let incoming = if let Some(room) = &self.online {
            room.incoming.try_recv().ok()
        } else {
            self.listener
                .as_ref()
                .and_then(|l| l.accept().ok())
                .and_then(|(s, _)| Wire::open(s, 4096).ok())
        };
        #[cfg(target_arch = "wasm32")]
        let incoming = Wire::accept();
        let time = now();
        if let Some(wire) = incoming {
            // v2 greeting: the guest answers with its identity token, then HELLO.
            if self.pending.len() < N && wire.send(HELLO.to_vec()) {
                self.pending.push((wire, time, None));
            }
        }
        for i in 1..=N {
            if self.holds[i].is_some_and(|(_, until)| time >= until) {
                self.holds[i] = None;
            }
            if let Some(peer) = &mut self.guests[i] {
                for _ in 0..8 {
                    match peer.wire.receive() {
                        Ok(packet) => peer.command(&packet, i, g, human, market),
                        Err(mpsc::TryRecvError::Empty) => break,
                        Err(_) => {
                            self.disconnect(i, human, time);
                            break;
                        }
                    }
                }
            }
        }
        // A guest is seated only after it echoes HELLO. Its optional identity
        // token arrives first because it is sent on connect.
        let mut index = 0;
        while index < self.pending.len() {
            let (wire, start, verifier) = &mut self.pending[index];
            let mut hello = false;
            let mut drop = false;
            loop {
                match wire.receive() {
                    Ok(packet) if packet == HELLO => {
                        hello = true;
                        break;
                    }
                    Ok(packet) => match serde_json::from_slice::<Token>(&packet) {
                        Ok(t) if verifier.is_none() => {
                            *verifier = Some(Verifier::from(Sha256::digest(t)))
                        }
                        _ => {
                            mismatch = true;
                            drop = true;
                            break;
                        }
                    },
                    Err(mpsc::TryRecvError::Empty) => break,
                    Err(_) => {
                        drop = true;
                        break;
                    }
                }
            }
            if !hello && !drop && time - *start > 10. {
                // Older clients never answer the greeting.
                mismatch = true;
                drop = true;
            }
            if drop {
                self.pending.remove(index);
                continue;
            }
            if !hello {
                index += 1;
                continue;
            }
            let (wire, _, verifier) = self.pending.remove(index);
            let returning = verifier.and_then(|v| {
                (1..=N).find(|&i| {
                    self.holds[i].is_some_and(|(key, _)| key == v)
                        || self.guests[i]
                            .as_ref()
                            .is_some_and(|p| p.verifier == Some(v))
                })
            });
            let seat = returning.or_else(|| {
                (1..=N).find(|&i| {
                    (i != 1 || verifier.is_some())
                        && !human[i]
                        && self.holds[i].is_none()
                        && !g.realms[i].spectating()
                })
            });
            if let Some(i) = seat {
                let peer = Guest {
                    sent_replay: false,
                    wire,
                    verifier,
                    fresh: true,
                    rejected: false,
                };
                human[i] = true;
                self.holds[i] = None;
                self.guests[i] = Some(peer);
            }
        }
        mismatch
    }
    fn disconnect(&mut self, i: usize, human: &mut [bool], time: f64) {
        self.holds[i] = self.guests[i]
            .take()
            .and_then(|p| p.verifier)
            .map(|v| (v, time + GRACE));
        human[i] = false;
    }
    pub fn restore(&mut self, recovery: Recovery) {
        let time = now();
        self.holds = recovery
            .0
            .map(|seat| seat.map(|(v, left)| (v, time + left.clamp(0., GRACE))));
    }
    fn successor(&self) -> Option<(usize, Recovery)> {
        let next = self
            .guests
            .iter()
            .position(|p| p.as_ref().is_some_and(|p| p.verifier.is_some()))?;
        let time = now();
        let mut recovery = Recovery::default();
        for i in 1..=N {
            if i != next {
                recovery.0[i] = self.guests[i]
                    .as_ref()
                    .and_then(|p| p.verifier)
                    .map(|v| (v, GRACE))
                    .or_else(|| self.holds[i].map(|(v, end)| (v, (end - time).max(0.))));
            }
        }
        Some((next, recovery))
    }
    pub fn publish(
        &mut self,
        g: &Game,
        human: &mut [bool],
        speed: usize,
        paused: bool,
        market: &Exchange,
    ) {
        let mut packed = None;
        let successor = (self.status() == 1).then(|| self.successor()).flatten();
        for i in 1..=N {
            if let Some(peer) = &mut self.guests[i] {
                let full = peer.fresh || g.resync;
                let runs = if full {
                    Some(packed.get_or_insert_with(|| g.runs()).as_slice())
                } else {
                    None
                };
                let tiles: &[usize] = if full { &[] } else { &g.delta };
                // Serialize directly from borrowed state: a large resync must not
                // construct an intermediate JSON tree for each connected player.
                #[derive(Serialize)]
                struct Snapshot<'a> {
                    replay: Option<&'a crate::replay::Replay>,
                    recovery: Option<&'a Recovery>,
                    map: MapChoice,
                    market: &'a Exchange,
                    difficulty: usize,
                    eras: bool,
                    seat: usize,
                    realms: &'a [Realm],
                    steps: u64,
                    winner: usize,
                    paused: bool,
                    speed: usize,
                    humans: &'a [bool],
                    tiles: &'a [usize],
                    runs: Option<&'a [(usize, usize)]>,
                    fresh: bool,
                    rejected: bool,
                }
                let state = Snapshot {
                    replay: if g.winner != 0 && !peer.sent_replay {
                        peer.sent_replay = true;
                        market.recording.as_ref().filter(|r| !r.full())
                    } else {
                        None
                    },
                    recovery: successor
                        .as_ref()
                        .filter(|(seat, _)| *seat == i)
                        .map(|(_, r)| r),
                    map: atlas().choice,
                    market,
                    difficulty: g.difficulty,
                    eras: g.eras,
                    seat: i,
                    realms: &g.realms,
                    steps: g.steps,
                    winner: g.winner,
                    paused,
                    speed,
                    humans: human,
                    tiles,
                    runs,
                    fresh: peer.fresh,
                    rejected: peer.rejected,
                };
                peer.fresh = false;
                peer.rejected = false;
                if !peer.wire.send(serde_json::to_vec(&state).unwrap()) {
                    self.disconnect(i, human, now());
                }
            }
        }
    }
}
#[derive(Default, Clone, Copy, PartialEq)]
enum Stage {
    #[default]
    Greeting,
    Initial,
    Playing(MapChoice),
}
impl Guest {
    fn command(
        &mut self,
        packet: &[u8],
        i: usize,
        g: &mut Game,
        human: &[bool],
        market: &mut Exchange,
    ) {
        if let Ok(OrderMsg(key, a, b)) = serde_json::from_slice(packet) {
            if key != "ping" && (g.winner > 0 || !market.command(g, human, i, &key, a, b)) {
                self.rejected = true;
            }
        }
    }
}
pub struct Client(Wire, std::cell::Cell<Stage>);
impl Client {
    #[cfg(not(target_arch = "wasm32"))]
    pub fn connect(addr: SocketAddr) -> io::Result<Self> {
        Self::connect_with(addr, token(addr.to_string()))
    }
    #[cfg(not(target_arch = "wasm32"))]
    fn connect_with(addr: SocketAddr, identity: Token) -> io::Result<Self> {
        let wire = Wire::open(
            TcpStream::connect_timeout(&addr, Duration::from_secs(2))?,
            16_000_000,
        )?;
        Self::identify(wire, identity)
    }
    #[cfg(not(target_arch = "wasm32"))]
    fn identify(wire: Wire, identity: Token) -> io::Result<Self> {
        // Identity token, then the v2 greeting. Neither is an OrderMsg.
        if !wire.send(serde_json::to_vec(&identity).unwrap()) || !wire.send(HELLO.to_vec()) {
            return Err(io::ErrorKind::NotConnected.into());
        }
        Ok(Self(wire, Default::default()))
    }
    pub fn order(&self, key: &str, a: usize, b: usize) {
        if self.1.get() == Stage::Greeting {
            return;
        }
        self.0
            .send(serde_json::to_vec(&OrderMsg(key.into(), a, b)).unwrap());
    }
    pub fn receive(&self) -> Result<Option<State>, &'static str> {
        match self.0.receive() {
            Ok(bytes) => {
                if self.1.get() == Stage::Greeting {
                    if bytes != HELLO {
                        return Err(MISMATCH);
                    }
                    // Native clients greet on connect; rooms.js only sends the token.
                    #[cfg(target_arch = "wasm32")]
                    self.0.send(HELLO.to_vec());
                    self.1.set(Stage::Initial);
                    return Ok(None);
                }
                let s: State = serde_json::from_slice(&bytes).map_err(|_| INVALID)?;
                match self.1.get() {
                    Stage::Initial if s.fresh && s.runs.is_some() => {
                        select_map(s.map);
                        self.1.set(Stage::Playing(s.map));
                    }
                    Stage::Playing(map) if !s.fresh && map == s.map => (),
                    _ => return Err(INVALID),
                }
                let terrain = atlas();
                if let Some(runs) = &s.runs {
                    let mut end = 0;
                    for &(code, n) in runs {
                        let start = code / 16;
                        if start < end
                            || start >= TILES
                            || n == 0
                            || n > TILES - start
                            || !(1..=N).contains(&(code % 16))
                            || terrain.map[start..start + n].contains(&255)
                        {
                            return Err(INVALID);
                        }
                        end = start + n;
                    }
                }
                if (s.fresh && s.runs.is_none())
                    || !(1..=N).contains(&s.seat)
                    || s.humans.len() != N + 1
                    || s.tiles
                        .iter()
                        .any(|&n| n / 16 >= TILES || n % 16 > N || terrain.map[n / 16] == 255)
                {
                    return Err(INVALID);
                }
                validate(
                    &s.realms,
                    &s.market,
                    s.runs.as_deref(),
                    s.speed,
                    s.difficulty,
                    s.winner,
                    s.steps,
                )
                .map_err(|_| INVALID)?;
                Ok(Some(s))
            }
            Err(mpsc::TryRecvError::Empty) => Ok(None),
            _ => Err("Room unavailable, disconnected or full"),
        }
    }
}
/// Shared structural checks for incoming snapshots and local campaign saves.
pub(crate) fn validate(
    realms: &[Realm],
    market: &Exchange,
    runs: Option<&[(usize, usize)]>,
    speed: usize,
    difficulty: usize,
    winner: usize,
    steps: u64,
) -> Result<(), ()> {
    let terrain = atlas();
    if let Some(runs) = runs {
        let mut end = 0;
        for &(code, n) in runs {
            let start = code / 16;
            if start < end
                || start >= TILES
                || n == 0
                || n > TILES - start
                || !(1..=N).contains(&(code % 16))
                || terrain.map[start..start + n].contains(&255)
            {
                return Err(());
            }
            end = start + n;
        }
    }
    if !matches!(speed, 1 | 3 | 6)
        || difficulty > 2
        || !market.valid_offers(steps)
        || market.chat.len() > crate::trade::CHAT_HISTORY
        || market.chat.iter().any(|line| !line.valid())
        || realms.len() != N + 1
        || !valid_diplomacy(realms, steps)
        || winner > N
        || realms.iter().any(|r| {
            r.waves.len() > MAX_FRONTS
                || r.waves.iter().any(|o| o.target >= TILES || o.enemy > N)
                || r.fleets.len() > MAX_FLEETS
                || r.fleets.iter().any(|f| {
                    f.target >= TILES
                        || f.route.is_empty()
                        || f.route.len() > 4096
                        || f.route.iter().any(|&i| i >= TILES)
                        || !f.length.is_finite()
                        || !f.at.is_finite()
                })
                || r.forts.len() > MAX_FORTS * N + N * MAX_FORTS
                || r.ports.len() > 200
                || r.warships.len() > MAX_WARSHIPS * 2
                || r.routes.len() > 64
                || r.forts.iter().chain(&r.ports).any(|&i| i >= TILES)
                || r.warships.iter().any(|w| {
                    w.route.is_empty()
                        || w.route.len() > 4096
                        || w.route.iter().chain(&w.aim).any(|&i| i >= TILES)
                        || !w.at.is_finite()
                        || !w.length.is_finite()
                })
                || r.routes.iter().any(|t| {
                    t.partner > N
                        || t.path.len() < 2
                        || t.path.len() > 4096
                        || t.ships.len() > 256
                        || t.path.iter().any(|&i| i >= TILES)
                        || t.ships.iter().any(|d| !d.is_finite())
                })
        })
    {
        return Err(());
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn snapshot_rejects_asymmetric_pacts_and_invalid_memory() {
        let mut g = Game::desktop();
        g.non_aggression(1, 2);
        g.realms[2].relations[1].adjust(15);
        let mut realms: Vec<Realm> =
            serde_json::from_slice(&serde_json::to_vec(&g.realms).unwrap()).unwrap();
        assert!(valid_diplomacy(&realms, 0));
        assert_eq!(realms[2].relations[1].goodwill, 15);
        realms[2].relations[1].goodwill = 101;
        assert!(!valid_diplomacy(&realms, 0));
        realms[2].relations[1].goodwill = 0;
        realms[1].relations[2].nap_until = 0;
        assert!(!valid_diplomacy(&realms, 0));
    }
    // Explicit opt-in only: this test uses public PeerJS signaling with a real browser.
    #[test]
    #[ignore = "requires a browser peer; run FRONT_CROSSPLAY=1 node check-rooms.mjs"]
    fn browser_peer() {
        let until = std::time::Instant::now() + Duration::from_secs(75);
        if let Ok(code) = std::env::var("FRONT_TEST_JOIN") {
            let c = Client::join_room(&code).unwrap();
            while std::time::Instant::now() < until {
                if let Some(s) = c.receive().expect("host disconnected") {
                    assert_eq!(s.seat, 2);
                    if s.fresh {
                        assert!(s.runs.is_some());
                        c.order("build", 0, 0);
                    }
                    if s.realms[2].build[0] == 2 {
                        return;
                    }
                }
                thread::sleep(Duration::from_millis(20));
            }
        } else {
            let mut host = Host::online().unwrap();
            let mut g = Game::desktop();
            let mut who = vec![false; N + 1];
            who[1] = true;
            let mut market = Exchange::default();
            let mut announced = false;
            while std::time::Instant::now() < until {
                assert!(host.status() >= 0, "room unavailable");
                if !announced && host.status() == 1 {
                    println!("READY {}", host.address);
                    announced = true;
                }
                host.poll(&mut g, &mut who, &mut market);
                host.publish(&g, &mut who, 1, true, &market);
                if g.realms[2].build[0] == 2 {
                    thread::sleep(Duration::from_secs(2));
                    return;
                }
                thread::sleep(Duration::from_millis(100));
            }
        }
        panic!("no cross-platform farm order");
    }
    fn poll_until(h: &mut Host, g: &mut Game, who: &mut [bool], done: impl Fn(&Host) -> bool) {
        let mut market = Exchange::default();
        for _ in 0..200 {
            h.poll(g, who, &mut market);
            if done(h) {
                return;
            }
            thread::sleep(Duration::from_millis(5));
        }
        panic!("seat transition timed out");
    }
    fn local(host: &Host) -> SocketAddr {
        (
            [127, 0, 0, 1],
            host.listener.as_ref().unwrap().local_addr().unwrap().port(),
        )
            .into()
    }
    #[test]
    fn disconnect_reserves_for_owner_then_expires() {
        let mut h = Host::bind(0).unwrap();
        let addr = local(&h);
        let mut g = Game::new();
        let mut who = vec![false; N + 1];
        who[1] = true;
        let c = Client::connect(addr).unwrap();
        poll_until(&mut h, &mut g, &mut who, |h| h.guests[2].is_some());
        drop(c);
        poll_until(&mut h, &mut g, &mut who, |h| h.holds[2].is_some());
        assert!(!who[2]);
        let (_, until) = h.holds[2].unwrap();
        assert!(until - now() > 29. && until - now() <= 30.);
        let _stranger = Client::connect_with(addr, [1; 16]).unwrap();
        poll_until(&mut h, &mut g, &mut who, |h| h.guests[3].is_some());
        let back = Client::connect(addr).unwrap();
        poll_until(&mut h, &mut g, &mut who, |h| h.guests[2].is_some());
        assert!(who[2] && who[3] && h.holds[2].is_none());
        assert!(h.guests[2].as_ref().unwrap().fresh);
        drop(back);
        poll_until(&mut h, &mut g, &mut who, |h| h.holds[2].is_some());
        h.holds[2].as_mut().unwrap().1 = now();
        let _new = Client::connect_with(addr, [2; 16]).unwrap();
        poll_until(&mut h, &mut g, &mut who, |h| h.guests[2].is_some());
        assert!(who[2] && h.holds[2].is_none());
    }
    #[test]
    fn elected_host_preserves_other_guests_and_own_seat() {
        let mut h = Host::bind(0).unwrap();
        let mut g = Game::new();
        let mut who = vec![false; N + 1];
        who[1] = true;
        let _a = Client::connect_with(local(&h), [1; 16]).unwrap();
        poll_until(&mut h, &mut g, &mut who, |h| h.guests[2].is_some());
        let _b = Client::connect_with(local(&h), [2; 16]).unwrap();
        poll_until(&mut h, &mut g, &mut who, |h| h.guests[3].is_some());
        let (next, backup) = h.successor().unwrap();
        assert_eq!(next, 2);
        let mut promoted = Host::bind(0).unwrap();
        promoted.restore(backup);
        who.fill(false);
        who[next] = true;
        let _returning = Client::connect_with(local(&promoted), [2; 16]).unwrap();
        poll_until(&mut promoted, &mut g, &mut who, |h| h.guests[3].is_some());
        assert!(!who[1] && who[2] && who[3]);
        let _new = Client::connect_with(local(&promoted), [3; 16]).unwrap();
        poll_until(&mut promoted, &mut g, &mut who, |h| h.guests[1].is_some());
        assert!(promoted.guests[2].is_none());
    }
    #[test]
    fn incompatible_server_is_reported_before_play() {
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let client = Client::connect(listener.local_addr().unwrap()).unwrap();
        let mut legacy = listener.accept().unwrap().0;
        let data = br#"{"fresh":true,"seat":2}"#;
        legacy
            .write_all(&(data.len() as u32).to_be_bytes())
            .unwrap();
        legacy.write_all(data).unwrap();
        for _ in 0..100 {
            if let Err(message) = client.receive() {
                assert_eq!(message, MISMATCH);
                return;
            }
            thread::sleep(Duration::from_millis(5));
        }
        panic!("missing version error");
    }
    #[test]
    fn two_clients() {
        let choice = MapChoice::Continents(12345);
        select_map(choice);
        let mut g = Game::new();
        let mut market = Exchange::default();
        let mut h = Host::bind(0).unwrap();
        let mut who = vec![false; N + 1];
        who[1] = true;
        let addr = (
            [127, 0, 0, 1],
            h.listener.as_ref().unwrap().local_addr().unwrap().port(),
        )
            .into();
        let c = Client::connect(addr).unwrap();
        poll_until(&mut h, &mut g, &mut who, |h| h.guests[2].is_some());
        let b = Client::connect_with(addr, [42; 16]).unwrap();
        h.poll(&mut g, &mut who, &mut market);
        for _ in 0..100 {
            c.receive().unwrap();
            b.receive().unwrap();
            h.poll(&mut g, &mut who, &mut market);
            if who[2] && who[3] {
                break;
            }
            thread::sleep(Duration::from_millis(5));
        }
        assert!(who[2] && who[3]);
        c.order("build", 0, 0);
        c.order("chat:  Need\n gold!\u{202e}", 3, 0);
        c.order("chat:spam", 0, 0);
        b.order(&format!("chat:{}", "x".repeat(100)), 0, 0);
        b.order("attack", atlas().capitals[2] + 40, 40);
        for _ in 0..100 {
            h.poll(&mut g, &mut who, &mut market);
            if market.chat.len() >= 2 && !g.realms[3].waves.is_empty() && g.realms[2].build[0] == 2
            {
                break;
            }
            thread::sleep(Duration::from_millis(5))
        }
        assert_eq!(g.realms[2].build[0], 2, "guest build order not received");
        assert!(
            !g.realms[3].waves.is_empty(),
            "guest attack order not received"
        );
        for _ in 0..60 {
            g.desktop_tick(&who)
        }
        g.realms[5].forts.push(atlas().capitals[4]);
        g.realms[5].ports.push(atlas().capitals[4] + 1);
        g.realms[5].routes.push(Route {
            partner: 6,
            from: atlas().capitals[4],
            to: atlas().capitals[5],
            path: vec![atlas().capitals[4], atlas().capitals[5]],
            length: 100.,
            sea: false,
            road: false,
            ships: vec![3.],
            earned: 0,
            opened: 0,
        });
        g.realms[5].fleets.push(Fleet {
            route: vec![0, 1, atlas().capitals[4]],
            length: 2.,
            at: 0.5,
            troops: 300,
            target: atlas().capitals[4],
            launched: 60,
        });
        h.publish(&g, &mut who, 3, false, &market);
        for (seat, client) in [(2, c), (3, b)] {
            let msg = (0..100)
                .find_map(|_| {
                    thread::sleep(Duration::from_millis(5));
                    client.receive().unwrap()
                })
                .unwrap();
            assert_eq!(msg.map, choice);
            assert_eq!(msg.seat, seat);
            assert_eq!(msg.market.chat.len(), 2);
            let from = |id| {
                msg.market
                    .chat
                    .iter()
                    .find(|line| line.sender == id)
                    .unwrap()
            };
            assert_eq!(from(2).text, "Need gold!");
            assert_eq!(from(3).text.len(), crate::trade::CHAT_LIMIT);
            assert_eq!(msg.steps, 60);
            assert_eq!(msg.realms[2].build[0], 2);
            assert_eq!(msg.realms[5].fleets[0].troops, 300);
            assert_eq!(msg.realms[5].routes[0].ships, vec![3.]);
            assert_eq!(msg.realms[5].forts, vec![atlas().capitals[4]]);
            assert!(msg.market.history.is_empty() || msg.market.price > 0);
            assert!(msg.tiles.is_empty());
            assert_eq!(msg.runs.as_deref(), Some(g.runs().as_slice()));
        }
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
#[path = "state_tests.rs"]
mod state_tests;

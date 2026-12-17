// The desktop host owns the simulation. A guest only sends orders for its assigned seat.
use crate::{game::*, trade::Exchange};
use serde::{Deserialize, Serialize};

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
struct Guest {
    waiting: Option<u16>,
    wire: Wire,
    fresh: bool,
    rejected: bool,
}
pub struct Host {
    #[cfg(not(target_arch = "wasm32"))]
    listener: Option<TcpListener>,
    #[cfg(not(target_arch = "wasm32"))]
    online: Option<online::Session>,
    guests: Vec<Option<Guest>>,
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
            online: None,
            guests: (0..=N).map(|_| None).collect(),
            address,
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
        if let Some(wire) = incoming {
            if let Some(i) = (2..=N).find(|&i| self.guests[i].is_none() && g.realms[i].area > 0) {
                wire.send(HELLO.to_vec());
                self.guests[i] = Some(Guest {
                    waiting: Some(300),
                    wire,
                    fresh: true,
                    rejected: false,
                });
            }
        }
        for i in 2..=N {
            if let Some(peer) = &mut self.guests[i] {
                if peer.waiting.is_some() {
                    match peer.wire.receive() {
                        Ok(packet) if packet == HELLO && g.realms[i].area > 0 => {
                            peer.waiting = None;
                            human[i] = true;
                        }
                        Err(mpsc::TryRecvError::Empty) => continue,
                        _ => {
                            mismatch = true;
                            self.guests[i] = None;
                            continue;
                        }
                    }
                }
                for packet in std::iter::from_fn(|| peer.wire.receive().ok()).take(8) {
                    if let Ok(OrderMsg(key, a, b)) = serde_json::from_slice(&packet) {
                        if key != "ping"
                            && (g.winner > 0 || !market.command(g, human, i, &key, a, b))
                        {
                            peer.rejected = true
                        }
                    }
                }
            }
        }
        mismatch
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
        for i in 2..=N {
            if let Some(peer) = &mut self.guests[i] {
                if let Some(left) = &mut peer.waiting {
                    *left -= 1;
                    if *left == 0 {
                        self.guests[i] = None;
                    }
                    continue;
                }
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
                    self.guests[i] = None;
                    human[i] = false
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
pub struct Client(Wire, std::cell::Cell<Stage>);
impl Client {
    #[cfg(not(target_arch = "wasm32"))]
    pub fn connect(addr: SocketAddr) -> io::Result<Self> {
        Ok(Self(
            Wire::open(
                TcpStream::connect_timeout(&addr, Duration::from_secs(2))?,
                16_000_000,
            )?,
            Default::default(),
        ))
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
                if !matches!(s.speed, 1 | 3 | 6)
                    || (s.fresh && s.runs.is_none())
                    || s.difficulty > 2
                    || s.market
                        .pending
                        .iter()
                        .any(|o| !(1..=N).contains(&o.from) || !(1..=N).contains(&o.to))
                    || !(2..=N).contains(&s.seat)
                    || s.realms.len() != N + 1
                    || s.humans.len() != N + 1
                    || s.tiles
                        .iter()
                        .any(|&n| n / 16 >= TILES || n % 16 > N || terrain.map[n / 16] == 255)
                    || s.winner > N
                    || s.realms.iter().any(|r| {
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
                    return Err(INVALID);
                }
                Ok(Some(s))
            }
            Err(mpsc::TryRecvError::Empty) => Ok(None),
            _ => Err("Room unavailable, disconnected or full"),
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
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
        h.poll(&mut g, &mut who, &mut market);
        let b = Client::connect(addr).unwrap();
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
        b.order("attack", atlas().capitals[2] + 40, 40);
        for _ in 0..100 {
            h.poll(&mut g, &mut who, &mut market);
            if !g.realms[3].waves.is_empty() && g.realms[2].build[0] == 2 {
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

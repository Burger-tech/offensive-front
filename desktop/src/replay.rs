//! Record inputs at the authority, not frame times, camera movement or bot orders.
use crate::{game::*, trade::Exchange, App};
use serde::{Deserialize, Serialize};

const VERSION: &str = concat!(env!("CARGO_PKG_VERSION"), "/1");
const LIMIT: usize = 8_000_000;
const INTERVAL: u64 = 1024;

// FNV-1a over the public realm state; no pointer-width-dependent Hash encoding.
fn checksum(g: &Game) -> u64 {
    serde_json::to_vec(&g.realms)
        .unwrap()
        .into_iter()
        .fold(0xcbf29ce484222325, |hash, b| {
            (hash ^ u64::from(b)).wrapping_mul(0x100000001b3)
        })
}

#[derive(Serialize, Deserialize)]
struct Event {
    tick: u64,
    input: Input,
}
#[derive(Serialize, Deserialize)]
enum Input {
    Seats([bool; N + 1]),
    Order {
        realm: usize,
        key: String,
        a: usize,
        b: usize,
    },
}
#[derive(Serialize, Deserialize)]
pub struct Replay {
    version: String,
    seed: u64,
    #[serde(default)]
    map: MapChoice,
    difficulty: usize,
    eras: bool,
    events: Vec<Event>,
    ticks: u64,
    winner: usize,
    checks: Vec<u64>,
    #[serde(skip)]
    seats: [bool; N + 1],
    #[serde(skip)]
    event_bytes: usize,
}
impl Replay {
    pub fn new(g: &Game) -> Self {
        Self {
            version: VERSION.into(),
            seed: g.seed,
            map: atlas().choice,
            difficulty: g.difficulty,
            eras: g.eras,
            events: vec![],
            checks: vec![],
            ticks: 0,
            winner: 0,
            seats: [false; N + 1],
            event_bytes: 0,
        }
    }
    // A multiplayer peer can keep issuing orders while the clock is paused.
    // Bound both host memory and the eventual end-of-match snapshot.
    fn push(&mut self, event: Event) {
        if self.full() {
            return;
        }
        self.event_bytes += serde_json::to_vec(&event).unwrap().len() + 1;
        if !self.full() {
            self.events.push(event);
        }
    }
    pub fn full(&self) -> bool {
        self.event_bytes > LIMIT - 4096
    }
    pub fn sync(&mut self, g: &Game, human: &[bool]) {
        if g.steps == 0 {
            self.difficulty = g.difficulty;
            self.eras = g.eras;
        }
        if self.seats != human {
            self.seats.copy_from_slice(human);
            self.push(Event {
                tick: g.steps,
                input: Input::Seats(self.seats),
            });
        }
    }
    pub fn finish_tick(&mut self, g: &Game) {
        self.ticks = g.steps;
        self.winner = g.winner;
        if g.steps.is_multiple_of(INTERVAL) {
            self.checks.push(checksum(g));
        }
    }
    pub fn order(&mut self, tick: u64, realm: usize, key: &str, a: usize, b: usize) {
        self.push(Event {
            tick,
            input: Input::Order {
                realm,
                key: key.into(),
                a,
                b,
            },
        });
    }
    fn decode(data: &[u8]) -> Result<Self, &'static str> {
        let invalid = "Invalid or incomplete replay";
        if data.len() > LIMIT {
            return Err("Replay too large");
        }
        #[derive(Deserialize)]
        struct Header {
            version: String,
        }
        if serde_json::from_slice::<Header>(data)
            .map_err(|_| invalid)?
            .version
            != VERSION
        {
            return Err("Replay requires a different game version");
        }
        let r: Self = serde_json::from_slice(data).map_err(|_| invalid)?;
        if r.difficulty > 2
            || r.winner > N
            || r.ticks == 0
            || r.ticks > 2 * HOUR
            || r.checks.len() as u64 != r.ticks / INTERVAL
            || !matches!(
                r.events.first(),
                Some(Event {
                    tick: 0,
                    input: Input::Seats(_)
                })
            )
        {
            return Err(invalid);
        }
        let mut last = 0;
        for e in &r.events {
            if e.tick < last || e.tick >= r.ticks {
                return Err(invalid);
            }
            if let Input::Order { realm, .. } = &e.input {
                if !(1..=N).contains(realm) {
                    return Err(invalid);
                }
            }
            last = e.tick;
        }
        Ok(r)
    }
}

pub struct Playback {
    replay: Replay,
    next: usize,
    pub status: &'static str,
}
impl Playback {
    fn advance(&mut self, g: &mut Game, market: &mut Exchange, human: &mut [bool]) {
        while let Some(e) = self
            .replay
            .events
            .get(self.next)
            .filter(|e| e.tick == g.steps)
        {
            match &e.input {
                Input::Seats(seats) => {
                    human.copy_from_slice(seats);
                    market.prune(g, human);
                }
                Input::Order { realm, key, a, b } => {
                    market.command(g, human, *realm, key, *a, *b);
                }
            }
            self.next += 1;
        }
        market.tick(g, human);
        if g.steps.is_multiple_of(INTERVAL)
            && self.replay.checks[(g.steps / INTERVAL - 1) as usize] != checksum(g)
        {
            self.status = "Replay out of sync";
        } else if g.steps == self.replay.ticks || g.winner != 0 {
            self.status = if g.steps == self.replay.ticks && g.winner == self.replay.winner {
                "Replay complete"
            } else {
                "Replay out of sync"
            };
        }
    }
}
impl App {
    pub fn advance(&mut self) {
        if let Some(p) = &mut self.playback {
            p.advance(&mut self.game, &mut self.market, &mut self.human);
            if !p.status.is_empty() {
                self.paused = true;
            }
        } else {
            self.market.tick(&mut self.game, &self.human);
        }
    }
    pub fn watch(&mut self, data: &[u8]) {
        match Replay::decode(data) {
            Err(msg) => self.say(msg),
            Ok(r) => {
                if r.map != atlas().choice {
                    select_map(r.map);
                    self.game.tiles = Vec::new();
                    self.game = Game::desktop();
                }
                // The welcome screen still owns a pristine map. Reuse it on wasm.
                self.game.seed = r.seed;
                self.game.difficulty = r.difficulty;
                self.game.eras = r.eras;
                self.market = Exchange::default();
                self.playback = Some(Playback {
                    replay: r,
                    next: 0,
                    status: "",
                });
                self.welcome = false;
                self.panel = 0;
                self.paused = false;
                self.distance = 3500.;
            }
        }
    }
    pub fn save_replay(&mut self) {
        let Some(r) = &self.market.recording else {
            return;
        };
        if r.full() {
            return self.say("Replay too large");
        }
        let data = serde_json::to_vec(r).unwrap();
        if data.len() > LIMIT {
            return self.say("Replay too large");
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let result = directory().and_then(|dir| {
                std::fs::create_dir_all(&dir).ok()?;
                use std::io::Write;
                let path = dir.join(format!("match-{:016x}.ofr", r.seed));
                match std::fs::File::create_new(&path) {
                    Ok(mut file) => file.write_all(&data).ok(),
                    Err(_) if read(&path) == data => Some(()),
                    Err(_) => None,
                }
            });
            self.say(if result.is_some() {
                "Replay saved"
            } else {
                "Cannot save replay"
            });
        }
        #[cfg(target_arch = "wasm32")]
        unsafe {
            replay_save(data.as_ptr(), data.len());
        }
    }
}
#[cfg(not(target_arch = "wasm32"))]
fn directory() -> Option<std::path::PathBuf> {
    crate::settings::settings_path()?
        .parent()
        .map(|p| p.to_owned())
}
#[cfg(not(target_arch = "wasm32"))]
pub fn files() -> Vec<std::path::PathBuf> {
    let mut files: Vec<_> = directory()
        .and_then(|p| std::fs::read_dir(p).ok())
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| {
            e.path().extension().is_some_and(|s| s == "ofr")
                && e.file_type().is_ok_and(|t| t.is_file())
        })
        .collect();
    files.sort_by_key(|e| std::cmp::Reverse(e.metadata().and_then(|m| m.modified()).ok()));
    files.into_iter().map(|e| e.path()).collect()
}
#[cfg(not(target_arch = "wasm32"))]
pub fn read(path: &std::path::Path) -> Vec<u8> {
    use std::io::Read;
    let mut data = Vec::new();
    if let Ok(file) = std::fs::File::open(path) {
        let _ = file.take(LIMIT as u64 + 1).read_to_end(&mut data);
    }
    data
}
#[cfg(target_arch = "wasm32")]
#[link(wasm_import_module = "env")]
extern "C" {
    pub fn replay_open();
    fn replay_save(ptr: *const u8, len: usize);
    fn replay_read(ptr: *mut u8) -> usize;
}
#[cfg(target_arch = "wasm32")]
pub fn poll(a: &mut App) {
    unsafe {
        let len = replay_read(std::ptr::null_mut());
        if len > 0 && len <= LIMIT {
            let mut data = vec![0; len];
            replay_read(data.as_mut_ptr());
            if a.panel == 7 {
                a.watch(&data);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn roundtrip_orders_seat_changes_and_market() {
        let mut game = Game::desktop();
        game.seed = 123;
        let mut market = Exchange::default();
        market.recording = Some(Replay::new(&game));
        let mut human = [false; N + 1];
        human[1] = true;
        human[2] = true;
        assert!(market.command(&mut game, &human, 1, "ally", 2, 0));
        assert!(market.command(&mut game, &human, 2, "accept", 1, 0));
        for i in 0..INTERVAL {
            if i == 40 {
                human[2] = false;
            }
            if i == 75 {
                assert!(market.command(&mut game, &human, 1, "buy", 1, 0));
            }
            market.tick(&mut game, &human);
        }
        let data = serde_json::to_vec(&market.recording).unwrap();
        let replay = Replay::decode(&data).unwrap();
        let state = serde_json::to_vec(&game.realms).unwrap();
        drop(game);
        let mut g = Game::desktop();
        g.seed = replay.seed;
        let mut player = Playback {
            replay,
            next: 0,
            status: "",
        };
        let mut exchange = Exchange::default();
        let mut seats = [false; N + 1];
        for _ in 0..INTERVAL {
            player.advance(&mut g, &mut exchange, &mut seats);
        }
        assert_eq!(player.status, "Replay complete");
        assert_eq!(state, serde_json::to_vec(&g.realms).unwrap());
        assert_eq!(seats, human);
        assert_eq!(exchange.history, market.history);
        assert!(Replay::decode(br#"{"version":"future"}"#)
            .err()
            .unwrap()
            .contains("version"));
        player.replay.events[1].input = Input::Order {
            realm: N + 1,
            key: "tax".into(),
            a: 1,
            b: 0,
        };
        assert!(Replay::decode(&serde_json::to_vec(&player.replay).unwrap()).is_err());
    }
}

//! A single local checkpoint. Never store a room, socket or guest seat.
use crate::{game::*, net, trade::Exchange, App};
use serde::{Deserialize, Serialize};

pub const INTERVAL: u64 = 3 * 60 * TICKS_PER_SEC;
const VERSION: &str = "OffensiveFront/1";
const LIMIT: usize = 16 * 1024 * 1024;
const CORRUPT: &str = "Campaign save is corrupt";
const UNAVAILABLE: &str = "Cannot read campaign save";
const FAILED: &str = "Save failed • check storage space and permissions";

// Network realms deliberately omit these simulation-only fields. Preserve even
// the remaining border order so a front doesn't get rerouted on resume.
#[derive(Serialize, Deserialize)]
struct Progress {
    carry: [i64; 4],
    fronts: Vec<(Vec<usize>, usize, f64)>,
}

#[derive(Serialize, Deserialize)]
struct Campaign<R, M, H> {
    steps: u64,
    #[serde(default)]
    seed: u64,
    #[serde(default)]
    map: MapChoice,
    difficulty: usize,
    eras: bool,
    winner: usize,
    speed: usize,
    realms: R,
    progress: Vec<Progress>,
    runs: Vec<(usize, usize)>,
    market: M,
    history: H,
    peak_army: i64,
    taken: usize,
}
type Loaded = Campaign<Vec<Realm>, Exchange, Vec<Vec<f32>>>;

fn encode(
    g: &Game,
    market: &Exchange,
    speed: usize,
    history: &[Vec<f32>],
    peak_army: i64,
    taken: usize,
) -> Result<String, &'static str> {
    let save = Campaign {
        steps: g.steps,
        seed: g.seed,
        map: atlas().choice,
        difficulty: g.difficulty,
        eras: g.eras,
        winner: g.winner,
        speed,
        realms: &g.realms,
        progress: g
            .realms
            .iter()
            .map(|r| Progress {
                carry: r.carry,
                fronts: r
                    .waves
                    .iter()
                    .map(|w| (w.border.clone(), w.age, w.fraction))
                    .collect(),
            })
            .collect(),
        runs: g.runs(),
        market,
        history,
        peak_army,
        taken,
    };
    let json = serde_json::to_string(&save).map_err(|_| FAILED)?;
    let data = format!(
        "{VERSION}\n{:08x}\n{json}",
        crc32fast::hash(json.as_bytes())
    );
    if data.len() > LIMIT {
        return Err(FAILED);
    }
    Ok(data)
}

fn decode(data: &str) -> Result<Loaded, &'static str> {
    let previous = atlas().choice;
    let result = decode_on_map(data);
    if result.is_err() {
        select_map(previous);
    }
    result
}

/// Selects the save's map before validating tiles against it.
fn decode_on_map(data: &str) -> Result<Loaded, &'static str> {
    if data.len() > LIMIT {
        return Err(CORRUPT);
    }
    let (version, rest) = data.split_once('\n').ok_or(CORRUPT)?;
    if version != VERSION {
        return Err("Incompatible campaign save version");
    }
    let (crc, json) = rest.split_once('\n').ok_or(CORRUPT)?;
    if u32::from_str_radix(crc, 16).ok() != Some(crc32fast::hash(json.as_bytes())) {
        return Err(CORRUPT);
    }
    let mut s: Loaded = serde_json::from_str(json).map_err(|_| CORRUPT)?;
    select_map(s.map);
    let terrain = atlas();
    net::validate(
        &s.realms,
        &s.market,
        Some(&s.runs),
        s.speed,
        s.difficulty,
        s.winner,
        s.steps,
    )
    .map_err(|_| CORRUPT)?;
    if s.steps > 2 * HOUR
        || s.progress.len() != N + 1
        || s.taken > N
        || s.history
            .iter()
            .any(|row| row.len() != N + 1 || row.iter().any(|v| !(0.0..=1.0).contains(v)))
        || s.market
            .beacons
            .iter()
            .flatten()
            .any(|&(i, _)| i >= TILES)
        || s.market.history.len() > 40
    {
        return Err(CORRUPT);
    }
    let mut areas = [0i64; N + 1];
    let mut end = 0;
    // load_runs starts with MAP: no initially owned land may be omitted.
    for &(code, n) in &s.runs {
        if terrain.map[end..code / 16].iter().any(|&v| v != 0 && v != 255) {
            return Err(CORRUPT);
        }
        areas[code % 16] += n as i64;
        end = code / 16 + n;
    }
    if terrain.map[end..].iter().any(|&v| v != 0 && v != 255) {
        return Err(CORRUPT);
    }
    let land = |i: usize| i < TILES && terrain.map[i] != 255;
    let resource = |n: i64| (0..=1_000_000_000_000).contains(&n);
    for ((r, p), area) in s.realms.iter_mut().zip(s.progress.drain(..)).zip(areas) {
        if r.area != area
            || p.fronts.len() != r.waves.len()
            || p.carry.iter().any(|v| !(-19..=19).contains(v))
            || !(0..=50).contains(&r.tax)
            || !(0..=75).contains(&r.levy)
            || r.build.iter().any(|v| !(0..=100_000).contains(v))
            || ![r.gold, r.food, r.pop, r.army, r.ledger]
                .into_iter()
                .all(resource)
            || r.ports.iter().chain(&r.forts).any(|&i| !land(i))
            || r.fleets.iter().any(|f| {
                !land(f.target)
                    || !land(*f.route.last().unwrap())
                    || !resource(f.troops)
                    || f.launched > s.steps
            })
            || r.routes.iter().any(|t| {
                t.partner == 0
                    || t.from >= TILES
                    || t.to >= TILES
                    || t.opened > s.steps
                    || !t.length.is_finite()
            })
            || r.warships
                .iter()
                .any(|w| w.built > s.steps || !(1..=WARSHIP_HP).contains(&w.hp))
        {
            return Err(CORRUPT);
        }
        r.carry = p.carry;
        for (w, (border, age, fraction)) in r.waves.iter_mut().zip(p.fronts) {
            if !land(w.target)
                || !resource(w.budget)
                || age > 32
                || !(0.0..1.0).contains(&fraction)
                || border.iter().any(|&i| !land(i))
            {
                return Err(CORRUPT);
            }
            w.border = border;
            w.age = age;
            w.fraction = fraction;
        }
    }
    Ok(s)
}

impl Loaded {
    fn restore(&mut self, g: &mut Game) {
        g.steps = self.steps;
        g.seed = self.seed;
        g.winner = self.winner;
        g.difficulty = self.difficulty;
        g.eras = self.eras;
        g.realms = std::mem::take(&mut self.realms);
        g.load_runs(&self.runs);
        g.delta.clear();
        g.resync = true;
    }
}

impl App {
    pub fn save_campaign(&mut self, auto: bool) {
        if self.client.is_some()
            || self.welcome
            || self.playback.is_some()
            || (auto && self.host.is_some())
        {
            return;
        }
        let result = encode(
            &self.game,
            &self.market,
            self.speed,
            &self.history,
            self.peak_army,
            self.taken,
        )
        .and_then(|data| storage::write(&data));
        match result {
            Err(msg) => self.say(msg),
            Ok(()) if !auto => self.say("Campaign saved"),
            Ok(()) => (),
        }
    }

    pub fn load_campaign(mut self) -> Self {
        let previous = atlas().choice;
        self.load_requested = false;
        if self.client.is_some() || self.host.is_some() {
            return self;
        }
        let mut s = match storage::read().and_then(|data| decode(&data)) {
            Ok(s) => s,
            Err(msg) => {
                self.say(msg);
                return self;
            }
        };
        // Validate before replacing the current match. Reuse its 130 MB tile
        // buffer and immutable geography, particularly important on WebAssembly.
        if s.map != previous {
            // Map-derived geography is built when a Game is created.
            self.game.tiles = Vec::new();
            self.game = Game::desktop();
        }
        s.restore(&mut self.game);
        let mut next = App::with_game(self.game);
        next.full = self.full;
        next.speed = s.speed;
        next.history = s.history;
        next.peak_army = s.peak_army;
        next.taken = s.taken;
        next.market = s.market;
        next.market.prune(&next.game, &next.human);
        next.receipt = next.market.receipt[next.id].0;
        next.era_seen = next.game.era();
        next.welcome = false;
        next.panel = 0;
        next.say("Campaign loaded • Space to resume");
        next
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod storage {
    use super::*;
    use std::{fs, io::Read, path::PathBuf};
    fn path() -> Option<PathBuf> {
        crate::settings::settings_path().map(|p| p.with_file_name("campaign.sav"))
    }
    pub fn read() -> Result<String, &'static str> {
        let file = fs::File::open(path().ok_or(UNAVAILABLE)?).map_err(|e| {
            if e.kind() == std::io::ErrorKind::NotFound {
                "No saved campaign"
            } else {
                UNAVAILABLE
            }
        })?;
        let mut data = String::new();
        file.take(LIMIT as u64 + 1)
            .read_to_string(&mut data)
            .map_err(|_| CORRUPT)?;
        Ok(data)
    }
    pub fn write(data: &str) -> Result<(), &'static str> {
        let p = path().ok_or(FAILED)?;
        let tmp = p.with_extension("tmp");
        fs::create_dir_all(p.parent().ok_or(FAILED)?)
            .and_then(|_| fs::write(&tmp, data))
            .and_then(|_| fs::rename(tmp, p))
            .map_err(|_| FAILED)
    }
}

#[cfg(target_arch = "wasm32")]
mod storage {
    use super::*;
    #[link(wasm_import_module = "env")]
    extern "C" {
        fn front_save(ptr: *const u8, len: usize) -> i32;
        fn front_load(ptr: *mut u8, capacity: usize) -> i32;
    }
    pub fn write(data: &str) -> Result<(), &'static str> {
        if unsafe { front_save(data.as_ptr(), data.len()) } == 1 {
            Ok(())
        } else {
            Err(FAILED)
        }
    }
    pub fn read() -> Result<String, &'static str> {
        let len = unsafe { front_load(std::ptr::null_mut(), 0) };
        if len == 0 {
            return Err("No saved campaign");
        }
        if len < 0 || len as usize > LIMIT {
            return Err(UNAVAILABLE);
        }
        let mut data = vec![0; len as usize];
        if unsafe { front_load(data.as_mut_ptr(), data.len()) } != len {
            return Err(UNAVAILABLE);
        }
        String::from_utf8(data).map_err(|_| CORRUPT)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mid_campaign_round_trip() {
        let mut game = Game::desktop();
        game.difficulty = 2;
        game.eras = true;
        game.steps = HOUR / 4;
        let target = game.realms[1]
            .edge
            .iter()
            .flat_map(|&i| [i - 1, i + 1, i - W, i + W])
            .find(|&i| game.tiles[i] == 0)
            .unwrap();
        assert!(game.command(1, "attack", target, 70));
        for _ in 0..5 {
            game.desktop_tick(&[true; N + 1]);
        }
        assert!(!game.realms[1].waves.is_empty());
        assert_ne!(game.realms[1].carry, [0; 4]);
        let mut market = Exchange::default();
        market.daily(&game);
        let history = vec![vec![0.03; N + 1]];
        let data = encode(&game, &market, 3, &history, 4000, 0).unwrap();
        let mut save = decode(&data).unwrap();
        let mut restored = Game::desktop();
        save.restore(&mut restored);
        assert!(game.tiles == restored.tiles);
        assert_eq!(game.total, restored.total);
        for (r, other) in game.realms.iter().zip(&restored.realms) {
            assert_eq!(r.edge, other.edge);
        }
        assert_eq!(
            data,
            encode(
                &restored,
                &save.market,
                save.speed,
                &save.history,
                save.peak_army,
                save.taken
            )
            .unwrap()
        );
        assert!(restored.resync && restored.delta.is_empty());
        restored.desktop_tick(&[true; N + 1]);
    }

    #[test]
    fn reject_damaged_incompatible_and_out_of_bounds_saves() {
        assert!(decode("not a save").is_err());
        let mut game = Game::desktop();
        let market = Exchange::default();
        let data = encode(&game, &market, 1, &[], 0, 0).unwrap();
        assert!(decode(&data[..data.len() - 1]).is_err());
        assert!(decode(&data.replace(VERSION, "OffensiveFront/99")).is_err());
        // Even with a matching checksum, out-of-range indices must not reach load_runs or the simulation.
        game.realms[1].ports.push(TILES);
        assert!(decode(&encode(&game, &market, 1, &[], 0, 0).unwrap()).is_err());
        game.realms[1].ports.clear();
        game.tiles[0] = 1;
        assert!(decode(&encode(&game, &market, 1, &[], 0, 0).unwrap()).is_err());
    }
}

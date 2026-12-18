#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]
#[path = "../../src/game.rs"]
mod game;
mod geography {
    include!("atlas.rs");
    include!(concat!(env!("OUT_DIR"), "/geography.rs"));
}
mod access;
mod world;
#[cfg(target_arch = "wasm32")]
mod web {
    #[link(wasm_import_module = "env")]
    extern "C" {
        fn front_random(ptr: *mut u8, len: usize);
        pub fn front_frame(steps: u32, eras: bool, welcome: bool);
        pub fn room_invite() -> f64;
        pub fn room_copy();
    }
    fn random(buf: &mut [u8]) -> Result<(), getrandom::Error> {
        unsafe { front_random(buf.as_mut_ptr(), buf.len()) };
        Ok(())
    }
    getrandom::register_custom_getrandom!(random);
}
use audio::Sfx;
use game::*;
use macroquad::{camera::Camera, prelude::*};
use ui::GOLD;
use world::*;
fn conf() -> macroquad::conf::Conf {
    macroquad::conf::Conf {
        miniquad_conf: Conf {
            window_title: "Offensive Front".into(),
            window_width: 1280,
            window_height: 720,
            sample_count: 4,
            ..Default::default()
        },
        draw_call_vertex_capacity: 32000,
        draw_call_index_capacity: 32000,
        ..Default::default()
    }
}
mod audio;
mod net;
mod replay;
mod save;
mod settings;
mod trade;
mod tutorial;
mod ui;
use net::{Client, Host, PORT};
use tutorial::Action;
const CHAT: usize = 9;
const RESIGN: usize = 10;
const ACCESS: usize = 11;
const KEYS: usize = 12;
struct App {
    draft: String,
    muted: [bool; N + 1],
    last_chat: u64,
    resignations: u16,
    chat_target: usize,
    game: Game,
    market: trade::Exchange,
    playback: Option<replay::Playback>,
    #[cfg(not(target_arch = "wasm32"))]
    library: Option<(Vec<std::path::PathBuf>, usize)>,
    receipt: usize,
    partner: usize,
    welcome: bool,
    tutorial: tutorial::Tutorial,
    load_requested: bool,
    preset: usize,
    seed: String,
    editing_seed: bool,
    highlight: Option<(usize, usize, f64)>,
    id: usize,
    host: Option<Host>,
    client: Option<Client>,
    recovery: Option<(String, net::Recovery)>,
    human: Vec<bool>,
    addr: String,
    paused: bool,
    speed: usize,
    era_seen: usize,
    force: usize,
    panel: usize,
    capture: Option<usize>,
    binding_note: String,
    notice: String,
    until: f64,
    focus: Vec3,
    yaw: f32,
    tilt: f32,
    distance: f32,
    full: bool,
    quit: bool,
    ground: Heights,
    mini: Texture2D,
    drag: Option<Vec2>,
    moved: bool,
    hover: Option<usize>,
    labels: Vec<Option<Label>>,
    feed: Vec<(String, f64, Color)>,
    areas: Vec<i64>,
    threats: u16,
    pacts: u16,
    betrayals: [[u64; N + 1]; N + 1],
    /// Rendered camera, easing toward focus/distance/yaw/tilt.
    view: (Vec3, f32, f32, f32),
    /// Territory share of every realm, sampled every five days.
    history: Vec<Vec<f32>>,
    peak_army: i64,
    taken: usize,
    /// Hostile fleets already announced, by (realm, launch tick).
    sighted: std::collections::HashSet<(usize, u64)>,
    /// Our own fleets at sea: (launch tick, beach tile).
    sailing: Vec<(u64, usize)>,
    /// Cached land reachability for the hover card: (owner, island, tick bucket, reachable).
    reach: (usize, usize, u64, bool),
    /// Fraction of the next simulation tick already elapsed, for smooth ships.
    lerp: f32,
    /// What the next map click places instead of attacking.
    placing: Option<Place>,
    road: Vec<usize>,
    /// Trade panel tab: routes, market, diplomacy.
    tab: usize,
    /// Cached trade-route preview: (partner, tick bucket, planned path and whether it sails).
    plan: (usize, u64, Option<(Vec<usize>, bool)>),
    /// Formations marching on every front.
    armies: Vec<Army>,
    /// Ship-loss counters, trade partners and prizes seen at the last refresh.
    naval_seen: ([u32; 3], u32, Vec<usize>),
}
#[derive(Clone, Copy, PartialEq)]
pub enum Place {
    Fort,
    Port,
    Warship,
    Route,
    Road,
}
impl Place {
    fn prompt(self) -> &'static str {
        match self {
            Place::Fort => "Click your territory to raise a fort  •  Esc cancels",
            Place::Port => "Click your coastline to build a port  •  Esc cancels",
            Place::Warship => "Click open water to station a new warship  •  Esc cancels",
            Place::Road => "Draw from your land to a partner • Backspace undoes • Esc cancels",
            Place::Route => "Click a partner's land to open a trade route  •  Esc cancels",
        }
    }
}
fn mini(g: &Game) -> Vec<u8> {
    let mut pixels = Vec::with_capacity(240 * 150 * 4);
    let borders = access::current().borders;
    for z in 0..150 {
        for x in 0..240 {
            let tile = z * (H / 150) * W + x * (W / 240);
            let id = g.tiles[tile];
            let c = if id == 255 || id == 0 {
                // Shade the strategic chart by coast, not just ownership.
                let sea = id == 255;
                let coast = [
                    tile.saturating_sub(40),
                    tile + 40,
                    tile.saturating_sub(W * 40),
                    tile + W * 40,
                ]
                .iter()
                .any(|&i| (g.tiles[i] == 255) != sea);
                match (sea, coast) {
                    (true, true) => rgb(0x33778b),
                    (true, false) => rgb(0x153c58),
                    (false, true) => rgb(0xf0d79a),
                    _ => rgb(0xb1b480),
                }
            } else if borders
                && ((x > 0 && g.tiles[tile - W / 240] != id)
                    || (z > 0 && g.tiles[tile - W * (H / 150)] != id))
            {
                WHITE
            } else {
                team(id as usize)
            };
            let rgba: [u8; 4] = c.into();
            pixels.extend_from_slice(&rgba)
        }
    }
    pixels
}
impl App {
    fn new() -> Self {
        select_map(MapChoice::default());
        let mut game = Game::desktop();
        if let Some(level @ 0..=2) = settings::get("difficulty") {
            game.difficulty = level;
        }
        game.eras = settings::flag("eras", game.eras);
        Self::with_game(game)
    }
    fn with_game(game: Game) -> Self {
        let mut human = vec![false; N + 1];
        human[1] = true;
        let mini = Texture2D::from_rgba8(240, 150, &mini(&game));
        let mut market = trade::Exchange::default();
        market.recording = Some(replay::Replay::new(&game));
        market.daily(&game);
        Self {
            game,
            market,
            playback: None,
            #[cfg(not(target_arch = "wasm32"))]
            library: None,
            draft: String::new(),
            muted: [false; N + 1],
            last_chat: 0,
            resignations: 0,
            chat_target: 2,
            receipt: 0,
            partner: 2,
            welcome: true,
            tutorial: tutorial::Tutorial::load(),
            load_requested: false,
            preset: 0,
            seed: "1".into(),
            editing_seed: false,
            highlight: None,
            id: 1,
            host: None,
            client: None,
            recovery: None,
            human,
            addr: settings::get::<String>("room_code")
                .filter(|code| {
                    code.len() == 12
                        && !code.starts_with('0')
                        && code.bytes().all(|b| b.is_ascii_digit())
                })
                .unwrap_or_default(),
            paused: true,
            speed: settings::get("speed")
                .filter(|s| matches!(s, 1 | 3 | 6))
                .unwrap_or(1),
            era_seen: 0,
            force: 35,
            panel: 7,
            capture: None,
            binding_note: String::new(),
            notice: String::new(),
            until: 0.,
            focus: coord(atlas().capitals[0]),
            yaw: 0.,
            tilt: 0.72,
            distance: 235.,
            full: false,
            quit: false,
            ground: Heights::default(),
            mini,
            drag: None,
            moved: false,
            hover: None,
            labels: vec![None; N + 1],
            feed: vec![],
            areas: vec![],
            threats: 0,
            pacts: 0,
            betrayals: Default::default(),
            view: (coord(atlas().capitals[0]), 235., 0., 0.72),
            history: vec![],
            peak_army: 0,
            taken: 0,
            sighted: Default::default(),
            sailing: vec![],
            reach: (usize::MAX, 0, 0, true),
            lerp: 0.,
            placing: None,
            road: vec![],
            tab: 0,
            plan: (0, u64::MAX, None),
            armies: vec![],
            naval_seen: ([0; 3], 0, vec![]),
        }
    }
    fn record(&mut self) {
        let day = self.game.steps / 20;
        if self.history.len() as u64 <= day / 5 && self.game.total > 0 {
            let total = self.game.total as f32;
            self.history.push(
                self.game
                    .realms
                    .iter()
                    .map(|r| r.area as f32 / total)
                    .collect(),
            );
        }
        self.peak_army = self.peak_army.max(self.game.realms[self.id].army);
    }
    fn log(&mut self, msg: String, c: Color) {
        self.feed.push((msg, get_time() + 9., c));
        if self.feed.len() > 6 {
            self.feed.remove(0);
        }
    }
    /// Turn world changes into a short chronicle: falls, invasions and pacts.
    fn chronicle(&mut self) {
        for i in 0..self.market.chat.len() {
            let line = &self.market.chat[i];
            if line.seq > self.last_chat {
                self.last_chat = line.seq;
                if !self.muted[line.sender] {
                    self.log(
                        format!("{}: {}", NAMES[line.sender], line.text),
                        team(line.sender),
                    );
                }
            }
        }
        if self.spectating()
            && !self.areas.is_empty()
            && self.areas[self.id] > 0
            && !self.game.realms[self.id].resigned
        {
            self.enter(0);
        }
        if self.era_seen != self.game.era() {
            self.era_seen = self.game.era();
            let (name, tech) = ERAS[self.era_seen];
            self.log(format!("{name} era  •  {tech}"), GOLD);
            audio::play(Sfx::Discovery);
        }
        let g = &self.game;
        let areas: Vec<i64> = g.realms.iter().map(|r| r.area).collect();
        let mut threats = 0u16;
        for (id, r) in g.realms.iter().enumerate().skip(1) {
            if r.waves.iter().any(|o| o.enemy == self.id) && r.area > 0 {
                threats |= 1 << id
            }
        }
        let pacts = g.realms[self.id].allies;
        let sailing: Vec<(u64, usize)> = g.realms[self.id]
            .fleets
            .iter()
            .map(|f| (f.launched, *f.route.last().unwrap_or(&0)))
            .collect();
        if self.areas.len() == areas.len() {
            let mut out = vec![];
            for (victim, r) in g.realms.iter().enumerate().skip(1) {
                for (actor, m) in r.relations.iter().enumerate().skip(1) {
                    if m.betrayed_until > self.betrayals[victim][actor]
                        && m.betrayed_until > g.steps
                    {
                        out.push((
                            format!("{} betrayed {}", NAMES[actor], NAMES[victim]),
                            rgb(0xff6a5a),
                            Some(Sfx::Alarm),
                        ));
                    }
                }
            }
            for (launched, beach) in &self.sailing {
                if !sailing.iter().any(|s| s.0 == *launched) && self.game.realms[self.id].area > 0 {
                    out.push(if g.tiles[*beach] as usize == self.id {
                        (
                            "Your troops stormed the beach".to_string(),
                            GOLD,
                            Some(Sfx::March),
                        )
                    } else {
                        (
                            "Your landing was repelled".to_string(),
                            rgb(0xff6a5a),
                            Some(Sfx::Alarm),
                        )
                    })
                }
            }
            let me = &g.realms[self.id];
            let (losses, prizes, partners) = &self.naval_seen;
            for (k, what) in [
                "A transport fleet was sunk at sea",
                "A warship was lost in battle",
                "A merchant ship was plundered",
            ]
            .iter()
            .enumerate()
            {
                if me.losses[k] > losses[k] {
                    out.push((what.to_string(), rgb(0xff6a5a), Some(Sfx::Cannon)))
                }
            }
            if me.prizes.0 > *prizes {
                out.push((
                    "Your warships sank an enemy ship".into(),
                    GOLD,
                    Some(Sfx::Cannon),
                ))
            }
            for &p in partners {
                if !me.routes.iter().any(|r| r.partner == p) && g.realms[p].area > 0 {
                    out.push((
                        format!("Trade route to {} closed", NAMES[p]),
                        rgb(0xd9e9ed),
                        None,
                    ))
                }
            }
            for (id, r) in g.realms.iter().enumerate().skip(1) {
                for f in &r.fleets {
                    let beach = *f.route.last().unwrap_or(&0);
                    if id != self.id
                        && (g.tiles[beach] as usize == self.id
                            || g.tiles[f.target] as usize == self.id)
                        && self.sighted.insert((id, f.launched))
                    {
                        out.push((
                            format!("{} fleet sighted • {} troops", NAMES[id], f.troops),
                            rgb(0xff6a5a),
                            Some(Sfx::Alarm),
                        ))
                    }
                }
            }
            // Spectators follow world events, not their successor's personal alerts.
            if me.spectating() {
                out.clear();
            }
            for id in 1..areas.len() {
                if g.realms[id].resigned && self.resignations & (1 << id) == 0 {
                    self.resignations |= 1 << id;
                    out.push((
                        format!("{} resigned • AI takes over", NAMES[id]),
                        team(id),
                        None,
                    ));
                }
                if self.areas[id] > 0 && areas[id] == 0 {
                    let by = g.tiles[atlas().capitals[id - 1]] as usize;
                    let (msg, c, sound) = if id == self.id && !me.resigned {
                        (
                            format!("Your capital fell to {}", NAMES[by]),
                            rgb(0xff6a5a),
                            Sfx::Defeat,
                        )
                    } else if by == self.id && !me.resigned {
                        (format!("You conquered {}", NAMES[id]), GOLD, Sfx::Victory)
                    } else {
                        (
                            format!("{} fell to {}", NAMES[id], NAMES[by]),
                            rgb(0xd9e9ed),
                            Sfx::Fall,
                        )
                    };
                    out.push((msg, c, Some(sound)))
                }
                if me.spectating() {
                    continue;
                }
                if threats & !self.threats & (1 << id) != 0 {
                    out.push((
                        format!("{} is invading you", NAMES[id]),
                        rgb(0xff6a5a),
                        Some(Sfx::Alarm),
                    ))
                }
                if pacts & !self.pacts & (1 << id) != 0 {
                    out.push((
                        format!("Alliance formed with {}", NAMES[id]),
                        GOLD,
                        Some(Sfx::Coin),
                    ))
                }
                if self.pacts & !pacts & (1 << id) != 0 {
                    out.push((
                        format!("Alliance with {} ended", NAMES[id]),
                        rgb(0xd9e9ed),
                        None,
                    ))
                }
            }
            for (m, c, sound) in out {
                if matches!(sound, Some(Sfx::Victory)) {
                    self.taken += 1
                }
                if let Some(x) = sound {
                    audio::play(x)
                }
                self.log(m, c)
            }
        }
        let me = &self.game.realms[self.id];
        self.naval_seen = (
            me.losses,
            me.prizes.0,
            me.routes.iter().map(|r| r.partner).collect(),
        );
        for (i, r) in self.game.realms.iter().enumerate() {
            self.betrayals[i] = r.relations.map(|m| m.betrayed_until);
        }
        self.areas = areas;
        self.sailing = sailing;
        self.threats = threats;
        self.pacts = pacts
    }
    fn spectating(&self) -> bool {
        self.game.realms[self.id].spectating()
    }
    /// Replay playback or a resigned/eliminated player: no orders, all realms visible.
    fn watching(&self) -> bool {
        self.playback.is_some() || self.spectating()
    }
    fn multiplayer(&self) -> bool {
        self.host.is_some() || self.client.is_some()
    }
    fn send_chat(&mut self, text: &str) {
        if !text.trim().is_empty() {
            self.order(&format!("chat:{text}"), 0, 0);
            self.draft.clear();
            self.enter(0);
        }
    }
    fn enter(&mut self, p: usize) {
        self.panel = p;
        while get_char_pressed().is_some() {}
    }
    fn say(&mut self, msg: &str) {
        self.notice = msg.into();
        self.until = get_time() + 2.8
    }
    fn built(&mut self, kind: usize) {
        audio::play(Sfx::Build);
        let n = self.game.realms[self.id].build[kind] as usize - 1;
        self.highlight = Some((kind, n, get_time() + 4.));
        self.panel = 0;
        self.home();
        self.distance = 174.;
        let offset = building_pos(self.id, kind, n) - coord(atlas().capitals[self.id - 1]);
        self.yaw = offset.x.atan2(offset.z) - 0.68;
        self.focus += offset * 0.22;
        self.say(&format!(
            "{} built • {} for regional view",
            ["Farm", "Town", "Market", "Barracks"][kind],
            access::current().hint(KeyCode::H)
        ))
    }
    fn choice(&self) -> MapChoice {
        let n = self.seed.parse().unwrap_or(0);
        match self.preset {
            1 => MapChoice::Archipelago(n),
            2 => MapChoice::Continents(n),
            3 => MapChoice::Pangaea(n),
            _ => MapChoice::ShatteredIsles,
        }
    }
    fn start_campaign(&mut self) {
        if self.welcome && self.choice() != atlas().choice {
            let (eras, difficulty) = (self.game.eras, self.game.difficulty);
            select_map(self.choice());
            self.game.tiles = Vec::new();
            self.game = Game::desktop();
            self.game.eras = eras;
            self.game.difficulty = difficulty;
            self.market.recording = Some(replay::Replay::new(&self.game));
            self.home();
        }
        self.welcome = false;
    }
    fn host(&mut self, online: bool) {
        #[cfg(target_arch = "wasm32")]
        let connection = Host::bind(PORT);
        #[cfg(not(target_arch = "wasm32"))]
        let connection = if online {
            Host::online()
        } else {
            Host::bind(PORT)
        };
        match connection {
            Ok(h) => {
                self.recovery = None;
                self.start_campaign();
                self.host = Some(h);
                self.tutorial.multiplayer();
                self.paused = true;
            }
            Err(_) => self.say(if online {
                "Cannot open room"
            } else {
                "TCP port 5175 is already in use"
            }),
        }
    }
    // A lost data channel alone does not prove the host is gone. Let the
    // nominated guest confirm before asking PeerJS for the same exclusive ID.
    fn recover(&mut self) {
        if let Some((code, _)) = &self.recovery {
            match Host::reopen(code.clone()) {
                Ok(h) => {
                    self.host = Some(h);
                    self.paused = true;
                }
                Err(_) => self.say("Cannot reopen room. Try again."),
            }
        }
    }
    fn join(&mut self) {
        #[cfg(not(target_arch = "wasm32"))]
        let connection = if self.addr.contains('.') {
            let Ok(ip) = self.addr.parse::<std::net::Ipv4Addr>() else {
                return self.say("Enter an IPv4 address or a room code");
            };
            Client::connect((ip, PORT).into())
        } else {
            Client::join_room(&self.addr)
        };
        #[cfg(target_arch = "wasm32")]
        let connection = Client::join_room(&self.addr);
        match connection {
            Ok(c) => {
                if !self.addr.contains('.') {
                    settings::set("room_code", &self.addr);
                }
                self.client = Some(c);
                self.tutorial.multiplayer();
                self.welcome = false;
                self.paused = true;
                self.panel = 4;
                self.say("Connecting to host...")
            }
            Err(_) => self.say(if self.addr.contains('.') {
                "Cannot reach LAN host on port 5175"
            } else {
                "Enter the 12-digit room code"
            }),
        }
    }
    fn toggle(&mut self) {
        if self.playback.as_ref().is_some_and(|p| !p.status.is_empty()) {
            return;
        }
        if self.client.is_none() {
            self.paused = !self.paused;
            if !self.paused {
                self.tutorial.record(Action::Play);
            }
        } else {
            self.say("Only the host can pause")
        }
    }
    fn faster(&mut self) {
        if self.client.is_none() {
            self.speed = match self.speed {
                1 => 3,
                3 => 6,
                6 if self.playback.is_some() => 16,
                _ => 1,
            };
            if self.playback.is_none() {
                settings::set("speed", self.speed);
            }
        } else {
            self.say("Only the host can change speed")
        }
    }
    fn order(&mut self, key: &str, a: usize, b: usize) {
        if self.watching() {
            return;
        }
        if let Some(c) = &self.client {
            if key == "attack" {
                audio::play(Sfx::March)
            }
            if key.starts_with("road:") || matches!(key, "fort" | "port" | "warship" | "route") {
                self.placing = None
            }
            c.order(key, a, b);
            return;
        }
        if self.game.winner != 0 {
            return;
        }
        let fleets = self.game.realms[self.id].fleets.len();
        if self
            .market
            .command(&mut self.game, &self.human, self.id, key, a, b)
        {
            match key {
                "attack" if self.game.tiles[a] == 0 => self.tutorial.record(Action::Expand),
                "attack" => self.tutorial.record(Action::Attack),
                "build" | "fort" | "port" | "warship" => self.tutorial.record(Action::Construct),
                _ => {}
            }
            if let Some(f) = self.game.realms[self.id].fleets.get(fleets) {
                let msg = format!(
                    "{} troops set sail • {} tiles to the beach",
                    f.troops, f.length as i64
                );
                self.say(&msg);
            }
            if key == "attack" {
                audio::play(Sfx::March);
                self.paused = false;
                self.until = 0.
            }
            if key == "build" {
                self.built(a)
            }
            if key == "fort" {
                audio::play(Sfx::Build);
                self.placing = None;
                self.say("Fort raised  •  attackers pay 2.5× within its ring")
            }
            if key == "port" {
                audio::play(Sfx::Build);
                self.placing = None;
                self.say("Port built  •  open sea routes from the Trade panel")
            }
            if key == "warship" {
                audio::play(Sfx::Build);
                self.placing = None;
                self.say("Warship launched  •  click water to move your nearest warship")
            }
            if key == "station" {
                self.say("Warship under way")
            }
            if key == "route" || key.starts_with("road:") {
                audio::play(Sfx::Coin);
                self.placing = None;
                let r = self.game.realms[self.id].routes.last().unwrap();
                let msg = format!(
                    "{} route to {} opened  •  {} gold per delivery",
                    if r.sea { "Sea" } else { "Overland" },
                    NAMES[r.partner],
                    r.cargo(self.game.realms[self.id].build[2])
                );
                self.say(&msg)
            }
            if key == "close" {
                self.say("Trade route closed")
            }
            if key == "recall" {
                self.say(if a == 0 {
                    "All fronts recalled"
                } else {
                    "Front recalled"
                })
            }
            if key == "sell" || key == "buy" {
                audio::play(Sfx::Coin);
            }
        } else if key == "port" {
            let me = &self.game.realms[self.id];
            self.say(if self.game.tiles[a] as usize != self.id {
                "Ports stand on your own coast"
            } else if atlas().map[a - 1] != 255
                && atlas().map[a + 1] != 255
                && atlas().map[a - W] != 255
                && atlas().map[a + W] != 255
            {
                "Ports must touch the sea"
            } else if me.gold < me.port_price() {
                "Not enough gold for a port"
            } else if me.ports.len() >= MAX_PORTS {
                "Port limit reached"
            } else {
                "Too close to another of your ports"
            })
        } else if key == "warship" {
            let me = &self.game.realms[self.id];
            self.say(if me.ports.is_empty() {
                "Build a port first"
            } else if me.gold < me.warship_price() {
                "Not enough gold for a warship"
            } else if me.warships.len() >= MAX_WARSHIPS {
                "Warship limit reached"
            } else {
                "Your ports cannot reach that water"
            })
        } else if key == "station" {
            self.say("No warship can reach that water")
        } else if key.starts_with("road:") {
            self.say("Check gold, route capacity and peace with this partner")
        } else if key == "route" {
            let partner = self.game.tiles[a] as usize;
            let me = &self.game.realms[self.id];
            self.say(if partner == 0 || partner == self.id {
                "Click another realm's land"
            } else if self.game.at_war(self.id, partner) {
                "No trade while at war"
            } else if me.routes.iter().any(|r| r.partner == partner) {
                "You already trade with them"
            } else if me.routes.len() >= me.route_capacity() {
                "Route limit reached  •  each port adds two"
            } else {
                "No route  •  both sides need ports, or share an island"
            })
        } else if key == "fort" {
            let me = &self.game.realms[self.id];
            self.say(if self.game.tiles[a] as usize != self.id {
                "Forts stand on your own land"
            } else if me.gold < me.fort_price() {
                "Not enough gold for a fort"
            } else if me.forts.len() >= MAX_FORTS {
                "Fort limit reached"
            } else {
                "Too close to another of your forts"
            })
        } else if key == "attack"
            && a < TILES
            && atlas().map[a] != 255
            && !self.game.by_land(self.id, a)
        {
            self.say(if fleets >= MAX_FLEETS {
                "All three fleets are at sea"
            } else if self.game.voyage(self.id, a).is_none() {
                "No sea route • expand to a coast to launch ships"
            } else {
                "Not enough free troops to sail"
            })
        } else if key == "attack" && self.game.realms[self.id].waves.len() >= MAX_FRONTS {
            self.say("All six fronts are busy • recall one first")
        } else {
            self.say("Check your border, troop count and supplies")
        }
    }
    fn draw_road(&mut self, i: usize, finish: bool) {
        let owner = self.game.tiles[i] as usize;
        if let Some(&last) = self.road.last() {
            if !road_segment(last, i) {
                if finish {
                    self.say("Roads cannot cross the sea")
                }
                return;
            }
            if finish && owner != 0 && owner != self.id {
                let mut points = self.road.clone();
                if last != i {
                    points.push(i)
                }
                let key = format!("road:{}", serde_json::to_string(&points).unwrap());
                self.order(&key, i, 0);
                return;
            }
            if last == i || (!finish && coord(last).distance(coord(i)) < 14.) {
                return;
            }
        } else if owner != self.id {
            if finish {
                self.say("Start on your own land")
            }
            return;
        }
        if self.road.len() < ROAD_LIMIT - 1 {
            self.road.push(i)
        } else {
            self.say("Waypoint limit • finish on partner land")
        }
    }
    pub fn place(&mut self, mode: Place) {
        self.road.clear();
        if self.placing == Some(mode) {
            self.placing = None;
            self.say("Placement cancelled");
        } else {
            self.placing = Some(mode);
            self.panel = 0;
            self.say(mode.prompt())
        }
    }
    /// Move each front's formation toward where that front is gaining ground.
    fn march(&mut self) {
        let g = &self.game;
        let mut recent: Vec<Vec<usize>> = vec![vec![]; N + 1];
        for &code in &g.delta {
            if code % 16 <= N {
                recent[code % 16].push(code / 16)
            }
        }
        for army in &mut self.armies {
            army.seen = false
        }
        for (id, r) in g.realms.iter().enumerate().skip(1) {
            for w in &r.waves {
                let island = g.island(w.target);
                let target = coord(w.target);
                let mut near: Vec<usize> = recent[id]
                    .iter()
                    .copied()
                    .filter(|&i| g.island(i) == island)
                    .collect();
                let goal = if near.is_empty() {
                    None
                } else {
                    near.sort_by(|&p, &q| {
                        coord(p)
                            .distance(target)
                            .total_cmp(&coord(q).distance(target))
                    });
                    near.truncate(8);
                    Some(near.iter().map(|&i| coord(i)).sum::<Vec3>() / near.len() as f32)
                };
                if let Some(army) = self
                    .armies
                    .iter_mut()
                    .find(|x| x.owner == id && x.enemy == w.enemy && x.island == island)
                {
                    army.seen = true;
                    army.troops = w.budget;
                    army.target = target;
                    if let Some(goal) = goal {
                        army.goal = goal
                    }
                } else {
                    let home = self.labels[id].map_or(coord(atlas().capitals[id - 1]), |l| l.at);
                    let start = if g.island(tile(home)) == island {
                        home
                    } else {
                        goal.unwrap_or(target)
                    };
                    self.armies.push(Army {
                        owner: id,
                        enemy: w.enemy,
                        island,
                        pos: vec3(start.x, 0., start.z),
                        goal: goal.unwrap_or(start.lerp(target, 0.3)),
                        target,
                        troops: w.budget,
                        seen: true,
                    })
                }
            }
        }
        self.armies.retain(|x| x.seen);
        for army in &mut self.armies {
            let gap = army.goal - army.pos;
            let step = (gap.length() * 0.1).clamp(0., 7.);
            army.pos += gap.normalize_or_zero() * step.min(gap.length());
        }
    }
    fn home(&mut self) {
        self.focus = coord(atlas().capitals[self.id - 1]);
        self.distance = 235.;
        self.yaw = 0.;
        self.tilt = 0.72
    }
    fn network(&mut self) {
        if self.host.as_ref().is_some_and(|h| h.status() < 0) {
            self.host = None;
            self.human.fill(false);
            self.human[self.id] = true;
            self.paused = true;
            self.enter(4);
            self.say("Room busy or unavailable. Retry or rejoin.");
        }
        if let Some(h) = &mut self.host {
            if h.status() == 1 {
                if let Some((_, seats)) = self.recovery.take() {
                    h.restore(seats);
                }
            }
            if h.poll(&mut self.game, &mut self.human, &mut self.market) {
                self.say(net::MISMATCH);
            }
        }
        while let Some(c) = &self.client {
            match c.receive() {
                Ok(Some(s)) => {
                    self.recovery = s
                        .recovery
                        .filter(|_| !self.addr.contains('.'))
                        .map(|r| (self.addr.clone(), r));
                    if s.fresh {
                        self.game.tiles = Vec::new();
                        self.game = Game::desktop();
                        self.armies.clear();
                        self.road.clear();
                        self.history.clear();
                        self.placing = None;
                        self.reach.0 = usize::MAX;
                        self.plan = (0, u64::MAX, None);
                        self.panel = 0;
                        self.id = s.seat;
                        self.chat_target = 1;
                        self.feed.clear();
                        self.resignations = 0;
                        self.last_chat = s.market.chat.last().map_or(0, |m| m.seq);
                        self.areas.clear();
                        self.sighted.clear();
                        self.home();
                        self.say(&format!("Joined {}", s.map.label()))
                    }
                    let old = self.game.realms[self.id].build;
                    let forts = self.game.realms[self.id].forts.len();
                    let recording = if s.winner != 0 && self.game.winner != 0 {
                        self.market.recording.take()
                    } else if s.winner != 0 {
                        s.replay
                    } else {
                        None
                    };
                    self.market = s.market;
                    self.market.recording = recording;
                    self.game.difficulty = s.difficulty;
                    self.game.eras = s.eras;
                    let previous = std::mem::replace(&mut self.game.realms, s.realms);
                    for (r, old) in self.game.realms.iter_mut().zip(previous) {
                        r.edge = old.edge;
                    }
                    if !s.fresh && !self.spectating() {
                        if self.game.realms[self.id].forts.len() > forts {
                            audio::play(Sfx::Build);
                            self.say("Fort raised")
                        }
                        for k in 0..4 {
                            if old[k] < self.game.realms[self.id].build[k] {
                                self.built(k)
                            }
                        }
                    }
                    self.human = s.humans;
                    self.game.steps = s.steps;
                    self.game.winner = s.winner;
                    self.paused = s.paused;
                    self.speed = s.speed;
                    if let Some(runs) = s.runs {
                        self.game.resync = true;
                        self.game.load_runs(&runs);
                    }
                    for n in s.tiles {
                        self.game.apply_remote(n);
                        self.game.delta.push(n)
                    }
                    if s.rejected {
                        self.say("Order rejected by host")
                    }
                }
                Ok(None) => break,
                Err(message) => {
                    self.client = None;
                    if self.recovery.is_some() {
                        self.human.fill(false);
                        self.human[self.id] = true;
                        self.paused = true;
                    } else {
                        let addr = self.addr.clone();
                        self.game.tiles = Vec::new();
                        *self = Self::new();
                        self.addr = addr;
                    }
                    self.enter(4);
                    if message == net::MISMATCH || message.starts_with("Invalid") {
                        self.say(message);
                    } else {
                        self.say("Disconnected. Rejoin to reclaim your nation.");
                    }
                    break;
                }
            }
        }
    }
    fn camera(&mut self, dt: f32) -> Camera3D {
        if self.watching() {
            self.placing = None;
            self.highlight = None;
            if matches!(self.panel, 1 | 2 | 8) {
                self.enter(0);
            }
        }
        let typing = self.panel == CHAT;
        if typing && !self.spectating() {
            if is_key_pressed(KeyCode::Backspace) {
                self.draft.pop();
            }
            while let Some(c) = get_char_pressed() {
                if self.draft.len() < trade::CHAT_LIMIT && trade::chat_char(c) {
                    self.draft.push(c);
                }
            }
            if is_key_pressed(KeyCode::Enter) {
                let text = std::mem::take(&mut self.draft);
                self.send_chat(&text);
            }
        } else if self.panel == 0 && self.multiplayer() && is_key_pressed(KeyCode::Enter) {
            self.enter(CHAT);
        }
        if matches!(self.panel, ACCESS | KEYS) && is_key_pressed(KeyCode::Escape) {
            if self.capture.take().is_none() {
                self.enter(3);
            }
            self.binding_note.clear();
        } else if is_key_pressed(KeyCode::Escape) && self.playback.is_some() {
            self.toggle();
        } else if is_key_pressed(KeyCode::Escape) && self.panel == 0 && self.placing.is_some() {
            self.placing = None;
            self.say("Placement cancelled");
        } else if is_key_pressed(KeyCode::Escape) {
            self.enter(if self.welcome {
                7
            } else if self.panel == 0 {
                3
            } else {
                0
            })
        }
        if self.capture.is_none() && is_key_pressed(KeyCode::F11) {
            self.full = !self.full;
            set_fullscreen(self.full)
        }
        if self.panel == 4 && self.client.is_none() && self.host.is_none() {
            #[cfg(not(target_arch = "wasm32"))]
            if (is_key_down(KeyCode::LeftControl) || is_key_down(KeyCode::RightControl))
                && is_key_pressed(KeyCode::V)
            {
                if let Some(input) = macroquad::miniquad::window::clipboard_get() {
                    let value = input.trim().split("#join=").last().unwrap_or("");
                    if value.len() <= 15 && value.chars().all(|c| c.is_ascii_digit() || c == '.') {
                        self.addr = value.into()
                    }
                }
            }
            if is_key_pressed(KeyCode::Backspace) {
                self.addr.pop();
            }
            while let Some(c) = get_char_pressed() {
                if self.addr.len() < (if cfg!(target_arch = "wasm32") { 12 } else { 15 })
                    && (c.is_ascii_digit() || (!cfg!(target_arch = "wasm32") && c == '.'))
                {
                    self.addr.push(c)
                }
            }
        }
        if self.panel == 7 {
            self.yaw += dt * 0.038;
            let angle = Quat::from_rotation_y(self.yaw - 0.63);
            let focus = coord(atlas().capitals[0]) + Vec3::Y * 12. - angle * Vec3::X * 16.;
            return Camera3D {
                position: focus + angle * vec3(0., 16., 69.),
                target: focus,
                up: Vec3::Y,
                fovy: 0.65,
                z_near: 1.,
                z_far: 50000.,
                ..Default::default()
            };
        }
        if !typing && (self.panel < 3 || self.panel == 8) {
            let keys = access::current();
            if !self.watching() && is_key_pressed(keys.key(KeyCode::Key4)) {
                self.panel = 8
            }
            let axis = |a, b| is_key_down(a) as i32 as f32 - is_key_down(b) as i32 as f32;
            self.yaw += axis(keys.key(KeyCode::E), keys.key(KeyCode::Q)) * dt * 1.35;
            self.tilt = (self.tilt + axis(keys.key(KeyCode::T), keys.key(KeyCode::G)) * dt)
                .clamp(0.04, 1.52);
            let wheel = mouse_wheel().1.clamp(-2., 2.);
            if is_key_down(KeyCode::LeftShift) || is_key_down(KeyCode::RightShift) {
                if wheel != 0. {
                    self.force =
                        (self.force as i32 + wheel.signum() as i32 * 5).clamp(5, 95) as usize
                }
            } else {
                let next = (self.distance * (-wheel * 0.14).exp()).clamp(26., 21000.);
                // Zoom toward the point under the cursor, like a map app.
                if let Some(i) = self.hover.filter(|_| wheel != 0.) {
                    let p = coord(i);
                    self.focus += (p - self.focus) * (1. - next / self.distance) * 0.85;
                }
                self.distance = next;
            }
            if is_key_pressed(KeyCode::LeftBracket) {
                self.force = self.force.saturating_sub(5).max(5)
            }
            if is_key_pressed(KeyCode::RightBracket) {
                self.force = (self.force + 5).min(95)
            }
            let rot = Quat::from_rotation_y(self.yaw);
            self.focus +=
                rot * vec3(
                    axis(keys.key(KeyCode::D), keys.key(KeyCode::A)),
                    0.,
                    axis(keys.key(KeyCode::S), keys.key(KeyCode::W)),
                ) * dt
                    * self.distance
                    * 0.55;
            let m = Vec2::from(mouse_position());
            if self.placing == Some(Place::Road) && is_key_pressed(KeyCode::Backspace) {
                self.road.pop();
            }
            if (is_mouse_button_pressed(MouseButton::Left) && self.placing != Some(Place::Road))
                || is_mouse_button_pressed(MouseButton::Right)
            {
                self.moved = false;
                self.drag = if m.y > screen_height() * 0.12
                    && m.y < screen_height() * 0.79
                    && self.panel == 0
                {
                    Some(m)
                } else {
                    None
                }
            }
            if let Some(prev) = self.drag {
                let d = prev - m;
                if d.length() > 3. || self.moved {
                    self.moved = true;
                    self.focus +=
                        rot * vec3(d.x, 0., d.y / self.tilt.sin().max(0.34)) * self.distance * 0.66
                            / screen_height();
                    self.drag = Some(m)
                }
                if !is_mouse_button_down(MouseButton::Left)
                    && !is_mouse_button_down(MouseButton::Right)
                {
                    self.drag = None
                }
            }
            self.focus.x = self.focus.x.clamp(0., W as f32);
            self.focus.z = self.focus.z.clamp(0., H as f32);
            if is_key_pressed(keys.key(KeyCode::H)) {
                self.tutorial.record(Action::Navigate);
                self.home()
            }
            if is_key_pressed(KeyCode::M) {
                let on = !audio::MUSIC.load(std::sync::atomic::Ordering::Relaxed);
                audio::MUSIC.store(on, std::sync::atomic::Ordering::Relaxed);
                audio::save();
                self.say(if on { "Music on" } else { "Music off" })
            }
            if is_key_pressed(keys.key(KeyCode::Space)) {
                self.toggle()
            }
            if is_key_pressed(keys.key(KeyCode::Tab)) {
                self.faster()
            }
            if is_key_pressed(keys.key(KeyCode::R)) {
                self.order("recall", 0, 0)
            }
            for (key, mode) in [
                (keys.key(KeyCode::F), Place::Fort),
                (keys.key(KeyCode::P), Place::Port),
                (keys.key(KeyCode::N), Place::Warship),
                (keys.key(KeyCode::Y), Place::Route),
                (keys.key(KeyCode::B), Place::Road),
            ] {
                if self.playback.is_none()
                    && is_key_pressed(key)
                    && self.game.realms[self.id].area > 0
                {
                    self.place(mode)
                }
            }
            for (i, key) in [
                keys.key(KeyCode::Key1),
                keys.key(KeyCode::Key2),
                keys.key(KeyCode::Key3),
            ]
            .iter()
            .enumerate()
            {
                if !self.watching() && is_key_pressed(*key) {
                    self.panel = i
                }
            }
        }
        // Ease the rendered camera toward the requested one: smooth zoom and fly-to jumps.
        let k = 1. - (-dt * 11.).exp();
        let (f, d, y, t) = &mut self.view;
        let far = f.distance(self.focus) > 900.;
        *f = f.lerp(self.focus, if far { k * 0.6 } else { k });
        *d += (self.distance - *d) * k;
        *y += (self.yaw - *y) * k;
        *t += (self.tilt - *t) * k;
        let (mut f, d, y, t) = self.view;
        let close = ((160. - d) / 100.).clamp(0., 1.);
        f.y += close * (self.ground[tile(f)] + 6.);
        let mut position = f + Quat::from_rotation_y(y) * vec3(0., t.sin(), t.cos()) * d;
        position.y = position.y.max(self.ground[tile(position)] + 8.);
        Camera3D {
            position,
            target: f,
            up: Vec3::Y,
            fovy: 0.64,
            z_near: 1.,
            z_far: 50000.,
            ..Default::default()
        }
    }
    /// The map tile under the cursor; None when pointing at the sky or past the map edge.
    fn ray(&self, cam: &Camera3D) -> Option<usize> {
        let (x, y) = mouse_position();
        let dir = (cam.matrix().inverse().project_point3(vec3(
            x * 2. / screen_width() - 1.,
            1. - y * 2. / screen_height(),
            0.,
        )) - cam.position)
            .normalize();
        if dir.y >= 0. {
            return None;
        }
        let mut p = cam.position + dir * ((55. - cam.position.y) / dir.y).max(0.);
        while p.y >= -1. {
            let i = tile(p);
            if p.y <= self.ground[i] {
                if p.x < 0. || p.x >= W as f32 || p.z < 0. || p.z >= H as f32 {
                    return None;
                }
                return Some(i);
            }
            p += dir * 0.4
        }
        None
    }
    fn pick(&mut self, cam: &Camera3D) {
        if self.spectating() {
            return;
        }
        {
            {
                let Some(i) = self.ray(cam) else {
                    return self.say("Select land to advance");
                };
                if self.placing.is_none()
                    && (is_key_down(KeyCode::LeftControl) || is_key_down(KeyCode::RightControl))
                {
                    return self.order("beacon", i, 0);
                }
                match self.placing {
                    Some(Place::Fort) => return self.order("fort", i, 0),
                    Some(Place::Port) => return self.order("port", i, 0),
                    Some(Place::Warship) => return self.order("warship", i, 0),
                    Some(Place::Road) => return self.draw_road(i, true),
                    Some(Place::Route) => return self.order("route", i, 0),
                    None => {}
                }
                if atlas().map[i] == 255 {
                    // Clicking open water moves the nearest warship there.
                    if self.game.realms[self.id].warships.is_empty() {
                        self.say("Select land to advance  •  warships answer clicks on water");
                    } else {
                        self.order("station", i, 0)
                    }
                    return;
                }
                if self.game.tiles[i] == self.id as u8 {
                    self.say("Select land outside your border");
                    return;
                }
                if self.game.realms[self.id].protected(self.game.tiles[i] as usize) {
                    self.say("Protected nation • dissolve the pact in Diplomacy first");
                    return;
                }
                self.order("attack", i, self.force);
            }
        }
    }
}
#[macroquad::main(conf)]
async fn main() {
    access::load();
    audio::load();
    audio::start();
    let mut world = World::new();
    let mut rendered = atlas().choice;
    let mut a = App::new();
    #[cfg(target_arch = "wasm32")]
    {
        let code = unsafe { web::room_invite() };
        if code > 0. {
            a.addr = code.to_string();
            a.enter(4);
        }
    }
    a.game.eras |= std::env::var("FRONT_ERAS").is_ok();
    let regalia = Texture2D::from_file_with_format(
        include_bytes!("../assets/regalia.png"),
        Some(ImageFormat::Png),
    );
    regalia.set_filter(FilterMode::Linear);
    let font = load_ttf_font_from_bytes(include_bytes!("title.ttf")).unwrap();
    let body = load_ttf_font_from_bytes(include_bytes!("hud.ttf")).unwrap();
    // A single raster size avoids reallocating an atlas while zooming.
    let chars: Vec<_> = (32u8..=126)
        .map(char::from)
        .chain("•×↗→…–−".chars())
        .collect();
    body.populate_font_cache(&chars, 40);
    font.populate_font_cache(&chars, 40);
    for size in [46, 62, 72] {
        font.populate_font_cache(&chars, size);
    }
    let capture = std::env::var("FRONT_CAPTURE").ok();
    let sequence = capture
        .as_ref()
        .is_some_and(|path| path.contains("{frame}"));
    // Lock the animation clock for reproducible lighting and motion captures only.
    let capture_time = capture
        .as_ref()
        .and_then(|_| std::env::var("FRONT_TIME").ok())
        .and_then(|v| v.parse::<f32>().ok())
        .filter(|t| t.is_finite() && *t >= 0.);
    // Test hook: fast-forward a bot-only match so mid-game visuals can be captured.
    if let Some(days) = std::env::var("FRONT_WARP")
        .ok()
        .and_then(|d| d.parse::<u64>().ok())
    {
        a.welcome = false;
        a.panel = 0;
        for _ in 0..days * 20 {
            a.game.desktop_tick(&[false; N + 1]);
            a.game.delta.clear();
            a.game.resync = false;
            a.record();
        }
        a.home();
        a.distance = std::env::var("FRONT_ZOOM")
            .ok()
            .and_then(|z| z.parse().ok())
            .unwrap_or(1300.);
        a.focus = vec3(7200., 0., 4500.);
        a.paused = std::env::var("FRONT_PLAY").is_err();
        // Test hook: frame the first fort on the map.
        if std::env::var("FRONT_FORT").is_ok() {
            if let Some((id, f)) = a
                .game
                .realms
                .iter()
                .enumerate()
                .find_map(|(id, r)| r.forts.first().map(|&f| (id, f)))
            {
                a.human[a.id] = false;
                a.id = id;
                a.human[id] = true;
                a.focus = coord(f);
            }
        }
        // Test hook: launch a fleet at the nearest foreign shore and follow it for N ticks.
        if let Some(n) = std::env::var("FRONT_SAIL")
            .ok()
            .and_then(|d| d.parse::<usize>().ok())
        {
            // Play as the first realm with a coastline.
            if let Some(id) = (1..=N).find(|&id| {
                a.game.realms[id].area > 0
                    && a.game.voyage(id, atlas().capitals[0].max(1)).is_some()
            }) {
                a.human[a.id] = false;
                a.id = id;
                a.human[id] = true;
            }
            let id = a.id;
            if a.game.realms[id].fleets.is_empty() {
                let home = a.game.island(atlas().capitals[id - 1]);
                let mut spots: Vec<usize> = (W..TILES - W)
                    .step_by(97)
                    .filter(|&i| atlas().map[i] != 255 && a.game.island(i) != home)
                    .collect();
                let c = atlas().capitals[id - 1];
                spots.sort_by_key(|&i| (i % W).abs_diff(c % W) + (i / W).abs_diff(c / W));
                for i in spots {
                    if a.game.command(id, "attack", i, 60) {
                        break;
                    }
                }
            }
            for _ in 0..n {
                a.game.desktop_tick(&a.human);
            }
            // Without a coast of our own, follow any fleet at sea instead.
            for _ in 0..4000 {
                if a.game
                    .realms
                    .iter()
                    .any(|r| r.fleets.iter().any(|f| f.at > 40.))
                {
                    break;
                }
                a.game.desktop_tick(&a.human);
            }
            let follow = a.game.realms[id].fleets.first().or_else(|| {
                a.game
                    .realms
                    .iter()
                    .flat_map(|r| r.fleets.iter())
                    .find(|f| f.at > 40.)
            });
            if let Some(f) = follow {
                let (x, z, dx, dz) = f.locate(0.);
                a.focus = vec3(x, 0., z);
                a.yaw = dx.atan2(dz) + 2.4;
            }
        }
        let look = std::env::var("FRONT_LOOK").ok();
        let fixture = look.as_deref().filter(|_| capture.is_some());
        // Photo fixture: a loaded cog anchored off a gently sloping beach.
        if matches!(fixture, Some("cog" | "harbor")) {
            if let Some(&(p, _, _)) = world
                .outcrops
                .iter()
                .filter(|(p, inward, _)| {
                    let mid = tile(*p + Vec3::Z * 21.);
                    inward.z < 0. && (mid - 15..=mid + 15).all(|i| atlas().map[i] == 255)
                })
                .nth(20)
            {
                let mid = tile(p + Vec3::Z * 21.);
                a.game.realms[1].routes.push(Route {
                    partner: 2,
                    from: mid - 15,
                    to: mid + 15,
                    path: vec![mid - 15, mid + 15],
                    length: 30.,
                    sea: true,
                    road: false,
                    ships: vec![15.],
                    earned: 0,
                    opened: 0,
                });
                if fixture == Some("harbor") {
                    a.game.realms[1].ports.push(tile(p));
                }
                a.focus = coord(mid);
                a.yaw = 0.72;
            }
        }
        // Fixed broadside fixture: an actual battle isn't guaranteed after a bot warp.
        if fixture == Some("broadside") {
            if let Some(mid) = (W * 40..TILES - W * 40).step_by(53).find(|&i| {
                (100..W - 100).contains(&(i % W))
                    && (i - 36..=i + 36).all(|j| atlas().map[j] == 255)
            }) {
                for (id, at, target) in [(1, mid - 16, mid + 16), (2, mid + 16, mid - 16)] {
                    a.game.realms[id].warships.push(Warship {
                        route: vec![at - W, at],
                        length: 1.,
                        at: 1.,
                        hp: if id == 1 { WARSHIP_HP } else { WARSHIP_HP / 3 },
                        aim: Some(target),
                        built: id as u64,
                    });
                }
                a.focus = coord(mid);
                a.yaw = 0.25;
            }
        }
        // Test hook: frame a front, a sea battle, a port or a merchant.
        if let Some(look) = look {
            let g = &a.game;
            let spot = match look.as_str() {
                "broadside" | "cog" | "harbor" => None,
                "outcrop" => world
                    .outcrops
                    .iter()
                    .filter(|(_, inward, _)| inward.z < 0.)
                    .nth(20)
                    .map(|(p, _, _)| {
                        a.yaw = 0.48;
                        p.with_y(0.)
                    }),
                "farm" | "town" | "market" => {
                    let kind = match look.as_str() {
                        "farm" => 0,
                        "town" => 1,
                        _ => 2,
                    };
                    a.yaw = if kind == 1 { 2.6 } else { 0.32 };
                    Some(building_pos(a.id, kind, 0))
                }
                "capital" => Some(coord(atlas().capitals[0])),
                "shore" => (0..CELLS)
                    .filter(|&i| atlas().base[i] != 255 && atlas().base[i + CW] == 255)
                    .map(center)
                    .min_by_key(|&i| coord(i).distance_squared(coord(atlas().capitals[0])) as usize)
                    .map(coord),
                "front" => g
                    .realms
                    .iter()
                    .filter(|r| !r.waves.is_empty())
                    .max_by_key(|r| r.area)
                    .map(|r| coord(r.waves[0].target)),
                "battle" => g
                    .realms
                    .iter()
                    .flat_map(|r| r.warships.iter())
                    .max_by_key(|w| w.aim.is_some())
                    .map(|w| {
                        let (x, z, _, _) = w.locate(0.);
                        vec3(x, 0., z)
                    }),
                "port" => g
                    .realms
                    .iter()
                    .flat_map(|r| r.ports.iter())
                    .next()
                    .map(|&p| coord(p)),
                "river" => (0..TILES)
                    .filter(|&i| rivers().strength[cell(i)] == 255)
                    .min_by(|&p, &q| {
                        let c = coord(atlas().capitals[a.id - 1]);
                        coord(p).distance(c).total_cmp(&coord(q).distance(c))
                    })
                    .map(coord),
                "coast" => (0..TILES)
                    .filter(|&i| g.tiles[i] as usize == a.id && coastal(i))
                    .min_by(|&p, &q| {
                        let c = coord(atlas().capitals[a.id - 1]);
                        coord(p).distance(c).total_cmp(&coord(q).distance(c))
                    })
                    .map(coord),
                _ => g
                    .realms
                    .iter()
                    .flat_map(|r| r.routes.iter())
                    .filter(|r| r.sea == (look == "trade") && !r.ships.is_empty())
                    .map(|r| {
                        let (x, z, _, _) = along(&r.path, r.ships[0]);
                        vec3(x, 0., z)
                    })
                    .next(),
            };
            if let Some(p) = spot {
                a.focus = p;
            }
        }
        if let Some(gold) = std::env::var("FRONT_GOLD")
            .ok()
            .and_then(|v| v.parse::<i64>().ok())
        {
            a.game.realms[a.id].gold += gold;
        }
        if let Ok(v) = std::env::var("FRONT_TILT") {
            a.tilt = v.parse().unwrap_or(a.tilt);
        }
        if let Ok(v) = std::env::var("FRONT_YAW") {
            a.yaw = v.parse().unwrap_or(a.yaw);
        }
        a.view = (a.focus, a.distance, a.yaw, a.tilt);
    }
    let shot: i32 = std::env::var("FRONT_FRAME")
        .ok()
        .and_then(|f| f.parse().ok())
        .unwrap_or(4);
    let (mut elapsed, mut refresh, mut ping, mut frame, mut end) = (0., 1., 0., 0, 0);
    let mut capture_start = None;
    let vignette = {
        let n = 128;
        let mut px = Vec::with_capacity(n * n * 4);
        for y in 0..n {
            for x in 0..n {
                let u = (x as f32 + 0.5) / n as f32 * 2. - 1.;
                let v = (y as f32 + 0.5) / n as f32 * 2. - 1.;
                let r = (u * u * 0.8 + v * v).sqrt();
                let a = ((r - 0.62) / 0.75).clamp(0., 1.).powf(1.6) * 0.5;
                px.extend_from_slice(&[4, 14, 26, (a * 255.) as u8])
            }
        }
        let t = Texture2D::from_rgba8(n as u16, n as u16, &px);
        t.set_filter(FilterMode::Linear);
        t
    };
    let mut sky = Mesh {
        vertices: vec![],
        indices: vec![0, 1, 2, 0, 2, 3],
        texture: None,
    };
    let (mut frames, mut since, mut fps, mut slow) = (0u32, get_time(), 0., 0);
    world.grid = settings::flag("grid", false) || std::env::var("FRONT_GRID").is_ok();
    world.lighting = std::env::var("FRONT_LIGHT")
        .ok()
        .and_then(|s| s.parse().ok())
        .or_else(|| settings::get("lighting"))
        .filter(|&preset| preset < 5)
        .unwrap_or(0);
    let mut photo = std::env::var("FRONT_PHOTO").is_ok();
    world.trace &= settings::flag("ray_tracing", true);
    if std::env::var("FRONT_NO_RT").is_ok() {
        world.trace = false;
    }
    let mut show_fps = settings::flag("fps", false);
    let mut auto = match settings::get::<String>("graphics").as_deref() {
        Some("performance") => {
            world.fast = true;
            false
        }
        Some("quality") => false,
        _ => capture.is_none(),
    };
    loop {
        let dt = get_frame_time().min(0.2);
        frames += 1;
        let duration = get_time() - since;
        if duration >= 1. {
            fps = frames as f64 / duration;
            frames = 0;
            since = get_time();
            slow = if fps < 30. { slow + 1 } else { 0 };
            if auto && slow >= 2 {
                world.fast = true;
            }
        }
        if a.panel != KEYS {
            a.capture = None;
            a.binding_note.clear();
        }
        if a.capture.is_none() {
            if is_key_pressed(KeyCode::F2) {
                auto = false;
                world.fast = !world.fast;
                settings::set(
                    "graphics",
                    if world.fast { "performance" } else { "quality" },
                );
                show_fps = true;
            }
            #[cfg(not(target_arch = "wasm32"))]
            if is_key_pressed(KeyCode::F4) {
                auto = false;
                world.trace = world.fast || !world.trace;
                world.fast = false;
                settings::set("graphics", "quality");
                settings::set_flag("ray_tracing", world.trace);
                show_fps = true;
            }
            if is_key_pressed(KeyCode::F6) && a.panel == 0 {
                photo = !photo;
            }
            if a.panel != 0 {
                photo = false;
            }
            if (a.panel < 3 || a.panel == 8) && is_key_pressed(access::current().key(KeyCode::X)) {
                world.grid = !world.grid;
                settings::set_flag("grid", world.grid);
                a.say(if world.grid {
                    "Survey grid • 24 tiles between centers"
                } else {
                    "Survey grid hidden"
                });
            }
            if is_key_pressed(KeyCode::F7) {
                world.lighting = (world.lighting + 1) % 5;
                settings::set("lighting", world.lighting);
                a.say(
                    [
                        "Moving sun",
                        "Golden hour",
                        "High noon",
                        "Sunset",
                        "Blue hour",
                    ][world.lighting],
                );
            }
            if is_key_pressed(KeyCode::F3) {
                show_fps = !show_fps;
                settings::set_flag("fps", show_fps);
            }
        }

        if a.load_requested {
            a = a.load_campaign();
        }
        #[cfg(target_arch = "wasm32")]
        replay::poll(&mut a);
        a.network();
        if rendered != atlas().choice {
            rendered = atlas().choice;
            let settings = (world.grid, world.lighting, world.fast, world.trace);
            drop(world);
            a.ground = Heights::default();
            world = World::new();
            (world.grid, world.lighting, world.fast, world.trace) = settings;
            a.view = (a.focus, a.distance, a.yaw, a.tilt);
            elapsed = 0.;
        }
        if a.ground.0.is_empty() {
            a.ground = world.heights.clone();
            a.game.resync = true;
            refresh = 1.;
            elapsed = 0.;
            end = 0
        }
        if a.client.is_none()
            && !a.paused
            && a.game.winner == 0
            && (a.panel < 3 || a.panel == 8 || a.host.is_some())
        {
            let before = a.game.steps / save::INTERVAL;
            elapsed += dt * a.speed as f32;
            let tick = 1. / TICKS_PER_SEC as f32;
            while elapsed >= tick && a.game.winner == 0 && !a.paused {
                elapsed -= tick;
                a.advance()
            }
            if a.game.steps / save::INTERVAL != before && a.game.winner == 0 {
                a.save_campaign(true);
            }
            a.lerp = elapsed / tick;
        } else {
            a.lerp = 0.
        }
        // Wall clock, not dt: frame time is capped at 0.2 s, so slow or throttled
        // guests would otherwise fall silent past the host's 15-second timeout.
        if get_time() - ping > 3. {
            if let Some(c) = &a.client {
                c.order("ping", 0, 0)
            }
            ping = get_time();
        }
        refresh += dt;
        if refresh >= 0.05 {
            if let Some(h) = &mut a.host {
                if a.game.winner == 0 {
                    if let Some(r) = &mut a.market.recording {
                        r.sync(&a.game, &a.human);
                    }
                    a.market.prune(&a.game, &a.human);
                }
                h.publish(&a.game, &mut a.human, a.speed, a.paused, &a.market)
            }
            world.update(&a.game, a.view.0, a.view.1);
            a.labels = world.labels.clone();
            a.chronicle();
            a.march();

            a.record();
            audio::intensity(
                a.game
                    .realms
                    .iter()
                    .skip(1)
                    .flat_map(|r| &r.waves)
                    .filter(|o| o.enemy > 0)
                    .count() as f32
                    / 6.,
            );
            if a.game.resync || !a.game.delta.is_empty() {
                a.mini.update_from_bytes(240, 150, &mini(&a.game));
            }
            a.game.delta.clear();
            a.game.resync = false;
            refresh %= 0.05;
        }
        if a.game.winner != end {
            end = a.game.winner;
            if end != 0 && a.playback.is_none() {
                #[cfg(not(target_arch = "wasm32"))]
                a.save_replay();
                audio::play(if end == a.id && !a.spectating() {
                    Sfx::Victory
                } else {
                    Sfx::Defeat
                });
                a.panel = 6
            }
        }
        if a.receipt != a.market.receipt[a.id].0 {
            a.receipt = a.market.receipt[a.id].0;
            let msg = a.market.receipt[a.id].1.clone();
            a.say(&msg)
        }
        let camera = a.camera(dt);
        let (sw, sh) = (screen_width(), screen_height());
        let top = Color::new(0.24, 0.47, 0.71, 1.);
        let horizon = Color::new(0.68, 0.81, 0.9, 1.);
        sky.vertices = [
            (0., 0., top),
            (sw, 0., top),
            (sw, sh, horizon),
            (0., sh, horizon),
        ]
        .map(|(x, y, c)| Vertex::new(x, y, 0., 0., 0., c))
        .to_vec();
        clear_background(rgb(0x9fc4dc));
        set_default_camera();
        let render_time = if sequence {
            capture_time.unwrap_or(0.) + frame as f32 / 24.
        } else {
            capture_time.unwrap_or_else(|| get_time() as f32)
        };
        world.draw_sky(&camera, &mut sky, render_time);
        set_camera(&camera);
        world.photo = photo || a.panel == 7;
        world.draw(render_time, &a.game, &camera, a.lerp.min(1.), &a.armies);
        a.hover = if a.panel == 0 && a.drag.is_none() {
            a.ray(&camera)
        } else {
            None
        };
        set_default_camera();
        draw_texture_ex(
            &vignette,
            0.,
            0.,
            WHITE,
            DrawTextureParams {
                dest_size: Some(vec2(screen_width(), screen_height())),
                ..Default::default()
            },
        );
        let mut ui = ui::Ui::new(&body, &font, &regalia);
        if photo {
            ui.used = true;
        } else {
            ui.hud(&mut a, &font, camera.matrix());
        }
        if show_fps && !photo {
            ui.performance(
                fps,
                world.fast,
                world.trace,
                camera.target.distance(camera.position) < 680.,
            );
        }
        if a.panel == 0
            && a.placing == Some(Place::Road)
            && !ui.used
            && is_mouse_button_down(MouseButton::Left)
        {
            if let Some(i) = a.hover {
                a.draw_road(i, false)
            }
        }
        if is_mouse_button_released(MouseButton::Left)
            && (!a.moved || a.placing == Some(Place::Road))
            && !ui.used
        {
            if a.panel == 0 && a.playback.is_none() {
                a.pick(&camera)
            } else if a.panel < 3 || a.panel == 8 {
                a.panel = 0
            }
        }
        set_default_camera();
        if a.capture.is_none() && is_key_pressed(KeyCode::F8) {
            if let Ok(dir) = std::env::var("FRONT_SCREENSHOTS") {
                get_screen_data().export_png(&format!("{dir}/front-view.png"))
            }
        }
        if let Some(path) = &capture {
            // Exclude initial shader compilation and PNG encoding. Read back at
            // both ends so queued GPU work is included in the measured time.
            const WARMUP: i32 = 4;
            if sequence {
                let file = path.replace("{frame}", &format!("{frame:05}"));
                if std::path::Path::new(&file).exists() {
                    eprintln!("Stopping capture: {file} already exists");
                    break;
                }
                get_screen_data().export_png(&file);
                if frame >= shot {
                    break;
                }
            } else if frame == WARMUP && shot > WARMUP {
                drop(get_screen_data());
                capture_start = Some(get_time());
            } else if frame == shot {
                let image = get_screen_data();
                if let Some(start) = capture_start {
                    let count = shot - WARMUP;
                    let ms = 1000. * (get_time() - start) / f64::from(count);
                    eprintln!(
                        "Capture: {count} frames, {ms:.2} ms/frame, {:.1} FPS",
                        1000. / ms
                    );
                }
                image.export_png(path);
                break;
            }
        }
        #[cfg(target_arch = "wasm32")]
        unsafe {
            web::front_frame(a.game.steps as u32, a.game.eras, a.welcome);
        }
        if a.quit {
            break;
        }
        frame += 1;
        next_frame().await
    }
}
#[cfg(test)]
mod balance {
    use super::*;
    #[test]
    #[ignore = "Run manually to measure full campaigns"]
    fn campaigns() {
        for mode in [1] {
            let mut game = Game::desktop();
            game.difficulty = mode;
            game.eras = std::env::var("FRONT_ERAS").is_ok();
            println!("Mode {mode}, {} playable tiles", game.total);
            for day in 1..=2 * HOUR / 20 {
                for _ in 0..20 {
                    game.desktop_tick(&[false; N + 1]);
                    game.delta.clear();
                    if game.winner != 0 {
                        break;
                    }
                }
                if day % 60 == 0 || game.winner != 0 {
                    let count = game.realms.iter().filter(|r| r.area > 0).count();
                    let leader = game.realms.iter().max_by_key(|r| r.area).unwrap();
                    println!(
                        "day {day}: {count} active, leader {:.1}%, {} army, {} population",
                        leader.area as f32 * 100. / game.total as f32,
                        leader.army,
                        leader.pop
                    );
                    let sum =
                        |f: &dyn Fn(&Realm) -> usize| game.realms.iter().map(f).sum::<usize>();
                    println!(
                        "    forts {}, ports {}, routes {}, merchants {}, warships {}, ships sunk {}, trade gold {}",
                        sum(&|r| r.forts.len()),
                        sum(&|r| r.ports.len()),
                        sum(&|r| r.routes.len()),
                        sum(&|r| r.routes.iter().map(|x| x.ships.len()).sum()),
                        sum(&|r| r.warships.len()),
                        sum(&|r| r.prizes.0 as usize),
                        game.realms.iter().map(|r| r.ledger).sum::<i64>()
                    );
                }
                if game.winner != 0 {
                    break;
                }
            }
            assert!(game.winner > 0 && game.steps >= HOUR);
        }
    }
}

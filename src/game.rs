pub use crate::geography::*;
use rand::{Rng, SeedableRng};
use serde::Serialize;
use std::collections::BTreeSet;
pub fn cell(i: usize) -> usize {
    i % W / SCALE + (i / W / SCALE) * CW
}
pub fn center(c: usize) -> usize {
    c % CW * SCALE + SCALE / 2 + (c / CW * SCALE + SCALE / 2) * W
}
struct Islands(Vec<usize>);
impl std::ops::Index<usize> for Islands {
    type Output = usize;
    fn index(&self, i: usize) -> &usize {
        &self.0[cell(i)]
    }
}
pub const N: usize = 14;
pub const MAX_FRONTS: usize = 6;
pub const MAX_FLEETS: usize = 3;
/// Forts protect every tile of their owner within this many tiles.
pub const FORT_RADIUS: f32 = 28.;
/// Two forts of one realm must stand at least this far apart.
pub const FORT_SPACING: f32 = 24.;
pub const MAX_FORTS: usize = 24;
pub const MAX_PORTS: usize = 6;
/// Each port anchors this many trade routes; every realm also gets one overland route.
pub const ROUTES_PER_PORT: usize = 2;
pub const MAX_WARSHIPS: usize = 8;
pub const MERCHANT_SPEED: f32 = 1.;
pub const TICKS_PER_SEC: u64 = 16;
pub const HOUR: u64 = 3600 * TICKS_PER_SEC;
pub const ERAS: [(&str, &str); 5] = [
    ("Ancient", "Agriculture • founding settlements"),
    ("Classical", "Irrigation • +25% harvests"),
    ("Medieval", "Guilds • +50% market output"),
    ("Industrial", "Railways • +50% wagon speed"),
    ("Modern", "Mechanization • +30% front speed"),
];
pub const WARSHIP_SPEED: f32 = 3.2;
/// Warships fire on targets within this many tiles.
pub const GUN_RANGE: f32 = 42.;
pub const WARSHIP_HP: i64 = 100;
/// Ticks between merchant departures on a route.
pub const SAILING_INTERVAL: u64 = 200;
/// Attackers pay this multiple per protected tile, and each one counts double against their advance.
pub const FORT_COST: f64 = 2.5;
/// Tiles a transport covers per tick.
pub const SAIL: f32 = 4.;
fn adjacent(i: usize) -> [usize; 4] {
    [i - 1, i + 1, i - W, i + W]
}
#[derive(Serialize, serde::Deserialize)]
pub struct Order {
    pub target: usize,
    pub enemy: usize,
    pub budget: i64,
    #[serde(skip)]
    pub(crate) border: Vec<usize>,
    #[serde(skip)]
    pub(crate) age: usize,
    #[serde(skip)]
    pub(crate) fraction: f64,
}
/// Troops at sea. They leave the army when they embark and rejoin it on landing.
#[derive(Serialize, serde::Deserialize, Clone)]
pub struct Fleet {
    /// Water waypoints from the home shore; the last entry is the landing tile.
    pub route: Vec<usize>,
    pub length: f32,
    pub at: f32,
    pub troops: i64,
    pub target: usize,
    pub launched: u64,
}
fn span(a: usize, b: usize) -> f32 {
    let (dx, dz) = (
        (a % W) as f32 - (b % W) as f32,
        (a / W) as f32 - (b / W) as f32,
    );
    (dx * dx + dz * dz).sqrt()
}
impl Fleet {
    /// Position (x, z) in tiles and the heading of the current leg.
    pub fn locate(&self, extra: f32) -> (f32, f32, f32, f32) {
        along(&self.route, (self.at + extra).min(self.length))
    }
}
/// A standing trade route. Merchants leave every few days and pay both ends on arrival.
#[derive(Serialize, serde::Deserialize, Clone)]
pub struct Route {
    pub partner: usize,
    /// Our port (sea route) or capital (overland route).
    pub from: usize,
    /// The partner's port or capital.
    pub to: usize,
    pub path: Vec<usize>,
    pub length: f32,
    pub sea: bool,
    #[serde(default)]
    pub road: bool,
    /// Distance travelled by each merchant under way.
    pub ships: Vec<f32>,
    pub earned: i64,
    pub opened: u64,
}
impl Route {
    /// Gold one delivery pays the route's owner; the partner receives half.
    pub fn cargo(&self, markets: i64) -> i64 {
        if self.road {
            // Reward construction, not artificial loops.
            route_value(span(self.from, self.to), false, markets) * 3 / 2
        } else {
            route_value(self.length, self.sea, markets)
        }
    }
}
/// Gold per delivery on a route of this length. Sea routes pay more per tile; markets add 12% each.
pub fn route_value(length: f32, sea: bool, markets: i64) -> i64 {
    let rate = if sea { 0.11 } else { 0.07 };
    ((25. + length as f64 * rate) * (1. + 0.12 * markets.min(10) as f64)).round() as i64
}
#[derive(Serialize, serde::Deserialize, Clone)]
pub struct Warship {
    /// Course to its station; the last waypoint is the station.
    pub route: Vec<usize>,
    pub length: f32,
    pub at: f32,
    pub hp: i64,
    /// Tile currently under fire, for muzzle flashes.
    pub aim: Option<usize>,
    pub built: u64,
}
impl Warship {
    pub fn locate(&self, extra: f32) -> (f32, f32, f32, f32) {
        along(&self.route, (self.at + extra).min(self.length))
    }
}
fn water(i: usize) -> bool {
    atlas().map[i] == 255
}
pub fn coastal(i: usize) -> bool {
    adjacent(i).iter().any(|&j| water(j))
}
pub fn hash(x: i32, y: i32) -> f32 {
    let mut h = (x as u32).wrapping_mul(1597334677) ^ (y as u32).wrapping_mul(3812015801);
    h = (h ^ (h >> 16)).wrapping_mul(2246822519);
    (h ^ (h >> 13)) as f32 / u32::MAX as f32
}
/// Smooth value noise in 0..1 with features about `k` tiles across.
pub fn noise(x: f32, y: f32, k: f32) -> f32 {
    let x = x / k;
    let y = y / k;
    let i = x.floor() as i32;
    let j = y.floor() as i32;
    let f = |a: f32| a * a * (3. - 2. * a);
    let u = f(x - i as f32);
    let v = f(y - j as f32);
    (hash(i, j) * (1. - u) + hash(i + 1, j) * u) * (1. - v)
        + (hash(i, j + 1) * (1. - u) + hash(i + 1, j + 1) * u) * v
}
/// Mountain mass at a point; zero across the lowlands.
pub fn upland(x: f32, z: f32) -> f32 {
    (noise(x, z, 47.) * 0.72 + noise(x, z, 23.) * 0.28 - 0.48).max(0.)
}
/// Tiles at or above this river strength are open water that attackers must ford.
pub const FORD: u8 = 100;
/// Attackers pay this multiple per river tile, and each one counts double against their advance.
pub const FORD_COST: f64 = 1.6;
pub struct Rivers {
    /// 0 away from a river, 255 mid-channel; the banks fade in between.
    pub strength: Vec<u8>,
    /// Downstream direction per tile, scaled to -127..=127.
    pub flow: Vec<[i8; 2]>,
}
/// Rivers run from the highlands to the sea through the cheapest valleys.
/// They depend only on the map, so every machine derives the same ones.
pub fn rivers() -> std::sync::Arc<Rivers> {
    atlas()
        .rivers
        .get_or_init(|| std::sync::Arc::new(carve_rivers()))
        .clone()
}
pub fn fordable(i: usize) -> bool {
    rivers().strength[cell(i)] >= FORD
}
/// Troops one captured tile costs an attacker, and how much of the advance it uses up.
/// Fortified ground and river fords are dearer and slower; they stack.
fn toll(i: usize, cost: f64, forts: &[usize], desktop: bool) -> (f64, usize) {
    let walled = forts.iter().any(|&f| span(f, i) <= FORT_RADIUS);
    let ford = desktop && fordable(i);
    let mut price = cost;
    if walled {
        price *= FORT_COST
    }
    if ford {
        price *= FORD_COST
    }
    (price, 1 + walled as usize + ford as usize)
}
fn carve_rivers() -> Rivers {
    use std::cmp::Reverse;
    let terrain = atlas();
    let water = |i: usize| terrain.base[i] == 255;
    let capitals = terrain.capitals.map(cell);
    // Work on a grid of 2×2 tile cells, then draw smooth channels at full resolution.
    const S: usize = 2;
    let rows = CELLS / CW;
    let (cw, ch) = (CW / S, rows / S);
    let cells = cw * ch;
    let centre = |c: usize| ((c % cw * S) as f32 + 1., (c / cw * S) as f32 + 1.);
    let wet: Vec<bool> = (0..cells)
        .map(|c| water(c % cw * S + 1 + CW * (c / cw * S + 1)))
        .collect();
    let castles: Vec<(f32, f32)> = capitals
        .iter()
        .map(|&i| ((i % CW) as f32, (i / CW) as f32))
        .collect();
    let castle = |x: f32, z: f32| {
        castles
            .iter()
            .map(|&(a, b)| ((a - x) * (a - x) + (b - z) * (b - z)).sqrt())
            .fold(f32::MAX, f32::min)
    };
    let neighbours = |c: usize| {
        let (x, z) = ((c % cw) as i32, (c / cw) as i32);
        [
            (-1, 0),
            (1, 0),
            (0, -1),
            (0, 1),
            (-1, -1),
            (1, -1),
            (-1, 1),
            (1, 1),
        ]
        .into_iter()
        .filter_map(move |(dx, dz)| {
            let (a, b) = (x + dx, z + dz);
            (a >= 0 && b >= 0 && (a as usize) < cw && (b as usize) < ch)
                .then_some((a as usize + cw * b as usize, dx != 0 && dz != 0))
        })
    };
    // Cost of reaching the sea: mountains and castles are dear, so channels thread the valleys.
    let toll: Vec<u32> = (0..cells)
        .map(|c| {
            let (x, z) = centre(c);
            let near = (1. - castle(x, z) / 52.).max(0.);
            let rough = 1.3 * noise(x, z, 14.) + 2.6 * noise(x + 300., z, 46.);
            (16. * (1. + 40. * upland(x, z) + rough + 18. * near)) as u32
        })
        .collect();
    let mut cost = vec![u32::MAX; cells];
    let mut shore = vec![u32::MAX; cells];
    let mut heap = std::collections::BinaryHeap::new();
    let mut todo = std::collections::VecDeque::new();
    for c in 0..cells {
        if wet[c] {
            cost[c] = 0;
            shore[c] = 0;
            heap.push(Reverse((0u32, c)));
            todo.push_back(c)
        }
    }
    while let Some(Reverse((k, c))) = heap.pop() {
        if k > cost[c] {
            continue;
        }
        for (n, diagonal) in neighbours(c) {
            let step = if diagonal { toll[n] * 17 / 12 } else { toll[n] };
            if k + step < cost[n] {
                cost[n] = k + step;
                heap.push(Reverse((k + step, n)))
            }
        }
    }
    while let Some(c) = todo.pop_front() {
        for (n, _) in neighbours(c) {
            if shore[n] == u32::MAX {
                shore[n] = shore[c] + 1;
                todo.push_back(n)
            }
        }
    }
    // Springs: the most remote highland cells, well apart from each other and from castles.
    // Shorter catchments on the individual starting islands.
    let (inland, clearance, min_course) = if terrain.small_islands() {
        (13, 45., 13)
    } else {
        (22, 64., 30)
    };
    let mut springs: Vec<usize> = (0..cells)
        .filter(|&c| c % 3 == 0 && c / cw % 3 == 0 && !wet[c] && shore[c] >= inland)
        .collect();
    let rank = |c: usize| cost[c] as f32 * (0.75 + 0.5 * hash(c as i32, 77));
    springs.sort_by(|&a, &b| rank(b).total_cmp(&rank(a)).then(a.cmp(&b)));
    let mut chosen: Vec<usize> = vec![];
    for c in springs {
        let (x, z) = centre(c);
        let spaced = chosen.iter().all(|&o| {
            let (a, b) = centre(o);
            (a - x) * (a - x) + (b - z) * (b - z) >= 120. * 120.
        });
        if spaced && castle(x, z) > clearance {
            chosen.push(c)
        }
        if chosen.len() == 18 {
            break;
        }
    }
    let mut strength = vec![0u8; CELLS];
    let mut flow = vec![[0i8; 2]; CELLS];
    let mut volume = vec![0u16; cells];
    let mut courses = vec![];
    for &spring in &chosen {
        let mut course = vec![spring];
        let mut c = spring;
        while !wet[c] && course.len() < 4000 {
            let Some((next, _)) = neighbours(c).min_by_key(|&(n, _)| (cost[n], n)) else {
                break;
            };
            if cost[next] >= cost[c] {
                break;
            }
            c = next;
            course.push(c)
        }
        if course.len() < min_course {
            continue;
        }
        for &c in &course {
            volume[c] += 1
        }
        courses.push(course)
    }
    for (id, course) in courses.into_iter().enumerate() {
        // Smooth the staircase of cells into a curve, then let it wander a little.
        let mut pts: Vec<(f32, f32)> = course.iter().map(|&c| centre(c)).collect();
        for _ in 0..4 {
            let prev = pts.clone();
            for k in 1..pts.len() - 1 {
                pts[k].0 = (prev[k - 1].0 + prev[k].0 * 2. + prev[k + 1].0) / 4.;
                pts[k].1 = (prev[k - 1].1 + prev[k].1 * 2. + prev[k + 1].1) / 4.;
            }
        }
        let mut run = 0.;
        for k in 1..pts.len() {
            let (a, b) = (pts[k - 1], pts[k]);
            let (dx, dz) = (b.0 - a.0, b.1 - a.1);
            let len = (dx * dx + dz * dz).sqrt().max(0.001);
            let (ux, uz) = (dx / len, dz / len);
            let swell = (volume[course[k]].min(4) - 1) as f32;
            let steps = (len / 0.6).ceil() as usize;
            for s in 0..steps {
                let t = s as f32 / steps as f32;
                let along = run + len * t;
                let seed = id as f32 * 97. + 31.;
                let wander = ((noise(along, seed, 38.) - 0.5) * 15.
                    + (noise(along, seed + 50., 12.) - 0.5) * 4.)
                    * (along / 40.).min(1.);
                let x = a.0 + dx * t - uz * wander;
                let z = a.1 + dz * t + ux * wander;
                let r = 1.35 + 1.7 * (along / 260.).min(1.) + 0.5 * swell;
                let reach = (r + 1.6).ceil() as i32;
                for oz in -reach..=reach {
                    for ox in -reach..=reach {
                        let (tx, tz) = (x as i32 + ox, z as i32 + oz);
                        if tx < 1 || tz < 1 || tx as usize >= CW - 1 || tz as usize >= rows - 1 {
                            continue;
                        }
                        let i = tx as usize + CW * tz as usize;
                        if water(i) {
                            continue;
                        }
                        let (fx, fz) = (tx as f32 + 0.5 - x, tz as f32 + 0.5 - z);
                        let d = (fx * fx + fz * fz).sqrt();
                        let v = ((r + 1.3 - d) / 2.6).clamp(0., 1.);
                        let v = (v * 255.) as u8;
                        if v > strength[i] {
                            strength[i] = v;
                            flow[i] = [(ux * 127.) as i8, (uz * 127.) as i8]
                        }
                    }
                }
            }
            run += len
        }
    }
    Rivers { strength, flow }
}
/// Straight segment whose every tile passes the test.
fn clear(a: usize, b: usize, pass: &impl Fn(usize) -> bool) -> bool {
    let n = span(a, b).ceil() as usize;
    let (ax, az) = ((a % W) as f32 + 0.5, (a / W) as f32 + 0.5);
    let (bx, bz) = ((b % W) as f32 + 0.5, (b / W) as f32 + 0.5);
    (1..n).all(|k| {
        let t = k as f32 / n as f32;
        pass((ax + (bx - ax) * t) as usize + W * (az + (bz - az) * t) as usize)
    })
}
pub const ROAD_LIMIT: usize = 256;
pub fn road_cost(path: &[usize]) -> i64 {
    50 + (length(path) / 10.).ceil() as i64
}
pub fn road_segment(a: usize, b: usize) -> bool {
    a < TILES && b < TILES && !water(a) && !water(b) && clear(a, b, &|i| !water(i))
}
/// Navigate homogeneous atlas cells; keep exact endpoints for docks and ships.
fn trace(starts: &[usize], pass: impl Fn(usize) -> bool, goals: &[usize]) -> Option<Vec<usize>> {
    if starts.is_empty() || goals.is_empty() {
        return None;
    }
    let mut prev = vec![u32::MAX; CELLS];
    let mut todo = std::collections::VecDeque::new();
    let mut end = vec![false; CELLS];
    for &g in goals {
        end[cell(g)] = true;
    }
    for &s in starts {
        let c = cell(s);
        prev[c] = c as u32;
        todo.push_back(c);
    }
    let mut c = loop {
        let i = todo.pop_front()?;
        if end[i] {
            break i;
        }
        let (x, y) = (i % CW, i / CW);
        for j in [i.wrapping_sub(1), i + 1, i.wrapping_sub(CW), i + CW] {
            if j >= CELLS || (j % CW).abs_diff(x) + (j / CW).abs_diff(y) != 1 {
                continue;
            }
            if prev[j] == u32::MAX && pass(center(j)) {
                prev[j] = i as u32;
                todo.push_back(j)
            }
        }
    };
    let mut path = vec![*goals.iter().find(|&&i| cell(i) == c)?];
    loop {
        path.push(center(c));
        let next = prev[c] as usize;
        if next == c {
            break;
        }
        c = next;
    }
    path.push(*starts.iter().find(|&&i| cell(i) == c)?);
    path.dedup();
    // Pull the string tight so routes run in straight lines.
    let mut route = vec![path[0]];
    let mut i = 0;
    while i + 1 < path.len() {
        let mut j = (i + 90).min(path.len() - 1);
        while j > i + 1 && !clear(path[i], path[j], &pass) {
            j -= 1
        }
        route.push(path[j]);
        i = j
    }
    Some(route)
}
/// Position (x, z) in tiles a distance `d` along a waypoint route, and the heading there.
pub fn along(route: &[usize], d: f32) -> (f32, f32, f32, f32) {
    let mut left = d.max(0.);
    for pair in route.windows(2) {
        let d = span(pair[0], pair[1]);
        let (ax, az) = ((pair[0] % W) as f32, (pair[0] / W) as f32);
        let (bx, bz) = ((pair[1] % W) as f32, (pair[1] / W) as f32);
        if left <= d || d == 0. {
            let k = if d > 0. { left / d } else { 0. };
            return (
                ax + (bx - ax) * k,
                az + (bz - az) * k,
                (bx - ax) / d.max(0.01),
                (bz - az) / d.max(0.01),
            );
        }
        left -= d
    }
    let e = *route.last().unwrap_or(&0);
    let (dx, dz) = match route {
        [.., a, b] => {
            let d = span(*a, *b).max(0.01);
            (
                ((*b % W) as f32 - (*a % W) as f32) / d,
                ((*b / W) as f32 - (*a / W) as f32) / d,
            )
        }
        _ => (1., 0.),
    };
    ((e % W) as f32, (e / W) as f32, dx, dz)
}
pub fn length(route: &[usize]) -> f32 {
    route.windows(2).map(|p| span(p[0], p[1])).sum()
}
pub const DAY: u64 = 20;
pub const NAP: u64 = 180 * DAY;
pub const GRACE: u64 = 30 * DAY;
pub const DISTRUST: u64 = 360 * DAY;

/// Directional memory, including for human seats that may revert to bot control.
#[derive(Default, Clone, Copy, Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Relation {
    #[serde(skip_serializing_if = "is_zero")]
    pub goodwill: i16,
    #[serde(skip_serializing_if = "is_zero")]
    pub nap_until: u64,
    #[serde(skip_serializing_if = "is_zero")]
    pub grace_until: u64,
    #[serde(skip_serializing_if = "is_zero")]
    pub betrayed_until: u64,
    #[serde(skip_serializing_if = "is_zero")]
    pub demand_after: u64,
}
// Omit zero values in the N-by-N matrix sent with every snapshot.
fn is_zero<T: Default + PartialEq>(value: &T) -> bool {
    *value == T::default()
}
impl Relation {
    pub fn adjust(&mut self, delta: i16) {
        self.goodwill = (self.goodwill + delta).clamp(-100, 100);
    }
    pub fn opinion(&self, now: u64) -> i16 {
        (self.goodwill - if self.betrayed_until > now { 80 } else { 0 }).max(-100)
    }
}
#[derive(Serialize, serde::Deserialize)]
pub struct Realm {
    /// Permanent AI handover, independent of whether the seat stays connected.
    #[serde(default)]
    pub resigned: bool,
    pub area: i64,
    pub allies: u16,
    #[serde(default)]
    pub relations: [Relation; N + 1],
    pub gold: i64,
    pub food: i64,
    pub pop: i64,
    pub army: i64,
    pub tax: i64,
    pub levy: i64,
    pub build: [i64; 4],
    /// Simultaneous fronts, at most one per enemy and island.
    #[serde(default)]
    pub waves: Vec<Order>,
    #[serde(default)]
    pub fleets: Vec<Fleet>,
    /// Fort tiles. A fort changes hands with the tile it stands on.
    #[serde(default)]
    pub forts: Vec<usize>,
    /// Port tiles on the coast. Ports also change hands with their tile.
    #[serde(default)]
    pub ports: Vec<usize>,
    #[serde(default)]
    pub routes: Vec<Route>,
    #[serde(default)]
    pub warships: Vec<Warship>,
    /// Gold earned from trade routes, ours and partners', this match.
    #[serde(default)]
    pub ledger: i64,
    /// Ships lost in battle: transports, warships, merchants.
    #[serde(default)]
    pub losses: [u32; 3],
    /// Enemy ships sunk, and gold plundered from merchants.
    #[serde(default)]
    pub prizes: (u32, i64),
    #[serde(skip)]
    pub edge: BTreeSet<usize>,
    #[serde(skip)]
    pub(crate) carry: [i64; 4],
}
fn accrue(value: &mut i64, rate: i64, carry: &mut i64, min: i64) {
    *carry += rate;
    *value = (*value + *carry / 20).max(min);
    *carry %= 20;
}
impl Realm {
    fn new() -> Self {
        Self {
            resigned: false,
            area: 0,
            allies: 0,
            relations: Default::default(),
            gold: 1250,
            food: 840,
            pop: 12500,
            army: 3200,
            tax: 20,
            levy: 30,
            build: [1, 1, 1, 0],
            waves: Vec::new(),
            fleets: Vec::new(),
            forts: Vec::new(),
            ports: Vec::new(),
            routes: Vec::new(),
            warships: Vec::new(),
            ledger: 0,
            losses: [0; 3],
            prizes: (0, 0),
            edge: BTreeSet::new(),
            carry: [0; 4],
        }
    }
    pub fn spectating(&self) -> bool {
        self.resigned || self.area == 0
    }
    pub fn allied(&self, id: usize) -> bool {
        id <= N && self.allies & (1 << id) != 0
    }
    pub fn protected(&self, id: usize) -> bool {
        id <= N && (self.allied(id) || self.relations[id].nap_until != 0)
    }
    /// Troops not yet committed to an active front.
    pub fn free(&self) -> i64 {
        (self.army - self.waves.iter().map(|w| w.budget.max(0)).sum::<i64>()).max(0)
    }
    pub fn target(&self) -> i64 {
        self.pop * self.levy / 100
    }
    pub fn recruitment(&self) -> i64 {
        // Mobilize reserves after a defeat, then compound until the levy target.
        let daily = (self.army * (75 + 10 * self.build[3].min(10)) + 500) / 1000;
        daily
            .max(self.pop * 14 / 1000)
            .min((self.target() - self.army).max(0) * 20)
    }
    pub fn port_price(&self) -> i64 {
        (500. * 1.3f64.powi(self.ports.len() as i32)).round() as i64
    }
    pub fn warship_price(&self) -> i64 {
        (450. * 1.25f64.powi(self.warships.len() as i32)).round() as i64
    }
    pub fn route_capacity(&self) -> usize {
        1 + self.ports.len() * ROUTES_PER_PORT
    }
    pub fn fort_price(&self) -> i64 {
        (400. * 1.28f64.powi(self.forts.len() as i32)).round() as i64
    }
    /// Whether tile `i` lies inside one of this realm's forts' protection.
    pub fn fortified(&self, i: usize) -> bool {
        self.forts.iter().any(|&f| span(f, i) <= FORT_RADIUS)
    }
    fn buy(&mut self, k: usize) -> bool {
        if k >= 4 {
            return false;
        }
        let level = (self.build[k] - if k == 3 { 0 } else { 1 }).max(0);
        let price =
            ([300., 600., 450., 500.][k] * (1. + 0.35 * level as f64).powf(1.6)).round() as i64;
        if self.gold < price {
            return false;
        }
        self.gold -= price;
        self.build[k] += 1;
        true
    }
    pub fn productive_land(&self) -> i64 {
        // Distant frontier acreage is less productive than the capital district.
        let core = self.area.min(2500);
        core + (self.area - core) / (if SCALE > 1 { 30 } else { 1 })
    }
    fn economy(&mut self, compound: bool, era: usize) {
        let [farms, towns, markets, posts] = self.build;
        let civ = (self.pop - self.army) as f64;
        let labor = (civ / (2500 + 800 * (farms + markets + towns)) as f64).min(1.);
        let cap = 6500 + self.productive_land() * 3 + towns * 5000;
        let gold = (civ * self.tax as f64 / 2000.).round()
            + (markets as f64 * (if era >= 2 { 39. } else { 26. }) * labor).round()
            - (self.army as f64 * 0.013).round();
        let food = ((farms as f64 * 45. + self.productive_land() as f64 * 0.032)
            * labor
            * (if era >= 1 { 1.25 } else { 1. })
            - self.pop as f64 * 0.005
            - self.army as f64 * 0.004)
            .round();
        let growth = if self.food == 0 && food < 0. {
            -0.025 * self.pop as f64
        } else if self.pop > cap {
            (cap - self.pop) as f64 * 0.07
        } else {
            ((65 + towns * 15) as f64
                + self.productive_land() as f64 * if compound { 0.016 } else { 0.009 })
                * (1. - self.tax as f64 / 55.)
                * ((cap - self.pop) as f64 / 1000.).min(1.)
        };
        let limit = if compound {
            self.recruitment()
        } else {
            52 + 35 * posts
        };
        let gap = self.pop * self.levy / 100 - self.army;
        let draft = if compound && gap > 0 {
            limit
        } else {
            gap.clamp(-100, limit)
        };
        accrue(&mut self.gold, gold as i64, &mut self.carry[0], 0);
        accrue(&mut self.food, food as i64, &mut self.carry[1], 0);
        accrue(
            &mut self.pop,
            growth.round() as i64,
            &mut self.carry[2],
            100,
        );
        accrue(
            &mut self.army,
            if self.gold == 0 || self.food == 0 {
                -100
            } else {
                draft
            },
            &mut self.carry[3],
            0,
        );
        self.army = self.army.min(self.pop * 85 / 100);
    }
}
pub struct Game {
    pub seed: u64,
    pub realms: Vec<Realm>,
    pub steps: u64,
    pub winner: usize,
    pub tiles: Vec<u8>,
    islands: Islands,
    beaches: Vec<usize>,
    pub total: i64,
    pub delta: Vec<usize>,
    pub difficulty: usize,
    pub eras: bool,
    pub resync: bool,
}
impl Default for Game {
    fn default() -> Self {
        Self::new()
    }
}
impl Game {
    pub fn new() -> Self {
        let terrain = atlas();
        let mut g = Self {
            seed: rand::random(),
            realms: (0..=N).map(|_| Realm::new()).collect(),
            steps: 0,
            winner: 0,
            tiles: terrain.map.to_vec(),
            islands: Islands(vec![0; CELLS]),
            beaches: vec![],
            total: 0,
            delta: Vec::new(),
            difficulty: 1,
            eras: false,
            resync: false,
        };
        for (i, &id) in terrain.map.iter().enumerate() {
            if id == 255 {
                continue;
            }
            g.total += 1;
            if id > 0 {
                g.realms[id as usize].area += 1;
                g.frontier(i)
            }
            if adjacent(i).iter().any(|&j| terrain.map[j] == 255) {
                g.beaches.push(i)
            }
        }
        for i in 0..CELLS {
            if terrain.base[i] != 255 && g.islands.0[i] == 0 {
                let mut todo = vec![i];
                g.islands.0[i] = i;
                while let Some(j) = todo.pop() {
                    for k in [j - 1, j + 1, j - CW, j + CW] {
                        if terrain.base[k] != 255 && g.islands.0[k] == 0 {
                            g.islands.0[k] = i;
                            todo.push(k)
                        }
                    }
                }
            }
        }
        g
    }
    pub fn desktop() -> Self {
        let mut g = Self::new();
        for r in &mut g.realms {
            r.levy = 48;
            r.tax = 25
        }
        g
    }
    pub fn era(&self) -> usize {
        if self.eras {
            (self.steps / (HOUR / 5)).min(4) as usize
        } else {
            0
        }
    }
    pub fn merchant_speed(&self, sea: bool) -> f32 {
        if !sea && self.era() >= 3 {
            1.5 * MERCHANT_SPEED
        } else {
            MERCHANT_SPEED
        }
    }
    pub fn pact(&mut self, a: usize, b: usize, active: bool) {
        for (i, j) in [(a, b), (b, a)] {
            let r = &mut self.realms[i];
            r.relations[j].nap_until = 0;
            r.relations[j].grace_until = 0;
            if active {
                r.allies |= 1 << j;
                r.waves.retain(|w| w.enemy != j)
            } else {
                r.allies &= !(1 << j)
            }
        }
    }
    pub fn non_aggression(&mut self, a: usize, b: usize) {
        for (i, j) in [(a, b), (b, a)] {
            let r = &mut self.realms[i];
            r.relations[j].nap_until = self.steps + NAP;
            r.relations[j].grace_until = 0;
            r.waves.retain(|w| w.enemy != j);
        }
    }
    pub fn betray(&mut self, aggressor: usize, victim: usize) {
        self.pact(aggressor, victim, false);
        let memory = &mut self.realms[victim].relations[aggressor];
        memory.betrayed_until = self.steps + DISTRUST;
        memory.adjust(-40);
    }
    fn aggression(&mut self, id: usize, enemy: usize) {
        if enemy != 0 && self.realms[id].relations[enemy].grace_until > self.steps {
            self.betray(id, enemy);
        }
    }
    pub fn neighbours(&self, a: usize, b: usize) -> bool {
        self.realms[a]
            .edge
            .iter()
            .any(|&i| adjacent(i).iter().any(|&j| self.tiles[j] as usize == b))
    }
    fn diplomacy_tick(&mut self) {
        for a in 1..=N {
            for b in 1..=N {
                let m = &mut self.realms[a].relations[b];
                if m.nap_until != 0 && m.nap_until <= self.steps {
                    m.nap_until = 0;
                    m.grace_until = self.steps + GRACE;
                }
            }
        }
        if !self.steps.is_multiple_of(30 * DAY) {
            return;
        }
        for a in 1..=N {
            for b in a + 1..=N {
                if self.realms[a].area == 0 || self.realms[b].area == 0 {
                    continue;
                }
                let common = (1..=N).any(|e| self.at_war(a, e) && self.at_war(b, e));
                let friction = !self.realms[a].protected(b) && self.neighbours(a, b);
                let delta = 6 * common as i16 + 3 * self.trading(a, b) as i16 - 3 * friction as i16;
                for (i, j) in [(a, b), (b, a)] {
                    let m = &mut self.realms[i].relations[j];
                    m.adjust(delta - m.goodwill.signum());
                }
            }
        }
    }
    pub fn island(&self, i: usize) -> usize {
        self.islands[i]
    }
    /// Whether realm `id` borders the owner of tile `a` on the same landmass.
    /// Uses only tiles, so LAN guests (which do not keep frontier sets) get the same answer.
    pub fn by_land(&self, id: usize, a: usize) -> bool {
        let enemy = self.tiles[a] as usize;
        let island = self.islands[a];
        self.realms[id].edge.iter().any(|&i| {
            self.islands[i] == island
                && adjacent(i).iter().any(|&j| self.tiles[j] as usize == enemy)
        })
    }
    /// Plan a sea route from realm `id` to the shore nearest tile `a`.
    pub fn voyage(&self, id: usize, a: usize) -> Option<Vec<usize>> {
        // Land on the hostile beach nearest the objective.
        let me = &self.realms[id];
        let landing = self
            .beaches
            .iter()
            .copied()
            .filter(|&i| {
                let v = self.tiles[i] as usize;
                self.islands[i] == self.islands[a] && v != id && !me.protected(v)
            })
            .min_by_key(|&i| (i % W).abs_diff(a % W).pow(2) + (i / W).abs_diff(a / W).pow(2))?;
        let starts: Vec<usize> = adjacent(landing)
            .into_iter()
            .filter(|&j| water(j))
            .collect();
        let goals: Vec<_> = self
            .beaches
            .iter()
            .copied()
            .filter(|&i| self.tiles[i] as usize == id)
            .flat_map(adjacent)
            .filter(|&i| water(i))
            .collect();
        let mut route = trace(&starts, water, &goals)?;
        route.push(landing);
        Some(route)
    }
    /// Realms are at war while either runs a front or sends a fleet against the other.
    pub fn at_war(&self, a: usize, b: usize) -> bool {
        if a == 0 || b == 0 || a == b {
            return false;
        }
        let hits = |x: usize, y: usize| {
            let r = &self.realms[x];
            r.waves.iter().any(|w| w.enemy == y)
                || r.fleets.iter().any(|f| self.tiles[f.target] as usize == y)
        };
        hits(a, b) || hits(b, a)
    }
    pub fn trading(&self, a: usize, b: usize) -> bool {
        self.realms[a].routes.iter().any(|r| r.partner == b)
            || self.realms[b].routes.iter().any(|r| r.partner == a)
    }
    /// Warships fire on the warships and transports of anyone who is neither ally nor peaceful partner.
    pub fn hostile_ships(&self, a: usize, b: usize) -> bool {
        a != b
            && a > 0
            && b > 0
            && !self.realms[a].protected(b)
            && (!self.trading(a, b) || self.at_war(a, b))
    }
    /// Plan the route a trade agreement with the owner of tile `a` would use:
    /// port to port by sea when both sides have ports, otherwise capital to capital overland.
    pub fn plan_route(&self, id: usize, a: usize) -> Option<(Vec<usize>, bool)> {
        let partner = *self.tiles.get(a)? as usize;
        if !(1..=N).contains(&partner) || partner == id {
            return None;
        }
        let nearest = |list: &[usize]| {
            list.iter()
                .copied()
                .min_by(|&x, &y| span(x, a).total_cmp(&span(y, a)))
        };
        let sea = nearest(&self.realms[id].ports)
            .zip(nearest(&self.realms[partner].ports))
            .and_then(|(p, q)| {
                let starts: Vec<usize> = adjacent(q).into_iter().filter(|&j| water(j)).collect();
                let mut path = trace(
                    &starts,
                    water,
                    &adjacent(p)
                        .into_iter()
                        .filter(|&i| water(i))
                        .collect::<Vec<_>>(),
                )?;
                path.insert(0, p);
                path.push(q);
                Some((path, true))
            });
        sea.or_else(|| {
            let (c, d) = (atlas().capitals[id - 1], atlas().capitals[partner - 1]);
            if self.islands[c] != self.islands[d] {
                return None;
            }
            trace(&[d], |i| !water(i), &[c]).map(|path| (path, false))
        })
    }
    pub fn build_road(&mut self, id: usize, path: Vec<usize>) -> bool {
        if !(2..=ROAD_LIMIT).contains(&path.len())
            || path.iter().any(|&i| i >= TILES)
            || self.tiles[path[0]] as usize != id
            || length(&path) > 30000.
            || !path.windows(2).all(|p| road_segment(p[0], p[1]))
        {
            return false;
        }
        self.open_route(id, *path.last().unwrap(), Some(path))
    }
    fn open_route(&mut self, id: usize, a: usize, road: Option<Vec<usize>>) -> bool {
        let partner = self.tiles[a] as usize;
        let me = &self.realms[id];
        if !(1..=N).contains(&partner)
            || partner == id
            || self.realms[partner].area == 0
            || self.at_war(id, partner)
            || me.routes.len() >= me.route_capacity()
            || me.routes.iter().any(|r| r.partner == partner)
        {
            return false;
        }
        let paved = road.is_some();
        let (path, sea) = if let Some(path) = road {
            let price = road_cost(&path);
            if me.gold < price {
                return false;
            }
            self.realms[id].gold -= price;
            (path, false)
        } else if let Some(plan) = self.plan_route(id, a) {
            plan
        } else {
            return false;
        };
        let length = length(&path);
        let route = Route {
            partner,
            from: path[0],
            to: *path.last().unwrap(),
            path,
            length,
            sea,
            road: paved,
            ships: vec![0.],
            earned: 0,
            opened: self.steps,
        };
        self.realms[id].routes.push(route);
        true
    }
    fn trade(&mut self, id: usize) {
        let routes = std::mem::take(&mut self.realms[id].routes);
        let markets = self.realms[id].build[2];
        for mut r in routes {
            let p = r.partner;
            if self.realms[p].area == 0
                || self.at_war(id, p)
                || self.tiles[r.from] as usize != id
                || self.tiles[r.to] as usize != p
            {
                continue;
            }
            let before = r.ships.len();
            for s in &mut r.ships {
                *s += self.merchant_speed(r.sea)
            }
            r.ships.retain(|&s| s < r.length);
            let arrived = (before - r.ships.len()) as i64;
            if arrived > 0 {
                let cargo = r.cargo(markets) * arrived;
                let share = cargo / 2;
                self.realms[id].gold += cargo;
                self.realms[id].ledger += cargo;
                self.realms[p].gold += share;
                self.realms[p].ledger += share;
                r.earned += cargo;
            }
            if self.steps.wrapping_sub(r.opened) % SAILING_INTERVAL == 0 && r.ships.len() < 240 {
                r.ships.push(0.)
            }
            self.realms[id].routes.push(r)
        }
    }
    fn launch_warship(&mut self, id: usize, a: usize) -> bool {
        let me = &self.realms[id];
        if !water(a)
            || me.ports.is_empty()
            || me.warships.len() >= MAX_WARSHIPS
            || me.gold < me.warship_price()
        {
            return false;
        }
        let ports = me.ports.clone();
        let Some(route) = trace(
            &[a],
            water,
            &ports
                .into_iter()
                .flat_map(adjacent)
                .filter(|&i| water(i))
                .collect::<Vec<_>>(),
        ) else {
            return false;
        };
        let r = &mut self.realms[id];
        r.gold -= r.warship_price();
        r.warships.push(Warship {
            length: length(&route),
            route,
            at: 0.,
            hp: WARSHIP_HP,
            aim: None,
            built: self.steps,
        });
        true
    }
    /// Send the warship nearest to water tile `a` to hold station there.
    fn station(&mut self, id: usize, a: usize) -> bool {
        if !water(a) {
            return false;
        }
        let Some((k, here)) = self.realms[id]
            .warships
            .iter()
            .enumerate()
            .map(|(k, w)| {
                let (x, z, _, _) = w.locate(0.);
                // The nearest open water to the ship's current position.
                let at = (0..25)
                    .map(|n| {
                        let (dx, dz) = ((n % 5) as f32 - 2., (n / 5) as f32 - 2.);
                        (x + dx).clamp(1., (W - 2) as f32) as usize
                            + W * (z + dz).clamp(1., (TILES / W - 2) as f32) as usize
                    })
                    .filter(|&i| water(i))
                    .min_by(|&p, &q| {
                        let d =
                            |i: usize| ((i % W) as f32 - x).powi(2) + ((i / W) as f32 - z).powi(2);
                        d(p).total_cmp(&d(q))
                    })
                    .unwrap_or(*w.route.last().unwrap());
                (k, at)
            })
            .min_by(|p, q| span(p.1, a).total_cmp(&span(q.1, a)))
        else {
            return false;
        };
        let Some(route) = trace(&[a], water, &[here]) else {
            return false;
        };
        let w = &mut self.realms[id].warships[k];
        w.length = length(&route);
        w.route = route;
        w.at = 0.;
        true
    }
    /// Warships sail, then trade broadsides with hostile ships in range every fourth tick.
    fn naval(&mut self, rng: &mut impl Rng) {
        for r in &mut self.realms {
            for w in &mut r.warships {
                w.at = (w.at + WARSHIP_SPEED).min(w.length)
            }
        }
        if !self.steps.is_multiple_of(4) {
            return;
        }
        // (owner, kind: 0 transport / 1 warship / 2 merchant, index, ship, partner, x, z)
        let mut marks = vec![];
        for (o, r) in self.realms.iter().enumerate().skip(1) {
            for (i, f) in r.fleets.iter().enumerate() {
                let (x, z, _, _) = f.locate(0.);
                marks.push((o, 0, i, 0, 0, x, z))
            }
            for (i, w) in r.warships.iter().enumerate() {
                let (x, z, _, _) = w.locate(0.);
                marks.push((o, 1, i, 0, 0, x, z))
            }
            for (i, rt) in r.routes.iter().enumerate().filter(|(_, rt)| rt.sea) {
                for (j, &d) in rt.ships.iter().enumerate() {
                    let (x, z, _, _) = along(&rt.path, d);
                    marks.push((o, 2, i, j, rt.partner, x, z))
                }
            }
        }
        let mut volleys = vec![];
        let mut aims = vec![];
        for (o, r) in self.realms.iter().enumerate().skip(1) {
            for (wi, w) in r.warships.iter().enumerate() {
                let (x, z, _, _) = w.locate(0.);
                let target = marks
                    .iter()
                    .enumerate()
                    .filter(|(_, m)| {
                        let d = ((m.5 - x).powi(2) + (m.6 - z).powi(2)).sqrt();
                        m.0 != o
                            && d <= GUN_RANGE
                            && if m.1 == 2 {
                                !r.protected(m.0) && (self.at_war(o, m.0) || self.at_war(o, m.4))
                            } else {
                                self.hostile_ships(o, m.0)
                            }
                    })
                    .min_by(|(_, p), (_, q)| {
                        let rank = |m: &(usize, i32, usize, usize, usize, f32, f32)| {
                            [1., 0., 2.][m.1 as usize] * 1000.
                                + ((m.5 - x).powi(2) + (m.6 - z).powi(2)).sqrt()
                        };
                        rank(p).total_cmp(&rank(q))
                    })
                    .map(|(k, _)| k);
                aims.push((
                    o,
                    wi,
                    target.map(|k| marks[k].5 as usize + W * marks[k].6 as usize),
                ));
                if let Some(k) = target {
                    volleys.push((o, k))
                }
            }
        }
        for (o, wi, aim) in aims {
            self.realms[o].warships[wi].aim = aim
        }
        let mut sunk: Vec<(usize, usize)> = vec![];
        for (o, k) in volleys {
            let m = marks[k];
            match m.1 {
                0 => {
                    let f = &mut self.realms[m.0].fleets[m.2];
                    if f.troops > 0 {
                        f.troops -= (f.troops / 8).max(30);
                        if f.troops <= 0 {
                            sunk.push((o, k))
                        }
                    }
                }
                1 => {
                    let w = &mut self.realms[m.0].warships[m.2];
                    if w.hp > 0 {
                        w.hp -= rng.gen_range(8..17);
                        if w.hp <= 0 {
                            sunk.push((o, k))
                        }
                    }
                }
                _ => {
                    if !sunk.iter().any(|s| s.1 == k) {
                        sunk.push((o, k))
                    }
                }
            }
        }
        // Remove wrecks from the back so indices stay valid.
        sunk.sort_by_key(|&(_, k)| std::cmp::Reverse((marks[k].2, marks[k].3)));
        for (o, k) in sunk {
            let m = marks[k];
            self.realms[o].prizes.0 += 1;
            self.realms[m.0].losses[m.1 as usize] += 1;
            match m.1 {
                0 => {
                    self.realms[m.0].fleets.remove(m.2);
                }
                1 => {
                    self.realms[m.0].warships.remove(m.2);
                }
                _ => {
                    let markets = self.realms[m.0].build[2];
                    let rt = &mut self.realms[m.0].routes[m.2];
                    rt.ships.remove(m.3);
                    let loot = rt.cargo(markets);
                    self.realms[o].gold += loot;
                    self.realms[o].prizes.1 += loot;
                }
            }
        }
    }
    fn embark(&mut self, id: usize, a: usize, troops: i64) -> bool {
        if self.realms[id].fleets.len() >= MAX_FLEETS {
            return false;
        }
        let Some(route) = self.voyage(id, a) else {
            return false;
        };
        let length = route.windows(2).map(|p| span(p[0], p[1])).sum();
        let r = &mut self.realms[id];
        r.army -= troops;
        r.pop -= troops;
        r.fleets.push(Fleet {
            route,
            length,
            at: 0.,
            troops,
            target: a,
            launched: self.steps,
        });
        true
    }
    /// A transport reaches its beach: storm it, then turn the survivors into a front.
    fn land(&mut self, id: usize, f: Fleet) {
        let beach = *f.route.last().unwrap();
        let mut troops = f.troops;
        let held = self.tiles[beach] as usize;
        if held != id && !self.realms[id].protected(held) {
            self.aggression(id, held);
            let d = &self.realms[held];
            let density = (d.army as f64 / d.area.max(1) as f64).min(4.);
            let walls = if d.fortified(beach) { FORT_COST } else { 1. };
            let storm = if held == 0 {
                2.
            } else {
                ((8. + density * (4. + 0.3 * d.build[3].min(15) as f64)) * walls).round()
            } as i64;
            if troops <= storm {
                if held > 0 {
                    let r = &mut self.realms[held];
                    let killed = r.army.min(troops / 2);
                    r.army -= killed;
                    r.pop -= killed;
                }
                return;
            }
            troops -= storm;
            if held > 0 {
                let r = &mut self.realms[held];
                let killed = r.army.min(storm / 2);
                r.army -= killed;
                r.pop -= killed;
            }
            self.claim(beach, id);
        }
        let r = &mut self.realms[id];
        r.army += troops;
        r.pop += troops;
        // Press on toward the original objective when it lies on the landing island.
        let mut enemy = self.tiles[f.target] as usize;
        if enemy == id || r.protected(enemy) || self.islands[f.target] != self.islands[beach] {
            return;
        }
        // If the objective lies beyond another realm's coast, fight through the beach owner first.
        if !adjacent(beach)
            .iter()
            .any(|&j| self.tiles[j] as usize == enemy)
            && held != id
            && !r.protected(held)
        {
            enemy = held
        }
        let goal = f.target;
        let island = self.islands[goal];
        let r = &mut self.realms[id];
        let budget = troops.min(r.free());
        if budget < 10 {
            return;
        }
        if let Some(w) = r
            .waves
            .iter_mut()
            .find(|w| w.enemy == enemy && self.islands[w.target] == island)
        {
            w.target = goal;
            w.budget += budget;
            w.border.clear();
        } else if r.waves.len() < MAX_FRONTS {
            r.waves.push(Order {
                target: goal,
                enemy,
                budget,
                border: vec![],
                age: 0,
                fraction: 0.,
            })
        }
    }
    fn sail(&mut self, id: usize, desktop: bool) {
        let fleets = std::mem::take(&mut self.realms[id].fleets);
        for mut f in fleets {
            f.at += if desktop { SAIL } else { SAIL * 0.5 };
            if f.at >= f.length {
                self.land(id, f)
            } else {
                self.realms[id].fleets.push(f)
            }
        }
    }
    #[cfg(test)]
    pub fn snapshot(&self) -> Vec<usize> {
        let terrain = atlas();
        self.tiles
            .iter()
            .enumerate()
            .filter(|(i, v)| **v != terrain.map[*i])
            .map(|(i, v)| i * 16 + *v as usize)
            .collect()
    }
    // Sorted ownership runs keep late joins proportional to borders rather
    // than territory, even after a multimillion-tile capital transfer.
    pub fn runs(&self) -> Vec<(usize, usize)> {
        let mut runs = Vec::new();
        let mut i = 0;
        while i < self.tiles.len() {
            let v = self.tiles[i];
            if v == 0 || v == 255 {
                i += 1;
                continue;
            }
            let start = i;
            while i < self.tiles.len() && self.tiles[i] == v {
                i += 1
            }
            runs.push((start * 16 + v as usize, i - start));
        }
        runs
    }
    pub fn load_runs(&mut self, runs: &[(usize, usize)]) {
        // The map is a static slice in the library but a Vec in the client.
        #[allow(clippy::redundant_slicing)]
        self.tiles.copy_from_slice(&atlas().map[..]);
        for r in &mut self.realms {
            r.edge.clear()
        }
        for &(code, n) in runs {
            self.tiles[code / 16..code / 16 + n].fill((code % 16) as u8);
        }
        for &(code, n) in runs {
            for i in code / 16..code / 16 + n {
                self.frontier(i)
            }
        }
    }
    pub fn apply_remote(&mut self, code: usize) {
        let i = code / 16;
        if water(i) {
            return;
        }
        let old = self.tiles[i] as usize;
        self.realms[old].edge.remove(&i);
        self.tiles[i] = (code % 16) as u8;
        self.frontier(i);
        for j in adjacent(i) {
            self.frontier(j)
        }
    }
    fn frontier(&mut self, i: usize) {
        let id = self.tiles[i];
        if id == 0 || id == 255 {
            return;
        }
        let edge = &mut self.realms[id as usize].edge;
        if adjacent(i)
            .iter()
            .any(|&j| self.tiles[j] != 255 && self.tiles[j] != id)
        {
            edge.insert(i);
        } else {
            edge.remove(&i);
        }
    }
    fn claim(&mut self, i: usize, id: usize) {
        let old = self.tiles[i] as usize;
        if old > 0 {
            self.realms[old].area -= 1;
            self.realms[old].edge.remove(&i);
            if let Some(k) = self.realms[old].forts.iter().position(|&f| f == i) {
                self.realms[old].forts.swap_remove(k);
                if id > 0 {
                    self.realms[id].forts.push(i)
                }
            }
            if let Some(k) = self.realms[old].ports.iter().position(|&f| f == i) {
                self.realms[old].ports.swap_remove(k);
                if id > 0 && self.realms[id].ports.len() < MAX_PORTS {
                    self.realms[id].ports.push(i)
                }
            }
        }
        self.realms[id].area += 1;
        self.tiles[i] = id as u8;
        self.delta.push(i * 16 + id);
        self.frontier(i);
        for j in adjacent(i) {
            self.frontier(j)
        }
    }
    pub fn command(&mut self, id: usize, key: &str, a: usize, b: usize) -> bool {
        if self.winner != 0 || !(1..=N).contains(&id) || self.realms[id].spectating() {
            return false;
        }
        if key == "resign" {
            self.realms[id].resigned = true;
            return true;
        }
        self.execute(id, key, a, b)
    }
    // AI decisions bypass the human control check, not the order rules.
    fn execute(&mut self, id: usize, key: &str, a: usize, b: usize) -> bool {
        let r = &mut self.realms[id];
        if r.area == 0 {
            return false;
        }
        match key {
            "tax" if a <= 50 => r.tax = a as i64,
            "levy" if a <= 75 => r.levy = a as i64,
            "build" => return r.buy(a),
            "buy" if r.gold >= 250 => {
                r.gold -= 250;
                r.food += 500
            }
            "sell" if r.food >= 500 => {
                r.gold += 150;
                r.food -= 500
            }
            // a == 0 recalls every front; otherwise a names the target tile of one front.
            "fort" if a < TILES => {
                if self.tiles[a] as usize != id
                    || r.forts.len() >= MAX_FORTS
                    || r.gold < r.fort_price()
                    || r.forts.iter().any(|&f| span(f, a) < FORT_SPACING)
                {
                    return false;
                }
                r.gold -= r.fort_price();
                r.forts.push(a);
            }
            "port" if a < TILES => {
                if self.tiles[a] as usize != id
                    || !coastal(a)
                    || r.ports.len() >= MAX_PORTS
                    || r.gold < r.port_price()
                    || r.ports.iter().any(|&f| span(f, a) < 30.)
                {
                    return false;
                }
                r.gold -= r.port_price();
                r.ports.push(a);
            }
            "route" if a < TILES => return self.open_route(id, a, None),
            "close" => {
                let before = r.routes.len();
                r.routes.retain(|x| x.partner != a);
                return r.routes.len() < before;
            }
            "warship" if a < TILES => return self.launch_warship(id, a),
            "station" if a < TILES => return self.station(id, a),
            "recall" if a == 0 => r.waves.clear(),
            "recall" => {
                let before = r.waves.len();
                r.waves.retain(|w| w.target != a);
                return r.waves.len() < before;
            }
            "attack" if a < TILES && atlas().map[a] != 255 && (5..=95).contains(&b) => {
                let enemy = self.tiles[a] as usize;
                let budget = r.free() * b as i64 / 100;
                if enemy == id || r.protected(enemy) || budget < 10 {
                    return false;
                }
                let valid = r.edge.iter().any(|&i| {
                    self.islands[i] == self.islands[a]
                        && adjacent(i).iter().any(|&j| self.tiles[j] as usize == enemy)
                });
                if !valid {
                    if !self.embark(id, a, budget) {
                        return false;
                    }
                    self.aggression(id, enemy);
                    return true;
                }
                // Another click on the same enemy reinforces and re-aims that front.
                let island = self.islands[a];
                let r = &mut self.realms[id];
                if let Some(w) = r
                    .waves
                    .iter_mut()
                    .find(|w| w.enemy == enemy && self.islands[w.target] == island)
                {
                    w.target = a;
                    w.budget += budget;
                    w.border.clear();
                } else if r.waves.len() < MAX_FRONTS {
                    r.waves.push(Order {
                        target: a,
                        enemy,
                        budget,
                        border: vec![],
                        age: 0,
                        fraction: 0.,
                    });
                } else {
                    return false;
                }
                self.aggression(id, enemy);
            }
            _ => return false,
        }
        true
    }
    fn advance(&mut self, id: usize, desktop: bool) {
        let waves = std::mem::take(&mut self.realms[id].waves);
        // Fronts share the realm's advance rate in proportion to their committed troops.
        let committed = waves.iter().map(|w| w.budget.max(1)).sum::<i64>().max(1);
        for w in waves {
            if self.realms[id].area == 0 {
                break;
            }
            let share = w.budget.max(1) as f64 / committed as f64;
            if let Some(w) = self.push(id, w, desktop, share) {
                self.realms[id].waves.push(w)
            }
        }
    }
    fn push(&mut self, id: usize, mut w: Order, desktop: bool, share: f64) -> Option<Order> {
        let t = w.target;
        let e = w.enemy;
        if self.realms[id].protected(e) || (e > 0 && self.realms[e].area == 0) {
            return None;
        }
        // Re-aim toward the target as the frontier moves. Avoid spreading an assault across an entire continent.
        let throughput = if desktop {
            ((14 + self.realms[id].army.max(0) as usize / 360).min(190) as f64
                * share
                * if self.era() >= 4 { 1.3 } else { 1. })
            .ceil()
            .max(6.) as usize
        } else {
            10
        };
        let refresh = if !desktop {
            20
        } else if e == 0 {
            32
        } else {
            12
        };
        if w.border.is_empty() || w.age >= refresh {
            let mut border = Vec::new();
            for &i in &self.realms[id].edge {
                if self.islands[i] == self.islands[t] {
                    for j in adjacent(i) {
                        if self.tiles[j] as usize == e {
                            border.push(j);
                        }
                    }
                }
            }
            w.border = border;
            w.border.sort_unstable_by_key(|&i| {
                (
                    std::cmp::Reverse(
                        (i % W).abs_diff(t % W).pow(2) + (i / W).abs_diff(t / W).pow(2),
                    ),
                    i,
                )
            });
            w.age = 0;
        }
        w.age += 1;
        let defender = &self.realms[e];
        let density = (defender.army as f64 / defender.area.max(1) as f64).min(4.);
        let cost = if e == 0 {
            if desktop {
                0.075
            } else {
                0.24
            }
        } else {
            if desktop {
                0.36 + density * (0.85 + 0.065 * defender.build[3].min(15) as f64)
            } else {
                1.2 + density * (1. + 0.12 * defender.build[3] as f64)
            }
        };
        let purse = w.budget.min(self.realms[id].army) as f64;
        let forts = if e > 0 {
            self.realms[e].forts.clone()
        } else {
            vec![]
        };
        let (mut n, mut load, mut spent) = (0, 0, 0.);
        while load < throughput {
            let Some(i) = w.border.pop() else { break };
            if self.tiles[i] as usize == e
                && adjacent(i).iter().any(|&j| self.tiles[j] as usize == id)
            {
                let (price, effort) = toll(i, cost, &forts, desktop);
                if spent + price > purse {
                    w.border.push(i);
                    break;
                }
                self.claim(i, id);
                n += 1;
                load += effort;
                spent += price
            }
        }
        if n == 0 {
            return None;
        }
        w.fraction += spent;
        let losses = w.fraction.floor() as i64;
        w.fraction -= losses as f64;
        w.budget -= losses;
        self.realms[id].army -= losses;
        self.realms[id].pop -= losses;
        if e > 0 {
            let r = &mut self.realms[e];
            let killed = r.army.min((n as f64 * (0.75 + density)).ceil() as i64);
            r.army -= killed;
            r.pop -= killed;
            if self.tiles[atlas().capitals[e - 1]] as usize != e {
                r.waves.clear();
                r.fleets.clear();
                r.routes.clear();
                r.warships.clear();
                let loot = (r.gold / 2, r.pop / 3);
                for j in 1..=N {
                    self.pact(e, j, false)
                }
                self.realms[id].gold += loot.0;
                self.realms[id].pop += loot.1;
                if SCALE > 1 {
                    let conquered = &mut self.realms[e];
                    let mut forts = std::mem::take(&mut conquered.forts);
                    let ports = std::mem::take(&mut conquered.ports);
                    let edge = std::mem::take(&mut conquered.edge);
                    let area = std::mem::take(&mut conquered.area);
                    let victor = &mut self.realms[id];
                    victor.area += area;
                    victor.forts.append(&mut forts);
                    victor.ports.extend(
                        ports
                            .into_iter()
                            .take(MAX_PORTS.saturating_sub(victor.ports.len())),
                    );
                    for v in &mut self.tiles {
                        if *v == e as u8 {
                            *v = id as u8
                        }
                    }
                    for i in edge {
                        self.frontier(i);
                        for j in adjacent(i) {
                            self.frontier(j)
                        }
                    }
                    self.resync = true;
                } else {
                    for i in 0..self.tiles.len() {
                        if self.tiles[i] as usize == e {
                            self.claim(i, id)
                        }
                    }
                }
                return None;
            }
        }
        (w.budget > 0).then_some(w)
    }
    /// Bots build a port, open trade routes and keep a small navy.
    fn harbor(&mut self, id: usize, rng: &mut impl Rng) {
        let mode = self.difficulty.min(2);
        let home = atlas().capitals[id - 1];
        let r = &self.realms[id];
        if r.ports.len() < (1 + r.area as usize / 150_000).min(MAX_PORTS)
            && r.gold > r.port_price() + 300
        {
            let site = self
                .beaches
                .iter()
                .copied()
                .filter(|&i| {
                    self.tiles[i] as usize == id
                        && coastal(i)
                        && !r.ports.iter().any(|&p| span(p, i) < 30.)
                })
                .min_by(|&p, &q| span(p, home).total_cmp(&span(q, home)));
            if let Some(site) = site {
                self.execute(id, "port", site, 0);
            }
        }
        let r = &self.realms[id];
        if r.routes.len() < r.route_capacity() && rng.gen_bool(0.6) {
            let options: Vec<usize> = (1..=N)
                .filter(|&p| {
                    p != id
                        && self.realms[p].area > 0
                        && !self.at_war(id, p)
                        && !r.routes.iter().any(|x| x.partner == p)
                })
                .map(|p| {
                    if r.ports.is_empty() || self.realms[p].ports.is_empty() {
                        atlas().capitals[p - 1]
                    } else {
                        self.realms[p].ports[0]
                    }
                })
                .collect();
            if !options.is_empty() {
                let pick = options[rng.gen_range(0..options.len() as u32) as usize];
                self.execute(id, "route", pick, 0);
            }
        }
        let r = &self.realms[id];
        if !r.ports.is_empty()
            && r.warships.len() < [1, 2, 3][mode]
            && r.gold > r.warship_price() + 500
        {
            let p = r.ports[rng.gen_range(0..r.ports.len() as u32) as usize];
            let station = (0..60)
                .map(|_| {
                    let (dx, dz) = (rng.gen_range(-50i64..=50), rng.gen_range(-50i64..=50));
                    ((p % W) as i64 + dx).clamp(1, W as i64 - 2) as usize
                        + W * ((p / W) as i64 + dz).clamp(1, (TILES / W) as i64 - 2) as usize
                })
                .find(|&i| water(i));
            if let Some(station) = station {
                self.execute(id, "warship", station, 0);
            }
        }
    }
    /// Bots fortify the border facing their strongest hostile neighbor, a little inland.
    fn engineer(&mut self, id: usize, rng: &mut impl Rng) {
        let r = &self.realms[id];
        if r.edge.is_empty() {
            return;
        }
        let home = atlas().capitals[id - 1];
        let stride = (r.edge.len() / 48).max(1);
        let skip = rng.gen_range(0..stride as u32) as usize;
        let mut best: Option<(i64, usize)> = None;
        for &i in r.edge.iter().skip(skip).step_by(stride) {
            let Some(threat) = adjacent(i)
                .iter()
                .map(|&j| self.tiles[j] as usize)
                .filter(|&v| v > 0 && v != 255 && v != id && !r.protected(v))
                .map(|v| self.realms[v].army)
                .max()
            else {
                continue;
            };
            // Step toward the capital so the fort is not lost to the first push.
            let (x, z) = ((i % W) as f32, (i / W) as f32);
            let (hx, hz) = ((home % W) as f32, (home / W) as f32);
            let d = ((hx - x).powi(2) + (hz - z).powi(2)).sqrt().max(1.);
            let k = (12. / d).min(1.);
            let site = (x + (hx - x) * k) as usize + W * (z + (hz - z) * k) as usize;
            if self.tiles[site] as usize != id
                || r.forts.iter().any(|&f| span(f, site) < FORT_SPACING)
            {
                continue;
            }
            if best.is_none_or(|b| threat > b.0) {
                best = Some((threat, site))
            }
        }
        if let Some((_, site)) = best {
            self.execute(id, "fort", site, 0);
        }
    }
    /// Bots stranded on a finished island, and the occasional ambitious one, invade by sea.
    fn admiral(&mut self, id: usize, rng: &mut impl Rng) {
        let mode = self.difficulty.min(2);
        let r = &self.realms[id];
        if !r.fleets.is_empty() || self.steps < [400, 240, 120][mode] {
            return;
        }
        let stranded = r.edge.iter().all(|&i| {
            adjacent(i).iter().all(|&j| {
                water(j) || self.tiles[j] as usize == id || r.protected(self.tiles[j] as usize)
            })
        });
        if !(stranded && rng.gen_bool(0.5)) && !rng.gen_bool([0.015, 0.03, 0.05][mode]) {
            return;
        }
        let home = atlas().capitals[id - 1];
        let mut best: Option<(i64, usize)> = None;
        for _ in 0..40 {
            let i = self.beaches[rng.gen_range(0..self.beaches.len() as u32) as usize];
            let v = self.tiles[i] as usize;
            if water(i) || v == id || r.protected(v) || !coastal(i) {
                continue;
            }
            let distance = ((i % W).abs_diff(home % W) + (i / W).abs_diff(home / W)) as i64;
            let strength = if v == 0 { 0 } else { self.realms[v].army / 8 };
            let score = distance + strength;
            if best.is_none_or(|b| score < b.0) {
                best = Some((score, i))
            }
        }
        if let Some((_, target)) = best {
            self.execute(id, "attack", target, [18, 26, 34][mode]);
        }
    }
    #[cfg(test)]
    pub fn tick(&mut self, human: &[bool]) {
        self.simulate(human, false)
    }
    pub fn desktop_tick(&mut self, human: &[bool]) {
        self.simulate(human, true)
    }
    fn simulate(&mut self, human: &[bool], compound: bool) {
        self.steps += 1;
        self.diplomacy_tick();
        let era = self.era();
        // One reproducible stream per tick. Sample indices as u32 even on 64-bit hosts.
        let mut rng = rand::rngs::StdRng::seed_from_u64(self.seed.wrapping_add(self.steps));
        for id in 1..=N {
            let r = &mut self.realms[id];
            if r.area == 0 {
                continue;
            }
            let bot = !human[id] || r.resigned;
            r.economy(compound, era);
            if bot && self.steps.is_multiple_of(20) {
                let mode = self.difficulty.min(2);
                if self.steps.is_multiple_of([440, 280, 160][mode]) && r.gold > 700 {
                    // u32 keeps the draw identical on 32-bit WebAssembly.
                    r.buy(if r.food < 500 {
                        0
                    } else {
                        rng.gen_range(1u32..4) as usize
                    });
                }
                if compound
                    && self.steps.is_multiple_of([900, 560, 320][mode])
                    && r.gold > r.fort_price() + 500
                {
                    self.engineer(id, &mut rng);
                }
                if compound && self.steps % [700, 460, 300][mode] == 40 * (id as u64 % 5) {
                    self.harbor(id, &mut rng);
                }
                let r = &mut self.realms[id];
                if r.waves.len() < if compound { [1, 1, 2][mode] } else { 1 }
                    && self.steps > [200, 80, 40][mode]
                    && rng.gen_bool([0.09, 0.18, 0.36][mode])
                {
                    let mut options = Vec::new();
                    for &i in &r.edge {
                        for j in adjacent(i) {
                            if self.tiles[j] != 255
                                && self.tiles[j] as usize != id
                                && !r.protected(self.tiles[j] as usize)
                            {
                                options.push(j)
                            }
                        }
                    }
                    let share_land = self.realms[id].area as f64 / self.total as f64;
                    let expand = if !compound {
                        0.90
                    } else if share_land < 0.035 {
                        [0.99, 0.91, 0.75][mode]
                    } else {
                        [0.58, 0.33, 0.16][mode]
                    };
                    if rng.gen_bool(expand) && options.iter().any(|&i| self.tiles[i] == 0) {
                        options.retain(|&i| self.tiles[i] == 0)
                    }
                    if !options.is_empty() {
                        let mut target = options[rng.gen_range(0..options.len() as u32) as usize];
                        if compound {
                            // Veteran bots prefer under-defended neighbors and make a push toward their capital.
                            if let Some(enemy) = options
                                .iter()
                                .map(|&i| self.tiles[i] as usize)
                                .filter(|&id| id > 0)
                                .min_by_key(|&j| {
                                    let a = atlas().capitals[id - 1];
                                    let b = atlas().capitals[j - 1];
                                    self.realms[j].army
                                        + ((a % W).abs_diff(b % W) + (a / W).abs_diff(b / W)) as i64
                                            * 12
                                })
                            {
                                target = atlas().capitals[enemy - 1]
                            }
                        }
                        let deploy = if !compound {
                            22
                        } else if self.tiles[target] == 0 {
                            [12, 18, 24][mode]
                        } else {
                            [32, 47, 62][mode]
                        };
                        self.execute(id, "attack", target, deploy);
                    }
                }
            }
            if bot && self.steps % 100 == 10 {
                self.admiral(id, &mut rng);
            }
            self.advance(id, compound);
            self.sail(id, compound);
            self.trade(id);
        }
        self.naval(&mut rng);
        if compound && self.steps < HOUR {
            return;
        }
        // A deadlocked pair can otherwise trade the same border indefinitely.
        if compound && self.steps >= 2 * HOUR {
            self.winner = (1..=N)
                .max_by_key(|&i| (self.realms[i].area, self.realms[i].pop))
                .unwrap();
            return;
        }
        if let Some(id) = (1..=N).find(|&id| {
            self.realms[id].area * 100 >= self.total * 55
                || (self.realms[id].area > 0
                    && self.realms.iter().filter(|r| r.area > 0).count() == 1)
        }) {
            self.winner = id
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resignation_transfers_control_even_while_connected() {
        let mut g = Game::new();
        let area = g.realms[1].area;
        assert!(g.command(1, "resign", 0, 0));
        assert!(g.realms[1].spectating());
        assert_eq!(g.realms[1].area, area);
        assert!(!g.command(1, "resign", 0, 0));
        assert!(!g.command(1, "tax", 10, 0));
        g.steps = 279;
        g.tick(&[true; N + 1]);
        assert_eq!(g.realms[1].build.iter().sum::<i64>(), 4);
        assert_eq!(g.realms[2].build.iter().sum::<i64>(), 3);
    }

    #[test]
    fn scripted_determinism() {
        fn run() -> u64 {
            use std::hash::{Hash, Hasher};
            let mut g = Game::desktop();
            g.seed = 23456;
            g.difficulty = 2;
            let mut seats = [false; N + 1];
            seats[1] = true;
            let mut hash = std::collections::hash_map::DefaultHasher::new();
            for tick in 0..3000 {
                if tick % 250 == 0 {
                    g.command(1, "attack", atlas().capitals[0] + 40 + tick / 25, 40);
                    g.command(1, "tax", tick / 100, 0);
                }
                g.desktop_tick(&seats);
                if tick % 500 == 499 {
                    serde_json::to_vec(&g.realms).unwrap().hash(&mut hash);
                    for realm in &g.realms {
                        realm.edge.hash(&mut hash);
                        realm.carry.hash(&mut hash);
                    }
                    g.winner.hash(&mut hash);
                }
            }
            hash.write(&g.tiles);
            hash.finish()
        }
        assert_eq!(run(), run());
    }
    #[test]
    fn friction_and_common_enemies_shift_opinion() {
        let mut g = Game::new();
        let t = g.realms[1]
            .edge
            .iter()
            .flat_map(|&i| adjacent(i))
            .find(|&j| g.tiles[j] == 0)
            .unwrap();
        g.tiles[t] = 2;
        g.steps = 30 * DAY;
        g.diplomacy_tick();
        assert_eq!(g.realms[2].relations[1].goodwill, -3);
        for id in [1, 2] {
            g.realms[id].waves.push(Order {
                target: atlas().capitals[2],
                enemy: 3,
                budget: 100,
                border: vec![],
                age: 0,
                fraction: 0.,
            });
        }
        g.steps += 30 * DAY;
        g.diplomacy_tick();
        assert!(g.realms[2].relations[1].goodwill > 0);
    }
    #[test]
    fn controls_and_territory() {
        let mut game = Game::new();
        assert!(!game.command(1, "levy", 76, 0));
        assert!(!game.command(2, "attack", usize::MAX, 50));
        assert!(!game.command(2, "attack", atlas().capitals[0], 50));
        assert!(game.command(2, "build", 1, 0));
        assert_eq!(game.realms[2].gold, 650);
        assert_eq!(game.realms[1].gold, 1250);
        let initial = game.realms[1].area;
        assert!(game.command(1, "attack", atlas().capitals[0] + 40, 35));
        for _ in 0..20 {
            game.tick(&[true; N + 1])
        }
        assert!(game.realms[1].area > initial);
        let mut board = atlas().map.to_vec();
        for code in game.snapshot() {
            board[code / 16] = (code % 16) as u8
        }
        assert_eq!(board, game.tiles);
        for (i, &capital) in atlas().capitals.iter().enumerate() {
            assert_eq!(game.tiles[capital] as usize, i + 1);
            assert_eq!(
                game.realms[i + 1].area,
                board.iter().filter(|&&v| v as usize == i + 1).count() as i64
            )
        }
    }
}
#[cfg(test)]
mod growth_tests {
    use super::*;
    #[test]
    fn desktop_compounds_and_respects_limits() {
        let mut r = Realm::new();
        r.area = 2400;
        r.levy = 70;
        let original = r.army;
        for _ in 0..100 {
            r.economy(true, 0)
        }
        let first = r.army - original;
        for _ in 0..100 {
            r.economy(true, 0)
        }
        assert!(r.army - original - first > first);
        assert!((r.army as f64 - original as f64 * 1.00375_f64.powi(200)).abs() < 5.);
        r.levy = 30;
        for _ in 0..1000 {
            r.economy(true, 0)
        }
        assert!((r.army - r.pop * 30 / 100).abs() < 5);
        r.gold = 0;
        r.tax = 0;
        r.build[2] = 0;
        let before = r.army;
        for _ in 0..20 {
            r.economy(true, 0)
        }
        assert!(r.army < before);
    }
}

#[cfg(test)]
mod naval_tests {
    use super::*;
    /// Walk realm `id` overland to its nearest coast.
    pub(super) fn reach_coast(g: &mut Game, id: usize) {
        let start = atlas().capitals[id - 1];
        let mut prev = std::collections::HashMap::new();
        prev.insert(start, start);
        let mut todo = std::collections::VecDeque::from([start]);
        while let Some(i) = todo.pop_front() {
            if coastal(i) {
                let mut j = i;
                while j != start {
                    g.claim(j, id);
                    j = prev[&j]
                }
                return;
            }
            for j in adjacent(i) {
                if !water(j) && !prev.contains_key(&j) {
                    prev.insert(j, i);
                    todo.push_back(j)
                }
            }
        }
    }
    #[test]
    fn fleets_sail_land_and_open_a_front() {
        let mut g = Game::desktop();
        let isle = (0..TILES)
            .find(|&i| atlas().map[i] != 255 && g.island(i) != g.island(atlas().capitals[0]))
            .unwrap();
        assert!(!g.command(1, "attack", isle, 20), "no coast yet, no ships");
        reach_coast(&mut g, 1);
        // A distant rival with no shared border: reachable only by sea.
        let e = (2..=N)
            .find(|&e| {
                !g.by_land(1, atlas().capitals[e - 1])
                    && g.voyage(1, atlas().capitals[e - 1]).is_some()
            })
            .expect("a rival across the water");
        let target = atlas().capitals[e - 1];
        g.realms[1].army = 40_000;
        g.realms[1].pop = 90_000;
        let army = g.realms[1].army;
        assert!(g.command(1, "attack", target, 60));
        assert_eq!(g.realms[1].fleets.len(), 1);
        let f = g.realms[1].fleets[0].clone();
        assert_eq!(g.realms[1].army, army - f.troops);
        assert!(f.route.len() >= 2 && f.length > 0.);
        // Every waypoint but the beach is open water.
        assert!(f.route[..f.route.len() - 1]
            .iter()
            .all(|&i| atlas().map[i] == 255));
        let beach = *f.route.last().unwrap();
        assert_eq!(g.island(beach), g.island(target));
        let humans = [true; N + 1];
        let ticks = (f.length / SAIL).ceil() as usize + 1;
        for _ in 0..ticks {
            g.desktop_tick(&humans);
        }
        assert!(g.realms[1].fleets.is_empty());
        assert!(g
            .tiles
            .iter()
            .enumerate()
            .any(|(i, &v)| v == 1 && g.island(i) == g.island(target)));
        // Survivors press inland toward the objective, through whoever holds the beach.
        let w = g.realms[1]
            .waves
            .iter()
            .find(|w| w.target == target)
            .expect("beachhead front");
        assert!(w.enemy == e || w.enemy == g.tiles[beach] as usize || w.enemy == 0);
        // An empty offshore island can be settled the same way.
        assert!(g.command(1, "attack", isle, 20));
        let f = g.realms[1].fleets.last().unwrap().clone();
        for _ in 0..(f.length / SAIL).ceil() as usize + 1 {
            g.desktop_tick(&humans);
        }
        assert_eq!(g.tiles[*f.route.last().unwrap()], 1);
        // Three transports at most.
        for _ in 0..3 {
            g.command(1, "attack", target, 10);
        }
        assert!(g.realms[1].fleets.len() <= MAX_FLEETS);
    }
}
#[cfg(test)]
mod river_tests {
    use super::*;
    #[test]
    fn rivers_reach_the_sea_and_slow_attackers() {
        let r = rivers();
        let wet = r.strength.iter().filter(|&&s| s >= FORD).count();
        let any = r.strength.iter().filter(|&&s| s > 0).count();
        println!(
            "river tiles {} (banks {}), {:.2}% of land",
            wet,
            any,
            100. * wet as f64 / atlas().base.iter().filter(|&&m| m != 255).count() as f64
        );
        assert!(wet > 1500, "rivers should be substantial");
        for &c in atlas().capitals.iter() {
            assert!(r.strength[cell(c)] == 0, "no river through a capital");
        }
        // Every river channel tile touches more channel or the sea, so rivers are continuous.
        let mouths = (0..TILES)
            .filter(|&i| r.strength[cell(i)] >= FORD && adjacent(i).iter().any(|&j| water(j)))
            .count();
        assert!(mouths > 0, "rivers flow into the sea");
        let ford = (0..TILES).find(|&i| r.strength[cell(i)] == 255).unwrap();
        let dry = (0..TILES)
            .find(|&i| !water(i) && r.strength[cell(i)] == 0)
            .unwrap();
        assert_eq!(toll(dry, 1., &[], true), (1., 1));
        assert_eq!(toll(ford, 1., &[], true), (FORD_COST, 2));
        assert_eq!(toll(ford, 1., &[ford], true), (FORD_COST * FORT_COST, 3));
        assert_eq!(
            toll(ford, 1., &[], false),
            (1., 1),
            "the web edition has no rivers"
        );
        if let Ok(path) = std::env::var("FRONT_RIVER_MAP") {
            let mut img = format!("P5 {} {} 255\n", W, TILES / W).into_bytes();
            img.extend((0..TILES).map(|i| {
                if water(i) {
                    40
                } else {
                    255 - r.strength[cell(i)] / 2
                }
            }));
            std::fs::write(path, img).unwrap();
        }
    }
}
#[cfg(test)]
mod fort_tests {
    use super::*;
    /// Realm 2 annexes the wilds around a point on realm 1's border, optionally with a fort there.
    fn battlefield(fortified: bool) -> (Game, usize) {
        let mut g = Game::desktop();
        // Fight on dry ground so only the fort makes a difference.
        let dry = |b: usize| {
            (0..TILES)
                .step_by(3)
                .all(|i| !fordable(i) || span(i, b) > 70.)
        };
        let b = (W..TILES - W)
            .find(|&i| g.tiles[i] == 0 && g.tiles[i - 1] == 1 && dry(i))
            .unwrap();
        for i in 0..TILES {
            if g.tiles[i] == 0 && span(i, b) < 45. {
                g.claim(i, 2)
            }
        }
        g.realms[2].gold = 500_000;
        if fortified {
            assert!(g.command(2, "fort", b + 6, 0));
            // Cover the whole field, whatever its shape on this map.
            for dz in [-26i32, 0, 26] {
                for dx in [26i32, 52] {
                    let at = (b + 6) as i32 + dx + dz * W as i32;
                    g.command(2, "fort", at as usize, 0);
                }
            }
        }
        (g, b)
    }
    #[test]
    fn forts_slow_and_bleed_attackers_and_change_hands() {
        let mut g = Game::desktop();
        let price = g.realms[1].fort_price();
        assert!(
            !g.command(1, "fort", atlas().capitals[1], 0),
            "only on your own land"
        );
        assert!(g.command(1, "fort", atlas().capitals[0], 0));
        assert_eq!(g.realms[1].gold, 1250 - price);
        assert!(g.realms[1].fort_price() > price);
        assert!(
            !g.command(1, "fort", atlas().capitals[0] + 3, 0),
            "too close to the first fort"
        );
        assert!(g.realms[1].fortified(atlas().capitals[0] + 20 * W));
        assert!(!g.realms[1].fortified(atlas().capitals[0] + 40 * W));

        let humans = [true; N + 1];
        let mut results = vec![];
        for fortified in [false, true] {
            let (mut g, b) = battlefield(fortified);
            let (area, army) = (g.realms[1].area, g.realms[1].army);
            g.realms[1].levy = 0; // no recruitment noise
            assert!(g.command(1, "attack", b, 60));
            for _ in 0..30 {
                g.desktop_tick(&humans);
            }
            let gained = g.realms[1].area - area;
            let lost = army - g.realms[1].army;
            results.push((gained, lost as f64 / gained.max(1) as f64));
        }
        let (open, walled) = (results[0], results[1]);
        println!("open {:?} walled {:?}", open, walled);
        assert!(
            walled.0 < open.0,
            "forts slow the advance {:?} {:?}",
            open,
            walled
        );
        assert!(
            walled.1 > open.1 * 1.5,
            "forts cost attackers more per tile {:?} {:?}",
            open,
            walled
        );

        // Taking the fort's tile captures the fort.
        let (mut g, b) = battlefield(true);
        g.claim(b + 6, 1);
        assert!(!g.realms[2].forts.contains(&(b + 6)));
        assert_eq!(g.realms[1].forts, vec![b + 6]);
    }
}
#[cfg(test)]
mod sea_tests {
    use super::*;
    fn harbor(g: &mut Game, id: usize) -> usize {
        super::naval_tests::reach_coast(g, id);
        let site = g
            .beaches
            .iter()
            .copied()
            .find(|&i| g.tiles[i] as usize == id && coastal(i))
            .unwrap();
        g.realms[id].gold += 5000;
        assert!(g.command(id, "port", site, 0));
        site
    }
    fn water_near(p: usize, reach: usize) -> usize {
        (0..TILES)
            .filter(|&i| water(i) && span(i, p) > 6. && span(i, p) < reach as f32)
            .min_by(|&a, &b| span(a, p).total_cmp(&span(b, p)))
            .unwrap()
    }
    #[test]
    fn routes_pay_both_ends_and_close_at_war() {
        let mut g = Game::desktop();
        let humans = [true; N + 1];
        let p1 = harbor(&mut g, 1);
        let p2 = harbor(&mut g, 2);
        assert!(!g.command(1, "port", p1 + 1, 0), "ports need spacing");
        let (gold1, gold2) = (g.realms[1].gold, g.realms[2].gold);
        assert!(g.command(1, "route", p2, 0));
        assert!(!g.command(1, "route", p2, 0), "one route per partner");
        let r = g.realms[1].routes[0].clone();
        assert!(r.sea && r.from == p1 && r.to == p2);
        assert!(r.path[1..r.path.len() - 1].iter().all(|&i| water(i)));
        assert_eq!(r.ships.len(), 1);
        let trip = (r.length / MERCHANT_SPEED).ceil() as usize + 1;
        // Freeze the economy so only trade moves gold.
        for k in [1, 2] {
            g.realms[k].tax = 0;
            g.realms[k].build[2] = 0;
        }
        g.realms[1].build[2] = 0;
        for _ in 0..trip {
            g.desktop_tick(&humans);
        }
        let cargo = r.cargo(0);
        assert_eq!(g.realms[1].ledger, cargo);
        assert_eq!(g.realms[2].ledger, cargo / 2);
        assert!(!g.realms[1].routes[0].ships.is_empty());
        let _ = (gold1, gold2);
        // An overland route between two inland capitals.
        assert!(g.command(3, "route", atlas().capitals[3], 0));
        assert!(!g.realms[3].routes[0].sea);
        // War closes the route.
        g.realms[2].waves.push(Order {
            target: atlas().capitals[0],
            enemy: 1,
            budget: 100,
            border: vec![],
            age: 0,
            fraction: 0.,
        });
        assert!(g.at_war(1, 2));
        g.trade(1);
        assert!(g.realms[1].routes.is_empty());
        assert!(!g.command(1, "route", p2, 0), "no trade while at war");
    }
    #[test]
    fn warships_duel_and_shell_transports() {
        let mut g = Game::desktop();
        let humans = [true; N + 1];
        let p1 = harbor(&mut g, 1);
        let spot = water_near(p1, 40);
        assert!(g.command(1, "warship", spot, 0));
        assert!(!g.command(1, "warship", p1, 0), "warships sail on water");
        // A rival warship materialises at the same station.
        let mut rival = g.realms[1].warships[0].clone();
        rival.route = vec![spot, spot];
        rival.length = 0.;
        g.realms[2].warships.push(rival);
        for _ in 0..400 {
            g.desktop_tick(&humans);
            if g.realms[1].warships.is_empty() || g.realms[2].warships.is_empty() {
                break;
            }
        }
        let survivors = g.realms[1].warships.len() + g.realms[2].warships.len();
        assert!(survivors <= 1, "the duel ends");
        assert_eq!(
            g.realms[1].losses[1] + g.realms[2].losses[1],
            2 - survivors as u32
        );
        // A transport parked under the guns of realm 3 loses troops every volley.
        let p3 = harbor(&mut g, 3);
        let guard = water_near(p3, 40);
        g.realms[3].gold += 5000;
        assert!(g.command(3, "warship", guard, 0));
        for _ in 0..200 {
            g.desktop_tick(&humans);
        }
        g.realms[4].fleets.push(Fleet {
            route: vec![guard, guard],
            length: 1e9,
            at: 0.,
            troops: 2000,
            target: atlas().capitals[2],
            launched: g.steps,
        });
        for _ in 0..8 {
            g.desktop_tick(&humans);
        }
        let f = &g.realms[4].fleets[0];
        assert!(f.troops < 2000 && f.troops > 0, "{}", f.troops);
        for _ in 0..400 {
            g.desktop_tick(&humans);
        }
        assert!(g.realms[4].fleets.is_empty());
        assert_eq!(g.realms[4].losses[0], 1);
        assert!(g.realms[3].prizes.0 >= 1);
    }
}

#[cfg(test)]
mod campaign_tests {
    use super::*;
    #[test]
    fn clock_and_era_unlocks() {
        let mut g = Game::desktop();
        let humans = [true; N + 1];
        g.steps = HOUR - 2;
        g.realms[1].area = g.total;
        g.desktop_tick(&humans);
        assert_eq!(g.winner, 0);
        assert_eq!(g.era(), 0);
        g.eras = true;
        assert_eq!(g.era(), 4);
        g.desktop_tick(&humans);
        assert_eq!(g.winner, 1);
        g.winner = 0;
        g.realms[1].area = g.total / 3;
        g.steps = 2 * HOUR - 1;
        g.desktop_tick(&humans);
        assert_eq!(g.winner, 1);
        for i in 0..5 {
            g.steps = i * HOUR / 5;
            assert_eq!(g.era(), i as usize);
            assert_eq!(g.merchant_speed(false), if i < 3 { 1. } else { 1.5 });
        }
        let mut a = Realm::new();
        let mut b = Realm::new();
        for _ in 0..20 {
            a.economy(true, 0);
            b.economy(true, 2);
        }
        assert!(b.food > a.food && b.gold > a.gold);
    }
    #[test]
    fn hand_drawn_road_delivers_and_roundtrips() {
        let mut g = Game::desktop();
        let a = atlas().capitals[0];
        let b = a + 17;
        g.claim(b, 2);
        let path = vec![a, a + 8 + W * 9, b];
        let initial = g.realms[1].gold;
        assert!(!g.build_road(1, vec![a, usize::MAX, b]));
        assert!(!g.build_road(1, vec![a, 0, b]));
        assert!(!g.build_road(1, vec![a, a + 1]));
        assert_eq!(initial, g.realms[1].gold);
        assert!(g.build_road(1, path.clone()));
        assert_eq!(g.realms[1].gold, initial - road_cost(&path));
        let route = &g.realms[1].routes[0];
        assert!(route.road && !route.sea);
        assert_eq!(route.path, path);
        let value = route.cargo(g.realms[1].build[2]);
        for _ in 0..30 {
            g.desktop_tick(&[true; N + 1])
        }
        assert_eq!(g.realms[1].ledger, value);
        assert_eq!(g.realms[2].ledger, value / 2);
        let runs = g.runs();
        g.load_runs(&runs);
        assert!(g.by_land(1, b));
        assert_eq!(g.tiles[b], 2);
    }
}

#[cfg(test)]
#[path = "game_rules_tests.rs"]
mod game_rules_tests;

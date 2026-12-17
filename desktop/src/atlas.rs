// Navigation and terrain share an immutable atlas. Ownership is independent
// for every tile inside each atlas cell; only that layer needs a full grid.
pub const SCALE: usize = 10;
pub const W: usize = CW * SCALE;
pub const H: usize = CH * SCALE;
pub const TILES: usize = W * H;
pub const CELLS: usize = CW * CH;
use serde::{Deserialize, Serialize};
use std::{
    cell::RefCell,
    rc::Rc,
    sync::{Arc, OnceLock},
};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum MapChoice {
    #[default]
    ShatteredIsles,
    Archipelago(u32),
    Continents(u32),
    Pangaea(u32),
}
impl Atlas {
    pub fn small_islands(&self) -> bool {
        matches!(self.choice, MapChoice::Archipelago(_))
    }
}
impl MapChoice {
    pub fn name(self) -> &'static str {
        match self {
            Self::ShatteredIsles => "Shattered Isles",
            Self::Archipelago(_) => "Archipelago",
            Self::Continents(_) => "Continents",
            Self::Pangaea(_) => "Pangaea",
        }
    }
    pub fn label(self) -> String {
        match self {
            Self::ShatteredIsles => self.name().into(),
            Self::Archipelago(n) | Self::Continents(n) | Self::Pangaea(n) => {
                format!("{} / {}", self.name(), n)
            }
        }
    }
}

pub struct Atlas {
    pub choice: MapChoice,
    pub base: Vec<u8>,
    pub capitals: [usize; 14],
    pub map: Vec<u8>,
    pub rivers: OnceLock<Arc<crate::game::Rivers>>,
}
// The simulation and renderer share one campaign on the main thread. Transport
// threads handle bytes only. Never retain a borrow across a campaign switch.
thread_local! {
    static ACTIVE: RefCell<Option<Rc<Atlas>>> = const { RefCell::new(None) };
}
pub fn atlas() -> Rc<Atlas> {
    ACTIVE.with(|slot| {
        slot.borrow_mut()
            .get_or_insert_with(|| Rc::new(build(MapChoice::default())))
            .clone()
    })
}
pub fn select_map(choice: MapChoice) {
    ACTIVE.with(|slot| {
        let mut active = slot.borrow_mut();
        if active.as_ref().is_some_and(|a| a.choice == choice) {
            return;
        }
        // Free the old 129.6 MB layer before allocating its replacement on wasm.
        *active = None;
        *active = Some(Rc::new(build(choice)));
    });
}
fn build(choice: MapChoice) -> Atlas {
    let (base, capitals) = match choice {
        MapChoice::ShatteredIsles => (
            include_bytes!(concat!(env!("OUT_DIR"), "/world.bin")).to_vec(),
            CAPITALS,
        ),
        _ => generate(choice),
    };
    let mut map = vec![0; W * H];
    for (i, &v) in base.iter().enumerate() {
        if v != 255 {
            continue;
        }
        let start = i % CW * SCALE + i / CW * SCALE * W;
        for z in 0..SCALE {
            let row = start + z * W;
            map[row..row + SCALE].fill(255);
        }
    }
    for (id, &c) in capitals.iter().enumerate() {
        for z in c / W - 31..=c / W + 31 {
            for x in c % W - 31..=c % W + 31 {
                let a = x as f32 - (c % W) as f32;
                let b = z as f32 - (c / W) as f32;

                let owned = if choice != MapChoice::ShatteredIsles {
                    a * a + b * b <= 26. * 26.
                } else {
                    let angle = a.atan2(b);
                    a.hypot(b * 1.08)
                        < 27. + 2. * (angle * 5. + id as f32).sin() + 1.6 * (angle * 3.).cos()
                };
                if owned {
                    assert_ne!(map[z * W + x], 255);
                    map[z * W + x] = id as u8 + 1;
                }
            }
        }
    }
    Atlas {
        choice,
        base,
        capitals,
        map,
        rivers: OnceLock::new(),
    }
}

// SplitMix64 with explicit wrapping and integer interpolation keeps the land mask
// independent of platform math libraries, pointer width and rand versions.
fn mix(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9e3779b97f4a7c15);
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d049bb133111eb);
    x ^ (x >> 31)
}
fn ripple(seed: u64, x: i32, y: i32, k: i32) -> i32 {
    let sample = |i: i32, j: i32| (mix(seed ^ ((i as u64) << 32) ^ j as u64) % 257) as i32 - 128;
    let lerp = |a, b, t| a + (b - a) * t / k;
    let (i, j) = (x / k, y / k);
    let row = |j| lerp(sample(i, j), sample(i + 1, j), x % k);
    lerp(row(j), row(j + 1), y % k)
}
fn generate(choice: MapChoice) -> (Vec<u8>, [usize; 14]) {
    // Jitter staggered rows, then grow lobes around them. Each group is
    // joined by a spanning tree of land bridges before the shoreline pass.
    let (seed, groups, radius) = match choice {
        MapChoice::Archipelago(n) => (n, 14, 115),
        MapChoice::Continents(n) => (n, 2, 134),
        MapChoice::Pangaea(n) => (n, 1, 157),
        MapChoice::ShatteredIsles => unreachable!(),
    };
    let seed = mix(seed as u64);
    let mut rng = seed;
    let mut jitter = |n: i32| {
        rng = mix(rng);
        (rng % (2 * n + 1) as u64) as i32 - n
    };
    let mut sites = vec![];
    for half in 0..if groups == 2 { 2 } else { 1 } {
        let rows = if groups == 2 { [2, 3, 2] } else { [5, 4, 5] };
        for (j, count) in rows.into_iter().enumerate() {
            for i in 0..count {
                let x = if groups == 2 {
                    360 + half * 720 + (2 * i + 1 - count) * 105
                } else {
                    720 + (2 * i + 1 - count) * 138
                };
                let y = 175 + 275 * j as i32;
                sites.push((x + jitter(29), y + jitter(33)));
            }
        }
    }
    let mut density = vec![-1000; CELLS];
    let mut stamp = |x: i32, y: i32, r: i32| {
        let reach = r + 40;
        for v in (y - reach).max(12)..(y + reach).min(CH as i32 - 12) {
            for u in (x - reach).max(12)..(x + reach).min(CW as i32 - 12) {
                let d = &mut density[v as usize * CW + u as usize];
                *d = (*d).max((r * r - (u - x).pow(2) - (v - y).pow(2)) / (2 * r));
            }
        }
    };
    for group in sites.chunks(14 / groups) {
        for (i, &(x, y)) in group.iter().enumerate() {
            stamp(x, y, radius + jitter(12));
            if let Some(&(a, b)) = group[..i]
                .iter()
                .min_by_key(|&&(a, b)| (x - a).pow(2) + (y - b).pow(2))
            {
                for t in 1..10 {
                    stamp(x + (a - x) * t / 10, y + (b - y) * t / 10, 84 + jitter(9));
                }
            }
        }
    }
    // A rough coastline over a guaranteed solid core. Preserve straits at
    // the continental divide and between neighboring archipelago islands.
    let mut base = vec![255; CELLS];
    for (i, d) in density.into_iter().enumerate() {
        if d < -40 {
            continue;
        }
        let (x, y) = ((i % CW) as i32, (i / CW) as i32);
        let irregular = ripple(seed, x, y, 78) / 5
            + ripple(!seed, x, y, 31) / 10
            + ripple(seed.rotate_left(17), x, y, 9) / 23;
        if d + irregular < 0 && d < 30 {
            continue;
        }
        if groups == 2 && (x - 720 - ripple(seed, 0, y, 94) / 5).abs() < 17 {
            continue;
        }
        if groups == 14 {
            let mut nearest = i32::MAX;
            let mut second = i32::MAX;
            for &(a, b) in &sites {
                let r = (x - a).pow(2) + (y - b).pow(2);
                second = second.min(nearest.max(r));
                nearest = nearest.min(r);
            }
            if second - nearest < 4900 {
                continue;
            }
        }
        base[i] = 0;
    }
    // Fill enclosed lakes: voyage targets the nearest beach, so all water
    // must be in one four-connected ocean, not just diagonally connected.
    let mut todo = vec![0usize];
    base[0] = 1;
    while let Some(i) = todo.pop() {
        for n in [i.wrapping_sub(1), i + 1, i.wrapping_sub(CW), i + CW] {
            if n < CELLS && base[n] == 255 {
                base[n] = 1;
                todo.push(n);
            }
        }
    }
    for v in &mut base {
        *v = if *v == 1 { 255 } else { 0 };
    }
    // Shuffle the seats independently of geography; host is not always NW.
    let mut capitals = std::array::from_fn(|i| {
        let (x, y) = sites[i];
        crate::game::center(y as usize * CW + x as usize)
    });
    for i in 1..14 {
        rng = mix(rng);
        capitals.swap(i, (rng % (i + 1) as u64) as usize);
    }
    (base, capitals)
}

#[cfg(test)]
mod map_tests {
    use super::*;
    use crate::game::{cell, coastal, rivers, Game};
    #[test]
    fn reproducible_and_bounded() {
        for choice in [
            MapChoice::Archipelago,
            MapChoice::Continents,
            MapChoice::Pangaea,
        ] {
            let first = generate(choice(0));
            let second = generate(choice(0));
            assert!(first == second);
            assert!(first.0 != generate(choice(u32::MAX)).0);
        }
        for invalid in [
            r#"{"Archipelago":-1}"#,
            r#"{"Pangaea":4294967296}"#,
            r#"{"Unknown":0}"#,
        ] {
            assert!(serde_json::from_str::<MapChoice>(invalid).is_err());
        }
    }
    #[test]
    fn capitals_reach_open_sea_and_each_other() {
        for (choice, count) in [
            (MapChoice::Archipelago(1), 14),
            (MapChoice::Continents(76), 2),
            (MapChoice::Pangaea(97), 1),
        ] {
            select_map(choice);
            let a = atlas();
            let mut g = Game::desktop();
            let rivers = rivers();
            assert!(rivers.strength.contains(&255), "{choice:?}");
            let islands = a.capitals.map(|c| g.island(c));
            assert_eq!(
                islands
                    .into_iter()
                    .collect::<std::collections::HashSet<_>>()
                    .len(),
                count
            );
            // Flood from the ocean rim, respecting four-way navigation.
            let mut ocean = vec![false; CELLS];
            let mut todo = vec![0usize];
            ocean[0] = true;
            while let Some(i) = todo.pop() {
                for j in [i.wrapping_sub(1), i + 1, i.wrapping_sub(CW), i + CW] {
                    if j < CELLS && !ocean[j] && a.base[j] == 255 && (j % CW).abs_diff(i % CW) <= 1
                    {
                        ocean[j] = true;
                        todo.push(j);
                    }
                }
            }
            assert!(a
                .base
                .iter()
                .enumerate()
                .all(|(i, &v)| ocean[i] == (v == 255)));
            let mut beaches = std::collections::HashMap::new();
            for i in CW..CELLS - CW {
                if a.base[i] != 255 && a.base[i - 1] == 255 {
                    let tile = crate::game::center(i) - SCALE / 2;
                    assert!(coastal(tile));
                    beaches.insert(g.island(tile), tile);
                }
            }
            for (i, c) in a.capitals.into_iter().enumerate() {
                assert_eq!(g.tiles[c] as usize, i + 1);
                assert_eq!(a.base[cell(c)], 0);
                assert!(g.island(c) != 0 && beaches.contains_key(&g.island(c)));
                assert_eq!(rivers.strength[cell(c)], 0);
                assert_eq!(g.realms[i + 1].area, g.realms[1].area);
                for &other in &a.capitals[..i] {
                    assert!(
                        (c % W).abs_diff(other % W).pow(2) + (c / W).abs_diff(other / W).pow(2)
                            > 1400 * 1400
                    );
                }
            }
            // Simulate reaching a port on the starting island. Exercise the
            // actual fleet navigator, including its nearest-beach selection.
            if count > 1 {
                g.tiles[beaches[&islands[0]]] = 1;
                let target = a
                    .capitals
                    .iter()
                    .copied()
                    .find(|&c| g.island(c) != islands[0])
                    .unwrap();
                let path = g.voyage(1, target).expect("navigable sea route");
                assert_eq!(g.island(*path.last().unwrap()), g.island(target));
                assert!(path[..path.len() - 1].iter().all(|&i| g.tiles[i] == 255));
            }
        }
    }
}

use crate::{game::*, Place};

// Only the player's preferences survive a new campaign. A replay never clears completion.
const FINISHED: u8 = 1;
const SHORE: u8 = 2;
const FORT: u8 = 4;
const FRONTS: u8 = 8;

#[cfg(all(not(test), not(target_arch = "wasm32")))]
fn preferences(save: Option<u8>) -> u8 {
    let Some(path) = crate::settings::settings_path().map(|p| p.with_file_name("tutorial.txt")) else {
        return 0;
    };
    if let Some(bits) = save {
        let _ = path.parent().map(std::fs::create_dir_all);
        let _ = std::fs::write(path, bits.to_string());
        bits
    } else {
        std::fs::read_to_string(path)
            .ok()
            .and_then(|s| s.trim().parse().ok())
            .unwrap_or(0)
    }
}

#[cfg(all(not(test), target_arch = "wasm32"))]
fn preferences(save: Option<u8>) -> u8 {
    #[link(wasm_import_module = "env")]
    extern "C" {
        fn front_tutorial(value: i32) -> i32;
    }
    unsafe { front_tutorial(save.map_or(-1, i32::from)) as u8 }
}

#[cfg(test)]
fn preferences(save: Option<u8>) -> u8 {
    save.unwrap_or_default()
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Action {
    Play,
    Expand,
    Build,
    Construct,
    Navigate,
    Force,
    Attack,
}
use Action::*;
const STEPS: [Action; 7] = [Play, Expand, Build, Construct, Navigate, Force, Attack];

#[derive(Default)]
pub struct Tutorial {
    seen: u8,
    solo: bool,
    guiding: bool,
    actions: u8,
    initial_force: usize,
    hint: Option<(&'static str, f64)>,
}

impl Tutorial {
    pub fn load() -> Self {
        Self {
            seen: preferences(None),
            ..Self::default()
        }
    }

    pub fn finished(&self) -> bool {
        self.seen & FINISHED != 0
    }

    pub fn start(&mut self, guided: bool, force: usize) {
        self.solo = true;
        self.guiding = guided;
        if !guided && !self.finished() {
            self.finish();
        }
        self.initial_force = force;
        self.actions = 0;
    }

    pub fn multiplayer(&mut self) {
        self.solo = false;
        self.guiding = false;
        self.hint = None;
    }

    pub fn finish(&mut self) {
        self.guiding = false;
        self.seen |= FINISHED;
        preferences(Some(self.seen));
    }

    // Credit early actions too: e.g. attacking while paused also starts the clock,
    // but isn't itself a Play input. Don't make players buy a second building.
    pub fn record(&mut self, action: Action) {
        if self.guiding {
            self.actions |= 1 << action as u8;
        }
    }

    fn next(&self) -> Option<Action> {
        STEPS
            .into_iter()
            .find(|&action| self.actions & (1 << action as u8) == 0)
    }

    pub fn prompt(
        &mut self,
        panel: usize,
        placing: Option<Place>,
        paused: bool,
        force: usize,
        now: f64,
    ) -> Option<(String, &'static str)> {
        if !self.guiding {
            return None;
        }
        if panel == 1 {
            self.record(Build);
        }
        if force != self.initial_force {
            self.record(Force);
        }
        let Some(step) = self.next() else {
            self.finish();
            self.hint = Some(("Tutorial complete. Press Esc for Controls.", now + 6.));
            return None;
        };
        let text = match step {
            Play if !paused => {
                "Your order started the clock. Space pauses it; press again to play."
            }
            Play => "Press Space to start the clock. Tab cycles game speed.",
            Build => "Open Build with 2 to invest your gold.",
            Construct if panel == 1 => {
                "Choose Place beside Fort, or buy a Farm with its gold button."
            }
            Construct => placing.map_or(
                "Press F, then click your land to place a fort. Or buy a Farm in Build.",
                Place::prompt,
            ),
            Navigate => "Click the minimap to travel, or press H to center your capital.",
            Force => "Use [ or ] to change the share of free troops sent with each order.",
            _ if panel != 0 => "Press 1 to return to the map.",
            _ if placing.is_some() => "Finish placement or press Esc to cancel it.",
            Expand => "Click neutral land just outside your border to expand.",
            Attack => "Expand toward a rival. When borders meet, click their land to attack.",
        };
        Some((
            format!("Guide  {}/{}", self.actions.count_ones() + 1, STEPS.len()),
            text,
        ))
    }

    pub fn hint(&mut self, me: &Realm, hover: Option<usize>, now: f64) -> Option<&'static str> {
        if !self.solo || self.guiding {
            return None;
        }
        if let Some((text, until)) = self.hint {
            if now < until {
                return Some(text);
            }
            self.hint = None;
        }
        let (flag, text) =
            if self.seen & SHORE == 0 && hover.is_some_and(|i| atlas().map[i] == 255 || coastal(i)) {
                (
                    SHORE,
                    "Once you hold a coast, click a distant shore to send a fleet.",
                )
            } else if self.seen & FRONTS == 0 && !me.waves.is_empty() {
                (
                    FRONTS,
                    "Click a front to visit it. Use its x to recall one front, or R for all.",
                )
            } else if self.seen & FORT == 0 && me.forts.is_empty() && me.gold >= me.fort_price() {
                (
                    FORT,
                    "You can afford a fort. Press F and click your land to defend a border.",
                )
            } else {
                return None;
            };
        self.seen |= flag;
        preferences(Some(self.seen));
        self.hint = Some((text, now + 7.));
        Some(text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn early_actions_count_once_and_placement_requires_construction() {
        let mut guide = Tutorial::default();
        guide.start(true, 35);
        guide.record(Expand);
        guide.record(Expand);
        assert_eq!(guide.next(), Some(Play));
        guide.record(Play);
        assert_eq!(guide.next(), Some(Build));
        guide.prompt(1, None, false, 35, 0.);
        guide.prompt(0, Some(Place::Fort), false, 35, 1.);
        assert_eq!(guide.next(), Some(Construct));
        guide.record(Construct);
        guide.record(Navigate);
        assert_eq!(guide.next(), Some(Force));
        guide.prompt(0, None, false, 40, 2.);
        assert_eq!(guide.next(), Some(Attack));
        guide.record(Attack);
        assert!(guide.prompt(0, None, false, 40, 3.).is_none());
        assert!(guide.finished());
    }

    #[test]
    fn hints_expire_once_and_stay_hidden_in_multiplayer() {
        let game = Game::desktop();
        let me = &game.realms[1];
        let mut guide = Tutorial::default();
        guide.start(false, 35);
        let text = guide.hint(me, None, 0.).unwrap();
        assert!(text.contains("fort"));
        assert_eq!(guide.hint(me, None, 5.), Some(text));
        assert_eq!(guide.hint(me, None, 8.), None);
        let sea = atlas().map.iter().position(|&tile| tile == 255);
        assert!(guide.hint(me, sea, 9.).unwrap().contains("fleet"));
        guide.multiplayer();
        assert_eq!(guide.hint(me, sea, 10.), None);
        guide.start(false, 35);
        assert_eq!(guide.hint(me, sea, 11.), None);
    }

    #[test]
    fn skip_replay_and_network_transition() {
        let mut guide = Tutorial::default();
        guide.start(false, 35);
        assert!(guide.finished());
        assert!(guide.prompt(0, None, true, 35, 0.).is_none());
        guide.start(true, 35);
        assert!(guide.prompt(0, None, true, 35, 0.).is_some());
        guide.multiplayer();
        assert!(guide.prompt(0, None, true, 35, 0.).is_none());
        assert!(!guide.solo);
    }
}

//! Local presentation and input preferences, independent of match/network state.
use macroquad::prelude::KeyCode::{self, *};
use std::cell::Cell;

pub const ACTIONS: [(KeyCode, &str); 22] = [
    (W, "Pan up"),
    (A, "Pan left"),
    (S, "Pan down"),
    (D, "Pan right"),
    (Q, "Orbit left"),
    (E, "Orbit right"),
    (T, "Tilt up"),
    (G, "Tilt down"),
    (Key1, "Conquer"),
    (Key2, "Build"),
    (Key3, "Economy"),
    (Key4, "Trade"),
    (F, "Fort"),
    (P, "Port"),
    (N, "Warship"),
    (Y, "Route"),
    (B, "Road"),
    (Space, "Pause"),
    (Tab, "Speed"),
    (H, "Home"),
    (R, "Recall"),
    (X, "Grid"),
];
// Excludes M (music), modifiers, editing, menu and graphics shortcuts.
const AVAILABLE: &[KeyCode] = &[
    A, B, C, D, E, F, G, H, I, J, K, L, N, O, P, Q, R, S, T, U, V, W, X, Y, Z, Key0, Key1, Key2,
    Key3, Key4, Key5, Key6, Key7, Key8, Key9, Space, Tab, Up, Down, Left, Right,
];
pub const SCALES: [usize; 7] = [0, 75, 100, 125, 150, 175, 200];
pub const PALETTES: [&str; 3] = ["Original", "Deuteranopia / Protanopia", "Tritanopia"];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Options {
    pub palette: usize,
    pub borders: bool,
    pub scale: usize,
    pub keys: [KeyCode; ACTIONS.len()],
}
impl Default for Options {
    fn default() -> Self {
        Self {
            palette: 0,
            borders: false,
            scale: 0,
            keys: ACTIONS.map(|a| a.0),
        }
    }
}
thread_local! { static CURRENT: Cell<Options> = Cell::new(Options::default()); }
pub fn current() -> Options {
    CURRENT.with(Cell::get)
}
pub fn name(k: KeyCode) -> String {
    format!("{k:?}").trim_start_matches("Key").into()
}
impl Options {
    // The original key is the stable action identifier, never the displayed binding.
    pub fn key(&self, action: KeyCode) -> KeyCode {
        self.keys[ACTIONS.iter().position(|a| a.0 == action).unwrap()]
    }
    pub fn hint(&self, action: KeyCode) -> String {
        name(self.key(action))
    }
    pub fn bind(&mut self, index: usize, key: KeyCode) -> Result<(), String> {
        if !AVAILABLE.contains(&key) {
            return Err("Use a letter (except M), digit, arrow, Space or Tab".into());
        }
        if let Some(other) = self.keys.iter().position(|&k| k == key) {
            if other != index {
                return Err(format!(
                    "{} is already assigned to {}",
                    name(key),
                    ACTIONS[other].1
                ));
            }
        }
        self.keys[index] = key;
        Ok(())
    }
    pub fn factor(&self, w: f32, h: f32, modal: bool) -> f32 {
        // Macroquad screen dimensions already account for device pixel ratio.
        let fit = (w / 1280.).min(h / 760.);
        if self.scale == 0 {
            return fit.min(1.5);
        }
        let limit = if modal { (w / 540.).min(h / 520.) } else { fit };
        (self.scale as f32 / 100.).min(limit)
    }
    fn parse(text: &str) -> Self {
        let mut result = Self::default();
        for line in text.lines() {
            let Some((field, value)) = line.split_once('=') else {
                continue;
            };
            match field {
                "palette" => {
                    result.palette = value
                        .parse()
                        .ok()
                        .filter(|&n| n < PALETTES.len())
                        .unwrap_or(0)
                }
                "borders" => result.borders = value == "on",
                "ui_scale" => {
                    result.scale = value
                        .parse()
                        .ok()
                        .filter(|n| SCALES.contains(n))
                        .unwrap_or(0)
                }
                "bindings" => {
                    let mut keys = Vec::new();
                    for token in value.split(',') {
                        let Some(&key) = AVAILABLE.iter().find(|&&k| name(k) == token) else {
                            break;
                        };
                        if keys.contains(&key) {
                            break;
                        }
                        keys.push(key);
                    }
                    if let Ok(valid) = keys.try_into() {
                        result.keys = valid;
                    }
                }
                _ => {}
            }
        }
        result
    }
    fn encode(&self) -> String {
        format!(
            "palette={}\nborders={}\nui_scale={}\nbindings={}\n",
            self.palette,
            if self.borders { "on" } else { "off" },
            self.scale,
            self.keys.map(name).join(",")
        )
    }
    pub fn save(self) {
        CURRENT.with(|c| c.set(self));
        let text = self.encode();
        #[cfg(not(target_arch = "wasm32"))]
        crate::audio::save_lines(&text);
        #[cfg(target_arch = "wasm32")]
        unsafe {
            front_access(text.as_ptr() as *mut u8, text.len(), true);
        }
    }
}
#[cfg(target_arch = "wasm32")]
#[link(wasm_import_module = "env")]
extern "C" {
    fn front_access(ptr: *mut u8, len: usize, write: bool) -> usize;
}
pub fn load() {
    #[cfg(not(target_arch = "wasm32"))]
    let text = crate::audio::settings_path()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .unwrap_or_default();
    #[cfg(target_arch = "wasm32")]
    let text = {
        let mut buf = [0; 512];
        let len = unsafe { front_access(buf.as_mut_ptr(), buf.len(), false) };
        String::from_utf8_lossy(&buf[..len]).into_owned()
    };
    CURRENT.with(|c| c.set(Options::parse(&text)));
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rebind_and_round_trip() {
        let mut prefs = Options {
            scale: 175,
            palette: 2,
            borders: true,
            ..Default::default()
        };
        assert!(prefs.bind(0, A).is_err());
        assert!(prefs.bind(0, M).is_err());
        prefs.bind(0, Up).unwrap();
        prefs.bind(1, W).unwrap();
        assert_eq!(prefs.hint(A), "W");
        assert_eq!(prefs.hint(W), "Up");
        assert_eq!(Options::parse(&prefs.encode()), prefs);
        assert_eq!(
            Options::parse("bindings=W,W\nui_scale=999\npalette=3"),
            Options::default()
        );
    }
    #[test]
    fn layout_fits() {
        for scale in SCALES {
            let prefs = Options {
                scale,
                ..Default::default()
            };
            for (w, h) in [(640., 480.), (1080., 1920.), (3840., 2160.)] {
                let s = prefs.factor(w, h, false);
                assert!(1280. * s <= w + 0.01 && 760. * s <= h + 0.01);
                let s = prefs.factor(w, h, true);
                assert!(506. * s <= w && 488. * s <= h);
            }
        }
    }
}

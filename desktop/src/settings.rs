//! Preferences are changed by local controls, never by network snapshots.
use std::{cell::RefCell, collections::BTreeMap, str::FromStr};

type Values = BTreeMap<String, String>;

fn parse(text: &str) -> Values {
    text.lines()
        .filter_map(|line| line.split_once('='))
        .map(|(k, v)| (k.trim(), v.trim()))
        .filter(|(k, _)| !k.is_empty())
        .map(|(k, v)| (k.to_owned(), v.to_owned()))
        .collect()
}

fn serialize(values: &Values) -> String {
    use std::fmt::Write;
    let mut text = String::new();
    for (key, value) in values {
        writeln!(text, "{key}={value}").unwrap();
    }
    text
}

// Keep changes for the session even if persistent storage is unavailable.
thread_local! {
    static VALUES: RefCell<Values> = RefCell::new(parse(&load().unwrap_or_default()));
}

pub fn get<T: FromStr>(key: &str) -> Option<T> {
    VALUES.with(|values| values.borrow().get(key)?.parse().ok())
}

pub fn flag(key: &str, default: bool) -> bool {
    match get::<String>(key).as_deref() {
        Some("on") => true,
        Some("off") => false,
        _ => default,
    }
}

pub fn set_flag(key: &str, enabled: bool) {
    set(key, if enabled { "on" } else { "off" });
}

pub fn set(key: &str, value: impl ToString) {
    let value = value.to_string();
    if key.trim().is_empty() || key.contains(['=', '\r', '\n']) || value.contains(['\r', '\n']) {
        return;
    }
    VALUES.with(|values| {
        let mut values = values.borrow_mut();
        if values.get(key) != Some(&value) {
            values.insert(key.into(), value);
            save(&serialize(&values));
        }
    });
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn settings_path() -> Option<std::path::PathBuf> {
    let base = if cfg!(windows) {
        std::env::var_os("APPDATA").map(|p| std::path::PathBuf::from(p).join("OffensiveFront"))
    } else {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(std::path::PathBuf::from)
            .or_else(|| {
                std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".config"))
            })
            .map(|p| p.join("offensive-front"))
    };
    base.map(|b| b.join("settings.txt"))
}

#[cfg(not(target_arch = "wasm32"))]
fn load() -> Option<String> {
    std::fs::read_to_string(settings_path()?).ok()
}

#[cfg(not(target_arch = "wasm32"))]
fn save(text: &str) {
    if let Some(path) = settings_path() {
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let _ = std::fs::write(path, text);
    }
}

#[cfg(target_arch = "wasm32")]
#[link(wasm_import_module = "env")]
extern "C" {
    fn front_settings_load(ptr: *mut u8, capacity: usize) -> usize;
    fn front_settings_save(ptr: *const u8, len: usize);
}

#[cfg(target_arch = "wasm32")]
fn load() -> Option<String> {
    let len = unsafe { front_settings_load(std::ptr::null_mut(), 0) };
    let mut bytes = vec![0; len];
    let written = unsafe { front_settings_load(bytes.as_mut_ptr(), len) };
    if written > len {
        return None;
    }
    bytes.truncate(written);
    String::from_utf8(bytes).ok()
}

#[cfg(target_arch = "wasm32")]
fn save(text: &str) {
    unsafe { front_settings_save(text.as_ptr(), text.len()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_legacy_audio_and_skips_malformed_lines() {
        let values = parse(" music=off\r\neffects=on\r\ninvalid\n=empty\n");
        assert_eq!(values.len(), 2);
        assert_eq!(values["music"], "off");
        assert_eq!(values["effects"], "on");
    }

    #[test]
    fn edits_preserve_unknown_keys_and_embedded_equals() {
        let mut values = parse("future=é=a\nspeed=1\nspeed=3");
        assert_eq!(values["speed"], "3");
        values.insert("speed".into(), "6".into());
        assert_eq!(serialize(&values), "future=é=a\nspeed=6\n");
        assert_eq!(parse(&serialize(&values)), values);
    }
}

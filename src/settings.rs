//! M5 settings (PLAN.md §5): a tiny settings file under `host.data_dir()` — today just the
//! sound toggle (`sound: bool`; M6 will add the camera-zoom step). Same posture as
//! `saves.rs`: plain whitespace-separated text, no serde; missing or corrupt → the caller
//! falls back to defaults and logs, never a panic.
//!
//! Every function here is plain file IO over a caller-supplied directory, so the whole
//! layer is headless-testable (`tests/settings.rs`) with temp directories — no PengVIn
//! process needed (AGENTS.md §5).

use std::fs;
use std::path::PathBuf;

/// File name under the data dir (kept here so lib.rs and the tests agree).
pub const SETTINGS_FILE: &str = "settings.txt";

fn path(dir: &str, name: &str) -> PathBuf {
    PathBuf::from(dir).join(name)
}

/// M5 settings: sound on/off today; M6 adds the camera-zoom step. `Default` is the
/// fallback for a missing or corrupt file — sound starts **on** (the M5 acceptance tour
/// toggles it off and back on, and a first run should make noise).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Settings {
    pub sound_on: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self { sound_on: true }
    }
}

impl Settings {
    /// Format v1: two whitespace-separated tokens — the version digit, then the sound
    /// flag (`1` on, `0` off). The leading version digit lets future fields migrate
    /// (same idea as the save format, PLAN.md §5 M3).
    fn encode(&self) -> String {
        format!("1 {}\n", u8::from(self.sound_on))
    }

    /// Strict inverse: exactly two tokens, version 1, flag 0 or 1 — anything else is
    /// corrupt (the caller falls back to defaults and logs).
    fn decode(s: &str) -> Option<Self> {
        let t: Vec<&str> = s.split_whitespace().collect();
        if t.len() != 2 || t[0] != "1" || (t[1] != "0" && t[1] != "1") {
            return None;
        }
        Some(Self { sound_on: t[1] == "1" })
    }
}

/// Write the settings to `<dir>/settings.txt`, replacing any previous content. One small
/// sync write on the caller's thread — same cost class as the save file (PLAN.md §4).
pub fn save_settings(dir: &str, st: &Settings) -> std::io::Result<()> {
    fs::write(path(dir, SETTINGS_FILE), st.encode())
}

/// Read `<dir>/settings.txt`. `None` when missing or corrupt — the caller starts from
/// [`Settings::default`] and logs it (same fallback policy as the save file).
pub fn load_settings(dir: &str) -> Option<Settings> {
    Settings::decode(&fs::read_to_string(path(dir, SETTINGS_FILE)).ok()?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_default_to_sound_on() {
        assert!(Settings::default().sound_on, "a first run makes noise");
    }

    #[test]
    fn encode_decode_round_trips_both_flags() {
        for st in [Settings { sound_on: true }, Settings { sound_on: false }] {
            assert_eq!(Settings::decode(&st.encode()), Some(st), "{st:?}");
        }
    }

    #[test]
    fn decode_rejects_every_flavour_of_corruption() {
        for garbage in ["", "not settings", "1", "1 1 1", "2 1", "0 1", "1 2", "1 x", "1 -1", "1 01"] {
            assert!(Settings::decode(garbage).is_none(), "garbage must not decode: {garbage:?}");
        }
    }
}
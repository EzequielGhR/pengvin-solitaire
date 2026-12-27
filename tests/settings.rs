//! M5 acceptance tests for the settings layer (PLAN.md §5): the sound toggle persists
//! across app restarts (the file is the bridge, like the save and stats files), and
//! missing/corrupt settings fall back to defaults instead of panicking.
//! Headless: temp directories only, no PengVIn process (AGENTS.md §5).

use std::fs;
use std::path::PathBuf;

use pengvin_solitaire::settings::{self, Settings, SETTINGS_FILE};

/// A unique temp directory for one test, removed on drop.
struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let mut p = std::env::temp_dir();
        p.push(format!("pengvin-solitaire-it-{}-{}-{}", tag, std::process::id(), nanos));
        fs::create_dir_all(&p).expect("temp dir must be creatable");
        TempDir(p)
    }
    fn path(&self) -> &str {
        self.0.to_str().expect("temp path is valid UTF-8")
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn the_sound_toggle_persists_across_restarts() {
    // M5 acceptance: muting works and the setting survives — session 1 mutes, the file is
    // the bridge, session 2 comes up muted; unmuting in session 2 sticks too.
    let dir = TempDir::new("settings");

    // Session 1: first run — no file yet → defaults (sound on). Mute it on the way out.
    let st = settings::load_settings(dir.path()).unwrap_or_default();
    assert!(st.sound_on, "a first run starts with sound on");
    let muted = Settings { sound_on: false };
    settings::save_settings(dir.path(), &muted).expect("settings on close");
    assert!(std::path::Path::new(dir.path()).join(SETTINGS_FILE).exists());

    // Session 2: the file is the bridge.
    assert_eq!(settings::load_settings(dir.path()), Some(muted), "mute persists");

    // Session 3: unmuting sticks as well.
    settings::save_settings(dir.path(), &Settings::default()).expect("re-save");
    assert_eq!(settings::load_settings(dir.path()), Some(Settings::default()));
}

#[test]
fn corrupt_settings_fall_back_instead_of_panicking() {
    // Same posture as the save/stats files (PLAN.md §6 risk 5): garbage → None → the
    // caller uses defaults and logs. The fallback is per-call, not sticky.
    let dir = TempDir::new("corrupt");
    assert!(settings::load_settings(dir.path()).is_none(), "no settings file yet");

    for garbage in ["not settings", "", "1", "2 1", "1 2", "1 x"] {
        fs::write(std::path::Path::new(dir.path()).join(SETTINGS_FILE), garbage).expect("rewrite");
        assert!(settings::load_settings(dir.path()).is_none(), "garbage must not load: {garbage:?}");
    }

    // A valid write after corruption loads fine.
    settings::save_settings(dir.path(), &Settings { sound_on: false }).expect("save");
    assert_eq!(settings::load_settings(dir.path()), Some(Settings { sound_on: false }));
}
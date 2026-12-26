//! M3 acceptance tests for the persistence layer (PLAN.md §5): the save file resumes the
//! exact state across "sessions" (put the phone away → reopen), the stats file accumulates
//! across game restarts, and corrupt/missing files fall back instead of panicking.
//! Headless: temp directories only, no PengVIn process (AGENTS.md §5).

use std::fs;
use std::path::PathBuf;

use pengvin_solitaire::game::{Game, Pile};
use pengvin_solitaire::saves::{self, SAVE_FILE, STATS_FILE};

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
fn putting_the_phone_away_and_reopening_resumes_the_exact_state() {
    // M3 acceptance: mid-game state survives a close/open cycle — piles AND move counter.
    let dir = TempDir::new("resume");
    let mut g = Game::new(2026);
    for _ in 0..9 {
        assert!(g.draw());
    }
    // Play one legal move if the deal offers one, so the saved state isn't draws-only.
    if let Some(&top) = g.waste.last() {
        for p in 0..7 {
            if g.can_place(top, Pile::Tableau(p)) && g.move_run(Pile::Waste, 0, Pile::Tableau(p)) {
                break;
            }
        }
    }
    let moves_before = g.moves;
    saves::save_game(dir.path(), &g).expect("save on close");

    // "Reopen": a fresh load must reproduce the state exactly and stay playable.
    let resumed = saves::load_game(dir.path()).expect("resume on open");
    assert_eq!(resumed.stock, g.stock);
    assert_eq!(resumed.waste, g.waste);
    assert_eq!(resumed.tableau, g.tableau);
    assert_eq!(resumed.foundations, g.foundations);
    assert_eq!(resumed.moves, moves_before, "the move counter resumes (best-moves stats depend on it)");

    // The save file lands where the contract says, and re-saving replaces it.
    assert!(std::path::Path::new(dir.path()).join(SAVE_FILE).exists());
    saves::save_game(dir.path(), &resumed).expect("re-save");
    assert_eq!(saves::load_game(dir.path()).map(|g| g.encode()), Some(g.encode()));
}

#[test]
fn stats_persist_across_game_restarts() {
    // M3 acceptance: stats survive the app's lifetime — played counts fresh deals, wins and
    // best-moves accumulate across restarts.
    let dir = TempDir::new("stats");
    let mut st = saves::load_stats(dir.path()).unwrap_or_default();
    assert_eq!((st.played, st.wins, st.best_moves), (0, 0, 0), "first run starts at zero");

    // "Session 1": deal twice, win once.
    st.note_game();
    st.note_game();
    st.note_win(150);
    saves::save_stats(dir.path(), &st).expect("stats on close");

    // "Session 2": the file is the bridge — continue from what's on disk.
    let mut st = saves::load_stats(dir.path()).expect("stats resume");
    assert_eq!((st.played, st.wins, st.best_moves), (2, 1, 150));
    st.note_game();
    st.note_win(120); // new best
    st.note_win(300); // worse: wins still counts, best_moves does not budge
    saves::save_stats(dir.path(), &st).expect("stats on close");

    let st = saves::load_stats(dir.path()).expect("stats resume again");
    assert_eq!((st.played, st.wins, st.best_moves), (3, 3, 120));
}

#[test]
fn corrupt_files_fall_back_instead_of_panicking() {
    // PLAN.md §6 risk 5: unknown version / garbage → None → the caller deals fresh.
    let dir = TempDir::new("corrupt");
    fs::write(std::path::Path::new(dir.path()).join(SAVE_FILE), "9 9 9").expect("write");
    fs::write(std::path::Path::new(dir.path()).join(STATS_FILE), "\u{ffff} not stats").expect("write");
    assert!(saves::load_game(dir.path()).is_none(), "corrupt save → None");
    assert!(saves::load_stats(dir.path()).is_none(), "corrupt stats → None");
    // A valid save written after corruption loads fine — the fallback is per-call, not sticky.
    saves::save_game(dir.path(), &Game::new(1)).expect("save");
    assert!(saves::load_game(dir.path()).is_some());
}

//! M3 persistence (PLAN.md §5): one save file (the game state) + one stats file under
//! `host.data_dir()`. Plain whitespace-separated text, no serde — the save format itself
//! lives in `Game::encode`/`decode` (versioned, format v1 = 67 tokens).
//!
//! Every function here is plain file IO over a caller-supplied directory, so the whole
//! layer is headless-testable (`tests/saves.rs`) with temp directories — no PengVIn
//! process needed (AGENTS.md §5).

use std::fs;
use std::path::PathBuf;

use crate::game::Game;

/// File names under the data dir (kept here so lib.rs and the tests agree).
pub const SAVE_FILE: &str = "save.txt";
pub const STATS_FILE: &str = "stats.txt";

fn path(dir: &str, name: &str) -> PathBuf {
    PathBuf::from(dir).join(name)
}

/// Write the game to `<dir>/save.txt`. One small sync write on the caller's thread is
/// fine at this size (PLAN.md §4); a hiccup here would move to a write-behind thread.
pub fn save_game(dir: &str, g: &Game) -> std::io::Result<()> {
    fs::write(path(dir, SAVE_FILE), g.encode())
}

/// Read `<dir>/save.txt` back. `None` when missing, truncated, or malformed — including
/// a version digit this build doesn't know (PLAN.md §6 risk 5: the caller falls back to
/// a fresh game and logs it).
pub fn load_game(dir: &str) -> Option<Game> {
    Game::decode(&fs::read_to_string(path(dir, SAVE_FILE)).ok()?)
}

/// M3 stats (PLAN.md §5): games played (fresh deals), wins, and the best (lowest) move
/// count among wins. `best_moves == 0` means "no wins yet" — a won game always has moves.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Stats {
    pub played: u64,
    pub wins: u64,
    pub best_moves: u64,
}

impl Stats {
    /// Record one fresh deal (NEW GAME, or RESUME that found no save).
    pub fn note_game(&mut self) {
        self.played += 1;
    }

    /// Record one win with its final move count; `best_moves` keeps the minimum.
    pub fn note_win(&mut self, moves: u32) {
        self.wins += 1;
        let m = moves as u64;
        if self.best_moves == 0 || m < self.best_moves {
            self.best_moves = m;
        }
    }

    /// Format v1: three whitespace-separated tokens — `played wins best_moves`.
    fn encode(&self) -> String {
        format!("{} {} {}\n", self.played, self.wins, self.best_moves)
    }

    /// Strict inverse: exactly three non-negative integer tokens, nothing else.
    fn decode(s: &str) -> Option<Self> {
        let t: Vec<u64> = s.split_whitespace().map(|x| x.parse().ok()).collect::<Option<Vec<u64>>>()?;
        if t.len() != 3 {
            return None;
        }
        Some(Stats {
            played: t[0],
            wins: t[1],
            best_moves: t[2],
        })
    }
}

/// Write the stats to `<dir>/stats.txt`, replacing any previous content.
pub fn save_stats(dir: &str, st: &Stats) -> std::io::Result<()> {
    fs::write(path(dir, STATS_FILE), st.encode())
}

/// Read `<dir>/stats.txt`. `None` when missing or corrupt — the caller starts from zeros
/// and logs it (same fallback policy as the save file).
pub fn load_stats(dir: &str) -> Option<Stats> {
    Stats::decode(&fs::read_to_string(path(dir, STATS_FILE)).ok()?)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A unique temp directory for one test, removed on drop.
    struct TempDir(PathBuf);

    impl TempDir {
        fn new(tag: &str) -> Self {
            let nanos = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0);
            let mut p = std::env::temp_dir();
            p.push(format!("pengvin-solitaire-{}-{}-{}", tag, std::process::id(), nanos));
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
    fn save_load_round_trips_a_mid_game_state() {
        let dir = TempDir::new("roundtrip");
        let mut g = Game::new(1234);
        for _ in 0..5 {
            g.draw();
        }
        save_game(dir.path(), &g).expect("save must write");
        let loaded = load_game(dir.path()).expect("save must load");
        assert_eq!(loaded.stock, g.stock);
        assert_eq!(loaded.waste, g.waste);
        assert_eq!(loaded.tableau, g.tableau);
        assert_eq!(loaded.foundations, g.foundations);
        assert_eq!(loaded.moves, g.moves, "the move counter resumes exactly (M3 acceptance)");
    }

    #[test]
    fn load_returns_none_when_missing_or_corrupt() {
        let dir = TempDir::new("missing");
        assert!(load_game(dir.path()).is_none(), "no save file yet");

        save_game(dir.path(), &Game::new(7)).expect("save must write");
        assert!(load_game(dir.path()).is_some(), "the save round-trips");

        // Corruption of every flavour falls back to None, never a panic.
        for garbage in ["not a save", "", "1 0 0", "2 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0"] {
            fs::write(path(dir.path(), SAVE_FILE), garbage).expect("rewrite");
            assert!(load_game(dir.path()).is_none(), "garbage must not load: {garbage:?}");
        }
    }

    #[test]
    fn stats_accumulate_and_keep_the_best_moves() {
        let mut st = Stats::default();
        assert_eq!((st.played, st.wins, st.best_moves), (0, 0, 0));
        st.note_game();
        st.note_game();
        st.note_win(120);
        st.note_game();
        st.note_win(90); // new best
        st.note_win(200); // worse: wins still counts, best_moves does not budge
        assert_eq!((st.played, st.wins, st.best_moves), (3, 3, 90));
    }

    #[test]
    fn stats_file_round_trips_and_rejects_garbage() {
        let dir = TempDir::new("stats");
        assert!(load_stats(dir.path()).is_none(), "no stats file yet");

        let mut st = Stats::default();
        st.note_game();
        st.note_win(64);
        save_stats(dir.path(), &st).expect("stats must write");
        assert_eq!(load_stats(dir.path()), Some(st), "round-trip");

        for garbage in ["not stats", "1 2", "1 2 3 4", "-1 0 0"] {
            fs::write(path(dir.path(), STATS_FILE), garbage).expect("rewrite");
            assert!(load_stats(dir.path()).is_none(), "garbage must not load: {garbage:?}");
        }
    }
}

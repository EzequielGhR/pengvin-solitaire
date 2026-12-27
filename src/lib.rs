//! Klondike solitaire (draw 1) as an app on the in-game PengVIn phone, for the car game's title.
//!
//! M3 (PLAN.md §5): persistence — a title screen (NEW GAME / RESUME / STATS) on every open,
//! the game saved on every `CLOSED_*` and resumed on demand, and a stats file (games played,
//! wins, best moves) under `host.data_dir()`. All `App` callbacks arrive on the title's script
//! thread and must return at once; presses only mutate the `Ui` state behind a mutex and flip
//! the `dirty` flag, painting happens in `NativeMod::tick` (PLAN.md §4). The mutex is the one
//! piece of interior mutability the `&self` callbacks require (same shape as Game-DeVIce's
//! `hand.rs`); it is never contended.
//!
//! M5 (PLAN.md §5): sound — `sound.rs` synthesizes the cues (no audio files); the clips are
//! pre-generated once at init, and `ui.rs` queues an event per press outcome. `lib.rs` drains
//! the queue after each press/wheel and plays it via `host.audio().play_pcm` (short cues share
//! slot 0, the win arpeggio gets slot 1 so it isn't cut off). The SOUND row on the title screen
//! toggles the setting; `settings.rs` persists it under `host.data_dir()`.
//!
//! M7 (PLAN.md §5): icon — `icon.rs` draws the tile's ace-of-spades icon procedurally
//! (Game-DeVIce's round-tile SDF pattern), wired via `Listing.icon` at init.

use std::sync::{Arc, Mutex};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use pengvin_mod::phone::{App, Listing};
use pengvin_mod::{Host, LogLevel, NativeMod, declare_mod};

mod font;
pub mod game;
pub mod icon;
mod rng;
pub mod saves;
pub mod settings;
pub mod sound;
pub mod ui;

use crate::game::{Game, Pile};
use crate::settings::Settings;
use crate::ui::{Cursor, Mode, TitleChoice, Ui, H, W};

/// A nondeterministic seed for fresh deals (M3: NEW GAME deals; RESUME restores a save).
fn new_seed() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(0)
}

/// The app behind the tile. Presses only mutate the `Ui` state and flip `dirty`; `tick` paints
/// (PLAN.md §4). The mutex is never contended: every callback and `tick` run on the title's
/// script thread (Game-DeVIce's `hand.rs` uses the same shape).
struct Solitaire {
    host: Host,
    id: AtomicU32,
    dirty: AtomicBool,
    ui: Mutex<Ui>,
    /// M3: persistence directory; empty when the host gave none (persistence then lives
    /// for the session only — stats still accumulate in memory, saves are skipped).
    data_dir: String,
    /// M5: the synthesized clips, pre-generated once at init, indexed by `sound::Event as
    /// usize` (pinned by `sound_events_index_their_clips` in the tests below).
    clips: Vec<Vec<f32>>,
}

impl Solitaire {
    /// Run `f` against the game state, poison-tolerant: a panic inside a callback must not
    /// brick the app for the rest of the session.
    fn with_ui<R>(&self, f: impl FnOnce(&mut Ui) -> R) -> R {
        let mut ui = self.ui.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        f(&mut ui)
    }

    /// Render the board into a fresh buffer and hand it to the phone. Only called from `tick`
    /// when `dirty` (PLAN.md §4). Paint copies the pixels, so the buffer can be transient.
    fn repaint(&self) {
        let id = self.id.load(Ordering::Relaxed);
        let mut buf = vec![0u8; W * H * 4];
        self.with_ui(|ui| ui.render(buf.as_mut_slice().try_into().expect("screen-sized buffer")));
        self.host.phone().paint(id, &buf);
    }

    // --- M3 persistence ---------------------------------------------------------------

    /// Write the stats to disk. No-op (stats stay in memory) when the host gave no data dir.
    fn persist_stats(&self) {
        if self.data_dir.is_empty() {
            return;
        }
        let stats = self.with_ui(|ui| ui.stats); // Stats is Copy
        if let Err(e) = saves::save_stats(&self.data_dir, &stats) {
            self.host.log(LogLevel::Warn, &format!("solitaire: stats write failed: {e}"));
        }
    }

    /// Title-screen ACCEPT (M3): perform the IO the choice implies — deal fresh or resume —
    /// then hand the board back to the player.
    fn consume_title_choice(&self) {
        let choice = self.with_ui(|ui| ui.choice.take());
        match choice {
            Some(TitleChoice::NewGame) => self.deal_new(),
            Some(TitleChoice::Resume) => self.resume(),
            None => {} // STATS row: ui.rs switched screens already; nothing to do
        }
    }

    fn deal_new(&self) {
        self.with_ui(|ui| {
            ui.game = Game::new(new_seed());
            ui.cursor = Cursor {
                pile: Pile::Stock,
                idx: 0,
            };
            ui.carrying = None;
            ui.won = false;
            ui.just_won = false;
            ui.mode = Mode::Board;
            ui.stats.note_game();
        });
        self.persist_stats();
        self.host.log(LogLevel::Info, "solitaire: new game dealt");
    }

    /// RESUME: load the save file; missing, corrupt, or a version this build doesn't know
    /// falls back to a fresh deal (PLAN.md §6 risk 5), logged.
    fn resume(&self) {
        let loaded = if self.data_dir.is_empty() {
            None
        } else {
            saves::load_game(&self.data_dir)
        };
        match loaded {
            Some(g) => {
                let won = g.is_won();
                self.with_ui(|ui| {
                    ui.game = g;
                    ui.cursor = Cursor {
                        pile: Pile::Stock,
                        idx: 0,
                    };
                    ui.carrying = None;
                    ui.won = won; // resuming a finished game shows the win screen; no re-record
                    ui.just_won = false;
                    ui.mode = Mode::Board;
                });
                self.host.log(LogLevel::Info, "solitaire: resumed from save");
            }
            None => {
                self.host.log(LogLevel::Warn, "solitaire: no usable save, dealing fresh");
                self.deal_new();
            }
        }
    }

    /// Win edge (M3): record the win once per transition (`Ui::just_won`), persist stats.
    fn consume_win(&self) {
        let hit = self.with_ui(|ui| {
            if ui.just_won {
                ui.just_won = false;
                ui.stats.note_win(ui.game.moves);
                true
            } else {
                false
            }
        });
        if hit {
            self.persist_stats();
            self.host.log(LogLevel::Info, "solitaire: win recorded");
        }
    }

    // --- M5 sound ---------------------------------------------------------------------------

    /// SOUND row edge (M5): persist the setting when the host gave a data dir (session-only
    /// otherwise, like the stats fallback), and log the new state.
    fn consume_sound_toggle(&self) {
        let changed = self.with_ui(|ui| std::mem::replace(&mut ui.sound_changed, false));
        if !changed {
            return;
        }
        let sound_on = self.with_ui(|ui| ui.sound_on);
        if self.data_dir.is_empty() {
            self.host.log(LogLevel::Info, &format!("solitaire: sound {sound_on} (session only — no data dir)"));
            return;
        }
        match settings::save_settings(&self.data_dir, &Settings { sound_on }) {
            Ok(()) => self.host.log(LogLevel::Info, &format!("solitaire: sound {sound_on}")),
            Err(e) => self.host.log(LogLevel::Warn, &format!("solitaire: sound setting write failed: {e}")),
        }
    }

    /// Drain the cue queue `ui.rs` filled and play it (M5). Skipped entirely when sound is
    /// off — the queue is still drained, so it never grows while muted. Short cues share
    /// slot 0 (one press produces at most one of them); the win arpeggio gets slot 1 so the
    /// last placement's thunk doesn't cut it off (Game-DeVIce's `atm.rs` slot grouping).
    fn play_queued_sounds(&self) {
        let events = self.with_ui(|ui| std::mem::take(&mut ui.sounds));
        if events.is_empty() {
            return;
        }
        let sound_on = self.with_ui(|ui| ui.sound_on);
        if !sound_on {
            return;
        }
        for e in events {
            let slot = match e {
                sound::Event::Win => 1,
                _ => 0,
            };
            self.host.audio().play_pcm(slot, sound::RATE, 1, &self.clips[e as usize], 1.0);
        }
    }
}

impl App for Solitaire {
    /// The player chose the tile (M3): the title screen is the entry point. RESUME is
    /// pre-selected when a save file exists, NEW GAME otherwise.
    fn opened(&self) {
        let save_exists = !self.data_dir.is_empty() && std::path::Path::new(&self.data_dir).join(saves::SAVE_FILE).exists();
        self.with_ui(|ui| {
            ui.mode = Mode::Title;
            ui.title_sel = if save_exists { 1 } else { 0 }; // title_rows: 0 = NEW GAME, 1 = RESUME
            ui.choice = None;
            ui.just_won = false;
        });
        self.dirty.store(true, Ordering::Relaxed);
        self.host.log(LogLevel::Info, &format!("solitaire: opened, title screen (save: {save_exists})"));
    }

    /// Map the press to a game action (PLAN.md §3). Returns whether the app used it: a Back
    /// with nothing carried returns false, which closes the app (`pengvin_mod::phone`).
    fn press(&self, press: u32, _again: bool) -> bool {
        let used = self.with_ui(|ui| ui.press(press));
        if used {
            self.dirty.store(true, Ordering::Relaxed);
            self.consume_title_choice();
            self.consume_win();
            self.consume_sound_toggle();
            self.play_queued_sounds();
        }
        used
    }

    /// Mouse wheel: one notch = one stock draw (PLAN.md §3). Ignored off the board.
    fn wheel(&self, notches: i32) {
        self.with_ui(|ui| ui.wheel(notches));
        self.dirty.store(true, Ordering::Relaxed);
        self.play_queued_sounds();
    }

    /// M3: save on every `CLOSED_*` — but only when a game was actually in play, so a
    /// title-screen-only session leaves no phantom save behind.
    fn closed(&self, why: u32) {
        let saved = self.with_ui(|ui| {
            if ui.mode == Mode::Board && !self.data_dir.is_empty() {
                Some(saves::save_game(&self.data_dir, &ui.game))
            } else {
                None
            }
        });
        match saved {
            Some(Ok(())) => self.host.log(LogLevel::Info, &format!("solitaire: closed ({why}), game saved")),
            Some(Err(e)) => self.host.log(LogLevel::Warn, &format!("solitaire: closed ({why}), save failed: {e}")),
            None => self.host.log(LogLevel::Info, &format!("solitaire: closed ({why})")),
        }
        self.dirty.store(false, Ordering::Relaxed);
    }
}

struct PengvinSolitaire {
    solitaire: Arc<Solitaire>,
}

impl NativeMod for PengvinSolitaire {
    fn init(host: Host) -> Result<Self, String> {
        let data_dir = host.data_dir().to_string();
        if data_dir.is_empty() {
            host.log(LogLevel::Warn, "solitaire: host gave no data dir; saves disabled, stats session-only");
        }
        // M5: pre-generate the synthesized clips once (PLAN.md §5) — indexed by
        // `sound::Event as usize`, so EVENTS must stay in enum order (pinned by a test).
        let clips: Vec<Vec<f32>> = sound::EVENTS.iter().map(|&e| sound::clip(e)).collect();
        // M5: the sound setting; missing or corrupt → defaults (sound on), same fallback
        // posture as the save/stats files.
        let settings = if data_dir.is_empty() {
            Settings::default()
        } else {
            match settings::load_settings(&data_dir) {
                Some(st) => st,
                None => {
                    host.log(LogLevel::Warn, "solitaire: no usable settings, using defaults (sound on)");
                    Settings::default()
                }
            }
        };
        let mut ui = Ui::new(new_seed());
        ui.sound_on = settings.sound_on;
        let solitaire = Arc::new(Solitaire {
            host,
            id: AtomicU32::new(0),
            dirty: AtomicBool::new(false),
            ui: Mutex::new(ui),
            data_dir,
            clips,
        });
        // M7: the procedural ace-of-spades tile icon (src/icon.rs), same Listing shape as
        // Game-DeVIce's bill.rs.
        let icon_pixels = icon::draw();
        let tile = Listing {
            key: "solitaire",
            name: "Solitaire",
            icon: Some((icon::SIDE, icon::SIDE, &icon_pixels)),
            ..Listing::default()
        };
        let id = host
            .phone()
            .add(&tile, solitaire.clone())
            .ok_or("this PengVIn has no phone apps")?;
        solitaire.id.store(id, Ordering::Relaxed);
        host.log(LogLevel::Info, "solitaire: tile added");
        Ok(Self { solitaire })
    }

    /// Frame-driven: paint only when something changed (PLAN.md §4).
    fn tick(&self, _frame: u32, _dt: f64, _player_ready: bool) {
        if self.solitaire.dirty.swap(false, Ordering::Relaxed) {
            self.solitaire.repaint();
        }
    }
}

declare_mod!(PengvinSolitaire);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vendored_font_matches_game_device() {
        // src/font.rs is a copy of Game-DeVIce's, extended with the four suit glyphs in M2;
        // pin the vendored letters so a stray edit shows up.
        assert_eq!(font::glyph('H'), [17, 17, 17, 31, 17, 17, 17]);
        assert_eq!(font::glyph('O'), [14, 17, 17, 17, 17, 17, 14]);
    }

    #[test]
    fn fresh_deal_is_a_valid_klondike_deal() {
        // The wiring layer's job is just to hand `Ui` a seeded game; the deal invariants
        // live in tests/game.rs. Here: every open would produce one (smoke).
        let ui = Ui::new(new_seed());
        assert_eq!(ui.game.stock.len() + ui.game.waste.len() + ui.game.tableau.iter().map(Vec::len).sum::<usize>() + ui.game.foundations.iter().map(Vec::len).sum::<usize>(), 52);
        assert_eq!(ui.cursor.pile, Pile::Stock);
        assert!(ui.carrying.is_none());
        assert!(!ui.won);
    }

    #[test]
    fn sound_events_index_their_clips() {
        // lib.rs pre-generates one clip per event, indexed by `Event as usize`
        // (`Solitaire::clips`); pin that EVENTS stays in enum order so the indexing
        // can't silently break.
        for (i, &e) in sound::EVENTS.iter().enumerate() {
            assert_eq!(e as usize, i, "EVENTS must stay in enum order");
        }
    }
}

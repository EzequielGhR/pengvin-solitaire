//! Klondike solitaire (draw 1) as an app on the in-game PengVIn phone, for the car game's title.
//!
//! M2 (PLAN.md §5): the playable board — cursor-driven Klondike on the phone's screen. All
//! `App` callbacks arrive on the title's script thread and must return at once; presses only
//! mutate the `Ui` state behind a mutex and flip the `dirty` flag, painting happens in
//! `NativeMod::tick` (PLAN.md §4). The mutex is the one piece of interior mutability the
//! `&self` callbacks require (same shape as Game-DeVIce's `hand.rs`); it is never contended.

use std::sync::{Arc, Mutex};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use pengvin_mod::phone::{App, Listing};
use pengvin_mod::{Host, LogLevel, NativeMod, declare_mod};

mod font;
pub mod game;
mod rng;
pub mod saves;
pub mod ui;

use crate::game::{Game, Pile};
use crate::ui::{Cursor, Ui, H, W};

/// A nondeterministic seed for fresh deals (M2 deals on every open; M3 adds resume).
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
}

impl App for Solitaire {
    /// The player chose the tile: deal a fresh game (M2 has no persistence — M3 adds resume).
    fn opened(&self) {
        self.with_ui(|ui| {
            ui.game = Game::new(new_seed());
            ui.cursor = Cursor {
                pile: Pile::Stock,
                idx: 0,
            };
            ui.carrying = None;
            ui.won = false;
        });
        self.dirty.store(true, Ordering::Relaxed);
        self.host.log(LogLevel::Info, "solitaire: opened, fresh deal");
    }

    /// Map the press to a game action (PLAN.md §3). Returns whether the app used it: a Back
    /// with nothing carried returns false, which closes the app (`pengvin_mod::phone`).
    fn press(&self, press: u32, _again: bool) -> bool {
        let used = self.with_ui(|ui| ui.press(press));
        if used {
            self.dirty.store(true, Ordering::Relaxed);
        }
        used
    }

    /// Mouse wheel: one notch = one stock draw (PLAN.md §3).
    fn wheel(&self, notches: i32) {
        self.with_ui(|ui| ui.wheel(notches));
        self.dirty.store(true, Ordering::Relaxed);
    }

    /// M2: nothing to persist yet (M3 saves here); just stop repainting.
    fn closed(&self, why: u32) {
        self.dirty.store(false, Ordering::Relaxed);
        self.host.log(LogLevel::Info, &format!("solitaire: closed ({why})"));
    }
}

struct PengvinSolitaire {
    solitaire: Arc<Solitaire>,
}

impl NativeMod for PengvinSolitaire {
    fn init(host: Host) -> Result<Self, String> {
        let solitaire = Arc::new(Solitaire {
            host,
            id: AtomicU32::new(0),
            dirty: AtomicBool::new(false),
            ui: Mutex::new(Ui::new(new_seed())),
        });
        let tile = Listing {
            key: "solitaire",
            name: "Solitaire",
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
}

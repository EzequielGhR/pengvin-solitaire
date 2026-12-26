//! Klondike solitaire (draw 1) as an app on the in-game PengVIn phone, for the car game's title.
//!
//! M0 (PLAN.md §5): the skeleton — a tile on the phone's home screen that paints a test pattern and
//! closes on Back. All `App` callbacks arrive on the title's script thread and must return at once;
//! presses only flip the `dirty` flag, painting happens in `NativeMod::tick` (PLAN.md §4).

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use pengvin_mod::phone::{PRESS_BACK, App, Listing};
use pengvin_mod::{Host, LogLevel, NativeMod, declare_mod};

mod font;
pub mod game;
mod rng;

/// The phone's screen: 512 x 1024 pixels, RGBA, top row first (`pengvin_mod::phone`).
const W: usize = 512;
const H: usize = 1024;

/// Writes one pixel, ignoring coordinates off the screen.
fn put(buf: &mut [u8], x: usize, y: usize, rgba: [u8; 4]) {
    if x >= W || y >= H {
        return;
    }
    let i = (y * W + x) * 4;
    buf[i..i + 4].copy_from_slice(&rgba);
}

/// Draws `text` in the 5x7 dot font at `scale` per pixel, each glyph 5*scale wide plus a
/// 1*scale gap.
fn draw_text(buf: &mut [u8], text: &str, x: usize, y: usize, scale: usize, rgba: [u8; 4]) {
    let mut cx = x;
    for c in text.chars() {
        for (row, bits) in font::glyph(c).into_iter().enumerate() {
            for col in 0..5 {
                if (bits >> (4 - col)) & 1 != 0 {
                    for dy in 0..scale {
                        for dx in 0..scale {
                            put(buf, cx + col * scale + dx, y + row * scale + dy, rgba);
                        }
                    }
                }
            }
        }
        cx += 6 * scale;
    }
}

/// The M0 test pattern: colour bars over "HELLO" (PLAN.md §5).
fn test_pattern() -> Vec<u8> {
    const BARS: [[u8; 3]; 8] = [
        [255, 255, 255],
        [255, 255, 0],
        [0, 255, 255],
        [0, 255, 0],
        [255, 0, 255],
        [255, 0, 0],
        [0, 0, 255],
        [64, 64, 64],
    ];
    let mut buf = vec![0u8; W * H * 4];
    // Dark background everywhere...
    buf.chunks_exact_mut(4).for_each(|p| p.copy_from_slice(&[16, 16, 16, 255]));
    // ...eight 64px bars over the top half...
    for (i, bar) in BARS.into_iter().enumerate() {
        for y in 0..H / 2 {
            for x in i * (W / BARS.len())..(i + 1) * (W / BARS.len()) {
                put(&mut buf, x, y, [bar[0], bar[1], bar[2], 255]);
            }
        }
    }
    // ..."HELLO" below them, centred.
    const SCALE: usize = 16;
    let text = "HELLO";
    let width = text.chars().count() * 6 * SCALE - SCALE;
    draw_text(&mut buf, text, (W - width) / 2, 640, SCALE, [255, 255, 255, 255]);
    buf
}

/// The app behind the tile. Presses only mutate state and flip `dirty`; `tick` paints (PLAN.md §4).
struct Solitaire {
    host: Host,
    id: AtomicU32,
    dirty: AtomicBool,
}

impl Solitaire {
    fn repaint(&self) {
        let id = self.id.load(Ordering::Relaxed);
        self.host.phone().paint(id, &test_pattern());
    }
}

impl App for Solitaire {
    /// The player chose the tile; the screen stays dark until `tick` paints.
    fn opened(&self) {
        self.dirty.store(true, Ordering::Relaxed);
        self.host.log(LogLevel::Info, "solitaire: opened");
    }

    /// Every press is consumed until M2 maps them to game actions; a Back the app does not use
    /// closes it (`pengvin_mod::phone`).
    fn press(&self, press: u32, _again: bool) -> bool {
        press != PRESS_BACK
    }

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
    fn pattern_is_screen_sized() {
        assert_eq!(test_pattern().len(), W * H * 4);
    }

    #[test]
    fn bars_fill_the_top_half() {
        const BARS: [[u8; 3]; 8] = [
            [255, 255, 255],
            [255, 255, 0],
            [0, 255, 255],
            [0, 255, 0],
            [255, 0, 255],
            [255, 0, 0],
            [0, 0, 255],
            [64, 64, 64],
        ];
        let buf = test_pattern();
        for (i, bar) in BARS.into_iter().enumerate() {
            let x = i * (W / BARS.len()) + W / BARS.len() / 2;
            // Middle of the bar, well inside the top half...
            for y in [0, H / 4, H / 2 - 1] {
                let px = &buf[(y * W + x) * 4..][..3];
                assert_eq!(px, bar, "bar {i} at y {y}");
            }
            // ...and the background starts below it.
            let px = &buf[(H / 2 * W + x) * 4..][..3];
            assert_eq!(px, [16, 16, 16], "background below bar {i}");
        }
    }

    #[test]
    fn hello_is_drawn_in_the_dot_font() {
        let buf = test_pattern();
        const SCALE: usize = 16;
        let x0 = (W - ("HELLO".chars().count() * 6 * SCALE - SCALE)) / 2;
        let y0 = 640;
        let at = |x: usize, y: usize| buf[(y * W + x) * 4..][..4] == [255, 255, 255, 255];
        // "H" rows are 17,17,17,31,17,17,17: columns 0 and 4 lit on every row, all lit on row 3.
        for row in [0, 1, 2, 4, 5, 6] {
            assert!(at(x0, y0 + row * SCALE), "H row {row} left column");
            assert!(at(x0 + 4 * SCALE, y0 + row * SCALE), "H row {row} right column");
        }
        assert!(at(x0 + 2 * SCALE, y0 + 3 * SCALE), "H crossbar");
        // The gap after the H is background.
        assert!(!at(x0 + 5 * SCALE, y0), "gap after H");
    }

    #[test]
    fn vendored_font_matches_game_device() {
        // src/font.rs is a verbatim copy of Game-DeVIce's; pin one glyph so a stray edit shows up.
        assert_eq!(font::glyph('H'), [17, 17, 17, 31, 17, 17, 17]);
        assert_eq!(font::glyph('O'), [14, 17, 17, 17, 17, 17, 14]);
    }
}

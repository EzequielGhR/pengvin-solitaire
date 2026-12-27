//! Pure presentation + input layer (PLAN.md §3): cursor state machine, press mapping, and the
//! 512x1024 software renderer. Headless-testable (`tests/ui.rs`): the only pengvin_mod use is the
//! `PRESS_*` constants — plain u32s, no Host/FFI at runtime — so `cargo test` needs no game.
//!
//! Cursor model (M2): LEFT/RIGHT walks one wrap-around sequence of all 13 piles — stock, waste,
//! foundations 0..3, tableau 0..6 — so row changes are just wraps (F3 → T0, T6 → stock).
//! UP/DOWN moves the selection within a pile (tableau: which card; top-row piles: a single slot).
//!
//! TODO(future iteration, deferred from M2): make UP/DOWN also change rows when the cursor is on
//! a top-row pile (down → first tableau pile below it) and on a tableau top card (up → the upper
//! row). LEFT/RIGHT wrapping already reaches every pile; this is pure nicety.

use crate::font;
use crate::game::{Card, Game, Pile};
use crate::sound;
use pengvin_mod::phone::{PRESS_ACCEPT, PRESS_BACK, PRESS_DOWN, PRESS_FIRST, PRESS_LEFT, PRESS_RIGHT, PRESS_UP};

/// Screen geometry (PLAN.md §3): top row = stock, waste, 4 foundations; below = 7 tableau
/// columns. Cards are 64x96 with an 8px gutter; the top row is centred, the tableau row spans
/// the width.
pub const W: usize = 512;
pub const H: usize = 1024;
pub const CARD_W: usize = 64;
pub const CARD_H: usize = 96;
const GUTTER: usize = 8;
const TOP_Y: usize = 24;
const ROW_GAP: usize = 40;

/// Where a pile sits on screen. `x` is the left edge; `y` is the top edge of the pile's first
/// card slot. Tableau piles stack downward with `CARD_H * 3 / 4` overlap per card.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    pub x: usize,
    pub y: usize,
}

/// The 13 piles in cursor order: stock, waste, foundations 0..3, tableau 0..6.
pub fn pile_order() -> [Pile; 13] {
    let mut p = [Pile::Stock; 13];
    p[0] = Pile::Stock;
    p[1] = Pile::Waste;
    for i in 0..4 {
        p[2 + i] = Pile::Foundation(i);
    }
    for i in 0..7 {
        p[6 + i] = Pile::Tableau(i);
    }
    p
}

/// Which screen the app is showing (M3, PLAN.md §5). The title screen is the entry point
/// on every open; `Board` is the Klondike game; `Stats` is the stats sheet.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    Title,
    Board,
    Stats,
}

/// What the title screen's ACCEPT selected (M3). `lib.rs` performs the IO (fresh deal or
/// resume from the save file) and flips `Ui` to `Mode::Board`; the STATS row needs no IO,
/// so `ui.rs` handles that switch itself.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TitleChoice {
    NewGame,
    Resume,
}

/// The title screen's rows, top to bottom; `title_sel` indexes this. The SOUND row shows
/// its current state (M5), so the list is a function of the setting, not a const.
pub fn title_rows(sound_on: bool) -> [&'static str; 4] {
    ["NEW GAME", "RESUME", "STATS", if sound_on { "SOUND ON" } else { "SOUND OFF" }]
}

/// Cursor state: which pile, and which card/position within it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cursor {
    pub pile: Pile,
    pub idx: usize,
}

impl Cursor {
    /// How many selectable positions the pile has (tableau: card count, min 1 so empty piles
    /// still have a slot; everything else: 1).
    pub fn positions(&self, g: &Game) -> usize {
        match self.pile {
            Pile::Tableau(i) if i < 7 => g.tableau[i].len().max(1),
            _ => 1,
        }
    }

    /// Index of `pile` in the cursor order; None for out-of-range tableau/foundation indices.
    fn order_index(pile: Pile) -> Option<usize> {
        match pile {
            Pile::Stock => Some(0),
            Pile::Waste => Some(1),
            Pile::Foundation(i) if i < 4 => Some(2 + i),
            Pile::Tableau(i) if i < 7 => Some(6 + i),
            _ => None,
        }
    }
}

/// The whole app state the input layer owns: game, cursor, and the carry (picked-up run).
pub struct Ui {
    pub game: Game,
    pub cursor: Cursor,
    /// Source pile + index of the run currently carried, if any.
    pub carrying: Option<(Pile, usize)>,
    pub won: bool,
    /// M3: which screen is showing (title → board, title → stats).
    pub mode: Mode,
    /// M3: which title row is selected (indexes `title_rows`).
    pub title_sel: usize,
    /// M3: set by the title screen's ACCEPT on NEW GAME/RESUME; `lib.rs` consumes it
    /// (fresh deal or resume) and flips `mode` to `Board`.
    pub choice: Option<TitleChoice>,
    /// M3: win edge — set once when the board freezes on a win; `lib.rs` consumes it to
    /// record the win in `stats` (so a win is never double-counted).
    pub just_won: bool,
    /// M3 stats (games played, wins, best moves). Owned here so the stats screen can
    /// render it; `lib.rs` drives the mutations and persists after each change.
    pub stats: crate::saves::Stats,
    /// M5: sound cues queued by press outcomes; `lib.rs` drains them after each press/wheel
    /// and plays them (skipped entirely when `sound_on` is false).
    pub sounds: Vec<sound::Event>,
    /// M5: the sound setting (SOUND row on the title screen toggles it; `lib.rs` persists
    /// it on the `sound_changed` edge).
    pub sound_on: bool,
    /// M5: edge — set when the SOUND row is toggled; consumed by `lib.rs` (persist + log),
    /// same pattern as `just_won`.
    pub sound_changed: bool,
}

impl Ui {
    pub fn new(seed: u64) -> Self {
        Ui {
            game: Game::new(seed),
            cursor: Cursor {
                pile: Pile::Stock,
                idx: 0,
            },
            carrying: None,
            won: false,
            mode: Mode::Board,
            title_sel: 0,
            choice: None,
            just_won: false,
            stats: crate::saves::Stats::default(),
            sounds: Vec::new(),
            sound_on: true,
            sound_changed: false,
        }
    }

    /// One `PRESS_*` code, dispatched by the current screen (M3). Returns whether the app
    /// used it: a `PRESS_BACK` that should close the app returns false (PLAN.md §3).
    pub fn press(&mut self, press: u32) -> bool {
        match self.mode {
            Mode::Title => self.press_title(press),
            Mode::Stats => self.press_stats(press),
            Mode::Board => self.press_board(press),
        }
    }

    /// Title screen: UP/DOWN walk the rows (UP backwards, wrapping both ways), ACCEPT
    /// activates, BACK closes the app. LEFT/RIGHT are consumed no-ops (the list is vertical).
    fn press_title(&mut self, press: u32) -> bool {
        match press {
            PRESS_UP => {
                let n = title_rows(self.sound_on).len();
                self.title_sel = (self.title_sel + n - 1) % n;
                true
            }
            PRESS_DOWN => {
                let n = title_rows(self.sound_on).len();
                self.title_sel = (self.title_sel + 1) % n;
                true
            }
            PRESS_LEFT | PRESS_RIGHT => true,
            PRESS_ACCEPT => {
                match self.title_sel {
                    0 => self.choice = Some(TitleChoice::NewGame),
                    1 => self.choice = Some(TitleChoice::Resume),
                    2 => self.mode = Mode::Stats, // STATS row: no IO, switch screens here
                    _ => {
                        // SOUND row (M5): toggle in place; the edge is consumed by lib.rs,
                        // which persists the setting. No cue plays while muting — and the
                        // first press ON does not cue itself either (the queue drains after
                        // this press, and nothing was queued before the toggle).
                        self.sound_on = !self.sound_on;
                        self.sound_changed = true;
                    }
                }
                true
            }
            PRESS_BACK => false, // nothing carried on the title screen → close
            _ => true,
        }
    }

    /// Stats sheet: only Back gets through, and it returns to the title screen.
    fn press_stats(&mut self, press: u32) -> bool {
        if press == PRESS_BACK {
            self.mode = Mode::Title;
        }
        true
    }

    /// Klondike board (M2 behaviour, unchanged).
    fn press_board(&mut self, press: u32) -> bool {
        if self.won {
            // Frozen board: only Back gets through, and it closes (false).
            return press != PRESS_BACK;
        }
        match press {
            PRESS_LEFT => {
                self.move_cursor(-1);
                true
            }
            PRESS_RIGHT => {
                self.move_cursor(1);
                true
            }
            PRESS_UP => {
                self.move_within(-1);
                true
            }
            PRESS_DOWN => {
                self.move_within(1);
                true
            }
            PRESS_ACCEPT => {
                self.accept();
                true
            }
            PRESS_BACK => {
                if self.carrying.take().is_some() {
                    true // carry cancelled; app stays open
                } else {
                    false // nothing carried → default close behaviour
                }
            }
            PRESS_FIRST => {
                // M4 undo (PLAN.md §5): session-only history in `Game`. No undo while
                // carrying (Back cancels the carry first); the frozen win screen never
                // undoes (the `won` branch above swallows it). Empty stack → no-op.
                if self.carrying.is_none() && self.game.undo() {
                    // Undo can shrink the pile the cursor sits on: keep idx in range.
                    self.cursor.idx = self.cursor.idx.min(self.cursor.positions(&self.game).saturating_sub(1));
                }
                true
            }
            _ => true, // SECOND/wheel-adjacent codes: unused in MVP (PLAN.md §3)
        }
    }

    /// Mouse wheel: each notch is one stock draw (PLAN.md §3). Clamped to what exists.
    /// Ignored off the board (title/stats screens, frozen win screen).
    pub fn wheel(&mut self, notches: i32) {
        if self.mode != Mode::Board || self.won {
            return;
        }
        let n = notches.unsigned_abs().min((self.game.stock.len() + self.game.waste.len()) as u32) as usize;
        for _ in 0..n {
            if !self.draw_with_cue() {
                break;
            }
        }
    }

    fn move_cursor(&mut self, dir: isize) {
        let order = pile_order();
        let Some(cur) = Cursor::order_index(self.cursor.pile) else {
            self.cursor.pile = Pile::Stock;
            return;
        };
        let next = (cur as isize + dir).rem_euclid(order.len() as isize) as usize;
        self.cursor.pile = order[next];
        self.select_top(); // arriving on a pile selects its top card (or its only slot)
    }

    /// Point the cursor at the top of the current pile: the last card of a tableau pile,
    /// or slot 0 for the single-slot piles. A tableau pile always has >= 1 position.
    fn select_top(&mut self) {
        self.cursor.idx = self.cursor.positions(&self.game) - 1;
    }

    fn move_within(&mut self, dir: isize) {
        let n = self.cursor.positions(&self.game) as isize;
        let next = (self.cursor.idx as isize + dir).rem_euclid(n) as usize;
        self.cursor.idx = next;
    }

    /// ACCEPT: on the stock, draw; with a carry, try to place; otherwise pick up what the
    /// cursor points at.
    fn accept(&mut self) {
        match self.cursor.pile {
            Pile::Stock => {
                self.draw_with_cue();
            }
            _ => match self.carrying {
                None => self.lift(),
                Some((from, from_idx)) => {
                    if from == self.cursor.pile {
                        self.carrying = None; // accept on the source pile cancels the carry
                    } else if self.game.move_run(from, from_idx, self.cursor.pile) {
                        self.sounds.push(sound::Event::Place);
                        self.carrying = None;
                        self.select_top(); // follow the move: cursor on the placed card(s)' pile top
                        if self.game.is_won() {
                            self.won = true;
                            self.just_won = true; // edge: lib.rs consumes it to record the win
                            self.sounds.push(sound::Event::Win);
                        }
                    } else {
                        // Illegal placement: keep carrying, no state change (engine returned false).
                        self.sounds.push(sound::Event::Invalid);
                    }
                }
            },
        }
    }

    /// Draw the stock and queue the matching cue (M5): a click for an ordinary draw, the
    /// sweep when the empty stock recycles the waste. Returns whether anything moved.
    fn draw_with_cue(&mut self) -> bool {
        let recycling = self.game.stock.is_empty() && !self.game.waste.is_empty();
        if !self.game.draw() {
            return false;
        }
        self.sounds.push(if recycling { sound::Event::Recycle } else { sound::Event::Draw });
        true
    }

    /// Pick up whatever the cursor is on: a validated run from a tableau pile, or the single
    /// top card of the waste / a foundation.
    fn lift(&mut self) {
        match self.cursor.pile {
            Pile::Tableau(i) if i < 7 => {
                let from = self.cursor.idx.min(self.game.tableau[i].len().saturating_sub(1));
                if self.game.can_lift(i, from) {
                    self.carrying = Some((self.cursor.pile, from));
                }
            }
            Pile::Waste => {
                if !self.game.waste.is_empty() {
                    self.carrying = Some((Pile::Waste, 0));
                }
            }
            Pile::Foundation(i) if i < 4 && !self.game.foundations[i].is_empty() => {
                self.carrying = Some((self.cursor.pile, 0));
            }
            _ => {} // Stock (it draws, never lifts) or an out-of-range index: nothing to lift.
        }
    }

    /// Render the current screen into `buf` (W*H*4 RGBA). Pure: same inputs → same pixels.
    pub fn render(&self, buf: &mut [u8; W * H * 4]) {
        for chunk in buf.as_chunks_mut::<4>().0.iter_mut() {
            chunk.copy_from_slice(&[24, 24, 32, 255]); // felt background
        }
        match self.mode {
            Mode::Title => draw_title(buf, self.title_sel, self.sound_on),
            Mode::Stats => draw_stats(buf, &self.stats),
            Mode::Board => {
                if self.won {
                    draw_win(buf, self.game.moves);
                    return;
                }
                let order = pile_order();
                let carrying = self.carrying.is_some();
                for (slot, &pile) in order.iter().enumerate() {
                    let rect = slot_rect(slot);
                    match pile {
                        Pile::Stock => draw_stock(buf, rect, &self.game, self.cursor, carrying),
                        Pile::Waste => draw_top_card(buf, rect, self.game.waste.last(), self.cursor, pile, carrying),
                        Pile::Foundation(i) => draw_top_card(buf, rect, self.game.foundations[i].last(), self.cursor, pile, carrying),
                        Pile::Tableau(i) => draw_tableau(buf, rect, i, &self.game, self.cursor, carrying),
                    }
                }
            }
        }
    }
}

/// Left edge/top of cursor slot `slot` (0..10, the `pile_order` position): slots 0..5 are the
/// centred 6-pile top row, 6..12 the 7-column tableau row. Public so `tests/ui.rs` can check
/// the layout math (PLAN.md §7).
pub fn slot_rect(slot: usize) -> Rect {
    if slot >= 6 {
        // 7 columns: 7*64 + 6*8 = 496, centred in 512 → 8px margins.
        Rect {
            x: 8 + (slot - 6) * (CARD_W + GUTTER),
            y: TOP_Y + CARD_H + ROW_GAP,
        }
    } else {
        // Top row: 6 slots of 64 + 5 gutters of 8 = 424, centred → 44px margins.
        Rect {
            x: 44 + slot * (CARD_W + GUTTER),
            y: TOP_Y,
        }
    }
}

// --- painting ----------------------------------------------------------------------------

const INK: [u8; 4] = [32, 32, 40, 255];
const CARD_BG: [u8; 4] = [248, 248, 240, 255];
const CARD_BACK: [u8; 4] = [64, 96, 160, 255];
const RED: [u8; 4] = [200, 40, 40, 255];
const BLACK: [u8; 4] = [32, 32, 40, 255];

/// Cursor colours: vivid amber while browsing, blue while a run is in hand, so the carry state
/// is unmistakable at a glance. Frames are drawn 2px thick (`frame_t`) for visibility.
const CURSOR_FRAME: [u8; 4] = [255, 170, 0, 255];
const CURSOR_FRAME_CARRY: [u8; 4] = [90, 150, 255, 255];
const CURSOR_BG: [u8; 4] = [255, 214, 92, 255];
const CURSOR_BG_CARRY: [u8; 4] = [170, 200, 255, 255];

fn cursor_frame(carrying: bool) -> [u8; 4] {
    if carrying {
        CURSOR_FRAME_CARRY
    } else {
        CURSOR_FRAME
    }
}

fn cursor_bg(carrying: bool) -> [u8; 4] {
    if carrying {
        CURSOR_BG_CARRY
    } else {
        CURSOR_BG
    }
}

fn put(buf: &mut [u8], x: usize, y: usize, rgba: [u8; 4]) {
    if x >= W || y >= H {
        return;
    }
    let i = (y * W + x) * 4;
    buf[i..i + 4].copy_from_slice(&rgba);
}

fn fill_rect(buf: &mut [u8], x: usize, y: usize, w: usize, h: usize, rgba: [u8; 4]) {
    for dy in 0..h {
        for dx in 0..w {
            put(buf, x + dx, y + dy, rgba);
        }
    }
}

fn frame(buf: &mut [u8], x: usize, y: usize, w: usize, h: usize, rgba: [u8; 4]) {
    for dx in 0..w {
        put(buf, x + dx, y, rgba);
        put(buf, x + dx, y + h - 1, rgba);
    }
    for dy in 0..h {
        put(buf, x, y + dy, rgba);
        put(buf, x + w - 1, y + dy, rgba);
    }
}

/// A `t`-pixel-thick border band: nested 1px frames stepping inward.
fn frame_t(buf: &mut [u8], x: usize, y: usize, w: usize, h: usize, t: usize, rgba: [u8; 4]) {
    for i in 0..t {
        frame(buf, x + i, y + i, w.saturating_sub(2 * i), h.saturating_sub(2 * i), rgba);
    }
}

/// 5x7 dot font, `scale` per dot, one glyph per char (same shape as lib.rs's M0 helper).
fn text(buf: &mut [u8], s: &str, x: usize, y: usize, scale: usize, rgba: [u8; 4]) {
    let mut cx = x;
    for c in s.chars() {
        for (row, bits) in font::glyph(c).into_iter().enumerate() {
            for col in 0..5 {
                if (bits >> (4 - col)) & 1 != 0 {
                    fill_rect(buf, cx + col * scale, y + row * scale, scale, scale, rgba);
                }
            }
        }
        cx += 6 * scale;
    }
}

/// Pixel width of `text` at `scale`: each glyph is 5*scale wide plus a scale gap, minus the
/// trailing gap (same metric as lib.rs's M0 `draw_text`). Public so `tests/ui.rs` can pin the
/// M6 glyph scales against the card face.
pub fn text_width(s: &str, scale: usize) -> usize {
    (s.chars().count() * 6 * scale).saturating_sub(scale)
}

/// M6 (PLAN.md §5): card-face glyph scales, in dot-font "dots" (1 dot = `scale` px).
/// Uniform 1.5x of the M2 default (scale 2) is the live-tuned starting point; a follow-up
/// PR may offer a settings row trading the edge suit away for a bigger centre pip.
/// These consts are the single source of truth — every offset in `draw_card` derives
/// from them, no scale-2 literals left behind.
pub const RANK_SCALE: usize = 3;
pub const EDGE_SCALE: usize = 3;
pub const CENTER_SCALE: usize = 3;

/// A face-up card: background, rank + suit in the corners, big suit in the middle.
fn draw_card(buf: &mut [u8], x: usize, y: usize, card: Option<Card>, highlighted: bool, carrying: bool) {
    match card {
        None => frame(buf, x, y, CARD_W, CARD_H, [96, 96, 110, 255]),
        Some(c) => {
            fill_rect(buf, x, y, CARD_W, CARD_H, if highlighted { cursor_bg(carrying) } else { CARD_BG });
            if highlighted {
                frame_t(buf, x, y, CARD_W, CARD_H, 2, cursor_frame(carrying));
            } else {
                frame(buf, x, y, CARD_W, CARD_H, INK);
            }
            let ink = if c.is_red() { RED } else { BLACK };
            let rank = RANKS[c.rank() as usize];
            text(buf, rank, x + 4, y + 4, RANK_SCALE, ink);
            let suit = SUITS[c.suit() as usize];
            // Offsets derive from the M6 scale consts: the edge suit sits EDGE_SCALE glyphs
            // above the bottom margin, the centre pip is centred on both axes.
            text(buf, suit, x + 4, y + CARD_H - 4 - 7 * EDGE_SCALE, EDGE_SCALE, ink);
            text(buf, suit, x + CARD_W / 2 - text_width(suit, CENTER_SCALE) / 2, y + CARD_H / 2 - (7 * CENTER_SCALE) / 2, CENTER_SCALE, ink);
        }
    }
}

const RANKS: [&str; 13] = ["A", "2", "3", "4", "5", "6", "7", "8", "9", "10", "J", "Q", "K"];
const SUITS: [&str; 4] = ["\u{2660}", "\u{2665}", "\u{2666}", "\u{2663}"];

fn is_cursor(cursor: &Cursor, pile: Pile) -> bool {
    cursor.pile == pile
}

fn draw_stock(buf: &mut [u8], rect: Rect, g: &Game, cursor: Cursor, carrying: bool) {
    let highlighted = is_cursor(&cursor, Pile::Stock);
    if g.stock.is_empty() {
        frame(buf, rect.x, rect.y, CARD_W, CARD_H, [96, 96, 110, 255]);
        if highlighted {
            frame_t(buf, rect.x - 2, rect.y - 2, CARD_W + 4, CARD_H + 4, 2, cursor_frame(carrying));
        }
        return;
    }
    // Face-down stock: the back, never the card's identity.
    fill_rect(buf, rect.x + 2, rect.y + 2, CARD_W - 4, CARD_H - 4, CARD_BACK);
    frame(buf, rect.x + 2, rect.y + 2, CARD_W - 4, CARD_H - 4, INK);
    if highlighted {
        frame_t(buf, rect.x - 2, rect.y - 2, CARD_W + 4, CARD_H + 4, 2, cursor_frame(carrying));
    }
}

fn draw_top_card(buf: &mut [u8], rect: Rect, top: Option<&Card>, cursor: Cursor, pile: Pile, carrying: bool) {
    draw_card(buf, rect.x, rect.y, top.copied(), is_cursor(&cursor, pile), carrying);
    if is_cursor(&cursor, pile) {
        frame_t(buf, rect.x - 2, rect.y - 2, CARD_W + 4, CARD_H + 4, 2, cursor_frame(carrying));
    }
}

fn draw_tableau(buf: &mut [u8], rect: Rect, i: usize, g: &Game, cursor: Cursor, carrying: bool) {
    let pile = &g.tableau[i];
    if pile.is_empty() {
        frame(buf, rect.x, rect.y, CARD_W, CARD_H, [96, 96, 110, 255]);
        if is_cursor(&cursor, Pile::Tableau(i)) {
            frame_t(buf, rect.x - 2, rect.y - 2, CARD_W + 4, CARD_H + 4, 2, cursor_frame(carrying));
        }
        return;
    }
    // Overlap each card by 3/4, compressed so even a long pile stays on screen: a Klondike
    // pile holds at most 13 ranks (strictly descending), but `decode` accepts any valid
    // card set, so clamp defensively.
    let step = if pile.len() > 1 {
        ((H - rect.y - CARD_H) / (pile.len() - 1)).clamp(16, CARD_H * 3 / 4)
    } else {
        CARD_H * 3 / 4
    };
    // The selectable run: from the cursor's position up to the pile's top. The whole run is
    // tinted + framed, so the selection is obvious even mid-pile.
    let from = if is_cursor(&cursor, Pile::Tableau(i)) {
        cursor.idx.min(pile.len() - 1)
    } else {
        pile.len() // sentinel: nothing selected
    };
    for (n, &card) in pile.iter().enumerate() {
        let y = rect.y + n * step;
        draw_card(buf, rect.x, y, Some(card), n >= from, carrying);
    }
    if from < pile.len() {
        // Exactly around the visible run: top edge above the first selected card, bottom edge
        // below the pile's top card.
        let h = (pile.len() - 1 - from) * step + CARD_H + 4;
        frame_t(buf, rect.x - 2, rect.y + from * step - 2, CARD_W + 4, h, 2, cursor_frame(carrying));
    }
}

/// Title screen (M3): the app name + the row menu. The selected row gets the amber band;
/// the SOUND row (M5) shows its current state.
fn draw_title(buf: &mut [u8], sel: usize, sound_on: bool) {
    const HEAD: usize = 6;
    const ROW: usize = 3;
    let head = "SOLITAIRE";
    text(buf, head, (W - text_width(head, HEAD)) / 2, H / 4, HEAD, [255, 255, 255, 255]);
    let y0 = H / 2 - 110;
    for (i, row) in title_rows(sound_on).iter().enumerate() {
        let w = text_width(row, ROW);
        let y = y0 + i * 110;
        if i == sel {
            fill_rect(buf, (W - w) / 2 - 24, y - 12, w + 48, 7 * ROW + 24, CURSOR_BG);
            text(buf, row, (W - w) / 2, y, ROW, INK);
        } else {
            text(buf, row, (W - w) / 2, y, ROW, [255, 255, 255, 255]);
        }
    }
}

/// Stats sheet (M3): the three counters. `best_moves == 0` means no wins yet → "-".
fn draw_stats(buf: &mut [u8], stats: &crate::saves::Stats) {
    const HEAD: usize = 6;
    const ROW: usize = 3;
    let head = "STATS";
    text(buf, head, (W - text_width(head, HEAD)) / 2, H / 4, HEAD, [255, 255, 255, 255]);
    let best = if stats.best_moves == 0 { "-".to_string() } else { stats.best_moves.to_string() };
    let rows = [
        format!("GAMES PLAYED {}", stats.played),
        format!("WINS {}", stats.wins),
        format!("BEST MOVES {best}"),
    ];
    let y0 = H / 2 - 110;
    for (i, row) in rows.iter().enumerate() {
        let w = text_width(row, ROW);
        text(buf, row, (W - w) / 2, y0 + i * 110, ROW, [255, 255, 255, 255]);
    }
}

fn draw_win(buf: &mut [u8], moves: u32) {
    const SCALE: usize = 8;
    let t1 = "YOU WIN";
    let t2 = format!("MOVES {moves}");
    text(buf, t1, (W - text_width(t1, SCALE)) / 2, H / 2 - 8 * SCALE, SCALE, [255, 255, 255, 255]);
    text(buf, &t2, (W - text_width(&t2, 4)) / 2, H / 2 + 2 * SCALE, 4, [255, 255, 255, 255]);
}
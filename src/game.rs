//! Pure Klondike engine, draw 1 (PLAN.md §3). No pengvin imports, no IO — the rules live
//! here and nowhere else, so `tests/game.rs` can exercise them headless.
//!
//! Card numbering: `Card(c)`, `0..51`, suit = c / 13, rank = c % 13 (0 = Ace .. 12 = King).
//! Suit order is 0 = spades, 1 = hearts, 2 = diamonds, 3 = clubs (black, red, red, black) —
//! a rendering concern only; the rules just compare ranks and colors.
//!
//! Face-down cards: standard Klondike (solitaire.gg's `Klondike` ruleset, Windows deals) has
//! **no** face-down tableau cards — every tableau card is visible from the deal. So
//! "auto-flip of exposed cards" is vacuous here: removing cards never exposes anything new.
//! Pile tops are the last element of each `Vec`; the stock draws from its back.

use crate::rng::Rng;

/// Save format version (PLAN.md M3): the leading digit of every save. Bump when the layout
/// changes; `decode` rejects any other version, so a future format can migrate or fall back
/// to a fresh game (PLAN.md §6 risk 5).
pub const SAVE_VERSION: u32 = 1;

/// One card, `0..51`. suit = c / 13, rank = c % 13 (0 = Ace .. 12 = King).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct Card(pub u8);

impl Card {
    pub fn suit(self) -> u8 {
        self.0 / 13
    }
    pub fn rank(self) -> u8 {
        self.0 % 13
    }
    /// Hearts and diamonds (suits 1 and 2).
    pub fn is_red(self) -> bool {
        matches!(self.suit(), 1 | 2)
    }
    pub fn is_black(self) -> bool {
        !self.is_red()
    }
}

/// Which pile a cursor/action refers to. Out-of-range `Tableau`/`Foundation` indices are
/// bounds-checked by the engine methods, which return false rather than panic.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Pile {
    Stock,
    Waste,
    Tableau(usize),
    Foundation(usize),
}

/// Klondike state. Pile tops are the last element of each `Vec`.
#[derive(Clone, Debug)]
pub struct Game {
    pub stock: Vec<Card>,
    pub waste: Vec<Card>,
    pub tableau: [Vec<Card>; 7],
    pub foundations: [Vec<Card>; 4],
    /// Increments on every successful stock→waste draw and every successful `move_run`.
    /// Recycling the waste alone does not (the draw that follows it does).
    pub moves: u32,
    seed: u64,
    /// M4 undo history (PLAN.md §5): a snapshot pushed before every successful `draw`
    /// (including the waste recycle) and every successful `move_run`. Session-only —
    /// never persisted, so the save format stays v1; empty after a new deal and after
    /// a RESUME (`decode`).
    history: Vec<Snapshot>,
}

/// One restorable state for the session undo stack (M4): the 13 pile contents plus the
/// moves counter — exactly the state `undo()` puts back. Not part of the save format.
#[derive(Clone, Debug)]
struct Snapshot {
    stock: Vec<Card>,
    waste: Vec<Card>,
    tableau: [Vec<Card>; 7],
    foundations: [Vec<Card>; 4],
    moves: u32,
}

impl Game {
    /// Fresh deal: shuffle 0..51 with the seeded RNG, deal column-wise (pile i gets i+1
    /// cards), remainder to the stock. Same seed → same deal (that's the point of `rng.rs`).
    pub fn new(seed: u64) -> Self {
        let mut deck: Vec<Card> = (0..52).map(Card).collect();
        let mut rng = Rng::new(seed);
        rng.shuffle(&mut deck);
        let mut tableau: [Vec<Card>; 7] = Default::default();
        for (i, pile) in tableau.iter_mut().enumerate() {
            *pile = deck.drain(..=i).collect();
        }
        Game {
            stock: deck,
            waste: Vec::new(),
            tableau,
            foundations: Default::default(),
            moves: 0,
            seed,
            history: Vec::new(),
        }
    }

    /// The seed this game was dealt with (0 for a game rebuilt by `decode`).
    pub fn seed(&self) -> u64 {
        self.seed
    }

    /// Capture the current state for the undo stack (M4). Called only on the paths that
    /// are about to succeed, so a rejected move never lands on the stack.
    fn snapshot(&self) -> Snapshot {
        Snapshot {
            stock: self.stock.clone(),
            waste: self.waste.clone(),
            tableau: self.tableau.clone(),
            foundations: self.foundations.clone(),
            moves: self.moves,
        }
    }

    /// Session-only undo (M4, PLAN.md §5): restore the state before the last successful
    /// `draw`/`move_run` — piles and the moves counter exactly as they were. Returns false
    /// on an empty stack (a no-op). Not persisted: the stack is empty after a new deal
    /// and after a RESUME (`decode`), so undo never crosses sessions.
    pub fn undo(&mut self) -> bool {
        let Some(s) = self.history.pop() else {
            return false;
        };
        self.stock = s.stock;
        self.waste = s.waste;
        self.tableau = s.tableau;
        self.foundations = s.foundations;
        self.moves = s.moves;
        true
    }

    /// Draw 1: stock top → waste. If the stock is empty, recycle the waste into the stock
    /// (flipping it preserves the original draw order) and try again — unlimited redeals.
    /// Returns true if the stock or waste changed; false only when both are empty.
    /// Every successful draw (recycle included) pushes an undo snapshot first (M4).
    pub fn draw(&mut self) -> bool {
        if !self.stock.is_empty() {
            self.history.push(self.snapshot());
            self.waste.push(self.stock.pop().expect("stock just checked non-empty"));
            self.moves += 1;
            true
        } else if !self.waste.is_empty() {
            // Flip the waste over: its bottom (first-drawn card) becomes the new stock top.
            self.history.push(self.snapshot());
            self.stock.extend(self.waste.drain(..).rev());
            true
        } else {
            false
        }
    }

    /// Can the cards from `from` up the pile be lifted as one run? Klondike tableau cards
    /// are all face-up, so this only checks the run shape: strictly descending by one,
    /// alternating colors. A lone top card (`from == len - 1`) is always liftable.
    pub fn can_lift(&self, pile: usize, from: usize) -> bool {
        if pile >= 7 || from >= self.tableau[pile].len() {
            return false;
        }
        let p = &self.tableau[pile];
        (from..p.len() - 1).all(|i| {
            let (a, b) = (p[i], p[i + 1]);
            // Deeper card `a` sits under `b`, so a run descends: a is one rank above b.
            b.rank() as u32 + 1 == a.rank() as u32 && a.is_red() != b.is_red()
        })
    }

    /// May `card` be placed on `pile`? Tableau: one rank below the top, opposite color;
    /// empty tableau accepts Kings only. Foundation: same suit, one rank above the top;
    /// empty foundation accepts Aces only. Stock/waste are never destinations.
    pub fn can_place(&self, card: Card, pile: Pile) -> bool {
        match pile {
            Pile::Tableau(i) if i < 7 => match self.tableau[i].last() {
                None => card.rank() == 12,
                Some(top) => {
                    card.rank() as u32 + 1 == top.rank() as u32 && card.is_red() != top.is_red()
                }
            },
            Pile::Foundation(i) if i < 4 => match self.foundations[i].last() {
                None => card.rank() == 0,
                // Foundations ascend A→K: the new card is one rank above the top.
                Some(top) => card.suit() == top.suit() && card.rank() as u32 == top.rank() as u32 + 1,
            },
            _ => false,
        }
    }

    /// Validate and apply a move.
    ///
    /// - `to` a **foundation**: exactly one card moves — the **top** of `from` (Klondike:
    ///   only the accessible card can be played). `from_idx` is ignored.
    /// - `to` a **tableau**: a run moves — `p[from_idx..]` for a tableau source (must pass
    ///   `can_lift`), or the single top card for waste/foundation sources (`from_idx`
    ///   ignored).
    /// - Stock/waste are never destinations.
    ///
    /// Returns false on any illegal move, leaving state and `moves` untouched. A successful
    /// move pushes an undo snapshot first (M4); a rejected one pushes nothing.
    pub fn move_run(&mut self, from: Pile, from_idx: usize, to: Pile) -> bool {
        match to {
            // Foundation: takes exactly one card, the top of the source.
            Pile::Foundation(di) if di < 4 => {
                let Some(card) = self.top_of(from) else {
                    return false;
                };
                if !self.can_place(card, to) {
                    return false;
                }
                self.history.push(self.snapshot());
                self.pop_top(from);
                self.foundations[di].push(card);
                self.moves += 1;
                true
            }
            // Tableau: takes the whole run.
            Pile::Tableau(ti) if ti < 7 => {
                let Some(run) = self.lift_run(from, from_idx) else {
                    return false;
                };
                if !self.can_place(run[0], to) {
                    return false;
                }
                self.history.push(self.snapshot());
                match from {
                    Pile::Tableau(i) if i < 7 => self.tableau[i].truncate(from_idx),
                    Pile::Waste => {
                        self.waste.pop();
                    }
                    Pile::Foundation(i) if i < 4 => {
                        self.foundations[i].pop();
                    }
                    _ => unreachable!(), // lift_run returned Some: source is valid and non-empty
                }
                self.tableau[ti].extend_from_slice(&run);
                self.moves += 1;
                true
            }
            _ => false, // Stock/Waste are never destinations.
        }
    }

    /// The top card of `from`, if the pile exists and is non-empty.
    fn top_of(&self, from: Pile) -> Option<Card> {
        match from {
            Pile::Tableau(i) if i < 7 => self.tableau[i].last().copied(),
            Pile::Waste => self.waste.last().copied(),
            Pile::Foundation(i) if i < 4 => self.foundations[i].last().copied(),
            _ => None,
        }
    }

    /// The cards a tableau-destination move would take from `from`: the validated run
    /// `p[from_idx..]` for a tableau source, or the single top card for waste/foundation.
    /// None when the source is empty, out of range, or the run is illegal.
    fn lift_run(&self, from: Pile, from_idx: usize) -> Option<Vec<Card>> {
        match from {
            Pile::Tableau(i) if i < 7 => {
                if !self.can_lift(i, from_idx) {
                    return None;
                }
                Some(self.tableau[i][from_idx..].to_vec())
            }
            Pile::Waste => self.waste.last().copied().map(|c| vec![c]),
            Pile::Foundation(i) if i < 4 => self.foundations[i].last().copied().map(|c| vec![c]),
            _ => None,
        }
    }

    /// Remove the top card of `from` (the foundation-destination move). Only called after
    /// `top_of` returned Some, so the pile exists and is non-empty.
    fn pop_top(&mut self, from: Pile) {
        match from {
            Pile::Tableau(i) if i < 7 => {
                self.tableau[i].pop();
            }
            Pile::Waste => {
                self.waste.pop();
            }
            Pile::Foundation(i) if i < 4 => {
                self.foundations[i].pop();
            }
            _ => unreachable!(),
        }
    }

    /// All 52 cards on the foundations.
    pub fn is_won(&self) -> bool {
        self.foundations.iter().map(Vec::len).sum::<usize>() == 52
    }

    /// Save format v1 (M3): whitespace-separated tokens — a leading version digit, the move
    /// counter, 13 pile lengths (stock, waste, tableau 0..6, foundations 0..3), then the 52
    /// card indices in the same pile order: 67 tokens total.
    pub fn encode(&self) -> String {
        let mut s = String::with_capacity(176);
        s.push_str(&SAVE_VERSION.to_string());
        s.push(' ');
        s.push_str(&self.moves.to_string());
        s.push(' ');
        s.push_str(&self.stock.len().to_string());
        s.push(' ');
        s.push_str(&self.waste.len().to_string());
        for p in &self.tableau {
            s.push(' ');
            s.push_str(&p.len().to_string());
        }
        for p in &self.foundations {
            s.push(' ');
            s.push_str(&p.len().to_string());
        }
        for p in self.stock.iter().chain(self.waste.iter()).chain(self.tableau.iter().flatten()).chain(self.foundations.iter().flatten()) {
            s.push(' ');
            s.push_str(&p.0.to_string());
        }
        s
    }

    /// Inverse of `encode`. Returns `None` on anything malformed: wrong version digit, wrong
    /// token count, lengths not summing to 52, card indices out of range, or duplicate cards.
    /// The seed is not part of the format (a resumed game doesn't need it); it is set to 0.
    pub fn decode(s: &str) -> Option<Self> {
        let t: Vec<u32> = s.split_whitespace().map(|x| x.parse().ok()).collect::<Option<Vec<u32>>>()?;
        // Format v1: version digit, move counter, 13 pile lengths (stock, waste, 7 tableau,
        // 4 foundations) + 52 cards = 67 tokens.
        if t.len() != 67 {
            return None;
        }
        if t[0] != SAVE_VERSION {
            return None;
        }
        let moves = t[1];
        // The 52 card tokens must be in range 0..52 with no duplicates...
        let mut seen = [false; 52];
        for &c in &t[15..] {
            if c > 51 || seen[c as usize] {
                return None;
            }
            seen[c as usize] = true;
        }
        // ...and the 13 declared pile lengths must sum to 52.
        if t[2..15].iter().map(|&x| x as usize).sum::<usize>() != 52 {
            return None;
        }
        let cards: Vec<Card> = t[15..].iter().map(|&c| Card(c as u8)).collect();
        let mut stock = Vec::new();
        let mut waste = Vec::new();
        let mut tableau: [Vec<Card>; 7] = Default::default();
        let mut foundations: [Vec<Card>; 4] = Default::default();
        // Slice in the encoded order: stock, waste, tableau 0..6, foundations 0..3.
        // The pile lengths sit at t[2..15]: stock t[2], waste t[3], tableau t[4+i], foundation t[11+i].
        let mut off = 0;
        stock.extend_from_slice(&cards[off..off + t[2] as usize]);
        off += t[2] as usize;
        waste.extend_from_slice(&cards[off..off + t[3] as usize]);
        off += t[3] as usize;
        for (i, p) in tableau.iter_mut().enumerate() {
            p.extend_from_slice(&cards[off..off + t[4 + i] as usize]);
            off += t[4 + i] as usize;
        }
        for (i, p) in foundations.iter_mut().enumerate() {
            p.extend_from_slice(&cards[off..off + t[11 + i] as usize]);
            off += t[11 + i] as usize;
        }
        debug_assert_eq!(off, 52);
        Some(Game {
            stock,
            waste,
            tableau,
            foundations,
            moves,
            seed: 0,
            history: Vec::new(), // undo is session-only (M4): a resumed game starts with an empty stack
        })
    }
}

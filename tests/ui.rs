//! Acceptance tests for the UI layer: layout math, cursor navigation,
//! press mapping, win freeze, render smoke. All headless — no PengVIn, no game process.

use pengvin_mod::phone::{PRESS_ACCEPT, PRESS_BACK, PRESS_DOWN, PRESS_FIRST, PRESS_LEFT, PRESS_RIGHT, PRESS_UP};
use pengvin_solitaire::game::{Card, Game, Pile, SAVE_VERSION};
use pengvin_solitaire::saves::Stats;
use pengvin_solitaire::sound;
use pengvin_solitaire::ui::{
    pile_order, slot_rect, title_rows, text_width, Cursor, Mode, TitleChoice, Ui, CARD_H, CARD_W,
    CENTER_SCALE, EDGE_SCALE, H, RANK_SCALE, W,
};

/// Card shorthand: suit 0 = spades, 1 = hearts, 2 = diamonds, 3 = clubs; rank 0 = Ace.
fn c(suit: u8, rank: u8) -> Card {
    Card(suit * 13 + rank)
}

/// Craft a game state through the real save format (exercises `decode` on the way in).
/// Unmentioned cards are padded into the stock, so the state always sums to 52.
fn crafted(tab: [&[Card]; 7], found: [&[Card]; 4], waste: &[Card]) -> Game {
    let mut used = [false; 52];
    let all = tab
        .iter()
        .flat_map(|p| p.iter())
        .chain(found.iter().flat_map(|p| p.iter()))
        .chain(waste.iter());
    for card in all {
        assert!(card.0 < 52 && !used[card.0 as usize], "fixture cards must be valid and unique");
        used[card.0 as usize] = true;
    }
    let stock_full: Vec<Card> = (0..52usize).filter(|i| !used[*i]).map(|i| Card(i as u8)).collect();
    let mut s = format!("{} 0 {} {}", SAVE_VERSION, stock_full.len(), waste.len());
    for p in tab {
        s.push_str(&format!(" {}", p.len()));
    }
    for p in found {
        s.push_str(&format!(" {}", p.len()));
    }
    for card in stock_full.iter().chain(waste.iter()).chain(tab.iter().flat_map(|p| p.iter())).chain(found.iter().flat_map(|p| p.iter())) {
        s.push_str(&format!(" {}", card.0));
    }
    Game::decode(&s).expect("crafted state must decode")
}

/// Wrap a game in a `Ui` the way `Ui::new` leaves it: board mode, cursor on the stock.
fn ui_with(game: Game) -> Ui {
    Ui {
        game,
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
        stats: Stats::default(),
        sounds: Vec::new(),
        sound_on: true,
        sound_changed: false,
    }
}

/// A `Ui` sitting on the title screen (the entry point).
fn ui_at_title() -> Ui {
    let mut ui = ui_with(Game::new(42));
    ui.mode = Mode::Title;
    ui
}

/// Walk the cursor to `target` with RIGHT presses (the wrap reaches every pile in <= 12).
fn goto(ui: &mut Ui, target: Pile) {
    for _ in 0..13 {
        if ui.cursor.pile == target {
            return;
        }
        ui.press(PRESS_RIGHT);
    }
    panic!("cursor never reached {target:?}");
}

// --- layout math (rects fit 512x1024, no overlap) ------------------------------------------------------

#[test]
fn layout_fits_the_screen() {
    for slot in 0..13 {
        let r = slot_rect(slot);
        assert!(r.x + CARD_W <= W, "slot {slot} fits horizontally");
        assert!(r.y + CARD_H <= H, "slot {slot} starts on screen");
    }
    // Top row (slots 0..5) sits above the tableau row (slots 6..12).
    assert!(slot_rect(6).y > slot_rect(0).y);
}

#[test]
fn piles_do_not_overlap_horizontally() {
    for row in [0..6usize, 6..13] {
        let xs: Vec<usize> = row.map(slot_rect).map(|r| r.x).collect();
        let mut sorted = xs.clone();
        sorted.sort_unstable();
        // Each card is 64 wide with an 8px gutter: slot n+1 starts at least CARD_W later.
        for w in sorted.windows(2) {
            assert!(w[1] >= w[0] + CARD_W, "slots overlap: {xs:?}");
        }
    }
}

// --- card-face glyph scales -----------------------------------------------------------------------------------

#[test]
fn card_glyph_scales_fit_the_card_face() {
    // Pinned defaults: uniform 1.5x of the original scale-2 cards. A follow-up
    // settings PR may change these; the fit invariants below must keep holding.
    assert_eq!((RANK_SCALE, EDGE_SCALE, CENTER_SCALE), (3, 3, 3));

    // The widest rank string ("10") and the centre pip fit the 64px face with the
    // 4px corner margins.
    assert!(text_width("10", RANK_SCALE) <= CARD_W - 8, "rank fits horizontally");
    assert!(7 * RANK_SCALE <= CARD_H - 8, "rank fits vertically");
    assert!(text_width("\u{2660}", CENTER_SCALE) <= CARD_W - 8);
    assert!(7 * CENTER_SCALE <= CARD_H - 8);

    // The three glyph stacks never overlap vertically: rank (top margin) above the
    // centre pip, centre pip above the edge suit (bottom margin).
    let rank_bottom = 4 + 7 * RANK_SCALE;
    let mid_top = CARD_H / 2 - (7 * CENTER_SCALE) / 2;
    let mid_bottom = mid_top + 7 * CENTER_SCALE;
    let edge_top = CARD_H - 4 - 7 * EDGE_SCALE;
    assert!(rank_bottom < mid_top, "rank clears the centre pip");
    assert!(mid_bottom < edge_top, "centre pip clears the edge suit");
}

// --- cursor navigation -------------------------------------------------------------------

#[test]
fn right_walks_every_pile_and_wraps() {
    let mut ui = Ui::new(42);
    let order = pile_order();
    assert_eq!(ui.cursor.pile, Pile::Stock);
    for (i, &p) in order.iter().enumerate() {
        assert_eq!(ui.cursor.pile, p, "stop {i} of the walk");
        ui.press(PRESS_RIGHT);
    }
    assert_eq!(ui.cursor.pile, Pile::Stock, "RIGHT wraps back to the stock");
    ui.press(PRESS_LEFT);
    assert_eq!(ui.cursor.pile, Pile::Tableau(6), "LEFT wraps to the last tableau column");
}

#[test]
fn up_down_moves_within_a_tableau_pile() {
    let mut ui = Ui::new(42);
    goto(&mut ui, Pile::Tableau(6)); // 7 cards; arriving clamps idx to the top card
    assert_eq!(ui.cursor.idx, 6);
    ui.press(PRESS_DOWN);
    assert_eq!(ui.cursor.idx, 0, "DOWN from the top wraps to the bottom card");
    ui.press(PRESS_UP);
    assert_eq!(ui.cursor.idx, 6, "UP returns to the top card");
    ui.press(PRESS_UP);
    assert_eq!(ui.cursor.idx, 5);
}

#[test]
fn top_row_piles_have_a_single_slot() {
    let mut ui = Ui::new(42);
    goto(&mut ui, Pile::Waste);
    ui.press(PRESS_DOWN);
    ui.press(PRESS_DOWN);
    assert_eq!(ui.cursor.idx, 0, "waste has one selectable slot");
    goto(&mut ui, Pile::Foundation(2));
    ui.press(PRESS_DOWN);
    assert_eq!(ui.cursor.idx, 0);
}

// --- press mapping: stock ----------------------------------------------------------------

#[test]
fn accept_on_stock_draws_and_recycles() {
    let mut ui = Ui::new(1); // this seed deals a 24-card stock (tests/game.rs pins it)
    for _ in 0..24 {
        ui.press(PRESS_ACCEPT);
    }
    assert_eq!(ui.game.waste.len(), 24);
    assert_eq!(ui.game.moves, 24, "one move per draw");
    ui.press(PRESS_ACCEPT); // recycle
    assert_eq!(ui.game.stock.len(), 24);
    assert!(ui.game.waste.is_empty());
    assert_eq!(ui.game.moves, 24, "the recycle itself is not a move");
}

#[test]
fn wheel_draws_one_per_notch() {
    let mut ui = Ui::new(1);
    ui.wheel(3);
    assert_eq!(ui.game.waste.len(), 3);
    assert_eq!(ui.game.moves, 3);
    ui.wheel(-2); // negative notches draw too
    assert_eq!(ui.game.waste.len(), 5);
    ui.wheel(i32::MAX); // clamped to one cycle's worth; no panic, cards conserved
    assert_eq!(ui.game.stock.len() + ui.game.waste.len(), 24);
    assert!(ui.game.waste.len() <= 24);
}

// --- press mapping: lift / place / cancel ---------------------------------------------------

#[test]
fn accept_lifts_a_run_places_it_and_back_cancels() {
    // T0: 7♠ 6♥ 5♠ (a liftable run). T1: 8♦ (accepts the black 7). T2: 7♥ (rejects it).
    let tab: [&[Card]; 7] = [
        &[c(0, 6), c(1, 5), c(0, 4)],
        &[c(2, 7)],
        &[c(1, 6)],
        Default::default(),
        Default::default(),
        Default::default(),
        Default::default(),
    ];
    let mut ui = ui_with(crafted(tab, Default::default(), &[]));

    goto(&mut ui, Pile::Tableau(0));
    assert_eq!(ui.cursor.idx, 2, "arriving on a pile selects its top card");
    ui.press(PRESS_DOWN); // idx 0: the bottom of the run
    assert_eq!(ui.cursor.idx, 0);
    ui.press(PRESS_ACCEPT); // lift the run
    assert_eq!(ui.carrying, Some((Pile::Tableau(0), 0)));

    ui.press(PRESS_BACK); // cancel the carry, app stays open
    assert!(ui.carrying.is_none());

    ui.press(PRESS_ACCEPT); // lift again
    goto(&mut ui, Pile::Tableau(2)); // 7♥: same rank as our run head → illegal
    ui.press(PRESS_ACCEPT);
    assert_eq!(ui.carrying, Some((Pile::Tableau(0), 0)), "illegal placement keeps the carry");
    assert_eq!(ui.game.tableau[0].len(), 3, "state untouched by the illegal move");

    goto(&mut ui, Pile::Tableau(1)); // 8♦: accepts
    ui.press(PRESS_ACCEPT);
    assert!(ui.carrying.is_none());
    assert!(ui.game.tableau[0].is_empty());
    assert_eq!(ui.game.tableau[1], vec![c(2, 7), c(0, 6), c(1, 5), c(0, 4)]);
    assert_eq!(ui.game.moves, 1);

    ui.press(PRESS_BACK); // nothing carried now → the app closes (false)
    assert!(!ui.press(PRESS_BACK));
}

#[test]
fn accept_on_the_stock_never_lifts() {
    let mut ui = Ui::new(42);
    ui.press(PRESS_ACCEPT); // draw
    assert!(ui.carrying.is_none());
    assert_eq!(ui.game.waste.len(), 1);
}

// --- win -------------------------------------------------------------------------------------

/// Near-win: every foundation holds A..Q of its suit; the four kings are the stock.
/// `draw` pops from the back, so the draw order is K♣ K♦ K♥ K♠.
fn win_fixture() -> Game {
    let mut s = String::from("1 0 4 0 0 0 0 0 0 0 0 12 12 12 12"); // version, moves, stock=4, foundations 12 each
    s.push_str(" 12 25 38 51"); // K♠ K♥ K♦ K♣ (back of the stock draws first)
    for base in [0usize, 13, 26, 39] {
        for r in 0..12 {
            s.push_str(&format!(" {}", base + r));
        }
    }
    Game::decode(&s).expect("win fixture must decode")
}

#[test]
fn winning_game_freezes_input_and_paints_the_win_screen() {
    let mut ui = ui_with(win_fixture());
    // Draw order K♣ K♦ K♥ K♠ → foundations 3, 2, 1, 0.
    for target in [Pile::Foundation(3), Pile::Foundation(2), Pile::Foundation(1), Pile::Foundation(0)] {
        goto(&mut ui, Pile::Stock);
        ui.press(PRESS_ACCEPT); // draw
        goto(&mut ui, Pile::Waste);
        ui.press(PRESS_ACCEPT); // lift the king
        goto(&mut ui, target);
        ui.press(PRESS_ACCEPT); // place
    }
    assert!(ui.won);
    assert!(ui.game.is_won());
    assert_eq!(ui.game.moves, 8, "4 draws + 4 placements");

    // Frozen: everything but Back is a consumed no-op; Back closes.
    let before = ui.game.encode();
    assert!(ui.press(PRESS_LEFT));
    assert!(ui.press(PRESS_ACCEPT));
    assert!(!ui.press(PRESS_BACK));
    assert_eq!(ui.game.encode(), before, "frozen board never changes");

    // The win screen is its own picture (differs from the board render). Heap buffers: two
    // 2 MiB fixed arrays would blow the test thread's stack.
    let mut vboard = vec![0u8; W * H * 4];
    let mut vwin = vec![0u8; W * H * 4];
    ui.render(vboard.as_mut_slice().try_into().unwrap());
    ui.won = false;
    ui.render(vwin.as_mut_slice().try_into().unwrap());
    ui.won = true;
    assert_ne!(vboard, vwin);
    assert!(vwin.iter().any(|&p| p != 0));
}

// --- render smoke (fills the buffer, changes when state changes) ---------------------------------------------

#[test]
fn render_fills_the_buffer_and_changes_with_state() {
    let mut ui = Ui::new(42);
    // Heap-allocate: a 2 MiB fixed array would blow the test thread's 2 MiB stack.
    let mut va = vec![0u8; W * H * 4];
    let mut vb = vec![0u8; W * H * 4];
    let a: &mut [u8; W * H * 4] = va.as_mut_slice().try_into().unwrap();
    let b: &mut [u8; W * H * 4] = vb.as_mut_slice().try_into().unwrap();
    ui.render(a);
    assert!(a.iter().any(|&p| p != 0), "something is painted");
    ui.render(a);
    let mut again = vec![0u8; W * H * 4];
    ui.render(again.as_mut_slice().try_into().unwrap());
    assert_eq!(a, again.as_slice(), "render is deterministic");

    ui.press(PRESS_ACCEPT); // a draw: waste goes from empty slot to a face card
    ui.render(b);
    assert_ne!(a, b.as_slice(), "state change repaints differently");
}

/// Count pixels where blue clearly dominates red — the carry cursor's signature.
fn blue_dominant_pixels(buf: &[u8]) -> usize {
    buf.chunks(4)
        .filter(|p| p[2] as i32 - p[0] as i32 > 60 && p[2] > 150)
        .count()
}

#[test]
fn carrying_turns_the_cursor_blue() {
    let mut ui = Ui::new(42);
    goto(&mut ui, Pile::Tableau(3));
    let mut idle = vec![0u8; W * H * 4];
    ui.render(idle.as_mut_slice().try_into().unwrap());

    ui.carrying = Some((Pile::Tableau(0), 0));
    let mut carried = vec![0u8; W * H * 4];
    ui.render(carried.as_mut_slice().try_into().unwrap());

    assert_ne!(idle, carried, "carry state repaints the cursor");
    // The idle cursor is amber (red-dominant); the carry cursor is blue. The stock back is
    // blue-ish in both renders, so the delta isolates the cursor pixels.
    let idle_blue = blue_dominant_pixels(&idle);
    let carried_blue = blue_dominant_pixels(&carried);
    assert!(carried_blue > idle_blue, "carry cursor adds blue pixels: {idle_blue} -> {carried_blue}");
    assert!(idle_blue > 0, "the stock back is the only blue in the idle render");

    // Cancelling the carry restores the amber cursor exactly.
    ui.carrying = None;
    let mut again = vec![0u8; W * H * 4];
    ui.render(again.as_mut_slice().try_into().unwrap());
    assert_eq!(idle, again);
}

// --- title screen, stats screen, resume wiring seams ----------------------------------------------------------------

#[test]
fn title_screen_navigates_and_choices_route_to_lib() {
    let mut ui = ui_at_title();
    assert_eq!(ui.title_sel, 0);
    assert_eq!(title_rows(ui.sound_on)[ui.title_sel], "NEW GAME");

    // UP/DOWN walk the rows, wrapping both ways.
    ui.press(PRESS_DOWN);
    assert_eq!(ui.title_sel, 1);
    ui.press(PRESS_DOWN);
    assert_eq!(ui.title_sel, 2);
    ui.press(PRESS_DOWN);
    assert_eq!(ui.title_sel, 3, "the SOUND row is fourth");
    ui.press(PRESS_DOWN);
    assert_eq!(ui.title_sel, 0, "the row list wraps");
    ui.press(PRESS_UP);
    assert_eq!(ui.title_sel, 3, "UP wraps backwards");
    // LEFT/RIGHT are consumed no-ops on a vertical list.
    let before = ui.title_sel;
    ui.press(PRESS_LEFT);
    ui.press(PRESS_RIGHT);
    assert_eq!(ui.title_sel, before);

    // STATS row: ACCEPT switches screens in-place (no IO); Back returns to the title.
    ui.title_sel = 2;
    ui.press(PRESS_ACCEPT);
    assert_eq!(ui.mode, Mode::Stats);
    assert!(ui.press(PRESS_UP), "stats screen consumes input");
    assert_eq!(ui.mode, Mode::Stats);
    assert!(ui.press(PRESS_BACK));
    assert_eq!(ui.mode, Mode::Title, "Back on the stats sheet returns to the title");

    // NEW GAME / RESUME rows: ACCEPT raises the choice for lib.rs to perform; the screen
    // stays on the title until lib.rs flips the mode.
    ui.title_sel = 0;
    ui.press(PRESS_ACCEPT);
    assert_eq!(ui.choice, Some(TitleChoice::NewGame));
    assert_eq!(ui.mode, Mode::Title);
    ui.title_sel = 1;
    ui.press(PRESS_ACCEPT);
    assert_eq!(ui.choice, Some(TitleChoice::Resume));

    // Back on the title closes the app (nothing carried to cancel).
    assert!(!ui.press(PRESS_BACK));
}

#[test]
fn wheel_is_ignored_off_the_board() {
    let mut ui = ui_at_title();
    let stock_before = ui.game.stock.len();
    ui.wheel(5);
    assert_eq!(ui.game.stock.len(), stock_before, "no draws happen on the title screen");
    assert!(ui.game.waste.is_empty());
}

#[test]
fn win_edge_fires_once_per_transition() {
    // Same winning sequence as the freeze test: draw the four kings, place them.
    let mut ui = ui_with(win_fixture());
    for target in [Pile::Foundation(3), Pile::Foundation(2), Pile::Foundation(1), Pile::Foundation(0)] {
        goto(&mut ui, Pile::Stock);
        ui.press(PRESS_ACCEPT); // draw
        goto(&mut ui, Pile::Waste);
        ui.press(PRESS_ACCEPT); // lift the king
        goto(&mut ui, target);
        ui.press(PRESS_ACCEPT); // place
    }
    assert!(ui.won);
    assert!(ui.just_won, "the win transition raises the edge lib.rs consumes");
    // lib.rs consumes it (mem::replace false); the frozen board never re-raises it.
    ui.just_won = false;
    ui.press(PRESS_ACCEPT);
    ui.press(PRESS_DOWN);
    assert!(!ui.just_won);
}

#[test]
fn title_and_stats_screens_render_their_own_pictures() {
    let mut ui = ui_at_title();
    let mut title = vec![0u8; W * H * 4];
    ui.render(title.as_mut_slice().try_into().unwrap());
    assert!(title.iter().any(|&p| p != 0), "title screen paints");

    // Moving the title selection repaints (the amber band moves).
    ui.press(PRESS_DOWN);
    let mut title2 = vec![0u8; W * H * 4];
    ui.render(title2.as_mut_slice().try_into().unwrap());
    assert_ne!(title, title2, "title selection repaints");

    // The stats sheet is its own picture, and reflects the stats.
    ui.stats.played = 3;
    ui.stats.wins = 1;
    ui.stats.best_moves = 90;
    ui.mode = Mode::Stats;
    let mut stats = vec![0u8; W * H * 4];
    ui.render(stats.as_mut_slice().try_into().unwrap());
    assert_ne!(title, stats, "stats screen differs from the title screen");
    assert!(stats.iter().any(|&p| p != 0));
}

// --- FIRST-press undo ----------------------------------------------------------------------------------------------------

#[test]
fn first_undoes_draws_and_unwinds_to_the_fresh_deal() {
    let mut ui = Ui::new(1); // this seed deals a 24-card stock
    let initial = ui.game.encode();

    // Draw five cards, then undo them one press at a time.
    for _ in 0..5 {
        ui.press(PRESS_ACCEPT);
    }
    assert_eq!(ui.game.waste.len(), 5);
    assert_eq!(ui.game.moves, 5);
    for _ in 0..5 {
        ui.press(PRESS_FIRST);
    }
    assert!(ui.game.waste.is_empty());
    assert_eq!(ui.game.moves, 0);
    assert_eq!(ui.game.encode(), initial, "undoing every draw restores the fresh deal");

    // Empty stack: FIRST is a consumed no-op, state untouched.
    ui.press(PRESS_FIRST);
    assert_eq!(ui.game.encode(), initial);

    // Wheel draws are undoable too (they go through the same engine path).
    ui.wheel(2);
    assert_eq!(ui.game.waste.len(), 2);
    ui.press(PRESS_FIRST);
    assert_eq!(ui.game.waste.len(), 1);
    ui.press(PRESS_FIRST);
    assert!(ui.game.waste.is_empty());
}

#[test]
fn first_undoes_a_tableau_move_and_keeps_the_cursor_in_range() {
    // T0: 7♠ 6♥ 5♠ (liftable run). T1: 8♦ (red 8 accepts a black 7).
    let tab: [&[Card]; 7] = [
        &[c(0, 6), c(1, 5), c(0, 4)],
        &[c(2, 7)],
        Default::default(),
        Default::default(),
        Default::default(),
        Default::default(),
        Default::default(),
    ];
    let mut ui = ui_with(crafted(tab, Default::default(), &[]));
    let initial = ui.game.encode();

    // Lift the whole run and place it on T1.
    goto(&mut ui, Pile::Tableau(0));
    ui.press(PRESS_DOWN); // idx 0: the bottom of the run
    ui.press(PRESS_ACCEPT); // lift
    goto(&mut ui, Pile::Tableau(1));
    ui.press(PRESS_ACCEPT); // place: 8♦ 7♠ 6♥ 5♠
    assert_eq!(ui.game.tableau[1].len(), 4);
    assert_eq!(ui.game.moves, 1);
    assert_eq!(ui.cursor.idx, 3, "the follow-the-move cursor sits on the pile top");

    // FIRST undoes the move: T1 shrinks back under the cursor — idx must stay in range.
    ui.press(PRESS_FIRST);
    assert_eq!(ui.game.encode(), initial, "undo restores both piles and un-counts the move");
    assert_eq!(ui.cursor.pile, Pile::Tableau(1));
    assert_eq!(ui.cursor.idx, 0, "undo shrank the cursor's pile: idx clamped into range");
    ui.press(PRESS_DOWN); // the 1-card pile wraps to itself, no panic
    assert_eq!(ui.cursor.idx, 0);
}

#[test]
fn first_is_a_no_op_while_carrying() {
    // T0: 7♠ 6♥ 5♠. T1: 8♦. Lift the run, then FIRST: no undo happens.
    let tab: [&[Card]; 7] = [
        &[c(0, 6), c(1, 5), c(0, 4)],
        &[c(2, 7)],
        Default::default(),
        Default::default(),
        Default::default(),
        Default::default(),
        Default::default(),
    ];
    let mut ui = ui_with(crafted(tab, Default::default(), &[]));

    goto(&mut ui, Pile::Tableau(0));
    ui.press(PRESS_DOWN); // idx 0
    ui.press(PRESS_ACCEPT); // lift the run
    assert_eq!(ui.carrying, Some((Pile::Tableau(0), 0)));
    let before = ui.game.encode();

    ui.press(PRESS_FIRST); // blocked while carrying
    assert_eq!(ui.carrying, Some((Pile::Tableau(0), 0)), "the carry survives");
    assert_eq!(ui.game.encode(), before, "no undo while carrying");

    // Back cancels the carry, and only then does FIRST undo — but there is nothing to
    // undo yet (the carry was never placed), so the stack is still empty.
    ui.press(PRESS_BACK);
    assert!(ui.carrying.is_none());
    ui.press(PRESS_FIRST);
    assert_eq!(ui.game.encode(), before);
}

#[test]
fn first_is_a_no_op_on_the_frozen_win_screen() {
    let mut ui = ui_with(win_fixture());
    for target in [Pile::Foundation(3), Pile::Foundation(2), Pile::Foundation(1), Pile::Foundation(0)] {
        goto(&mut ui, Pile::Stock);
        ui.press(PRESS_ACCEPT); // draw
        goto(&mut ui, Pile::Waste);
        ui.press(PRESS_ACCEPT); // lift the king
        goto(&mut ui, target);
        ui.press(PRESS_ACCEPT); // place
    }
    assert!(ui.won);
    let before = ui.game.encode();

    // Frozen board: FIRST is swallowed like every other non-Back press — no undo after a win.
    for _ in 0..3 {
        assert!(ui.press(PRESS_FIRST));
    }
    assert_eq!(ui.game.encode(), before, "the win screen never undoes");
    assert!(ui.won);
}

#[test]
fn first_is_a_no_op_after_resume_until_new_moves_are_made() {
    // Undo is session-only: a resumed game (decode) starts with an empty
    // stack, so the first FIRST does nothing; fresh moves are undoable again.
    let tab: [&[Card]; 7] = [
        &[c(0, 6)],
        Default::default(),
        Default::default(),
        Default::default(),
        Default::default(),
        Default::default(),
        Default::default(),
    ];
    let mut ui = ui_with(crafted(tab, Default::default(), &[]));
    let resumed = ui.game.encode();

    ui.press(PRESS_FIRST);
    assert_eq!(ui.game.encode(), resumed, "no undo history crosses the resume");

    // A fresh draw is undoable again.
    goto(&mut ui, Pile::Stock);
    ui.press(PRESS_ACCEPT);
    assert_eq!(ui.game.moves, 1);
    ui.press(PRESS_FIRST);
    assert_eq!(ui.game.moves, 0);
    assert_eq!(ui.game.encode(), resumed);

    // FIRST on the title screen is likewise a consumed no-op (undo is board-only).
    ui.mode = Mode::Title;
    assert!(ui.press(PRESS_FIRST));
    assert_eq!(ui.mode, Mode::Title);
}

// --- sound cues --------------------------------------------------------------------------------------------------------------

#[test]
fn sound_row_toggles_in_place_and_raises_the_edge() {
    let mut ui = ui_at_title();
    assert!(ui.sound_on, "sound starts on");
    assert_eq!(title_rows(ui.sound_on)[3], "SOUND ON");

    // Walk to the SOUND row; ACCEPT toggles in place (the row stays selected).
    for _ in 0..3 {
        ui.press(PRESS_DOWN);
    }
    assert_eq!(ui.title_sel, 3);
    ui.press(PRESS_ACCEPT);
    assert!(!ui.sound_on);
    assert!(ui.sound_changed, "the edge lib.rs consumes to persist");
    assert_eq!(ui.mode, Mode::Title, "toggling stays on the title screen");
    assert_eq!(title_rows(ui.sound_on)[3], "SOUND OFF");

    // The row label repaints with the setting.
    let mut muted = vec![0u8; W * H * 4];
    ui.render(muted.as_mut_slice().try_into().unwrap());
    // Toggling back works too; clearing the edge is lib.rs's job.
    ui.sound_changed = false;
    ui.press(PRESS_ACCEPT);
    assert!(ui.sound_on, "the second toggle flips it back on");
    assert!(ui.sound_changed);
    let mut loud = vec![0u8; W * H * 4];
    ui.render(loud.as_mut_slice().try_into().unwrap());
    assert_ne!(muted, loud, "the SOUND row shows its state");
}

#[test]
fn draws_and_recycles_queue_their_cues() {
    let mut ui = Ui::new(1); // this seed deals a 24-card stock (tests/game.rs pins it)

    // One click per draw: accept on the stock, and the wheel's notches.
    ui.sounds.clear();
    ui.press(PRESS_ACCEPT);
    assert_eq!(ui.sounds, vec![sound::Event::Draw]);
    ui.sounds.clear();
    ui.wheel(23); // the rest of the stock
    assert_eq!(ui.sounds, vec![sound::Event::Draw; 23]);
    assert!(ui.game.stock.is_empty());

    // The next draw recycles: the sweep, not the click.
    ui.sounds.clear();
    ui.press(PRESS_ACCEPT);
    assert_eq!(ui.sounds, vec![sound::Event::Recycle]);
    assert_eq!(ui.game.stock.len(), 24, "the waste went back into the stock");
}

#[test]
fn place_and_invalid_cues_track_move_outcomes() {
    // T0: 7♠ 6♥ 5♠ (a liftable run). T1: 8♦ (accepts the black 7). T2: 7♥ (rejects it).
    let tab: [&[Card]; 7] = [
        &[c(0, 6), c(1, 5), c(0, 4)],
        &[c(2, 7)],
        &[c(1, 6)],
        Default::default(),
        Default::default(),
        Default::default(),
        Default::default(),
    ];
    let mut ui = ui_with(crafted(tab, Default::default(), &[]));

    goto(&mut ui, Pile::Tableau(0));
    ui.press(PRESS_DOWN); // idx 0: the bottom of the run
    ui.sounds.clear();
    ui.press(PRESS_ACCEPT); // lift: silent by design (not one of the five cues)
    assert!(ui.sounds.is_empty());
    assert_eq!(ui.carrying, Some((Pile::Tableau(0), 0)));

    goto(&mut ui, Pile::Tableau(2)); // 7♥: same rank as our run head → illegal
    ui.sounds.clear();
    ui.press(PRESS_ACCEPT);
    assert_eq!(ui.sounds, vec![sound::Event::Invalid], "the rejected placement buzzes");
    assert_eq!(ui.carrying, Some((Pile::Tableau(0), 0)), "the carry survives");

    goto(&mut ui, Pile::Tableau(1)); // 8♦: accepts
    ui.sounds.clear();
    ui.press(PRESS_ACCEPT);
    assert_eq!(ui.sounds, vec![sound::Event::Place], "the legal placement thunks");
    assert!(ui.carrying.is_none());
}

#[test]
fn the_win_cue_fires_on_the_winning_placement() {
    let mut ui = ui_with(win_fixture());
    for target in [Pile::Foundation(3), Pile::Foundation(2), Pile::Foundation(1), Pile::Foundation(0)] {
        goto(&mut ui, Pile::Stock);
        ui.press(PRESS_ACCEPT); // draw
        goto(&mut ui, Pile::Waste);
        ui.press(PRESS_ACCEPT); // lift the king
        goto(&mut ui, target);
        ui.sounds.clear();
        ui.press(PRESS_ACCEPT); // place
        if !ui.won {
            assert_eq!(ui.sounds, vec![sound::Event::Place], "ordinary placements thunk");
        }
    }
    assert!(ui.won);
    assert_eq!(ui.sounds, vec![sound::Event::Place, sound::Event::Win], "the winning placement also arpeggios");
}

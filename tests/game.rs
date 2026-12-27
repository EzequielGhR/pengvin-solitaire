//! M1 acceptance tests over the pure Klondike engine (PLAN.md §5). No PengVIn, no game
//! process: everything runs headless via `cargo test`.

use pengvin_solitaire::game::{Card, Game, Pile, SAVE_VERSION};

/// Card shorthand: suit 0 = spades, 1 = hearts, 2 = diamonds, 3 = clubs; rank 0 = Ace.
fn c(suit: u8, rank: u8) -> Card {
    Card(suit * 13 + rank)
}

/// Craft a game state through the real save format (exercises `decode` on the way in).
/// Piles the test does not care about are padded: any cards not mentioned here end up in
/// the stock, so the state always sums to the full 52 and `decode` stays strict.
fn crafted(stock: &[Card], waste: &[Card], tab: [&[Card]; 7], found: [&[Card]; 4]) -> Game {
    let mut used = [false; 52];
    let all = stock
        .iter()
        .chain(waste)
        .chain(tab.iter().flat_map(|p| p.iter()))
        .chain(found.iter().flat_map(|p| p.iter()));
    for card in all {
        assert!(card.0 < 52 && !used[card.0 as usize], "fixture cards must be valid and unique");
        used[card.0 as usize] = true;
    }
    let mut stock_full: Vec<Card> = stock.to_vec();
    for i in 0..52 {
        if !used[i] {
            stock_full.push(Card(i as u8));
        }
    }
    let mut s = format!("{} 0 {} {}", SAVE_VERSION, stock_full.len(), waste.len());
    for p in tab {
        s.push_str(&format!(" {}", p.len()));
    }
    for p in found {
        s.push_str(&format!(" {}", p.len()));
    }
    for card in stock_full.iter().chain(waste).chain(tab.iter().flat_map(|p| p.iter())).chain(found.iter().flat_map(|p| p.iter())) {
        s.push_str(&format!(" {}", card.0));
    }
    Game::decode(&s).expect("crafted state must decode")
}

fn empty_table() -> [&'static [Card]; 7] {
    Default::default()
}

fn all_cards(g: &Game) -> Vec<Card> {
    let mut v: Vec<Card> = g.stock.iter().chain(g.waste.iter()).chain(g.tableau.iter().flatten()).chain(g.foundations.iter().flatten()).copied().collect();
    v.sort();
    v
}

// --- deal invariants ---------------------------------------------------------

#[test]
fn deal_invariants() {
    let g = Game::new(42);
    assert_eq!(g.seed(), 42);
    assert_eq!(g.moves, 0);
    assert!(g.waste.is_empty());
    assert!(g.foundations.iter().all(Vec::is_empty));
    assert_eq!(g.stock.len(), 52 - (1 + 2 + 3 + 4 + 5 + 6 + 7));
    for (i, p) in g.tableau.iter().enumerate() {
        assert_eq!(p.len(), i + 1, "pile {} must hold i+1 cards", i);
    }
    let cards = all_cards(&g);
    assert_eq!(cards.len(), 52);
    assert_eq!(cards, (0..52).map(Card).collect::<Vec<_>>(), "deal must use every card exactly once");
}

#[test]
fn seeded_deal_is_reproducible() {
    let a = Game::new(7);
    let b = Game::new(7);
    assert_eq!(a.encode(), b.encode(), "same seed must deal the same game");
    let d = Game::new(8);
    assert_ne!(a.encode(), d.encode(), "different seeds should deal differently");
}

// --- draw 1, waste recycling --------------------------------------------------

#[test]
fn draw_1_with_unlimited_recycling() {
    let mut g = Game::new(1);
    assert_eq!(g.stock.len(), 24);

    // Draw the whole stock; record the order.
    let mut first_pass = Vec::new();
    for _ in 0..24 {
        assert!(g.draw());
        first_pass.push(*g.waste.last().unwrap());
    }
    assert!(g.stock.is_empty());
    assert_eq!(g.waste.len(), 24);
    assert_eq!(g.moves, 24, "one move per stock→waste draw");

    // Recycling: the next draw flips the waste back into the stock without counting a move.
    assert!(g.draw());
    assert_eq!(g.stock.len(), 24);
    assert!(g.waste.is_empty());
    assert_eq!(g.moves, 24, "the recycle itself is not a move");

    // Second pass through the stock must replay the exact same order.
    let mut second_pass = Vec::new();
    for _ in 0..24 {
        assert!(g.draw());
        second_pass.push(*g.waste.last().unwrap());
    }
    assert_eq!(first_pass, second_pass, "recycling must preserve the draw order");
    assert_eq!(g.moves, 48);

    // Empty-empty: nothing left to draw, ever.
    // (Stock is full again here; drain it, recycle once more, then confirm the cycle repeats.)
    for _ in 0..24 {
        g.draw();
    }
    assert!(g.draw(), "recycle works again — unlimited redeals");
}

// --- session undo (M4, PLAN.md §5) ---------------------------------------------------------

/// Count how many `undo()` calls succeed before the stack runs dry (the stack depth).
fn undo_depth(g: &mut Game) -> usize {
    let mut n = 0;
    while g.undo() {
        n += 1;
    }
    n
}

#[test]
fn undo_restores_a_stock_draw_exactly() {
    let mut g = Game::new(1); // 24-card stock
    let initial = g.encode();
    assert_eq!(undo_depth(&mut g), 0, "a fresh deal has an empty undo stack");

    assert!(g.draw());
    assert_eq!(g.moves, 1);
    assert!(g.undo(), "the draw is undoable");
    assert_eq!(g.encode(), initial, "undo restores every pile and the moves counter");
    assert_eq!(undo_depth(&mut g), 0, "undo consumed the snapshot");
    assert!(!g.undo(), "an empty stack is a no-op, not a panic");
}

#[test]
fn undo_restores_waste_recycling_exactly() {
    let mut g = Game::new(1);
    for _ in 0..24 {
        assert!(g.draw());
    }
    let after_pass = g.encode();
    assert!(g.draw(), "the 25th draw recycles the waste"); // recycle: no move counted
    assert_eq!(g.moves, 24);

    assert!(g.undo(), "the recycle itself is undoable");
    assert_eq!(g.encode(), after_pass, "undo restores the pre-recycle piles exactly");
    // And the restored state still behaves: the stock is empty again, so the next draw
    // recycles once more (and again does not count a move).
    assert!(g.draw());
    assert_eq!(g.stock.len(), 24);
    assert!(g.waste.is_empty());
    assert_eq!(g.moves, 24, "the recycle still does not count a move");
}

#[test]
fn undo_of_a_tableau_move_un_counts_it() {
    // T0: 7♠ 6♥ 5♠ (liftable run). T1: 8♦ accepts the black 7.
    let tab: [&[Card]; 7] = [
        &[c(0, 6), c(1, 5), c(0, 4)],
        &[c(2, 7)],
        Default::default(),
        Default::default(),
        Default::default(),
        Default::default(),
        Default::default(),
    ];
    let mut g = crafted(&[], &[], tab, Default::default());
    let initial = g.encode();

    assert!(g.move_run(Pile::Tableau(0), 0, Pile::Tableau(1)));
    assert_eq!(g.moves, 1);
    assert!(g.undo());
    assert_eq!(g.encode(), initial, "undo restores both piles and un-counts the move");
    assert_eq!(g.moves, 0);
}

#[test]
fn undo_of_a_foundation_move_restores_both_piles() {
    // Foundation 0: A♠..3♠; tableau 0 top: 4♠ extends it.
    let spades: Vec<Card> = (0..=2).map(|r| c(0, r)).collect();
    let found: [&[Card]; 4] = [&spades, Default::default(), Default::default(), Default::default()];
    let tab: [&[Card]; 7] = [
        &[c(0, 3)],
        Default::default(),
        Default::default(),
        Default::default(),
        Default::default(),
        Default::default(),
        Default::default(),
    ];
    let mut g = crafted(&[], &[], tab, found);
    let initial = g.encode();

    assert!(g.move_run(Pile::Tableau(0), 0, Pile::Foundation(0)));
    assert_eq!(g.foundations[0].len(), 4);
    assert_eq!(g.moves, 1);
    assert!(g.undo());
    assert_eq!(g.encode(), initial);
}

#[test]
fn undo_unwinds_a_sequence_back_to_the_fresh_deal() {
    let mut g = Game::new(77);
    let initial = g.encode();
    // A mixed session: draws past the stock's end (so a recycle happens), then waste →
    // tableau/foundation moves — whatever is legal.
    for _ in 0..30 {
        g.draw();
    }
    for _ in 0..7 {
        if g.waste.last().is_some() {
            for p in 0..7 {
                if g.move_run(Pile::Waste, 0, Pile::Tableau(p)) {
                    break;
                }
            }
            for f in 0..4 {
                if g.move_run(Pile::Waste, 0, Pile::Foundation(f)) {
                    break;
                }
            }
        }
    }
    let depth = undo_depth(&mut g);
    assert!(depth > 0, "the session made moves, so the stack is not empty");
    assert_eq!(g.encode(), initial, "undoing the whole session restores the fresh deal");
    assert_eq!(g.moves, 0);
}

#[test]
fn rejected_moves_never_land_on_the_undo_stack() {
    let tab: [&[Card]; 7] = [
        &[c(0, 6), c(1, 5), c(0, 4)],
        &[c(1, 6)], // red 7 top: rejects the black 7 run head (same colour)
        Default::default(),
        Default::default(),
        Default::default(),
        Default::default(),
        Default::default(),
    ];
    let mut g = crafted(&[], &[], tab, Default::default());
    assert_eq!(undo_depth(&mut g), 0);

    assert!(!g.move_run(Pile::Tableau(0), 0, Pile::Tableau(1)), "illegal placement");
    assert!(!g.move_run(Pile::Tableau(0), 0, Pile::Stock), "stock is never a destination");
    assert!(!g.move_run(Pile::Waste, 0, Pile::Tableau(0)), "empty waste source");
    assert_eq!(undo_depth(&mut g), 0, "every rejected move left the stack empty");
}

#[test]
fn undo_stack_is_empty_after_decode() {
    // Undo is session-only (PLAN.md M4): a resumed game starts with an empty stack, so
    // FIRST after a RESUME is a no-op until the player makes new moves.
    let mut g = Game::new(5);
    assert!(g.draw());
    assert!(g.draw());
    let mut decoded = Game::decode(&g.encode()).expect("round-trip");
    assert!(!decoded.undo(), "a decoded game has no undo history");
    assert!(decoded.draw()); // fresh moves are undoable again
    assert!(decoded.undo());
}

// --- run validation (can_lift) -------------------------------------------------

#[test]
fn can_lift_validates_runs() {
    // Pile 0: 7♠ (black), 6♥ (red), 5♠ (black) — a legal alternating descending run.
    // Pile 1: 7♥, 6♦ — same color, illegal.
    // Pile 2: 7♣, 5♣ — rank gap, illegal.
    // Pile 3: lone top card — always liftable.
    let tab: [&[Card]; 7] = [
        &[c(0, 6), c(1, 5), c(0, 4)],
        &[c(1, 6), c(2, 5)],
        &[c(3, 6), c(3, 4)],
        &[c(0, 0)],
        Default::default(),
        Default::default(),
        Default::default(),
    ];
    let g = crafted(&[], &[], tab, Default::default());

    assert!(g.can_lift(0, 0), "full alternating run lifts");
    assert!(g.can_lift(0, 1), "sub-run of a run lifts");
    assert!(g.can_lift(0, 2), "lone top card lifts");
    assert!(!g.can_lift(1, 0), "same-color run does not lift");
    assert!(!g.can_lift(2, 0), "rank gap does not lift");
    assert!(!g.can_lift(0, 3), "index past the pile does not lift");
    assert!(!g.can_lift(7, 0), "pile index out of range does not lift");
    assert!(!g.can_lift(4, 0), "empty pile has nothing to lift");
}

// --- placement rules (can_place) ---------------------------------------------------

#[test]
fn tableau_placement_rules() {
    // Pile 0 top: 7 of spades (black). Pile 1: empty.
    let tab: [&[Card]; 7] = [
        &[c(0, 6)],
        Default::default(),
        Default::default(),
        Default::default(),
        Default::default(),
        Default::default(),
        Default::default(),
    ];
    let g = crafted(&[], &[], tab, Default::default());

    // Descending, opposite color: OK.
    assert!(g.can_place(c(1, 5), Pile::Tableau(0)), "red 6 on black 7");
    assert!(g.can_place(c(2, 5), Pile::Tableau(0)), "red diamond 6 on black 7");
    // Same color: rejected.
    assert!(!g.can_place(c(3, 5), Pile::Tableau(0)), "black 6 on black 7");
    // Wrong rank: rejected.
    assert!(!g.can_place(c(1, 6), Pile::Tableau(0)), "same rank as top");
    assert!(!g.can_place(c(1, 7), Pile::Tableau(0)), "higher than top");
    // Empty tableau: King only.
    assert!(g.can_place(c(0, 12), Pile::Tableau(1)), "king fills an empty pile");
    assert!(!g.can_place(c(1, 11), Pile::Tableau(1)), "queen does not fill an empty pile");
    // Out-of-range pile index: rejected, not a panic.
    assert!(!g.can_place(c(0, 12), Pile::Tableau(7)));
    assert!(!g.can_place(c(0, 0), Pile::Stock));
    assert!(!g.can_place(c(0, 0), Pile::Waste));
}

#[test]
fn foundation_placement_rules() {
    // Foundation 0: A♠..7♠ built (spades, ranks 0..6). Foundation 1: empty.
    let spades: Vec<Card> = (0..=6).map(|r| c(0, r)).collect();
    let found: [&[Card]; 4] = [&spades, Default::default(), Default::default(), Default::default()];
    let g = crafted(&[], &[], empty_table(), found);

    assert!(g.can_place(c(0, 7), Pile::Foundation(0)), "8 of spades extends the suit");
    assert!(!g.can_place(c(1, 7), Pile::Foundation(0)), "wrong suit");
    assert!(!g.can_place(c(0, 5), Pile::Foundation(0)), "duplicate rank");
    assert!(g.can_place(c(0, 0), Pile::Foundation(1)), "ace starts an empty foundation");
    assert!(!g.can_place(c(0, 1), Pile::Foundation(1)), "2 cannot start a foundation");
    assert!(!g.can_place(c(0, 0), Pile::Foundation(4)), "foundation index out of range");
}

#[test]
fn move_run_tableau_to_tableau_moves_the_whole_run() {
    // Pile 0: 7♠ 6♥ 5♠ (liftable run). Pile 1: 8♦ (red 8 — accepts a black 7).
    let tab: [&[Card]; 7] = [
        &[c(0, 6), c(1, 5), c(0, 4)],
        &[c(2, 7)],
        Default::default(),
        Default::default(),
        Default::default(),
        Default::default(),
        Default::default(),
    ];
    let mut g = crafted(&[], &[], tab, Default::default());

    assert!(g.move_run(Pile::Tableau(0), 0, Pile::Tableau(1)));
    assert_eq!(g.tableau[0], vec![]);
    assert_eq!(g.tableau[1], vec![c(2, 7), c(0, 6), c(1, 5), c(0, 4)]);
    assert_eq!(g.moves, 1);
}

#[test]
fn move_run_rejects_illegal_moves_without_touching_state() {
    // Pile 0: 7♠ 6♥ 5♠. Pile 1: 7♥ (red 7 — wants a black 6, not our run head 7♠).
    // Pile 2: 8♣ 8♦? no — keep it simple: same-color top rejects the run head.
    let tab: [&[Card]; 7] = [
        &[c(0, 6), c(1, 5), c(0, 4)],
        &[c(1, 6)],
        Default::default(),
        Default::default(),
        Default::default(),
        Default::default(),
        Default::default(),
    ];
    let mut g = crafted(&[], &[], tab, Default::default());
    let before = g.encode();

    // Same color as destination top (black 7 onto red 7? rank equal → reject).
    assert!(!g.move_run(Pile::Tableau(0), 0, Pile::Tableau(1)));
    // Destination stock/waste is never legal.
    assert!(!g.move_run(Pile::Tableau(0), 0, Pile::Stock));
    assert!(!g.move_run(Pile::Tableau(0), 0, Pile::Waste));
    // Source stock is never a source; out-of-range indices rejected.
    assert!(!g.move_run(Pile::Stock, 0, Pile::Tableau(0)));
    assert!(!g.move_run(Pile::Tableau(0), 99, Pile::Tableau(1)));
    assert!(!g.move_run(Pile::Tableau(7), 0, Pile::Tableau(1)));
    // Empty waste/foundation sources.
    assert!(!g.move_run(Pile::Waste, 0, Pile::Tableau(0)));
    assert!(!g.move_run(Pile::Foundation(0), 0, Pile::Tableau(0)));

    assert_eq!(g.encode(), before, "rejected moves must not change the board");
    assert_eq!(g.moves, 0);
}

#[test]
fn move_run_from_waste_and_foundations() {
    // Waste top: 6♥ (red). Foundation 0: A♠..3♠. Tableau 0: 7♠ (black 7).
    let spades: Vec<Card> = (0..=2).map(|r| c(0, r)).collect();
    let found: [&[Card]; 4] = [&spades, Default::default(), Default::default(), Default::default()];
    let tab: [&[Card]; 7] = [
        &[c(0, 6)],
        Default::default(),
        Default::default(),
        Default::default(),
        Default::default(),
        Default::default(),
        Default::default(),
    ];
    let mut g = crafted(&[], &[c(1, 5)], tab, found);

    // Waste → tableau: red 6 onto black 7.
    assert!(g.move_run(Pile::Waste, 0, Pile::Tableau(0)));
    assert!(g.waste.is_empty());
    assert_eq!(g.tableau[0], vec![c(0, 6), c(1, 5)]);

    // Waste is empty now; the move must fail, state unchanged.
    let before = g.encode();
    assert!(!g.move_run(Pile::Waste, 0, Pile::Tableau(0)));
    assert_eq!(g.encode(), before);
}

#[test]
fn foundation_top_can_be_taken_back_to_the_tableau() {
    // Foundation 0: A♠ 2♠ 3♠ (top = black 3). Tableau 0: 4♥ (red 4) — accepts a black 3.
    let spades: Vec<Card> = (0..=2).map(|r| c(0, r)).collect();
    let found: [&[Card]; 4] = [&spades, Default::default(), Default::default(), Default::default()];
    let tab: [&[Card]; 7] = [
        &[c(1, 3)],
        Default::default(),
        Default::default(),
        Default::default(),
        Default::default(),
        Default::default(),
        Default::default(),
    ];
    let mut g = crafted(&[], &[], tab, found);

    assert!(g.move_run(Pile::Foundation(0), 0, Pile::Tableau(0)));
    assert_eq!(g.foundations[0], vec![c(0, 0), c(0, 1)]);
    assert_eq!(g.tableau[0], vec![c(1, 3), c(0, 2)]);
    assert_eq!(g.moves, 1);
}

#[test]
fn foundation_destination_takes_only_the_top_card() {
    // Foundation 0: A♠..Q♠ (top = Q♠). Tableau 0: Q♥ K♠ — the pile top (K♠) extends
    // the spade foundation. A foundation destination takes exactly one card: the top of
    // the source. The Q♥ under it must stay behind.
    let spades: Vec<Card> = (0..=11).map(|r| c(0, r)).collect();
    let found: [&[Card]; 4] = [&spades, Default::default(), Default::default(), Default::default()];
    let tab: [&[Card]; 7] = [
        &[c(1, 11), c(0, 12)],
        Default::default(),
        Default::default(),
        Default::default(),
        Default::default(),
        Default::default(),
        Default::default(),
    ];
    let mut g = crafted(&[], &[], tab, found);

    assert!(g.move_run(Pile::Tableau(0), 0, Pile::Foundation(0)));
    assert_eq!(g.foundations[0].len(), 13, "king completes the spade foundation");
    assert_eq!(g.tableau[0], vec![c(1, 11)], "the card under the top stays behind");
}

#[test]
fn forced_win_sequence_reaches_is_won() {
    // Crafted near-win: every foundation holds A..Q of its suit (48 cards), the four
    // kings are the stock, tableau and waste empty. Drawing the kings and placing them
    // must win the game.
    let found_vecs: Vec<Vec<Card>> = (0..4u8).map(|s| (0..=11).map(|r| c(s, r)).collect()).collect();
    let found: [&[Card]; 4] = found_vecs.iter().map(Vec::as_slice).collect::<Vec<_>>().try_into().unwrap();
    let stock = vec![c(0, 12), c(1, 12), c(2, 12), c(3, 12)]; // K♠ K♥ K♦ K♣
    let mut g = crafted(&stock, &[], empty_table(), found);
    assert!(!g.is_won());

    for _ in 0..4 {
        assert!(g.draw());
    }
    assert_eq!(g.waste.len(), 4);
    // Place each king: waste top is the only legal source; foundations accept in suit order.
    // Waste order after 4 draws (stock pops from the back): K♣ K♦ K♥ K♠, top = K♠.
    for _ in 0..4 {
        let top = *g.waste.last().unwrap();
        let target = Pile::Foundation(top.suit() as usize);
        assert!(g.move_run(Pile::Waste, 0, target), "king {} to its foundation", top.0);
    }
    assert!(g.is_won());
    assert!(g.stock.is_empty() && g.waste.is_empty());
    assert!(g.tableau.iter().all(Vec::is_empty));
    assert_eq!(g.moves, 8, "4 draws + 4 placements");
}

// --- save format ------------------------------------------------------------------

#[test]
fn encode_decode_round_trips_a_mid_game_state() {
    let mut g = Game::new(1234);
    // Play a few real moves so the state is genuinely mid-game.
    for _ in 0..5 {
        g.draw();
    }
    // Move whatever is legally movable from the waste to the tableau.
    for _ in 0..7 {
        if let Some(&top) = g.waste.last() {
            for p in 0..7 {
                if g.can_place(top, Pile::Tableau(p)) && g.move_run(Pile::Waste, 0, Pile::Tableau(p)) {
                    break;
                }
            }
        }
    }
    let encoded = g.encode();
    let decoded = Game::decode(&encoded).expect("round-trip must decode");
    assert_eq!(decoded.encode(), encoded);
    assert_eq!(decoded.stock, g.stock);
    assert_eq!(decoded.waste, g.waste);
    assert_eq!(decoded.tableau, g.tableau);
    assert_eq!(decoded.foundations, g.foundations);
    assert_eq!(decoded.moves, g.moves, "the move counter survives the round-trip (M3 resume)");
    assert_eq!(decoded.seed(), 0, "the seed is not part of the save format");
}

#[test]
fn decode_rejects_malformed_saves() {
    let g = Game::new(9);
    let good = g.encode();
    let tokens: Vec<&str> = good.split_whitespace().collect();
    // Format v1: version digit, move counter, 13 pile lengths, 52 cards.
    assert_eq!(tokens.len(), 67);
    assert_eq!(tokens[0], "1", "the leading token is the version digit");

    // Whitespace style is irrelevant.
    assert!(Game::decode(&good.replace(' ', "  \t ")).is_some(), "whitespace is fine");
    assert!(Game::decode(&tokens[..66].join(" ")).is_none(), "66 tokens (one card short)");
    assert!(Game::decode(&tokens[..].join(" ")).is_some(), "67 tokens");
    // Unknown version: a future format must not decode as v1 (PLAN.md §6 risk 5).
    let mut bad = tokens.clone();
    bad[0] = "2";
    assert!(Game::decode(&bad.join(" ")).is_none(), "version 2 is not this format");
    let mut bad = tokens.clone();
    bad[0] = "0";
    assert!(Game::decode(&bad.join(" ")).is_none(), "version 0 is not this format");
    // Lengths that do not sum to 52.
    let mut bad = tokens.clone();
    bad[2] = "25";
    assert!(Game::decode(&bad.join(" ")).is_none(), "lengths sum to 53");
    // Duplicate card.
    let mut bad = tokens.clone();
    bad[15] = bad[16];
    assert!(Game::decode(&bad.join(" ")).is_none(), "duplicate card");
    // Out-of-range card.
    let mut bad = tokens.clone();
    bad[15] = "52";
    assert!(Game::decode(&bad.join(" ")).is_none(), "card 52");
    // Garbage.
    assert!(Game::decode("not a save").is_none());
    assert!(Game::decode("").is_none());
}

#[test]
fn game_rs_has_zero_pengvin_imports() {
    // PLAN.md §5: `game.rs` is pure — the engine must compile standalone, with no path
    // to the phone API. Enforced here so a stray `use pengvin_mod` cannot slip in.
    let src = include_str!("../src/game.rs");
    assert!(!src.contains("pengvin_mod"), "game.rs must not reference the mod crate");
    assert!(!src.contains("extern crate"), "game.rs must stay dependency-free");
}

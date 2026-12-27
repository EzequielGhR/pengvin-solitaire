//! M7 acceptance tests for the tile icon (PLAN.md §5/§7): size, the round-tile alpha mask,
//! the ace-of-spades motif pixels, mirror symmetry — all headless, plain byte vectors, no
//! PengVIn, no game process (AGENTS.md §5).
//!
//! The icon itself lives in `src/icon.rs` (procedural SDF, Game-DeVIce's round-tile
//! pattern); these tests pin its contract so a stray edit shows up.

use pengvin_mod::phone::ICON_MOST;
use pengvin_solitaire::icon::{draw, SIDE};

/// SIDE is the pinned 128 px the phone allows up to `ICON_MOST`, and the buffer is exactly
/// SIDE² RGBA pixels — the shape `Phone::add` validates before it accepts a listing.
#[test]
fn icon_is_side_square_rgba() {
    assert_eq!(SIDE, 128);
    assert!(SIDE <= ICON_MOST, "SIDE must fit the phone's icon budget");
    assert_eq!(draw().len(), (SIDE * SIDE * 4) as usize);
}

/// The alpha channel is the round-tile mask: transparent corners, an opaque centre, and an
/// antialiased band at the tile's edge.
#[test]
fn alpha_mask_is_a_round_tile() {
    let icon = draw();
    let px = |x: u32, y: u32| icon[((y * SIDE + x) * 4) as usize + 3];
    // Corners of the square are outside the round tile.
    for (x, y) in [(0, 0), (SIDE - 1, 0), (0, SIDE - 1), (SIDE - 1, SIDE - 1)] {
        assert_eq!(px(x, y), 0, "corner ({x}, {y}) must be transparent");
    }
    // The centre is fully opaque.
    assert_eq!(px(SIDE / 2, SIDE / 2), 255);
    // The edge band antialiases: down the leftmost column the alpha ramps 0 → partial → 255
    // (the round tile touches the column's middle, so the partial band sits around it).
    let band: Vec<u8> = (0..SIDE).map(|y| px(0, y)).collect();
    assert!(band.iter().any(|&a| a > 0 && a < 255), "the mask edge must be antialiased");
}

/// The motif reads as an ace of spades: an off-white spade (point, lobes, stem) on the
/// dark-green felt.
#[test]
fn spade_motif_is_white_on_felt() {
    let icon = draw();
    let px = |x: u32, y: u32| {
        let i = ((y * SIDE + x) * 4) as usize;
        [icon[i], icon[i + 1], icon[i + 2], icon[i + 3]]
    };
    let white = |x: u32, y: u32| px(x, y).iter().take(3).all(|&c| c > 200);
    // The spade: the point's apex, both lobe centres, and the stem.
    for (x, y) in [(64, 30), (46, 78), (82, 78), (64, 90)] {
        assert!(white(x, y), "({x}, {y}) must be spade-white");
    }
    // The felt: green-dominant, nowhere near white.
    let felt = px(8, 64);
    assert!(felt[1] > felt[0] && felt[1] > felt[2], "the felt must be green-dominant");
    assert!(felt[0] < 100, "the felt must stay dark");
}

/// The spade and the tile are mirror-symmetric about the vertical centre line, to within 1
/// per channel: the SDF rasterizes in f32, and a mirror pair straddling a clamp/truncation
/// boundary (coverage exactly at a clamp edge, or a blend landing on 245.99999 vs 246.0)
/// can differ by 1 in the byte cast. Anything larger is a real asymmetry.
#[test]
fn icon_is_mirror_symmetric() {
    let icon = draw();
    for y in 0..SIDE {
        for x in 0..SIDE / 2 {
            let (a, b) = (((y * SIDE + x) * 4) as usize, ((y * SIDE + (SIDE - 1 - x)) * 4) as usize);
            for j in 0..4 {
                let d = icon[a + j] as i32 - icon[b + j] as i32;
                assert!(d.abs() <= 1, "row {y}, column {x}/{}: channel {j} differs by {d}", SIDE - 1 - x);
            }
        }
    }
}

/// The spade sits well inside the tile with a margin on every side, and is centred
/// horizontally — a missing or inverted mask would fill the whole square and fail this.
#[test]
fn spade_sits_centred_with_a_margin() {
    let icon = draw();
    let white = |x: u32, y: u32| {
        let i = ((y * SIDE + x) * 4) as usize;
        icon[i] > 200 && icon[i + 1] > 200 && icon[i + 2] > 200
    };
    let mut bbox = [u32::MAX, u32::MAX, 0, 0]; // x0, y0, x1, y1
    for y in 0..SIDE {
        for x in 0..SIDE {
            if white(x, y) {
                bbox[0] = bbox[0].min(x);
                bbox[1] = bbox[1].min(y);
                bbox[2] = bbox[2].max(x);
                bbox[3] = bbox[3].max(y);
            }
        }
    }
    assert!(bbox[0] >= 12 && bbox[1] >= 12, "the spade needs a margin: bbox {bbox:?}");
    assert!(bbox[2] <= SIDE - 13 && bbox[3] <= SIDE - 13, "the spade needs a margin: bbox {bbox:?}");
    let cx = (bbox[0] + bbox[2]) as f32 / 2.0;
    let cy = (bbox[1] + bbox[3]) as f32 / 2.0;
    assert!((cx - 63.5).abs() <= 2.0, "the spade must be horizontally centred: cx = {cx}");
    assert!((cy - 63.5).abs() <= 6.0, "the spade must sit near the middle: cy = {cy}");
}

/// `draw` is pure: the same icon every time (what init ships is what the tests pin).
#[test]
fn draw_is_deterministic() {
    assert_eq!(draw(), draw());
}

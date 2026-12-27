//! The phone tile's icon: an ace of spades on a round felt tile (M7). Same procedural SDF
//! pattern as Game-DeVIce's `src/icon.rs` (their round-tile `inside()` helper draws the Game
//! Boy and Bill's PC the same way); no image files ship with the mod.

/// Icon side in pixels; the phone allows up to `ICON_MOST` (512) per side.
pub const SIDE: u32 = 128;

/// How far inside a rounded rectangle (centre, half size, corner radius) a point is, 0 to 1
/// at its edge — Game-DeVIce's `inside()`. With half == [r; 2] it is a disc coverage.
fn inside(p: [f32; 2], c: [f32; 2], half: [f32; 2], r: f32) -> f32 {
    let d: [f32; 2] = std::array::from_fn(|k| ((p[k] - c[k]).abs() - (half[k] - r)).max(0.0));
    (r - d[0].hypot(d[1]) + 0.5).clamp(0.0, 1.0)
}

/// Coverage of the spade's point: the triangle from the apex down to the lobes, as the
/// product of its three edge half-plane coverages (1 inside, 0 outside, ~1 px of AA).
fn point_cov(p: [f32; 2]) -> f32 {
    let tri = [[64.0, 16.0], [31.0, 72.0], [97.0, 72.0]];
    let centroid = [64.0, 160.0 / 3.0];
    tri.iter()
        .enumerate()
        .map(|(i, &[qx, qy])| {
            // The edge (qx, qy) → next vertex, quarter-turned, then oriented away from the
            // triangle's centre so it is the outward normal.
            let [nx, ny] = tri[(i + 1) % 3];
            let mut n: [f32; 2] = [ny - qy, qx - nx];
            let len: f32 = (n[0] * n[0] + n[1] * n[1]).sqrt();
            n[0] /= len;
            n[1] /= len;
            if (qx - centroid[0]) * n[0] + (qy - centroid[1]) * n[1] < 0.0 {
                n = [-n[0], -n[1]];
            }
            (0.5 - ((p[0] - qx) * n[0] + (p[1] - qy) * n[1])).clamp(0.0, 1.0)
        })
        .product::<f32>()
}

/// The tile: a round felt-green field with an off-white ace of spades, RGBA, `SIDE`² pixels.
pub fn draw() -> Vec<u8> {
    let s = SIDE as f32;
    let mut out = Vec::with_capacity((SIDE * SIDE * 4) as usize);
    for i in 0..SIDE * SIDE {
        let p = [(i % SIDE) as f32 + 0.5, (i / SIDE) as f32 + 0.5];
        // The felt: dark green, darker towards the bottom of the tile.
        let mut c = [38.0 - p[1] * 0.15, 104.0 - p[1] * 0.3, 66.0 - p[1] * 0.22];
        // The spade: the point triangle, two lobe discs low on the tile (their equator is
        // the spade's widest point), and the stem bridging the crotch — a hard union, like
        // a printed pip.
        let spade = point_cov(p)
            .max(inside(p, [46.0, 78.0], [15.0; 2], 15.0))
            .max(inside(p, [82.0, 78.0], [15.0; 2], 15.0))
            .max(inside(p, [64.0, 90.0], [4.5, 18.0], 2.5));
        for j in 0..3 {
            c[j] += ([246.0, 244.0, 234.0][j] - c[j]) * spade;
        }
        // The round tile mask (Game-DeVIce's discs again).
        let a = inside(p, [s / 2.0; 2], [s / 2.0; 2], s / 2.0);
        out.extend([c[0] as u8, c[1] as u8, c[2] as u8, (a * 255.0) as u8]);
    }
    out
}

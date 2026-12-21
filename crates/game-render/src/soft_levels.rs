//! The software renderer's smaller levels of a cut-out that keeps its coverage (B157): the plants
//! under the Crisp foliage ([`crate::eco::cut_out`], `Surface::keep_coverage`), read by the nearest
//! texel of the level a triangle's size on screen asks for.
//!
//! Until B157 the software renderer read every texture at its full size alone. A bush a hundred
//! feet off squeezes several of its texels into each pixel, and the one texel a pixel's centre
//! lands on is a leaf or a hole by chance: MX vs. ATV's bushes on Glamis (nat03), whose leaves are
//! sparse, broke into single dots, where the GPU, reading its coverage-kept levels
//! (`gpu::mips::mips_keeping`, V58), drew them solid. These levels keep the same thing in the
//! nearest texel's terms: each 4x4 tile of a level passes as many of its texels as the full size
//! passes of the part it covers, the texels of most leaf first.

use crate::pst::Texture;

/// The side, in texels of its own level, of the tiles whose coverage is kept: the GPU's
/// `KEEP_TILE`.
const TILE: usize = 4;

/// `t`'s levels for a cut-out tested at `cutoff`, the full size first and each after it half the
/// one before, down to one texel. Every texel is all or nothing: alpha 255 where it is drawn, 0
/// where it is not, so any test up to 255 reads them alike. A drawn texel's colour is the average
/// of the drawn full-size texels it covers, so a far bush is not darkened by its holes' colour.
pub fn coverage_levels(t: &Texture, cutoff: u8) -> Vec<Texture> {
    let (bw, bh) = (t.width, t.height);
    if bw == 0 || bh == 0 || t.rgba.len() < bw * bh * 4 {
        return vec![t.clone()];
    }
    let pass = |x: usize, y: usize| t.rgba[4 * (y * bw + x) + 3] >= cutoff;
    let mut whole = t.clone();
    for (i, px) in whole.rgba.chunks_exact_mut(4).enumerate() {
        px[3] = if pass(i % bw, i / bw) { 255 } else { 0 };
    }
    let mut levels = vec![whole];
    let (mut w, mut h) = (bw, bh);
    while w > 1 || h > 1 {
        (w, h) = ((w / 2).max(1), (h / 2).max(1));
        // Each level texel's share of drawn full-size texels, and their average colour.
        let span = |i: usize, n: usize, of: usize| (i * of / n, ((i + 1) * of / n).max(i * of / n + 1));
        let mut share = vec![0f32; w * h];
        let mut rgba = vec![0u8; w * h * 4];
        for y in 0..h {
            let (y0, y1) = span(y, h, bh);
            for x in 0..w {
                let (x0, x1) = span(x, w, bw);
                let (mut hit, mut all, mut sum_hit, mut sum_all) = (0usize, 0usize, [0u64; 3], [0u64; 3]);
                for fy in y0..y1 {
                    for fx in x0..x1 {
                        let at = 4 * (fy * bw + fx);
                        for k in 0..3 {
                            sum_all[k] += t.rgba[at + k] as u64;
                        }
                        all += 1;
                        if pass(fx, fy) {
                            for k in 0..3 {
                                sum_hit[k] += t.rgba[at + k] as u64;
                            }
                            hit += 1;
                        }
                    }
                }
                let (sum, n) = if hit > 0 { (sum_hit, hit) } else { (sum_all, all.max(1)) };
                let at = 4 * (y * w + x);
                for k in 0..3 {
                    rgba[at + k] = ((sum[k] + n as u64 / 2) / n as u64) as u8;
                }
                share[y * w + x] = hit as f32 / all.max(1) as f32;
            }
        }
        // Each tile passes as many texels as its full-size part has drawn, those of most share first.
        for ty in (0..h).step_by(TILE) {
            for tx in (0..w).step_by(TILE) {
                let mut tile: Vec<usize> =
                    (ty..(ty + TILE).min(h)).flat_map(|y| (tx..(tx + TILE).min(w)).map(move |x| y * w + x)).collect();
                let want: f32 = tile.iter().map(|&i| share[i]).sum();
                let keep = want.round() as usize;
                tile.sort_by(|&a, &b| share[b].total_cmp(&share[a]).then(a.cmp(&b)));
                for (rank, &i) in tile.iter().enumerate() {
                    rgba[4 * i + 3] = if rank < keep && share[i] > 0.0 { 255 } else { 0 };
                }
            }
        }
        levels.push(Texture { width: w, height: h, rgba });
    }
    levels
}

/// The level a triangle is read at, from its corners on screen `p` (pixels) and in its texture
/// `t` (texels): as a GPU picks it, by the screen direction along which the texels go by fastest,
/// rounded up as [`level_of`] does and never past `last`. A triangle seen edge-on reads the smaller
/// level its squeezed direction asks for, as the GPU's bush leaves do, not the average of the two.
/// One with no area on screen reads the full size.
pub fn level_of_corners(p: [[f32; 2]; 3], t: [[f32; 2]; 3], last: usize) -> usize {
    let (e1, e2) = ([p[1][0] - p[0][0], p[1][1] - p[0][1]], [p[2][0] - p[0][0], p[2][1] - p[0][1]]);
    let (f1, f2) = ([t[1][0] - t[0][0], t[1][1] - t[0][1]], [t[2][0] - t[0][0], t[2][1] - t[0][1]]);
    let det = e1[0] * e2[1] - e2[0] * e1[1];
    if det.abs() < 1e-6 {
        return 0;
    }
    // The texture's change per pixel across and down: the screen-to-texture map's two columns.
    let dx = [0, 1].map(|k| (f1[k] * e2[1] - f2[k] * e1[1]) / det);
    let dy = [0, 1].map(|k| (f2[k] * e1[0] - f1[k] * e2[0]) / det);
    let most = (dx[0] * dx[0] + dx[1] * dx[1]).max(dy[0] * dy[0] + dy[1] * dy[1]);
    level_of(most, 1.0, last)
}

/// How far past a whole level a triangle's own may be and still read it, against the arithmetic's
/// error: a texture squeezed exactly twice reads level 1, not 2.
const LEVEL_SLACK: f32 = 0.01;

/// The level a triangle is read at: how many halvings bring its texels on screen to about one a
/// pixel, from its area in texels (`texels`) and in pixels (`pixels`), never past `last`. Rounded
/// up, not to the nearest: the GPU's bilinear read spans about two texels of its level, so the
/// nearest texel's match is the level after (B157: rounded to the nearest, Glamis' far bushes
/// still showed holes the GPU's do not).
pub fn level_of(texels: f32, pixels: f32, last: usize) -> usize {
    if !(texels > 0.0 && pixels > 0.0) {
        return 0;
    }
    let level = 0.5 * (texels / pixels).log2();
    if level.is_nan() || level <= LEVEL_SLACK {
        return 0;
    }
    ((level - LEVEL_SLACK).ceil() as usize).min(last)
}

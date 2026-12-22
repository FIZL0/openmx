//! Textures' mip levels and their upload.

use super::*;

/// The biggest side, in texels, a model's texture is uploaded at from now on, 0 for no cap (P223,
/// opentennis's B538: 512 on a phone, whose memory a texture pack's 2048s fill). Set before the
/// textures load; the disc's own are at most this already. Models' alone ([`upload_model_mips`]):
/// a sprite's picture is read by its texels, and a font page halved showed other glyphs' pieces.
pub static TEXTURE_CAP: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// How many texture levels finer than the original's a picture `lines` rendered pixels tall needs
/// (B137): the GS picks a model's level by depth (B101a, [`crate::scene::TextureLod::level`]) for
/// its 448 lines, so a taller render reads `log2(lines / 448)` levels sharper; at 448 lines and
/// under, none, and the original's level stands, as captures read it.
pub(super) fn levels_over_original(lines: f32) -> f32 {
    (lines / 448.0).log2().max(0.0)
}

/// `(w, h)` halved till neither side is over `cap` (0 for none), as a mip level of it is.
pub fn capped_size((w, h): (u32, u32), cap: u32) -> (u32, u32) {
    let (mut w, mut h) = (w.max(1), h.max(1));
    while cap > 0 && w.max(h) > cap {
        (w, h) = ((w / 2).max(1), (h / 2).max(1));
    }
    (w, h)
}

/// One page as a world's page array holds it (P283): resampled to the array's layer size where it
/// is not that size, as [`upload_array`] does, and its mip levels. For a stream's worker to make
/// off the frame, and [`Renderer::world_paint_write`] to write.
/// A page bigger than the layer by halves (a lean world's, P301a) is its own mip chain from the
/// level that size down, not resampled.
pub fn page_layer_mips(t: &Texture, (w, h): (u32, u32)) -> Vec<(u32, u32, Vec<u8>)> {
    let own = (t.width as u32, t.height as u32);
    if t.rgba.len() == (own.0 * own.1 * 4) as usize && own.0 >= w && own.1 >= h {
        let mut levels = mips(t);
        if let Some(k) = levels.iter().position(|l| (l.0, l.1) == (w, h)) {
            return levels.split_off(k);
        }
    }
    let t = Texture {
        width: w as usize,
        height: h as usize,
        rgba: (0..(w * h) as usize).flat_map(|i| t.sample_smooth(((i % w as usize) as f32 + 0.5) / w as f32, ((i / w as usize) as f32 + 0.5) / h as f32)).collect(),
    };
    mips(&t)
}

/// A paint layer ([`crate::splat::Splat::gs_layer`]: the picture and the disc's own smaller levels)
/// as a world's splat array holds it at layer size `(w, h)` (B116): the disc's levels, then plain
/// box halvings ([`solid_mips`]), the chain the CPU's paint reads ([`crate::splat::Mip`]). A layer
/// bigger than the array by halves starts at its level that size. One smaller is resampled up to it,
/// and from its own size down is its own chain again; one of neither shape is resampled, its levels
/// box halvings of that.
pub fn splat_layer_mips(t: &Texture, levels: &[Texture], (w, h): (u32, u32)) -> Vec<(u32, u32, Vec<u8>)> {
    let own = || Mips::of_levels(t, SOLID_MIPS, Some(levels)).0;
    if crate::replace::whole(t) && t.width as u32 >= w && t.height as u32 >= h {
        let mut chain = own();
        if let Some(k) = chain.iter().position(|l| (l.0, l.1) == (w, h)) {
            return chain.split_off(k);
        }
    }
    let up = Texture {
        width: w as usize,
        height: h as usize,
        rgba: (0..(w * h) as usize).flat_map(|i| t.sample_smooth(((i % w as usize) as f32 + 0.5) / w as f32, ((i / w as usize) as f32 + 0.5) / h as f32)).collect(),
    };
    let mut chain = solid_mips(&up);
    if crate::replace::whole(t)
        && let Some(k) = chain.iter().position(|l| (l.0 as usize, l.1 as usize) == (t.width, t.height))
    {
        chain.truncate(k);
        chain.extend(own());
    }
    chain
}

/// A texture's mip chain, each level half the last, by a box filter. The colour is averaged by
/// alpha, and every wholly clear texel of every level takes the colour of the level above it there
/// (V55): a cut-out's holes keep whatever colour the artist left in them (free06's bush atlas a
/// dark green), and the filtering mixed it into every edge, so a twiggy bush or a far billboard
/// came out the holes' colour rather than its own.
pub(super) fn mips(t: &Texture) -> Vec<(u32, u32, Vec<u8>)> {
    let mut out = vec![(t.width as u32, t.height as u32, t.rgba.clone())];
    while let Some((w, h, px)) = out.last()
        && (*w > 1 || *h > 1)
    {
        let (w, h) = (*w as usize, *h as usize);
        let (nw, nh) = ((w / 2).max(1), (h / 2).max(1));
        let mut next = vec![0u8; nw * nh * 4];
        for y in 0..nh {
            for x in 0..nw {
                let at = |xx: usize, yy: usize, k: usize| px[(yy.min(h - 1) * w + xx.min(w - 1)) * 4 + k] as u32;
                let four = [(2 * x, 2 * y), (2 * x + 1, 2 * y), (2 * x, 2 * y + 1), (2 * x + 1, 2 * y + 1)];
                let alpha: u32 = four.iter().map(|&(xx, yy)| at(xx, yy, 3)).sum();
                for k in 0..3 {
                    next[(y * nw + x) * 4 + k] = if alpha == 0 {
                        let s: u32 = four.iter().map(|&(xx, yy)| at(xx, yy, k)).sum();
                        ((s + 2) / 4) as u8
                    } else {
                        let s: u32 = four.iter().map(|&(xx, yy)| at(xx, yy, k) * at(xx, yy, 3)).sum();
                        ((s + alpha / 2) / alpha) as u8
                    };
                }
                next[(y * nw + x) * 4 + 3] = ((alpha + 2) / 4) as u8;
            }
        }
        out.push((nw as u32, nh as u32, next));
    }
    for level in (0..out.len().saturating_sub(1)).rev() {
        let (above, below) = out.split_at_mut(level + 1);
        let (w, _, px) = &mut above[level];
        let (cw, ch, coarse) = &below[0];
        let (w, cw, ch) = (*w as usize, *cw as usize, *ch as usize);
        for (i, texel) in px.chunks_exact_mut(4).enumerate() {
            if texel[3] == 0 {
                let (x, y) = ((i % w / 2).min(cw - 1), (i / w / 2).min(ch - 1));
                texel[..3].copy_from_slice(&coarse[(y * cw + x) * 4..(y * cw + x) * 4 + 3]);
            }
        }
    }
    out
}

/// A texture's mip chain for a material that never reads its alpha (V129): each level half the
/// last, all four channels box-filtered alike. [`mips`] weighs the colour by alpha and repaints
/// every clear texel with a coarser level's colour, which is right for a cut-out's holes but not
/// for an alpha that is a gloss mask: the cars' tire texture keeps its rubber at alpha 0, and its
/// sidewalls and treads came out in blocks of the coarse levels' white, grey and orange.
pub(super) fn solid_mips(t: &Texture) -> Vec<(u32, u32, Vec<u8>)> {
    let mut out = vec![(t.width as u32, t.height as u32, t.rgba.clone())];
    while let Some((w, h, px)) = out.last()
        && (*w > 1 || *h > 1)
    {
        let (w, h) = (*w as usize, *h as usize);
        let (nw, nh) = ((w / 2).max(1), (h / 2).max(1));
        let mut next = vec![0u8; nw * nh * 4];
        for y in 0..nh {
            for x in 0..nw {
                let at = |xx: usize, yy: usize, k: usize| px[(yy.min(h - 1) * w + xx.min(w - 1)) * 4 + k] as u32;
                for k in 0..4 {
                    let s = at(2 * x, 2 * y, k) + at(2 * x + 1, 2 * y, k) + at(2 * x, 2 * y + 1, k) + at(2 * x + 1, 2 * y + 1, k);
                    next[(y * nw + x) * 4 + k] = ((s + 2) / 4) as u8;
                }
            }
        }
        out.push((nw as u32, nh as u32, next));
    }
    out
}

/// The `keep` [`Mips::of`] takes for [`solid_mips`]: a material whose texture's alpha is never
/// drawn, or a blended cut-out, filtered as the GS filters it (B101).
pub const SOLID_MIPS: u8 = 1;

/// Which levels a material's texture is uploaded with, as [`Mips::of`] takes it: its cutoff for a
/// cut-out that keeps its coverage (never under 2, so it cannot be taken for [`SOLID_MIPS`]),
/// [`SOLID_MIPS`] for one that neither tests, blends nor adds by its alpha, and 0, [`mips`]'
/// plain levels, for the rest.
///
/// A blended cut-out (tested, and mixed by its alpha) takes [`SOLID_MIPS`] too (B101): the GS
/// filters a clear texel's own colour into its neighbours, and the original's art is made for it.
/// The supercross seats keep a dark grey under their clear texels and the stadium rails black under
/// their railing strip; repainted by [`mips`] their seats were a tenth too bright and the seat edge
/// under the upper crowd sharp and bright.
pub fn mip_keep(s: &Surface) -> u8 {
    if s.keep_coverage && s.cutoff > 0 {
        s.cutoff.max(2)
    } else if s.cutoff == 0 && s.depth_cutoff == 0 && !s.blend && !s.additive {
        SOLID_MIPS
    } else if s.blend && !s.additive && (s.cutoff > 0 || s.depth_cutoff > 0) {
        SOLID_MIPS
    } else {
        0
    }
}

/// B150: whether a material's texture is read at its full size alone, never a smaller level, as the
/// GS reads one whose `.psm` names no levels (no `MipMap_1`, [`crate::scene::TextureLod`]): a blended
/// cut-out (MX vs. ATV's `nat03eco.psm`, Glamis' bushes, under the original foliage). Its smaller
/// levels' alpha, averaged with the clear texels about each leaf, fell under the test, so a bush's
/// leaf edges broke up and a far bush drew nothing where the original's stay. Opaque and plain
/// cut-out materials still read their levels: their edges do not hang on averaged alpha. Nor does a
/// cut-out that keeps its coverage (our Crisp foliage, `eco::cut_out`): its levels are made to keep
/// it, and it reads two of them dithered so a nearing bush sharpens without a step (V58, V85).
/// The software renderer reads the same materials bilinearly at their full size, by this one rule
/// (`world::reads_smooth`, B160).
pub fn full_size_only(s: &Surface) -> bool {
    crate::world::reads_smooth(s)
}

/// [`super::MaterialUniform::lod`]'s bit for [`full_size_only`].
pub const FULL_SIZE: u32 = 1 << 10;

pub(super) fn upload_texture(device: &wgpu::Device, queue: &wgpu::Queue, t: &Texture) -> wgpu::TextureView {
    upload_texture_keeping(device, queue, t, 0)
}

/// [`mips`], with every smaller level's alpha scaled so that each part of it, read bilinearly as
/// the sampler reads it, covers as much at `cutoff` as the full-size texture does there (V58; after I. Castaño's coverage-preserving
/// alpha mips, as The Witness has them, but per tile, since one atlas holds solid bark and sparse
/// twigs side by side). A cut-out's box-filtered levels average its leaves with the holes between
/// them, and most of a far tree's or bush's averaged texels fell under the cutoff: it thinned to a
/// quarter of its near self past 500 feet. A `cutoff` of 0 leaves the levels as they are.
///
/// The full size is first made all or nothing by `cutoff` (V80), and the coverage kept is at
/// [`KEEP_EDGE`], where the shader then tests these: the original's tests sit high (alpha over 120
/// of 128 on free06's bushes), and read bilinearly at such a cutoff a magnified texel's edge closes
/// in to its middle, so up close a leaf one or two texels wide drew as a sliver and a bush showed
/// only its broad branches. All or nothing and cut at half, the edge falls halfway between a
/// passing texel and a failing one at any size, where the software renderer's nearest texel puts it.
pub(super) fn mips_keeping(t: &Texture, cutoff: u8) -> Vec<(u32, u32, Vec<u8>)> {
    if cutoff == 0 {
        return mips(t);
    }
    let mut whole = t.clone();
    for a in whole.rgba.iter_mut().skip(3).step_by(4) {
        *a = if *a >= cutoff { 255 } else { 0 };
    }
    let mut levels = mips(&whole);
    let cutoff = KEEP_EDGE;
    if levels.len() < 2 {
        return levels;
    }
    let (bw, bh) = (levels[0].0 as usize, levels[0].1 as usize);
    // How many of each full-size texel's 4x4 points its filtered alpha covers.
    let base = &levels[0].2;
    let (mut passes, mut row) = (Vec::with_capacity(bw * bh), Vec::new());
    for y in 0..bh {
        filtered(base, bw, bh, (0, y, bw, y + 1), &mut row);
        passes.extend(row.chunks_exact(16).map(|t| t.iter().filter(|&&a| a >= cutoff as f32).count() as u32));
    }
    for (w, h, px) in levels.iter_mut().skip(1) {
        let (w, h) = (*w as usize, *h as usize);
        // Tiles of 4x4 texels of this level (or the whole level when it is smaller), each the
        // same part of the full-size texture.
        let (tw, th) = (w.min(KEEP_TILE), h.min(KEEP_TILE));
        // Each tile's scale is found against the level as the box filter left it (its neighbours
        // read at the same scale), and all are applied after.
        let (mut scales, mut points) = (Vec::new(), Vec::new());
        for ty in (0..h).step_by(th) {
            for tx in (0..w).step_by(tw) {
                let (x1, y1) = ((tx + tw).min(w), (ty + th).min(h));
                // The full size's share of the tile it covers.
                let (sx, sy) = (bw / w, bh / h);
                let mut hit = 0;
                for y in ty * sy..(y1 * sy).min(bh) {
                    hit += passes[y * bw + tx * sx..y * bw + (x1 * sx).min(bw)].iter().sum::<u32>();
                }
                let want = hit as f32 / 16.0 / ((x1 * sx).min(bw) - tx * sx).max(1) as f32 / ((y1 * sy).min(bh) - ty * sy).max(1) as f32;
                // The scale that brings the filtered alpha of as many of the tile's points to the
                // cutoff as the full size covers: the alpha read between texels is the texels'
                // scaled, so it is the cutoff over the point that many down. Filtered, as the
                // sampler reads the level, so a lone texel brought just to the cutoff does not
                // count as a whole one.
                filtered(px, w, h, (tx, ty, x1, y1), &mut points);
                points.sort_unstable_by(|a, b| b.total_cmp(a));
                // Points that tie (a lone texel's, a flat run's) pass or fail together: of the
                // two counts either side of the tie, the nearer, taken half way to the next value
                // so that rounding as it is stored does not tip it.
                let k = (want * points.len() as f32).round() as usize;
                let scale = match k {
                    0 => 1.0,
                    k if points[k - 1] <= 0.0 => 255.0,
                    k => {
                        let v = points[k - 1];
                        let (above, at) = (points.partition_point(|&p| p > v), points.partition_point(|&p| p >= v));
                        let below = points.get(at).copied().unwrap_or(0.0);
                        let level = match (above > 0, k - above < at - k) {
                            (true, true) => (v + points[above - 1]) / 2.0,
                            _ => (v + below) / 2.0,
                        };
                        (cutoff as f32 / level.max(1e-3)).min(255.0)
                    }
                };
                scales.push((tx, ty, x1, y1, scale));
            }
        }
        for (tx, ty, x1, y1, scale) in scales {
            for y in ty..y1 {
                for x in tx..x1 {
                    let a = &mut px[(y * w + x) * 4 + 3];
                    *a = (*a as f32 * scale).round().min(255.0) as u8;
                }
            }
        }
    }
    levels
}

/// The alpha of the tile `(x0, y0, x1, y1)` of a `w`x`h` level, read bilinearly between texels
/// as the sampler reads it, at 4x4 points a texel, into `out`.
pub(super) fn filtered(px: &[u8], w: usize, h: usize, (x0, y0, x1, y1): (usize, usize, usize, usize), out: &mut Vec<f32>) {
    let a = |x: isize, y: isize| {
        let (x, y) = (x.clamp(0, w as isize - 1) as usize, y.clamp(0, h as isize - 1) as usize);
        px[(y * w + x) * 4 + 3] as f32
    };
    out.clear();
    for y in y0..y1 {
        for x in x0..x1 {
            for sy in 0..4 {
                for sx in 0..4 {
                    // The point's place among the texel centres around it.
                    let (fx, fy) = (x as f32 + (sx as f32 + 0.5) / 4.0 - 0.5, y as f32 + (sy as f32 + 0.5) / 4.0 - 0.5);
                    let (ix, iy) = (fx.floor() as isize, fy.floor() as isize);
                    let (u, v) = (fx - ix as f32, fy - iy as f32);
                    let top = a(ix, iy) * (1.0 - u) + a(ix + 1, iy) * u;
                    let bottom = a(ix, iy + 1) * (1.0 - u) + a(ix + 1, iy + 1) * u;
                    out.push(top * (1.0 - v) + bottom * v);
                }
            }
        }
    }
}

/// The share of [`filtered`]'s points of a tile whose alpha reaches `cutoff`.
pub(super) fn filtered_share(px: &[u8], w: usize, h: usize, tile: (usize, usize, usize, usize), cutoff: u8) -> f32 {
    let mut points = Vec::new();
    filtered(px, w, h, tile, &mut points);
    points.iter().filter(|&&a| a >= cutoff as f32).count() as f32 / points.len().max(1) as f32
}

/// The side, in texels of its own level, of the tiles [`mips_keeping`] keeps the coverage of.
pub(super) const KEEP_TILE: usize = 4;

/// The alpha a material that keeps its coverage is tested at, on texels [`mips_keeping`] made all
/// or nothing by the material's own test: half (V80).
pub(super) const KEEP_EDGE: u8 = 128;

/// A texture uploaded with [`mips_keeping`]'s levels.
pub(super) fn upload_texture_keeping(device: &wgpu::Device, queue: &wgpu::Queue, t: &Texture, cutoff: u8) -> wgpu::TextureView {
    upload_mips(device, queue, &Mips::of(t, cutoff))
}

/// A texture's levels as [`Renderer`] uploads them, made on any thread (MD28: a billboard's,
/// keeping its coverage, took 17 ms).
pub struct Mips(pub(super) Vec<(u32, u32, Vec<u8>)>);

impl Mips {
    /// `t`'s levels, keeping the coverage of alpha `cutoff` when it is not 0, and for an alpha
    /// that is never drawn at [`SOLID_MIPS`] ([`mip_keep`]).
    pub fn of(t: &Texture, cutoff: u8) -> Mips {
        let fallback;
        let t = match t.width == 0 || t.height == 0 || t.rgba.len() < t.width * t.height * 4 {
            true => {
                fallback = Texture {
                    width: 1,
                    height: 1,
                    rgba: vec![255, 0, 255, 255],
                };
                &fallback
            }
            false => t,
        };
        match cutoff {
            SOLID_MIPS => Mips(solid_mips(t)),
            _ => Mips(mips_keeping(t, cutoff)),
        }
    }

    /// [`Mips::of`], with the disc's own smaller `levels` ([`Assets::levels`]) in place of
    /// [`solid_mips`]' box filters (B101a): the GS reads a far texture at the levels its file holds,
    /// and they are not box filters of the picture (the stadium rails' light strip sits a row lower
    /// at level 2). Only for [`SOLID_MIPS`], whose levels are filtered as the GS filters them, and
    /// only where the levels halve down from `t`'s size; past the disc's smallest, box filters.
    pub fn of_levels(t: &Texture, cutoff: u8, levels: Option<&[Texture]>) -> Mips {
        let fits = |levels: &[Texture]| {
            let mut size = (t.width, t.height);
            crate::replace::whole(t)
                && levels.iter().all(|l| {
                    size = ((size.0 / 2).max(1), (size.1 / 2).max(1));
                    (l.width, l.height) == size && crate::replace::whole(l)
                })
        };
        match levels {
            Some(levels) if cutoff == SOLID_MIPS && !levels.is_empty() && fits(levels) => {
                let mut out: Vec<(u32, u32, Vec<u8>)> =
                    std::iter::once(t).chain(levels).map(|l| (l.width as u32, l.height as u32, l.rgba.clone())).collect();
                out.extend(solid_mips(&levels[levels.len() - 1]).into_iter().skip(1));
                Mips(out)
            }
            _ => Mips::of(t, cutoff),
        }
    }

    /// [`Mips::of_levels`] for texture `t` of `assets`, with its own levels.
    pub fn of_assets(assets: &Assets, t: usize, cutoff: u8) -> Mips {
        Mips::of_levels(&assets.textures[t], cutoff, assets.levels(t).as_deref().map(Vec::as_slice))
    }
}

/// A model's texture: `mips` under a phone's [`TEXTURE_CAP`] (P223), the levels over it not
/// uploaded and the next one down the top. Its texture coordinates are a share of the whole, so
/// any level can be the top.
pub(super) fn upload_model_mips(device: &wgpu::Device, queue: &wgpu::Queue, mips: &Mips) -> wgpu::TextureView {
    let over = levels_over(&mips.0, TEXTURE_CAP.load(std::sync::atomic::Ordering::Relaxed));
    upload_levels(device, queue, &mips.0[over..])
}

/// How many of `levels`' biggest are over `cap` texels a side (0: none), the smallest always kept.
pub(super) fn levels_over(levels: &[(u32, u32, Vec<u8>)], cap: u32) -> usize {
    match cap {
        0 => 0,
        _ => levels.iter().take_while(|l| l.0.max(l.1) > cap).count().min(levels.len() - 1),
    }
}

pub(super) fn upload_mips(device: &wgpu::Device, queue: &wgpu::Queue, mips: &Mips) -> wgpu::TextureView {
    upload_levels(device, queue, &mips.0)
}

pub(super) fn upload_levels(device: &wgpu::Device, queue: &wgpu::Queue, levels: &[(u32, u32, Vec<u8>)]) -> wgpu::TextureView {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d {
            width: levels[0].0,
            height: levels[0].1,
            depth_or_array_layers: 1,
        },
        mip_level_count: levels.len() as u32,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    for (level, (w, h, px)) in levels.iter().enumerate() {
        write_layer(queue, &texture, level as u32, 0, (*w, *h), 4, px);
    }
    texture.create_view(&Default::default())
}

pub(super) fn write_layer(queue: &wgpu::Queue, texture: &wgpu::Texture, level: u32, layer: u32, size: (u32, u32), texel: u32, px: &[u8]) {
    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture,
            mip_level: level,
            origin: wgpu::Origin3d { x: 0, y: 0, z: layer },
            aspect: wgpu::TextureAspect::All,
        },
        px,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(size.0 * texel),
            rows_per_image: Some(size.1),
        },
        wgpu::Extent3d {
            width: size.0,
            height: size.1,
            depth_or_array_layers: 1,
        },
    );
}

#[cfg(test)]
mod splat_levels {
    use super::*;
    use crate::splat::{Splat, gs_texture};

    fn mean(px: &[u8]) -> [f64; 4] {
        let n = (px.len() / 4).max(1) as f64;
        std::array::from_fn(|k| px.iter().skip(k).step_by(4).map(|&c| c as f64).sum::<f64>() / n)
    }

    /// B137: a model's texture reads the original's level at its 448 lines and under, and one level
    /// finer for each doubling of the render's height past them.
    #[test]
    fn a_taller_render_reads_models_levels_finer() {
        assert_eq!(levels_over_original(448.0), 0.0);
        assert_eq!(levels_over_original(224.0), 0.0, "under the original's size, its level");
        assert_eq!(levels_over_original(896.0), 1.0);
        assert!((levels_over_original(720.0) - (720.0f32 / 448.0).log2()).abs() < 1e-6);
    }

    /// B116: both GPU paths hold a freeride track's paint layers at the levels the CPU's paint reads
    /// ([`crate::splat::Mip`]): the single track's ([`Mips::of_levels`]) the disc's own levels to the
    /// byte, and a world's array ([`splat_layer_mips`], every layer at the largest's size) every level
    /// a layer has of its own within a level of the CPU's on average. Box levels, as both paths
    /// uploaded before, were 6% dark at free06's road point (`ground_meshes`).
    #[test]
    fn the_gpus_paint_layers_hold_the_discs_own_levels() {
        let Ok(mut disc) = crate::disc::Disc::open_configured() else {
            println!("SKIPPED: no disc");
            return;
        };
        let mut checked = 0;
        for track in ["free06", "free09"] {
            let archives: Vec<_> = [format!("\\{track}.res"), format!("\\{track}_2.res")]
                .iter()
                .filter_map(|want| {
                    let member = disc.entries().iter().find(|e| e.name.to_ascii_lowercase().ends_with(want.as_str()))?.name.clone();
                    disc.res(&member).ok()
                })
                .collect();
            let splat = Splat::load(&archives, track, (6912.0, 6912.0)).expect("the track's paint");
            let w = splat.textures.iter().map(|t| t.width).max().unwrap() as u32;
            let h = splat.textures.iter().map(|t| t.height).max().unwrap() as u32;
            for (i, full) in splat.textures.iter().enumerate() {
                let Some(m) = splat.passes.iter().filter(|p| p.texture == i).find_map(|p| p.mip.as_ref().filter(|m| m.disc > 0)) else { continue };
                let cpu: Vec<Texture> = std::iter::once(full).chain(m.chain.iter()).map(gs_texture).collect();
                let (t, levels) = splat.gs_layer(i);
                let single = Mips::of_levels(&t, SOLID_MIPS, Some(&levels)).0;
                for (k, c) in cpu.iter().enumerate().take(m.disc + 1) {
                    assert_eq!((single[k].0 as usize, single[k].1 as usize), (c.width, c.height), "{track} layer {i} level {k}");
                    assert!(single[k].2 == c.rgba, "{track} layer {i}: the single track's level {k} is not the disc's");
                }
                let world = splat_layer_mips(&t, &levels, (w, h));
                for c in &cpu {
                    let Some(l) = world.iter().find(|l| (l.0 as usize, l.1 as usize) == (c.width, c.height)) else {
                        panic!("{track} layer {i}: no {}x{} level in the world's array", c.width, c.height)
                    };
                    let (a, b) = (mean(&l.2), mean(&c.rgba));
                    assert!((0..4).all(|k| (a[k] - b[k]).abs() <= 1.0), "{track} layer {i} at {}x{}: the world's {a:?}, the CPU's {b:?}", c.width, c.height);
                }
                checked += 1;
            }
        }
        assert!(checked > 0, "no layer with the disc's own levels");
    }
}

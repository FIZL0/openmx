//! The freeride ground's paint: tiled layers blended through whole-terrain masks, a detail map over
//! the top, and a baked light map — read from the track's own `terrainscreenspacemesh.psm`.
//!
//! The original paints an off-road track's ground in two steps. It first draws the terrain from
//! above into an off-screen target, pass after pass, each pass a `.psm` shader pass with a texture,
//! a texture-coordinate transform and a GS blend; then the ground mesh samples that target. The
//! passes are a little program, and `free09`'s reads:
//!
//! ```text
//! 1  Free09_Grass       no blend                    tiled, 100 ft a repeat, turned 30 (radians)
//! 2  Free09_Sand_Mask   (0 - 0) * As + Cd           colour kept, the mask's alpha into the frame's
//! 3  Free09_Sand        (Cs - Cd) * Ad + Cd         sand over grass by that alpha
//! 4  Free09_Rock_Mask, 5 Free09_Rock, 6 Free09_Dirt_Mask, 7 Free09_Dirt   the same again, twice
//! 8  Free09_Detail      (Cd - 0) * As + 0           the frame times the detail map's alpha
//! ```
//!
//! The masks' transform is `1/6912` of a foot, which is the whole 768-sample field at 9 feet a sample:
//! one mask covers the track. The layers' are a repeat every 25 to 100 feet. Every freeride track
//! has the file, with its own layers in its own order (`free06` adds an erosion layer, `free07` ash
//! and embers, and has no detail pass), so [`Splat`] runs whatever passes the file lists, as the GS
//! would: the blend inputs are read, not recognised. Here the program runs per pixel of the ground at
//! the pixel's world position, rather than into a target that is then sampled.
//!
//! The light comes from sixteen 512x512 grey tiles, `<track>_shadow_01..16.pst`, found by name;
//! each has a `.psm` of its own that multiplies the paint by the tile's alpha, not its grey
//! ([`Shadow::strength`], B114). Assembled four by four they are the ground's lighting baked,
//! shadows of the hills included: against the port's own Lambert term from the scene's sun they
//! correlate at 0.87 on `free09` and 0.86 on `free10`, at one placement only — covering the middle
//! 640 of the 768 samples, with the image's rows running against the world's z. Where the map does not
//! reach, the caller lights the ground itself. On `free09` one row of tiles is stored right to left,
//! which [`Shadow::assemble`] finds by how well each row's top edge continues the row above it.
//!
//! After the passes the original draws the scene's `Type=TerrainScreenSpace` models into the same
//! target — the roads, ruts, runways and dirt loops, each flat mesh with its own `.psm` — and those
//! are [`Splat::meshes`] ([`crate::ground_mesh`]) — all but free06's erosion bands, which lay the
//! program's own erosion layer again and which the original shows no trace of (V77,
//! [`crate::ground_mesh::repeats_a_layer`]).
//!
//! The layers and the detail map are read at the mip level the original's own paint camera reads
//! them at ([`Mip`], [`paint_depth`]), which is what makes its ground soft (V97), and blurred
//! again by the target's own texels as the ground reads it back ([`paint_texel`], V101). Both are
//! blurs on the ground, the same every way, so the GPU adds them to the screen's own footprint
//! rather than stretching it. The original's finest grain past that is not the ground's: its frame
//! is 16-bit, dithered 4x4, which the port does not copy.
//!
//! Every texture is read as the GS reads it (B114): the disc's own mip levels where the file has
//! them ([`Mip::of_levels`]; box halvings only past them), the alpha the decoder doubled halved
//! back exactly ([`gs_alpha`]), and the bilinear and trilinear mixes kept to sixteenths and rounded
//! down ([`gs_bilinear`]). A GPU's sampler cannot round down, so its shader takes off each
//! texture's mean loss instead ([`Splat::filter_loss`], [`Shadow::filter_loss`]).
//!
//! None of this is 1:1: the paint camera's pitch and field of view are fits to live readings; the
//! target is a blur here, not a picture drawn and then read; and the mesh's ground-fog parameters
//! are not modelled. The layers' turn is the original's to the digit: fitted from the paint
//! strips' corners in a GS dump of free09 (B119), `Angle` is radians, and the port's
//! `u = (x cos + z sin) UScale`, `v = (z cos - x sin) VScale` gives the original's coordinates,
//! with cos and sin the curve table's entry at or below `Angle`, uncorrected, as the original takes
//! them (B123, R88): Angle 0 turns too, by -0.524 mrad. Each pass does drop its
//! fraction as the GS's integer maths does ([`gs_round`], B113).
//!
//! What the original does when the ground reads the target back (B113, read from
//! `Vu1TerrainRendererUseScreenSpace` and by poking its threshold in PCSX2): near the rider the
//! colour is `TerrainColor` 128, times one, and the fog is none (it starts past about 370 feet).
//! `DetailReplacementColor` (116 on free09) is only for nodes far off, whose level-of-detail number
//! falls under the terrain's 360; the nearer ones get the track's detail map over them as a second
//! pass ([`NearDetail`], B117b). Its 16-bit frame does drop about 4 levels on average (dither,
//! then 5 bits a channel), which the port does not copy either.

use crate::disc::Res;
use crate::ground_mesh::GroundMeshes;
use crate::ini;
use crate::pst::Texture;

/// One shader pass: a texture, where on the ground it lands, and how it lands on what is already there.
#[derive(Clone, Debug, PartialEq)]
pub struct Pass {
    /// Index into [`Splat::textures`].
    pub texture: usize,
    /// Texture coordinates per foot, `UScale` and `VScale`, after turning the ground by `angle`.
    pub scale: [f32; 2],
    /// The `UVAnimation`'s `Angle`, which the original takes as radians (B119): free09's 30 turns
    /// its grass by 30 radians, −81° and some.
    pub angle: f32,
    /// `ShaderRGBA`, with 128 meaning "unchanged" as the GS has it.
    pub rgba: [f32; 4],
    /// `inputColorA`, `inputColorB`, `inputAlphaC`, `inputColorD` when `alphaBlendingOnOff` is set:
    /// the GS's `(A - B) * C + D`, where A, B and D pick the source colour (0), the frame's (1) or
    /// zero (2), and C the source alpha (0), the frame's (1) or a fixed one (2).
    pub blend: Option<[u8; 4]>,
    /// `fixedAlphaValue`, for a blend whose C is 2.
    pub fixed: f32,
    /// `angle`'s sine and cosine, worked out once rather than at every pixel: the curve table's
    /// entry at or below it, uncorrected, as the original takes them (B123), not the exact ones.
    pub turn: (f32, f32),
    /// Which of the texel's colour and alpha anything reads ([`Splat::reads`]): a mask's colour
    /// and a layer's alpha are never looked at, so they are never mixed.
    pub reads: (bool, bool),
    /// How far the pass's texture is softened with distance ([`Mip`]); `None` for a pass that names
    /// no mips (the masks), which reads its full-size texture at every distance.
    pub mip: Option<Mip>,
}

/// A pass's mip levels as the GS picks them (V97): `MipMap_1` levels below the full size, and the
/// level at a pixel `log2(depth) + K / 16` — the GS's `LCM = 0` LOD, `Q` being one over the depth
/// in feet — kept between 0 and the last level. The original draws the paint through a camera of
/// its own, high over the ground ([`paint_depth`]), so no ground is nearer than about 55 feet to it
/// and the layers read about their quarter-size level everywhere on `free09` (`K = -65`; past 17
/// feet a layer reads its half-size level, past 67 its quarter). That is most of why the
/// original's ground is so soft. The level is a floor: where the screen squeezes a texture smaller
/// still, the renderer's own filtering goes on from there.
#[derive(Clone, Debug)]
pub struct Mip {
    /// `MipMap_1`.
    pub levels: u32,
    /// `K / 16`: the level at a depth of one foot.
    pub bias: f32,
    /// The levels below the full size, each half the last: the disc's own first, then box-filtered.
    pub chain: std::sync::Arc<Vec<Texture>>,
    /// How many of `chain`'s levels are the disc's own ([`Mip::of_levels`], B114).
    pub disc: usize,
}

impl PartialEq for Mip {
    fn eq(&self, other: &Mip) -> bool {
        self.levels == other.levels && self.bias == other.bias
    }
}

impl Mip {
    /// The level the original reads at `depth` feet from the eye along its view.
    pub fn level(&self, depth: f32) -> f32 {
        if !(depth > 1.0) {
            return 0.0;
        }
        (depth.log2() + self.bias).clamp(0.0, self.levels as f32)
    }

    /// [`Mip::level`] with the paint target's own texel folded in (V101): the original reads the
    /// layer at its level into the target, and the ground then reads the target back, one texel
    /// [`paint_texel`] feet wide. Both blurs stack, so their spreads add; `texel` is the layer's own
    /// texel in feet. Kept to the last level, which is all a chain holds.
    pub fn level_through_target(&self, depth: f32, texel: f32) -> f32 {
        if !(depth > 1.0) || !(texel > 0.0) {
            return self.level(depth);
        }
        let layer = self.level(depth).exp2();
        let target = paint_texel(depth) / texel;
        (0.5 * (layer * layer + target * target).log2()).clamp(0.0, self.levels as f32)
    }

    /// `levels` box-filtered halvings of `t`, for a pass whose `.psm` names them with `K`.
    pub fn of(t: &Texture, levels: u32, k: f32) -> Mip {
        Mip::of_levels(t, &[], levels, k)
    }

    /// [`Mip::of`] reading the disc's own smaller levels `own` ([`Texture::parse_levels`]) where it
    /// has them, and box halvings past them (B114). The disc's levels of `free09`'s layers are a level
    /// darker than the picture, each one alike, where box halvings that round half up drift brighter
    /// a little at every level: at the quarter size the layers are read at, 1.5 to 2% apart.
    pub fn of_levels(t: &Texture, own: &[Texture], levels: u32, k: f32) -> Mip {
        let mut chain: Vec<Texture> = Vec::new();
        let mut size = (t.width, t.height);
        for l in own.iter().take(levels as usize) {
            size = ((size.0 / 2).max(1), (size.1 / 2).max(1));
            if (l.width, l.height) != size || l.rgba.len() != l.width * l.height * 4 {
                break;
            }
            chain.push(l.clone());
        }
        let disc = chain.len();
        for _ in disc..levels as usize {
            let above = chain.last().unwrap_or(t);
            if above.width < 2 && above.height < 2 {
                break;
            }
            chain.push(half(above));
        }
        Mip { levels: chain.len() as u32, bias: k / 16.0, chain: std::sync::Arc::new(chain), disc }
    }

    /// The texture at `level` (0 the full size `full`) between its two nearest levels, as a
    /// trilinear filter reads it.
    fn sample(&self, full: &Texture, level: f32, u: f32, v: f32, rgb: bool, alpha: bool) -> [u8; 4] {
        let at = |l: usize| if l == 0 { full } else { &self.chain[l - 1] };
        let lo = level.max(0.0) as usize;
        let lo = lo.min(self.chain.len());
        let f = level - lo as f32;
        let a = gs_bilinear(at(lo), u, v, rgb, alpha);
        if f <= 0.0 || lo >= self.chain.len() {
            return a;
        }
        let b = gs_bilinear(at(lo + 1), u, v, rgb, alpha);
        std::array::from_fn(|k| gs_lerp(a[k], b[k], f))
    }
}

/// A texel's alpha in the GS's own units, 128 being one, from the `.pst` decoder's doubled one
/// (B114): the decoder doubles and keeps to 255, so a raw 128, every mask's "all of it", comes back
/// as 255; halving that gave 127.5, and the GS's floor 127. `(a + 1) / 2` gives every raw alpha up to
/// 128 back exactly.
#[inline]
pub fn gs_alpha(a: u8) -> u8 {
    ((a as u16 + 1) / 2) as u8
}

/// `t` with every alpha the GS's own ([`gs_alpha`]): a paint layer as the GPU reads it (B114).
pub fn gs_texture(t: &Texture) -> Texture {
    let mut rgba = t.rgba.clone();
    for px in rgba.chunks_exact_mut(4) {
        px[3] = gs_alpha(px[3]);
    }
    Texture { width: t.width, height: t.height, rgba }
}

/// A bilinear read of `t` in the GS's units with nothing dropped: what a GPU's sampler gives of a
/// [`gs_texture`].
fn exact_bilinear(t: &Texture, u: f32, v: f32) -> [f32; 4] {
    if t.width == 0 || t.height == 0 {
        return [0.0; 4];
    }
    let (x, y) = (u * t.width as f32 - 0.5, v * t.height as f32 - 0.5);
    let (xf, yf) = (x.floor(), y.floor());
    let (fx, fy) = (x - xf, y - yf);
    let (w, h) = (t.width as i64, t.height as i64);
    let (x0, y0) = (xf as i64, yf as i64);
    let (xa, xb, ya, yb) = (x0.rem_euclid(w) as usize, (x0 + 1).rem_euclid(w) as usize, y0.rem_euclid(h) as usize, (y0 + 1).rem_euclid(h) as usize);
    let texel = |x: usize, y: usize, k: usize| {
        let c = t.rgba[4 * (y * t.width + x) + k];
        (if k == 3 { gs_alpha(c) } else { c }) as f32
    };
    std::array::from_fn(|k| {
        let top = texel(xa, ya, k) * (1.0 - fx) + texel(xb, ya, k) * fx;
        let bottom = texel(xa, yb, k) * (1.0 - fx) + texel(xb, yb, k) * fx;
        top * (1.0 - fy) + bottom * fy
    })
}

/// The GS's step between two filtered values `a` and `b` at `f` of the way: the difference scaled
/// and shifted right, which drops the fraction toward minus infinity (B114).
#[inline]
fn gs_lerp(a: u8, b: u8, f: f32) -> u8 {
    (a as f32 + ((b as f32 - a as f32) * f).floor()).clamp(0.0, 255.0) as u8
}

/// The GS's bilinear read of `t` at wrapped coordinates (B114), in the GS's own units: the alpha by
/// [`gs_alpha`]. The four texels are mixed as two steps across and one down, each [`gs_lerp`], at a
/// fraction of a texel kept to sixteenths, as PCSX2's software renderer does; a rounded mix
/// ([`Texture::sample_smooth_parts`]) comes out about a level brighter wherever texels differ. A
/// channel not asked for comes back 0.
pub fn gs_bilinear(t: &Texture, u: f32, v: f32, rgb: bool, alpha: bool) -> [u8; 4] {
    if t.width == 0 || t.height == 0 {
        return [255, 0, 255, 255];
    }
    let (x, y) = (u * t.width as f32 - 0.5, v * t.height as f32 - 0.5);
    let (xf, yf) = (crate::pst::floor(x), crate::pst::floor(y));
    let fx = crate::pst::floor((x - xf) * 16.0) / 16.0;
    let fy = crate::pst::floor((y - yf) * 16.0) / 16.0;
    let (w, h) = (t.width as i64, t.height as i64);
    let wrap = |s: i64, n: i64| if n & (n - 1) == 0 { (s & (n - 1)) as usize } else { s.rem_euclid(n) as usize };
    let (x0, y0) = (xf as i64, yf as i64);
    let (xa, xb, ya, yb) = (wrap(x0, w), wrap(x0 + 1, w), wrap(y0, h), wrap(y0 + 1, h));
    let texel = |x: usize, y: usize, k: usize| {
        let c = t.rgba[4 * (y * t.width + x) + k];
        if k == 3 { gs_alpha(c) } else { c }
    };
    let mut out = [0u8; 4];
    let channels = match (rgb, alpha) {
        (true, true) => 0..4,
        (true, false) => 0..3,
        (false, true) => 3..4,
        (false, false) => 0..0,
    };
    for k in channels {
        let top = gs_lerp(texel(xa, ya, k), texel(xb, ya, k), fx);
        let bottom = gs_lerp(texel(xa, yb, k), texel(xb, yb, k), fx);
        out[k] = gs_lerp(top, bottom, fy);
    }
    out
}

/// How high the original's paint camera stands over the ground at the least, in feet (V97).
pub const PAINT_EYE_LEAST: f32 = 75.0;
/// How far over the player's eye's height above the ground the paint camera stands, if that is higher.
pub const PAINT_EYE_OVER: f32 = 15.0;
/// The paint camera's pitch below level, as its (sine, cosine): read off the running game on
/// `free09` and `free06` (forward's y −0.732 and −0.739, from player pitches of −18° and −27°).
pub const PAINT_PITCH: (f32, f32) = (0.735, 0.678);

/// How far ground point `p` is from the original's paint camera along its view (V97), the depth
/// a pass's [`Mip`] level is read at. The original copies the player's camera into one of its
/// own, lifts it to [`PAINT_EYE_LEAST`] feet over the ground (or [`PAINT_EYE_OVER`] over the
/// player's eye, if higher), and tips it to [`PAINT_PITCH`] whatever the player's pitch; it then
/// draws the paint on a flat plane from there. So a point's depth is its distance ahead along the
/// player's heading, foreshortened by the pitch, plus the height's share; points behind the eye
/// count as under it.
pub fn paint_depth(eye: crate::V3, forward: crate::V3, p: crate::V3) -> f32 {
    let (sin, cos) = PAINT_PITCH;
    let n = (forward.x * forward.x + forward.z * forward.z).sqrt();
    let ahead = if n > 1e-4 { (((p.x - eye.x) * forward.x + (p.z - eye.z) * forward.z) / n).max(0.0) } else { 0.0 };
    let high = PAINT_EYE_LEAST.max(PAINT_EYE_OVER + eye.y - p.y);
    cos * ahead + sin * high
}

/// The nearest any ground is to the original's paint camera, in feet: what a bake that cannot know
/// the camera ([`paint_depth`]) reads the paint at, so it is never softer than the original's.
pub const PAINT_NEAREST: f32 = PAINT_EYE_LEAST * PAINT_PITCH.0;

/// The paint target's size in texels, single player (`terrainscreenspaceprologue.psm`'s
/// `renderTargetWidth` and `renderTargetHeight` in each freeride track's own archive; the `_ss`
/// archives' 384x448 is not the one a ride loads).
pub const PAINT_TARGET: (f32, f32) = (512.0, 832.0);
/// The paint camera's horizontal field of view in degrees, and the width-to-height its projection
/// keeps, read off the running game on `free09` (108.9 and 1.499; V97 saw 106.8 on another frame).
pub const PAINT_FOV: (f32, f32) = (108.9, 1.5);

/// How wide one of the paint target's texels is on the ground, in feet, `depth` feet from the paint
/// camera (V101), as a box filter that spreads as far as the read back's bilinear tent does
/// (√2 texels). Across, the texel is the view's width over 512 columns; along, its height over 832
/// rows stretched by the plane's tilt to the camera; the two are taken as one width, their
/// geometric mean, rather than as an ellipse.
pub fn paint_texel(depth: f32) -> f32 {
    let half = (PAINT_FOV.0.to_radians() / 2.0).tan();
    let across = 2.0 * half / PAINT_TARGET.0;
    let along = 2.0 * half / PAINT_FOV.1 / PAINT_TARGET.1 / PAINT_PITCH.0;
    depth.max(0.0) * (across * along).sqrt() * std::f32::consts::SQRT_2
}

/// [`paint_depth`] in WGSL, `paint_depth(p)` against the shader's `view.eye` and `view.forward`.
pub fn paint_depth_wgsl() -> String {
    let f = |v: f32| format!("{v:?}");
    format!(
        "fn paint_depth(p: vec3f) -> f32 {{
  let n = length(view.forward.xz);
  let ahead = select(0.0, max(dot(p.xz - view.eye.xz, view.forward.xz / max(n, 1e-6)), 0.0), n > 1e-4);
  let high = max({least}, {over} + view.eye.y - p.y);
  return {cos} * ahead + {sin} * high;
}}
// One paint-target texel's width on the ground, in feet, `depth` feet from the paint camera.
fn paint_texel(depth: f32) -> f32 {{
  return max(depth, 0.0) * {texel};
}}
// How wide, in texture coordinates, the original's two reads leave a layer of a `size`-texel side
// read at `level` into the paint target, which is read back over `texel` feet at `scale` per foot.
fn mip_width(size: f32, level: f32, texel: f32, scale: f32) -> f32 {{
  return length(vec2f(exp2(level) / size, texel * scale));
}}
// The screen's gradients `gx` and `gy` with a blur `width` wide every way added (V101): spreads
// add, so the footprint's two axes each grow by it, the long one barely. Not one factor on both,
// which on ground seen edge-on would blur along it four times past the floor.
fn floor_grads(gx: vec2f, gy: vec2f, width: f32) -> mat2x2f {{
  let a = gx.x * gx.x + gy.x * gy.x;
  let b = gx.x * gx.y + gy.x * gy.y;
  let c = gx.y * gx.y + gy.y * gy.y;
  let r = sqrt(0.25 * (a - c) * (a - c) + b * b);
  let long = 0.5 * (a + c) + r;
  let short = max(0.5 * (a + c) - r, 0.0);
  let toward = select(vec2f(b, long - a), vec2f(long - c, b), a >= c);
  let e = select(vec2f(1.0, 0.0), toward / length(toward), length(toward) > 1e-20);
  let w = width * width;
  return mat2x2f(e * sqrt(long + w), vec2f(-e.y, e.x) * sqrt(short + w));
}}
",
        texel = f(paint_texel(1.0)),
        least = f(PAINT_EYE_LEAST),
        over = f(PAINT_EYE_OVER),
        cos = f(PAINT_PITCH.1),
        sin = f(PAINT_PITCH.0),
    )
}

/// `t` at half the size, each texel the mean of the four it covers.
fn half(t: &Texture) -> Texture {
    let (w, h) = ((t.width / 2).max(1), (t.height / 2).max(1));
    let mut rgba = vec![0u8; w * h * 4];
    for y in 0..h {
        for x in 0..w {
            for k in 0..4 {
                let mut sum = 0u32;
                for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                    let (sx, sy) = ((2 * x + dx).min(t.width - 1), (2 * y + dy).min(t.height - 1));
                    sum += t.rgba[4 * (sy * t.width + sx) + k] as u32;
                }
                rgba[4 * (y * w + x) + k] = ((sum + 2) / 4) as u8;
            }
        }
    }
    Texture { width: w, height: h, rgba }
}

/// A freeride track's ground paint.
pub struct Splat {
    pub textures: Vec<Texture>,
    pub passes: Vec<Pass>,
    pub shadow: Option<Shadow>,
    /// The roads, ruts and runways the scene paints in after the passes (V67).
    pub meshes: Option<GroundMeshes>,
    /// The detail map the ground lays over the paint near the eye ([`NearDetail`], B117b).
    pub near: Option<NearDetail>,
}

/// The ground's own second pass near the eye (B117b): when the ground mesh reads the paint target
/// back, `Vu1TerrainRendererUseScreenSpace` draws a near leaf at `TerrainColor` and then again with
/// the track's detail map, `(Cs - Cd) * As + Cd`; a far leaf it draws once, at
/// `DetailReplacementColor` (116 on free09, so 0.906 of the paint) and with no detail. Read from a
/// GS dump of free09 (journal B117, B117b): the map is `free09_d.pst` (its palette and texels, put
/// side by side, are the upload at TBP 15010 exactly), a 256x256 grey of mean alpha 0.0715, so the
/// near ground is 0.929 of its paint plus 1.4. It lands at `u = x / 24`, `v = z / 24`: one repeat
/// every 24 feet, which is free09's scene's `DetailMapTilingMultiplier` taken as feet (not times
/// the 9-foot spacing, as a mod track's [`crate::terrain::Pages`] takes it).
///
/// Which leaves are near is the original's level-of-detail number for a leaf, `9 x 280 x 16 x 4`
/// over the eye's distance to the leaf's box, against the terrain's 360: under 448 feet. In the
/// dump every leaf drawn with the detail is at most 439 feet off and every one at 116 at least 459.
/// The port takes the box's nearest point at the pixel's own height, as it has no leaf's heights.
#[derive(Clone, Debug)]
pub struct NearDetail {
    /// The map, as the `.pst` decodes it (alpha doubled), and the disc's own smaller levels.
    pub texture: Texture,
    pub levels: Vec<Texture>,
    /// Feet of ground one repeat of the map covers.
    pub repeat: f32,
    /// The near leaves' colour, `TerrainColor`, and the far ones', `DetailReplacementColor`, with
    /// 128 meaning "unchanged".
    pub near_colour: [f32; 3],
    pub far_colour: [f32; 3],
}

/// The feet of ground one repeat of the near detail map covers on free09 (B117b): the GS dump's
/// `u = x / 24` to the digit, and free09's `DetailMapTilingMultiplier=24`, taken as feet. The
/// repeat where a track has no scene, or its scene no multiplier.
pub const NEAR_DETAIL_REPEAT: f32 = 24.0;

/// The near detail map's repeat in feet by a scene's `DetailMapTilingMultiplier`, or
/// [`NEAR_DETAIL_REPEAT`] when the scene names none (not the mod tracks' 8 of
/// [`crate::terrain::detail_multiplier`]).
fn near_detail_repeat(scene: &str) -> f32 {
    ini::parse(scene)
        .iter()
        .filter(|s| s.name.eq_ignore_ascii_case("Environment"))
        .find_map(|s| s.number("DetailMapTilingMultiplier"))
        .map_or(NEAR_DETAIL_REPEAT, |m| m.trunc().max(1.0))
}

/// A leaf of the ground, 16 samples of 9 feet a side: the unit the original's near and far split
/// goes by (B117b).
pub const NEAR_DETAIL_LEAF: f32 = 144.0;

/// The distance from the eye to a leaf's nearest point under which the leaf gets the detail map
/// (B117b): `9 x 280 x 16 x 4 / 360`, the original's level-of-detail number at its threshold.
pub const NEAR_DETAIL_REACH: f32 = 448.0;

impl NearDetail {
    /// The near detail of a track whose ground is drawn by `terrainusescreenspace.psm`: its colours
    /// and its second texture map, or `<track>_d.pst` where the file names none (free09's names
    /// none), one repeat every `repeat` feet (the scene's `DetailMapTilingMultiplier`). `None`
    /// without the file, or without the map.
    pub fn load(read: impl Fn(&str) -> Option<Vec<u8>>, track: &str, repeat: f32) -> Option<NearDetail> {
        let psm = read("terrainusescreenspace.psm")?;
        let sections = ini::parse(&ini::text(&psm));
        let pass = sections.iter().find(|s| s.get("microProgramName").is_some())?;
        let colour = |key: &str| match pass.numbers(key) {
            Some(v) if v.len() >= 3 => [v[0], v[1], v[2]],
            _ => [128.0; 3],
        };
        let named = pass.get("textureMap_2").map(str::trim).filter(|n| !n.is_empty()).map(str::to_string);
        let name = named.unwrap_or_else(|| format!("{track}_d"));
        let bytes = read(&format!("{name}.pst"))?;
        let texture = crate::replace::parse(&bytes)?;
        let disc = !crate::replace::on() || Texture::parse(&bytes).is_ok_and(|d| crate::replace::key(&d) == crate::replace::key(&texture));
        let levels = if disc { Texture::parse_levels_any(&bytes) } else { Vec::new() };
        Some(NearDetail {
            texture,
            levels,
            repeat,
            near_colour: colour("TerrainColor"),
            far_colour: colour("DetailReplacementColor"),
        })
    }

    /// Whether the ground at (`x`, `y`, `z`) is on a leaf near enough to `eye` for the detail map.
    pub fn is_near(eye: [f32; 3], x: f32, y: f32, z: f32) -> bool {
        let nearest = |e: f32, p: f32| {
            let lo = (p / NEAR_DETAIL_LEAF).floor() * NEAR_DETAIL_LEAF;
            e.clamp(lo, lo + NEAR_DETAIL_LEAF)
        };
        let d = [nearest(eye[0], x) - eye[0], y - eye[1], nearest(eye[2], z) - eye[2]];
        (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt() < NEAR_DETAIL_REACH
    }

    /// The lit paint `c` (0-255) as the ground mesh leaves it at (`x`, `y`, `z`) seen from `eye`:
    /// near, times `TerrainColor` and the map's texel blended over it; far, times
    /// `DetailReplacementColor`. Each step drops its fraction as the GS does ([`gs_round`]).
    pub fn over(&self, c: [f32; 3], eye: [f32; 3], x: f32, y: f32, z: f32) -> [f32; 3] {
        if !NearDetail::is_near(eye, x, y, z) {
            return [0, 1, 2].map(|k| gs_round(c[k] * self.far_colour[k] / 128.0));
        }
        let d = gs_bilinear(&self.texture, x / self.repeat, z / self.repeat, true, true);
        [0, 1, 2].map(|k| {
            let base = gs_round(c[k] * self.near_colour[k] / 128.0);
            gs_round((d[k] as f32 - base) * d[3] as f32 / 128.0) + base
        })
    }

    /// The map as the GPU uploads it: every alpha the GS's own ([`gs_texture`]), with its levels.
    pub fn gs_map(&self) -> (Texture, Vec<Texture>) {
        (gs_texture(&self.texture), self.levels.iter().map(gs_texture).collect())
    }
}

/// The baked light map, assembled, and the part of the world it covers.
pub struct Shadow {
    /// The tiles in the order they are laid out, row by row from the image's top.
    pub tiles: Vec<Texture>,
    pub across: usize,
    /// The world rectangle the whole image covers: x from `x0` to `x1`, z from `z0` to `z1`, with the
    /// image's top row at `z1`.
    pub x0: f32,
    pub x1: f32,
    pub z0: f32,
    pub z1: f32,
}

/// How many of a field's samples the light map leaves out on each side, as a fraction of the field:
/// 64 of 768, fitted on `free09` and `free10` (see the module docs).
const SHADOW_MARGIN: f32 = 64.0 / 768.0;

/// The `ShaderRGBA` alpha of every light-map tile's `.psm` ([`Shadow::strength`]).
const SHADOW_RGBA_ALPHA: f32 = 255.0;

/// [`Splat::filter_loss`] and [`Shadow::filter_loss`] already worked out, by a hash of what they read.
static PASS_LOSSES: std::sync::LazyLock<std::sync::Mutex<std::collections::HashMap<u64, [f32; 4]>>> =
    std::sync::LazyLock::new(Default::default);
static SHADOW_LOSSES: std::sync::LazyLock<std::sync::Mutex<std::collections::HashMap<u64, f32>>> =
    std::sync::LazyLock::new(Default::default);

fn hash_texture(t: &Texture, h: &mut impl std::hash::Hasher) {
    use std::hash::Hash;
    (t.width, t.height).hash(h);
    t.rgba.hash(h);
}

impl Splat {
    /// The ground paint of the track whose archives these are, or `None` if it has no screen-space
    /// terrain (the supercross tracks, which paint their ground from the `.trn`).
    ///
    /// `extent` is the field's size in feet, for where the light map lands.
    pub fn load(archives: &[Res], track: &str, extent: (f32, f32)) -> Option<Splat> {
        let read = |name: &str| archives.iter().find_map(|a| a.read_suffix(name).ok());
        let psm = read("terrainscreenspacemesh.psm")?;
        let mut layers: Vec<String> = Vec::new();
        let mut splat = Splat::parse_with_levels(&ini::text(&psm), |name| {
            layers.push(name.to_string());
            let bytes = read(&format!("{name}.pst"))?;
            let t = crate::replace::parse(&bytes)?;
            // The disc's own smaller levels (B114), where the picture is still the disc's.
            let disc = !crate::replace::on() || Texture::parse(&bytes).is_ok_and(|d| crate::replace::key(&d) == crate::replace::key(&t));
            let levels = if disc { Texture::parse_levels_any(&bytes) } else { Vec::new() };
            Some((t, levels))
        });
        let tiles: Option<Vec<Texture>> = (1..=16)
            .map(|i| Texture::parse(&read(&format!("{track}_shadow_{i:02}.pst"))?).ok())
            .collect();
        splat.shadow = tiles.map(|t| Shadow::assemble(t, 4, extent));
        let scene_text = read(&format!("{track}.scn")).map(|t| ini::text(&t));
        let repeat = scene_text.as_deref().map_or(NEAR_DETAIL_REPEAT, near_detail_repeat);
        splat.near = NearDetail::load(read, track, repeat);
        let scene = scene_text.map(|t| crate::scene::Scene::parse(&t));
        splat.meshes = scene.and_then(|s| GroundMeshes::load(archives, &drawn_meshes(archives, s.ground_meshes, &layers)));
        (!splat.passes.is_empty()).then_some(splat)
    }

    /// The passes a `.psm` lists, with `texture` to load each one's texture by name. A pass whose
    /// texture does not load is dropped, which leaves the ones under it showing.
    pub fn parse(text: &str, mut texture: impl FnMut(&str) -> Option<Texture>) -> Splat {
        Splat::parse_with_levels(text, |name| texture(name).map(|t| (t, Vec::new())))
    }

    /// [`Splat::parse`], `texture` giving each texture with the disc's own smaller levels of it
    /// ([`Texture::parse_levels`], empty for none), which its pass's [`Mip`] reads (B114).
    pub fn parse_with_levels(text: &str, mut texture: impl FnMut(&str) -> Option<(Texture, Vec<Texture>)>) -> Splat {
        let sections = ini::parse(text);
        let mut own: Vec<Vec<Texture>> = Vec::new();
        let mut textures: Vec<Texture> = Vec::new();
        let mut names: Vec<String> = Vec::new();
        let curve = game_sim::camera::CurveTable::build();
        let mut passes = Vec::new();
        for s in &sections {
            let name = s.name.to_ascii_lowercase();
            let Some(n) = name.strip_prefix("shaderpass_") else {
                continue;
            };
            if n.contains('_') {
                continue; // an animator; read below with its pass
            }
            let Some(map) = s.get("TextureMap_1").map(|t| t.to_ascii_lowercase()) else {
                continue;
            };
            let index = match names.iter().position(|m| *m == map) {
                Some(i) => i,
                None => {
                    let Some((t, levels)) = texture(&map) else { continue };
                    textures.push(t);
                    own.push(levels);
                    names.push(map);
                    textures.len() - 1
                }
            };
            let mut scale = [1.0, 1.0];
            let mut angle = 0.0;
            for a in &sections {
                let an = a.name.to_ascii_lowercase();
                let mine = an.strip_prefix(&name).is_some_and(|r| r.starts_with("_animator_"));
                let uv = a.get("Algorithm").is_some_and(|v| v.trim().eq_ignore_ascii_case("UVAnimation"));
                if mine && uv {
                    scale = [a.number("UScale").unwrap_or(1.0), a.number("VScale").unwrap_or(1.0)];
                    // Radians, though the files write 30 and 45 as if degrees (B119): the PC
                    // build's ShaderPassUvAnimator (0x4c8470) keeps `angle` as read and hands it
                    // to sin and cos, and free09's paint strips in a GS dump turn by just that.
                    angle = a.number("Angle").unwrap_or(0.0);
                }
            }
            let rgba = match s.numbers("ShaderRGBA") {
                Some(v) if v.len() >= 4 => [v[0], v[1], v[2], v[3]],
                _ => [128.0; 4],
            };
            let input = |k: &str| s.number(k).unwrap_or(0.0) as u8;
            let blend = (s.number("alphaBlendingOnOff").unwrap_or(0.0) != 0.0).then(|| {
                [input("inputColorA"), input("inputColorB"), input("inputAlphaC"), input("inputColorD")]
            });
            let levels = s.number("MipMap_1").unwrap_or(0.0).max(0.0) as u32;
            let mip = (levels > 0).then(|| Mip::of_levels(&textures[index], &own[index], levels, s.number("K").unwrap_or(0.0)));
            passes.push(Pass {
                texture: index,
                scale,
                turn: {
                    let (cos, sin) = game_sim::atv_plant::coarse(ps2_float::F(angle), &curve);
                    (sin.0, cos.0)
                },
                reads: (true, true),
                mip,
                angle,
                rgba,
                blend,
                fixed: s.number("fixedAlphaValue").unwrap_or(128.0),
            });
        }
        Splat::reads(&mut passes);
        Splat {
            textures,
            passes,
            shadow: None,
            meshes: None,
            near: None,
        }
    }

    /// Which half of each pass's texel the program reads. The colour, where the blend picks the
    /// source's colour (or there is no blend and it replaces the frame's). The alpha, where the
    /// blend scales by the source's alpha — or where the next pass scales by the frame's, which is
    /// this pass's alpha, since every pass writes its source alpha into the frame. The last pass's
    /// alpha goes nowhere: [`Splat::paint`] keeps the colour.
    fn reads(passes: &mut [Pass]) {
        for i in 0..passes.len() {
            let rgb = match passes[i].blend {
                None => true,
                Some([a, b, _, d]) => a == 0 || b == 0 || d == 0,
            };
            let next_reads_mine = passes.get(i + 1).is_some_and(|n| matches!(n.blend, Some([_, _, 1, _])));
            let alpha = matches!(passes[i].blend, Some([_, _, 0, _])) || next_reads_mine;
            passes[i].reads = (rgb, alpha);
        }
    }

    /// The ground's colour at a point of the world, before any light: every pass in order, blended
    /// the GS's way in its own units (alpha 128 = one), then the scene's screen-space meshes over
    /// them ([`GroundMeshes::paint`]).
    pub fn paint(&self, x: f32, z: f32) -> [u8; 3] {
        self.paint_at(x, z, 0.0)
    }

    /// [`Splat::paint`] as the original's camera sees it `depth` feet ahead (V97): each pass read at
    /// its [`Mip`] level there, so far ground is as soft as the original's. A depth of 0 reads every
    /// texture at its full size, as [`Splat::paint`] does.
    pub fn paint_at(&self, x: f32, z: f32, depth: f32) -> [u8; 3] {
        let mut frame = self.passes_frame(x, z, depth);
        if let Some(m) = &self.meshes {
            frame = m.paint(x, z, frame);
        }
        frame.map(|c| c.clamp(0.0, 255.0) as u8)[..3].try_into().unwrap()
    }

    /// [`Splat::paint`] without the screen-space meshes: the passes alone (MD35, what a world draws
    /// per pixel, its baked pages giving back the roads and the light).
    pub fn paint_passes(&self, x: f32, z: f32) -> [u8; 3] {
        self.paint_passes_at(x, z, 0.0)
    }

    /// [`Splat::paint_passes`] at `depth` feet from the original's paint camera, as [`Splat::paint_at`].
    pub fn paint_passes_at(&self, x: f32, z: f32, depth: f32) -> [u8; 3] {
        self.passes_frame(x, z, depth).map(|c| c.clamp(0.0, 255.0) as u8)[..3].try_into().unwrap()
    }

    /// The frame every pass leaves, in the GS's units.
    fn passes_frame(&self, x: f32, z: f32, depth: f32) -> [f32; 4] {
        let mut frame = [0.0f32; 4];
        for p in &self.passes {
            let (s, c) = p.turn;
            let (u, v) = ((x * c + z * s) * p.scale[0], (z * c - x * s) * p.scale[1]);
            let full = &self.textures[p.texture];
            let t = match &p.mip {
                Some(m) if depth > 0.0 => {
                    let texel = 1.0 / (p.scale[0].abs().max(p.scale[1].abs()) * full.width.max(full.height).max(1) as f32);
                    m.sample(full, m.level_through_target(depth, texel), u, v, p.reads.0, p.reads.1)
                }
                _ => gs_bilinear(full, u, v, p.reads.0, p.reads.1),
            };
            // Modulate by the pass's constant colour; the alpha is already the GS's ([`gs_alpha`]).
            let src = [
                t[0] as f32 * p.rgba[0] / 128.0,
                t[1] as f32 * p.rgba[1] / 128.0,
                t[2] as f32 * p.rgba[2] / 128.0,
                (t[3] as f32 * p.rgba[3] / 128.0).min(255.0),
            ]
            .map(gs_round);
            frame = blend(src, frame, p.blend, p.fixed).map(gs_round);
        }
        frame
    }

    /// The baked light at a point, 1 being "as painted"; `None` outside the light map.
    pub fn light(&self, x: f32, z: f32) -> Option<f32> {
        self.shadow.as_ref()?.at(x, z)
    }

    /// Layer `texture` as the GPU uploads it (B114): the picture and the disc's own smaller levels
    /// its pass reads ([`Mip::disc`], empty for none), every alpha the GS's own ([`gs_texture`]).
    pub fn gs_layer(&self, texture: usize) -> (Texture, Vec<Texture>) {
        let levels = self
            .passes
            .iter()
            .filter(|p| p.texture == texture)
            .find_map(|p| p.mip.as_ref().filter(|m| m.disc > 0))
            .map_or_else(Vec::new, |m| m.chain[..m.disc].iter().map(gs_texture).collect());
        (gs_texture(&self.textures[texture]), levels)
    }

    /// How much darker pass `pass`'s texture comes out on average read the GS's way ([`gs_bilinear`],
    /// each step dropping its fraction) than mixed exactly, as a GPU's sampler mixes it, per channel
    /// (B114). The GPU's paint takes this off each read: it cannot drop the fractions inside its
    /// sampler without reading every texel itself. Measured over one repeat of the texture at the
    /// levels the paint reads it at 1, 2 and 4 times [`PAINT_NEAREST`] (the full size for a pass
    /// with no levels). About a level for `free09`'s layers; less for its masks, whose neighbouring
    /// texels are mostly the same.
    pub fn filter_loss(&self, pass: usize) -> [f32; 4] {
        // Each streamed world rebuilds its ground's shader, and with it every pass's loss: worked
        // out once for what it reads.
        use std::hash::{Hash, Hasher};
        let p = &self.passes[pass];
        let mut h = std::collections::hash_map::DefaultHasher::new();
        p.scale.map(f32::to_bits).hash(&mut h);
        if let Some(m) = &p.mip {
            (m.levels, m.bias.to_bits(), m.disc).hash(&mut h);
            m.chain.iter().for_each(|t| hash_texture(t, &mut h));
        }
        hash_texture(&self.textures[p.texture], &mut h);
        let mut losses = PASS_LOSSES.lock().unwrap_or_else(|e| e.into_inner());
        *losses.entry(h.finish()).or_insert_with(|| self.filter_loss_measured(pass))
    }

    fn filter_loss_measured(&self, pass: usize) -> [f32; 4] {
        let p = &self.passes[pass];
        let full = &self.textures[p.texture];
        let texel = 1.0 / (p.scale[0].abs().max(p.scale[1].abs()) * full.width.max(full.height).max(1) as f32);
        let levels: Vec<f32> = match &p.mip {
            Some(m) => [1.0, 2.0, 4.0].iter().map(|k| m.level_through_target(k * PAINT_NEAREST, texel)).collect(),
            None => vec![0.0],
        };
        const N: usize = 4096;
        let mut sum = [0.0f64; 4];
        for &level in &levels {
            for n in 0..N {
                // A two-dimensional Kronecker sequence: every fraction of a texel alike.
                let (u, v) = ((n as f32 * 0.754_877_7).fract(), (n as f32 * 0.569_840_3).fract());
                let (gs, exact) = match &p.mip {
                    Some(m) => {
                        let at = |l: usize| if l == 0 { full } else { &m.chain[l - 1] };
                        let lo = (level.max(0.0) as usize).min(m.chain.len());
                        let f = level - lo as f32;
                        let a = exact_bilinear(at(lo), u, v);
                        let exact = if f > 0.0 && lo < m.chain.len() {
                            let b = exact_bilinear(at(lo + 1), u, v);
                            std::array::from_fn(|k| a[k] + (b[k] - a[k]) * f)
                        } else {
                            a
                        };
                        (m.sample(full, level, u, v, true, true), exact)
                    }
                    None => (gs_bilinear(full, u, v, true, true), exact_bilinear(full, u, v)),
                };
                for k in 0..4 {
                    sum[k] += (exact[k] - gs[k] as f32) as f64;
                }
            }
        }
        sum.map(|s| (s / (N * levels.len()) as f64) as f32)
    }
}

/// The GS's integer step after a modulate or a blend (B113): it shifts the product right by 7, which
/// drops the fraction, so each of the paint's passes loses up to a level. Over free09's eight passes
/// this is 1.2 of the 6.5 points the port's paint was brighter than the original's (R86).
#[inline]
pub fn gs_round(c: f32) -> f32 {
    c.floor()
}

/// One GS blend: `(A - B) * C / 128 + D`, writing the source's alpha into the frame's. Without a
/// blend the source replaces the frame.
#[inline]
pub fn blend(src: [f32; 4], dst: [f32; 4], inputs: Option<[u8; 4]>, fixed: f32) -> [f32; 4] {
    let Some([a, b, c, d]) = inputs else {
        return src;
    };
    let pick = |which: u8, k: usize| match which {
        0 => src[k],
        1 => dst[k],
        _ => 0.0,
    };
    let alpha = match c {
        0 => src[3],
        1 => dst[3],
        _ => fixed,
    };
    let mut out = [0.0; 4];
    for k in 0..3 {
        out[k] = ((pick(a, k) - pick(b, k)) * alpha / 128.0 + pick(d, k)).clamp(0.0, 255.0);
    }
    out[3] = src[3];
    out
}

/// The scene's screen-space meshes the ground is painted with: all of them but those that lay one of
/// the program's `layers` again ([`crate::ground_mesh::repeats_a_layer`]), each model asked once.
fn drawn_meshes(archives: &[Res], placements: Vec<crate::scene::Placement>, layers: &[String]) -> Vec<crate::scene::Placement> {
    let mut asked: Vec<(String, bool)> = Vec::new();
    placements
        .into_iter()
        .filter(|p| {
            let key = p.model.to_ascii_lowercase();
            let repeats = match asked.iter().find(|(m, _)| *m == key) {
                Some(&(_, r)) => r,
                None => {
                    let r = crate::ground_mesh::repeats_a_layer(archives, &key, layers);
                    asked.push((key, r));
                    r
                }
            };
            !repeats
        })
        .collect()
}

impl Shadow {
    /// Lay `tiles` out `across` to a row, over the middle of a field `extent` feet in size.
    ///
    /// A row stored right to left is put back: for each row, both orders are tried against the
    /// bottom edge of the row above, and the one whose seam is smoother wins.
    pub fn assemble(mut tiles: Vec<Texture>, across: usize, extent: (f32, f32)) -> Shadow {
        let rows = tiles.len() / across.max(1);
        for r in 1..rows {
            let seam = |tiles: &[Texture]| -> f64 {
                let mut cost = 0.0;
                for c in 0..across {
                    let (up, down) = (&tiles[(r - 1) * across + c], &tiles[r * across + c]);
                    let w = up.width.min(down.width);
                    for x in 0..w {
                        let a = up.rgba[4 * ((up.height - 1) * up.width + x)] as f64;
                        let b = down.rgba[4 * x] as f64;
                        cost += (a - b).abs();
                    }
                }
                cost
            };
            let kept = seam(&tiles);
            tiles[r * across..(r + 1) * across].reverse();
            if seam(&tiles) >= kept {
                tiles[r * across..(r + 1) * across].reverse();
            }
        }
        let (mx, mz) = (extent.0 * SHADOW_MARGIN, extent.1 * SHADOW_MARGIN);
        Shadow {
            tiles,
            across,
            x0: mx,
            x1: extent.0 - mx,
            z0: mz,
            z1: extent.1 - mz,
        }
    }

    /// What a light-map texel multiplies the paint by, times 128 (B114): every `<track>_shadow_NN.psm`
    /// on the disc (176 of them) is one pass, "multiply frame buffer by source alpha", `(Cd - 0) * As
    /// + 0`, with a `ShaderRGBA` alpha of 255. So the GS takes the tile's alpha ([`gs_alpha`]) times
    /// 255, shifted right by 7. The tile's grey, which the port read until B114, is about the same
    /// number, but 0.3% higher on `free09`.
    pub fn strength(a: u8) -> u8 {
        gs_round(gs_alpha(a) as f32 * SHADOW_RGBA_ALPHA / 128.0).min(255.0) as u8
    }

    /// The light at a point of the world, as a multiplier: [`Shadow::strength`] over 128.
    pub fn at(&self, x: f32, z: f32) -> Option<f32> {
        let u = (x - self.x0) / (self.x1 - self.x0);
        let v = (self.z1 - z) / (self.z1 - self.z0);
        if !(0.0..1.0).contains(&u) || !(0.0..1.0).contains(&v) {
            return None;
        }
        let rows = self.tiles.len() / self.across;
        let (fu, fv) = (u * self.across as f32, v * rows as f32);
        let tile = &self.tiles[fv as usize * self.across + fu as usize];
        // Both are at least 0 here, where the fraction is what is left above the floor.
        let (fu, fv) = (fu - crate::pst::floor(fu), fv - crate::pst::floor(fv));
        // Read the GS's way, as every texture of the paint is (B114). The texel's alpha is already
        // the GS's, so it is not halved again.
        let a = gs_bilinear(tile, fu, fv, false, true)[3];
        Some(gs_round(a as f32 * SHADOW_RGBA_ALPHA / 128.0).min(255.0) / 128.0)
    }

    /// How much lower [`Shadow::at`] comes out on average, times 128, than a GPU's sampler mixing
    /// each texel's [`Shadow::strength`] (B114, [`Splat::filter_loss`]): over every tile.
    pub fn filter_loss(&self) -> f32 {
        use std::hash::Hasher;
        let mut h = std::collections::hash_map::DefaultHasher::new();
        self.tiles.iter().for_each(|t| hash_texture(t, &mut h));
        let mut losses = SHADOW_LOSSES.lock().unwrap_or_else(|e| e.into_inner());
        *losses.entry(h.finish()).or_insert_with(|| self.filter_loss_measured())
    }

    fn filter_loss_measured(&self) -> f32 {
        const N: usize = 1024;
        let mut sum = 0.0f64;
        for tile in &self.tiles {
            let strengths = Texture {
                width: tile.width,
                height: tile.height,
                // `exact_bilinear` reads the alpha through `gs_alpha`: keep the strength in the grey.
                rgba: tile.rgba.chunks_exact(4).flat_map(|p| [Shadow::strength(p[3]), 0, 0, 0]).collect(),
            };
            for n in 0..N {
                let (u, v) = ((n as f32 * 0.754_877_7).fract(), (n as f32 * 0.569_840_3).fract());
                let a = gs_bilinear(tile, u, v, false, true)[3];
                let gs = gs_round(a as f32 * SHADOW_RGBA_ALPHA / 128.0).min(255.0);
                sum += (exact_bilinear(&strengths, u, v)[0] - gs) as f64;
            }
        }
        (sum / (N * self.tiles.len().max(1)) as f64) as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flat(rgba: [u8; 4]) -> Texture {
        Texture {
            width: 2,
            height: 2,
            rgba: rgba.repeat(4),
        }
    }

    const PSM: &str = "[General]\n\
        TotalShaderPasses = 3\n\
        [ShaderPass_1]\n\
        TextureMap_1 = Grass\n\
        alphaBlendingOnOff = 0\n\
        [ShaderPass_1_Animator_1]\n\
        Algorithm = UVAnimation\n\
        UScale = -0.01\n\
        VScale = 0.01\n\
        Angle = 30\n\
        [ShaderPass_2]\n\
        TextureMap_1 = Sand_Mask\n\
        inputColorA = 2\ninputColorB = 2\ninputAlphaC = 0\ninputColorD = 1\n\
        alphaBlendingOnOff = 1\n\
        [ShaderPass_3]\n\
        TextureMap_1 = Sand\n\
        inputColorA = 0\ninputColorB = 1\ninputAlphaC = 1\ninputColorD = 1\n\
        alphaBlendingOnOff = 1\n\
        [ShaderPass_4]\n\
        TextureMap_1 = Detail\n\
        ShaderRGBA = 128.0, 128.0, 128.0, 255\n\
        inputColorA = 1\ninputColorB = 2\ninputAlphaC = 0\ninputColorD = 2\n\
        alphaBlendingOnOff = 1\n";

    fn layers(name: &str) -> Option<Texture> {
        match name {
            "grass" => Some(flat([200, 0, 0, 255])),
            // A mask the `.pst` decoder has doubled: 128 here is 64 to the GS, a half.
            "sand_mask" => Some(flat([0, 0, 0, 128])),
            "sand" => Some(flat([0, 0, 200, 255])),
            // 192 decoded, 96 to the GS, 96 * 255 / 128 = 191.25 after the pass's constant: x1.494.
            "detail" => Some(flat([0, 0, 0, 192])),
            _ => None,
        }
    }

    #[test]
    fn the_terrain_program_is_read_pass_by_pass() {
        let s = Splat::parse(PSM, layers);
        assert_eq!(s.passes.len(), 4);
        assert_eq!(s.passes[0].blend, None);
        assert_eq!(s.passes[0].scale, [-0.01, 0.01]);
        assert_eq!(s.passes[0].angle, 30.0, "the Angle is read as radians, as the original does (B119)");
        assert_eq!(s.passes[1].blend, Some([2, 2, 0, 1]));
        assert_eq!(s.passes[3].rgba[3], 255.0);
    }

    #[test]
    fn a_layer_shows_through_its_mask_and_the_detail_multiplies() {
        let s = Splat::parse(PSM, layers);
        // Worked by hand. Grass: (200, 0, 0). The mask leaves the colour and sets the frame's alpha
        // to 64. Sand blends (0 - 200) * 64 / 128 + 200 = 100 red, (200 - 0) * 64 / 128 + 0 = 100
        // blue. The detail multiplies by 96 * 255 / 128 / 128 = 1.494: 149.4 -> 149.
        assert_eq!(s.paint(10.0, 20.0), [149, 0, 149]);
    }

    #[test]
    fn each_pass_drops_its_fraction_as_the_gs_does() {
        // B113. Grass red 201 under a half mask: (0 - 201) * 64 / 128 + 201 = 100.5, which the GS
        // keeps as 100; the detail then makes 100 * 191 / 128 = 149.2 -> 149. Kept as floats it
        // would be 100.5 * 191.25 / 128 = 150.2 -> 150.
        let s = Splat::parse(PSM, |n| match n {
            "grass" => Some(flat([201, 0, 0, 255])),
            _ => layers(n),
        });
        assert_eq!(s.paint(10.0, 20.0)[0], 149);
    }

    #[test]
    fn a_pass_whose_texture_is_missing_is_dropped() {
        let s = Splat::parse(PSM, |n| (n != "sand").then(|| layers(n)).flatten());
        assert_eq!(s.passes.len(), 3);
        // Grass, the mask, then the detail straight over it: 200 * 1.494.
        assert_eq!(s.paint(0.0, 0.0), [255, 0, 0]);
    }

    #[test]
    fn a_light_map_row_stored_backwards_is_turned_round() {
        // Two rows of two: the top row grey 10 then 200; the bottom row should continue it but is
        // stored right to left.
        let tiles = vec![flat([10, 10, 10, 128]), flat([200, 200, 200, 255]), flat([200; 4]), flat([10; 4])];
        let s = Shadow::assemble(tiles, 2, (1200.0, 1200.0));
        assert_eq!(s.tiles[2].rgba[0], 10);
        assert_eq!(s.tiles[3].rgba[0], 200);
        // Margins of 64/768 of the field, the image's top at the far z.
        assert_eq!((s.x0, s.x1), (100.0, 1100.0));
        // The light is the alpha's (B114): raw 64, times 255 >> 7, is 127.
        assert_eq!(s.at(150.0, 1050.0), Some(127.0 / 128.0));
        assert_eq!(s.at(50.0, 600.0), None);
    }

    #[test]
    fn the_light_map_multiplies_by_its_alpha_as_the_gs_does() {
        // B114: every shadow tile's .psm is (Cd - 0) * As + 0 with ShaderRGBA alpha 255. Raw alpha
        // 68 (decoded 136): 68 * 255 >> 7 = 135, not the 136 the decoded byte or the grey says.
        assert_eq!(Shadow::strength(136), 135);
        assert_eq!(Shadow::strength(255), 255);
        assert_eq!(Shadow::strength(0), 0);
        let s = Shadow { tiles: vec![flat([136, 136, 136, 136])], across: 1, x0: 0.0, x1: 10.0, z0: 0.0, z1: 10.0 };
        assert_eq!(s.at(5.0, 5.0), Some(135.0 / 128.0));
        // A flat tile loses nothing to the filter's rounding.
        assert_eq!(s.filter_loss(), 0.0);
        // A tile of stripes does: the GS rounds each mix down, so it reads lower on average, by
        // less than one level.
        let stripes = Texture { width: 2, height: 2, rgba: vec![0, 0, 0, 0, 0, 0, 0, 255, 0, 0, 0, 0, 0, 0, 0, 255] };
        let loss = Shadow { tiles: vec![stripes], ..s }.filter_loss();
        assert!(loss > 0.0 && loss < 1.0, "{loss}");
    }

    #[test]
    fn the_decoders_doubled_alpha_halves_back_exactly() {
        // B114: the .pst decoder doubles a raw alpha and clamps at 255, so raw 128 reads 255.
        for raw in 0..=128u16 {
            let decoded = (raw * 2).min(255) as u8;
            assert_eq!(gs_alpha(decoded) as u16, raw);
        }
    }

    #[test]
    fn bilinear_reads_round_down_as_the_gs_does() {
        // B114: two texels 0 and 255 across, read a quarter of the way: 255 * 4 / 16 = 63.75, which
        // the GS keeps as 63 where a float mix would round to 64.
        let t = Texture { width: 2, height: 1, rgba: vec![0, 0, 0, 0, 255, 255, 255, 255] };
        let u = (0.5 + 0.25) / 2.0;
        // The alpha is the GS's 0..128: 128 * 4 / 16 is 32 exactly.
        assert_eq!(gs_bilinear(&t, u, 0.5, true, true), [63, 63, 63, 32]);
        assert!((exact_bilinear(&t, u, 0.5)[0] - 63.75).abs() < 1e-4);
    }

    #[test]
    fn a_mip_chain_takes_the_discs_own_levels_first() {
        // B114: the disc's own level, darker than a box halving, is used; past it, box halvings.
        let full = Texture { width: 4, height: 4, rgba: [200, 200, 200, 255].repeat(16) };
        let own = Texture { width: 2, height: 2, rgba: [100, 100, 100, 255].repeat(4) };
        let m = Mip::of_levels(&full, &[own.clone()], 3, 0.0);
        assert_eq!(m.disc, 1);
        assert_eq!(m.chain[0].rgba, own.rgba);
        assert_eq!(m.chain[1].rgba[0], 100);
        // A level that does not halve is not the chain's.
        let wrong = Texture { width: 1, height: 1, rgba: vec![0, 0, 0, 255] };
        assert_eq!(Mip::of_levels(&full, &[wrong], 3, 0.0).disc, 0);
    }

    #[test]
    fn each_pass_turns_by_the_tables_entry_below_its_angle() {
        // B123 (R88): the original takes a pass's cos and sin of `Angle` off its 6000-entry table,
        // the entry at or below the angle, uncorrected; a mask's Angle 0 turns too (-0.524 mrad).
        let psm = "[General]\n\
            TotalShaderPasses = 3\n\
            [ShaderPass_1]\nTextureMap_1 = Grass\n\
            [ShaderPass_1_Animator_1]\nAlgorithm = UVAnimation\nAngle = 30\n\
            [ShaderPass_2]\nTextureMap_1 = Sand\n\
            [ShaderPass_2_Animator_1]\nAlgorithm = UVAnimation\nAngle = 45\n\
            [ShaderPass_3]\nTextureMap_1 = Sand_Mask\n";
        let s = Splat::parse(psm, layers);
        let curve = game_sim::camera::CurveTable::build();
        for (pass, angle, mrad) in [(0, 30.0, 0.644), (1, 45.0, 0.181), (2, 0.0, 0.524)] {
            let (cos, sin) = game_sim::atv_plant::coarse(ps2_float::F(angle), &curve);
            assert_eq!(s.passes[pass].angle, angle);
            assert_eq!(s.passes[pass].turn, (sin.0, cos.0), "Angle {angle}");
            // The table's turn trails the exact one by R88's measured amount.
            let exact = (angle as f64 + std::f64::consts::PI).rem_euclid(std::f64::consts::TAU) - std::f64::consts::PI;
            let behind = (exact - (sin.0 as f64).atan2(cos.0 as f64)) * 1000.0;
            assert!((behind - mrad).abs() < 0.002, "Angle {angle}: {behind} mrad behind, R88 says {mrad}");
        }
    }

    /// B117b: a leaf under 448 feet from the eye gets the detail map blended over the paint, the
    /// GS's way; a farther one is times `DetailReplacementColor` and has no detail.
    #[test]
    fn near_leaves_get_the_detail_map_and_far_ones_the_replacement_colour() {
        // A grey of 19 at alpha 9 (decoded, doubled: 18): free09_d's mean texel.
        let near = NearDetail {
            texture: flat([19, 19, 19, 18]),
            levels: Vec::new(),
            repeat: NEAR_DETAIL_REPEAT,
            near_colour: [128.0; 3],
            far_colour: [116.0; 3],
        };
        let eye = [100.0, 50.0, 100.0];
        // On the eye's own leaf: 80 + floor((19 - 80) * 9 / 128) = 80 - 5.
        assert_eq!(near.over([80.0; 3], eye, 110.0, 0.0, 120.0), [75.0; 3]);
        // The leaf from 432 to 576 feet is near all across, by its nearest edge; the next is not.
        assert!(NearDetail::is_near([0.0, 0.0, 10.0], 440.0, 0.0, 10.0));
        assert!(NearDetail::is_near([0.0, 0.0, 10.0], 570.0, 0.0, 10.0));
        assert!(!NearDetail::is_near([0.0, 0.0, 10.0], 580.0, 0.0, 10.0));
        // Far: 80 x 116 / 128 = 72.5, dropped to 72.
        assert_eq!(near.over([80.0; 3], [0.0, 0.0, 10.0], 600.0, 0.0, 10.0), [72.0; 3]);
        // The eye's height counts: straight under an eye 500 feet up is far.
        assert!(!NearDetail::is_near([10.0, 500.0, 10.0], 10.0, 0.0, 10.0));
    }

    /// B117b: free09's ground names no second map, so its near detail is `free09_d.pst` (the GS
    /// dump's upload at TBP 15010, matched by palette and texels), mean alpha 0.0715 in the GS's
    /// units, at `TerrainColor` 128 and `DetailReplacementColor` 116.
    #[test]
    fn free09s_near_detail_is_its_d_map() {
        let Ok(mut disc) = crate::disc::Disc::open_configured() else {
            println!("SKIPPED: no disc");
            return;
        };
        let Some(member) = disc.entries().iter().find(|e| e.name.to_ascii_lowercase().ends_with("\\free09.res")).map(|e| e.name.clone()) else {
            println!("SKIPPED: no free09 on this disc");
            return;
        };
        let res = disc.res(&member).expect("free09.res");
        let near = NearDetail::load(|n| res.read_suffix(n).ok(), "free09", NEAR_DETAIL_REPEAT).expect("free09's near detail");
        let scene = ini::text(&res.read_suffix("free09.scn").expect("free09's scene"));
        assert_eq!(near_detail_repeat(&scene), NEAR_DETAIL_REPEAT, "the dump's 24-foot repeat");
        assert_eq!(near_detail_repeat("[Environment]\nDetailMapTilingMultiplier=16\n"), 16.0);
        assert_eq!(near_detail_repeat("[Environment]\n"), NEAR_DETAIL_REPEAT, "no multiplier: 24 feet, not the mod tracks' 8");
        assert_eq!((near.near_colour, near.far_colour), ([128.0; 3], [116.0; 3]));
        assert_eq!((near.texture.width, near.texture.height), (256, 256));
        let (gs, _) = near.gs_map();
        let alpha = gs.rgba.chunks(4).map(|p| p[3] as f64).sum::<f64>() / (256.0 * 256.0) / 128.0;
        assert!((alpha - 0.0715).abs() < 0.0005, "mean alpha {alpha}");
    }
}

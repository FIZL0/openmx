//! The GPU renderer (P44): the world [`crate::raster`] draws, drawn through wgpu.
//!
//! The software rasteriser fills every pixel on one CPU thread, and at 1080p that is over half a
//! second a frame. This draws the same things — the sky, the ground and its paint, every prop the
//! scene places, the bikes and the riders — with the work where a GPU wants it:
//!
//! * **Everything is uploaded once.** A model's strips become one vertex buffer the first time it is
//!   drawn, sorted by level of detail and material, and a texture becomes a GPU texture (with a mip
//!   chain, built here) the first time a material asks for it. Neither crosses the bus again.
//! * **Skinning is on the GPU.** Every vertex of a `.psg` hangs off one node, so a pose is only the
//!   node matrices: the vertex shader reads its node's matrix out of a palette texture. A prop's
//!   palette is its bind pose, written once; a body's or a chassis' is the frame's pose — a hundred
//!   matrices a rider, rather than every triangle re-made on the CPU (`skin::skin`).
//! * **Draws are batched and culled.** Each view's props are culled against its frustum and its reach
//!   (the fog's end, or none: [`Graphics`]), and the ones under a pixel across are dropped. The rest
//!   are gathered by model and level of detail, the disc's own test choosing it ([`Model::group_for`]),
//!   and drawn with one call per material for every copy.
//! * **The ground has levels of detail** (V32). It is uploaded once as square chunks of corners, and
//!   each view draws each chunk it sees at the coarsest level whose height error is under a pixel,
//!   stitched to its neighbours ([`crate::terrain::lod_indices`]), in one draw.
//! * **Depth is reversed** (V32): 1 at the near plane and 0 at the far one, so a float depth buffer
//!   keeps its precision out to the far side of a whole map and the ruts and shadows laid on the
//!   ground do not fight it there.
//! * **One pass for every view.** A split screen's views (V22) are viewports of one render pass, each
//!   with its own camera.
//!
//! The light, fog, cut-out and blends are [`crate::world`]'s: the sun and ambient on the normal times
//! the vertex colour, a fog factor from the eye per vertex, a material's alpha test and its alpha or
//! additive blend. Where this differs from the rasteriser it is on purpose and by eye (AGENT.md:
//! rendering is ours, never 1:1): textures are filtered and mip-mapped rather than nearest, the ground
//! is drawn out to the fog rather than to a radius round the rider, opaque materials are drawn before
//! translucent ones, and the sky is filtered.
//!
//! It asks for WebGL2's limits and keeps to what WebGL2 has — uniform buffers, textures, no storage
//! buffers, no compute, no instance offsets — so the same code can draw in a browser through WebGPU
//! or WebGL2.
//!
//! The original's HUD is drawn as sprites ([`Sprite`], V30): quads cut from pictures uploaded once.
//! The debug HUD and the menus are still drawn by the CPU into frames ([`crate::raster::Frame`]) and
//! laid over the picture as an overlay ([`Patch`]).
//!
//! The views can be drawn at a fraction of the frame's size and stretched over it
//! ([`Renderer::render_scale`], V30), with the sprites and the overlay laid on at full size.

pub use wgpu;

mod scale;
mod timer;
pub use timer::Misses as GpuMisses;
mod parts;
pub use parts::{CYCLE_FILE as PARTS_CYCLE_FILE, PartCount, PartCounts, PartsCycle, PartsOff};
mod sprite;
mod ground_mesh;
pub use scale::{AutoScale, MIN_SCALE};
pub use sprite::{Shape, Sprite, bleed_out, clamp_of};

use crate::mat::{M4, V3, v3};
use crate::psg::Model;
use crate::pst::Texture;
use crate::scene::{Scene, Shading};
use crate::sky::Sky;
use crate::splat::Splat;
use crate::ground_tree::{GroundTree, Look, Pick, TreeChunk};
use crate::terrain::{Packed, Pages, WorldPaint, lod_errors, lod_hole_errors, lod_indices, lod_indices_holed, lod_level, lod_levels};
use crate::world::{Assets, Camera, Fog, Graphics, Lighting, Surface};
use bytemuck::{Pod, Zeroable};
#[cfg(not(target_arch = "wasm32"))]
use std::time::Instant;
#[cfg(target_arch = "wasm32")]
use web_time::Instant;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use wgpu::util::DeviceExt;

mod sprites;
pub use sprites::Sprite as Particle;

mod glows;
mod shadows;
mod texture_frames;

/// The format of the depth buffer.
const DEPTH: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
/// The format an offscreen frame is drawn in: plain bytes, as the rasteriser's are.
pub const OFFSCREEN: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
/// The most a texture is filtered anisotropically (MD31, V83): wgpu's most, and the Texture
/// Filtering setting's top choice.
pub const ANISOTROPY_MAX: u16 = 16;

/// How many pixels a chunk of ground's height may be out by, at the level of detail it is drawn at.
const GROUND_PIXELS: f32 = 0.75;

/// The side, in chunks, of a block of the ground that is written as one part ([`Renderer::ground_for`]):
/// a change of level near the rider writes that block's indices again, not the whole piece's (V65: a
/// national's piece, rewritten whole, was over a million indices a frame).
const GROUND_BLOCK: u32 = 8;
/// How few pixels across a prop may be before it is not drawn at all: less than one can show.
const PROP_PIXELS: f32 = 0.5;

/// The biggest side, in texels, a model's texture is uploaded at from now on, 0 for no cap (P223,
/// opentennis's B538: 512 on a phone, whose memory a texture pack's 2048s fill). Set before the
/// textures load; the disc's own are at most this already. Models' alone ([`upload_model_mips`]):
/// a sprite's picture is read by its texels, and a font page halved showed other glyphs' pieces.
pub static TEXTURE_CAP: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// Whether a world's ground is held lean on the GPU from now on (P301a, a phone): its page arrays'
/// layers no bigger than [`LEAN_PAGE`] a side, its detail maps no bigger than [`LEAN_DETAIL`], and
/// its vertex pages no bigger than [`LEAN_VERTEX_PAGE`] bytes, so a grow copies and wastes no more
/// than that. Set before the world loads. An iPhone 15 Pro was closed in a world ride at a 5.2 GiB
/// footprint, the GPU's memory counted in it; on the desktop the pages' pool was 301-384 MB, the
/// detail array 97 MB (world_ultra) and the vertex pages up to 238 MB of a world ride's GPU memory.
pub static WORLD_LEAN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// A lean world's biggest page side (P301a): the disc maps' baked pages' size, half a mod map's 256.
pub const LEAN_PAGE: u32 = 128;
/// A lean world's biggest detail map side (P301a): half the 512 a mod map brings.
pub const LEAN_DETAIL: u32 = 256;
/// A lean world's biggest vertex page (P301a).
pub const LEAN_VERTEX_PAGE: u64 = 32 << 20;

fn world_lean() -> bool {
    WORLD_LEAN.load(std::sync::atomic::Ordering::Relaxed)
}

/// `(w, h)` halved till neither side is over `cap` (0 for none), as a mip level of it is.
pub fn capped_size((w, h): (u32, u32), cap: u32) -> (u32, u32) {
    let (mut w, mut h) = (w.max(1), h.max(1));
    while cap > 0 && w.max(h) > cap {
        (w, h) = ((w / 2).max(1), (h / 2).max(1));
    }
    (w, h)
}

/// How much an actor's bounding sphere is grown by before it is culled against a view (P223): a
/// posed rider reaches past the bind pose's sphere, an arm or a leg thrown out in a wreck.
const ACTOR_CULL_GROWTH: f32 = 1.5;
/// **The sphere an actor is culled by** (P223's cull; the user, 2026-10-29: "on mobile my ragdoll is
/// disappearing after a bit on ground"): its model's bind sphere round `at`'s origin, unless it is
/// posed, and then round every posed node, each node's origin reaching the model's radius.
///
/// A posed actor's `at` need not be anywhere near what it draws: the wreck ragdoll's body is drawn
/// with the tumbling bike's `at` and a palette that carries each bone to where it lies (openmx's
/// `Shown::of`), so a body thrown 25–40 ft from the bike was culled with the bike's
/// sphere whenever the wreck camera, which frames the body, left the bike out of view — on every
/// preset alike (High at 1280×720 and Phone at 852×393 lost it on the same 47 of the run's frames).
pub fn actor_sphere(at: &M4, pose: &[M4], radius: f32) -> (V3, f32) {
    let row = |m: &M4, r: usize| v3(m.0[r][0], m.0[r][1], m.0[r][2]);
    let scale = |m: &M4| row(m, 0).len().max(row(m, 1).len()).max(row(m, 2).len());
    if pose.is_empty() {
        return (row(at, 3), radius * scale(at));
    }
    let (mut lo, mut hi) = (v3(f32::MAX, f32::MAX, f32::MAX), v3(f32::MIN, f32::MIN, f32::MIN));
    let mut reach = 0.0f32;
    for node in pose {
        let m = node.mul(*at);
        let o = row(&m, 3);
        lo = v3(lo.x.min(o.x), lo.y.min(o.y), lo.z.min(o.z));
        hi = v3(hi.x.max(o.x), hi.y.max(o.y), hi.z.max(o.z));
        reach = reach.max(radius * scale(&m));
    }
    let centre = lo.add(hi).scale(0.5);
    let r = hi.sub(lo).len() * 0.5 + reach;
    if centre.x.is_finite() && centre.y.is_finite() && centre.z.is_finite() && r.is_finite() {
        (centre, r)
    } else {
        (row(at, 3), radius * scale(at))
    }
}

/// Node matrices a palette row holds (four texels each).
const PALETTE_ROW: u32 = 256;
/// A view's uniforms, padded to the alignment a dynamic offset needs.
const VIEW_STRIDE: u64 = 1024;
/// Where a wrapped world's copies' ground views start among a ground's views (MD43): past any real
/// view's.
const COPY_GROUND: usize = 16;

/// A vertex of a model as its `.psg` strip has it: in its node's space, and which node that is.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct MeshVertex {
    pos: [f32; 3],
    normal: [f32; 3],
    uv: [f32; 2],
    color: [u8; 4],
    node: u32,
}

/// A vertex of the ground: where it is in the world, and the stored normal.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Debug, Default, PartialEq)]
pub struct GroundVertex {
    pub pos: [f32; 3],
    pub normal: [f32; 3],
}

/// One drawn copy of a model: where it stands, where its palette starts and how long it is, and the
/// share of its pixels it draws ([`crate::eco::covers`]; 1 for all of them).
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct InstanceRaw {
    m: [[f32; 4]; 4],
    palette: [u32; 2],
    cover: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct ViewUniform {
    vp: [[f32; 4]; 4],
    eye: [f32; 4],
    sun: [f32; 4],
    sun_color: [f32; 4],
    ambient: [f32; 4],
    fog_color: [f32; 4],
    /// near, far, whether there is a sky, the most fog anything gets ([`Fog`]).
    fog: [f32; 4],
    /// The sky's ray: forward, and the view's right and up scaled by its half extents.
    forward: [f32; 4],
    right: [f32; 4],
    up: [f32; 4],
    /// Where the view's coordinates start (MD15): the camera's eye. Everything is drawn relative to
    /// it, so a world 116,000 feet across does not jitter where it is drawn far from the origin.
    origin: [f32; 4],
    /// The sun's shadows (V108, [`shadows`]): the mode (0 none, 1 the original's, 2 ours), how many
    /// maps the view reads and the first, and how far ours reach; the original's tint, or the light
    /// maps' levels for ours; and each map's filtering and matrix.
    sun_maps: [f32; 4],
    sun_tint: [f32; 4],
    sun_layer: [[f32; 4]; shadows::MAPS],
    sun_m: [[[f32; 4]; 4]; shadows::MAPS],
    /// The baked world map's ([`crate::shadow::Shadows::All`]): whether it is read, its bias
    /// and texel, and its matrix.
    sun_world: [f32; 4],
    sun_world_m: [[f32; 4]; 4],
}

/// [`MaterialUniform::coverage`]'s bit for an additive material.
const ADDITIVE: u32 = 2;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct MaterialUniform {
    constant: [f32; 4],
    cutoff: f32,
    shading: u32,
    /// 1 for [`Surface::keep_coverage`]: the texture's levels keep the coverage (V58), and the
    /// shader reads two of them dithered (V85). Bit 2 for an additive material: the shader weighs
    /// its colour by the texel's alpha itself (V127), so that a see-through copy's blend constant
    /// weighs that again rather than in its place.
    coverage: u32,
    /// Texels at or over this alpha are not drawn: the half of a material whose failing texels are
    /// drawn apart from its passing ones ([`GpuMaterial::rest`]).
    below: f32,
    /// [`lod_uniform`]: the level of its texture the original reads at a depth, which the shader
    /// reads no sharper than (B101a).
    lod: [f32; 4],
}

/// [`MaterialUniform::lod`] of a material's [`TextureLod`]: its levels (0: no floor), `K / 16`,
/// `2^L`, and bit 1 for the nearest level, bit 2 for the level fixed at `K / 16`. A cut-out that keeps
/// its coverage reads its own levels (V58, V85) and takes none.
/// `over` is how many of the texture's largest levels a phone's [`TEXTURE_CAP`] left out
/// ([`upload_model_mips`]): the shader counts the original's level from the full size.
/// `up` is how many times a replaced texture halves to the disc's size ([`Assets::upscaled`], B104):
/// bits 6-9, so the original's level, counted on the disc's size, reads that many levels down.
fn lod_uniform(s: &Surface, over: u32, up: u32) -> [f32; 4] {
    let l = s.lod;
    if !l.reads_levels() || s.keep_coverage {
        return [0.0; 4];
    }
    let flags = l.nearest as u32 | (l.fixed as u32) << 1 | over.min(15) << 2 | up.min(15) << 6;
    [l.levels as f32, l.k as f32 / 16.0, (1u32 << l.l.min(3)) as f32, flags as f32]
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct PlaceUniform {
    /// Where the image's top left lands in the target, and how many target pixels one of its own is.
    origin: [f32; 2],
    scale: f32,
    _pad: f32,
}

/// How a material lays its pixels over the frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Blend {
    Opaque,
    Alpha,
    Add,
}

/// What picks a pipeline for a material.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct PipelineKey {
    blend: Blend,
    depth_write: bool,
    /// Drawn see-through at the pass's blend constant, whatever its own blend ([`Actor::alpha`]).
    ghost: bool,
}

impl PipelineKey {
    /// Its bit among the pipelines drawn with (P377): 12 kinds.
    fn bit(self) -> u32 {
        self.blend as u32 * 4 + u32::from(self.depth_write) * 2 + u32::from(self.ghost)
    }

    /// As a log line names it: `alpha, no depth, ghost`.
    fn name(self) -> String {
        let blend = match self.blend {
            Blend::Opaque => "opaque",
            Blend::Alpha => "alpha",
            Blend::Add => "additive",
        };
        format!("{blend}{}{}", if self.depth_write { "" } else { ", no depth" }, if self.ghost { ", ghost" } else { "" })
    }
}

/// What makes two materials one material on the GPU.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct MaterialKey {
    texture: Option<usize>,
    shading: (u8, [u32; 4]),
    cutoff: u8,
    depth_cutoff: u8,
    pipeline: PipelineKey,
    /// Clamped at the texture's edges along u and v rather than repeated.
    clamp: [bool; 2],
    keep_coverage: bool,
    lod: crate::scene::TextureLod,
}

impl MaterialKey {
    fn of(texture: Option<usize>, s: &Surface) -> MaterialKey {
        let shading = match s.shading {
            Shading::Diffuse => (0, [0; 4]),
            Shading::Prelit => (1, [0; 4]),
            Shading::Constant(c) => (2, c.map(f32::to_bits)),
        };
        let blend = match (s.blend, s.additive) {
            (false, _) => Blend::Opaque,
            (true, false) => Blend::Alpha,
            (true, true) => Blend::Add,
        };
        MaterialKey {
            texture,
            shading,
            cutoff: s.cutoff,
            depth_cutoff: s.depth_cutoff,
            pipeline: PipelineKey {
                blend,
                depth_write: s.depth_write,
                ghost: false,
            },
            clamp: s.clamp,
            keep_coverage: s.keep_coverage,
            lod: s.lod,
        }
    }
}

struct GpuMaterial {
    bind: wgpu::BindGroup,
    pipeline: PipelineKey,
    /// A material whose texels under [`Surface::depth_cutoff`] are drawn without writing depth
    /// (V54): those texels, drawn again after the rest with depth writes off. The draw before only
    /// draws the texels that pass.
    rest: Option<(wgpu::BindGroup, PipelineKey)>,
    /// What its bind groups were made of, to make them again under another anisotropy (V83); `None`
    /// for a dropped material's blank.
    source: Option<MaterialSource>,
    /// What it was made of, to make it again over a reloaded texture (V86).
    surface: Surface,
}

/// A material's texture, its sampler and its uniforms ([`GpuMaterial::rest`]'s second, if any), and
/// the anisotropy its bind groups were made with.
struct MaterialSource {
    view: wgpu::TextureView,
    sampler: SamplerKey,
    solid: wgpu::Buffer,
    rest: Option<wgpu::Buffer>,
    anisotropy: u16,
}

/// A textured sampler (V83): clamped at the texture's edges along u and v rather than repeated, and
/// reading one mip level rather than a mix of two.
type SamplerKey = ([bool; 2], bool);
/// The plain repeating, trilinear one: most materials' and the ground's.
const REPEAT: SamplerKey = ([false; 2], false);
/// Clamped both ways and trilinear: the ground's roads' and ruts' targets (V91), read nearly edge-on
/// down a road as the ground is.
const CLAMPED: SamplerKey = ([true; 2], false);

/// A textured sampler under `anisotropy` (V83). One reading a single mip level is never anisotropic:
/// wgpu filters anisotropically only with every filter linear.
fn texture_sampler(device: &wgpu::Device, (clamp, nearest): SamplerKey, anisotropy: u16) -> wgpu::Sampler {
    let mode = |on: bool| if on { wgpu::AddressMode::ClampToEdge } else { wgpu::AddressMode::Repeat };
    device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("textured"),
        address_mode_u: mode(clamp[0]),
        address_mode_v: mode(clamp[1]),
        address_mode_w: wgpu::AddressMode::Repeat,
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        mipmap_filter: if nearest { wgpu::MipmapFilterMode::Nearest } else { wgpu::MipmapFilterMode::Linear },
        anisotropy_clamp: if nearest { 1 } else { anisotropy },
        ..Default::default()
    })
}

/// A run of one model's vertices in one material.
#[derive(Clone, Copy, Debug)]
struct Range {
    material: usize,
    start: u32,
    count: u32,
    blended: bool,
}

struct GpuModel {
    vertices: wgpu::Buffer,
    /// Per level of detail, its runs, the opaque ones first.
    groups: Vec<Vec<Range>>,
    /// The distances its levels of detail switch at, as the file has them ([`Model::group_for`]).
    group_distance: Vec<f32>,
    /// Where the bind pose's palette starts, and how many nodes it has.
    bind_palette: u32,
    nodes: u32,
    radius: f32,
}

impl GpuModel {
    fn group(&self, g: usize) -> &[Range] {
        match self.groups.get(g) {
            Some(r) => r,
            None => self.groups.last().map_or(&[], |r| r),
        }
    }
}

/// A square patch of the ground, `cells` cells a side: its corners, with a sphere to cull it by.
///
/// Every chunk of a ground is the same size, a power of two, and has all `(cells + 1)²` corners, row
/// by row along `x`; one at the map's edge repeats the edge's corners past it, which makes empty
/// triangles rather than a different shape. The GPU picks how many of them to draw
/// ([`crate::terrain::lod_indices`]).
/// What the ground is painted with ([`Renderer::set_ground_painted`]).
#[derive(Clone, Copy)]
pub enum GroundPaint<'a> {
    /// One dirt colour.
    Bare,
    /// A freeride track's layers and baked light (V25).
    Splat(&'a Splat),
    /// A mod track's own terrain pages and detail map, as MX vs. ATV draws its maps (MD4).
    Pages(&'a Pages),
    /// A world's maps' pages, each over its own cells and blended across the joins (MD9).
    World(&'a WorldPaint),
}

/// A lone track's own ground paint, read from its archives ([`track_paint`]).
#[derive(Default)]
pub struct TrackPaint {
    /// Its splat and baked light (V25): the disc's freeride tracks.
    pub splat: Option<Splat>,
    /// Its terrain's own pages under its detail map (MD4), on a track with no splat: a mod track's,
    /// and the disc's supercross stadiums' and nationals', their `.trn`'s pages and `<track>_d.pst`.
    pub pages: Option<Pages>,
}

impl TrackPaint {
    /// The paint to hand [`Renderer::set_ground_painted`].
    pub fn paint(&self) -> GroundPaint<'_> {
        match (&self.splat, &self.pages) {
            (Some(s), _) => GroundPaint::Splat(s),
            (None, Some(p)) => GroundPaint::Pages(p),
            (None, None) => GroundPaint::Bare,
        }
    }
}

/// What a lone track's ground is painted with: its splat where it has one, else its terrain's pages
/// and detail map, else nothing (the one dirt colour). `track` is the archives' stem (`sx01`), `scn`
/// the scene's text, and the terrain is `leaves` across and along, `spacing` feet a sample and
/// `extent` feet in all.
///
/// P337: the pages were a mod track's only, so a supercross Race on the disc's own stadium, and a
/// national ridden alone, drew one flat colour where the original has its ground (the world's tiles
/// already paged them, MD9).
pub fn track_paint(
    archives: &[crate::disc::Res],
    track: &str,
    scn: &str,
    terrain: &game_sim::track::Terrain,
    spacing: f32,
    leaves: (u32, u32),
    extent: (f32, f32),
) -> TrackPaint {
    if let Some(splat) = Splat::load(archives, track, extent) {
        return TrackPaint { splat: Some(splat), pages: None };
    }
    let detail = Pages::load_detail(&archives[..archives.len().min(1)], track);
    let pages = Pages::of(terrain, spacing, leaves).map(|p| p.with_detail(detail, crate::terrain::detail_multiplier(scn)));
    TrackPaint { splat: None, pages }
}

#[derive(Clone, Debug, Default)]
pub struct GroundChunk {
    pub vertices: Vec<GroundVertex>,
    pub cells: u32,
    /// Which chunk this is, across and along.
    pub at: (u32, u32),
    /// The cells that have no ground, row by row; empty when there are none. A chunk with holes is
    /// always drawn whole.
    pub missing: Vec<bool>,
    pub centre: V3,
    pub radius: f32,
}

/// A piece's chunks with what the renderer works out from them before it can draw them — each
/// chunk's level errors and the piece's hash — worked out on any thread ([`GroundPiece::of`]), so a
/// streamed world's piece costs the drawing thread only its upload (MD28: ~4 ms a piece).
pub struct GroundPiece {
    pub chunks: Vec<GroundChunk>,
    errors: Vec<Vec<f32>>,
    hash: u64,
}

impl GroundPiece {
    pub fn of(chunks: Vec<GroundChunk>) -> GroundPiece {
        let errors = chunks
            .iter()
            .map(|c| {
                let mut e = lod_errors(&c.vertices.iter().map(|v| v.pos[1]).collect::<Vec<f32>>(), c.cells);
                if c.missing.iter().any(|&m| m) && c.vertices.len() > 1 {
                    lod_hole_errors(&mut e, (c.vertices[1].pos[0] - c.vertices[0].pos[0]).abs());
                }
                e
            })
            .collect();
        GroundPiece { hash: chunks_hash(&chunks), errors, chunks }
    }

    /// The piece in parts of at most `most` chunks, in order, each with the whole piece's hash: the
    /// first for [`Renderer::add_ground_piece_of`], the rest for [`Renderer::more_ground_piece`].
    pub fn split(self, most: usize) -> Vec<GroundPiece> {
        let (mut chunks, mut errors, hash) = (self.chunks, self.errors, self.hash);
        let mut parts = Vec::new();
        while chunks.len() > most.max(1) {
            let (rest, rest_errors) = (chunks.split_off(most.max(1)), errors.split_off(most.max(1)));
            parts.push(GroundPiece { chunks, errors, hash });
            (chunks, errors) = (rest, rest_errors);
        }
        parts.push(GroundPiece { chunks, errors, hash });
        parts
    }
}

struct GpuChunk {
    /// Which page of the vertex buffers holds its corners, and where in it they start.
    page: u32,
    base: u32,
    centre: V3,
    radius: f32,
    /// Its height error at each level ([`lod_errors`]).
    errors: Vec<f32>,
    /// A chunk with holes: which cells it lacks, and each level stitched each of the sixteen ways
    /// (`level * 16 + coarser sides`), each made the first time it is drawn that way (a world has
    /// thousands of such chunks, and all sixteen of each were most of its memory, MD17).
    own: Option<(Vec<bool>, Vec<Option<Vec<u32>>>)>,
    /// The piece of ground it came with ([`Renderer::add_ground_piece`]), and where in that piece.
    piece: u32,
    at: (u32, u32),
}

impl GpuChunk {
    /// A chunk of `cells` cells whose corners start at `base` in the vertex buffer.
    fn of(c: &GroundChunk, errors: Vec<f32>, page: u32, base: u32, piece: u32) -> GpuChunk {
        let own = c.missing.iter().any(|&m| m).then(|| (c.missing.clone(), vec![None; 16 * (lod_levels(c.cells) as usize + 1)]));
        GpuChunk { page, base, centre: c.centre, radius: c.radius, errors, own, piece, at: c.at }
    }
}

struct GpuGround {
    /// The chunks' corners, in pages of `per_page` chunks each but the last, which grows: no buffer
    /// can be bigger than the device allows, and a world's ground is (MD17).
    pages: Vec<wgpu::Buffer>,
    per_page: u32,
    /// How many chunks the pages have room for, and which of those places are free: place `p` is
    /// page `p / per_page`.
    capacity: u32,
    free: Vec<u32>,
    /// Each piece's chunks as they were handed over, as one number ([`Renderer::ground_piece_hash`]).
    hashes: HashMap<u32, u64>,
    chunks: Vec<GpuChunk>,
    cells: u32,
    /// Each piece's chunks in a quadtree (V65), with where its run of [`GpuGround::chunks`] starts and
    /// how long it is.
    trees: std::collections::BTreeMap<u32, (usize, usize, GroundTree)>,
    /// Every level's triangles, stitched each of the sixteen ways: `level * 16 + coarser sides`.
    patterns: Vec<Vec<u32>>,
    /// Each view's triangles, as last built, and what they were built from.
    views: Vec<GroundView>,
    /// What its bind group is made of, to make it again under another anisotropy (V83), and the
    /// anisotropy it was made with.
    layout: wgpu::BindGroupLayout,
    shadow: wgpu::TextureView,
    textures: Vec<wgpu::TextureView>,
    anisotropy: u16,
    pipeline: wgpu::RenderPipeline,
    /// [`GpuGround::pipeline`] leaving out the pixels a fading piece does not draw (V92).
    fading: wgpu::RenderPipeline,
    bind: wgpu::BindGroup,
    /// The roads and ruts a freeride scene paints into the ground (V67).
    meshes: Option<ground_mesh::GpuMeshes>,
    /// Without [`GpuGround::meshes`], group 2's empty layout and the empty bind group set there
    /// (P336a): WebKit counts a missing group in a pipeline layout and wants one set for it.
    no_meshes: Option<(wgpu::BindGroupLayout, wgpu::BindGroup)>,
    /// The pieces part shown (V92): how much of each is drawn, 0 to 1, and how fast that changes a
    /// second ([`Renderer::show_ground_piece`]). A piece not here is drawn whole.
    fades: HashMap<u32, (f32, f32)>,
    /// The world's stand-in (V92, [`Renderer::set_ground_stand_in`]), held as piece [`STAND_IN`].
    cover: Option<Cover>,
    /// The shader the pipelines are made of, kept for the stand-in's.
    module: wgpu::ShaderModule,
    /// A world's paint held near the riders (P283): its page arrays' pools and leaf image.
    paged: Option<PagedPaint>,
}

/// A world's page arrays as pools (P283, [`crate::terrain::FarPaint`]): each map held takes a run
/// of layers in its page size's array, its baked pages then its modulate pages, and its leaves in
/// the leaf image say which; a map not held reads its far pages from the far atlas.
struct PagedPaint {
    /// Each page array and its layers' size and mip levels, by [`Packed::array`].
    arrays: Vec<(wgpu::Texture, (u32, u32), u32)>,
    /// Each array's free runs of layers, `(first, count)`, in order.
    free: Vec<Vec<(u32, u32)>>,
    /// Each array's layers.
    capacity: Vec<u32>,
    leaves: wgpu::Texture,
    /// Each map of the world, by its index.
    tiles: Vec<Option<PagedTile>>,
    /// F99: each array made again at resume ([`Renderer::take_back_ground_paint`]), the layers the
    /// ground's draws use of it so far; empty once every array is used whole. The first draw through
    /// a fresh array's layers costs ~0.02 ms of CPU a layer (R72: ~23 ms for 1153), so the ground's
    /// view of it grows by [`WARM_LAYERS`] a frame, and a map past those layers stays on its far
    /// pages till they reach it.
    warm: Vec<u32>,
}

struct PagedTile {
    array: u32,
    /// Its layers: pages, and modulate pages after them.
    layers: u32,
    /// Its leaves: across, along, the leaf image row they start on, and each leaf's page.
    across: u32,
    along: u32,
    row: u32,
    page_of: Vec<Option<u16>>,
    /// Its first far page in the far atlas, if it has far pages.
    far: Option<u32>,
    /// The first of the layers it holds, and whether its leaves read them yet.
    held: Option<u32>,
    shown: bool,
}

impl PagedPaint {
    /// Room for map `tile`'s layers: the first free run that fits, its first layer.
    fn take(&mut self, tile: usize) -> Option<u32> {
        let t = self.tiles.get(tile)?.as_ref()?;
        if let Some(at) = t.held {
            return Some(at);
        }
        let (array, n) = (t.array as usize, t.layers);
        let runs = &mut self.free[array];
        let k = runs.iter().position(|&(_, len)| len >= n)?;
        let at = runs[k].0;
        runs[k] = (at + n, runs[k].1 - n);
        if runs[k].1 == 0 {
            runs.remove(k);
        }
        self.tiles[tile].as_mut().expect("checked").held = Some(at);
        Some(at)
    }

    /// Map `tile`'s layers given back, its leaves on its far pages.
    fn give_back(&mut self, tile: usize) -> bool {
        let Some(t) = self.tiles.get_mut(tile).and_then(Option::as_mut) else { return false };
        let Some(at) = t.held.take() else { return false };
        t.shown = false;
        let (array, n) = (t.array as usize, t.layers);
        let runs = &mut self.free[array];
        let k = runs.partition_point(|&(first, _)| first < at);
        runs.insert(k, (at, n));
        // Joined to the runs either side.
        if k + 1 < runs.len() && runs[k].0 + runs[k].1 == runs[k + 1].0 {
            runs[k].1 += runs[k + 1].1;
            runs.remove(k + 1);
        }
        if k > 0 && runs[k - 1].0 + runs[k - 1].1 == runs[k].0 {
            runs[k - 1].1 += runs[k].1;
            runs.remove(k);
        }
        true
    }

    /// Map `tile`'s leaves as the leaf image holds them: a leaf's red and green its page's layer + 1
    /// where the map is shown, its blue and alpha its far page + 1; 0 for none.
    /// A map whose layers reach past `warmed` ([`PagedPaint::warm`]) reads its far pages yet.
    fn leaf_texels(t: &PagedTile, warmed: u32) -> Vec<u8> {
        let mut rgba = vec![0u8; (t.across * t.along * 4) as usize];
        let held = t.held.filter(|&at| t.shown && at + t.layers <= warmed);
        for (i, page) in t.page_of.iter().enumerate() {
            let Some(n) = *page else { continue };
            let near = held.map_or(0, |at| at + u32::from(n) + 1);
            let far = t.far.map_or(0, |f| f + u32::from(n) + 1);
            rgba[i * 4..i * 4 + 4].copy_from_slice(&[(near & 0xff) as u8, (near >> 8) as u8, (far & 0xff) as u8, (far >> 8) as u8]);
        }
        rgba
    }

    /// The layers of array `k` the ground's draws use so far ([`PagedPaint::warm`]).
    fn warmed(&self, k: usize) -> u32 {
        self.warm.get(k).copied().unwrap_or(u32::MAX)
    }

    /// The ground's views ([`GpuGround::textures`]) with each array being warmed seen through its
    /// first [`PagedPaint::warmed`] layers (two at least: wgpu's GL makes one a plain 2D texture).
    fn warm_views(&self, textures: &[wgpu::TextureView]) -> Vec<wgpu::TextureView> {
        let mut views = textures.to_vec();
        for (k, (texture, _, _)) in self.arrays.iter().enumerate() {
            let layers = texture.depth_or_array_layers();
            let n = self.warmed(k);
            if n < layers && let Some(v) = views.get_mut(if k == 0 { 0 } else { 2 + k }) {
                *v = texture.create_view(&wgpu::TextureViewDescriptor {
                    dimension: Some(wgpu::TextureViewDimension::D2Array),
                    base_array_layer: 0,
                    array_layer_count: Some(n.max(2).min(layers)),
                    ..Default::default()
                });
            }
        }
        views
    }

    /// [`WARM_LAYERS`] more layers of the arrays being warmed, the first array's first; the maps
    /// those layers now cover read their own pages. False once no array is being warmed.
    fn warm_step(&mut self, queue: &wgpu::Queue, budget: u32) -> bool {
        let mut left = budget;
        let mut grown = Vec::new();
        for k in 0..self.warm.len() {
            let layers = self.arrays[k].0.depth_or_array_layers();
            let was = self.warm[k];
            if was >= layers || left == 0 {
                continue;
            }
            let now = (was + left).min(layers);
            left -= now - was;
            self.warm[k] = now;
            grown.push((k as u32, was, now));
        }
        for i in 0..self.tiles.len() {
            let Some(t) = &self.tiles[i] else { continue };
            let Some(at) = t.held.filter(|_| t.shown) else { continue };
            if grown.iter().any(|&(k, was, now)| k == t.array && at + t.layers > was && at + t.layers <= now) {
                self.write_leaves(queue, i);
            }
        }
        if self.warm.iter().zip(&self.arrays).all(|(&n, a)| n >= a.0.depth_or_array_layers()) {
            self.warm.clear();
        }
        !self.warm.is_empty()
    }

    fn write_leaves(&self, queue: &wgpu::Queue, tile: usize) {
        let Some(Some(t)) = self.tiles.get(tile) else { return };
        if t.across == 0 || t.along == 0 {
            return;
        }
        queue.write_texture(
            wgpu::TexelCopyTextureInfo { texture: &self.leaves, mip_level: 0, origin: wgpu::Origin3d { x: 0, y: t.row, z: 0 }, aspect: wgpu::TextureAspect::All },
            &Self::leaf_texels(t, self.warmed(t.array as usize)),
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(t.across * 4), rows_per_image: Some(t.along) },
            wgpu::Extent3d { width: t.across, height: t.along, depth_or_array_layers: 1 },
        );
    }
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

/// The piece number the world's stand-in is held as (V92, [`Renderer::set_ground_stand_in`]).
pub const STAND_IN: u32 = u32::MAX;

/// The share of a prop's pixels drawn `d` feet from the eye under a fade `[far, band]` (V92).
fn faded_by(fade: Option<[f32; 2]>, d: f32) -> f32 {
    match fade {
        Some([far, band]) if band > 0.0 => ((far - d) / band).clamp(0.0, 1.0),
        Some([far, _]) => if d < far { 1.0 } else { 0.0 },
        None => 1.0,
    }
}

/// How many steps a piece part shown is drawn in: each step another share of an 8x8 screen pattern's
/// pixels ([`faded_ground`]), the stand-in drawing the rest.
const FADE_STEPS: u32 = 64;

/// A whole world's ground at its coarsest (V92): a heightfield of `cells` square cells `step` feet a
/// side from `origin`, each height the ground of the piece owning the place, as one piece of
/// chunks; and each piece's rectangle in world feet, which is where the stand-in gives way to it.
pub struct StandIn {
    pub piece: GroundPiece,
    pub step: f32,
    /// Where its first cell's corner is, `x` and `z`.
    pub origin: [f32; 2],
    pub cells: [u32; 2],
    /// By piece number: `[x0, z0, x1, z1]`.
    pub rects: Vec<(u32, [f32; 4])>,
}

/// The stand-in on the GPU (V92, V93): a texel for each of its cells naming the pieces whose
/// rectangles overlap it, and for each piece its rectangle and how many of the 64 places of the screen
/// pattern it draws. A pixel of the stand-in inside a piece's rectangle draws the places that piece
/// does not; one inside none of them, the places the least drawn of them does not. So the stand-in
/// stops at a shown piece's own edge, not at its cell's, and never pokes up through a shown piece
/// that shares a cell with one not shown yet.
struct Cover {
    bind: wgpu::BindGroup,
    pipeline: wgpu::RenderPipeline,
    /// Each piece's draw, in places of the pattern, by its slot, and the texture they are read from.
    levels: wgpu::Texture,
    shown: Vec<u8>,
    /// Each piece's slot in the pieces' textures, by piece number.
    slots: HashMap<u32, u32>,
    /// Pieces whose draw is to be written again before the next frame.
    dirty: HashSet<u32>,
}

/// How many slots a row of the stand-in's piece textures holds (V93); a texel's list of pieces is
/// read the same, [`COVER_ROW`] entries a row.
const COVER_ROW: u32 = 256;

/// How much of a piece shown `shown` draws, in screen pattern places: none, all, or a step between.
fn fade_level(shown: f32) -> u32 {
    if shown >= 1.0 {
        FADE_STEPS
    } else if shown <= 0.0 {
        0
    } else {
        ((shown * FADE_STEPS as f32).round() as u32).clamp(1, FADE_STEPS - 1)
    }
}

impl GpuGround {
    /// The ground pipelines' group 2 (P336a): the roads and ruts' targets, or the empty group.
    fn group2<'a>(meshes: &'a Option<ground_mesh::GpuMeshes>, no_meshes: &'a Option<(wgpu::BindGroupLayout, wgpu::BindGroup)>) -> &'a wgpu::BindGroupLayout {
        match (meshes, no_meshes) {
            (Some(m), _) => &m.layout,
            (None, Some((layout, _))) => layout,
            (None, None) => unreachable!("a ground has meshes or the empty group"),
        }
    }

    /// How much of piece `piece` is drawn, 0 to 1 (V92): a piece not held, none.
    fn shown(&self, piece: u32) -> f32 {
        if !self.hashes.contains_key(&piece) {
            return 0.0;
        }
        self.fades.get(&piece).map_or(1.0, |f| f.0)
    }

    /// The instance a piece's draw is made with (V92), which its shader reads as how it is shown: 0
    /// for whole, `1..FADE_STEPS` for its share of the screen pattern.
    fn fade_instance(&self, piece: u32) -> u32 {
        match fade_level(self.shown(piece)) {
            FADE_STEPS => 0,
            k => k,
        }
    }

    /// Piece `piece`'s draw changed: its stand-in's texels are written again.
    fn changed(&mut self, piece: u32) {
        if let Some(c) = &mut self.cover {
            c.dirty.insert(piece);
        }
    }

    /// Write the draw of the pieces whose draw changed (V92): each piece's own level, which the
    /// stand-in's shader reads over the piece's rectangle (V93).
    fn write_cover(&mut self, queue: &wgpu::Queue) {
        let Some(c) = &self.cover else { return };
        if c.dirty.is_empty() {
            return;
        }
        let levels: Vec<(u32, u8)> = c.dirty.iter().filter_map(|p| Some((*c.slots.get(p)?, fade_level(self.shown(*p)) as u8))).collect();
        let c = self.cover.as_mut().expect("checked");
        for (slot, level) in levels {
            c.shown[slot as usize] = level;
        }
        c.dirty.clear();
        let rows = c.shown.len() as u32 / COVER_ROW;
        queue.write_texture(
            wgpu::TexelCopyTextureInfo { texture: &c.levels, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
            &c.shown,
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(COVER_ROW), rows_per_image: Some(rows) },
            wgpu::Extent3d { width: COVER_ROW, height: rows, depth_or_array_layers: 1 },
        );
    }

    /// Free piece `piece`'s chunks' places; [`GpuGround::regrid`] after.
    fn forget(&mut self, piece: u32) {
        let corners = (self.cells + 1) * (self.cells + 1);
        let free = &mut self.free;
        self.chunks.retain(|c| {
            if c.piece == piece {
                free.push(c.page * self.per_page + c.base / corners);
            }
            c.piece != piece
        });
        for v in &mut self.views {
            v.parts.retain(|k, _| k.0 != piece);
        }
        self.trees.remove(&piece);
    }

    /// Find each piece's run of chunks again and make the tree of any piece that has none
    /// ([`GpuGround::forget`] and more of a piece take a piece's away). A piece is stitched to itself
    /// and to no other piece.
    fn regrid(&mut self) {
        // Each piece's run, in one walk over the chunks (MD28: a walk for each piece took ~2 ms
        // every time one of a world's pieces came or went).
        let mut runs: Vec<(u32, usize, usize)> = Vec::new();
        for (i, c) in self.chunks.iter().enumerate() {
            match runs.last_mut() {
                Some(r) if r.0 == c.piece => r.2 += 1,
                _ => runs.push((c.piece, i, 1)),
            }
        }
        // By set (V92: a world's stand-ins are thousands of pieces, and a walk of the runs for each
        // was most of a piece's coming).
        let held: std::collections::HashSet<u32> = runs.iter().map(|r| r.0).collect();
        self.trees.retain(|p, _| held.contains(p));
        for (piece, first, count) in runs {
            match self.trees.get_mut(&piece) {
                Some(t) if t.2.len() > 0 => (t.0, t.1) = (first, count),
                _ => {
                    let chunks = &self.chunks[first..first + count];
                    let leaves: Vec<TreeChunk> =
                        chunks.iter().map(|c| TreeChunk { at: c.at, centre: c.centre, radius: c.radius, errors: &c.errors }).collect();
                    self.trees.insert(piece, (first, count, GroundTree::new(&leaves)));
                }
            }
        }
    }
}

/// Ground chunks as one number ([`Renderer::ground_piece_hash`]).
fn chunks_hash(chunks: &[GroundChunk]) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    for c in chunks {
        (c.cells, c.at, &c.missing).hash(&mut h);
        for v in &c.vertices {
            v.pos.map(f32::to_bits).hash(&mut h);
            v.normal.map(f32::to_bits).hash(&mut h);
        }
        [c.centre.x, c.centre.y, c.centre.z, c.radius].map(f32::to_bits).hash(&mut h);
    }
    h.finish()
}

/// A ground vertex buffer with room for `chunks` chunks of `cells` cells.
fn ground_vertex_buffer(device: &wgpu::Device, cells: u32, chunks: u32) -> wgpu::Buffer {
    let corners = u64::from((cells + 1) * (cells + 1));
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("ground vertices"),
        size: u64::from(chunks.max(1)) * corners * std::mem::size_of::<GroundVertex>() as u64,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::COPY_SRC,
        mapped_at_creation: false,
    })
}

/// One view's ground: a part for each block of a piece it draws, each kept until what it picks there
/// changes.
struct GroundView {
    /// Its parts by piece and block ([`Renderer::ground_for`]).
    parts: std::collections::BTreeMap<(u32, u64), GroundPart>,
    /// How many frames it has been drawn: what its parts were last picked in.
    frame: u64,
    count: u32,
    /// The indices of the part being built, and the picks of the piece being chosen.
    indices: Vec<u32>,
    picks: Vec<Pick>,
}

/// A block's part of a view's ground (MD28, V65): what it drew last frame, kept until what the view
/// picks there changes, or the piece goes.
struct GroundPart {
    buffer: wgpu::Buffer,
    capacity: u64,
    /// What its piece's tree picked for it ([`GroundTree::select`]); `None` till it is built, and
    /// again when the piece's chunks change.
    key: Option<Vec<Pick>>,
    count: u32,
    /// The indices' runs a page at a time: the page, its first index and how many.
    runs: Vec<(u32, u32, u32)>,
    /// The view's frame it was last picked in.
    frame: u64,
}

/// Something to draw in a view besides the scene's own props: a bike, its parts, a rider, the plane.
#[derive(Clone, Copy, Debug)]
pub struct Actor<'a> {
    /// The model's name in [`Assets::models`].
    pub model: &'a str,
    /// Model space to world space.
    pub at: M4,
    /// Which of [`Scene3::poses`] it is posed by, or `None` for its bind pose.
    pub pose: Option<usize>,
    /// Where to measure the camera's distance from for its level of detail ([`Model::group_for`]);
    /// `None` draws the finest, as the props are drawn.
    pub lod_from: Option<V3>,
    /// 1 is solid. Below it the actor is drawn see-through, every material of it at this alpha over
    /// what is behind it, after everything solid and translucent in its view (a bike's put-back
    /// ghost); 0 or less is not drawn.
    pub alpha: f32,
    /// Casts its whole shadow even while see-through (the put-back ghost and a paused rider: the
    /// rider is still there). A see-through actor without it casts none — a fast wheel's blur copy,
    /// a parked plane's marker.
    pub casts: bool,
}

/// One view of the frame: where in the frame it goes, and the camera it is drawn from.
pub struct View<'a> {
    /// x, y, width, height, in the frame's pixels.
    pub rect: [u32; 4],
    pub camera: &'a Camera,
    /// What it draws besides the scene; one list may serve every view.
    pub actors: &'a [Actor<'a>],
}

/// A piece of the overlay: over `rect` of the frame, each pixel becomes `under * mul / 255 + add`.
///
/// The HUD and the menus are drawn by the CPU, and everything they do to a pixel — fill it, darken
/// it, mix a colour over it by an alpha, add light to it — is a multiply and an add, so a layer of them
/// is two images: the layer drawn over black (`add`), and over white less over black (`mul`). RGB
/// rows, `rect`'s width across.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Patch {
    pub rect: [u32; 4],
    pub mul: Vec<u8>,
    pub add: Vec<u8>,
}

impl Patch {
    /// The patch a layer makes, from the layer drawn over a black frame and over a white one, both
    /// `width` by `height` and placed at `at` in the frame; `None` where it touched no pixel. Only the
    /// rectangle it touched is kept.
    pub fn of(black: &[u8], white: &[u8], width: usize, height: usize, at: (u32, u32)) -> Option<Patch> {
        // Untouched as a whole, folded rather than stopped at the first touched byte so that it runs
        // a vector at a time (V30): a 4K layer is fifty megabytes to look through.
        let blank = |b: &[u8], w: &[u8]| b.iter().fold(0, |a, &c| a | c) == 0 && w.iter().fold(255, |a, &c| a & c) == 255;
        let (mut x0, mut y0, mut x1, mut y1) = (usize::MAX, usize::MAX, 0, 0);
        for y in 0..height {
            let row = y * width * 3;
            let (b, w) = (&black[row..row + width * 3], &white[row..row + width * 3]);
            if blank(b, w) {
                continue;
            }
            let touched = |x: usize| b[x * 3..x * 3 + 3] != [0; 3] || w[x * 3..x * 3 + 3] != [255; 3];
            // Only what lies outside the columns found so far can widen them.
            let left = x0.min(width);
            if !blank(&b[..left * 3], &w[..left * 3])
                && let Some(f) = (0..left).find(|&x| touched(x))
            {
                x0 = f;
            }
            if !blank(&b[x1 * 3..], &w[x1 * 3..])
                && let Some(l) = (x1..width).rev().find(|&x| touched(x))
            {
                x1 = l + 1;
            }
            (y0, y1) = (y0.min(y), y + 1);
        }
        if x0 >= x1 {
            return None;
        }
        let (w, h) = (x1 - x0, y1 - y0);
        let mut mul = Vec::with_capacity(w * h * 3);
        let mut add = Vec::with_capacity(w * h * 3);
        for y in y0..y1 {
            let row = (y * width + x0) * 3;
            add.extend_from_slice(&black[row..row + w * 3]);
            mul.extend(white[row..row + w * 3].iter().zip(&black[row..row + w * 3]).map(|(&w, &b)| w.saturating_sub(b)));
        }
        Some(Patch {
            rect: [at.0 + x0 as u32, at.1 + y0 as u32, w as u32, h as u32],
            mul,
            add,
        })
    }
}

/// What one frame is made of.
pub struct Scene3<'a> {
    pub views: &'a [View<'a>],
    /// The node matrices of each posed actor, as skinning reads them (`skin::skin`'s `world`).
    pub poses: &'a [Vec<M4>],
    pub overlay: &'a [Patch],
    /// Drawn over the views and the overlay, in order ([`Renderer::set_images`]' pictures).
    pub sprites: &'a [Sprite],
    pub light: &'a Lighting,
}

/// How much a frame drew.
#[derive(Clone, Debug, Default)]
pub struct Drawn {
    /// Triangles sent to the GPU, per view.
    pub triangles: Vec<usize>,
    pub draws: usize,
    /// Ground chunks drawn, at each level of detail, over every view.
    pub ground_levels: Vec<usize>,
    /// The nodes of the ground's quadtrees looked at choosing them, over every view (V65): what the
    /// choice cost, which grows with what is in view, not with the ground held.
    pub ground_visits: usize,
    /// The ground parts whose indices this frame wrote, over every view (K43): none when the
    /// frame before drew the same picks, as a warm frame does.
    pub ground_written: usize,
    /// Props drawn, over every view.
    pub props: usize,
    /// What choosing the ground's chunks and writing their indices took on the CPU, over every view
    /// (MD28): the share of a frame's draw that is the ground's.
    pub ground_time: std::time::Duration,
    /// Triangles sent for each of a view's actors, in [`View::actors`]' order (P212a): 0 for one
    /// whose model never reached the GPU or that is wholly see-through, so a shell can say a rider
    /// was left out of the picture.
    pub actors: Vec<Vec<usize>>,
    /// The models this frame uploaded as it first saw them, and what that took on the CPU (P342):
    /// the share of a frame's draw that is uploads rather than drawing.
    pub uploads: usize,
    pub upload_time: std::time::Duration,
    /// What handing the frame's commands to the GPU took on the CPU (P342).
    pub submit_time: std::time::Duration,
    /// The pipelines this frame drew with for the first time (P377), named: a first draw costs a
    /// phone's driver more than the ones after, so a ride's should all be in its warm frame.
    pub first_drawn: Vec<String>,
    /// The plants', the maps' ground's and the joins' ground's draws and triangles (T18).
    pub parts: PartCounts,
}

impl Drawn {
    /// The triangles view `v`'s actor `i` drew, 0 for one it does not have.
    pub fn actor(&self, v: usize, i: usize) -> usize {
        self.actors.get(v).and_then(|a| a.get(i)).copied().unwrap_or(0)
    }
}

/// Where a frame goes: a texture view, how big that texture is, and where in it the frame sits.
pub struct Target<'a> {
    pub view: &'a wgpu::TextureView,
    pub size: (u32, u32),
    /// x, y, width, height of the frame inside the texture, and how many texture pixels one of the
    /// frame's is (for the overlay, which is drawn at the frame's size).
    pub frame: [u32; 4],
    pub scale: u32,
}

/// Sprites with pictures of their own, drawn over a finished frame (P200: the iPhone's touch pad).
pub struct Layer {
    sprites: sprite::Sprites,
}

/// The renderer: a device, what is on it, and how to draw it.
pub struct Renderer {
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    pub format: wgpu::TextureFormat,
    /// The adapter's name and backend, for a line at start-up.
    pub adapter: String,
    mesh_module: wgpu::ShaderModule,
    view_layout: wgpu::BindGroupLayout,
    material_layout: wgpu::BindGroupLayout,
    mesh_layout: wgpu::PipelineLayout,
    pipelines: HashMap<PipelineKey, wgpu::RenderPipeline>,
    sky_pipeline: wgpu::RenderPipeline,
    sky_layout: wgpu::BindGroupLayout,
    sky_bind: wgpu::BindGroup,
    /// The crossfade: the second sky's share, and whether each sky is there ([`Renderer::set_sky_mix`]).
    sky_mix: wgpu::Buffer,
    sky_has: [bool; 2],
    sky_share: f32,
    has_sky: bool,
    /// Each view's own pair of skies, where it has one (P142): a split-screen world's views over
    /// different maps. A view without one draws the sky above.
    view_skies: Vec<Option<ViewSky>>,
    /// The skies the views' own pairs are made of, each uploaded once, by the caller's number for it
    /// (a world's map), and whether it is a sky at all.
    sky_cubes: HashMap<usize, (wgpu::TextureView, bool)>,
    /// Each view's own light (P142); a view past its end is lit by the frame's [`Scene3::light`].
    view_lights: Vec<Lighting>,
    place_layout: wgpu::BindGroupLayout,
    overlay_mul: wgpu::RenderPipeline,
    overlay_add: wgpu::RenderPipeline,
    blit_pipeline: wgpu::RenderPipeline,
    /// Repeating and trilinear, never anisotropic: what is drawn face on or from above (glows, the
    /// ground's meshes' top-down targets, a dropped material's white).
    sampler: wgpu::Sampler,
    clamp_sampler: wgpu::Sampler,
    /// Every model's and the ground's samplers (V83), filtering anisotropically up to
    /// [`Renderer::anisotropy`]: seen at a rider's height the ground is nearly edge-on, and an
    /// isotropic mip is chosen by the steep direction's footprint, blurring a texture across as well
    /// as along (MD31 did it for the ground's pages alone). [`REPEAT`] is always here.
    samplers: HashMap<SamplerKey, wgpu::Sampler>,
    /// The anisotropy the samplers filter with, and the most this device filters (1 for none).
    anisotropy: u16,
    anisotropy_most: u16,
    white: wgpu::TextureView,
    /// Each texture as uploaded, by its number and the cutoff its mips keep the coverage of (0 for
    /// plain box mips, [`Surface::keep_coverage`]'s cut-outs for theirs).
    textures: HashMap<(usize, u8), wgpu::TextureView>,
    materials: Vec<GpuMaterial>,
    material_ids: HashMap<MaterialKey, usize>,
    /// The materials whose texture is animated (B87, [`texture_frames`]).
    animated: Vec<texture_frames::Animated>,
    models: Vec<GpuModel>,
    model_ids: HashMap<String, Option<usize>>,
    /// The bind poses, as uploaded, one matrix after another; entry 0 is the identity.
    statics: Vec<[f32; 16]>,
    statics_written: usize,
    palette: wgpu::Texture,
    palette_rows: u32,
    dynamic: Vec<[f32; 16]>,
    view_buffer: wgpu::Buffer,
    view_capacity: u64,
    view_bind: wgpu::BindGroup,
    instances: wgpu::Buffer,
    instance_capacity: u64,
    depth: Option<(wgpu::TextureView, (u32, u32))>,
    overlay: Option<Overlay>,
    ground: Option<GpuGround>,
    props: Vec<Prop>,
    /// The scene's trees and bushes (V48), drawn with the props.
    grove: Option<crate::eco::Grove>,
    /// More groves, each with its owner (MD15): a world's tiles', moved to where each tile is.
    groves: Vec<(u32, crate::eco::Grove)>,
    /// How far the world is drawn (V32), and how far apart the ground's two farthest points are.
    graphics: Graphics,
    span: f32,
    /// Where props and plants fade out with distance (V92), `[far, band]` in feet: drawn whole
    /// nearer than `far - band`, and a share of a screen pattern's pixels less every foot to none at
    /// `far`; none fade with `None`, or under [`Graphics::Original`].
    prop_fade: Option<[f32; 2]>,
    /// A world that wraps round (MD43): drawn again one width off across each seam out to the reach.
    wrap: Option<crate::wrap::Wrap>,
    /// Each copy's own ground view by the view and the copy's offset in widths, kept from frame to
    /// frame so its parts are kept as a view's are; the slots past [`COPY_GROUND`].
    copy_slots: std::collections::HashMap<(usize, [i32; 2]), usize>,
    /// The frame's instances and batches, kept to reuse their allocations.
    /// Each copy's batch key, its see-through alpha's bits (0 for solid) and the copy.
    scratch: Vec<(u64, u32, InstanceRaw)>,
    batches: Vec<Batch>,
    flat: Vec<InstanceRaw>,
    blit: Option<Blit>,
    sprites: sprite::Sprites,
    upscale: scale::Upscale,
    /// The fraction of the frame's size the views are drawn at, [`MIN_SCALE`] to 1 (V30).
    pub render_scale: f32,
    /// The GPU's time for each frame's views, where the adapter can say (V122).
    timer: Option<timer::Timer>,
    /// The parts of the views pass left out, to time each by its absence (T18): a debug switch.
    pub parts_off: PartsOff,
    /// How far from the eye, in feet, a world's disc maps paint their splat per pixel over their
    /// baked pages (MD35); past it the baked pages alone, which cost a phone far less (F97).
    /// [`SHARP_EVERYWHERE`] by default.
    pub sharp_reach: f32,
    /// A track's own pages are drawn without the sun and ambient, as the original draws a
    /// supercross stadium's (B94); read when the ground is next painted. Off by default.
    pub pages_unlit: bool,
    /// The original's display blend (B93b): each pixel of the views half itself and half the
    /// picture one PS2 pixel (the frame's width / 640, height / 448) up and left, as the PS2's two
    /// read circuits show the frame one pixel apart. The overlay stays sharp. Off by default.
    pub display_blend: bool,
    /// The first piece of ground that is a join between maps ([`Renderer::set_first_join_piece`]).
    first_join: Option<u32>,
    /// The models this frame drew as plants, to count their draws apart (T18).
    plant_models: HashSet<usize>,
    /// How far past the target's frame the picture runs on, in the target's pixels (left, top,
    /// right, bottom; P240): a phone's window under its notch or Dynamic Island, where the HUD and
    /// the menus' text stay out. A view on the frame's edge is drawn out to it, wider and no more
    /// stretched, and a sprite spanning the frame runs on into it ([`bleed_out`]). None by default.
    pub bleed: [u32; 4],
    /// The particle sheet and this frame's particles (P58).
    particles: Option<sprites::Sprites>,
    /// The glow textures and this frame's glows (V51).
    glows: Option<glows::Glows>,
    /// The sun's shadow maps (V108).
    sun: shadows::SunMaps,
    /// [`Renderer::render_over`] is drawing (P213): the views' actors alone, over what the target
    /// already shows.
    over: bool,
    /// The pipelines drawn with so far, one bit each ([`Renderer::note_drawn`], P377).
    drawn_kinds: std::sync::atomic::AtomicU64,
    /// How far away the props and actors are taken to be when their level of detail is picked, as a
    /// multiple of how far they are (P223, opentennis's B364 mesh detail): 1 is the disc's own
    /// choice, 2 the coarser models at half the distance. The ground's levels and the smallest props'
    /// cut-off take it too: a level's error and a prop's size may be that many times the pixels.
    pub lod_bias: f32,
    /// What hears the device's validation errors by what made them (P257), or nothing.
    watch: Option<Watcher>,
    /// Each stage of a frame in an encoder and a watched scope of its own ([`Renderer::stage`],
    /// P336): on a browser's WebGPU with a [`Watcher`].
    staged: bool,
    /// How long a frame may spend uploading the props' and plants' models it finds not on the GPU
    /// (P342), or no limit. Set by [`Renderer::give_back_models`], whose next frames would upload
    /// every model of the ride at once (an iPhone's 462 ms frame back from the app switcher), and
    /// lifted by the frame that finds them all up again: the rest wait for the next frame, drawn
    /// without them till then.
    upload_budget: Option<std::time::Duration>,
    /// Under an upload budget, the slow textures to make have their levels made on a thread of
    /// their own (B62): asked here, and the levels made but not uploaded yet.
    mips_off: MipsOff,
}

/// The most texels a texture's levels are made in a budgeted frame (B62); bigger ones, and every
/// one that keeps its coverage (a billboard's took 17 ms, MD28), are made on [`MipsOff`]'s thread.
/// Only those cut-outs going there left the iPhone's first frame back 2 ms over its budget, the
/// last plain texture begun under it a big one.
const MIPS_IN_THE_FRAME: usize = 256 * 256;

/// The thread that makes a budgeted frame's slow textures' levels ([`Mips::of`]), started at the
/// first one asked for (B62), and what it was asked and has made.
#[derive(Default)]
struct MipsOff {
    worker: Option<(std::sync::mpsc::Sender<(usize, u8, Texture, Option<Arc<Vec<Texture>>>)>, std::sync::mpsc::Receiver<(usize, u8, Mips)>)>,
    asked: HashSet<(usize, u8)>,
    made: HashMap<(usize, u8), Mips>,
}

impl MipsOff {
    /// Texture `t` of the assets at cutoff `keep`, its levels made by the thread: `Some` once they
    /// are, `None` while it makes them, asking for them the first time. `Err` where no thread can
    /// be had (a browser), for the caller to make them itself.
    fn take(&mut self, assets: &Assets, t: usize, keep: u8) -> Result<Option<Mips>, ()> {
        if let Some((_, made)) = &self.worker {
            while let Ok((t, keep, mips)) = made.try_recv() {
                self.made.insert((t, keep), mips);
            }
        }
        if let Some(mips) = self.made.remove(&(t, keep)) {
            self.asked.remove(&(t, keep));
            return Ok(Some(mips));
        }
        if self.asked.contains(&(t, keep)) {
            return Ok(None);
        }
        if cfg!(target_arch = "wasm32") {
            return Err(());
        }
        if self.worker.is_none() {
            let (ask, asked) = std::sync::mpsc::channel::<(usize, u8, Texture, Option<Arc<Vec<Texture>>>)>();
            let (give, made) = std::sync::mpsc::channel();
            // Ends once the renderer drops its end, or lets this thread go (a give-back, a new ride).
            let started = std::thread::Builder::new().name("mips".into()).spawn(move || {
                while let Ok((t, keep, texture, levels)) = asked.recv() {
                    if give.send((t, keep, Mips::of_levels(&texture, keep, levels.as_deref().map(Vec::as_slice)))).is_err() {
                        break;
                    }
                }
            });
            if started.is_err() {
                return Err(());
            }
            self.worker = Some((ask, made));
        }
        let (ask, _) = self.worker.as_ref().expect("started above");
        if ask.send((t, keep, assets.textures[t].clone(), assets.levels(t))).is_err() {
            self.worker = None;
            return Err(());
        }
        self.asked.insert((t, keep));
        Ok(None)
    }
}

/// What a frame under an upload budget has spent of it (P342, B62).
struct FrameUploads {
    at: Instant,
    budget: Option<std::time::Duration>,
    /// Whether anything was uploaded yet: the first upload of a frame always goes, so every frame
    /// brings something back however slow one upload is.
    began: bool,
    /// Whether something the frame draws was left for a later frame.
    left: bool,
}

impl FrameUploads {
    fn spent(&self) -> bool {
        self.began && self.budget.is_some_and(|b| self.at.elapsed() >= b)
    }
}

/// [`Renderer::upload_budget`]'s share of a frame (P342).
pub const LAZY_UPLOADS_A_FRAME: std::time::Duration = std::time::Duration::from_millis(4);

/// The layers of the paint's page arrays made again at resume that the ground's draws take on a
/// frame (F99, [`PagedPaint::warm`]): ~2 ms of CPU on an iPhone 15 Pro (R72).
pub const WARM_LAYERS: u32 = 64;

/// What a [`Renderer`] hands each validation error scope it pushed around a create, with what the
/// scope covered (P257): the browser's page pops it and says what failed. A browser reports an
/// uncaptured error later and with no source, and WebKit names an object an earlier failed create
/// left invalid as a "device mismatch" at its first use.
pub type Watcher = Arc<dyn Fn(&'static str, wgpu::ErrorScopeGuard) + Send + Sync>;

/// A validation error scope pushed by [`Renderer::watched`], handed to its [`Watcher`] when dropped.
struct Watch {
    what: &'static str,
    scope: Option<(Watcher, wgpu::ErrorScopeGuard)>,
}

impl Drop for Watch {
    fn drop(&mut self) {
        if let Some((watcher, scope)) = self.scope.take() {
            watcher(self.what, scope);
        }
    }
}

fn watch(device: &wgpu::Device, watcher: Option<&Watcher>, what: &'static str) -> Watch {
    Watch { what, scope: watcher.map(|w| (Arc::clone(w), device.push_error_scope(wgpu::ErrorFilter::Validation))) }
}

/// A prop the scene places, as culling needs it.
struct Prop {
    name: String,
    model: Option<Option<usize>>,
    at: M4,
    /// Whose it is: [`SCENE`] for the scene's, or what [`Renderer::add_props`] was told (MD15).
    owner: u32,
    /// Moved since it was placed (S131's knocked props), or able to be (V132's knockable ones,
    /// [`Renderer::loose_props`]): a mover's shadow, not the baked world map's
    /// ([`crate::shadow::Shadows::All`]).
    moved: bool,
}

/// The owner of the scene's own props and grove ([`Renderer::set_scene`]).
const SCENE: u32 = u32::MAX;

/// A run of copies of one model at one level of detail, in one view.
#[derive(Clone, Copy)]
struct Batch {
    view: usize,
    model: usize,
    group: usize,
    /// The see-through alpha's bits, 0 for a solid batch.
    ghost: u32,
    first: u32,
    count: u32,
}

struct Overlay {
    size: (u32, u32),
    mul: wgpu::Texture,
    add: wgpu::Texture,
    place: wgpu::Buffer,
    bind: wgpu::BindGroup,
    /// What was written last frame, to be put back to "no overlay" first.
    last: Vec<[u32; 4]>,
    /// The patches written last frame (V30): the same again — a pause standing still — is left in
    /// the textures rather than written over them, which at 4K was a quarter of a gigabyte a second.
    kept: Vec<Patch>,
}

struct Blit {
    size: (u32, u32),
    texture: wgpu::Texture,
    place: wgpu::Buffer,
    bind: wgpu::BindGroup,
    rgba: Vec<u8>,
}

fn uniform_entry(binding: u32, visibility: wgpu::ShaderStages) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    }
}

fn texture_entry(binding: u32, filterable: bool, dimension: wgpu::TextureViewDimension) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT | wgpu::ShaderStages::VERTEX,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable },
            view_dimension: dimension,
            multisampled: false,
        },
        count: None,
    }
}

fn sampler_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
        count: None,
    }
}

fn depth_state(write: bool, compare: wgpu::CompareFunction) -> wgpu::DepthStencilState {
    wgpu::DepthStencilState {
        format: DEPTH,
        depth_write_enabled: Some(write),
        depth_compare: Some(compare),
        stencil: Default::default(),
        bias: Default::default(),
    }
}

/// A pass over `color` and `depth`, both cleared: black, and far.
fn begin_pass<'e>(
    encoder: &'e mut wgpu::CommandEncoder,
    color: &wgpu::TextureView,
    depth: &wgpu::TextureView,
    label: &str,
    timestamps: Option<wgpu::RenderPassTimestampWrites<'_>>,
) -> wgpu::RenderPass<'e> {
    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some(label),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: color,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                store: wgpu::StoreOp::Store,
            },
        })],
        depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
            view: depth,
            depth_ops: Some(wgpu::Operations {
                load: wgpu::LoadOp::Clear(0.0),
                store: wgpu::StoreOp::Discard,
            }),
            stencil_ops: None,
        }),
        timestamp_writes: timestamps,
        occlusion_query_set: None,
        multiview_mask: None,
    })
}

/// A pass over `color` as it is and `depth` cleared ([`Renderer::render_over`]).
fn begin_pass_over<'e>(
    encoder: &'e mut wgpu::CommandEncoder,
    color: &wgpu::TextureView,
    depth: &wgpu::TextureView,
    timestamps: Option<wgpu::RenderPassTimestampWrites<'_>>,
) -> wgpu::RenderPass<'e> {
    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("over"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: color,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Load,
                store: wgpu::StoreOp::Store,
            },
        })],
        depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
            view: depth,
            depth_ops: Some(wgpu::Operations {
                load: wgpu::LoadOp::Clear(0.0),
                store: wgpu::StoreOp::Discard,
            }),
            stencil_ops: None,
        }),
        timestamp_writes: timestamps,
        occlusion_query_set: None,
        multiview_mask: None,
    })
}

/// A matrix as four texels, its rows in order.
fn flat(m: M4) -> [f32; 16] {
    let r = m.0;
    [
        r[0][0], r[0][1], r[0][2], r[0][3], r[1][0], r[1][1], r[1][2], r[1][3], r[2][0], r[2][1], r[2][2], r[2][3],
        r[3][0], r[3][1], r[3][2], r[3][3],
    ]
}

/// A texture's mip chain, each level half the last, by a box filter. The colour is averaged by
/// alpha, and every wholly clear texel of every level takes the colour of the level above it there
/// (V55): a cut-out's holes keep whatever colour the artist left in them (free06's bush atlas a
/// dark green), and the filtering mixed it into every edge, so a twiggy bush or a far billboard
/// came out the holes' colour rather than its own.
fn mips(t: &Texture) -> Vec<(u32, u32, Vec<u8>)> {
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
fn solid_mips(t: &Texture) -> Vec<(u32, u32, Vec<u8>)> {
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

fn upload_texture(device: &wgpu::Device, queue: &wgpu::Queue, t: &Texture) -> wgpu::TextureView {
    upload_texture_keeping(device, queue, t, 0)
}

/// A paint layer as the ground's shader reads it (B114, [`Splat::gs_layer`]): the GS's own alpha,
/// and the disc's own smaller levels where its pass reads them.
fn upload_splat_layer(device: &wgpu::Device, queue: &wgpu::Queue, paint: &Splat, i: usize) -> wgpu::TextureView {
    upload_mips(device, queue, &splat_layer_mips(paint, i))
}

/// The levels [`upload_splat_layer`] uploads.
fn splat_layer_mips(paint: &Splat, i: usize) -> Mips {
    let (t, levels) = paint.gs_layer(i);
    match levels.is_empty() {
        true => Mips::of(&t, 0),
        false => Mips::of_levels(&t, SOLID_MIPS, Some(&levels)),
    }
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
fn mips_keeping(t: &Texture, cutoff: u8) -> Vec<(u32, u32, Vec<u8>)> {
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
fn filtered(px: &[u8], w: usize, h: usize, (x0, y0, x1, y1): (usize, usize, usize, usize), out: &mut Vec<f32>) {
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
fn filtered_share(px: &[u8], w: usize, h: usize, tile: (usize, usize, usize, usize), cutoff: u8) -> f32 {
    let mut points = Vec::new();
    filtered(px, w, h, tile, &mut points);
    points.iter().filter(|&&a| a >= cutoff as f32).count() as f32 / points.len().max(1) as f32
}

/// The side, in texels of its own level, of the tiles [`mips_keeping`] keeps the coverage of.
const KEEP_TILE: usize = 4;

/// The alpha a material that keeps its coverage is tested at, on texels [`mips_keeping`] made all
/// or nothing by the material's own test: half (V80).
const KEEP_EDGE: u8 = 128;

/// A texture uploaded with [`mips_keeping`]'s levels.
fn upload_texture_keeping(device: &wgpu::Device, queue: &wgpu::Queue, t: &Texture, cutoff: u8) -> wgpu::TextureView {
    upload_mips(device, queue, &Mips::of(t, cutoff))
}

/// A texture's levels as [`Renderer`] uploads them, made on any thread (MD28: a billboard's,
/// keeping its coverage, took 17 ms).
pub struct Mips(Vec<(u32, u32, Vec<u8>)>);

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
fn upload_model_mips(device: &wgpu::Device, queue: &wgpu::Queue, mips: &Mips) -> wgpu::TextureView {
    let over = levels_over(&mips.0, TEXTURE_CAP.load(std::sync::atomic::Ordering::Relaxed));
    upload_levels(device, queue, &mips.0[over..])
}

/// How many of `levels`' biggest are over `cap` texels a side (0: none), the smallest always kept.
fn levels_over(levels: &[(u32, u32, Vec<u8>)], cap: u32) -> usize {
    match cap {
        0 => 0,
        _ => levels.iter().take_while(|l| l.0.max(l.1) > cap).count().min(levels.len() - 1),
    }
}

fn upload_mips(device: &wgpu::Device, queue: &wgpu::Queue, mips: &Mips) -> wgpu::TextureView {
    upload_levels(device, queue, &mips.0)
}

fn upload_levels(device: &wgpu::Device, queue: &wgpu::Queue, levels: &[(u32, u32, Vec<u8>)]) -> wgpu::TextureView {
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

fn write_layer(queue: &wgpu::Queue, texture: &wgpu::Texture, level: u32, layer: u32, size: (u32, u32), texel: u32, px: &[u8]) {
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

fn palette_texture(device: &wgpu::Device, rows: u32) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("palette"),
        size: wgpu::Extent3d {
            width: PALETTE_ROW * 4,
            height: rows,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba32Float,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    })
}

fn view_bind_group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    buffer: &wgpu::Buffer,
    palette: &wgpu::Texture,
    sun: &shadows::SunMaps,
) -> wgpu::BindGroup {
    let palette = palette.create_view(&Default::default());
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("view"),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                    buffer,
                    offset: 0,
                    size: wgpu::BufferSize::new(std::mem::size_of::<ViewUniform>() as u64),
                }),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::TextureView(&palette),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: wgpu::BindingResource::TextureView(&sun.array),
            },
            wgpu::BindGroupEntry {
                binding: 3,
                resource: wgpu::BindingResource::Sampler(&sun.sampler),
            },
            wgpu::BindGroupEntry {
                binding: 4,
                resource: wgpu::BindingResource::TextureView(&sun.world.view),
            },
        ],
    })
}

/// The sky's six faces as one array texture; a black one-texel cube where there is no sky.
fn sky_faces(device: &wgpu::Device, queue: &wgpu::Queue, sky: Option<&Sky>) -> wgpu::TextureView {
    let (w, h) = sky
        .and_then(|s| s.faces.first())
        .map_or((1, 1), |f| (f.width.max(1) as u32, f.height.max(1) as u32));
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("sky"),
        size: wgpu::Extent3d {
            width: w,
            height: h,
            depth_or_array_layers: array_layers(6, w, h),
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    for face in 0..6u32 {
        // A face of another size is resampled to the first's, nearest; the disc's are all one size.
        let px: Vec<u8> = match sky.and_then(|s| s.faces.get(face as usize)) {
            Some(f) if f.width > 0 && f.height > 0 => (0..h as usize)
                .flat_map(|y| {
                    (0..w as usize).flat_map(move |x| {
                        let (sx, sy) = (x * f.width / w as usize, y * f.height / h as usize);
                        let at = (sy * f.width + sx) * 4;
                        [f.rgba[at], f.rgba[at + 1], f.rgba[at + 2], 255]
                    })
                })
                .collect(),
            _ => vec![0; (w * h * 4) as usize],
        };
        write_layer(queue, &texture, 0, face, (w, h), 4, &px);
    }
    texture.create_view(&wgpu::TextureViewDescriptor {
        dimension: Some(wgpu::TextureViewDimension::D2Array),
        ..Default::default()
    })
}

/// A view's own two skies (P142): which of [`Renderer::set_view_skies`]' numbers, whether each is a
/// sky, the second's share, and the bind group of both with the uniform saying it.
struct ViewSky {
    keys: [usize; 2],
    has: [bool; 2],
    share: f32,
    mix: wgpu::Buffer,
    bind: wgpu::BindGroup,
}

/// The two skies the backdrop crossfades between (MD26), and the uniform saying how far.
fn sky_bind_group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    sampler: &wgpu::Sampler,
    faces: &[wgpu::TextureView; 2],
    mix: &wgpu::Buffer,
) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("sky"),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(&faces[0]),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::Sampler(sampler),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: wgpu::BindingResource::TextureView(&faces[1]),
            },
            wgpu::BindGroupEntry {
                binding: 3,
                resource: mix.as_entire_binding(),
            },
        ],
    })
}

/// A ground's pages as one array (mip-mapped), the page each leaf takes as an image a texel a leaf
/// (its number plus one in red, 0 for none), and the detail map, or a clear texel that leaves the
/// pages as they are.
fn upload_pages(device: &wgpu::Device, queue: &wgpu::Queue, p: &Pages) -> [wgpu::TextureView; 3] {
    let (w, h) = p.pages.first().map_or((1, 1), |t| (t.width as u32, t.height as u32));
    let first = p.pages.first().map_or_else(|| Texture { width: 1, height: 1, rgba: vec![255; 4] }, Clone::clone);
    let levels = mips(&first).len() as u32;
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("ground pages"),
        size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: array_layers(p.pages.len() as u32, w, h) },
        mip_level_count: levels,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    for (layer, page) in p.pages.iter().enumerate().chain(p.pages.is_empty().then_some((0, &first))) {
        // Every page of a terrain is one size; one that is not is resampled to the first's, nearest.
        let page = match (page.width as u32, page.height as u32) == (w, h) {
            true => page.clone(),
            false => Texture {
                width: w as usize,
                height: h as usize,
                rgba: (0..(w * h) as usize).flat_map(|i| page.sample(((i % w as usize) as f32 + 0.5) / w as f32, ((i / w as usize) as f32 + 0.5) / h as f32)).collect(),
            },
        };
        for (level, (lw, lh, px)) in mips(&page).iter().enumerate() {
            write_layer(queue, &texture, level as u32, layer as u32, (*lw, *lh), 4, px);
        }
    }
    let pages = texture.create_view(&wgpu::TextureViewDescriptor {
        dimension: Some(wgpu::TextureViewDimension::D2Array),
        ..Default::default()
    });
    let leaves = Texture {
        width: p.across.max(1) as usize,
        height: p.along.max(1) as usize,
        rgba: match p.page_of.is_empty() {
            true => vec![0; 4],
            false => p.page_of.iter().flat_map(|page| [page.map_or(0, |n| n.min(254) as u8 + 1), 0, 0, 255]).collect(),
        },
    };
    let leaves = {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("ground page of each leaf"),
            size: wgpu::Extent3d { width: leaves.width as u32, height: leaves.height as u32, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        write_layer(queue, &texture, 0, 0, (leaves.width as u32, leaves.height as u32), 4, &leaves.rgba);
        texture.create_view(&Default::default())
    };
    let clear = Texture { width: 1, height: 1, rgba: vec![0; 4] };
    let detail = upload_texture(device, queue, p.detail.as_ref().unwrap_or(&clear));
    [pages, leaves, detail]
}

/// Textures as one mip-mapped array the size of the largest, each smaller one resampled up to it,
/// bilinearly and wrapping, so none loses a texel of its own (MD31: the first's size, nearest, drew
/// a world's mod maps at its disc map's baked size); at least two layers, so no backend takes it for
/// a plain 2D texture.
fn upload_array(device: &wgpu::Device, queue: &wgpu::Queue, label: &str, layers: &[&Texture]) -> wgpu::TextureView {
    upload_array_shaped(device, queue, label, layers, array_shape(layers))
}

/// [`upload_array`] as `shape`: a lean world's detail maps ([`world_detail_shape`]) at a mip level
/// of their own size.
fn upload_array_shaped(device: &wgpu::Device, queue: &wgpu::Queue, label: &str, layers: &[&Texture], shape: ArrayShape) -> wgpu::TextureView {
    let blank = Texture { width: 1, height: 1, rgba: vec![0; 4] };
    let first = layers.first().copied().unwrap_or(&blank);
    let ArrayShape { width: w, height: h, layers: count, mips: levels } = shape;
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: count },
        mip_level_count: levels,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    for layer in 0..count as usize {
        let t = layers.get(layer).copied().unwrap_or(first);
        for (level, (lw, lh, px)) in page_layer_mips(t, (w, h)).iter().enumerate().take(levels as usize) {
            write_layer(queue, &texture, level as u32, layer as u32, (*lw, *lh), 4, px);
        }
    }
    texture.create_view(&wgpu::TextureViewDescriptor { dimension: Some(wgpu::TextureViewDimension::D2Array), ..Default::default() })
}

/// One texture array as it is uploaded: each layer's size, how many layers, and how many mip levels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ArrayShape {
    pub width: u32,
    pub height: u32,
    pub layers: u32,
    pub mips: u32,
}

/// The array [`upload_array`] makes of these layers: the widest's width and the tallest's height (1 x
/// 1 for none), at least two layers, and every mip level down to 1 x 1, as [`mips`] makes them.
/// How many layers an array texture of `n` takes so the GL backend (WebGL2, P48) binds it as one:
/// wgpu's GL makes a one-layer 2D texture a plain 2D one, and a square one of six (or 12, ...) a
/// cube map, and either samples black through a `texture_2d_array` (the sky drew black). A spare
/// layer past the used ones is never read.
fn array_layers(n: u32, width: u32, height: u32) -> u32 {
    let n = n.max(2);
    match width == height && n % 6 == 0 {
        true => n + 1,
        false => n,
    }
}

fn array_shape(layers: &[&Texture]) -> ArrayShape {
    let width = layers.iter().map(|t| t.width).max().unwrap_or(1).max(1) as u32;
    let height = layers.iter().map(|t| t.height).max().unwrap_or(1).max(1) as u32;
    ArrayShape { width, height, layers: array_layers(layers.len() as u32, width, height), mips: 32 - width.max(height).leading_zeros() }
}

/// A world's paint as [`Renderer::set_ground_streamed`] uploads it (MD31): each page array, by its
/// number ([`Packed::array`]), and the detail array.
pub fn world_paint_arrays(w: &WorldPaint, packed: &[Option<Packed>]) -> (Vec<ArrayShape>, ArrayShape) {
    let pages = world_page_layers(w, packed).iter().map(|l| world_page_shape(array_shape(l))).collect();
    let details: Vec<&Texture> = w.tiles.iter().zip(packed).filter(|(_, at)| at.is_some()).filter_map(|(t, _)| t.pages.as_ref()?.detail.as_ref()).collect();
    (pages, world_detail_shape(array_shape(&details)))
}

/// A page array's shape, its layers no bigger than [`LEAN_PAGE`] in a lean world (P301a).
fn world_page_shape(a: ArrayShape) -> ArrayShape {
    lean_shape(a, LEAN_PAGE)
}

/// The detail array's shape, its layers no bigger than [`LEAN_DETAIL`] in a lean world (P301a).
fn world_detail_shape(a: ArrayShape) -> ArrayShape {
    lean_shape(a, LEAN_DETAIL)
}

fn lean_shape(a: ArrayShape, cap: u32) -> ArrayShape {
    if !world_lean() {
        return a;
    }
    let (width, height) = capped_size((a.width, a.height), cap);
    ArrayShape { width, height, layers: array_layers(a.layers, width, height), mips: 32 - width.max(height).leading_zeros() }
}

/// The pages of a world's maps (MD31) as [`upload_world_paged`] lays them out: the layers of each
/// page array ([`Packed::array`]), in order, a map's pages from its [`Packed::first_page`] on.
fn world_page_layers<'a>(w: &'a WorldPaint, packed: &[Option<Packed>]) -> Vec<Vec<&'a Texture>> {
    let mut arrays: Vec<Vec<&Texture>> = vec![Vec::new(); w.array_sizes(packed).len().max(1)];
    for (t, at) in w.tiles.iter().zip(packed) {
        if let (Some(p), Some(at)) = (&t.pages, at) {
            let array = &mut arrays[at.array as usize];
            debug_assert_eq!(array.len() as u32, at.first_page);
            array.extend(p.pages.iter());
            // A disc map's modulate pages right after its baked ones (MD35).
            if let Some(sharp) = t.sharp() {
                array.extend(sharp.modulate.iter());
            }
        }
    }
    arrays
}

/// The layers of every packed disc map's splat (MD35) in one array, and each map's first layer in
/// it: a splat pass reads layer `first + Pass::texture`.
fn world_splat_layers<'a>(w: &'a WorldPaint, packed: &[Option<Packed>]) -> (Vec<&'a Texture>, Vec<Option<u32>>) {
    let mut layers = Vec::new();
    let firsts = w
        .tiles
        .iter()
        .zip(packed)
        .map(|(t, at)| {
            let sharp = t.sharp().filter(|_| at.is_some())?;
            let first = layers.len() as u32;
            layers.extend(sharp.splat.textures.iter());
            Some(first)
        })
        .collect();
    (layers, firsts)
}

/// The maps of a world whose roads and ruts [`world_meshes`] joins (V115): each packed disc map with
/// a sharp splat (MD35) and screen-space meshes, by its index in the world.
pub fn world_mesh_tiles(w: &WorldPaint, packed: &[Option<Packed>]) -> Vec<usize> {
    w.tiles
        .iter()
        .zip(packed)
        .enumerate()
        .filter(|(_, (t, at))| at.is_some() && t.sharp().is_some_and(|s| s.splat.meshes.is_some()))
        .map(|(i, _)| i)
        .collect()
}

/// Every disc map's screen-space meshes in a world as one set (V115), each moved by its map's offset,
/// as [`Renderer::set_ground_streamed`] draws them round each eye; `None` for a world with none.
pub fn world_meshes(w: &WorldPaint, packed: &[Option<Packed>]) -> Option<crate::ground_mesh::GroundMeshes> {
    let tiles = world_mesh_tiles(w, packed);
    crate::ground_mesh::GroundMeshes::joined(tiles.iter().filter_map(|&i| Some((w.tiles[i].sharp()?.splat.meshes.as_ref()?, w.tiles[i].at))))
}

/// How many textures a world's ground binds in its group 1: the light map, the first page array, the
/// leaves, the details, the other page arrays and the splat layers.
fn world_textures(w: &WorldPaint, packed: &[Option<Packed>]) -> usize {
    3 + w.array_sizes(packed).len().max(1) + usize::from(world_splat_array(w, packed).is_some()) + 1
}

/// The binding of a world's far atlas (P283): after its splat layers, or its last page array.
fn far_binding(w: &WorldPaint, packed: &[Option<Packed>]) -> u32 {
    splat_binding(w, packed) + u32::from(world_splat_array(w, packed).is_some())
}

/// Every map's far pages ([`crate::terrain::FarPaint`]) as one picture, [`crate::terrain::FAR_PAGE`]
/// pixels a page, this many pages across (and as many down at most).
fn far_atlas_cols(w: &WorldPaint) -> u32 {
    let n: usize = w.far.pages.iter().map(Vec::len).sum();
    ((n as f64).sqrt().ceil() as u32).max(1)
}

/// The array of a world's disc maps' splat layers as [`Renderer::set_ground_streamed`] uploads it
/// (MD35), or `None` for a world with no disc map on the GPU.
pub fn world_splat_array(w: &WorldPaint, packed: &[Option<Packed>]) -> Option<ArrayShape> {
    let (layers, _) = world_splat_layers(w, packed);
    (!layers.is_empty()).then(|| array_shape(&layers))
}

/// A world's paint (MD9) for its shader, each page array a pool of `pool` layers (P283,
/// [`WorldPaint::pool`]): the maps whose pages are here take a run each, in the world's order, as
/// long as there is room; the rest, and maps whose pages are [`Pages::hollow`], read their far
/// pages from the far atlas. A leaf image stacks the maps' leaves (a leaf's red and green its page's
/// layer + 1, blue and alpha its far page + 1, low byte first; 0 for none), and their detail maps
/// are a second array. The views in binding order: the first page array, the leaves, the details,
/// the other page arrays, the splat layers and the far atlas.
fn upload_world_paged(device: &wgpu::Device, queue: &wgpu::Queue, w: &WorldPaint, packed: &[Option<Packed>], pool: &[u32]) -> (Vec<wgpu::TextureView>, PagedPaint) {
    let sizes = w.array_sizes(packed);
    let mut paged = PagedPaint {
        arrays: Vec::new(),
        free: pool.iter().map(|&n| vec![(0, n)]).collect(),
        capacity: pool.to_vec(),
        leaves: device.create_texture(&wgpu::TextureDescriptor {
            label: Some("world ground page of each leaf"),
            size: wgpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        }),
        tiles: Vec::new(),
        warm: Vec::new(),
    };
    // The far atlas's runs, in the world's order.
    let mut far_next = 0u32;
    for (i, (t, at)) in w.tiles.iter().zip(packed).enumerate() {
        let far_pages = w.far.pages.get(i).map_or(0, Vec::len) as u32;
        let far = (far_pages > 0).then_some(far_next);
        far_next += far_pages;
        let tile = match (&t.pages, at) {
            (Some(p), Some(at)) => Some(PagedTile {
                array: at.array,
                layers: w.layers_of(i),
                across: p.across,
                along: p.along,
                row: at.row,
                page_of: p.page_of.clone(),
                far,
                held: None,
                shown: false,
            }),
            _ => None,
        };
        paged.tiles.push(tile);
    }
    // Each array, its layers the size of its pages.
    let mut arrays = Vec::new();
    for (k, &size) in sizes.iter().enumerate() {
        let (pw, ph) = if world_lean() { capped_size(size, LEAN_PAGE) } else { size };
        let layers = array_layers(pool.get(k).copied().unwrap_or(1).max(1), pw, ph);
        let mips = 32 - pw.max(ph).leading_zeros();
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("world ground pages"),
            size: wgpu::Extent3d { width: pw, height: ph, depth_or_array_layers: layers },
            mip_level_count: mips,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        arrays.push(texture.create_view(&wgpu::TextureViewDescriptor { dimension: Some(wgpu::TextureViewDimension::D2Array), ..Default::default() }));
        paged.arrays.push((texture, (pw, ph), mips));
    }
    if arrays.is_empty() {
        arrays.push(upload_array(device, queue, "world ground pages", &[]));
    }
    // The maps here, written in.
    for (i, t) in w.tiles.iter().enumerate() {
        let Some(p) = t.pages.as_ref().filter(|p| p.here()) else { continue };
        if t.sharp().is_some_and(|s| s.modulate.iter().any(|m| m.rgba.is_empty())) {
            continue;
        }
        let Some(first) = paged.take(i) else { continue };
        let Some(Some(slot)) = paged.tiles.get(i) else { continue };
        let (texture, size, mips_n) = &paged.arrays[slot.array as usize];
        let layers = p.pages.iter().chain(t.sharp().map_or(&[][..], |s| &s.modulate[..]));
        for (k, page) in layers.enumerate() {
            for (level, (lw, lh, px)) in page_layer_mips(page, *size).iter().enumerate().take(*mips_n as usize) {
                write_layer(queue, texture, level as u32, first + k as u32, (*lw, *lh), 4, px);
            }
        }
        paged.tiles[i].as_mut().expect("checked").shown = true;
    }
    // The leaf image.
    let placed: Vec<&PagedTile> = paged.tiles.iter().flatten().collect();
    let width = placed.iter().map(|t| t.across).max().unwrap_or(1).max(1);
    let height = placed.iter().map(|t| t.row + t.along).max().unwrap_or(1).max(1);
    paged.leaves = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("world ground page of each leaf"),
        size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    for i in 0..paged.tiles.len() {
        paged.write_leaves(queue, i);
    }
    let leaves = paged.leaves.create_view(&Default::default());
    // The details, every packed map's, and the splat layers, as before.
    let placed: Vec<(&Pages, Packed)> = w.tiles.iter().zip(packed).filter_map(|(t, p)| Some((t.pages.as_ref()?, (*p)?))).collect();
    let details: Vec<&Texture> = placed.iter().filter_map(|(p, _)| p.detail.as_ref()).collect();
    let details = upload_array_shaped(device, queue, "world ground detail", &details, world_detail_shape(array_shape(&details)));
    let (splats, _) = world_splat_layers(w, packed);
    // B114: the GS's own alpha, as `splat_passes_wgsl` reads it.
    let splats: Vec<Texture> = splats.into_iter().map(crate::splat::gs_texture).collect();
    let splats: Vec<&Texture> = splats.iter().collect();
    let splats = (!splats.is_empty()).then(|| upload_array(device, queue, "world splat layers", &splats));
    // The far atlas.
    let cols = far_atlas_cols(w) as usize;
    let side = cols * crate::terrain::FAR_PAGE;
    let mut rgba = vec![0u8; side * side * 4];
    for (n, page) in w.far.pages.iter().flatten().enumerate() {
        let (ox, oy) = ((n % cols) * crate::terrain::FAR_PAGE, (n / cols) * crate::terrain::FAR_PAGE);
        for y in 0..page.height.min(crate::terrain::FAR_PAGE) {
            let from = y * page.width * 4;
            let to = ((oy + y) * side + ox) * 4;
            let len = page.width.min(crate::terrain::FAR_PAGE) * 4;
            if from + len <= page.rgba.len() {
                rgba[to..to + len].copy_from_slice(&page.rgba[from..from + len]);
            }
        }
    }
    let far = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("world far pages"),
        size: wgpu::Extent3d { width: side as u32, height: side as u32, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    write_layer(queue, &far, 0, 0, (side as u32, side as u32), 4, &rgba);
    let mut arrays = arrays.into_iter();
    let first = arrays.next().expect("one at least");
    let views = [first, leaves, details].into_iter().chain(arrays).chain(splats).chain(std::iter::once(far.create_view(&Default::default()))).collect();
    (views, paged)
}

/// One of a world's page arrays as [`upload_world_paged`] makes it, empty, and its view (P307).
fn paged_array(device: &wgpu::Device, (pw, ph): (u32, u32), layers: u32, mips: u32) -> (wgpu::Texture, wgpu::TextureView) {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("world ground pages"),
        size: wgpu::Extent3d { width: pw, height: ph, depth_or_array_layers: layers },
        mip_level_count: mips,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    let view = texture.create_view(&wgpu::TextureViewDescriptor { dimension: Some(wgpu::TextureViewDimension::D2Array), ..Default::default() });
    (texture, view)
}

/// The baked light map's tiles as one grey image, for the ground's shader.
fn upload_shadow(device: &wgpu::Device, queue: &wgpu::Queue, s: &crate::splat::Shadow) -> wgpu::TextureView {
    let across = s.across.max(1);
    let rows = s.tiles.len() / across;
    let (tw, th) = s.tiles.first().map_or((1, 1), |t| (t.width.max(1), t.height.max(1)));
    let (w, h) = (tw * across, th * rows.max(1));
    let mut px = vec![128u8; w * h];
    for (i, tile) in s.tiles.iter().enumerate().take(across * rows) {
        let (ox, oy) = ((i % across) * tw, (i / across) * th);
        if tile.width == 0 || tile.height == 0 {
            continue;
        }
        for y in 0..th {
            for x in 0..tw {
                let (sx, sy) = (x * tile.width / tw, y * tile.height / th);
                // B114: what the original multiplies by, from the texel's alpha.
                px[(oy + y) * w + ox + x] = crate::splat::Shadow::strength(tile.rgba[(sy * tile.width + sx) * 4 + 3]);
            }
        }
    }
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("light map"),
        size: wgpu::Extent3d {
            width: w as u32,
            height: h as u32,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::R8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    write_layer(queue, &texture, 0, 0, (w as u32, h as u32), 1, &px);
    texture.create_view(&Default::default())
}

/// A model's strips as the GPU draws them: three vertices a triangle, by the same ADC rule as
/// [`Model::triangles`], gathered per level of detail and per material, opaque runs first.
fn strips_of(model: &Model, material_of: &[usize], blended: impl Fn(usize) -> bool) -> (Vec<MeshVertex>, Vec<Vec<Range>>) {
    let groups = model.meshes.iter().map(|m| m.group + 1).max().unwrap_or(0).max(model.groups).max(1);
    let mut vertices = Vec::new();
    let mut out = Vec::with_capacity(groups);
    for g in 0..groups {
        let mut runs: Vec<(bool, usize, usize)> = model
            .meshes
            .iter()
            .enumerate()
            .filter(|(_, m)| m.group == g)
            .map(|(i, m)| {
                let material = material_of.get(m.material).copied().unwrap_or(0);
                (blended(material), material, i)
            })
            .collect();
        runs.sort();
        let mut ranges: Vec<Range> = Vec::new();
        for (blend, material, mesh) in runs {
            let start = vertices.len() as u32;
            for strip in &model.meshes[mesh].strips {
                for i in 2..strip.verts.len() {
                    if strip.verts[i].adc {
                        continue;
                    }
                    for v in &strip.verts[i - 2..=i] {
                        vertices.push(MeshVertex {
                            pos: [v.pos.x, v.pos.y, v.pos.z],
                            normal: [v.normal.x, v.normal.y, v.normal.z],
                            uv: v.uv,
                            color: v.color,
                            node: v.node.min(u32::MAX as usize) as u32,
                        });
                    }
                }
            }
            let count = vertices.len() as u32 - start;
            match ranges.last_mut() {
                Some(r) if r.material == material && r.start + r.count == start => r.count += count,
                _ if count > 0 => ranges.push(Range {
                    material,
                    start,
                    count,
                    blended: blend,
                }),
                _ => {}
            }
        }
        out.push(ranges);
    }
    (vertices, out)
}

/// A four-bit mask of a chunk's coarser sides as [`lod_indices`] wants them.
fn sides(mask: usize) -> [bool; 4] {
    [mask & 1 != 0, mask & 2 != 0, mask & 4 != 0, mask & 8 != 0]
}

/// The rect a frame's picture fills in its target (P240): the frame, and past it as far as `bleed`
/// (left, top, right, bottom) reaches, kept inside the target.
fn picture_rect(target: &Target, [l, t, r, b]: [u32; 4]) -> [u32; 4] {
    let [fx, fy, fw, fh] = target.frame;
    let (x0, y0) = (fx.saturating_sub(l), fy.saturating_sub(t));
    let (x1, y1) = ((fx + fw + r).min(target.size.0), (fy + fh + b).min(target.size.1));
    [x0.min(x1), y0.min(y1), x1.saturating_sub(x0), y1.saturating_sub(y0)]
}

/// A view's rect, in the frame's pixels, in the target's (P240): each of its edges on the frame's
/// edge moved out to [`picture_rect`]'s, so a full-screen view, or a split's outer edges, run on
/// into the bleed.
fn view_rect(target: &Target, bleed: [u32; 4], [x, y, w, h]: [u32; 4]) -> [u32; 4] {
    let ([fx, fy, fw, fh], s) = (target.frame, target.scale.max(1));
    let [px, py, pw, ph] = picture_rect(target, bleed);
    let (mut x0, mut y0, mut x1, mut y1) = (fx + x * s, fy + y * s, fx + (x + w) * s, fy + (y + h) * s);
    if x == 0 {
        x0 = x0.min(px);
    }
    if y == 0 {
        y0 = y0.min(py);
    }
    if (x + w) * s >= fw {
        x1 = x1.max(px + pw);
    }
    if (y + h) * s >= fh {
        y1 = y1.max(py + ph);
    }
    [x0, y0, x1 - x0, y1 - y0]
}

/// World to clip for a view of this shape, with its far plane at `far`, depth running 0 to 1 from
/// near to far.
fn view_projection(camera: &Camera, width: u32, height: u32, far: f32) -> M4 {
    let aspect = width.max(1) as f32 / height.max(1) as f32;
    M4::look_at(camera.eye, camera.at, camera.up()).mul(M4::perspective(camera.fov, aspect, camera.near, far.max(camera.near * 2.0)))
}

/// [`view_projection`] as the GPU draws it: depth reversed, 1 at the near plane and 0 at the far one.
fn reversed(vp: M4) -> M4 {
    let mut m = vp.0;
    for row in &mut m {
        row[2] = row[3] - row[2];
    }
    M4(m)
}

/// What one view draws (V32): what its frustum holds, no further than its reach, and nothing too
/// small to make a pixel.
pub struct Cull {
    planes: [[f32; 4]; 6],
    eye: V3,
    reach: f32,
    focal: f32,
}

impl Cull {
    /// The cull of `camera` drawn `width` by `height` pixels under `graphics`, for a map `span` feet
    /// across and a scene lit (and fogged) by `light`.
    pub fn of(camera: &Camera, width: u32, height: u32, graphics: Graphics, light: &Lighting, span: f32) -> Cull {
        let vp = view_projection(camera, width, height, graphics.far_clip(light, span));
        Cull {
            planes: frustum(&vp),
            eye: camera.eye,
            reach: graphics.fog(light, span).reach,
            focal: camera.focal(height.max(1) as usize),
        }
    }

    /// Whether a sphere is in view: inside the frustum and not past the reach.
    pub fn sees(&self, centre: V3, radius: f32) -> bool {
        centre.sub(self.eye).len() - radius <= self.reach && sees(&self.planes, centre, radius)
    }

    /// Whether a sphere is wholly in view: inside every plane of the frustum and within the reach.
    pub fn holds(&self, centre: V3, radius: f32) -> bool {
        centre.sub(self.eye).len() + radius <= self.reach && self.planes.iter().all(|p| p[0] * centre.x + p[1] * centre.y + p[2] * centre.z + p[3] >= radius)
    }

    /// How far the camera is from a sphere's surface; 0 inside it.
    pub fn distance(&self, centre: V3, radius: f32) -> f32 {
        (centre.sub(self.eye).len() - radius).max(0.0)
    }

    /// Whether a sphere is at least `pixels` across on screen.
    pub fn big_enough(&self, centre: V3, radius: f32, pixels: f32) -> bool {
        2.0 * radius * self.focal >= pixels * centre.sub(self.eye).len()
    }
}

/// The frustum's planes out of a row-vector world-to-clip matrix: left, right, bottom, top, near, far,
/// as `(normal, offset)` with the inside where `normal . p + offset >= 0`.
fn frustum(vp: &M4) -> [[f32; 4]; 6] {
    let m = vp.0;
    let col = |k: usize| [m[0][k], m[1][k], m[2][k], m[3][k]];
    let (x, y, z, w) = (col(0), col(1), col(2), col(3));
    let plane = |a: [f32; 4], s: f32, b: [f32; 4]| {
        let p = [a[0] + s * b[0], a[1] + s * b[1], a[2] + s * b[2], a[3] + s * b[3]];
        let n = (p[0] * p[0] + p[1] * p[1] + p[2] * p[2]).sqrt().max(1e-12);
        [p[0] / n, p[1] / n, p[2] / n, p[3] / n]
    };
    [plane(w, 1.0, x), plane(w, -1.0, x), plane(w, 1.0, y), plane(w, -1.0, y), plane(z, 0.0, z), plane(w, -1.0, z)]
}

fn sees(planes: &[[f32; 4]; 6], c: V3, r: f32) -> bool {
    planes.iter().all(|p| p[0] * c.x + p[1] * c.y + p[2] * c.z + p[3] >= -r)
}

impl Renderer {
    /// A renderer with no window, drawing offscreen in [`OFFSCREEN`]: for the tests and `--headless`.
    /// Fails with the reason where there is no adapter to draw with.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn headless() -> Result<Renderer, String> {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            force_fallback_adapter: false,
            compatible_surface: None,
            ..Default::default()
        }))
        .map_err(|e| format!("no GPU adapter: {e}"))?;
        Renderer::new(&adapter, OFFSCREEN)
    }

    /// A renderer on `adapter`, drawing into textures of `format`: [`Renderer::request`], waited for.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn new(adapter: &wgpu::Adapter, format: wgpu::TextureFormat) -> Result<Renderer, String> {
        pollster::block_on(Renderer::request(adapter, format))
    }

    /// A renderer on `adapter`, drawing into textures of `format`, once the device is granted. The
    /// one wait in making a renderer; a browser cannot block on it, so it is a future its page drives
    /// (P48), where the desktop waits on it in [`Renderer::new`].
    pub async fn request(adapter: &wgpu::Adapter, format: wgpu::TextureFormat) -> Result<Renderer, String> {
        Renderer::request_watched(adapter, format, None).await
    }

    /// [`Renderer::request`], with `watcher` handed a validation error scope around making the
    /// renderer and around each create it makes later (P257).
    pub async fn request_watched(adapter: &wgpu::Adapter, format: wgpu::TextureFormat, watcher: Option<Watcher>) -> Result<Renderer, String> {
        let info = adapter.get_info();
        // WebGL2's limits, raised to the size of texture this adapter can take: what is drawn here can
        // be drawn in a browser.
        let mut limits = wgpu::Limits::downlevel_webgl2_defaults().using_resolution(adapter.limits());
        // And to as many array layers as it has: a world's ground pages (MD15: a disc map's baked
        // paint is 144 of them) need more than WebGL2's 256; a device with fewer draws the maps past
        // them in dirt ([`WorldPaint::pack`]).
        limits.max_texture_array_layers = limits.max_texture_array_layers.max(adapter.limits().max_texture_array_layers);
        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor {
                label: Some("openmx"),
                // Timestamps where the adapter has them, for the render scale's judging (V122).
                required_features: adapter.features() & wgpu::Features::TIMESTAMP_QUERY,
                required_limits: limits,
                ..Default::default()
            })
            .await
            .map_err(|e| format!("{}: no device: {e}", info.name))?;
        let adapter_name = format!("{} ({:?})", info.name, info.backend);
        let made = watch(&device, watcher.as_ref(), "making the renderer");

        let mesh_module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("mesh"),
            source: wgpu::ShaderSource::Wgsl(mesh_wgsl().into()),
        });
        let view_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("view"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: true,
                        min_binding_size: wgpu::BufferSize::new(std::mem::size_of::<ViewUniform>() as u64),
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::VERTEX,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                shadows::layout_entries()[0].clone(),
                shadows::layout_entries()[1].clone(),
                shadows::layout_entries()[2].clone(),
            ],
        });
        let material_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("material"),
            entries: &[
                uniform_entry(0, wgpu::ShaderStages::VERTEX_FRAGMENT),
                texture_entry(1, true, wgpu::TextureViewDimension::D2),
                sampler_entry(2),
            ],
        });
        let mesh_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("mesh"),
            bind_group_layouts: &[Some(&view_layout), Some(&material_layout)],
            immediate_size: 0,
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("repeat"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            address_mode_w: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });
        // A device without anisotropic filtering takes 1 (wgpu would clamp it there anyway).
        let anisotropy_most =
            if adapter.get_downlevel_capabilities().flags.contains(wgpu::DownlevelFlags::ANISOTROPIC_FILTERING) { ANISOTROPY_MAX } else { 1 };
        let samplers = HashMap::from([(REPEAT, texture_sampler(&device, REPEAT, anisotropy_most))]);
        let clamp_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("clamp"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let white = upload_texture(
            &device,
            &queue,
            &Texture {
                width: 1,
                height: 1,
                rgba: vec![255; 4],
            },
        );

        // The sky: six faces as one array texture, and a triangle over the view that looks them up.
        let sky_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("sky"),
            entries: &[
                texture_entry(0, true, wgpu::TextureViewDimension::D2Array),
                sampler_entry(1),
                texture_entry(2, true, wgpu::TextureViewDimension::D2Array),
                uniform_entry(3, wgpu::ShaderStages::FRAGMENT),
            ],
        });
        let sky_module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("sky"),
            source: wgpu::ShaderSource::Wgsl(SKY_WGSL.into()),
        });
        let sky_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("sky"),
            bind_group_layouts: &[Some(&view_layout), Some(&sky_layout)],
            immediate_size: 0,
        });
        let sky_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("sky"),
            layout: Some(&sky_pipeline_layout),
            vertex: wgpu::VertexState {
                module: &sky_module,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: Some(depth_state(false, wgpu::CompareFunction::Always)),
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &sky_module,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(format.into())],
            }),
            multiview_mask: None,
            cache: None,
        });
        let sky_mix = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("sky mix"),
            size: 16,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        queue.write_buffer(&sky_mix, 0, bytemuck::cast_slice(&[0.0f32; 4]));
        let none = sky_faces(&device, &queue, None);
        let sky_views = [none.clone(), none];
        let sky_bind = sky_bind_group(&device, &sky_layout, &clamp_sampler, &sky_views, &sky_mix);

        // The overlay and the blit: images read texel for texel and laid over the target.
        let place_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("place"),
            entries: &[
                texture_entry(0, false, wgpu::TextureViewDimension::D2),
                texture_entry(1, false, wgpu::TextureViewDimension::D2),
                uniform_entry(2, wgpu::ShaderStages::FRAGMENT),
            ],
        });
        let place_module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("place"),
            source: wgpu::ShaderSource::Wgsl(PLACE_WGSL.into()),
        });
        let place_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("place"),
            bind_group_layouts: &[Some(&place_layout)],
            immediate_size: 0,
        });
        let place_pipeline = |entry: &str, blend: Option<wgpu::BlendState>, depth: bool| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(entry),
                layout: Some(&place_pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &place_module,
                    entry_point: Some("vs"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: depth.then(|| depth_state(false, wgpu::CompareFunction::Always)),
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &place_module,
                    entry_point: Some(entry),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let multiply = wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::Zero,
            dst_factor: wgpu::BlendFactor::Src,
            operation: wgpu::BlendOperation::Add,
        };
        let add = wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::One,
            dst_factor: wgpu::BlendFactor::One,
            operation: wgpu::BlendOperation::Add,
        };
        let overlay_mul = place_pipeline(
            "fs_mul",
            Some(wgpu::BlendState {
                color: multiply,
                alpha: multiply,
            }),
            true,
        );
        let overlay_add = place_pipeline("fs_add", Some(wgpu::BlendState { color: add, alpha: add }), true);
        let blit_pipeline = place_pipeline("fs_blit", None, false);

        let palette_rows = 16;
        let palette = palette_texture(&device, palette_rows);
        let view_capacity = 4;
        let view_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("views"),
            size: VIEW_STRIDE * view_capacity,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let mut sun = shadows::SunMaps::new(&device, &mesh_module, &material_layout);
        sun.rebind(&device, &view_buffer, &palette);
        let view_bind = view_bind_group(&device, &view_layout, &view_buffer, &palette, &sun);
        let instance_capacity = 4096;
        let instances = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("instances"),
            size: instance_capacity * std::mem::size_of::<InstanceRaw>() as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let sprites = sprite::Sprites::new(&device, &queue, format, &clamp_sampler);
        let upscale = scale::Upscale::new(&device, format);
        let timer = timer::Timer::new(&device, &queue);
        Ok(Renderer {
            device,
            queue,
            format,
            adapter: adapter_name,
            mesh_module,
            view_layout,
            material_layout,
            mesh_layout,
            pipelines: HashMap::new(),
            sky_pipeline,
            sky_layout,
            sky_bind,
            sky_mix,
            sky_has: [false; 2],
            sky_share: 0.0,
            has_sky: false,
            view_skies: Vec::new(),
            sky_cubes: HashMap::new(),
            view_lights: Vec::new(),
            place_layout,
            overlay_mul,
            overlay_add,
            blit_pipeline,
            sampler,
            clamp_sampler,
            samplers,
            anisotropy: anisotropy_most,
            anisotropy_most,
            white,
            textures: HashMap::new(),
            materials: Vec::new(),
            material_ids: HashMap::new(),
            animated: Vec::new(),
            models: Vec::new(),
            model_ids: HashMap::new(),
            // Entry 0 is the identity: what places a vertex whose node a pose does not reach, as
            // `skin::skin` leaves such a vertex where it is.
            statics: vec![flat(M4::IDENTITY)],
            statics_written: 0,
            palette,
            palette_rows,
            dynamic: Vec::new(),
            view_buffer,
            view_capacity,
            view_bind,
            instances,
            instance_capacity,
            depth: None,
            overlay: None,
            ground: None,
            props: Vec::new(),
            grove: None,
            groves: Vec::new(),
            graphics: Graphics::default(),
            span: 0.0,
            prop_fade: None,
            wrap: None,
            copy_slots: std::collections::HashMap::new(),
            scratch: Vec::new(),
            batches: Vec::new(),
            flat: Vec::new(),
            blit: None,
            sprites,
            upscale,
            render_scale: 1.0,
            timer,
            parts_off: PartsOff::default(),
            sharp_reach: SHARP_EVERYWHERE,
            pages_unlit: false,
            display_blend: false,
            first_join: None,
            plant_models: HashSet::new(),
            bleed: [0; 4],
            particles: None,
            glows: None,
            sun,
            over: false,
            drawn_kinds: std::sync::atomic::AtomicU64::new(0),
            lod_bias: 1.0,
            staged: watcher.is_some() && info.backend == wgpu::Backend::BrowserWebGpu,
            upload_budget: None,
            mips_off: MipsOff::default(),
            watch: { drop(made); watcher },
        })
    }

    /// A validation error scope around what follows until the result is dropped, handed to the
    /// [`Watcher`] then with `what` (P257); nothing without one.
    fn watched(&self, what: &'static str) -> Watch {
        watch(&self.device, self.watch.as_ref(), what)
    }

    /// The frame's next stage, `what` (P336): where [`Renderer::staged`], what `encoder` holds so far
    /// is submitted inside `scope`, and `encoder` and `scope` begin again, the scope named `what`.
    /// WebKit says only "encoder state is invalid" of an encoder any command in it broke, whatever
    /// that was, so this way the stage that broke it is named. Elsewhere one encoder holds the frame.
    fn stage(&self, encoder: &mut wgpu::CommandEncoder, scope: &mut Option<Watch>, what: &'static str) {
        if !self.staged {
            return;
        }
        let done = std::mem::replace(encoder, self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some(what) }));
        self.queue.submit([done.finish()]);
        drop(scope.take());
        *scope = Some(self.watched(what));
    }

    /// The scene's props, drawn in every frame from now on.
    pub fn set_scene(&mut self, scene: &Scene) {
        self.props = scene
            .models
            .iter()
            .map(|p| Prop {
                name: p.model.clone(),
                model: None,
                at: p.transform(),
                owner: SCENE,
                moved: false,
            })
            .collect();
        self.grove = scene.ecosystem.clone();
        self.groves.clear();
        self.sun.world.generation += 1;
        self.sun.tint = scene.shadow_tint();
    }

    /// Draw the scene's prop `k` (its index in the models [`Renderer::set_scene`] was given) at `at`
    /// from now on: a knocked prop where its body is (S131).
    pub fn move_scene_prop(&mut self, k: usize, at: M4) {
        if let Some(p) = self.props.get_mut(k).filter(|p| p.owner == SCENE) {
            p.at = at;
            if !p.moved {
                p.moved = true;
                self.sun.world.generation += 1;
            }
        }
    }

    /// Let `owner`'s props `ks` (their indices in what [`Renderer::set_scene`] or
    /// [`Renderer::add_props`] was given) cast as movers from now on (V132): a knockable prop casts
    /// its shadow from the load, standing, as it does once struck, and is left out of the baked world
    /// map that it may leave.
    pub fn loose_props(&mut self, owner: u32, ks: &[usize]) {
        let mut changed = false;
        for (k, p) in self.props.iter_mut().filter(|p| p.owner == owner).enumerate() {
            if !p.moved && ks.contains(&k) {
                p.moved = true;
                changed = true;
            }
        }
        if changed {
            self.sun.world.generation += 1;
        }
    }

    /// The owner [`Renderer::set_scene`]'s props go under, for [`Renderer::loose_props`].
    pub const SCENE_PROPS: u32 = SCENE;

    /// Draw `owner`'s prop `k` (its index in the props [`Renderer::add_props`] was given) at `at` from
    /// now on: a world tile's knocked prop where its body is (MD153).
    pub fn move_owned_prop(&mut self, owner: u32, k: usize, at: M4) {
        if let Some(p) = self.props.iter_mut().filter(|p| p.owner == owner).nth(k) {
            p.at = at;
            if !p.moved {
                p.moved = true;
                self.sun.world.generation += 1;
            }
        }
    }

    /// More props drawn in every frame from now on, and a grove, as `owner`'s (MD15: a world tile's,
    /// already moved to where the tile is), until [`Renderer::drop_owner`] lets them go.
    pub fn add_props(&mut self, owner: u32, props: &[crate::scene::Placement], grove: Option<crate::eco::Grove>) {
        let lod = self.grove.as_ref().or(self.groves.first().map(|(_, g)| g)).map(|g| (g.lod, g.foliage));
        self.props.extend(props.iter().map(|p| Prop { name: p.model.clone(), model: None, at: p.transform(), owner, moved: false }));
        self.sun.world.generation += 1;
        if let Some(mut g) = grove {
            if let Some((lod, foliage)) = lod {
                (g.lod, g.foliage) = (lod, foliage);
            }
            self.groves.push((owner, g));
        }
    }

    /// Stop drawing what `owner` added, and let go of its models and textures on the GPU: the
    /// models named, and every material painted with one of the textures. Their places stay, empty,
    /// so every other index still means what it did; a model asked for again is uploaded again.
    pub fn drop_owner(&mut self, owner: u32, models: &[String], textures: std::ops::Range<usize>) {
        self.props.retain(|p| p.owner != owner);
        self.groves.retain(|(o, _)| *o != owner);
        self.sun.world.generation += 1;
        for name in models {
            if let Some(Some(id)) = self.model_ids.remove(name) {
                // Its place stays, so every later model keeps its index; its vertices go.
                let m = &mut self.models[id];
                m.vertices = self.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("dropped model"),
                    size: 4,
                    usage: wgpu::BufferUsages::VERTEX,
                    mapped_at_creation: false,
                });
                m.groups.clear();
            }
        }
        if textures.is_empty() {
            return;
        }
        let gone: Vec<(MaterialKey, usize)> = self
            .material_ids
            .iter()
            .filter(|(k, _)| k.texture.is_some_and(|t| textures.contains(&t)))
            .map(|(k, &id)| (*k, id))
            .collect();
        if !gone.is_empty() {
            // A bind group holds its texture; one painted plain white in its place lets it go.
            let blank = self.blank_material();
            for (key, id) in gone {
                self.animated.retain(|a| a.id != id);
                self.material_ids.remove(&key);
                self.materials[id].bind = blank.clone();
                self.materials[id].rest = None;
                self.materials[id].source = None;
            }
        }
        self.textures.retain(|&(t, _), _| !textures.contains(&t));
    }

    /// A material bind group with no texture of its own, for a dropped material's place.
    fn blank_material(&self) -> wgpu::BindGroup {
        let uniform = MaterialUniform { constant: [128.0; 4], cutoff: 0.0, shading: 0, coverage: 0, below: 256.0, lod: [0.0; 4] };
        let buffer = self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("dropped material"),
            contents: bytemuck::bytes_of(&uniform),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("dropped material"),
            layout: &self.material_layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: buffer.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&self.white) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&self.sampler) },
            ],
        })
    }

    /// The ground's bind group: its textures under the textured sampler (V83: a splat's layers, a
    /// map's terrain pages, MD31 the first filtered anisotropically) and the shadow; the roads' and
    /// ruts' targets are group 2's (V89).
    fn ground_bind(
        &self,
        layout: &wgpu::BindGroupLayout,
        shadow: &wgpu::TextureView,
        views: &[wgpu::TextureView],
    ) -> wgpu::BindGroup {
        let mut entries = vec![
            wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::Sampler(&self.samplers[&REPEAT]) },
            wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&self.clamp_sampler) },
            wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(shadow) },
        ];
        for (i, v) in views.iter().enumerate() {
            entries.push(wgpu::BindGroupEntry { binding: 3 + i as u32, resource: wgpu::BindingResource::TextureView(v) });
        }
        self.device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("ground"), layout, entries: &entries })
    }

    /// How far every model's and the ground's textures are filtered anisotropically from now on
    /// (V83's Texture Filtering): 1 is off, up to [`ANISOTROPY_MAX`], and no more than this device
    /// does. Every sampler is made again and every bind group holding one with it, so it takes the
    /// next frame; the same value again does nothing.
    pub fn set_anisotropy(&mut self, anisotropy: u16) {
        let anisotropy = anisotropy.clamp(1, self.anisotropy_most);
        if anisotropy == self.anisotropy {
            return;
        }
        self.anisotropy = anisotropy;
        let keys: Vec<SamplerKey> = self.samplers.keys().copied().collect();
        for key in keys {
            let sampler = texture_sampler(&self.device, key, anisotropy);
            self.samplers.insert(key, sampler);
        }
        for i in 0..self.materials.len() {
            let Some(source) = &self.materials[i].source else { continue };
            let bind = self.material_bind(source, &source.solid);
            let rest = source.rest.as_ref().map(|b| self.material_bind(source, b));
            let m = &mut self.materials[i];
            m.bind = bind;
            if let (Some(r), Some(b)) = (&mut m.rest, rest) {
                r.0 = b;
            }
            if let Some(s) = &mut m.source {
                s.anisotropy = anisotropy;
            }
        }
        self.rebind_frames();
        if let Some(g) = &self.ground {
            let views = g.paged.as_ref().map_or_else(|| g.textures.clone(), |p| p.warm_views(&g.textures));
            let bind = self.ground_bind(&g.layout, &g.shadow, &views);
            let g = self.ground.as_mut().expect("just read");
            g.bind = bind;
            g.anisotropy = anisotropy;
            if let Some(m) = &mut g.meshes {
                m.set_sampler(&self.device, &self.samplers[&CLAMPED], anisotropy);
            }
        }
    }

    /// The anisotropy the textured samplers filter with now ([`Renderer::set_anisotropy`]), and the
    /// most this device does.
    pub fn anisotropy(&self) -> (u16, u16) {
        (self.anisotropy, self.anisotropy_most)
    }

    /// The anisotropy each live material's bind groups and the ground's were last made with, the
    /// ground's after them if there is one and then each of its roads' near targets' (V91): what a
    /// test reads to see a change reach every one of them. A material reading one mip level is listed
    /// as 1, since its sampler can filter no other way.
    pub fn bound_anisotropy(&self) -> Vec<u16> {
        let materials = self.materials.iter().filter_map(|m| m.source.as_ref()).map(|s| if s.sampler.1 { 1 } else { s.anisotropy });
        let ground = self.ground.as_ref().map(|g| g.anisotropy);
        let meshes = self.ground.iter().filter_map(|g| g.meshes.as_ref()).flat_map(|m| m.bound_anisotropy());
        materials.chain(ground).chain(meshes).collect()
    }

    /// Where `owner`'s props are drawn now, in world feet: what a test reads to see a world tile's
    /// props stood at its offset (MD15).
    pub fn props_of(&self, owner: u32) -> Vec<crate::mat::V3> {
        self.props.iter().filter(|p| p.owner == owner).map(|p| p.at.point(crate::mat::V3 { x: 0.0, y: 0.0, z: 0.0 })).collect()
    }

    /// How the scene's plants change from model to picture from now on (P126's Plants switch).
    pub fn set_plant_lod(&mut self, lod: crate::eco::Lod) {
        if let Some(g) = &mut self.grove {
            g.lod = lod;
        }
        for (_, g) in &mut self.groves {
            g.lod = lod;
        }
    }

    /// How every grove's leaves are laid over what is behind them (V57), as [`Renderer::set_plant_lod`].
    pub fn set_plant_foliage(&mut self, foliage: crate::eco::Foliage) {
        if let Some(g) = &mut self.grove {
            g.foliage = foliage;
        }
        for (_, g) in &mut self.groves {
            g.foliage = foliage;
        }
    }

    /// The sky behind every view, or none: the fog's colour instead.
    pub fn set_sky(&mut self, sky: Option<&Sky>) {
        let has = sky.is_some_and(|s| s.faces.len() >= 6);
        let view = sky_faces(&self.device, &self.queue, sky.filter(|_| has));
        self.put_skies([view.clone(), view], [has; 2]);
        self.set_sky_mix(0.0);
    }

    /// Two skies to crossfade between (MD26), a combined world's across a join: `a` shown alone until
    /// [`Renderer::set_sky_mix`] gives `b` a share. A missing one is the fog's colour, as with
    /// [`Renderer::set_sky`].
    pub fn set_skies(&mut self, a: Option<&Sky>, b: Option<&Sky>) {
        let has = [a, b].map(|s| s.is_some_and(|s| s.faces.len() >= 6));
        let views = [sky_faces(&self.device, &self.queue, a.filter(|_| has[0])), sky_faces(&self.device, &self.queue, b.filter(|_| has[1]))];
        self.put_skies(views, has);
    }

    /// How much of the second sky [`Renderer::set_skies`] gave shows, 0 (none) to 1 (all of it): a
    /// uniform's worth, cheap to set every frame.
    pub fn set_sky_mix(&mut self, share: f32) {
        self.sky_share = share.clamp(0.0, 1.0);
        let has = self.sky_has.map(|h| if h { 1.0f32 } else { 0.0 });
        self.queue.write_buffer(&self.sky_mix, 0, bytemuck::cast_slice(&[self.sky_share, has[0], has[1], 0.0]));
    }

    fn put_skies(&mut self, views: [wgpu::TextureView; 2], has: [bool; 2]) {
        self.has_sky = has[0] || has[1];
        self.sky_has = has;
        self.sky_bind = sky_bind_group(&self.device, &self.sky_layout, &self.clamp_sampler, &views, &self.sky_mix);
        self.set_sky_mix(self.sky_share);
    }

    /// A view's own two skies to crossfade between (P142), as [`Renderer::set_skies`] gives every view
    /// theirs: each a number the caller keeps for it (a world's map) and the sky, which is uploaded
    /// the first time its number is seen and never again, so views moving between the same maps
    /// only re-bind. `None` puts the view back under the sky every view shares.
    pub fn set_view_skies(&mut self, view: usize, skies: Option<[(usize, Option<&Sky>); 2]>) {
        if self.view_skies.len() <= view {
            self.view_skies.resize_with(view + 1, || None);
        }
        let Some(pair) = skies else {
            self.view_skies[view] = None;
            return;
        };
        for (key, sky) in pair {
            if !self.sky_cubes.contains_key(&key) {
                let has = sky.is_some_and(|s| s.faces.len() >= 6);
                let cube = sky_faces(&self.device, &self.queue, sky.filter(|_| has));
                self.sky_cubes.insert(key, (cube, has));
            }
        }
        let keys = pair.map(|(k, _)| k);
        let cubes = keys.map(|k| self.sky_cubes[&k].clone());
        let (views, has) = ([cubes[0].0.clone(), cubes[1].0.clone()], [cubes[0].1, cubes[1].1]);
        let slot = self.view_skies[view].take();
        let (mix, share) = match slot {
            Some(s) if s.keys == keys => {
                self.view_skies[view] = Some(s);
                return;
            }
            Some(s) => (s.mix, s.share),
            None => {
                let mix = self.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("view sky mix"),
                    size: 16,
                    usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
                (mix, 0.0)
            }
        };
        let bind = sky_bind_group(&self.device, &self.sky_layout, &self.clamp_sampler, &views, &mix);
        self.view_skies[view] = Some(ViewSky { keys, has, share, mix, bind });
        self.set_view_sky_mix(view, share);
    }

    /// How much of the second of a view's own skies shows ([`Renderer::set_view_skies`]), 0 to 1, as
    /// [`Renderer::set_sky_mix`] for the shared pair. A view without its own pair is left alone.
    pub fn set_view_sky_mix(&mut self, view: usize, share: f32) {
        if let Some(Some(s)) = self.view_skies.get_mut(view) {
            s.share = share.clamp(0.0, 1.0);
            let has = s.has.map(|h| if h { 1.0f32 } else { 0.0 });
            self.queue.write_buffer(&s.mix, 0, bytemuck::cast_slice(&[s.share, has[0], has[1], 0.0]));
        }
    }

    /// How many skies the views' own pairs hold uploaded ([`Renderer::set_view_skies`]).
    pub fn view_sky_cubes(&self) -> usize {
        self.sky_cubes.len()
    }

    /// Each view's own light, in the views' order (P142): its sun, ambient and fog, and so where its
    /// far plane is. Views past the end, or all of them with none, take the frame's
    /// [`Scene3::light`].
    pub fn set_view_lights(&mut self, lights: &[Lighting]) {
        self.view_lights.clear();
        self.view_lights.extend_from_slice(lights);
    }

    /// The light view `v` was drawn with, given the frame's own.
    pub fn view_light<'a>(&'a self, v: usize, frame: &'a Lighting) -> &'a Lighting {
        self.view_lights.get(v).unwrap_or(frame)
    }

    /// The ground: its chunks, and the track's paint for it — or, without paint, the one colour `dirt`
    /// (0..255) lit by the sun.
    ///
    /// Every chunk must be the same size, a power of two, with all its corners ([`GroundChunk`]).
    pub fn set_ground(&mut self, chunks: &[GroundChunk], paint: Option<&Splat>, dirt: [f32; 3]) -> Result<(), String> {
        self.set_ground_painted(chunks, paint.map_or(GroundPaint::Bare, GroundPaint::Splat), dirt)
    }

    /// [`Renderer::set_ground`], with the ground painted by either of its two kinds of paint (MD4): a
    /// freeride track's splat, or a mod track's own terrain pages. `dirt` goes where neither reaches.
    pub fn set_ground_painted(&mut self, chunks: &[GroundChunk], paint: GroundPaint, dirt: [f32; 3]) -> Result<(), String> {
        let cells = chunks.first().map_or(1, |c| c.cells);
        if chunks.is_empty() {
            self.ground = None;
            return Ok(());
        }
        let (mut lo, mut hi) = (v3(f32::MAX, f32::MAX, f32::MAX), v3(f32::MIN, f32::MIN, f32::MIN));
        for v in chunks.iter().flat_map(|c| &c.vertices) {
            lo = v3(lo.x.min(v.pos[0]), lo.y.min(v.pos[1]), lo.z.min(v.pos[2]));
            hi = v3(hi.x.max(v.pos[0]), hi.y.max(v.pos[1]), hi.z.max(v.pos[2]));
        }
        self.set_ground_streamed(cells, paint, dirt, if lo.x <= hi.x { hi.sub(lo).len() } else { 0.0 })?;
        self.add_ground_piece(0, chunks)
    }

    /// A ground that comes and goes a piece at a time (MD17): the paint and its pipeline as
    /// [`Renderer::set_ground_painted`] makes them, no chunks yet, and `span` as the distance between
    /// the ground's two farthest points (the fog of [`Graphics::Full`] reaches across it). Chunks of
    /// `cells` cells come with [`Renderer::add_ground_piece`] and go with
    /// [`Renderer::drop_ground_piece`].
    pub fn set_ground_streamed(&mut self, cells: u32, paint: GroundPaint, dirt: [f32; 3], span: f32) -> Result<(), String> {
        let pages = match paint {
            GroundPaint::Pages(p) => Some(p),
            _ => None,
        };
        let world = match paint {
            GroundPaint::World(w) => {
                let limits = self.device.limits();
                Some((w, w.pack_for(limits.max_texture_array_layers, limits.max_texture_dimension_2d)))
            }
            _ => None,
        };
        let paint = match paint {
            GroundPaint::Splat(s) => Some(s),
            _ => None,
        };
        // What our shadows darken the ground to (V108): its light map's own shadows.
        let baked = paint.and_then(|p| p.shadow.as_ref()).and_then(|s| crate::shadow::light_map_levels(&s.tiles));
        self.sun.levels = baked.unwrap_or((0.0, crate::shadow::SHADE_DEFAULT));
        if !cells.is_power_of_two() {
            return Err(format!("ground chunks of {cells} cells: not a power of two"));
        }
        self.ground = None;
        self.span = span;
        let patterns: Vec<Vec<u32>> = (0..=lod_levels(cells))
            .flat_map(|level| (0..16).map(move |mask| lod_indices(cells, level, sides(mask))))
            .collect();
        let vertex_buffer = ground_vertex_buffer(&self.device, cells, 1);

        // The paint is a little program (`splat.rs`); here it is written out as the shader's own code.
        let layers: &[Texture] = paint.map_or(&[], |p| &p.textures);
        let max = self.device.limits().max_sampled_textures_per_shader_stage as usize;
        // The roads and ruts painted in after the passes (V67) are two more.
        // A world's: every disc map's in one (V115), when the device samples their three targets too.
        let joined = world.as_ref().filter(|(w, packed)| world_textures(w, packed) + 2 + 3 <= max).and_then(|(w, packed)| world_meshes(w, packed));
        let meshes = paint.and_then(|p| p.meshes.as_ref()).filter(|_| pages.is_none() && world.is_none()).or(joined.as_ref());
        if meshes.is_some() {
            let anisotropy = self.anisotropy;
            self.samplers.entry(CLAMPED).or_insert_with(|| texture_sampler(&self.device, CLAMPED, anisotropy));
        }
        let meshes = meshes.map(|m| {
            // Its far target is drawn in an encoder of its own as it is made (P336).
            let _watch = self.watched("the ground meshes' far target");
            let read = (&self.samplers[&CLAMPED], self.anisotropy);
            ground_mesh::GpuMeshes::new(&self.device, &self.queue, &self.sampler, read, m)
        });
        // The light map and the sun's shadow maps (V108) besides.
        if layers.len() + 2 + if meshes.is_some() { 2 } else { 0 } > max {
            return Err(format!(
                "the ground's paint has {} textures and this device samples {max} at once",
                layers.len()
            ));
        }
        let module = self.device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("ground"),
            source: wgpu::ShaderSource::Wgsl(
                faded_ground(match (pages, &world) {
                    (Some(p), _) => ground_pages_wgsl(p, dirt, self.pages_unlit),
                    (None, Some((w, packed))) => ground_world_meshed_wgsl(w, packed, meshes.is_some()),
                    (None, None) => ground_wgsl(paint, dirt),
                })
                .into(),
            ),
        });
        let mut entries = vec![
            sampler_entry(0),
            sampler_entry(1),
            texture_entry(2, true, wgpu::TextureViewDimension::D2),
        ];
        for i in 0..layers.len() {
            entries.push(texture_entry(3 + i as u32, true, wgpu::TextureViewDimension::D2));
        }
        if pages.is_some() {
            entries.push(texture_entry(3, true, wgpu::TextureViewDimension::D2Array));
            entries.push(texture_entry(4, true, wgpu::TextureViewDimension::D2));
            entries.push(texture_entry(5, true, wgpu::TextureViewDimension::D2));
        }
        if let Some((w, packed)) = &world {
            entries.push(texture_entry(3, true, wgpu::TextureViewDimension::D2Array));
            entries.push(texture_entry(4, true, wgpu::TextureViewDimension::D2));
            entries.push(texture_entry(5, true, wgpu::TextureViewDimension::D2Array));
            // A page array a page size past the first (MD31).
            for k in 1..w.array_sizes(packed).len() as u32 {
                entries.push(texture_entry(5 + k, true, wgpu::TextureViewDimension::D2Array));
            }
            // The disc maps' splat layers (MD35), after the last page array.
            if world_splat_array(w, packed).is_some() {
                entries.push(texture_entry(splat_binding(w, packed), true, wgpu::TextureViewDimension::D2Array));
            }
            // The far atlas (P283).
            entries.push(texture_entry(far_binding(w, packed), true, wgpu::TextureViewDimension::D2));
        }
        let layout = self.device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("ground"),
            entries: &entries,
        });
        let shadow = match paint.and_then(|p| p.shadow.as_ref()) {
            Some(s) => upload_shadow(&self.device, &self.queue, s),
            None => self.white.clone(),
        };
        let mut views: Vec<wgpu::TextureView> = match paint {
            Some(p) => (0..layers.len()).map(|i| upload_splat_layer(&self.device, &self.queue, p, i)).collect(),
            None => Vec::new(),
        };
        if let Some(p) = pages {
            views.extend(upload_pages(&self.device, &self.queue, p));
        }
        let mut paged = None;
        if let Some((w, packed)) = &world {
            let pool = w.pool(packed, self.device.limits().max_texture_array_layers);
            let (v, p) = upload_world_paged(&self.device, &self.queue, w, packed, &pool);
            views.extend(v);
            paged = Some(p);
        }
        let bind = self.ground_bind(&layout, &shadow, &views);
        // With no roads and ruts, group 2 is an empty group, not a missing one: Safari's WebGPU
        // rejects a draw with a missing group unset ("number of bind groups set(2) is less than the
        // pipeline uses(3)"), where Chrome's does not (P336a).
        let no_meshes = meshes.is_none().then(|| {
            let layout = self.device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("no ground meshes"), entries: &[] });
            let bind = self.device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("no ground meshes"), layout: &layout, entries: &[] });
            (layout, bind)
        });
        let pipeline_layout = self.device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("ground"),
            // The roads and ruts' targets are group 2, one bind group per view's near target (V89).
            bind_group_layouts: &[Some(&self.view_layout), Some(&layout), Some(GpuGround::group2(&meshes, &no_meshes))],
            immediate_size: 0,
        });
        // And the same with a share of its pixels left out, for a piece fading in or out (V92): a
        // pipeline of its own, so the whole ground's keeps its early depth test.
        let pipeline = ground_pipeline(&self.device, &module, &pipeline_layout, self.format, "fs");
        let fading = ground_pipeline(&self.device, &module, &pipeline_layout, self.format, "fs_fade");
        self.ground = Some(GpuGround {
            pages: vec![vertex_buffer],
            per_page: ((self.device.limits().max_buffer_size.min(if world_lean() { LEAN_VERTEX_PAGE } else { u64::MAX })
                / (u64::from((cells + 1) * (cells + 1)) * std::mem::size_of::<GroundVertex>() as u64))
                .max(1)
                .min(u64::from(u32::MAX / ((cells + 1) * (cells + 1))))) as u32,
            capacity: 1,
            free: vec![0],
            hashes: HashMap::new(),
            fades: HashMap::new(),
            cover: None,
            module,
            chunks: Vec::new(),
            cells,
            trees: std::collections::BTreeMap::new(),
            patterns,
            views: Vec::new(),
            pipeline,
            fading,
            bind,
            layout,
            shadow,
            textures: views,
            anisotropy: self.anisotropy,
            meshes,
            no_meshes,
            paged,
        });
        Ok(())
    }

    /// A world's paint pools (P283): each page array's layers in use and its layers, and how many
    /// maps are held and shown; `None` for a ground that is not a world's.
    pub fn world_paint_pool(&self) -> Option<(Vec<(u32, u32)>, usize)> {
        let p = self.ground.as_ref()?.paged.as_ref()?;
        let used = p.capacity.iter().zip(&p.free).map(|(&c, free)| (c - free.iter().map(|r| r.1).sum::<u32>(), c)).collect();
        Some((used, p.tiles.iter().flatten().filter(|t| t.shown).count()))
    }

    /// Whether world map `tile`'s own pages are drawn (P283): held and shown.
    pub fn world_paint_shown(&self, tile: usize) -> bool {
        self.ground.as_ref().and_then(|g| g.paged.as_ref()).and_then(|p| p.tiles.get(tile)?.as_ref()).is_some_and(|t| t.shown)
    }

    /// The layer size map `tile`'s pages are written at (P283, [`page_layer_mips`]), `None` for a map
    /// the GPU does not paint.
    pub fn world_paint_layer_size(&self, tile: usize) -> Option<(u32, u32)> {
        let p = self.ground.as_ref()?.paged.as_ref()?;
        let t = p.tiles.get(tile)?.as_ref()?;
        Some(p.arrays[t.array as usize].1)
    }

    /// Room for world map `tile`'s pages in its page array (P283), taken: `false` when it has none
    /// there now, or the GPU does not paint it. Its leaves read its far pages until
    /// [`Renderer::world_paint_show`].
    pub fn world_paint_take(&mut self, tile: usize) -> bool {
        self.ground.as_mut().and_then(|g| g.paged.as_mut()).is_some_and(|p| p.take(tile).is_some())
    }

    /// Layer `k` of world map `tile`'s run ([`Renderer::world_paint_take`]): its `k`th page, and past
    /// its pages its modulate pages, as [`page_layer_mips`] made it.
    pub fn world_paint_write(&mut self, tile: usize, k: u32, levels: &[(u32, u32, Vec<u8>)]) {
        let Some(p) = self.ground.as_ref().and_then(|g| g.paged.as_ref()) else { return };
        let Some(Some(t)) = p.tiles.get(tile) else { return };
        let (Some(at), true) = (t.held, k < t.layers) else { return };
        let (texture, _, mips) = &p.arrays[t.array as usize];
        for (level, (lw, lh, px)) in levels.iter().enumerate().take(*mips as usize) {
            write_layer(&self.queue, texture, level as u32, at + k, (*lw, *lh), 4, px);
        }
    }

    /// World map `tile`'s leaves on its own pages, once they are written (P283).
    pub fn world_paint_show(&mut self, tile: usize) {
        let Some(p) = self.ground.as_mut().and_then(|g| g.paged.as_mut()) else { return };
        let Some(Some(t)) = p.tiles.get_mut(tile) else { return };
        if t.held.is_some() {
            t.shown = true;
            p.write_leaves(&self.queue, tile);
        }
    }

    /// World map `tile`'s pages let go (P283): its leaves back on its far pages and its layers free.
    pub fn world_paint_let_go(&mut self, tile: usize) {
        let Some(p) = self.ground.as_mut().and_then(|g| g.paged.as_mut()) else { return };
        if p.give_back(tile) {
            p.write_leaves(&self.queue, tile);
        }
    }

    /// Whether the ground draws roads and ruts round each eye (V67, and a world's disc maps' V115).
    pub fn ground_meshed(&self) -> bool {
        self.ground.as_ref().is_some_and(|g| g.meshes.is_some())
    }

    /// Piece `piece` of the ground (MD17): its chunks, numbered across and along within the piece,
    /// in place of whatever the piece had. A piece's chunks are stitched to each other and to no
    /// other piece's. Needs a ground set first ([`Renderer::set_ground_streamed`]).
    pub fn add_ground_piece(&mut self, piece: u32, chunks: &[GroundChunk]) -> Result<(), String> {
        self.add_ground_piece_of(piece, GroundPiece::of(chunks.to_vec()))
    }

    /// [`Renderer::add_ground_piece`] with the piece's errors and hash worked out already (MD28).
    pub fn add_ground_piece_of(&mut self, piece: u32, made: GroundPiece) -> Result<(), String> {
        self.put_ground_piece(piece, made, true)
    }

    /// More of piece `piece`'s chunks, after those it has ([`GroundPiece::split`]): a big piece
    /// written over several frames (MD28).
    pub fn more_ground_piece(&mut self, piece: u32, made: GroundPiece) -> Result<(), String> {
        self.put_ground_piece(piece, made, false)
    }

    fn put_ground_piece(&mut self, piece: u32, made: GroundPiece, fresh: bool) -> Result<(), String> {
        let chunks = &made.chunks;
        let Some(g) = &mut self.ground else { return Err("no ground to add a piece to".into()) };
        let cells = g.cells;
        let corners = ((cells + 1) * (cells + 1)) as usize;
        if let Some(c) = chunks.iter().find(|c| c.cells != cells || c.vertices.len() != corners) {
            return Err(format!("a ground chunk of {} cells and {} corners among chunks of {cells}", c.cells, c.vertices.len()));
        }
        if fresh {
            g.forget(piece);
            // A piece with a stand-in under it comes in unseen, and is shown once it is all here (V92).
            if piece != STAND_IN && g.cover.as_ref().is_some_and(|c| c.slots.contains_key(&piece)) {
                g.fades.insert(piece, (0.0, 0.0));
            } else {
                g.fades.remove(&piece);
            }
            g.changed(piece);
        }
        g.hashes.insert(piece, made.hash);
        while g.free.len() < chunks.len() {
            let need = (chunks.len() - g.free.len()) as u32;
            let last = g.capacity - (g.pages.len() as u32 - 1) * g.per_page;
            let grown = if last < g.per_page {
                // The last page with room for twice as many, its old corners copied over.
                let size = (last * 2).max(last + need).min(g.per_page);
                let bigger = ground_vertex_buffer(&self.device, cells, size);
                let old = g.pages.pop().expect("a page");
                let _watch = watch(&self.device, self.watch.as_ref(), "the ground's growing vertex page");
                let mut encoder = self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("ground grows") });
                encoder.copy_buffer_to_buffer(&old, 0, &bigger, 0, old.size());
                self.queue.submit([encoder.finish()]);
                g.pages.push(bigger);
                size - last
            } else {
                let size = need.next_power_of_two().min(g.per_page);
                g.pages.push(ground_vertex_buffer(&self.device, cells, size));
                size
            };
            g.free.extend((g.capacity..g.capacity + grown).rev());
            g.capacity += grown;
        }
        let stride = (corners * std::mem::size_of::<GroundVertex>()) as u64;
        // After the piece's own chunks: a piece's chunks are together in the list.
        let to = g.chunks.iter().rposition(|c| c.piece == piece).map_or(g.chunks.len(), |i| i + 1);
        let mut new = Vec::with_capacity(chunks.len());
        for (c, errors) in chunks.iter().zip(made.errors) {
            let place = g.free.pop().expect("room was made");
            let (page, at) = (place / g.per_page, place % g.per_page);
            self.queue.write_buffer(&g.pages[page as usize], u64::from(at) * stride, bytemuck::cast_slice(&c.vertices));
            new.push(GpuChunk::of(c, errors, page, at * corners as u32, piece));
        }
        g.chunks.splice(to..to, new);
        // Its tree made again, and every view's part of it chosen again.
        g.trees.remove(&piece);
        for v in &mut g.views {
            v.parts.retain(|k, _| k.0 != piece);
        }
        g.regrid();
        Ok(())
    }

    /// Take piece `piece`'s chunks out of the ground ([`Renderer::add_ground_piece`]).
    pub fn drop_ground_piece(&mut self, piece: u32) {
        if let Some(g) = &mut self.ground {
            g.forget(piece);
            g.hashes.remove(&piece);
            g.fades.remove(&piece);
            g.changed(piece);
            g.regrid();
        }
    }

    /// The world's stand-in (V92): its whole ground at its coarsest, held from the load as piece
    /// [`STAND_IN`] and drawn wherever no piece's own ground is drawn whole — before a piece comes,
    /// while it fades in, and after it goes. A piece added afterwards inside the stand-in's rectangles
    /// is not drawn until [`Renderer::show_ground_piece`] says. Needs a ground set first.
    pub fn set_ground_stand_in(&mut self, s: StandIn) -> Result<(), String> {
        let Some(g) = &self.ground else { return Err("no ground to stand in for".into()) };
        let limits = self.device.limits();
        let [w, h] = s.cells;
        if w == 0 || h == 0 || w > limits.max_texture_dimension_2d || h > limits.max_texture_dimension_2d || !(s.step > 0.0) {
            return Err(format!("a stand-in of {w} x {h} cells of {} feet", s.step));
        }
        // Each piece's texels: a far side on a texel's edge ends in the texel before it, not its
        // neighbour's.
        let to_texels = |r: [f32; 4]| {
            let near = |v: f32, o: f32, n: u32| (((v - o) / s.step).floor().max(0.0) as u32).min(n - 1);
            let far = |v: f32, o: f32, n: u32, from: u32| ((((v - o) / s.step).ceil() - 1.0).max(0.0) as u32).min(n - 1).max(from);
            let [ox, oz] = s.origin;
            let (x0, z0) = (near(r[0], ox, w), near(r[1], oz, h));
            [x0, z0, far(r[2], ox, w, x0), far(r[3], oz, h, z0)]
        };
        // Each texel's pieces as a list of slots, the texels with the same pieces sharing one: a
        // texel is its list's start, times 256, plus its length.
        let mut at: Vec<Vec<u32>> = vec![Vec::new(); (w * h) as usize];
        for (slot, &(_, r)) in s.rects.iter().enumerate() {
            let [x0, z0, x1, z1] = to_texels(r);
            for z in z0..=z1 {
                for t in &mut at[(z * w + x0) as usize..=(z * w + x1) as usize] {
                    t.push(slot as u32);
                }
            }
        }
        let mut lists: HashMap<&[u32], u32> = HashMap::new();
        let mut list: Vec<u32> = Vec::new();
        let mut texels = vec![0u32; (w * h) as usize];
        for (t, pieces) in texels.iter_mut().zip(&at) {
            if pieces.is_empty() {
                continue;
            }
            if pieces.len() > 255 {
                return Err(format!("{} pieces over one stand-in cell", pieces.len()));
            }
            let start = *lists.entry(pieces).or_insert_with(|| {
                list.extend_from_slice(pieces);
                (list.len() - pieces.len()) as u32
            });
            *t = start << 8 | pieces.len() as u32;
        }
        drop(lists);
        let rows_of = |n: usize| (n as u32).div_ceil(COVER_ROW).max(1);
        let (list_rows, piece_rows) = (rows_of(list.len()), rows_of(s.rects.len()));
        if list.len() >= 1 << 24 || list_rows.max(piece_rows) > limits.max_texture_dimension_2d {
            return Err(format!("a stand-in of {} pieces listed {} times over its cells", s.rects.len(), list.len()));
        }
        list.resize((list_rows * COVER_ROW) as usize, 0);
        let mut bounds: Vec<[f32; 4]> = s.rects.iter().map(|r| r.1).collect();
        bounds.resize((piece_rows * COVER_ROW) as usize, [0.0; 4]);
        let texture = |label: &str, [width, height]: [u32; 2], format: wgpu::TextureFormat, bytes: &[u8], texel: u32| {
            let t = self.device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            });
            self.queue.write_texture(
                wgpu::TexelCopyTextureInfo { texture: &t, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
                bytes,
                wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(width * texel), rows_per_image: Some(height) },
                wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
            );
            t
        };
        let cover = texture("ground cover", [w, h], wgpu::TextureFormat::R32Uint, bytemuck::cast_slice(&texels), 4);
        let lists = texture("ground cover lists", [COVER_ROW, list_rows], wgpu::TextureFormat::R32Uint, bytemuck::cast_slice(&list), 4);
        let rects = texture("ground cover pieces", [COVER_ROW, piece_rows], wgpu::TextureFormat::Rgba32Float, bytemuck::cast_slice(&bounds), 16);
        let shown = vec![0u8; (piece_rows * COVER_ROW) as usize];
        let levels = texture("ground cover shown", [COVER_ROW, piece_rows], wgpu::TextureFormat::R8Uint, &shown, 1);
        let grid = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("ground cover grid"),
            size: 16,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        self.queue.write_buffer(&grid, 0, bytemuck::cast_slice(&[1.0 / s.step, -s.origin[0] / s.step, -s.origin[1] / s.step, 0.0f32]));
        let read = |binding: u32, sample_type: wgpu::TextureSampleType| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture { sample_type, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false },
            count: None,
        };
        let layout = self.device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("ground cover"),
            entries: &[
                read(0, wgpu::TextureSampleType::Uint),
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None },
                    count: None,
                },
                read(2, wgpu::TextureSampleType::Uint),
                read(3, wgpu::TextureSampleType::Float { filterable: false }),
                read(4, wgpu::TextureSampleType::Uint),
            ],
        });
        let views = [&cover, &lists, &rects, &levels].map(|t| t.create_view(&Default::default()));
        let bind = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("ground cover"),
            layout: &layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&views[0]) },
                wgpu::BindGroupEntry { binding: 1, resource: grid.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&views[1]) },
                wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(&views[2]) },
                wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::TextureView(&views[3]) },
            ],
        });
        let pipeline_layout = self.device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("ground stand-in"),
            bind_group_layouts: &[Some(&self.view_layout), Some(&g.layout), Some(GpuGround::group2(&g.meshes, &g.no_meshes)), Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = ground_pipeline(&self.device, &g.module, &pipeline_layout, self.format, "fs_stand_in");
        let slots: HashMap<u32, u32> = s.rects.iter().enumerate().map(|(slot, &(p, _))| (p, slot as u32)).collect();
        let dirty = slots.keys().copied().collect();
        let g = self.ground.as_mut().expect("checked");
        g.cover = Some(Cover { bind, pipeline, levels, shown, slots, dirty });
        // The pieces held already stay drawn as they were.
        self.put_ground_piece(STAND_IN, s.piece, true)
    }

    /// Show piece `piece`, all of whose chunks are here now (V92): over `seconds` from its stand-in,
    /// a share of a screen pattern's pixels more each frame ([`Renderer::advance_ground_fades`]), or
    /// at once for 0. A piece with no stand-in is drawn whole from when it is added, and this changes
    /// nothing.
    pub fn show_ground_piece(&mut self, piece: u32, seconds: f32) {
        let Some(g) = &mut self.ground else { return };
        let Some(f) = g.fades.get_mut(&piece) else { return };
        if seconds > 0.0 {
            f.1 = 1.0 / seconds;
        } else {
            g.fades.remove(&piece);
            g.changed(piece);
        }
    }

    /// Let piece `piece` go over `seconds` back to its stand-in (V92), then drop it as
    /// [`Renderer::drop_ground_piece`] does; at once without a stand-in or for 0.
    pub fn fade_out_ground_piece(&mut self, piece: u32, seconds: f32) {
        let Some(g) = &mut self.ground else { return };
        if seconds > 0.0 && g.cover.as_ref().is_some_and(|c| c.slots.contains_key(&piece)) && g.hashes.contains_key(&piece) {
            let shown = g.fades.get(&piece).map_or(1.0, |f| f.0);
            g.fades.insert(piece, (shown, -1.0 / seconds));
            g.changed(piece);
        } else {
            self.drop_ground_piece(piece);
        }
    }

    /// Move every piece fading in or out on by `dt` seconds (V92), dropping those faded out.
    pub fn advance_ground_fades(&mut self, dt: f32) {
        let Some(g) = &mut self.ground else { return };
        let (mut gone, mut moved) = (Vec::new(), Vec::new());
        g.fades.retain(|&piece, f| {
            if f.1 != 0.0 {
                let was = fade_level(f.0);
                f.0 = (f.0 + f.1 * dt).min(1.0);
                if fade_level(f.0) != was {
                    moved.push(piece);
                }
            }
            if f.1 < 0.0 && f.0 <= 0.0 {
                gone.push(piece);
            }
            f.0 < 1.0 && !(f.1 < 0.0 && f.0 <= 0.0)
        });
        for piece in moved {
            g.changed(piece);
        }
        for piece in gone {
            self.drop_ground_piece(piece);
        }
    }

    /// How many pieces are fading in or out now, and how many chunks the stand-in has (V92).
    pub fn ground_fades(&self) -> (usize, usize) {
        self.ground.as_ref().map_or((0, 0), |g| {
            (g.fades.values().filter(|f| f.1 != 0.0).count(), g.trees.get(&STAND_IN).map_or(0, |t| t.1))
        })
    }

    /// Piece `piece`'s chunks as the ground holds them, as one number: every corner, hole, place and
    /// bound, so two grounds that hash the same draw the piece the same. `None` if it is not held.
    pub fn ground_piece_hash(&self, piece: u32) -> Option<u64> {
        self.ground.as_ref()?.hashes.get(&piece).copied()
    }

    /// How many chunks the ground holds now, and how many it has room for.
    pub fn ground_chunks(&self) -> (usize, usize) {
        self.ground.as_ref().map_or((0, 0), |g| (g.chunks.len(), g.capacity as usize))
    }

    /// How far the world is drawn from now on (V32): the original's fog and far clip, or all of it.
    /// The pieces of ground from `first` on are joins between the world's maps (T18: a world's
    /// pieces are its tiles, then its joins), which [`Drawn::parts`] counts and
    /// [`PartsOff::joins_ground`] leaves out apart from the maps' own; `None`, no joins.
    pub fn set_first_join_piece(&mut self, first: Option<u32>) {
        self.first_join = first;
    }

    pub fn set_graphics(&mut self, graphics: Graphics) {
        self.graphics = graphics;
    }

    pub fn graphics(&self) -> Graphics {
        self.graphics
    }

    /// Where props and plants fade out with distance from now on (V92): `[far, band]` in feet, or
    /// none. A streamed world's dressing comes in within its reach, so faded to nothing by its reach
    /// it comes in unseen.
    pub fn set_prop_fade(&mut self, fade: Option<[f32; 2]>) {
        self.prop_fade = fade;
    }

    /// Whether the world wraps round from now on (MD43), and its sides: every view draws its ground,
    /// props and plants again one width off on each wrapped side, as far as its fog reaches.
    pub fn set_wrap(&mut self, wrap: Option<crate::wrap::Wrap>) {
        if self.wrap != wrap {
            self.copy_slots.clear();
            if let Some(g) = &mut self.ground {
                g.views.truncate(COPY_GROUND);
            }
        }
        self.wrap = wrap;
    }

    /// The fog every view is drawn with, under the current [`Graphics`], and where its far plane is.
    pub fn fog(&self, light: &Lighting) -> (Fog, f32) {
        (self.graphics.fog(light, self.span), self.graphics.far_clip(light, self.span))
    }

    /// Forget every model, material and texture uploaded so far: a new ride's assets are not the last
    /// one's, though their names may be.
    pub fn forget_assets(&mut self) {
        self.models.clear();
        self.model_ids.clear();
        self.materials.clear();
        self.material_ids.clear();
        self.textures.clear();
        self.statics.truncate(1);
        self.statics_written = 0;
        self.props.clear();
        self.grove = None;
        self.groves.clear();
        self.sun.world.generation += 1;
        // The next ride's first frame uploads all it draws, whatever a give-back left (P342).
        self.upload_budget = None;
        // Levels asked of the thread were the old ride's textures' (B62).
        self.mips_off = MipsOff::default();
        self.view_skies.clear();
        self.sky_cubes.clear();
        self.view_lights.clear();
    }

    /// Give the GPU back every model, material and texture uploaded so far, and the depth target,
    /// while keeping what the views draw (P298a: the iPhone app in the background). Unlike
    /// [`Renderer::forget_assets`], the scene's and the owners' props and groves, the skies, the
    /// ground and its paint stay. Each model is uploaded again from the same assets the first time a
    /// frame asks for it, so the next frame draws the same picture. Returns how many models,
    /// materials and textures were let go.
    pub fn give_back_models(&mut self) -> (usize, usize, usize) {
        let let_go = self.uploaded();
        self.models.clear();
        self.model_ids.clear();
        self.materials.clear();
        self.material_ids.clear();
        self.textures.clear();
        self.statics.truncate(1);
        self.statics_written = 0;
        for p in &mut self.props {
            p.model = None;
        }
        self.depth = None;
        self.sun.world.generation += 1;
        self.upload_budget = Some(LAZY_UPLOADS_A_FRAME);
        // Levels made but not uploaded are let go too, and the thread with them (B62).
        self.mips_off = MipsOff::default();
        // Freed once the device has seen that no submission still holds them; no GPU work is made.
        let _ = self.device.poll(wgpu::PollType::Poll);
        let_go
    }

    /// Set the upload budget a [`Renderer::give_back_models`] left (T30): a test's zero stands for
    /// a machine where every upload outlasts [`LAZY_UPLOADS_A_FRAME`], without waiting on the clock.
    /// No change once the frames have brought everything back.
    #[doc(hidden)]
    pub fn set_upload_budget(&mut self, budget: std::time::Duration) {
        if self.upload_budget.is_some() {
            self.upload_budget = Some(budget);
        }
    }

    /// Give the GPU back a streamed world's ground but its stand-in (P307: the iPhone app in the
    /// background, after [`Renderer::give_back_models`]): every other piece's chunks, the vertex pages
    /// past the last the stand-in's are on, and the paint's page arrays, each map back on its far
    /// pages. No GPU work is made. The pieces come back as they are added again, and the arrays with
    /// [`Renderer::take_back_ground_paint`], which must come before the next map's pages are written.
    /// Returns how many pieces and chunks were let go, and the bytes of pages and arrays.
    pub fn give_back_ground(&mut self) -> (usize, usize, u64) {
        let Some(mut g) = self.ground.take() else { return (0, 0, 0) };
        let mut pieces: Vec<u32> = g.hashes.keys().copied().filter(|&p| p != STAND_IN).collect();
        pieces.sort_unstable();
        let chunks = g.chunks.iter().filter(|c| c.piece != STAND_IN).count();
        for &piece in &pieces {
            g.forget(piece);
            g.hashes.remove(&piece);
            g.fades.remove(&piece);
            g.changed(piece);
        }
        g.regrid();
        // The pages after the last one in use: all but the last are full ones, so the rest still are.
        let stride = u64::from((g.cells + 1) * (g.cells + 1)) * std::mem::size_of::<GroundVertex>() as u64;
        let keep = g.chunks.iter().map(|c| c.page as usize + 1).max().unwrap_or(1);
        let mut bytes: u64 = g.pages.iter().skip(keep).map(wgpu::Buffer::size).sum();
        if keep < g.pages.len() {
            g.pages.truncate(keep);
            g.capacity = (keep as u32 - 1) * g.per_page + (g.pages[keep - 1].size() / stride) as u32;
            let capacity = g.capacity;
            g.free.retain(|&place| place < capacity);
        }
        // The page arrays, each for one of a layer: a world's paint views start with its first array,
        // then the leaves and the details, then the arrays after the first.
        if let Some(p) = &mut g.paged {
            p.warm.clear();
            for tile in 0..p.tiles.len() {
                if p.give_back(tile) {
                    p.write_leaves(&self.queue, tile);
                }
            }
            for k in 0..p.arrays.len() {
                let (texture, (pw, ph), mips) = &p.arrays[k];
                let (pw, ph, mips) = (*pw, *ph, *mips);
                if texture.depth_or_array_layers() == 1 {
                    continue;
                }
                bytes += (0..mips).map(|l| u64::from((pw >> l).max(1)) * u64::from((ph >> l).max(1)) * 4).sum::<u64>()
                    * u64::from(texture.depth_or_array_layers());
                let (texture, view) = paged_array(&self.device, (pw, ph), 1, mips);
                p.arrays[k].0 = texture;
                g.textures[if k == 0 { 0 } else { 2 + k }] = view;
            }
            g.bind = self.ground_bind(&g.layout, &g.shadow, &g.textures);
        }
        self.ground = Some(g);
        let _ = self.device.poll(wgpu::PollType::Poll);
        (pieces.len(), chunks, bytes)
    }

    /// The paint's page arrays [`Renderer::give_back_ground`] let go, made again at their own size
    /// (P307), empty, every map still on its far pages. False if none was let go.
    /// The ground's draws take them [`WARM_LAYERS`] a frame (F99, [`Renderer::ground_paint_warming`]).
    pub fn take_back_ground_paint(&mut self) -> bool {
        let Some(mut g) = self.ground.take() else { return false };
        let mut made = false;
        if let Some(p) = &mut g.paged {
            let mut warm = vec![u32::MAX; p.arrays.len()];
            for k in 0..p.arrays.len() {
                let ((pw, ph), mips) = (p.arrays[k].1, p.arrays[k].2);
                let layers = array_layers(p.capacity[k].max(1), pw, ph);
                if p.arrays[k].0.depth_or_array_layers() == layers {
                    continue;
                }
                let (texture, view) = paged_array(&self.device, (pw, ph), layers, mips);
                p.arrays[k].0 = texture;
                g.textures[if k == 0 { 0 } else { 2 + k }] = view;
                warm[k] = 0;
                made = true;
            }
            if made {
                p.warm = warm;
                p.warm_step(&self.queue, WARM_LAYERS);
                g.bind = self.ground_bind(&g.layout, &g.shadow, &p.warm_views(&g.textures));
            }
        }
        self.ground = Some(g);
        made
    }

    /// F99: of each paint page array [`Renderer::take_back_ground_paint`] made again and the ground's
    /// draws have not used whole yet, the layers they use so far and its layers; empty when none.
    pub fn ground_paint_warming(&self) -> Vec<(u32, u32)> {
        let Some(p) = self.ground.as_ref().and_then(|g| g.paged.as_ref()) else { return Vec::new() };
        p.warm.iter().zip(&p.arrays).map(|(&n, a)| (n, a.0.depth_or_array_layers())).filter(|&(n, l)| n < l).collect()
    }

    /// After a frame whose views drew the ground: its view of the arrays being warmed grows by
    /// [`WARM_LAYERS`] for the next (F99).
    fn warm_ground_paint(&mut self) {
        let Some(g) = &mut self.ground else { return };
        let Some(p) = g.paged.as_mut().filter(|p| !p.warm.is_empty()) else { return };
        p.warm_step(&self.queue, WARM_LAYERS);
        let views = p.warm_views(&g.textures);
        let g = self.ground.as_ref().expect("just read");
        let bind = self.ground_bind(&g.layout, &g.shadow, &views);
        self.ground.as_mut().expect("just read").bind = bind;
    }

    /// Wait for everything submitted so far to be drawn.
    pub fn finish(&self) {
        let _ = self.device.poll(wgpu::PollType::wait_indefinitely());
    }

    /// How many models, materials and textures are on the GPU.
    pub fn uploaded(&self) -> (usize, usize, usize) {
        (self.models.len(), self.materials.len(), self.textures.len())
    }

    /// Wait till the thread making slow textures' levels off the frame (B62) has made every one
    /// asked of it so far, so the next frame finds them made. For tests (T26): a frame does not
    /// wait for that thread, so counting frames till all is back races it.
    pub fn wait_for_levels_made_off_the_frame(&mut self) {
        let off = &mut self.mips_off;
        let Some((_, made)) = &off.worker else { return };
        while off.asked.iter().any(|k| !off.made.contains_key(k)) {
            match made.recv() {
                Ok((t, keep, mips)) => {
                    off.made.insert((t, keep), mips);
                }
                Err(_) => break,
            }
        }
    }

    /// Each model texture on the GPU, by its index in the assets: its top level's size and how many
    /// levels it has (B78: a texture whose levels were made off the frame arrives with them all).
    pub fn texture_levels(&self) -> Vec<(usize, (u32, u32), u32)> {
        let mut all: Vec<_> = self
            .textures
            .iter()
            .map(|(&(t, _), v)| {
                let tex = v.texture();
                (t, (tex.width(), tex.height()), tex.mip_level_count())
            })
            .collect();
        all.sort_unstable();
        all
    }

    /// Upload every model the assets hold now, rather than as the views first see them.
    pub fn upload_all(&mut self, assets: &Assets) {
        let mut names: Vec<&String> = assets.models.keys().collect();
        names.sort();
        for name in names {
            self.model(assets, name);
        }
    }

    /// [`Renderer::upload_all`] a slice at a time: `names` of `assets`' models, which uploaded in
    /// [`Renderer::upload_all`]'s order (sorted) number the same as it does.
    pub fn upload_models(&mut self, assets: &Assets, names: &[&String]) {
        for name in names {
            self.model(assets, name);
        }
    }

    /// The textures `names`' models would upload with levels that keep their coverage — the slow
    /// ones to make — and at what cutoff, for [`Mips::of`] on another thread (MD28).
    pub fn mips_wanted(&self, assets: &Assets, names: &[String]) -> Vec<(usize, u8)> {
        let mut out = Vec::new();
        for loaded in names.iter().filter(|n| !self.model_ids.contains_key(*n)).filter_map(|n| assets.models.get(n)) {
            for m in 0..loaded.model.materials.len().max(1) {
                let texture = loaded.textures.get(m).copied().flatten().filter(|&t| t < assets.textures.len());
                let surface = loaded.surfaces.get(m).copied().unwrap_or_default();
                let keep = mip_keep(&surface);
                if let Some(t) = texture
                    && keep > SOLID_MIPS
                    && !self.textures.contains_key(&(t, keep))
                    && !out.contains(&(t, keep))
                {
                    out.push((t, keep));
                }
            }
        }
        out
    }

    /// Texture `texture` of the assets at cutoff `keep`, its levels made already ([`Mips::of`]).
    pub fn put_mips(&mut self, texture: usize, keep: u8, mips: &Mips) {
        if !self.textures.contains_key(&(texture, keep)) {
            let view = upload_model_mips(&self.device, &self.queue, mips);
            self.textures.insert((texture, keep), view);
        }
    }

    /// A model's index on the GPU, uploading it the first time it is asked for.
    fn model(&mut self, assets: &Assets, name: &str) -> Option<usize> {
        if let Some(&id) = self.model_ids.get(name) {
            return id;
        }
        let id = assets.models.get(name).map(|loaded| {
            let model = &loaded.model;
            let materials: Vec<usize> = (0..model.materials.len().max(1))
                .map(|m| {
                    let texture = loaded.textures.get(m).copied().flatten();
                    let surface = loaded.surfaces.get(m).copied().unwrap_or_default();
                    self.material(assets, texture, &surface)
                })
                .collect();
            let (vertices, groups) = strips_of(model, &materials, |m| self.materials[m].pipeline.blend != Blend::Opaque);
            let buffer = self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some(name),
                contents: bytemuck::cast_slice(if vertices.is_empty() { &[0u8; 4] } else { bytemuck::cast_slice(&vertices) }),
                usage: wgpu::BufferUsages::VERTEX,
            });
            // The bind pose: each node's place in the model, as `Model::triangles` puts its vertices.
            let bind_palette = self.statics.len() as u32;
            self.statics.extend((0..model.nodes.len()).map(|i| flat(model.world(i))));
            self.models.push(GpuModel {
                vertices: buffer,
                groups,
                group_distance: model.group_distance.clone(),
                bind_palette,
                nodes: model.nodes.len() as u32,
                radius: loaded.radius,
            });
            self.models.len() - 1
        });
        self.model_ids.insert(name.to_string(), id);
        id
    }

    /// [`Renderer::model`] within a frame's upload budget (B62): its textures one at a time, the
    /// budget looked at before each and before the model itself, and the levels of one that keeps
    /// its coverage or is over [`MIPS_IN_THE_FRAME`] texels made on [`MipsOff`]'s thread. `None`
    /// when the model waits for a later frame.
    fn model_within(&mut self, assets: &Assets, name: &str, up: &mut FrameUploads) -> Option<Option<usize>> {
        if let Some(&id) = self.model_ids.get(name) {
            return Some(id);
        }
        let Some(loaded) = assets.models.get(name).filter(|_| up.budget.is_some()) else {
            up.began = true;
            return Some(self.model(assets, name));
        };
        let mut waits = false;
        for m in 0..loaded.model.materials.len().max(1) {
            let Some(t) = loaded.textures.get(m).copied().flatten().filter(|&t| t < assets.textures.len()) else { continue };
            let keep = mip_keep(&loaded.surfaces.get(m).copied().unwrap_or_default());
            if self.textures.contains_key(&(t, keep)) {
                continue;
            }
            let texture = &assets.textures[t];
            let slow = keep > SOLID_MIPS || texture.width * texture.height > MIPS_IN_THE_FRAME;
            // Asking the thread copies the texture: not once the budget is spent.
            if slow && up.spent() && !self.mips_off.asked.contains(&(t, keep)) {
                up.left = true;
                return None;
            }
            let mips = match slow.then(|| self.mips_off.take(assets, t, keep)) {
                Some(Ok(Some(mips))) => Some(mips),
                Some(Ok(None)) => {
                    waits = true;
                    continue;
                }
                Some(Err(())) | None => None,
            };
            if up.spent() {
                if let Some(mips) = mips {
                    self.mips_off.asked.insert((t, keep));
                    self.mips_off.made.insert((t, keep), mips);
                }
                up.left = true;
                return None;
            }
            up.began = true;
            let mips = mips.unwrap_or_else(|| Mips::of_assets(assets, t, keep));
            self.textures.insert((t, keep), upload_model_mips(&self.device, &self.queue, &mips));
        }
        if waits || up.spent() {
            up.left = true;
            return None;
        }
        up.began = true;
        Some(self.model(assets, name))
    }

    fn material(&mut self, assets: &Assets, texture: Option<usize>, surface: &Surface) -> usize {
        let texture = texture.filter(|&t| t < assets.textures.len());
        let key = MaterialKey::of(texture, surface);
        if let Some(&id) = self.material_ids.get(&key) {
            return id;
        }
        let made = self.make_material(assets, texture, surface);
        self.materials.push(made);
        let id = self.materials.len() - 1;
        self.material_ids.insert(key, id);
        self.animate_material(assets, id, texture, surface);
        id
    }

    /// Upload textures `at` of the assets again, and their levels, and repaint every material that
    /// draws one (V86: [`Assets::replace_keyed`] put a changed replacement in their place mid-ride).
    /// A texture not uploaded yet is left to its first use, which reads the new one.
    pub fn reload_textures(&mut self, assets: &Assets, at: &[usize]) {
        if at.is_empty() {
            return;
        }
        self.textures.retain(|&(t, _), _| !at.contains(&t));
        // Levels the thread made, or is making, of the old ones are not uploaded (B62).
        if self.mips_off.asked.iter().any(|(t, _)| at.contains(t)) {
            self.mips_off = MipsOff::default();
        }
        let mut redo: Vec<(usize, usize)> =
            self.material_ids.iter().filter_map(|(k, &id)| k.texture.filter(|t| at.contains(t)).map(|t| (id, t))).collect();
        redo.sort_unstable();
        for (id, t) in redo {
            let surface = self.materials[id].surface;
            self.materials[id] = self.make_material(assets, Some(t), &surface);
            self.animate_material(assets, id, Some(t), &surface);
        }
        self.reload_frames(assets, at);
    }

    /// A material's bind groups and pipelines, its texture uploaded if it is not yet.
    fn make_material(&mut self, assets: &Assets, texture: Option<usize>, surface: &Surface) -> GpuMaterial {
        let key = MaterialKey::of(texture, surface);
        let keep = mip_keep(surface);
        let over = texture.and_then(|t| assets.textures.get(t)).map_or(0, |t| {
            let cap = TEXTURE_CAP.load(std::sync::atomic::Ordering::Relaxed) as usize;
            let (mut side, mut over) = (t.width.max(t.height).max(1), 0);
            while cap > 0 && side > cap && side > 1 {
                (side, over) = (side / 2, over + 1);
            }
            over
        });
        let view = match texture {
            Some(t) => self
                .textures
                .entry((t, keep))
                .or_insert_with(|| upload_model_mips(&self.device, &self.queue, &Mips::of_assets(assets, t, keep)))
                .clone(),
            None => self.white.clone(),
        };
        let constant = match surface.shading {
            Shading::Constant(c) => c,
            _ => [128.0; 4],
        };
        let split = surface.depth_write && surface.depth_cutoff > surface.cutoff;
        // A kept coverage's texels pass or fail by the material's test as they are uploaded, and are
        // drawn from half of the filtered alpha (V80).
        let uniform = |cutoff: u8, below: f32| MaterialUniform {
            constant,
            cutoff: if keep > SOLID_MIPS { KEEP_EDGE as f32 } else { cutoff as f32 },
            shading: key.shading.0 as u32,
            coverage: key.keep_coverage as u32 | if key.pipeline.blend == Blend::Add { ADDITIVE } else { 0 },
            below,
            lod: lod_uniform(surface, over, texture.map_or(0, |t| assets.upscaled(t))),
        };
        let buffer = |uniform: MaterialUniform| {
            self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("material"),
                contents: bytemuck::bytes_of(&uniform),
                usage: wgpu::BufferUsages::UNIFORM,
            })
        };
        let (solid, rest) = match split {
            true => (
                buffer(uniform(surface.depth_cutoff, 256.0)),
                Some(buffer(uniform(surface.cutoff, surface.depth_cutoff as f32))),
            ),
            false => (buffer(uniform(surface.cutoff, 256.0)), None),
        };
        // The few materials that clamp (palm fronds, bark, cut-outs) get a sampler of their own;
        // everything else shares the repeating one.
        // A cut-out that keeps its coverage (leaves, V58) reads one level a pixel, not a mix of two:
        // each level covers what the full size does, but two mixed (a fine level's thin twigs with
        // a coarse level's broad, fainter ones) fall under the cutoff between them. The shader picks
        // the level itself, dithered between the two about the pixel's own (V85).
        let sampler = (key.clamp, key.keep_coverage);
        let anisotropy = self.anisotropy;
        self.samplers.entry(sampler).or_insert_with(|| texture_sampler(&self.device, sampler, anisotropy));
        let source = MaterialSource { view, sampler, solid, rest, anisotropy };
        let rest = source.rest.as_ref().map(|b| (self.material_bind(&source, b), PipelineKey { depth_write: false, ..key.pipeline }));
        let bind = self.material_bind(&source, &source.solid);
        for pipeline in std::iter::once(key.pipeline).chain(rest.as_ref().map(|r| r.1)) {
            self.pipeline(pipeline);
            self.pipeline(PipelineKey { ghost: true, ..pipeline });
        }
        GpuMaterial {
            bind,
            pipeline: key.pipeline,
            rest,
            source: Some(source),
            surface: *surface,
        }
    }

    /// A material's bind group: its texture and sampler, and `buffer`'s uniforms.
    fn material_bind(&self, source: &MaterialSource, buffer: &wgpu::Buffer) -> wgpu::BindGroup {
        self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("material"),
            layout: &self.material_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&source.view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&self.samplers[&source.sampler]),
                },
            ],
        })
    }

    fn pipeline(&mut self, key: PipelineKey) {
        if self.pipelines.contains_key(&key) {
            return;
        }
        let _watch = self.watched("a mesh pipeline");
        // A ghost lays every material at the pass's blend constant: over what is behind it, or added
        // to it at that share for an additive one.
        let constant = |dst_factor| wgpu::BlendState {
            color: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::Constant,
                dst_factor,
                operation: wgpu::BlendOperation::Add,
            },
            alpha: wgpu::BlendComponent::OVER,
        };
        let blend = match key.blend {
            _ if key.ghost && key.blend == Blend::Add => Some(constant(wgpu::BlendFactor::One)),
            _ if key.ghost => Some(constant(wgpu::BlendFactor::OneMinusConstant)),
            Blend::Opaque => None,
            Blend::Alpha => Some(wgpu::BlendState::ALPHA_BLENDING),
            // The shader has weighed the colour by its alpha already ([`ADDITIVE`]).
            Blend::Add => Some(wgpu::BlendState {
                color: wgpu::BlendComponent {
                    src_factor: wgpu::BlendFactor::One,
                    dst_factor: wgpu::BlendFactor::One,
                    operation: wgpu::BlendOperation::Add,
                },
                alpha: wgpu::BlendComponent::OVER,
            }),
        };
        let pipeline = self.device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("mesh"),
            layout: Some(&self.mesh_layout),
            vertex: wgpu::VertexState {
                module: &self.mesh_module,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[
                    Some(wgpu::VertexBufferLayout {
                        array_stride: std::mem::size_of::<MeshVertex>() as u64,
                        step_mode: wgpu::VertexStepMode::Vertex,
                        attributes: &wgpu::vertex_attr_array![
                            0 => Float32x3, 1 => Float32x3, 2 => Float32x2, 3 => Unorm8x4, 4 => Uint32
                        ],
                    }),
                    Some(wgpu::VertexBufferLayout {
                        array_stride: std::mem::size_of::<InstanceRaw>() as u64,
                        step_mode: wgpu::VertexStepMode::Instance,
                        attributes: &wgpu::vertex_attr_array![
                            5 => Float32x4, 6 => Float32x4, 7 => Float32x4, 8 => Float32x4, 9 => Uint32x2, 10 => Float32
                        ],
                    }),
                ],
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: Some(depth_state(key.depth_write, wgpu::CompareFunction::Greater)),
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &self.mesh_module,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: self.format,
                    blend,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        self.pipelines.insert(key, pipeline);
    }

    /// A texture to draw a frame into offscreen, and read back with [`Renderer::read`].
    pub fn offscreen(&self, width: u32, height: u32) -> wgpu::Texture {
        self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("offscreen"),
            size: wgpu::Extent3d {
                width: width.max(1),
                height: height.max(1),
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: self.format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        })
    }

    /// A texture's pixels as RGB rows, the way a [`crate::raster::Frame`] holds them.
    pub fn read(&self, texture: &wgpu::Texture) -> Vec<u8> {
        let (w, h) = (texture.width(), texture.height());
        let row = (w * 4).div_ceil(256) * 256;
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("read back"),
            size: (row * h) as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = self.device.create_command_encoder(&Default::default());
        encoder.copy_texture_to_buffer(
            texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(row),
                    rows_per_image: Some(h),
                },
            },
            wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
        );
        self.queue.submit([encoder.finish()]);
        let slice = buffer.slice(..);
        slice.map_async(wgpu::MapMode::Read, |_| {});
        let _ = self.device.poll(wgpu::PollType::wait_indefinitely());
        let Ok(data) = slice.get_mapped_range() else {
            return vec![0; (w * h * 3) as usize];
        };
        let bgr = matches!(texture.format(), wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Bgra8UnormSrgb);
        let mut out = Vec::with_capacity((w * h * 3) as usize);
        for y in 0..h as usize {
            let line = &data[y * row as usize..y * row as usize + w as usize * 4];
            for px in line.chunks_exact(4) {
                match bgr {
                    true => out.extend_from_slice(&[px[2], px[1], px[0]]),
                    false => out.extend_from_slice(&px[..3]),
                }
            }
        }
        out
    }

    fn depth_for(&mut self, size: (u32, u32)) -> wgpu::TextureView {
        if let Some((view, at)) = &self.depth
            && *at == size
        {
            return view.clone();
        }
        let _watch = self.watched("the depth texture");
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("depth"),
            size: wgpu::Extent3d {
                width: size.0.max(1),
                height: size.1.max(1),
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: DEPTH,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        let view = texture.create_view(&Default::default());
        self.depth = Some((view.clone(), size));
        view
    }

    /// Write the palette: the bind poses that are new since the last frame, and this frame's poses
    /// after them. Answers where the poses start.
    fn write_palette(&mut self, poses: &[Vec<M4>]) -> Vec<u32> {
        let statics_rows = (self.statics.len() as u32).div_ceil(PALETTE_ROW);
        let dynamic_start = statics_rows * PALETTE_ROW;
        self.dynamic.clear();
        let mut starts = Vec::with_capacity(poses.len());
        for pose in poses {
            starts.push(dynamic_start + self.dynamic.len() as u32);
            self.dynamic.extend(pose.iter().map(|m| flat(*m)));
        }
        let rows = statics_rows + (self.dynamic.len() as u32).div_ceil(PALETTE_ROW);
        if rows > self.palette_rows {
            self.palette_rows = rows.next_power_of_two().max(16);
            self.palette = palette_texture(&self.device, self.palette_rows);
            self.view_bind = view_bind_group(&self.device, &self.view_layout, &self.view_buffer, &self.palette, &self.sun);
            self.sun.rebind(&self.device, &self.view_buffer, &self.palette);
            self.statics_written = 0;
        }
        let write = |queue: &wgpu::Queue, palette: &wgpu::Texture, first: u32, m: &[[f32; 16]]| {
            // Whole rows at a time, the last padded.
            for (r, chunk) in m.chunks(PALETTE_ROW as usize).enumerate() {
                let mut row = [[0f32; 16]; PALETTE_ROW as usize];
                row[..chunk.len()].copy_from_slice(chunk);
                queue.write_texture(
                    wgpu::TexelCopyTextureInfo {
                        texture: palette,
                        mip_level: 0,
                        origin: wgpu::Origin3d {
                            x: 0,
                            y: first / PALETTE_ROW + r as u32,
                            z: 0,
                        },
                        aspect: wgpu::TextureAspect::All,
                    },
                    bytemuck::cast_slice(&row[..]),
                    wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(PALETTE_ROW * 4 * 16),
                        rows_per_image: Some(1),
                    },
                    wgpu::Extent3d {
                        width: PALETTE_ROW * 4,
                        height: 1,
                        depth_or_array_layers: 1,
                    },
                );
            }
        };
        if self.statics_written < self.statics.len() {
            // From the start of the row the first new one is in.
            let from = self.statics_written / PALETTE_ROW as usize * PALETTE_ROW as usize;
            write(&self.queue, &self.palette, from as u32, &self.statics[from..]);
            self.statics_written = self.statics.len();
        }
        if !self.dynamic.is_empty() {
            write(&self.queue, &self.palette, dynamic_start, &self.dynamic);
        }
        starts
    }

    /// Draw one frame into `target`: every view, then the overlay. The models the views name are
    /// uploaded from `assets` as they are first seen.
    /// [`Renderer::render`] of the views' actors alone, laid over what `target` already shows
    /// (P213: the Garage's bike and rider over the menu's backdrop): no backdrop, ground, props,
    /// plants, wrapped copies, particles or glows, and nothing cleared but the depth.
    pub fn render_over(&mut self, target: &Target, assets: &Assets, frame: &Scene3) -> Drawn {
        self.over = true;
        let drawn = self.render(target, assets, frame);
        self.over = false;
        drawn
    }

    pub fn render(&mut self, target: &Target, assets: &Assets, frame: &Scene3) -> Drawn {
        let views = frame.views;
        let over = self.over;
        // Each view, and after it each copy of a wrapped world it reaches (MD43), with the ground
        // view it picks its ground into: a pass a view is drawn in, with its own uniforms, props and
        // ground. A copy is the same world drawn from the view's camera moved back by its offset.
        let mut passes: Vec<(usize, Option<[i32; 2]>, usize)> = Vec::with_capacity(views.len());
        let mut copies_used = Vec::new();
        for (v, view) in views.iter().enumerate() {
            passes.push((v, None, v));
            if let Some(w) = self.wrap.filter(|_| !over) {
                let light = *self.view_light(v, frame.light);
                let reach = self.graphics.fog(&light, self.span).reach;
                for k in w.copies(view.camera.eye, reach) {
                    let next = self.copy_slots.len();
                    let slot = COPY_GROUND + *self.copy_slots.entry((v, k)).or_insert(next);
                    copies_used.push(slot);
                    passes.push((v, Some(k), slot));
                }
            }
        }
        // Resolve what the frame names before the palette is written, so a model seen for the first
        // time has its bind pose in this frame's palette: within the upload budget, when there is one
        // (P342), the actors first, then the props and plants, a texture at a time (B62).
        let resolve_at = Instant::now();
        let known = self.model_ids.len();
        let mut up = FrameUploads { at: resolve_at, budget: self.upload_budget, began: false, left: false };
        for view in views {
            for a in view.actors {
                self.model_within(assets, a.model, &mut up);
            }
        }
        for p in 0..self.props.len() {
            if self.props[p].model.is_none() {
                if up.spent() {
                    up.left = true;
                    break;
                }
                let name = std::mem::take(&mut self.props[p].name);
                if let Some(id) = self.model_within(assets, &name, &mut up) {
                    self.props[p].model = Some(id);
                }
                self.props[p].name = name;
            }
        }
        let names: Vec<String> = self
            .grove
            .iter()
            .chain(self.groves.iter().map(|(_, g)| g))
            .flat_map(|g| g.parts())
            .filter(|n| !self.model_ids.contains_key(*n))
            .cloned()
            .collect();
        for name in names {
            if up.spent() {
                up.left = true;
                break;
            }
            self.model_within(assets, &name, &mut up);
        }
        if !up.left {
            self.upload_budget = None;
            // Levels made for a model no longer drawn are let go, and the thread with them (B62).
            self.mips_off = MipsOff::default();
        }
        let (uploads, upload_time) = (self.model_ids.len() - known, resolve_at.elapsed());
        // The sun's shadow maps (V108), each with uniforms of its own after the passes': planned once
        // the frame's models are resolved, so an actor seen for the first time casts from its first
        // frame (the original's maps skipped it, unknown, for one).
        self.plan_sun_maps(views, &passes, frame.light, frame.poses);
        let slots = passes.len() + self.sun.count();
        // Everything a view needs to know before the pass: its uniforms, and its batches.
        if slots as u64 > self.view_capacity {
            self.view_capacity = slots as u64;
            self.view_buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("views"),
                size: VIEW_STRIDE * self.view_capacity,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            self.view_bind = view_bind_group(&self.device, &self.view_layout, &self.view_buffer, &self.palette, &self.sun);
            self.sun.rebind(&self.device, &self.view_buffer, &self.palette);
        }
        let pose_starts = self.write_palette(frame.poses);

        let mut uniforms = vec![0u8; (VIEW_STRIDE as usize) * passes.len()];
        let mut ground_counts = vec![0u32; passes.len()];
        let mut drawn = Drawn {
            triangles: vec![0; views.len()],
            draws: 0,
            ground_levels: Vec::new(),
            ground_visits: 0,
            ground_written: 0,
            props: 0,
            ground_time: std::time::Duration::ZERO,
            actors: views.iter().map(|v| vec![0; v.actors.len()]).collect(),
            uploads,
            upload_time,
            submit_time: std::time::Duration::ZERO,
            first_drawn: Vec::new(),
            parts: PartCounts::default(),
        };
        self.plant_models.clear();
        self.scratch.clear();
        let mut origins = Vec::with_capacity(passes.len());
        for (p, &(v, copy, slot)) in passes.iter().enumerate() {
            let view = &views[v];
            // Its own light and fog, a world's view over its own map (P142), or the frame's.
            let light = &{ *self.view_light(v, frame.light) };
            let (fog, far) = self.fog(light);
            let has_sky = match self.view_skies.get(v) {
                Some(Some(s)) => s.has[0] || s.has[1],
                _ => self.has_sky,
            };
            let [_, _, w, h] = view_rect(target, self.bleed(), view.rect);
            let moved = copy.zip(self.wrap).map(|(k, wrap)| wrap.moved(view.camera, k));
            let camera = moved.as_ref().unwrap_or(view.camera);
            let vp = view_projection(camera, w, h, far);
            let cull = Cull::of(camera, w, h, self.graphics, light, self.span);
            // The sky's ray, as `Sky::draw` makes it: the screen's right and up, whichever way the
            // cross products came out.
            let forward = camera.at.sub(camera.eye).norm();
            let mut right = forward.cross(camera.up()).norm();
            let probe = vp.clip(camera.eye.add(forward).add(right.scale(0.1)));
            if probe[0] / probe[3] < 0.0 {
                right = right.scale(-1.0);
            }
            let mut up = right.cross(forward).norm();
            let probe = vp.clip(camera.eye.add(forward).add(up.scale(0.1)));
            if probe[1] / probe[3] < 0.0 {
                up = up.scale(-1.0);
            }
            let half_h = (camera.fov / 2.0).tan();
            let half_w = half_h * w as f32 / h.max(1) as f32;
            // Drawn relative to the eye (MD15): the matrix looks from the origin, and every point
            // and copy is moved by the eye before it, so far from the map's origin nothing jitters.
            let from_origin = Camera { eye: v3(0.0, 0.0, 0.0), at: camera.at.sub(camera.eye), ..*camera };
            origins.push(camera.eye);
            let sun_fields = self.sun.fields(p, camera.eye);
            let u = ViewUniform {
                vp: reversed(view_projection(&from_origin, w, h, far)).0,
                // w: how far the disc maps' splat runs per pixel (F97), none under the parts switch.
                eye: [camera.eye.x, camera.eye.y, camera.eye.z, self.parts_off.splat_reach.map_or(self.sharp_reach, |r| self.sharp_reach.min(f32::from(r)))],
                sun: [light.sun.x, light.sun.y, light.sun.z, 0.0],
                sun_color: [light.sun_color[0], light.sun_color[1], light.sun_color[2], 0.0],
                ambient: [light.ambient[0], light.ambient[1], light.ambient[2], 0.0],
                fog_color: [light.fog_color[0] as f32, light.fog_color[1] as f32, light.fog_color[2] as f32, 0.0],
                fog: [fog.near, fog.far, if has_sky { 1.0 } else { 0.0 }, fog.max],
                forward: [forward.x, forward.y, forward.z, 0.0],
                right: [right.x * half_w, right.y * half_w, right.z * half_w, 0.0],
                up: [up.x * half_h, up.y * half_h, up.z * half_h, 0.0],
                origin: [camera.eye.x, camera.eye.y, camera.eye.z, 0.0],
                sun_maps: sun_fields.maps,
                sun_tint: sun_fields.tint,
                sun_layer: sun_fields.layer,
                sun_m: sun_fields.m,
                sun_world: sun_fields.world,
                sun_world_m: sun_fields.world_m,
            };
            let at = p * VIEW_STRIDE as usize;
            uniforms[at..at + std::mem::size_of::<ViewUniform>()].copy_from_slice(bytemuck::bytes_of(&u));
            let focal = camera.focal(h as usize);
            // The props: culled against the frustum and the reach (the fog's end, as `draw_scene` culls
            // them, or the whole map), and each at the level of detail the disc's own test picks.
            let fade = self.prop_fade.filter(|_| self.graphics != Graphics::Original);
            // What casts into the view's maps (user 2026-10-30): the movers under On, and the props
            // and plants too under All. A knockable prop is a mover, struck or not (V132).
            use crate::shadow::Caster;
            let casting = [Caster::Prop, Caster::Mover, Caster::Plant].map(|c| self.sun.takes(p, c));
            let bias = self.lod_bias.max(1.0);
            for prop in self.props.iter().filter(|_| !over) {
                let Some(Some(m)) = prop.model else { continue };
                let model = &self.models[m];
                let centre = v3(prop.at.0[3][0], prop.at.0[3][1], prop.at.0[3][2]);
                // A prop out of sight still casts into the view (V108).
                if casting[usize::from(prop.moved)] {
                    let group = crate::psg::group_at(&model.group_distance, centre.sub(camera.eye).len() * bias, model.radius, focal);
                    let inst = InstanceRaw { m: prop.at.0, palette: [model.bind_palette, model.nodes], cover: 1.0 };
                    self.sun.cast(p, None, centre, model.radius, m, group, inst);
                }
                if !cull.sees(centre, model.radius) || !cull.big_enough(centre, model.radius, PROP_PIXELS * bias) {
                    continue;
                }
                let cover = faded_by(fade, centre.sub(camera.eye).len());
                if cover <= 0.0 {
                    continue;
                }
                drawn.props += 1;
                let group = crate::psg::group_at(&model.group_distance, centre.sub(camera.eye).len() * bias, model.radius, focal);
                let key = ((p as u64) << 48) | ((m as u64) << 16) | group.min(0xffff) as u64;
                self.scratch.push((
                    key,
                    0,
                    InstanceRaw {
                        m: prop.at.0,
                        palette: [model.bind_palette, model.nodes],
                        cover,
                    },
                ));
            }
            // The actors: few, and each at the level of detail this camera has earned. Not in a
            // copy: the shell puts each where its nearest copy is.
            for (i, a) in view.actors.iter().enumerate().filter(|_| copy.is_none()) {
                let Some(Some(m)) = self.model_ids.get(a.model).copied() else { continue };
                if !(a.alpha > 0.0) {
                    continue;
                }
                let ghost = if a.alpha < 1.0 { a.alpha.to_bits() } else { 0 };
                let model = &self.models[m];
                let group = match a.lod_from {
                    Some(at) => {
                        let away = at.sub(camera.eye).len() * bias;
                        let loaded = assets.models.get(a.model).map(|l| &l.model);
                        loaded.map_or(0, |l| l.group_for(away, model.radius, focal))
                    }
                    None => 0,
                };
                let palette = match a.pose.and_then(|p| pose_starts.get(p).map(|&s| (s, frame.poses[p].len()))) {
                    Some((start, len)) => [start, len as u32],
                    None => [model.bind_palette, model.nodes],
                };
                let key = ((p as u64) << 48) | ((m as u64) << 16) | group.min(0xffff) as u64;
                let pose = a.pose.and_then(|p| frame.poses.get(p)).map_or(&[][..], |p| p.as_slice());
                let (centre, radius) = actor_sphere(&a.at, pose, model.radius);
                // Out of this view, an actor is not drawn but still casts into it (P223, opentennis's
                // B345: the riders and machines behind the camera were drawn every frame).
                if cull.sees(centre, radius * ACTOR_CULL_GROWTH) {
                    self.scratch.push((key, ghost, InstanceRaw { m: a.at.0, palette, cover: 1.0 }));
                    // Every run of its group is drawn once, solid or see-through, as the passes below do.
                    drawn.actors[v][i] += model.group(group).iter().map(|r| (r.count / 3) as usize).sum::<usize>();
                }
                if ghost == 0 || a.casts {
                    self.sun.cast(p, Some(i), centre, radius, m, group, InstanceRaw { m: a.at.0, palette, cover: 1.0 });
                }
            }
            // The trees and bushes: each a model near, a picture far and both between (V48). Under
            // the original's rule the pictures come in see-through as the actors' ghosts are drawn;
            // under the smooth one (V55) model and picture each draw their share of a screen
            // pattern, so they batch with every other copy of their model and need no sorting.
            for grove in self.grove.iter().chain(self.groves.iter().map(|(_, g)| g)).filter(|_| !over) {
                let species = grove.ecosystem.species.len();
                let ids: Vec<Option<usize>> = grove.parts().map(|n| self.model_ids.get(n).copied().flatten()).collect();
                let mut plants = Vec::new();
                grove.draws(camera, crate::eco::horizontal_fov(camera, w as f32 / h.max(1) as f32), cull.reach, &mut plants);
                // T18: left out of the views, still casting below.
                if self.parts_off.plants {
                    plants.clear();
                }
                for d in &plants {
                    let Some(m) = ids[d.part_index(species)] else { continue };
                    self.plant_models.insert(m);
                    let model = &self.models[m];
                    // The model's reach from its origin, at the plant's largest scale.
                    let row = |r: usize| v3(d.at.0[r][0], d.at.0[r][1], d.at.0[r][2]);
                    let centre = row(3);
                    let radius = model.radius * row(0).len().max(row(1).len()).max(row(2).len());
                    if !cull.sees(centre, radius) || !cull.big_enough(centre, radius, PROP_PIXELS * bias) {
                        continue;
                    }
                    let share = faded_by(fade, centre.sub(camera.eye).len());
                    if share <= 0.0 {
                        continue;
                    }
                    let ghost = if d.alpha < 1.0 { d.alpha.to_bits() } else { 0 };
                    let key = ((p as u64) << 48) | ((m as u64) << 16);
                    let inst = InstanceRaw { m: d.at.0, palette: [model.bind_palette, model.nodes], cover: d.cover * share };
                    self.scratch.push((key, ghost, inst));
                }
                // Every plant near casts, seen or not, as its model ([`crate::eco::Grove::casters`]).
                if casting[2] {
                    plants.clear();
                    grove.casters(camera.eye, crate::shadow::CASCADES[1], &mut plants);
                    for d in &plants {
                        let Some(m) = ids[d.part_index(species)] else { continue };
                        let model = &self.models[m];
                        let row = |r: usize| v3(d.at.0[r][0], d.at.0[r][1], d.at.0[r][2]);
                        let radius = model.radius * row(0).len().max(row(1).len()).max(row(2).len());
                        let inst = InstanceRaw { m: d.at.0, palette: [model.bind_palette, model.nodes], cover: 1.0 };
                        self.sun.cast(p, None, row(3), radius, m, 0, inst);
                    }
                }
            }
            let ground_at = Instant::now();
            if let Some(g) = &mut self.ground {
                g.write_cover(&self.queue);
            }
            ground_counts[p] = if over { 0 } else { self.ground_for(slot, &cull, focal, &mut drawn) };
            drawn.ground_time += ground_at.elapsed();
        }
        // A copy no view reaches this frame lets go of its parts.
        if let Some(g) = &mut self.ground {
            for (s, gv) in g.views.iter_mut().enumerate().skip(COPY_GROUND) {
                if !copies_used.contains(&s) {
                    gv.parts.clear();
                }
            }
        }
        self.sun_map_uniforms(&mut uniforms, passes.len());
        self.upload_sun_casters();
        self.queue.write_buffer(&self.view_buffer, 0, &uniforms);

        // Gather the copies into batches, model by model, and upload them as one buffer.
        self.scratch.sort_unstable_by_key(|(k, g, _)| (*k, *g));
        self.batches.clear();
        self.flat.clear();
        for (i, (key, ghost, inst)) in self.scratch.iter().enumerate() {
            let (view, model, group) = ((key >> 48) as usize, ((key >> 16) & 0xffff_ffff) as usize, (key & 0xffff) as usize);
            let ghost = *ghost;
            match self.batches.last_mut() {
                Some(b) if b.view == view && b.model == model && b.group == group && b.ghost == ghost => b.count += 1,
                _ => self.batches.push(Batch {
                    view,
                    model,
                    group,
                    ghost,
                    first: i as u32,
                    count: 1,
                }),
            }
            let mut inst = *inst;
            let o = origins[view];
            inst.m[3][0] -= o.x;
            inst.m[3][1] -= o.y;
            inst.m[3][2] -= o.z;
            self.flat.push(inst);
        }
        if self.flat.len() as u64 > self.instance_capacity {
            self.instance_capacity = (self.flat.len() as u64).next_power_of_two();
            self.instances = self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("instances"),
                size: self.instance_capacity * std::mem::size_of::<InstanceRaw>() as u64,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
        }
        if !self.flat.is_empty() {
            self.queue.write_buffer(&self.instances, 0, bytemuck::cast_slice(&self.flat));
        }
        self.write_overlay(target, frame.overlay);

        let place = PlaceUniform {
            origin: [target.frame[0] as f32, target.frame[1] as f32],
            scale: target.scale.max(1) as f32,
            _pad: 0.0,
        };
        let bled = self.bled_sprites(target, frame.sprites);
        let sprites = self.sprites.prepare(&self.device, &self.queue, place, target.size, bled.as_deref().unwrap_or(frame.sprites));
        let scale = scale::quantise(self.render_scale);
        let bleed = self.bleed();
        let picture = picture_rect(target, bleed);
        let [px, py, pw, ph] = picture;
        let drawn_at = if pw > 0 && ph > 0 && !over { scale } else { 1.0 };
        let timed = self.timer.as_mut().and_then(|t| t.begin(drawn_at));
        let mut scope = self.staged.then(|| self.watched("the sun maps"));
        let mut encoder = self.device.create_command_encoder(&Default::default());
        drawn.draws += self.draw_sun_maps(&mut encoder, passes.len(), timed);
        // The roads and ruts under each view, drawn sharp again round any that has moved (V67, V89).
        self.stage(&mut encoder, &mut scope, "the ground meshes");
        if let Some(m) = self.ground.as_mut().and_then(|g| g.meshes.as_mut()) {
            let eyes: Vec<V3> = views.iter().map(|v| v.camera.eye).collect();
            m.follow(&self.device, &self.queue, &mut encoder, &eyes);
        }
        // The frame's timestamps go on its first and last passes (P346: Metal writes none from an
        // empty pass, so the iPhone timed no frame).
        let timestamps = timer::writes;
        if (scale < 1.0 || self.display_blend) && pw > 0 && ph > 0 && !over {
            // The views into the low texture, each view's edges scaled and rounded so they still meet;
            // then the low texture stretched over the picture (the frame and its bleed), and the
            // overlay over that at full size. The display blend (B93b) goes this way at scale 1 too,
            // to read the views back as it lays them on.
            let size = scale::scaled((pw, ph), scale);
            self.stage(&mut encoder, &mut scope, "the views");
            let (low, low_depth) = self.upscale.low(&self.device, self.format, &self.clamp_sampler, size);
            {
                let mut pass = begin_pass(&mut encoder, &low, &low_depth, "views", timestamps(&self.timer, timed, true, false));
                let (kx, ky) = (size.0 as f32 / pw as f32, size.1 as f32 / ph as f32);
                let rect = |r: [u32; 4]| {
                    let [x, y, w, h] = view_rect(target, bleed, r);
                    let (x, y) = (x - px, y - py);
                    let (x0, y0) = ((x as f32 * kx).round() as u32, (y as f32 * ky).round() as u32);
                    let (x1, y1) = (((x + w) as f32 * kx).round() as u32, ((y + h) as f32 * ky).round() as u32);
                    [x0, y0, x1.saturating_sub(x0), y1.saturating_sub(y0)]
                };
                self.draw_views(&mut pass, views, &passes, &ground_counts, rect, size, &mut drawn);
            }
            self.stage(&mut encoder, &mut scope, "the picture and overlay");
            let depth = self.depth_for(target.size);
            let mut pass = begin_pass(&mut encoder, target.view, &depth, "frame", timestamps(&self.timer, timed, false, true));
            pass.set_scissor_rect(px, py, pw, ph);
            let [_, _, fw, fh] = target.frame;
            let blend = self.display_blend.then(|| [fw as f32 / 640.0, fh as f32 / 448.0]);
            self.upscale.draw(&self.queue, &mut pass, picture, blend);
            drawn.draws += 1;
            self.draw_overlay(&mut pass, target, frame, sprites, &mut drawn);
        } else {
            self.stage(&mut encoder, &mut scope, "the views and overlay");
            let depth = self.depth_for(target.size);
            let mut pass = match over {
                true => begin_pass_over(&mut encoder, target.view, &depth, timestamps(&self.timer, timed, true, true)),
                false => begin_pass(&mut encoder, target.view, &depth, "frame", timestamps(&self.timer, timed, true, true)),
            };
            let rect = |r: [u32; 4]| view_rect(target, bleed, r);
            self.draw_views(&mut pass, views, &passes, &ground_counts, rect, target.size, &mut drawn);
            self.draw_overlay(&mut pass, target, frame, sprites, &mut drawn);
        }
        let submit_at = Instant::now();
        self.queue.submit([encoder.finish()]);
        drawn.submit_time = submit_at.elapsed();
        // The paint arrays made again at resume, a few more layers next frame (F99): after the
        // submit, as the maps' leaves it writes would otherwise go ahead of this frame's draws.
        if ground_counts.iter().any(|&n| n > 0) {
            self.warm_ground_paint();
        }
        drop(scope);
        if let (Some(t), Some(k)) = (self.timer.as_mut(), timed) {
            t.submitted(&self.queue, k);
        }
        drawn
    }

    /// Draw one triangle into a pixel of `target` with every model pipeline, the particles' and the
    /// glows' (P377), for a warm frame after [`Renderer::render`]: a ride's put-back ghost, first
    /// glow or first particle is then not that pipeline's first draw. Its picture is not kept.
    pub fn warm_pipelines(&mut self, target: &Target) {
        let triangle = 3 * std::mem::size_of::<MeshVertex>() as u64;
        let depth = self.depth_for(target.size);
        let (Some(model), Some(material)) = (self.models.iter().find(|m| m.vertices.size() >= triangle), self.materials.first()) else {
            return;
        };
        let mut keys: Vec<PipelineKey> = self.pipelines.keys().copied().collect();
        keys.sort_by_key(|k| k.bit());
        let mut encoder = self.device.create_command_encoder(&Default::default());
        {
            let mut pass = begin_pass(&mut encoder, target.view, &depth, "warm", None);
            pass.set_scissor_rect(0, 0, 1, 1);
            pass.set_blend_constant(wgpu::Color::WHITE);
            let offset = [0];
            for key in keys {
                pass.set_pipeline(&self.pipelines[&key]);
                pass.set_bind_group(0, &self.view_bind, &offset);
                pass.set_bind_group(1, &material.bind, &[]);
                pass.set_vertex_buffer(0, model.vertices.slice(..triangle));
                pass.set_vertex_buffer(1, self.instances.slice(..std::mem::size_of::<InstanceRaw>() as u64));
                pass.draw(0..3, 0..1);
                self.drawn_kinds.fetch_or(1 << key.bit(), std::sync::atomic::Ordering::Relaxed);
            }
            if let Some(particles) = &self.particles {
                particles.warm(&mut pass, &self.view_bind, &offset);
                self.drawn_kinds.fetch_or(1 << 12, std::sync::atomic::Ordering::Relaxed);
            }
            if let Some(glows) = &self.glows {
                glows.warm(&mut pass, &self.view_bind, &offset);
                self.drawn_kinds.fetch_or(1 << 13, std::sync::atomic::Ordering::Relaxed);
            }
        }
        self.queue.submit([encoder.finish()]);
    }

    /// Whether [`Renderer::gpu_times`] has anything to say on this adapter (V122).
    pub fn timed(&self) -> bool {
        self.timer.is_some()
    }

    /// The GPU's time for the views and overlay of each [`Renderer::render`] it has finished since the
    /// last call, with the render scale each was drawn at: a frame or few behind, and empty where the
    /// adapter has no timestamps.
    pub fn gpu_times(&mut self) -> Vec<(std::time::Duration, f32)> {
        match self.timer.as_mut() {
            Some(t) => t.take(&self.device, &self.queue),
            None => Vec::new(),
        }
    }

    /// The sun maps' GPU time of each frame [`Renderer::gpu_times`] has read since the last call, timed
    /// apart from the views (F96); empty where the frames drew none, or the adapter has no timestamps.
    pub fn gpu_shadow_times(&mut self) -> Vec<std::time::Duration> {
        self.timer.as_mut().map(timer::Timer::shadows).unwrap_or_default()
    }

    /// The frames [`Renderer::gpu_times`] could not time since the last call, and why (P346: the
    /// iPhone timed one frame in hundreds).
    pub fn gpu_misses(&mut self) -> timer::Misses {
        self.timer.as_mut().map(timer::Timer::misses).unwrap_or_default()
    }

    /// View `v`'s ground for this frame: what each piece's quadtree picks from this view's camera
    /// ([`GroundTree::select`]: culled and coarsened a branch at a time, balanced and stitched), and
    /// the chunks picked written into the view's own index buffers, a part for each block of
    /// [`GROUND_BLOCK`] chunks a side and one for each bigger node drawn whole — a part only when its
    /// picks changed since its last frame. How many indices it holds.
    fn ground_for(&mut self, v: usize, cull: &Cull, focal: f32, drawn: &mut Drawn) -> u32 {
        let pixels = GROUND_PIXELS * self.lod_bias.max(1.0);
        let Some(g) = &mut self.ground else { return 0 };
        let top = lod_levels(g.cells);
        while g.views.len() <= v {
            g.views.push(GroundView { parts: std::collections::BTreeMap::new(), count: 0, indices: Vec::new(), picks: Vec::new(), frame: 0 });
        }
        if drawn.ground_levels.len() <= top as usize {
            drawn.ground_levels.resize(top as usize + 1, 0);
        }
        let see = |c: V3, r: f32| cull.sees(c, r).then(|| cull.distance(c, r));
        let level = |e: &[f32], d: f32| lod_level(e, d, focal, pixels);
        let holds = |c: V3, r: f32| cull.holds(c, r);
        let look = Look { look: &see, level: &level, holds: &holds };
        let hidden: HashSet<u32> = g.fades.iter().filter(|f| f.1 .0 <= 0.0).map(|f| *f.0).collect();
        let (cells, gv) = (g.cells, &mut g.views[v]);
        gv.frame += 1;
        let frame = gv.frame;
        let mut picks = std::mem::take(&mut gv.picks);
        for (&piece, (first, count, tree)) in &mut g.trees {
            // A piece not shown, or a stand-in whose piece is wholly (V92), draws nothing.
            if hidden.contains(&piece) {
                continue;
            }
            drawn.ground_visits += tree.select(&look, &mut picks);
            // The picks come in the tree's order, so a block's, or a whole node's, are one run.
            let block = |p: &Pick| {
                let (x, z, size) = tree.square(p.node);
                if size >= GROUND_BLOCK { (1u64 << 63) | u64::from(p.node) } else { u64::from(x / GROUND_BLOCK) << 32 | u64::from(z / GROUND_BLOCK) }
            };
            let mut at = 0;
            while at < picks.len() {
                let key = block(&picks[at]);
                let end = at + picks[at..].iter().take_while(|p| block(p) == key).count();
                let run = &picks[at..end];
                at = end;
                for p in run {
                    drawn.ground_levels[p.level as usize] += tree.chunks(p.node).len();
                }
                // A part is built again only when its picks change (MD28: the whole view's,
                // millions of indices in a world, was built again nearly every frame).
                let part = gv.parts.entry((piece, key)).or_insert_with(|| GroundPart {
                    buffer: self.device.create_buffer(&wgpu::BufferDescriptor {
                        label: Some("ground indices"),
                        size: 4,
                        usage: wgpu::BufferUsages::INDEX | wgpu::BufferUsages::COPY_DST,
                        mapped_at_creation: false,
                    }),
                    capacity: 0,
                    key: None,
                    count: 0,
                    runs: Vec::new(),
                    frame,
                });
                part.frame = frame;
                if part.key.as_deref() == Some(run) {
                    continue;
                }
                let chunks = &mut g.chunks[*first..*first + *count];
                // The stitchings of chunks with holes these picks ask for that are not made yet.
                for p in run {
                    for &c in tree.chunks(p.node) {
                        if let Some((missing, made)) = &mut chunks[c as usize].own {
                            made[(p.level * 16 + p.mask) as usize].get_or_insert_with(|| lod_indices_holed(cells, p.level, sides(p.mask as usize), missing));
                        }
                    }
                }
                let indices = &mut gv.indices;
                indices.clear();
                part.runs.clear();
                for page in 0..g.pages.len() as u32 {
                    let from = indices.len() as u32;
                    for p in run {
                        for &c in tree.chunks(p.node) {
                            let chunk = &chunks[c as usize];
                            if chunk.page != page {
                                continue;
                            }
                            let pattern = match &chunk.own {
                                Some((_, made)) => made[(p.level * 16 + p.mask) as usize].as_ref().expect("made above"),
                                None => &g.patterns[(p.level * 16 + p.mask) as usize],
                            };
                            indices.extend(pattern.iter().map(|i| i + chunk.base));
                        }
                    }
                    if indices.len() as u32 > from {
                        part.runs.push((page, from, indices.len() as u32 - from));
                    }
                }
                let bytes = (indices.len() * 4) as u64;
                if bytes > part.capacity {
                    part.capacity = bytes.next_power_of_two();
                    part.buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
                        label: Some("ground indices"),
                        size: part.capacity,
                        usage: wgpu::BufferUsages::INDEX | wgpu::BufferUsages::COPY_DST,
                        mapped_at_creation: false,
                    });
                }
                if !indices.is_empty() {
                    self.queue.write_buffer(&part.buffer, 0, bytemuck::cast_slice(indices));
                }
                part.count = indices.len() as u32;
                part.key = Some(run.to_vec());
                drawn.ground_written += 1;
            }
        }
        // What this frame did not pick is not drawn.
        gv.parts.retain(|_, p| p.frame == frame);
        gv.picks = picks;
        gv.count = gv.parts.values().map(|p| p.count).sum();
        gv.count
    }

    /// Count pipeline `bit` drawn with, naming it in `drawn` the first time (P377): 0 to 11 the
    /// models' ([`PipelineKey::bit`]), then the particles' and the glows'.
    fn note_drawn(&self, bit: u32, name: impl FnOnce() -> String, drawn: &mut Drawn) {
        let seen = self.drawn_kinds.fetch_or(1 << bit, std::sync::atomic::Ordering::Relaxed);
        if seen & 1 << bit == 0 {
            drawn.first_drawn.push(name());
        }
    }

    /// Every view into `pass`, each at `rect` of its frame rectangle, inside a target of `bounds`.
    #[allow(clippy::too_many_arguments)]
    fn draw_views(
        &self,
        pass: &mut wgpu::RenderPass,
        views: &[View],
        passes: &[(usize, Option<[i32; 2]>, usize)],
        ground_counts: &[u32],
        rect: impl Fn([u32; 4]) -> [u32; 4],
        bounds: (u32, u32),
        drawn: &mut Drawn,
    ) {
        let stride = std::mem::size_of::<InstanceRaw>() as u64;
        let mut b = 0;
        for (p, &(v, copy, slot)) in passes.iter().enumerate() {
            let view = &views[v];
            let [x, y, w, h] = rect(view.rect);
            // A copy of a wrapped world goes after its view's own pass, into the same depth, and
            // without a backdrop of its own.
            let end = (b..self.batches.len()).find(|&i| self.batches[i].view != p).unwrap_or(self.batches.len());
            let mine = &self.batches[b..end];
            b = end;
            if w == 0 || h == 0 || x + w > bounds.0 || y + h > bounds.1 {
                continue;
            }
            pass.set_viewport(x as f32, y as f32, w as f32, h as f32, 0.0, 1.0);
            pass.set_scissor_rect(x, y, w, h);
            let offset = [(p as u64 * VIEW_STRIDE) as u32];
            // The backdrop: the sky, or the fog's colour.
            if copy.is_none() && !self.over {
                pass.set_pipeline(&self.sky_pipeline);
                pass.set_bind_group(0, &self.view_bind, &offset);
                let sky = match self.view_skies.get(v) {
                    Some(Some(s)) => &s.bind,
                    _ => &self.sky_bind,
                };
                pass.set_bind_group(1, sky, &[]);
                pass.draw(0..3, 0..1);
                drawn.draws += 1;
            }
            // The ground: the chunks this view sees, each at its level, in a draw a piece and page.
            if let Some(ground) = &self.ground
                && let Some(gv) = ground.views.get(slot)
                && ground_counts[p] > 0
            {
                pass.set_pipeline(&ground.pipeline);
                pass.set_bind_group(0, &self.view_bind, &offset);
                pass.set_bind_group(1, &ground.bind, &[]);
                if let Some(m) = &ground.meshes {
                    pass.set_bind_group(2, m.bind(v), &[]);
                } else if let Some((_, empty)) = &ground.no_meshes {
                    pass.set_bind_group(2, empty, &[]);
                }
                // 0 the whole ground's pipeline, 1 a fading piece's, 2 the stand-in's (V92).
                let mut using = 0;
                // T18: a join's ground, the maps' own or the stand-in (F97), each counted and each
                // left out under its switch.
                let is_join = |piece: u32| piece != STAND_IN && self.first_join.is_some_and(|f| piece >= f);
                let off = self.parts_off;
                for (key, part) in gv.parts.iter().filter(|(_, p)| p.count > 0) {
                    let join = is_join(key.0);
                    let stand_in = key.0 == STAND_IN;
                    if (join && off.joins_ground) || (stand_in && off.stand_in) || (!join && !stand_in && off.maps_ground) {
                        continue;
                    }
                    // How much of its piece is shown, as the instance (V92). The stand-in's number
                    // is the last, so it is drawn after every piece, behind them.
                    let fade = ground.fade_instance(key.0);
                    let wants = match (&ground.cover, key.0 == STAND_IN) {
                        (Some(c), true) => {
                            if using != 2 {
                                pass.set_pipeline(&c.pipeline);
                                pass.set_bind_group(3, &c.bind, &[]);
                            }
                            2
                        }
                        _ => usize::from(fade != 0),
                    };
                    if wants != using && wants != 2 {
                        pass.set_pipeline(if wants == 1 { &ground.fading } else { &ground.pipeline });
                    }
                    using = wants;
                    pass.set_index_buffer(part.buffer.slice(..), wgpu::IndexFormat::Uint32);
                    for &(page, first, count) in &part.runs {
                        pass.set_vertex_buffer(0, ground.pages[page as usize].slice(..));
                        pass.draw_indexed(first..first + count, 0, fade..fade + 1);
                        drawn.draws += 1;
                        let part = match (join, stand_in) {
                            (true, _) => &mut drawn.parts.joins_ground,
                            (_, true) => &mut drawn.parts.stand_in,
                            _ => &mut drawn.parts.maps_ground,
                        };
                        part.add((count / 3) as usize);
                        drawn.triangles[v] += (count / 3) as usize;
                    }
                }
            }
            // The models: the opaque runs of every batch, then the translucent ones over them —
            // those that write depth first, then those that leave it alone (V107), which can hide
            // nothing and so must come after whatever is behind them: the prop's spinning disc.
            for (blended, writes) in [(false, true), (true, true), (true, false)] {
                let late = |r: &Range| r.blended == blended && (!blended || self.materials[r.material].pipeline.depth_write == writes);
                let mut current: Option<PipelineKey> = None;
                let mut bound: Option<usize> = None;
                for batch in mine.iter().filter(|b| b.ghost == 0) {
                    let model = &self.models[batch.model];
                    let ranges = model.group(batch.group);
                    if !ranges.iter().any(late) {
                        continue;
                    }
                    pass.set_vertex_buffer(0, model.vertices.slice(..));
                    // The batch's own copies, from the start of the buffer slice: WebGL2 has no
                    // first instance to draw from.
                    pass.set_vertex_buffer(1, self.instances.slice(batch.first as u64 * stride..(batch.first + batch.count) as u64 * stride));
                    for r in ranges.iter().filter(|r| late(r)) {
                        let material = &self.materials[r.material];
                        if current != Some(material.pipeline) {
                            pass.set_pipeline(&self.pipelines[&material.pipeline]);
                            pass.set_bind_group(0, &self.view_bind, &offset);
                            current = Some(material.pipeline);
                            self.note_drawn(material.pipeline.bit(), || material.pipeline.name(), drawn);
                        }
                        if bound != Some(r.material) {
                            pass.set_bind_group(1, &material.bind, &[]);
                            bound = Some(r.material);
                        }
                        pass.draw(r.start..r.start + r.count, 0..batch.count);
                        drawn.draws += 1;
                        drawn.triangles[v] += (r.count / 3 * batch.count) as usize;
                        let plant = self.plant_models.contains(&batch.model);
                        if plant {
                            drawn.parts.plants.add((r.count / 3 * batch.count) as usize);
                        }
                        if let Some((rest, key)) = &material.rest {
                            self.note_drawn(key.bit(), || key.name(), drawn);
                            pass.set_pipeline(&self.pipelines[key]);
                            pass.set_bind_group(0, &self.view_bind, &offset);
                            pass.set_bind_group(1, rest, &[]);
                            (current, bound) = (Some(*key), None);
                            pass.draw(r.start..r.start + r.count, 0..batch.count);
                            drawn.draws += 1;
                            if plant {
                                drawn.parts.plants.add((r.count / 3 * batch.count) as usize);
                            }
                        }
                    }
                }
            }
            // The see-through copies last, over everything else in the view: every run of each,
            // its solid ones first, at its alpha as the blend constant.
            let mut current: Option<PipelineKey> = None;
            let mut bound: Option<usize> = None;
            for batch in mine.iter().filter(|b| b.ghost != 0) {
                let model = &self.models[batch.model];
                let alpha = f32::from_bits(batch.ghost) as f64;
                pass.set_blend_constant(wgpu::Color { r: alpha, g: alpha, b: alpha, a: alpha });
                pass.set_vertex_buffer(0, model.vertices.slice(..));
                pass.set_vertex_buffer(1, self.instances.slice(batch.first as u64 * stride..(batch.first + batch.count) as u64 * stride));
                for r in model.group(batch.group) {
                    let material = &self.materials[r.material];
                    let key = PipelineKey { ghost: true, ..material.pipeline };
                    if current != Some(key) {
                        pass.set_pipeline(&self.pipelines[&key]);
                        pass.set_bind_group(0, &self.view_bind, &offset);
                        current = Some(key);
                        self.note_drawn(key.bit(), || key.name(), drawn);
                    }
                    if bound != Some(r.material) {
                        pass.set_bind_group(1, &material.bind, &[]);
                        bound = Some(r.material);
                    }
                    pass.draw(r.start..r.start + r.count, 0..batch.count);
                    drawn.draws += 1;
                    drawn.triangles[v] += (r.count / 3 * batch.count) as usize;
                    let plant = self.plant_models.contains(&batch.model);
                    if plant {
                        drawn.parts.plants.add((r.count / 3 * batch.count) as usize);
                    }
                    if let Some((rest, key)) = &material.rest {
                        let key = PipelineKey { ghost: true, ..*key };
                        self.note_drawn(key.bit(), || key.name(), drawn);
                        pass.set_pipeline(&self.pipelines[&key]);
                        pass.set_bind_group(0, &self.view_bind, &offset);
                        pass.set_bind_group(1, rest, &[]);
                        (current, bound) = (Some(key), None);
                        pass.draw(r.start..r.start + r.count, 0..batch.count);
                        drawn.draws += 1;
                        if plant {
                            drawn.parts.plants.add((r.count / 3 * batch.count) as usize);
                        }
                    }
                }
            }
            // The particles and the glows are the view's own, not a copy's.
            if copy.is_some() || self.over {
                continue;
            }
            // The particles, over the models (P58).
            if let Some(particles) = &self.particles
                && particles.draw(pass, &self.view_bind, &offset)
            {
                drawn.draws += 1;
                self.note_drawn(12, || "particles".to_string(), drawn);
            }
            // The start zones' and markers' glows, over the particles (V51).
            if let Some(glows) = &self.glows {
                let draws = glows.draw(pass, &self.view_bind, &offset, v);
                if draws > 0 {
                    self.note_drawn(13, || "glows".to_string(), drawn);
                }
                drawn.draws += draws;
            }
        }
    }

    /// The overlay's patches, then the sprites, over the whole frame: the sprites last, as the pause
    /// is one of them and goes over everything, a debug HUD's patch too.
    fn draw_overlay(&self, pass: &mut wgpu::RenderPass, target: &Target, frame: &Scene3, sprites: bool, drawn: &mut Drawn) {
        let [x, y, w, h] = target.frame;
        pass.set_viewport(0.0, 0.0, target.size.0 as f32, target.size.1 as f32, 0.0, 1.0);
        pass.set_scissor_rect(x, y, w.min(target.size.0.saturating_sub(x)), h.min(target.size.1.saturating_sub(y)));
        if let Some(overlay) = &self.overlay
            && !frame.overlay.is_empty()
        {
            for pipeline in [&self.overlay_mul, &self.overlay_add] {
                pass.set_pipeline(pipeline);
                pass.set_bind_group(0, &overlay.bind, &[]);
                pass.draw(0..3, 0..1);
                drawn.draws += 1;
            }
        }
        if sprites {
            let [x, y, w, h] = picture_rect(target, self.bleed());
            pass.set_scissor_rect(x, y, w, h);
            drawn.draws += self.sprites.draw(pass);
        }
    }

    /// [`Renderer::bleed`], while it is drawing a frame of its own (not an actor laid over a menu).
    fn bleed(&self) -> [u32; 4] {
        if self.over { [0; 4] } else { self.bleed }
    }

    /// `sprites` run on into [`Renderer::bleed`] ([`bleed_out`]); none when there is none.
    fn bled_sprites(&self, target: &Target, sprites: &[Sprite]) -> Option<Vec<Sprite>> {
        let bleed = self.bleed();
        if bleed == [0; 4] || sprites.is_empty() {
            return None;
        }
        let s = target.scale.max(1) as f32;
        let frame = (target.frame[2] as f32 / s, target.frame[3] as f32 / s);
        Some(bleed_out(sprites, frame, bleed.map(|b| b as f32 / s)))
    }

    /// Sprites alone on `target`, black round and under them (V30): the front end's menus, which
    /// have no world under them.
    pub fn draw_sprites(&mut self, target: &Target, sprites: &[Sprite]) {
        let place = PlaceUniform {
            origin: [target.frame[0] as f32, target.frame[1] as f32],
            scale: target.scale.max(1) as f32,
            _pad: 0.0,
        };
        let bled = self.bled_sprites(target, sprites);
        let any = self.sprites.prepare(&self.device, &self.queue, place, target.size, bled.as_deref().unwrap_or(sprites));
        let depth = self.depth_for(target.size);
        let mut encoder = self.device.create_command_encoder(&Default::default());
        {
            let mut pass = begin_pass(&mut encoder, target.view, &depth, "sprites", None);
            let [x, y, w, h] = picture_rect(target, self.bleed());
            pass.set_scissor_rect(x, y, w, h);
            if any {
                self.sprites.draw(&mut pass);
            }
        }
        self.queue.submit([encoder.finish()]);
    }

    /// The pictures [`Sprite::image`] counts into, uploaded now and kept: the HUD's art.
    pub fn set_images(&mut self, images: &[&Texture]) {
        let _watch = self.watched("the sprites' images");
        self.sprites.set_images(&self.device, &self.queue, &self.clamp_sampler, images);
    }

    /// A [`Layer`] of sprites with its own `images`, for [`Renderer::draw_layer`].
    pub fn layer(&self, images: &[&Texture]) -> Layer {
        let _watch = self.watched("a sprite layer");
        let mut sprites = sprite::Sprites::new(&self.device, &self.queue, self.format, &self.clamp_sampler);
        sprites.set_images(&self.device, &self.queue, &self.clamp_sampler, images);
        Layer { sprites }
    }

    /// Draw `sprites` over what `target` already shows, as [`Renderer::draw_sprites`] does but
    /// without clearing it first (P200).
    pub fn draw_layer(&mut self, layer: &mut Layer, target: &Target, sprites: &[Sprite]) {
        let place = PlaceUniform {
            origin: [target.frame[0] as f32, target.frame[1] as f32],
            scale: target.scale.max(1) as f32,
            _pad: 0.0,
        };
        if !layer.sprites.prepare(&self.device, &self.queue, place, target.size, sprites) {
            return;
        }
        let depth = self.depth_for(target.size);
        let mut encoder = self.device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("layer"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target.view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &depth,
                    depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(0.0), store: wgpu::StoreOp::Discard }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            let [x, y, w, h] = target.frame;
            pass.set_scissor_rect(x, y, w.min(target.size.0.saturating_sub(x)), h.min(target.size.1.saturating_sub(y)));
            layer.sprites.draw(&mut pass);
        }
        self.queue.submit([encoder.finish()]);
    }

    /// Put this frame's overlay patches into the overlay textures, after putting last frame's back.
    fn write_overlay(&mut self, target: &Target, patches: &[Patch]) {
        let size = (target.frame[2] / target.scale.max(1), target.frame[3] / target.scale.max(1));
        if patches.is_empty() && self.overlay.as_ref().is_none_or(|o| o.last.is_empty()) {
            return;
        }
        if self.overlay.as_ref().is_none_or(|o| o.size != size) {
            let texture = |label, fill: u8| {
                let t = self.device.create_texture(&wgpu::TextureDescriptor {
                    label: Some(label),
                    size: wgpu::Extent3d {
                        width: size.0.max(1),
                        height: size.1.max(1),
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: wgpu::TextureFormat::Rgba8Unorm,
                    usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                    view_formats: &[],
                });
                let px = vec![fill; (size.0.max(1) * size.1.max(1) * 4) as usize];
                write_layer(&self.queue, &t, 0, 0, (size.0.max(1), size.1.max(1)), 4, &px);
                t
            };
            let (mul, add) = (texture("overlay mul", 255), texture("overlay add", 0));
            let place = self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("overlay place"),
                size: std::mem::size_of::<PlaceUniform>() as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            let bind = self.place_bind(&mul, &add, &place);
            self.overlay = Some(Overlay {
                size,
                mul,
                add,
                place,
                bind,
                last: Vec::new(),
                kept: Vec::new(),
            });
        }
        let overlay = self.overlay.as_mut().expect("made above");
        let place = PlaceUniform {
            origin: [target.frame[0] as f32, target.frame[1] as f32],
            scale: target.scale.max(1) as f32,
            _pad: 0.0,
        };
        self.queue.write_buffer(&overlay.place, 0, bytemuck::bytes_of(&place));
        if overlay.kept.as_slice() == patches {
            return;
        }
        overlay.kept = patches.to_vec();
        let clip = |r: [u32; 4]| {
            let (x, y) = (r[0].min(size.0), r[1].min(size.1));
            [x, y, r[2].min(size.0 - x), r[3].min(size.1 - y)]
        };
        let put = |queue: &wgpu::Queue, t: &wgpu::Texture, r: [u32; 4], px: &[u8]| {
            queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: t,
                    mip_level: 0,
                    origin: wgpu::Origin3d { x: r[0], y: r[1], z: 0 },
                    aspect: wgpu::TextureAspect::All,
                },
                px,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(r[2] * 4),
                    rows_per_image: Some(r[3]),
                },
                wgpu::Extent3d {
                    width: r[2],
                    height: r[3],
                    depth_or_array_layers: 1,
                },
            );
        };
        for r in std::mem::take(&mut overlay.last) {
            let r = clip(r);
            if r[2] == 0 || r[3] == 0 {
                continue;
            }
            let n = (r[2] * r[3] * 4) as usize;
            put(&self.queue, &overlay.mul, r, &vec![255; n]);
            put(&self.queue, &overlay.add, r, &vec![0; n]);
        }
        for p in patches {
            let r = clip(p.rect);
            if r[2] == 0 || r[3] == 0 || p.mul.len() < (p.rect[2] * p.rect[3] * 3) as usize {
                continue;
            }
            let rgba = |px: &[u8]| -> Vec<u8> {
                let mut out = Vec::with_capacity((r[2] * r[3] * 4) as usize);
                for y in 0..r[3] as usize {
                    let row = &px[y * p.rect[2] as usize * 3..][..r[2] as usize * 3];
                    for c in row.chunks_exact(3) {
                        out.extend_from_slice(&[c[0], c[1], c[2], 255]);
                    }
                }
                out
            };
            put(&self.queue, &overlay.mul, r, &rgba(&p.mul));
            put(&self.queue, &overlay.add, r, &rgba(&p.add));
            overlay.last.push(r);
        }
    }

    fn place_bind(&self, a: &wgpu::Texture, b: &wgpu::Texture, place: &wgpu::Buffer) -> wgpu::BindGroup {
        let (a, b) = (a.create_view(&Default::default()), b.create_view(&Default::default()));
        self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("place"),
            layout: &self.place_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&a),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&b),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: place.as_entire_binding(),
                },
            ],
        })
    }

    /// Put a frame the CPU drew (RGB rows, `width` by `height`) on `target`, at its frame rectangle
    /// and scale, black round it: the front end's menus, which are drawn in software.
    pub fn blit(&mut self, target: &Target, rgb: &[u8], width: u32, height: u32) {
        if self.blit.as_ref().is_none_or(|b| b.size != (width, height)) {
            let texture = self.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("blit"),
                size: wgpu::Extent3d {
                    width: width.max(1),
                    height: height.max(1),
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            });
            let place = self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("blit place"),
                size: std::mem::size_of::<PlaceUniform>() as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            let bind = self.place_bind(&texture, &texture, &place);
            self.blit = Some(Blit {
                size: (width, height),
                texture,
                place,
                bind,
                rgba: Vec::new(),
            });
        }
        let blit = self.blit.as_mut().expect("made above");
        blit.rgba.clear();
        for c in rgb.chunks_exact(3).take((width * height) as usize) {
            blit.rgba.extend_from_slice(&[c[0], c[1], c[2], 255]);
        }
        if blit.rgba.len() < (width * height * 4) as usize {
            return;
        }
        write_layer(&self.queue, &blit.texture, 0, 0, (width.max(1), height.max(1)), 4, &blit.rgba);
        self.blit_again(target);
    }

    /// Put the frame [`Renderer::blit`] last put on a target on `target` again, without sending it
    /// (V30): a menu standing still at 4K is 33 megabytes a frame less to convert and upload.
    pub fn blit_again(&mut self, target: &Target) {
        let Some(blit) = self.blit.as_ref() else { return };
        let place = PlaceUniform {
            origin: [target.frame[0] as f32, target.frame[1] as f32],
            scale: target.scale.max(1) as f32,
            _pad: 0.0,
        };
        self.queue.write_buffer(&blit.place, 0, bytemuck::bytes_of(&place));
        let mut encoder = self.device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("blit"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target.view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            let [x, y, w, h] = target.frame;
            pass.set_scissor_rect(x, y, w.min(target.size.0 - x.min(target.size.0)), h.min(target.size.1 - y.min(target.size.1)));
            pass.set_pipeline(&self.blit_pipeline);
            pass.set_bind_group(0, &blit.bind, &[]);
            pass.draw(0..3, 0..1);
        }
        self.queue.submit([encoder.finish()]);
    }
}

/// The ground's shader, with the track's paint program written out pass by pass (`Splat::paint`).
fn ground_wgsl(paint: Option<&Splat>, dirt: [f32; 3]) -> String {
    let mut s = String::from(VIEW_WGSL);
    s.push_str(
        "@group(1) @binding(0) var tiled: sampler;\n\
         @group(1) @binding(1) var clamped: sampler;\n\
         @group(1) @binding(2) var shadow: texture_2d<f32>;\n",
    );
    let layers = paint.map_or(0, |p| p.textures.len());
    for i in 0..layers {
        s.push_str(&format!("@group(1) @binding({}) var layer{i}: texture_2d<f32>;\n", 3 + i));
    }
    // The roads and ruts drawn into the paint after its passes (V67).
    let meshed = paint.is_some_and(|p| p.meshes.is_some());
    if meshed {
        s.push_str(ground_mesh::WGSL_BINDINGS);
    }
    s.push_str(GROUND_VS_WGSL);
    s.push_str(&crate::splat::paint_depth_wgsl());
    s.push_str(
        "@fragment fn fs(i: Out) -> @location(0) vec4f {\n\
           let x = i.world.x;\n\
           let z = i.world.z;\n\
           let depth = log2(max(paint_depth(i.world), 1.0));\n\
           let paint_ft = paint_texel(max(paint_depth(i.world), 1.0));\n\
           var frame = vec4f(0.0);\n\
           var src = vec4f(0.0);\n\
           var t = vec4f(0.0);\n\
           var uv = vec2f(0.0);\n\
           var g = mat2x2f();\n",
    );
    let f = |v: f32| format!("{v:?}");
    if let Some(p) = paint {
        for (j, pass) in p.passes.iter().enumerate() {
            let (sin, cos) = pass.angle.sin_cos();
            s.push_str(&format!(
                "  uv = vec2f((x * {c} + z * {sn}) * {su}, (z * {c} - x * {sn}) * {sv});\n",
                c = f(cos),
                sn = f(sin),
                su = f(pass.scale[0]),
                sv = f(pass.scale[1]),
            ));
            // V97: no sharper than the level the original's paint camera reads it at; V101: and
            // the paint target's texel on top, both added to the screen's footprint.
            match &pass.mip {
                Some(m) => s.push_str(&format!(
                    "  g = floor_grads(dpdx(uv), dpdy(uv), mip_width({size}, clamp(depth + {bias}, 0.0, {levels}), paint_ft, {scale}));\n",
                    size = f(p.textures[pass.texture].width.max(p.textures[pass.texture].height).max(1) as f32),
                    bias = f(m.bias),
                    levels = f(m.levels as f32),
                    scale = f(pass.scale[0].abs().max(pass.scale[1].abs())),
                )),
                None => s.push_str("  g = mat2x2f(dpdx(uv), dpdy(uv));\n"),
            }
            // B114: the layers hold the GS's own alpha (`splat::gs_texture`), and each read gives up
            // what the GS's filter drops on average (`Splat::filter_loss`).
            let loss = p.filter_loss(j);
            s.push_str(&format!(
                "  t = max(textureSampleGrad(layer{}, tiled, uv, g[0], g[1]) * 255.0 - vec4f({}, {}, {}, {}), vec4f(0.0));\n",
                pass.texture,
                f(loss[0]),
                f(loss[1]),
                f(loss[2]),
                f(loss[3])
            ));
            s.push_str(&format!(
                // B113: the GS drops the fraction after each modulate and blend (`splat::gs_round`).
                "  src = floor(vec4f(t.rgb * vec3f({}, {}, {}) / 128.0, min(t.a * {} / 128.0, 255.0)));\n",
                f(pass.rgba[0]),
                f(pass.rgba[1]),
                f(pass.rgba[2]),
                f(pass.rgba[3])
            ));
            match pass.blend {
                None => s.push_str("  frame = src;\n"),
                Some([a, b, c, d]) => {
                    let pick = |w: u8| match w {
                        0 => "src.rgb",
                        1 => "frame.rgb",
                        _ => "vec3f(0.0)",
                    };
                    let alpha = match c {
                        0 => "src.a".to_string(),
                        1 => "frame.a".to_string(),
                        _ => f(pass.fixed),
                    };
                    s.push_str(&format!(
                        "  frame = vec4f(floor(clamp(({} - {}) * {alpha} / 128.0 + {}, vec3f(0.0), vec3f(255.0))), src.a);\n",
                        pick(a),
                        pick(b),
                        pick(d)
                    ));
                }
            }
        }
    }
    if meshed {
        s.push_str(&ground_mesh::apply_wgsl());
    }
    // B114: the light map's texels are its strengths; less what the GS's floored filter loses.
    let (x0, x1, z0, z1, mapped, loss) = match paint.and_then(|p| p.shadow.as_ref()) {
        Some(sh) => (sh.x0, sh.x1, sh.z0, sh.z1, true, sh.filter_loss()),
        None => (0.0, 1.0, 0.0, 1.0, false, 0.0),
    };
    s.push_str(&format!(
        "  let u = (x - {x0}) / ({x1} - {x0});\n\
           let v = ({z1} - z) / ({z1} - {z0});\n\
           let baked = max(textureSample(shadow, clamped, vec2f(u, v)).r * 255.0 - {loss}, 0.0) / 128.0;\n\
           let inside = {mapped} && u >= 0.0 && u < 1.0 && v >= 0.0 && v < 1.0;\n\
           ground_baked = select(-1.0, baked, inside);\n",
        x0 = f(x0),
        x1 = f(x1),
        z0 = f(z0),
        z1 = f(z1),
        loss = f(loss),
    ));
    match paint {
        Some(_) => s.push_str(
            "  let painted = floor(clamp(frame.rgb, vec3f(0.0), vec3f(255.0)));\n\
               let texel = select(painted, min(painted * baked, vec3f(255.0)), inside);\n\
               let lit = select(i.sunlit, vec3f(1.0), inside);\n",
        ),
        None => s.push_str(&format!(
            "  let texel = vec3f(255.0);\n\
               let lit = i.sunlit * vec3f({}, {}, {}) / 255.0;\n",
            f(dirt[0]),
            f(dirt[1]),
            f(dirt[2])
        )),
    }
    s.push_str(
        "  let out = clamp(texel * lit * (1.0 - i.fog) + view.fog_color.rgb * i.fog, vec3f(0.0), vec3f(255.0));\n\
           return vec4f(out / 255.0, 1.0);\n\
         }\n",
    );
    s
}

/// The ground's vertex shader, the same for every paint: the world position goes on to the paint,
/// and the sun on the stored normal and the fog are worked out per corner.
const GROUND_VS_WGSL: &str = r#"struct Out { @builtin(position) clip: vec4f, @location(0) world: vec3f, @location(1) sunlit: vec3f, @location(2) fog: f32, @location(3) @interpolate(flat) fade: u32 }
@vertex fn vs(@location(0) pos: vec3f, @location(1) normal: vec3f, @builtin(instance_index) fade: u32) -> Out {
  var o: Out;
  o.clip = to_clip(pos);
  o.fade = fade;
  o.world = pos;
  let l = length(normal);
  let n = select(normal, normal / l, l > 0.0);
  o.sunlit = view.ambient.rgb + view.sun_color.rgb * max(-dot(n, view.sun.xyz), 0.0);
  o.fog = fog_at(pos);
  return o;
}
"#;

/// The feet over which a disc map's splat fades into its baked page at the end of the view's sharp
/// reach (F97), so the reach's edge is not a line that rides along with the camera.
pub const SHARP_FADE_FT: f32 = 40.0;

/// The view's sharp reach (`view.eye.w`) that runs every disc map's splat everywhere: as far as no
/// view sees.
pub const SHARP_EVERYWHERE: f32 = 1.0e9;

/// [`sharp_mix`] in WGSL: `sharp_mix_at(d)` against the view's sharp reach `view.eye.w`.
fn sharp_mix_wgsl() -> String {
    format!("fn sharp_mix_at(d: f32) -> f32 {{ return clamp((view.eye.w - d) / {:?}, 0.0, 1.0); }}\n", SHARP_FADE_FT)
}

/// How much of a disc map's splat a pixel `d` feet from the eye shows over its baked page, under a
/// sharp reach of `reach` feet (F97): all of it up to [`SHARP_FADE_FT`] short of the reach, none
/// past it, and a fade between.
pub fn sharp_mix(d: f32, reach: f32) -> f32 {
    ((reach - d) / SHARP_FADE_FT).clamp(0.0, 1.0)
}

/// A ground pipeline: the shader's `vs` and its fragment program `fs` (V92: the whole ground's, a
/// fading piece's and the stand-in's).
fn ground_pipeline(device: &wgpu::Device, module: &wgpu::ShaderModule, layout: &wgpu::PipelineLayout, format: wgpu::TextureFormat, fs: &str) -> wgpu::RenderPipeline {
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("ground"),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module,
            entry_point: Some("vs"),
            compilation_options: Default::default(),
            buffers: &[Some(wgpu::VertexBufferLayout {
                array_stride: std::mem::size_of::<GroundVertex>() as u64,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3],
            })],
        },
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: Some(depth_state(true, wgpu::CompareFunction::Greater)),
        multisample: Default::default(),
        fragment: Some(wgpu::FragmentState { module, entry_point: Some(fs), compilation_options: Default::default(), targets: &[Some(format.into())] }),
        multiview_mask: None,
        cache: None,
    })
}

/// A ground shader's fragment program as three (V92): `fs`, every pixel; `fs_fade`, the share of an
/// 8x8 screen pattern the draw's instance says ([`GpuGround::fade_instance`]); and `fs_stand_in`,
/// the world's stand-in, drawing the places of the pattern the piece whose rectangle the pixel is in
/// does not (V93: its cover texel lists the pieces whose rectangles overlap it). A piece fading in
/// draws the pattern's first `k` of 64 places and the stand-in the rest, so the two together cover
/// each pixel once, and a step of the fade changes a sixty-fourth of the piece's pixels. In a cell
/// shared with a piece drawn less, the stand-in draws the places of the piece's own behind
/// everything rather than not at all: where the stand-in beyond the piece's edge stands higher than
/// the piece, it closes the gap it would leave there, and it never shows in front of the piece.
fn faded_ground(wgsl: String) -> String {
    let head = "@fragment fn fs(i: Out) -> @location(0) vec4f {";
    debug_assert!(wgsl.contains(head), "a ground shader without its fragment program");
    let mut s = wgsl.replacen(head, "fn shade(i: Out) -> vec4f {", 1);
    s.push_str(&shadows::shadow_wgsl());
    s.push_str(GROUND_SHADOWED_WGSL);
    s.push_str(&format!(
        "fn bayer(p: vec2u) -> u32 {{
  let x = p.x & 7u;
  let v = x ^ (p.y & 7u);
  return ((v & 1u) << 5u) | ((x & 1u) << 4u) | ((v & 2u) << 2u) | ((x & 2u) << 1u) | ((v & 4u) >> 1u) | ((x & 4u) >> 2u);
}}
@fragment fn fs(i: Out) -> @location(0) vec4f {{
  return shadowed(i, shade(i));
}}
@fragment fn fs_fade(i: Out) -> @location(0) vec4f {{
  let c = shadowed(i, shade(i));
  if bayer(vec2u(i.clip.xy)) >= i.fade {{
    discard;
  }}
  return c;
}}
@group(3) @binding(0) var cover: texture_2d<u32>;
@group(3) @binding(1) var<uniform> cover_grid: vec4f;
@group(3) @binding(2) var cover_lists: texture_2d<u32>;
@group(3) @binding(3) var cover_rects: texture_2d<f32>;
@group(3) @binding(4) var cover_shown: texture_2d<u32>;
fn cover_slot(n: u32) -> vec2i {{
  return vec2i(i32(n % {row}u), i32(n / {row}u));
}}
struct Behind {{ @location(0) color: vec4f, @builtin(frag_depth) depth: f32 }}
@fragment fn fs_stand_in(i: Out) -> Behind {{
  let size = vec2i(textureDimensions(cover));
  let at = clamp(vec2i(floor(i.world.xz * cover_grid.x + cover_grid.yz)), vec2i(0), size - vec2i(1));
  let pieces = textureLoad(cover, at, 0).r;
  // Inside a piece's rectangle, that piece's draw; inside none of the cell's, the least of theirs.
  var least = {steps}u;
  var inside = {steps}u;
  var found = false;
  for (var k = 0u; k < (pieces & 255u); k++) {{
    let slot = cover_slot(textureLoad(cover_lists, cover_slot((pieces >> 8u) + k), 0).r);
    let shown = textureLoad(cover_shown, slot, 0).r;
    least = min(least, shown);
    let r = textureLoad(cover_rects, slot, 0);
    if all(i.world.xz >= r.xy) && all(i.world.xz < r.zw) {{
      inside = min(inside, shown);
      found = true;
    }}
  }}
  if (pieces & 255u) == 0u {{
    least = 0u;
  }}
  var depth = i.clip.z;
  if bayer(vec2u(i.clip.xy)) < select(least, inside, found) {{
    // The piece draws this place. In a cell another piece there draws less of, the stand-in is
    // drawn behind everything instead, so it fills only what the piece's edge leaves open where the
    // stand-in beyond the edge stands higher than the piece.
    if !found || least >= inside {{
      discard;
    }}
    depth = i.clip.z * 0.001;
  }}
  return Behind(shadowed(i, shade(i)), depth);
}}
",
        row = COVER_ROW,
        steps = FADE_STEPS,
    ));
    s
}

/// The sun's shadows over the ground's colour `c` (V108). The original's lays its tint over it at
/// its share, as `(Cs - Cd) * As + Cd` does. Ours take the sun's share away: on a light map, down to
/// the level the map keeps in its own shadows (`ground_baked`, which the painted ground sets; under
/// the baked shadows nothing more), elsewhere down to the ambient light. Both under the fog.
const GROUND_SHADOWED_WGSL: &str = r#"
var<private> ground_baked: f32 = -1.0;
fn shadowed(i: Out, c: vec4f) -> vec4f {
  if (view.sun_maps.x < 0.5) {
    return c;
  }
  let h = sun_hidden(i.world - view.origin.xyz);
  let fog = view.fog_color.rgb / 255.0;
  if (view.sun_maps.x < 1.5) {
    let s = view.sun_tint.rgb / 255.0 * (1.0 - i.fog) + fog * i.fog;
    return vec4f(mix(c.rgb, s, view.sun_tint.a * h), c.a);
  }
  var dim = view.ambient.rgb / max(i.sunlit, vec3f(1e-3));
  if (ground_baked >= 0.0) {
    dim = vec3f(view.sun_tint.x / max(ground_baked, 1e-3));
  }
  let k = mix(vec3f(1.0), min(dim, vec3f(1.0)), h);
  return vec4f(c.rgb * k + fog * i.fog * (1.0 - k), c.a);
}
"#;

/// The ground's shader for a mod track's terrain pages (MD4, [`Pages`]): the page each leaf takes
/// looked up per pixel, at the place on it the original's mapping gives, the detail map blended over
/// it, and the dirt colour where no page reaches. The page coordinates jump at every page's edge, so
/// the mip level comes from the world position, which does not.
///
/// With `unlit` ([`Renderer::pages_unlit`]: a supercross stadium) a page is drawn as it is, without
/// the scene's sun and ambient (B94): the original's sx24 dirt is its page texel times one, and
/// setting the live ambient to black in PCSX2 blackens the rider but leaves the dirt the same to the
/// level. Lit, sx24's dirt was 0.75 of the original's.
fn ground_pages_wgsl(p: &Pages, dirt: [f32; 3], unlit: bool) -> String {
    let f = |v: f32| format!("{v:?}");
    let mut s = String::from(VIEW_WGSL);
    s.push_str(
        "@group(1) @binding(0) var tiled: sampler;\n\
         @group(1) @binding(1) var clamped: sampler;\n\
         @group(1) @binding(2) var shadow: texture_2d<f32>;\n\
         @group(1) @binding(3) var pages: texture_2d_array<f32>;\n\
         @group(1) @binding(4) var page_of: texture_2d<f32>;\n\
         @group(1) @binding(5) var detail: texture_2d<f32>;\n",
    );
    s.push_str(GROUND_VS_WGSL);
    s.push_str(&format!(
        "@fragment fn fs(i: Out) -> @location(0) vec4f {{
  let samples = i.world.xz / {spacing};
  let leaf = vec2i(floor(samples / 16.0));
  let leaves = vec2i({across}, {along});
  let on = all(leaf >= vec2i(0)) && all(leaf < leaves);
  let entry = i32(round(textureLoad(page_of, clamp(leaf, vec2i(0), leaves - vec2i(1)), 0).r * 255.0));
  let page = select(0, entry - 1, on && entry > 0);
  let local = (vec2f(leaf & vec2i(3)) * 16.0 + samples - vec2f(leaf) * 16.0) / 64.0;
  let along_page = samples * ({inner} / 64.0);
  let t = textureSampleGrad(pages, tiled, {border} + {inner} * local, page, dpdx(along_page), dpdy(along_page)).rgb * 255.0;
  let d = textureSample(detail, tiled, i.world.xz / {repeat});
  let painted = t + (d.rgb * 255.0 - t) * (d.a * 255.0 * 0.5 / 128.0);
  let texel = select(vec3f(255.0), painted, on && entry > 0);
  let paged = on && entry > 0;
  let lit = select(select(i.sunlit * vec3f({r}, {g}, {b}) / 255.0, i.sunlit, paged), vec3f(1.0), {unlit} && paged);
  let out = clamp(texel * lit * (1.0 - i.fog) + view.fog_color.rgb * i.fog, vec3f(0.0), vec3f(255.0));
  return vec4f(out / 255.0, 1.0);
}}
",
        spacing = f(p.spacing),
        across = p.across.max(1),
        along = p.along.max(1),
        border = f(1.0 / 32.0),
        inner = f(15.0 / 16.0),
        repeat = f(p.detail_repeat),
        r = f(dirt[0]),
        g = f(dirt[1]),
        b = f(dirt[2]),
        unlit = unlit,
    ));
    s
}

/// The binding of a world's splat layers (MD35): the one after its last page array.
fn splat_binding(w: &WorldPaint, packed: &[Option<Packed>]) -> u32 {
    5 + w.array_sizes(packed).len().max(1) as u32
}

/// A disc map's splat passes for a world's shader (MD35): [`ground_wgsl`]'s, read at `q`, the map's
/// own feet, from `splat_layers` from layer `first` on, with the mip gradients `gx` and `gy` turned
/// and scaled as the coordinates are, since a map's block runs in non-uniform control flow.
fn splat_passes_wgsl(paint: &Splat, first: u32) -> String {
    let f = |v: f32| format!("{v:?}");
    let mut s = String::new();
    for (j, pass) in paint.passes.iter().enumerate() {
        let (sin, cos) = pass.angle.sin_cos();
        let uv = |p: &str| {
            format!(
                "vec2f(({p}.x * {c} + {p}.y * {sn}) * {su}, ({p}.y * {c} - {p}.x * {sn}) * {sv})",
                c = f(cos),
                sn = f(sin),
                su = f(pass.scale[0]),
                sv = f(pass.scale[1]),
            )
        };
        // V97: no sharper than the level the original's paint camera reads it at; V101: and the
        // paint target's texel on top, both added to the screen's footprint.
        let soft = match &pass.mip {
            Some(m) => format!(
                "floor_grads({}, {}, mip_width({size}, clamp(paint_level + {bias}, 0.0, {levels}), paint_texel_ft, {scale}))",
                uv("gx"),
                uv("gy"),
                size = f(paint.textures[pass.texture].width.max(paint.textures[pass.texture].height).max(1) as f32),
                bias = f(m.bias),
                levels = f(m.levels as f32),
                scale = f(pass.scale[0].abs().max(pass.scale[1].abs())),
            ),
            None => format!("mat2x2f({}, {})", uv("gx"), uv("gy")),
        };
        s.push_str(&format!("  let soft{j} = {soft};\n"));
        // B114: the layers hold the GS's own alpha (`splat::gs_texture`), and each read gives up what
        // the GS's filter drops on average (`Splat::filter_loss`).
        let loss = paint.filter_loss(j);
        s.push_str(&format!(
            "  s = max(textureSampleGrad(splat_layers, tiled, {}, {}, soft{j}[0], soft{j}[1]) * 255.0 - vec4f({}, {}, {}, {}), vec4f(0.0));\n",
            uv("q"),
            first + pass.texture as u32,
            f(loss[0]),
            f(loss[1]),
            f(loss[2]),
            f(loss[3])
        ));
        s.push_str(&format!(
            // B113: the GS drops the fraction after each modulate and blend (`splat::gs_round`).
            "  src = floor(vec4f(s.rgb * vec3f({}, {}, {}) / 128.0, min(s.a * {} / 128.0, 255.0)));\n",
            f(pass.rgba[0]),
            f(pass.rgba[1]),
            f(pass.rgba[2]),
            f(pass.rgba[3])
        ));
        match pass.blend {
            None => s.push_str("  frame = src;\n"),
            Some([a, b, c, d]) => {
                let pick = |w: u8| match w {
                    0 => "src.rgb",
                    1 => "frame.rgb",
                    _ => "vec3f(0.0)",
                };
                let alpha = match c {
                    0 => "src.a".to_string(),
                    1 => "frame.a".to_string(),
                    _ => f(pass.fixed),
                };
                s.push_str(&format!(
                    "  frame = vec4f(floor(clamp(({} - {}) * {alpha} / 128.0 + {}, vec3f(0.0), vec3f(255.0))), src.a);\n",
                    pick(a),
                    pick(b),
                    pick(d)
                ));
            }
        }
    }
    s
}

/// The ground's shader for a world (MD9, [`WorldPaint`]): each map's pages over the cells it owns,
/// as [`ground_pages_wgsl`] draws one map's, and on a join every near map's read mirrored back
/// inside it and blended by [`crate::terrain::Regions::weights`]. Each map's numbers are written
/// into the shader, one block of code a map.
fn ground_world_wgsl(w: &WorldPaint, packed: &[Option<Packed>]) -> String {
    ground_world_meshed_wgsl(w, packed, false)
}

/// [`ground_world_wgsl`], and with `meshed` each disc map's roads and ruts (V115, [`world_meshes`])
/// laid over its splat's passes per pixel, before what its baked pages do to them, as alone (V67).
fn ground_world_meshed_wgsl(w: &WorldPaint, packed: &[Option<Packed>], meshed: bool) -> String {
    let f = |v: f32| format!("{v:?}");
    let mut s = String::from(VIEW_WGSL);
    s.push_str(
        "@group(1) @binding(0) var tiled: sampler;\n\
         @group(1) @binding(1) var clamped: sampler;\n\
         @group(1) @binding(2) var shadow: texture_2d<f32>;\n\
         @group(1) @binding(3) var pages: texture_2d_array<f32>;\n\
         @group(1) @binding(4) var page_of: texture_2d<f32>;\n\
         @group(1) @binding(5) var detail: texture_2d_array<f32>;\n",
    );
    // A page array a page size past the first (MD31), each map reading its own.
    for k in 1..w.array_sizes(packed).len() {
        s.push_str(&format!("@group(1) @binding({}) var pages{k}: texture_2d_array<f32>;\n", 5 + k));
    }
    let (_, splat_first) = world_splat_layers(w, packed);
    if splat_first.iter().any(Option::is_some) {
        s.push_str(&format!("@group(1) @binding({}) var splat_layers: texture_2d_array<f32>;\n", splat_binding(w, packed)));
    }
    // Every map's far pages (P283), read where a map's own are not held.
    let far_cols = far_atlas_cols(w);
    s.push_str(&format!(
        "@group(1) @binding({}) var far_pages: texture_2d<f32>;
fn far_paint(cell: i32, local: vec2f) -> vec3f {{
  let at = vec2f(f32(cell % {far_cols}), f32(cell / {far_cols})) * {page};
  let p = clamp(({border} + {inner} * local) * {page}, vec2f(0.5), vec2f({page} - 0.5));
  return textureSampleLevel(far_pages, clamped, (at + p) / {side}, 0.0).rgb * 255.0;
}}
",
        far_binding(w, packed),
        page = f(crate::terrain::FAR_PAGE as f32),
        side = f((far_cols as usize * crate::terrain::FAR_PAGE) as f32),
        border = f(1.0 / 32.0),
        inner = f(15.0 / 16.0),
    ));
    if meshed {
        s.push_str(ground_mesh::WGSL_BINDINGS);
    }
    s.push_str(GROUND_VS_WGSL);
    if meshed {
        s.push_str(&ground_mesh::over_wgsl());
    }
    s.push_str(&crate::splat::paint_depth_wgsl());
    s.push_str("// log2 of the pixel's depth from the original's paint camera, for the splat passes' mips (V97).\nvar<private> paint_level: f32;\n// One paint-target texel's width on the ground there, in feet (V101).\nvar<private> paint_texel_ft: f32;\n");
    s.push_str(&format!("// How much of a disc map's splat the pixel shows over its baked page (F97): 1 inside the view's sharp reach (`view.eye.w`), 0 past it.\nvar<private> sharp_mix: f32;\n{}", sharp_mix_wgsl()));
    s.push_str(&format!(
        "fn inside(p: vec2f, r: vec4f) -> bool {{ return all(p >= r.xy) && all(p < r.zw); }}
fn near1(v: f32, lo: f32, hi: f32, period: f32) -> f32 {{
  if period <= 0.0 {{ return v; }}
  var best = v;
  var d = max(max(lo - v, v - hi), 0.0);
  for (var k = -1.0; k <= 1.0; k += 2.0) {{
    let moved = v + k * period;
    let e = max(max(lo - moved, moved - hi), 0.0);
    if e < d {{ best = moved; d = e; }}
  }}
  return best;
}}
fn near(p: vec2f, r: vec4f) -> vec2f {{ return vec2f(near1(p.x, r.x, r.z, {period_x}), near1(p.y, r.y, r.w, {period_z})); }}
fn reach(xz: vec2f, r: vec4f) -> f32 {{
  let p = near(xz, r);
  let d = max(length(max(max(r.xy - p, p - r.zw), vec2f(0.0))), 0.001);
  let w = max(1.0 / d - 1.0 / {reach}, 0.0);
  let f = {reach} / max(d, {reach});
  let f2 = f * f;
  let f4 = f2 * f2;
  return w * w + {far} * f4 * f4;
}}
fn mirror1(v: f32, lo: f32, hi: f32) -> f32 {{
  let span = max(hi - 0.001, lo) - lo;
  if span <= 0.0 {{ return lo; }}
  let t = (v - lo) - floor((v - lo) / (2.0 * span)) * (2.0 * span);
  return lo + select(t, 2.0 * span - t, t > span);
}}
fn mirror(xz: vec2f, r: vec4f) -> vec2f {{ let p = near(xz, r); return vec2f(mirror1(p.x, r.x, r.z), mirror1(p.y, r.y, r.w)); }}
",
        reach = f(crate::terrain::BLEND_REACH),
        far = f(crate::terrain::FAR_WEIGHT),
        period_x = f(w.regions.period[0]),
        period_z = f(w.regions.period[1]),
    ));
    let dirt = format!("vec3f({}, {}, {})", f(w.dirt[0]), f(w.dirt[1]), f(w.dirt[2]));
    let rect = |i: usize| {
        let r = w.regions.owned[i];
        format!("vec4f({}, {}, {}, {})", f(r[0]), f(r[1]), f(r[2]), f(r[3]))
    };
    // One map's colour at a world point read in its rectangle.
    for (i, t) in w.tiles.iter().enumerate() {
        let body = match (&t.pages, packed.get(i).copied().flatten()) {
            (Some(p), Some(at)) => {
                let detail = match (at.detail, &p.detail) {
                    (Some(layer), Some(_)) => format!(
                        "let d = textureSampleGrad(detail, tiled, q / {repeat}, {layer}, gx / {repeat}, gy / {repeat});
  let painted = t + (d.rgb * 255.0 - t) * (d.a * 255.0 * 0.5 / 128.0);",
                        repeat = f(p.detail_repeat),
                    ),
                    _ => "let painted = t;".to_string(),
                };
                // A disc map's splat per pixel (MD35), times what its baked page does to the passes,
                // within the view's sharp reach (F97); past it the baked page (with its detail map,
                // as a map without the splat), and the two blended over the reach's last stretch.
                // Each side read only where it shows.
                let detail = match (t.sharp(), splat_first.get(i).copied().flatten()) {
                    (Some(sharp), Some(first)) => format!(
                        "var mixed = t;
  if sharp_mix < 1.0 {{
  {detail}
  mixed = painted;
  }}
  if sharp_mix > 0.0 {{
  let modulate = exp2((textureSampleGrad({array}, tiled, {border} + {inner} * local, page + {n}, gx * k, gy * k).rgb * 255.0 - {one}) / {steps});
  var frame = vec4f(0.0);
  var src = vec4f(0.0);
  var s = vec4f(0.0);
{passes}{meshes}  let sharp = floor(clamp(frame.rgb, vec3f(0.0), vec3f(255.0)));
  mixed = mix(mixed, sharp * modulate, sharp_mix);
  }}
  let painted = mixed;",
                        detail = detail,
                        meshes = match meshed && sharp.splat.meshes.is_some() {
                            true => format!("  frame = mesh_over(q + vec2f({}, {}), gx, gy, frame);\n", f(t.at[0]), f(t.at[1])),
                            false => String::new(),
                        },
                        one = f(f32::from(crate::terrain::MODULATE_ONE)),
                        steps = f(crate::terrain::MODULATE_STEPS),
                        array = if at.array == 0 { "pages".to_string() } else { format!("pages{}", at.array) },
                        border = f(1.0 / 32.0),
                        inner = f(15.0 / 16.0),
                        n = p.pages.len(),
                        passes = splat_passes_wgsl(&sharp.splat, first),
                    ),
                    _ => detail,
                };
                format!(
                    "let q = mirror(xz, {rect}) - vec2f({ax}, {az});
  let samples = q / {spacing};
  let leaf = vec2i(floor(samples / 16.0));
  let leaves = vec2i({across}, {along});
  let on = all(leaf >= vec2i(0)) && all(leaf < leaves);
  let e = textureLoad(page_of, clamp(leaf, vec2i(0), leaves - vec2i(1)) + vec2i(0, {row}), 0);
  let entry = i32(round(e.r * 255.0)) + 256 * i32(round(e.g * 255.0));
  let page = select(0, entry - 1, on && entry > 0);
  let local = (vec2f(leaf & vec2i(3)) * 16.0 + samples - vec2f(leaf) * 16.0) / 64.0;
  let far = i32(round(e.b * 255.0)) + 256 * i32(round(e.a * 255.0));
  if on && entry == 0 && far > 0 {{ return far_paint(far - 1, local); }}
  let k = {inner} / (64.0 * {spacing});
  let t = textureSampleGrad({array}, tiled, {border} + {inner} * local, page, gx * k, gy * k).rgb * 255.0;
  {detail}
  return select({dirt}, painted, on && entry > 0);",
                    array = if at.array == 0 { "pages".to_string() } else { format!("pages{}", at.array) },
                    rect = rect(i),
                    ax = f(t.at[0]),
                    az = f(t.at[1]),
                    spacing = f(p.spacing),
                    across = p.across.max(1),
                    along = p.along.max(1),
                    row = at.row,
                    border = f(1.0 / 32.0),
                    inner = f(15.0 / 16.0),
                )
            }
            _ => format!("return {dirt};"),
        };
        s.push_str(&format!("fn tile{i}(xz: vec2f, gx: vec2f, gy: vec2f) -> vec3f {{\n  {body}\n}}\n"));
    }
    let n = w.tiles.len();
    s.push_str("@fragment fn fs(i: Out) -> @location(0) vec4f {\n  let xz = i.world.xz;\n  let gx = dpdx(xz);\n  let gy = dpdy(xz);\n  paint_level = log2(max(paint_depth(i.world), 1.0));\n  paint_texel_ft = paint_texel(max(paint_depth(i.world), 1.0));\n  sharp_mix = sharp_mix_at(distance(i.world, view.eye.xyz));\n  var owner = -1;\n");
    for i in (0..n).rev() {
        s.push_str(&format!("  if inside(xz, {}) {{ owner = {i}; }}\n", rect(i)));
    }
    s.push_str(&format!("  var texel = {dirt};\n  if owner >= 0 {{\n"));
    for i in 0..n {
        s.push_str(&format!("    if owner == {i} {{ texel = tile{i}(xz, gx, gy); }}\n"));
    }
    s.push_str("  } else {\n    var total = 0.0;\n");
    for i in 0..n {
        s.push_str(&format!("    let w{i} = reach(xz, {});\n    total += w{i};\n", rect(i)));
    }
    s.push_str("    var c = vec3f(0.0);\n");
    for i in 0..n {
        s.push_str(&format!("    if w{i} / total > {} {{ c += tile{i}(xz, gx, gy) * (w{i} / total); }}\n", f(1.0 / 512.0)));
    }
    s.push_str(
        "    texel = c;\n  }\n  let out = clamp(texel * i.sunlit * (1.0 - i.fog) + view.fog_color.rgb * i.fog, vec3f(0.0), vec3f(255.0));\n  return vec4f(out / 255.0, 1.0);\n}\n",
    );
    s
}

/// What every shader of the 3D picture knows about its view.
const VIEW_WGSL: &str = r#"
struct View {
  vp: mat4x4f,
  eye: vec4f,
  sun: vec4f,
  sun_color: vec4f,
  ambient: vec4f,
  fog_color: vec4f,
  fog: vec4f,
  forward: vec4f,
  right: vec4f,
  up: vec4f,
  origin: vec4f,
  sun_maps: vec4f,
  sun_tint: vec4f,
  sun_layer: array<vec4f, 8>,
  sun_m: array<mat4x4f, 8>,
  sun_world: vec4f,
  sun_world_m: mat4x4f,
}
@group(0) @binding(0) var<uniform> view: View;
@group(0) @binding(1) var palette: texture_2d<f32>;

// A point through a row-vector matrix (`M4::clip`): the matrix's rows are uploaded as its columns.
fn rows(m: mat4x4f, p: vec3f) -> vec4f {
  return p.x * m[0] + p.y * m[1] + p.z * m[2] + m[3];
}
// `vp` looks from the origin (MD15): a point is moved by the view's origin, the camera's eye, first.
fn to_clip(p: vec3f) -> vec4f {
  return rows(view.vp, p - view.origin.xyz);
}
fn fog_at(p: vec3f) -> f32 {
  return clamp((distance(p, view.eye.xyz) - view.fog.x) / max(view.fog.y - view.fog.x, 1.0), 0.0, view.fog.w);
}
"#;

const MESH_WGSL: &str = r#"
struct View {
  vp: mat4x4f,
  eye: vec4f,
  sun: vec4f,
  sun_color: vec4f,
  ambient: vec4f,
  fog_color: vec4f,
  fog: vec4f,
  forward: vec4f,
  right: vec4f,
  up: vec4f,
  origin: vec4f,
  sun_maps: vec4f,
  sun_tint: vec4f,
  sun_layer: array<vec4f, 8>,
  sun_m: array<mat4x4f, 8>,
  sun_world: vec4f,
  sun_world_m: mat4x4f,
}
@group(0) @binding(0) var<uniform> view: View;
@group(0) @binding(1) var palette: texture_2d<f32>;

fn rows(m: mat4x4f, p: vec3f) -> vec4f {
  return p.x * m[0] + p.y * m[1] + p.z * m[2] + m[3];
}
fn dir(m: mat4x4f, d: vec3f) -> vec3f {
  return (d.x * m[0] + d.y * m[1] + d.z * m[2]).xyz;
}

struct Material {
  constant: vec4f,
  cutoff: f32,
  shading: u32,
  coverage: u32,
  below: f32,
  lod: vec4f,
}
@group(1) @binding(0) var<uniform> material: Material;
@group(1) @binding(1) var tex: texture_2d<f32>;
@group(1) @binding(2) var samp: sampler;

struct In {
  @location(0) pos: vec3f,
  @location(1) normal: vec3f,
  @location(2) uv: vec2f,
  @location(3) color: vec4f,
  @location(4) node: u32,
  @location(5) m0: vec4f,
  @location(6) m1: vec4f,
  @location(7) m2: vec4f,
  @location(8) m3: vec4f,
  @location(9) pal: vec2u,
  @location(10) cover: f32,
}
struct Out {
  @builtin(position) clip: vec4f,
  @location(0) uv: vec2f,
  @location(1) lit: vec3f,
  @location(2) fog: f32,
  @location(3) @interpolate(flat) cover: f32,
  // Where it is from the view's origin, and the share of its light the sun gives (V108).
  @location(4) at: vec3f,
  @location(5) sun: vec3f,
}

// `eco::covers`: whether a copy drawn at `cover` keeps this pixel of a 4x4 ordered dither; below 0
// the pattern's complement keeps `-cover` of them.
fn covers(at: vec2f, cover: f32) -> bool {
  var bayer = array<u32, 16>(0u, 8u, 2u, 10u, 12u, 4u, 14u, 6u, 3u, 11u, 1u, 9u, 15u, 7u, 13u, 5u);
  let p = vec2u(at) & vec2u(3u);
  let t = (f32(bayer[p.y * 4u + p.x]) + 0.5) / 16.0;
  return select((t >= 1.0 + cover), (t < cover), (cover >= 0.0));
}

// A node's matrix, four texels of the palette.
fn node_matrix(i: u32) -> mat4x4f {
  let x = i32(i % 256u) * 4;
  let y = i32(i / 256u);
  return mat4x4f(
    textureLoad(palette, vec2i(x, y), 0),
    textureLoad(palette, vec2i(x + 1, y), 0),
    textureLoad(palette, vec2i(x + 2, y), 0),
    textureLoad(palette, vec2i(x + 3, y), 0),
  );
}

@vertex fn vs(v: In) -> Out {
  // A vertex whose node the pose does not reach stays where it is, as `skin::skin` leaves it.
  let node = node_matrix(select(0u, v.pal.x + v.node, v.node < v.pal.y));
  let inst = mat4x4f(v.m0, v.m1, v.m2, v.m3);
  let world = rows(inst, rows(node, v.pos).xyz).xyz;
  let n = dir(inst, dir(node, v.normal));
  let l = length(n);
  let normal = select(n, n / l, l > 0.0);
  let paint = v.color.rgb * 255.0 / 128.0;
  var lit = (view.ambient.rgb + view.sun_color.rgb * max(-dot(normal, view.sun.xyz), 0.0)) * paint;
  var sun = view.sun_color.rgb * max(-dot(normal, view.sun.xyz), 0.0) * paint;
  if (material.shading == 1u) {
    lit = paint;
    sun = vec3f(0.0);
  } else if (material.shading == 2u) {
    lit = material.constant.rgb / 128.0;
    sun = vec3f(0.0);
  }
  var o: Out;
  o.at = world;
  o.sun = sun;
  // The copy's place came already moved by the view's origin (MD15), as `vp` looks from it.
  o.clip = rows(view.vp, world);
  o.uv = v.uv;
  o.lit = lit;
  o.fog = clamp((distance(world, view.eye.xyz - view.origin.xyz) - view.fog.x) / max(view.fog.y - view.fog.x, 1.0), 0.0, view.fog.w);
  o.cover = v.cover;
  return o;
}

@fragment fn fs(i: Out) -> @location(0) vec4f {
  var t: vec4f;
  if ((material.coverage & 1u) == 1u) {
    // A cut-out that keeps its coverage (leaves) has it kept by its texture's mips (V58), and reads
    // one level a pixel, not a mix of two, which would fall under the cutoff between them. Which
    // of the two levels about the pixel's own it reads is dithered by how far it is between them
    // (V85), so a nearing bush's sharper level comes in over the octave, not on one frame. The
    // colour is the two levels' mixed where both are leaf.
    let size = vec2f(textureDimensions(tex, 0));
    let gx = dpdx(i.uv * size);
    let gy = dpdy(i.uv * size);
    let lod = max(0.5 * log2(max(max(dot(gx, gx), dot(gy, gy)), 1e-8)), 0.0);
    let lo = floor(lod);
    let f = lod - lo;
    let fine = textureSampleLevel(tex, samp, i.uv, lo) * 255.0;
    let coarse = textureSampleLevel(tex, samp, i.uv, lo + 1.0) * 255.0;
    let up = covers(i.clip.xy + vec2f(2.0, 1.0), f);
    let other = select(coarse, fine, up);
    t = select(fine, coarse, up);
    if (other.a >= material.cutoff) {
      t = vec4f(mix(fine.rgb, coarse.rgb, f), t.a);
    }
  } else if (material.lod.x > 0.0) {
    // B101a: no sharper than the level the original reads at this depth (`TextureLod::level`):
    // where the screen's own level is finer, its footprint grown to that level's, in one sample.
    let size = vec2f(textureDimensions(tex, 0));
    let gx = dpdx(i.uv);
    let gy = dpdy(i.uv);
    let screen = 0.5 * log2(max(max(dot(gx * size, gx * size), dot(gy * size, gy * size)), 1e-8));
    let flags = u32(material.lod.w);
    let ahead = max(dot(i.at - (view.eye.xyz - view.origin.xyz), normalize(view.forward.xyz)), 1.0);
    var level = select(log2(ahead) * material.lod.z + material.lod.y, material.lod.y, (flags & 2u) != 0u);
    level = clamp(level, 0.0, material.lod.x);
    if ((flags & 1u) != 0u) {
      level = min(floor(level + 0.5), material.lod.x);
    }
    // Counted on the uploaded top, where a phone's cap left the largest levels out, and a replaced
    // texture's (B104) is larger than the disc's.
    level = max(level - f32((flags >> 2u) & 15u) + f32((flags >> 6u) & 15u), 0.0);
    let grow = exp2(max(level - screen, 0.0));
    t = textureSampleGrad(tex, samp, i.uv, gx * grow, gy * grow) * 255.0;
  } else {
    t = textureSample(tex, samp, i.uv) * 255.0;
  }
  let a = t.a;
  if (a < material.cutoff || a >= material.below || (i.cover < 1.0 && !covers(i.clip.xy, i.cover))) {
    discard;
  }
  // Our shadows (V108) take the sun's share away, or a prelit model's light down to what the light
  // maps keep in their shadows; the original's fall on the ground alone.
  var lit = i.lit;
  if (view.sun_maps.x > 1.5 && material.shading != 2u) {
    let h = sun_hidden(i.at);
    if (material.shading == 1u) {
      lit = lit * mix(1.0, view.sun_tint.y, h);
    } else {
      lit = lit - i.sun * h;
    }
  }
  // B104: rounded down at each step, as the GS's whole-number modulate (`texel * colour >> 7`) and
  // fog drop the fraction; to the nearest, sx24's stands read 3-5 greys over the original.
  let out = clamp(floor(floor(t.rgb * lit) * (1.0 - i.fog) + view.fog_color.rgb * i.fog), vec3f(0.0), vec3f(255.0));
  // An additive material's colour, `Cs * As`, added over what is drawn by its blend (V127).
  if ((material.coverage & 2u) != 0u) {
    return vec4f(out / 255.0 * (t.a / 255.0), t.a / 255.0);
  }
  return vec4f(out / 255.0, t.a / 255.0);
}

// Drawn into a shadow map (V108): depth only, from the texels that are drawn.
@fragment fn fs_shadow(i: Out) {
  let a = textureSample(tex, samp, i.uv).a * 255.0;
  if (a < material.cutoff || a >= material.below || (i.cover < 1.0 && !covers(i.clip.xy, i.cover))) {
    discard;
  }
}
"#;

/// The models' shader with the shadow maps' reading ([`shadows::SHADOW_WGSL`]).
fn mesh_wgsl() -> String {
    format!("{MESH_WGSL}{}", shadows::shadow_wgsl())
}

/// The backdrop: the sky's faces looked up along each pixel's ray (`Sky::color`), or the fog's colour.
const SKY_WGSL: &str = r#"
struct View {
  vp: mat4x4f,
  eye: vec4f,
  sun: vec4f,
  sun_color: vec4f,
  ambient: vec4f,
  fog_color: vec4f,
  fog: vec4f,
  forward: vec4f,
  right: vec4f,
  up: vec4f,
  origin: vec4f,
}
@group(0) @binding(0) var<uniform> view: View;
@group(1) @binding(0) var faces: texture_2d_array<f32>;
@group(1) @binding(1) var samp: sampler;
// The second sky, crossfaded in across a combined world's join (MD26), and how: its share, and
// whether the first and the second are there at all (the fog's colour where one is not).
@group(1) @binding(2) var others: texture_2d_array<f32>;
@group(1) @binding(3) var<uniform> blend: vec4f;

struct Out {
  @builtin(position) pos: vec4f,
  @location(0) ndc: vec2f,
}

@vertex fn vs(@builtin(vertex_index) i: u32) -> Out {
  let p = vec2f(f32((i & 1u) << 2u) - 1.0, f32((i & 2u) << 1u) - 1.0);
  var o: Out;
  o.pos = vec4f(p, 0.5, 1.0);
  o.ndc = p;
  return o;
}

@fragment fn fs(i: Out) -> @location(0) vec4f {
  let d = view.forward.xyz + view.right.xyz * i.ndc.x + view.up.xyz * i.ndc.y;
  let a = abs(d);
  var face = 0;
  var uv = vec2f(0.0);
  if (a.y >= a.x && a.y >= a.z) {
    if (d.y > 0.0) {
      face = 4;
      uv = vec2f(d.x, d.z) / a.y;
    } else {
      face = 5;
      uv = vec2f(d.x, -d.z) / a.y;
    }
  } else if (a.z >= a.x) {
    if (d.z > 0.0) {
      face = 0;
      uv = vec2f(d.x, -d.y) / a.z;
    } else {
      face = 2;
      uv = vec2f(-d.x, -d.y) / a.z;
    }
  } else if (d.x < 0.0) {
    face = 1;
    uv = vec2f(d.z, -d.y) / a.x;
  } else {
    face = 3;
    uv = vec2f(-d.z, -d.y) / a.x;
  }
  let fog = view.fog_color.rgb / 255.0;
  let first = select(fog, textureSampleLevel(faces, samp, (uv + 1.0) * 0.5, face, 0.0).rgb, blend.y > 0.5);
  let second = select(fog, textureSampleLevel(others, samp, (uv + 1.0) * 0.5, face, 0.0).rgb, blend.z > 0.5);
  return vec4f(mix(first, second, blend.x), 1.0);
}
"#;

/// Images laid over the target texel for texel: the overlay's multiply and add, and the blit.
const PLACE_WGSL: &str = r#"
struct Place {
  origin: vec2f,
  scale: f32,
}
@group(0) @binding(0) var a: texture_2d<f32>;
@group(0) @binding(1) var b: texture_2d<f32>;
@group(0) @binding(2) var<uniform> place: Place;

@vertex fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
  return vec4f(f32((i & 1u) << 2u) - 1.0, f32((i & 2u) << 1u) - 1.0, 0.5, 1.0);
}

fn texel(t: texture_2d<f32>, pos: vec4f) -> vec4f {
  let size = vec2i(textureDimensions(t));
  let at = clamp(vec2i(floor((pos.xy - place.origin) / place.scale)), vec2i(0), size - 1);
  return textureLoad(t, at, 0);
}

@fragment fn fs_mul(@builtin(position) pos: vec4f) -> @location(0) vec4f {
  return vec4f(texel(a, pos).rgb, 1.0);
}
@fragment fn fs_add(@builtin(position) pos: vec4f) -> @location(0) vec4f {
  return vec4f(texel(b, pos).rgb, 0.0);
}
@fragment fn fs_blit(@builtin(position) pos: vec4f) -> @location(0) vec4f {
  return vec4f(texel(a, pos).rgb, 1.0);
}
"#;

#[cfg(test)]
mod tests {
    /// A phone's cap drops a model texture's levels over it and never its last (P223), and a
    /// picture's levels are made whole whatever the cap: a sprite reads its texels.
    #[test]
    fn the_phone_cap_is_for_model_textures() {
        let t = Texture { width: 1024, height: 256, rgba: vec![255; 1024 * 256 * 4] };
        let mips = Mips::of(&t, 0);
        assert_eq!((mips.0[0].0, mips.0[0].1), (1024, 256), "Mips::of keeps the full size");
        assert_eq!(levels_over(&mips.0, 512), 1);
        assert_eq!(levels_over(&mips.0, 0), 0);
        assert_eq!(levels_over(&mips.0[mips.0.len() - 1..], 1), 0, "the smallest level stays");
    }

    /// A lean world's page (P301a) is held at a level of its own mip chain: a 256 page in a 128
    /// layer is the chain from its 128 level down, the same bytes, not a resample; one the
    /// layer's size is its whole chain, and one smaller is still resampled up to it.
    #[test]
    fn a_lean_page_is_its_own_smaller_level() {
        assert_eq!((capped_size((256, 256), 128), capped_size((512, 256), 256), capped_size((128, 128), 128), capped_size((256, 256), 0)), ((128, 128), (256, 128), (128, 128), (256, 256)));
        let rgba: Vec<u8> = (0..256 * 256 * 4).map(|i| (i * 7 % 251) as u8).collect();
        let t = Texture { width: 256, height: 256, rgba };
        let whole = mips(&t);
        let lean = page_layer_mips(&t, (128, 128));
        assert_eq!(lean.len(), whole.len() - 1);
        assert!(lean.iter().zip(&whole[1..]).all(|(a, b)| a == b), "the 128 level and on, as they are");
        assert_eq!(page_layer_mips(&t, (256, 256)), whole);
        let up = page_layer_mips(&Texture { width: 64, height: 64, rgba: vec![9; 64 * 64 * 4] }, (128, 128));
        assert_eq!((up[0].0, up[0].1, up.len()), (128, 128, 8));
    }

    use super::*;

    /// A sparse cut-out (one solid texel in eight, scattered, as twigs are) and a solid block beside it in one
    /// 256x256 texture: each of its smaller levels, read bilinearly, covers within a tenth of the
    /// full size's share of each half at the cutoff (V58), where the plain box mips thin the sparse
    /// half to nothing by the third level; and a texture whose levels need no help is left as its
    /// plain mips have it.
    #[test]
    fn cut_out_mips_keep_the_full_sizes_coverage() {
        let n = 256;
        let rgba = (0..n * n)
            .flat_map(|i| {
                let (x, y) = (i % n, i / n);
                // The sparse half's texels by a hash of their place, about one in eight solid.
                let hash = ((x * 7919 + y * 104_729) as u32).wrapping_mul(0x9e37_79b9) >> 29;
                let solid = if x < n / 2 { hash == 0 } else { (n / 2 + 32..n - 32).contains(&x) && (32..n - 32).contains(&y) };
                [90, 140, 60, if solid { 255 } else { 0 }]
            })
            .collect();
        let t = Texture { width: n, height: n, rgba };
        let share = |px: &[u8], w: usize, half: usize| filtered_share(px, w, w, (half * w / 2, 0, (half + 1) * w / 2, w), 128);
        let (plain, kept) = (mips(&t), mips_keeping(&t, 128));
        let want = [0, 1].map(|half| share(&t.rgba, n, half));
        for (level, ((w, _, a), (_, _, b))) in plain.iter().zip(&kept).enumerate().skip(1).take(5) {
            let w = *w as usize;
            for half in [0, 1] {
                let (p, k) = (share(a, w, half), share(b, w, half));
                println!("level {level}, half {half}: plain {p:.3}, kept {k:.3}, full size {:.3}", want[half]);
                assert!((k - want[half]).abs() <= 0.1 * want[half], "level {level}, half {half}: {k:.3} against {:.3}", want[half]);
                if half == 0 && level >= 3 {
                    assert!(p < 0.5 * want[0], "the plain mips keep the sparse half at level {level}: {p:.3}");
                }
            }
        }
        assert_eq!(mips_keeping(&t, 0), plain);
        let start = std::time::Instant::now();
        let big = Texture { width: 512, height: 512, rgba: [t.rgba.clone(), t.rgba.clone(), t.rgba.clone(), t.rgba].concat() };
        mips_keeping(&big, 128);
        println!("a 512x512 cut-out's levels in {:.0} ms", start.elapsed().as_secs_f64() * 1000.0);
    }

    /// V129: an opaque material's alpha is a gloss mask, not holes. The cars' tire texture keeps its
    /// rubber at alpha 0 beside white at 255; its levels keep the rubber dark, as the full size has
    /// it, where the cut-out levels paint it with the coarser levels' white. A cut-out, a blended
    /// material and one that keeps its coverage still get theirs.
    #[test]
    fn an_opaque_materials_levels_ignore_its_alpha() {
        let n = 64;
        let rgba = (0..n * n).flat_map(|i| if i % n < n / 4 { [255, 255, 255, 255] } else { [40, 40, 40, 0] }).collect();
        let t = Texture { width: n, height: n, rgba };
        let tire = Surface { cutoff: 0, ..Surface::default() };
        assert_eq!(mip_keep(&tire), SOLID_MIPS);
        let solid = Mips::of(&t, mip_keep(&tire)).0;
        let holes = Mips::of(&t, 0).0;
        assert_eq!(solid.len(), holes.len());
        // A rubber texel well inside the dark part, at every level down to 4x4.
        for (level, ((w, _, a), (_, _, b))) in solid.iter().zip(&holes).enumerate().take(5) {
            let i = ((*w as usize / 2) * *w as usize + *w as usize * 3 / 4) * 4;
            assert_eq!(&a[i..i + 3], &[40, 40, 40], "level {level}: the rubber is not its own colour");
            if level > 0 {
                assert_eq!(&b[i..i + 3], &[255, 255, 255], "level {level}: the cut-out levels no longer fill holes");
            }
        }
        assert_eq!(mip_keep(&Surface::default()), 0, "a cut-out");
        assert_eq!(mip_keep(&Surface { cutoff: 0, blend: true, ..Surface::default() }), 0, "blended");
        assert_eq!(mip_keep(&Surface { cutoff: 0, additive: true, ..Surface::default() }), 0, "additive");
        assert_eq!(mip_keep(&Surface { cutoff: 0, depth_cutoff: 64, ..Surface::default() }), 0, "depth by alpha");
        // B101: a blended cut-out (the supercross seats: GEQUAL 80, a failing texel kept in colour)
        // filters its clear texels' own colour in, as the GS does; an additive one still repaints them.
        assert_eq!(mip_keep(&Surface { cutoff: 0, depth_cutoff: 161, blend: true, ..Surface::default() }), SOLID_MIPS, "the seats");
        assert_eq!(mip_keep(&Surface { cutoff: 161, blend: true, ..Surface::default() }), SOLID_MIPS, "blended cut-out");
        assert_eq!(mip_keep(&Surface { cutoff: 161, blend: true, additive: true, ..Surface::default() }), 0, "additive cut-out");
        assert_eq!(mip_keep(&Surface { cutoff: 128, keep_coverage: true, ..Surface::default() }), 128);
        assert_eq!(mip_keep(&Surface { cutoff: 1, keep_coverage: true, ..Surface::default() }), 2);
    }

    /// B101a: a solid material's levels are the disc's own where it has them, box filters under the
    /// disc's smallest; any other material's, or levels that do not halve from the picture, are the
    /// box filters alone.
    #[test]
    fn a_solid_materials_levels_are_the_discs_own() {
        let grey = |n: usize, v: u8| Texture { width: n, height: n, rgba: [v, v, v, 255].repeat(n * n) };
        let t = grey(8, 200);
        let disc = [grey(4, 10), grey(2, 20)];
        let mips = Mips::of_levels(&t, SOLID_MIPS, Some(&disc)).0;
        let firsts: Vec<_> = mips.iter().map(|(w, h, px)| (*w, *h, px[0])).collect();
        assert_eq!(firsts, [(8, 8, 200), (4, 4, 10), (2, 2, 20), (1, 1, 20)]);
        let boxed = Mips::of(&t, SOLID_MIPS).0;
        assert_eq!(Mips::of_levels(&t, SOLID_MIPS, None).0, boxed);
        assert_eq!(Mips::of_levels(&t, SOLID_MIPS, Some(&[grey(2, 10)])).0, boxed, "a level of the wrong size");
        assert_eq!(Mips::of_levels(&t, 0, Some(&disc)).0, Mips::of(&t, 0).0, "levels that repaint holes");
        assert_eq!(Mips::of_levels(&t, 128, Some(&disc)).0, Mips::of(&t, 128).0, "levels that keep coverage");
    }

    /// B101a: the level the original reads at a depth reaches the shader for a material that reads
    /// levels, and not for one that keeps its coverage (whose levels are made for it) or reads none.
    #[test]
    fn a_materials_level_rule_reaches_the_shader() {
        let rails = crate::scene::TextureLod { levels: 2, fixed: false, l: 0, k: -113, nearest: true };
        let s = Surface { lod: rails, ..Surface::default() };
        assert_eq!(lod_uniform(&s, 0, 0), [2.0, -113.0 / 16.0, 1.0, 1.0]);
        assert_eq!(lod_uniform(&Surface { lod: crate::scene::TextureLod { fixed: true, nearest: false, l: 2, ..rails }, ..s }, 0, 0), [2.0, -113.0 / 16.0, 4.0, 2.0]);
        // A phone's cap leaving one level out is counted off in the shader.
        assert_eq!(lod_uniform(&s, 1, 0), [2.0, -113.0 / 16.0, 1.0, 5.0]);
        // B104: a replacement four times the disc's size reads two levels further down.
        assert_eq!(lod_uniform(&s, 0, 2), [2.0, -113.0 / 16.0, 1.0, 129.0]);
        assert_eq!(lod_uniform(&Surface { keep_coverage: true, ..s }, 0, 2), [0.0; 4]);
        assert_eq!(lod_uniform(&Surface::default(), 0, 0), [0.0; 4]);
    }

    #[test]
    fn an_overlay_keeps_only_what_it_touched() {
        // A 4x3 layer that filled one pixel red at (1, 1) and halved the one at (2, 2).
        let (w, h) = (4, 3);
        let mut black = vec![0u8; w * h * 3];
        let mut white = vec![255u8; w * h * 3];
        for (frame, under) in [(&mut black, 0u8), (&mut white, 255u8)] {
            frame[(w + 1) * 3..(w + 1) * 3 + 3].copy_from_slice(&[255, 0, 0]);
            let half = under / 2;
            frame[(2 * w + 2) * 3..(2 * w + 2) * 3 + 3].copy_from_slice(&[half; 3]);
        }
        let p = Patch::of(&black, &white, w, h, (10, 20)).expect("it touched two pixels");
        assert_eq!(p.rect, [11, 21, 2, 2]);
        // The fill: nothing of what is under, all of the red.
        assert_eq!(&p.mul[..3], &[0, 0, 0]);
        assert_eq!(&p.add[..3], &[255, 0, 0]);
        // The halving: half of what is under, nothing added.
        assert_eq!(&p.mul[9..12], &[127; 3]);
        assert_eq!(&p.add[9..12], &[0; 3]);
        // An untouched pixel inside the rectangle passes the frame through.
        assert_eq!(&p.mul[3..6], &[255; 3]);
        assert!(Patch::of(&vec![0; 12], &vec![255; 12], 2, 2, (0, 0)).is_none());
    }

    /// [`Patch::of`]'s quick search (V30) finds the rectangle the plain one does: every row and column
    /// looked at, for layers touched in scattered spots of every size.
    #[test]
    fn an_overlay_finds_the_rectangle_the_plain_search_finds() {
        let mut seed = 0x2545_f491_4f6c_dd1du64;
        let mut next = |n: usize| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed % n as u64) as usize
        };
        for _ in 0..500 {
            let (w, h) = (1 + next(40), 1 + next(30));
            let mut black = vec![0u8; w * h * 3];
            let mut white = vec![255u8; w * h * 3];
            for _ in 0..next(6) {
                let (x, y, c) = (next(w), next(h), next(3));
                match next(2) {
                    0 => black[(y * w + x) * 3 + c] = 1 + next(255) as u8,
                    _ => white[(y * w + x) * 3 + c] = next(255) as u8,
                }
            }
            let touched = |x: usize, y: usize| {
                let i = (y * w + x) * 3;
                black[i..i + 3] != [0; 3] || white[i..i + 3] != [255; 3]
            };
            let spots: Vec<(usize, usize)> = (0..h).flat_map(|y| (0..w).map(move |x| (x, y))).filter(|&(x, y)| touched(x, y)).collect();
            let found = Patch::of(&black, &white, w, h, (3, 5)).map(|p| p.rect);
            let plain = (!spots.is_empty()).then(|| {
                let (x0, x1) = (spots.iter().map(|s| s.0).min().unwrap(), spots.iter().map(|s| s.0).max().unwrap());
                let (y0, y1) = (spots.iter().map(|s| s.1).min().unwrap(), spots.iter().map(|s| s.1).max().unwrap());
                [3 + x0 as u32, 5 + y0 as u32, (x1 - x0 + 1) as u32, (y1 - y0 + 1) as u32]
            });
            assert_eq!(found, plain, "{w}x{h}, touched at {spots:?}");
        }
    }

    #[test]
    fn the_frustum_sees_in_front_and_not_behind() {
        let camera = Camera {
            eye: v3(0.0, 0.0, 0.0),
            at: v3(0.0, 0.0, 10.0),
            fov: 1.0,
            near: 0.5,
            far: 100.0,
            up: None,
        };
        let planes = frustum(&view_projection(&camera, 640, 480, camera.far));
        assert!(sees(&planes, v3(0.0, 0.0, 50.0), 1.0));
        assert!(!sees(&planes, v3(0.0, 0.0, -50.0), 1.0));
        assert!(!sees(&planes, v3(500.0, 0.0, 50.0), 1.0));
        // A sphere straddling the edge is seen.
        assert!(sees(&planes, v3(30.0, 0.0, 50.0), 10.0));
    }

    #[test]
    fn the_paint_program_is_written_out_as_the_shader() {
        let splat = Splat {
            textures: vec![Texture {
                width: 1,
                height: 1,
                rgba: vec![255; 4],
            }],
            passes: vec![crate::splat::Pass {
                texture: 0,
                scale: [0.01, 0.01],
                angle: 0.0,
                turn: 0f32.sin_cos(),
                reads: (true, true),
                mip: None,
                rgba: [128.0; 4],
                blend: Some([0, 1, 0, 1]),
                fixed: 128.0,
            }],
            shadow: None,
            meshes: None,
        };
        let s = ground_wgsl(Some(&splat), [1.0; 3]);
        assert!(s.contains("var layer0: texture_2d<f32>"), "{s}");
        assert!(s.contains("frame = vec4f(floor(clamp((src.rgb - frame.rgb) * src.a / 128.0 + frame.rgb"), "{s}");
        assert!(s.contains("src = floor(vec4f(t.rgb"), "{s}");
        assert!(ground_wgsl(None, [150.0, 118.0, 86.0]).contains("let texel = vec3f(255.0)"));
        // B114: the texture's alpha is already the GS's, so it is not halved again; each read takes
        // off the filter's mean loss (none for a one-texel layer).
        assert!(!s.contains("t.a * 0.5") && !s.contains("0.5 * t.a") && s.contains("min(t.a * "), "{s}");
        assert!(s.contains("* 255.0 - vec4f(0.0, 0.0, 0.0, 0.0)"), "{s}");
    }

    /// A made-up scene of two flat-coloured quads, one lit by the sun and one prelit, one translucent
    /// over the other, in fog: drawn by the rasteriser and offscreen on the GPU.
    fn known_scene() -> (Scene, Assets, Camera) {
        use crate::psg::{Mesh, Node, Strip, Vertex};
        let quad = |x: f32, z: f32, size: f32, color: [u8; 4]| Strip {
            verts: [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)]
                .iter()
                .map(|&(u, v)| Vertex {
                    pos: v3(x + (u - 0.5) * size, (v - 0.5) * size, z),
                    normal: v3(0.0, 0.0, -1.0),
                    uv: [u, v],
                    color,
                    node: 0,
                    adc: false,
                })
                .collect(),
        };
        let model = Model {
            nodes: vec![Node {
                name: "root".into(),
                local: M4::placement(v3(0.0, 1.0, 0.0), v3(0.0, 0.0, 1.0), v3(0.0, 1.0, 0.0)),
                parent: None,
                center: v3(0.0, 0.0, 0.0),
                half_extents: v3(4.0, 4.0, 1.0),
                radius: 6.0,
            }],
            materials: vec!["lit".into(), "glass".into()],
            meshes: vec![
                Mesh {
                    material: 0,
                    group: 0,
                    strips: vec![quad(-1.0, 0.0, 4.0, [128, 64, 32, 128]), quad(2.5, 3.0, 3.0, [100, 128, 128, 128])],
                },
                Mesh {
                    material: 1,
                    group: 0,
                    strips: vec![quad(0.5, -1.0, 2.0, [128, 128, 128, 128])],
                },
            ],
            groups: 1,
            group_distance: vec![f32::MAX],
        };
        let mut assets = Assets::default();
        // One colour each, so the GPU's filtering and the rasteriser's nearest texel agree.
        assets.textures.push(Texture {
            width: 4,
            height: 4,
            rgba: [200, 180, 160, 255].repeat(16),
        });
        assets.textures.push(Texture {
            width: 2,
            height: 2,
            rgba: [40, 90, 255, 128].repeat(4),
        });
        let tris = model.triangles(0);
        let glass = Surface {
            shading: Shading::Prelit,
            cutoff: 0,
            depth_cutoff: 0,
            blend: true,
            additive: false,
            depth_write: false,
            clamp: [false; 2],
            keep_coverage: false,
            lod: Default::default(),
        };
        assets.models.insert(
            "board".into(),
            crate::world::Loaded {
                model,
                tris,
                textures: vec![Some(0), Some(1)],
                surfaces: vec![Surface::default(), glass],
                radius: 6.0,
            },
        );
        let scene = Scene {
            name: "test".into(),
            start: v3(0.0, 0.0, 0.0),
            start_dir: v3(0.0, 0.0, 1.0),
            terrain: String::new(),
            fog_color: [90, 110, 140],
            // Fog from 6 to 70 feet: the original's start is 64 feet short of the end at haziness 0.
            fog_near: 5.0,
            fog_far: 70.0,
            fog_visibility: 1.0,
            fog_haziness: 0.0,
            lights: Vec::new(),
            models: vec![
                crate::scene::Placement {
                    model: "board".into(),
                    pos: v3(0.0, 0.0, 8.0),
                    look: v3(0.0, 0.0, 1.0),
                    up: v3(0.0, 1.0, 0.0),
                },
                crate::scene::Placement {
                    model: "board".into(),
                    pos: v3(-3.0, 0.5, 20.0),
                    look: v3(0.3, 0.0, 1.0),
                    up: v3(0.0, 1.0, 0.0),
                },
            ],
            ..Scene::parse("")
        };
        let camera = Camera {
            eye: v3(0.0, 1.5, 0.0),
            at: v3(0.0, 1.0, 10.0),
            fov: 1.0,
            near: 0.1,
            far: 1000.0,
            up: None,
        };
        (scene, assets, camera)
    }

    #[test]
    fn the_gpu_draws_a_known_scene_as_the_rasteriser_does() {
        let mut gpu = match Renderer::headless() {
            Ok(r) => r,
            Err(e) => {
                // The CI box may have no GPU at all; say so rather than pass in silence.
                eprintln!("skipped: {e}");
                return;
            }
        };
        let (scene, assets, camera) = known_scene();
        let (w, h) = (160u32, 120u32);
        let mut frame = crate::raster::Frame::new(w as usize, h as usize, scene.fog_color);
        let soft = crate::world::draw_scene(&mut frame, &scene, &assets, &[], &camera);
        assert!(soft > 0);

        let light = Lighting::of(&scene);
        // The rasteriser draws the original's fog, so this is drawn under it too.
        gpu.set_graphics(Graphics::Original);
        gpu.set_scene(&scene);
        gpu.set_sky(None);
        let texture = gpu.offscreen(w, h);
        let view = texture.create_view(&Default::default());
        let views = [View {
            rect: [0, 0, w, h],
            camera: &camera,
            actors: &[],
        }];
        let drawn = gpu.render(
            &Target {
                view: &view,
                size: (w, h),
                frame: [0, 0, w, h],
                scale: 1,
            },
            &assets,
            &Scene3 {
                views: &views,
                poses: &[],
                overlay: &[],
                sprites: &[],
                light: &light,
            },
        );
        assert_eq!(drawn.triangles, vec![soft], "both drew every triangle of both copies");
        let hard = gpu.read(&texture);
        assert_eq!(hard.len(), frame.color.len());

        // Pixel for pixel, but for the edges, where the two rasterisers' coverage rules part.
        let (mut off, mut worst) = (0, 0);
        for (a, b) in hard.chunks_exact(3).zip(frame.color.chunks_exact(3)) {
            let d = a.iter().zip(b).map(|(&a, &b)| (a as i32 - b as i32).abs()).max().unwrap_or(0);
            if d > 6 {
                off += 1;
            }
            worst = worst.max(d);
        }
        let share = off as f32 / (w * h) as f32;
        eprintln!("{off} of {} pixels differ by more than 6, worst {worst}", w * h);
        if let Ok(dir) = std::env::var("GPU_TEST_PNG") {
            let _ = crate::png::write_rgb(&std::path::Path::new(&dir).join("gpu.png"), w as usize, h as usize, &hard);
            let _ = crate::png::write_rgb(&std::path::Path::new(&dir).join("soft.png"), w as usize, h as usize, &frame.color);
        }
        assert!(share < 0.03, "{off} pixels ({:.1}%) differ by more than 6, worst {worst}", share * 100.0);
        // And it drew something besides the fog.
        assert!(hard.chunks_exact(3).filter(|p| p != &scene.fog_color).count() > 1000);
    }

    /// P57: an actor below alpha 1 is drawn over what is behind it at that alpha — the bike's put-back
    /// ghost — and at 0 not at all. The known scene's board, drawn as an actor rather than a prop, three
    /// times over an empty scene: solid, at half, and at nothing. Wherever the solid board changed the
    /// fog, the half board sits halfway between the two, but for the edges.
    #[test]
    fn a_ghost_actor_is_drawn_at_its_alpha() {
        let mut gpu = match Renderer::headless() {
            Ok(r) => r,
            Err(e) => {
                eprintln!("skipped: {e}");
                return;
            }
        };
        let (mut scene, mut assets, camera) = known_scene();
        // Without its glass: a translucent pane over the board is not halfway between two draws.
        let loaded = assets.models.get_mut("board").unwrap();
        loaded.model.meshes.truncate(1);
        loaded.tris = loaded.model.triangles(0);
        let board = scene.models.remove(0);
        scene.models.clear();
        let at = M4::placement(board.pos, board.look, board.up);
        let (w, h) = (160u32, 120u32);
        let light = Lighting::of(&scene);
        gpu.set_graphics(Graphics::Original);
        gpu.set_scene(&scene);
        gpu.set_sky(None);
        let texture = gpu.offscreen(w, h);
        let view = texture.create_view(&Default::default());
        let mut draw = |alpha: Option<f32>| {
            let actors: Vec<Actor> =
                alpha.map(|alpha| Actor { model: "board", at, pose: None, lod_from: None, alpha, casts: false }).into_iter().collect();
            let views = [View { rect: [0, 0, w, h], camera: &camera, actors: &actors }];
            let target = Target { view: &view, size: (w, h), frame: [0, 0, w, h], scale: 1 };
            gpu.render(&target, &assets, &Scene3 { views: &views, poses: &[], overlay: &[], sprites: &[], light: &light });
            gpu.read(&texture)
        };
        let empty = draw(None);
        let solid = draw(Some(1.0));
        let half = draw(Some(0.5));
        let none = draw(Some(0.0));
        assert_eq!(none, empty, "an actor at alpha 0 was drawn");
        let (mut changed, mut halfway) = (0, 0);
        for ((e, s), g) in empty.chunks_exact(3).zip(solid.chunks_exact(3)).zip(half.chunks_exact(3)) {
            if e.iter().zip(s).all(|(&e, &s)| (e as i32 - s as i32).abs() <= 8) {
                assert!(e.iter().zip(g).all(|(&e, &g)| (e as i32 - g as i32).abs() <= 2), "the ghost drew off the board");
                continue;
            }
            changed += 1;
            if (0..3).all(|k| (g[k] as i32 - (e[k] as i32 + s[k] as i32) / 2).abs() <= 2) {
                halfway += 1;
            }
        }
        eprintln!("{halfway} of {changed} board pixels halfway between the fog and the solid board");
        if let Ok(dir) = std::env::var("GPU_TEST_PNG") {
            for (name, rgb) in [("ghost-solid.png", &solid), ("ghost-half.png", &half)] {
                let _ = crate::png::write_rgb(&std::path::Path::new(&dir).join(name), w as usize, h as usize, rgb);
            }
        }
        assert!(changed > 500, "the board covered {changed} pixels");
        assert!(halfway as f32 > 0.95 * changed as f32, "only {halfway} of {changed} pixels are halfway");
    }

    /// P212a: each actor's own triangles, in the view's order — the board's every triangle drawn, and
    /// 0 for one whose model was never loaded and for one at alpha 0 — and the view's total counts the
    /// solid board alone.
    #[test]
    fn each_actor_counts_its_own_triangles() {
        let mut gpu = match Renderer::headless() {
            Ok(r) => r,
            Err(e) => {
                eprintln!("skipped: {e}");
                return;
            }
        };
        let (mut scene, assets, camera) = known_scene();
        let board_tris = assets.models["board"].model.triangles(0).len();
        let board = scene.models.remove(0);
        scene.models.clear();
        let at = M4::placement(board.pos, board.look, board.up);
        let (w, h) = (64u32, 48u32);
        let light = Lighting::of(&scene);
        gpu.set_scene(&scene);
        gpu.set_sky(None);
        let texture = gpu.offscreen(w, h);
        let view = texture.create_view(&Default::default());
        let actor = |model, alpha| Actor { model, at, pose: None, lod_from: None, alpha, casts: false };
        let actors = [actor("board", 1.0), actor("no such model", 1.0), actor("board", 0.0)];
        let views = [View { rect: [0, 0, w, h], camera: &camera, actors: &actors }];
        let target = Target { view: &view, size: (w, h), frame: [0, 0, w, h], scale: 1 };
        let drawn = gpu.render(&target, &assets, &Scene3 { views: &views, poses: &[], overlay: &[], sprites: &[], light: &light });
        assert_eq!(drawn.actors, vec![vec![board_tris, 0, 0]]);
        assert_eq!((drawn.actor(0, 0), drawn.actor(0, 3), drawn.actor(1, 0)), (board_tris, 0, 0));
        assert!(board_tris > 0 && drawn.triangles[0] >= board_tris);
    }

    /// P240: a phone's picture runs on past the frame: with a bleed, the view on the frame's edges
    /// and a sprite spanning the frame are drawn out to the target's edges, a sprite that does not
    /// span it is not, and without one nothing is drawn past the frame.
    #[test]
    fn a_bleed_runs_the_picture_past_the_frame() {
        let mut gpu = match Renderer::headless() {
            Ok(r) => r,
            Err(e) => {
                eprintln!("skipped: {e}");
                return;
            }
        };
        let (scene, assets, camera) = known_scene();
        let (w, h) = (64u32, 48u32);
        let light = Lighting::of(&scene);
        gpu.set_scene(&scene);
        gpu.set_sky(None);
        let texture = gpu.offscreen(w, h);
        let view = texture.create_view(&Default::default());
        // the frame 8 px in from each side, as an iPhone's from its island
        let frame = [8, 0, 48, 48];
        let target = Target { view: &view, size: (w, h), frame, scale: 1 };
        let views = [View { rect: [0, 0, 48, 48], camera: &camera, actors: &[] }];
        let px = |rgb: &[u8], x: u32, y: u32| rgb[((y * w + x) * 3) as usize..][..3].to_vec();
        let mut drawn = |gpu: &mut Renderer, bleed: [u32; 4], sprites: &[Sprite]| {
            gpu.bleed = bleed;
            gpu.render(&target, &assets, &Scene3 { views: &views, poses: &[], overlay: &[], sprites, light: &light });
            gpu.read(&texture)
        };
        let plain = drawn(&mut gpu, [0; 4], &[]);
        let bled = drawn(&mut gpu, [8, 0, 8, 0], &[]);
        let bled_view = bled.clone();
        assert_ne!(px(&bled, 32, 2), [0; 3], "the backdrop is drawn");
        assert_eq!((px(&plain, 2, 2), px(&plain, 61, 2)), (vec![0; 3], vec![0; 3]), "nothing past the frame without a bleed");
        assert_eq!((px(&bled, 2, 2), px(&bled, 61, 2)), (px(&bled, 32, 2), px(&bled, 32, 2)), "the view runs on to the edges");
        // a dimmer over the whole frame runs on with it; a box at its left edge alone does not
        let fill = |[x0, y0, x1, y1]: [f32; 4], tint| Sprite {
            corners: [[x0, y0], [x1, y0], [x1, y1], [x0, y1]],
            uv: [[0.0; 2]; 4],
            local: [[0.0; 2]; 4],
            clamp: [0.0; 4],
            image: None,
            tint,
            shape: Shape::Plain,
        };
        let sprites = [fill([0.0, 0.0, 48.0, 48.0], [255, 0, 0, 255]), fill([0.0, 40.0, 10.0, 48.0], [0, 255, 0, 255])];
        let bled = drawn(&mut gpu, [8, 0, 8, 0], &sprites);
        assert_eq!((px(&bled, 2, 2), px(&bled, 61, 2)), (vec![255, 0, 0], vec![255, 0, 0]), "the dimmer reaches the edges");
        assert_eq!((px(&bled, 9, 44), px(&bled, 2, 44)), (vec![0, 255, 0], vec![255, 0, 0]), "the box stays in the frame");
        // drawn small and scaled up (an iPhone's auto render scale), the views still reach the edges
        gpu.render_scale = 0.5;
        let low = drawn(&mut gpu, [8, 0, 8, 0], &[]);
        assert_eq!((px(&low, 0, 2), px(&low, 63, 2)), (px(&bled_view, 32, 2), px(&bled_view, 32, 2)), "scaled, it runs on too");
        gpu.render_scale = 1.0;
        gpu.bleed = [0; 4];
    }

    /// The user, 2026-10-29: "on mobile my ragdoll is disappearing after a bit on ground". A posed
    /// actor is culled where its pose puts it, not where its `at` is: the wreck body is drawn with the
    /// bike's `at`, and its bones lie 25–40 ft off. The board here has its `at` 60 ft behind the
    /// camera and a pose that carries it back to 8 ft in front; it is drawn whole, and so is the plain
    /// board beside it, while the same `at` unposed is culled.
    #[test]
    fn a_posed_actor_is_culled_where_its_pose_puts_it() {
        let mut gpu = match Renderer::headless() {
            Ok(r) => r,
            Err(e) => {
                eprintln!("skipped: {e}");
                return;
            }
        };
        let (mut scene, assets, camera) = known_scene();
        let board_tris = assets.models["board"].model.triangles(0).len();
        let board = scene.models.remove(0);
        scene.models.clear();
        let at = M4::placement(board.pos, board.look, board.up);
        // The bike's place, behind the camera, and the bone that undoes it.
        let behind = M4::placement(v3(0.0, 0.0, -60.0), v3(0.0, 0.0, 1.0), v3(0.0, 1.0, 0.0));
        let back = M4::placement(v3(0.0, 0.0, 68.0), v3(0.0, 0.0, 1.0), v3(0.0, 1.0, 0.0));
        let bone = assets.models["board"].model.world(0).mul(back);
        let poses = vec![vec![bone]];
        let (centre, _) = actor_sphere(&behind, &poses[0], 6.0);
        assert!(centre.sub(board.pos).len() < 2.0, "the posed sphere is at {centre:?}, not the board's {:?}", board.pos);
        let (w, h) = (64u32, 48u32);
        let light = Lighting::of(&scene);
        gpu.set_scene(&scene);
        gpu.set_sky(None);
        let texture = gpu.offscreen(w, h);
        let view = texture.create_view(&Default::default());
        let actors = [
            Actor { model: "board", at: behind, pose: Some(0), lod_from: None, alpha: 1.0, casts: false },
            Actor { model: "board", at, pose: None, lod_from: None, alpha: 1.0, casts: false },
            Actor { model: "board", at: behind, pose: None, lod_from: None, alpha: 1.0, casts: false },
        ];
        let views = [View { rect: [0, 0, w, h], camera: &camera, actors: &actors }];
        let target = Target { view: &view, size: (w, h), frame: [0, 0, w, h], scale: 1 };
        let drawn = gpu.render(&target, &assets, &Scene3 { views: &views, poses: &poses, overlay: &[], sprites: &[], light: &light });
        assert_eq!(drawn.actors, vec![vec![board_tris, board_tris, 0]], "the posed board was culled at its at");
    }

    /// The same posed board under Shadow Quality Original (the coordinator's 2026-10-30 check on
    /// 365f8e9e): the original's map for one racer was boxed round its `at`, so the wreck body thrown
    /// off the bike cast nothing (its posed sphere fell outside the box). Its map is round the pose now,
    /// and the board casts into it; an unposed actor's is round its `at` still.
    #[test]
    fn the_originals_shadow_of_a_posed_actor_is_round_its_pose() {
        let mut gpu = match Renderer::headless() {
            Ok(r) => r,
            Err(e) => {
                eprintln!("skipped: {e}");
                return;
            }
        };
        let (mut scene, assets, camera) = known_scene();
        let board = scene.models.remove(0);
        scene.models.clear();
        let behind = M4::placement(v3(0.0, 0.0, -60.0), v3(0.0, 0.0, 1.0), v3(0.0, 1.0, 0.0));
        let back = M4::placement(v3(0.0, 0.0, 68.0), v3(0.0, 0.0, 1.0), v3(0.0, 1.0, 0.0));
        let poses = vec![vec![assets.models["board"].model.world(0).mul(back)]];
        let (w, h) = (64u32, 48u32);
        let mut light = Lighting::of(&scene);
        light.sun = v3(0.3, -0.8, 0.4);
        gpu.set_scene(&scene);
        gpu.set_sky(None);
        gpu.set_shadows(crate::shadow::Shadows::On, crate::shadow::ShadowQuality::Original);
        let texture = gpu.offscreen(w, h);
        let view = texture.create_view(&Default::default());
        let target = Target { view: &view, size: (w, h), frame: [0, 0, w, h], scale: 1 };
        for (pose, at) in [(Some(0), board.pos), (None, v3(0.0, 0.0, -60.0))] {
            let actors = [Actor { model: "board", at: behind, pose, lod_from: None, alpha: 1.0, casts: false }];
            let views = [View { rect: [0, 0, w, h], camera: &camera, actors: &actors }];
            gpu.render(&target, &assets, &Scene3 { views: &views, poses: &poses, overlay: &[], sprites: &[], light: &light });
            let maps = gpu.sun_map_centres();
            assert_eq!(maps.len(), 1, "{pose:?}: {maps:?}");
            assert!(maps[0].0.sub(at).len() < 4.0, "{pose:?}: the map is round {:?}, not {at:?}", maps[0].0);
            assert!(maps[0].1 > 0, "{pose:?}: nothing cast into its map");
        }
    }

    /// A see-through actor casts only when it says it does (user 2026-10-30: 'when respawning the
    /// shadow isnt present for a few seconds, make it always there'): the put-back ghost keeps its
    /// shadow under either quality's caster pass, and a wheel's blur copy still casts none.
    #[test]
    fn a_ghost_casts_only_when_it_says_so() {
        let mut gpu = match Renderer::headless() {
            Ok(r) => r,
            Err(e) => {
                eprintln!("skipped: {e}");
                return;
            }
        };
        let (mut scene, assets, camera) = known_scene();
        let board = scene.models.remove(0);
        scene.models.clear();
        let at = M4::placement(board.pos, board.look, board.up);
        let (w, h) = (64u32, 48u32);
        let mut light = Lighting::of(&scene);
        light.sun = v3(0.3, -0.8, 0.4);
        gpu.set_scene(&scene);
        gpu.set_sky(None);
        let texture = gpu.offscreen(w, h);
        let view = texture.create_view(&Default::default());
        let target = Target { view: &view, size: (w, h), frame: [0, 0, w, h], scale: 1 };
        for quality in [crate::shadow::ShadowQuality::Original, crate::shadow::ShadowQuality::High] {
            gpu.set_shadows(crate::shadow::Shadows::On, quality);
            for (alpha, casts, want) in [(1.0, false, true), (0.5, false, false), (0.5, true, true), (0.3, true, true)] {
                let actors = [Actor { model: "board", at, pose: None, lod_from: None, alpha, casts }];
                let views = [View { rect: [0, 0, w, h], camera: &camera, actors: &actors }];
                gpu.render(&target, &assets, &Scene3 { views: &views, poses: &[], overlay: &[], sprites: &[], light: &light });
                let cast: usize = gpu.sun_map_centres().iter().map(|m| m.1).sum();
                assert_eq!(cast > 0, want, "{quality:?}, alpha {alpha}, casts {casts}: {cast} cast");
            }
        }
    }

    /// The backdrop crossfades between two skies by the second's share (MD26), a missing one is the
    /// fog's colour, and one sky alone is shown whatever the share.
    #[test]
    fn the_sky_crossfades_between_two_skies() {
        let mut gpu = match Renderer::headless() {
            Ok(r) => r,
            Err(e) => {
                eprintln!("skipped: {e}");
                return;
            }
        };
        let (mut scene, assets, camera) = known_scene();
        scene.models.clear();
        let solid = |rgb: [u8; 3]| Sky {
            faces: (0..6).map(|_| Texture { width: 4, height: 4, rgba: (0..16).flat_map(|_| [rgb[0], rgb[1], rgb[2], 255]).collect() }).collect(),
        };
        let (red, blue) = (solid([200, 40, 0]), solid([0, 80, 240]));
        let (w, h) = (64u32, 48u32);
        let light = Lighting::of(&scene);
        gpu.set_graphics(Graphics::Original);
        gpu.set_scene(&scene);
        let texture = gpu.offscreen(w, h);
        let view = texture.create_view(&Default::default());
        let draw = |gpu: &mut Renderer| {
            let views = [View { rect: [0, 0, w, h], camera: &camera, actors: &[] }];
            let target = Target { view: &view, size: (w, h), frame: [0, 0, w, h], scale: 1 };
            gpu.render(&target, &assets, &Scene3 { views: &views, poses: &[], overlay: &[], sprites: &[], light: &light });
            gpu.read(&texture)
        };
        // Every pixel within a step of `want`.
        let all = |px: &[u8], want: [f32; 3], what: &str| {
            for p in px.chunks_exact(3) {
                assert!((0..3).all(|k| (p[k] as f32 - want[k]).abs() <= 1.5), "{what}: {p:?}, not {want:?}");
            }
        };
        let between = |a: [u8; 3], b: [u8; 3], t: f32| std::array::from_fn(|k| a[k] as f32 + (b[k] as f32 - a[k] as f32) * t);
        gpu.set_skies(Some(&red), Some(&blue));
        for t in [0.0, 0.25, 0.5, 0.8, 1.0] {
            gpu.set_sky_mix(t);
            all(&draw(&mut gpu), between([200, 40, 0], [0, 80, 240], t), &format!("red to blue at {t}"));
        }
        let fog = light.fog_color;
        gpu.set_skies(Some(&red), None);
        gpu.set_sky_mix(0.5);
        all(&draw(&mut gpu), between([200, 40, 0], fog, 0.5), "red halfway to the fog");
        gpu.set_sky(Some(&blue));
        all(&draw(&mut gpu), between([0, 80, 240], [0; 3], 0.0), "one sky is the whole of it");
        gpu.set_sky_mix(0.7);
        all(&draw(&mut gpu), between([0, 80, 240], [0; 3], 0.0), "one sky whatever the share");
    }

    /// Two views over different maps (P142): each its own sky pair and share and its own light, one
    /// crossing a join while the other sits still keeping its sky to the pixel; each sky uploaded once
    /// however often a view moves between them; and a view put back under the shared sky draws it.
    #[test]
    fn each_view_draws_its_own_sky_and_light() {
        let mut gpu = match Renderer::headless() {
            Ok(r) => r,
            Err(e) => {
                eprintln!("skipped: {e}");
                return;
            }
        };
        let (mut scene, assets, camera) = known_scene();
        scene.models.clear();
        let solid = |rgb: [u8; 3]| Sky {
            faces: (0..6).map(|_| Texture { width: 4, height: 4, rgba: (0..16).flat_map(|_| [rgb[0], rgb[1], rgb[2], 255]).collect() }).collect(),
        };
        let (red, blue, green) = (solid([200, 40, 0]), solid([0, 80, 240]), solid([20, 180, 30]));
        let (w, h) = (64u32, 48u32);
        let light = Lighting::of(&scene);
        let fogged = Lighting { fog_color: [90, 20, 120], ..light };
        gpu.set_graphics(Graphics::Original);
        gpu.set_scene(&scene);
        gpu.set_sky(Some(&green));
        let texture = gpu.offscreen(2 * w, h);
        let view = texture.create_view(&Default::default());
        let draw = |gpu: &mut Renderer| {
            let views = [View { rect: [0, 0, w, h], camera: &camera, actors: &[] }, View { rect: [w, 0, w, h], camera: &camera, actors: &[] }];
            let target = Target { view: &view, size: (2 * w, h), frame: [0, 0, 2 * w, h], scale: 1 };
            gpu.render(&target, &assets, &Scene3 { views: &views, poses: &[], overlay: &[], sprites: &[], light: &light });
            let px = gpu.read(&texture);
            let half = |x0: u32| -> Vec<u8> { (0..h).flat_map(|y| (x0..x0 + w).flat_map(move |x| [y, x])).collect::<Vec<_>>().chunks(2).flat_map(|c| px[((c[0] * 2 * w + c[1]) * 3) as usize..][..3].to_vec()).collect() };
            (half(0), half(w))
        };
        let all = |px: &[u8], want: [f32; 3], what: &str| {
            for p in px.chunks_exact(3) {
                assert!((0..3).all(|k| (p[k] as f32 - want[k]).abs() <= 1.5), "{what}: {p:?}, not {want:?}");
            }
        };
        let between = |a: [u8; 3], b: [u8; 3], t: f32| std::array::from_fn(|k| a[k] as f32 + (b[k] as f32 - a[k] as f32) * t);
        // View 0 over map 0 (red), view 1 over map 1 (blue).
        gpu.set_view_skies(0, Some([(0, Some(&red)), (0, Some(&red))]));
        gpu.set_view_skies(1, Some([(1, Some(&blue)), (1, Some(&blue))]));
        let (a, b) = draw(&mut gpu);
        all(&a, between([200, 40, 0], [0; 3], 0.0), "view 0's own sky");
        all(&b, between([0, 80, 240], [0; 3], 0.0), "view 1's own sky");
        // View 0 rides across the join into map 1 while view 1 sits still.
        gpu.set_view_skies(0, Some([(0, Some(&red)), (1, Some(&blue))]));
        for t in [0.0, 0.3, 0.6, 1.0] {
            gpu.set_view_sky_mix(0, t);
            let (a, b) = draw(&mut gpu);
            all(&a, between([200, 40, 0], [0, 80, 240], t), &format!("view 0 crossing at {t}"));
            all(&b, between([0, 80, 240], [0; 3], 0.0), &format!("view 1 still while view 0 is at {t}"));
        }
        gpu.set_view_skies(0, Some([(1, Some(&blue)), (1, Some(&blue))]));
        gpu.set_view_skies(0, Some([(0, Some(&red)), (1, Some(&blue))]));
        assert_eq!(gpu.view_sky_cubes(), 2, "one cube a map, uploaded once");
        // A map with no sky is its view's own fog: view 1 lit by a fog of its own.
        gpu.set_view_skies(1, Some([(2, None), (2, None)]));
        gpu.set_view_lights(&[light, fogged]);
        gpu.set_view_sky_mix(0, 0.0);
        let (a, b) = draw(&mut gpu);
        all(&a, between([200, 40, 0], [0; 3], 0.0), "view 0's sky beside a fogged view");
        all(&b, between(fogged.fog_color, [0; 3], 0.0), "view 1's own fog colour");
        assert_eq!(gpu.view_light(1, &light).fog_color, fogged.fog_color);
        assert_eq!(gpu.view_light(5, &light).fog_color, light.fog_color, "past the views, the frame's");
        // Back under the shared sky, as Global puts them.
        gpu.set_view_skies(0, None);
        gpu.set_view_skies(1, None);
        gpu.set_view_lights(&[]);
        let (a, b) = draw(&mut gpu);
        all(&a, between([20, 180, 30], [0; 3], 0.0), "view 0 under the shared sky");
        all(&b, between([20, 180, 30], [0; 3], 0.0), "view 1 under the shared sky");
    }

    /// A scene with the disc's kind of fog: free07's, 25 to 1,000 feet at haziness 0.7, which the
    /// original draws from 280.8 to 1,000 feet.
    fn fogged() -> Lighting {
        Lighting::of(&crate::scene::Scene::parse(
            "[Fog]\nColorRGB=61,68,76\nVisibility=1.00\nHaziness=0.70\n\
             MinimumFogDistance=25.00\nMaximumFogDistance=1000.00\n",
        ))
    }

    /// A camera on a map's near edge, 300 feet in, looking along it.
    fn on_the_near_edge() -> Camera {
        Camera {
            eye: v3(100.0, 30.0, 300.0),
            at: v3(100.0, 20.0, 400.0),
            fov: 1.0,
            near: 2.4,
            far: 1000.0,
            up: None,
        }
    }

    #[test]
    fn the_original_is_the_discs_fog_and_far_clip() {
        let light = fogged();
        let span = 9000.0;
        let fog = Graphics::Original.fog(&light, span);
        assert_eq!(fog, Fog { near: light.fog_near, far: 1000.0, max: 1.0, reach: 1000.0 });
        assert!((fog.near - 280.8).abs() < 1e-3, "the fog starts at {}", fog.near);
        assert_eq!(Graphics::Original.far_clip(&light, span), 1000.0);
        // The whole map: no reach, a far clip past the map's far corner, and a haze that never hides.
        let full = Graphics::Full.fog(&light, span);
        assert_eq!(full.reach, f32::INFINITY);
        assert!(full.max <= crate::world::HAZE_MAX && full.max < 1.0);
        assert!(full.near >= 1000.0, "the haze starts where the original's fog ends");
        assert!(Graphics::Full.far_clip(&light, span) >= span);
        // Far: the original's fog, every distance four times as far, and a real end.
        let far = Graphics::Far.fog(&light, span);
        assert_eq!(far, Fog { near: 4.0 * fog.near, far: 4000.0, max: 1.0, reach: 4000.0 });
        assert_eq!(Graphics::Far.far_clip(&light, span), 4000.0);
        // Farther (V95): eight times as far, between Far and the whole map.
        let farther = Graphics::Farther.fog(&light, span);
        assert_eq!(farther, Fog { near: 8.0 * fog.near, far: 8000.0, max: 1.0, reach: 8000.0 });
        assert!(far.near < farther.near && far.far < farther.far && far.reach < farther.reach);
        assert!(farther.reach < full.reach && farther.far < full.far);
        let clip = Graphics::Farther.far_clip(&light, span);
        assert!(Graphics::Far.far_clip(&light, span) < clip && clip < Graphics::Full.far_clip(&light, span));
        assert_eq!(Graphics::default(), Graphics::Full);
        for g in Graphics::ALL {
            assert_eq!(Graphics::from_word(g.word()), Some(g));
        }
    }

    #[test]
    fn the_whole_map_keeps_the_fog_on_a_map_inside_it() {
        // B101: a supercross stadium, about 1,090 ft across, inside a fog that ends at 1,000 here
        // (2,000 on sx24): the original's far clip hides nothing, so the whole map keeps its fog.
        let light = fogged();
        let fog = Graphics::Full.fog(&light, 900.0);
        assert_eq!((fog.near, fog.far, fog.max), (light.fog_near, 1000.0, 1.0));
        assert_eq!(fog.reach, f32::INFINITY);
        assert!(Graphics::Full.far_clip(&light, 900.0) >= 1000.0);
        // A map past the fog's end, or one whose size is not known, keeps the light haze.
        assert!(Graphics::Full.fog(&light, 1001.0).near >= 1000.0);
        assert!(Graphics::Full.fog(&light, 0.0).max <= crate::world::HAZE_MAX);
    }

    #[test]
    fn the_whole_map_sees_its_far_edge_and_culls_behind() {
        let light = fogged();
        let camera = on_the_near_edge();
        let span = 6400.0 * std::f32::consts::SQRT_2;
        // Ground chunks 200 feet across: one at the far edge of a 6,400-foot map, one behind the camera.
        let (far_edge, behind) = (v3(100.0, 0.0, 6300.0), v3(100.0, 0.0, 100.0));
        let radius = 145.0;
        // Each of four split views, as a quarter of 4K.
        let full = Cull::of(&camera, 1920, 1080, Graphics::Full, &light, span);
        assert!(full.sees(far_edge, radius));
        assert!(!full.sees(behind, radius));
        let original = Cull::of(&camera, 1920, 1080, Graphics::Original, &light, span);
        assert!(!original.sees(far_edge, radius), "past the disc's far clip");
        assert!(!original.sees(behind, radius));
        assert!(original.sees(v3(100.0, 0.0, 900.0), radius));
        let far = Cull::of(&camera, 1920, 1080, Graphics::Far, &light, span);
        assert!(far.sees(v3(100.0, 0.0, 3500.0), radius), "past the disc's far clip, inside four times it");
        assert!(!far.sees(far_edge, radius), "but not the whole map");
        assert!(!far.sees(behind, radius));
        let farther = Cull::of(&camera, 1920, 1080, Graphics::Farther, &light, span);
        assert!(farther.sees(v3(100.0, 0.0, 6000.0), radius), "past Far's, inside eight times the disc's");
        assert!(!far.sees(v3(100.0, 0.0, 6000.0), radius));
        assert!(!farther.sees(v3(100.0, 0.0, 9000.0), radius), "but not the whole map");
        assert!(!farther.sees(behind, radius));
    }

    /// A flat chunk of `cells` cells `size` feet each at chunk (`x`, `z`).
    fn flat_chunk(cells: u32, size: f32, x: u32, z: u32) -> GroundChunk {
        let side = cells as f32 * size;
        let (x0, z0) = (x as f32 * side, z as f32 * side);
        let vertices = (0..=cells)
            .flat_map(|j| (0..=cells).map(move |i| (i, j)))
            .map(|(i, j)| GroundVertex {
                pos: [x0 + i as f32 * size, 0.0, z0 + j as f32 * size],
                normal: [0.0, 1.0, 0.0],
            })
            .collect();
        GroundChunk {
            vertices,
            cells,
            at: (x, z),
            missing: Vec::new(),
            centre: v3(x0 + side / 2.0, 0.0, z0 + side / 2.0),
            radius: side * std::f32::consts::FRAC_1_SQRT_2,
        }
    }

    #[test]
    fn the_gpu_draws_the_far_edge_under_full_and_not_under_original() {
        let mut gpu = match Renderer::headless() {
            Ok(r) => r,
            Err(e) => {
                eprintln!("skipped: {e}");
                return;
            }
        };
        // A 6,400-foot map of 200-foot chunks with three put down: behind the camera, ahead of it, and
        // at the far edge.
        let chunks = [flat_chunk(8, 25.0, 0, 0), flat_chunk(8, 25.0, 0, 2), flat_chunk(8, 25.0, 0, 31)];
        let scene = crate::scene::Scene::parse("[Fog]\nColorRGB=61,68,76\nMinimumFogDistance=25.00\nMaximumFogDistance=1000.00\n");
        let light = Lighting::of(&scene);
        gpu.set_scene(&scene);
        gpu.set_sky(None);
        gpu.set_ground(&chunks, None, [150.0, 118.0, 86.0]).unwrap();
        let camera = on_the_near_edge();
        let (w, h) = (320u32, 180u32);
        let texture = gpu.offscreen(w, h);
        let view = texture.create_view(&Default::default());
        let views = [View { rect: [0, 0, w, h], camera: &camera, actors: &[] }];
        let assets = Assets::default();
        let mut drawn = |gpu: &mut Renderer, graphics| {
            gpu.set_graphics(graphics);
            let d = gpu.render(
                &Target { view: &view, size: (w, h), frame: [0, 0, w, h], scale: 1 },
                &assets,
                &Scene3 { views: &views, poses: &[], overlay: &[], sprites: &[], light: &light },
            );
            d.ground_levels.iter().sum::<usize>()
        };
        assert_eq!(drawn(&mut gpu, Graphics::Full), 2, "the chunk ahead and the far edge's");
        assert_eq!(drawn(&mut gpu, Graphics::Original), 1, "the chunk ahead only");
        // And back: the per-view index list follows the setting.
        assert_eq!(drawn(&mut gpu, Graphics::Full), 2);
    }

    #[test]
    fn a_ground_without_meshes_sets_an_empty_group_2() {
        let mut gpu = match Renderer::headless() {
            Ok(r) => r,
            Err(e) => {
                eprintln!("skipped: {e}");
                return;
            }
        };
        // sx01's ground: no roads and ruts, so group 2 is the empty group Safari wants set (P336a).
        let chunks = [flat_chunk(8, 25.0, 0, 0), flat_chunk(8, 25.0, 0, 2)];
        let scene = crate::scene::Scene::parse("[Fog]\nColorRGB=61,68,76\nMinimumFogDistance=25.00\nMaximumFogDistance=1000.00\n");
        let light = Lighting::of(&scene);
        gpu.set_scene(&scene);
        gpu.set_sky(None);
        gpu.set_ground(&chunks, None, [150.0, 118.0, 86.0]).unwrap();
        let g = gpu.ground.as_ref().unwrap();
        assert!(g.meshes.is_none() && g.no_meshes.is_some(), "the empty group 2 stands in for the meshes");
        // And a frame drawn with it passes wgpu's own validation, the ground drawn.
        let camera = on_the_near_edge();
        let (w, h) = (160u32, 90u32);
        let texture = gpu.offscreen(w, h);
        let view = texture.create_view(&Default::default());
        let views = [View { rect: [0, 0, w, h], camera: &camera, actors: &[] }];
        let watch = gpu.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let d = gpu.render(
            &Target { view: &view, size: (w, h), frame: [0, 0, w, h], scale: 1 },
            &Assets::default(),
            &Scene3 { views: &views, poses: &[], overlay: &[], sprites: &[], light: &light },
        );
        assert!(d.ground_levels.iter().sum::<usize>() > 0, "the ground is drawn");
        let error = pollster::block_on(watch.pop());
        assert!(error.is_none(), "{error:?}");
    }

    #[test]
    fn a_wrapped_world_draws_the_far_side_across_its_seam() {
        let mut gpu = match Renderer::headless() {
            Ok(r) => r,
            Err(e) => {
                eprintln!("skipped: {e}");
                return;
            }
        };
        // An 800-foot square world of 200-foot chunks, and a camera 10 feet short of its east edge
        // looking east over it, a little down.
        let chunks: Vec<GroundChunk> = (0..16).map(|i| flat_chunk(8, 25.0, i % 4, i / 4)).collect();
        let scene = crate::scene::Scene::parse("[Fog]\nColorRGB=61,68,76\nMinimumFogDistance=25.00\nMaximumFogDistance=1000.00\n");
        let light = Lighting::of(&scene);
        gpu.set_scene(&scene);
        gpu.set_sky(None);
        gpu.set_ground(&chunks, None, [150.0, 118.0, 86.0]).unwrap();
        let camera = Camera { eye: v3(790.0, 30.0, 400.0), at: v3(900.0, 20.0, 400.0), fov: 1.0, near: 2.4, far: 1000.0, up: None };
        let (w, h) = (160u32, 90u32);
        let texture = gpu.offscreen(w, h);
        let view = texture.create_view(&Default::default());
        let views = [View { rect: [0, 0, w, h], camera: &camera, actors: &[] }];
        let assets = Assets::default();
        let mut draw = |gpu: &mut Renderer| {
            let d = gpu.render(
                &Target { view: &view, size: (w, h), frame: [0, 0, w, h], scale: 1 },
                &assets,
                &Scene3 { views: &views, poses: &[], overlay: &[], sprites: &[], light: &light },
            );
            let px = gpu.read(&texture);
            // Two points under the horizon in the middle column, 150 and 95 feet out: past the seam.
            let at = |y: u32| -> [u8; 3] {
                let i = ((y * w + w / 2) * 3) as usize;
                [px[i], px[i + 1], px[i + 2]]
            };
            (d.ground_levels.iter().sum::<usize>(), [at(h * 6 / 10), at(h * 8 / 10)])
        };
        let fog = [61u8, 68, 76];
        let near_fog = |c: [u8; 3]| c.iter().zip(fog).all(|(a, b)| a.abs_diff(b) <= 2);
        for graphics in Graphics::ALL {
            gpu.set_graphics(graphics);
            gpu.set_wrap(None);
            let (alone, sky) = draw(&mut gpu);
            assert!(sky.iter().all(|&c| near_fog(c)), "{graphics:?}: past the edge is the fog's colour, {sky:?}");
            gpu.set_wrap(crate::wrap::Wrap::of([true, false], [800.0, 800.0]));
            let (wrapped, ground) = draw(&mut gpu);
            assert!(wrapped > alone, "{graphics:?}: the copy's chunks, {wrapped} against {alone}");
            assert!(ground.iter().all(|&c| !near_fog(c)), "{graphics:?}: across the seam is ground, {ground:?}");
            // Drawn again, its parts kept.
            assert_eq!(draw(&mut gpu), (wrapped, ground));
        }
        gpu.set_wrap(None);
        assert_eq!(draw(&mut gpu).1.map(near_fog), [true, true], "and gone with the wrap");
    }

    /// [`known_scene`] with a HUD's worth of sprites over it (V30): a picture, plain panels, a disc,
    /// a dial's needle, a capsule bar and a glow, the kinds the HUD and the menus are drawn with.
    fn known_frame(gpu: &mut Renderer, target: &Target, assets: &Assets, scene: &Scene, camera: &Camera) -> Drawn {
        let picture = Texture { width: 8, height: 8, rgba: (0..64u8).flat_map(|i| [i * 4, 255 - i * 4, 128, 255]).collect() };
        gpu.set_images(&[&picture]);
        let (w, h) = (target.frame[2] as f32, target.frame[3] as f32);
        let mut sprites = vec![
            Sprite::image(0, &picture, [0.0, 0.0, 8.0, 8.0], [w * 0.05, h * 0.05, w * 0.2, h * 0.2], [255; 4]),
            Sprite::image(0, &picture, [2.0, 2.0, 6.0, 6.0], [w * 0.7, h * 0.1, w * 0.9, h * 0.3], [255, 255, 255, 160]),
        ];
        // A quad from (x0, y0) to (x1, y1) whose shape is placed with its origin at `o`.
        let panel = |[x0, y0, x1, y1]: [f32; 4], o: [f32; 2], tint: [u8; 4], shape: Shape| {
            let corners = [[x0, y0], [x1, y0], [x1, y1], [x0, y1]];
            Sprite { corners, uv: [[0.0; 2]; 4], local: corners.map(|[x, y]| [x - o[0], y - o[1]]), clamp: [0.0; 4], image: None, tint, shape }
        };
        sprites.push(panel([0.0, h * 0.85, w, h], [0.0, h * 0.85], [0, 0, 0, 140], Shape::Plain));
        let (cx, cy, r) = (w * 0.2, h * 0.7, h * 0.1);
        sprites.push(panel([cx - r, cy - r, cx + r, cy + r], [cx, cy], [250, 200, 40, 220], Shape::Disc { radius: r }));
        let needle = Shape::Needle { tail: r * 0.2, tip: r * 0.9, tail_half: r * 0.08, tip_half: r * 0.02 };
        sprites.push(panel([cx - r, cy - r, cx + r, cy + r], [cx, cy], [255, 40, 40, 255], needle));
        let capsule = Shape::Capsule { size: [w * 0.3, h * 0.04], split: w * 0.18, right: [60, 60, 60, 200] };
        sprites.push(panel([w * 0.6, h * 0.9, w * 0.9, h * 0.94], [w * 0.6, h * 0.9], [40, 220, 90, 255], capsule));
        sprites.push(panel([w * 0.4, h * 0.4, w * 0.6, h * 0.5], [w * 0.4, h * 0.4], [255, 255, 200, 90], Shape::Glow));
        let views = [View { rect: [0, 0, target.frame[2], target.frame[3]], camera, actors: &[] }];
        let light = Lighting::of(scene);
        gpu.render(target, assets, &Scene3 { views: &views, poses: &[], overlay: &[], sprites: &sprites, light: &light })
    }

    /// A 4K frame of a known scene and its HUD, start to finish on the GPU, inside a 120 Hz frame's
    /// time (V30) — the shell at 3840x2160 took 196 ms a frame when its HUD was drawn on the CPU.
    #[test]
    fn a_4k_frame_fits_in_a_120hz_frame() {
        let mut gpu = match Renderer::headless() {
            Ok(r) => r,
            Err(e) => {
                eprintln!("skipped: {e}");
                return;
            }
        };
        let (scene, assets, camera) = known_scene();
        let (w, h) = (3840u32, 2160u32);
        gpu.set_scene(&scene);
        gpu.set_sky(None);
        let texture = gpu.offscreen(w, h);
        let view = texture.create_view(&Default::default());
        let target = Target { view: &view, size: (w, h), frame: [0, 0, w, h], scale: 1 };
        // The first frames build the pipelines' state and the depth buffer; they are not timed.
        for _ in 0..3 {
            known_frame(&mut gpu, &target, &assets, &scene, &camera);
            let _ = gpu.device.poll(wgpu::PollType::wait_indefinitely());
        }
        // Each frame is timed on its own and the best one is held to the budget (P219): on a busy
        // machine the mean takes in every time the test's thread waited for a core, and a frame that
        // fit once is one the renderer can draw in time. The median is printed beside it.
        let mut times: Vec<f64> = (0..30)
            .map(|_| {
                let started = std::time::Instant::now();
                let drawn = known_frame(&mut gpu, &target, &assets, &scene, &camera);
                assert!(drawn.triangles[0] > 0);
                let _ = gpu.device.poll(wgpu::PollType::wait_indefinitely());
                started.elapsed().as_secs_f64() * 1000.0
            })
            .collect();
        times.sort_by(f64::total_cmp);
        let (each, median) = (times[0], times[times.len() / 2]);
        eprintln!("a 3840x2160 frame in {each:.2} ms at best, {median:.2} ms median");
        assert!(each < 1000.0 / 120.0, "the best 3840x2160 frame took {each:.2} ms, over a 120 Hz frame's 8.33");
        // It drew the scene and the HUD, not an empty frame.
        let pixels = gpu.read(&texture);
        assert!(pixels.chunks_exact(3).filter(|p| p != &scene.fog_color).count() > (w * h / 10) as usize);
    }

    /// The views drawn at half size and stretched over the frame (V30's render scale) come out as the
    /// full-size frame does but for the softness of the stretch, with the HUD at full size over both.
    /// V122: where the adapter has timestamps, each drawn frame's views come back timed, at the
    /// scale they were drawn at.
    #[test]
    fn the_gpu_times_its_frames_where_it_can() {
        let mut gpu = match Renderer::headless() {
            Ok(r) => r,
            Err(e) => {
                eprintln!("skipped: {e}");
                return;
            }
        };
        if !gpu.timed() {
            eprintln!("skipped: {} has no timestamps", gpu.adapter);
            return;
        }
        let (scene, assets, camera) = known_scene();
        let (w, h) = (640u32, 360u32);
        gpu.set_scene(&scene);
        gpu.set_sky(None);
        let mut times = Vec::new();
        for scale in [1.0, 0.5, 1.0] {
            gpu.render_scale = scale;
            let texture = gpu.offscreen(w, h);
            let view = texture.create_view(&Default::default());
            let target = Target { view: &view, size: (w, h), frame: [0, 0, w, h], scale: 1 };
            known_frame(&mut gpu, &target, &assets, &scene, &camera);
            gpu.finish();
            times.extend(gpu.gpu_times());
        }
        // A frame's times are resolved by the look after it is done (P346), so the last come in late.
        for _ in 0..2 {
            gpu.finish();
            times.extend(gpu.gpu_times());
        }
        eprintln!("{}: {times:?}", gpu.adapter);
        assert_eq!(times.iter().map(|t| t.1).collect::<Vec<_>>(), [1.0, 0.5, 1.0]);
        assert!(times.iter().all(|t| t.0 > std::time::Duration::ZERO && t.0 < std::time::Duration::from_secs(1)));
    }

    /// F96: where the adapter has timestamps, the sun maps come back timed apart from the views, each
    /// quality's (Low's several maps put passes between the first and the last, which write none).
    #[test]
    fn the_gpu_times_the_sun_maps_apart() {
        let mut gpu = match Renderer::headless() {
            Ok(r) => r,
            Err(e) => {
                eprintln!("skipped: {e}");
                return;
            }
        };
        if !gpu.timed() {
            eprintln!("skipped: {} has no timestamps", gpu.adapter);
            return;
        }
        let (mut scene, assets, camera) = known_scene();
        let board = scene.models.remove(0);
        scene.models.clear();
        let at = M4::placement(board.pos, board.look, board.up);
        let (w, h) = (64u32, 48u32);
        let mut light = Lighting::of(&scene);
        light.sun = v3(0.3, -0.8, 0.4);
        gpu.set_scene(&scene);
        gpu.set_sky(None);
        let texture = gpu.offscreen(w, h);
        let view = texture.create_view(&Default::default());
        let target = Target { view: &view, size: (w, h), frame: [0, 0, w, h], scale: 1 };
        let mut shadows = Vec::new();
        for quality in [crate::shadow::ShadowQuality::Original, crate::shadow::ShadowQuality::Low, crate::shadow::ShadowQuality::High] {
            gpu.set_shadows(crate::shadow::Shadows::On, quality);
            let actors = [Actor { model: "board", at, pose: None, lod_from: None, alpha: 1.0, casts: true }];
            let views = [View { rect: [0, 0, w, h], camera: &camera, actors: &actors }];
            gpu.render(&target, &assets, &Scene3 { views: &views, poses: &[], overlay: &[], sprites: &[], light: &light });
            gpu.finish();
            gpu.gpu_times();
        }
        for _ in 0..3 {
            gpu.finish();
            gpu.gpu_times();
            shadows.extend(gpu.gpu_shadow_times());
        }
        eprintln!("{}: {shadows:?}", gpu.adapter);
        assert_eq!(shadows.len(), 3, "{shadows:?}");
        assert!(shadows.iter().all(|t| *t > std::time::Duration::ZERO && *t < std::time::Duration::from_secs(1)));
    }

    #[test]
    fn a_frame_at_half_scale_looks_like_the_full_frame() {
        let mut gpu = match Renderer::headless() {
            Ok(r) => r,
            Err(e) => {
                eprintln!("skipped: {e}");
                return;
            }
        };
        let (scene, assets, camera) = known_scene();
        let (w, h) = (640u32, 360u32);
        gpu.set_scene(&scene);
        gpu.set_sky(None);
        let shot = |gpu: &mut Renderer, scale: f32| {
            gpu.render_scale = scale;
            let texture = gpu.offscreen(w, h);
            let view = texture.create_view(&Default::default());
            let target = Target { view: &view, size: (w, h), frame: [0, 0, w, h], scale: 1 };
            known_frame(gpu, &target, &assets, &scene, &camera);
            gpu.read(&texture)
        };
        let full = shot(&mut gpu, 1.0);
        let half = shot(&mut gpu, 0.5);
        let (mut sum, mut off, mut changed) = (0u64, 0, 0);
        for (a, b) in full.chunks_exact(3).zip(half.chunks_exact(3)) {
            let d = a.iter().zip(b).map(|(&a, &b)| (a as i32 - b as i32).abs()).max().unwrap_or(0);
            sum += d as u64;
            off += (d > 40) as usize;
            changed += (d > 0) as usize;
        }
        let n = (w * h) as f64;
        let (mean, share) = (sum as f64 / n, off as f64 / n);
        eprintln!("half scale: mean {mean:.2}, {:.3}% over 40, {:.1}% changed", share * 100.0, changed as f64 / n * 100.0);
        if let Ok(dir) = std::env::var("GPU_TEST_PNG") {
            let _ = crate::png::write_rgb(&std::path::Path::new(&dir).join("full.png"), w as usize, h as usize, &full);
            let _ = crate::png::write_rgb(&std::path::Path::new(&dir).join("half.png"), w as usize, h as usize, &half);
        }
        // The stretch did happen: edges in the scene are softer.
        assert!(changed > 100, "the half-scale frame is the full one, pixel for pixel");
        // Only along the scene's edges does a pixel part by much; the flat colours, the fog and the
        // HUD, drawn at full size either way, agree.
        assert!(mean < 1.0, "mean difference {mean:.2}");
        assert!(share < 0.01, "{:.2}% of pixels differ by more than 40", share * 100.0);
    }

    /// No array texture is one wgpu's GL backend takes for a plain 2D texture or a cube map (P48:
    /// the sky's six square faces were a cube there, and sampled black on WebGL2).
    #[test]
    fn array_textures_stay_arrays_on_gl() {
        assert_eq!(array_layers(0, 4, 4), 2);
        assert_eq!(array_layers(1, 4, 8), 2);
        assert_eq!(array_layers(6, 512, 512), 7, "six square layers are a cube");
        assert_eq!(array_layers(12, 64, 64), 13);
        assert_eq!(array_layers(6, 512, 256), 6, "not square: no cube");
        assert_eq!(array_layers(5, 64, 64), 5);
    }

    /// Every shader, written out as the GLSL ES 3.00 wgpu's WebGL2 backend hands the browser (P48):
    /// WebGL2 has no storage buffers, no compute and no textures read without a sampler in GLSL's
    /// sense, and a shader that needs any of them fails to translate here. The ground's is written
    /// with every paint layer WebGL2 can sample beside the light map, and every blend a pass can ask.
    #[test]
    fn every_shader_translates_for_webgl2() {
        use naga::back::glsl;
        let layer = || Texture { width: 1, height: 1, rgba: vec![0; 4] };
        let max = wgpu::Limits::downlevel_webgl2_defaults().max_sampled_textures_per_shader_stage as usize;
        // Every layer but the light map's and the sun's shadow maps' (V108).
        let passes = (0..max - 2)
            .map(|i| crate::splat::Pass {
                texture: i,
                scale: [0.5, 0.25],
                angle: 0.3,
                turn: 0.3f32.sin_cos(),
                reads: (true, true),
                mip: None,
                rgba: [128.0; 4],
                blend: [None, Some([0, 1, 0, 1]), Some([1, 2, 1, 0]), Some([2, 0, 2, 2])][i % 4],
                fixed: 64.0,
            })
            .collect();
        let shadow = crate::splat::Shadow { tiles: vec![layer()], across: 1, x0: -10.0, x1: 10.0, z0: -10.0, z1: 10.0 };
        let paint = Splat { textures: (0..max - 2).map(|_| layer()).collect(), passes, shadow: Some(shadow), meshes: None };
        let pages = Pages {
            pages: vec![layer()],
            across: 1,
            along: 1,
            page_of: vec![Some(0)],
            spacing: 1.0,
            detail: Some(layer()),
            detail_repeat: 8.0,
        };
        let shaders = [
            ("mesh", mesh_wgsl()),
            ("sky", SKY_WGSL.to_string()),
            ("place", PLACE_WGSL.to_string()),
            ("sprite", sprite::SPRITE_WGSL.to_string()),
            ("glow", format!("{VIEW_WGSL}{}", glows::GLOW_WGSL)),
            ("sprites", format!("{VIEW_WGSL}{}", sprites::SPRITE_WGSL)),
            ("upscale", scale::UPSCALE_WGSL.to_string()),
            ("ground, painted", faded_ground(ground_wgsl(Some(&paint), [200.0, 180.0, 150.0]))),
            ("ground, bare", faded_ground(ground_wgsl(None, [200.0, 180.0, 150.0]))),
            // With the roads and ruts (V67), whose two targets take two layers' places.
            ("ground, meshed", {
                let pass = paint.passes[1].clone();
                let flat = crate::ground_mesh::Flat::new([[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]], [[0.0; 2]; 3], [[128.0; 4]; 3], pass);
                let meshed = Splat {
                    textures: (0..max - 4).map(|_| layer()).collect(),
                    passes: paint.passes[..max - 4].to_vec(),
                    shadow: Some(crate::splat::Shadow { tiles: vec![layer()], across: 1, x0: -10.0, x1: 10.0, z0: -10.0, z1: 10.0 }),
                    meshes: crate::ground_mesh::GroundMeshes::of(vec![layer()], vec![flat]),
                };
                faded_ground(ground_wgsl(Some(&meshed), [200.0, 180.0, 150.0]))
            }),
            ("ground meshes", ground_mesh::DRAW_WGSL.to_string()),
            ("ground, pages", faded_ground(ground_pages_wgsl(&pages, [200.0, 180.0, 150.0], true))),
            // Wrapped on x (MD51), so the shader reads each map's nearest copy across the seam.
            ("ground, world", {
                let world = WorldPaint {
                    regions: crate::terrain::Regions { owned: vec![[0.0, 0.0, 16.0, 16.0], [40.0, 0.0, 56.0, 16.0]], period: [72.0, 0.0] },
                    tiles: vec![
                        crate::terrain::PaintTile { at: [0.0, 0.0], pages: Some(pages.clone()), sharp: None },
                        crate::terrain::PaintTile { at: [40.0, 0.0], pages: None, sharp: None },
                    ],
                    dirt: [200.0, 180.0, 150.0],
                    far: Default::default(),
                };
                faded_ground(ground_world_wgsl(&world, &world.pack(256, 2048)))
            }),
            // Two page sizes, so two page arrays (MD31): a disc map's baked pages and a mod map's.
            ("ground, world of two page sizes", {
                let small = Pages { pages: vec![Texture { width: 128, height: 128, rgba: vec![255; 128 * 128 * 4] }], ..pages.clone() };
                let world = WorldPaint {
                    regions: crate::terrain::Regions { owned: vec![[0.0, 0.0, 16.0, 16.0], [40.0, 0.0, 56.0, 16.0]], period: [0.0; 2] },
                    tiles: vec![
                        crate::terrain::PaintTile { at: [0.0, 0.0], pages: Some(small), sharp: None },
                        crate::terrain::PaintTile { at: [40.0, 0.0], pages: Some(pages.clone()), sharp: None },
                    ],
                    dirt: [200.0, 180.0, 150.0],
                    far: Default::default(),
                };
                let packed = world.pack(256, 2048);
                assert_eq!(world.array_sizes(&packed).len(), 2, "{packed:?}");
                faded_ground(ground_world_wgsl(&world, &packed))
            }),
            // A disc map's sharp splat with its roads and ruts laid over it (V115).
            ("ground, world with roads", {
                let pass = paint.passes[1].clone();
                let flat = crate::ground_mesh::Flat::new([[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]], [[0.0; 2]; 3], [[128.0; 4]; 3], pass.clone());
                let splat = Splat {
                    textures: vec![layer()],
                    passes: vec![crate::splat::Pass { texture: 0, ..pass }],
                    shadow: None,
                    meshes: crate::ground_mesh::GroundMeshes::of(vec![layer()], vec![flat]),
                };
                let sharp = crate::terrain::SharpSplat { splat: std::sync::Arc::new(splat), modulate: vec![layer()] };
                let world = WorldPaint {
                    regions: crate::terrain::Regions { owned: vec![[0.0, 0.0, 16.0, 16.0], [40.0, 0.0, 56.0, 16.0]], period: [0.0; 2] },
                    tiles: vec![
                        crate::terrain::PaintTile { at: [0.0, 0.0], pages: Some(pages.clone()), sharp: Some(sharp.clone()) },
                        crate::terrain::PaintTile { at: [40.0, 0.0], pages: Some(pages.clone()), sharp: Some(sharp) },
                    ],
                    dirt: [200.0, 180.0, 150.0],
                    far: Default::default(),
                };
                let packed = world.pack(256, 2048);
                assert_eq!(world_mesh_tiles(&world, &packed), vec![0, 1]);
                let joined = world_meshes(&world, &packed).unwrap();
                assert_eq!((joined.tris.len(), joined.bounds().1[0] >= 41.0), (2, true));
                let wgsl = faded_ground(ground_world_meshed_wgsl(&world, &packed, true));
                assert_eq!(wgsl.matches("frame = mesh_over(").count(), 2);
                wgsl
            }),
        ];
        let mut written = 0;
        let mut translate = |name: &str, source: &str| -> Result<(), String> {
            let module = naga::front::wgsl::parse_str(source).unwrap_or_else(|e| panic!("{name}: {}", e.emit_to_string(source)));
            let info = naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::empty())
                .validate(&module)
                .unwrap_or_else(|e| panic!("{name}: {}", e.emit_to_string(source)));
            // WebGL2's uniform blocks are bound in whole 16-byte rows: wgpu refuses a pipeline whose
            // uniform is any other size where the adapter lacks BUFFER_BINDINGS_NOT_16_BYTE_ALIGNED,
            // as every WebGL2 one does (the desktop's adapters have it, so only a browser saw it).
            for (_, var) in module.global_variables.iter() {
                if var.space == naga::AddressSpace::Uniform {
                    let size = module.types[var.ty].inner.size(module.to_ctx());
                    if size % 16 != 0 {
                        return Err(format!("{name}: the uniform {:?} is {size} bytes, not a multiple of 16", var.name));
                    }
                }
            }
            let options = glsl::Options {
                version: glsl::Version::Embedded { version: 300, is_webgl: true },
                writer_flags: glsl::WriterFlags::ADJUST_COORDINATE_SPACE | glsl::WriterFlags::FORCE_POINT_SIZE,
                ..Default::default()
            };
            for entry in &module.entry_points {
                assert!(
                    matches!(entry.stage, naga::ShaderStage::Vertex | naga::ShaderStage::Fragment),
                    "{name}: a {:?} shader, which WebGL2 does not have",
                    entry.stage
                );
                let pipeline = glsl::PipelineOptions { shader_stage: entry.stage, entry_point: entry.name.clone(), multiview: None };
                let mut out = String::new();
                glsl::Writer::new(&mut out, &module, &info, &options, &pipeline, Default::default())
                    .and_then(|mut w| w.write())
                    .map_err(|e| format!("{name}, {}: not GLSL ES 3.00: {e}", entry.name))?;
                assert!(out.starts_with("#version 300 es"), "{name}, {}: {}", entry.name, &out[..40.min(out.len())]);
                assert!(!out.contains("buffer "), "{name}, {}: a storage buffer", entry.name);
                written += 1;
            }
            Ok(())
        };
        let refused: Vec<String> = shaders.iter().filter_map(|(name, source)| translate(name, source).err()).collect();
        assert!(refused.is_empty(), "{}", refused.join("\n"));
        // The check bites: a storage buffer, which WebGPU has and WebGL2 does not, is refused.
        let storage = "@group(0) @binding(0) var<storage, read> palette: array<vec4f>;\n\
                       @vertex fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f { return palette[i]; }\n";
        assert!(translate("storage", storage).is_err());
        // And so is a uniform of 24 bytes (the sprites' place had one).
        let ragged = "struct P { a: vec2f, b: vec2f, c: f32 }\n@group(0) @binding(0) var<uniform> p: P;\n\
                      @vertex fn vs() -> @builtin(position) vec4f { return vec4f(p.a, p.b.x, p.c); }\n";
        assert!(translate("ragged", ragged).unwrap_err().contains("24 bytes"));
        // mesh: vs + its fragment entries; sky, place, and the two grounds: one of each at least.
        assert!(written >= 2 * shaders.len(), "only {written} entry points written");
    }

    /// F97: the disc maps' splat runs whole inside the sharp reach, fades over its last
    /// [`SHARP_FADE_FT`], and is gone past it; everywhere by default, nowhere at a reach of 0.
    #[test]
    fn the_splat_fades_out_at_the_sharp_reach() {
        assert_eq!(sharp_mix(10.0, 200.0), 1.0);
        assert_eq!(sharp_mix(200.0 - SHARP_FADE_FT, 200.0), 1.0);
        assert_eq!(sharp_mix(200.0 - SHARP_FADE_FT / 2.0, 200.0), 0.5);
        assert_eq!(sharp_mix(200.0, 200.0), 0.0);
        assert_eq!(sharp_mix(5000.0, 200.0), 0.0);
        assert_eq!(sharp_mix(0.0, 0.0), 0.0);
        assert_eq!(sharp_mix(200_000.0, SHARP_EVERYWHERE), 1.0);
        assert!(sharp_mix_wgsl().contains(&format!("{:?}", SHARP_FADE_FT)));
    }
}

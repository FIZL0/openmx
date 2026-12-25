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
mod uploads;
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
mod big_screen;

// The renderer by area (C49).
mod setup;
use setup::*;
mod props;
use props::*;
mod sky;
use sky::*;
mod ground;
use ground::*;
pub use ground::{GroundVertex, GroundPaint, TrackPaint, track_paint, GroundChunk, GroundPiece, STAND_IN, StandIn};
mod paint;
use paint::*;
pub use paint::{WORLD_LEAN, LEAN_PAGE, LEAN_DETAIL, LEAN_VERTEX_PAGE, ArrayShape, world_paint_arrays, world_mesh_tiles, world_meshes, world_splat_array};
mod ground_wgsl;
use ground_wgsl::*;
pub use ground_wgsl::{SHARP_FADE_FT, SHARP_EVERYWHERE, sharp_mix};
mod wgsl;
use wgsl::*;
mod mips;
use mips::*;
pub use mips::{TEXTURE_CAP, capped_size, page_layer_mips, SOLID_MIPS, mip_keep, Mips};
mod materials;
use materials::*;
mod models;
use models::*;
pub use models::{LAZY_UPLOADS_A_FRAME};
mod give_back;
mod cull;
use cull::*;
pub use cull::{actor_sphere, Cull};
mod views;
use views::*;
mod overlay;
use overlay::*;
pub use overlay::{Patch};

/// The format of the depth buffer.
const DEPTH: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
/// The format an offscreen frame is drawn in: plain bytes, as the rasteriser's are.
pub const OFFSCREEN: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
/// The most a texture is filtered anisotropically (MD31, V83): wgpu's most, and the Texture
/// Filtering setting's top choice.
pub const ANISOTROPY_MAX: u16 = 16;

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

/// Whether an adapter draws on the processor (B167): what a PC with no working graphics driver is
/// given, Windows' Basic Render Driver or Mesa's llvmpipe, at a few pictures a second. By its type, or
/// its name where the driver gives another type.
pub fn draws_on_cpu(kind: wgpu::DeviceType, name: &str) -> bool {
    let name = name.to_lowercase();
    kind == wgpu::DeviceType::Cpu || ["swiftshader", "llvmpipe", "basic render", "software"].iter().any(|s| name.contains(s))
}

/// The renderer: a device, what is on it, and how to draw it.
pub struct Renderer {
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    pub format: wgpu::TextureFormat,
    /// The adapter's name and backend, for a line at start-up.
    pub adapter: String,
    /// Whether that adapter is the processor ([`draws_on_cpu`]), not a graphics card.
    pub on_cpu: bool,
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
    /// The big screens' pictures (F126).
    big_screens: big_screen::BigScreens,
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
    /// How the buffers written again each frame are sent ([`uploads`]).
    uploads: uploads::Uploads,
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
    /// The original's 16-bit frame (F114): the views' copy to the screen dithered with the GS's
    /// 4x4 table and cut to 5 bits a channel, as the original's PSMCT16S frame, grain and banding
    /// with it; about 4 levels darker on average. The overlay stays 8-bit. Off by default.
    pub frame16: bool,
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

fn depth_state(write: bool, compare: wgpu::CompareFunction) -> wgpu::DepthStencilState {
    wgpu::DepthStencilState {
        format: DEPTH,
        depth_write_enabled: Some(write),
        depth_compare: Some(compare),
        stencil: Default::default(),
        bias: Default::default(),
    }
}

/// A matrix as four texels, its rows in order.
fn flat(m: M4) -> [f32; 16] {
    let r = m.0;
    [
        r[0][0], r[0][1], r[0][2], r[0][3], r[1][0], r[1][1], r[1][2], r[1][3], r[2][0], r[2][1], r[2][2], r[2][3],
        r[3][0], r[3][1], r[3][2], r[3][3],
    ]
}

impl Renderer {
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
        let on_cpu = draws_on_cpu(info.device_type, &info.name);
        let uploads = uploads::Uploads::new(uploads::Uploads::slow_copies(on_cpu, info.backend));
        Ok(Renderer {
            device,
            queue,
            format,
            adapter: adapter_name,
            on_cpu,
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
            big_screens: Default::default(),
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
            uploads,
            render_scale: 1.0,
            timer,
            parts_off: PartsOff::default(),
            sharp_reach: SHARP_EVERYWHERE,
            pages_unlit: false,
            display_blend: false,
            frame16: false,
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

    pub fn set_graphics(&mut self, graphics: Graphics) {
        self.graphics = graphics;
    }

    pub fn graphics(&self) -> Graphics {
        self.graphics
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
}

#[cfg(test)]
mod tests;

//! The ground on the GPU: its chunks, pieces, stand-ins, fades and levels of detail.

use super::*;

/// How many pixels a chunk of ground's height may be out by, at the level of detail it is drawn at.
pub(super) const GROUND_PIXELS: f32 = 0.75;

/// The side, in chunks, of a block of the ground that is written as one part ([`Renderer::ground_for`]):
/// a change of level near the rider writes that block's indices again, not the whole piece's (V65: a
/// national's piece, rewritten whole, was over a million indices a frame).
pub(super) const GROUND_BLOCK: u32 = 8;
/// Where a wrapped world's copies' ground views start among a ground's views (MD43): past any real
/// view's.
pub(super) const COPY_GROUND: usize = 16;

/// A vertex of the ground: where it is in the world, and the stored normal.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Debug, Default, PartialEq)]
pub struct GroundVertex {
    pub pos: [f32; 3],
    pub normal: [f32; 3],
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
    pub(super) errors: Vec<Vec<f32>>,
    pub(super) hash: u64,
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

pub(super) struct GpuChunk {
    /// Which page of the vertex buffers holds its corners, and where in it they start.
    pub(super) page: u32,
    pub(super) base: u32,
    pub(super) centre: V3,
    pub(super) radius: f32,
    /// Its height error at each level ([`lod_errors`]).
    pub(super) errors: Vec<f32>,
    /// A chunk with holes: which cells it lacks, and each level stitched each of the sixteen ways
    /// (`level * 16 + coarser sides`), each made the first time it is drawn that way (a world has
    /// thousands of such chunks, and all sixteen of each were most of its memory, MD17).
    pub(super) own: Option<(Vec<bool>, Vec<Option<Vec<u32>>>)>,
    /// The piece of ground it came with ([`Renderer::add_ground_piece`]), and where in that piece.
    pub(super) piece: u32,
    pub(super) at: (u32, u32),
}

impl GpuChunk {
    /// A chunk of `cells` cells whose corners start at `base` in the vertex buffer.
    pub(super) fn of(c: &GroundChunk, errors: Vec<f32>, page: u32, base: u32, piece: u32) -> GpuChunk {
        let own = c.missing.iter().any(|&m| m).then(|| (c.missing.clone(), vec![None; 16 * (lod_levels(c.cells) as usize + 1)]));
        GpuChunk { page, base, centre: c.centre, radius: c.radius, errors, own, piece, at: c.at }
    }
}

pub(super) struct GpuGround {
    /// The chunks' corners, in pages of `per_page` chunks each but the last, which grows: no buffer
    /// can be bigger than the device allows, and a world's ground is (MD17).
    pub(super) pages: Vec<wgpu::Buffer>,
    pub(super) per_page: u32,
    /// How many chunks the pages have room for, and which of those places are free: place `p` is
    /// page `p / per_page`.
    pub(super) capacity: u32,
    pub(super) free: Vec<u32>,
    /// Each piece's chunks as they were handed over, as one number ([`Renderer::ground_piece_hash`]).
    pub(super) hashes: HashMap<u32, u64>,
    pub(super) chunks: Vec<GpuChunk>,
    pub(super) cells: u32,
    /// Each piece's chunks in a quadtree (V65), with where its run of [`GpuGround::chunks`] starts and
    /// how long it is.
    pub(super) trees: std::collections::BTreeMap<u32, (usize, usize, GroundTree)>,
    /// Every level's triangles, stitched each of the sixteen ways: `level * 16 + coarser sides`.
    pub(super) patterns: Vec<Vec<u32>>,
    /// Each view's triangles, as last built, and what they were built from.
    pub(super) views: Vec<GroundView>,
    /// What its bind group is made of, to make it again under another anisotropy (V83), and the
    /// anisotropy it was made with.
    pub(super) layout: wgpu::BindGroupLayout,
    pub(super) shadow: wgpu::TextureView,
    pub(super) textures: Vec<wgpu::TextureView>,
    pub(super) anisotropy: u16,
    pub(super) pipeline: wgpu::RenderPipeline,
    /// [`GpuGround::pipeline`] leaving out the pixels a fading piece does not draw (V92).
    pub(super) fading: wgpu::RenderPipeline,
    pub(super) bind: wgpu::BindGroup,
    /// The roads and ruts a freeride scene paints into the ground (V67).
    pub(super) meshes: Option<ground_mesh::GpuMeshes>,
    /// Without [`GpuGround::meshes`], group 2's empty layout and the empty bind group set there
    /// (P336a): WebKit counts a missing group in a pipeline layout and wants one set for it.
    pub(super) no_meshes: Option<(wgpu::BindGroupLayout, wgpu::BindGroup)>,
    /// The pieces part shown (V92): how much of each is drawn, 0 to 1, and how fast that changes a
    /// second ([`Renderer::show_ground_piece`]). A piece not here is drawn whole.
    pub(super) fades: HashMap<u32, (f32, f32)>,
    /// The world's stand-in (V92, [`Renderer::set_ground_stand_in`]), held as piece [`STAND_IN`].
    pub(super) cover: Option<Cover>,
    /// The shader the pipelines are made of, kept for the stand-in's.
    pub(super) module: wgpu::ShaderModule,
    /// A world's paint held near the riders (P283): its page arrays' pools and leaf image.
    pub(super) paged: Option<PagedPaint>,
}

/// The piece number the world's stand-in is held as (V92, [`Renderer::set_ground_stand_in`]).
pub const STAND_IN: u32 = u32::MAX;

/// The share of a prop's pixels drawn `d` feet from the eye under a fade `[far, band]` (V92).
pub(super) fn faded_by(fade: Option<[f32; 2]>, d: f32) -> f32 {
    match fade {
        Some([far, band]) if band > 0.0 => ((far - d) / band).clamp(0.0, 1.0),
        Some([far, _]) => if d < far { 1.0 } else { 0.0 },
        None => 1.0,
    }
}

/// How many steps a piece part shown is drawn in: each step another share of an 8x8 screen pattern's
/// pixels ([`faded_ground`]), the stand-in drawing the rest.
pub(super) const FADE_STEPS: u32 = 64;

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
pub(super) struct Cover {
    pub(super) bind: wgpu::BindGroup,
    pub(super) pipeline: wgpu::RenderPipeline,
    /// Each piece's draw, in places of the pattern, by its slot, and the texture they are read from.
    pub(super) levels: wgpu::Texture,
    pub(super) shown: Vec<u8>,
    /// Each piece's slot in the pieces' textures, by piece number.
    pub(super) slots: HashMap<u32, u32>,
    /// Pieces whose draw is to be written again before the next frame.
    pub(super) dirty: HashSet<u32>,
}

/// How many slots a row of the stand-in's piece textures holds (V93); a texel's list of pieces is
/// read the same, [`COVER_ROW`] entries a row.
pub(super) const COVER_ROW: u32 = 256;

/// How much of a piece shown `shown` draws, in screen pattern places: none, all, or a step between.
pub(super) fn fade_level(shown: f32) -> u32 {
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
    pub(super) fn group2<'a>(meshes: &'a Option<ground_mesh::GpuMeshes>, no_meshes: &'a Option<(wgpu::BindGroupLayout, wgpu::BindGroup)>) -> &'a wgpu::BindGroupLayout {
        match (meshes, no_meshes) {
            (Some(m), _) => &m.layout,
            (None, Some((layout, _))) => layout,
            (None, None) => unreachable!("a ground has meshes or the empty group"),
        }
    }

    /// How much of piece `piece` is drawn, 0 to 1 (V92): a piece not held, none.
    pub(super) fn shown(&self, piece: u32) -> f32 {
        if !self.hashes.contains_key(&piece) {
            return 0.0;
        }
        self.fades.get(&piece).map_or(1.0, |f| f.0)
    }

    /// The instance a piece's draw is made with (V92), which its shader reads as how it is shown: 0
    /// for whole, `1..FADE_STEPS` for its share of the screen pattern.
    pub(super) fn fade_instance(&self, piece: u32) -> u32 {
        match fade_level(self.shown(piece)) {
            FADE_STEPS => 0,
            k => k,
        }
    }

    /// Piece `piece`'s draw changed: its stand-in's texels are written again.
    pub(super) fn changed(&mut self, piece: u32) {
        if let Some(c) = &mut self.cover {
            c.dirty.insert(piece);
        }
    }

    /// Write the draw of the pieces whose draw changed (V92): each piece's own level, which the
    /// stand-in's shader reads over the piece's rectangle (V93).
    pub(super) fn write_cover(&mut self, queue: &wgpu::Queue) {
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
    pub(super) fn forget(&mut self, piece: u32) {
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
    pub(super) fn regrid(&mut self) {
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
pub(super) fn chunks_hash(chunks: &[GroundChunk]) -> u64 {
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
pub(super) fn ground_vertex_buffer(device: &wgpu::Device, cells: u32, chunks: u32) -> wgpu::Buffer {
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
pub(super) struct GroundView {
    /// Its parts by piece and block ([`Renderer::ground_for`]).
    pub(super) parts: std::collections::BTreeMap<(u32, u64), GroundPart>,
    /// How many frames it has been drawn: what its parts were last picked in.
    pub(super) frame: u64,
    pub(super) count: u32,
    /// The indices of the part being built, and the picks of the piece being chosen.
    pub(super) indices: Vec<u32>,
    pub(super) picks: Vec<Pick>,
}

/// A block's part of a view's ground (MD28, V65): what it drew last frame, kept until what the view
/// picks there changes, or the piece goes.
pub(super) struct GroundPart {
    pub(super) buffer: wgpu::Buffer,
    pub(super) capacity: u64,
    /// What its piece's tree picked for it ([`GroundTree::select`]); `None` till it is built, and
    /// again when the piece's chunks change.
    pub(super) key: Option<Vec<Pick>>,
    pub(super) count: u32,
    /// The indices' runs a page at a time: the page, its first index and how many.
    pub(super) runs: Vec<(u32, u32, u32)>,
    /// The view's frame it was last picked in.
    pub(super) frame: u64,
}

/// A four-bit mask of a chunk's coarser sides as [`lod_indices`] wants them.
pub(super) fn sides(mask: usize) -> [bool; 4] {
    [mask & 1 != 0, mask & 2 != 0, mask & 4 != 0, mask & 8 != 0]
}

impl Renderer {
    /// The ground's bind group: its textures under the textured sampler (V83: a splat's layers, a
    /// map's terrain pages, MD31 the first filtered anisotropically) and the shadow; the roads' and
    /// ruts' targets are group 2's (V89).
    pub(super) fn ground_bind(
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
        // B117b: the ground's own near detail map, one more after the layers (a lone track's only).
        let near = paint.and_then(|p| p.near.as_ref()).filter(|_| pages.is_none() && world.is_none());
        // The light map and the sun's shadow maps (V108) besides.
        if layers.len() + usize::from(near.is_some()) + 2 + if meshes.is_some() { 2 } else { 0 } > max {
            return Err(format!(
                "the ground's paint has {} textures and this device samples {max} at once",
                layers.len() + usize::from(near.is_some())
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
        for i in 0..layers.len() + usize::from(near.is_some()) {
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
        if let Some(n) = near {
            views.push(upload_near_detail(&self.device, &self.queue, n));
        }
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

    pub(super) fn put_ground_piece(&mut self, piece: u32, made: GroundPiece, fresh: bool) -> Result<(), String> {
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

    /// View `v`'s ground for this frame: what each piece's quadtree picks from this view's camera
    /// ([`GroundTree::select`]: culled and coarsened a branch at a time, balanced and stitched), and
    /// the chunks picked written into the view's own index buffers, a part for each block of
    /// [`GROUND_BLOCK`] chunks a side and one for each bigger node drawn whole — a part only when its
    /// picks changed since its last frame. How many indices it holds.
    pub(super) fn ground_for(&mut self, v: usize, cull: &Cull, focal: f32, drawn: &mut Drawn) -> u32 {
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
                    self.uploads.write(&self.queue, &part.buffer, bytemuck::cast_slice(indices));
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
}

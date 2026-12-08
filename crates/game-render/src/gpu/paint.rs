//! The ground's paint on the GPU: splat layers, pages, a world's paged arrays and the light map.

use super::*;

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

pub(super) fn world_lean() -> bool {
    WORLD_LEAN.load(std::sync::atomic::Ordering::Relaxed)
}

/// A world's page arrays as pools (P283, [`crate::terrain::FarPaint`]): each map held takes a run
/// of layers in its page size's array, its baked pages then its modulate pages, and its leaves in
/// the leaf image say which; a map not held reads its far pages from the far atlas.
pub(super) struct PagedPaint {
    /// Each page array and its layers' size and mip levels, by [`Packed::array`].
    pub(super) arrays: Vec<(wgpu::Texture, (u32, u32), u32)>,
    /// Each array's free runs of layers, `(first, count)`, in order.
    pub(super) free: Vec<Vec<(u32, u32)>>,
    /// Each array's layers.
    pub(super) capacity: Vec<u32>,
    pub(super) leaves: wgpu::Texture,
    /// Each map of the world, by its index.
    pub(super) tiles: Vec<Option<PagedTile>>,
    /// F99: each array made again at resume ([`Renderer::take_back_ground_paint`]), the layers the
    /// ground's draws use of it so far; empty once every array is used whole. The first draw through
    /// a fresh array's layers costs ~0.02 ms of CPU a layer (R72: ~23 ms for 1153), so the ground's
    /// view of it grows by [`WARM_LAYERS`] a frame, and a map past those layers stays on its far
    /// pages till they reach it.
    pub(super) warm: Vec<u32>,
}

pub(super) struct PagedTile {
    pub(super) array: u32,
    /// Its layers: pages, and modulate pages after them.
    pub(super) layers: u32,
    /// Its leaves: across, along, the leaf image row they start on, and each leaf's page.
    pub(super) across: u32,
    pub(super) along: u32,
    pub(super) row: u32,
    pub(super) page_of: Vec<Option<u16>>,
    /// Its first far page in the far atlas, if it has far pages.
    pub(super) far: Option<u32>,
    /// The first of the layers it holds, and whether its leaves read them yet.
    pub(super) held: Option<u32>,
    pub(super) shown: bool,
}

impl PagedPaint {
    /// Room for map `tile`'s layers: the first free run that fits, its first layer.
    pub(super) fn take(&mut self, tile: usize) -> Option<u32> {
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
    pub(super) fn give_back(&mut self, tile: usize) -> bool {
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
    pub(super) fn leaf_texels(t: &PagedTile, warmed: u32) -> Vec<u8> {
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
    pub(super) fn warmed(&self, k: usize) -> u32 {
        self.warm.get(k).copied().unwrap_or(u32::MAX)
    }

    /// The ground's views ([`GpuGround::textures`]) with each array being warmed seen through its
    /// first [`PagedPaint::warmed`] layers (two at least: wgpu's GL makes one a plain 2D texture).
    pub(super) fn warm_views(&self, textures: &[wgpu::TextureView]) -> Vec<wgpu::TextureView> {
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
    pub(super) fn warm_step(&mut self, queue: &wgpu::Queue, budget: u32) -> bool {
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

    pub(super) fn write_leaves(&self, queue: &wgpu::Queue, tile: usize) {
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

/// A paint layer as the ground's shader reads it (B114, [`Splat::gs_layer`]): the GS's own alpha,
/// with the disc's own levels and plain box halvings past them, the chain the CPU's paint reads
/// (B116). They lift free06's GPU paint about 6% at its road against box levels, and that is right:
/// the GPU reads the layers some levels down, and only the CPU's full-size paint, which
/// `ground_meshes` once measured against, matched the box levels there.
pub(super) fn upload_splat_layer(device: &wgpu::Device, queue: &wgpu::Queue, paint: &Splat, i: usize) -> wgpu::TextureView {
    let (t, levels) = paint.gs_layer(i);
    upload_mips(device, queue, &Mips::of_levels(&t, SOLID_MIPS, Some(&levels)))
}

/// A freeride ground's near detail map (B117b, [`crate::splat::NearDetail`]), mip-mapped from the
/// disc's own levels, every alpha the GS's own.
pub(super) fn upload_near_detail(device: &wgpu::Device, queue: &wgpu::Queue, near: &crate::splat::NearDetail) -> wgpu::TextureView {
    let (t, levels) = near.gs_map();
    upload_mips(device, queue, &Mips::of_levels(&t, SOLID_MIPS, Some(&levels)))
}

/// A ground's pages as one array (mip-mapped), the page each leaf takes as an image a texel a leaf
/// (its number plus one in red, 0 for none), and the detail map, or a clear texel that leaves the
/// pages as they are.
pub(super) fn upload_pages(device: &wgpu::Device, queue: &wgpu::Queue, p: &Pages) -> [wgpu::TextureView; 3] {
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
pub(super) fn upload_array(device: &wgpu::Device, queue: &wgpu::Queue, label: &str, layers: &[&Texture]) -> wgpu::TextureView {
    upload_array_shaped(device, queue, label, layers, array_shape(layers))
}

/// [`upload_array`] as `shape`: a lean world's detail maps ([`world_detail_shape`]) at a mip level
/// of their own size.
pub(super) fn upload_array_shaped(device: &wgpu::Device, queue: &wgpu::Queue, label: &str, layers: &[&Texture], shape: ArrayShape) -> wgpu::TextureView {
    let blank = Texture { width: 1, height: 1, rgba: vec![0; 4] };
    let first = layers.first().copied().unwrap_or(&blank);
    upload_array_of(device, queue, label, shape, |layer, size| page_layer_mips(layers.get(layer).copied().unwrap_or(first), size))
}

/// A world's disc maps' splat layers as one array (MD35), each with the disc's own mip levels, as
/// the CPU's paint reads them (B116, [`splat_layer_mips`]): `layers` as [`world_splat_gs_layers`]
/// gives them.
pub(super) fn upload_splat_array(device: &wgpu::Device, queue: &wgpu::Queue, label: &str, layers: &[(Texture, Vec<Texture>)]) -> wgpu::TextureView {
    let shape = array_shape(&layers.iter().map(|l| &l.0).collect::<Vec<_>>());
    upload_array_of(device, queue, label, shape, |layer, size| {
        let (t, levels) = &layers[layer.min(layers.len() - 1)];
        splat_layer_mips(t, levels, size)
    })
}

/// An array texture of `shape`, layer `k`'s mip levels `levels(k, (width, height))`, each layer past
/// the used ones a copy of one.
fn upload_array_of(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    label: &str,
    shape: ArrayShape,
    layer_levels: impl Fn(usize, (u32, u32)) -> Vec<(u32, u32, Vec<u8>)>,
) -> wgpu::TextureView {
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
        for (level, (lw, lh, px)) in layer_levels(layer, (w, h)).iter().enumerate().take(levels as usize) {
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
pub(super) fn array_layers(n: u32, width: u32, height: u32) -> u32 {
    let n = n.max(2);
    match width == height && n % 6 == 0 {
        true => n + 1,
        false => n,
    }
}

pub(super) fn array_shape(layers: &[&Texture]) -> ArrayShape {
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
pub(super) fn world_page_shape(a: ArrayShape) -> ArrayShape {
    lean_shape(a, LEAN_PAGE)
}

/// The detail array's shape, its layers no bigger than [`LEAN_DETAIL`] in a lean world (P301a).
pub(super) fn world_detail_shape(a: ArrayShape) -> ArrayShape {
    lean_shape(a, LEAN_DETAIL)
}

pub(super) fn lean_shape(a: ArrayShape, cap: u32) -> ArrayShape {
    if !world_lean() {
        return a;
    }
    let (width, height) = capped_size((a.width, a.height), cap);
    ArrayShape { width, height, layers: array_layers(a.layers, width, height), mips: 32 - width.max(height).leading_zeros() }
}

/// The pages of a world's maps (MD31) as [`upload_world_paged`] lays them out: the layers of each
/// page array ([`Packed::array`]), in order, a map's pages from its [`Packed::first_page`] on.
pub(super) fn world_page_layers<'a>(w: &'a WorldPaint, packed: &[Option<Packed>]) -> Vec<Vec<&'a Texture>> {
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
/// it: a splat pass reads layer `first + Pass::texture`, and the map's near detail (F115) the layer
/// after its last, `first + textures.len()`.
pub(super) fn world_splat_layers<'a>(w: &'a WorldPaint, packed: &[Option<Packed>]) -> (Vec<&'a Texture>, Vec<Option<u32>>) {
    let mut layers = Vec::new();
    let firsts = w
        .tiles
        .iter()
        .zip(packed)
        .map(|(t, at)| {
            let sharp = t.sharp().filter(|_| at.is_some())?;
            let first = layers.len() as u32;
            layers.extend(sharp.splat.textures.iter());
            // F115: its near detail map (B117b), the layer after its own.
            layers.extend(sharp.splat.near.as_ref().map(|n| &n.texture));
            Some(first)
        })
        .collect();
    (layers, firsts)
}

/// [`world_splat_layers`] as the GPU uploads them (B116): each [`Splat::gs_layer`], the GS's own
/// alpha and the disc's own smaller levels, in the same order.
pub fn world_splat_gs_layers(w: &WorldPaint, packed: &[Option<Packed>]) -> Vec<(Texture, Vec<Texture>)> {
    w.tiles
        .iter()
        .zip(packed)
        .filter_map(|(t, at)| t.sharp().filter(|_| at.is_some()))
        .flat_map(|sharp| (0..sharp.splat.textures.len()).map(|i| sharp.splat.gs_layer(i)).chain(sharp.splat.near.as_ref().map(|n| n.gs_map())))
        .collect()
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
pub(super) fn world_textures(w: &WorldPaint, packed: &[Option<Packed>]) -> usize {
    3 + w.array_sizes(packed).len().max(1) + usize::from(world_splat_array(w, packed).is_some()) + 1
}

/// The binding of a world's far atlas (P283): after its splat layers, or its last page array.
pub(super) fn far_binding(w: &WorldPaint, packed: &[Option<Packed>]) -> u32 {
    splat_binding(w, packed) + u32::from(world_splat_array(w, packed).is_some())
}

/// Every map's far pages ([`crate::terrain::FarPaint`]) as one picture, [`crate::terrain::FAR_PAGE`]
/// pixels a page, this many pages across (and as many down at most).
pub(super) fn far_atlas_cols(w: &WorldPaint) -> u32 {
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
pub(super) fn upload_world_paged(device: &wgpu::Device, queue: &wgpu::Queue, w: &WorldPaint, packed: &[Option<Packed>], pool: &[u32]) -> (Vec<wgpu::TextureView>, PagedPaint) {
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
    // B114: the GS's own alpha, as `splat_passes_wgsl` reads it; B116: and the disc's own levels.
    let splats = world_splat_gs_layers(w, packed);
    let splats = (!splats.is_empty()).then(|| upload_splat_array(device, queue, "world splat layers", &splats));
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
pub(super) fn paged_array(device: &wgpu::Device, (pw, ph): (u32, u32), layers: u32, mips: u32) -> (wgpu::Texture, wgpu::TextureView) {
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
pub(super) fn upload_shadow(device: &wgpu::Device, queue: &wgpu::Queue, s: &crate::splat::Shadow) -> wgpu::TextureView {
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

impl Renderer {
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

    /// F99: of each paint page array [`Renderer::take_back_ground_paint`] made again and the ground's
    /// draws have not used whole yet, the layers they use so far and its layers; empty when none.
    pub fn ground_paint_warming(&self) -> Vec<(u32, u32)> {
        let Some(p) = self.ground.as_ref().and_then(|g| g.paged.as_ref()) else { return Vec::new() };
        p.warm.iter().zip(&p.arrays).map(|(&n, a)| (n, a.0.depth_or_array_layers())).filter(|&(n, l)| n < l).collect()
    }

    /// After a frame whose views drew the ground: its view of the arrays being warmed grows by
    /// [`WARM_LAYERS`] for the next (F99).
    pub(super) fn warm_ground_paint(&mut self) {
        let Some(g) = &mut self.ground else { return };
        let Some(p) = g.paged.as_mut().filter(|p| !p.warm.is_empty()) else { return };
        p.warm_step(&self.queue, WARM_LAYERS);
        let views = p.warm_views(&g.textures);
        let g = self.ground.as_ref().expect("just read");
        let bind = self.ground_bind(&g.layout, &g.shadow, &views);
        self.ground.as_mut().expect("just read").bind = bind;
    }
}

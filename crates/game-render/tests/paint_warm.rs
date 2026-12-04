//! F99: the first frame back from the iPhone's background paid ~23 ms of CPU in its submit, the
//! ground's first draw through the paint's page array made again at resume (R72: ~0.02 ms a layer,
//! 1153 layers, paid once per layer the first time a draw uses it).
//!
//! Now `take_back_ground_paint` gives the ground a view of the array's first `WARM_LAYERS` layers,
//! and each frame that draws the ground grows it by as many again, till the array is used whole. A
//! map whose layers lie past the view keeps reading its far pages till the view reaches it.
//!
//! What is proved, on the GPU: a world of three maps of 48 layers each (one 144-layer array) gives
//! back its paint and takes it back; the arrays then warm over three frames (64, 128, 144 layers,
//! then none); the map past the first 64 layers is drawn on its far pages the first frame back and
//! on its own the next, the frame from before to the byte. Skips without an adapter.

use game_render::gpu::{GroundChunk, GroundPaint, GroundPiece, GroundVertex, Renderer, Scene3, Target, View, WARM_LAYERS};
use game_render::mat::v3;
use game_render::pst::Texture;
use game_render::terrain::{PaintTile, Pages, Regions, WorldPaint};
use game_render::world::{Assets, Camera, Lighting};

const SPACING: f32 = 9.0;
/// A map's side: four leaves across of sixteen samples.
const SIDE: f32 = 64.0 * SPACING;
/// Each map's leaves, each on a page of its own: its layers.
const LEAVES: u32 = 48;
const DIRT: [f32; 3] = [150.0, 118.0, 86.0];

/// Where map `i` sits: in a row along x, far enough apart that one is seen at a time.
fn at(i: usize) -> [f32; 2] {
    [i as f32 * 2048.0, 0.0]
}

/// A disc map's ground as a world bakes it: 128-pixel pages, every leaf on a page of its own, each a
/// checker in a colour of the map's.
fn pages(map: usize) -> Pages {
    let (across, along) = (4usize, LEAVES as usize / 4);
    let page = |n: usize| {
        let c = [(40 + map * 70) as u8, (200 - n * 3) as u8, (60 + n * 4) as u8, 255];
        let rgba = (0..128 * 128).flat_map(|i| if (i % 128 / 4 + i / 128 / 4) % 2 == 0 { c } else { [20, 20, 20, 255] }).collect();
        Texture { width: 128, height: 128, rgba }
    };
    Pages {
        pages: (0..across * along).map(page).collect(),
        across: across as u32,
        along: along as u32,
        page_of: (0..across * along).map(|n| Some(n as u16)).collect(),
        spacing: SPACING,
        detail: None,
        detail_repeat: SPACING * 8.0,
    }
}

fn world() -> WorldPaint {
    let side = [SIDE, SIDE * (LEAVES / 4) as f32 / 4.0];
    WorldPaint {
        regions: Regions { owned: (0..3).map(|i| [at(i)[0], at(i)[1], at(i)[0] + side[0], at(i)[1] + side[1]]).collect(), period: [0.0; 2] },
        tiles: (0..3).map(|i| PaintTile { at: at(i), pages: Some(pages(i)), sharp: None }).collect(),
        dirt: DIRT,
        far: Default::default(),
    }
}

/// A flat chunk of 64 cells at `at`.
fn chunk(at: [f32; 2]) -> GroundChunk {
    let cells = 64;
    let vertices = (0..=cells)
        .flat_map(|j| (0..=cells).map(move |i| (i, j)))
        .map(|(i, j)| GroundVertex { pos: [at[0] + i as f32 * SPACING, 40.0, at[1] + j as f32 * SPACING], normal: [0.0, 1.0, 0.0] })
        .collect();
    GroundChunk { vertices, cells, at: (0, 0), missing: Vec::new(), centre: v3(at[0] + SIDE / 2.0, 40.0, at[1] + SIDE / 2.0), radius: SIDE }
}

/// One frame of map `i`, looking down on it.
fn frame(gpu: &mut Renderer, i: usize) -> Vec<u8> {
    let scene = game_render::scene::Scene::parse("[Fog]\nColorRGB=61,68,76\nMinimumFogDistance=5000.00\nMaximumFogDistance=9000.00\n");
    let light = Lighting::of(&scene);
    gpu.set_scene(&scene);
    gpu.set_sky(None);
    let a = at(i);
    let camera = Camera { eye: v3(a[0] + 288.0, 140.0, a[1] + 60.0), at: v3(a[0] + 288.0, 40.0, a[1] + 200.0), fov: 1.0, near: 0.5, far: 2000.0, up: None };
    let (w, h) = (160u32, 90u32);
    let texture = gpu.offscreen(w, h);
    let view = texture.create_view(&Default::default());
    let views = [View { rect: [0, 0, w, h], camera: &camera, actors: &[] }];
    gpu.render(
        &Target { view: &view, size: (w, h), frame: [0, 0, w, h], scale: 1 },
        &Assets::default(),
        &Scene3 { views: &views, poses: &[], overlay: &[], sprites: &[], light: &light },
    );
    gpu.read(&texture)
}

/// Each map's pages written into its run of its array, as the paint stream does.
fn write_maps(gpu: &mut Renderer, w: &WorldPaint) {
    for (i, t) in w.tiles.iter().enumerate() {
        let size = gpu.world_paint_layer_size(i).expect("a paged map");
        assert!(gpu.world_paint_take(i), "room for map {i}");
        for (k, page) in t.pages.as_ref().unwrap().pages.iter().enumerate() {
            gpu.world_paint_write(i, k as u32, &game_render::gpu::page_layer_mips(page, size));
        }
        gpu.world_paint_show(i);
    }
}

/// Each map's piece, as the ground stream hands them over, shown at once.
fn add_pieces(gpu: &mut Renderer) {
    for i in 0..3 {
        gpu.add_ground_piece_of(i as u32 + 1, GroundPiece::of(vec![chunk(at(i))])).expect("a map's piece");
        gpu.show_ground_piece(i as u32 + 1, 0.0);
    }
}

fn differ(a: &[u8], b: &[u8]) -> usize {
    a.chunks_exact(3).zip(b.chunks_exact(3)).filter(|(a, b)| a != b).count()
}

#[test]
fn the_paint_arrays_made_again_are_first_drawn_a_few_layers_a_frame() {
    let mut gpu = match Renderer::headless() {
        Ok(r) => r,
        Err(e) => {
            eprintln!("skipped: {e}");
            return;
        }
    };
    let w = world();
    gpu.set_ground_streamed(64, GroundPaint::World(&w), DIRT, 40000.0).expect("the world");
    add_pieces(&mut gpu);
    let (used, shown) = gpu.world_paint_pool().expect("a world");
    assert_eq!((used.clone(), shown), (vec![(3 * LEAVES, 3 * LEAVES)], 3), "one array, every map held and shown");
    assert!(gpu.ground_paint_warming().is_empty(), "a world's first load warms nothing");
    let before = frame(&mut gpu, 1);

    gpu.give_back_ground();
    frame(&mut gpu, 1);
    assert!(gpu.ground_paint_warming().is_empty(), "nothing warms while given back");

    assert!(gpu.take_back_ground_paint());
    // A frame that draws no ground uses no layers, so the view does not grow.
    frame(&mut gpu, 1);
    add_pieces(&mut gpu);
    let layers = gpu.ground_paint_warming().first().map(|w| w.1).expect("the array warms");
    assert!(layers >= 3 * LEAVES, "{layers} layers");
    assert_eq!(gpu.ground_paint_warming(), vec![(WARM_LAYERS, layers)]);
    write_maps(&mut gpu, &w);
    // Map 1's layers, 48 to 96, reach past the first 64: it reads its far pages yet.
    assert_eq!(gpu.world_paint_pool().expect("a world").1, 3, "every map held and shown, the leaves waiting");
    let first = frame(&mut gpu, 1);
    assert!(differ(&before, &first) > 1000, "{} differ: map 1 drawn on its own pages before the view reached them", differ(&before, &first));
    let mut warming = vec![gpu.ground_paint_warming()];
    let second = frame(&mut gpu, 1);
    assert_eq!(differ(&before, &second), 0, "map 1 back on its own pages once the view reached them");
    for _ in 0..4 {
        warming.push(gpu.ground_paint_warming());
        frame(&mut gpu, 1);
    }
    eprintln!("warming after each frame: {warming:?}");
    let want = |n: u32| if n < layers { vec![(n, layers)] } else { vec![] };
    assert_eq!(warming[0], want(2 * WARM_LAYERS));
    assert_eq!(warming[1], want(3 * WARM_LAYERS));
    assert!(warming.last().unwrap().is_empty(), "the array used whole: {warming:?}");
    // And map 2, the last, on its own pages: unlike the first frame of a second give-back.
    let all = frame(&mut gpu, 2);
    assert!(gpu.ground_paint_warming().is_empty());
    gpu.give_back_ground();
    assert!(gpu.take_back_ground_paint());
    add_pieces(&mut gpu);
    write_maps(&mut gpu, &w);
    let far = frame(&mut gpu, 2);
    assert!(differ(&all, &far) > 1000, "map 2 drawn on its own pages before the view reached them");
}

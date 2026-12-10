//! The original's 16-bit frame (F114, K89's option B). The game copies its picture to the shown
//! frame in PSMCT16S with the GS's dither on (DTHE 1, DIMX 0x6071243571603524): each channel gets
//! the 4x4 table's entry for its PS2 pixel added, then is cut to 5 bits. The copy is two draws, the
//! plain copy and the display blend (B93b) over it, and both are dithered.
//!
//! The renderer's `frame16` switch draws it. A board with a grey ramp, drawn at the PS2's own
//! 640x448 so one PS2 pixel is one pixel, comes out pixel for pixel as the 8-bit picture put
//! through the GS's sums, with and without the display blend.

#![cfg(feature = "gpu")]

use game_render::Texture;
use game_render::gpu::{Renderer, Scene3, Target, View};
use game_render::mat::{M4, v3};
use game_render::psg::{Mesh, Model, Node, Strip, Vertex};
use game_render::scene::{Placement, Scene, Shading};
use game_render::world::{Assets, Camera, Lighting, Loaded, Surface};

const W: u32 = 640;
const H: u32 = 448;

/// The PS2's standard dither table, the game's DIMX: rows by y mod 4, columns by x mod 4.
const DITHER: [[i32; 4]; 4] = [[-4, 2, -3, 3], [0, -2, 1, -1], [-3, 3, -4, 2], [1, -1, 0, -2]];

/// One channel in the 16-bit frame: dithered, clamped, cut to 5 bits.
fn to16(level: i32, d: i32) -> i32 {
    (level + d).clamp(0, 255) & !7
}

/// A board ten feet across, upright, prelit at 0x80.
fn board() -> Model {
    let verts = [(-5.0, -5.0, 0.0, 1.0), (5.0, -5.0, 1.0, 1.0), (-5.0, 5.0, 0.0, 0.0), (5.0, 5.0, 1.0, 0.0)]
        .iter()
        .map(|&(x, y, u, v)| Vertex {
            pos: v3(x, y, 0.0),
            normal: v3(0.0, 0.0, -1.0),
            uv: [u, v],
            color: [128; 4],
            node: 0,
            adc: false,
        })
        .collect();
    Model {
        nodes: vec![Node {
            name: "root".into(),
            local: M4::IDENTITY,
            parent: None,
            center: v3(0.0, 0.0, 0.0),
            half_extents: v3(5.0, 5.0, 0.1),
            radius: 8.0,
        }],
        materials: vec!["board".into()],
        meshes: vec![Mesh { material: 0, group: 0, strips: vec![Strip { verts }] }],
        groups: 1,
        group_distance: vec![f32::MAX],
    }
}

/// The board 20 ft in front of the eye, over a black backdrop: its texture a ramp from black to
/// white across.
fn draw(gpu: &mut Renderer, blend: bool, frame16: bool) -> Vec<u8> {
    draw_at(gpu, blend, frame16, (W, H))
}

/// [`draw`] into a target `w` x `h`, the frame the whole of it.
fn draw_at(gpu: &mut Renderer, blend: bool, frame16: bool, (w, h): (u32, u32)) -> Vec<u8> {
    let mut assets = Assets::default();
    let ramp = (0..64u32).flat_map(|x| {
        let v = (x * 255 / 63) as u8;
        [v, v, v, 255]
    });
    assets.textures.push(Texture { width: 64, height: 1, rgba: ramp.collect() });
    let model = board();
    let tris = model.triangles(0);
    let surface = Surface { shading: Shading::Prelit, ..Surface::default() };
    assets.models.insert("board".into(), Loaded { model, tris, textures: vec![Some(0)], surfaces: vec![surface], radius: 8.0 });
    let scene = Scene {
        name: "test".into(),
        start: v3(0.0, 0.0, 0.0),
        start_dir: v3(0.0, 0.0, 1.0),
        terrain: String::new(),
        fog_color: [0, 0, 0],
        fog_near: 1.0e5,
        fog_far: 2.0e5,
        fog_visibility: 1.0,
        fog_haziness: 0.0,
        lights: Vec::new(),
        models: vec![Placement {
            model: "board".into(),
            pos: v3(0.0, 0.0, 20.0),
            look: v3(0.0, 0.0, 1.0),
            up: v3(0.0, 1.0, 0.0),
        }],
        ..Scene::parse("")
    };
    let camera = Camera { eye: v3(0.0, 0.0, 0.0), at: v3(0.0, 0.0, 20.0), fov: 1.2, near: 0.1, far: 1000.0, up: None };
    gpu.set_scene(&scene);
    gpu.set_sky(None);
    gpu.display_blend = blend;
    gpu.frame16 = frame16;
    let texture = gpu.offscreen(w, h);
    let view = texture.create_view(&Default::default());
    let light = Lighting::of(&scene);
    let views = [View { rect: [0, 0, w, h], camera: &camera, actors: &[] }];
    gpu.render(
        &Target { view: &view, size: (w, h), frame: [0, 0, w, h], scale: 1 },
        &assets,
        &Scene3 { views: &views, poses: &[], overlay: &[], sprites: &[], light: &light },
    );
    gpu.read(&texture)
}

/// The red of pixel `x`, `y`.
fn at(rgb: &[u8], x: u32, y: u32) -> i32 {
    rgb[((y * W + x) * 3) as usize] as i32
}

#[test]
fn the_16_bit_frame_is_the_8_bit_picture_dithered_and_cut_to_5_bits() {
    let mut gpu = match Renderer::headless() {
        Ok(r) => r,
        Err(e) => {
            println!("SKIPPED: {e}");
            return;
        }
    };
    let full = draw(&mut gpu, false, false);
    let plain = draw(&mut gpu, false, true);
    let blended = draw(&mut gpu, true, true);
    // The ramp spans the board: many levels, not just black and white.
    let levels: std::collections::BTreeSet<i32> = (0..W).map(|x| at(&full, x, H / 2)).collect();
    assert!(levels.len() > 40, "the ramp draws many levels: {}", levels.len());
    let (mut loss, mut n) = (0i64, 0i64);
    for y in 1..H {
        for x in 1..W {
            let d = DITHER[(y % 4) as usize][(x % 4) as usize];
            let want = to16(at(&full, x, y), d);
            assert_eq!(at(&plain, x, y), want, "the plain copy at {x},{y}: 8-bit {}, entry {d}", at(&full, x, y));
            // The blend: the plain copy, then (Cs + Cd) / 2 with Cs one pixel up and left, dithered again.
            let want = to16((want + at(&full, x - 1, y - 1)) / 2, d);
            assert_eq!(at(&blended, x, y), want, "the blended copy at {x},{y}");
            if at(&full, x, y) > 8 {
                loss += (at(&full, x, y) - at(&plain, x, y)) as i64;
                n += 1;
            }
        }
    }
    // Over the board's ramp the loss is about 4 levels, as K89 measured on free09.
    let mean = loss as f64 / n.max(1) as f64;
    assert!(n > 10_000 && mean > 3.0 && mean < 4.5, "mean loss {mean} over {n} pixels");
}

/// Over the original's size each PS2 pixel spans several of the screen's, and takes one dither
/// entry: at twice 640x448, 2x2 blocks.
#[test]
fn over_the_originals_size_a_dither_entry_spans_a_ps2_pixel() {
    let mut gpu = match Renderer::headless() {
        Ok(r) => r,
        Err(e) => {
            println!("SKIPPED: {e}");
            return;
        }
    };
    let (w, h) = (2 * W, 2 * H);
    let full = draw_at(&mut gpu, false, false, (w, h));
    let plain = draw_at(&mut gpu, false, true, (w, h));
    let at = |rgb: &[u8], x: u32, y: u32| rgb[((y * w + x) * 3) as usize] as i32;
    for y in 0..h {
        for x in 0..w {
            let d = DITHER[(y / 2 % 4) as usize][(x / 2 % 4) as usize];
            assert_eq!(at(&plain, x, y), to16(at(&full, x, y), d), "at {x},{y}: 8-bit {}, entry {d}", at(&full, x, y));
        }
    }
}

//! The original's display blend (B93b). The PS2's display shows the frame through both read
//! circuits at half weight each, the second one PS2 pixel down and right of the first (PMODE ALP
//! 0x80, DISPLAY1 DX/DY + 1), so a pixel on screen is half its own and half the one up and left of
//! it. It is what makes the original's supercross crowd nearly flat where the port's was speckled.
//!
//! The renderer's `display_blend` switch draws it: a white board over a black backdrop, drawn at
//! the PS2's own 640x448 so one PS2 pixel is one pixel, has a sharp edge with the switch off and a
//! half-grey one with it on. A box in the overlay stays sharp either way.

#![cfg(feature = "gpu")]

use game_render::Texture;
use game_render::gpu::{Renderer, Scene3, Shape, Sprite, Target, View};
use game_render::mat::{M4, v3};
use game_render::psg::{Mesh, Model, Node, Strip, Vertex};
use game_render::scene::{Placement, Scene, Shading};
use game_render::world::{Assets, Camera, Lighting, Loaded, Surface};

const W: u32 = 640;
const H: u32 = 448;

/// A white board ten feet across, upright, prelit at 0x80.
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

/// The board 20 ft in front of the eye, over a black backdrop, with the overlay box `sprites`.
fn draw(gpu: &mut Renderer, blend: bool, sprites: &[Sprite]) -> Vec<u8> {
    let mut assets = Assets::default();
    assets.textures.push(Texture { width: 2, height: 2, rgba: [255, 255, 255, 255].repeat(4) });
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
    let texture = gpu.offscreen(W, H);
    let view = texture.create_view(&Default::default());
    let light = Lighting::of(&scene);
    let views = [View { rect: [0, 0, W, H], camera: &camera, actors: &[] }];
    gpu.render(
        &Target { view: &view, size: (W, H), frame: [0, 0, W, H], scale: 1 },
        &assets,
        &Scene3 { views: &views, poses: &[], overlay: &[], sprites, light: &light },
    );
    gpu.read(&texture)
}

/// The red of each pixel of row `y`.
fn row(rgb: &[u8], y: u32) -> Vec<u8> {
    (0..W).map(|x| rgb[((y * W + x) * 3) as usize]).collect()
}

/// How many pixels of `line` are neither black nor white: an edge's spread.
fn greys(line: &[u8]) -> usize {
    line.iter().filter(|&&v| v > 16 && v < 239).count()
}

#[test]
fn a_sharp_edge_spreads_down_and_right_with_the_display_blend_and_not_without() {
    let mut gpu = match Renderer::headless() {
        Ok(r) => r,
        Err(e) => {
            println!("SKIPPED: {e}");
            return;
        }
    };
    let mid = H / 2;
    let (sharp, blended) = (draw(&mut gpu, false, &[]), draw(&mut gpu, true, &[]));
    // Down the middle column: the board's top row half black, the row past its bottom half white.
    let column = |rgb: &[u8]| (0..H).map(|y| rgb[((y * W + W / 2) * 3) as usize]).collect::<Vec<u8>>();
    let (off, on) = (column(&sharp), column(&blended));
    let top = off.iter().position(|&v| v > 128).expect("the board is drawn");
    let bottom = off.iter().rposition(|&v| v > 128).expect("the board is drawn");
    assert!(top > 10 && bottom < H as usize - 10, "the board sits inside the frame ({top}..{bottom})");
    assert!(greys(&off) <= 2, "off, the board's top and bottom are sharp: {} grey pixels", greys(&off));
    let half = |v: u8| (96..=160).contains(&v);
    assert!(half(on[top]) && half(on[bottom + 1]), "on, the board's top row {} and the row past its bottom {} are half grey", on[top], on[bottom + 1]);
    let (off, on) = (row(&sharp, mid), row(&blended, mid));
    let left = off.iter().position(|&v| v > 128).expect("the board is drawn");
    let right = off.iter().rposition(|&v| v > 128).expect("the board is drawn");
    assert!(left > 10 && right < W as usize - 10, "the board sits inside the frame ({left}..{right})");
    assert!(greys(&off) <= 2, "off, the board's edges are sharp: {} grey pixels", greys(&off));
    assert!(off[right + 1] < 16 && off[left] > 239, "off: {} past the right edge, {} at the left", off[right + 1], off[left]);
    // On, the board's first column is half black (the pixel up and left of it), and the column past
    // its right edge half white.
    assert!(half(on[left]), "on, the board's left column is half grey: {}", on[left]);
    assert!(half(on[right + 1]), "on, the column past the right edge is half grey: {}", on[right + 1]);
    assert!(on[left + 2] > 239 && on[right + 3] < 16, "a pixel off the edges keeps its colour");

    // An overlay box over the black, drawn at full size after the blend: sharp both ways.
    let (x0, x1, y0, y1) = (4.0, 8.0, 4.0, 40.0);
    let boxed = [Sprite {
        corners: [[x0, y0], [x1, y0], [x1, y1], [x0, y1]],
        uv: [[0.0; 2]; 4],
        local: [[0.0; 2]; 4],
        clamp: [0.0; 4],
        image: None,
        tint: [255, 255, 255, 255],
        shape: Shape::Plain,
    }];
    let on = row(&draw(&mut gpu, true, &boxed), 20);
    assert_eq!(&on[2..10], &[0, 0, 255, 255, 255, 255, 0, 0], "the overlay box stays sharp");
}

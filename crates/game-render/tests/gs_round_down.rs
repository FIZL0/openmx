//! B104: a model's colour is rounded down as the GS rounds it. The GS modulates a texel by its vertex
//! colour in whole numbers, `(texel * colour) >> 7`, and fogs it the same way, so each step drops the
//! fraction; the port mixed in floats and the frame rounded to the nearest. sx24's seat rows read 4-5
//! greys over the original before; a texel of 250 under a vertex colour of 69 (134.77) is 134, not 135.

#![cfg(feature = "gpu")]

use game_render::gpu::{Renderer, Scene3, Target, View};
use game_render::mat::{M4, v3};
use game_render::psg::{Mesh, Model, Node, Strip, Vertex};
use game_render::scene::{Placement, Scene, Shading};
use game_render::world::{Assets, Camera, Lighting, Loaded, Surface};
use game_render::Texture;

const W: u32 = 64;
const H: u32 = 48;

/// A quad ten feet across, upright, prelit at vertex colour `c`.
fn quad(c: u8) -> Model {
    let verts = [(-5.0, -5.0, 0.0, 1.0), (5.0, -5.0, 1.0, 1.0), (-5.0, 5.0, 0.0, 0.0), (5.0, 5.0, 1.0, 0.0)]
        .iter()
        .map(|&(x, y, u, v)| Vertex { pos: v3(x, y, 0.0), normal: v3(0.0, 0.0, -1.0), uv: [u, v], color: [c, c, c, 128], node: 0, adc: false })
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
        materials: vec!["quad".into()],
        meshes: vec![Mesh { material: 0, group: 0, strips: vec![Strip { verts }] }],
        groups: 1,
        group_distance: vec![f32::MAX],
    }
}

/// The middle pixel of a quad of texel `texel` under vertex colour `c`, ten feet off, unfogged.
fn middle(gpu: &mut Renderer, texel: u8, c: u8) -> [u8; 3] {
    let mut assets = Assets::default();
    assets.textures.push(Texture { width: 2, height: 2, rgba: [texel, texel, texel, 255].repeat(4) });
    let model = quad(c);
    let tris = model.triangles(0);
    let surface = Surface { shading: Shading::Prelit, ..Surface::default() };
    assets.models.insert("front".into(), Loaded { model, tris, textures: vec![Some(0)], surfaces: vec![surface], radius: 8.0 });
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
        models: vec![Placement { model: "front".into(), pos: v3(0.0, 0.0, 10.0), look: v3(0.0, 0.0, 1.0), up: v3(0.0, 1.0, 0.0) }],
        ..Scene::parse("")
    };
    let camera = Camera { eye: v3(0.0, 0.0, 0.0), at: v3(0.0, 0.0, 10.0), fov: 1.2, near: 0.1, far: 1000.0, up: None };
    gpu.set_scene(&scene);
    gpu.set_sky(None);
    let texture = gpu.offscreen(W, H);
    let view = texture.create_view(&Default::default());
    let light = Lighting::of(&scene);
    let views = [View { rect: [0, 0, W, H], camera: &camera, actors: &[] }];
    gpu.render(
        &Target { view: &view, size: (W, H), frame: [0, 0, W, H], scale: 1 },
        &assets,
        &Scene3 { views: &views, poses: &[], overlay: &[], sprites: &[], light: &light },
    );
    let rgb = gpu.read(&texture);
    let at = 3 * ((H / 2 * W + W / 2) as usize);
    [rgb[at], rgb[at + 1], rgb[at + 2]]
}

#[test]
fn a_models_colour_rounds_down_as_the_gs_does() {
    // (texel, vertex colour, the GS's (texel * colour) >> 7): fractions over a half that rounding
    // to the nearest would carry up. A renderer each: one keeps a texture it uploaded by its index.
    for (texel, c, want) in [(250u8, 69u8, 134u8), (200, 101, 157), (255, 128, 255), (101, 128, 101)] {
        let mut gpu = match Renderer::headless() {
            Ok(r) => r,
            Err(e) => {
                println!("SKIPPED: {e}");
                return;
            }
        };
        assert_eq!(middle(&mut gpu, texel, c), [want; 3], "texel {texel} under vertex colour {c}");
    }
}

//! P298a: a ride's models and textures given back to the GPU in the background
//! (`Renderer::give_back_models`) come back on the next frame from the assets still held: the
//! scene's props, a grove-free owner's props and an actor are all drawn again, the same picture to
//! the byte, and what is on the GPU then is what was before.

use game_render::gpu::{Actor, Renderer, Scene3, Target, View};
use game_render::mat::{M4, v3};
use game_render::psg::{Mesh, Model, Node, Strip, Vertex};
use game_render::pst::Texture;
use game_render::scene::{Placement, Scene};
use game_render::world::{Assets, Camera, Lighting, Loaded, Surface};

/// A wall `size` feet square, upright across +z at the origin, painted with `texture`.
fn wall(size: f32, texture: usize) -> Loaded {
    let strip = Strip {
        verts: [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)]
            .iter()
            .map(|&(u, v)| Vertex {
                pos: v3((u - 0.5) * size, (v - 0.5) * size, 0.0),
                normal: v3(0.0, 0.0, -1.0),
                uv: [u, v],
                color: [128, 128, 128, 128],
                node: 0,
                adc: false,
            })
            .collect(),
    };
    let model = Model {
        nodes: vec![Node {
            name: "root".into(),
            local: M4::IDENTITY,
            parent: None,
            center: v3(0.0, 0.0, 0.0),
            half_extents: v3(size / 2.0, size / 2.0, 1.0),
            radius: size,
        }],
        materials: vec!["wall".into()],
        meshes: vec![Mesh { material: 0, group: 0, strips: vec![strip] }],
        groups: 1,
        group_distance: vec![f32::MAX],
    };
    let tris = model.triangles(0);
    Loaded { model, tris, textures: vec![Some(texture)], surfaces: vec![Surface::default()], radius: size }
}

fn at(x: f32, y: f32, z: f32) -> Placement {
    Placement { model: String::new(), pos: v3(x, y, z), look: v3(0.0, 0.0, 1.0), up: v3(0.0, 1.0, 0.0) }
}

#[test]
fn models_given_back_draw_again_on_the_next_frame() {
    let mut gpu = match Renderer::headless() {
        Ok(g) => g,
        Err(why) => {
            println!("SKIPPED: {why}");
            return;
        }
    };
    let mut assets = Assets::default();
    for rgba in [[220, 40, 40, 255], [40, 200, 60, 255], [50, 60, 230, 255]] {
        assets.textures.push(Texture { width: 2, height: 2, rgba: rgba.repeat(4) });
    }
    assets.models.insert("scene_wall".into(), wall(40.0, 0));
    assets.models.insert("owned_wall".into(), wall(20.0, 1));
    assets.models.insert("actor_wall".into(), wall(10.0, 2));

    let mut scene = Scene::parse("[Fog]\nColorRGB=61,68,76\nMinimumFogDistance=5000.00\nMaximumFogDistance=9000.00\n");
    scene.models.push(Placement { model: "scene_wall".into(), ..at(0.0, 0.0, 60.0) });
    let light = Lighting::of(&scene);
    gpu.set_scene(&scene);
    gpu.add_props(7, &[Placement { model: "owned_wall".into(), ..at(-12.0, 0.0, 50.0) }], None);
    gpu.set_sky(None);

    let (w, h) = (160u32, 120u32);
    let texture = gpu.offscreen(w, h);
    let view = texture.create_view(&Default::default());
    let camera = Camera { eye: v3(0.0, 0.0, 0.0), at: v3(0.0, 0.0, 10.0), fov: 0.9, near: 0.5, far: 2000.0, up: None };
    let mut picture = |gpu: &mut Renderer| {
        let actors = [Actor { model: "actor_wall", at: M4::placement(v3(10.0, 0.0, 40.0), v3(0.0, 0.0, 1.0), v3(0.0, 1.0, 0.0)), pose: None, lod_from: None, alpha: 1.0, casts: false }];
        let views = [View { rect: [0, 0, w, h], camera: &camera, actors: &actors }];
        let target = Target { view: &view, size: (w, h), frame: [0, 0, w, h], scale: 1 };
        gpu.render(&target, &assets, &Scene3 { views: &views, poses: &[], overlay: &[], sprites: &[], light: &light });
        gpu.read(&texture)
    };

    let before = picture(&mut gpu);
    let held = gpu.uploaded();
    assert_eq!(held, (3, 3, 3), "the three walls, their materials and textures");
    // Each wall's own colour is in the picture, shaded: all three are drawn.
    for c in 0..3 {
        let its = |p: &[u8]| (0..3).filter(|&o| o != c).all(|o| p[c] > p[o].saturating_mul(3));
        assert!(before.chunks_exact(3).any(its), "the wall painted in channel {c} is not drawn");
    }

    assert_eq!(gpu.give_back_models(), held);
    assert_eq!(gpu.uploaded(), (0, 0, 0), "nothing left on the GPU");

    // The frames after a give-back upload under a few milliseconds' budget (P342): on a busy
    // machine the first frame back may bring back only some of the walls (T29). Every such frame
    // brings back at least one upload, so the frames are counted, not timed.
    let mut back_again = |gpu: &mut Renderer| {
        for _ in 0..FRAMES_TO_COME_BACK {
            let after = picture(gpu);
            if gpu.uploaded() == held {
                return after;
            }
        }
        panic!("not all uploaded again after {FRAMES_TO_COME_BACK} frames: {:?} of {held:?}", gpu.uploaded());
    };
    let after = back_again(&mut gpu);
    let differ = before.iter().zip(&after).filter(|(a, b)| a != b).count();
    assert_eq!(differ, 0, "{differ} bytes differ after the give-back");

    // And again: a second time away is the same as the first.
    gpu.give_back_models();
    assert!(back_again(&mut gpu) == before, "the second give-back drew a different picture");
}

/// `walls` walls 4 feet square, each with a 128-texel texture of its own colour, placed 20 to a
/// row 120 feet ahead of the origin.
fn wall_grid(walls: usize) -> (Assets, Vec<Placement>) {
    let mut assets = Assets::default();
    let mut props = Vec::new();
    for i in 0..walls {
        let rgba = [(i * 7 % 200) as u8 + 40, (i * 13 % 200) as u8 + 40, (i * 29 % 200) as u8 + 40, 255];
        assets.textures.push(Texture { width: 128, height: 128, rgba: rgba.repeat(128 * 128) });
        let name = format!("wall{i}");
        assets.models.insert(name.clone(), wall(4.0, i));
        let (col, row) = ((i % 20) as f32, (i / 20) as f32);
        props.push(Placement { model: name, ..at(col * 5.0 - 47.5, row * 5.0 - 47.5, 120.0) });
    }
    (assets, props)
}

/// T30: on a machine so busy that one texture upload outlasts the frame's upload budget, every
/// frame after a give-back still brings something back: a wall's texture in one frame, the wall's
/// model in the next (the budget stops between them, B62). A budget of zero stands for that
/// machine without depending on the clock; `many_models_given_back_come_back_over_frames` failed
/// under load when it counted only models.
#[test]
fn a_frame_whose_upload_outlasts_the_budget_still_brings_something_back() {
    let mut gpu = match Renderer::headless() {
        Ok(g) => g,
        Err(why) => {
            println!("SKIPPED: {why}");
            return;
        }
    };
    const WALLS: usize = 12;
    let (assets, props) = wall_grid(WALLS);
    let scene = Scene::parse("[Fog]\nColorRGB=61,68,76\nMinimumFogDistance=5000.00\nMaximumFogDistance=9000.00\n");
    let light = Lighting::of(&scene);
    gpu.set_scene(&scene);
    gpu.add_props(7, &props, None);
    gpu.set_sky(None);

    let (w, h) = (160u32, 120u32);
    let texture = gpu.offscreen(w, h);
    let view = texture.create_view(&Default::default());
    let camera = Camera { eye: v3(0.0, 0.0, 0.0), at: v3(0.0, 0.0, 10.0), fov: 1.2, near: 0.5, far: 2000.0, up: None };
    let picture = |gpu: &mut Renderer| {
        let views = [View { rect: [0, 0, w, h], camera: &camera, actors: &[] }];
        let target = Target { view: &view, size: (w, h), frame: [0, 0, w, h], scale: 1 };
        let drawn = gpu.render(&target, &assets, &Scene3 { views: &views, poses: &[], overlay: &[], sprites: &[], light: &light });
        (drawn, gpu.read(&texture))
    };

    let (_, before) = picture(&mut gpu);
    let held = gpu.uploaded();
    gpu.give_back_models();
    gpu.set_upload_budget(std::time::Duration::ZERO);
    for wall in 1..=WALLS {
        let (drawn, _) = picture(&mut gpu);
        assert_eq!((drawn.uploads, gpu.uploaded().0, gpu.uploaded().2), (0, wall - 1, wall), "wall {wall}'s texture alone");
        let (drawn, _) = picture(&mut gpu);
        assert_eq!((drawn.uploads, gpu.uploaded().0, gpu.uploaded().2), (1, wall, wall), "then wall {wall}'s model");
    }
    assert_eq!(gpu.uploaded(), held);
    let (drawn, after) = picture(&mut gpu);
    assert_eq!(drawn.uploads, 0);
    assert!(after == before, "the picture once all are back is not the one before");
}

/// The most frames three walls take to come back after a give-back: each budgeted frame uploads at
/// least one texture or model, and there are six.
const FRAMES_TO_COME_BACK: usize = 12;

/// P342: the frames after a give-back upload what they draw a few milliseconds' worth at a time
/// rather than all of it in the first — a ride of hundreds of models came back to the front in one
/// 576 ms frame on the phone. The first frame leaves some for the next, every frame brings some
/// back, and in the end it is all there and the picture is the one before.
#[test]
fn many_models_given_back_come_back_over_frames() {
    let mut gpu = match Renderer::headless() {
        Ok(g) => g,
        Err(why) => {
            println!("SKIPPED: {why}");
            return;
        }
    };
    const WALLS: usize = 400;
    let (assets, props) = wall_grid(WALLS);
    let scene = Scene::parse("[Fog]\nColorRGB=61,68,76\nMinimumFogDistance=5000.00\nMaximumFogDistance=9000.00\n");
    let light = Lighting::of(&scene);
    gpu.set_scene(&scene);
    gpu.add_props(7, &props, None);
    gpu.set_sky(None);

    let (w, h) = (160u32, 120u32);
    let texture = gpu.offscreen(w, h);
    let view = texture.create_view(&Default::default());
    let camera = Camera { eye: v3(0.0, 0.0, 0.0), at: v3(0.0, 0.0, 10.0), fov: 1.2, near: 0.5, far: 2000.0, up: None };
    let picture = |gpu: &mut Renderer| {
        let views = [View { rect: [0, 0, w, h], camera: &camera, actors: &[] }];
        let target = Target { view: &view, size: (w, h), frame: [0, 0, w, h], scale: 1 };
        let drawn = gpu.render(&target, &assets, &Scene3 { views: &views, poses: &[], overlay: &[], sprites: &[], light: &light });
        (drawn, gpu.read(&texture))
    };

    let (first, before) = picture(&mut gpu);
    assert_eq!(first.uploads, WALLS, "a ride's first frame has no limit");
    let held = gpu.uploaded();
    gpu.give_back_models();
    // The uploads to make: every model and every texture, one at a time on a machine where each
    // upload outlasts the frame's budget (T31). Every frame brings at least one back, so the frames
    // are bound by these, not by how many fit a budget on this machine.
    let uploads = held.0 + held.2;

    let mut frames = 0;
    let mut was = gpu.uploaded();
    let after = loop {
        let (drawn, after) = picture(&mut gpu);
        frames += 1;
        // A model or only its texture: under load one texture upload can spend the frame's budget,
        // and the model then waits for the next frame (B62, T30).
        let now = gpu.uploaded();
        assert!(now != was, "frame {frames} after the give-back brought nothing back");
        was = now;
        if frames == 1 {
            assert!(drawn.uploads < WALLS, "the first frame back uploaded all {WALLS} models");
        }
        if gpu.uploaded() == held {
            break after;
        }
        assert!(frames < uploads, "still not all back after {frames} frames, {uploads} uploads to make");
    };
    println!("{WALLS} models back over {frames} frames");
    // Once all are back, the next frame has no limit and nothing to upload.
    assert_eq!(picture(&mut gpu).0.uploads, 0);
    let differ = before.iter().zip(&after).filter(|(a, b)| a != b).count();
    assert_eq!(differ, 0, "{differ} bytes differ once all are back");
}

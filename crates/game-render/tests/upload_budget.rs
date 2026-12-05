//! B62: the frames after a give-back (`Renderer::give_back_models`) stop uploading once the
//! frame's upload budget (P342's `LAZY_UPLOADS_A_FRAME`) is spent — between one texture and the
//! next, not only between models, and for the actors too. The iPhone's first frame back from the
//! background spent 23.8 ms uploading with a 4 ms budget: the budget was only looked at between
//! the props' and plants' models, the actors had none, and a texture that keeps its coverage (a
//! billboard's: 17 ms, MD28) was made in the frame.

use game_render::gpu::{Actor, Drawn, LAZY_UPLOADS_A_FRAME, Renderer, Scene3, Target, View};
use game_render::mat::{M4, v3};
use game_render::psg::{Mesh, Model, Node, Strip, Vertex};
use game_render::pst::Texture;
use game_render::scene::{Placement, Scene};
use game_render::world::{Assets, Camera, Lighting, Loaded, Surface};

/// `tiles` walls side by side in one model, each a material of its own painted with texture
/// `first + i`, `surface`'s.
fn tiled_wall(tiles: usize, first: usize, surface: Surface) -> Loaded {
    let size = 2.0;
    let strips = |i: usize| {
        let x0 = i as f32 * size - tiles as f32 * size / 2.0;
        Strip {
            verts: [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)]
                .iter()
                .map(|&(u, v)| Vertex {
                    pos: v3(x0 + u * size, (v - 0.5) * size, 0.0),
                    normal: v3(0.0, 0.0, -1.0),
                    uv: [u, v],
                    color: [128, 128, 128, 128],
                    node: 0,
                    adc: false,
                })
                .collect(),
        }
    };
    let width = tiles as f32 * size;
    let model = Model {
        nodes: vec![Node {
            name: "root".into(),
            local: M4::IDENTITY,
            parent: None,
            center: v3(0.0, 0.0, 0.0),
            half_extents: v3(width / 2.0, size / 2.0, 1.0),
            radius: width,
        }],
        materials: (0..tiles).map(|i| format!("tile{i}")).collect(),
        meshes: (0..tiles).map(|i| Mesh { material: i, group: 0, strips: vec![strips(i)] }).collect(),
        groups: 1,
        group_distance: vec![f32::MAX],
    };
    let tris = model.triangles(0);
    Loaded {
        model,
        tris,
        textures: (0..tiles).map(|i| Some(first + i)).collect(),
        surfaces: vec![surface; tiles],
        radius: width,
    }
}

fn at(x: f32, y: f32, z: f32) -> Placement {
    Placement { model: String::new(), pos: v3(x, y, z), look: v3(0.0, 0.0, 1.0), up: v3(0.0, 1.0, 0.0) }
}

/// A texture `side` texels square, its colour from `i`, with a hole in its alpha.
fn texture(i: usize, side: usize) -> Texture {
    let rgba = (0..side * side)
        .flat_map(|p| {
            let a = if (p % side + p / side) % 3 == 0 { 0 } else { 255 };
            [(i * 7 % 200) as u8 + 40, (i * 13 % 200) as u8 + 40, (i * 29 % 200) as u8 + 40, a]
        })
        .collect();
    Texture { width: side, height: side, rgba }
}

struct Ride {
    gpu: Renderer,
    assets: Assets,
    light: Lighting,
    actors: Vec<String>,
}

impl Ride {
    fn new(gpu: Renderer, assets: Assets, props: &[Placement], actors: Vec<String>) -> Ride {
        let mut gpu = gpu;
        let scene = Scene::parse("[Fog]\nColorRGB=61,68,76\nMinimumFogDistance=5000.00\nMaximumFogDistance=9000.00\n");
        let light = Lighting::of(&scene);
        gpu.set_scene(&scene);
        gpu.add_props(7, props, None);
        gpu.set_sky(None);
        Ride { gpu, assets, light, actors }
    }

    fn picture(&mut self) -> (Drawn, Vec<u8>) {
        let (w, h) = (160u32, 120u32);
        let texture = self.gpu.offscreen(w, h);
        let view = texture.create_view(&Default::default());
        let camera = Camera { eye: v3(0.0, 0.0, 0.0), at: v3(0.0, 0.0, 10.0), fov: 1.2, near: 0.5, far: 2000.0, up: None };
        let actors: Vec<Actor> = self
            .actors
            .iter()
            .enumerate()
            .map(|(i, m)| Actor {
                model: m,
                at: M4::placement(v3((i % 20) as f32 * 3.0 - 30.0, (i / 20) as f32 * 3.0 - 30.0, 90.0), v3(0.0, 0.0, 1.0), v3(0.0, 1.0, 0.0)),
                pose: None,
                lod_from: None,
                alpha: 1.0,
                casts: false,
            })
            .collect();
        let views = [View { rect: [0, 0, w, h], camera: &camera, actors: &actors }];
        let target = Target { view: &view, size: (w, h), frame: [0, 0, w, h], scale: 1 };
        let drawn = self.gpu.render(&target, &self.assets, &Scene3 { views: &views, poses: &[], overlay: &[], sprites: &[], light: &self.light });
        (drawn, self.gpu.read(&texture))
    }

    /// Give back, then draw till all is back: the first frame back, and how many frames it took.
    /// The picture once all is back is the one before.
    fn back(&mut self) -> (Drawn, (usize, usize, usize), usize) {
        let (_, before) = self.picture();
        let held = self.gpu.uploaded();
        self.gpu.give_back_models();
        let (first, _) = self.picture();
        let after_first = self.gpu.uploaded();
        let mut frames = 1;
        let after = loop {
            if self.gpu.uploaded() == held {
                break self.picture().1;
            }
            assert!(frames < 20_000, "still not all back after {frames} frames: {:?} of {held:?}", self.gpu.uploaded());
            // T26: the levels asked of the thread come in when it has made them, not after so many
            // frames; under a loaded gate 20 000 frames went by first. Wait for them, so the count
            // is of frames, not of the thread's speed. The first frame back above did not wait.
            self.gpu.wait_for_levels_made_off_the_frame();
            self.picture();
            frames += 1;
        };
        let differ = before.iter().zip(&after).filter(|(a, b)| a != b).count();
        assert_eq!(differ, 0, "{differ} bytes differ once all is back");
        (first, after_first, frames)
    }
}

fn gpu() -> Option<Renderer> {
    match Renderer::headless() {
        Ok(g) => Some(g),
        Err(why) => {
            println!("SKIPPED: {why}");
            None
        }
    }
}

/// One prop's model of many textures: the first frame back uploads some of them and leaves the
/// rest, rather than the whole model past the budget.
#[test]
fn a_budgeted_upload_stops_between_one_models_textures() {
    let Some(gpu) = gpu() else { return };
    const TILES: usize = 400;
    let mut assets = Assets::default();
    assets.textures.extend((0..TILES).map(|i| texture(i, 128)));
    assets.models.insert("tiles".into(), tiled_wall(TILES, 0, Surface::default()));
    let mut ride = Ride::new(gpu, assets, &[Placement { model: "tiles".into(), ..at(0.0, 0.0, 300.0) }], vec![]);
    let (first, (_, _, textures), frames) = ride.back();
    println!("first frame back: {textures} of {TILES} textures in {:?}; all back in {frames} frames", first.upload_time);
    assert!(textures < TILES, "the first frame back uploaded all {TILES} textures of one model in {:?}", first.upload_time);
}

/// Many actors: they too wait for later frames once the budget is spent.
#[test]
fn a_budgeted_upload_stops_between_actors() {
    let Some(gpu) = gpu() else { return };
    const ACTORS: usize = 400;
    let mut assets = Assets::default();
    assets.textures.extend((0..ACTORS).map(|i| texture(i, 128)));
    for i in 0..ACTORS {
        assets.models.insert(format!("actor{i}"), tiled_wall(1, i, Surface::default()));
    }
    let mut ride = Ride::new(gpu, assets, &[], (0..ACTORS).map(|i| format!("actor{i}")).collect());
    let (first, (models, _, _), frames) = ride.back();
    println!("first frame back: {models} of {ACTORS} actors' models in {:?}; all back in {frames} frames", first.upload_time);
    assert!(models < ACTORS, "the first frame back uploaded all {ACTORS} actors' models in {:?}", first.upload_time);
}

/// A texture that keeps its coverage (a billboard's leaves) is the slow one to make: after a
/// give-back its levels are made off the drawing thread, and the frame that would have made them
/// goes on within its budget.
#[test]
fn a_texture_keeping_its_coverage_is_made_off_the_frame() {
    big_textures_are_made_off_the_frame(Surface { keep_coverage: true, cutoff: 64, ..Surface::default() });
}

/// So is a big plain texture: the iPhone's first frame back went 2 ms over its budget on the last
/// one begun under it.
#[test]
fn a_big_plain_texture_is_made_off_the_frame() {
    big_textures_are_made_off_the_frame(Surface::default());
}

/// B78: a big texture whose levels the thread made ends up on the GPU at its own size with every
/// level, not a low one alone, once the budgeted frames have brought it back.
#[test]
fn a_big_texture_made_off_the_frame_arrives_with_all_its_levels() {
    let Some(gpu) = gpu() else { return };
    const TILES: usize = 3;
    let mut assets = Assets::default();
    assets.textures.extend((0..TILES).map(|i| texture(i, 1024)));
    assets.models.insert("billboard".into(), tiled_wall(TILES, 0, Surface::default()));
    let mut ride = Ride::new(gpu, assets, &[Placement { model: "billboard".into(), ..at(0.0, 0.0, 30.0) }], vec![]);
    ride.picture();
    let before = ride.gpu.texture_levels();
    assert_eq!(before.len(), TILES, "{before:?}");
    ride.back();
    let after = ride.gpu.texture_levels();
    assert_eq!(after, before, "the textures came back other than they were");
    for (t, size, levels) in after {
        assert_eq!((size, levels), ((1024, 1024), 11), "texture {t} came back at {size:?} with {levels} levels");
    }
}

fn big_textures_are_made_off_the_frame(leaves: Surface) {
    let Some(gpu) = gpu() else { return };
    const TILES: usize = 6;
    let mut assets = Assets::default();
    assets.textures.extend((0..TILES).map(|i| texture(i, 1024)));
    assets.models.insert("billboard".into(), tiled_wall(TILES, 0, leaves));
    let mut ride = Ride::new(gpu, assets, &[Placement { model: "billboard".into(), ..at(0.0, 0.0, 30.0) }], vec![]);
    let (first, (_, _, textures), frames) = ride.back();
    println!("first frame back: {textures} of {TILES} textures in {:?}; all back in {frames} frames", first.upload_time);
    // T23: what is counted, not the clock. The first upload of a frame always goes, so a frame that
    // made a texture's levels itself uploaded at least one; with every one asked of the thread, the
    // first frame back uploads none (they come in later frames). Its upload time is wall-clock and
    // went to 51 ms under a loaded gate (copying the textures for the thread, preempted), so it is
    // only printed.
    assert_eq!(
        textures, 0,
        "the first frame back made {textures} of {TILES} textures' levels in the frame, {:?} (budget {LAZY_UPLOADS_A_FRAME:?})",
        first.upload_time
    );
}

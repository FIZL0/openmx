//! B87a: a set of models and textures taken in and then let go of (a world tile, the pause's flier)
//! lets go of every frame of an animated texture it brought, not only the first: in the assets,
//! the frames' pixels; on the GPU, the frames' textures and their materials.

use game_render::disc::Res;
use game_render::gpu::Renderer;
use game_render::mat::{M4, v3};
use game_render::psg::{Mesh, Model, Node, Strip, Vertex};
use game_render::pst::Texture;
use game_render::world::{Assets, Loaded, Surface, read_member, read_member_whole};

const CROWD: &str = "[ShaderPass_1]\nTextureMap_1 = seats_red\nTextureAnimation = unique\nNumAnimators = 1\n\
                     [ShaderPass_1_Animator_1]\nAlgorithm = TextureFrame\nanimatedMapFramesPerSecond = 15\n\
                     animatedMapReverseLoopOnEnd = 1\nanimatedMapLoopOnEndToFrame = 0\n";

/// A 1x1 four-bit `.pst` of one colour (PS2 alpha, 0x80 opaque).
fn one_texel(rgba: [u8; 4]) -> Vec<u8> {
    let mut d = vec![0u8; 92 + 1];
    d[0..4].copy_from_slice(&0x0002_0002u32.to_le_bytes());
    d[4..8].copy_from_slice(&0x2eu32.to_le_bytes());
    d[8..12].copy_from_slice(&rgba);
    for (at, v) in [(72, 1u32), (76, 1), (80, 1), (84, 1)] {
        d[at..at + 4].copy_from_slice(&v.to_le_bytes());
    }
    d
}

fn atm(colours: &[[u8; 4]]) -> Vec<u8> {
    let mut d = vec![];
    for v in [1u32, colours.len() as u32, 0] {
        d.extend_from_slice(&v.to_le_bytes());
    }
    for &c in colours {
        d.extend(one_texel(c));
    }
    d
}

/// A wall `size` feet square, painted with `texture`.
fn wall(size: f32, texture: usize, surface: Surface) -> Loaded {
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
        materials: vec!["seats_red".into()],
        meshes: vec![Mesh { material: 0, group: 0, strips: vec![strip] }],
        groups: 1,
        group_distance: vec![f32::MAX],
    };
    let tris = model.triangles(0);
    Loaded { model, tris, textures: vec![Some(texture)], surfaces: vec![surface], radius: size }
}

/// A set of its own (as a world tile loads one) holding a crowd of three frames on a wall.
fn crowd_set() -> Assets {
    let archives = [Res::files(vec![
        ("tex/seats_red.psm".into(), CROWD.as_bytes().to_vec()),
        ("tex/seats_red.atm".into(), atm(&[[255, 0, 0, 0x80], [0, 255, 0, 0x80], [0, 0, 255, 0x80]])),
    ])
    .unwrap()];
    let mut set = Assets::default();
    let (t, surface) = set.resolve_whole_first(
        &|f: &str| read_member_whole(&archives, 0, f),
        &|f: &str| read_member(&archives, 0, f),
        "seats_red",
    );
    let t = t.expect("the crowd's texture");
    assert_eq!(set.animation(t).expect("three frames").frames.len(), 3);
    set.models.insert("crowd".into(), wall(20.0, t, surface));
    set
}

#[test]
fn letting_go_of_a_set_empties_every_frame_of_its_animated_texture() {
    let mut world = Assets::default();
    world.textures.push(Texture { width: 2, height: 2, rgba: [90, 90, 90, 255].repeat(4) });
    let taken = world.take_in(crowd_set(), "tile:");
    assert_eq!(taken.textures, 1..4, "the crowd's three frames");
    world.let_go(&taken);
    for t in taken.textures.clone() {
        assert!(world.textures[t].rgba.is_empty(), "frame at {t} still holds its pixels");
        assert!(world.animation(t).is_none(), "an animation is still kept at {t}");
    }
    assert_eq!(world.textures[0].rgba.len(), 16, "the world's own texture stays");
}

#[test]
fn dropping_an_owner_lets_go_of_every_frame_on_the_gpu() {
    let mut gpu = match Renderer::headless() {
        Ok(g) => g,
        Err(why) => {
            println!("SKIPPED: {why}");
            return;
        }
    };
    let mut world = Assets::default();
    world.textures.push(Texture { width: 2, height: 2, rgba: [90, 90, 90, 255].repeat(4) });
    let taken = world.take_in(crowd_set(), "tile:");
    let names: Vec<&String> = taken.models.iter().collect();
    gpu.upload_models(&world, &names);
    let on_gpu = |gpu: &Renderer| gpu.texture_levels().iter().filter(|(t, ..)| taken.textures.contains(t)).count();
    assert_eq!(on_gpu(&gpu), 3, "the crowd's three frames are uploaded");
    assert_eq!(gpu.animated_materials(), 1, "the crowd's material plays its frames");

    gpu.drop_owner(1, &taken.models, taken.textures.clone());
    world.let_go(&taken);
    assert_eq!(on_gpu(&gpu), 0, "a frame of the crowd is still on the GPU");
    assert_eq!(gpu.animated_materials(), 0, "the dropped crowd's frames are still kept to play");
    // The clock runs on with nothing to play.
    gpu.set_texture_clock(1.0);
}

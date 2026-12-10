//! B140: a disc map in a world is painted on the GPU as the same map ridden alone.
//!
//! B116 gave the GPU's paint layers the disc's own mip levels on both paths, the single track's and
//! the world's, and checked only the levels each uploads: no test drew a world built from a disc map.
//! Here free06 is read as a world reads a disc map ([`crate::worlds::map_paint`]: its splat, the
//! baked pages and the modulate pages the GPU multiplies the passes by), made the one map of a world,
//! and drawn on its own terrain from the same cameras as the track ridden alone.
//!
//! What it found, two things:
//! - On a slope in shade the world drew free06 blue-green. A disc map's modulate page divides the
//!   light map by the sun, so in shade the world's paint before the sun is some 3.5 times the lit
//!   paint, and the near detail step clipped that at 255: red, the brightest channel, came out 255
//!   times the ambient light (108) in place of 135.
//! - Along slopes, blotches of light and dark a sample wide. The modulate page took out the sun of
//!   the nearest sample, and the GPU put back the sun mixed between the corners.
//!
//! On main's code 17.6% of the shade view's 8-pixel squares were off by more than 8 (the most 53),
//! and 1.8-4.8% of the other views'; with the fix none, the most 7.5.
//!
//! Needs the user's disc and a GPU adapter; skips with the reason without either.

use crate::ground::Ground;
use crate::worlds::{self, Origin, WorldPiece};
use game_render::disc::{Disc, Res};
use game_render::gpu::{GroundPaint, Renderer, Scene3, Target, View};
use game_render::mat::{V3, v3};
use game_render::terrain::{PaintTile, Regions, WorldPaint};
use game_render::world::{Assets, Camera, Lighting};
use game_sim::tiles::Tile;
use game_sim::track;
use ps2_float::F;

const TRACK: &str = "free06";
const DIRT: [f32; 3] = crate::ground::DIRT;
const SIZE: (u32, u32) = (320, 240);
/// The side of the squares of pixels the two frames are compared by. The world reads the splat
/// through the ground's anisotropic sampler with gradients it works out itself, alone through the
/// plain one (`world_texture`'s MD35 test): single texels of the ruts part by up to 60 on 1-2% of
/// the pixels, and an 8-pixel square's mean by a few.
const BLOCK: usize = 8;
/// How far one square's mean may be from alone's, in any channel. The shaded slope's blue-green
/// squares were off by up to 40 in red.
const BLOCK_TOLERANCE: f32 = 8.0;

fn member(disc: &Disc, suffix: &str) -> Option<String> {
    disc.entries().iter().find(|e| e.name.to_ascii_lowercase().ends_with(suffix)).map(|e| e.name.clone())
}

/// One frame of whatever ground the renderer holds, from `eye` looking at `at`, lit by `look`.
fn frame(gpu: &mut Renderer, look: &game_render::scene::Scene, eye: V3, at: V3) -> Vec<u8> {
    let light = Lighting::of(look);
    gpu.set_scene(look);
    gpu.set_sky(None);
    let camera = Camera { eye, at, fov: 1.0, near: 1.0, far: 6000.0, up: None };
    let (w, h) = SIZE;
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

/// Per channel, the world frame's mean over alone's; and of the [`BLOCK`]-pixel squares, the share
/// whose mean is off by more than [`BLOCK_TOLERANCE`] in a channel, and the most one is off.
fn compare(alone: &[u8], world: &[u8]) -> ([f32; 3], f32, f32) {
    let (w, h) = (SIZE.0 as usize, SIZE.1 as usize);
    let (mut sum_a, mut sum_w) = ([0f64; 3], [0f64; 3]);
    for (a, b) in alone.chunks_exact(3).zip(world.chunks_exact(3)) {
        (0..3).for_each(|k| {
            sum_a[k] += f64::from(a[k]);
            sum_w[k] += f64::from(b[k]);
        });
    }
    let ratio = std::array::from_fn(|k| (sum_w[k] / sum_a[k].max(1.0)) as f32);
    let (mut off, mut worst, mut blocks) = (0usize, 0f32, 0usize);
    for by in 0..h / BLOCK {
        for bx in 0..w / BLOCK {
            let mut d = [0f32; 3];
            for y in by * BLOCK..(by + 1) * BLOCK {
                for x in bx * BLOCK..(bx + 1) * BLOCK {
                    let i = (y * w + x) * 3;
                    (0..3).for_each(|k| d[k] += f32::from(world[i + k]) - f32::from(alone[i + k]));
                }
            }
            let most = d.iter().map(|v| (v / (BLOCK * BLOCK) as f32).abs()).fold(0.0, f32::max);
            off += usize::from(most > BLOCK_TOLERANCE);
            worst = worst.max(most);
            blocks += 1;
        }
    }
    (ratio, off as f32 / blocks as f32, worst)
}

#[test]
fn a_disc_map_in_a_world_is_painted_on_the_gpu_as_alone() {
    let mut disc = match Disc::open_configured() {
        Ok(d) => d,
        Err(why) => return println!("SKIPPED: {why}"),
    };
    let mut gpu = match Renderer::headless() {
        Ok(r) => r,
        Err(why) => return println!("SKIPPED: no GPU: {why}"),
    };
    let own = member(&disc, &format!("\\{TRACK}.res")).expect("free06's archive");
    let second = member(&disc, &format!("\\{TRACK}_2.res"));
    let archives: Vec<Res> = std::iter::once(&own).chain(second.as_ref()).map(|m| disc.res(m).expect("the archive")).collect();
    let (_, stem, scn) = worlds::scene_of(&archives[0]).expect("the scene");
    let place = track::Scene::parse(&scn).expect("the scene reads");
    let look = game_render::scene::Scene::parse(&game_render::ini::text(&scn));
    let terrain_bytes = crate::track_mods::terrain_bytes(&archives[0], &place.terrain_file).expect("the terrain");

    // Alone, as a ride on the track paints it.
    let ground = Ground::new(track::Terrain::parse(&terrain_bytes).unwrap(), &place.terrain).dressed(&archives, &stem, &game_render::ini::text(&scn));
    let splat = ground.paint.as_ref().expect("free06 has a splat");
    let chunks = ground.chunks(ground.chunk_cells());
    let cells = chunks[0].cells;
    let (ex, ez) = ground.extent();

    // In a world, as a world reads a disc map: its piece, and its paint from `map_paint`.
    let terrain = track::Terrain::parse(&terrain_bytes).unwrap();
    let mut tile = Tile { name: TRACK.into(), at: [F(0.0); 2], layout: place.terrain.clone(), spacing: terrain.scale, levels: terrain.levels, keep: [0; 4], first_owner: 0 };
    tile.keep = tile.every_cell();
    assert_eq!(tile.samples(), [ground.samples_x, ground.samples_z], "the world's piece and the track alone are one field");
    let piece = WorldPiece {
        tile,
        dir: std::path::PathBuf::new(),
        scene: Some(place.clone()),
        stem: stem.clone(),
        dropped: Vec::new(),
        scene_bytes: Some(scn.clone().into()),
        origin: Origin::Disc { track: own.clone(), second: second.clone() },
    };
    let (pages, sharp, _, _, _) = worlds::map_paint(&piece).expect("free06's world paint");
    assert!(sharp.is_some(), "a disc map in a world keeps its splat");
    let world = WorldPaint {
        regions: Regions { owned: vec![[0.0, 0.0, ex, ez]], period: [0.0; 2] },
        tiles: vec![PaintTile { at: [0.0, 0.0], pages, sharp }],
        dirt: DIRT,
        far: Default::default(),
    };

    // A rider's look along the ground at the start, a look from higher, straight down from 300 ft,
    // and straight down from 200 ft on the slope in shade where the world drew free06 blue-green.
    let s = place.start;
    let start = v3(s[0].0, s[1].0, s[2].0);
    let d = place.start_direction;
    let ahead = v3(d[0].0, 0.0, d[2].0).norm();
    let views = [
        ("rider", start.add(v3(0.0, 6.0, 0.0)).sub(ahead.scale(12.0)), start.add(ahead.scale(40.0))),
        ("high", start.add(v3(0.0, 80.0, 0.0)).sub(ahead.scale(60.0)), start.add(ahead.scale(120.0))),
        ("down", start.add(v3(0.0, 300.0, 0.0)), start.add(v3(0.0, 0.0, 1.0))),
        ("shade", v3(2994.0, 468.0, 3162.0), v3(2994.0, 268.0, 3163.0)),
    ];

    gpu.set_ground_painted(&chunks, GroundPaint::Splat(splat), DIRT).expect("free06 alone");
    let alone = views.map(|(_, eye, at)| frame(&mut gpu, &look, eye, at));
    gpu.set_ground_streamed(cells, GroundPaint::World(&world), DIRT, ex.max(ez)).expect("the world");
    gpu.add_ground_piece(0, &chunks).expect("free06's piece");
    let in_world = views.map(|(_, eye, at)| frame(&mut gpu, &look, eye, at));

    let dir = std::env::var("GPU_TEST_PNG").ok();
    let mut failed = Vec::new();
    for (k, (name, _, _)) in views.iter().enumerate() {
        if let Some(dir) = &dir {
            let dir = std::path::Path::new(dir);
            let _ = game_render::png::write_rgb(&dir.join(format!("b140_{name}_alone.png")), SIZE.0 as usize, SIZE.1 as usize, &alone[k]);
            let _ = game_render::png::write_rgb(&dir.join(format!("b140_{name}_world.png")), SIZE.0 as usize, SIZE.1 as usize, &in_world[k]);
            let diff: Vec<u8> = alone[k].iter().zip(&in_world[k]).map(|(&a, &b)| (128 + (i32::from(b) - i32::from(a)) * 3).clamp(0, 255) as u8).collect();
            let _ = game_render::png::write_rgb(&dir.join(format!("b140_{name}_diff.png")), SIZE.0 as usize, SIZE.1 as usize, &diff);
        }
        let (ratio, off, worst) = compare(&alone[k], &in_world[k]);
        let line = format!("{name}: the world's mean over alone's {ratio:?}; {:.1}% of {BLOCK}-pixel squares off by more than {BLOCK_TOLERANCE}, the most {worst:.1}", off * 100.0);
        println!("{line}");
        if ratio.iter().any(|r| (r - 1.0).abs() > 0.02) || off > 0.01 {
            failed.push(line);
        }
    }
    assert!(failed.is_empty(), "free06 in a world is not painted as alone:\n{}", failed.join("\n"));
}

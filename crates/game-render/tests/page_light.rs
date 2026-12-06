//! B94: a supercross track's dirt pages are drawn as they are, not under the scene's sun and ambient.
//!
//! The original's sx24 dirt at the start-line pose is its page texel times one (86,63,44 where the
//! port, lighting the pages, drew 65,48,38), and setting the live ambient to black in PCSX2 blackened
//! the rider but left the dirt the same to the level (journal/2026-12-06-B94-supercross-dirt). So a
//! headless frame of sx24's pages over a flat chunk is the same under sx24's light and under a dim one.
//!
//! Needs the user's own disc and a GPU, so it skips with the reason when either is missing.

use game_render::disc::{Disc, Res};
use game_render::gpu::{GroundChunk, GroundPaint, GroundVertex, Renderer, Scene3, Target, TrackPaint, View, track_paint};
use game_render::scene::Scene;
use game_render::v3;
use game_render::world::{Assets, Camera, Lighting};
use game_sim::track;

/// A track's two archives, as the shell opens them: `name.res` and `name_2.res`.
fn archives(disc: &mut Disc, name: &str) -> Vec<Res> {
    [format!("\\{name}.res"), format!("\\{name}_2.res")]
        .iter()
        .filter_map(|want| {
            let member = disc.entries().iter().find(|e| e.name.to_ascii_lowercase().ends_with(want.as_str()))?.name.clone();
            Some(disc.res(&member).expect("the track's archive"))
        })
        .collect()
}

/// The track's paint as the shell reads it (openmx's `Ground::dressed`).
fn paint_of(archives: &[Res], name: &str) -> TrackPaint {
    let scn = archives[0].read_suffix(&format!("{name}.scn")).expect("the scene");
    let place = track::Scene::parse(&scn).expect("the scene parses");
    let tagged = place.terrain_file.rsplit_once('.').map(|(s, e)| format!("{s}.ps2.{e}")).unwrap_or_default();
    let bytes = archives[0].read_suffix(&place.terrain_file).or_else(|_| archives[0].read_suffix(&tagged)).expect("the terrain");
    let terrain = track::Terrain::parse(&bytes).expect("the terrain parses");
    let tree = terrain.samples().unwrap_or([0, 0]);
    let cap = |count: u32, axis: usize| {
        let scene = count.max(1) * game_sim::world::SAMPLES_PER_WIDTH;
        if tree[axis] > 0 { scene.min(tree[axis]) } else { scene }
    };
    let (sx, sz) = (cap(place.terrain.width, 0), cap(place.terrain.breadth, 1));
    let spacing = terrain.scale.0;
    let extent = ((sx - 1) as f32 * spacing, (sz - 1) as f32 * spacing);
    track_paint(archives, name, &game_render::ini::text(&scn), &terrain, spacing, (sx / 16, sz / 16), extent)
}

/// A flat chunk of `cells` cells `size` feet each at chunk (`x`, `z`).
fn flat_chunk(cells: u32, size: f32, x: u32, z: u32) -> GroundChunk {
    let side = cells as f32 * size;
    let (x0, z0) = (x as f32 * side, z as f32 * side);
    let vertices = (0..=cells)
        .flat_map(|j| (0..=cells).map(move |i| (i, j)))
        .map(|(i, j)| GroundVertex { pos: [x0 + i as f32 * size, 0.0, z0 + j as f32 * size], normal: [0.0, 1.0, 0.0] })
        .collect();
    GroundChunk { vertices, cells, at: (x, z), missing: Vec::new(), centre: v3(x0 + side / 2.0, 0.0, z0 + side / 2.0), radius: side * std::f32::consts::FRAC_1_SQRT_2 }
}

fn mean(rgb: &[u8]) -> [f32; 3] {
    let n = (rgb.len() / 3) as f32;
    [0, 1, 2].map(|k| rgb.iter().skip(k).step_by(3).map(|&v| v as f32).sum::<f32>() / n)
}

/// A scene with no fog in reach and these two lights, as sx24's `[Lights]` are written.
fn lit(ambient: &str, sun: &str) -> Scene {
    Scene::parse(&format!(
        "[Fog]\nColorRGB=0,0,0\nMinimumFogDistance=5000.00\nMaximumFogDistance=9000.00\n\
         [Lights]\nNumberOfLights = 2\n[Light1]\nType=Ambient\nColorRGB={ambient}\n\
         [Light2]\nType=Directional\nColorRGB={sun}\nPosition=2704.080078,2370.148193,-2774.979980\nTargetPosition=384.000000,90.000000,384.000000\n"
    ))
}

#[test]
fn supercross_dirt_pages_take_no_sun_or_ambient() {
    let mut disc = match Disc::open_configured() {
        Ok(d) => d,
        Err(why) => return println!("SKIPPED: {why}"),
    };
    let mut gpu = match Renderer::headless() {
        Ok(r) => r,
        Err(e) => return println!("SKIPPED: {e}"),
    };
    let a = archives(&mut disc, "sx24");
    let p = paint_of(&a, "sx24");
    assert!(p.pages.is_some(), "sx24's pages");
    let chunks = [flat_chunk(16, 16.0, 1, 1)];
    let camera = Camera { eye: v3(384.0, 200.0, 383.0), at: v3(384.0, 0.0, 384.0), fov: 0.9, near: 1.0, far: 1000.0, up: None };
    let (w, h) = (128u32, 128u32);
    let mut shoot = |scene: &Scene, paint: GroundPaint| {
        let light = Lighting::of(scene);
        gpu.set_scene(scene);
        gpu.set_sky(None);
        gpu.pages_unlit = true;
        gpu.set_ground_painted(&chunks, paint, [150.0, 118.0, 86.0]).unwrap();
        let texture = gpu.offscreen(w, h);
        let view = texture.create_view(&Default::default());
        let views = [View { rect: [0, 0, w, h], camera: &camera, actors: &[] }];
        gpu.render(
            &Target { view: &view, size: (w, h), frame: [0, 0, w, h], scale: 1 },
            &Assets::default(),
            &Scene3 { views: &views, poses: &[], overlay: &[], sprites: &[], light: &light },
        );
        mean(&gpu.read(&texture))
    };
    let sx24 = lit("107,108,127", "165,160,170");
    let dim = lit("40,40,40", "60,60,60");
    let bright = shoot(&sx24, p.paint());
    let dark = shoot(&dim, p.paint());
    println!("sx24's pages: under sx24's light {bright:?}, under a dim one {dark:?}");
    for k in 0..3 {
        assert!((bright[k] - dark[k]).abs() <= 1.0, "channel {k}: the pages take the light: {bright:?} against {dark:?}");
    }
    // The bare dirt colour, where no page reaches, still takes the light.
    let bare_bright = shoot(&sx24, GroundPaint::Bare);
    let bare_dark = shoot(&dim, GroundPaint::Bare);
    assert!(bare_bright[0] > bare_dark[0] + 20.0, "the bare dirt is lit: {bare_bright:?} against {bare_dark:?}");
}

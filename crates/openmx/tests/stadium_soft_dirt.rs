//! B96: the software renderer draws a supercross stadium's dirt pages unlit, as the GPU has since
//! B94 and as the original does (journal/2026-12-06-B94-supercross-dirt).
//!
//! Before the fix the software path lit sx24's pages with the scene's ambient and sun, so its dirt at
//! the start-line pose was 64,47,37 against the GPU's 87,64,46. Here sx24's ground is drawn looking
//! down at the start line under sx24's own light and under a dim one: with `pages_unlit` the two are
//! the same, and without it the dim one is darker (the switch is what changes it).
//!
//! Needs the user's own disc, so it skips with the reason when it is missing.

#[allow(dead_code)]
#[path = "../src/ground.rs"]
mod ground;

use game_render::disc::{Disc, Res};
use game_render::raster::Frame;
use game_render::scene::Scene;
use game_render::v3;
use game_render::world::{Camera, Lighting};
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

/// A scene with no fog in reach and these two lights, as sx24's `[Lights]` are written.
fn lit(ambient: &str, sun: &str) -> Scene {
    Scene::parse(&format!(
        "[Fog]\nColorRGB=0,0,0\nMinimumFogDistance=5000.00\nMaximumFogDistance=9000.00\n\
         [Lights]\nNumberOfLights = 2\n[Light1]\nType=Ambient\nColorRGB={ambient}\n\
         [Light2]\nType=Directional\nColorRGB={sun}\nPosition=2704.080078,2370.148193,-2774.979980\nTargetPosition=384.000000,90.000000,384.000000\n"
    ))
}

/// The mean colour of the frame's middle quarter.
fn middle_mean(f: &Frame) -> [f32; 3] {
    let (x0, x1, y0, y1) = (f.width * 3 / 8, f.width * 5 / 8, f.height * 3 / 8, f.height * 5 / 8);
    let mut sum = [0.0f32; 3];
    let mut n = 0.0;
    for y in y0..y1 {
        for x in x0..x1 {
            for k in 0..3 {
                sum[k] += f.color[(y * f.width + x) * 3 + k] as f32;
            }
            n += 1.0;
        }
    }
    sum.map(|s| s / n)
}

#[test]
fn supercross_dirt_pages_drawn_in_software_take_no_sun_or_ambient() {
    let mut disc = match Disc::open_configured() {
        Ok(d) => d,
        Err(why) => return println!("SKIPPED: {why}"),
    };
    let a = archives(&mut disc, "sx24");
    let scn = a[0].read_suffix("sx24.scn").expect("the scene");
    let place = track::Scene::parse(&scn).expect("the scene parses");
    let tagged = place.terrain_file.rsplit_once('.').map(|(s, e)| format!("{s}.ps2.{e}")).unwrap_or_default();
    let bytes = a[0].read_suffix(&place.terrain_file).or_else(|_| a[0].read_suffix(&tagged)).expect("the terrain");
    let terrain = track::Terrain::parse(&bytes).expect("the terrain parses");
    let mut g = ground::Ground::new(terrain, &place.terrain).dressed(&a, "sx24", &game_render::ini::text(&scn));
    assert!(g.paint.is_none() && g.pages.is_some(), "sx24 is drawn from its pages");
    assert!(g.stadium, "sx24 is a stadium");
    // Straight down at the start line (research/b87/pose.py's pose stands near 214,96,162).
    let camera = Camera { eye: v3(220.0, 200.0, 164.0), at: v3(220.0, 0.0, 165.0), fov: 0.6, near: 1.0, far: 1000.0, up: None };
    let (bright, dim) = (lit("107,108,127", "165,160,170"), lit("30,30,30", "40,40,40"));
    let mut shoot = |scene: &Scene, unlit: bool| {
        g.pages_unlit = unlit;
        let mut f = Frame::new(160, 120, [0, 0, 0]);
        let drawn = g.draw(&mut f, &camera, &Lighting::of(scene), v3(220.0, 90.0, 165.0), g.radius());
        assert!(drawn > 0, "the ground is drawn");
        middle_mean(&f)
    };
    let (unlit_bright, unlit_dim) = (shoot(&bright, true), shoot(&dim, true));
    let (lit_bright, lit_dim) = (shoot(&bright, false), shoot(&dim, false));
    println!("sx24 software dirt: unlit {unlit_bright:?} / {unlit_dim:?}, lit {lit_bright:?} / {lit_dim:?}");
    for k in 0..3 {
        assert!((unlit_bright[k] - unlit_dim[k]).abs() < 0.5, "unlit pages ignore the light: {unlit_bright:?} vs {unlit_dim:?}");
        assert!(lit_bright[k] - lit_dim[k] > 10.0, "lit pages follow the light: {lit_bright:?} vs {lit_dim:?}");
    }
    // The unlit dirt is the pages' own colour, brighter than sx24's light makes it (~0.75 on flat).
    assert!(unlit_bright[0] > lit_bright[0] + 10.0, "unlit {unlit_bright:?} is brighter than lit {lit_bright:?}");
}

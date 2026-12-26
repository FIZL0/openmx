//! MD259: an MXA Track Studio `.mxatrack` dropped in `mods/tracks/` loads as a track mod and rides.
//!
//! No real track exists on this machine, so the package is made from the format
//! (`stitch::mxa::package`): 720 feet a side, as Track Studio's default is wide, of rolling ground
//! with a dip below MXA's 0. Only the file goes in the folder; `--track mxa_<id>` makes the mod
//! (`track_mods::find`) and rides it. The ride skips without the disc, since the bike and its
//! physics are the disc's.

use std::path::Path;
use std::process::Command;

const SIDE: f32 = 720.0;
const N: u32 = 257;

/// The ground in MXA's frame (0 at the middle), feet.
fn relief(x: f32, z: f32) -> f32 {
    3.0 * (x / 60.0).sin() * (z / 80.0).cos() - 2.0
}

fn package(id: &str, environment: &str, from: f32, ground: &str, scenery: stitch::mxascenery::Scenery) -> Vec<u8> {
    let at = |i: u32| i as f32 / (N - 1) as f32 * SIDE - SIDE / 2.0;
    let t = stitch::mxa::Track {
        id: id.into(),
        title: "MD259 ride".into(),
        author: "crates/openmx/tests/mxa_track.rs".into(),
        environment: environment.into(),
        venue: "SX01".into(),
        ground_texture: ground.into(),
        description: "".into(),
        location: "".into(),
        width: SIDE,
        depth: SIDE,
        resolution: N,
        rows: N,
        surface: 0,
        heights: (0..N * N).map(|i| relief(at(i % N), at(i / N))).collect(),
        surfaces: None,
        spawn: [from, relief(from, 0.0) + 4.0, 0.0],
        direction: [1.0, 0.0, 0.0],
        scenery,
    };
    stitch::mxa::package(&t, "")
}

/// A trace row: tick, x, y, z, down.
type Row = (usize, f32, f32, f32, bool);

/// Drop `package` in a mods folder and ride it on the gas for 150 ticks: what the shell said and its
/// rows. `None` without the disc.
fn ride(name: &str, id: &str, package: Vec<u8>, game: Option<&Path>) -> Option<(String, Vec<Row>)> {
    if let Err(e) = game_render::disc::Disc::open_configured() {
        eprintln!("skipped: {e}");
        return None;
    }
    let mods = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name).join("mods");
    let _ = std::fs::remove_dir_all(&mods);
    std::fs::create_dir_all(mods.join("tracks")).unwrap();
    std::fs::write(mods.join("tracks").join("ride.mxatrack"), package).unwrap();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut shell = Command::new(env!("CARGO_BIN_EXE_openmx"));
    if let Some(game) = game {
        shell.env("OPENMX_MXVATV_PC", game);
    }
    let out = shell
        .current_dir(&root)
        .args(["--headless", "--track", id, "--mods", mods.to_str().unwrap()])
        .args(["--trace", "150", "--trace-gas", "--trace-feel"])
        .output()
        .expect("the shell runs");
    let said = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    assert!(out.status.success(), "the shell failed:\n{said}");
    assert!(mods.join("tracks").join(id).join("mod.json").is_file(), "no mod made:\n{said}");
    let mut rows = Vec::new();
    for l in said.lines() {
        let w: Vec<&str> = l.split_whitespace().collect();
        let Some(frame) = w.first().and_then(|f| f.parse::<usize>().ok()) else { continue };
        if w.len() != 12 {
            continue;
        }
        let f = |i: usize| w[i].parse::<f32>().unwrap();
        rows.push((frame, f(5), f(6), f(7), w[11] == "1"));
    }
    assert_eq!(rows.len(), 150, "trace rows:\n{said}");
    Some((said, rows))
}

/// From the scene's own start, on the gas for 150 ticks: the bike rides on along +x, on the
/// package's ground (lifted by its lowest point, 5 feet), never through it and never down. (By
/// tick 175 it is in the edge's 150-foot band and thrown, as on any map.)
#[test]
fn a_dropped_in_mxatrack_rides() {
    let Some((_, rows)) = ride("md259", "mxa_md259ride", package("md259-ride", "Outdoor", -200.0, "", Default::default()), None) else { return };
    let lift = 5.0;
    let (start, end) = (rows[0], rows[149]);
    assert!((start.1 - 160.0).abs() < 5.0 && (start.3 - 360.0).abs() < 5.0, "started at {start:?}");
    assert!(end.1 - start.1 > 100.0 && (end.3 - start.3).abs() < 40.0, "rode from {start:?} to {end:?}");
    for &(frame, x, y, z, wreck) in &rows {
        assert!(!wreck, "tick {frame}: down at ({x}, {y}, {z})");
        let ground = relief(x - SIDE / 2.0, z - SIDE / 2.0) + lift;
        assert!(y > ground - 1.0 && y < ground + 12.0, "tick {frame}: at y {y} over ground at {ground} ({x}, {z})");
    }
}

/// MD260: the same ride with a solid prop across the way 80 feet on, and a ground texture by name
/// out of a game folder: the bike is stopped at the prop's near face, and the ground is drawn in the
/// texture.
#[test]
fn a_prop_stops_the_bike_and_the_ground_is_textured() {
    use stitch::mxascenery::{Kind, Prop, Scenery, Solid};
    let game = Path::new(env!("CARGO_TARGET_TMPDIR")).join("md260-game");
    std::fs::create_dir_all(game.join("media/texture")).unwrap();
    let mut tga = vec![0, 0, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 32, 0, 32, 0, 24, 0];
    tga.extend((0..32 * 32u32).flat_map(|i| [40, 80, 120 + (i % 32) as u8]));
    std::fs::write(game.join("media/texture/dirt_01.tga"), tga).unwrap();
    // A wall 4 feet thick, 80 wide and 25 tall.
    let (lo, hi) = ([-120.0, -5.0, -40.0], [-116.0, 20.0, 40.0]);
    let points = (0..8).map(|i| [0, 1, 2].map(|k| if i >> k & 1 == 1 { hi[k] } else { lo[k] })).collect();
    let faces = [[0u32, 4, 6, 2], [1, 3, 7, 5], [0, 1, 5, 4], [2, 6, 7, 3], [0, 2, 3, 1], [4, 5, 7, 6]];
    let triangles = faces.iter().flat_map(|&[a, b, c, d]| [[a, b, c], [a, c, d]]).collect();
    let wall = Prop { kind: Kind::Game, model: "md260_wall".into(), x: -118.0, z: 0.0, above: 0.0, turn: [0.0; 3], scale: 1.0, hidden: false, collidable: true };
    let scenery = Scenery { props: vec![wall], solids: vec![Solid { points, triangles }], ..Default::default() };
    let made = package("md260-ride", "Outdoor", -200.0, "media/texture/dirt_01.tga", scenery);
    let Some((said, rows)) = ride("md260", "mxa_md260ride", made, Some(&game)) else { return };
    assert!(said.contains("1 props, 1 collision shapes"), "{said}");
    assert!(said.contains("solid: 1 of 1 collision meshes"), "{said}");
    assert!(said.lines().any(|l| l.starts_with("ground: ") && l.contains("with a detail map")), "{said}");
    // The wall's near face is at 240 feet from the mod's corner.
    let far = rows.iter().fold(0f32, |a, r| a.max(r.1));
    assert!(far > 225.0 && far < 243.0, "the bike got to x {far}, and the wall is at 240:\n{said}");
}

/// MD260: a stadium track has no map edge that throws a rider back, and its ground ends inside the
/// stadium: ridden at the edge, the bike is stopped there and does not fall off the world.
#[test]
fn a_stadium_tracks_edge_holds_the_bike() {
    let Some((said, rows)) = ride("md260s", "mxa_md260stadium", package("md260-stadium", "Stadium", 270.0, "", Default::default()), None) else { return };
    assert!(said.contains("has no map edge"), "{said}");
    let far = rows.iter().fold(0f32, |a, r| a.max(r.1));
    assert!(far > 700.0 && far < SIDE, "the bike got to x {far} of {SIDE}:\n{said}");
    assert!(rows.iter().all(|r| r.2 > -1.0), "the bike fell:\n{said}");
}

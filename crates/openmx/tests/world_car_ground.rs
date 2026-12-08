//! B121: on the iPhone the buggy looked sunk into world_mxu's ground. A world loads its tiles and
//! builds its ground at full detail only near the riders (a phone's fine reach is 1500 ft); past it
//! the ground is drawn coarse, off the real ground's levels. The rider stays where they left the
//! bike, so a car taken from the pause far from the start (the buggy parks on free11, 5800 ft from
//! world_mxu's start on free07) was driven over the coarse ground: in its hollows the drawn ground
//! stood over the wheels. The sim was right all along: its wheels ride the collision ground.
//!
//! The shell rides world_mxu headless at the phone's settings (`--video-preset phone`, its world
//! reach and lean ground), switches to the buggy at its bay and drives it off. Proved: free11's
//! ground is built at full detail once the buggy is taken; the buggy stands on its wheels at its bay
//! (every spring takes weight, short of its stop) and on the drive (three frames in four); the same
//! at its bay at the desktop's settings; and a shot of each is written, looked at by eye. Up close
//! the fine ground is drawn off the same heights the wheels ride, so fine ground under the buggy is
//! what puts the drawn wheels on the drawn ground. Ignored like the other world_mxu rides: a release build, the disc, and a
//! minute or two the first time the world's joins are built off it.

use std::path::{Path, PathBuf};
use std::process::Command;

/// The buggy's springs' stop, its `.phy`'s `MaxCompression`.
const MAX_COMPRESSION: f32 = 2.0;

/// A shot pose in front of the buggy's bay, looking back at it: x, y, z, yaw, pitch, fov.
const FRONT: &str = "13225,137,16140,146,-4,45";

/// A tape of `frames` ticks that switches into the buggy at tick 10 and, with `drive`, from tick 30
/// holds the gas with the stick full left to tick 60, out of its bay.
fn tape(frames: usize, drive: bool) -> String {
    let mut text = format!("# game-sim pad tape: {frames} frames\nformat 1\ntape the buggy\n");
    for f in 0..frames {
        let gas = if drive && f >= 30 { "ff" } else { "00" };
        let x = if (30..60).contains(&f) { "00" } else { "7f" };
        text += &format!("frame 0x3d08850a 0x0079ffbf7f7f{x}7f000000000000{gas}{} -\n", "00".repeat(17));
    }
    text + "switch 10 buggy\n"
}

fn scratch() -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("b121-world-car-ground");
    std::fs::create_dir_all(&dir).expect("a scratch directory");
    dir
}

/// world_mxu at the phone's settings (else the desktop's) for `frames` on [`tape`], a shot of the
/// last but one to `shot` (from `pose` where given): what the shell said.
fn ride(phone: bool, frames: usize, drive: bool, shot: &Path, pose: Option<&str>) -> String {
    let play = scratch().join(format!("buggy-{drive}.tape"));
    std::fs::write(&play, tape(frames + 5, drive)).expect("the tape is written");
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_openmx"));
    cmd.current_dir(&root)
        .args(["--headless", "--no-sound", "--track", "world_mxu", "--size", "640x448", "--overlay", "none", "--steady-clock"]);
    if phone {
        cmd.args(["--video-preset", "phone", "--world-reach", "3000,4500", "--world-fine", "1500,2200", "--world-lean"]);
    }
    cmd.args(["--trace-picture", "--frames", &frames.to_string(), "--play"])
        .arg(&play)
        .arg("--shot")
        .arg(shot)
        .args(["--shot-frame", &(frames - 2).to_string()]);
    if let Some(pose) = pose {
        cmd.args(["--shot-pose", pose]);
    }
    let out = cmd.output().expect("the shell runs");
    let said = String::from_utf8_lossy(&out.stdout).to_string();
    assert!(out.status.success(), "the shell failed: {}\n{said}", String::from_utf8_lossy(&out.stderr));
    said
}

/// The `picture car:` lines: where the buggy is drawn and each tire's compression.
fn frames(said: &str) -> Vec<([f32; 3], Vec<f32>)> {
    said.lines()
        .filter(|l| l.starts_with("picture car: seat 0 gpu car:buggy "))
        .map(|l| {
            let w: Vec<&str> = l.split_whitespace().collect();
            let at = w.iter().position(|x| *x == "at").expect("at");
            let tires = w.iter().position(|x| *x == "tires").expect("tires");
            let xyz = std::array::from_fn(|j| w[at + 1 + j].parse().expect("a number"));
            let squash = w[tires + 1..tires + 5].iter().map(|t| t.split('/').nth(2).and_then(|c| c.parse().ok()).expect("a tire")).collect();
            (xyz, squash)
        })
        .collect()
}

/// The tick a `world ground: <tile> built, N chunks at tick T` line says, the first at full detail.
fn built_fine(said: &str, tile: &str) -> Option<u32> {
    let key = format!("world ground: {tile} built, ");
    said.lines().filter(|l| l.starts_with(&key)).find_map(|l| l.rsplit_once(" at tick ").and_then(|(_, t)| t.parse().ok()))
}

#[test]
#[ignore = "rides world_mxu: the disc, a release build, and its joins built off the disc the first time"]
fn a_car_taken_far_from_the_rider_gets_the_fine_ground() {
    if let Err(e) = game_render::disc::Disc::open_configured() {
        eprintln!("skipped: {e}");
        return;
    }
    // At its bay: free11 starts coarse, past the fine reach of the rider on free07.
    let shot = scratch().join("parked.png");
    let said = ride(true, 100, false, &shot, Some(FRONT));
    assert!(said.contains("world ground: mxu_free11 built coarse"), "free11 was not coarse at the start:\n{said}");
    assert!(said.lines().any(|l| l == "vehicle: buggy"), "never in the buggy:\n{said}");
    let tick = built_fine(&said, "mxu_free11").unwrap_or_else(|| panic!("free11's ground was never built fine round the buggy:\n{said}"));
    println!("free11 built fine at tick {tick}; shot {}", shot.display());
    let parked = frames(&said);
    let (at, squash) = parked.last().expect("the buggy drawn");
    assert!((at[0] - 13239.0).hypot(at[2] - 16118.0) < 5.0, "not at its bay: {at:?}");
    assert!(squash.iter().all(|&c| c > 0.1 && c < MAX_COMPRESSION), "not on its wheels at its bay: {squash:?}");

    // Driven off: on its wheels most of the way, never through its stops.
    let shot = scratch().join("driven.png");
    let said = ride(true, 130, true, &shot, None);
    let driven = frames(&said);
    let (last, _) = driven.last().expect("the buggy drawn");
    assert!((last[0] - at[0]).hypot(last[2] - at[2]) > 5.0, "the buggy never moved: {last:?}");
    assert!(driven.iter().all(|(_, s)| s.iter().all(|&c| c < MAX_COMPRESSION)), "a spring went through its stop");
    let grounded = driven.iter().filter(|(_, s)| s.iter().all(|&c| c > 0.05)).count();
    assert!(grounded * 4 >= driven.len() * 3, "on its wheels only {grounded} of {} frames", driven.len());
    println!("driven to {last:?}, on its wheels {grounded} of {} frames; shot {}", driven.len(), shot.display());

    // The desktop's: free11 fine from the start (its fine reach is 2500 ft), the buggy on its wheels.
    let shot = scratch().join("parked-desktop.png");
    let said = ride(false, 50, false, &shot, Some(FRONT));
    assert!(said.lines().any(|l| l.starts_with("world ground: mxu_free11 built, ")), "free11 not fine on the desktop:\n{said}");
    let (_, squash) = frames(&said).last().cloned().expect("the buggy drawn");
    assert!(squash.iter().all(|&c| c > 0.1 && c < MAX_COMPRESSION), "not on its wheels at its bay on the desktop: {squash:?}");
}

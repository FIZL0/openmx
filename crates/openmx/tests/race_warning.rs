//! B86: a race warns a player who rides the wrong way. These ride sx01's race headless on a
//! hand-written pad tape and read the shell's `race: player 1 warned: …` lines, which say what the
//! player's HUD puts up ([`ride_hud::RaceWarning`] off the player's score card).

use std::path::Path;
use std::process::Command;

/// The tape's ticks before the drop: the grid waits through the start's countdown.
const WAIT: usize = 150;

/// A pad report: on the gas (Cross, with its pressure) or not, the left stick's x as given.
fn report(gas: bool, x: u8) -> String {
    let mut b = [0u8; 32];
    b[..8].copy_from_slice(&[0x00, 0x79, 0xff, 0xff, 0x7f, 0x7f, 0x7f, 0x7f]);
    if gas {
        b[3] = 0xbf;
        b[14] = 0xff;
    }
    b[6] = x;
    b.iter().map(|v| format!("{v:02x}")).collect()
}

/// A tape of `frames` 30 Hz ticks: still on the grid for [`WAIT`], then on the gas, the stick at
/// `stick` for `turn` ticks and centred after.
fn tape(name: &str, frames: usize, turn: usize, stick: u8) -> std::path::PathBuf {
    let mut text = format!("# game-sim pad tape: {frames} frames\nformat 1\ntape {name}\n");
    for t in 0..frames {
        let r = if t < WAIT {
            report(false, 0x7f)
        } else if t < WAIT + turn {
            report(true, stick)
        } else {
            report(true, 0x7f)
        };
        text += &format!("frame 0x3d08850a 0x{r} -\n");
    }
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("b86-race-warning");
    std::fs::create_dir_all(&dir).expect("a scratch directory");
    let path = dir.join(format!("{name}.tape"));
    std::fs::write(&path, text).expect("the tape is written");
    path
}

/// Ride sx01's one-rider race headless on `tape` for `frames` ticks; what the shell said, or `None`
/// with no disc to ride.
fn ride(tape: &Path, frames: usize) -> Option<String> {
    if let Err(e) = game_render::disc::Disc::open_configured() {
        eprintln!("skipped: {e}");
        return None;
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let out = Command::new(env!("CARGO_BIN_EXE_openmx"))
        .current_dir(&root)
        .args(["--headless", "--steady-clock", "--track", "sx01", "--no-sound", "--race", "--racers", "1", "--race-seed", "0"])
        .args(["--frames", &frames.to_string(), "--play"])
        .arg(tape)
        .output()
        .expect("the shell runs");
    let said = String::from_utf8_lossy(&out.stdout).to_string();
    assert!(out.status.success(), "the shell failed: {}\n{said}", String::from_utf8_lossy(&out.stderr));
    Some(said)
}

fn warnings(said: &str) -> Vec<&str> {
    said.lines().filter(|l| l.starts_with("race: player 1 warn")).collect()
}

/// Turned round on the track after the drop and ridden back, the player is told "Wrong Way!"; ridden
/// straight out of the gate on the same tape's gas, never.
#[test]
fn a_backwards_race_ride_says_wrong_way_and_a_forward_one_does_not() {
    let frames = WAIT + 240;
    let Some(back) = ride(&tape("backwards", frames, 75, 0x00), frames) else { return };
    let said = warnings(&back);
    assert!(said.iter().any(|l| l.contains("warned: Wrong Way!")), "turned round, no wrong-way warning:\n{back}");
    let Some(ahead) = ride(&tape("forwards", frames, 0, 0x7f), frames) else { return };
    let said = warnings(&ahead);
    assert!(!said.iter().any(|l| l.contains("Wrong Way!")), "ridden ahead, warned wrong way: {said:?}\n{ahead}");
    // Straight on the gas leaves the track at the first turn: the warnings were watched all along.
    assert!(said.iter().any(|l| l.contains("warned: Off Track")), "ridden ahead off the track, no off-track warning:\n{ahead}");
}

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

/// P403: ridden straight off the track, the player's HUD counts 5 down to 1 a second apart, and
/// after the race's 5 s off the track (supercross's `off_limit`) the rider is put back on it: the
/// off-track warning comes down at once, and the bike stands on the track where it was put.
#[test]
fn off_the_track_too_long_counts_down_and_puts_the_rider_back() {
    let frames = WAIT + 420;
    let Some(said) = ride(&tape("off-too-long", frames, 0, 0x7f), frames) else { return };
    let lines: Vec<&str> = said.lines().filter(|l| l.starts_with("race: player 1 ")).collect();
    let time = |l: &str| l.rsplit(" at ").next().and_then(|t| t.split('s').next()).and_then(|t| t.parse::<f32>().ok());
    let off = lines.iter().position(|l| l.contains("warned: Off Track")).unwrap_or_else(|| panic!("never off the track:\n{said}"));
    let left = time(lines[off]).unwrap();
    let counts: Vec<(u8, f32)> = lines[off..]
        .iter()
        .take_while(|l| !l.contains("off too long"))
        .filter_map(|l| Some((l.split("countdown ").nth(1)?.split(' ').next()?.parse().ok()?, time(l)?)))
        .collect();
    assert_eq!(counts.iter().map(|c| c.0).collect::<Vec<_>>(), [5, 4, 3, 2, 1], "the countdown:\n{lines:#?}");
    for (k, &(_, t)) in counts.iter().enumerate().skip(1) {
        assert!((t - left - k as f32).abs() < 0.1, "{} a second after the last: at {t} s, off at {left} s", counts[k].0);
    }
    let reset = lines.iter().position(|l| l.contains("off too long")).unwrap_or_else(|| panic!("never put back:\n{lines:#?}"));
    let t = lines[reset].split(" at ").nth(1).and_then(|t| t.split('s').next()).and_then(|t| t.parse::<f32>().ok()).unwrap();
    assert!((t - left - 5.0).abs() < 0.1, "put back 5 s after leaving the track ({left} s): at {t} s");
    let gone = lines[reset..].iter().find(|l| l.contains("warning gone")).and_then(|l| time(l));
    assert!(gone.is_some_and(|g| g - t < 0.2), "the warning comes down with the put-back at {t} s: {gone:?}\n{lines:#?}");
}

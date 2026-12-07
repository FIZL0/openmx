//! B107: a national's ground pages are drawn unlit, as the original draws them, so nat01's dirt at the
//! start line is as bright as the original's.
//!
//! R80 shot the original's nat01 race at the start-line pose `2566.479,141.459,2448.952,111.059,
//! -18.339,85.000` (research/b87/pose.py) and measured five dirt patches with research/r80/measure.sh
//! (journal/2026-12-07-R80-nationals-ground-light). The port lit the pages with the scene's sun and
//! ambient and drew them about half as bright. This shoots the shell's own nat01 race from the same
//! pose at the same 4:3 size and holds every patch within 3 levels of the original's.
//!
//! Needs the user's own disc and a GPU, so it skips with the reason when the disc is missing.

use std::path::{Path, PathBuf};
use std::process::Command;

/// The original's nat01 at R80's pose: patch name, `w h x y` in the PS2's 640x448, mean RGB.
const ORIGINAL: [(&str, [usize; 4], [i32; 3]); 5] = [
    ("dirt_far", [100, 8, 390, 145], [47, 41, 32]),
    ("dirt_mid_l", [90, 20, 160, 160], [62, 54, 42]),
    ("dirt_mid_r", [100, 20, 420, 160], [51, 44, 34]),
    ("dirt_near_l", [80, 18, 50, 245], [57, 49, 37]),
    ("dirt_near_r", [90, 30, 440, 265], [50, 43, 32]),
];

const POSE: &str = "2566.479,141.459,2448.952,111.059,-18.339,85.000";

/// A PNG the shell wrote, back to its RGB pixels: its rows are filter 0 in zlib stored blocks.
fn read_png(path: &Path) -> (usize, usize, Vec<u8>) {
    let png = std::fs::read(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let be = |at: usize| u32::from_be_bytes(png[at..at + 4].try_into().unwrap()) as usize;
    let (mut at, mut size, mut idat) = (8, (0, 0), Vec::new());
    while at + 8 <= png.len() {
        let (len, tag) = (be(at), &png[at + 4..at + 8]);
        let data = &png[at + 8..at + 8 + len];
        match tag {
            b"IHDR" => size = (be(at + 8), be(at + 12)),
            b"IDAT" => idat.extend_from_slice(data),
            _ => {}
        }
        at += 12 + len;
    }
    let mut raw = Vec::new();
    let mut i = 2;
    loop {
        let last = idat[i] & 1 != 0;
        let n = u16::from_le_bytes([idat[i + 1], idat[i + 2]]) as usize;
        raw.extend_from_slice(&idat[i + 5..i + 5 + n]);
        i += 5 + n;
        if last {
            break;
        }
    }
    let (w, h) = size;
    let rgb = (0..h).flat_map(|y| raw[y * (1 + 3 * w) + 1..(y + 1) * (1 + 3 * w)].to_vec()).collect();
    (w, h, rgb)
}

/// The mean RGB of a patch given in 640x448 pixels, read off a `w`x`h` shot: the box the patch covers
/// once the shot is box-resized to 640x448, as research/r80/measure.sh does it.
fn patch_mean(rgb: &[u8], w: usize, h: usize, [pw, ph, px, py]: [usize; 4]) -> [i32; 3] {
    let (sx, sy) = (w as f32 / 640.0, h as f32 / 448.0);
    let (x0, x1) = ((px as f32 * sx) as usize, ((px + pw) as f32 * sx) as usize);
    let (y0, y1) = ((py as f32 * sy) as usize, ((py + ph) as f32 * sy) as usize);
    let mut sum = [0u64; 3];
    for y in y0..y1 {
        for x in x0..x1 {
            for k in 0..3 {
                sum[k] += rgb[3 * (y * w + x) + k] as u64;
            }
        }
    }
    let n = ((x1 - x0) * (y1 - y0)) as f32;
    sum.map(|s| (s as f32 / n).round() as i32)
}

fn scratch(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("b107-national-light");
    std::fs::create_dir_all(&dir).expect("a scratch directory");
    dir.join(name)
}

#[test]
fn nationals_dirt_is_as_bright_as_the_originals() {
    if let Err(e) = game_render::disc::Disc::open_configured() {
        eprintln!("skipped: {e}");
        return;
    }
    let shot = scratch("nat01.png");
    let _ = std::fs::remove_file(&shot);
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let out = Command::new(env!("CARGO_BIN_EXE_openmx"))
        .current_dir(&root)
        .args(["--track", "nat01", "--race", "--racers", "1", "--headless", "--frames", "12", "--shot-frame", "5"])
        .args(["--shot", shot.to_str().unwrap(), "--shot-pose", POSE, "--size", "960x720", "--overlay", "none"])
        .output()
        .expect("the shell runs");
    let said = String::from_utf8_lossy(&out.stdout).to_string();
    assert!(out.status.success(), "the shell failed: {}\n{said}", String::from_utf8_lossy(&out.stderr));
    let (w, h, rgb) = read_png(&shot);
    assert_eq!((w, h), (960, 720));
    let mut off = Vec::new();
    for (name, patch, want) in ORIGINAL {
        let got = patch_mean(&rgb, w, h, patch);
        println!("{name:12} port {got:?} original {want:?}");
        if (0..3).any(|k| (got[k] - want[k]).abs() > 3) {
            off.push(format!("{name}: port {got:?}, original {want:?}"));
        }
    }
    assert!(off.is_empty(), "nat01's dirt is more than 3 levels off the original's:\n{}", off.join("\n"));
}

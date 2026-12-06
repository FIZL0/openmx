//! B96: a supercross stadium's dirt pages drawn unlit by the software renderer too, as the GPU draws
//! them since B94 and as the original draws them. Before, the software renderer lit them with the
//! scene's sun and ambient, and sx24's dirt came out about a quarter darker than the GPU's.
//!
//! The shell shoots sx24 at the start-line pose of `research/b87/pose.py` on each renderer; a flat
//! patch of dirt has the same mean on both, within 3 levels a channel.
//!
//! Needs the user's own disc, so it skips with the reason when it is not there.

use std::path::{Path, PathBuf};
use std::process::Command;

const POSE: &str = "214.013,96.459,162.244,69.879,-18.339,85.000";

fn scratch(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("stadium_dirt_software");
    std::fs::create_dir_all(&dir).expect("a scratch directory");
    dir.join(name)
}

/// sx24 shot at the pose by `renderer`, as (width, height, RGB).
fn shot(renderer: &str) -> (usize, usize, Vec<u8>) {
    let path = scratch(&format!("{renderer}.png"));
    let _ = std::fs::remove_file(&path);
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let out = Command::new(env!("CARGO_BIN_EXE_openmx"))
        .current_dir(&root)
        .args(["--track", "sx24", "--race", "--racers", "1", "--headless", "--frames", "8", "--shot-frame", "5"])
        .args(["--renderer", renderer, "--shot-pose", POSE, "--size", "640x480", "--overlay", "none", "--shot"])
        .arg(&path)
        .output()
        .expect("the shell runs");
    let said = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    assert!(out.status.success(), "the shell failed:\n{said}");
    let decoder = png::Decoder::new(std::io::BufReader::new(std::fs::File::open(&path).expect("the shot")));
    let mut reader = decoder.read_info().expect("a png");
    let mut buf = vec![0; reader.output_buffer_size().expect("a size")];
    let info = reader.next_frame(&mut buf).expect("its pixels");
    let channels = info.color_type.samples();
    let rgb = buf[..info.buffer_size()].chunks(channels).flat_map(|p| p[..3].to_vec()).collect();
    (info.width as usize, info.height as usize, rgb)
}

/// The mean RGB of the box `x`, `y`, `w`, `h`.
fn mean((width, _, rgb): &(usize, usize, Vec<u8>), [x, y, w, h]: [usize; 4]) -> [f64; 3] {
    let mut sum = [0.0; 3];
    for yy in y..y + h {
        for xx in x..x + w {
            for k in 0..3 {
                sum[k] += f64::from(rgb[3 * (yy * width + xx) + k]);
            }
        }
    }
    sum.map(|s| s / (w * h) as f64)
}

#[test]
fn a_stadiums_dirt_is_as_bright_drawn_in_software_as_on_the_gpu() {
    if let Err(e) = game_render::disc::Disc::open_configured() {
        println!("SKIPPED: {e}");
        return;
    }
    let gpu = shot("gpu");
    let soft = shot("software");
    // research/b93/measure.sh's flat dirt patches, from its 640x448 grid onto 640x480.
    for (name, patch) in [("dirt_mid_l", [60, 182, 100, 27]), ("dirt_mid_r", [440, 182, 100, 27]), ("dirt_far", [340, 137, 100, 9])] {
        let (g, s) = (mean(&gpu, patch), mean(&soft, patch));
        println!("{name}: gpu {g:.0?}, software {s:.0?}");
        assert!((0..3).all(|k| (g[k] - s[k]).abs() <= 3.0), "{name}: software {s:.0?} against the GPU's {g:.0?}");
    }
}

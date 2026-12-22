//! B161 — the browser rides a streamed world: world_mxu_free, installed in the page's OPFS `mods/`,
//! ridden on WebGL2 in headless chromium (`tests/web/world.mjs`, T73's shot) at free09's pose.
//!
//! Before B161 the page read world mods with `std::fs`, never found the installed world, built it
//! from the disc instead and panicked on `std::process::id` ("no pids on this platform"); with the
//! world found, its streams' threads panicked next. The page then fell back to software and panicked
//! again. Here it must draw on WebGL2, with no panic in its console, and a picture that is not black.
//!
//! The world is openmx-mods' stitch of the user's disc: `$OPENMX_WORLDS/tracks/world_mxu_free`, else
//! the main checkout's `mods/` (as tests/world_moving.rs looks). Skips without it, the disc, node or
//! chromium, and says so.

use std::path::{Path, PathBuf};
use std::process::Command;

use game_render::disc::{Disc, configured_image};

/// openmx-mods' installed worlds: `$OPENMX_WORLDS`, else the main checkout's mods folder.
fn worlds() -> Option<PathBuf> {
    if let Some(dir) = std::env::var_os("OPENMX_WORLDS") {
        return Some(PathBuf::from(dir));
    }
    let out = Command::new("git").current_dir(repo()).args(["rev-parse", "--path-format=absolute", "--git-common-dir"]).output().ok()?;
    let common = PathBuf::from(String::from_utf8(out.stdout).ok()?.trim());
    Some(common.parent()?.join("mods"))
}

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// `tools/web.sh --check`'s module, as tests/web.rs builds it: the directory it is in.
fn built() -> PathBuf {
    let script = repo().join("tools/web.sh");
    let out = Command::new("sh").arg(&script).arg("--check").env_remove("OPENMX_VERSION").output().expect("tools/web.sh must be runnable");
    let text = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    assert!(out.status.success(), "{} --check failed:\n{text}", script.display());
    let path = PathBuf::from(String::from_utf8_lossy(&out.stdout).lines().last().unwrap_or("").trim());
    assert!(path.join("openmx_web_bg.wasm").is_file(), "tools/web.sh --check named no module:\n{text}");
    path
}

#[test]
fn the_browser_rides_an_installed_world_on_webgl2() {
    let iso = match Disc::open_configured() {
        Ok(_) => configured_image().expect("the disc opened, so its path resolves"),
        Err(e) => {
            eprintln!("skipped: {e}");
            return;
        }
    };
    let Some(world) = worlds().map(|m| m.join("tracks/world_mxu_free")).filter(|w| w.join("mod.json").is_file()) else {
        eprintln!("skipped: no world_mxu_free in $OPENMX_WORLDS or the main checkout's mods/");
        return;
    };
    for tool in ["node", "chromium"] {
        if Command::new(tool).arg("--version").output().is_err() {
            eprintln!("skipped: no {tool}");
            return;
        }
    }
    // Chromium's DevTools socket wants a short path.
    let scratch = PathBuf::from(format!("/tmp/openmx-b161-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&scratch);
    std::fs::create_dir_all(&scratch).expect("the scratch folder");
    // T73's free09 pose: the near ground at the free09 start, looking along it.
    let args = "--ride --mods mods --track world_mxu_free --shot-pose 20149.890,215.024,2585.229,0.010,-18.47,85 --overlay none";
    let run = Command::new("node")
        .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/web/world.mjs"))
        .arg(repo().join("web"))
        .arg(built())
        .arg(&iso)
        .arg(&world)
        .arg("tracks/world_mxu_free")
        .arg(scratch.join("profile"))
        .arg(scratch.join("world.png"))
        .arg("webgl2")
        .arg(args)
        .args(["--enable-unsafe-webgpu", "--enable-features=Vulkan", "--use-angle=vulkan", "--ignore-gpu-blocklist"])
        .env("TMPDIR", &scratch)
        .output()
        .expect("run node");
    let _ = std::fs::remove_dir_all(&scratch);
    let (text, log) = (String::from_utf8_lossy(&run.stdout), String::from_utf8_lossy(&run.stderr));
    assert!(!log.contains("panicked"), "the page panicked:\n{log}{text}");
    assert!(run.status.success(), "world.mjs failed (a fall back from webgl2 among them):\n{log}{text}");
    let line = text.lines().rev().find(|l| l.starts_with('{')).unwrap_or_else(|| panic!("world.mjs printed no JSON:\n{log}{text}"));
    let got: serde_json::Value = serde_json::from_str(line).expect("world.mjs's line is JSON");
    assert_eq!(got["gpu"], "webgl2", "the page did not draw on webgl2:\n{log}{text}");
    assert!(log.contains("mods: world_mxu_free"), "the page did not ride the installed world:\n{log}{text}");
    let lit = got["lit"].as_f64().expect("lit");
    let pixels = got["pixels"].as_f64().expect("pixels");
    println!("world_mxu_free on webgl2: {lit} of {pixels} pixels lit");
    assert!(lit > pixels / 2.0, "only {lit} of {pixels} pixels are not black:\n{log}{text}");
}

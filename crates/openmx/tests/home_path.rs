//! B168: what the shell prints (a player's openmx-log.txt, which they send us) never shows the home
//! folder, whose name is the player's own. A ride with no window, started as a player's: no kit.toml,
//! the settings, the mods and the disc all under a home folder of the test's.

use std::path::{Path, PathBuf};
use std::process::Command;

fn disc() -> Option<PathBuf> {
    match game_render::disc::configured_image() {
        Ok(p) if p.is_file() => Some(std::path::absolute(p).unwrap()),
        Ok(p) => {
            eprintln!("skipped: no disc at {}", p.display());
            None
        }
        Err(e) => {
            eprintln!("skipped: {e}");
            None
        }
    }
}

/// A fresh folder with no kit.toml in it or above it.
fn player_folder() -> Option<PathBuf> {
    let has_kit = |d: &Path| d.ancestors().any(|a| a.join("kit.toml").is_file());
    let base = [std::env::temp_dir(), PathBuf::from("/tmp"), PathBuf::from("/dev/shm")].into_iter().find(|d| d.is_dir() && !has_kit(d));
    let Some(base) = base else {
        eprintln!("skipped: every temp folder has a kit.toml above it");
        return None;
    };
    let dir = base.join(format!("openmx-b168-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    Some(dir)
}

#[cfg(target_os = "linux")]
#[test]
fn a_players_ride_prints_no_home_folder() {
    let (Some(iso), Some(dir)) = (disc(), player_folder()) else { return };
    let home = dir.join("home/pat-doe");
    let data = home.join(".local/share/openmx");
    // a mods folder with a broken pack of each kind that is read, so the lines that name one are printed
    for kind in ["tracks", "tricks", "machines", "textures", "music"] {
        let pack = data.join("mods").join(kind).join("broken");
        std::fs::create_dir_all(&pack).unwrap();
        std::fs::write(pack.join("mod.json"), "not json").unwrap();
    }
    std::fs::create_dir_all(home.join("Games")).unwrap();
    let game = home.join("Games/MX Unleashed.iso");
    std::os::unix::fs::symlink(&iso, &game).unwrap();
    let run = |args: &[&str]| {
        let out = Command::new(env!("CARGO_BIN_EXE_openmx"))
            .arg(&game)
            .args(args)
            .current_dir(&home)
            .env_remove("XDG_DATA_HOME")
            .env("HOME", &home)
            .stdin(std::process::Stdio::null())
            .output()
            .unwrap();
        (out.status.success(), format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr)))
    };
    let (ok, menu) = run(&["--headless", "--no-sound", "--menu", "--screen", "photo", "--frames", "40", "--photo-at", "30"]);
    assert!(ok, "the front end's ride failed:\n{menu}");
    let (ok, ride) = run(&["--headless", "--no-sound", "--mods", data.join("mods").to_str().unwrap(), "--track", "free09", "--frames", "5"]);
    assert!(ok, "the ride failed:\n{ride}");
    let shown: Vec<&str> = menu.lines().chain(ride.lines()).filter(|l| l.contains("pat-doe")).collect();
    assert!(shown.is_empty(), "{} lines show the home folder:\n{}", shown.len(), shown.join("\n"));
    // the rest of the path is still there to read
    assert!(menu.contains("front end: settings in ~/.local/share/openmx\n"), "{menu}");
    assert!(menu.contains("photo: Photo saved: ~/"), "{menu}");
    // an error a start stops on goes to the log too
    let (ok, bad) = run(&["--headless", "--play", home.join("no.tape").to_str().unwrap(), "--track", "free09"]);
    assert!(!ok && bad.contains("~/no.tape") && !bad.contains("pat-doe"), "{bad}");
    let _ = std::fs::remove_dir_all(&dir);
}

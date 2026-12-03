#[cfg(test)]
mod opens_on_mod {
    //! F6: a freeride on a track mod opens to online when the lobby's mods folder finds the same
    //! folder the ride was built from; a world mod's ride, or a mod the lobby's folder lacks, does not.
    use super::{opens_on_mod, track_mods};
    use std::path::{Path, PathBuf};

    /// A `mods/` folder holding the track mod `f6_flat`: a `mod.json` and a scene, all `find` reads.
    fn folder(name: &str) -> PathBuf {
        let mods = std::env::temp_dir().join(format!("openmx-f6-{}-{name}", std::process::id())).join("mods");
        let _ = std::fs::remove_dir_all(&mods);
        let dir = mods.join("tracks/f6_flat");
        std::fs::create_dir_all(dir.join("Env/F6FLAT")).unwrap();
        let json = r#"{"standard": 1, "kind": "track", "id": "f6_flat", "name": "F6 Flat",
            "source": {"game": "none", "data": "written by openmx's F6 test", "date": "2026-11-04"},
            "version": "1.0.0", "author": "crates/openmx/src/main.rs", "permission": "public-domain", "todo": []}"#;
        std::fs::write(dir.join("mod.json"), json).unwrap();
        std::fs::write(dir.join("Env/F6FLAT/F6FLAT.scn"), b"").unwrap();
        mods
    }

    #[test]
    fn a_track_mod_opens_where_the_lobby_finds_it() {
        let (mine, other) = (folder("mine"), folder("other"));
        let ride = track_mods::find(&mine, "f6_flat").unwrap();
        // A disc track (no mod) opens, whatever the Mods row says; a disc world too (P232).
        assert!(opens_on_mod(None, false, None, "free06"));
        assert!(opens_on_mod(None, true, Some(&mine), "free06"));
        // The mod, with the lobby's folder the ride's own.
        assert!(opens_on_mod(Some(&ride), false, Some(&mine), "f6_flat"));
        // A world mod's home tile does not; nor does a mod with the Mods row off, another folder's
        // copy (`--mods DIR`), or a folder without it.
        assert!(!opens_on_mod(Some(&ride), true, Some(&mine), "f6_flat"));
        assert!(!opens_on_mod(Some(&ride), false, None, "f6_flat"));
        assert!(!opens_on_mod(Some(&ride), false, Some(&other), "f6_flat"));
        assert!(!opens_on_mod(Some(&ride), false, Some(Path::new("/nonexistent/mods")), "f6_flat"));
        for d in [mine, other] {
            let _ = std::fs::remove_dir_all(d.parent().unwrap());
        }
    }
}

#[cfg(test)]
mod android_frame_pacing {
    //! P345: Android's and the desktop's windows, like the iPhone's, blend a frame before their
    //! present waits for the next surface, so the frame ends wander around the refresh — the
    //! desktop's measured 15.3-18.6 ms apart at 60 Hz (Vulkan, Fifo, on X11 and Wayland). The
    //! pictures' moments keep to the refresh instead.
    use super::{Instant, pace, picture_moment};
    use std::time::Duration;

    /// 600 frame ends a refresh apart plus 0-3 ms of the frame's own work: the desktop's spread.
    fn frame_ends(start: Instant, r: f64) -> Vec<Instant> {
        let mut seed = 0x9e37_79b9u32;
        (0..600)
            .map(|i| {
                seed ^= seed << 13;
                seed ^= seed >> 17;
                seed ^= seed << 5;
                let work = f64::from(seed % 3000) / 1e6;
                start + Duration::from_secs_f64(f64::from(i) * r + work)
            })
            .collect()
    }

    fn spread(moments: &[Instant]) -> (f64, f64) {
        let steps = moments.windows(2).map(|w| w[1].duration_since(w[0]).as_secs_f64() * 1000.0);
        steps.fold((f64::MAX, 0.0f64), |(a, b), s| (a.min(s), b.max(s)))
    }

    #[test]
    fn android_frame_pacing_keeps_the_pictures_on_the_refresh() {
        let r = Duration::from_secs_f64(1.0 / 60.0);
        let ends = frame_ends(Instant::now(), r.as_secs_f64());
        let (least, most) = spread(&ends);
        assert!(least < 15.0 && most > 18.5, "the frame ends are not the desktop's: {least:.2}-{most:.2} ms apart");
        let mut refreshes = pace::Refreshes::default();
        let moments: Vec<Instant> = ends.iter().map(|&end| picture_moment(&mut refreshes, end, Some(r), false)).collect();
        let (least, most) = spread(&moments[60..]);
        if cfg!(target_arch = "wasm32") {
            return;
        }
        assert!(least > 16.5 && most < 16.85, "the pictures are {least:.2}-{most:.2} ms apart");
        // No refresh to keep to (a present that does not wait), or a steady clock: the frame's end.
        let mut refreshes = pace::Refreshes::default();
        for &end in &ends {
            assert_eq!(picture_moment(&mut refreshes, end, None, false), end);
            assert_eq!(picture_moment(&mut refreshes, end, Some(r), true), end);
        }
    }
}

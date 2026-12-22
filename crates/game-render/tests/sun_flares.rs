//! V72: every track's sun flares off the disc — how many each `.toy` lists, that each one's picture is
//! in the track's archive, and the settings the original's reader leaves it with.
//!
//! The disc is not in the repo: without it the test says so and passes.

use game_render::{Disc, ini, sun_flare};

#[test]
fn every_tracks_flares() {
    let mut disc = match Disc::open_configured() {
        Ok(d) => d,
        Err(why) => {
            eprintln!("skipped: {why}");
            return;
        }
    };
    let none = ["free10", "nat08", "nat11", "nat19", "sx04", "sx06", "sx10", "sx15", "sx16", "sx19", "sx22", "sx24"];
    // No useToyFlareSettings, occlusionSampleSize, flareAlpha or flareScreenSize: the reader's own.
    let defaults = ["sx14", "sx21", "sx23"];
    // Every track archive with a `.toy` of its own: the 51 tracks and the freeride areas' `_ss`
    // scenes, which carry their area's flare.
    let mut members: Vec<String> = disc
        .entries()
        .iter()
        .map(|e| e.name.clone())
        .filter(|n| n.starts_with("Tracks\\") && n.ends_with(".res"))
        .collect();
    members.sort();
    members.dedup();
    let mut tracks = Vec::new();
    for member in members {
        let res = disc.res(&member).unwrap();
        let stem = member["Tracks\\".len()..member.len() - ".res".len()].to_string();
        if let Ok(toy) = res.read_suffix(&format!("\\{stem}.toy")) {
            tracks.push((stem, res, toy));
        }
    }
    assert_eq!(tracks.len(), 56, "{:?}", tracks.iter().map(|t| &t.0).collect::<Vec<_>>());
    let mut drawn = 0;
    for (track, res, toy) in &tracks {
        let flares = sun_flare::flares(&ini::text(toy));
        let area = track.strip_suffix("_ss").unwrap_or(track);
        let want = if none.contains(&area) { 0 } else { 1 };
        assert_eq!(flares.len(), want, "{track}");
        for f in &flares {
            let picture = res.read_suffix(&format!("\\{}.pst", f.texture)).unwrap_or_else(|e| panic!("{track}: {e}"));
            game_render::pst::Texture::parse(&picture).unwrap();
            // The sun is up, and FlareRGBA is never the colour.
            assert!(f.light.y < 0.0, "{track}: {:?}", f.light);
            assert_eq!(f.color, [128.0; 4], "{track}");
            if defaults.contains(&track.as_str()) {
                assert_eq!((f.sample_size, f.alpha, f.screen_size), (16.0, 40.0, 350.0), "{track}");
            } else {
                assert_eq!(f.sample_size, 26.0, "{track}");
                assert!((30.0..=60.0).contains(&f.alpha) && (130.0..=250.0).contains(&f.screen_size), "{track}: {f:?}");
            }
            drawn += 1;
        }
    }
    // 39 tracks and four freeride `_ss` scenes (free10_ss has none, as free10).
    assert_eq!(drawn, 43);
}

/// F118: Glamis' (nat03) flare, flareAlpha 50, draws with the alpha of 82 that the original's picture
/// on PCSX2's software renderer shows (R92: 1.64 times the port's light round the sun). No disc needed.
#[test]
fn glamis_flare_draws_at_the_originals_strength() {
    assert_eq!(sun_flare::FLARE_GAIN, 1.64);
    let toy = "[SunFlares]\nNumberOfSunFlares=1\n\n[SunFlare1]\nTextureMap=SunFlare33.tga\nSaturation=T\n\
        SaturationMinColor=0,0,0,0\nSaturationMaxColor=0,0,0,180\nMinScale=0.5\nMaxScale=3\n\
        Position=1869.634521,579.4,2133.083740\nTargetPosition=2880.000000,400.000000,2880.000000\n\
        useToyFlareSettings=1\nOcclusionSampleSize=26\nFlareRGBA=128.0,128.0,128.0,0\nFlareAlpha=50\nFlareScreenSize=250\n";
    let f = &sun_flare::flares(toy)[0];
    assert_eq!((f.alpha, f.screen_size), (50.0, 250.0));
    let eye = game_render::mat::v3(0.0, 0.0, 0.0);
    let cam = game_render::Camera { eye, at: f.light.scale(-1.0), fov: 85f32.to_radians(), near: 0.05, far: 4000.0, up: None };
    let g = f.glow(&cam, 640, 480, 1.0, 0).unwrap();
    for v in g.tris.iter().flatten() {
        assert!((v.tint[3] * 128.0 - 82.0).abs() < 0.01, "{:?}", v.tint);
    }
}

/// T71: three more of MX vs. ATV's flares, each another picture and alpha, draw at 1.64 times their
/// flareAlpha: Killington (mc01, SunFlare48, 25: 41), Maple Hill (nat10, SunFlare31, 40: 65.6) and
/// Northern Lights' moon (nat16, MoonFlare01, 70, size 85: 114.8). The original on PCSX2's software
/// renderer matched each within 6 % in total (the moon within 10 % round it). No disc needed.
#[test]
fn other_pictures_and_alphas_draw_at_the_originals_strength() {
    let toy = |picture: &str, position: &str, sample: u32, alpha: u32, size: u32, scale: &str| {
        format!(
            "[SunFlares]\nNumberOfSunFlares=1\n\n[SunFlare1]\nTextureMap={picture}.tga\nSaturation=T\n\
            SaturationMinColor=0,0,0,0\nSaturationMaxColor=0,0,0,180\n{scale}\nPosition={position}\n\
            TargetPosition=2880.000000,400.000000,2880.000000\nuseToyFlareSettings=1\nOcclusionSampleSize={sample}\n\
            FlareRGBA=128.0,128.0,128.0,0\nFlareAlpha={alpha}\nFlareScreenSize={size}\n"
        )
    };
    let wide = "MinScale=0.5\nMaxScale=3";
    for (track, text, alpha, size, drawn) in [
        ("mc01", toy("SunFlare48", "1900.000000,1000.000000,1900.000000", 26, 25, 250, wide), 25.0, 250.0, 41.0),
        ("nat10", toy("SunFlare31", "1971.981445,994.909424,2036.647583", 26, 40, 250, wide), 40.0, 250.0, 65.6),
        ("nat16", toy("MoonFlare01", "3620.329590,820.015625,2168.796387", 128, 70, 85, "MinScale=0\nMaxScale=0"), 70.0, 85.0, 114.8),
    ] {
        let f = &sun_flare::flares(&text)[0];
        assert_eq!((f.alpha, f.screen_size), (alpha, size), "{track}");
        let eye = game_render::mat::v3(0.0, 0.0, 0.0);
        let cam = game_render::Camera { eye, at: f.light.scale(-1.0), fov: 85f32.to_radians(), near: 0.05, far: 4000.0, up: None };
        let g = f.glow(&cam, 640, 480, 1.0, 0).unwrap_or_else(|| panic!("{track}: no glow"));
        for v in g.tris.iter().flatten() {
            assert!((v.tint[3] * 128.0 - drawn).abs() < 0.01, "{track}: {:?}", v.tint);
        }
    }
}

/// T62: San Diego's (sx04, the mod's toy) flare, with its keys padded by spaces and tabs and its lines
/// ending in CR LF, reads flareAlpha 50 and flareScreenSize 200 and draws at 82 too. The original on
/// PCSX2's software renderer matches that within 6 % in total on three poses. No disc needed.
#[test]
fn san_diego_flare_draws_at_the_originals_strength() {
    let toy = "[SunFlares]\r\nNumberOfSunFlares=1\r\n\r\n[SunFlare1]\r\nTextureMap=SunFlare20.tga\r\nSaturation=T\r\n\
        Position=-343.628357,857.192261,-81.793823\r\nTargetPosition=448.000000,90.000000,448.000000\r\n\r\n\
        useToyFlareSettings \t= 1\r\nOcclusionSampleSize     \t= 26\r\nFlareRGBA               \t= 128.0, 128.0, 128.0, 0\r\n\
        FlareAlpha              \t= 50\r\nFlareScreenSize         \t= 200\r\n";
    let f = &sun_flare::flares(toy)[0];
    assert_eq!((f.texture.as_str(), f.sample_size, f.alpha, f.screen_size), ("SunFlare20", 26.0, 50.0, 200.0));
    let eye = game_render::mat::v3(0.0, 0.0, 0.0);
    let cam = game_render::Camera { eye, at: f.light.scale(-1.0), fov: 85f32.to_radians(), near: 0.05, far: 4000.0, up: None };
    let g = f.glow(&cam, 640, 480, 1.0, 0).unwrap();
    for v in g.tris.iter().flatten() {
        assert!((v.tint[3] * 128.0 - 82.0).abs() < 0.01, "{:?}", v.tint);
    }
}

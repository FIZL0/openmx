//! B87: a stadium crowd is painted from its own `.atm`, never from a texture whose name merely ends
//! in the crowd's. Atlanta's (sx24) `seats_red` has no `seats_red.pst`, and the bare ending found
//! `amateur_seats_red.pst` first: every supercross crowd drew as opaque red chairs with a few people.
//!
//! The disc test needs the user's disc (`kit.toml`) and says SKIPPED without one.

use game_render::Texture;
use game_render::disc::{Disc, Res};
use game_render::world::{Assets, read_member, read_member_whole};

/// A 1x1 four-bit `.pst` of one colour (PS2 alpha, 0x80 opaque).
fn one_texel(rgba: [u8; 4]) -> Vec<u8> {
    let mut d = vec![0u8; 92 + 1];
    d[0..4].copy_from_slice(&0x0002_0002u32.to_le_bytes());
    d[4..8].copy_from_slice(&0x2eu32.to_le_bytes());
    d[8..12].copy_from_slice(&rgba);
    for (at, v) in [(72, 1u32), (76, 1), (80, 1), (84, 1)] {
        d[at..at + 4].copy_from_slice(&v.to_le_bytes());
    }
    d
}

const PSM: &[u8] = b"[ShaderPass_1]\nmicroProgramName = Vu1StripPrelit.vuo\nTextureMap_1 = seats_red\n\
                     alphaBlendingOnOff = 1\nTextureAnimation = unique\n";

fn stadium() -> Res {
    let mut atm = vec![];
    for v in [1u32, 2, 0] {
        atm.extend_from_slice(&v.to_le_bytes());
    }
    atm.extend(one_texel([0, 0, 255, 0x80]));
    atm.extend(one_texel([0, 255, 0, 0x80]));
    Res::files(vec![
        ("tex/amateur_seats_red.pst".into(), one_texel([200, 10, 20, 0x80])),
        ("tex/seats_red.psm".into(), PSM.to_vec()),
        ("tex/seats_red.atm".into(), atm),
    ])
    .unwrap()
}

#[test]
fn the_crowd_is_its_own_atm_not_a_texture_ending_in_its_name() {
    let archives = [stadium()];
    let mut assets = Assets::default();
    let (t, _) = assets.resolve_whole_first(
        &|f: &str| read_member_whole(&archives, 0, f),
        &|f: &str| read_member(&archives, 0, f),
        "seats_red",
    );
    let rgba = &assets.textures[t.expect("a texture")].rgba;
    assert_eq!(&rgba[0..4], &[0, 0, 255, 255], "the .atm's first frame, not amateur_seats_red.pst");
}

#[test]
fn a_texture_found_only_by_its_ending_is_still_found() {
    // A mod whose texture sits under a longer name than its material asks for keeps the old way.
    let archives = [Res::files(vec![
        ("tex/seats_red.psm".into(), PSM.to_vec()),
        ("tex/amateur_seats_red.pst".into(), one_texel([200, 10, 20, 0x80])),
    ])
    .unwrap()];
    let mut assets = Assets::default();
    let (t, _) = assets.resolve_whole_first(
        &|f: &str| read_member_whole(&archives, 0, f),
        &|f: &str| read_member(&archives, 0, f),
        "seats_red",
    );
    assert_eq!(&assets.textures[t.expect("a texture")].rgba[0..4], &[200, 10, 20, 255]);
}

#[test]
fn every_supercross_crowd_is_its_atm_on_the_disc() {
    let mut disc = match Disc::open_configured() {
        Ok(d) => d,
        Err(why) => return println!("SKIPPED: {why}"),
    };
    // Atlanta's red crowd, and the blue and grey stadiums', whose sparse rows end in the same names.
    for (track, material) in [("sx24", "seats_red"), ("sx02", "seats_blue"), ("sx01", "seats_gray")] {
        let res = disc.res(&format!("tracks\\{track}.res")).unwrap();
        let atm = res.read(&format!("tex\\{material}.atm")).unwrap();
        let want = Texture::parse_animation(&atm).unwrap();
        let archives = [res];
        let mut assets = Assets::default();
        let (t, _) = assets.resolve_whole_first(
            &|f: &str| read_member_whole(&archives, 0, f),
            &|f: &str| read_member(&archives, 0, f),
            material,
        );
        let got = &assets.textures[t.expect("a texture")];
        assert!(got.rgba == want.rgba, "{track}: {material} is not drawn from {material}.atm");
    }
}

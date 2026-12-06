//! B87: animated textures. A stadium crowd's `.atm` frames are all loaded, and played as its
//! `.psm`'s `TextureFrame` animator says: 15 a second, up and back down.
//!
//! The disc test needs the user's disc (`kit.toml`) and says SKIPPED without one.

use game_render::disc::{Disc, Res};
use game_render::texture_anim::{Animator, frames};
use game_render::world::{Assets, read_member, read_member_whole};

const CROWD: &str = "[ShaderPass_1]\nTextureMap_1 = seats_red\nTextureAnimation = unique\nNumAnimators = 1\n\
                     [ShaderPass_1_Animator_1]\nAlgorithm = TextureFrame\nanimatedMapFramesPerSecond = 15\n\
                     animatedMapReverseLoopOnEnd = 1\nanimatedMapLoopOnEndToFrame = 0\n";

#[test]
fn the_crowd_plays_up_and_back_down_at_15_a_second() {
    let a = Animator::of(CROWD).expect("a TextureFrame animator");
    assert_eq!((a.fps, a.reverse, a.loop_to), (15.0, true, 0));
    let shown: Vec<usize> = (0..12).map(|k| a.frame_at(k as f32 / 15.0 + 0.01, 6)).collect();
    assert_eq!(shown, [0, 1, 2, 3, 4, 5, 4, 3, 2, 1, 0, 1]);
}

#[test]
fn without_reverse_the_last_frame_goes_to_the_loop_to_frame() {
    let a = Animator::of(&CROWD.replace("ReverseLoopOnEnd = 1", "ReverseLoopOnEnd = 0").replace("ToFrame = 0", "ToFrame = 2"))
        .unwrap();
    let shown: Vec<usize> = (0..9).map(|k| a.frame_at(k as f32 / 15.0 + 0.01, 5)).collect();
    assert_eq!(shown, [0, 1, 2, 3, 4, 2, 3, 4, 2]);
    let once = Animator::of(&format!("{CROWD}animatedMapLooping = 0\n")).unwrap();
    assert_eq!(Animator { reverse: false, ..once }.frame_at(10.0, 5), 4, "stops on its last frame");
}

#[test]
fn a_material_without_a_texture_frame_animator_is_still() {
    assert_eq!(Animator::of("[ShaderPass_1]\nTextureMap_1 = seats_red\nTextureAnimation = unique\n"), None);
    assert_eq!(Animator::of(&CROWD.replace("TextureFrame", "UVScroll")), None);
    assert_eq!(Animator::of(&CROWD.replace("= 15", "= 0")), None);
}

#[test]
fn a_second_animator_does_not_mix_into_the_texture_frame_one() {
    let two = format!("{CROWD}[ShaderPass_1_Animator_2]\nAlgorithm = UVScroll\nanimatedMapFramesPerSecond = 3\n");
    assert_eq!(Animator::of(&two).map(|a| a.fps), Some(15.0));
    let after = format!("[ShaderPass_1_Animator_0]\nAlgorithm = UVScroll\nanimatedMapReverseLoopOnEnd = 0\n{CROWD}");
    assert_eq!(Animator::of(&after).map(|a| (a.fps, a.reverse)), Some((15.0, true)));
}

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

fn atm(colours: &[[u8; 4]]) -> Vec<u8> {
    let mut d = vec![];
    for v in [1u32, colours.len() as u32, 0] {
        d.extend_from_slice(&v.to_le_bytes());
    }
    for &c in colours {
        d.extend(one_texel(c));
    }
    d
}

fn load(psm: &str, frames: &[[u8; 4]]) -> (Assets, usize) {
    let archives = [Res::files(vec![("tex/seats_red.psm".into(), psm.as_bytes().to_vec()), ("tex/seats_red.atm".into(), atm(frames))]).unwrap()];
    let mut assets = Assets::default();
    let (t, _) = assets.resolve_whole_first(
        &|f: &str| read_member_whole(&archives, 0, f),
        &|f: &str| read_member(&archives, 0, f),
        "seats_red",
    );
    (assets, t.expect("a texture"))
}

#[test]
fn every_frame_of_an_animated_atm_is_loaded_behind_the_first() {
    let colours = [[255, 0, 0, 0x80], [0, 255, 0, 0x80], [0, 0, 255, 0x80]];
    let (assets, t) = load(CROWD, &colours);
    let a = assets.animation(t).expect("frames");
    assert_eq!(a.frames, [t, t + 1, t + 2]);
    for (k, &f) in a.frames.iter().enumerate() {
        assert_eq!(&assets.textures[f].rgba[0..3], &colours[k][0..3]);
    }
    assert_eq!(a.texture_at(1.0 / 15.0 + 0.01), t + 1);
    // Taken into another set, the frames' numbers move with the textures.
    let mut world = Assets::default();
    world.textures.push(assets.textures[0].clone());
    world.take_in(assets, "x:");
    assert_eq!(world.animation(t + 1).expect("moved").frames, [t + 1, t + 2, t + 3]);
}

#[test]
fn an_atm_whose_material_has_no_animator_keeps_one_still_frame() {
    let (assets, t) = load("[ShaderPass_1]\nTextureMap_1 = seats_red\nTextureAnimation = unique\n", &[[255, 0, 0, 0x80], [0, 255, 0, 0x80]]);
    assert!(assets.animation(t).is_none());
    assert_eq!(assets.textures.len(), 1);
}

#[test]
fn atlantas_crowd_has_six_frames_on_the_disc() {
    let mut disc = match Disc::open_configured() {
        Ok(d) => d,
        Err(why) => return println!("SKIPPED: {why}"),
    };
    let res = disc.res("tracks\\sx24.res").unwrap();
    assert_eq!(frames(&res.read("tex\\seats_red.atm").unwrap()).len(), 6);
    let archives = [res];
    let mut assets = Assets::default();
    let (t, _) = assets.resolve_whole_first(
        &|f: &str| read_member_whole(&archives, 0, f),
        &|f: &str| read_member(&archives, 0, f),
        "seats_red",
    );
    let a = assets.animation(t.expect("a texture")).expect("seats_red is animated");
    assert_eq!(a.frames.len(), 6);
    assert_eq!((a.animator.fps, a.animator.reverse), (15.0, true));
    assert!(assets.textures[a.frames[0]].rgba != assets.textures[a.frames[1]].rgba, "the frames differ");
}

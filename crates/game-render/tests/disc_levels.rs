//! B104: a texture's smaller levels as the original reads them. An animated (`.atm`) texture's frames
//! each keep the disc's own levels, as a `.pst` does (B101a): sx24's `seats_red` read box levels a
//! few greys brighter than the disc's. And a replaced texture (Upscaled Textures) counts the depth
//! rule's level from the disc's size, not from its own larger one.

use game_render::pst::Texture;
use game_render::world::Assets;
use std::sync::{Arc, Mutex};

/// The replacement source is one per process: the tests here take turns with it.
static SOURCE: Mutex<()> = Mutex::new(());

/// The GS's order of a 256-colour palette's entries.
fn unswizzle(i: usize) -> usize {
    (i & !0x18) | ((i & 0x08) << 1) | ((i & 0x10) >> 1)
}

/// A 256-colour `.pst` of mips (width, height, index), the smallest first, every pixel of a mip that
/// index; index `i` is grey `i * 10`.
fn eight_bit(mips: &[(u32, u32, u8)]) -> Vec<u8> {
    let mut d = vec![0u8; 1036];
    d[0..4].copy_from_slice(&0x0002_0002u32.to_le_bytes());
    d[4..8].copy_from_slice(&0x28u32.to_le_bytes());
    for i in 0..8 {
        let at = 8 + 4 * unswizzle(i);
        d[at..at + 4].copy_from_slice(&[i as u8 * 10, i as u8 * 10, i as u8 * 10, 0x80]);
    }
    d[1032..1036].copy_from_slice(&(mips.len() as u32).to_le_bytes());
    for &(w, h, p) in mips {
        for v in [h, w, w * h, 0] {
            d.extend(v.to_le_bytes());
        }
        d.extend(std::iter::repeat_n(p, (w * h) as usize));
    }
    d
}

fn atm(frames: &[Vec<u8>]) -> Vec<u8> {
    let mut d = vec![];
    for v in [1u32, frames.len() as u32, 0] {
        d.extend_from_slice(&v.to_le_bytes());
    }
    frames.iter().for_each(|f| d.extend_from_slice(f));
    d
}

const CROWD: &[u8] = b"[ShaderPass_1]\nTextureMap_1 = seats_red\nTextureAnimation = unique\nNumAnimators = 1\n\
    [ShaderPass_1_Animator_1]\nAlgorithm = TextureFrame\nanimatedMapFramesPerSecond = 15\n\
    animatedMapReverseLoopOnEnd = 1\nanimatedMapLoopOnEndToFrame = 0\n";

#[test]
fn an_animated_textures_frames_keep_the_discs_own_levels() {
    let _turn = SOURCE.lock().unwrap_or_else(|e| e.into_inner());
    // Each frame's level 1 is not the box filter of its level 0: grey 30 and 50 under 10 and 40.
    let file = atm(&[eight_bit(&[(1, 1, 7), (2, 2, 3), (4, 4, 1)]), eight_bit(&[(1, 1, 6), (2, 2, 5), (4, 4, 4)])]);
    let read = |f: &str| match f {
        "seats_red.psm" => Some(CROWD.to_vec()),
        "seats_red.atm" => Some(file.clone()),
        _ => None,
    };
    let mut assets = Assets::default();
    let first = assets.resolve(&read, "seats_red").0.expect("the first frame");
    let frames = assets.animation(first).expect("two frames").frames.clone();
    assert_eq!(frames.len(), 2);
    for (&t, (grey, smallest)) in frames.iter().zip([(30, 70), (50, 60)]) {
        let levels = assets.levels(t).expect("the frame's own levels");
        assert_eq!(levels.iter().map(|l| (l.width, l.height)).collect::<Vec<_>>(), [(2, 2), (1, 1)], "frame {t}");
        assert_eq!(&levels[0].rgba[0..4], &[grey, grey, grey, 255], "frame {t}");
        assert_eq!(&levels[1].rgba[0..4], &[smallest, smallest, smallest, 255], "frame {t}");
        assert_eq!(assets.upscaled(t), 0, "no replacement");
    }
}

#[test]
fn a_replaced_textures_level_counts_from_the_discs_size() {
    let _turn = SOURCE.lock().unwrap_or_else(|e| e.into_inner());
    let disc = eight_bit(&[(1, 1, 3), (2, 2, 2), (4, 4, 1)]);
    let same = eight_bit(&[(1, 1, 5), (2, 2, 5), (4, 4, 5)]);
    let key = game_render::replace::key(&Texture::parse(&disc).unwrap());
    // Four times the disc's 4x4: 16x16.
    let big = Texture { width: 16, height: 16, rgba: vec![90; 16 * 16 * 4] };
    let swap = big.clone();
    game_render::replace::set(Some(Arc::new(move |k: &str, _: &dyn Fn() -> Vec<String>| (k == key).then(|| swap.clone()))));
    let read = |f: &str| match f {
        "rails.psm" => Some(b"[ShaderPass_1]\nTextureMap_1 = rails\n".to_vec()),
        "plain.psm" => Some(b"[ShaderPass_1]\nTextureMap_1 = plain\n".to_vec()),
        "rails.pst" => Some(disc.clone()),
        "plain.pst" => Some(same.clone()),
        _ => None,
    };
    let mut assets = Assets::default();
    let rails = assets.resolve(&read, "rails").0.unwrap();
    let plain = assets.resolve(&read, "plain").0.unwrap();
    game_render::replace::set(None);
    assert_eq!(assets.textures[rails].width, 16, "replaced");
    assert_eq!(assets.upscaled(rails), 2, "16 halves twice to the disc's 4");
    assert!(assets.levels(rails).is_none(), "a replacement's levels are made from it");
    assert_eq!(assets.upscaled(plain), 0, "the disc's own picture");
    assert!(assets.levels(plain).is_some());
    // A replacement put in while the ride runs counts from the disc's size too.
    let key = assets.key_of(plain).unwrap().to_string();
    let bigger = Texture { width: 32, height: 32, rgba: vec![90; 32 * 32 * 4] };
    assert_eq!(assets.replace_keyed(&key, &bigger), [plain]);
    assert_eq!(assets.upscaled(plain), 3);
}

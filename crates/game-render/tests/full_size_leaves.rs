//! B150: a material whose `.psm` names no `MipMap_1` (MX vs. ATV's `nat03eco.psm`, Glamis' bushes)
//! is read by the original at its texture's full size only: the GS has no levels to go to. The
//! GPU path read the texture's smaller levels by the pixel's footprint, whose alpha the averaging
//! thins under the material's test, so a bush's leaf edges broke into single pixels where the
//! original's stay solid (journal/2026-12-10-R94-glamis-plant-edges).

mod lod_walk;

use game_render::world::{Assets, Surface};
use game_render::Texture;
use lod_walk::*;

/// Leaves of two by two texels, every other one clear: at the full size and the first level down
/// half the texels are leaf, two levels down every texel is half alpha.
fn chequer(size: usize) -> Texture {
    let mut rgba = vec![0u8; size * size * 4];
    for y in 0..size {
        for x in 0..size {
            let leaf = (x / 2 + y / 2) % 2 == 0;
            rgba[(y * size + x) * 4..][..4].copy_from_slice(&if leaf { [60, 110, 40, 255] } else { [60, 110, 40, 0] });
        }
    }
    Texture { width: size, height: size, rgba }
}

/// A card of [`chequer`] leaves drawn by `surface` where it is 48 pixels across, its 256 texels
/// five to a pixel (a footprint past level 2): the share of its pixels drawn.
fn coverage_far(surface: Surface) -> Option<f32> {
    let mut shooter = Shooter::new()?;
    let mut assets = Assets::default();
    assets.textures.push(chequer(256));
    let frames = walk_card(&mut shooter, &mut assets, 0, surface, 4.0, (48.0, 48.4), 1);
    let p = frames.iter().flat_map(|(_, p)| p).find(|p| p.area > 0 && !p.cut).copied().expect("the card is in the frame");
    println!("{} of {} pixels drawn", p.covered, p.area);
    Some(p.coverage())
}

/// Glamis' bush material as the port reads it (blended, alpha over 120 of 128, no levels): far off,
/// the card still draws its leaves, read from the full size, where its smaller levels' half alpha
/// fails the test everywhere and drew nothing.
#[test]
fn a_blended_cut_out_with_no_levels_keeps_its_leaves_far_off() {
    let bush = Surface { cutoff: 242, blend: true, ..Surface::default() };
    assert!(!bush.lod.reads_levels(), "the bush material names no levels");
    let Some(c) = coverage_far(bush) else { return };
    assert!(c > 0.2, "leaves drawn from the full size: {c:.3} of the card");
}

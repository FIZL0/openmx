//! B153: MX vs. ATV draws its plant models with an alpha test of its own. T58's GS dump of Glamis
//! has the plant draw's TEST at ATE 1, greater, AREF 64, fail keep, where `nat03eco.psm` names no
//! `alphaTestOnOff` and `alphaReferenceValue = 120`. The port read the `.psm` and tested greater
//! than 120 (cutoff 242), which dropped the leaf texels of alpha 65 to 120: the speckle.

use game_render::eco::{self, FOLIAGE_CUTOFF, MXVATV_PLANT_CUTOFF};
use game_render::scene::{Material, Scene};
use game_render::world::Surface;

/// `nat03eco.psm`, Glamis's plants.
const NAT03ECO: &str = "[ShaderPass_1]\nmicroProgramName = Vu1StripDiffuse.vuo\nTextureMap_1 = nat03eco\n\
                        alphaBlendingOnOff = 1\nalphaReferenceValue = 120\n";

fn surface(text: &str) -> Surface {
    Surface::of(&Material::parse(text))
}

#[test]
fn the_plant_cutoff_is_the_dumps_test_as_a_psm_would_say_it() {
    // ATE 1, ATST 6 (greater), AREF 64: what the GS drew the plants with.
    let gs = surface("[ShaderPass_1]\nalphaTestOnOff = 1\nalphaTestMethod = 6\nalphaReferenceValue = 64\n");
    assert_eq!(gs.cutoff, MXVATV_PLANT_CUTOFF);
    assert_eq!(MXVATV_PLANT_CUTOFF, 130);
}

#[test]
fn an_mxvatv_plant_is_tested_at_64_not_at_its_psms_120() {
    let read = surface(NAT03ECO);
    assert_eq!(read.cutoff, 242, "the .psm alone, as MX Unleashed reads it");
    let plant = eco::mxvatv_plant_test(read, false);
    assert_eq!((plant.cutoff, plant.depth_cutoff, plant.blend, plant.depth_write), (130, 0, true, true));
    // Its cut-out copy (`--foliage cutout`) keeps the cut-out's half where that is higher.
    let cut = eco::mxvatv_plant_test(eco::cut_out(read), true);
    assert_eq!(cut.cutoff, MXVATV_PLANT_CUTOFF.max(FOLIAGE_CUTOFF));
    assert!(cut.keep_coverage && !cut.blend);
    // A plant material that turns the test off keeps drawing every texel.
    let off = surface(&format!("{NAT03ECO}alphaTestOnOff = 0\n"));
    assert_eq!(eco::mxvatv_plant_test(off, false).cutoff, 0);
}

#[test]
fn only_a_scene_with_mxvatvs_plant_scales_takes_the_plant_test() {
    // The grove tests its plants as MX vs. ATV's where the scene names `EcoAmbientScale` or
    // `EcoDiffuseScale`, as it lights them (B149); MX Unleashed's scenes name neither, so their
    // plants keep their `.psm`'s test.
    assert!(Scene::parse("[Environment]\nEcosystemFile = free06.eco\n").eco_scale.is_none());
    assert!(Scene::parse("[Environment]\nEcoAmbientScale = 1, 1, 1\n").eco_scale.is_some());
    // An MX Unleashed material is read as before.
    assert_eq!(surface(NAT03ECO).cutoff, 242);
}

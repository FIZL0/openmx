//! B158: MX vs. ATV's plant models fade out as the original's (T67, 0x004730a0 in SLUS-21104's
//! game overlay): from fade byte 32 to 128 the model's alpha and its alpha reference scale by
//! `k = min(1, (128 - f)/96)`, so the reference is `64·k`.

use game_render::eco::{self, Ecosystem, Grove, Lod, Part, Species};
use game_render::mat::v3;
use game_render::world::{Assets, Camera};

#[test]
fn the_plant_reference_fades_as_the_originals() {
    for (f, k, aref) in [(0u8, 1.0f32, 64u8), (32, 1.0, 64), (80, 0.5, 32), (128, 0.0, 0)] {
        assert_eq!(eco::mxvatv_plant_fade(f), k, "k at fade byte {f}");
        assert_eq!(eco::mxvatv_plant_reference(f), aref, "AREF at fade byte {f}");
    }
    assert_eq!(eco::mxvatv_plant_reference(32), eco::MXVATV_PLANT_REFERENCE);
    // In between it falls in a line: 128 - 4/3·(56 - 32) = 96, so 48.
    assert_eq!(eco::mxvatv_plant_reference(56), 48);
}

/// One made-up bush at each of `distances` feet along +x from a camera at the origin looking along
/// it, at the 77 degrees the rule's distance is measured at, and Glamis's `EcoDistance3D` 200 and
/// `EcoDistance2D` 300: fade byte `128·(d - 200)/100`.
fn bushes(distances: &[f32], fades: bool) -> Vec<(f32, f32)> {
    let species = Species {
        model: "Made_Bush".into(),
        billboard: "Made_Billboard.tga".into(),
        height: [4.0; 3],
        width: [4.0; 3],
        uv: [0.0, 1.0, 0.0, 1.0],
        trunk_u: 0.5,
        solids: vec![],
    };
    let plants = distances.iter().map(|&d| eco::Plant { species: 0, pos: v3(d, 0.0, 0.0), height: 4.0, width: 4.0, snap: false }).collect();
    let e = Ecosystem { version: 3, species: vec![species], shrubbery: None, probability: None, plants };
    let mut assets = Assets::default();
    let mut grove = Grove::new(e, 200.0, 300.0, &[], &mut assets);
    grove.lod = Lod::Original;
    grove.fades_models = fades;
    let camera = Camera { eye: v3(0.0, 2.0, 0.0), at: v3(1.0, 2.0, 0.0), fov: 0.9, near: 0.5, far: 4000.0, up: None };
    let mut out = Vec::new();
    grove.draws(&camera, 77.0, 4000.0, &mut out);
    // Each model's distance and alpha.
    out.iter().filter(|d| d.part == Part::Model).map(|d| (d.at.0[3][0], d.alpha)).collect()
}

#[test]
fn an_mxvatv_grove_fades_its_models_out_by_the_fade_byte() {
    // Fade bytes 0 (near), 16, 32, 80 and 120; at 300 and past it the picture alone.
    let got = bushes(&[100.0, 212.5, 225.0, 262.5, 293.75, 310.0], true);
    let want = [(100.0, 1.0), (212.5, 1.0), (225.0, 1.0), (262.5, 0.5), (293.75, 8.0 / 96.0)];
    assert_eq!(got.len(), want.len(), "{got:?}");
    for ((d, a), (wd, wa)) in got.iter().zip(want) {
        assert_eq!(*d, wd);
        assert!((a - wa).abs() < 1e-6, "model at {d} ft: alpha {a}, want {wa}");
    }
}

#[test]
fn a_grove_of_the_other_game_keeps_its_models_solid() {
    let got = bushes(&[100.0, 262.5, 293.75], false);
    assert!(got.len() == 3 && got.iter().all(|&(_, a)| a == 1.0), "{got:?}");
}

/// F121: the software renderer has no see-through pass, so it dissolves a fading MX vs. ATV model
/// by the trees' pattern to its alpha; a solid model, a picture and a model the smooth rule already
/// dissolves keep their own cover.
#[test]
fn the_software_renderer_thins_a_fading_model_to_its_alpha() {
    use game_render::mat::M4;
    use game_render::world::soft_cover;
    let draw = |part: Part, alpha: f32, cover: f32| eco::Draw { model: "Made_Bush", at: M4::IDENTITY, alpha, cover, species: 0, part, cut: false };
    assert_eq!(soft_cover(&draw(Part::Model, 0.5, 1.0)), 0.5);
    assert_eq!(soft_cover(&draw(Part::Model, 8.0 / 96.0, 1.0)), 8.0 / 96.0);
    assert_eq!(soft_cover(&draw(Part::Model, 1.0, 1.0)), 1.0);
    assert_eq!(soft_cover(&draw(Part::Model, 1.0, 0.25)), 0.25);
    assert_eq!(soft_cover(&draw(Part::Billboard, 0.5, 1.0)), 1.0);
    assert_eq!(soft_cover(&draw(Part::Matched, 1.0, -0.5)), -0.5);
    // Over the fade band, as `Grove::draws` gives them: thinned in step with the GPU's alpha.
    for (d, a) in bushes(&[100.0, 262.5, 293.75], true) {
        assert_eq!(soft_cover(&draw(Part::Model, a, 1.0)), a, "model at {d} ft");
    }
}

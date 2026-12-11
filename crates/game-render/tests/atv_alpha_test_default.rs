//! B153: a `.psm` that names no `alphaTestOnOff` takes its game's default material. MX vs. ATV's
//! default has the alpha test off (R97: ATE 0 in the descriptor at `0x16c7f0`), so every texel is
//! drawn, blended, and writes depth; MX Unleashed's has it on (V54), as before.

use game_render::scene::{Material, MaterialGame};
use game_render::world::{Assets, Surface};

/// `nat03eco.psm`, Glamis's plants: a blend and a reference of 120, and no `alphaTestOnOff`.
const NAT03ECO: &str = "[ShaderPass_1]\nmicroProgramName = Vu1StripDiffuse.vuo\nTextureMap_1 = nat03eco\n\
                        alphaBlendingOnOff = 1\nalphaReferenceValue = 120\n";

fn surface(text: &str, game: MaterialGame) -> Surface {
    Surface::of(&Material::parse_for(text, game))
}

#[test]
fn mxvatv_draws_every_texel_of_a_material_with_no_test_named() {
    let s = surface(NAT03ECO, MaterialGame::MxvAtv);
    assert_eq!((s.cutoff, s.depth_cutoff, s.blend, s.depth_write), (0, 0, true, true));
}

#[test]
fn mx_unleashed_still_tests_a_material_with_no_test_named() {
    // Greater than 120: 242 in the decoder's doubled alpha.
    let s = surface(NAT03ECO, MaterialGame::MxUnleashed);
    assert_eq!((s.cutoff, s.depth_cutoff, s.blend, s.depth_write), (242, 0, true, true));
    // `Material::parse` is MX Unleashed's.
    assert_eq!(Surface::of(&Material::parse(NAT03ECO)).cutoff, 242);
}

#[test]
fn a_named_test_is_the_same_in_both_games() {
    let on = format!("{NAT03ECO}alphaTestOnOff = 1\n");
    let off = format!("{NAT03ECO}alphaTestOnOff = 0\n");
    for game in [MaterialGame::MxUnleashed, MaterialGame::MxvAtv] {
        assert_eq!(surface(&on, game).cutoff, 242, "{game:?}");
        assert_eq!(surface(&off, game).cutoff, 0, "{game:?}");
    }
    // A two-texture pass reads `alphaTestOnOff_1`; with none, MX vs. ATV's default too.
    let two = "[ShaderPass_1]\ntotalTextureMaps = 2\nalphaReferenceValue_1 = 120\n";
    assert_eq!(surface(two, MaterialGame::MxvAtv).cutoff, 0);
    assert_eq!(surface(two, MaterialGame::MxUnleashed).cutoff, 242);
}

#[test]
fn assets_resolve_a_material_by_the_game_they_are_set_to() {
    let read = |file: &str| (file == "nat03eco.psm").then(|| NAT03ECO.as_bytes().to_vec());
    let mut assets = Assets::default();
    assert_eq!(assets.resolve(&read, "nat03eco").1.cutoff, 242);
    assets.set_material_game(MaterialGame::MxvAtv);
    assert_eq!(assets.resolve(&read, "nat03eco").1.cutoff, 0);
    // The bike's own models, loaded with the map's archives last, stay MX Unleashed's (MD67).
    assets.own(1);
    assert_eq!(assets.resolve(&read, "nat03eco").1.cutoff, 242);
    assets.own(0);
    assets.set_material_game(MaterialGame::MxUnleashed);
    assert_eq!(assets.resolve(&read, "nat03eco").1.cutoff, 242);
}

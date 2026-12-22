//! B158: MX vs. ATV's plant models fade out as the original's (T67, 0x004730a0 in SLUS-21104's
//! game overlay): from fade byte 32 to 128 the model's alpha and its alpha reference scale by
//! `k = min(1, (128 - f)/96)`, so the reference is `64·k`.

mod lod_walk;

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

/// F121, then B164: the software renderer lays a fading MX vs. ATV model see-through at its alpha,
/// as the GPU's see-through copy, and keeps its pattern's cover (F121 thinned the cover to the
/// alpha, which broke the leaves into a dither); a solid model and a picture are laid solid, and a
/// model the smooth rule dissolves keeps its own cover.
#[test]
fn the_software_renderer_lays_a_fading_model_at_its_alpha() {
    use game_render::mat::M4;
    use game_render::world::{soft_cover, soft_see};
    let draw = |part: Part, alpha: f32, cover: f32| eco::Draw { model: "Made_Bush", at: M4::IDENTITY, alpha, cover, species: 0, part, cut: false };
    let both = |d: eco::Draw| (soft_cover(&d), soft_see(&d));
    assert_eq!(both(draw(Part::Model, 0.5, 1.0)), (1.0, 0.5));
    assert_eq!(both(draw(Part::Model, 8.0 / 96.0, 1.0)), (1.0, 8.0 / 96.0));
    assert_eq!(both(draw(Part::Model, 1.0, 1.0)), (1.0, 1.0));
    assert_eq!(both(draw(Part::Model, 1.0, 0.25)), (0.25, 1.0));
    assert_eq!(both(draw(Part::Billboard, 0.5, 1.0)), (1.0, 1.0));
    assert_eq!(both(draw(Part::Matched, 1.0, -0.5)), (-0.5, 1.0));
    // Over the fade band, as `Grove::draws` gives them: laid at the GPU's alpha.
    for (d, a) in bushes(&[100.0, 262.5, 293.75], true) {
        assert_eq!(both(draw(Part::Model, a, 1.0)), (1.0, a), "model at {d} ft");
    }
}

/// A made-up leaf atlas with soft alpha, as `Nat03eco.pst` has (B160's): texel by texel, alpha
/// anywhere from clear to solid, and a colour of its own. Seeded, so every run is the same picture.
fn soft_leaves(size: usize) -> game_render::Texture {
    let mut seed = 0x2545_f491u32;
    let mut rand = move || {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        seed
    };
    let rgba = (0..size * size).flat_map(|_| {
        let g = 60 + (rand() % 150) as u8;
        [g / 2, g, g / 3, (rand() % 256) as u8]
    });
    game_render::Texture { width: size, height: size, rgba: rgba.collect() }
}

/// B164: a fading model drawn by the software renderer as the GPU draws it, a see-through copy
/// blended at its alpha, not dissolved by the trees' pattern (F121's), which broke its leaves into
/// a dither. B160's soft-leaf card under Glamis' bush material at alpha 0.5, the GPU's Actor at 0.5
/// against the software path's draw, pixel by pixel: dissolved, 177 levels apart (red, green and
/// blue summed); blended, under 8.
#[test]
fn a_fading_bush_draws_see_through_as_the_gpus() {
    use game_render::gpu::{Actor, Renderer, Scene3, Target, View};
    use game_render::raster::Frame;
    use game_render::scene::{Material, Placement};
    use game_render::world::{Lighting, Surface};
    use lod_walk::*;
    const NAT03ECO: &str = "[ShaderPass_1]\nmicroProgramName = Vu1StripDiffuse.vuo\nTextureMap_1 = nat03eco\n\
                            alphaBlendingOnOff = 1\nalphaReferenceValue = 120\n";
    let alpha = 0.5;
    let mut gpu = match Renderer::headless() {
        Ok(r) => r,
        Err(why) => return println!("SKIPPED: {why}"),
    };
    let mut assets = Assets::default();
    assets.textures.push(soft_leaves(512));
    let side = 4.0;
    let bush = eco::mxvatv_plant_test(Surface::of(&Material::parse(NAT03ECO)), false);
    let name = card(&mut assets, 0, bush, side);
    let (at, look) = (v3(10.0, 5.0, 20.0), v3(0.6, -0.1, 0.8).norm());
    let placement = Placement { model: name.clone(), pos: at, look, up: v3(0.0, 1.0, 0.0) };
    let scene = bare_scene();
    gpu.set_graphics(game_render::world::Graphics::Full);
    gpu.set_sky(None);
    gpu.set_scene(&scene);
    gpu.upload_all(&assets);
    let light = Lighting::of(&scene);
    let camera = Camera { eye: at.sub(look.scale(card_distance(side, 400.0))), at, fov: FOV, near: 0.25, far: 20000.0, up: None };
    let texture = gpu.offscreen(W, H);
    let view = texture.create_view(&Default::default());
    let actors = [Actor { model: &name, at: placement.transform(), pose: None, lod_from: None, alpha, casts: false }];
    let views = [View { rect: [0, 0, W, H], camera: &camera, actors: &actors }];
    let target = Target { view: &view, size: (W, H), frame: [0, 0, W, H], scale: 1 };
    gpu.render(&target, &assets, &Scene3 { views: &views, poses: &[], overlay: &[], sprites: &[], light: &light });
    let shot = gpu.read(&texture);
    let (w, h) = (W as usize, H as usize);
    let mut frame = Frame::new(w, h, BACKDROP);
    let vp = camera.view_projection(w, h);
    let draw = eco::Draw { model: &name, at: placement.transform(), alpha, cover: 1.0, species: 0, part: Part::Model, cut: false };
    let (cover, see) = (game_render::world::soft_cover(&draw), game_render::world::soft_see(&draw));
    assert_eq!((cover, see), (1.0, alpha), "every pixel, laid at the alpha");
    game_render::world::draw_model_seen(&mut frame, &assets.models[&name], &assets, draw.at, vp, camera.eye, &light, cover, see);
    let drawn = |p: &[u8]| p.iter().zip(BACKDROP).map(|(&a, b)| (a as i32 - b as i32).abs()).sum::<i32>() > 30;
    let (mut apart, mut pixels) = (0.0, 0);
    for (g, s) in shot.chunks_exact(3).zip(frame.color.chunks_exact(3)) {
        if drawn(g) || drawn(s) {
            apart += g.iter().zip(s).map(|(&a, &b)| (a as f32 - b as f32).abs()).sum::<f32>();
            pixels += 1;
        }
    }
    let apart = apart / pixels.max(1) as f32;
    println!("{pixels} pixels drawn, {apart:.1} levels apart (red, green and blue summed)");
    assert!(pixels > 1000, "the card is in the frame");
    assert!(apart < 8.0, "{apart:.1} levels apart a pixel");
}

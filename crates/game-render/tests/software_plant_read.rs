//! B157: the software renderer read every texture at its full size, by its nearest texel, so MX vs.
//! ATV's bushes on Glamis (nat03) under the Crisp foliage broke into single dots at a distance: a
//! pixel's centre landed on a leaf or a hole by chance. The GPU reads smaller levels that keep the
//! full size's coverage (V58) and drew them solid. The software path now reads such cut-outs from
//! coverage-kept levels too (`soft_levels`), picked by the triangle's size on screen.
//!
//! B160: under `--foliage original` those bushes are blended, with no levels in their `.psm`, and the
//! GPU reads them bilinearly at their full size (B150). The software path read their nearest texel,
//! so their soft leaf alpha broke into bright dots and holes; it now reads them bilinearly too.

mod lod_walk;

use game_render::eco;
use game_render::mat::{M4, V3};
use game_render::psg::{Model, Tri, Vertex};
use game_render::pst::Texture;
use game_render::raster::Frame;
use game_render::scene::{Material, Shading};
use game_render::soft_levels::{coverage_levels, level_of};
use game_render::world::{Assets, Lighting, Loaded, Surface, draw_model};

/// `nat03eco.psm`, Glamis's plants.
const NAT03ECO: &str = "[ShaderPass_1]\nmicroProgramName = Vu1StripDiffuse.vuo\nTextureMap_1 = nat03eco\n\
                        alphaBlendingOnOff = 1\nalphaReferenceValue = 120\n";

/// A `side`-pixel square frame filled by one quad of `texture` under `surface`: how many pixels came
/// out full white, and how many partly white.
fn quad(texture: Texture, surface: Surface, side: usize) -> (usize, usize) {
    let mut assets = Assets::default();
    assets.textures.push(texture);
    let v = |x: f32, y: f32, u: f32, w: f32| Vertex {
        pos: V3 { x, y, z: 0.5 },
        normal: V3 { x: 0.0, y: 0.0, z: 1.0 },
        uv: [u, w],
        color: [128, 128, 128, 255],
        ..Vertex::default()
    };
    let (a, b, c, d) = (v(-1.0, -1.0, 0.0, 1.0), v(1.0, -1.0, 1.0, 1.0), v(1.0, 1.0, 1.0, 0.0), v(-1.0, 1.0, 0.0, 0.0));
    let loaded = Loaded {
        model: Model { nodes: Vec::new(), materials: Vec::new(), meshes: Vec::new(), groups: 1, group_distance: Vec::new() },
        tris: vec![Tri { v: [a, b, c], material: 0 }, Tri { v: [a, c, d], material: 0 }],
        textures: vec![Some(0)],
        surfaces: vec![Surface { shading: Shading::Prelit, ..surface }],
        radius: 2.0,
    };
    let light = Lighting {
        sun: V3 { x: 0.0, y: -1.0, z: 0.0 },
        sun_color: [0.0; 3],
        ambient: [1.0; 3],
        fog_color: [0; 3],
        fog_near: 1e6,
        fog_far: 2e6,
    };
    let mut frame = Frame::new(side, side, [0, 0, 0]);
    draw_model(&mut frame, &loaded, &assets, M4::IDENTITY, M4::IDENTITY, V3 { x: 0.0, y: 0.0, z: -1.0 }, &light);
    let px: Vec<u8> = frame.color.chunks_exact(3).map(|p| p[0]).collect();
    (px.iter().filter(|&&p| p == 255).count(), px.iter().filter(|&&p| p > 0 && p < 255).count())
}

/// A 64x64 white texture whose leaves are one texel in every 4x4: alpha 255 at `(4i + 1, 4j + 1)`
/// and 0 elsewhere, a sixteenth of it drawn.
fn sparse_leaves() -> Texture {
    let rgba = (0..64 * 64).flat_map(|i| [255, 255, 255, if i % 64 % 4 == 1 && i / 64 % 4 == 1 { 255 } else { 0 }]).collect();
    Texture { width: 64, height: 64, rgba }
}

#[test]
fn a_far_crisp_bush_keeps_its_leaves_where_the_nearest_full_size_texel_lost_them_all() {
    // Glamis' bushes under the Crisp foliage (the default): a cut-out that keeps its coverage.
    let crisp = eco::mxvatv_plant_test(eco::cut_out(Surface::of(&Material::parse(NAT03ECO))), true);
    assert!(crisp.keep_coverage);
    // 64 texels squeezed into each of 8x8 pixels: every pixel's centre lands on a hole of the full
    // size, so read there the bush drew nothing (B157's dots, at their worst). Its level of one
    // texel a pixel keeps a sixteenth drawn, as the full size has.
    let (drawn, part) = quad(sparse_leaves(), crisp, 8);
    assert_eq!((drawn, part), (4, 0), "a sixteenth of 64 pixels, all or nothing");
    // Up close the full size is read, texel for texel.
    let (near, _) = quad(sparse_leaves(), crisp, 64);
    assert_eq!(near, 256);
    // A cut-out that does not keep its coverage still reads its full size's nearest texel.
    assert_eq!(quad(sparse_leaves(), Surface::default(), 8), (0, 0));
}

#[test]
fn each_level_passes_as_much_as_the_full_size() {
    let levels = coverage_levels(&sparse_leaves(), 128);
    assert_eq!(levels.iter().map(|l| l.width).collect::<Vec<_>>(), [64, 32, 16, 8, 4, 2, 1]);
    for l in &levels[..5] {
        let drawn = l.rgba.chunks_exact(4).filter(|p| p[3] == 255).count();
        assert_eq!(drawn * 16, l.width * l.height, "{}x{}: a sixteenth drawn", l.width, l.height);
        assert!(l.rgba.chunks_exact(4).all(|p| p[3] == 0 || p[3] == 255), "all or nothing");
        assert!(l.rgba.chunks_exact(4).filter(|p| p[3] == 255).all(|p| p[..3] == [255, 255, 255]), "the leaves' colour");
    }
}

#[test]
fn a_triangle_reads_the_level_of_about_one_texel_a_pixel() {
    assert_eq!(level_of(1.0, 1.0, 10), 0);
    assert_eq!(level_of(4.0, 1.0, 10), 1);
    assert_eq!(level_of(64.0, 1.0, 10), 3);
    assert_eq!(level_of(64.0, 1.0, 2), 2, "never past the smallest");
    assert_eq!(level_of(0.5, 1.0, 10), 0, "magnified: the full size");
    assert_eq!(level_of(0.0, 0.0, 10), 0);
}

/// Glamis' bush material under `--foliage original`: blended, tested as MX vs. ATV's plant draw.
fn original_bush() -> Surface {
    eco::mxvatv_plant_test(Surface::of(&Material::parse(NAT03ECO)), false)
}

#[test]
fn a_bush_under_the_original_foliage_reads_its_full_size_bilinearly() {
    let bush = original_bush();
    assert!(bush.blend && !bush.keep_coverage && !bush.lod.reads_levels());
    assert!(game_render::world::reads_smooth(&bush));
    // Two texels, white and black, magnified to 16 pixels: read bilinearly, the pixels between are grey.
    let stripes = Texture { width: 2, height: 1, rgba: vec![255, 255, 255, 255, 0, 0, 0, 255] };
    let (white, grey) = quad(stripes.clone(), bush, 16);
    assert!(grey > 64, "{grey} grey pixels");
    // Wrapped, the left edge mixes with the black texel across the far edge; clamped along u, as
    // the GPU clamps, its first quarter stays white.
    assert_eq!(white, 0, "wrapped: no pure white");
    let (held, _) = quad(stripes.clone(), Surface { clamp: [true, false], ..bush }, 16);
    assert!(held >= 48, "clamped: {held} white pixels at the edge");
    // A material the GPU reads by its levels keeps the nearest texel: only white and black.
    let mut levels = bush;
    levels.lod.levels = 1;
    assert!(!game_render::world::reads_smooth(&levels));
    assert_eq!(quad(stripes, levels, 16).1, 0);
}

/// A made-up leaf atlas with soft alpha, as `Nat03eco.pst` has: texel by texel, alpha anywhere from
/// clear to solid, and a colour of its own. Seeded, so every run is the same picture.
fn soft_leaves(size: usize) -> Texture {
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
    Texture { width: size, height: size, rgba: rgba.collect() }
}

/// B160's check on one card: Glamis' bush under the original foliage, three texels squeezed into a
/// pixel as the hill bushes at centre-e are, drawn by the software renderer and by the GPU, pixel by
/// pixel alike. Read at the nearest texel, this card was 140 levels apart a pixel (red, green and
/// blue summed; Glamis' own `Nat03eco.pst` 55); read bilinearly, 3.
#[test]
fn a_far_bush_under_the_original_foliage_draws_as_the_gpus() {
    use game_render::mat::v3;
    use game_render::scene::Placement;
    use game_render::world::Camera;
    use lod_walk::*;
    let Some(mut shooter) = Shooter::new() else { return };
    let mut assets = Assets::default();
    assets.textures.push(soft_leaves(512));
    let side = 4.0;
    let name = card(&mut assets, 0, original_bush(), side);
    let (at, look) = (v3(10.0, 5.0, 20.0), v3(0.6, -0.1, 0.8).norm());
    let placement = Placement { model: name.clone(), pos: at, look, up: v3(0.0, 1.0, 0.0) };
    let mut scene = bare_scene();
    scene.models = vec![placement.clone()];
    shooter.gpu.set_scene(&scene);
    let light = Lighting::of(&scene);
    let camera = Camera { eye: at.sub(look.scale(card_distance(side, 170.0))), at, fov: FOV, near: 0.25, far: 20000.0, up: None };
    let gpu = shooter.shoot(&assets, &light, &camera);
    let (w, h) = (W as usize, H as usize);
    let mut frame = Frame::new(w, h, BACKDROP);
    draw_model(&mut frame, &assets.models[&name], &assets, placement.transform(), camera.view_projection(w, h), camera.eye, &light);
    let drawn = |p: &[u8]| p.iter().zip(BACKDROP).map(|(&a, b)| (a as i32 - b as i32).abs()).sum::<i32>() > 30;
    let (mut apart, mut pixels) = (0.0, 0);
    for (g, s) in gpu.chunks_exact(3).zip(frame.color.chunks_exact(3)) {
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

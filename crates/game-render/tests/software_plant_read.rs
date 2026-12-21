//! B157: the software renderer read every texture by its nearest texel, so MX vs. ATV's bushes on
//! Glamis (nat03), blended and tested at 64 (B153), passed the test at scattered pixels and broke
//! into single dots at a distance, where the GPU, reading them bilinearly at full size (B150's
//! `full_size_only`), drew them solid. The software path now reads those plants bilinearly too, and
//! every other texture by its nearest texel as before.

use game_render::eco::{self, MXVATV_PLANT_CUTOFF};
use game_render::mat::{M4, V3};
use game_render::psg::{Model, Tri, Vertex};
use game_render::pst::Texture;
use game_render::raster::Frame;
use game_render::scene::{Material, Shading};
use game_render::soft_levels::{coverage_levels, level_of};
use game_render::world::{Assets, Lighting, Loaded, Surface, draw_model, smooth_read};

/// `nat03eco.psm`, Glamis's plants.
const NAT03ECO: &str = "[ShaderPass_1]\nmicroProgramName = Vu1StripDiffuse.vuo\nTextureMap_1 = nat03eco\n\
                        alphaBlendingOnOff = 1\nalphaReferenceValue = 120\n";

fn glamis_plant() -> Surface {
    eco::mxvatv_plant_test(Surface::of(&Material::parse(NAT03ECO)), false)
}

#[test]
fn glamis_plants_are_read_bilinearly_and_nothing_else_is() {
    let plant = glamis_plant();
    assert_eq!(plant.cutoff, MXVATV_PLANT_CUTOFF);
    assert!(smooth_read(&plant), "the GPU reads these at full size, bilinearly");
    assert!(!smooth_read(&eco::mxvatv_plant_test(eco::cut_out(Surface::of(&Material::parse(NAT03ECO))), true)), "Crisp foliage keeps its coverage");
    assert!(!smooth_read(&Surface::default()), "a plain cut-out");
    assert!(!smooth_read(&Surface { cutoff: 0, depth_cutoff: 0, ..Surface::default() }), "opaque");
    assert!(!smooth_read(&Surface { blend: true, additive: true, ..Surface::default() }), "additive");
}

/// A 16x16 frame filled by one quad textured with a 2x2 white checker of alpha 255 and 0, under
/// `surface`: how many pixels came out full white, and how many partly white (blended).
fn checker_quad(surface: Surface) -> (usize, usize) {
    let checker = Texture {
        width: 2,
        height: 2,
        rgba: vec![255, 255, 255, 255, 255, 255, 255, 0, 255, 255, 255, 0, 255, 255, 255, 255],
    };
    quad(checker, surface, 16)
}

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

#[test]
fn a_glamis_plant_mixes_its_texels_where_a_plain_cut_out_takes_the_nearest() {
    // Nearest texel: four hard 8x8 squares, half the frame white and the rest untouched.
    assert_eq!(checker_quad(Surface::default()), (128, 0));
    // Bilinear: the alpha between the texels is mixed, so the plant's blend leaves pixels part
    // white, and only a few at the texels' middles are whole.
    let (whole, part) = checker_quad(glamis_plant());
    assert!(part > 0, "no pixel mixed: still read by the nearest texel");
    assert!(whole < 128, "{whole} whole pixels: still read by the nearest texel");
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

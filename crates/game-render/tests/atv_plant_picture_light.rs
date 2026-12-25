//! B179: MX vs. ATV lights a plant's picture (its billboard) in three columns by the way the camera
//! faces the sun (0x00473620 in SLUS-21104's game overlay), not by one light from above.

use game_render::eco::{self, Ecosystem, Foliage, Grove, Lod, Part, Species};
use game_render::mat::{V3, v3};
use game_render::scene::{Scene, Shading};
use game_render::world::{Assets, Camera, Lighting, PICTURE_LIGHT_TOP, vertex_light};

/// Glamis' light, as `Nat03.scn` states it.
fn glamis() -> Lighting {
    Lighting::of(&Scene::parse(
        "[Lights]\nNumberOfLights = 2\n[Light1]\nType=Ambient\nColorRGB=137,141,170\n\
         [Light2]\nType=Directional\nColorRGB=212,179,122\nPosition=1869.634521,928.181274,2133.083740\n\
         TargetPosition=2880.000000,400.000000,2880.000000\n",
    ))
}

/// A grove of one made-up bush at `pos`, half again as wide as its species is.
fn grove(pos: V3, assets: &mut Assets) -> Grove {
    let species = Species {
        model: "Made_Bush".into(),
        billboard: "Made_Billboard.tga".into(),
        height: [4.0; 3],
        width: [4.0; 3],
        uv: [0.0, 1.0, 0.0, 1.0],
        trunk_u: 0.5,
        solids: vec![],
    };
    let plant = eco::Plant { species: 0, pos, height: 4.0, width: 6.0, snap: false };
    let e = Ecosystem { version: 3, species: vec![species], shrubbery: None, probability: None, plants: vec![plant] };
    let mut grove = Grove::new(e, 200.0, 300.0, &[], assets);
    grove.lod = Lod::Original;
    grove
}

/// The picture's light seen along `yaw` (0 is +z, 90 is +x), in the GS's 128ths, by screen x from
/// the left: one entry for each place across it with a vertex.
fn columns(yaw: f32, as_plants: bool) -> Vec<[i32; 3]> {
    columns_of(yaw, as_plants, Lod::Original, Foliage::Original)
}

/// [`columns`] under any plant setting, the bush's model a card twice as bright as its picture's paint.
fn columns_of(yaw: f32, as_plants: bool, lod: Lod, foliage: Foliage) -> Vec<[i32; 3]> {
    let (s, c) = yaw.to_radians().sin_cos();
    let mut assets = Assets::default();
    let mut grove = grove(v3(400.0 * s, 0.0, 400.0 * c), &mut assets);
    (grove.lod, grove.foliage) = (lod, foliage);
    let bright = grove.ecosystem.species[0].billboard_painted("", [255; 3], &grove.models[0]);
    assets.models.remove(&grove.models[0]);
    assert!(assets.load_model(&[], &grove.models[0], bright));
    if as_plants {
        let picture = Shading::Plant { ambient: [1.0; 3], diffuse: [1.0; 3], top: PICTURE_LIGHT_TOP };
        grove.light_pictures_as_plants(picture, &mut assets);
    }
    grove.match_billboards(Some(&glamis()), &[], &mut assets);
    let camera = Camera { eye: v3(0.0, 2.0, 0.0), at: v3(s, 2.0, c), fov: 0.9, near: 0.5, far: 4000.0, up: None };
    let mut draws = Vec::new();
    grove.draws(&camera, 77.0, 4000.0, &mut draws);
    assert_eq!(draws.len(), 1);
    assert_eq!(draws[0].part, if grove.lod == Lod::Original { Part::Billboard } else { Part::Matched });
    let loaded = &assets.models[draws[0].model];
    let right = v3(c, 0.0, -s);
    let mut out: Vec<(f32, [i32; 3])> = Vec::new();
    for v in loaded.tris.iter().flat_map(|t| &t.v) {
        let x = draws[0].at.dir(v.pos).dot(right);
        let shading = loaded.surfaces[0].shading;
        let lit = vertex_light(shading, &glamis(), draws[0].at.dir(v.normal).norm(), v.color).map(|l| (l * 128.0) as i32);
        match out.iter().find(|(at, _)| (at - x).abs() < 1e-3) {
            Some((_, other)) => assert_eq!(*other, lit, "one light down the column at {x}"),
            None => out.push((x, lit)),
        }
    }
    out.sort_by(|a, b| a.0.total_cmp(&b.0));
    out.into_iter().map(|(_, lit)| lit).collect()
}

/// The vertex colours of every picture in four GS dumps of the original at Glamis, left edge, trunk
/// and right edge, at the camera's yaw in each (T85 and T67's poses). Ride1's, looking almost along
/// the sun, is lit at both edges only because they tilt away from the camera.
#[test]
fn a_glamis_picture_is_lit_as_in_the_originals_gs_dumps() {
    const SHADE: [i32; 3] = [68, 70, 85];
    const FULL: [i32; 3] = [128, 128, 128];
    for (dump, yaw, want) in [
        ("stop2", -46.3, [FULL, SHADE, SHADE]),
        ("sw1", -53.65, [FULL, SHADE, SHADE]),
        ("stop1", 119.55, [SHADE, [96, 99, 119], FULL]),
        ("ride1", -125.7, [[76, 78, 94], SHADE, [74, 76, 92]]),
    ] {
        let got = columns(yaw, true);
        assert_eq!(got.len(), 3, "{dump}: {got:?}");
        for (g, w) in got.iter().flatten().zip(want.iter().flatten()) {
            assert!((g - w).abs() <= 1, "{dump}: {got:?}, the dump has {want:?}");
        }
    }
}

/// The other game's pictures, and MX vs. ATV's before B179: one light from above, whichever way the
/// camera looks.
#[test]
fn a_plain_picture_keeps_one_light() {
    let got = columns(-46.3, false);
    assert_eq!(got.len(), 2);
    assert_eq!(got[0], got[1]);
    assert_eq!(got, columns(119.55, false));
}

/// B180: the smooth setting's picture, solid-leaved or not, is lit by the side the sun is on too: the
/// original's three columns under one paint, which takes it some of the way to its model's brightness.
#[test]
fn a_smooth_picture_is_lit_by_the_side_the_sun_is_on() {
    for foliage in Foliage::ALL {
        for yaw in [-46.3, -53.65, 119.55, -125.7] {
            let (plain, got) = (columns(yaw, true), columns_of(yaw, true, Lod::Smooth, foliage));
            assert_eq!(got.len(), 3, "{foliage:?} at {yaw}: {got:?}");
            for k in 0..3 {
                let paint: Vec<f32> = got.iter().zip(&plain).map(|(g, p)| g[k] as f32 / p[k] as f32).collect();
                assert!(paint.iter().all(|p| (p - paint[0]).abs() < 0.03), "{foliage:?} at {yaw}: {got:?} over {plain:?}");
                assert!(paint[0] > 1.05 && paint[0] < 1.9, "{foliage:?} at {yaw}: paint {paint:?}");
            }
        }
    }
}

/// The other game's smooth picture keeps its one light, whichever way the camera looks.
#[test]
fn a_plain_smooth_picture_keeps_one_light() {
    let got = columns_of(-46.3, false, Lod::Smooth, Foliage::Cutout);
    assert_eq!(got.len(), 2);
    assert_eq!(got[0], got[1]);
    assert_eq!(got, columns_of(119.55, false, Lod::Smooth, Foliage::Cutout));
}

//! openmx MD260: what stands on an MXA track, carried over: the ground's texture, props and their
//! collision, the stadium. The machine's MX vs. ATV files are stood in for by a small stadium mod and
//! game folder made here with the same writers.

use game_render::disc::Res;
use game_render::psg::Model;
use game_render::pst::Texture;
use game_sim::track::{Collision, Mesh, Points, Scene};
use std::path::{Path, PathBuf};
use stitch::json::Json;
use stitch::jsonw::J;
use stitch::mxa::{self, Track};
use stitch::mxafiles::{self as files, Corner, P3, Part};
use stitch::mxascenery::{Custom, Kind, Prop, Scenery, Solid, Sources, custom};

fn scratch(name: &str) -> PathBuf {
    let d = Path::new(env!("CARGO_TARGET_TMPDIR")).join("stitch-mxa-scenery").join(name);
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join("tracks")).unwrap();
    d
}

fn put(root: &Path, name: &str, bytes: &[u8]) {
    let p = root.join(name);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, bytes).unwrap();
}

/// A box's corners and its triangles, facing out.
fn block(lo: P3, hi: P3) -> Solid {
    let points: Vec<P3> = (0..8).map(|i| [0, 1, 2].map(|k| if i >> k & 1 == 1 { hi[k] } else { lo[k] })).collect();
    let mut triangles = Vec::new();
    for [a, b, c, d] in [[0, 4, 6, 2], [1, 3, 7, 5], [0, 1, 5, 4], [2, 6, 7, 3], [0, 2, 3, 1], [4, 5, 7, 6]] {
        triangles.extend([[a, b, c], [a, c, d]]);
    }
    Solid { points, triangles }
}

fn prop(kind: Kind, model: &str, x: f32, z: f32) -> Prop {
    Prop { kind, model: model.into(), x, z, above: 0.0, turn: [0.0; 3], scale: 1.0, hidden: false, collidable: false }
}

/// Flat ground at −4 feet, 640 × 512.
fn track(environment: &str, texture: &str) -> Track {
    Track {
        id: "md260".into(),
        title: "Props".into(),
        author: "".into(),
        environment: environment.into(),
        venue: "SX01".into(),
        ground_texture: texture.into(),
        description: "".into(),
        location: "".into(),
        width: 640.0,
        depth: 512.0,
        resolution: 161,
        rows: 129,
        surface: 0,
        heights: vec![-4.0; 161 * 129],
        surfaces: None,
        spawn: [0.0; 3],
        direction: [0.0, 0.0, 1.0],
        scenery: Scenery::default(),
    }
}

fn colour(rgb: [u8; 3]) -> Texture {
    Texture { width: 16, height: 16, rgba: [rgb[0], rgb[1], rgb[2], 255].repeat(256) }
}

/// A box model from `lo` to `hi`, drawn with `material`.
fn model(name: &str, material: &str, lo: P3, hi: P3) -> Vec<u8> {
    let b = block(lo, hi);
    let corners = b
        .triangles
        .iter()
        .map(|t| {
            let p = t.map(|i| b.points[i as usize]);
            let normal = files::unit(files::cross(files::sub(p[1], p[0]), files::sub(p[2], p[0]))).unwrap();
            [0, 1, 2].map(|k| Corner { at: p[k], normal, uv: [k as f32 / 2.0, 0.25] })
        })
        .collect();
    files::psg(name, &[Part { material: material.into(), corners }])
}

/// A `mxvatv_sx01` of 1280 feet whose floor is at 10, with a bale, a stand and a crowd member; and a
/// game folder with one ground texture, 24-bit, upside down as a `.tga` is.
fn machine(root: &Path) -> Sources {
    let m = root.join("tracks/mxvatv_sx01");
    put(&m, "mod.json", b"{}");
    let (grid, hs) = trnwrite::Grid::from_feet(257, 257, &vec![10.0; 257 * 257], 5.0).unwrap();
    let trn = trnwrite::build(&grid, &trnwrite::Options::new(5.0, hs)).unwrap();
    put(&m, "Env/sx01/SX01.ps2.trn", &trnwrite::write(&trn).unwrap().0);
    put(
        &m,
        "Env/sx01/SX01.scn",
        b"[SceneInfo]\r\nSceneName=SX01\r\nDefaultStartPosition=1,1,1\r\nDefaultStartDirection=0,0,1\r\n\
          [Environment]\r\nTerrainFile=SX01.trn\r\nCubeFile=sky29.cub\r\n\
          [Fog]\r\nColorRGB=1,2,3\r\nMinimumFogDistance=100\r\nMaximumFogDistance=900\r\n\
          [Lights]\r\nNumberOfLights=1\r\n[Light1]\r\nType=Directional\r\nPosition=640,110,640\r\n\
          [StaticModels]\r\nNumberOfStaticModels=3\r\n\
          [Model1]\r\nSLT=Stand\r\nPosition=100,10,640\r\n\
          [Model2]\r\nSLT=SingleBale01\r\nPosition=640,10,640\r\n\
          [Model3]\r\nSLT=Stand\r\nPosition=1180,10,640\r\nTYPE=PlayerFacing\r\n",
    );
    put(&m, "Env/sx01/SX01.toy", b"[Crowd]\r\nCrowdPresent=TRUE\r\n[SunFlares]\r\nX=1\r\n[InStadium]\r\nInStadium=TRUE\r\n");
    put(&m, "Env/sx01/SX01_d.PST", &files::pst(&colour([30, 60, 90]), 256));
    put(&m, "Skies/sky29.ps2.cub", b"sky");
    // Off its own middle, as the game's is.
    put(&m, "Geo/SingleBale01.psg", &model("singlebale01", "Bale_M", [0.0, 1.0, 0.0], [8.0, 4.0, 3.0]));
    put(&m, "Geo/Stand.psg", &model("stand", "Stand_M", [-5.0, 0.0, -5.0], [5.0, 10.0, 5.0]));
    put(&m, "Tex/Bale_M.psm", b"[Material]\r\nTextureMap_1 = Hay.psd\r\n");
    put(&m, "Tex/Hay.pst", &files::pst(&colour([200, 180, 40]), 256));
    let mut tga = vec![0, 0, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 16, 0, 16, 0, 24, 0];
    tga.extend([40u8, 80, 160].repeat(256));
    put(root, "game/media/texture/Dirt_07.TGA", &tga);
    Sources::new(root, vec![root.join("game")])
}

fn scene(dir: &Path) -> (Scene, Res) {
    let res = Res::folder(dir).unwrap();
    let id = dir.file_name().unwrap().to_str().unwrap();
    (Scene::parse(&res.read_whole(&format!("{id}.scn")).unwrap()).unwrap(), res)
}

fn at(p: &game_sim::track::Placement) -> P3 {
    p.position.map(|c| c.to_f32())
}

fn close(a: P3, b: P3, by: f32) {
    assert!((0..3).all(|k| (a[k] - b[k]).abs() <= by), "{a:?} is not {b:?}");
}

fn missing(dir: &Path) -> Vec<String> {
    let meta = Json::parse(&std::fs::read_to_string(dir.join("mod.json")).unwrap()).unwrap();
    meta.get("missing").and_then(Json::arr).unwrap().iter().map(|m| m.str().unwrap().to_owned()).collect()
}

/// TrackCore's layout of a model, version 2: one red material with a 1 × 2 PNG (green over blue), a
/// triangle on the PNG's top row.
fn packed() -> String {
    let mut png = Vec::new();
    let mut e = ::png::Encoder::new(&mut png, 1, 2);
    e.set_color(::png::ColorType::Rgb);
    e.write_header().unwrap().write_image_data(&[255, 255, 0, 0, 0, 255]).unwrap();
    packed_with(&png)
}

/// [`packed`] with another picture.
fn packed_with(picture: &[u8]) -> String {
    let mut b = Vec::new();
    let int = |b: &mut Vec<u8>, n: u32| b.extend(n.to_le_bytes());
    let floats = |b: &mut Vec<u8>, f: &[f32]| f.iter().for_each(|f| b.extend(f.to_le_bytes()));
    int(&mut b, 843_929_677);
    int(&mut b, 1);
    int(&mut b, 3);
    b.extend(b"mat");
    int(&mut b, 0);
    floats(&mut b, &[1.0, 0.5, 1.0, 1.0]);
    floats(&mut b, &[0.0; 12]);
    int(&mut b, 2000);
    int(&mut b, picture.len() as u32);
    b.extend(picture);
    int(&mut b, 3);
    for p in [[0.0, 0.0, 0.0], [0.0, 6.0, 0.0], [4.0, 0.0, 0.0]] {
        floats(&mut b, &p);
        floats(&mut b, &[0.0, 0.0, -1.0, 0.5, 0.75, 1.0, 1.0, 1.0, 1.0]);
    }
    let mut gz = vec![0x1f, 0x8b, 8, 0, 0, 0, 0, 0, 0, 0];
    gz.extend(miniz_oxide::deflate::compress_to_vec(&b, 6));
    gz.extend(mxa::crc32(&b).to_le_bytes());
    gz.extend((b.len() as u32).to_le_bytes());
    const SET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    gz.chunks(3)
        .map(|c| {
            let v = c.iter().fold(0u32, |v, &b| v << 8 | u32::from(b)) << (8 * (3 - c.len()));
            (0..4).map(|k| if k <= c.len() { SET[(v >> (18 - 6 * k) & 63) as usize] as char } else { '=' }).collect::<String>()
        })
        .collect()
}

#[test]
fn scenery_reads_back_as_it_was_packaged() {
    let mut t = track("Stadium", "media/texture/dirt_07.tga");
    t.scenery = Scenery {
        props: vec![
            Prop { above: 1.5, turn: [10.0, 45.0, -3.0], scale: 1.5, hidden: true, collidable: true, ..prop(Kind::Cone, "", -3.5, 8.0) },
            prop(Kind::Custom, "abc-1", 0.0, 0.0),
        ],
        solids: vec![block([0.0; 3], [1.0, 2.0, 3.0]), block([5.0; 3], [6.0; 3])],
        models: vec![Custom { id: "abc-1".into(), name: "a \"sign\"".into(), data: packed() }],
        texture_scale: 24.0,
        game_assets: false,
        venue_scale: 1.25,
        venue_offset: [1.0, -2.0, 3.5],
        venue_trackside: false,
        venue_hidden: vec![0, 7],
        venue_lighting: false,
    };
    assert_eq!(mxa::open(&mxa::package(&t, "")).unwrap(), t);
    // An index past its piece, a kind there is none of.
    let mut bad = t.clone();
    bad.scenery.solids[0].triangles[0][0] = 8;
    assert!(mxa::open(&mxa::package(&bad, "")).unwrap_err().contains("index past"));
    assert!(mxa::open(&mxa::package(&t, r#""props":[{"kind":6}]"#)).unwrap_err().contains("kind 6"));
    assert!(mxa::open(&mxa::package(&t, r#""props":[{"kind":5,"model":"../../x"}]"#)).unwrap_err().contains("a model named"));
    // A document of another age has none of the fields.
    let old = mxa::open(&mxa::package(&track("Outdoor", ""), r#""props":null,"venueScale":0,"textureScale":0"#)).unwrap();
    assert_eq!(old.scenery, Scenery::default());
}

/// Every triangle of the mesh is a leaf of the tree once, inside the boxes over it, on its plane.
#[test]
fn a_solid_is_a_collision_mesh_the_sim_reads() {
    let mut s = block([-4.0, 0.0, -1.5], [4.0, 3.0, 1.5]);
    s.triangles.push([0, 0, 1]); // no area
    let Collision::Mesh(m) = Collision::parse(&files::col(&s.points, &s.triangles).unwrap()).unwrap() else { panic!("not a mesh") };
    let Points::Wide(verts) = &m.vertices else { panic!("packed") };
    assert_eq!((verts.len(), m.triangles.len(), m.nodes.len()), (8, 12, 11));
    let v = |i: u16| verts[i as usize].map(|c| c.to_f32());
    fn leaves(m: &Mesh, node: usize, out: &mut Vec<(u16, Vec<usize>)>, above: &[usize]) {
        let above = [above, &[node]].concat();
        for w in 0..2 {
            match m.nodes[node].child(w) {
                game_sim::track::Child::Leaf(t) => out.push((t, above.clone())),
                game_sim::track::Child::Node(n) => leaves(m, n as usize, out, &above),
            }
        }
    }
    let mut found = Vec::new();
    leaves(&m, 0, &mut found, &[]);
    found.sort();
    assert_eq!(found.iter().map(|f| f.0).collect::<Vec<_>>(), (0..12).collect::<Vec<u16>>());
    for (t, above) in found {
        let t = &m.triangles[t as usize];
        let n = t.normal.map(|c| c.to_f32());
        for p in t.vertices.map(v) {
            assert!((files::dot(n, p) + t.distance.to_f32()).abs() < 1e-4);
            assert!(files::dot(n, files::sub(p, [0.0, 1.5, 0.0])) > 1.0, "a face that looks in");
            for &k in &above {
                let (c, h) = (m.nodes[k].centre.map(|c| c.to_f32()), m.nodes[k].half_extent.map(|c| c.to_f32()));
                assert!((0..3).all(|k| (p[k] - c[k]).abs() <= h[k] + 1e-4));
            }
        }
    }
    assert!(files::col(&s.points, &[[0, 0, 1]]).is_none());
}

#[test]
fn a_shape_and_its_picture_read_back() {
    let b = model("box", "wood", [-4.0, 0.0, -1.5], [4.0, 3.0, 1.5]);
    for (bytes, by) in [(b.clone(), 1.0), (files::scaled_psg(&b, 2.5).unwrap(), 2.5)] {
        let m = Model::parse(&bytes).unwrap();
        assert_eq!(m.materials, ["wood"]);
        let tris = m.triangles(0);
        assert_eq!(tris.len(), 12);
        let (lo, hi) = files::bounds(tris.iter().flat_map(|t| t.v).map(|v| [v.pos.x, v.pos.y, v.pos.z])).unwrap();
        close(lo, [-4.0 * by, 0.0, -1.5 * by], 0.01);
        close(hi, [4.0 * by, 3.0 * by, 1.5 * by], 0.01);
        assert!(tris.iter().all(|t| (t.v[1].uv[0] - 0.5).abs() < 0.001 && (t.v[1].uv[1] - 0.25).abs() < 0.001));
    }
    // A picture of few colours comes back as it was; one of many, near it.
    let few = Texture { width: 16, height: 8, rgba: (0..128u32).flat_map(|i| [i as u8, 200 - i as u8, 7, if i % 5 == 0 { 0 } else { 255 }]).collect() };
    let back = Texture::parse(&files::pst(&few, 256)).unwrap();
    assert_eq!((back.width, back.height), (16, 8));
    let off = |a: &Texture, b: &Texture| a.rgba.iter().zip(&b.rgba).map(|(a, b)| a.abs_diff(*b)).max().unwrap();
    assert!(off(&few, &back) <= 1, "{}", off(&few, &back));
    let many = Texture { width: 64, height: 64, rgba: (0..4096u32).flat_map(|i| [(i % 64 * 4) as u8, (i / 64 * 4) as u8, 90, 255]).collect() };
    assert!(off(&many, &Texture::parse(&files::pst(&many, 256)).unwrap()) <= 24);
    let small = Texture::parse(&files::pst(&Texture { width: 300, height: 600, rgba: vec![255; 720_000] }, 256)).unwrap();
    assert!(small.width <= 256 && small.height <= 256);
}

/// A model the document carries: its picture in its colour, right way up, its triangles.
#[test]
fn a_documents_own_model_reads() {
    let parts = custom(&packed()).unwrap();
    assert_eq!(parts.len(), 1);
    let (picture, corners) = &parts[0];
    assert_eq!(picture.rgba[..4], [255, 128, 0, 255]);
    assert_eq!(corners.len(), 1);
    assert_eq!(corners[0].map(|c| c.at), [[0.0, 0.0, 0.0], [0.0, 6.0, 0.0], [4.0, 0.0, 0.0]]);
    assert_eq!(corners[0][0].uv, [0.5, 0.25]);
    assert!(custom("AAAA").is_err());
}

/// A 16 × 16 picture, yellow over blue, as libjpeg's cjpeg writes it: baseline, progressive, and grey.
const JPEG: &str = "ffd8ffe000104a46494600010100000100010000ffdb0043000302020302020303030304030304050805050404050a070706080c0a0c0c\
     0b0a0b0b0d0e12100d0e110e0b0b1016101113141515150c0f171816141812141514ffdb00430103040405040509050509140d0b0d1414\
     141414141414141414141414141414141414141414141414141414141414141414141414141414141414141414141414ffc00011080010\
     001003011100021101031101ffc40016000101010000000000000000000000000000090affc40014100100000000000000000000000000\
     000000ffc400180101000301000000000000000000000000000607090affc40014110100000000000000000000000000000000ffda000c\
     03010002110311003f00a0acaa4e0067c9d5428f01ffd9";
const JPEG_PROGRESSIVE: &str = "ffd8ffe000104a46494600010100000100010000ffdb0043000302020302020303030304030304050805050404050a070706080c0a0c0c\
     0b0a0b0b0d0e12100d0e110e0b0b1016101113141515150c0f171816141812141514ffdb00430103040405040509050509140d0b0d1414\
     141414141414141414141414141414141414141414141414141414141414141414141414141414141414141414141414ffc20011080010\
     001003012200021101031101ffc400160001010100000000000000000000000000000809ffc40015010101000000000000000000000000\
     00000001ffda000c03010002100310000001a099f28fffc40014100100000000000000000000000000000020ffda00080101000105021f\
     ffc400181100020300000000000000000000000000001562a1e1ffda0008010301013f01670bc3ffc40018110002030000000000000000\
     0000000000001765a3e3ffda0008010201013f01464955a1ffc40014100100000000000000000000000000000020ffda0008010100063f\
     021fffc40014100100000000000000000000000000000020ffda0008010100013f211fffda000c03010002000300000010cbffc4001411\
     0100000000000000000000000000000000ffda0008010301013f1007ffc40014110100000000000000000000000000000000ffda000801\
     0201013f105fffc40014100100000000000000000000000000000020ffda0008010100013f101fffd9";
const JPEG_GREY: &str = "ffd8ffe000104a46494600010100000100010000ffdb0043000302020302020303030304030304050805050404050a070706080c0a0c0c\
     0b0a0b0b0d0e12100d0e110e0b0b1016101113141515150c0f171816141812141514ffc0000b080010001001011100ffc4001600010101\
     0000000000000000000000000000090affc40014100100000000000000000000000000000000ffda0008010100003f00a0a33e43ffd9";

fn unhex(s: &str) -> Vec<u8> {
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect()
}

/// F128: an imported model's JPEG is the picture in its `.pst`, in the material's colour.
#[test]
fn a_models_jpeg_is_in_its_pst() {
    let root = scratch("jpeg");
    // The material's colour halves the green.
    for (name, jpeg, top, bottom) in [
        ("baseline", JPEG, [255, 128, 0], [0, 0, 255]),
        ("progressive", JPEG_PROGRESSIVE, [255, 128, 0], [0, 0, 255]),
        ("grey", JPEG_GREY, [226, 113, 226], [29, 15, 29]),
    ] {
        let mut t = track("Outdoor", "");
        t.scenery.props = vec![prop(Kind::Custom, "sign", 0.0, 0.0)];
        t.scenery.models = vec![Custom { id: "sign".into(), name: "Sign".into(), data: packed_with(&unhex(jpeg)) }];
        let dir = mxa::write_mod(&t, &root.join("tracks"), J::S("x".into()), &Sources::default()).unwrap();
        let (scn, res) = scene(&dir);
        let model = Model::parse(&res.read_suffix(&format!("{}.psg", scn.models[0].file)).unwrap()).unwrap();
        let got = Texture::parse(&res.read_suffix(&format!("{}.pst", model.materials[0])).unwrap()).unwrap();
        assert_eq!((got.width, got.height), (16, 16), "{name}");
        // But the two rows at the seam: the progressive one's colour is kept at half size, so they blend.
        for (i, p) in got.rgba.chunks_exact(4).enumerate().filter(|(i, _)| !(112..144).contains(i)) {
            let want = if i < 128 { top } else { bottom };
            assert!((0..3).all(|k| p[k].abs_diff(want[k]) <= 6) && p[3] == 255, "{name}: pixel {i} is {p:?}, not {want:?}");
        }
    }
    // A picture that does not read leaves the colour alone.
    let broken = custom(&packed_with(&unhex(JPEG)[..40])).unwrap();
    assert_eq!(broken[0].0.rgba[..4], [255, 128, 255, 255]);
}

/// A prop of the game's with its textures, turned and scaled about the middle of its foot; a solid
/// where the package has it; the ground in the texture the document names.
#[test]
fn props_solids_and_the_ground_texture_are_laid_out() {
    let root = scratch("props");
    let from = machine(&root);
    let mut t = track("Outdoor", "media/texture/dirt_07.tga");
    t.scenery.texture_scale = 16.0;
    t.scenery.props = vec![
        Prop { turn: [0.0, 90.0, 0.0], scale: 2.0, above: 1.0, collidable: true, ..prop(Kind::Bale, "", 20.0, -30.0) },
        prop(Kind::Custom, "sign", 50.0, 60.0),
        Prop { hidden: true, ..prop(Kind::Bale, "", 0.0, 0.0) },
    ];
    t.scenery.models = vec![Custom { id: "sign".into(), name: "Sign".into(), data: packed() }];
    t.scenery.solids = vec![block([17.0, -3.0, -38.0], [23.0, 3.0, -22.0])];
    let dir = mxa::write_mod(&t, &root.join("tracks"), J::S("x".into()), &from).unwrap();
    assert_eq!(missing(&dir), [""; 0]);
    let (scn, res) = scene(&dir);
    assert_eq!((scn.models.len(), scn.collision.len()), (2, 1));

    // Where the bale's corners land: 6 × 6 × 16 feet about (20, -30), its foot a foot off the ground
    // at -4, in a space whose corner is 0 and whose lowest ground is 0.
    let world = |p: &game_sim::track::Placement| {
        let m = Model::parse(&res.read_suffix(&format!("{}.psg", p.file)).unwrap()).unwrap();
        let (y, z) = (p.up.map(|c| c.to_f32()), p.look.map(|c| c.to_f32()));
        let x = files::cross(y, z);
        let at = at(p);
        files::bounds(m.triangles(0).iter().flat_map(|t| t.v).map(|v| [0, 1, 2].map(|k| at[k] + x[k] * v.pos.x + y[k] * v.pos.y + z[k] * v.pos.z)).collect::<Vec<_>>()).unwrap()
    };
    let (lo, hi) = world(&scn.models[0]);
    close(lo, [337.0, 1.0, 218.0], 0.02);
    close(hi, [343.0, 7.0, 234.0], 0.02);
    let (lo, hi) = world(&scn.models[1]);
    close(lo, [368.0, 0.0, 316.0], 0.02);
    close(hi, [372.0, 6.0, 316.0], 0.02);
    // Every shape's materials are files, however long the document's ids are.
    let long = "0f3a9c2e5b7d4e18a6c1f20b9d8e7a65";
    let mut far = t.clone();
    far.id = long.into();
    far.scenery.props[1].model = long.into();
    far.scenery.models[0].id = long.into();
    let far = scene(&mxa::write_mod(&far, &root.join("tracks"), J::S("x".into()), &from).unwrap());
    for p in &far.0.models {
        for m in Model::parse(&far.1.read_whole(&format!("{}.psg", p.file)).unwrap()).unwrap().materials {
            assert!(far.1.read_whole(&format!("{m}.psm")).is_ok(), "{} has no {m}.psm", p.file);
        }
    }
    // The bale's look came with it.
    assert_eq!(Texture::parse(&res.read_suffix("hay.pst").unwrap()).unwrap().rgba[..3], [200, 180, 40]);
    assert!(res.read_suffix("bale_m.psm").is_ok());

    // The solid is where the bale is seen.
    let col = &scn.collision[0];
    let Collision::Mesh(m) = Collision::parse(&res.read_suffix(&col.file).unwrap()).unwrap() else { panic!() };
    let Points::Wide(v) = &m.vertices else { panic!() };
    let (lo, hi) = files::bounds(v.iter().map(|v| [0, 1, 2].map(|k| v[k].to_f32() + at(col)[k]))).unwrap();
    close(lo, [337.0, 1.0, 218.0], 1e-3);
    close(hi, [343.0, 7.0, 234.0], 1e-3);

    let ground = Texture::parse(&res.read_suffix("mxa_md260_d.pst").unwrap()).unwrap();
    assert_eq!(ground.rgba[..4], [160, 80, 40, 255]);
    // 16 repeats of 16 feet to 64 samples of 4.
    let text = String::from_utf8(res.read_whole("mxa_md260.scn").unwrap()).unwrap();
    assert!(text.contains("DetailMapTilingMultiplier=16\r\n"), "{text}");
    assert!(!dir.join("mxa_md260.toy").exists());
}

/// The stadium stands about the track's middle, its floor at the track's 0, less what the document
/// hides; its light, fog, sky and crowd come with it.
#[test]
fn a_stadium_track_stands_in_its_stadium() {
    let root = scratch("stadium");
    let from = machine(&root);
    let mut t = track("Stadium", "Data/Env/SX01/SX01_d.dxt");
    t.scenery.venue_offset = [0.0, 2.0, 0.0];
    let make = |t: &Track| mxa::write_mod(t, &root.join("tracks"), J::S("x".into()), &from).unwrap();
    let dir = make(&t);
    assert_eq!(missing(&dir), [""; 0]);
    let (scn, res) = scene(&dir);
    assert_eq!(scn.models.len(), 3);
    close(at(&scn.models[0]), [320.0 - 540.0, 6.0, 256.0], 0.01);
    close(at(&scn.models[1]), [320.0, 6.0, 256.0], 0.01);
    assert_eq!(Texture::parse(&res.read_suffix("mxa_md260_d.pst").unwrap()).unwrap().rgba[..3], [30, 60, 90]);
    let text = |res: &Res, name: &str| String::from_utf8(res.read_whole(name).unwrap()).unwrap();
    let said = text(&res, "mxa_md260.scn");
    for line in ["CubeFile=sky29.cub", "MaximumFogDistance=900", "Position=320.000000,106.000000,256.000000", "TYPE=PlayerFacing"] {
        assert!(said.contains(line), "no {line} in {said}");
    }
    assert!(res.read_suffix("sky29.ps2.cub").is_ok());
    let toy = text(&res, "mxa_md260.toy");
    assert!(toy.contains("InStadium=TRUE") && toy.contains("CrowdPresent=TRUE") && !toy.contains("SunFlares"), "{toy}");

    t.scenery.venue_trackside = false;
    t.scenery.venue_hidden = vec![0];
    t.scenery.venue_lighting = false;
    t.scenery.venue_scale = 0.5;
    let (scn, res) = scene(&make(&t));
    assert_eq!(scn.models.len(), 1);
    close(at(&scn.models[0]), [320.0 + 270.0, 6.0, 256.0], 0.01);
    assert!(!text(&res, "mxa_md260.scn").contains("CubeFile"));

    // A stadium mod that does not read: plain stands, and the track all the same.
    std::fs::remove_file(root.join("tracks/mxvatv_sx01/Env/sx01/SX01.scn")).unwrap();
    let dir = make(&t);
    assert_eq!(missing(&dir), ["stadium SX01"]);
    assert_eq!(scene(&dir).0.models.len(), 1);
}

/// With none of MX vs. ATV's files here: boxes, the collision's own shape, plain stands and plain
/// dirt, and each thing that was not found named.
#[test]
fn a_machine_without_the_game_gets_plain_ones() {
    let root = scratch("plain");
    let mut t = track("Stadium", "media/texture/dirt_07.tga");
    t.scenery.props = vec![
        prop(Kind::Tree, "", 0.0, 0.0),
        Prop { collidable: true, ..prop(Kind::Game, "Big_Rock", 40.0, 0.0) },
        prop(Kind::Game, "small_rock", 80.0, 0.0),
    ];
    t.scenery.solids = vec![block([30.0, -4.0, -10.0], [50.0, 16.0, 10.0])];
    let dir = mxa::write_mod(&t, &root.join("tracks"), J::S("x".into()), &Sources::default()).unwrap();
    assert_eq!(missing(&dir), ["Data/Env/SX01/SX01_d.dxt", "big_rock", "media/texture/dirt_07.tga", "palm01", "small_rock", "stadium SX01"]);
    let (scn, res) = scene(&dir);
    // Trunk, canopy, the rock's collision, the stands; the rock and the four walls at the edges.
    assert_eq!((scn.models.len(), scn.collision.len()), (4, 5));
    close(at(&scn.models[2]), [360.0, 10.0, 256.0], 0.01);
    for p in &scn.models {
        Model::parse(&res.read_suffix(&format!("{}.psg", p.file)).unwrap()).unwrap();
    }
    let ground = Texture::parse(&res.read_suffix("mxa_md260_d.pst").unwrap()).unwrap();
    let [r, g, b] = files::mean(&ground);
    assert!(r > g && g > b && b > 40, "dirt of {r},{g},{b}");
}

//! The big screen above MX vs. ATV's stadiums (F126) shows the view it is seen in: its material's
//! `RenderTarget` is the frame shrunk to 256 x 128, not a file, and was drawn blank white.
//!
//! A wall of four colours fills the view, with a big screen before its middle whose texture
//! coordinates run twice across, as SX04's do: each half shows the whole wall, the right way up.

use game_render::Texture;
use game_render::big_screen::{SIZE, picture, shows};
use game_render::mat::{M4, v3};
use game_render::psg::{Mesh, Model, Node, Strip, Vertex};
use game_render::raster::Frame;
use game_render::scene::{Placement, Scene, Shading};
use game_render::world::{Assets, Camera, Loaded, Surface, draw_scene};

const W: usize = 640;
const H: usize = 448;
/// Half the screen's width and height, in feet.
const HALF: [f32; 2] = [3.0, 1.5];

/// `Screen.psm`'s first pass, as far as it is read.
const SCREEN: &str = "[ShaderPass_1]
microProgramName = Vu1StripPrelitScaled.vuo
alphaBlendingOnOff = 0
alphaTestOnOff = 1
alphaTestMethod = 5
alphaReferenceValue = 80
processingMethodWhenFailedInAlphaTest = 1
TextureMap_1 = RenderTarget
dependentMaterial_1 = tex\\JumboTronSetup
ShaderRGBA = 128,128,128,0
";

/// An upright prelit board about its origin, `u` running 0 to `across`.
fn board([x1, y1]: [f32; 2], across: f32) -> Model {
    let verts = [(-x1, -y1, 0.0, 1.0), (x1, -y1, across, 1.0), (-x1, y1, 0.0, 0.0), (x1, y1, across, 0.0)]
        .iter()
        .map(|&(x, y, u, v)| Vertex { pos: v3(x, y, 0.0), normal: v3(0.0, 0.0, -1.0), uv: [u, v], color: [128; 4], node: 0, adc: false })
        .collect();
    Model {
        nodes: vec![Node { name: "root".into(), local: M4::IDENTITY, parent: None, center: v3(0.0, 0.0, 0.0), half_extents: v3(x1, y1, 0.1), radius: x1 + y1 }],
        materials: vec!["board".into()],
        meshes: vec![Mesh { material: 0, group: 0, strips: vec![Strip { verts }] }],
        groups: 1,
        group_distance: vec![f32::MAX],
    }
}

/// The wall and the big screen before it, whose material is read from `SCREEN`.
fn stadium() -> (Scene, Assets) {
    let mut assets = Assets::default();
    let texel = |x: usize, y: usize| match (x < 32, y < 32) {
        (true, true) => [220, 30, 30, 255],
        (false, true) => [30, 220, 30, 255],
        (true, false) => [30, 30, 220, 255],
        (false, false) => [220, 220, 30, 255],
    };
    assets.textures.push(Texture { width: 64, height: 64, rgba: (0..64 * 64).flat_map(|i| texel(i % 64, i / 64)).collect() });
    let (texture, surface) = assets.resolve(&|f| (f == "Screen.psm").then(|| SCREEN.as_bytes().to_vec()), "Screen");
    assert!(surface.big_screen);
    let wall = Surface { shading: Shading::Prelit, clamp: [true; 2], ..Surface::default() };
    for (name, model, texture, surface) in [("wall", board([30.0, 20.0], 1.0), Some(0), wall), ("screen", board(HALF, 2.0), texture, surface)] {
        let tris = model.triangles(0);
        assets.models.insert(name.into(), Loaded { model, tris, textures: vec![texture], surfaces: vec![surface], radius: 50.0 });
    }
    let place = |model: &str, z: f32| Placement { model: model.into(), pos: v3(0.0, 0.0, z), look: v3(0.0, 0.0, 1.0), up: v3(0.0, 1.0, 0.0) };
    // The screen first: it shows what is queued after it too.
    let scene = Scene { fog_near: 1.0e5, fog_far: 2.0e5, models: vec![place("screen", 15.0), place("wall", 30.0)], ..Scene::parse("") };
    (scene, assets)
}

/// A camera before the screen, the right way up (1) or upside down (-1).
fn camera(up: f32) -> Camera {
    Camera { eye: v3(0.0, 0.0, 0.0), at: v3(0.0, 0.0, 30.0), fov: 1.0, near: 0.1, far: 1000.0, up: Some(v3(0.0, up, 0.0)) }
}

/// The pixels of a `w` x `h` view through `camera` where the screen shows the picture's `(x, y)`, 0 to
/// 1: in its left copy and its right.
fn on_screen(camera: &Camera, (w, h): (usize, usize), x: f32, y: f32) -> [(usize, usize); 2] {
    [0.0, 1.0].map(|copy| {
        let c = camera.view_projection(w, h).clip(v3(HALF[0] * (copy + x - 1.0), HALF[1] * (1.0 - 2.0 * y), 15.0));
        (((c[0] / c[3] * 0.5 + 0.5) * w as f32) as usize, ((0.5 - c[1] / c[3] * 0.5) * h as f32) as usize)
    })
}

/// Assert that the view through `camera`, `w` x `h` pixels from `left` in the `W`-wide `rgb`, has
/// itself on the screen, twice.
fn shows_itself(what: &str, rgb: &[u8], left: usize, (w, h): (usize, usize), camera: &Camera) {
    let at = |(x, y): (usize, usize)| -> [u8; 3] { rgb[(y * W + left + x) * 3..][..3].try_into().unwrap() };
    let mut seen = std::collections::HashSet::new();
    for (x, y) in [(0.15, 0.15), (0.85, 0.15), (0.15, 0.85), (0.85, 0.85)] {
        let want = at(((x * w as f32) as usize, (y * h as f32) as usize));
        seen.insert(want.map(|c| c > 128));
        for p in on_screen(camera, (w, h), x, y) {
            let got = at(p);
            assert!(got.iter().zip(want).all(|(a, b)| a.abs_diff(b) <= 6), "{what}: the picture's {x}, {y} at {p:?} is {got:?}, not the view's {want:?}");
        }
    }
    assert!(seen.len() > 1, "{what}: the view's corners differ, or this proves nothing");
}

#[test]
fn only_the_big_screens_material_shows_the_view() {
    assert!(shows(Some("RenderTarget"), Some("tex\\JumboTronSetup")));
    assert!(shows(Some("rendertarget"), Some("jumbotronsetup")));
    assert!(!shows(Some("RenderTarget"), Some("tex\\SunFlareSetup")), "a flare's own target");
    assert!(!shows(Some("RenderTarget"), None));
    assert!(!shows(Some("Jumbo_A"), Some("tex\\JumboTronSetup")));
}

#[test]
fn a_file_whose_name_ends_as_the_screens_does_is_not_its_picture() {
    let mut assets = Assets::default();
    let read = |f: &str| f.ends_with(".psm").then(|| SCREEN.as_bytes().to_vec()).or_else(|| panic!("asked for {f}"));
    assert_eq!(assets.resolve(&read, "Screen").0, None);
}

#[test]
fn the_picture_is_the_whole_frame_averaged() {
    let mut frame = Frame::new(1024, 512, [0, 0, 0]);
    // White and black by turns down the columns, and a red last row of texels.
    for (i, p) in frame.color.chunks_exact_mut(3).enumerate() {
        p.copy_from_slice(if i / 1024 >= 508 { &[200, 0, 0] } else { &[[0; 3], [255; 3]][i % 2] });
    }
    let t = picture(&frame);
    assert_eq!((t.width as u32, t.height as u32), SIZE);
    assert_eq!(&t.rgba[..4], &[128, 128, 128, 255]);
    assert_eq!(&t.rgba[t.rgba.len() - 4..], &[200, 0, 0, 255]);
}

#[test]
fn the_software_renderer_shows_the_view_on_the_screen() {
    let (scene, assets) = stadium();
    let camera = camera(1.0);
    let mut frame = Frame::new(W, H, [0, 0, 0]);
    assert_eq!(draw_scene(&mut frame, &scene, &assets, &[], &camera), 4);
    shows_itself("software", &frame.color, 0, (W, H), &camera);
}

#[cfg(feature = "gpu")]
#[test]
fn the_gpu_shows_each_view_on_its_own_screen_from_the_second_frame() {
    use game_render::gpu::{Renderer, Scene3, Target, View};
    use game_render::world::Lighting;
    let mut gpu = match Renderer::headless() {
        Ok(r) => r,
        Err(e) => {
            println!("SKIPPED: {e}");
            return;
        }
    };
    let (scene, assets) = stadium();
    gpu.set_scene(&scene);
    gpu.set_sky(None);
    let light = Lighting::of(&scene);
    let texture = gpu.offscreen(W as u32, H as u32);
    let target = texture.create_view(&Default::default());
    // The second player is upside down, so each corner of their view is another colour.
    let cameras = [camera(1.0), camera(-1.0)];
    let mut draw = |views: &[View]| {
        gpu.render(
            &Target { view: &target, size: (W as u32, H as u32), frame: [0, 0, W as u32, H as u32], scale: 1 },
            &assets,
            &Scene3 { views, poses: &[], overlay: &[], sprites: &[], light: &light },
        );
        gpu.read(&texture)
    };
    let (w, h) = (W as u32, H as u32);
    let whole = [View { rect: [0, 0, w, h], camera: &cameras[0], actors: &[] }];
    let first = draw(&whole);
    let (x, y) = on_screen(&cameras[0], (W, H), 0.15, 0.15)[0];
    assert_eq!(&first[(y * W + x) * 3..][..3], &[0, 0, 0], "off until a view has been drawn");
    shows_itself("GPU", &draw(&whole), 0, (W, H), &cameras[0]);

    let halves = [
        View { rect: [0, 0, w / 2, h], camera: &cameras[0], actors: &[] },
        View { rect: [w / 2, 0, w / 2, h], camera: &cameras[1], actors: &[] },
    ];
    draw(&halves);
    let split = draw(&halves);
    shows_itself("GPU, player 1", &split, 0, (W / 2, H), &cameras[0]);
    shows_itself("GPU, player 2", &split, W / 2, (W / 2, H), &cameras[1]);
}

/// F127: the screen is empty in its own picture, as the original's is, and only it is: a post before it,
/// not blended, whose texels have an alpha of 0 (a gloss mask, as the machines' have), is there.
#[cfg(feature = "gpu")]
#[test]
fn the_gpus_picture_leaves_out_the_screen_itself() {
    use game_render::gpu::{Renderer, Scene3, Target, View};
    use game_render::world::Lighting;
    let mut gpu = match Renderer::headless() {
        Ok(r) => r,
        Err(e) => {
            println!("SKIPPED: {e}");
            return;
        }
    };
    let (mut scene, mut assets) = stadium();
    assets.textures.push(Texture { width: 8, height: 8, rgba: [250, 250, 250, 0].repeat(64) });
    let model = board([0.4, 0.4], 1.0);
    let tris = model.triangles(0);
    let surface = Surface { shading: Shading::Prelit, cutoff: 0, depth_cutoff: 0, ..Surface::default() };
    assets.models.insert("post".into(), Loaded { model, tris, textures: vec![Some(1)], surfaces: vec![surface], radius: 1.0 });
    scene.models.push(Placement { model: "post".into(), pos: v3(0.0, 0.0, 14.9), look: v3(0.0, 0.0, 1.0), up: v3(0.0, 1.0, 0.0) });
    gpu.set_scene(&scene);
    gpu.set_sky(None);
    let light = Lighting::of(&scene);
    let (w, h) = (W as u32, H as u32);
    let texture = gpu.offscreen(w, h);
    let target = texture.create_view(&Default::default());
    let camera = camera(1.0);
    let views = [View { rect: [0, 0, w, h], camera: &camera, actors: &[] }];
    // Long enough for a screen in the screen in the screen.
    for _ in 0..4 {
        gpu.render(
            &Target { view: &target, size: (w, h), frame: [0, 0, w, h], scale: 1 },
            &assets,
            &Scene3 { views: &views, poses: &[], overlay: &[], sprites: &[], light: &light },
        );
    }
    let rgb = gpu.read(&texture);
    let at = |(x, y): (usize, usize)| -> [u8; 3] { rgb[(y * W + x) * 3..][..3].try_into().unwrap() };
    // The middle of each half of the screen, and the post's, in the view and then in its picture.
    let halves = on_screen(&camera, (W, H), 0.5, 0.5);
    for (what, p, want) in [("left half", halves[0], [48; 3]), ("right half", halves[1], [48; 3]), ("post", (W / 2, H / 2), at((W / 2, H / 2)))] {
        for q in on_screen(&camera, (W, H), (p.0 as f32 + 0.5) / W as f32, (p.1 as f32 + 0.5) / H as f32) {
            assert_eq!(at(q), want, "the picture's {what}, at {q:?}");
        }
    }
    assert!(at((W / 2, H / 2)).iter().all(|&c| c > 200), "the post is in the view");
}

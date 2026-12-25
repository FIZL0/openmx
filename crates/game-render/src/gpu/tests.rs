//! The GPU renderer's unit tests, a file an area, and what they share.

use super::*;

mod mips;
mod overlay;
mod ground;
mod paint_turn;
mod shaders;
mod views;

/// A made-up scene of two flat-coloured quads, one lit by the sun and one prelit, one translucent
/// over the other, in fog: drawn by the rasteriser and offscreen on the GPU.
pub(super) fn known_scene() -> (Scene, Assets, Camera) {
    use crate::psg::{Mesh, Node, Strip, Vertex};
    let quad = |x: f32, z: f32, size: f32, color: [u8; 4]| Strip {
        verts: [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)]
            .iter()
            .map(|&(u, v)| Vertex {
                pos: v3(x + (u - 0.5) * size, (v - 0.5) * size, z),
                normal: v3(0.0, 0.0, -1.0),
                uv: [u, v],
                color,
                node: 0,
                adc: false,
            })
            .collect(),
    };
    let model = Model {
        nodes: vec![Node {
            name: "root".into(),
            local: M4::placement(v3(0.0, 1.0, 0.0), v3(0.0, 0.0, 1.0), v3(0.0, 1.0, 0.0)),
            parent: None,
            center: v3(0.0, 0.0, 0.0),
            half_extents: v3(4.0, 4.0, 1.0),
            radius: 6.0,
        }],
        materials: vec!["lit".into(), "glass".into()],
        meshes: vec![
            Mesh {
                material: 0,
                group: 0,
                strips: vec![quad(-1.0, 0.0, 4.0, [128, 64, 32, 128]), quad(2.5, 3.0, 3.0, [100, 128, 128, 128])],
            },
            Mesh {
                material: 1,
                group: 0,
                strips: vec![quad(0.5, -1.0, 2.0, [128, 128, 128, 128])],
            },
        ],
        groups: 1,
        group_distance: vec![f32::MAX],
    };
    let mut assets = Assets::default();
    // One colour each, so the GPU's filtering and the rasteriser's nearest texel agree.
    assets.textures.push(Texture {
        width: 4,
        height: 4,
        rgba: [200, 180, 160, 255].repeat(16),
    });
    assets.textures.push(Texture {
        width: 2,
        height: 2,
        rgba: [40, 90, 255, 128].repeat(4),
    });
    let tris = model.triangles(0);
    let glass = Surface {
        shading: Shading::Prelit,
        cutoff: 0,
        depth_cutoff: 0,
        blend: true,
        additive: false,
        depth_write: false,
        clamp: [false; 2],
        keep_coverage: false,
        lod: Default::default(),
        big_screen: false,
    };
    assets.models.insert(
        "board".into(),
        crate::world::Loaded {
            model,
            tris,
            textures: vec![Some(0), Some(1)],
            surfaces: vec![Surface::default(), glass],
            radius: 6.0,
        },
    );
    let scene = Scene {
        name: "test".into(),
        start: v3(0.0, 0.0, 0.0),
        start_dir: v3(0.0, 0.0, 1.0),
        terrain: String::new(),
        fog_color: [90, 110, 140],
        // Fog from 6 to 70 feet: the original's start is 64 feet short of the end at haziness 0.
        fog_near: 5.0,
        fog_far: 70.0,
        fog_visibility: 1.0,
        fog_haziness: 0.0,
        lights: Vec::new(),
        models: vec![
            crate::scene::Placement {
                model: "board".into(),
                pos: v3(0.0, 0.0, 8.0),
                look: v3(0.0, 0.0, 1.0),
                up: v3(0.0, 1.0, 0.0),
            },
            crate::scene::Placement {
                model: "board".into(),
                pos: v3(-3.0, 0.5, 20.0),
                look: v3(0.3, 0.0, 1.0),
                up: v3(0.0, 1.0, 0.0),
            },
        ],
        ..Scene::parse("")
    };
    let camera = Camera {
        eye: v3(0.0, 1.5, 0.0),
        at: v3(0.0, 1.0, 10.0),
        fov: 1.0,
        near: 0.1,
        far: 1000.0,
        up: None,
    };
    (scene, assets, camera)
}

/// A scene with the disc's kind of fog: free07's, 25 to 1,000 feet at haziness 0.7, which the
/// original draws from 280.8 to 1,000 feet.
pub(super) fn fogged() -> Lighting {
    Lighting::of(&crate::scene::Scene::parse(
        "[Fog]\nColorRGB=61,68,76\nVisibility=1.00\nHaziness=0.70\n\
             MinimumFogDistance=25.00\nMaximumFogDistance=1000.00\n",
    ))
}

/// A camera on a map's near edge, 300 feet in, looking along it.
pub(super) fn on_the_near_edge() -> Camera {
    Camera {
        eye: v3(100.0, 30.0, 300.0),
        at: v3(100.0, 20.0, 400.0),
        fov: 1.0,
        near: 2.4,
        far: 1000.0,
        up: None,
    }
}

/// A flat chunk of `cells` cells `size` feet each at chunk (`x`, `z`).
pub(super) fn flat_chunk(cells: u32, size: f32, x: u32, z: u32) -> GroundChunk {
    let side = cells as f32 * size;
    let (x0, z0) = (x as f32 * side, z as f32 * side);
    let vertices = (0..=cells)
        .flat_map(|j| (0..=cells).map(move |i| (i, j)))
        .map(|(i, j)| GroundVertex {
            pos: [x0 + i as f32 * size, 0.0, z0 + j as f32 * size],
            normal: [0.0, 1.0, 0.0],
        })
        .collect();
    GroundChunk {
        vertices,
        cells,
        at: (x, z),
        missing: Vec::new(),
        centre: v3(x0 + side / 2.0, 0.0, z0 + side / 2.0),
        radius: side * std::f32::consts::FRAC_1_SQRT_2,
    }
}

/// [`known_scene`] with a HUD's worth of sprites over it (V30): a picture, plain panels, a disc,
/// a dial's needle, a capsule bar and a glow, the kinds the HUD and the menus are drawn with.
pub(super) fn known_frame(gpu: &mut Renderer, target: &Target, assets: &Assets, scene: &Scene, camera: &Camera) -> Drawn {
    let picture = Texture { width: 8, height: 8, rgba: (0..64u8).flat_map(|i| [i * 4, 255 - i * 4, 128, 255]).collect() };
    gpu.set_images(&[&picture]);
    let (w, h) = (target.frame[2] as f32, target.frame[3] as f32);
    let mut sprites = vec![
        Sprite::image(0, &picture, [0.0, 0.0, 8.0, 8.0], [w * 0.05, h * 0.05, w * 0.2, h * 0.2], [255; 4]),
        Sprite::image(0, &picture, [2.0, 2.0, 6.0, 6.0], [w * 0.7, h * 0.1, w * 0.9, h * 0.3], [255, 255, 255, 160]),
    ];
    // A quad from (x0, y0) to (x1, y1) whose shape is placed with its origin at `o`.
    let panel = |[x0, y0, x1, y1]: [f32; 4], o: [f32; 2], tint: [u8; 4], shape: Shape| {
        let corners = [[x0, y0], [x1, y0], [x1, y1], [x0, y1]];
        Sprite { corners, uv: [[0.0; 2]; 4], local: corners.map(|[x, y]| [x - o[0], y - o[1]]), clamp: [0.0; 4], image: None, tint, shape }
    };
    sprites.push(panel([0.0, h * 0.85, w, h], [0.0, h * 0.85], [0, 0, 0, 140], Shape::Plain));
    let (cx, cy, r) = (w * 0.2, h * 0.7, h * 0.1);
    sprites.push(panel([cx - r, cy - r, cx + r, cy + r], [cx, cy], [250, 200, 40, 220], Shape::Disc { radius: r }));
    let needle = Shape::Needle { tail: r * 0.2, tip: r * 0.9, tail_half: r * 0.08, tip_half: r * 0.02 };
    sprites.push(panel([cx - r, cy - r, cx + r, cy + r], [cx, cy], [255, 40, 40, 255], needle));
    let capsule = Shape::Capsule { size: [w * 0.3, h * 0.04], split: w * 0.18, right: [60, 60, 60, 200] };
    sprites.push(panel([w * 0.6, h * 0.9, w * 0.9, h * 0.94], [w * 0.6, h * 0.9], [40, 220, 90, 255], capsule));
    sprites.push(panel([w * 0.4, h * 0.4, w * 0.6, h * 0.5], [w * 0.4, h * 0.4], [255, 255, 200, 90], Shape::Glow));
    let views = [View { rect: [0, 0, target.frame[2], target.frame[3]], camera, actors: &[] }];
    let light = Lighting::of(scene);
    gpu.render(target, assets, &Scene3 { views: &views, poses: &[], overlay: &[], sprites: &sprites, light: &light })
}

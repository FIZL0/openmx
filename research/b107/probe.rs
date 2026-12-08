//! R86 probe: the port's side of fit.py and screen.py. Not part of the build: copy it into
//! `crates/game-render/tests/` as `zz_r86_probe.rs`, run it, and take it out again.
//! `R86_DIR=/abs/dir cargo test --release -p game-render --test zz_r86_probe`
//! writes `target.raw.top` (free09's paint times its light map, from above, a foot a texel from
//! x 3810, z 3210, 1000 by 900) and `ground.bin` (the ground x, z under every pixel of a 640x448
//! picture from the save state's camera; 0, 0 is sky) into the directory. Takes two minutes.

use game_render::disc::{Disc, Res};
use game_render::splat::Splat;

/// The save state's render camera: eye, and view-projection of eye-relative points (camera.py).
const EYE: [f32; 3] = [4309.642, 214.9663, 3310.1016];
const SEEN: [[f32; 3]; 3] = [
    [1.091283, -0.0031656804, -0.0066433912],
    [0.0, 1.3828168, -0.3112207],
    [0.0076288646, 0.4528398, 0.95031446],
];

#[test]
fn probe() {
    let dir = std::env::var("R86_DIR").expect("R86_DIR");
    let mut disc = Disc::open_configured().expect("the disc");
    let archives: Vec<Res> = ["\\free09.res", "\\free09_2.res"]
        .iter()
        .filter_map(|want| {
            let m = disc.entries().iter().find(|e| e.name.to_ascii_lowercase().ends_with(want))?.name.clone();
            Some(disc.res(&m).unwrap())
        })
        .collect();
    let splat = Splat::load(&archives, "free09", (6912.0, 6912.0)).expect("the splat");
    let mut top = vec![0u8; 1000 * 900 * 3];
    for j in 0..900 {
        for i in 0..1000 {
            let (x, z) = (3810.5 + i as f32, 3210.5 + j as f32);
            let c = splat.paint_at(x, z, 80.0);
            let light = splat.light(x, z).unwrap_or(1.0);
            for k in 0..3 {
                top[3 * (1000 * j + i) + k] = (c[k] as f32 * light).min(255.0) as u8;
            }
        }
    }
    std::fs::write(format!("{dir}/target.raw.top"), &top).unwrap();

    let read = |n: &str| archives.iter().find_map(|a| a.read_suffix(n).ok());
    let scene = game_sim::track::Scene::parse(&read("free09.scn").unwrap()).unwrap();
    let file = read(&scene.terrain_file).or_else(|| read(&scene.terrain_file.replace(".trn", ".ps2.trn"))).unwrap();
    let terrain = game_sim::track::Terrain::parse(&file).unwrap();
    let spacing = terrain.scale.0;
    // Bilinear in a cell; the corners as `Ground::chunks` lays them.
    let height_at = |x: f32, z: f32| {
        let (sx, sz) = ((x / spacing) as u32, (z / spacing) as u32);
        let q = terrain.cell(sx, sz, 1).expect("a cell");
        let (u, v) = (x / spacing - sx as f32, z / spacing - sz as f32);
        let h = |k: usize| q.height[k].0 * spacing;
        (h(0) * (1.0 - u) + h(1) * u) * (1.0 - v) + (h(2) * (1.0 - u) + h(3) * u) * v
    };
    let mut under = Vec::with_capacity(640 * 448 * 8);
    for py in 0..448 {
        for px in 0..640 {
            let (nx, ny) = ((px as f32 + 0.5) / 320.0 - 1.0, 1.0 - (py as f32 + 0.5) / 224.0);
            // The ray d with d.col_x = nx, d.col_y = ny, d.col_w = 1.
            let m: [[f32; 3]; 3] = std::array::from_fn(|i| std::array::from_fn(|r| SEEN[r][i]));
            let d = solve(m, [nx, ny, 1.0]);
            let at = |t: f32| [EYE[0] + d[0] * t, EYE[1] + d[1] * t, EYE[2] + d[2] * t];
            let mut t = 1.0;
            while t < 800.0 && at(t)[1] > height_at(at(t)[0], at(t)[2]) {
                t += 0.25;
            }
            let [x, _, z] = if t < 800.0 { at(t) } else { [0.0; 3] };
            under.extend(x.to_le_bytes());
            under.extend(z.to_le_bytes());
        }
    }
    std::fs::write(format!("{dir}/ground.bin"), under).unwrap();
}

fn solve(m: [[f32; 3]; 3], b: [f32; 3]) -> [f32; 3] {
    let det = |a: [[f32; 3]; 3]| {
        a[0][0] * (a[1][1] * a[2][2] - a[1][2] * a[2][1]) - a[0][1] * (a[1][0] * a[2][2] - a[1][2] * a[2][0])
            + a[0][2] * (a[1][0] * a[2][1] - a[1][1] * a[2][0])
    };
    std::array::from_fn(|k| {
        let mut c = m;
        for i in 0..3 {
            c[i][k] = b[i];
        }
        det(c) / det(m)
    })
}

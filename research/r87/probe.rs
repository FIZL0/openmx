//! R87 probe: the port's paint laid out texel for texel as the original's paint target, and the
//! ground under every screen pixel, both from the cameras in a save state's `eeMemory.bin`. Not part
//! of the build: copy it into `crates/game-render/tests/` as `zz_r87_probe.rs`, run it, take it out.
//! `R87_DIR=/abs/dir cargo test --release -p game-render --test zz_r87_probe`
//! reads `DIR/eeMemory.bin` and writes
//! - `port_target.raw`: 512x832 rgb, the port's paint (times its light map) of the ground point each
//!   texel of the paint target shows, read at that point's own paint depth (0 where it is sky);
//! - `ground.bin`: x, y, z (f32) under every pixel of the 640x448 picture (0, 0, 0 is sky).

use game_render::disc::{Disc, Res};
use game_render::splat::Splat;

#[test]
fn probe() {
    let dir = std::env::var("R87_DIR").expect("R87_DIR");
    let ee = std::fs::read(format!("{dir}/eeMemory.bin")).expect("eeMemory.bin");
    let u32_at = |a: usize| u32::from_le_bytes(ee[a..a + 4].try_into().unwrap());
    let f = |a: usize| f32::from_bits(u32_at(a));
    let camera = u32_at(u32_at(0x49F518) as usize + 0x924) as usize;
    // Row vector convention: clip = [x y z 1] * m.
    let paint: [[f32; 4]; 4] = std::array::from_fn(|r| std::array::from_fn(|c| f(camera + 0xc0 + 16 * r + 4 * c)));

    let mut disc = Disc::open_configured().expect("the disc");
    let archives: Vec<Res> = ["\\free09.res", "\\free09_2.res"]
        .iter()
        .filter_map(|want| {
            let m = disc.entries().iter().find(|e| e.name.to_ascii_lowercase().ends_with(want))?.name.clone();
            Some(disc.res(&m).unwrap())
        })
        .collect();
    let splat = Splat::load(&archives, "free09", (6912.0, 6912.0)).expect("the splat");

    let mut target = vec![0u8; 512 * 832 * 3];
    for v in 0..832 {
        for u in 0..512 {
            let (nx, ny) = ((u as f32 + 0.5) / 256.0 - 1.0, 1.0 - (v as f32 + 0.5) / 416.0);
            // The point (x, 0, z) with clip.x = nx * clip.w and clip.y = ny * clip.w.
            let eq = |c: usize, n: f32| [paint[0][c] - n * paint[0][3], paint[2][c] - n * paint[2][3], n * paint[3][3] - paint[3][c]];
            let (a, b) = (eq(0, nx), eq(1, ny));
            let det = a[0] * b[1] - a[1] * b[0];
            let (x, z) = ((a[2] * b[1] - a[1] * b[2]) / det, (a[0] * b[2] - a[2] * b[0]) / det);
            let depth = x * paint[0][3] + z * paint[2][3] + paint[3][3];
            if depth <= 0.0 || depth > 1000.0 || x < 0.0 || z < 0.0 || x > 6912.0 || z > 6912.0 {
                continue;
            }
            let c = splat.paint_at(x, z, depth);
            let light = splat.light(x, z).unwrap_or(1.0);
            for k in 0..3 {
                target[3 * (512 * v + u) + k] = (c[k] as f32 * light).min(255.0) as u8;
            }
        }
    }
    std::fs::write(format!("{dir}/port_target.raw"), &target).unwrap();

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
    // The render camera: eye, and view-projection of eye-relative points (columns x, y, w).
    let eye = [f(0x46A570), f(0x46A574), f(0x46A578)];
    let seen: [[f32; 3]; 3] = std::array::from_fn(|r| [f(0x46A580 + 16 * r), f(0x46A584 + 16 * r), f(0x46A58C + 16 * r)]);
    let m: [[f32; 3]; 3] = std::array::from_fn(|i| std::array::from_fn(|r| seen[r][i]));
    let mut under = Vec::with_capacity(640 * 448 * 12);
    for py in 0..448 {
        for px in 0..640 {
            let (nx, ny) = ((px as f32 + 0.5) / 320.0 - 1.0, 1.0 - (py as f32 + 0.5) / 224.0);
            let d = solve(m, [nx, ny, 1.0]);
            let at = |t: f32| [eye[0] + d[0] * t, eye[1] + d[1] * t, eye[2] + d[2] * t];
            let mut t = 1.0;
            while t < 800.0 && at(t)[1] > height_at(at(t)[0], at(t)[2]) {
                t += 0.1;
            }
            let p = if t < 800.0 { at(t) } else { [0.0; 3] };
            for c in p {
                under.extend(c.to_le_bytes());
            }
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

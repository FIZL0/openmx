//! B119 scratch: the port's paint target as research/r87/probe.rs lays it out, with the layers'
//! turn as B119_TURN says (1 as is, -1 the other way), written to port_target_<tag>.raw.
use game_render::disc::{Disc, Res};
use game_render::splat::Splat;

#[test]
fn probe() {
    let dir = std::env::var("R87_DIR").expect("R87_DIR");
    let tag = std::env::var("B119_TAG").unwrap_or_default();
    let sign: f32 = std::env::var("B119_TURN").ok().and_then(|s| s.parse().ok()).unwrap_or(1.0);
    let ee = std::fs::read(format!("{dir}/eeMemory.bin")).expect("eeMemory.bin");
    let u32_at = |a: usize| u32::from_le_bytes(ee[a..a + 4].try_into().unwrap());
    let f = |a: usize| f32::from_bits(u32_at(a));
    let camera = u32_at(u32_at(0x49F518) as usize + 0x924) as usize;
    let paint: [[f32; 4]; 4] = std::array::from_fn(|r| std::array::from_fn(|c| f(camera + 0xc0 + 16 * r + 4 * c)));
    let mut disc = Disc::open_configured().expect("the disc");
    let archives: Vec<Res> = ["\\free09.res", "\\free09_2.res"]
        .iter()
        .filter_map(|want| {
            let m = disc.entries().iter().find(|e| e.name.to_ascii_lowercase().ends_with(want))?.name.clone();
            Some(disc.res(&m).unwrap())
        })
        .collect();
    let mut splat = Splat::load(&archives, "free09", (6912.0, 6912.0)).expect("the splat");
    let radians = std::env::var("B119_RAD").is_ok();
    for p in &mut splat.passes {
        if radians {
            p.turn = p.angle.to_degrees().sin_cos();
        }
        p.turn.0 *= sign;
    }
    let mut target = vec![0u8; 512 * 832 * 3];
    for v in 0..832 {
        for u in 0..512 {
            let (nx, ny) = ((u as f32 + 0.5) / 256.0 - 1.0, 1.0 - (v as f32 + 0.5) / 416.0);
            let eq = |c: usize, n: f32| [paint[0][c] - n * paint[0][3], paint[2][c] - n * paint[2][3], n * paint[3][3] - paint[3][c]];
            let (a, b) = (eq(0, nx), eq(1, ny));
            let det = a[0] * b[1] - a[1] * b[0];
            let (x, z) = ((a[2] * b[1] - a[1] * b[2]) / det, (a[0] * b[2] - a[2] * b[0]) / det);
            let depth = x * paint[0][3] + z * paint[2][3] + paint[3][3];
            if depth <= 0.0 || depth > 1000.0 || x < 0.0 || z < 0.0 || x > 6912.0 || z > 6912.0 {
                continue;
            }
            let shift: Vec<f32> = std::env::var("B119_SHIFT").ok().map_or(vec![0.0, 0.0], |s| s.split(',').map(|v| v.parse().unwrap()).collect());
            let c = splat.paint_at(x - shift[0], z - shift[1], depth);
            let light = splat.light(x, z).unwrap_or(1.0);
            for k in 0..3 {
                target[3 * (512 * v + u) + k] = (c[k] as f32 * light).min(255.0) as u8;
            }
        }
    }
    std::fs::write(format!("{dir}/port_target{tag}.raw"), &target).unwrap();
}

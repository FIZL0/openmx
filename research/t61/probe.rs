//! T61 scratch: each free-ride map's paint passes as the port turns them, as JSON on one line per map,
//! `PASSES <map> [...]`: `UScale`, `VScale`, `Angle`, the software path's (sin, cos) (`Pass::turn`,
//! B123) and, as "gpu", the disc-map shader's (`splat_passes_wgsl`, the one a world draws a disc map
//! with, B147), read back out of the generated WGSL. research/t34/compare.py reads one map's line.
//! The shader builder is private to the GPU module, so this runs as one of its unit tests: copy to
//! crates/game-render/src/gpu/tests/zz_t61_probe.rs, add `mod zz_t61_probe;` to
//! crates/game-render/src/gpu/tests.rs, run
//! `cargo test -p game-render --lib zz_t61_probe -- --nocapture > probe.txt`, then undo both.
use super::*;
use crate::disc::Disc;

#[test]
fn probe() {
    let mut disc = Disc::open_configured().expect("the disc");
    for map in ["free06", "free07", "free09", "free10", "free11"] {
        let tail = format!("\\{map}.res");
        let name = disc.entries().iter().find(|e| e.name.to_ascii_lowercase().ends_with(&tail)).expect("the map").name.clone();
        let res = disc.res(&name).unwrap();
        let splat = Splat::load(&[res], map, (8192.0, 8192.0)).expect("the map's paint");
        // Each pass's coordinates are one `vec2f((q.x * COS + q.y * SIN) * ...` in pass order.
        let shader = splat_passes_wgsl(&splat, 0);
        let mut gpu: Vec<(f32, f32)> = Vec::new();
        for part in shader.split("vec2f((q.x * ").skip(1) {
            let (cos, rest) = part.split_once(" + q.y * ").expect("cos");
            let sin = rest.split_once(')').expect("sin").0;
            gpu.push((sin.parse().expect("sin"), cos.parse().expect("cos")));
        }
        assert_eq!(gpu.len(), splat.passes.len(), "{map}: one turn a pass in the shader");
        let rows: Vec<String> = splat
            .passes
            .iter()
            .zip(&gpu)
            .map(|(p, (gs, gc))| {
                format!(
                    "{{\"us\": {:?}, \"vs\": {:?}, \"angle\": {:?}, \"soft\": [{:?}, {:?}], \"gpu\": [{:?}, {:?}]}}",
                    p.scale[0], p.scale[1], p.angle, p.turn.0, p.turn.1, gs, gc
                )
            })
            .collect();
        println!("COUNT {map} passes {} shader turns {}", splat.passes.len(), gpu.len());
        println!("PASSES {map} [{}]", rows.join(", "));
    }
}

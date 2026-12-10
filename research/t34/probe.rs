//! T34 scratch: free09's paint passes as the port turns them, as JSON on one line starting `PASSES `:
//! each pass's `UScale`, `VScale`, `Angle`, the software path's (sin, cos) (`Pass::turn`, B123's table
//! entry) and the GPU ground shader's, read back out of the generated WGSL (`ground_wgsl`, B147), so
//! the numbers are the shader's own and not a copy of what the code is thought to do.
//! The shader builder is private to the GPU module, so this runs as one of its unit tests: copy to
//! crates/game-render/src/gpu/tests/zz_t34_probe.rs, add `mod zz_t34_probe;` to
//! crates/game-render/src/gpu/tests.rs, run
//! `cargo test -p game-render --lib zz_t34_probe -- --nocapture > probe.txt`, then undo both.
use super::*;
use crate::disc::Disc;

#[test]
fn probe() {
    let mut disc = Disc::open_configured().expect("the disc");
    let name = disc.entries().iter().find(|e| e.name.to_ascii_lowercase().ends_with("\\free09.res")).expect("free09").name.clone();
    let res = disc.res(&name).unwrap();
    let splat = Splat::load(&[res], "free09", (8192.0, 8192.0)).expect("free09 paint");
    // Each pass writes one `uv = vec2f((x * COS + z * SIN) * ...` line, in pass order.
    let shader = ground_wgsl(Some(&splat), [1.0; 3]);
    let gpu: Vec<(f32, f32)> = shader
        .lines()
        .filter_map(|l| l.trim().strip_prefix("uv = vec2f((x * "))
        .map(|l| {
            let (cos, rest) = l.split_once(" + z * ").expect("cos");
            let sin = rest.split_once(')').expect("sin").0;
            (sin.parse().expect("sin"), cos.parse().expect("cos"))
        })
        .collect();
    assert_eq!(gpu.len(), splat.passes.len(), "one turn a pass in the shader");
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
    println!("PASSES [{}]", rows.join(", "));
}

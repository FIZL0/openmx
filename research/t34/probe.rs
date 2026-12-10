//! T34 scratch: free09's paint passes as the port turns them, as JSON on one line starting `PASSES `:
//! each pass's `UScale`, `VScale`, `Angle`, the software path's (sin, cos) (`Pass::turn`, B123's table
//! entry) and the GPU ground shader's (`angle.sin_cos()`, ground_wgsl.rs).
//! Copy to crates/game-render/tests/zz_t34_probe.rs, run with `-- --nocapture`, delete the copy.
use game_render::disc::Disc;
use game_render::splat::Splat;

#[test]
fn probe() {
    let mut disc = Disc::open_configured().expect("the disc");
    let name = disc.entries().iter().find(|e| e.name.to_ascii_lowercase().ends_with("\\free09.res")).expect("free09").name.clone();
    let res = disc.res(&name).unwrap();
    let splat = Splat::load(&[res], "free09", (8192.0, 8192.0)).expect("free09 paint");
    let rows: Vec<String> = splat
        .passes
        .iter()
        .map(|p| {
            let (gs, gc) = p.angle.sin_cos();
            format!(
                "{{\"us\": {:?}, \"vs\": {:?}, \"angle\": {:?}, \"soft\": [{:?}, {:?}], \"gpu\": [{:?}, {:?}]}}",
                p.scale[0], p.scale[1], p.angle, p.turn.0, p.turn.1, gs, gc
            )
        })
        .collect();
    println!("PASSES [{}]", rows.join(", "));
}

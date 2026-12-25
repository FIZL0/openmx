//! Print the corners (place and texture coordinates) of every `screen` triangle in a `.psg`.
//!
//! From the repo root, build the ps2-float crate first (OUT is an empty folder of your choice):
//! rustc -O --edition 2021 --crate-type rlib --crate-name ps2_float -o OUT/libps2_float.rlib crates/ps2-float/src/lib.rs
//! rustc -O --edition 2021 -A warnings --extern ps2_float=OUT/libps2_float.rlib -o OUT/screen_uv journal/2026-12-25-T103-big-screen-camera/screen_uv.rs
//! OUT/screen_uv FILE.psg...
#[path = "../../crates/game-render/src/mat.rs"]
mod mat;
#[path = "../../crates/game-render/src/psg.rs"]
mod psg;

fn main() {
    for path in std::env::args().skip(1) {
        let model = psg::Model::parse(&std::fs::read(&path).unwrap()).unwrap();
        for tri in model.triangles(0) {
            if model.materials[tri.material].to_lowercase().contains("screen") {
                let corners: Vec<String> = tri
                    .v
                    .iter()
                    .map(|v| format!("({:.1} {:.1} {:.1}) uv {:.3} {:.3}", v.pos.x, v.pos.y, v.pos.z, v.uv[0], v.uv[1]))
                    .collect();
                println!("{} {}", path.rsplit('/').next().unwrap(), corners.join(" | "));
            }
        }
    }
}

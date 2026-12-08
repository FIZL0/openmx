//! R88 scratch: print free09's paint program (`terrainscreenspacemesh.psm`) from the disc.
//! Copy to crates/game-render/tests/zz_r88_probe.rs, run with `-- --nocapture`, delete the copy.
use game_render::disc::Disc;

#[test]
fn probe() {
    let mut disc = Disc::open_configured().expect("the disc");
    let name = disc.entries().iter().find(|e| e.name.to_ascii_lowercase().ends_with("\\free09.res")).expect("free09").name.clone();
    let res = disc.res(&name).unwrap();
    println!("{}", String::from_utf8_lossy(&res.read_suffix("terrainscreenspacemesh.psm").unwrap()));
}

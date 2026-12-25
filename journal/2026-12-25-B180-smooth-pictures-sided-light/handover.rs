//! B180: how much a Glamis bush changes in brightness as its model hands over to its picture.
//!
//! For every species, from eight sides: the mean drawn luma of the model alone and of the picture
//! alone at the middle of the band, and a ride through the band at 2 feet a frame under the smooth
//! rule, the largest change of the mean luma from one frame to the next.
//!
//! usage: copy to crates/game-render/examples/, then
//! cargo run --release -p game-render --example handover -- TRACK_DIR [cut|original]
use game_render::disc::Res;
use game_render::eco::{Foliage, Grove, Lod, horizontal_fov, jitter, smooth_share};
use game_render::mat::v3;
use game_render::scene::Scene;
use game_render::world::{Assets, Camera};
use game_sim::track;

fn luma(scene: &Scene, assets: &Assets, camera: &Camera) -> f32 {
    let mut f = game_render::Frame::new(640, 480, [0, 0, 0]);
    game_render::draw_scene(&mut f, scene, assets, &[], camera);
    let (mut sum, mut n) = (0.0f64, 0u32);
    for (p, &z) in f.color.chunks_exact(3).zip(&f.depth) {
        if z > 0.0 {
            sum += 0.299 * p[0] as f64 + 0.587 * p[1] as f64 + 0.114 * p[2] as f64;
            n += 1;
        }
    }
    (sum / n.max(1) as f64) as f32
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let archives = vec![Res::folder(std::path::Path::new(&args[1])).unwrap()];
    let foliage = if args.get(2).is_some_and(|a| a == "original") { Foliage::Original } else { Foliage::Cutout };
    let name = archives[0].entries().iter().find(|e| e.name.to_ascii_lowercase().ends_with(".scn")).unwrap().name.clone();
    let bytes = archives[0].read(&name).unwrap();
    let mut look = Scene::parse(&game_render::ini::text(&bytes));
    let place = track::Scene::parse(&bytes).unwrap();
    let file = archives[0].read_suffix(&place.terrain_file).or_else(|_| archives[0].read_suffix(&place.terrain_file.replace(".trn", ".ps2.trn"))).unwrap();
    let terrain = track::Terrain::parse(&file).unwrap();
    let mut assets = Assets::default();
    let mut whole = Grove::load(&archives, &look, &place.terrain, &terrain, &mut assets).unwrap().unwrap();
    whole.foliage = foliage;
    whole.lod = Lod::Smooth;
    (look.fog_near, look.fog_far, look.fog_visibility, look.fog_haziness) = (20000.0, 20000.0, 1.0, 0.0);
    look.models.clear();
    let (near, far) = (whole.near, whole.far);
    println!("band {near} to {far} ft");
    println!("| Species | Plants | Picture / model, mean of 8 sides | least | most | Worst frame, smooth | Worst frame, model or picture alone |");
    println!("|---|---|---|---|---|---|---|");
    let (mut all, mut weight) = (0.0, 0.0);
    for s in 0..whole.ecosystem.species.len() {
        let Some(which) = whole.ecosystem.plants.iter().position(|p| p.species == s) else { continue };
        let plant = whole.ecosystem.plants[which];
        let count = whole.ecosystem.plants.iter().filter(|p| p.species == s).count();
        let mut grove = whole.clone();
        let mut kept = false;
        grove.retain(|p| p.species == s && !std::mem::replace(&mut kept, true));
        let (mut ratios, mut worst, mut alone) = (vec![], 0.0f32, 0.0f32);
        for side in 0..8 {
            let (sn, cs) = (side as f32 * std::f32::consts::TAU / 8.0).sin_cos();
            let camera = |d: f32| Camera {
                eye: plant.pos.add(v3(-sn * d, 6.0, -cs * d)),
                at: plant.pos.add(v3(0.0, plant.height / 2.0, 0.0)),
                fov: 0.35, near: 0.5, far: 20000.0, up: None,
            };
            // The rule's distance is stretched by the lens: from 20 feet past the band to 20 before it.
            let stretch = (horizontal_fov(&camera(1.0), 640.0 / 480.0) / 77.0).sqrt();
            let from = far / stretch + 20.0;
            const FRAMES: usize = 170;
            let mut ride = |n: f32, f: f32| {
                let mut g = grove.clone();
                (g.near, g.far) = (n, f);
                look.ecosystem = Some(g);
                (0..FRAMES).map(|i| luma(&look, &assets, &camera(from - 2.0 * i as f32))).collect::<Vec<_>>()
            };
            let (model, picture, smooth) = (ride(1e6, 1e6), ride(0.0, 0.0), ride(near, far));
            let step = |r: &[f32]| r.windows(2).map(|w| (w[1] / w[0] - 1.0).abs()).fold(0.0f32, f32::max);
            let share = |i: usize| smooth_share((from - 2.0 * i as f32) * stretch, near, far, jitter(which));
            assert!(share(0) == 1.0 && share(FRAMES - 1) == 0.0, "the ride goes through the band");
            let mid = (0..FRAMES).find(|&i| share(i) <= 0.5).unwrap();
            ratios.push(picture[mid] / model[mid]);
            worst = worst.max(step(&smooth));
            alone = alone.max(step(&model)).max(step(&picture));
        }
        let mean = ratios.iter().sum::<f32>() / 8.0;
        all += mean * count as f32;
        weight += count as f32;
        let (lo, hi) = ratios.iter().fold((9.0f32, 0.0f32), |(l, h), &r| (l.min(r), h.max(r)));
        println!("| {} | {count} | {mean:.2} | {lo:.2} | {hi:.2} | {:.1}% | {:.1}% |", whole.models[s], worst * 100.0, alone * 100.0);
    }
    println!("mean over the plants: {:.2}", all / weight);
}

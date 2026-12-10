//! Every model a track shows (scene, toy cars, animated toys), each material it paints with, and
//! the texture file and size that material ends at (F116: which file is the semi's ramp).
//!
//! ```sh
//! cargo run --release -p game-render --example model_textures -- free09
//! ```
//!
//! Reads the disc named in `kit.toml`; writes nothing.

use game_render::disc::{Disc, Res};
use game_render::ini;
use game_render::psg::Model;
use game_render::scene::{Material, Scene};
use game_render::world::{decode_texture, texture_files};

fn main() {
    if let Err(e) = run() {
        eprintln!("model_textures: {e}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), String> {
    let track = std::env::args().nth(1).ok_or("give a track, like free09")?;
    let mut disc = Disc::open_configured()?;
    let mut archives = vec![disc.res(&member_ending(&disc, &format!("{track}.res"))?)?];
    if let Ok(second) = member_ending(&disc, &format!("{track}_2.res")) {
        archives.push(disc.res(&second)?);
    }
    let mut models: Vec<(String, String)> = Vec::new();
    if let Some(scn) = archives[0].entries().iter().find(|e| e.name.to_ascii_lowercase().ends_with(".scn")).map(|e| e.name.clone()) {
        let scene = Scene::parse(&ini::text(&archives[0].read(&scn)?));
        models.extend(scene.models.iter().map(|p| ("scene".to_string(), p.model.clone())));
    }
    if let Some(toy) = archives.iter().find_map(|a| a.read_suffix(&format!("{track}.toy")).ok()) {
        for car in game_render::toy::cars(&ini::text(&toy)) {
            models.push(("car".to_string(), car.stem().to_string()));
        }
    }
    let animated = game_render::animated_toy::Animated::load(&mut archives, &track);
    models.extend(animated.models.iter().map(|m| ("animated".to_string(), m.clone())));
    models.sort();
    models.dedup();
    for (kind, name) in &models {
        let Some(bytes) = archives.iter().find_map(|a| a.read_suffix(&format!("{name}.psg")).ok()) else {
            println!("{kind} {name}: no .psg");
            continue;
        };
        let Ok(model) = Model::parse(&bytes) else {
            println!("{kind} {name}: .psg does not parse");
            continue;
        };
        for (i, mat) in model.materials.iter().enumerate() {
            let strips: usize = model.meshes.iter().filter(|m| m.material == i && m.group == 0).map(|m| m.strips.len()).sum();
            println!("{kind} {name}: {mat} ({strips} strips at the finest level): {}", follow(&archives, mat));
        }
    }
    Ok(())
}

/// A material's texture file and size, or where the chain stops.
fn follow(archives: &[Res], material: &str) -> String {
    let Some(psm) = archives.iter().find_map(|a| a.read_suffix(&format!("{material}.psm")).ok()) else {
        return "no .psm".to_string();
    };
    let files = texture_files(material, &Material::parse(&ini::text(&psm)));
    for file in &files {
        let Some(bytes) = archives.iter().find_map(|a| a.read_suffix(file).ok()) else { continue };
        return match decode_texture(file, &bytes) {
            Some(t) => format!("{}x{} from {file}", t.width, t.height),
            None => format!("{file} does not decode"),
        };
    }
    format!("none of {files:?}")
}

/// The member of `MX.PSR` whose name ends that way, the shortest if several do.
fn member_ending(disc: &Disc, suffix: &str) -> Result<String, String> {
    let want = suffix.to_ascii_lowercase();
    disc.entries()
        .iter()
        .filter(|e| e.name.to_ascii_lowercase().ends_with(&want))
        .min_by_key(|e| e.name.len())
        .map(|e| e.name.clone())
        .ok_or_else(|| format!("MX.PSR has no member ending in {suffix}"))
}

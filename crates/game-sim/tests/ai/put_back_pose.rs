// ---------------------------------------------------------------------------------------------------
// R85: the race put-back pose (F109) against the one each bike of S282c's live sx01 race holds
// ---------------------------------------------------------------------------------------------------
//
// The image's cards and race track go into the port as C31's do (race_sx01.rs). Each card's
// `RaceRules::computer_aim`, then `race::aim_back` on sx01's ground off the disc, against the pose
// saved on that card's bike (`+0x3b0` spot, `+0x3c0` facing, `+0x3d0` up).

use super::path_nets::{S282C_STATE, sx01_files};
use super::race_sx01::{card_of, quad_at, track_of};
use super::*;
use game_sim::race::{self, RaceNotice, RaceRules};
use ps2_oracle::{Ee, Kit};

/// The bike's vtable, held at bike `+0x48` (R79).
const BIKE_VTABLE: u32 = 0x454ef0;

#[test]
fn r85_the_race_put_back_poses_are_the_originals() {
    let Ok(kit) = Kit::load() else { return skip("no kit.toml") };
    let ee = match Ee::from_ram(&kit.ctx("states").join(S282C_STATE)) {
        Ok(ee) => ee,
        Err(why) => return skip(&format!("{why} — S282c's sx01 race image")),
    };
    let Some(at) = named(&["activity_manager"]) else { return };
    let Some(files) = sx01_files("Tracks\\sx01.res", &["tracks\\sx01\\sx01.scn"]) else { return };
    let scene = game_sim::track::Scene::parse(&files[0]).expect("sx01's scene");
    let trn = scene.terrain_file.to_ascii_lowercase().replace(".ps2.trn", ".trn").replace(".trn", ".ps2.trn");
    let trn = sx01_files("Tracks\\sx01.res", &[&trn]).expect("sx01.res read once already");
    let terrain = game_sim::track::Terrain::parse(&trn[0]).expect("sx01's terrain");
    let mut ground = game_sim::world::Ground::new(&terrain, &scene.terrain);
    let curve = game_sim::camera::CurveTable::build();
    let track = track_of(&ee, at[0]);

    let bikes: Vec<u32> = (0x10_0000..0x200_0000u32).step_by(8).filter(|&a| ee.u32_at(a) == BIKE_VTABLE).map(|a| a - 0x48).collect();
    let cards: Vec<(u32, u32)> = bikes.iter().map(|&b| (b, ee.u32_at(b + 0xf9c))).filter(|&(_, c)| c != 0).collect();
    assert_eq!(cards.len(), 4, "four riders: {bikes:x?}");
    // The score manager: the object whose list head (`+0x34`) is one of those cards, in a 3-lap race.
    let mgr = (0x10_0000..0x200_0000u32 - 0x110)
        .step_by(16)
        .find(|&m| cards.iter().any(|&(_, c)| ee.u32_at(m + 0x34) == c) && ee.u32_at(m + 0x94) == 3)
        .expect("the score manager");
    let aim_ahead = F(f32::from_bits(ee.u32_at(mgr + 0x104)));
    let rules: RaceRules = race::supercross_rules(3);
    eprintln!("manager {mgr:x}: aim ahead {} (the port's supercross rules: {})", aim_ahead.0, rules.watch.aim_ahead.0);
    assert_eq!(aim_ahead, rules.watch.aim_ahead);

    let mut worst = [0.0f32; 3];
    for (bike, at) in cards {
        let raw: Vec<u8> = (0..0x1d0u32).step_by(4).flat_map(|o| ee.u32_at(at + o).to_le_bytes()).collect();
        let mut card = card_of(&raw, &track).expect("a card on the track");
        let was = card.aim;
        let mut paths = track.paths.clone();
        let Some(RaceNotice::Aim { point, ahead }) = rules.computer_aim(&mut card, &mut paths, &track.course) else {
            panic!("bike {bike:x}: no aim (on_track {})", card.lap.on_track);
        };
        let back = race::aim_back(point, ahead, &mut ground, &curve, &mut None).unwrap_or_else(|| panic!("bike {bike:x}: spot refused"));
        eprintln!("bike {bike:x} card {at:x} flags {:#x} aim spot {:?} (image {was:?}) to_line {}", card.lap.flags, card.aim, card.lap.to_line_kept.0);
        let seen = card.lap.seen.now;
        eprintln!("  seen ({:.3}, {:.3}, {:.3})", seen.x(), seen.y(), seen.z());
        for (k, (name, mine, off)) in [("spot", back.at, 0x3b0), ("facing", back.facing, 0x3c0), ("up", back.up, 0x3d0)].into_iter().enumerate() {
            let theirs = quad_at(&ee, bike + off);
            let apart = ((mine.x() - theirs.x()).powi(2) + (mine.y() - theirs.y()).powi(2) + (mine.z() - theirs.z()).powi(2) + (mine.w() - theirs.w()).powi(2)).sqrt();
            worst[k] = worst[k].max(apart);
            eprintln!("  {name}: port {:?}\n  {name}: game {:?}\n  {name}: apart {apart:.6}", mine.to_bits().map(f32::from_bits), theirs.to_bits().map(f32::from_bits));
        }
    }
    eprintln!("worst: spot {} ft, facing {}, up {}", worst[0], worst[1], worst[2]);
    assert!(worst[0] < 0.01, "spots part by {} ft", worst[0]);
    // Facing and up are unit vectors, held far tighter than the spot.
    assert!(worst[1] < 1e-5 && worst[2] < 1e-5, "facing parts by {}, up by {}", worst[1], worst[2]);
}

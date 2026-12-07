//! B103: the ragdoll's rests are the original's, bit for bit.
//!
//! The original's rest of part i is the quaternion of its joint record (actor `+0x234`, 0x60 bytes
//! each, quaternion at `+0x50`), read as stored: no normalise and no w sign rule (R78,
//! `journal/2026-12-06-R78-shell-ragdoll-rests`). The test writes each image's stored quaternions
//! into the shell's live pose, calls `Body::ragdoll_posed`, and asserts its rests are those
//! quaternions bit for bit.
//!
//! Needs the user's own disc and the captures `r14` and `s62` (EE RAM images of rider body actors),
//! so it skips with the reason when one is not there. `research/r78/rests.rs` is the measuring
//! version, which also prints how far the old path was.

use game_render::disc::Disc;
use game_render::psg::Model;
use game_render::rider::{Body, Ragdolled, Sex};
use game_sim::rider;
use game_sim::trick::{Set as Stunts24, Stunts};
use ps2_oracle::{Ee, Kit, addr, skip};

const PARTS: usize = 18;

type Q = [f32; 4];

/// Every rider body actor in the image: 22 joint records at `+0x234`, 18 parts at `+0x2f4`.
fn actors(ee: &Ee) -> Vec<u32> {
    let ram = |p: u32| (0x0010_0000..0x01ff_0000).contains(&p) && p % 4 == 0;
    (0x0010_0000u32..0x01ff_0000)
        .step_by(16)
        .filter(|&a| ee.u32_at(a + 0x230) == 22 && ee.u32_at(a + 0x2e0) == PARTS as u32)
        .filter(|&a| ram(ee.u32_at(a + 0x234)) && ram(ee.u32_at(a + 0x2f4)))
        .collect()
}

/// The actor's 18 rests as stored: part i's joint record's quaternion.
fn stored(ee: &Ee, a: u32) -> Vec<Q> {
    let parts = ee.u32_at(a + 0x2f4);
    (0..PARTS as u32)
        .map(|i| {
            let at = ee.u32_at(a + 0x234) + 0x60 * ee.u32_at(parts + 0xb0 * i + 0x40) + 0x50;
            [0, 4, 8, 12].map(|k| ee.f32_at(at + k))
        })
        .collect()
}

fn member(disc: &Disc, ends: &str) -> String {
    disc.entries()
        .iter()
        .filter(|e| e.name.to_ascii_lowercase().ends_with(ends))
        .min_by_key(|e| e.name.len())
        .map(|e| e.name.clone())
        .expect("the disc member")
}

/// The shell's thq1 body, riding the 250, and its ragdoll rig.
fn shell_body(disc: &mut Disc) -> (Body, Ragdolled) {
    let rider_name = member(disc, "thq1.res");
    let app = member(disc, "appstart.res");
    let bike = member(disc, "250sx.res");
    let table = disc.res(&app).unwrap().read_suffix("rider\\anim\\stunts.ini").unwrap();
    let set = Stunts24::new(Stunts::parse(&table).unwrap().selection(0));
    let tables = rider::Tables::build();
    let phy = disc.res(&bike).unwrap().read_suffix(".phy").unwrap();
    let phy = game_sim::phy::Phy::read_bytes(&phy, &tables.ride.curve);
    let res = disc.res(&rider_name).unwrap();
    let mut body = Body::load(vec![res], "thq1", Sex::Male, "", &set.stunts, phy.motion()).unwrap();
    let res = disc.res(&rider_name).unwrap();
    let file = res.read_suffix("anim\\mrider.phy").unwrap();
    let model = Model::parse(&res.read_suffix(&format!("{}.psg", body.geometry())).unwrap()).unwrap();
    let doll = body.ragdoll_rig(&model, &file).expect("the ragdoll rig");
    (body, doll)
}

#[test]
fn ragdoll_rests_are_the_stored_quaternions_bit_for_bit() {
    let mut disc = match Disc::open_configured() {
        Ok(d) => d,
        Err(why) => return skip(&why.to_string()),
    };
    let kit = match Kit::load() {
        Ok(k) => k,
        Err(why) => return skip(&why),
    };
    let mut paths = Vec::new();
    for capture in ["r14", "s62"] {
        let dir = kit.ctx("capture").join(capture);
        let Ok(entries) = std::fs::read_dir(&dir) else {
            return skip(&format!("{} is not there: R78's RAM images of rider body actors", dir.display()));
        };
        paths.extend(entries.map(|e| e.unwrap().path()).filter(|p| {
            let name = p.to_string_lossy();
            name.ends_with(".ee.bin") || name.ends_with(".ram")
        }));
    }
    paths.sort();
    let (mut body, doll) = shell_body(&mut disc);
    assert_eq!(doll.nodes.len(), PARTS, "the rig's parts");

    let (mut rests, mut equal) = (0usize, 0usize);
    let mut first_miss = None;
    for path in &paths {
        let mut ee = Ee::from_ram(path).unwrap_or_else(|e| panic!("{e}"));
        ee.set(28, u64::from(addr("boot_gp").unwrap()));
        for a in actors(&ee) {
            let theirs = stored(&ee, a);
            for (i, &node) in doll.nodes.iter().enumerate() {
                body.rig.set.pose.rot[node] = theirs[i];
                body.rig.set.pose.turned[node] = true;
            }
            let posed = body.ragdoll_posed(&doll);
            assert_eq!(posed.rests.len(), PARTS);
            for (i, (&want, got)) in theirs.iter().zip(&posed.rests).enumerate() {
                let got = [got.x(), got.y(), got.z(), got.w()];
                rests += 1;
                if (0..4).all(|k| want[k].to_bits() == got[k].to_bits()) {
                    equal += 1;
                } else if first_miss.is_none() {
                    first_miss = Some(format!("{} actor {a:#x} part {i}: want {want:?}, got {got:?}", path.display()));
                }
            }
        }
    }
    assert!(rests > 0, "no rider body actor in any image of r14 or s62");
    assert_eq!(equal, rests, "rests bit-equal to the stored quaternions; first miss: {first_miss:?}");
}

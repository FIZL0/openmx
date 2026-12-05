//! P2's ragdoll for [`super::r53_ride`] (S510c): the kit as the shell builds it (a copy of
//! `tests/replay.rs`'s `the_ragdoll_kit`) and the bones put on the original's.

use game_render::disc::Disc;
use game_sim::ragdoll_ride::{Down, Kit};
use ps2_float::{F, Vf};
use ps2_oracle::Ee;
use std::sync::Arc;

/// The ragdoll's kit as the shell builds it: the rider's body and model off the disc, the rider
/// file's parts and pins, and the wreck bike's sphere and mesh.
pub fn kit(disc: &mut Disc) -> Option<Kit> {
    let names: Vec<String> =
        disc.entries().iter().filter(|e| e.name.to_ascii_lowercase().ends_with(".res")).map(|e| e.name.clone()).collect();
    let rider_name = names.iter().filter(|n| n.to_ascii_lowercase().ends_with("thq1.res")).min_by_key(|n| n.len())?.clone();
    let res = disc.res(&rider_name).ok()?;
    let rider_file = res.read_suffix("mrider.phy").ok()?;
    let mut body = game_render::rider::Body::load(vec![disc.res(&rider_name).ok()?], "thq1", game_render::rider::Sex::Male, "", &[], game_sim::motion::Params::default())
        .expect("the rider's body loads");
    let model = game_render::psg::Model::parse(&res.read_suffix(&format!("{}.psg", body.geometry())).ok()?).expect("the model parses");
    let doll = body.ragdoll_rig(&model, &rider_file).expect("every part names a node");
    let mut kit = Kit::new(&rider_file, doll.rig);
    let col = names.iter().find_map(|n| disc.res(n).ok().and_then(|r| r.read_suffix("wreckbikef.col").ok()));
    kit.bike = col.as_deref().and_then(game_sim::ragdoll_ride::bike_sphere);
    kit.bike_mesh = col.as_deref().and_then(game_sim::ragdoll_scene::Bike::parse).map(Arc::new);
    Some(kit)
}

/// Every bone of `doll` put on the original's: the body (the layout [`super::read_body`] reads),
/// mass, inertia and reference of each part of the body actor at `a` (`+0x2f4`, `0xb0` each, its
/// body at `+0xa4`; `tests/replay.rs`'s `s273_doll`). The wreck's flags and pins stay the Sim's.
pub fn put(ee: &Ee, a: u32, doll: &mut Down) {
    let f = |at: u32| F(ee.f32_at(at));
    let quad = |at: u32| Vf::from_bits([0, 4, 8, 12].map(|k| ee.u32_at(at + k)));
    let parts = ee.u32_at(a + 0x2f4);
    for (i, bone) in doll.ragdoll.bones.iter_mut().enumerate() {
        let b = ee.u32_at(parts + 0xb0 * i as u32 + 0xa4);
        super::read_body(ee, b, &mut bone.body);
        bone.mass = f(b + 0x0c);
        bone.inertia = quad(b + 0x110);
        bone.reference = quad(b + 0x160);
    }
    // Each joint's pin's limit marks (`+0xa0` this step's, `+0xb0` kept until the joint torque
    // reads them), from the actor's joint list (`+0x4c0`, `0x50` each, its pin at `+8`): a lane
    // the Sim's own ticks before the hold marked would else free the stiffening tick's torque
    // where the original's clamps it (B80).
    let joints = ee.u32_at(a + 0x4c0);
    for (i, pin) in doll.ragdoll.pins[4..].iter_mut().enumerate() {
        let p = ee.u32_at(joints + 0x50 * i as u32 + 8);
        pin.hit = quad(p + 0xa0);
        pin.sticky = quad(p + 0xb0);
    }
}

/// The original's generator (`rand`'s two words at `0x423b30`), as `tests/replay.rs`'s R24 ride reads
/// it (B76).
pub fn rand_state(ee: &Ee) -> u64 {
    u64::from(ee.u32_at(0x0042_3b30)) | u64::from(ee.u32_at(0x0042_3b34)) << 32
}

/// The throw's force the original's wreck entry drew for the body actor at `a` (`+0x6d0`, kept as
/// drawn) (B76).
pub fn drawn(ee: &Ee, a: u32) -> Vf {
    Vf::from_bits([0, 4, 8, 12].map(|k| ee.u32_at(a + 0x6d0 + k)))
}

/// Each of the `n` parts' rest of the body actor at `a`, as the original's joint torques read it: the
/// part's joint (part `+0x40`) in the actor's joint records (`+0x234`, `0x60` each, its turn at
/// `+0x50`), made whole with `w` not below zero, as the shell's `Body::ragdoll_posed` does.
pub fn rests(ee: &Ee, a: u32, n: usize) -> Vec<Vf> {
    let quad = |at: u32| Vf::from_bits([0, 4, 8, 12].map(|k| ee.u32_at(at + k)));
    let parts = ee.u32_at(a + 0x2f4);
    (0..n as u32)
        .map(|i| {
            let q = quad(ee.u32_at(a + 0x234) + 0x60 * ee.u32_at(parts + 0xb0 * i + 0x40) + 0x50);
            let (x, y, z, w) = (q.x(), q.y(), q.z(), q.w());
            let len = (x * x + y * y + z * z + w * w).sqrt();
            let k = if w < 0.0 { -1.0 / len } else { 1.0 / len };
            Vf::new(x * k, y * k, z * k, w * k)
        })
        .collect()
}

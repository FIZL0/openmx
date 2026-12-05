//! B72: MX vs. ATV's cars seat their driver where SLUS-21104 does, proved on MD39a's RAM images of
//! each of the five cars driven (`context/mxvatv-ps2/md39a/<car>.ee.bin`).
//!
//! The car's driver request, as SLUS-21104 leaves it in the car object:
//!
//! - **+0x830** points at the pelvis box, which holds the car `.phy`'s `[Animation]`
//!   `PelvisBoxPosition` (in the truck at +0x14c0, in the buggy and the baja at +0x1400);
//! - **+0x8d0** is the phase, 0.5 with the wheel centred;
//! - **+0x8e0** is the base, the car's model origin (the root node's world position, which the car
//!   keeps at +0x7c0 too), and **+0x8f0** the car's turn as a quaternion `(x, y, z, w)`.
//!
//! So the body's root goes at the model's origin plus the pelvis box, no centre of mass in it
//! (`game_render::car::origin_seat`), unlike MX Unleashed's car (base = the centre of mass, B52's
//! `car_driver_seat.rs`). The driver's 22 bones in the truck's and the baja's images are MX
//! Unleashed's `baja_steer` played there unheld at the phase, to 0.06 ft
//! (`game_render::car::mxvatv_steer_clip`). The buggy's driver plays SLUS-21104's own
//! `buggy_steer`, which differs from MX Unleashed's by up to half a foot, and the golf cart's and the
//! sandrail's clips are not in MX Unleashed's archive; their bones are not held to the port here.

use game_render::car;
use game_render::disc::{Disc, Res};
use game_render::mat::V3;
use game_render::rider::{Body, Sex};
use game_sim::car::MxvatvMachine;
use game_sim::trick::{Set as Stunts24, Stunts};
use game_sim::{phy::Phy, rider};
use ps2_oracle::{Kit, skip};

fn member(disc: &Disc, ends: &str) -> Option<String> {
    let want = ends.to_ascii_lowercase();
    disc.entries().iter().filter(|e| e.name.to_ascii_lowercase().ends_with(&want)).min_by_key(|e| e.name.len()).map(|e| e.name.clone())
}

fn res(disc: &mut Disc, ends: &str) -> Res {
    let name = member(disc, ends).unwrap_or_else(|| panic!("the disc has no {ends}"));
    disc.res(&name).unwrap_or_else(|why| panic!("{name} does not open: {why}"))
}

/// The rider's body, as `car_driver_seat.rs` loads it.
fn body(disc: &mut Disc) -> Body {
    let app = res(disc, "appstart.res");
    let table = app.read_suffix("rider\\anim\\stunts.ini").expect("the app archive has no stunt table");
    let set = Stunts24::new(Stunts::parse(&table).expect("the stunt table parses").selection(0));
    let tables = rider::Tables::build();
    let bike = res(disc, "250sx.res");
    let p = Phy::read_bytes(&bike.read_suffix(".phy").expect("the bike has a .phy"), &tables.ride.curve);
    Body::load(vec![res(disc, "thq1.res")], "thq1", Sex::Male, "", &set.stunts, p.motion()).unwrap_or_else(|why| panic!("the body did not load: {why}"))
}

fn u32_at(ram: &[u8], a: usize) -> u32 {
    u32::from_le_bytes(ram[a..a + 4].try_into().unwrap())
}

fn f32_at(ram: &[u8], a: usize) -> f32 {
    f32::from_bits(u32_at(ram, a))
}

fn v3_at(ram: &[u8], a: usize) -> V3 {
    game_render::v3(f32_at(ram, a), f32_at(ram, a + 4), f32_at(ram, a + 8))
}

/// The car object's words SLUS-21104's driver request leaves.
mod at {
    pub const POSITION: usize = 0x7c0;
    pub const OFFSET: usize = 0x830;
    pub const PHASE: usize = 0x8d0;
    pub const BASE: usize = 0x8e0;
    pub const TURN: usize = 0x8f0;
}

struct Case {
    image: &'static str,
    phy: &'static str,
    machine: MxvatvMachine,
    car: usize,
    /// The driver's first bone (its pelvis) in the image, for the cars whose clip the port has.
    bones: Option<usize>,
}

const CASES: [Case; 5] = [
    Case { image: "buggy", phy: "buggy", machine: MxvatvMachine::Buggy, car: 0x0159_8e10, bones: None },
    Case { image: "baja", phy: "baja", machine: MxvatvMachine::Baja, car: 0x0159_8e10, bones: Some(0x0077_adc0) },
    Case { image: "truck", phy: "monstertruck", machine: MxvatvMachine::MonsterTruck, car: 0x0159_8e10, bones: Some(0x0077_83c0) },
    Case { image: "golf", phy: "golfcart", machine: MxvatvMachine::GolfCart, car: 0x01b0_dac0, bones: None },
    Case { image: "sandrail", phy: "sandrail", machine: MxvatvMachine::Sandrail, car: 0x01b1_58a0, bones: None },
];

#[test]
fn mxvatv_cars_seat_the_driver_at_the_pelvis_box_on_the_model_origin_as_slus_21104_does() {
    let kit = match Kit::load() {
        Ok(k) => k,
        Err(why) => return skip(&why),
    };
    let images = kit.ctx("mxvatv-ps2/md39a");
    let phys = kit.ctx("mxvatv-ps2/md39/phy");
    if !images.join(format!("truck.ee{}", ".bin")).exists() || !phys.join("monstertruck.phy").exists() {
        return skip(&format!("no MD39a images in {} (or no .phy in {})", images.display(), phys.display()));
    }
    let mut disc = match Disc::open_configured() {
        Ok(d) => d,
        Err(why) => return skip(&why),
    };
    let mut body = body(&mut disc);
    for case in &CASES {
        let ram = std::fs::read(images.join(format!("{}.ee{}", case.image, ".bin"))).unwrap_or_else(|why| panic!("{}: {why}", case.image));
        let phy = std::fs::read(phys.join(format!("{}.phy", case.phy))).unwrap();
        let phy = game_sim::car::Car::read_mxvatv_bytes(&phy, case.machine).car;
        let c = case.car;
        let name = case.image;

        // The request: the box is the .phy's, the phase centred, the base the car's origin.
        let seat = car::origin_seat(&phy);
        let boxed = v3_at(&ram, (u32_at(&ram, c + at::OFFSET) & 0x01ff_ffff) as usize);
        assert!(boxed.sub(seat).len() < 1e-6, "{name}: the request's pelvis box {boxed:?} is the .phy's {seat:?}");
        let phase = f32_at(&ram, c + at::PHASE);
        assert_eq!(phase, 0.5, "{name}: the phase");
        let base = v3_at(&ram, c + at::BASE);
        assert_eq!(base, v3_at(&ram, c + at::POSITION), "{name}: the base is the car's origin");

        let Some(bones) = case.bones else { continue };
        let clip = car::mxvatv_steer_clip(case.machine).expect("the port has the clip");
        assert_eq!(clip, car::BAJA_STEER);
        // The bones in the car's model space, through the request's own turn.
        let q: [f32; 4] = std::array::from_fn(|i| f32_at(&ram, c + at::TURN + 4 * i));
        let (x, y, z, w) = (q[0], q[1], q[2], q[3]);
        let rows = [
            [1.0 - 2.0 * (y * y + z * z), 2.0 * (x * y + w * z), 2.0 * (x * z - w * y)],
            [2.0 * (x * y - w * z), 1.0 - 2.0 * (x * x + z * z), 2.0 * (y * z + w * x)],
            [2.0 * (x * z + w * y), 2.0 * (y * z - w * x), 1.0 - 2.0 * (x * x + y * y)],
        ];
        let local = |p: V3| {
            let d = p.sub(base);
            let r = |i: usize| d.x * rows[i][0] + d.y * rows[i][1] + d.z * rows[i][2];
            game_render::v3(r(0), r(1), r(2))
        };
        let palette = car::driver_palette(&mut body, &[None; 4], clip, phase).expect("the rider has the clip");
        let worst = (0..22)
            .map(|k| {
                let ram_bone = local(v3_at(&ram, bones + 0x40 * k + 0x30));
                let m = palette[k].0[3];
                ram_bone.sub(seat.add(game_render::v3(m[0], m[1], m[2]))).len()
            })
            .fold(0.0f32, |m, v| if v.is_nan() { f32::MAX } else { m.max(v) });
        println!("{name}: the 22 bones at {bones:#x}, seat {seat:?}, worst {worst:.4} ft");
        assert!(worst < 0.06, "{name}: the driver's bones are {clip} at the pelvis box (worst {worst} ft)");
    }
}

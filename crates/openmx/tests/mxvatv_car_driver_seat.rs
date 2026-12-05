//! B72: MX vs. ATV's cars seat their driver where SLUS-21104 does, proved on MD39a's RAM images of
//! each of the five cars driven (`context/mxvatv-ps2/md39a/<car>.ee.bin`).
//!
//! The car's driver request, as SLUS-21104 leaves it in the car object:
//!
//! - **+0x830** points at the pelvis box, which holds the car `.phy`'s `[Animation]`
//!   `PelvisBoxPosition` (in the truck at +0x14c0, in the buggy and the baja at +0x1400);
//! - **+0x8d0** is the phase, 0.5 with the wheel centred: `0.5 * (1 + steer)` of the steer after its
//!   rate limit (+0x11d0), proved bit for bit by running each car's request with the wheel turned
//!   (F101, `game_render::car::mxvatv_driver_phase`);
//! - **+0x8e0** is the base, the car's model origin (the root node's world position, which the car
//!   keeps at +0x7c0 too), and **+0x8f0** the car's turn as a quaternion `(x, y, z, w)`.
//!
//! So the body's root goes at the model's origin plus the pelvis box, no centre of mass in it
//! (`game_render::car::origin_seat`), unlike MX Unleashed's car (base = the centre of mass, B52's
//! `car_driver_seat.rs`).
//!
//! F102: the driver's 22 bones in the buggy's, the baja's, the truck's and the sandrail's images are
//! SLUS-21104's own steer clip (`game_render::car::mxvatv_own_steer`, `Rider\Anim\<clip>.mot`, which
//! the car pack carries; here off `md39a/rider/`) played there unheld at the phase, to 0.005 ft.
//! The golf cart's are not: its driver's hands and feet sit on the cart's `Dummy_Hand_*` and
//! `Dummy_Foot_*` nodes (no `_pos`, which only the golf cart has) and its pelvis 3.85 ft up, the
//! bottom of its pelvis box, not at the box (4.15 ft up), so `Golf_steer` unheld at the box is
//! 3.65 ft off. Its bones are not proved here until that rule is traced.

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
    /// The driver's first bone (its pelvis) in the image, for the cars whose driver plays its clip
    /// unheld at the box. The golf cart's driver is at 0x76be40 (and again at 0x779460), held.
    bones: Option<usize>,
}

const CASES: [Case; 5] = [
    Case { image: "buggy", phy: "buggy", machine: MxvatvMachine::Buggy, car: 0x0159_8e10, bones: Some(0x0077_83c0) },
    Case { image: "baja", phy: "baja", machine: MxvatvMachine::Baja, car: 0x0159_8e10, bones: Some(0x0077_adc0) },
    Case { image: "truck", phy: "monstertruck", machine: MxvatvMachine::MonsterTruck, car: 0x0159_8e10, bones: Some(0x0077_83c0) },
    Case { image: "golf", phy: "golfcart", machine: MxvatvMachine::GolfCart, car: 0x01b0_dac0, bones: None },
    Case { image: "sandrail", phy: "sandrail", machine: MxvatvMachine::Sandrail, car: 0x01b1_58a0, bones: Some(0x0076_be40) },
];

/// The worst of the driver's 22 bones in the image (`bones`) against `palette` at `seat`, in the
/// car's model space through the request's own base and turn, ft.
fn worst(ram: &[u8], c: usize, bones: usize, seat: V3, palette: &[game_render::mat::M4]) -> f32 {
    let base = v3_at(ram, c + at::BASE);
    let q: [f32; 4] = std::array::from_fn(|i| f32_at(ram, c + at::TURN + 4 * i));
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
    (0..22)
        .map(|k| {
            let ram_bone = local(v3_at(ram, bones + 0x40 * k + 0x30));
            let m = palette[k].0[3];
            ram_bone.sub(seat.add(game_render::v3(m[0], m[1], m[2]))).len()
        })
        .fold(0.0f32, |m, v| if v.is_nan() { f32::MAX } else { m.max(v) })
}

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
    // SLUS-21104's four steer clips, off its PSR (`discx x mxvatv 'Rider\Anim\*_steer.mot'`).
    let rider = images.join("rider");
    if !rider.join("Golf_steer.mot").exists() {
        return skip(&format!("no SLUS-21104 steer clips in {}", rider.display()));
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

        // F102: the driver's 22 bones are SLUS-21104's own steer clip, bound out of the car pack
        // (`Rider\Anim\<clip>.mot`, here off `md39a/rider/`), played unheld at the pelvis box.
        assert_eq!(car::mxvatv_steer_unheld(case.machine), case.bones.is_some(), "{name}: whether the port plays the clip unheld at the box");
        let Some(bones) = case.bones else { continue };
        let own = car::mxvatv_own_steer(case.machine);
        let bytes = std::fs::read(rider.join(format!("{own}.mot"))).unwrap_or_else(|why| panic!("{own}.mot: {why}"));
        let clip = game_render::skin::Clip::parse(&bytes).unwrap_or_else(|why| panic!("{own}.mot: {why}"));
        let bound = car::bind_mxvatv_steer(&mut body, case.machine, &clip);
        let palette = car::driver_palette(&mut body, &[None; 4], &bound, phase).expect("the clip is bound");
        let worst = worst(&ram, c, bones, seat, &palette);
        println!("{name}: the 22 bones at {bones:#x}, {own} at {seat:?}, worst {worst:.4} ft");
        assert!(worst < 0.01, "{name}: the driver's bones are SLUS-21104's {own} at the pelvis box (worst {worst} ft)");
    }
}

/// SLUS-21104's driver request for each car (its class's), which writes the phase.
fn request(machine: MxvatvMachine) -> u32 {
    match machine {
        MxvatvMachine::MonsterTruck => 0x004d_6d80,
        MxvatvMachine::GolfCart => 0x004c_f7f0,
        _ => 0x004c_5370,
    }
}

/// The steer after its rate limit, which the request reads (`atv_car::State::steer_input`).
const STEER_INPUT: u32 = 0x11d0;

#[test]
fn mxvatv_cars_driver_leans_with_the_steer_as_slus_21104_does() {
    // F101: each car's own request run in the interpreter on its MD39a image with the wheel turned
    // (the steer poked), and the phase it writes (+0x8d0) is the port's target, bit for bit; held
    // (the car's latch up), the port's lean is that phase at once.
    let kit = match Kit::load() {
        Ok(k) => k,
        Err(why) => return skip(&why),
    };
    let images = kit.ctx("mxvatv-ps2/md39a");
    for case in &CASES {
        let path = images.join(format!("{}.ee{}", case.image, ".bin"));
        if !path.exists() {
            skip(&format!("{} is not there (MD39a)", path.display()));
            continue;
        }
        for steer in [-1.0f32, -0.62, -0.1, 0.0, 0.37, 0.8, 1.0] {
            let mut ee = ps2_oracle::Ee::from_ram(&path).unwrap_or_else(|e| panic!("{e}"));
            let c = case.car as u32;
            ee.set_f32(c + STEER_INPUT, steer);
            ee.set_f32(c + at::PHASE as u32, f32::NAN);
            ee.call(request(case.machine), &[u64::from(c)], &[], 2_000_000);
            let slus = ee.f32_at(c + at::PHASE as u32);
            let port = car::mxvatv_driver_phase(ps2_float::F(steer)).0;
            assert_eq!(slus.to_bits(), port.to_bits(), "{}: steer {steer}: SLUS-21104's phase {slus}, the port's {port}", case.image);
            let mut lean = game_sim::biplane_anim::Lean::default();
            lean.ease(ps2_float::F(1.0 / 30.0), ps2_float::F(port), ps2_float::F(0.0), true);
            assert_eq!(lean.weights().0.0, port.clamp(0.0, 1.0), "{}: steer {steer}: the held lean", case.image);
        }
        println!("{}: the request's phase is 0.5 * (1 + steer) at seven steers", case.image);
    }
}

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
//!
//! B77 traced it: the golf cart's request asks for a held driver (mode word 1) in five boxes with
//! its limbs on the Dummy nodes (`mxvatv_golf_cart_asks_for_a_held_driver_in_five_boxes_...`), which
//! SLUS-21104's rider update (atv 0x004ef320) poses with its rider body, not a clip; with no port of
//! that body yet, the golf cart's bones stay unproved.
//!
//! F104 found that body is MX Unleashed's riding body with five box constraints where MXU has one,
//! and that the image holds it settled (`mxvatv_golf_driver_is_the_riding_body_with_five_boxes_...`).
//!
//! F104b proves the golf cart's 22 bones (`mxvatv_golf_driver_settles_in_the_cart_...`): the riding
//! body (`game_render::car::GolfDriver`), its kit built from SLUS-21104's `mrider.phy` over the thq1
//! body with SLUS-21104's centres of mass (`game_render::car::mxvatv_rider_rig`), its foot offsets
//! and world read off the golf actor, held by the cart's request in the five boxes, its spring
//! pulling to `Golf_steer` at the phase hung at the request's frame (not at the pelvis box), settles
//! within 0.006 ft of the image's bones.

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

/// The golf cart's `[Animation]` boxes, position and size each, in the order its request points at
/// them: pelvis, head, upper torso, right shoulder, left shoulder.
const GOLF_BOXES: [&str; 5] = ["PelvisBox", "HeadBox", "UpperTorsoBox", "UpperRShoulderBox", "UpperLShoulderBox"];

/// `<key>Position`/`<key>Size = x, y, z` out of a `.phy`'s text.
fn phy_v3(text: &str, key: &str) -> V3 {
    let line = text.lines().find(|l| l.split('=').next().is_some_and(|k| k.trim() == key)).unwrap_or_else(|| panic!("the .phy has no {key}"));
    let n: Vec<f32> = line.split('=').nth(1).unwrap().split(',').map(|s| s.trim().parse().unwrap()).collect();
    game_render::v3(n[0], n[1], n[2])
}

#[test]
fn mxvatv_golf_cart_asks_for_a_held_driver_in_five_boxes_as_slus_21104_does() {
    // B77: the golf cart's request (atv 0x004cf7f0) is not the other cars'. It sets the request's
    // mode word (+0x738) to 1, where the others leave 0; SLUS-21104's rider update (atv 0x004ef320)
    // plays the clip unheld at the pelvis box only on 0. It points +0x830..+0x854 at five boxes
    // (position, size) the cart keeps at +0x1640.., its `.phy`'s pelvis, head, torso and shoulder
    // boxes, where the others point at the pelvis box alone; the rider update copies all five into
    // the rider (actor +0x430..+0x4c0). And its limb targets (+0x7f0..+0x820) come from the cart's
    // Dummy_Hand_*/Dummy_Foot_* nodes (+0x1630..+0x163c), which the driver's hands and feet sit on.
    let kit = match Kit::load() {
        Ok(k) => k,
        Err(why) => return skip(&why),
    };
    let images = kit.ctx("mxvatv-ps2/md39a");
    let phys = kit.ctx("mxvatv-ps2/md39/phy");
    if !images.join(format!("golf.ee{}", ".bin")).exists() || !phys.join("golfcart.phy").exists() {
        return skip(&format!("no MD39a golf image in {} (or no .phy in {})", images.display(), phys.display()));
    }
    for case in &CASES {
        let path = images.join(format!("{}.ee{}", case.image, ".bin"));
        let Ok(ram) = std::fs::read(&path) else {
            skip(&format!("{} is not there (MD39a)", path.display()));
            continue;
        };
        let golf = case.machine == MxvatvMachine::GolfCart;
        assert_eq!(u32_at(&ram, case.car + 0x738), u32::from(golf), "{}: the request's mode word", case.image);
    }
    let golf = CASES.iter().find(|c| c.machine == MxvatvMachine::GolfCart).unwrap();
    let ram = std::fs::read(images.join(format!("golf.ee{}", ".bin"))).unwrap();
    let text = String::from_utf8_lossy(&std::fs::read(phys.join("golfcart.phy")).unwrap()).into_owned();
    let c = golf.car;
    for (k, key) in GOLF_BOXES.iter().enumerate() {
        for (j, part) in ["Position", "Size"].iter().enumerate() {
            let at = c + at::OFFSET + 8 * k + 4 * j;
            let ptr = (u32_at(&ram, at) & 0x01ff_ffff) as usize;
            assert_eq!(ptr, c + 0x1640 + 0x20 * k + 0x10 * j, "golf: request +{:#x} points at the cart's {key}{part}", at - c);
            let want = phy_v3(&text, &format!("{key}{part}"));
            assert!(v3_at(&ram, ptr).sub(want).len() < 1e-6, "golf: {key}{part} {:?} is the .phy's {want:?}", v3_at(&ram, ptr));
        }
    }
    // The driver's wrists and ankles (bones 11, 15, 18, 21) end within 0.12-0.33 ft of the request's
    // limb targets: held there by the rider's body, not put on them (B77 leaves that body unported).
    let bones = 0x0076_be40;
    for k in [11usize, 15, 18, 21] {
        let p = v3_at(&ram, bones + 0x40 * k + 0x30);
        let near = (0..4).map(|t| v3_at(&ram, c + 0x7f0 + 0x10 * t).sub(p).len()).fold(f32::MAX, f32::min);
        println!("golf: bone {k} is {near:.4} ft from the nearest limb target");
        assert!(near < 0.4, "golf: bone {k} is {near} ft from the nearest limb target");
    }
    println!("golf: mode 1 and five boxes, as SLUS-21104's request leaves them");
}

/// F104: the golf cart's driver, the rider body actor on MD39a's golf image (its update is atv
/// 0x004f1790, MX Unleashed's boot 0x0024e640 with every field 0x110 lower).
const GOLF_ACTOR: u32 = 0x0131_6370;

/// The part each of the five boxes holds, in the request's order (pelvis, head, upper torso, right
/// shoulder, left shoulder), as `mrider.phy`'s part numbers less one.
const GOLF_BOX_PARTS: [u32; 5] = [0, 3, 2, 4, 8];

#[test]
fn mxvatv_golf_driver_is_the_riding_body_with_five_boxes_settled_in_the_image() {
    // F104 checked what B77 left open. SLUS-21104's rider body is MX Unleashed's riding body:
    //
    // - its actor update (atv 0x004f1790) is MXU's (boot 0x0024e640) word for word but for field
    //   offsets: the look clocks, then the mode machine (atv 0x004ef320, MXU 0x0024c7e0) only while
    //   the request's word +8 is set, then the physics update (atv 0x00505d50, MXU 0x0030f6e0). So the
    //   request's "mode word" (car +0x738, the request being car +0x730) is MXU's live word: the other
    //   cars' drivers have no riding body at all, the golf cart's has one;
    // - where MXU's actor builds one box constraint on the main bone (`ragdoll::BikeBox`), SLUS-21104's
    //   (atv 0x004ecc70..0x004ece94) builds five of the same class (init atv 0x00499e00: frame +0x60,
    //   centre +0x90, half-size +0x94, carried +0x98, body +0x9c), each on a part's body: Pelvis, Head,
    //   UprTorso, ShoulderR, ShoulderL, the boxes the mode machine copies off the request each tick.
    //
    // And the image holds that body settled: SLUS-21104's own actor update, run 60 more ticks on it in
    // the interpreter, moves no part's node more than a few thousandths of a foot. So a port's body
    // settled in the golf cart is what the image's 22 bones are to be proved against.
    let kit = match Kit::load() {
        Ok(k) => k,
        Err(why) => return skip(&why),
    };
    let images = kit.ctx("mxvatv-ps2/md39a");
    let phys = kit.ctx("mxvatv-ps2/md39/phy");
    let path = images.join(format!("golf.ee{}", ".bin"));
    if !path.exists() || !phys.join("golfcart.phy").exists() {
        return skip(&format!("no MD39a golf image in {} (or no .phy in {})", images.display(), phys.display()));
    }
    let mut ee = ps2_oracle::Ee::from_ram(&path).unwrap_or_else(|e| panic!("{e}"));
    let golf = CASES.iter().find(|c| c.machine == MxvatvMachine::GolfCart).unwrap();
    let (a, c) = (GOLF_ACTOR, golf.car as u32);
    let request = ee.u32_at(a + 0x378);
    assert_eq!(request, c + 0x730, "golf: the actor's request is the cart's");
    assert_eq!(ee.u32_at(request + 8), 1, "golf: the request's live word is the mode word car +0x738");

    let text = String::from_utf8_lossy(&std::fs::read(phys.join("golfcart.phy")).unwrap()).into_owned();
    let parts = ee.u32_at(a + 0x2a4);
    for (k, (key, part)) in GOLF_BOXES.iter().zip(GOLF_BOX_PARTS).enumerate() {
        let k = k as u32;
        let box_ = ee.u32_at(a + 0x578 + 4 * k);
        let (centre, half) = (a + 0x430 + 0x20 * k, a + 0x440 + 0x20 * k);
        assert_eq!([ee.u32_at(box_ + 0x90), ee.u32_at(box_ + 0x94)], [centre, half], "golf: box {k} ({key}) reads the actor's copy");
        assert_eq!(ee.u32_at(box_ + 0x98), a + 0x420, "golf: box {k} ({key}) is carried by the actor's velocity");
        assert_eq!(ee.u32_at(box_ + 0x9c), ee.u32_at(parts + 0xb0 * part + 0xa4), "golf: box {k} ({key}) holds part {part}'s body");
        for (at, side) in [(centre, "Position"), (half, "Size")] {
            let got = game_render::v3(ee.f32_at(at), ee.f32_at(at + 4), ee.f32_at(at + 8));
            let want = phy_v3(&text, &format!("{key}{side}"));
            assert!(got.sub(want).len() < 1e-6, "golf: the actor's {key}{side} {got:?} is the .phy's {want:?}");
        }
    }

    // Every syscall stub answers its first argument (thread id 1), as `mxvatv_bike_ride.rs` hooks them.
    for at in (0x0010_0000..0x0054_0000u32).step_by(4) {
        if ee.u32_at(at) >> 16 == 0x2403 && ee.u32_at(at + 4) == 0x0000_000c && ee.u32_at(at + 8) == 0x03e0_0008 {
            let n = ee.u32_at(at) & 0xffff;
            ee.hooks.insert(at, Box::new(move |ee: &mut ps2_oracle::Ee| {
                let v = if n == 0x2f { 1 } else { ee.r(4) };
                ee.set(2, v);
            }));
        }
    }
    let node = |ee: &ps2_oracle::Ee, k: u32| {
        let n = ee.u32_at(parts + 0xb0 * k + 0xa0);
        game_render::v3(ee.f32_at(n + 0x60), ee.f32_at(n + 0x64), ee.f32_at(n + 0x68))
    };
    // mrider.phy's 18 parts (`NumberOfParts`), MXU's count too.
    let count = game_sim::ragdoll::PARTS;
    assert_eq!(ee.u32_at(a + 0x290), count as u32, "golf: the body's part count");
    let before: Vec<V3> = (0..count as u32).map(|k| node(&ee, k)).collect();
    let dt = f32::from_bits(0x3d08_850a);
    let mut worst = 0.0f32;
    for _ in 0..60 {
        ee.call(0x004f_1790, &[u64::from(a)], &[dt], 50_000_000);
        worst = (0..count).map(|k| node(&ee, k as u32).sub(before[k]).len()).fold(worst, f32::max);
    }
    println!("golf: SLUS-21104's own update moves the settled body's part nodes at most {worst:.5} ft in 60 ticks");
    assert!(worst > 0.0, "golf: the body was stepped");
    assert!(worst < 0.005, "golf: the image's body is settled (a part node moved {worst} ft)");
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

/// A quadword of the image as the port's vector.
fn vf_at(ram: &[u8], a: usize) -> ps2_float::Vf {
    ps2_float::Vf::from_bits(std::array::from_fn(|i| u32_at(ram, a + 4 * i)))
}

/// F104b: SLUS-21104's mrider.phy, as MD37a copied it off the disc.
const MXVATV_RIDER_FILE: &str = "mxvatv-ps2/md37a/mrider.phy";

#[test]
fn mxvatv_golf_driver_settles_in_the_cart_to_slus_21104s_bones() {
    let kit = match Kit::load() {
        Ok(k) => k,
        Err(why) => return skip(&why),
    };
    let images = kit.ctx("mxvatv-ps2/md39a");
    let phys = kit.ctx("mxvatv-ps2/md39/phy");
    let rider_path = kit.ctx(MXVATV_RIDER_FILE);
    let clip_path = images.join("rider").join("Golf_steer.mot");
    let path = images.join(format!("golf.ee{}", ".bin"));
    for p in [&path, &phys.join("golfcart.phy"), &rider_path, &clip_path] {
        if !p.exists() {
            return skip(&format!("{} is not there", p.display()));
        }
    }
    let mut disc = match Disc::open_configured() {
        Ok(d) => d,
        Err(why) => return skip(&why),
    };
    let mut body = body(&mut disc);
    let thq1 = res(&mut disc, "thq1.res");
    let model = game_render::psg::Model::parse(&thq1.read_suffix(&format!("{}.psg", body.geometry())).expect("the body's model")).expect("the model parses");
    let rider_file = std::fs::read(&rider_path).unwrap();
    let doll = body.ragdoll_rig(&model, &rider_file).expect("every part names a node");
    let ride_kit = game_sim::ragdoll_ride::Kit::new(&rider_file, game_render::car::mxvatv_rider_rig(doll.rig.clone()));
    let clip = game_render::skin::Clip::parse(&std::fs::read(&clip_path).unwrap()).expect("Golf_steer parses");
    let name = car::bind_mxvatv_steer(&mut body, MxvatvMachine::GolfCart, &clip);

    let ram = std::fs::read(&path).unwrap();
    let golf = CASES.iter().find(|c| c.machine == MxvatvMachine::GolfCart).unwrap();
    let q = golf.car + 0x730;
    let text = String::from_utf8_lossy(&std::fs::read(phys.join("golfcart.phy")).unwrap()).into_owned();
    let boxes: [(ps2_float::Vf, ps2_float::Vf); 5] = std::array::from_fn(|k| {
        let v = |side: &str| {
            let p = phy_v3(&text, &format!("{}{side}", GOLF_BOXES[k]));
            ps2_float::Vf::new(p.x, p.y, p.z, 1.0)
        };
        (v("Position"), v("Size"))
    });
    let frame = game_sim::math::Mat4(std::array::from_fn(|i| vf_at(&ram, q + 0x60 + 0x10 * i)));
    let r = game_sim::ragdoll_body::Request {
        rows: std::array::from_fn(|i| vf_at(&ram, q + 0x20 + 0x10 * i)),
        frame,
        velocity: vf_at(&ram, q + 0xa0),
        rates: vf_at(&ram, q + 0xb0),
        hands: [vf_at(&ram, q + 0xc0), vf_at(&ram, q + 0xd0)],
        feet: [vf_at(&ram, q + 0xe0), vf_at(&ram, q + 0xf0)],
        looking: true,
        hit_velocity: vf_at(&ram, q + 0xa0),
        pitch: ps2_float::F(f32_at(&ram, q + 0x1a0)),
        speed: ps2_float::F(f32_at(&ram, q + 0x1a8)),
        centre: vf_at(&ram, q + 0x50),
        quat: vf_at(&ram, q + 0x1c0),
        ..Default::default()
    };
    let phase = f32_at(&ram, golf.car + at::PHASE);
    let dt = ps2_float::F(f32::from_bits(0x3d08_850a));
    // The image's 22 bone matrices (world), the translation row of each.
    let bones = 0x0076_be40;
    // No ground near: the cart's floor is the boxes' business, not the terrain's.
    let mut flat = game_sim::world::Flat { y: ps2_float::F(-1.0e4), ..Default::default() };
    let posed = car::golf_driver_posed(&mut body, &doll, &name, phase).expect("the clip is bound");
    let mut driver = car::GolfDriver::new(&ride_kit);
    let mut worst_seen = Vec::new();
    for t in 1..=240 {
        driver.step(&ride_kit, &posed, &r, &boxes, dt, &mut flat);
        if t % 60 != 0 {
            continue;
        }
        let nodes = driver.riding.nodes(&ride_kit);
        let palette = car::golf_driver_palette(&mut body, &doll, &name, phase, &nodes, game_render::mat::M4::IDENTITY).unwrap();
        let (k, w) = (0..22)
            .map(|k| {
                let m = palette[k].0[3];
                (k, v3_at(&ram, bones + 0x40 * k + 0x30).sub(game_render::v3(m[0], m[1], m[2])).len())
            })
            .fold((0, 0.0f32), |a, b| if b.1 > a.1 { b } else { a });
        println!("golf cart driver: tick {t}: worst bone {k} at {w:.4} ft");
        worst_seen.push((t, k, w));
    }
    for (t, k, w) in worst_seen {
        assert!(w < 0.01, "golf cart driver: tick {t}: bone {k} is {w:.4} ft off SLUS-21104's");
    }
}

/// F112: SLUS-21104's rider model, `Rider\Anim\mrider.psg` off MX vs. ATV's `MXVSATV.PSR` (sector
/// 574002, 59927 bytes), copied beside its `mrider.phy`.
const MXVATV_RIDER_MODEL: &str = "mxvatv-ps2/md37a/mrider.psg";

#[test]
fn mxvatv_rider_centres_of_mass_are_slus_21104s_mrider_model() {
    // F112: the 18 centres of mass the golf driver's kit is built with (`car::MXVATV_RIDER_COFG`, read
    // off MD39a's golf image, each part's body +0x1a0) are SLUS-21104's own rider files' bit for bit:
    // `mrider.phy`'s `CG` for a `DefaultCG = F` part, and for the rest the bounding centre of the node
    // of that name in SLUS-21104's `Rider\Anim\mrider.psg` (the model its rider body is built over),
    // as `Body::ragdoll_rig` reads them off a model. MX Unleashed's thq1 model has other centres.
    let kit = match Kit::load() {
        Ok(k) => k,
        Err(why) => return skip(&why),
    };
    let (rider_path, model_path) = (kit.ctx(MXVATV_RIDER_FILE), kit.ctx(MXVATV_RIDER_MODEL));
    for p in [&rider_path, &model_path] {
        if !p.exists() {
            return skip(&format!("{} is not there", p.display()));
        }
    }
    let mut disc = match Disc::open_configured() {
        Ok(d) => d,
        Err(why) => return skip(&why),
    };
    let mut body = body(&mut disc);
    let model = game_render::psg::Model::parse(&std::fs::read(&model_path).unwrap()).expect("SLUS-21104's mrider.psg parses");
    let rider_file = std::fs::read(&rider_path).unwrap();
    let doll = body.ragdoll_rig(&model, &rider_file).expect("every part names a node");
    assert_eq!(doll.rig.parts.len(), car::MXVATV_RIDER_COFG.len(), "mrider.phy's part count");
    for (k, (p, want)) in doll.rig.parts.iter().zip(car::MXVATV_RIDER_COFG).enumerate() {
        let got = [p.cofg.x(), p.cofg.y(), p.cofg.z()].map(f32::to_bits);
        assert_eq!(got, want, "part {k}'s centre of mass off SLUS-21104's mrider.psg and mrider.phy is the image's");
    }
    // And the kit the game builds over the thq1 body carries them.
    let thq1 = res(&mut disc, "thq1.res");
    let thq1_model = game_render::psg::Model::parse(&thq1.read_suffix(&format!("{}.psg", body.geometry())).expect("the body's model")).expect("the model parses");
    let thq1_doll = body.ragdoll_rig(&thq1_model, &rider_file).expect("every part names a node");
    let rig = car::mxvatv_rider_rig(thq1_doll.rig.clone());
    let mut moved = 0.0f32;
    for ((p, q), t) in rig.parts.iter().zip(&doll.rig.parts).zip(&thq1_doll.rig.parts) {
        assert_eq!(p.cofg.0.map(f32::to_bits), q.cofg.0.map(f32::to_bits), "the game's kit has SLUS-21104's centres");
        let d = p.cofg.sub(t.cofg);
        moved = moved.max((d.x() * d.x() + d.y() * d.y() + d.z() * d.z()).sqrt());
    }
    println!("mrider.psg: the 18 centres of mass are the image's bit for bit; thq1's are up to {moved:.3} ft off");
}

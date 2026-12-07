//! F110: the MX vs. ATV golf cart's driver as the game drives it. The game builds the cart's driver
//! request each tick off the live cart (`game_render::car::golf_request`: its scene node, its rigid
//! body's velocity and rates, the driver's phase and the cart model's `Dummy_Hand_*`/`Dummy_Foot_*`
//! nodes) and steps SLUS-21104's riding body in the five `golfcart.phy` boxes with it
//! (`game_render::car::GolfDriver`, which F104b proved to 0.006 ft at rest in
//! `mxvatv_car_driver_seat.rs`).
//!
//! - `..._request_is_built_off_the_live_cart_as_slus_21104_leaves_it`: on MD39a's golf image, the
//!   request built from the cart's own words (frame, body velocity `+0x80`, rates `+0x1d0`, phase
//!   `+0x8d0`) and the model's four nodes is the request SLUS-21104 left at car `+0x730`.
//! - `..._stays_in_the_seat_on_a_moving_steering_cart`: from that request, the cart driven off at
//!   speed with the wheel swept left and right; the driver's pelvis stays in its box and its wrists
//!   and ankles by the wheel and the floor. No image of SLUS-21104's holds a moving golf cart's
//!   driver, so this is the port's own behaviour, not a proof against the original's bones.
//! - `..._rides_on_slus_21104s_mrider_phy_in_the_shell` (F111): openmx-mods' import-atv copies the
//!   disc's `Rider\Anim\mrider.phy` into the `mxvatv_cars` pack; a headless free09 golf cart ride
//!   on that pack says its driver rides on it, not on MX Unleashed's. It skips with no disc and
//!   with no such pack in this checkout's `mods/machines/`.

use game_render::car;
use game_render::disc::{Disc, Res};
use game_render::rider::{Body, Sex};
use game_sim::car::MxvatvMachine;
use game_sim::trick::{Set as Stunts24, Stunts};
use game_sim::{phy::Phy, rider};
use ps2_float::{F, Vf};
use ps2_oracle::{Kit, skip};

/// The golf cart's object in MD39a's golf image, its driver request (`+0x730`) and its phase.
const CAR: usize = 0x01b0_dac0;
const REQUEST: usize = CAR + 0x730;
const PHASE: usize = CAR + 0x8d0;
/// The car's rigid body pointer, and the body's velocity and rates.
const BODY: usize = CAR + 0xb8;

fn member(disc: &Disc, ends: &str) -> Option<String> {
    let want = ends.to_ascii_lowercase();
    disc.entries().iter().filter(|e| e.name.to_ascii_lowercase().ends_with(&want)).min_by_key(|e| e.name.len()).map(|e| e.name.clone())
}

fn res(disc: &mut Disc, ends: &str) -> Res {
    let name = member(disc, ends).unwrap_or_else(|| panic!("the disc has no {ends}"));
    disc.res(&name).unwrap_or_else(|why| panic!("{name} does not open: {why}"))
}

/// The rider's body, as `mxvatv_car_driver_seat.rs` loads it.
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

fn vf_at(ram: &[u8], a: usize) -> Vf {
    Vf::from_bits(std::array::from_fn(|i| u32_at(ram, a + 4 * i)))
}

fn frame_at(ram: &[u8]) -> game_sim::math::Mat4 {
    game_sim::math::Mat4(std::array::from_fn(|i| vf_at(ram, REQUEST + 0x60 + 0x10 * i)))
}

/// The cart's own words, as the game reads them off the live cart.
fn cart_at(ram: &[u8]) -> car::GolfCart {
    let body = (u32_at(ram, BODY) & 0x01ff_ffff) as usize;
    car::GolfCart { frame: frame_at(ram), velocity: vf_at(ram, body + 0x80), rates: vf_at(ram, body + 0x1d0), phase: F(f32_at(ram, PHASE)) }
}

struct Files {
    ram: Vec<u8>,
    phy: Vec<u8>,
    model: game_render::psg::Model,
}

fn files() -> Result<Files, String> {
    let kit = Kit::load()?;
    let path = kit.ctx("mxvatv-ps2/md39a").join(format!("golf.ee{}", ".bin"));
    let phy = kit.ctx("mxvatv-ps2/md39/phy/golfcart.phy");
    let psg = kit.ctx("mxvatv-ps2/md39/model/golfcart.psg");
    for p in [&path, &phy, &psg] {
        if !p.exists() {
            return Err(format!("{} is not there", p.display()));
        }
    }
    let model = game_render::psg::Model::parse(&std::fs::read(&psg).unwrap()).expect("golfcart.psg parses");
    Ok(Files { ram: std::fs::read(&path).unwrap(), phy: std::fs::read(&phy).unwrap(), model })
}

#[test]
fn mxvatv_golf_driver_request_is_built_off_the_live_cart_as_slus_21104_leaves_it() {
    let f = match files() {
        Ok(f) => f,
        Err(why) => return skip(&why),
    };
    let holds = car::golf_holds(&f.model).expect("the golf cart has its four Dummy nodes");
    let r = car::golf_request(&cart_at(&f.ram), &holds);
    let q = REQUEST;
    let bits = |v: Vf| v.to_bits();
    for (i, row) in r.rows.iter().enumerate() {
        assert_eq!(bits(*row), bits(vf_at(&f.ram, q + 0x20 + 0x10 * i)), "row {i}");
    }
    assert_eq!(bits(r.centre), bits(vf_at(&f.ram, q + 0x50)), "centre");
    assert_eq!(bits(r.velocity), bits(vf_at(&f.ram, q + 0xa0)), "velocity: the body's +0x80");
    assert_eq!(bits(r.rates), bits(vf_at(&f.ram, q + 0xb0)), "rates: the body's +0x1d0");
    assert_eq!(r.pitch.0.to_bits(), u32_at(&f.ram, q + 0x1a0), "pitch: the phase");
    let speed = f32_at(&f.ram, q + 0x1a8);
    assert!((r.speed.0 - speed).abs() <= speed * 1e-5, "speed {} is the velocity's length {speed}", r.speed.0);
    let quat = vf_at(&f.ram, q + 0x1c0);
    for i in 0..4 {
        assert!((r.quat.0[i] - quat.0[i]).abs() < 1e-5, "quat {:?} against {quat:?}", r.quat);
    }
    let limbs = [r.hands[0], r.hands[1], r.feet[0], r.feet[1]];
    for (k, (got, name)) in limbs.iter().zip(car::GOLF_HOLDS).enumerate() {
        let want = vf_at(&f.ram, q + 0xc0 + 0x10 * k);
        let d = (0..3).map(|i| (got.0[i] - want.0[i]).powi(2)).sum::<f32>().sqrt();
        println!("golf request: {name} is {d:.5} ft from SLUS-21104's +{:#x}", 0xc0 + 0x10 * k);
        assert!(d < 1e-3, "{name} {got:?} against SLUS-21104's {want:?}");
    }
    let boxes = car::golf_boxes(&f.phy).expect("golfcart.phy has the five boxes");
    // The five boxes as the cart holds them (+0x1640 on, position and size each), to the .phy's
    // text parse (within a bit of the decimal, as F104b's check has it).
    for (k, (at, size)) in boxes.iter().enumerate() {
        for (j, got) in [at, size].into_iter().enumerate() {
            let want = vf_at(&f.ram, CAR + 0x1640 + 0x20 * k + 0x10 * j);
            for i in 0..3 {
                assert!((got.0[i] - want.0[i]).abs() < 1e-6, "{}: {got:?} against the cart's {want:?}", car::GOLF_BOXES[k]);
            }
        }
    }
}

/// A frame `yaw` radians about the world's y from `start`, at `at`.
fn turned(start: &game_sim::math::Mat4, yaw: f32, at: Vf) -> game_sim::math::Mat4 {
    let (s, c) = yaw.sin_cos();
    let turn = |v: Vf| Vf::new(c * v.x() + s * v.z(), v.y(), -s * v.x() + c * v.z(), 0.0);
    game_sim::math::Mat4([turn(start.0[0]), turn(start.0[1]), turn(start.0[2]), at])
}

#[test]
fn mxvatv_golf_driver_stays_in_the_seat_on_a_moving_steering_cart() {
    let f = match files() {
        Ok(f) => f,
        Err(why) => return skip(&why),
    };
    let kit = Kit::load().unwrap();
    let rider_path = kit.ctx("mxvatv-ps2/md37a/mrider.phy");
    let clip_path = kit.ctx("mxvatv-ps2/md39a").join("rider").join("Golf_steer.mot");
    for p in [&rider_path, &clip_path] {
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
    let ride_kit = game_sim::ragdoll_ride::Kit::new(&rider_file, car::mxvatv_rider_rig(doll.rig.clone()));
    let clip = game_render::skin::Clip::parse(&std::fs::read(&clip_path).unwrap()).expect("Golf_steer parses");
    let name = car::bind_mxvatv_steer(&mut body, MxvatvMachine::GolfCart, &clip);
    let holds = car::golf_holds(&f.model).unwrap();
    let boxes = car::golf_boxes(&f.phy).unwrap();
    let start = cart_at(&f.ram);
    let dt = F(f32::from_bits(0x3d08_850a));
    let mut flat = game_sim::world::Flat { y: F(-1.0e4), ..Default::default() };
    let mut driver = car::GolfDriver::new(&ride_kit);
    let (mut at, mut yaw) = (start.frame.0[3], 0.0f32);
    let (mut worst_pelvis, mut worst_limb) = (0.0f32, 0.0f32);
    // The wrists, then the ankles.
    const LIMBS: [usize; 4] = [11, 15, 18, 21];
    let mut own: Vec<usize> = Vec::new();
    for t in 0..360 {
        // At rest for two seconds, then off at 30 ft/s with the wheel swept a full turn each way
        // every four seconds, the cart yawing with it.
        let moving = t >= 60;
        let steer = if moving { (t as f32 * dt.0 * std::f32::consts::FRAC_PI_2).sin() } else { 0.0 };
        let yaw_rate = 0.6 * steer;
        let speed = if moving { 30.0 } else { 0.0 };
        yaw += yaw_rate * dt.0;
        let frame = turned(&start.frame, yaw, at);
        let forward = frame.0[2];
        at = Vf::new(at.x() + forward.x() * speed * dt.0, at.y(), at.z() + forward.z() * speed * dt.0, 1.0);
        let cart = car::GolfCart {
            frame,
            velocity: if moving { Vf::new(forward.x() * speed, forward.y() * speed, forward.z() * speed, 1.0) } else { start.velocity },
            rates: if moving { Vf::new(0.0, yaw_rate, 0.0, 1.0) } else { start.rates },
            phase: car::mxvatv_driver_phase(F(steer)),
        };
        let r = car::golf_request(&cart, &holds);
        let posed = car::golf_driver_posed(&mut body, &doll, &name, cart.phase.0).unwrap();
        driver.step(&ride_kit, &posed, &r, &boxes, dt, &mut flat);
        if t < 30 {
            continue;
        }
        // The driver in the cart's own space.
        let m = |r: [Vf; 4]| game_render::mat::M4(r.map(|v| [v.x(), v.y(), v.z(), v.w()]));
        let nodes = driver.riding.nodes(&ride_kit);
        let palette = car::golf_driver_palette(&mut body, &doll, &name, cart.phase.0, &nodes, m(frame.0)).unwrap();
        let p = |k: usize| game_render::v3(palette[k].0[3][0], palette[k].0[3][1], palette[k].0[3][2]);
        // The pelvis (bone 0) inside the pelvis box.
        let (c, h) = boxes[0];
        let out = |v: f32, c: f32, h: f32| ((v - c).abs() - h).max(0.0);
        let pelvis = p(0);
        let off = out(pelvis.x, c.x(), h.x()).max(out(pelvis.y, c.y(), h.y())).max(out(pelvis.z, c.z(), h.z()));
        worst_pelvis = worst_pelvis.max(off);
        // The wrists and ankles (bones 11, 15, 18, 21) each near a hold, as the image has them
        // (0.12-0.33 ft at rest, `mxvatv_car_driver_seat.rs`).
        // Each against its own hold: the first tick looked at picks it (the nearest), and the wrists
        // must pick the two hand holds and the ankles the two foot holds, one each.
        let hold = |i: usize| game_render::v3(holds[i].x(), holds[i].y(), holds[i].z());
        if own.is_empty() {
            for k in LIMBS {
                let near = (0..4).min_by(|&a, &b| p(k).sub(hold(a)).len().total_cmp(&p(k).sub(hold(b)).len())).unwrap();
                own.push(near);
            }
            println!("golf driver: bones {LIMBS:?} hold {:?}", own.iter().map(|&i| car::GOLF_HOLDS[i]).collect::<Vec<_>>());
            let (mut hands, mut feet) = ([own[0], own[1]], [own[2], own[3]]);
            hands.sort();
            feet.sort();
            assert_eq!((hands, feet), ([0, 1], [2, 3]), "the wrists on the hand holds and the ankles on the foot holds, one each");
        }
        for (&k, &i) in LIMBS.iter().zip(&own) {
            worst_limb = worst_limb.max(p(k).sub(hold(i)).len());
        }
        assert!(off.is_finite() && worst_limb.is_finite(), "tick {t}: the driver blew up");
    }
    println!("golf driver, moving and steering: the pelvis at most {worst_pelvis:.3} ft out of its box, a wrist or ankle at most {worst_limb:.3} ft off its own hold");
    // Measured: 0.001 ft and 0.371 ft; the image at rest has its wrists up to 0.33 ft off.
    assert!(worst_pelvis < 0.05, "the pelvis left its box by {worst_pelvis} ft");
    assert!(worst_limb < 0.45, "a wrist or ankle is {worst_limb} ft off its hold");
}

/// **The golf cart's driver rides on SLUS-21104's own `mrider.phy` in the shell** (F111): with an
/// `mxvatv_cars` pack that carries `Rider/Anim/mrider.phy` (openmx-mods' import-atv since F111) in
/// this checkout's `mods/machines/`, a headless free09 ride switched into the golf cart says its
/// driver is built off that file. Where the context has MD37a's copy off the disc, the pack's is
/// the same bytes.
#[test]
fn mxvatv_golf_driver_rides_on_slus_21104s_mrider_phy_in_the_shell() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let pack = root.join("mods/machines/mxvatv_cars");
    let phy = pack.join("Rider/Anim/mrider.phy");
    if !pack.join("mod.json").is_file() {
        return skip("no mods/machines/mxvatv_cars (openmx-mods' import-atv cars makes it)");
    }
    if !phy.is_file() {
        return skip("the mxvatv_cars pack has no Rider/Anim/mrider.phy (built before openmx-mods' F111)");
    }
    if let Err(why) = Disc::open_configured() {
        return skip(&why);
    }
    if let Some(md37a) = Kit::load().ok().map(|k| k.ctx("mxvatv-ps2/md37a/mrider.phy")).filter(|p| p.exists()) {
        assert!(std::fs::read(&phy).unwrap() == std::fs::read(&md37a).unwrap(), "the pack's mrider.phy is not SLUS-21104's ({})", md37a.display());
    }
    // Idle sticks, Cross held (the gas), switched into the golf cart at tick 30.
    let report = format!("0079ffbf7f7f7f7f000000000000ff{}", "00".repeat(17));
    let mut tape = String::from("# game-sim pad tape: 90 frames\nformat 1\ntape F111 golf cart\n");
    for _ in 0..90 {
        tape += &format!("frame 0x3d08850a 0x{report} -\n");
    }
    tape += "switch 30 mxvatv_car\n";
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("f111-golf-driver");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("golf.tape");
    std::fs::write(&path, tape).unwrap();
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_openmx"))
        .current_dir(&root)
        .args(["--headless", "--track", "free09", "--frames", "90", "--steady-clock", "--mods", "mods", "--mxvatv-car", "golfcart"])
        .args(["--play", path.to_str().unwrap()])
        .output()
        .expect("the shell runs");
    let said = String::from_utf8_lossy(&out.stdout).to_string();
    assert!(out.status.success(), "the shell failed: {}\n{said}", String::from_utf8_lossy(&out.stderr));
    let line = said.lines().find(|l| l.starts_with("mxvatv golf cart: ")).unwrap_or_else(|| panic!("no golf cart driver line:\n{said}"));
    println!("{line}");
    assert!(line.ends_with("on SLUS-21104's mrider.phy off mxvatv_cars"), "{line}");
}

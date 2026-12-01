//! **S505: a truck woken under a bike is not in the bike's nearby search until it gathers afresh.**
//!
//! S207 ctruck's tick 51 (S251's images, `context/states/s251-ctruck-<frame>.eeMemory.bin`, image N =
//! capture row N+1): the original's node update on the truck's world node, chained from image 12066
//! to image 12069 (rows 12067..12070 bit for bit), then run once more for row 12071 with every store
//! logged. What it shows:
//!
//! - the bike's nearby search (`+0x7bc`) is the list gathered before the wake: it holds the truck's
//!   stood-down path mesh (`+0x428`, nearby bits `0x30`) and not the woken truck's `f.col`, though the
//!   pair filter takes the wheel probe against the `f.col`;
//! - so the wheel probe's record stays empty, the rear wheel touches with no owner (`+0x1f0` 0: the
//!   ground), and its tire force (the second `wheel_spin_integrate` add) points away from the truck;
//! - the resolve adds four mirrors (`0x00272a98`), the fourth `(536.68, -72.13, -304.18)`: the port's
//!   four (S251 read only three off a shorter log).
//!
//! The port's side is `tests/replay.rs` S207 ctruck, every lane to the end of the capture.

use ps2_float::Vf;
use ps2_oracle::{Ee, Kit, addr, skip};

const NODE_UPDATE: u32 = 0x0026_f800;
const NODE_BUDGET: u64 = 2_000_000_000;
/// Player 1's chassis and the company truck (S251).
const CHASSIS: u32 = 0x0087_6da0;
const TRUCK: u32 = 0x01cc_7630;
/// Every row's `dt` in the capture.
const DT: f32 = 0.033_33;
/// The store that adds a contact's force to the chassis in the resolve, and the force's clear after.
const RESOLVE_ADD: u32 = 0x0027_2a98;
const FORCE_CLEARED: u32 = 0x0015_cb84;

mod bike {
    pub const CHASSIS: u32 = 0x7a4;
    pub const WHEELS: [u32; 2] = [0x7b0, 0x7b4];
    pub const NEARBY: u32 = 0x7bc;
    pub const WHEEL_PROBE: u32 = 0x7c8;
}

mod wheel {
    pub const CHASSIS: u32 = 0x1e4;
    pub const TOUCHING: u32 = 0xdc;
    pub const OWNER: u32 = 0x1f0;
}

fn image(frame: u32) -> Option<Ee> {
    let kit = Kit::load().map_err(|w| skip(&w)).ok()?;
    let path = kit.ctx("states").join(format!("s251-ctruck-{frame}.eeMemory.bin"));
    if !path.exists() {
        skip(&format!("{} is not there: S251's research/s251/ride.sh makes it", path.display()));
        return None;
    }
    let mut ee = Ee::from_ram(&path).unwrap_or_else(|e| panic!("{e}"));
    ee.set(28, u64::from(addr("boot_gp").unwrap()));
    Some(ee)
}

fn quad(ee: &Ee, a: u32) -> Vf {
    Vf::from_bits([0, 4, 8, 12].map(|k| ee.u32_at(a + k)))
}

fn step(ee: &mut Ee) {
    let app = ee.u32_at(addr("app_pointer").unwrap());
    ee.set_f32(app + 0x344, DT);
    ee.set_f32(app + 0x348, 1.0 / DT);
    let node = ee.u32_at(ee.u32_at(TRUCK + 0x698) + 0x134);
    ee.call(NODE_UPDATE, &[u64::from(node)], &[DT], NODE_BUDGET);
}

#[test]
fn the_truck_woken_under_the_bike_stays_out_of_its_nearby_search() {
    let Some(mut ee) = image(12066) else { return };
    let ok = |p: u32| (0x0010_0000..0x01ff_0000).contains(&p);
    let rider = (0x0010_0000..0x01f0_0000u32)
        .step_by(4)
        .find(|&v| {
            ee.u32_at(v + bike::CHASSIS) == CHASSIS && ok(ee.u32_at(v + bike::WHEELS[0])) && ee.u32_at(ee.u32_at(v + bike::WHEELS[0]) + wheel::CHASSIS) == CHASSIS
        })
        .expect("player 1's bike");
    for _ in 0..3 {
        step(&mut ee);
    }
    let want = [18.811_062_f32, 1.542_737_7, -7.520_782_5];
    assert_eq!(quad(&ee, CHASSIS + 0x260).to_bits()[..3], want.map(f32::to_bits), "image 12069: row 12070's velocity");

    let object = ee.u32_at(TRUCK + 0x698);
    let fcol = ee.u32_at(object + 0x128);
    let path_mesh = ee.u32_at(TRUCK + 0x428);
    let search = ee.u32_at(rider + bike::NEARBY);
    let (list, count) = (ee.u32_at(search), ee.u32_at(search + 4));
    let listed: Vec<u32> = (0..count).map(|i| ee.u32_at(list + 8 * i)).collect();
    assert!(listed.contains(&path_mesh), "the stood-down path mesh is in the list");
    assert_eq!(ee.u8_at(path_mesh + 0x31) & 3, 0, "the path mesh is stood down");
    assert!(!listed.contains(&fcol), "the woken truck's f.col is not in the bike's list");
    let probe = ee.u32_at(rider + bike::WHEEL_PROBE);
    ee.mark();
    ee.call(addr("collision_pair_filter").unwrap(), &[u64::from(probe), u64::from(fcol), 1], &[], 50_000_000);
    assert_ne!(ee.v0(), 0, "the pair filter would take the wheel probe against the f.col");
    ee.undo();

    *ee.log.borrow_mut() = Some(Vec::new());
    let before = ee.ram.clone();
    step(&mut ee);
    let log = ee.log.borrow_mut().take().unwrap();
    let want = [21.303_883_f32, 0.304_758_8, -8.942_394];
    assert_eq!(quad(&ee, CHASSIS + 0x260).to_bits()[..3], want.map(f32::to_bits), "row 12071's velocity");

    let record = ee.u32_at(probe + 0x6c);
    assert_eq!(ee.u32_at(record + 0x8c), 0, "the wheel probe's record holds nothing");
    let [front, rear] = bike::WHEELS.map(|w| ee.u32_at(rider + w));
    assert_eq!(ee.u32_at(front + wheel::TOUCHING), 0, "the front hangs");
    assert_eq!((ee.u32_at(rear + wheel::TOUCHING), ee.u32_at(rear + wheel::OWNER)), (1, 0), "the rear stands on the ground");

    // The first substep's resolve: the force after each add, the w lane's store left out.
    let mut shadow = before;
    let force = CHASSIS + 0x130;
    let mut adds: Vec<[f32; 3]> = Vec::new();
    for &(pc, a, b) in &log {
        if (a as usize) < shadow.len() {
            shadow[a as usize] = b;
        }
        if pc == FORCE_CLEARED && a == force {
            break;
        }
        if pc == RESOLVE_ADD && a == force + 11 {
            let f = |k: u32| f32::from_le_bytes(shadow[(force + 4 * k) as usize..][..4].try_into().unwrap());
            let now = [f(0), f(1), f(2)];
            if adds.last() != Some(&now) {
                adds.push(now);
            }
        }
    }
    assert_eq!(adds.len(), 4, "four mirrors added in the first substep's resolve: {adds:?}");
    let fourth = [0, 1, 2].map(|k| adds[3][k] - adds[2][k]);
    for (got, want) in fourth.iter().zip([536.68, -72.13, -304.18]) {
        assert!((got - want).abs() < 0.01, "the fourth mirror's force {fourth:?}");
    }
}

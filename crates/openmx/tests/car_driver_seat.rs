//! B52: the cars' driver sits where the original puts it.
//!
//! What the original does: the car's driver request (at the car's `+0x740`) hands the body the
//! car's centre of mass as its base and a pointer to the `.phy`'s `[Animation]`
//! `PelvisBoxPosition` as its offset, as the helicopter's does (`kiowa_pilot_seat.rs`), so in the
//! model's space the root is `CofG + PelvisBoxPosition` (`game_render::car::seat`). The car's steer
//! clip is played there unheld: the clips are made in the car's space, so the body sits in the seat
//! and its hands meet the wheel with no hold.
//!
//! Proved on the RAM of C34's driven buggy and S342's driven baja (`context/states/
//! c34-buggy-switched.ee.bin`, `s342-baja-free07.ee.bin`; each skips where the slot lacks it): the
//! request's words, and all 22 of the driver's bones where the port's unheld pose at the request's
//! phase puts them about the seat.
//!
//! The monster truck's request (0x003e02a0) is another: its base is car `+0xfe0`, which the truck's
//! measure (0x003e1710) sets to the body's centre of mass less its turned offset, the model's
//! origin, and its offset is car `+0x1010`, the pelvis box. So its root is the pelvis box alone
//! (`game_render::car::origin_seat`), as SLUS-21104's cars seat theirs (B71). The first test reads
//! those words on recording2's parked truck, whose measure runs though nobody drives it; R74's
//! driven truck (`r74-truck-driven.ee.bin`) holds its 22 driver bones there too.

use game_render::car::{self, Car};
use game_render::disc::{Disc, Res};
use game_render::mat::V3;
use game_render::rider::{Body, Sex};
use game_render::world::Assets;
use game_sim::car::Kind;
use game_sim::trick::{Set as Stunts24, Stunts};
use game_sim::{phy::Phy, rider};
use ps2_oracle::{Kit, skip};

/// Every skin of the three cars: its model and its `.phy`.
const SKINS: [(&str, Kind); 6] = [
    ("buggy", Kind::Buggy),
    ("buggy2", Kind::Buggy),
    ("baja", Kind::Baja),
    ("baja2", Kind::Baja),
    ("monstertruck", Kind::MonsterTruck),
    ("monstertruck2", Kind::MonsterTruck),
];

/// The driver's bones the checks read: the pelvis, the head and the two feet.
const PELVIS: usize = 0;
const HEAD: usize = 5;
const FEET: [usize; 2] = [18, 21];

/// The car's words the proof reads.
mod at {
    /// The model's root node; a node's world matrix is at its `+0x80` (rows x, y, z, position).
    pub const MODEL: usize = 0x18c;
    pub const NODE_WORLD: usize = 0x80;
    /// The driver request: the pointer to its offset, its phase target and its base.
    pub const OFFSET: usize = 0x740;
    pub const PHASE: usize = 0x7c0;
    pub const BASE: usize = 0x7d0;
    /// `[Animation]` `PelvisBoxPosition` as the reader left it.
    pub const PELVIS_BOX: usize = 0xf20;
}

fn member(disc: &Disc, ends: &str) -> Option<String> {
    let want = ends.to_ascii_lowercase();
    disc.entries().iter().filter(|e| e.name.to_ascii_lowercase().ends_with(&want)).min_by_key(|e| e.name.len()).map(|e| e.name.clone())
}

fn res(disc: &mut Disc, ends: &str) -> Res {
    let name = member(disc, ends).unwrap_or_else(|| panic!("the disc has no {ends}"));
    disc.res(&name).unwrap_or_else(|why| panic!("{name} does not open: {why}"))
}

/// The disc's rider body, as the shell loads the player's.
fn body(disc: &mut Disc) -> Body {
    let app = res(disc, "appstart.res");
    let table = app.read_suffix("rider\\anim\\stunts.ini").expect("the app archive has no stunt table");
    let set = Stunts24::new(Stunts::parse(&table).expect("the stunt table parses").selection(0));
    let tables = rider::Tables::build();
    let bike = res(disc, "250sx.res");
    let p = Phy::read_bytes(&bike.read_suffix(".phy").expect("the bike has a .phy"), &tables.ride.curve);
    Body::load(vec![res(disc, "thq1.res")], "thq1", Sex::Male, "", &set.stunts, p.motion()).unwrap_or_else(|why| panic!("the body did not load: {why}"))
}

/// The driver's bones in the car's space: the unheld pose of the car's clip at `phase`, about `seat`.
fn bones(body: &mut Body, model: &str, seat: V3, phase: f32) -> Vec<V3> {
    let palette = car::driver_palette(body, &[None; 4], car::steer_clip(model), phase).expect("the car's clip");
    palette.iter().map(|m| seat.add(game_render::v3(m.0[3][0], m.0[3][1], m.0[3][2]))).collect()
}

fn apart(a: V3, b: V3) -> f32 {
    a.sub(b).len()
}

#[test]
fn each_skins_seat_nodes_resolve_and_its_driver_sits_on_them() {
    let mut disc = match Disc::open_configured() {
        Ok(d) => d,
        Err(why) => return skip(&why),
    };
    let archives = [res(&mut disc, car::ARCHIVE)];
    let mut body = body(&mut disc);
    let mut assets = Assets::default();
    for (name, kind) in SKINS {
        let drawn = Car::load(&mut assets, &archives, name).unwrap_or_else(|| panic!("{name} is not on the disc"));
        let model = &assets.models[&drawn.model].model;
        let nodes = car::SEAT.map(|n| car::node_at(model, n).unwrap_or_else(|| panic!("{name}: no {n}")));
        let phy = game_sim::car::Car::read_bytes(&archives[0].read(kind.phy()).expect("the car's .phy"), kind);
        let seat = match kind {
            Kind::MonsterTruck => car::origin_seat(&phy),
            _ => car::seat(&phy),
        };
        let b = bones(&mut body, name, seat, 0.5);
        println!("{name}: root {seat:?}, pelvis {:?}, head {:?}", b[PELVIS], b[HEAD]);
        // The truck's driver plays the baja's clip, so it does not fit the truck's cab: its feet hang
        // 0.8 ft under the foot nodes, its head 0.05 ft under the wheel node. Its seat is the
        // original's all the same (the request's words, below); SLUS-21104's truck has the same
        // pelvis box (0.25, 4.25, 0.5) on its model's origin, and its driver's bones are the baja's
        // clip there (`mxvatv_car_driver_seat.rs`).
        if kind == Kind::MonsterTruck {
            for (bone, node) in FEET.into_iter().zip(&nodes[..2]) {
                assert!(apart(b[bone], *node) < 0.9, "{name}: foot bone {bone} at {:?}, its node at {node:?}", b[bone]);
            }
            continue;
        }
        for (bone, node) in FEET.into_iter().zip(&nodes[..2]) {
            assert!(apart(b[bone], *node) < 0.3, "{name}: foot bone {bone} at {:?}, its node at {node:?}", b[bone]);
        }
        let (floor, wheel) = (nodes[0].y, nodes[2].y);
        assert!(b[PELVIS].y > floor && b[PELVIS].y < wheel, "{name}: the pelvis {:?} is not between the floor {floor} and the wheel {wheel}", b[PELVIS]);
        assert!(b[HEAD].y > wheel && b[HEAD].y < wheel + 1.5, "{name}: the head {:?} is not just over the wheel {wheel}", b[HEAD]);
    }
}

fn u32_at(ram: &[u8], a: usize) -> u32 {
    u32::from_le_bytes(ram[a..a + 4].try_into().unwrap())
}

fn f32_at(ram: &[u8], a: usize) -> f32 {
    f32::from_bits(u32_at(ram, a))
}

/// Four rows of four floats at `a`.
fn matrix(ram: &[u8], a: usize) -> [[f32; 4]; 4] {
    std::array::from_fn(|r| std::array::from_fn(|c| f32_at(ram, a + 16 * r + 4 * c)))
}

/// A world point in a matrix's own space (rows x, y, z, position; the rotation orthonormal).
fn local(m: &[[f32; 4]; 4], p: [f32; 3]) -> V3 {
    let d = [p[0] - m[3][0], p[1] - m[3][1], p[2] - m[3][2]];
    let r = |i: usize| d[0] * m[i][0] + d[1] * m[i][1] + d[2] * m[i][2];
    game_render::v3(r(0), r(1), r(2))
}

#[test]
fn the_original_seats_its_driver_there_and_plays_the_clip_unheld() {
    let kit = match Kit::load() {
        Ok(k) => k,
        Err(why) => return skip(&why),
    };
    let mut disc = match Disc::open_configured() {
        Ok(d) => d,
        Err(why) => return skip(&why),
    };
    let archives = [res(&mut disc, car::ARCHIVE)];
    let mut body = body(&mut disc);
    // (image, the car object, its model and .phy)
    let cases = [("c34-buggy-switched.ee.bin", 0x0060_5270, "buggy", Kind::Buggy), ("s342-baja-free07.ee.bin", 0x0060_5270, "baja", Kind::Baja)];
    let mut read = 0;
    for (file, car_at, name, kind) in cases {
        let Ok(ram) = std::fs::read(kit.ctx("states").join(file)) else {
            skip(&format!("no {file} in this slot's context/states"));
            continue;
        };
        read += 1;
        let phy = game_sim::car::Car::read_bytes(&archives[0].read(kind.phy()).expect("the car's .phy"), kind);
        let seat = car::seat(&phy);
        let root = matrix(&ram, (u32_at(&ram, car_at + at::MODEL) & 0x01ff_ffff) as usize + at::NODE_WORLD);

        // The request: its offset is the pelvis box, its base the centre of mass (CofG from the root).
        assert_eq!(u32_at(&ram, car_at + at::OFFSET) as usize, car_at + at::PELVIS_BOX, "{name}: the offset pointer");
        let p = phy.animation.pelvis_box_position;
        let box_read: [f32; 3] = std::array::from_fn(|i| f32_at(&ram, car_at + at::PELVIS_BOX + 4 * i));
        assert_eq!(box_read, [p.x(), p.y(), p.z()], "{name}: PelvisBoxPosition");
        let base = local(&root, std::array::from_fn(|i| f32_at(&ram, car_at + at::BASE + 4 * i)));
        let c = phy.mass_properties.cofg;
        assert!(apart(base, game_render::v3(c.x(), c.y(), c.z())) < 0.01, "{name}: the base {base:?} is not the centre of mass");
        let phase = f32_at(&ram, car_at + at::PHASE);

        // The driver's bones, a run 0x40 apart, where the port's unheld pose at the phase puts them.
        let want = bones(&mut body, name, seat, phase);
        let near = |a: usize, w: V3| {
            let m = matrix(&ram, a);
            m[3][3] == 1.0 && apart(local(&root, [m[3][0], m[3][1], m[3][2]]), w) < 0.01
        };
        let found = (0..ram.len() - 0x40 * want.len()).step_by(16).find(|&a| want.iter().enumerate().all(|(k, w)| near(a + 0x40 * k, *w)));
        assert!(found.is_some(), "{name}: no run of {} bones where the unheld pose at phase {phase} puts them about {seat:?}", want.len());
        println!("{name}: the {} bones at {:#x}, phase {phase}, root {seat:?}", want.len(), found.unwrap());
    }
    if read == 0 {
        skip("no driven car image in this slot");
    }
}

/// R74: a driven monster truck's request words and all 22 of its driver's bones, where the port's
/// unheld baja clip at the request's phase puts them about the pelvis box on the model's origin
/// (`context/states/r74-truck-driven.ee.bin`: free09 booted by `research/b71/boot.py` with the
/// monster truck parked, the cheat flag that unlocks every machine set so the pause menu offers
/// Switch To Machine, the truck switched to and driven; skips where the slot lacks it).
#[test]
fn a_driven_trucks_driver_bones_sit_at_the_pelvis_box_on_the_model_origin() {
    let kit = match Kit::load() {
        Ok(k) => k,
        Err(why) => return skip(&why),
    };
    let mut disc = match Disc::open_configured() {
        Ok(d) => d,
        Err(why) => return skip(&why),
    };
    let file = "r74-truck-driven.ee.bin";
    let Ok(ram) = std::fs::read(kit.ctx("states").join(file)) else {
        return skip(&format!("no {file} in this slot's context/states"));
    };
    let archives = [res(&mut disc, car::ARCHIVE)];
    let mut body = body(&mut disc);
    let phy = game_sim::car::Car::read_bytes(&archives[0].read(Kind::MonsterTruck.phy()).expect("the truck's .phy"), Kind::MonsterTruck);
    const CAR: usize = 0x007c_cae0;
    let seat = car::origin_seat(&phy);
    let root = matrix(&ram, (u32_at(&ram, CAR + at::MODEL) & 0x01ff_ffff) as usize + at::NODE_WORLD);

    // The truck is driven: a player (index 0) sits at its +0x20 (the image was saved coasting
    // after the truck had driven about 195 ft).
    let driver = (u32_at(&ram, CAR + 0x20) & 0x01ff_ffff) as usize;
    assert!(driver != 0, "nobody drives the truck");
    assert_eq!(u32_at(&ram, driver + 0x30), 0, "the driver is player 0");

    // The request: its offset is the pelvis box, its base the model's origin.
    assert_eq!(u32_at(&ram, CAR + at::OFFSET) as usize, CAR + 0x1010, "the offset pointer");
    let box_read: [f32; 3] = std::array::from_fn(|i| f32_at(&ram, CAR + 0x1010 + 4 * i));
    assert_eq!(box_read, [seat.x, seat.y, seat.z], "the truck's pelvis box");
    let base = local(&root, std::array::from_fn(|i| f32_at(&ram, CAR + 0xfe0 + 4 * i)));
    assert!(apart(base, game_render::v3(0.0, 0.0, 0.0)) < 0.01, "the base {base:?} is not the model's origin");
    let phase = f32_at(&ram, CAR + at::PHASE);

    // The driver's bones, a run 0x40 apart.
    let want = bones(&mut body, "monstertruck", seat, phase);
    let near = |a: usize, w: V3| {
        let m = matrix(&ram, a);
        m[3][3] == 1.0 && apart(local(&root, [m[3][0], m[3][1], m[3][2]]), w) < 0.01
    };
    assert_eq!(want.len(), 22, "the driver's bone count");
    let found = (0..ram.len() - 0x40 * want.len()).step_by(16).find(|&a| want.iter().enumerate().all(|(k, w)| near(a + 0x40 * k, *w)));
    assert!(found.is_some(), "no run of {} bones where the unheld pose at phase {phase} puts them about {seat:?}", want.len());
    println!("truck: the {} bones at {:#x}, phase {phase}, root {seat:?}", want.len(), found.unwrap());
}

/// Rotate `v` by the quaternion `q` (x, y, z, w).
fn turn(q: [f32; 4], v: V3) -> V3 {
    let u = game_render::v3(q[0], q[1], q[2]);
    let cross = |a: V3, b: V3| game_render::v3(a.y * b.z - a.z * b.y, a.z * b.x - a.x * b.z, a.x * b.y - a.y * b.x);
    let t = cross(u, v).scale(2.0);
    v.add(t.scale(q[3])).add(cross(u, t))
}

/// B71: the monster truck's driver request hands the body the model's origin and the pelvis box,
/// read on recording2's parked truck (car 0x00e1e210; the image skips where the slot lacks it).
#[test]
fn the_original_seats_the_trucks_driver_at_the_pelvis_box_on_the_model_origin() {
    let kit = match Kit::load() {
        Ok(k) => k,
        Err(why) => return skip(&why),
    };
    let mut disc = match Disc::open_configured() {
        Ok(d) => d,
        Err(why) => return skip(&why),
    };
    let file = format!("recording2.p2m2_SaveState.eeMemory{}", ".bin");
    let Ok(ram) = std::fs::read(kit.ctx("states").join(&file)) else {
        return skip(&format!("no {file} in this slot's context/states"));
    };
    let archives = [res(&mut disc, car::ARCHIVE)];
    let phy = game_sim::car::Car::read_bytes(&archives[0].read(Kind::MonsterTruck.phy()).expect("the truck's .phy"), Kind::MonsterTruck);
    const CAR: usize = 0x00e1_e210;
    // The truck's words: its body, the request's base and its offset.
    const BODY: usize = 0x160;
    const BASE: usize = 0xfe0;
    const PELVIS_BOX: usize = 0x1010;
    let v3_at = |a: usize| game_render::v3(f32_at(&ram, a), f32_at(&ram, a + 4), f32_at(&ram, a + 8));

    // The offset is the .phy's pelvis box, which origin_seat puts the root at.
    let seat = car::origin_seat(&phy);
    assert_eq!(v3_at(CAR + PELVIS_BOX), seat, "the truck's pelvis box");
    assert_eq!(seat, game_render::v3(0.25, 4.25, 0.5));

    // The base is the measure's: the centre of mass less the body's turned offset ...
    let body = (u32_at(&ram, CAR + BODY) & 0x01ff_ffff) as usize;
    let q: [f32; 4] = std::array::from_fn(|i| f32_at(&ram, body + 0x170 + 4 * i));
    let measured = v3_at(body + 0x50).sub(turn(q, v3_at(body + 0x180)));
    let base = v3_at(CAR + BASE);
    assert!(apart(base, measured) < 0.01, "the base {base:?} is the measure's {measured:?}");
    // ... which is the model's origin, its root node's world position.
    let root = matrix(&ram, (u32_at(&ram, CAR + at::MODEL) & 0x01ff_ffff) as usize + at::NODE_WORLD);
    let origin = game_render::v3(root[3][0], root[3][1], root[3][2]);
    assert!(apart(base, origin) < 1e-3, "the base {base:?} is the model's origin {origin:?}");
    println!("truck: base {base:?} at the model's origin, pelvis box {seat:?}");
}

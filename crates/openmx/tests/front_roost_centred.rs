//! F113: riding straight, the dirt bike's front tire dirt spray stays centred on the tire, as the
//! rear's does since B98 (tests/roost_offset.rs). The disc's `Front Tire Dirt Spray` file has the
//! same one-sided sideways noise as the rear's (−1..3 ft/s), which the original draws as it is and
//! so leans the spray to one side; the port centres it on `FrontTire_Particle01` when the list is
//! loaded, its width kept. The front chunks' noise is already even and stays as the file has it.
//!
//! Needs the disc. Without it the test says so and passes.

#[allow(dead_code)]
#[path = "../src/particles.rs"]
mod particles;

use game_render::biplane;
use game_render::disc::{Disc, Res};
use game_render::ini;
use game_render::mat::{M4, V3, v3};
use game_render::scene::Vehicle;
use game_render::vehicle::{Chassis, Drive, FRONT, REAR, params};
use game_sim::trick::{Set as Stunts24, Stunts};
use game_sim::{phy::Phy, rider};
use ps2_float::Vf;
use particles::{Atlas, PlaneFrame, PlaneFx, TireFrame};

const TRACK: &str = "free09";
const BIKE: &str = "250sx";
const NODE: &str = "FrontTire_Particle01";
const SPRAY: &str = "Front Tire Dirt Spray";
const CHUNKS: &str = "Front Tire Chunks";

fn disc() -> Option<Disc> {
    match Disc::open_configured() {
        Ok(d) => Some(d),
        Err(why) => {
            eprintln!("skipped: {why}");
            None
        }
    }
}

/// The shortest member of the disc whose name ends this way.
fn member(disc: &Disc, end: &str) -> String {
    let end = end.to_ascii_lowercase();
    disc.entries().iter().map(|e| e.name.clone()).filter(|n| n.to_ascii_lowercase().ends_with(&end)).min_by_key(|n| n.len()).unwrap()
}

/// free09's bike particles, as the shell loads them.
fn fx(disc: &mut Disc) -> PlaneFx {
    let archives = [disc.res(&member(disc, &format!("{TRACK}.res"))).unwrap(), disc.res(&member(disc, &format!("{TRACK}_2.res"))).unwrap()];
    let read = |name: &str| archives.iter().find_map(|a| a.read_suffix(&format!("\\{name}")).ok());
    let texture = game_render::pst::Texture::parse(&read(&particles::sheet_texture(TRACK)).unwrap()).unwrap();
    let atlas = Atlas::parse(&ini::text(&read(&particles::sheet(TRACK)).unwrap()), texture.width, texture.height);
    let list = biplane::emitters(&ini::text(&read(particles::BIKE_PARTICLES).unwrap()));
    PlaneFx::new(&list, atlas, read)
}

fn bike_res(disc: &mut Disc) -> Res {
    let name = member(disc, &format!("{BIKE}.res"));
    disc.res(&name).unwrap()
}

/// The bike's chassis posed on the ground, a rider standing on it at the origin facing +z.
fn front_node(disc: &mut Disc) -> M4 {
    let app = disc.res(&member(disc, "appstart.res")).unwrap();
    let set = Stunts24::new(Stunts::parse(&app.read_suffix("rider\\anim\\stunts.ini").unwrap()).unwrap().selection(0));
    let tables = rider::Tables::build();
    let phy = Phy::read_bytes(&bike_res(disc).read_suffix(".phy").unwrap(), &tables.ride.curve);
    let sub = Vehicle::parse(&ini::text(&bike_res(disc).read_suffix(&format!("{BIKE}.sub")).unwrap()));
    let mut c = Chassis::load(vec![bike_res(disc)], &sub.mcf, "bike_", &set.stunts, params()).unwrap();
    let at = |name: &str| c.node_rest(name).map(|v| Vf::new(v.x, v.y, v.z, 1.0)).unwrap();
    let r = rider::Rider::new(&phy, (at(FRONT), at(REAR)), Vf::new(0.0, 0.0, 0.0, 1.0), Vf::new(0.0, 0.0, 1.0, 0.0), set);
    let drive = Drive { on_ground: true, ..Drive::of(&r.ride) };
    c.frame(ps2_float::F(1.0 / 60.0), Chassis::want(&r.ride, &r.tricks), &Chassis::request(&r.ride, &r.tricks), drive);
    c.node(NODE).expect("the chassis has the front spray's node")
}

/// A point of the world in placement `m`'s own frame (its rows the axes, orthonormal).
fn local(m: &M4, p: V3) -> V3 {
    let row = |i: usize| v3(m.0[i][0], m.0[i][1], m.0[i][2]);
    let d = p.sub(row(3));
    v3(d.dot(row(0)), d.dot(row(1)), d.dot(row(2)))
}

/// A straight ride along the bike's +z at `speed` feet a second, throttle open, both tires down
/// and spinning on dirt, side load 0. Returns the last frame's placement.
fn ride(fx: &mut PlaneFx, node: M4, frames: usize, speed: f32) -> M4 {
    let dt = 1.0 / 60.0;
    let mut place = M4::IDENTITY;
    for k in 0..frames {
        // Off the origin and turned, so a local-for-world mix-up shows.
        let heading = 0.6f32;
        let forward = v3(heading.sin(), 0.0, heading.cos());
        let at = v3(120.0, 30.0, -40.0).add(forward.scale(speed * dt * k as f32));
        place = M4::placement(at, forward, v3(0.0, 1.0, 0.0));
        let m = node.mul(place);
        // free09's first zone, the road, draws no dirt.
        let tire = TireFrame { ground: true, spinning: true, zone: 1, ..TireFrame::default() };
        let frame = PlaneFrame {
            nodes: fx.entries.iter().filter_map(|e| e.node.clone()).map(|n| (n, m)).collect(),
            throttle: 1.0,
            airspeed: speed,
            vel: forward.scale(speed),
            tires: vec![tire, tire],
            ..PlaneFrame::default()
        };
        fx.step(&frame, dt);
    }
    place
}

/// F113: a straight ride's front dirt spray leaves the front tire with no sideways speed on
/// average, and its middle stays on the tire.
#[test]
fn a_straight_front_spray_stays_centred_on_the_tire() {
    let Some(mut disc) = disc() else { return };
    let mut fx = fx(&mut disc);
    let node = front_node(&mut disc);
    let at = node.point(v3(0.0, 0.0, 0.0));
    let spray = fx.entries.iter().position(|e| e.name == SPRAY).expect("the front dirt spray");
    assert!(fx.entries[spray].node.as_deref().is_some_and(|n| n.eq_ignore_ascii_case(NODE)));
    // The file's −1..3 ft/s, centred with its width kept; the chunks' even span as it was.
    let x = |(lo, hi): (V3, V3)| (lo.x, hi.x);
    assert_eq!(x(fx.entries[spray].file.noise), (-2.0, 2.0), "the front spray's noise");
    if let Some(chunks) = fx.entries.iter().position(|e| e.name == CHUNKS) {
        let (lo, hi) = x(fx.entries[chunks].file.noise);
        assert_eq!(lo, -hi, "the front chunks' noise stays even");
    }
    let place = ride(&mut fx, node, 40, 20.0);
    let made: Vec<_> = fx.particles.iter().filter(|p| p.emitter == spray).collect();
    assert!(made.len() > 50, "{} {SPRAY} particles", made.len());
    let mean = |f: &dyn Fn(&particles::Particle) -> f32| made.iter().map(|p| f(p)).sum::<f32>() / made.len() as f32;
    let side_speed = mean(&|p| local(&place, p.at.add(p.vel)).x - local(&place, p.at).x);
    // Off the tire: the node's own x in the bike's frame.
    let side = mean(&|p| local(&place, p.at).x) - at.x;
    eprintln!("{} {SPRAY} particles: mean sideways {side_speed:.3} ft/s, {side:.3} ft off the tire", made.len());
    assert!(side_speed.abs() < 0.25, "mean sideways speed {side_speed}");
    assert!(side.abs() < 0.05, "{side} ft to the side of the tire");
}

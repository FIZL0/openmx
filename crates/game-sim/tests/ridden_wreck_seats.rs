//! S511 — a downed rider's wreck bike meets the riding bikes when every seat is a Sim of its own
//! (split screen's and online's seats), as S502 has it for one Sim's riders.
//!
//! - `seat_2s_wreck_bike_files_mirrors_on_seat_1s_list`: seat 2's wreck bike, ticked among the seats'
//!   bikes ([`ridden_wreck::wreck_reaches`], [`ridden_wreck::wreck_meets`]), puts kind-1 mirrors on
//!   seat 1's record; handed to seat 1's Sim ([`Sim::struck_wrecks`]), its step files them at the
//!   head of its list, naming the wreck bike's body among the other sides.
//! - `seat_2s_wreck_bike_pushes_seat_1`: ten ticks of the seats' walk with the strike ride seat 1 off
//!   where it stood, where the same walk with seat 1 out of the bikes' world leaves it.
//! - `the_plane_lanes_wreck_bike_files_mirrors_on_the_struck_riders_list` (T22): one Sim with
//!   player 1 flying and two riders of its own; the downed one's wreck bike strikes the other's bike
//!   in the plane lane's walk, never player 1's, and the mirrors filed on the struck rider's list
//!   push it off where it stood.

use game_render::disc::Disc;
use game_sim::bike_col::{self, BikeCol};
use game_sim::flight::Flight;
use game_sim::phy::{Part, Phy, Plane, Wrecks};
use game_sim::ride::{Controls, Crash, Tables, WRECK_INERTIA};
use game_sim::rider::Rider;
use game_sim::rider_contact::{self, Bump};
use game_sim::ridden_wreck::{self, Struck};
use game_sim::trick::{Set, Wreck};
use game_sim::world::Flat;
use game_sim::Sim;
use ps2_float::{F, Vf};
use ps2_oracle::skip;
use std::sync::Arc;

const DT: F = F(game_sim::tick::DeltaTime::CAP_30);

/// race125p.phy, the bike's collision files and the wreck bike's part, off the disc.
fn disc(tables: &Tables) -> Option<(Phy, Arc<BikeCol>, Part)> {
    let mut disc = match Disc::open_configured() {
        Ok(d) => d,
        Err(why) => {
            skip(&why);
            return None;
        }
    };
    let res = disc.res("Tracks\\free09_ss_2.res").expect("the split track's archive");
    let read = |name: String| res.read_suffix(&name).unwrap_or_else(|e| panic!("{e}"));
    let col = BikeCol::load(&read(bike_col::rays_file(bike_col::MODEL)), &read(bike_col::shape_file(bike_col::MODEL)))
        .expect("the bike's collision files");
    let part = Part::read_bytes(&read("wreckbike.phy".into()), "PhysicsPart1");
    let bikes: Vec<String> = disc
        .entries()
        .iter()
        .map(|e| e.name.clone())
        .filter(|n| {
            let n = n.to_ascii_lowercase();
            n.starts_with("bike\\") && n.ends_with(".res")
        })
        .collect();
    let phy = bikes
        .iter()
        .find_map(|b| disc.res(b).ok()?.read_suffix("race125p.phy").ok())
        .expect("race125p.phy in a bike archive");
    Some((Phy::read_bytes(&phy, &tables.curve), Arc::new(col), part))
}

/// Seat 1 riding at the spawn and seat 2 down 1.5 ft along x, its wreck bike entered from its bike
/// sliding at 6 ft a second at seat 1; wrecks off. Seat 1 carries the bike's collision files when
/// `seat_1_col`.
fn seats(phy: &Phy, col: &Arc<BikeCol>, part: &Part, seat_1_col: bool) -> Vec<Sim> {
    let seat = |seed: u32| {
        let mut sim = Sim::new(seed);
        Arc::make_mut(&mut sim.phy).collisions = phy.collisions;
        sim.rider.sense.wrecks_enabled = false;
        sim
    };
    let mut first = seat(0x5511);
    if seat_1_col {
        first.rider.carries_bike_col(Arc::clone(col));
    }
    let mut second = seat(0x5512);
    let mounts = game_sim::stock::mounts(&second.phy);
    let s = game_sim::stock::SPAWN;
    let at = Vf::new(s.x() + 1.5, s.y(), s.z(), 1.0);
    let mut r = Rider::new(&second.phy, mounts, at, game_sim::stock::FACING, Set::default());
    r.sense.wrecks_enabled = false;
    r.carries_wreck(*part, Wrecks::default(), WRECK_INERTIA);
    r.carries_bike_col(Arc::clone(col));
    r.ride.chassis.vel = Vf::new(-6.0, 0.0, 0.0, 0.0);
    r.state.wreck = Some(Wreck(5));
    r.crash = Some(Crash::begin(&r.ride, Wreck(5), part, WRECK_INERTIA, &Wrecks::default(), None));
    second.rider = r;
    vec![first, second]
}

/// Every seat's downed wreck bike among the seats' bikes, the last seat first, as the shell's walk
/// ticks them ahead of the seats' steps.
fn wrecks(sims: &mut [Sim], world: &mut Flat) -> Vec<Struck> {
    let on = vec![true; sims.len()];
    let mut wrecked = Vec::new();
    for i in (0..sims.len()).rev() {
        let reach = {
            let riders: Vec<(&Rider, &Phy)> = sims.iter().map(|s| (&s.rider, &*s.phy)).collect();
            ridden_wreck::wreck_reaches(&riders, &on, i, &*world)
        };
        if let Some(s) = reach.and_then(|r| ridden_wreck::wreck_meets(&mut sims[i].rider, i, r, DT, world)) {
            wrecked.push(s);
        }
    }
    wrecked
}

/// One tick of the seats' walk, the last seat first: each seat's bump with the wreck bikes' strikes
/// handed in, stepped, and its pushes written back. Seat 1's bump after its step.
fn walk(sims: &mut [Sim], world: &mut Flat) -> Option<Bump> {
    let on = vec![true; sims.len()];
    let mut lists = rider_contact::among_in(sims, &on, DT, &*world);
    let wrecked = wrecks(sims, world);
    let mut first = None;
    for seat in (0..sims.len()).rev() {
        let own = lists.as_mut().map(|l| std::mem::take(&mut l[seat])).unwrap_or_default();
        let struck = ridden_wreck::struck_on(&wrecked, seat);
        let mut bump = (!own.is_empty() || struck).then(|| rider_contact::bump_among_in(sims, seat, own, &*world));
        if struck && bump.is_some() {
            sims[seat].struck_wrecks = wrecked.clone();
        }
        sims[seat].step_among(DT, &Controls::default(), world, bump.as_mut(), &[]);
        if let Some(b) = &bump {
            rider_contact::bumped_among(sims, b);
        }
        if seat == 0 {
            first = bump;
        }
    }
    first
}

#[test]
fn seat_2s_wreck_bike_files_mirrors_on_seat_1s_list() {
    let tables = Tables::build();
    let Some((phy, col, part)) = disc(&tables) else { return };
    let mut sims = seats(&phy, &col, &part, true);
    let mut world = Flat::default();
    let (mut ticks, mut filed) = (0, 0);
    for _ in 0..10 {
        let mut probe = sims.clone();
        let struck = wrecks(&mut probe, &mut world);
        assert!(probe[1].rider.crash.as_ref().unwrap().bike.flown, "seat 2's step would tick its wreck bike again");
        let mirrors = struck.first().map(|s| s.mirrors[0].clone()).unwrap_or_default();
        assert!(struck.iter().all(|s| s.mirrors[1].is_empty()), "seat 2's wreck bike struck its own bike");
        assert!(mirrors.iter().all(|c| c.kind == 1), "a mirror on seat 1's record is not of kind 1");
        let bump = walk(&mut sims, &mut world);
        if !mirrors.is_empty() {
            ticks += 1;
            let b = bump.expect("seat 1 stepped with no list though struck");
            let by = b.cars.last().expect("the wreck bike's body is not among seat 1's other sides");
            assert_eq!((by.collection, by.object), (usize::MAX, 1), "the last other side is not seat 2's wreck bike");
            let named = b.vehicles.len() + b.planes.len() + b.props.len() + b.cars.len() - 1;
            assert!(b.contacts.len() >= mirrors.len().min(rider_contact::CAPACITY));
            for c in &b.contacts[..mirrors.len().min(rider_contact::CAPACITY)] {
                assert_eq!((c.kind, c.other), (1, Some(named)), "a mirror on seat 1's list does not name the wreck bike");
            }
            filed += mirrors.len();
        }
        assert!(sims.iter().all(|s| s.struck_wrecks.is_empty()), "a seat's step left the strikes for the next tick");
    }
    eprintln!("ticks seat 2's wreck bike struck seat 1's bike: {ticks}, mirrors filed: {filed}");
    assert!(ticks > 0, "seat 2's wreck bike never struck seat 1's bike");
}

/// Seat 1's Sim with a second rider of its own (an AI rider's place) riding far off: it walks its
/// riders itself ([`Sim::step_all`]), and files the strikes handed to it in its own players' order
/// (its rider, then the second, which the seats' list puts after the seats). With `hand` off the
/// wreck bike still ticks, but nothing is handed in. How far seat 1 moves along x in ten ticks.
fn walked_itself(phy: &Phy, col: &Arc<BikeCol>, part: &Part, hand: bool) -> f32 {
    let mut sims = seats(phy, col, part, true);
    let s = game_sim::stock::SPAWN;
    let at = Vf::new(s.x() + 300.0, s.y(), s.z(), 1.0);
    let mut far = Rider::new(&sims[0].phy, game_sim::stock::mounts(&sims[0].phy), at, game_sim::stock::FACING, Set::default());
    far.sense.wrecks_enabled = false;
    far.carries_bike_col(Arc::clone(col));
    let p = (*sims[0].phy).clone();
    sims[0].add_player(p, far);
    let start = sims[0].rider.ride.position();
    let mut world = Flat::default();
    let mut handed = 0;
    for _ in 0..10 {
        let reach = {
            let riders: Vec<(&Rider, &Phy)> = [(&sims[0].rider, &*sims[0].phy), (&sims[1].rider, &*sims[1].phy), (&sims[0].others[0].rider, &*sims[0].others[0].phy)].into();
            ridden_wreck::wreck_reaches(&riders, &[true; 3], 1, &world)
        };
        let struck: Vec<Struck> = reach.and_then(|r| ridden_wreck::wreck_meets(&mut sims[1].rider, 1, r, DT, &mut world)).into_iter().collect();
        if hand {
            // The seats' order (seat 1, seat 2, the AI rider) as seat 1's Sim numbers its players.
            sims[0].struck_wrecks = struck.iter().map(|s| Struck { by: s.by.clone(), mirrors: vec![s.mirrors[0].clone(), s.mirrors[2].clone()] }).collect();
            handed += struck.iter().map(|s| s.mirrors[0].len()).sum::<usize>();
        }
        sims[0].step_all(DT, &[Controls::default(); 2], &mut world);
        assert!(sims[0].struck_wrecks.is_empty(), "the walk left the strikes for the next tick");
        sims[1].step_among(DT, &Controls::default(), &mut world, None, &[]);
    }
    if hand {
        assert!(handed > 0, "seat 2's wreck bike never struck seat 1's bike");
    }
    (sims[0].rider.ride.position().x() - start.x()).abs()
}

#[test]
fn a_seat_walking_its_own_riders_files_the_strikes() {
    let tables = Tables::build();
    let Some((phy, col, part)) = disc(&tables) else { return };
    let [a, b] = [true, false].map(|hand| walked_itself(&phy, &col, &part, hand));
    eprintln!("seat 1 moved {a} ft along x handed the strikes, {b} ft not");
    assert!(a > b + 0.01, "the strikes handed to seat 1's walk did not push it: {a} ft against {b}");
}

#[test]
fn seat_2s_wreck_bike_pushes_seat_1() {
    let tables = Tables::build();
    let Some((phy, col, part)) = disc(&tables) else { return };
    let mut world = Flat::default();
    let [a, b] = [true, false].map(|seat_1_col| {
        let mut sims = seats(&phy, &col, &part, seat_1_col);
        let start = sims[0].rider.ride.position();
        for _ in 0..10 {
            walk(&mut sims, &mut world);
        }
        (sims[0].rider.ride.position().x() - start.x()).abs()
    });
    eprintln!("seat 1 moved {a} ft along x struck, {b} ft out of the bikes' world");
    assert!(b < 0.01, "out of the bikes' world it moved {b} ft");
    assert!(a > b + 0.01, "seat 2's wreck bike did not push seat 1: {a} ft");
}

/// T22 — the plane lane: one Sim with player 1 flying (far above, out of everyone's reach) and two
/// other riders of its own (the AI riders' places), rider 2 riding at the spawn and rider 3 down 1.5 ft
/// along x, its wreck bike sliding at rider 2's bike as in [`seats`]. Player 1's bike stands at the
/// spawn too, out of the bikes' world while it flies. Rider 2 carries the bike's collision files when
/// `struck_col`. Stepped through [`Sim::step_all`], which hands a flown Sim to its plane lane's walk.
fn flown_lane(phy: &Phy, col: &Arc<BikeCol>, part: &Part, struck_col: bool) -> Sim {
    let [mut sim, downed] = <[Sim; 2]>::try_from(seats(phy, col, part, true)).ok().unwrap();
    let mounts = game_sim::stock::mounts(&sim.phy);
    let mut riding = Rider::new(&sim.phy, mounts, game_sim::stock::SPAWN, game_sim::stock::FACING, Set::default());
    riding.sense.wrecks_enabled = false;
    if struck_col {
        riding.carries_bike_col(Arc::clone(col));
    }
    let p = (*sim.phy).clone();
    sim.add_player(p, riding);
    let p = (*sim.phy).clone();
    sim.add_player(p, downed.rider);
    let mut plane = Flight::new(&Plane::read_bytes(b""));
    plane.attitude.flown = true;
    let s = game_sim::stock::SPAWN;
    plane.place(Vf::new(s.x(), s.y() + 500.0, s.z(), 1.0), game_sim::stock::FACING, &sim.tables.ride.acos);
    sim.plane = Some(plane);
    sim
}

#[test]
fn the_plane_lanes_wreck_bike_files_mirrors_on_the_struck_riders_list() {
    let tables = Tables::build();
    let Some((phy, col, part)) = disc(&tables) else { return };
    let mut world = Flat::default();
    let mut sim = flown_lane(&phy, &col, &part, true);
    let on = [false, true, true];
    let (start, first) = (sim.others[0].rider.ride.position(), sim.rider.ride.position());
    let (mut ticks, mut filed) = (0, 0);
    for _ in 0..10 {
        // What the lane's tick of rider 3's wreck bike puts on the records, ahead of the walk.
        let mut probe = sim.clone();
        let struck = probe.wreck_meets_riders_on(2, &on, DT, &mut world);
        if let Some(s) = &struck {
            assert!(s.mirrors[0].is_empty(), "rider 3's wreck bike struck player 1's bike, out of the world while it flies");
            assert!(s.mirrors[2].is_empty(), "rider 3's wreck bike struck its own bike");
            assert!(s.mirrors[1].iter().all(|c| c.kind == 1), "a mirror on rider 2's record is not of kind 1");
            if !s.mirrors[1].is_empty() {
                ticks += 1;
                filed += s.mirrors[1].len();
            }
        }
        sim.step_all(DT, &[Controls::default(); 3], &mut world);
        assert!(sim.struck_wrecks.is_empty(), "the plane lane left the strikes for the next tick");
    }
    let moved = (sim.others[0].rider.ride.position().x() - start.x()).abs();
    // The same lane with rider 2 out of the bikes' world: the wreck bike slides through it.
    let mut out = flown_lane(&phy, &col, &part, false);
    for _ in 0..10 {
        assert!(out.clone().wreck_meets_riders_on(2, &on, DT, &mut world).is_none(), "a wreck bike met a bike out of the world");
        out.step_all(DT, &[Controls::default(); 3], &mut world);
    }
    let still = (out.others[0].rider.ride.position().x() - start.x()).abs();
    eprintln!("ticks rider 3's wreck bike struck rider 2's bike: {ticks}, mirrors: {filed}; rider 2 moved {moved} ft along x struck, {still} ft out");
    assert!(ticks > 0, "rider 3's wreck bike never struck rider 2's bike in the plane lane");
    assert!(still < 0.01, "out of the bikes' world rider 2 moved {still} ft");
    assert!(moved > still + 0.01, "the mirrors filed on rider 2's list did not push it: {moved} ft");
    assert_eq!(sim.rider.ride.position().to_bits(), first.to_bits(), "player 1's bike moved while it flew");
}

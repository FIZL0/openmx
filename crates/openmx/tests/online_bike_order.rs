//! B60 — online's seats search the riders' bikes in the order the original's node lists them.
//!
//! S513 keeps that order for a Sim's own riders and S514 for split screen's seats: a put-back takes
//! the rider out of the list swap-last and puts it on the end, so the rider put back last is searched
//! last. Online every seat is a Sim of its own, so the order across them is the ride's
//! ([`rides::seats_bike_order`]): proved here on the real session ([`Netplay`] over [`Rides`]) between
//! two machines in this thread on a link that loses and delays datagrams, so ticks are guessed,
//! rolled back and run again. The host's seat goes down and is put back with L1+R1; after it both
//! machines search the guest's bike first, and their settled hashes agree across the put-back. Skips
//! without the disc (the bikes' collision files).

#[allow(dead_code)]
#[path = "../src/net/mod.rs"]
mod net;
#[allow(dead_code)]
#[path = "../src/peer.rs"]
mod peer;
#[allow(dead_code)]
#[path = "../src/vehicle.rs"]
mod vehicle;

use std::sync::Arc;

use game_render::disc::Disc;
use game_sim::Sim;
use game_sim::bike_col::{self, BikeCol};
use game_sim::input::{Control, Report};
use game_sim::trick::Wreck;
use game_sim::world::Flat;
use net::rides::{self, Rides};
use net::{Game, Lineup, Netplay, Timing};
use ps2_float::{F, Vf};

/// A round: one tick of the ride's 30 Hz clock (`pace::TICK`).
const ROUND: std::time::Duration = std::time::Duration::from_nanos(1_001_000_000_000 / 30_000);
/// The tick the host's seat goes down after.
const DOWN: u64 = 40;
/// The host's L1+R1 is pressed on this round.
const CHORD: usize = 70;

/// The bikes' collision files off the disc, or `None` and a note without it.
fn bike_col() -> Option<Arc<BikeCol>> {
    let mut disc = match Disc::open_configured() {
        Ok(d) => d,
        Err(why) => {
            eprintln!("skipped: {why}");
            return None;
        }
    };
    let res = disc.res("Tracks\\free09_ss_2.res").expect("the split track's archive");
    let read = |name: String| res.read_suffix(&name).unwrap_or_else(|e| panic!("{e}"));
    Some(Arc::new(BikeCol::load(&read(bike_col::rays_file(bike_col::MODEL)), &read(bike_col::shape_file(bike_col::MODEL))).expect("the bike's collision files")))
}

/// Two seats on the stock bike with its collision files, 40 ft apart, never wrecking by themselves.
fn seats(col: &Arc<BikeCol>) -> Vec<Sim> {
    let first = Sim::new(0xb60);
    (0..2)
        .map(|s| {
            let mut sim = first.clone();
            sim.rng = 1 + s as u32;
            let at = sim.rider.ride.position();
            sim.rider.ride.place(Vf::new(at.x() + 40.0 * s as f32, at.y(), at.z(), 1.0), game_sim::stock::FACING);
            sim.rider.sense.wrecks_enabled = false;
            sim.rider.carries_bike_col(Arc::clone(col));
            sim
        })
        .collect()
}

/// The host's pad: L1+R1 on [`CHORD`], else idle. The guest's: its stick swinging, so the host
/// guesses it wrong and runs ticks again.
fn pad(seat: usize, tick: usize) -> Report {
    match seat {
        0 if tick == CHORD => Report::from_buttons(Control::L1.mask() | Control::R1.mask()),
        0 => Report::from_buttons(0),
        _ => {
            let mut r = Report::from_buttons(0);
            r.set_axis(2, ((tick * 37) % 256) as u8);
            r
        }
    }
}

/// One step of the ride on `sims`, the host's seat sent down inside its tick [`DOWN`] (the same
/// tick on every machine and every re-run).
fn rides<'a>(sims: &'a mut Vec<Sim>, world: &'a mut Flat, after: &'a mut dyn FnMut(usize, F, &mut Sim, &game_sim::ride::Controls)) -> Rides<'a> {
    Rides { quads: &mut [], fliers: &mut [], sims, world, after: Some(after), time_scale: None, plane: None, cars: &[] }
}

fn down(seat: usize, _: F, sim: &mut Sim, _: &game_sim::ride::Controls) {
    if seat == 0 && sim.ticks == DOWN {
        sim.rider.state.wreck = Some(Wreck(5));
    }
}

/// B60: after the host's put-back, both machines search the guest's bike first, and every settled
/// tick across it hashes the same on both, though ticks were rolled back and run again.
#[test]
fn an_online_put_back_searches_the_other_seat_first_on_both_machines() {
    let Some(col) = bike_col() else { return };
    let lineup = Lineup::parse("host,g").unwrap();
    let names = lineup.peers();
    let dumps = std::env::temp_dir().join(format!("openmx-b60-{}", std::process::id()));
    ggrs::clock::drive(true);
    let mut nets: Vec<Netplay<rides::State>> = names.iter().map(|me| Netplay::new(lineup.clone(), me, Timing::default(), dumps.clone()).unwrap()).collect();
    let mut sims: Vec<Vec<Sim>> = names.iter().map(|_| seats(&col)).collect();
    let mut worlds: Vec<Flat> = names.iter().map(|_| Flat::default()).collect();
    // What each machine's seat 0 held (down?) and the seats' order after every round.
    let mut orders: Vec<Vec<(bool, Vec<usize>)>> = vec![Vec::new(); 2];
    let mut wire: Vec<(usize, u32, String, Vec<u8>)> = Vec::new();
    let mut rng = 0x2545_f491_4f6c_dd1du64;
    for round in 0..200u32 {
        for (to, at, from, d) in std::mem::take(&mut wire) {
            if at > round {
                wire.push((to, at, from, d));
            } else {
                nets[to].heard(&from, &d);
            }
        }
        for i in 0..names.len() {
            let np = &mut nets[i];
            let local: Vec<Report> = np.lineup.mine(&np.me).into_iter().map(|s| pad(s, np.tick())).collect();
            let mut after = down;
            np.frame(&mut rides(&mut sims[i], &mut worlds[i], &mut after), &local, ROUND.as_secs_f32());
            for (to, d) in np.outgoing() {
                rng ^= rng << 13;
                rng ^= rng >> 7;
                rng ^= rng << 17;
                if (rng >> 11) as f64 / (1u64 << 53) as f64 <= 0.2 {
                    continue;
                }
                let j = names.iter().position(|n| *n == to).unwrap();
                wire.push((j, round + 3, names[i].clone(), d));
            }
            np.said.clear();
            let order = rides::seats_bike_order(&sims[i]).unwrap().of(2);
            orders[i].push((sims[i][0].rider.state.wreck.is_some(), order));
        }
        ggrs::clock::advance(ROUND);
    }
    ggrs::clock::drive(false);
    for np in &nets {
        assert!(np.desyncs.is_empty() && !np.desynced, "{}: {:?}", np.me, np.desyncs);
        assert!(np.rb.reruns > 0, "{} never ran a tick again", np.me);
    }
    let n = nets.iter().map(|np| np.settled().max(0) as usize).min().unwrap();
    assert!(n > CHORD + 40, "only {n} ticks settled");
    for np in &nets[1..] {
        let at = (0..n).find(|&t| np.hashes[t] != nets[0].hashes[t]);
        assert_eq!(at, None, "{}'s hash differs from the host's at tick {at:?}", np.me);
    }
    for (who, o) in names.iter().zip(&orders) {
        assert!(o.iter().any(|(down, order)| *down && *order == [0, 1]), "{who}: the host's seat never went down in its own slot: {o:?}");
        let (last_down, order) = o.last().unwrap();
        assert!(!last_down, "{who}: the host's seat was never put back");
        assert_eq!(*order, [1, 0], "{who}: after the host's put-back the guest's bike is searched first");
    }
}

/// B60: the order is state: in the online hash and the ride's bytes once a put-back moved it, not
/// before, and a ride decoded on another machine rides on in it and hashes the same; a rollback
/// across the put-back (the state saved before it, restored, run again) hashes the same as the run.
#[test]
fn the_seats_order_rides_the_wire_the_hash_and_a_rollback() {
    let Some(col) = bike_col() else { return };
    let mut sims = seats(&col);
    let mut world = Flat::default();
    let pads = |t: usize| [pad(0, t), pad(1, t)];
    let step = |sims: &mut Vec<Sim>, world: &mut Flat, t: usize| {
        let mut after = down;
        rides(sims, world, &mut after).step(t, &pads(t));
    };
    for t in 0..(DOWN as usize + 2) {
        step(&mut sims, &mut world, t);
    }
    assert!(sims[0].rider.state.wreck.is_some(), "the host's seat is down");
    assert!(rides::seats_bike_order(&sims).unwrap().plain(), "a wreck keeps the slot");
    // The rollback's copy, from before the put-back.
    let saved = {
        let mut after = down;
        rides(&mut sims, &mut world, &mut after).save()
    };
    let mut hashes = Vec::new();
    for t in (DOWN as usize + 2)..100 {
        step(&mut sims, &mut world, t);
        let mut after = down;
        hashes.push(rides(&mut sims, &mut world, &mut after).hash());
    }
    assert!(sims[0].rider.state.wreck.is_none(), "the host's seat was put back");
    assert_eq!(rides::seats_bike_order(&sims).unwrap().of(2), [1, 0]);

    // Rolled back to before the put-back and run again.
    let mut again = Vec::new();
    {
        let mut after = down;
        rides(&mut sims, &mut world, &mut after).restore(&saved);
    }
    for t in (DOWN as usize + 2)..100 {
        step(&mut sims, &mut world, t);
        let mut after = down;
        again.push(rides(&mut sims, &mut world, &mut after).hash());
    }
    assert_eq!(again, hashes, "a rollback across the put-back hashes as the run did");

    // In the hash: the same seats in seat order hash apart.
    let mut plain = sims.clone();
    plain[0].bike_order = Default::default();
    let hash = |sims: &mut Vec<Sim>| {
        let mut after = down;
        rides(sims, &mut Flat::default(), &mut after).hash()
    };
    assert_ne!(hash(&mut plain), hash(&mut sims.clone()), "the seats' order is in the online hash");
    assert_eq!(plain[0].hash(), sims[0].hash(), "a one-rider Sim's own hash has none of it");

    // On the wire: the bytes carry it to a machine whose seats hold seat order, which rides on alike.
    let bytes = {
        let mut after = down;
        rides(&mut sims, &mut world, &mut after).encode().unwrap()
    };
    let plain_bytes = {
        let mut after = down;
        rides(&mut plain, &mut Flat::default(), &mut after).encode().unwrap()
    };
    assert!(bytes.len() > plain_bytes.len(), "the order is in the ride's bytes");
    let mut there = seats(&col);
    let mut there_world = Flat::default();
    {
        let mut after = down;
        rides(&mut there, &mut there_world, &mut after).decode(&bytes).unwrap();
    }
    assert_eq!(rides::seats_bike_order(&there).unwrap().of(2), [1, 0]);
    assert_eq!(hash(&mut there.clone()), hash(&mut sims.clone()));
    for t in 100..130 {
        step(&mut sims, &mut world, t);
        step(&mut there, &mut there_world, t);
        assert_eq!(hash(&mut there.clone()), hash(&mut sims.clone()), "tick {t}: the decoded ride rode apart");
    }
}

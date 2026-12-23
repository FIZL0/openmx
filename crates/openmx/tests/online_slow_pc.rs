//! B169: two machines online, one too slow for its ticks. Its picture must come through between them,
//! the two rides must stay the same ride, and once it keeps up again the two must be together again.
//!
//! Each machine is the shell's own loop — [`pace::Pacer`], [`pace::CatchUp`] and a [`Netplay`]
//! session — over a made-up clock, on which a tick and a picture take as long as the test says. The
//! ride itself is two stock bikes over a flat floor, so no disc is needed.

#[allow(dead_code)]
#[path = "../src/clock.rs"]
mod clock;
#[allow(dead_code)]
#[path = "../src/net/mod.rs"]
mod net;
#[allow(dead_code)]
#[path = "../src/pace.rs"]
mod pace;
#[allow(dead_code)]
#[path = "../src/peer.rs"]
mod peer;
#[allow(dead_code)]
#[path = "../src/vehicle.rs"]
mod vehicle;

use std::time::Duration;

use clock::Instant;
use game_sim::Sim;
use game_sim::input::Report;
use game_sim::world::Flat;
use net::rides::{self, Rides};
use net::{Lineup, Netplay, Timing};
use pace::{CatchUp, Pacer, TICK};

/// The made-up clock's step, and the time a datagram takes.
const STEP: Duration = Duration::from_millis(1);
const LAG: Duration = Duration::from_millis(30);
/// A picture's own cost, and the least a picture takes on a 60 Hz screen.
const PICTURE: Duration = Duration::from_millis(8);
const REFRESH: Duration = Duration::from_millis(16);

/// One machine's loop.
struct Machine {
    np: Netplay<rides::State>,
    sims: Vec<Sim>,
    pacer: Pacer,
    catch_up: CatchUp,
    /// Whether the ticks before a picture are bound (the fix), or every one owed runs (before it).
    bound: bool,
    /// The clock the ticks are owed on, read once a picture; and when this machine is done with what
    /// it is doing.
    moment: Instant,
    busy: Instant,
    /// When each picture was done.
    pictures: Vec<Instant>,
}

impl Machine {
    fn new(me: &str, bound: bool, start: Instant) -> Machine {
        let first = Sim::new(1);
        let sims = (0..2)
            .map(|s| {
                let mut sim = first.clone();
                sim.rng = 1 + s;
                sim
            })
            .collect();
        let timing = Timing::default();
        Machine {
            np: Netplay::new(Lineup::parse("host,g").unwrap(), me, timing, std::env::temp_dir()).unwrap(),
            sims,
            pacer: Pacer::new(TICK, start),
            catch_up: CatchUp::default(),
            bound,
            moment: start,
            busy: start,
            pictures: Vec::new(),
        }
    }

    /// The loop's next pass, at `now`, where a tick takes `cost`: a tick owed, or a picture.
    fn pass(&mut self, now: Instant, cost: Duration) {
        if (!self.bound || self.catch_up.room()) && self.pacer.owed(self.moment) {
            let forgot = self.pacer.forgotten();
            if self.bound {
                self.np.pace_kept(self.pacer.backlog(self.moment), forgot);
            }
            let ran = self.np.tick() as u64 + self.np.rb.reruns;
            let seat = self.np.lineup.mine(&self.np.me)[0];
            let gas = (self.np.tick() / 25 + seat) % 3 != 0;
            let pad = Report::from_buttons(if gas { 0x0040 } else { 0 });
            let mut world = Flat::default();
            let mut game = Rides { quads: &mut [], fliers: &mut [], sims: &mut self.sims, world: &mut world, after: None, time_scale: None, plane: None, cars: &[] };
            self.np.frame(&mut game, &[pad], TICK.as_secs_f32());
            // Every tick it ran costs, the re-runs too; one that ran none costs nothing.
            let took = cost * (self.np.tick() as u64 + self.np.rb.reruns - ran) as u32;
            self.catch_up.ran(took);
            self.pacer.ran();
            self.busy = now + took;
        } else {
            self.catch_up.drew(PICTURE);
            self.busy = (now + PICTURE).max(self.moment + REFRESH);
            self.moment = self.busy;
            self.pictures.push(self.busy);
        }
    }

    /// The longest between two pictures from `from` to `to`.
    fn longest(&self, from: Instant, to: Instant) -> Duration {
        let seen: Vec<Instant> = self.pictures.iter().copied().filter(|&p| p >= from && p < to).collect();
        seen.windows(2).map(|w| w[1] - w[0]).max().unwrap()
    }
}

/// Both machines over 4 s in which the guest keeps up, 12 s in which its ticks cost `slow`, and 12 s
/// in which it keeps up again: the longest between two of its pictures while slow, the ticks between
/// the machines at the end, and the ticks both agree on.
fn ride(bound: bool, slow: Duration) -> (Duration, i64, usize) {
    ggrs::clock::drive(true);
    let start = Instant::now();
    let at = |s: u64| start + Duration::from_secs(s);
    let mut all = [Machine::new("host", bound, start), Machine::new("g", bound, start)];
    let mut wire: Vec<(Instant, usize, Vec<u8>)> = Vec::new();
    let mut now = start;
    while now < at(28) {
        for i in 0..2 {
            if all[i].busy > now {
                continue;
            }
            let (came, later) = wire.into_iter().partition(|d| d.1 == i && d.0 <= now);
            wire = later;
            let from = all[1 - i].np.me.clone();
            for (_, _, d) in came {
                all[i].np.heard(&from, &d);
            }
            let cost = if i == 1 && (at(4)..at(16)).contains(&now) { slow } else { Duration::from_millis(1) };
            all[i].pass(now, cost);
            let sent = all[i].busy + LAG;
            wire.extend(all[i].np.outgoing().into_iter().map(|(_, d)| (sent, 1 - i, d)));
        }
        now += STEP;
        ggrs::clock::advance(STEP);
    }
    ggrs::clock::drive(false);
    let [host, guest] = &all;
    assert!(host.np.desyncs.is_empty() && guest.np.desyncs.is_empty(), "the machines' checksums differ");
    let settled = host.np.settled().min(guest.np.settled()) as usize;
    let parted = (0..settled).find(|&t| host.np.hashes[t] != guest.np.hashes[t]);
    assert_eq!(parted, None, "the machines' rides part");
    // From a second in, as the backlog has to build up first.
    (guest.longest(at(5), at(16)), host.np.tick() as i64 - guest.np.tick() as i64, settled)
}

#[test]
fn a_pc_too_slow_for_its_ticks_draws_between_them_online() {
    for (ms, most) in [(40, 60), (60, 80), (100, 120)] {
        let cost = Duration::from_millis(ms);
        let (before, gap_before, _) = ride(false, cost);
        let (after, gap, settled) = ride(true, cost);
        println!("ticks of {cost:?}: a picture at least every {before:?} before, {after:?} after; {gap_before} ticks apart at the end before, {gap} after; {settled} settled");
        assert!(before > Duration::from_millis(400), "ticks of {cost:?}: every one owed run first should lock near 2 fps, and drew every {before:?}");
        assert!(after <= Duration::from_millis(most), "ticks of {cost:?}: {after:?} without a picture");
        assert!(gap.abs() <= 4, "ticks of {cost:?}: {gap} ticks apart 12 s after the slow stretch");
        assert!(settled > 400, "ticks of {cost:?}: only {settled} ticks settled");
    }
}

//! S517 — **a poof or a teleport bails the trick combo, points-wise** (user 2026-12-05: 'poofing and
//! teleporting should bail our tricks … points wise').
//!
//! The L1+R1 put-back already lost an open combo (the original's reset request ends the jump as a
//! wreck does, S79), but with the app's crash lockout up (P243) a landing's bank still waiting out
//! its second went on the total after the poof. A marker's teleport (P88) — onto a marker, or onto
//! another player — did nothing to the points at all: the combo stayed open and banked on the next
//! landing. Now each drops the running combo and any bank still waiting as a crash does: nothing
//! banked, and the HUD's pop-up plays out as a bail's.
//!
//! The rides are `switch_trick.rs`'s: the stock bike thrown high over a flat floor, the trick buttons
//! pressed for real through the rider's own trick machine, the lockout up as the app has it.

// the browser's own clock, threads and files, which are std's here (P196)
#[allow(unused)]
#[path = "../src/clock.rs"]
mod clock;
#[allow(unused)]
#[path = "../src/files.rs"]
mod files;
#[path = "../src/menu.rs"]
#[allow(dead_code)]
mod menu;
#[path = "../src/vehicle.rs"]
#[allow(dead_code)]
mod vehicle;
#[path = "../src/roster.rs"]
#[allow(dead_code)]
mod roster;
#[path = "../src/chase.rs"]
#[allow(dead_code)]
mod chase;
#[path = "../src/join.rs"]
#[allow(dead_code)]
mod join;
#[path = "../src/split.rs"]
#[allow(dead_code)]
mod split;
#[path = "../src/overlay.rs"]
#[allow(dead_code)]
mod overlay;
#[path = "../src/ride_hud.rs"]
#[allow(dead_code)]
mod ride_hud;
#[path = "../src/race_map.rs"]
#[allow(dead_code)]
mod race_map;

use game_sim::Sim;
use game_sim::markers::Spot;
use game_sim::ride::Controls;
use game_sim::trick::{Set, Stunt, Trick};
use game_sim::world::Flat;
use ps2_float::{F, Vf};
use ride_hud::{BAIL_COLOUR, Tracker};
use std::time::{Duration, Instant};

const DT: F = F(game_sim::tick::DeltaTime::CAP_30);
const TICK: Duration = Duration::from_micros(33_333);

/// The rider's 24 stunts, a second each, safe from half a second.
fn stunts() -> Set {
    let stunt = |i: usize| Stunt {
        name: format!("trick{i}"),
        display_name: format!("Trick {i}"),
        safe_time: F(0.5),
        hold_time: F(0.4),
        duration: F(1.0),
        for_bike: true,
        index: i as i32,
    };
    Set::new((0..24).map(stunt).collect())
}

/// A trick asked for: the first trick button and the d-pad's up.
fn trick() -> Controls {
    let mut c = Controls::default();
    c.trick[0] = true;
    c.dpad[2] = true;
    c
}

/// The L1+R1 chord's tick.
fn chord() -> Controls {
    Controls { respawn: true, ..Controls::default() }
}

/// One rider and its HUD's tracker, the lockout up as the app has it.
struct Ride {
    sim: Sim,
    floor: Flat,
    hud: Tracker,
    now: Instant,
}

impl Ride {
    /// Ridden on the floor first (a fresh bike takes no trick), then thrown `height` ft up.
    fn thrown(height: f32) -> Ride {
        let mut sim = Sim::new(0);
        sim.rider.set = stunts();
        sim.rider.score.lockout = true;
        let mut floor = Flat::default();
        for _ in 0..30 {
            sim.step(DT, &Controls::default(), &mut floor);
        }
        assert!(!sim.rider.state.fresh, "the bike touched down");
        let at = Vf::new(0.0, height, 0.0, 1.0);
        sim.rider.ride.launch(at, Vf::new(0.0, 0.0, 1.0, 0.0), Vf::new(0.0, 1.0, 0.0, 0.0), Vf::new(0.0, 0.0, 10.0, 0.0));
        Ride { sim, floor, hud: Tracker::default(), now: Instant::now() }
    }

    fn tick(&mut self, c: &Controls) {
        self.sim.step(DT, c, &mut self.floor);
        self.now += TICK;
        self.track();
    }

    fn track(&mut self) {
        self.hud.update(self.now, &self.sim.rider.score, |id| format!("Trick {id}"));
    }

    fn until(&mut self, most: usize, what: &str, done: impl Fn(&Sim) -> bool) {
        for _ in 0..most {
            if done(&self.sim) {
                return;
            }
            self.tick(&Controls::default());
        }
        panic!("never {what}");
    }

    /// A trick pressed for a tick, and ridden until it has grown points.
    fn press(&mut self) {
        self.until(30, "settled into the fall", |s| !s.rider.ride.air.on_ground && !s.rider.tricks.in_progress);
        self.tick(&trick());
        self.until(10, "started the trick", |s| s.rider.score.scoring);
        for _ in 0..5 {
            self.tick(&Controls::default());
        }
        let s = &self.sim.rider.score;
        assert!(s.combo && s.nodes.iter().any(|n| n.points > F::ZERO), "the trick grew points: {s:?}");
        assert_eq!(self.hud.popup(self.now).and_then(|p| p.outcome), None, "the pop-up shows the trick going");
    }
}

/// The poof's tick on: the combo closed with nothing banked and nothing waiting, the trick machine
/// stopped, the pop-up playing out as a bail's, and nothing banked riding on.
fn bailed(r: &mut Ride, what: &str) {
    r.track();
    let s = &r.sim.rider.score;
    assert!(!s.combo && !s.scoring && s.nodes.is_empty(), "{what}: the combo is closed: {s:?}");
    assert_eq!((s.total, s.pending, s.settling), (F::ZERO, F::ZERO, F::ZERO), "{what}: nothing banked or waiting");
    let t = &r.sim.rider.tricks;
    assert!(!t.in_progress && t.current == Trick::NONE, "{what}: the trick machine stopped");
    let popup = r.hud.popup(r.now).unwrap_or_else(|| panic!("{what}: the pop-up plays out"));
    assert_eq!(popup.outcome, Some(false), "{what}: as a bail");
    assert_eq!(popup.colour, BAIL_COLOUR, "{what}");
    for _ in 0..120 {
        r.tick(&Controls::default());
    }
    assert_eq!(r.sim.rider.score.total, F::ZERO, "{what}: nothing banked riding on");
}

/// The control: the same fall and trick, no poof, banks on the landing — a clean landing still scores.
#[test]
fn a_clean_landing_still_scores() {
    let mut r = Ride::thrown(400.0);
    r.press();
    r.until(400, "landed and banked", |s| s.rider.score.total > F::ZERO);
    let popup = r.hud.popup(r.now).expect("the banked pop-up");
    assert_eq!(popup.outcome, Some(true), "banked, not a bail");
}

/// Mid-air, mid-trick: the L1+R1 put-back banks nothing and shows the bail.
#[test]
fn a_poof_mid_trick_bails_it() {
    let mut r = Ride::thrown(400.0);
    r.press();
    r.tick(&chord());
    bailed(&mut r, "the poof");
}

/// A trick landed clean, and the poof inside the lockout's second: the waiting bank is lost too.
#[test]
fn a_poof_inside_the_lockout_loses_the_waiting_bank() {
    let mut r = Ride::thrown(30.0);
    r.press();
    r.until(200, "landed with the bank waiting", |s| s.rider.score.settling > F::ZERO);
    assert_eq!(r.sim.rider.score.total, F::ZERO, "nothing on the total yet");
    r.tick(&chord());
    let s = &r.sim.rider.score;
    assert_eq!((s.total, s.pending, s.settling), (F::ZERO, F::ZERO, F::ZERO), "the poof took the bank: {s:?}");
    let popup = r.hud.popup(r.now).expect("the pop-up plays out");
    assert_eq!((popup.outcome, popup.colour), (Some(false), BAIL_COLOUR), "as a bail");
    for _ in 0..120 {
        r.tick(&Controls::default());
    }
    assert_eq!(r.sim.rider.score.total, F::ZERO, "nothing banked riding on");
}

/// Mid-air, mid-trick: Up onto a marker ([`game_sim::rider::Rider::teleport`], which the markers'
/// Up calls with the slot's bike) banks nothing and shows the bail.
#[test]
fn a_marker_teleport_mid_trick_bails_it() {
    let mut r = Ride::thrown(400.0);
    // The marker: the bike as it stands on the floor before the throw.
    let mut parked = Sim::new(0);
    for _ in 0..30 {
        parked.step(DT, &Controls::default(), &mut Flat::default());
    }
    let kept = parked.rider.ride.clone();
    r.press();
    r.sim.rider.teleport(kept);
    bailed(&mut r, "the marker teleport");
}

/// Mid-air, mid-trick: Up onto another player riding ([`game_sim::rider::Rider::teleport_to`] with
/// their spot) banks nothing and shows the bail.
#[test]
fn a_teleport_to_another_player_mid_trick_bails_it() {
    let mut r = Ride::thrown(400.0);
    let mut other = Sim::new(1);
    let gas = Controls { gas: F::ONE, ..Controls::default() };
    for _ in 0..60 {
        other.step(DT, &gas, &mut Flat::default());
    }
    r.press();
    r.sim.rider.teleport_to(Spot::of(&other.rider));
    bailed(&mut r, "the teleport to another player");
}

/// A teleport onto a spot standing still (the spawn's, or a downed player's) does the same.
#[test]
fn a_teleport_to_a_still_spot_mid_trick_bails_it() {
    let mut r = Ride::thrown(400.0);
    r.press();
    r.sim.rider.teleport_to(Spot::still(Vf::new(0.0, 0.0, 0.0, 1.0), Vf::new(0.0, 0.0, 1.0, 0.0), Vf::new(0.0, 1.0, 0.0, 0.0)));
    bailed(&mut r, "the teleport to a still spot");
}

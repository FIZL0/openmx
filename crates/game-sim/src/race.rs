//! The race activities (S13): the supercross and nationals races, their start gate, laps and results.
//!
//! The first piece is the gate itself (S13a). A race track's gates — the start gate the riders wait
//! behind, and the lines the activity counts crossings of — are all one kind of object: a rectangle
//! standing on the track, with a centre, the direction a rider is meant to pass it in, the direction
//! across it, a width and a height. [`Gate::crossed`] is the test every one of them uses: given where an
//! entity was last tick and where it is now, did that step pass through the rectangle, beside it, or not
//! reach it at all. The original calls it from a dozen places (the race manager's start gate, the score
//! cards' lines, the stunt and checkpoint activities); this is the one function behind all of them.
//!
//! While the start gate is closed, a rider that rolls through it early is thrown back behind it and
//! loses the gas for a moment: [`gate_push_back`] and [`gate_penalty`] are the two draws that decide by
//! how much, in the order the race manager's tick makes them. The penalty is what the score card counts
//! down ([`crate::score::Score::gate_penalty`]).
//!
//! Around the gates stands the activity itself, [`Supercross`]: one class behind both the supercross and
//! the nationals races. It holds the start's timeline (the announcer's start call, picked at random
//! each reset, with the gate-drop moment its clip carries), the eight lanes across the start gate and
//! which rider stands in which, and the counters the race manager's tick runs down. [`Supercross::new`]
//! is its construction, [`Supercross::reset`] the reset slot every restart goes through, and
//! [`Supercross::shuffle_lanes`], [`Supercross::grid_spot`] and [`Supercross::starting_place`] the
//! slot that lines the riders up behind the gate. The score cards hang off it as a list, one per rider;
//! a card's index picks its lane, and its place before the first crossing is that lane's number.
//! While the countdown runs, [`Supercross::start_timeline`] (S13f) walks the start's windows: the
//! intro's end and the race overlays, the start call, and the warning that lets the held bikes go.
//!
//! Then the start itself (S13b), [`Race`]: the race manager's tick ahead of the riders — its music and
//! tip clocks, the watch over every rider while the gate is closed, and the score manager's countdown,
//! whose last tick drops the gate. A caught rider's bike is stopped dead and sent back along its nose
//! ([`push`]); at the drop every bike is let go ([`release`]). [`crate::Sim::race`] holds one on a race.
//!
//! Once the race is on, each card's crossings of the finish line count its laps: [`LapRules::line`] is
//! the score card's lap line (S13c) — the lap's time, the best lap, the kept lap records, the finish in
//! a race that ends at the line, and a ghost race's run starting over — with what it tells the
//! presentation as [`LineNotice`]s.
//!
//! The race's finish (S294) is the rest of the score manager's race handler around the cards' path
//! work: [`LapRules::check_over`] opens each tick (the race is over once no player is racing),
//! [`LapRules::clocks`] and [`LapRules::time_limit`] run each card's clocks — a card still out on the
//! track when the race ends gets its finish made up from its gap — and [`LapRules::close`] ends it: the
//! finish countdown once a player is done, the finishers' times drawn apart once, then the ranking
//! ([`LapRules::rank`]) and the gaps ([`gaps`], or a ghost race's [`LapRules::ghost_gap`]), with what
//! they tell as [`FinishNotice`]s.
//!
//! Where the gates stand comes off the disc (S13e): every track carries a race file, which
//! [`TrackFile::parse`] reads as the track object's loader does — its paths of nodes with their spans
//! and links, the checkpoint records and their parts, the grid gate, the finish line and a third gate.
//! A supercross race then stands its grid and start gate on the start-drop prop
//! ([`Supercross::place_drop_gate`]) and its finish line on the finish prop
//! ([`Supercross::place_finish_line`]), each handed to it as a [`Prop`].
#![deny(clippy::float_arithmetic)] // the lint that keeps a bit-exact port bit-exact

use crate::contact::unit;
use crate::rng::Rng;
use ps2_float::{Dest, F, Vf, fpu, vu};

/// The gate's flag bits (its `+0x30` word).
pub mod flags {
    /// The gate is live. A start gate holds this while it is closed; with it clear, every test answers
    /// [`super::Crossing::Open`].
    pub const CLOSED: u32 = 0x01;
    /// A step that passes through the rectangle counts whichever way it went. Without it, only a step
    /// along the gate's direction does.
    pub const EITHER_WAY: u32 = 0x04;
    /// Only the half of the rectangle on the positive side of the across direction is the gate; a step
    /// through the other half is beside it.
    pub const ONE_SIDE: u32 = 0x08;
    /// The gate is a whole plane: any step that crosses it counts, wherever, with no width or height.
    pub const PLANE: u32 = 0x10;
}

/// One gate, as the crossing test reads it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gate {
    /// [`flags`].
    pub flags: u32,
    /// The point in the middle of the gate's bottom edge (`+0x40`).
    pub centre: Vf,
    /// The direction a rider passes the gate in (`+0x50`); a unit vector on every gate seen.
    pub normal: Vf,
    /// The direction across the gate (`+0x60`), the width measured along it.
    pub across: Vf,
    /// The gate's whole width (`+0x70`). Zero or less: nothing but a plane gate ever crosses it.
    pub width: F,
    /// How high above its centre the gate reaches (`+0x74`).
    pub height: F,
    /// The squared distance from the centre within which an entity is tested at all (`+0x7c`); zero or
    /// less tests at any distance.
    pub reach_sq: F,
}

/// What [`Gate::crossed`] answers, as the original's numbers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Crossing {
    /// The step did not cross the gate's plane, was too far away, or did not move (0).
    Not = 0,
    /// The step passed through the gate (1).
    Through = 1,
    /// The step crossed the gate's plane outside the rectangle — beside it, or above it (2).
    Beside = 2,
    /// The gate is not live ([`flags::CLOSED`] clear) (4).
    Open = 4,
}

/// S496: the lifted crossing test (`game_lift::bridge::crossed`), which [`Gate::crossed`] hands its work
/// to once the shell sets it (`--ai`). Unset, the port runs; the two agree to the bit.
pub static LIFTED: std::sync::OnceLock<fn(&Gate, Vf, Vf) -> Crossing> = std::sync::OnceLock::new();

/// The FPU's three-term dot product: `mula` x, `madda` y, `madd` z.
fn dot3(a: Vf, b: Vf) -> F {
    F(fpu::madd(fpu::madda(fpu::mula(a.x(), b.x()), a.y(), b.y()), a.z(), b.z()))
}

/// A word as the FPU reads it out of memory (denormals flushed), for a field compared straight from the
/// gate object.
fn read(x: F) -> F {
    F(fpu::operand(x.0.to_bits()))
}

impl Gate {
    /// Did the step from `from` to `to` cross the gate?
    ///
    /// In order: a gate that is not live is [`Crossing::Open`]; an entity starting further from the
    /// centre than the reach is [`Crossing::Not`]; so is one that did not move. The step's crossing of
    /// the gate's plane is the fraction `t` of the way back from `to` to `from` at which it meets it,
    /// and a step that does not cross (`t` outside 0..1) is [`Crossing::Not`]. A [`flags::PLANE`] gate
    /// stops there. Otherwise the meeting point is placed across the gate, as a fraction of its half
    /// width, and above it: outside either is [`Crossing::Beside`]. Through the rectangle, a step
    /// going the gate's way — or either way with [`flags::EITHER_WAY`] — is [`Crossing::Through`], and
    /// one going the other way is [`Crossing::Not`].
    pub fn crossed(&self, from: Vf, to: Vf) -> Crossing {
        if let Some(lifted) = LIFTED.get() {
            return lifted(self, from, to);
        }
        if self.flags & flags::CLOSED == 0 {
            return Crossing::Open;
        }
        let reach_sq = read(self.reach_sq);
        if F::ZERO < reach_sq {
            let off = self.centre.sub(from);
            if !(dot3(off, off) <= reach_sq) {
                return Crossing::Not;
            }
        }
        let step = from.sub(to);
        let length = F(fpu::sqrt(dot3(step, step).0));
        if length <= F::ZERO {
            return Crossing::Not;
        }
        let back = self.centre.sub(to);
        let t = F(fpu::div(dot3(back, self.normal).0, length.0));
        if t < F::ZERO || !(t <= F::ONE) {
            return Crossing::Not;
        }
        if self.flags & flags::PLANE != 0 {
            return Crossing::Through;
        }
        let width = read(self.width);
        if width <= F::ZERO {
            return Crossing::Not;
        }
        let at = to.add(step.mul_q(t.0)).sub(self.centre);
        let side = F(fpu::div(fpu::mul(2.0, dot3(at, self.across).0), width.0));
        if self.flags & flags::ONE_SIDE != 0 && side < F::ZERO {
            return Crossing::Beside;
        }
        if !(side <= F::ONE) || side < F(-1.0) {
            return Crossing::Beside;
        }
        let up = F(fpu::sub(at.y(), fpu::mul(read(F(self.across.y())).0, side.0)));
        if !(up <= read(self.height)) {
            return Crossing::Beside;
        }
        if self.flags & flags::EITHER_WAY != 0 || F::ZERO < dot3(step, self.normal) {
            Crossing::Through
        } else {
            Crossing::Not
        }
    }
}

/// Where a rider's score card last saw it, as the start-gate watch keeps it: `now` (`+0x60`) and the
/// tick before (`+0x70`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Seen {
    pub now: Vf,
    pub last: Vf,
}

/// A rider the closed start gate caught: the vector it is moved by, and its seconds of no gas (the
/// score card's [`crate::score::Score::gate_penalty`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Caught {
    pub push: Vf,
    pub penalty: F,
}

impl Gate {
    /// The race manager's start-gate watch, for one of a card's entities, once a tick while the gate is
    /// live: the card's `now` moves to `last` and the entity's position `at` becomes `now`; a step
    /// from `now` back to `last` that passes [`Gate::crossed`] throws the entity back along its
    /// `facing` by [`gate_push_back`] (the facing's w kept) and gives it [`gate_penalty`]. A gate that
    /// is not live leaves the card alone and draws nothing.
    pub fn watch(&self, seen: &mut Seen, at: Vf, facing: Vf, rng: &mut Rng) -> Option<Caught> {
        if self.flags & flags::CLOSED == 0 {
            return None;
        }
        seen.last = seen.now;
        seen.now = at;
        if self.crossed(seen.now, seen.last) != Crossing::Through {
            return None;
        }
        let push = facing.merge(Dest::XYZ, facing.mul_q(gate_push_back(rng).0));
        Some(Caught { push, penalty: gate_penalty(rng) })
    }
}

/// How far a rider caught through the closed start gate is thrown back: its facing is scaled by this,
/// `-5 - 5 × unit`, so between five and ten feet the other way. One `rand()`.
pub fn gate_push_back(rng: &mut Rng) -> F {
    F(-5.0) - F(5.0) * rng.unit()
}

/// The seconds of no gas a rider caught through the closed start gate gets: `1 + unit`, so one to two.
/// One `rand()`, drawn after [`gate_push_back`]'s.
pub fn gate_penalty(rng: &mut Rng) -> F {
    F::ONE + rng.unit()
}

// --- the activity ----------------------------------------------------------------------------------

/// How many riders a start gate has lanes for.
pub const LANES: usize = 8;

/// The lanes' spacing across the gate, as a fraction of its half width (a global in the original's
/// data, read by its loader).
const LANE_STEP: F = F(0.19);
/// Where lane 0 sits: this far towards the negative end of the across direction, in half widths.
const LANE_EDGE: F = F(0.871);

/// How far behind the start gate the grid stands, along its direction.
const GRID_BACK: f32 = 8.0;
/// The lane spacing, in feet, on a track with no start gate (lane by card index).
const GRID_STEP_NO_GATE: F = F(4.0);

/// The start call is heard this long after the lights go on, and the gate drops at the clip's own
/// drop time after that; the warning lights come on this long before that drop time.
const CALL_AFTER_LIGHTS: F = F(1.5);
/// How long each of the start's light windows lasts.
const WINDOW: F = F(0.1);
/// How long the track intro, when it plays, puts in front of the whole start.
const INTRO: F = F(6.0);

/// The supercross / nationals race activity: the state its construction, reset and grid slots keep.
///
/// The two clip lists (the track intros, the start calls) are the activity's sound objects; the port
/// holds only what the simulation reads from them: how many there are, and each start call's gate-drop
/// time (its `SoundNGateDropTime` key in the track's race file).
#[derive(Clone, Debug, PartialEq)]
pub struct Supercross {
    /// The base activity's race start delay (`+0x10c`, `RaceStartDelay` in the activity's settings):
    /// the seconds from the reset to the gate drop. The reset rewrites it from the start call.
    pub start_delay: F,
    /// `+0x110`: 0.1 from construction and every reset; the start's timeline sets it to −1 the moment
    /// the start call plays.
    pub start_cue: F,
    /// `+0x128`: 1 from construction; nothing in the activity's own code writes it again.
    pub weight: F,
    /// The lanes across the gate (`+0x3bc`), in half widths from the gate's centre: `k × 0.19 − 0.871`,
    /// set by the loader.
    pub lane_offsets: [F; LANES],
    /// Which lane each score card starts in (`+0x418`), by the card's index.
    pub lanes: [i32; LANES],
    /// The race manager's second countdown (`+0x410`, the HUD fader's).
    pub hud_fade: F,
    /// The overlay the race manager arms after the start (`+0x470`), 0 for none, and whether it is
    /// armed (`+0x474`).
    pub hud_stage: i32,
    pub hud_armed: u32,
    /// How many track intros there are (`+0x438`) and the one last played (`+0x478`).
    pub intro_clips: i32,
    pub intro: i32,
    /// Each start call's gate-drop time, in seconds into its clip (`+0x49c`, count `+0x47c`).
    pub drop_times: Vec<F>,
    /// The start call last picked (`+0x4ac`).
    pub call: i32,
    /// The start's two light windows: the lights from `lights_on` to `lights_off` (`+0x4b0`/`+0x4b4`),
    /// the start call 1.5 s after each edge; the warning lights from `warn_on` to `warn_off`
    /// (`+0x4b8`/`+0x4bc`). [`Supercross::start_timeline`] reads them.
    pub lights_on: F,
    pub lights_off: F,
    pub warn_on: F,
    pub warn_off: F,
    /// The race manager's first countdown (`+0x4c0`).
    pub countdown: F,
    /// Set once the track intro has had its turn (`+0x4c4`): a reset then skips it.
    pub intro_seen: u32,
    /// Set once the start's timeline has ended the track intro (`+0x4c8`): the intro's start clears
    /// it, and while it is clear the lights window ends the intro ([`Supercross::start_timeline`]).
    pub intro_queued: u32,
    /// Set by every reset, cleared by the race manager's first countdown (`+0x4cc`).
    pub fresh: u32,
    /// One flag per seat (`+0x4d0`, `+0x4d4`), read by the score cards' announcements.
    pub seat_flags: [u32; 2],
    /// Set at construction, cleared by the race manager's first countdown (`+0x4d8`).
    pub first_start: u32,
    /// The outro scenes' lengths in seconds (S480), by cue from 1: the race-end ditties the loader
    /// makes (`+0x450`..`+0x46c`, `[RaceEndDitties]`' `Sound1`..`Sound8` in the race events'
    /// `event.aud`), each its stream's `Duration`. `None` for a scene with nothing to play; a cue
    /// past the list has nothing either. The shell reads them off the disc.
    pub outros: Vec<Option<F>>,
}

impl Supercross {
    /// The activity as its constructor leaves it, before the loader has filled the lanes and the clip
    /// lists. The constructor's timeline words are the defaults: lights at 0 and 0.1, warning at 4 and
    /// 4.1.
    pub fn new() -> Supercross {
        Supercross {
            start_delay: F::ZERO,
            start_cue: WINDOW,
            weight: F::ONE,
            lane_offsets: [F::ZERO; LANES],
            lanes: [0; LANES],
            hud_fade: F::ZERO,
            hud_stage: 0,
            hud_armed: 0,
            intro_clips: 0,
            intro: 0,
            drop_times: Vec::new(),
            call: 0,
            lights_on: F::ZERO,
            lights_off: WINDOW,
            warn_on: F(4.0),
            warn_off: F(4.1),
            countdown: F::ZERO,
            intro_seen: 0,
            intro_queued: 0,
            fresh: 0,
            seat_flags: [0; 2],
            first_start: 1,
            outros: Vec::new(),
        }
    }

    /// The loader's lane table: lane `k` at `k × 0.19 − 0.871` half widths, so the eight span the gate
    /// from −0.871 to +0.459 (not centred on it).
    pub fn lane_table() -> [F; LANES] {
        core::array::from_fn(|k| F::from(k as i32) * LANE_STEP - LANE_EDGE)
    }

    /// The activity's reset slot, from the moment it has reset its gates and lines: the start's
    /// timeline set up again, the start gate closed.
    ///
    /// In order: the cue back to 0.1; the start gate's [`flags::CLOSED`] set; a start call picked at
    /// random (never the same one twice running); the gate drop 1.5 s after it plus the clip's drop
    /// time, the lights at 0, the warning 1.5 s before the clip's drop time. If the track intro has not
    /// been seen, one intro is picked the same way and the whole start moves 6 s later. Then the race
    /// manager's counters go back to zero and [`Supercross::fresh`] is set.
    ///
    /// Two `rand()`s with an unseen intro, one without. (The original seeds the generator from the
    /// console's clock first if nothing has seeded it yet; a running game always has.)
    pub fn reset(&mut self, start_gate: &mut Gate, rng: &mut Rng) {
        self.start_cue = WINDOW;
        start_gate.flags |= flags::CLOSED;
        self.call = pick_other(rng, self.drop_times.len() as i32, self.call);
        let drop = self.drop_times[self.call as usize];
        self.start_delay = CALL_AFTER_LIGHTS + drop;
        self.lights_on = F::ZERO;
        self.lights_off = WINDOW;
        self.warn_on = drop - CALL_AFTER_LIGHTS;
        self.warn_off = WINDOW + self.warn_on;
        if self.intro_seen == 0 {
            self.play_intro(rng);
        }
        self.countdown = F::ZERO;
        self.hud_fade = F::ZERO;
        self.hud_stage = 0;
        self.hud_armed = 0;
        self.fresh = 1;
        self.seat_flags = [0; 2];
    }

    /// The track intro: one picked at random, never the last one, and the whole start 6 s later.
    fn play_intro(&mut self, rng: &mut Rng) {
        self.intro = pick_other(rng, self.intro_clips, self.intro);
        self.start_delay = self.start_delay + INTRO;
        self.lights_on = self.lights_on + INTRO;
        self.lights_off = WINDOW + self.lights_on;
        self.warn_on = self.warn_on + INTRO;
        self.warn_off = WINDOW + self.warn_on;
        self.intro_queued = 0;
    }

    /// The grid slot's lanes: card `i` in lane `i`, then — unless every rider is AI (the `AllAI` knob,
    /// off on retail) — `riders` passes of a bubble along the lanes, each neighbouring pair swapped on
    /// a coin toss (`unit < 0.5`). `riders × (riders − 1)` `rand()`s. With `AllAI` set there are none:
    /// the grid shows the race overlays instead, and skips the vehicles' and riders' resets too.
    pub fn shuffle_lanes(&mut self, riders: usize, all_ai: bool, rng: &mut Rng) {
        for (i, lane) in self.lanes.iter_mut().enumerate().take(riders) {
            *lane = i as i32;
        }
        if all_ai {
            return;
        }
        for _ in 0..riders {
            for j in 0..riders.saturating_sub(1) {
                if rng.unit() < F(0.5) {
                    self.lanes.swap(j, j + 1);
                }
            }
        }
    }

    /// Where the grid slot puts card `card` of `riders`, and the way it faces, before the ground snaps
    /// the point onto the track.
    ///
    /// The facing is the gate's direction laid flat (y zeroed, `w` kept) and made unit length. The
    /// riders' lanes are centred on the eight: the card's lane plus half of the lanes left over
    /// (rounded towards zero). The spot is 8 ft behind the gate's centre, then out along the flat
    /// across direction (the facing turned a quarter right) by the lane's offset times half the gate's
    /// width. With no start gate it is the track's start point, out by 4 ft per card index.
    pub fn grid_spot(&self, start: GridStart, card: i32, riders: i32) -> (Vf, Vf) {
        match start {
            GridStart::Gate { centre, normal, width } => {
                let facing = flat_unit(normal);
                let left_over = LANES as i32 - riders;
                let lane = self.lanes[card as usize] + left_over / 2;
                let out = F(0.5) * (self.lane_offsets[lane as usize] * read(width));
                let back = facing.merge(Dest::XYZ, facing.mul_q(GRID_BACK));
                let at = centre.merge(Dest::XYZ, centre.sub(back));
                (beside(at, facing, out), facing)
            }
            GridStart::Point { at, facing } => {
                let out = GRID_STEP_NO_GATE * F::from(card);
                let facing = flat_unit(facing);
                (beside(at, facing, out), facing)
            }
        }
    }

    /// The place a card holds on the grid, before anyone has crossed a line: its lane, counted from 1.
    pub fn starting_place(&self, card: i32) -> i32 {
        self.lanes[card as usize] + 1
    }
}

impl Default for Supercross {
    fn default() -> Supercross {
        Supercross::new()
    }
}

/// What the grid stands behind: the start gate (its centre, direction and width), or on a track with
/// none, the track's start point and its facing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum GridStart {
    Gate { centre: Vf, normal: Vf, width: F },
    Point { at: Vf, facing: Vf },
}

/// A clip picked at random from `count`, stepping past the one played last time (wrapping to 0).
fn pick_other(rng: &mut Rng, count: i32, last: i32) -> i32 {
    let i = rng.index(count);
    if i != last {
        return i;
    }
    if i + 1 < count { i + 1 } else { 0 }
}

/// A direction laid flat and made unit: y zeroed, then the VU0's normalise (`w` kept).
fn flat_unit(v: Vf) -> Vf {
    unit(Vf([v.x(), 0.0, v.z(), v.w()]))
}

/// `at` moved `out` along the flat right of `facing`: x by `facing.z × out`, z by `−facing.x × out`.
fn beside(at: Vf, facing: Vf, out: F) -> Vf {
    let x = F(at.x()) + F(facing.z()) * out;
    let z = F(at.z()) - F(facing.x()) * out;
    Vf([x.0, at.y(), z.0, at.w()])
}

// --- the start's timeline (S13f) -------------------------------------------------------------------

/// A rider's race interface (an actor of class `MXSupercrossInterface`) as the start's timeline drives
/// it: the body it may carry (`+0x68`; on sx01's image, the human rider's bike chassis) and the four
/// words it points at (`+0x08`, `+0x0c`, `+0x10`, `+0x14`). The drop writes the second and third
/// again (1, 0); what reads the words was not traced.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct StartItem {
    /// The body's axis freedoms ([`crate::chassis::Chassis::free`], `ang_free`), when it has a body.
    pub body: Option<Axes>,
    pub words: [i32; 4],
}

/// A body's freedom to move along each world axis and to turn about each of its own (`+0x2a0..`,
/// `+0x2ac..` of a chassis).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Axes {
    pub free: [i32; 3],
    pub ang_free: [i32; 3],
}

/// What one call of [`Supercross::start_timeline`] did beyond the activity and its items: each a cue
/// for the presentation, none read again by a tick.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct StartStep {
    /// The clock read zero: every item with a body was held for the start (the start hold: its bike
    /// may move only in height).
    pub armed: bool,
    /// The track intro was ended: the scene's intro cameras stop and the intro clip, if it still
    /// plays, fades out over 750 ms. The score manager's countdown has its interval accumulator set
    /// to 0, and its elapsed time to [`StartStep::elapsed`] when that is set.
    pub intro_ended: bool,
    /// Where the intro's end puts the countdown's elapsed time: 6 s when the intro had not been seen
    /// and the countdown was short of that (the start jumps to the end of the intro), 0 when it had
    /// been seen (the countdown starts over).
    pub elapsed: Option<F>,
    /// The lights window: the race overlays come on (one, or one per half of a split screen).
    pub overlays: bool,
    /// The start call window: the picked start call plays.
    pub call: bool,
    /// The warning window: every item's body was freed on every axis.
    pub warning: bool,
}

impl Supercross {
    /// **The start's timeline**, the activity's listener on the score manager's countdown: `time` is
    /// the countdown's elapsed time, and the manager calls this on the countdown's first tick and each
    /// time its interval accumulator reaches the interval (0.1 s) again. `intro_camera` is whether the
    /// scene's intro camera is the one showing. The countdown itself is the score manager's
    /// ([`Countdown`]): what the intro's end does to it comes back in the [`StartStep`].
    ///
    /// When the clock reads zero (or minus zero), each item with a body is held for the start: the
    /// body free to move only in height and to turn only about x and z, its words 0, 0, 1 and
    /// `intro_camera`. Then the first window the clock is in, of three, each from its start up to (not
    /// including) its end:
    ///
    /// - the lights, `lights_on..lights_off`: the race overlays show, and the intro is ended first if
    ///   it has not been ([`Supercross::intro_queued`] clear);
    /// - the start call, the same window 1.5 s later: the call plays and the cue reads −1;
    /// - the warning, `warn_on..warn_off`: each item with a body is freed on every axis, its first
    ///   word 0 and its second 1.
    ///
    /// No `rand()`.
    pub fn start_timeline(&mut self, time: F, items: &mut [StartItem], intro_camera: bool) -> StartStep {
        let mut step = StartStep::default();
        let t = read(time);
        if t == F::ZERO {
            step.armed = true;
            for item in items.iter_mut() {
                if let Some(body) = &mut item.body {
                    body.free = [0, 1, 0];
                    body.ang_free = [1, 0, 1];
                    item.words[..3].copy_from_slice(&[0, 0, 1]);
                    item.words[3] = intro_camera as i32;
                }
            }
        }
        let on = read(self.lights_on);
        if !(t < on) && t < read(self.lights_off) {
            if self.intro_queued == 0 {
                step.elapsed = self.end_intro(t, items);
                step.intro_ended = true;
            }
            step.overlays = true;
        } else if !(t < F(fpu::add(CALL_AFTER_LIGHTS.0, on.0)))
            && t < F(fpu::add(CALL_AFTER_LIGHTS.0, self.lights_off.0))
        {
            step.call = true;
            self.start_cue = -F::ONE;
        } else if !(t < read(self.warn_on)) && t < read(self.warn_off) {
            step.warning = true;
            for item in items.iter_mut() {
                if let Some(body) = &mut item.body {
                    body.free = [1; 3];
                    body.ang_free = [1; 3];
                    item.words[0] = 0;
                    item.words[1] = 1;
                }
            }
        }
        step
    }

    /// The intro's end, at the countdown's `elapsed`: the countdown's new elapsed time, if it moves
    /// (6 s when the intro had not been seen and it is short of that, 0 when it had been); the intro
    /// marked seen and ended; every item's fourth word 0, body or not.
    fn end_intro(&mut self, elapsed: F, items: &mut [StartItem]) -> Option<F> {
        let to = if self.intro_seen != 0 {
            Some(F::ZERO)
        } else if read(elapsed) < INTRO {
            Some(INTRO)
        } else {
            None
        };
        self.intro_seen = 1;
        self.intro_queued = 1;
        for item in items.iter_mut() {
            item.words[3] = 0;
        }
        to
    }
}

/// The start's countdown as the score manager runs it: how long it lasts (`+0xbc` of the manager)
/// and how long it has run (`+0xc4`). While it runs, the manager adds the tick's `dt` to `elapsed`
/// each tick until `elapsed` is no longer under `length`; that tick ends it and drops the gate
/// ([`Race::tick`]). On the way it calls its listener, the race's activity
/// ([`Supercross::start_timeline`]), every `interval` seconds (S304).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Countdown {
    pub length: F,
    pub elapsed: F,
    /// Still counting (the manager's `0x80` flag); cleared by the tick that drops the gate.
    pub running: bool,
    /// How often the listener is called (`+0xc0`): 0.1 s from the race's reset. At zero or below it
    /// is never called.
    pub interval: F,
    /// The listener's accumulator (`+0xc8`): zero from the countdown's start, so the first tick calls
    /// it; a call when it has reached `interval` takes `interval` off it, and every tick with a
    /// listener adds `dt`. The intro's end zeroes it.
    pub acc: F,
}

impl Countdown {
    /// The listener's turn this tick (with an interval above zero), ahead of the countdown's own end
    /// test: whether it is called —
    /// on the first tick (the accumulator reads zero) or once the accumulator has reached the
    /// interval, which is then taken off it. The caller makes the call, then [`Countdown::heard`].
    fn listen(&mut self) -> bool {
        let (interval, acc) = (read(self.interval), read(self.acc));
        if !(interval <= acc || acc == F::ZERO) {
            return false;
        }
        if interval <= acc {
            self.acc = F(fpu::sub(self.acc.0, self.interval.0));
        }
        true
    }

    /// After the listener's call (`step`, when it was called): the intro's end moves the elapsed time
    /// and zeroes the accumulator; then the tick's `dt` goes on the accumulator.
    fn heard(&mut self, step: Option<&StartStep>, dt: F) {
        if let Some(step) = step
            && step.intro_ended
        {
            if let Some(e) = step.elapsed {
                self.elapsed = e;
            }
            self.acc = F::ZERO;
        }
        self.acc = F(fpu::add(self.acc.0, dt.0));
    }
}

/// A race's start (S13b): the race manager's tick as far as a tick reads it — its two clocks, the
/// start gate's watch over every rider while it is closed, and the countdown that opens it.
#[derive(Clone, Debug, PartialEq)]
pub struct Race {
    /// The start gate. [`flags::CLOSED`] until the drop.
    pub gate: Gate,
    /// Where each rider's score card last saw it, in player order: the watch's memory.
    pub cards: Vec<Seen>,
    /// The music's clock (`+0x4c0`): counted down while above zero, and the track starts when it runs
    /// out. The drop sets it to one second.
    pub music_in: F,
    /// The music clock is held: the track is still loading, or the race is paused. The front end's to
    /// say; a tick only reads it.
    pub music_held: bool,
    /// The clutch tip's clock (`+0x410`): counted down while above zero, and the "preload and clutch"
    /// tip shows when it runs out.
    pub tip_in: F,
    /// The length of the race's lesson stage, when it has one (`+0x470` names it, its `+0x24` is the
    /// length): with the tip clock at zero and not yet armed, it arms it to show the tip 2.05 s before
    /// the stage's end, but never sooner than a thousandth of a second from now.
    pub stage: Option<F>,
    /// The tip clock has been armed from the stage (`+0x474`); it is armed once.
    pub tip_armed: bool,
    /// The "preload and clutch" popup the tip puts up has a word to show (S334): some player's
    /// card was not first and never used the preload, or the clutch (the popup's `+0xb4`/`+0xb8`,
    /// from [`Supercross::race_end`]'s tips). The front end's to say; it picks how long the menu
    /// takes to fade in over the race ([`OUTRO_FADE`]).
    pub tip_words: bool,
    /// The menu's fade-in over the race, from the tip on (S334): the seconds it has run. Once it
    /// has run its length the race is ticked no more ([`Race::outro_up`]). `None` before the tip.
    pub outro: Option<F>,
    pub countdown: Countdown,
    /// The race's activity, the countdown's listener (S304): while the countdown runs, its start
    /// timeline is called at the countdown's cadence ([`Countdown::interval`]). `None` — no listener —
    /// and the countdown only counts.
    pub activity: Option<Supercross>,
    /// The word the drop draws for the scene (its `+0xf0`), eight to thirteen seconds.
    pub scene_clock: F,
    /// The score manager's clock (its `+0xf8`, S386): zero from the race's reset, and `dt` on it
    /// every tick the manager runs after the drop's own tick, through the race's end, until the
    /// tip's popup has faded in ([`Race::outro_up`]). The results' stats commit reads it as the time
    /// played and raced.
    pub clock: F,
    /// The race's draws: the watch's two per rider caught and the drop's one. The Sim's one
    /// generator in a race: its AI riders draw on it after this tick (S333, `Sim::think`).
    pub rng: Rng,
    /// The race's laps (P313), on a race read off its track's file: `None` — a start alone, as S13b
    /// ported it — and the tick does nothing after the drop.
    pub laps: Option<Box<Laps>>,
    /// A supercross stadium's camera flashes (the activity's `+0x414`, S321), on a race on a track
    /// whose name holds `sx`: ticked last, on [`Race::rng`]. `None` — every other race — and the tick
    /// draws what it did.
    pub flashes: Option<Box<crate::camera_flash::CameraFlashes>>,
    /// The drop gate's sink (P313c), on a race on a track whose `[DropGate]` sets `MoveGateDown`:
    /// ticked after the race manager, off [`Race::laps`]'s cards ([`crate::Sim`]'s race frame, which
    /// stands its collision pieces). `None` — every other race.
    pub sink: Option<Box<crate::drop_gate::Sink>>,
    /// The bale raiser (V134), on a race on a track whose `.toy` has `[Funnel_Up]` and
    /// `[Funnel_Down]` and whose props hold their groups: ticked after the sink, off
    /// [`Race::laps`]'s cards ([`crate::Sim`]'s race frame); what it moves is placed on the props
    /// before their step. `None` — every other race.
    pub raiser: Option<Box<crate::prop_raise::Raiser>>,
    /// P350: riders the race's Sim does not hold — a split-screen seat's, each seat its own Sim —
    /// told after the Sim's players, in their order, by whoever holds them before the Sim's step.
    /// Empty — every ride but a race over several seats — and the tick is what it was. Not walked
    /// and not on the wire: worked out afresh before each step.
    pub guests: Vec<CardFeed>,
    /// P350: what the last tick did to [`Race::guests`] that their holder must do to their bikes:
    /// the caught by guest (from 0), the start's step and the drop. Left for the holder to take.
    pub guests_did: Frame,
}

/// What one [`Race::tick`] did that is not in the race itself.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Frame {
    /// The music clock ran out: the track starts.
    pub music: bool,
    /// The tip clock ran out: the "preload and clutch" tip shows.
    pub tip: bool,
    /// The riders the closed gate caught, by player, in the order it caught them (the cards' list
    /// order): each is to be
    /// [`push`]ed and given the penalty on its score card.
    pub caught: Vec<(usize, Caught)>,
    /// The countdown ended and the gate dropped: every rider is to be [`release`]d.
    pub dropped: bool,
    /// The start's timeline was called this tick, and what it did ([`Supercross::start_timeline`]):
    /// every rider's chassis is to take its [`StartStep::apply`], after the caught riders' pushes and
    /// before the drop's release.
    pub start: Option<StartStep>,
    /// What the race's laps told, on a tick after the drop.
    pub laps: LapsFrame,
}

impl Race {
    /// A race waiting at its start: the gate closed, every rider's card seeing it where it stands
    /// (`riders`, as [`Race::tick`] takes them), and a countdown of `length` seconds to run.
    pub fn new(mut gate: Gate, riders: &[(Vf, Vf)], length: F, rng: Rng) -> Race {
        gate.flags |= flags::CLOSED;
        Race {
            gate,
            cards: riders.iter().map(|&(at, _)| Seen { now: at, last: at }).collect(),
            music_in: F::ZERO,
            music_held: false,
            tip_in: F::ZERO,
            stage: None,
            tip_armed: false,
            tip_words: false,
            outro: None,
            countdown: Countdown { length, elapsed: F::ZERO, running: true, interval: WINDOW, acc: F::ZERO },
            activity: None,
            scene_clock: F::ZERO,
            clock: F::ZERO,
            rng,
            laps: None,
            flashes: None,
            sink: None,
            raiser: None,
            guests: Vec::new(),
            guests_did: Frame::default(),
        }
    }

    /// **The race manager's tick**, after the riders' (S291): each rider in `riders` is its bike's word to
    /// its card ([`CardFeed`]: where it is and which way it faces, its transform's translation and
    /// forward row, and the rest), in player order.
    ///
    /// In the original's order: the music clock, which only runs while above zero and not held, and
    /// starts the track on the tick it reaches zero or below (then reads zero); the gate's watch over
    /// every card while the gate is closed ([`Gate::watch`]); the tip clock, which runs the same way
    /// — or, at zero, is armed once from the lesson stage; and then the score manager's countdown,
    /// whose last tick drops the gate ([`Race::drop`]). The watch runs before the drop, so a rider
    /// through the gate on the drop's own tick is still caught. Then, on a race with laps, the drop
    /// starts them and every later tick runs them ([`Laps`]). Last, the stadium's camera flashes, a
    /// child the score manager's tick walks at its end ([`crate::camera_flash::CameraFlashes::tick`]),
    /// drawing their picks on [`Race::rng`].
    ///
    /// The tip puts the "preload and clutch" popup up, fading in over the race (S334): the fade runs
    /// on from that tick, `dt` a tick after the race's work, and once it has run its length
    /// ([`OUTRO_FADE`]) the race is ticked no more — no clocks, no laps and no flashes — and the tick
    /// does nothing ([`Race::outro_up`]).
    pub fn tick(&mut self, dt: F, riders: &[CardFeed]) -> Frame {
        let mut frame = Frame::default();
        if self.outro_up() {
            return frame;
        }
        let started = !self.countdown.running;
        if !(read(self.music_in) <= F::ZERO) && !self.music_held {
            self.music_in = F(fpu::sub(self.music_in.0, dt.0));
            if self.music_in <= F::ZERO {
                frame.music = true;
                self.music_in = F::ZERO;
            }
        }
        // A rider who joined since the start is seen where it stands first.
        for f in &riders[self.cards.len().min(riders.len())..] {
            self.cards.push(Seen { now: f.at, last: f.at });
        }
        if self.gate.flags & flags::CLOSED != 0 {
            // The watch walks the score cards' list, so several riders caught in one tick draw in its
            // order (S291's live sx01 start, its list relinked out of player order): with laps the
            // list is theirs, and without, the cards were made in player order.
            let mut order: Vec<usize> = match &self.laps {
                Some(laps) => laps.cards.iter().map(|e| e.player).filter(|&i| i < riders.len()).collect(),
                None => Vec::new(),
            };
            // A rider with no card in the laps' list yet is watched after it, in player order.
            order.extend((0..riders.len()).filter(|i| !order.contains(i)).collect::<Vec<_>>());
            for i in order {
                let f = &riders[i];
                if let Some(hit) = self.gate.watch(&mut self.cards[i], f.at, f.look, &mut self.rng) {
                    frame.caught.push((i, hit));
                }
            }
        }
        if !(read(self.tip_in) <= F::ZERO) {
            self.tip_in = F(fpu::sub(self.tip_in.0, dt.0));
            if self.tip_in <= F::ZERO {
                frame.tip = true;
                self.tip_in = F::ZERO;
                self.outro = Some(F::ZERO);
            }
        } else if let Some(length) = self.stage
            && !self.tip_armed
            && read(length) != F::ZERO
        {
            self.tip_armed = true;
            let lead = F(fpu::sub(fpu::sub(length.0, 0.75), 1.3));
            self.tip_in = F(0.001).max(lead);
        }
        let c = &mut self.countdown;
        if c.running {
            if let Some(activity) = &mut self.activity {
                if F::ZERO < read(c.interval) {
                    if c.listen() {
                        // The items' bodies are the riders' chassis, which the caller holds: the
                        // step says what was done to them. No intro camera in the port.
                        frame.start = Some(activity.start_timeline(c.elapsed, &mut [], false));
                    }
                    c.heard(frame.start.as_ref(), dt);
                }
            }
            if !(read(c.elapsed) < read(c.length)) {
                c.running = false;
                self.drop();
                frame.dropped = true;
            }
            let c = &mut self.countdown;
            c.elapsed = F(fpu::add(c.elapsed.0, dt.0));
        }
        if let Some(laps) = &mut self.laps {
            if started {
                frame.laps = laps.tick(dt, riders, &mut self.rng);
            } else if frame.dropped {
                laps.start();
            }
        }
        // S480: the activity hears the race's Over from inside the laps' tick.
        if frame.laps.finish.iter().any(|n| matches!(n, FinishNotice::Over { .. })) {
            self.race_end();
        }
        // The manager's clock, last of its running ticks, before its children (S386).
        if started {
            self.clock = F(fpu::add(self.clock.0, dt.0));
        }
        if let Some(flashes) = &mut self.flashes {
            flashes.tick(dt, &mut self.rng);
        }
        // The menu's fader: it runs while short of its length.
        if !self.outro_up()
            && let Some(run) = &mut self.outro
        {
            *run = F(fpu::add(run.0, dt.0));
        }
        frame
    }

    /// **The race's end in play** (S480): the activity's answer to the Over
    /// ([`Supercross::race_end`], a single race of the laps' length) on the laps' cards in list
    /// order, a card with [`card_flags::PLAYER`] a player's — its seat its rank among the players'
    /// cards in player order, its words its tracker's preloads and clutches. The tips set
    /// [`Race::tip_words`] ([`tip_words`]). The outro scene it cues is the race's stage, whose length
    /// arms the tip clock on the next tick; a scene with nothing to play arms it at once, 7 s away.
    /// Nothing without an activity or laps.
    fn race_end(&mut self) {
        let (Some(activity), Some(laps)) = (&mut self.activity, &self.laps) else { return };
        let player = |e: &Entry| e.card.lap.flags & card_flags::PLAYER != 0;
        let cards: Vec<(i32, Option<EndSeat>)> = laps
            .cards
            .iter()
            .map(|e| {
                let seat = player(e).then(|| EndSeat {
                    seat: laps.cards.iter().filter(|o| player(o) && o.player < e.player).count() as i32,
                    preloads: e.stats.preloads as u32,
                    clutches: e.stats.clutches as u32,
                });
                (e.card.lap.place, seat)
            })
            .collect();
        let event = ResultEvent { activity: 2, laps: laps.rules.lap.laps.clamp(0, 255) as u8, ..ResultEvent::default() };
        let end = activity.race_end(&cards, &event, false);
        self.tip_words = tip_words(&end.tips);
        let Some(cue) = end.cue else { return };
        match activity.outro_length(cue) {
            Some(length) => self.stage = Some(length),
            None => {
                activity.cue_ended();
                self.tip_armed = true;
                self.tip_in = OUTRO_WAIT;
            }
        }
    }

    /// How long the tip's popup takes to fade in over the race: a quarter of a second when it has a
    /// word to show ([`Race::tip_words`]), three quarters otherwise (the menu's 250 and 750 ms).
    pub fn outro_fade(&self) -> F {
        if self.tip_words { OUTRO_FADE[0] } else { OUTRO_FADE[1] }
    }

    /// The tip's popup has faded in over the race (S334): the race is ticked no more. The fader's
    /// share of its length, `min(run / length, 1)`, has reached one.
    pub fn outro_up(&self) -> bool {
        let Some(run) = self.outro else { return false };
        !(F(fpu::min(fpu::div(run.0, self.outro_fade().0), 1.0)) < F::ONE)
    }

    /// **The drop**, the countdown's end: the music clock set to a second, the gate opened, and the
    /// scene's word drawn, `8 + 5 × unit`. The riders are released by whoever holds them
    /// ([`release`]).
    pub fn drop(&mut self) {
        self.music_in = F::ONE;
        self.gate.flags &= !flags::CLOSED;
        self.scene_clock = F(8.0) + F(5.0) * self.rng.unit();
    }
}

/// How long the menu takes to fade in over the race when the tip puts its popup up (S334), in
/// seconds: with a word to show, and without (the menu's 250 and 750 ms over 1000).
pub const OUTRO_FADE: [F; 2] = [F(0.25), F(0.75)];

/// A caught rider's bike thrown back: the bike's message for it stops the chassis dead
/// ([`crate::chassis::stop`]) and then makes the push its velocity, `w` and all. The bike is not
/// moved; it rolls back from where it is.
pub fn push(ch: &mut crate::chassis::Chassis, push: Vf) {
    crate::chassis::stop(ch);
    ch.vel = push;
}

/// **The start hold** (S290): a rider's bike as the start's timeline arms it when the countdown reads
/// zero ([`Supercross::start_timeline`], [`StartStep::armed`]) — free to move only in height and to
/// turn only about its own x and z, the writes the timeline makes on each item's body. On sx01 that
/// body is the human's bike chassis. The turn freedoms do not last: the bike's ground step sets them
/// again every frame ([`crate::chassis::set_flags`], 1, 1 and "no wheel down"), so a held bike
/// standing on the ground reads 1, 1, 0. The warning window, or failing that the drop, lets it go
/// ([`release`]).
pub fn hold(ch: &mut crate::chassis::Chassis) {
    ch.free = [0, 1, 0];
    ch.ang_free = [1, 0, 1];
}

impl StartStep {
    /// What this call of the timeline did to every item's body, done to a rider's chassis: held
    /// ([`hold`]) when the clock read zero, then freed on every axis ([`release`]) in the warning
    /// window. A step with neither leaves the chassis alone.
    pub fn apply(&self, ch: &mut crate::chassis::Chassis) {
        if self.armed {
            hold(ch);
        }
        if self.warning {
            release(ch);
        }
    }
}

/// A rider's bike let go at the drop, the message every card's bike gets after the gate opens: the
/// chassis may move along and turn about every axis again. (A computer rider's also redraws its
/// start; the port's riders are all players.)
pub fn release(ch: &mut crate::chassis::Chassis) {
    ch.free = [1; 3];
    ch.ang_free = [1; 3];
}

// --- the lap line (S13c) ---------------------------------------------------------------------------

/// A score card's flag bits (its `+8` doubleword) as the lap line reads them.
pub mod card_flags {
    /// The card is done: its race is over, by the line or by its time running out.
    pub const OUT: u64 = 0x01;
    /// The card takes part in the race; the race kind's handler skips a card without it. A ghost race
    /// sets it on the ghost's card once the ghost has a lap to show.
    pub const TAKING_PART: u64 = 0x02;
    /// A player's card (by its uses: a ghost race measures its gap to the ghost, and its finish starts
    /// the race's finish countdown). What sets it was not traced.
    pub const PLAYER: u64 = 0x04;
    /// The card takes no line test: [`super::LapRules::line`] answers yes without looking (what sets
    /// it was not traced).
    pub const NO_LINE: u64 = 0x10;
    /// Cleared by every lap a fast-lap attack counts (what it means there was not traced).
    pub const FAST_LAP: u64 = 0x100;
    /// A fast-lap attack runs the card's attack clock (what sets it was not traced).
    pub const ATTACK_CLOCK: u64 = 0x200;
    /// The card's time limit ran out ([`super::LapRules::time_limit`]); it is out of the race like
    /// [`OUT`].
    pub const TIMED_OUT: u64 = 0x4000;
    /// Counts as a player's card for the finish, like [`PLAYER`] (what sets it was not traced).
    pub const PLAYER_TOO: u64 = 0x8000;
    /// The rider is behind the line it starts from: its first crossing starts the race and counts no
    /// lap.
    pub const BEHIND_LINE: u64 = 0x1_0000;
    /// This lap cannot be the best lap; every crossing that passes the line clears it.
    pub const NO_BEST: u64 = 0x2_0000;
    /// The card's time limit is held: it does not run down.
    pub const CLOCK_HELD: u64 = 0x4_0000;
    /// A player's card that does not keep the race open (what sets it was not traced).
    pub const STANDS_ASIDE: u64 = 0x40_0000;
}

/// The score manager's flag bits (its `+0x5c` word) as the lap line reads and writes them.
pub mod race_flags {
    /// The race is over: no player's card is still racing, or the finish countdown ran out.
    pub const OVER: u32 = 0x02;
    /// A player's card is done: the finish countdown runs.
    pub const PLAYER_DONE: u32 = 0x04;
    /// A card has finished by the line.
    pub const FINISHED: u32 = 0x10;
    /// Every counted lap is kept in the card's list of lap records.
    pub const KEEP_LAPS: u32 = 0x400;
    /// No rider the race waits for is still racing (set by the handler; S293).
    pub const ALL_OUT: u32 = 0x02;
    /// A rider the race waits for has finished by the line (S293).
    pub const PLAYER_OUT: u32 = 0x04;
    /// The race's end has been told: the finishers' times are drawn apart once.
    pub const OVER_TOLD: u32 = 0x2000;
    /// The cards are ranked every tick.
    pub const RANKED: u32 = 0x4000;
    /// The race handler tests each card against the checkpoint list ([`super::LineLists::checkpoints`]).
    pub const CHECKPOINTS: u32 = 0x40;
    /// The zone list is live: the handlers ask [`super::zone_crossings`] of every rider's step (S292),
    /// and the race handler tests each card against it ([`super::LineLists::others`], S294a).
    pub const ZONES: u32 = 0x200;
    /// Each card's off-track warning runs ([`super::RaceRules::off_warning`], S302).
    pub const OFF_WARNINGS: u32 = 0x800;
    /// Each card's wrong-way warning runs ([`super::RaceRules::wrong_way`], S302).
    pub const WRONG_WAY_WARNINGS: u32 = 0x1000;
    /// Cleared by every card's jump watch once a landing has settled ([`super::RaceRules::jumps`]).
    /// The watch's own card bit, [`super::race_card_flags::JUMP_TO_JUDGE`], is never cleared there: the
    /// original clears this manager bit in its place.
    pub const JUMP_JUDGED: u32 = 0x10_0000;
}

/// The score manager's race kind (its `+0x60`). Not the event's activity type: a live sx01 single race
/// (activity type 2) holds 1 and a practice (activity type 1) holds 2 (C31).
pub mod race_kind {
    /// A race that ends at its laps: the lap line finishes each card on its last lap.
    pub const RACE: i32 = 1;
    /// Laps with no end: the lap line never finishes a card, and the race is never over by itself.
    pub const PRACTICE: i32 = 2;
    /// A ghost race: every lap starts the rider's run over, and the card's owner carries the ghost's
    /// card.
    pub const GHOST_RACE: i32 = 3;
    pub const FAST_LAP: i32 = 4;
}

/// A place on the track's path, as the track's path queries hand it back (three words: two that pick
/// the stretch of path, raw, and the distance along it).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Spot {
    pub path: u32,
    pub piece: u32,
    pub along: F,
}

/// One kept lap (a 0x18-byte record on the card's list, newest first).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LapRecord {
    /// The lap's time and the race clock at its start (raw copies of the card's).
    pub time: F,
    pub start: F,
    /// A copy of the card's `+0x108` word (not identified).
    pub word: u32,
    /// Which lap this was: the card's lap count once it was counted.
    pub lap: i32,
    /// The card's place when it crossed.
    pub place: i32,
}

/// A score card's laps, as the race's line tests keep them. The offsets are the card's.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LapCard {
    /// [`card_flags`].
    pub flags: u64,
    /// The path distance to the line from [`LapCard::kept_spot`] (`+0x10`) and from
    /// [`LapCard::spot`] (`+0x14`).
    pub to_line_kept: F,
    pub to_line: F,
    /// How far into the race the rider is, along the path (`+0x1c`).
    pub progress: F,
    /// The path length of the laps already behind it (`+0x24`) and of this one (`+0x28`).
    pub laps_length: F,
    pub lap_length: F,
    /// The card's place (`+0x2c`).
    pub place: i32,
    /// Laps counted (`+0x30`), and in a ghost race the runs started (`+0x34`).
    pub laps: i32,
    pub runs: i32,
    /// Whether the rider is on the track, by the path (`+0x40`; 0 off).
    pub on_track: i32,
    /// The last lap's time (`+0x48`), the race clock at this lap's start (`+0x4c`), the best lap
    /// (`+0x50`, 0 for none yet) and which lap it was (`+0x54`, counted from 0).
    pub lap_time: F,
    pub lap_start: F,
    pub best_lap: F,
    pub best_lap_no: i32,
    /// Where the card saw its rider, now and the tick before (`+0x60`, `+0x70`).
    pub seen: Seen,
    /// Where on the path the rider is (`+0x88`), and the spot the path tests keep (`+0x94`).
    pub spot: Spot,
    pub kept_spot: Spot,
    /// The race clock (`+0xb4`) and the lap's own clock (`+0xb8`).
    pub race_time: F,
    pub lap_clock: F,
    /// How far behind the leader the card is, in seconds (`+0xbc`): the leader's own is less the
    /// second card's.
    pub gap: F,
    /// How long the rider has been off the track (`+0xc0`).
    pub off_track: F,
    /// What is left of the card's time limit (`+0xc4`; 0 for none).
    pub time_left: F,
    /// A fast-lap attack's clock (`+0x168`).
    pub attack_clock: F,
    /// `+0x108`, copied into each lap record.
    pub record_word: u32,
    /// One word per line on the track (`+0xe4`, the manager's line count long), cleared by every
    /// counted lap. Empty: the card has none.
    pub lines_passed: Vec<u32>,
    /// The kept laps (`+0x1bc`), newest first.
    pub records: Vec<LapRecord>,
    /// The gate race's next gate to pass, an index into its chain of gates (`+0x80`; `None` for none),
    /// the gates passed this lap (`+0x84`) and in the whole run (`+0x38`). Only
    /// [`LapRules::gate_line`] reads them, and the AI drivers the gate through [`Laps`]' checkpoint
    /// list, which is the same chain ([`ListGate`]).
    pub gate: Option<usize>,
    pub gates_this_lap: i32,
    pub gates_passed: i32,
}

/// The track as the lap line reads it: the line, the spot on the path where it stands, and the
/// path's length round one lap.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Course {
    pub line: Gate,
    pub line_spot: Spot,
    pub lap_length: F,
}

/// The score manager's words the lap line reads and writes.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LapRules {
    /// [`race_flags`] (`+0x5c`).
    pub flags: u32,
    /// [`race_kind`] (`+0x60`).
    pub kind: i32,
    /// The laps a race runs (`+0x94`).
    pub laps: i32,
    /// The runs a ghost race needs before its ghost counts (`+0xf0`).
    pub ghost_runs: i32,
    /// How many lap records there are in all (`+0x4c`), and how many are still free (the pool at
    /// `+0x58`).
    pub record_limit: i32,
    pub free_records: u32,
    /// The finish countdown: how long it runs once a player is done (`+0x9c`, 30 s on sx01; 0 none)
    /// and how far it has run (`+0x98`).
    pub finish_wait: F,
    pub finish_clock: F,
    /// Whether the cards' time limits run (`+0xa0` above 0).
    pub time_limit: F,
}

/// What the lap line tells the card's listeners, in the order it tells them. The race's presentation
/// (the lap board, the flags, the announcer) hangs off these; the line's own work is in the card.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineNotice {
    /// The rider went past the line beside it.
    Beside,
    /// The rider went through the line.
    Through,
    /// A ghost race's first crossing, from behind the line.
    Started,
    /// The lap just counted is the card's best.
    BestLap,
    /// The card has run its laps.
    Finished,
    /// A ghost race's run starts over; the ghost's card is handed over with it.
    RunOver,
    /// The run just over is the ghost's best.
    GhostBest,
    /// The ghost has run enough to race against.
    GhostReady,
    /// A lap was counted.
    Lap,
    /// The rider went through the gate race's next gate ([`LapRules::gate_line`] only).
    Gate,
}

/// A real-valued word compared as the FPU reads it.
fn is_zero(x: F) -> bool {
    read(x) == F::ZERO
}

impl LapRules {
    /// The score card's lap line, once a tick for a card the race kind's handler finds near it: did
    /// the rider's step from `card.seen.now` back to `card.seen.last` pass `course.line`, and what
    /// that counts. True when the step went through the line (or the card takes no line test, or the
    /// lap could not be counted because the clock ran backwards: false then); the handler moves the
    /// card's spot onto the line on true.
    ///
    /// A step beside the line only tells the listeners. Through it, a card [`card_flags::BEHIND_LINE`]
    /// starts its race; otherwise a lap is counted: its time is the race clock less the lap's start
    /// (a negative time is held at 0 and counts nothing more), a best lap if the card has none or it
    /// is quicker (and the lap is not [`card_flags::NO_BEST`]), the lap's start moved to now, a lap
    /// record kept if the race keeps them, and — in a race that ends at the line — the card
    /// [`card_flags::OUT`] once it has its laps. A ghost race instead starts the rider's run over and
    /// hands its time to the ghost's card (`ghost`, the card's owner's). The card's line words are
    /// cleared and [`card_flags::NO_BEST`] with them.
    pub fn line(&mut self, card: &mut LapCard, ghost: Option<&mut LapCard>, course: &Course) -> (bool, Vec<LineNotice>) {
        let mut said = Vec::new();
        if card.flags & card_flags::NO_LINE != 0 {
            return (true, said);
        }
        match course.line.crossed(card.seen.now, card.seen.last) {
            Crossing::Through => {}
            Crossing::Beside => {
                said.push(LineNotice::Beside);
                return (false, said);
            }
            _ => return (false, said),
        }
        if card.flags & card_flags::BEHIND_LINE != 0 {
            card.flags &= !card_flags::BEHIND_LINE;
            if self.kind == race_kind::GHOST_RACE {
                said.push(LineNotice::Started);
            }
            card.flags &= !card_flags::NO_BEST;
            return (true, said);
        }
        said.push(LineNotice::Through);
        card.laps = card.laps.wrapping_add(1);
        card.lap_clock = F::ZERO;
        let time = F(fpu::sub(card.race_time.0, card.lap_start.0));
        card.lap_time = time;
        if time < F::ZERO {
            card.lap_time = F::ZERO;
            return (false, said);
        }
        if card.flags & card_flags::NO_BEST == 0 && (is_zero(card.best_lap) || time < read(card.best_lap)) {
            card.best_lap = time;
            card.best_lap_no = if self.kind == race_kind::GHOST_RACE { card.runs } else { card.laps.wrapping_sub(1) };
            said.push(LineNotice::BestLap);
        }
        card.lap_start = card.race_time;
        if self.flags & race_flags::KEEP_LAPS != 0 {
            self.keep_lap(card);
        }
        if self.kind != race_kind::GHOST_RACE && self.kind != race_kind::PRACTICE && self.laps <= card.laps {
            card.flags |= card_flags::OUT;
            self.flags |= race_flags::FINISHED;
            said.push(LineNotice::Finished);
        }
        if self.kind == race_kind::GHOST_RACE {
            if let Some(g) = ghost {
                self.run_over(card, g, course, &mut said);
            }
        } else if self.kind == race_kind::FAST_LAP {
            card.flags &= !card_flags::FAST_LAP;
        }
        card.lines_passed.fill(0);
        said.push(LineNotice::Lap);
        card.flags &= !card_flags::NO_BEST;
        (true, said)
    }

    /// A counted lap kept on the card's list: a free record while the lap is under the pool's size,
    /// else the card's oldest one taken back. (Past the pool with no records of its own the original
    /// writes the record through a stale register; no race reaches it, and the port keeps nothing.)
    fn keep_lap(&mut self, card: &mut LapCard) {
        let lap = if self.kind == race_kind::GHOST_RACE { card.runs.wrapping_add(1) } else { card.laps };
        let had = if lap < self.record_limit {
            if self.free_records == 0 {
                return;
            }
            self.free_records -= 1;
            true
        } else {
            card.records.pop().is_some()
        };
        if had {
            let r = LapRecord {
                time: card.lap_time,
                start: card.lap_start,
                word: card.record_word,
                lap,
                place: card.place,
            };
            card.records.insert(0, r);
        }
    }

    /// A ghost race's lap: the rider's run starts over, the ghost's card takes its best time, and is
    /// set back on the line ready to go round with it.
    fn run_over(&mut self, card: &mut LapCard, g: &mut LapCard, course: &Course, said: &mut Vec<LineNotice>) {
        card.lap_clock = F::ZERO;
        card.lap_start = F::ZERO;
        card.race_time = F::ZERO;
        card.progress = F::ZERO;
        card.laps_length = F::ZERO;
        card.laps = 0;
        card.runs = card.runs.wrapping_add(1);
        said.push(LineNotice::RunOver);
        let best = read(card.best_lap);
        if (best < read(g.best_lap) || is_zero(g.best_lap)) && !is_zero(card.best_lap) {
            g.best_lap = card.best_lap;
            said.push(LineNotice::GhostBest);
        }
        g.lap_time = F::ZERO;
        g.lap_clock = F::ZERO;
        g.lap_start = F::ZERO;
        g.race_time = F::ZERO;
        g.progress = F::ZERO;
        g.laps_length = F::ZERO;
        g.lap_length = course.lap_length;
        g.laps = 0;
        g.kept_spot = Spot { along: F(fpu::add(course.line_spot.along.0, LINE_NUDGE.0)), ..course.line_spot };
        g.spot = g.kept_spot;
        g.to_line = course.lap_length;
        g.on_track = 1;
        if card.runs >= self.ghost_runs && !is_zero(g.best_lap) {
            g.flags |= card_flags::TAKING_PART;
            said.push(LineNotice::GhostReady);
        }
    }
}

/// How far past the line's own spot a card set back on the line is put, so that it stands beyond it.
const LINE_NUDGE: F = F(1e-5);

// --- the gate race's line and the zones (S292) ------------------------------------------------------

impl LapRules {
    /// The gate race's line (the score manager's machine-race handler, and four activities of their
    /// own, call it once a tick per card): the course is a chain of gates, `gates` in order, and the
    /// card waits at [`LapCard::gate`]. True unless the card waits at no gate, or the lap could not be
    /// counted because the clock ran backwards.
    ///
    /// Through the gate, the path length of the laps behind the card grows by the straight distance
    /// from that gate to the next one (to the first one from the last), and the card waits at the
    /// next. Through the last gate a lap is counted much as [`LapRules::line`] counts one — its time,
    /// a best lap when it is quicker or the card has none (zero or less), the lap's start, a lap
    /// record — but no flag holds the lap back, and a ghost race starts the run over from the first
    /// gate with the lap's length behind it (see [`LapRules::gate_run_over`]). Through any other gate,
    /// a fast-lap attack clears [`card_flags::FAST_LAP`]. Beside the gate only tells the listeners.
    /// Whatever the step did (but a backwards clock), in a race that ends at the line a card with its
    /// laps is [`card_flags::OUT`] again, and the listeners hear it again, every call.
    pub fn gate_line(&mut self, card: &mut LapCard, ghost: Option<&mut LapCard>, gates: &[Gate]) -> (bool, Vec<LineNotice>) {
        let mut said = Vec::new();
        let Some(at) = card.gate else { return (false, said) };
        // The race clock is read before anything is told.
        let race_time = card.race_time;
        match gates[at].crossed(card.seen.now, card.seen.last) {
            Crossing::Through => {
                said.push(LineNotice::Through);
                let next = (at + 1 < gates.len()).then_some(at + 1);
                let to = gates[next.unwrap_or(0)].centre.sub(gates[at].centre);
                card.laps_length = F(fpu::add(card.laps_length.0, fpu::sqrt(dot3(to, to).0)));
                card.gate = next;
                card.gates_this_lap = card.gates_this_lap.wrapping_add(1);
                card.gates_passed = card.gates_passed.wrapping_add(1);
                said.push(LineNotice::Gate);
                if next.is_none() {
                    card.gate = Some(0);
                    card.gates_this_lap = 0;
                    card.laps = card.laps.wrapping_add(1);
                    card.lap_clock = F::ZERO;
                    let time = F(fpu::sub(race_time.0, card.lap_start.0));
                    card.lap_time = time;
                    if time < F::ZERO {
                        card.lap_time = F::ZERO;
                        return (false, said);
                    }
                    if time < read(card.best_lap) || read(card.best_lap) <= F::ZERO {
                        card.best_lap = time;
                        card.best_lap_no =
                            if self.kind == race_kind::GHOST_RACE { card.runs } else { card.laps.wrapping_sub(1) };
                        said.push(LineNotice::BestLap);
                    }
                    card.lap_start = race_time;
                    if self.flags & race_flags::KEEP_LAPS != 0 {
                        self.keep_lap(card);
                    }
                    if self.kind == race_kind::GHOST_RACE {
                        if let Some(g) = ghost {
                            self.gate_run_over(card, g, &mut said);
                        }
                    }
                    said.push(LineNotice::Lap);
                } else if self.kind == race_kind::FAST_LAP {
                    card.flags &= !card_flags::FAST_LAP;
                }
            }
            Crossing::Beside => said.push(LineNotice::Beside),
            _ => {}
        }
        if self.kind != race_kind::PRACTICE && self.kind != race_kind::GHOST_RACE && self.laps <= card.laps {
            card.flags |= card_flags::OUT;
            self.flags |= race_flags::FINISHED;
            said.push(LineNotice::Finished);
        }
        (true, said)
    }

    /// A ghost race's lap in the gate race. Unlike the line's ([`LapRules::line`]), the card keeps its
    /// last lap's time and starts the run with its lap length already behind it, the ghost's card
    /// takes the rider's lap length as its own laps behind it and is not moved, and the ghost counts
    /// once the runs are in whether or not it has a best time.
    fn gate_run_over(&mut self, card: &mut LapCard, g: &mut LapCard, said: &mut Vec<LineNotice>) {
        card.lap_clock = F::ZERO;
        card.lap_start = F::ZERO;
        card.race_time = F::ZERO;
        card.progress = F::ZERO;
        card.laps_length = card.lap_length;
        card.laps = 0;
        card.runs = card.runs.wrapping_add(1);
        card.gate = Some(0);
        card.gates_passed = 0;
        said.push(LineNotice::RunOver);
        let best = read(card.best_lap);
        if (best < read(g.best_lap) || is_zero(g.best_lap)) && !is_zero(card.best_lap) {
            g.best_lap = card.best_lap;
            said.push(LineNotice::GhostBest);
        }
        g.lap_time = F::ZERO;
        g.lap_clock = F::ZERO;
        g.lap_start = F::ZERO;
        g.race_time = F::ZERO;
        g.progress = F::ZERO;
        g.laps_length = card.lap_length;
        g.gate = Some(0);
        g.gates_passed = 0;
        g.laps = 0;
        if card.runs >= self.ghost_runs {
            g.flags |= card_flags::TAKING_PART;
            said.push(LineNotice::GhostReady);
        }
    }
}

/// The zones a rider's step went through or past (the score manager's zone list, read with its
/// [`race_flags`] zone bit by the machine-race and the stunt-mode handlers): each live zone in list
/// order, with [`Crossing::Through`] or [`Crossing::Beside`]; the listeners are told each. Nothing
/// else is kept.
///
/// The stunt-mode handler copies the rider's place into the tick before's ([`Seen::last`] =
/// [`Seen::now`]) before it asks, so there the step never moves and no zone is ever crossed.
pub fn zone_crossings(seen: Seen, zones: &[Gate]) -> Vec<(usize, Crossing)> {
    zones
        .iter()
        .enumerate()
        .filter(|(_, z)| z.flags & flags::CLOSED != 0)
        .filter_map(|(k, z)| match z.crossed(seen.now, seen.last) {
            c @ (Crossing::Through | Crossing::Beside) => Some((k, c)),
            _ => None,
        })
        .collect()
}

// --- the track's paths, as the race asks them (S293) ------------------------------------------------

/// The path flag bits the race's path queries read and write (a path's `+0` word).
pub mod path_flags {
    /// The track owns the path. Every path the file makes has it; a route search that gives up would
    /// free a path without it, which the port never does (see [`super::TrackPaths::new`]).
    pub const OWNED: u32 = 0x01;
    /// The route search's mark on a path it has opened, cleared from every path when it succeeds and
    /// left where it was when it gives up.
    pub const OPENED: u32 = 0x04;
    /// A checkpoint path; the race handler clears it once a card reaches the path's last stretch.
    pub const CHECKPOINT: u32 = 0x40;
    /// A path the queries asked to keep off (the race asks so every time) leave out.
    pub const KEEP_OFF: u32 = 0x100;
    /// A path no link reaches from path 0. The file sets it on every path and the load clears it from
    /// the ones path 0 reaches ([`super::TrackPaths::mark_reached`]).
    pub const UNREACHED: u32 = 0x80;
    /// Paths the spot search never looks for a rider on: unreached or kept off.
    pub const NOT_SEARCHED: u32 = 0x180;
}

/// How many entries each of the track's three scratch pools holds per path.
const POOL_PER_PATH: usize = 10;

/// One path of [`TrackPaths`]: a [`TrackPath`] with its links made indices, and the two scratch words
/// the route search leaves in it.
#[derive(Clone, Debug, PartialEq)]
pub struct RacePath {
    /// The flags (`+0`), [`path_flags`].
    pub flags: u32,
    /// The length (`+8`).
    pub length: F,
    /// The file's tag `0x18` word (`+0xc`): the AI's look-ahead reads it as a float, the speed to
    /// pick this path at from a fork whose path has flag `0x8`.
    pub word_0c: u32,
    /// Its nodes, at least one.
    pub nodes: Vec<PathNode>,
    /// The paths it leads on to, by index.
    pub links: Vec<usize>,
    /// The route search's distance from this path to its goal (`+0x1c`), and the link it found shortest
    /// (`+0x28`). Both stay from one search to the next.
    pub dist: F,
    pub best: Option<usize>,
}

/// The track object as the race's path queries see it: its paths, the reach a rider's spot is looked
/// for in, the lap length, and the three scratch pools the queries take entries from.
///
/// The pools hold `10 ×` the path count each (the original allocates them so when the file is read).
/// An entry a query takes and does not give back is gone for good: the spot search keeps the
/// candidates it took when it runs out halfway, as the original does. Only the counts are kept; the
/// entries carry nothing the queries read before writing.
///
/// A [`Spot`]'s words name a path and a node: in these queries they are 1 + the path's index and 1 +
/// the node's index along it, and 0 is no path (the original's null). [`Spot::on`] makes one.
#[derive(Clone, Debug, PartialEq)]
pub struct TrackPaths {
    /// The file's tag `0x29` word (`+0x34`); bit 2 makes the spot search prefer the spot nearest along
    /// the path over the one nearest on the ground.
    pub word_34: u32,
    /// How far ahead and behind a rider's last spot the search takes a new one (`+0x38`, `+0x3c`):
    /// 200 each when the track is made; a race sets its own.
    pub ahead: F,
    pub behind: F,
    /// The lap's length (`+0x54`). 0 from [`TrackPaths::new`]; [`TrackPaths::load`] measures it.
    pub lap_length: F,
    /// How the AI's look-ahead picks the way on at a fork (`+0xac`): 3 the shortest link, 2 the
    /// shortest but a checkpoint path the longest, 1 the longest, anything else the longest
    /// checkpoint path. Every loader asks for 3.
    pub pick: u32,
    pub paths: Vec<RacePath>,
    /// The entries left in the route pool (`+0x98`), the parent pool (`+0xa0`) and the candidate pool
    /// (`+0xa8`).
    pub free_routes: usize,
    pub free_parents: usize,
    pub free_candidates: usize,
}

impl Spot {
    /// The spot `along` the way from node `node` of path `path` to the next node.
    pub fn on(path: usize, node: usize, along: F) -> Spot {
        Spot { path: path as u32 + 1, piece: node as u32 + 1, along }
    }

    /// The path and node the spot is on, if it names both.
    pub fn at(self) -> Option<(usize, usize)> {
        if self.path == 0 || self.piece == 0 {
            return None;
        }
        Some((self.path as usize - 1, self.piece as usize - 1))
    }

    fn on_path(self) -> usize {
        self.at().expect("a spot the path queries walk from names a path and a node").0
    }
}

/// `x ⋅ x` on the flat plane through the FPU accumulator: `mula` x, `madd` z.
fn flat_sq(x: F, z: F) -> F {
    F(fpu::madd(fpu::mula(x.0, x.0), z.0, z.0))
}

/// Is `point` (x and z) inside the ring the two nodes' side points make? The ring runs from `a`'s
/// second point to `b`'s second, `b`'s first, `b`'s third, `a`'s third, `a`'s first and back, and a
/// ray from the point towards −z counts its crossings.
pub fn ring_holds(point: Vf, a: &PathNode, b: &PathNode) -> bool {
    let ring = [a.points[1], b.points[1], b.points[0], b.points[2], a.points[2], a.points[0], a.points[1]];
    let (px, pz) = (F(point.x()), read(F(point.z())));
    let mut odd = false;
    for w in ring.windows(2) {
        let (u, v) = (w[0], w[1]);
        let e = F(v.x()) - F(u.x());
        let t = e * (px - F(u.x()));
        if t < F::ZERO {
            continue;
        }
        let e2 = e * e;
        if !(t < e2) {
            continue;
        }
        let z = F(u.z()) + (t / e2) * (F(v.z()) - F(u.z()));
        if z < pz {
            odd = !odd;
        }
    }
    odd
}

impl TrackPaths {
    /// The paths of a read race file, as the track object holds them once it is loaded.
    ///
    /// `None` for a file the queries cannot walk without reading memory the original never allocated:
    /// an empty path slot, a path with no nodes, a link that names no path, or a path without
    /// [`path_flags::OWNED`] (the file always sets it).
    pub fn new(file: &TrackFile) -> Option<TrackPaths> {
        let mut paths = Vec::new();
        for p in &file.paths {
            let p = p.as_ref()?;
            if p.nodes.is_empty() || p.flags & path_flags::OWNED == 0 {
                return None;
            }
            let mut links = Vec::new();
            for l in p.links.iter().flatten() {
                match *l {
                    Link::Path(i) if file.paths.get(i).is_some_and(|q| q.is_some()) => links.push(i),
                    _ => return None,
                }
            }
            paths.push(RacePath { flags: p.flags, length: p.length, word_0c: p.word_0c, nodes: p.nodes.clone(), links, dist: F::ZERO, best: None });
        }
        let pool = POOL_PER_PATH * paths.len();
        let mut t = TrackPaths {
            word_34: file.word_34,
            ahead: F(200.0),
            behind: F(200.0),
            lap_length: F::ZERO,
            pick: 3,
            paths,
            free_routes: pool,
            free_parents: pool,
            free_candidates: pool,
        };
        if !t.paths.is_empty() {
            t.mark_reached(0);
        }
        Some(t)
    }

    /// What the load does once the links are read: walks out from path `from` along the links and
    /// clears [`path_flags::UNREACHED`] from every path it reaches. The walk is depth first, its stack
    /// taken from the route pool; when the pool runs dry the answer is 0 and the walk stops where it
    /// is, its stack entries lost and its [`path_flags::OPENED`] marks left on. Otherwise the marks
    /// come off every path and the answer is 1.
    pub fn mark_reached(&mut self, from: usize) -> i32 {
        if self.free_routes == 0 {
            return 0;
        }
        self.free_routes -= 1;
        let mut stack = vec![from];
        while let Some(&p) = stack.last() {
            if self.paths[p].flags & path_flags::OPENED != 0 {
                stack.pop();
                self.free_routes += 1;
                continue;
            }
            self.paths[p].flags = (self.paths[p].flags | path_flags::OPENED) & !path_flags::UNREACHED;
            for j in 0..self.paths[p].links.len() {
                let l = self.paths[p].links[j];
                if self.paths[l].flags & path_flags::OPENED != 0 {
                    continue;
                }
                if self.free_routes == 0 {
                    return 0;
                }
                self.free_routes -= 1;
                stack.push(l);
            }
        }
        for path in &mut self.paths {
            path.flags &= !path_flags::OPENED;
        }
        1
    }

    fn span(&self, p: usize, n: usize) -> F {
        self.paths[p].nodes[n].span
    }

    fn keep_off(&self, p: usize) -> bool {
        self.paths[p].flags & path_flags::KEEP_OFF != 0
    }

    /// The point a spot stands on: its node's first point, `along` the way to the next node's, with
    /// the node's `w`. An `along` outside 0..1 is clamped, and written back into the spot. On a path's
    /// last node there is no next one: the answer is false, and `out` is the node's point only if
    /// `along` is 0. False, `out` untouched, for a spot that names no node.
    pub fn spot_point(&self, spot: &mut Spot, out: &mut Vf) -> bool {
        let Some((p, n)) = spot.at() else { return false };
        let nodes = &self.paths[p].nodes;
        let here = nodes[n].points[0];
        let Some(next) = nodes.get(n + 1) else {
            if is_zero(spot.along) {
                *out = here;
            }
            return false;
        };
        if read(spot.along) < F::ZERO {
            spot.along = F::ZERO;
        } else if !(read(spot.along) <= F::ONE) {
            spot.along = F::ONE;
        }
        let step = next.points[0].sub(here).mul(Vf::splat(spot.along.0));
        *out = here.merge(Dest::XYZ, here.add(step));
        true
    }

    /// The way the path runs at a spot: the unit step from its node's first point to the next node's,
    /// with the next point's `w`. False, `out` untouched, on a path's last node, a node of no length,
    /// or a spot that names no node.
    pub fn path_ahead(&self, spot: Spot, out: &mut Vf) -> bool {
        let Some((p, n)) = spot.at() else { return false };
        let nodes = &self.paths[p].nodes;
        let Some(next) = nodes.get(n + 1) else { return false };
        if !(F::ZERO < read(nodes[n].span)) {
            return false;
        }
        let ahead = next.points[0];
        *out = unit(ahead.merge(Dest::XYZ, ahead.sub(nodes[n].points[0])));
        true
    }

    /// Is `b` at or after `a` along the same path?
    fn reaches(&self, a: Spot, b: Spot) -> bool {
        if a.path != b.path {
            return false;
        }
        if a.piece == b.piece {
            return read(a.along) <= read(b.along);
        }
        b.piece > a.piece
    }

    /// How far along the paths `b` is from `a`. Along one path, the spans between them; when `b` is
    /// behind `a` or on another path, the route search's shortest way round ([`TrackPaths::route`]),
    /// 0 if it finds none. With `keep_off`, −1 if either spot is on a [`path_flags::KEEP_OFF`] path.
    pub fn distance(&mut self, a: Spot, b: Spot, keep_off: bool) -> F {
        let (pa, na) = a.at().expect("a spot the path queries measure from names a path and a node");
        let (pb, nb) = b.at().expect("a spot the path queries measure to names a path and a node");
        if keep_off && (self.keep_off(pa) || self.keep_off(pb)) {
            return F(-1.0);
        }
        let mut d = F::ZERO;
        if pa != pb {
            self.route(a, b, None, Some(&mut d), keep_off);
            return d;
        }
        if na == nb {
            if read(a.along) <= read(b.along) {
                return self.span(pa, na) * (b.along - a.along);
            }
            self.route(a, b, None, Some(&mut d), keep_off);
            return d;
        }
        let mut n = na;
        loop {
            d += self.span(pa, n);
            n += 1;
            if n == nb {
                let part = fpu::msub(fpu::mula(b.along.0, self.span(pa, nb).0), a.along.0, self.span(pa, na).0);
                return d + F(part);
            }
            if n == self.paths[pa].nodes.len() {
                // Off the path's end before reaching `b`: the search's answer, or the spans so far.
                self.route(a, b, None, Some(&mut d), keep_off);
                return d;
            }
        }
    }

    /// The route search: the shortest way along the paths from `a` to `b`. Its length goes to `d`; the
    /// paths to ride, in order, are pushed onto `route` (which must be empty) — the original's way of
    /// building it leaves out the path just before `b`'s, and starts at `b`'s own when that one is
    /// the first's best link. 1 when it found a way (or `b` is ahead of `a` on one path), 0 when it
    /// found none or ran out of pool entries (the entries go back, the opened marks stay), −1 when
    /// `keep_off` and either spot is on a [`path_flags::KEEP_OFF`] path.
    ///
    /// The search is depth first from `a`'s path over the links: each path's distance is its shortest
    /// link's plus its own length, `b`'s path's is the way from its start to `b`, and the first path's
    /// adds the way from `a` to its end. A path reached again before its own links are done takes
    /// whatever distance it held, from this search or an earlier one.
    pub fn route(&mut self, a: Spot, b: Spot, mut route: Option<&mut Vec<usize>>, d: Option<&mut F>, keep_off: bool) -> i32 {
        let pa = a.on_path();
        let pb = b.on_path();
        if keep_off && (self.keep_off(pa) || self.keep_off(pb)) {
            return -1;
        }
        if pa == pb && self.reaches(a, b) {
            if let Some(r) = route {
                if self.free_routes == 0 {
                    return 0;
                }
                self.free_routes -= 1;
                r.push(pb);
            }
            if let Some(d) = d {
                *d = self.distance(a, b, keep_off);
            }
            return 1;
        }
        let last = self.paths[pa].nodes.len() - 1;
        let tail = self.distance(a, Spot::on(pa, last, F::ONE), keep_off);
        self.paths[pb].dist = self.distance(Spot::on(pb, 0, F::ZERO), b, keep_off);
        if self.free_routes == 0 {
            return 0;
        }
        self.free_routes -= 1;
        let mut stack = vec![pa];
        let mut reached = false;
        let mut d = d;
        while let Some(&p) = stack.last() {
            if self.paths[p].flags & path_flags::OPENED == 0 {
                self.paths[p].flags |= path_flags::OPENED;
                for i in 0..self.paths[p].links.len() {
                    let l = self.paths[p].links[i];
                    if l == pb {
                        reached = true;
                    }
                    if self.paths[l].flags & path_flags::OPENED == 0 && l != pb && !(keep_off && self.keep_off(l)) {
                        if self.free_routes == 0 {
                            self.free_routes += stack.len();
                            return 0;
                        }
                        self.free_routes -= 1;
                        stack.push(l);
                    }
                }
                continue;
            }
            self.paths[p].best = None;
            for i in 0..self.paths[p].links.len() {
                let l = self.paths[p].links[i];
                let shorter = self.paths[p].best.is_none() || read(self.paths[l].dist) < read(self.paths[p].dist);
                if shorter && !(keep_off && self.keep_off(l)) {
                    self.paths[p].dist = self.paths[l].dist;
                    self.paths[p].best = Some(l);
                }
            }
            if stack.len() == 1 {
                self.paths[p].dist += tail;
                if let Some(d) = d.as_deref_mut() {
                    *d = self.paths[p].dist;
                }
                if let Some(r) = route.as_deref_mut()
                    && reached
                    && !self.build_route(p, pb, r)
                {
                    self.free_routes += stack.len() + r.len();
                    r.clear();
                    return 0;
                }
            } else {
                let length = self.paths[p].length;
                self.paths[p].dist += length;
            }
            self.free_routes += 1;
            stack.pop();
        }
        for path in self.paths.iter_mut() {
            path.flags &= !path_flags::OPENED;
        }
        1
    }

    /// The route from `first` to `goal` over the best links, as the original strings it: each path
    /// whose best link is not `goal`, then `goal`. False when the pool runs out, or the chain meets a
    /// path with no best link (where the original reads on from a null path; see the journal).
    fn build_route(&mut self, first: usize, goal: usize, r: &mut Vec<usize>) -> bool {
        let mut cur = first;
        loop {
            let Some(next) = self.paths[cur].best else { return false };
            if next == goal {
                break;
            }
            if self.free_routes == 0 {
                return false;
            }
            self.free_routes -= 1;
            r.push(cur);
            cur = next;
        }
        if self.free_routes == 0 {
            return false;
        }
        self.free_routes -= 1;
        r.push(goal);
        true
    }

    /// Give a route's entries back to the pool.
    pub fn free_route(&mut self, route: &mut Vec<usize>) {
        self.free_routes += route.len();
        route.clear();
    }

    /// The spot `dist` further on from `spot` along `route` (from [`TrackPaths::route`]), into `out`.
    /// At the route's end it stops at the last path's last node. False, `out` untouched, when the
    /// route is empty or does not start on `spot`'s path; `spot` itself when `dist` is not above 0.
    pub fn route_walk(&self, dist: F, spot: Spot, route: &[usize], out: &mut Spot) -> bool {
        let Some(&first) = route.first() else { return false };
        if spot.path != first as u32 + 1 {
            return false;
        }
        if !(F::ZERO < dist) {
            *out = spot;
            return true;
        }
        let (mut p, mut n) = (first, spot.at().map_or(0, |(_, n)| n));
        let mut entry = 0;
        let mut along = spot.along;
        let mut gone = F::ZERO;
        loop {
            if read(along) == F::ONE {
                if n + 1 < self.paths[p].nodes.len() {
                    n += 1;
                    gone += self.span(p, n);
                } else if entry + 1 < route.len() {
                    entry += 1;
                    (p, n) = (route[entry], 0);
                    gone += self.span(p, n);
                } else {
                    gone = dist;
                }
            } else {
                gone += self.span(p, n) * (F::ONE - along);
                along = F::ONE;
            }
            if !(gone <= dist) {
                let span = self.span(p, n);
                if !is_zero(span) {
                    along = F::ONE - (gone - dist) / span;
                }
            }
            if !(gone < dist) {
                break;
            }
        }
        *out = Spot::on(p, n, along);
        true
    }

    /// Where along the paths `point` is: the track object's spot search.
    ///
    /// Every stretch of every searched path whose ring holds the point (within its span plus `ahead +
    /// behind`) gives a candidate, the point's place along the stretch clamped to 0..1. Then, newest
    /// first, a candidate within `ahead` along the paths of `start`, or `behind` before it, is taken —
    /// the nearest on the ground, or with [`TrackPaths::word_34`] bit 2 the one furthest along within
    /// reach; with `ahead` or `behind` negative the first candidate is taken outright. Failing that a
    /// candidate is measured from the start of each `via` path, and failing that from the end of any
    /// path that leads to both its path and `start`'s, within the track's own reach (answer 2).
    ///
    /// `out` is `start` unless a candidate is taken; `dist_out`, when a candidate is, the distance it
    /// was taken at. 0 when none was (or the candidate pool ran out, keeping the ones taken so far).
    #[allow(clippy::too_many_arguments)]
    pub fn find_spot(&mut self, ahead: F, behind: F, point: Vf, start: Spot, via: &[usize], out: &mut Spot, dist_out: Option<&mut F>) -> i32 {
        *out = start;
        let mut best_d = F(fpu::neg(behind.0));
        let mut best_sq = F(1e6);
        let (px, pz) = (F(point.x()), F(point.z()));
        let reach = ahead + behind;
        let mut cands: Vec<Spot> = Vec::new();
        for i in 0..self.paths.len() {
            if self.paths[i].flags & path_flags::NOT_SEARCHED != 0 {
                continue;
            }
            for n in 0..self.paths[i].nodes.len() - 1 {
                let (here, next) = (&self.paths[i].nodes[n], &self.paths[i].nodes[n + 1]);
                let (hx, hz) = (F(here.points[0].x()), F(here.points[0].z()));
                let r = here.span + reach;
                if !(flat_sq(hx - px, hz - pz) < r * r) || !ring_holds(point, here, next) {
                    continue;
                }
                let (dx, dz) = (F(next.points[0].x()) - hx, F(next.points[0].z()) - hz);
                let mut t = F::ZERO;
                if !(dx == F::ZERO && dz == F::ZERO) {
                    let up = fpu::madd(fpu::mula(dx.0, (px - hx).0), dz.0, (pz - hz).0);
                    t = F(up) / flat_sq(dx, dz);
                }
                if !(t <= F::ONE) {
                    t = F::ONE;
                } else if t < F::ZERO {
                    t = F::ZERO;
                }
                if self.free_candidates == 0 {
                    return 0;
                }
                self.free_candidates -= 1;
                cands.push(Spot::on(i, n, t));
            }
        }
        let (ahead_r, behind_r) = (read(ahead), read(behind));
        let mut found = 0;
        for c in cands.iter_mut().rev() {
            if ahead_r < F::ZERO || behind_r < F::ZERO {
                if found == 0 {
                    *out = *c;
                }
                found = 1;
            }
            let d1 = self.distance(start, *c, true);
            let d2 = self.distance(*c, start, true);
            if (!(d1 < F::ZERO) && d1 <= ahead_r) || (!(d2 < F::ZERO) && d2 <= behind_r) {
                found = 1;
                self.take(c, d1, d2, point, out, &mut best_d, &mut best_sq);
            }
            for &lp in via {
                if found != 0 {
                    break;
                }
                let from = Spot::on(lp, 0, F::ZERO);
                let da = self.distance(from, *c, true);
                let db = self.distance(from, start, true);
                let on_lp = |s: Spot| s.at().is_some_and(|(p, _)| p == lp);
                if on_lp(*c) && (!on_lp(start) || (!(da < F::ZERO) && !(db < F::ZERO) && da < db)) {
                    found = 1;
                    self.take(c, da, db, point, out, &mut best_d, &mut best_sq);
                }
                if (!(da < F::ZERO) && da <= ahead_r) || (!(db < F::ZERO) && db <= behind_r) {
                    found = 1;
                    self.take(c, da, db, point, out, &mut best_d, &mut best_sq);
                }
            }
        }
        if found == 0 && !cands.is_empty() {
            let start_path = start.at().map(|(p, _)| p);
            let mut parents = Vec::new();
            for i in 0..self.paths.len() {
                for j in 0..self.paths[i].links.len() {
                    let l = self.paths[i].links[j];
                    if Some(l) != start_path || self.keep_off(l) || self.free_parents == 0 {
                        continue;
                    }
                    self.free_parents -= 1;
                    parents.push(i);
                }
            }
            let (reach_ahead, reach_behind) = (read(self.ahead), F(fpu::neg(read(self.behind).0)));
            for c in cands.iter().rev() {
                if c.path == start.path {
                    continue;
                }
                for &lp in parents.iter().rev() {
                    if found != 0 {
                        break;
                    }
                    for j in 0..self.paths[lp].links.len() {
                        let l = self.paths[lp].links[j];
                        if l as u32 + 1 != c.path || self.keep_off(l) {
                            continue;
                        }
                        let end = Spot::on(lp, self.paths[lp].nodes.len() - 1, F::ZERO);
                        let f = self.distance(end, *c, true) - self.distance(end, start, true);
                        if !(f <= reach_ahead) || f < reach_behind {
                            continue;
                        }
                        best_d = f;
                        found = 2;
                        *out = *c;
                    }
                }
            }
            self.free_parents += parents.len();
        }
        self.free_candidates += cands.len();
        if found != 0
            && let Some(d) = dist_out
        {
            *d = best_d;
        }
        found
    }

    /// The spot search taking candidate `c`, found `da` ahead of (and `db` behind) its measure.
    #[allow(clippy::too_many_arguments)]
    fn take(&self, c: &mut Spot, da: F, db: F, point: Vf, out: &mut Spot, best_d: &mut F, best_sq: &mut F) {
        let back = F(fpu::neg(db.0));
        if self.word_34 & 2 == 0 || (da <= read(*best_d) && back <= read(*best_d)) {
            let mut at = Vf::ZERO;
            self.spot_point(c, &mut at);
            let sq = flat_sq(F(point.x()) - F(at.x()), F(point.z()) - F(at.z()));
            if sq < *best_sq {
                *best_sq = sq;
                *best_d = da;
                *out = *c;
            }
        } else {
            *out = *c;
            *best_d = if da <= read(*best_d) { back } else { da };
        }
    }
}

// --- the race handler, per card (S293) -----------------------------------------------------------

/// More of a score card's flag bits, as the race handler reads them (see also [`card_flags`]).
pub mod race_card_flags {
    /// A rider the race waits for (`0x4`, and `0x8000` beside it; what sets either was not traced).
    /// Such a card clears a checkpoint path once it reaches its last stretch, and finishing it tells
    /// the manager [`super::race_flags::PLAYER_OUT`].
    pub const WAITED_FOR: u64 = 0x04;
    pub const WAITED_FOR_TOO: u64 = 0x8000;
    /// A fast-lap attack's own clock runs (the card's `+0x168`).
    pub const FAST_LAP_CLOCK: u64 = 0x200;
    /// The card's time ran out ([`super::LapCard::time_left`]); with [`super::card_flags::OUT`] it
    /// marks a card the handler no longer races.
    pub const OUT_OF_TIME: u64 = 0x4000;
    /// The card's time is held: it does not count down.
    pub const CLOCK_HELD: u64 = 0x4_0000;
    /// The rider is aimed along the path ahead of its kept spot ([`super::RaceRules::computer_aim`]).
    /// Every card of sx01's live race carries it, the human's too (C31).
    pub const COMPUTER_AIM: u64 = 0x80_0000;
    /// The card's jumps are watched ([`super::RaceRules::jumps`]).
    pub const WATCHES_JUMPS: u64 = 0x8_0000;
    /// Either of the rider's wheels touches, as its bike tells the card ([`super::RaceCard::feed`]);
    /// the jump watch times a jump while the bit is clear.
    pub const GROUNDED: u64 = 0x400;
    /// The jump watch's copy of [`GROUNDED`] from the tick before.
    pub const WAS_GROUNDED: u64 = 0x800;
    /// A landing waits to be judged against the card's bests. The handler never clears it.
    pub const JUMP_TO_JUDGE: u64 = 0x10_0000;
    /// The off-track warning shows ([`super::RaceRules::off_warning`]; it blinks).
    pub const OFF_WARNING: u64 = 0x1000;
    /// The wrong-way warning shows ([`super::RaceRules::wrong_way`]; it blinks).
    pub const WRONG_WAY: u64 = 0x2000;
    /// The off-track clock has a limit ([`super::RaceRules::off_limit`]).
    pub const OFF_TRACK_LIMIT: u64 = 0x100_0000;
    /// The race does not wait for this card even if it is [`WAITED_FOR`].
    pub const NOT_WAITED_FOR: u64 = 0x40_0000;
}

/// A score card as the race handler keeps it: the lap line's words and the rest of the handler's.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RaceCard {
    pub lap: LapCard,
    /// The spot search's distance to the spot it found (`+0x18`), kept from the last search that
    /// found one.
    pub on_path: F,
    /// How far the rider has gone, step by step (`+0x20`).
    pub odometer: F,
    /// The spot the rider aims at (`+0xa0`): the kept spot, for a player.
    pub aim: Spot,
    /// The rider's look ahead (`+0x120`), told to the card's listeners with its position.
    pub look: Vf,
    /// The path's way ahead at the rider's spot (`+0x140`).
    pub ahead: Vf,
    /// Off the track, the unit step from the rider back to the path (`+0x180`).
    pub to_track: Vf,
    /// The jump watch's words ([`RaceRules::jumps`]).
    pub jumps: Jumps,
    /// The off-track and wrong-way warnings' clocks ([`RaceRules::off_warning`],
    /// [`RaceRules::wrong_way`]).
    pub warnings: Warnings,
}

/// What a rider's bike tells its score card, first thing in the race handler's tick for every card
/// (S302a): its frame's position and look rows, its chassis' velocity, where the ground is under it,
/// whether a wheel is down and whether it is wrecked ([`RaceCard::feed`]).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CardFeed {
    /// The bike's frame: its position row and its look row.
    pub at: Vf,
    pub look: Vf,
    /// The chassis' velocity.
    pub velocity: Vf,
    /// The height of the world's ground under the card's new position (the ground query's answer).
    pub ground: F,
    /// Either wheel touches.
    pub on_ground: bool,
    /// The rider is down: a wreck is running.
    pub wrecked: bool,
}

impl CardFeed {
    /// A rider where `at` is, facing `look`, standing still on the ground there.
    pub fn standing(at: Vf, look: Vf) -> CardFeed {
        CardFeed { at, look, ground: F(at.y()), on_ground: true, ..CardFeed::default() }
    }

    /// `rider`'s bike as it tells its card after its frame: where it stands and faces, and on a race
    /// with `laps` its velocity, the ground under it off `world`, a wheel down and a wreck running.
    pub fn of(rider: &crate::rider::Rider, world: &mut dyn crate::world::World, laps: bool) -> CardFeed {
        let m = rider.ride.transform();
        let mut feed = CardFeed::standing(m.0[3], m.0[2]);
        if laps {
            feed.velocity = rider.ride.chassis.vel;
            feed.ground = F(world.ground(m.0[3]).0.y());
            feed.on_ground = rider.ride.air.on_ground;
            feed.wrecked = rider.state.wreck.is_some();
        }
        feed
    }
}

impl RaceCard {
    /// **The bike's word to its card** (S302a), the card owner's first call in the race handler: the
    /// position ([`Seen::now`]'s `xyz`), the speed (the velocity's length, kept in
    /// [`LapCard::record_word`]), the look (`xyz`), the height over the ground ([`Jumps::rise`]: the
    /// position's `y` less the ground's), [`race_card_flags::GROUNDED`] while a wheel is down, and a
    /// wrecked rider's landing no longer waits to be judged ([`race_card_flags::JUMP_TO_JUDGE`]
    /// cleared). The card's velocity and up words, which nothing in the handler reads, are not kept.
    pub fn feed(&mut self, f: &CardFeed) {
        let card = &mut self.lap;
        card.seen.now = card.seen.now.merge(Dest::XYZ, f.at);
        let v = f.velocity;
        let speed = fpu::sqrt(fpu::madd(fpu::madda(fpu::mula(v.x(), v.x()), v.y(), v.y()), v.z(), v.z()));
        card.record_word = speed.to_bits();
        self.look = self.look.merge(Dest::XYZ, f.look);
        self.jumps.rise = F(fpu::sub(card.seen.now.y(), f.ground.0));
        if f.on_ground {
            card.flags |= race_card_flags::GROUNDED;
        } else {
            card.flags &= !race_card_flags::GROUNDED;
        }
        if f.wrecked {
            card.flags &= !race_card_flags::JUMP_TO_JUDGE;
        }
    }

    /// **The owner's riding bit** (S429), from its bike's update, before the race handler's tick: the
    /// ride state machine drops the card's jump watch ([`race_card_flags::WATCHES_JUMPS`]) every tick
    /// its rider is down, and the respawn sets it again, whatever the card held before (C31 rider 1,
    /// frames 5915–6021). The port gives the card the watch on every tick its rider is up: every card
    /// the Sim makes carries it, and a rider is up again only through a respawn. The speed word holds
    /// through the wreck by itself ([`RaceCard::feed`]): a down rider's bike is not stepped, so its
    /// velocity stands.
    pub fn riding_bit(&mut self, f: &CardFeed) {
        if f.wrecked {
            self.lap.flags &= !race_card_flags::WATCHES_JUMPS;
        } else {
            self.lap.flags |= race_card_flags::WATCHES_JUMPS;
        }
    }
}

/// A score card's jump watch (S302): each jump's take-off and landing, its length, height and time in
/// the air, and the card's best of each.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Jumps {
    /// Jumps taken (`+0xe8`).
    pub count: i32,
    /// The last jump's length, take-off to landing in a straight line (`+0xec`), and the best
    /// (`+0xf0`).
    pub length: F,
    pub best_length: F,
    /// The last jump's height, the most of [`Jumps::rise`] while in the air (`+0xf4`), and the best
    /// (`+0xf8`).
    pub height: F,
    pub best_height: F,
    /// The last jump's time in the air (`+0xfc`), and the best (`+0x100`).
    pub air_time: F,
    pub best_air_time: F,
    /// The rider's height over the ground under it, as its bike tells the card (`+0x104`,
    /// [`RaceCard::feed`]).
    pub rise: F,
    /// Where the rider took off (`+0x190`) and landed (`+0x1a0`).
    pub takeoff: Vf,
    pub landing: Vf,
    /// How long the rider has been on the ground since it landed (`+0x1b0`).
    pub grounded: F,
}

/// A score card's warning clocks (S302).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Warnings {
    /// How long the rider has been off the track (`+0x150`), the warning's blink clock (`+0x154`) and
    /// its nag clock (`+0x15c`).
    pub off: F,
    pub off_blink: F,
    pub off_nag: F,
    /// How long the rider has been facing away from the path (`+0x160`), and that warning's blink clock
    /// (`+0x164`).
    pub wrong: F,
    pub wrong_blink: F,
}

/// The score manager's words the jump watch, the warnings and the computer aim read (S302); sx01's
/// live race in brackets (C31).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WatchRules {
    /// How long after a landing it is judged (`+0xf4`; 0.5).
    pub jump_settle: F,
    /// How long off the track before the off-track warning shows (`+0xcc`; −1), how fast it blinks
    /// (`+0xd0`; 0 or less: it does not) and how often the off-track nag repeats (`+0xdc`; 1).
    pub off_after: F,
    pub off_blink: F,
    pub off_nag: F,
    /// How long facing away from the path before the wrong-way warning shows (`+0xe0`; 1; below 0: at
    /// once), and how fast it blinks (`+0xe4`; −1).
    pub wrong_after: F,
    pub wrong_blink: F,
    /// How far along the paths the computer aim looks ahead (`+0x104`; 45).
    pub aim_ahead: F,
}

/// The score manager's words the race handler reads, beside the lap line's.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RaceRules {
    pub lap: LapRules,
    /// A rider further than this below the path is off the track (`+0xb8`; 0 or less: no limit).
    pub below_limit: F,
    /// The race's time limit (`+0xa0`; 0 or less: none). Only whether there is one is read: the cards
    /// carry their own time left.
    pub time_limit: F,
    /// How long a rider may be off the track (`+0xd4`), for cards with
    /// [`race_card_flags::OFF_TRACK_LIMIT`].
    pub off_limit: F,
    /// Off the track and far from the line, the rider is pointed this many of the track's search
    /// reaches ahead along the path (`+0xd8`).
    pub aim_reach: F,
    /// The words of the per-card helpers behind the manager's and the card's flags (S302).
    pub watch: WatchRules,
}

/// What the race handler tells a card's listeners, in the order it tells them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RaceNotice {
    /// The lap line's.
    Line(LineNotice),
    /// Where the rider is and where it looks (the card's owner and its chain).
    Aim { point: Vf, ahead: Vf },
    /// The rider is off the track ([`RaceCard::to_track`] is the way back).
    OffTrack,
    /// The rider has been off the track for [`RaceRules::off_limit`].
    OffTooLong,
    /// The rider took off ([`RaceRules::jumps`]; the owner and chain's `+0x90` with 0, the manager's
    /// listeners' `+0x88`).
    TookOff,
    /// The rider landed (the same slots with 1).
    Landed,
    /// The landed jump is the card's longest, highest, longest in the air (told to the manager's
    /// listeners first: `+0x7c` / `+0x80` / `+0x84`, then the owner and chain's `+0x74` / `+0x78` /
    /// `+0x7c`).
    LongestJump,
    HighestJump,
    LongestAir,
    /// The off-track nag, every [`WatchRules::off_nag`] while the rider is off the track (manager's
    /// listeners `+0x64` first, then owner and chain `+0x54`).
    OffNag,
    /// The off-track warning shows or goes ([`race_card_flags::OFF_WARNING`]; listeners `+0x60`, then
    /// owner and chain `+0x50`).
    OffWarning { on: bool },
    /// The wrong-way warning shows or goes ([`race_card_flags::WRONG_WAY`]; listeners `+0x68`, then
    /// owner and chain `+0x58`).
    WrongWay { on: bool },
    /// The card's time ran out.
    OutOfTime,
    /// The rider crossed checkpoint `line` (its index in [`LineLists::checkpoints`]): through it, or
    /// beside it.
    Checkpoint { line: usize, through: bool },
    /// The rider crossed `line` of [`LineLists::others`]: through it, or beside it.
    OtherLine { line: usize, through: bool },
}

/// One gate on one of the score manager's line lists, with the spot on the path where it stands
/// (`+0x94`). Only a live gate ([`flags::CLOSED`]) is tested.
///
/// In a gate race the checkpoint list (`+0x70`) is the chain of gates, and a card's
/// [`LapCard::gate`] indexes it; the gate driver ([`crate::ai::drive::mode_four`]) reads two more of
/// the gate's words: a side gate's facing (`+0xb0`) and its target speed (`+0xa4`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ListGate {
    pub gate: Gate,
    pub spot: Spot,
    pub side: Vf,
    pub speed: F,
}

/// The score manager's two line lists, as the race handler tests each card against them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LineLists {
    /// The checkpoints (`+0x70`), tested under [`race_flags::CHECKPOINTS`]: a gate the card has passed
    /// (its word in [`LapCard::lines_passed`], by list position) is skipped, and so is one further
    /// than [`LineLists::reach`] along the path from the rider's spot both ways.
    pub checkpoints: Vec<ListGate>,
    /// The second list (`+0x78`), tested under [`race_flags::ZONES`] wherever the rider is.
    pub others: Vec<ListGate>,
    /// How near by path distance a checkpoint has to be to be tested (`+0x100`).
    pub reach: F,
}

impl RaceRules {
    /// What the race handler does before its cards, outside a practice or ghost race: the manager's
    /// [`race_flags::ALL_OUT`] is set unless some card (by its flags) is a rider the race waits for
    /// that is still racing.
    pub fn look_for_waited_for(&mut self, cards: impl IntoIterator<Item = u64>) {
        use race_card_flags as rf;
        if self.lap.kind == race_kind::PRACTICE || self.lap.kind == race_kind::GHOST_RACE {
            return;
        }
        self.lap.flags |= race_flags::ALL_OUT;
        for f in cards {
            if f & card_flags::TAKING_PART != 0
                && f & (card_flags::OUT | rf::OUT_OF_TIME) == 0
                && f & (rf::WAITED_FOR | rf::WAITED_FOR_TOO) != 0
                && f & rf::NOT_WAITED_FOR == 0
            {
                self.lap.flags &= !race_flags::ALL_OUT;
                break;
            }
        }
    }

    /// One tick of the race handler for one card, `dt` long, the card's rider already moved to
    /// `card.lap.seen.now`: the odometer, the path's way ahead, the spot search (is the rider on the
    /// track, and where), the distances to the line, the lap line once the card is near it and the card
    /// set back on the line after a counted lap, the race progress, the off-track clock, the clocks,
    /// and then the rider's aim, the way back to the track with the off-track limit, and the card's
    /// time limit.
    ///
    /// A card not taking part, or done ([`card_flags::OUT`], [`race_card_flags::OUT_OF_TIME`]), or in
    /// a fast-lap attack without [`card_flags::FAST_LAP`], only tells its aim. `leader_time` is the
    /// race clock of the manager's first card, which a card still out when every waited-for rider is
    /// done ([`race_flags::ALL_OUT`]) is timed from.
    ///
    /// Beside these, behind flags: the jump watch after the odometer
    /// ([`race_card_flags::WATCHES_JUMPS`], [`RaceRules::jumps`]), the computer aim in place of the
    /// kept-spot one ([`race_card_flags::COMPUTER_AIM`], [`RaceRules::computer_aim`]), and after the way
    /// back the two warnings ([`race_flags::OFF_WARNINGS`], [`race_flags::WRONG_WAY_WARNINGS`]).
    ///
    /// The card's spots and the line's must name nodes. A track with no line lists; see
    /// [`RaceRules::card_on_lines`].
    #[allow(clippy::too_many_arguments)]
    pub fn card(
        &mut self,
        dt: F,
        card: &mut RaceCard,
        ghost: Option<&mut LapCard>,
        track: &mut TrackPaths,
        course: &Course,
        leader_time: F,
    ) -> Vec<RaceNotice> {
        self.card_on_lines(dt, card, ghost, track, course, &LineLists::default(), leader_time)
    }

    /// [`RaceRules::card`] on a track with line lists: a raced card on the track is tested against
    /// them (see [`RaceRules::line_lists`]) once the spot search has placed it, before the lap line.
    #[allow(clippy::too_many_arguments)]
    pub fn card_on_lines(
        &mut self,
        dt: F,
        card: &mut RaceCard,
        ghost: Option<&mut LapCard>,
        track: &mut TrackPaths,
        course: &Course,
        lists: &LineLists,
        leader_time: F,
    ) -> Vec<RaceNotice> {
        use race_card_flags as rf;
        let mut said = Vec::new();
        let kind = self.lap.kind;
        let fl = card.lap.flags;
        let done = card_flags::OUT | rf::OUT_OF_TIME;
        if fl & card_flags::TAKING_PART == 0 || (kind == race_kind::FAST_LAP && fl & card_flags::FAST_LAP == 0) || fl & done != 0 {
            if kind == race_kind::FAST_LAP {
                card.lap.on_track = 1;
            }
        } else {
            self.race_step(dt, card, ghost, track, course, lists, leader_time, &mut said);
        }
        let fl = card.lap.flags;
        if fl & card_flags::TAKING_PART == 0 || fl & done != 0 {
            if fl & done != 0 {
                said.push(RaceNotice::Aim { point: card.lap.seen.now, ahead: card.look });
            }
            return said;
        }
        if fl & rf::COMPUTER_AIM == 0 {
            said.push(RaceNotice::Aim { point: card.lap.seen.now, ahead: card.look });
            card.aim = card.lap.kept_spot;
        } else if let Some(aim) = self.computer_aim(card, track, course) {
            said.push(aim);
        }
        if card.lap.on_track == 0 {
            self.back_to_track(card, track, course, &mut said);
        }
        if self.lap.flags & race_flags::OFF_WARNINGS != 0 {
            said.extend(self.off_warning(dt, card));
        }
        if self.lap.flags & race_flags::WRONG_WAY_WARNINGS != 0 {
            said.extend(self.wrong_way(dt, card));
        }
        if read(self.time_limit) > F::ZERO && read(card.lap.time_left) > F::ZERO {
            let fl = card.lap.flags;
            if fl & card_flags::TAKING_PART != 0 && fl & done == 0 {
                if fl & rf::CLOCK_HELD == 0 {
                    card.lap.time_left = card.lap.time_left - dt;
                }
                if read(card.lap.time_left) <= F::ZERO {
                    card.lap.flags |= rf::OUT_OF_TIME;
                    card.lap.time_left = F::ZERO;
                    said.push(RaceNotice::OutOfTime);
                }
            }
        }
        said
    }

    /// The handler's work on a card it races, up to its clocks.
    #[allow(clippy::too_many_arguments)]
    fn race_step(
        &mut self,
        dt: F,
        card: &mut RaceCard,
        ghost: Option<&mut LapCard>,
        track: &mut TrackPaths,
        course: &Course,
        lists: &LineLists,
        leader_time: F,
        said: &mut Vec<RaceNotice>,
    ) {
        use race_card_flags as rf;
        let kind = self.lap.kind;
        let step = card.lap.seen.now.sub(card.lap.seen.last);
        let len = fpu::madd(fpu::madda(fpu::mula(step.x(), step.x()), step.y(), step.y()), step.z(), step.z());
        card.odometer = card.odometer + F(fpu::sqrt(len));
        if card.lap.flags & rf::WATCHES_JUMPS != 0 {
            said.extend(self.jumps(dt, card));
        }
        track.path_ahead(card.lap.spot, &mut card.ahead);
        let (reach_ahead, reach_behind) = (track.ahead, track.behind);
        let start = card.lap.kept_spot;
        let now = card.lap.seen.now;
        card.lap.on_track = track.find_spot(reach_ahead, reach_behind, now, start, &[], &mut card.lap.spot, Some(&mut card.on_path));
        if read(self.below_limit) > F::ZERO {
            // A spot naming no node reads the word at 0x14 of low memory; the port takes it as 0.
            let path_y = card.lap.spot.at().map_or(F::ZERO, |(p, n)| F(track.paths[p].nodes[n].points[0].y()));
            if !(path_y - F(now.y()) <= read(self.below_limit)) {
                card.lap.on_track = 0;
            }
        }
        self.clear_checkpoint(card, track);
        said.extend(self.line_lists(card, lists, track));
        if card.lap.on_track == 0 {
            card.lap.off_track = card.lap.off_track + dt;
        } else {
            self.near_line(card, ghost, track, course, said);
            if card.lap.on_track == 0 {
                card.lap.off_track = card.lap.off_track + dt;
            } else {
                card.lap.off_track = F::ZERO;
            }
        }
        let last = card.lap.seen.last;
        card.lap.seen.last = last.merge(Dest::XYZ, now);
        let fl = card.lap.flags;
        if kind == race_kind::GHOST_RACE || self.lap.flags & race_flags::ALL_OUT == 0 || fl & card_flags::OUT != 0 {
            if fl & card_flags::OUT == 0 {
                if kind != race_kind::GHOST_RACE || fl & card_flags::BEHIND_LINE == 0 {
                    card.lap.race_time = card.lap.race_time + dt;
                }
                if fl & card_flags::BEHIND_LINE == 0 {
                    card.lap.lap_clock = card.lap.lap_clock + dt;
                }
            }
        } else {
            // Everyone the race waits for is done: the card is timed off the first card's clock.
            let c = &mut card.lap;
            c.race_time = leader_time + c.gap;
            let left = F(fpu::from_i32(self.lap.laps.wrapping_sub(c.laps)));
            c.lap_time = (c.gap + c.lap_start) / left;
            if read(c.lap_time) < read(c.best_lap) || read(c.best_lap) == F::ZERO {
                c.best_lap = c.lap_time;
            }
            let laps = F(fpu::from_i32(self.lap.laps));
            if read(c.race_time) < laps * c.best_lap {
                c.best_lap = c.race_time / laps;
            }
            c.laps = self.lap.laps;
            c.flags |= card_flags::OUT;
        }
        if kind == race_kind::FAST_LAP && card.lap.flags & rf::FAST_LAP_CLOCK != 0 {
            card.lap.attack_clock = card.lap.attack_clock + dt;
        }
    }

    /// On the track: the distances to the line, the lap line when the card is close to it (and the
    /// card set back on the line after a counted lap), and the race progress.
    fn near_line(&mut self, card: &mut RaceCard, ghost: Option<&mut LapCard>, track: &mut TrackPaths, course: &Course, said: &mut Vec<RaceNotice>) {
        let (reach_ahead, reach_behind) = (read(track.ahead), read(track.behind));
        let c = &mut card.lap;
        c.to_line_kept = track.distance(c.kept_spot, course.line_spot, true);
        c.to_line = track.distance(c.spot, course.line_spot, true);
        let kept = c.to_line_kept;
        if kept != F::ZERO && kept < reach_ahead && !(c.to_line - kept <= reach_behind) {
            // Ahead of the kept spot by more than the search looks back, close to the line: the
            // rider is taken to be across it, and off the track if it stands on its far side.
            c.to_line = kept;
            let off = c.seen.now.sub(course.line.centre);
            let n = course.line.normal;
            let side = fpu::madd(fpu::madda(fpu::mula(off.x(), n.x()), off.y(), n.y()), off.z(), n.z());
            if !(F(side) <= F::ZERO) {
                c.on_track = 0;
            }
        }
        let near = reach_ahead < F::ZERO || (!(kept < F::ZERO) && kept < reach_ahead);
        if near && !(read(F(c.seen.last.x())) < F::ZERO) {
            let (counted, heard) = self.lap.line(c, ghost, course);
            said.extend(heard.into_iter().map(RaceNotice::Line));
            if counted {
                c.kept_spot = Spot { along: F(fpu::add(course.line_spot.along.0, LINE_NUDGE.0)), ..course.line_spot };
                c.spot = c.kept_spot;
                c.to_line_kept = course.lap_length;
                c.to_line = course.lap_length;
                if self.lap.kind != race_kind::GHOST_RACE {
                    c.laps_length = c.laps_length + c.lap_length;
                }
                c.lap_length = course.lap_length;
                c.on_track = 1;
            }
            let fl = c.flags;
            if self.lap.kind != race_kind::GHOST_RACE
                && fl & card_flags::OUT != 0
                && fl & (race_card_flags::WAITED_FOR | race_card_flags::WAITED_FOR_TOO) != 0
            {
                self.lap.flags |= race_flags::PLAYER_OUT;
            }
        }
        let on_path = read(card.on_path);
        let c = &mut card.lap;
        if ((on_path > F::ZERO && on_path < reach_ahead) || c.on_track == 2) && (on_path < c.to_line_kept || c.to_line_kept == F::ZERO) {
            c.progress = c.laps_length + c.lap_length - c.to_line;
            c.kept_spot = c.spot;
        }
    }

    /// A rider the race waits for whose kept spot is on a checkpoint path's last stretch takes the
    /// path's [`path_flags::CHECKPOINT`] off.
    pub fn clear_checkpoint(&self, card: &RaceCard, track: &mut TrackPaths) {
        if card.lap.flags & race_card_flags::WAITED_FOR != 0
            && let Some((p, n)) = card.lap.kept_spot.at()
            && track.paths[p].flags & path_flags::CHECKPOINT != 0
            && n + 2 == track.paths[p].nodes.len()
        {
            track.paths[p].flags &= !path_flags::CHECKPOINT;
        }
    }

    /// The card's step from where it saw the rider last to where it sees it now, tested against the
    /// manager's line lists, each list in order, each crossing told as it is found. A checkpoint is
    /// tested only while live, not passed by the card, and within [`LineLists::reach`] of the rider's
    /// spot by path distance from the spot to it, or else from it to the spot (the second asked only
    /// when the first is too far). The second list's live gates are all tested.
    ///
    /// The handler never marks a checkpoint passed itself; the card's words are left to whoever hears
    /// the crossing. A list longer than the card's words reads past them in the original; the port
    /// takes such a word as clear.
    pub fn line_lists(&self, card: &RaceCard, lists: &LineLists, track: &mut TrackPaths) -> Vec<RaceNotice> {
        let mut said = Vec::new();
        let seen = card.lap.seen;
        let cross = |g: &Gate| match g.crossed(seen.now, seen.last) {
            Crossing::Through => Some(true),
            Crossing::Beside => Some(false),
            _ => None,
        };
        if self.lap.flags & race_flags::CHECKPOINTS != 0 {
            for (line, cp) in lists.checkpoints.iter().enumerate() {
                if cp.gate.flags & flags::CLOSED == 0 {
                    continue;
                }
                if card.lap.lines_passed.get(line).is_some_and(|&w| w != 0) {
                    continue;
                }
                let near = lt(track.distance(card.lap.spot, cp.spot, true), lists.reach)
                    || lt(track.distance(cp.spot, card.lap.spot, true), lists.reach);
                if !near {
                    continue;
                }
                if let Some(through) = cross(&cp.gate) {
                    said.push(RaceNotice::Checkpoint { line, through });
                }
            }
        }
        if self.lap.flags & race_flags::ZONES != 0 {
            for (line, g) in lists.others.iter().enumerate() {
                if g.gate.flags & flags::CLOSED == 0 {
                    continue;
                }
                if let Some(through) = cross(&g.gate) {
                    said.push(RaceNotice::OtherLine { line, through });
                }
            }
        }
        said
    }

    /// Off the track: the rider is pointed back at the path — at the kept spot, or, far from the
    /// line, [`RaceRules::aim_reach`] search reaches ahead of it along the way to the line — and the
    /// off-track limit.
    fn back_to_track(&mut self, card: &mut RaceCard, track: &mut TrackPaths, course: &Course, said: &mut Vec<RaceNotice>) {
        let reach = read(track.ahead);
        let kept = card.lap.kept_spot;
        let mut target = kept;
        if !(reach <= F::ZERO) && !(read(card.lap.to_line_kept) <= reach) {
            // The original's route list starts as a stale stack word; the port's starts empty.
            let mut route = Vec::new();
            track.route(kept, course.line_spot, Some(&mut route), None, true);
            if !track.route_walk(track.ahead * self.aim_reach, kept, &route, &mut target) {
                target = kept;
            }
            track.free_route(&mut route);
        }
        let mut point = card.to_track;
        track.spot_point(&mut target, &mut point);
        let back = point.merge(Dest::XYZ, point.sub(card.lap.seen.now));
        card.to_track = unit(back);
        said.push(RaceNotice::OffTrack);
        if card.lap.flags & race_card_flags::OFF_TRACK_LIMIT != 0 && read(self.off_limit) <= read(card.lap.off_track) {
            card.lap.off_track = F::ZERO;
            said.push(RaceNotice::OffTooLong);
        }
    }
}

// --- the race handler's per-card helpers (S302) ---------------------------------------------------

/// The word the computer aim's look-ahead reads as its first draw: it passes no draws, and the original
/// reads through the null pointer, the word at the bottom of memory (the kernel's first instruction,
/// as C31's RAM image holds it). Only a fork of path flag `0x20` reads it; as a draw it picks the first
/// link of any fork with fewer than 106.
const NULL_DRAW: u32 = 0x3c1a_8001;

/// How near the line, by path distance from the kept spot, the computer aim's point is drawn back
/// along the way ahead (the handler's 10).
const AIM_PULL_NEAR: F = F(10.0);

/// The handler's helpers tell the card's owner and chain first, the manager's listeners after, or the
/// other way round; the notice says which slots, and the port keeps the order in its list.
impl RaceRules {
    /// The jump watch, `dt` long, for a card with [`race_card_flags::WATCHES_JUMPS`]. In the air
    /// ([`race_card_flags::GROUNDED`] clear) the ground clock is 0; the first tick off the ground
    /// (by [`race_card_flags::WAS_GROUNDED`]) marks the take-off, counts the jump and starts its height
    /// and air time over; every tick in the air the height keeps the most of [`Jumps::rise`] and the
    /// air time runs. On the ground the ground clock runs, and the first tick there marks the landing
    /// and the jump's length and sets [`race_card_flags::JUMP_TO_JUDGE`]. A landing to judge is held
    /// against the card's bests once the rider has stood [`WatchRules::jump_settle`] on the ground —
    /// every tick from then, since the card's bit stays: the original clears the manager's
    /// [`race_flags::JUMP_JUDGED`] instead.
    pub fn jumps(&mut self, dt: F, card: &mut RaceCard) -> Vec<RaceNotice> {
        use race_card_flags as rf;
        let mut said = Vec::new();
        let now = card.lap.seen.now;
        let flags = &mut card.lap.flags;
        let j = &mut card.jumps;
        if *flags & rf::GROUNDED == 0 {
            j.grounded = F::ZERO;
            if *flags & rf::WAS_GROUNDED != 0 {
                j.takeoff = now;
                j.height = F::ZERO;
                j.count = j.count.wrapping_add(1);
                said.push(RaceNotice::TookOff);
                j.air_time = F::ZERO;
            }
            if lt(j.height, j.rise) {
                j.height = j.rise;
            }
            j.air_time = j.air_time + dt;
            *flags &= !rf::WAS_GROUNDED;
        } else {
            j.grounded = j.grounded + dt;
            if *flags & rf::WAS_GROUNDED == 0 {
                j.landing = now;
                let d = j.landing.sub(j.takeoff);
                j.length = F(fpu::sqrt(fpu::madd(fpu::madda(fpu::mula(d.x(), d.x()), d.y(), d.y()), d.z(), d.z())));
                *flags |= rf::JUMP_TO_JUDGE;
                said.push(RaceNotice::Landed);
            }
            *flags |= rf::WAS_GROUNDED;
        }
        if *flags & rf::JUMP_TO_JUDGE != 0 && le(self.watch.jump_settle, j.grounded) {
            if lt(j.best_length, j.length) {
                j.best_length = j.length;
                said.push(RaceNotice::LongestJump);
            }
            if lt(j.best_height, j.height) {
                j.best_height = j.height;
                said.push(RaceNotice::HighestJump);
            }
            if lt(j.best_air_time, j.air_time) {
                j.best_air_time = j.air_time;
                said.push(RaceNotice::LongestAir);
            }
            self.lap.flags &= !race_flags::JUMP_JUDGED;
        }
        said
    }

    /// The off-track warning, `dt` long, under [`race_flags::OFF_WARNINGS`]. On the track its clocks
    /// are 0 and a showing warning goes. Off it the clock runs; the nag is told whenever its clock is
    /// 0, the clock running on and back to 0 past [`WatchRules::off_nag`]; and once off for
    /// [`WatchRules::off_after`] the warning shows — for good with no blink, else turned over each time
    /// its blink clock runs past [`WatchRules::off_blink`] (and on the tick it starts, when the clock is
    /// still 0).
    pub fn off_warning(&self, dt: F, card: &mut RaceCard) -> Vec<RaceNotice> {
        use race_card_flags as rf;
        let mut said = Vec::new();
        let w = &mut card.warnings;
        let flags = &mut card.lap.flags;
        let mut turned = false;
        if card.lap.on_track != 0 {
            w.off = F::ZERO;
            w.off_blink = F::ZERO;
            w.off_nag = F::ZERO;
            if *flags & rf::OFF_WARNING != 0 {
                turned = true;
                *flags &= !rf::OFF_WARNING;
            }
        } else {
            w.off = w.off + dt;
            if is_zero(w.off_nag) {
                said.push(RaceNotice::OffNag);
            }
            w.off_nag = w.off_nag + dt;
            if !le(w.off_nag, self.watch.off_nag) {
                w.off_nag = F::ZERO;
            }
            if !lt(w.off, self.watch.off_after) {
                if le(self.watch.off_blink, F::ZERO) {
                    if *flags & rf::OFF_WARNING == 0 {
                        turned = true;
                        *flags |= rf::OFF_WARNING;
                    }
                } else {
                    w.off_blink = w.off_blink + dt;
                    if !lt(w.off_blink, self.watch.off_blink) {
                        w.off_blink = F::ZERO;
                    }
                    if is_zero(w.off_blink) {
                        turned = true;
                        *flags ^= rf::OFF_WARNING;
                    }
                }
            }
        }
        if turned {
            said.push(RaceNotice::OffWarning { on: *flags & rf::OFF_WARNING != 0 });
        }
        said
    }

    /// The wrong-way warning, `dt` long, under [`race_flags::WRONG_WAY_WARNINGS`]. A card not taking
    /// part, or whose rider looks along the path's way ahead ([`RaceCard::look`] against
    /// [`RaceCard::ahead`], above 0), has its clocks at 0 and a showing warning goes. Else the clock
    /// runs, and once at [`WatchRules::wrong_after`] (or that below 0) the warning shows — for good with
    /// no blink, else turned over each time its blink clock runs past [`WatchRules::wrong_blink`].
    pub fn wrong_way(&self, dt: F, card: &mut RaceCard) -> Vec<RaceNotice> {
        use race_card_flags as rf;
        let mut said = Vec::new();
        let (l, a) = (card.look, card.ahead);
        let w = &mut card.warnings;
        let flags = &mut card.lap.flags;
        let mut turned = false;
        let along = F(fpu::madd(fpu::madda(fpu::mula(l.x(), a.x()), l.y(), a.y()), l.z(), a.z()));
        if *flags & card_flags::TAKING_PART == 0 || !le(along, F::ZERO) {
            w.wrong = F::ZERO;
            w.wrong_blink = F::ZERO;
            if *flags & rf::WRONG_WAY != 0 {
                turned = true;
                *flags &= !rf::WRONG_WAY;
            }
        } else {
            w.wrong = w.wrong + dt;
            if !lt(w.wrong, self.watch.wrong_after) || lt(self.watch.wrong_after, F::ZERO) {
                if !le(self.watch.wrong_blink, F::ZERO) {
                    w.wrong_blink = w.wrong_blink + dt;
                    if !lt(w.wrong_blink, self.watch.wrong_blink) {
                        w.wrong_blink = F::ZERO;
                    }
                    if is_zero(w.wrong_blink) {
                        turned = true;
                        *flags ^= rf::WRONG_WAY;
                    }
                } else if *flags & rf::WRONG_WAY == 0 {
                    turned = true;
                    *flags |= rf::WRONG_WAY;
                }
            }
        }
        if turned {
            said.push(RaceNotice::WrongWay { on: *flags & rf::WRONG_WAY != 0 });
        }
        said
    }

    /// The computer aim, for a racing card with [`race_card_flags::COMPUTER_AIM`] in place of the
    /// kept-spot aim: `None`, nothing written, unless the rider is on the track and its kept spot names
    /// a node with one after it.
    ///
    /// From the kept spot the aim walks on node by node (each at its start) past nodes whose `+4` word
    /// has bit 0, stopping at the line's node or a path's last node — and from a last node it steps
    /// back to the end of the stretch before. That spot is the card's [`RaceCard::aim`]. From its point
    /// (the rider's own when it has none) the rider looks [`WatchRules::aim_ahead`] along the paths
    /// ([`crate::ai::follow::look_ahead`], at the card's `+0x108` speed): the way is the unit step to
    /// the place found, or else the path's way ahead at the aim's node (none: `(0, 0, 0, 1)`). Within
    /// 10 of the line from the kept spot the point is drawn back along the way by what is left of the
    /// 10. The owner and chain hear the point and the way.
    pub fn computer_aim(&self, card: &mut RaceCard, track: &mut TrackPaths, course: &Course) -> Option<RaceNotice> {
        if card.lap.on_track == 0 {
            return None;
        }
        let kept = card.lap.kept_spot;
        let (p, first) = kept.at()?;
        let len = track.paths[p].nodes.len();
        if first + 1 >= len {
            return None;
        }
        let (mut node, mut along) = (first, kept.along);
        while node + 1 < len && track.paths[p].nodes[node].word_04 & 1 != 0 && course.line_spot.at() != Some((p, node)) {
            node += 1;
            along = F::ZERO;
        }
        if node + 1 == len {
            node -= 1;
            along = F::ONE;
        }
        let mut aim = Spot::on(p, node, along);
        card.aim = aim;
        let now = card.lap.seen.now;
        let mut point = now;
        if !track.spot_point(&mut aim, &mut point) {
            point = now;
        }
        let speed = F(f32::from_bits(card.lap.record_word));
        let draws = [F(f32::from_bits(NULL_DRAW)); 10];
        let mut there = Spot::default();
        let mut ahead = Vf::new(0.0, 0.0, 0.0, 1.0);
        if crate::ai::follow::look_ahead(track, self.watch.aim_ahead, speed, F(-1.0), aim, now, &draws, false, false, &mut there, None) {
            // The place found is never on a path's last node, so its point is always written.
            let mut at = ahead;
            track.spot_point(&mut there, &mut at);
            ahead = unit(at.merge(Dest::XYZ, at.sub(point)));
        } else if !track.path_ahead(aim, &mut ahead) {
            ahead = Vf::new(0.0, 0.0, 0.0, 1.0);
        }
        if lt(card.lap.to_line_kept, AIM_PULL_NEAR) {
            let pull = ahead.mul(Vf::splat((AIM_PULL_NEAR - card.lap.to_line_kept).0));
            point = point.merge(Dest::XYZ, point.sub(pull));
        }
        Some(RaceNotice::Aim { point, ahead })
    }
}

// --- the race's finish (S294) -----------------------------------------------------------------------

/// What the race's finish and its ranking tell the cards' listeners. `card` is the card's index in the
/// list as it stands when told (place order once ranked). The card's owner and its chain hear each,
/// then the manager's listener, as with [`LineNotice`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FinishNotice {
    /// The race is over (told once, to every card in list order, then to the manager's listener).
    Over { card: usize },
    /// The card's time limit ran out.
    TimeUp { card: usize },
    /// The card lost a place to the card now ahead of it (`None` at the head of the list).
    PlaceLost { card: usize, ahead: Option<usize> },
    /// The card gained a place on the card now behind it (`None` at the tail).
    PlaceGained { card: usize, behind: Option<usize> },
    /// The card took the lead. The manager's listeners hear it only when their own gate lets them
    /// (their `+0x10` not above 0, or under their `+0x14`, which they clear): that state is theirs.
    Lead { card: usize },
}

/// `a < b` as `c.olt.s` reads the two words.
fn lt(a: F, b: F) -> bool {
    read(a).0 < read(b).0
}

/// `a <= b` as `c.ole.s` reads the two words.
fn le(a: F, b: F) -> bool {
    read(a).0 <= read(b).0
}

/// Whether a card is still in the race: taking part, neither done nor out of time.
fn racing(flags: u64) -> bool {
    flags & card_flags::TAKING_PART != 0 && flags & (card_flags::OUT | card_flags::TIMED_OUT) == 0
}

impl LapRules {
    /// The race handler's first look each tick: in a race (not a practice or a ghost race) the race is
    /// [`race_flags::OVER`] unless some player's card is still racing — taking part, not done or out of
    /// time, [`card_flags::PLAYER`] or [`card_flags::PLAYER_TOO`], and not
    /// [`card_flags::STANDS_ASIDE`]. `cards` in list order.
    pub fn check_over(&mut self, cards: &[LapCard]) {
        if self.kind == race_kind::PRACTICE || self.kind == race_kind::GHOST_RACE {
            return;
        }
        self.flags |= race_flags::OVER;
        let keeps_open = |f: u64| {
            racing(f)
                && f & (card_flags::PLAYER | card_flags::PLAYER_TOO) != 0
                && f & card_flags::STANDS_ASIDE == 0
        };
        if cards.iter().any(|c| keeps_open(c.flags)) {
            self.flags &= !race_flags::OVER;
        }
    }

    /// A racing card's clocks, after its path and line tests each tick: where it was seen moves on to
    /// where it is now, and then — once the race is over, for a card that has not finished — its finish
    /// is made up from its gap: its race time the leader's (`leader_time`, the list head's race time)
    /// plus its gap, its lap time the gap and its lap's start spread over the laps it had left, a best
    /// lap if that is quicker (or none yet) and no quicker than the race time over the race's laps
    /// allows, and the card done on the race's laps. A card still racing runs its race clock (not in a
    /// ghost race while behind its line) and its lap clock (not while behind its line); a fast-lap
    /// attack runs the attack clock.
    pub fn clocks(&self, dt: F, card: &mut LapCard, leader_time: F) {
        card.seen.last = card.seen.last.merge(Dest::XYZ, card.seen.now);
        let out = card.flags & card_flags::OUT != 0;
        if self.kind != race_kind::GHOST_RACE && self.flags & race_flags::OVER != 0 && !out {
            card.race_time = F(fpu::add(leader_time.0, card.gap.0));
            let left = F(fpu::from_i32(self.laps.wrapping_sub(card.laps)));
            card.lap_time = F(fpu::div(fpu::add(card.gap.0, card.lap_start.0), left.0));
            if lt(card.lap_time, card.best_lap) || is_zero(card.best_lap) {
                card.best_lap = card.lap_time;
            }
            let laps = F(fpu::from_i32(self.laps));
            if lt(card.race_time, F(fpu::mul(laps.0, card.best_lap.0))) {
                card.best_lap = F(fpu::div(card.race_time.0, laps.0));
            }
            card.laps = self.laps;
            card.flags |= card_flags::OUT;
        } else if !out {
            let behind = card.flags & card_flags::BEHIND_LINE != 0;
            if self.kind != race_kind::GHOST_RACE || !behind {
                card.race_time = F(fpu::add(card.race_time.0, dt.0));
            }
            if !behind {
                card.lap_clock = F(fpu::add(card.lap_clock.0, dt.0));
            }
        }
        if self.kind == race_kind::FAST_LAP && card.flags & card_flags::ATTACK_CLOCK != 0 {
            card.attack_clock = F(fpu::add(card.attack_clock.0, dt.0));
        }
    }

    /// A card's time limit, once a tick: while the race has time limits and the card has time left, a
    /// racing card's runs down (unless [`card_flags::CLOCK_HELD`]); at 0 the card is
    /// [`card_flags::TIMED_OUT`] (true: tell it [`FinishNotice::TimeUp`]).
    pub fn time_limit(&self, dt: F, card: &mut LapCard) -> bool {
        if le(self.time_limit, F::ZERO) || le(card.time_left, F::ZERO) || !racing(card.flags) {
            return false;
        }
        if card.flags & card_flags::CLOCK_HELD == 0 {
            card.time_left = F(fpu::sub(card.time_left.0, dt.0));
        }
        if !le(card.time_left, F::ZERO) {
            return false;
        }
        card.flags |= card_flags::TIMED_OUT;
        card.time_left = F::ZERO;
        true
    }

    /// The race handler's close each tick, after every card's own work. Once a player's card is
    /// [`race_flags::PLAYER_DONE`] the finish countdown runs (not in a ghost race, not once over, and
    /// only with a wait set): when it has run its wait the race is [`race_flags::OVER`] and every card
    /// done. The first tick the race is over its end is told: each card in list order whose next card's
    /// race time is below its own pushes the next one's to its own plus one `rand()` scaled to `[0, 1)`
    /// (so the times run in list order), and every card hears [`FinishNotice::Over`]. Then a ghost race
    /// not yet finished measures each card's gap to its ghost (`ghosts`, the card's owner's ghost card
    /// where it has one; [`LapRules::ghost_gap`]); any other race ranks the cards if it ranks them
    /// ([`race_flags::RANKED`]; [`LapRules::rank`]) and, unless a card has finished, measures the gaps
    /// ([`gaps`]). `cards` in list order, and not empty (with none the handler does nothing at all).
    pub fn close<T: AsRef<LapCard> + AsMut<LapCard>>(
        &mut self,
        dt: F,
        cards: &mut Vec<T>,
        ghosts: &[Option<&LapCard>],
        rng: &mut Rng,
    ) -> Vec<FinishNotice> {
        let mut said = Vec::new();
        if self.kind != race_kind::GHOST_RACE
            && self.flags & race_flags::PLAYER_DONE != 0
            && self.flags & race_flags::OVER == 0
            && !le(self.finish_wait, F::ZERO)
        {
            if lt(self.finish_clock, self.finish_wait) {
                self.finish_clock = F(fpu::add(self.finish_clock.0, dt.0));
            } else {
                self.flags |= race_flags::OVER;
                for c in cards.iter_mut() {
                    c.as_mut().flags |= card_flags::OUT;
                }
            }
        }
        if self.flags & race_flags::OVER != 0 && self.flags & race_flags::OVER_TOLD == 0 {
            self.flags |= race_flags::OVER_TOLD;
            for k in 0..cards.len() {
                if k + 1 < cards.len() && !le(cards[k].as_ref().race_time, cards[k + 1].as_ref().race_time) {
                    let draw = rng.unit();
                    cards[k + 1].as_mut().race_time = F(fpu::add(cards[k].as_ref().race_time.0, draw.0));
                }
                said.push(FinishNotice::Over { card: k });
            }
        }
        if self.kind == race_kind::GHOST_RACE {
            if self.flags & race_flags::FINISHED == 0 {
                for (c, g) in cards.iter_mut().zip(ghosts) {
                    if let Some(g) = g {
                        Self::ghost_gap(c.as_mut(), g);
                    }
                }
            }
        } else {
            if self.flags & race_flags::RANKED != 0 {
                said.extend(Self::rank(cards));
            }
            if self.flags & race_flags::FINISHED == 0 {
                gaps(cards);
            }
        }
        said
    }

    /// The ranking: the cards sorted by how far into the race they are, furthest first, and each given
    /// its place. The sort is the original's own, a pass per place that pulls any card further on than
    /// the one in the place up into it — stepping over the card after the one it pulled, and leaving a
    /// done card where it stands (with what is behind it). Then each card's place is counted from 1: a
    /// card further back than before hears [`FinishNotice::PlaceLost`] (the card ahead of it), one
    /// further on [`FinishNotice::PlaceGained`] (the card behind it), and a new leader
    /// [`FinishNotice::Lead`]. A card with no place yet (0) is told nothing but the lead.
    pub fn rank<T: AsRef<LapCard> + AsMut<LapCard>>(cards: &mut Vec<T>) -> Vec<FinishNotice> {
        rank_by(cards, |p, q| lt(p.progress, q.progress))
    }

    /// A ghost race's gap: a player's card, while its lap is no slower than its ghost's best and the
    /// ghost is taking part, is as far behind the ghost as the race time it took to get where it is,
    /// less the ghost's time to get there at the ghost's pace (0 while the ghost has gone nowhere).
    pub fn ghost_gap(card: &mut LapCard, ghost: &LapCard) {
        if card.flags & card_flags::PLAYER == 0
            || ghost.flags & card_flags::TAKING_PART == 0
            || !le(card.lap_clock, ghost.best_lap)
        {
            return;
        }
        card.gap = if lt(F::ZERO, ghost.progress) {
            behind(card, ghost.race_time, fpu::div(1.0, ghost.progress.0))
        } else {
            F::ZERO
        };
    }
}

/// How far behind the pace a card is: its race time less the time the pace (`per_foot` seconds a
/// foot, over `pace_time`'s whole) takes to its progress.
fn behind(card: &LapCard, pace_time: F, per_foot: f32) -> F {
    F(fpu::sub(card.race_time.0, fpu::mul(per_foot, fpu::mul(pace_time.0, card.progress.0))))
}

/// The gaps, each tick of a race nobody has finished: every card behind the leader not yet done is as
/// far behind as its race time less the leader's time to its progress at the leader's pace (none
/// below 0; with the leader nowhere yet, its race time); the leader's own gap is the second card's,
/// negated (0 alone). `cards` in list order, not empty.
pub fn gaps<T: AsRef<LapCard> + AsMut<LapCard>>(cards: &mut [T]) {
    let Some((lead, rest)) = cards.split_first_mut() else { return };
    let lead = lead.as_mut();
    let per_foot = if lt(F::ZERO, lead.progress) { fpu::div(1.0, lead.progress.0) } else { 0.0 };
    for c in rest.iter_mut() {
        let c = c.as_mut();
        if c.flags & card_flags::OUT == 0 {
            c.gap = behind(c, lead.race_time, per_foot);
            if lt(c.gap, F::ZERO) {
                c.gap = F::ZERO;
            }
        }
    }
    lead.gap = match rest.first() {
        Some(second) => F(fpu::neg(second.as_ref().gap.0)),
        None => F::ZERO,
    };
}

// --- the track's race file (S13e) -------------------------------------------------------------------

/// What a gate is when the original makes one, before anything is read into it: no flags, its three
/// directions zero with `w` 1, no width or height, and a reach of −1 (test at any distance).
impl Gate {
    pub fn new() -> Gate {
        let zero = Vf([0.0, 0.0, 0.0, 1.0]);
        Gate { flags: 0, centre: zero, normal: zero, across: zero, width: F::ZERO, height: F::ZERO, reach_sq: F(-1.0) }
    }
}

impl Default for Gate {
    fn default() -> Gate {
        Gate::new()
    }
}

/// The two race files a race activity loads, as its setup names them: `Tracks\<track>\<file>`, where
/// the file is the activity settings' `TDF` (the race's own) or `AITDF` (the AI's), and when the
/// setting is missing or empty, `<track>.tdf` or `<track>AI.tdf`. `track` is the world's track name as
/// the game holds it (`sx01`). No activity file on the disc sets either key, so every race track
/// loads `<track>.tdf` and `<track>AI.tdf` from its second resource (`Tracks\<track>_2.res`, whose
/// members are lower case: the lookup ignores case).
///
/// Both are [`TrackFile`]s, read by the same reader into two track objects, and both are stood on the
/// ground the same way ([`TrackFile::snap_to_ground`], then the line's and the grid gate's centres).
/// The first is the race's: a start run and the lap, which the cards, gates and the avoidance's edge
/// use. The second is the AI riders' web of branching lines (`crate::ai::path`): many more paths, each
/// linking on to one or more others, with no checkpoints. It carries a grid gate and a finish line of
/// its own too (only nat01's has a third gate). The second is loaded only when the first was; a
/// missing second file leaves the activity without one, and the load reports failure.
pub fn race_file_names(track: &str, tdf: Option<&str>, ai_tdf: Option<&str>) -> [String; 2] {
    let pick = |set: Option<&str>, tail: &str| match set {
        Some(s) if !s.is_empty() => s.to_string(),
        _ => format!("{track}{tail}"),
    };
    [format!("Tracks\\{track}\\{}", pick(tdf, ".tdf")), format!("Tracks\\{track}\\{}", pick(ai_tdf, "AI.tdf"))]
}

/// A track's race file (`tracks\<track>\<track>.tdf`, in the track's second resource,
/// `Tracks\<track>_2.res`), as the track object reads it: the riders' paths round the course, and the
/// gates the race activity starts from. The AI's file (`<track>AI.tdf`) is read the same way; see
/// [`race_file_names`] for what each holds.
///
/// The file is a run of records, each a tag byte and its little-endian words; [`TrackFile::parse`]
/// takes them in order, as the original does, so a scale or an offset applies to the points after it.
/// Points are stored `offset + raw × scale` (`y` only scaled); a gate's across direction is
/// normalised and its width scaled, its normal kept as written.
#[derive(Clone, Debug, PartialEq)]
pub struct TrackFile {
    /// The x and z offsets every point is moved by (`+0x80`, `+0x88`). The original never sets them
    /// before reading: a file without them gets whatever the object's memory held. The port starts
    /// them at 0.
    pub offset_x: F,
    pub offset_z: F,
    /// The scale every point and gate width is multiplied by (`+0x90`), 1 until the file sets it.
    pub scale: F,
    /// Tag `0x29`'s word (`+0x34`).
    pub word_34: u32,
    /// The paths, by index (`+0x50`, count `+0x40`); a slot the file names no path for is `None`.
    pub paths: Vec<Option<TrackPath>>,
    /// How many nodes and checkpoints the file made (`+0x44`, `+0x48`): every one, including those a
    /// path read again left behind. Each node and checkpoint's id is the count before it.
    pub nodes_made: i32,
    pub checkpoints_made: i32,
    /// The gates: the grid's (`+0x58`, tag `0x0f`), the finish line's (`+0x5c`, tag `0x10`) and a third
    /// (`+0x60`, tag `0x19`). Each is [`flags`] 3 and 150 high once the file is read.
    pub grid: Option<Gate>,
    pub line: Option<Gate>,
    pub third: Option<Gate>,
    /// Tags `0x13`–`0x16` and `0x28` (`+0x64`..`+0x74`), the object's defaults 100, 0.9, 1.5, 0.5 and
    /// 4 until the file sets them. What reads them is not ported.
    pub tunables: [F; 5],
}

/// One path of a [`TrackFile`]: a record of `0x30` bytes.
#[derive(Clone, Debug, PartialEq)]
pub struct TrackPath {
    /// The flags (`+0`): the file's word with `0xc1` set.
    pub flags: u32,
    /// The length (`+8`): the sum of its nodes' spans, in the order they were read.
    pub length: F,
    /// Tag `0x18`'s word (`+0xc`).
    pub word_0c: u32,
    /// Its nodes, in order (the list at `+0x10`, last `+0x14`).
    pub nodes: Vec<PathNode>,
    /// The paths it leads on to (`+0x2c`, count `+0x18`), or `None` if the file gave it no links.
    pub links: Option<Vec<Link>>,
    /// The checkpoint count the file gives (`+0x20`), and its checkpoints (the list at `+0x24`).
    pub checkpoint_count: i32,
    pub checkpoints: Vec<Checkpoint>,
}

/// One node of a path: a record of `0x60` bytes.
#[derive(Clone, Debug, PartialEq)]
pub struct PathNode {
    /// Its id (`+0`).
    pub id: i32,
    /// Tag `0x17`'s word (`+4`). The computer aim walks on past a node with bit 0 set.
    pub word_04: u32,
    /// Its three points (`+0x10`, `+0x20`, `+0x30`; tags 9, `0xa`, `0xb`), `w` 0. The first is the
    /// path's own line.
    pub points: [Vf; 3],
    /// The flat (xz) distance from its first point to the next node's (`+0x40`), 0 on the last.
    pub span: F,
    /// Tags `0x12`, `0x1a`, `0x1b` (`+0x44`, `+0x48`, `+0x4c`); the first is −1 until set.
    pub word_44: u32,
    pub word_48: u32,
    pub word_4c: u32,
}

/// Where a path's link leads once the file is read: a path by its index (whose slot may be empty), or
/// the number as the file wrote it when that is no index (only the path count itself passes the
/// reader's check).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Link {
    Path(usize),
    Raw(i32),
}

/// One checkpoint of a path: a record of `0x24` bytes.
#[derive(Clone, Debug, PartialEq)]
pub struct Checkpoint {
    /// Its id (`+0`).
    pub id: i32,
    /// Tags `0x21`, `0x20`, `0x1e`, `0x1f` (`+4`, `+8`, `+0xc`, `+0x10`).
    pub word_04: u32,
    pub word_08: u32,
    pub word_0c: u32,
    pub word_10: u32,
    /// Its parts, in order (the list at `+0x14`, last `+0x18`).
    pub parts: Vec<CheckPart>,
}

/// One part of a checkpoint: a record of `0x40` bytes.
#[derive(Clone, Debug, PartialEq)]
pub struct CheckPart {
    /// Tag `0x23`'s word (`+4`).
    pub word_04: u32,
    /// Its point (`+0x10`, tag `0x24`), `w` 0.
    pub point: Vf,
    /// The flat distance from its point to the next part's (`+0x20`), 0 on the last.
    pub span: F,
    /// Tags `0x25`, `0x26` (`+0x24`, `+0x28`).
    pub word_24: u32,
    pub word_28: u32,
}

/// Why [`TrackFile::parse`] gave up. The ones the original answers by failing the load say so; the
/// others are files on which the original reads or writes memory it never allocated, which the port
/// does not imitate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    /// The original fails the load (a count below 1, a path index out of range, a path record with no
    /// path, a negative count, a link out of range).
    Fails,
    /// A record before the one it hangs off: a path record before any path, a checkpoint before any
    /// path, a part's point in a checkpoint with no parts, no path count at all.
    Stray,
    /// A record running past the end of the file.
    Truncated,
    /// A link at the index one past the path's links, which the original's check lets through and
    /// writes past the end of the array.
    PastLinks,
}

/// Where the next record of a list is hooked in: the list's head, or the last record's next.
#[derive(Clone, Copy)]
enum Hook {
    None,
    Head(usize),
    After(usize),
}

struct Record {
    rec: Checkpoint,
    next: Option<usize>,
    parts: Option<usize>,
    last_part: Option<usize>,
}

struct Part {
    part: CheckPart,
    next: Option<usize>,
    before: Option<usize>,
}

struct PathRec {
    path: TrackPath,
    checkpoints: Option<usize>,
}

struct Words<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl Words<'_> {
    fn word(&mut self) -> Result<u32, Refused> {
        let w = self.bytes.get(self.at..self.at + 4).ok_or(Refused::Truncated)?;
        self.at += 4;
        Ok(u32::from_le_bytes([w[0], w[1], w[2], w[3]]))
    }
    fn f(&mut self) -> Result<F, Refused> {
        Ok(F(f32::from_bits(self.word()?)))
    }
}

/// The flat length of `a − b`: a VU subtract, then `mula` x, `madd` z and a square root.
fn flat_span(a: Vf, b: Vf) -> F {
    let d = a.sub(b);
    F(fpu::sqrt(fpu::madd(fpu::mula(d.x(), d.x()), d.z(), d.z())))
}

impl TrackFile {
    /// The track object as its constructor leaves it, before a file is read.
    pub fn new() -> TrackFile {
        TrackFile {
            offset_x: F::ZERO,
            offset_z: F::ZERO,
            scale: F::ONE,
            word_34: 0,
            paths: Vec::new(),
            nodes_made: 0,
            checkpoints_made: 0,
            grid: None,
            line: None,
            third: None,
            tunables: [F(100.0), F(0.9), F(1.5), F(0.5), F(4.0)],
        }
    }

    /// A point as the reader stores it: `offset + raw × scale` on x and z, `raw × scale` on y.
    fn place(&self, x: F, y: F, z: F) -> [F; 3] {
        let s = self.scale.0;
        [
            F(fpu::add(self.offset_x.0, fpu::mul(x.0, s))),
            F(fpu::mul(y.0, s)),
            F(fpu::add(self.offset_z.0, fpu::mul(z.0, s))),
        ]
    }

    fn point(&self, w: &mut Words) -> Result<Vf, Refused> {
        let (x, y, z) = (w.f()?, w.f()?, w.f()?);
        let [x, y, z] = self.place(x, y, z);
        Ok(Vf([x.0, y.0, z.0, 0.0]))
    }

    /// A gate record: centre, normal and across, three words each, and the width.
    fn gate(&self, w: &mut Words) -> Result<Gate, Refused> {
        let mut v = [F::ZERO; 10];
        for x in v.iter_mut() {
            *x = w.f()?;
        }
        let mut g = Gate::new();
        g.normal = Vf([v[3].0, v[4].0, v[5].0, 1.0]);
        g.across = crate::air::normalize(Vf([v[6].0, v[7].0, v[8].0, 1.0]));
        g.width = F(fpu::mul(v[9].0, self.scale.0));
        let [x, y, z] = self.place(v[0], v[1], v[2]);
        g.centre = Vf([x.0, y.0, z.0, 1.0]);
        g.flags = 3;
        Ok(g)
    }

    /// Read a race file, record by record, as the track object's loader does.
    ///
    /// The reader stops when a tag byte is the file's last: a record with no words there is never
    /// taken. Unknown tags are skipped (their byte only). Reading a path's index again makes a new,
    /// empty path in its slot; reading the path count again empties every slot. Once the records are
    /// read, each link that names a path index is turned into that path, and every gate is made 150
    /// high.
    pub fn parse(bytes: &[u8]) -> Result<TrackFile, Refused> {
        let mut t = TrackFile::new();
        let mut w = Words { bytes, at: 0 };
        // The path records, the slots naming them, and the current one.
        let mut paths: Vec<PathRec> = Vec::new();
        let mut slots: Option<Vec<Option<usize>>> = None;
        let mut cur: Option<usize> = None;
        let mut records: Vec<Record> = Vec::new();
        let mut parts: Vec<Part> = Vec::new();
        let mut record_hook = Hook::None;
        let mut part_hook = Hook::None;
        let mut record: Option<usize> = None;
        let mut part: Option<usize> = None;
        let mut link_count = 0i32;
        loop {
            let Some(&tag) = bytes.get(w.at) else { break };
            w.at += 1;
            if w.at >= bytes.len() {
                break;
            }
            let count = slots.as_ref().map_or(0, |s| s.len() as i32);
            match tag {
                0x01 => {
                    let n = w.word()? as i32;
                    if n < 1 {
                        return Err(Refused::Fails);
                    }
                    slots = Some(vec![None; n as usize]);
                }
                0x02 => t.offset_x = w.f()?,
                0x03 => t.offset_z = w.f()?,
                0x04 => t.scale = w.f()?,
                0x29 => t.word_34 = w.word()?,
                0x05 => {
                    let k = w.word()? as i32;
                    if k < 0 || k >= count {
                        return Err(Refused::Fails);
                    }
                    paths.push(PathRec {
                        path: TrackPath {
                            flags: 0,
                            length: F::ZERO,
                            word_0c: 0,
                            nodes: Vec::new(),
                            links: None,
                            checkpoint_count: 0,
                            checkpoints: Vec::new(),
                        },
                        checkpoints: None,
                    });
                    let p = paths.len() - 1;
                    slots.as_mut().expect("a count")[k as usize] = Some(p);
                    cur = Some(p);
                    record_hook = Hook::Head(p);
                }
                0x06 | 0x07 | 0x18 | 0x08 | 0x0d | 0x1c => {
                    let p = cur.ok_or(Refused::Stray)?;
                    let path = &mut paths[p].path;
                    match tag {
                        0x06 => path.flags = w.word()? | 0xc1,
                        0x07 => {
                            w.word()?;
                        }
                        0x18 => path.word_0c = w.word()?,
                        0x08 => {
                            path.nodes.push(PathNode {
                                id: t.nodes_made,
                                word_04: 0,
                                points: [Vf::ZERO; 3],
                                span: F::ZERO,
                                word_44: 0xbf80_0000,
                                word_48: 0,
                                word_4c: 0,
                            });
                            t.nodes_made = t.nodes_made.wrapping_add(1);
                        }
                        0x0d => {
                            let n = w.word()? as i32;
                            if n < 0 {
                                return Err(Refused::Fails);
                            }
                            path.links = Some(vec![Link::Raw(0); n as usize]);
                            link_count = n;
                        }
                        _ => {
                            path.checkpoint_count = w.word()? as i32;
                            record_hook = Hook::Head(p);
                            if path.checkpoint_count < 0 {
                                return Err(Refused::Fails);
                            }
                        }
                    }
                }
                0x17 | 0x09 | 0x0a | 0x0b | 0x12 | 0x1a | 0x1b => {
                    let p = cur.ok_or(Refused::Stray)?;
                    if paths[p].path.nodes.is_empty() {
                        return Err(Refused::Fails);
                    }
                    let value = match tag {
                        0x09 | 0x0a | 0x0b => None,
                        _ => Some(w.word()?),
                    };
                    let point = match tag {
                        0x09 | 0x0a | 0x0b => Some(t.point(&mut w)?),
                        _ => None,
                    };
                    let path = &mut paths[p].path;
                    let last = path.nodes.len() - 1;
                    let node = &mut path.nodes[last];
                    match (tag, value, point) {
                        (0x17, Some(v), _) => node.word_04 = v,
                        (0x12, Some(v), _) => node.word_44 = v,
                        (0x1a, Some(v), _) => node.word_48 = v,
                        (0x1b, Some(v), _) => node.word_4c = v,
                        (0x0a, _, Some(at)) => node.points[1] = at,
                        (0x0b, _, Some(at)) => node.points[2] = at,
                        (_, _, Some(at)) => {
                            node.points[0] = at;
                            if last > 0 {
                                let span = flat_span(at, path.nodes[last - 1].points[0]);
                                path.nodes[last - 1].span = span;
                                path.length = F(fpu::add(path.length.0, span.0));
                            }
                        }
                        _ => unreachable!(),
                    }
                }
                0x0c => {
                    w.word()?;
                }
                0x1d => {
                    records.push(Record {
                        rec: Checkpoint {
                            id: t.checkpoints_made,
                            word_04: 0,
                            word_08: 0,
                            word_0c: 0,
                            word_10: 0,
                            parts: Vec::new(),
                        },
                        next: None,
                        parts: None,
                        last_part: None,
                    });
                    let r = records.len() - 1;
                    t.checkpoints_made = t.checkpoints_made.wrapping_add(1);
                    match record_hook {
                        Hook::None => return Err(Refused::Stray),
                        Hook::Head(p) => paths[p].checkpoints = Some(r),
                        Hook::After(q) => records[q].next = Some(r),
                    }
                    record_hook = Hook::After(r);
                    part_hook = Hook::Head(r);
                    record = Some(r);
                }
                0x21 | 0x1e | 0x1f | 0x20 => {
                    let r = record.ok_or(Refused::Fails)?;
                    let v = w.word()?;
                    let rec = &mut records[r].rec;
                    match tag {
                        0x21 => rec.word_04 = v,
                        0x1e => rec.word_0c = v,
                        0x1f => rec.word_10 = v,
                        _ => rec.word_08 = v,
                    }
                }
                0x22 => {
                    let r = record.ok_or(Refused::Fails)?;
                    parts.push(Part {
                        part: CheckPart { word_04: 0, point: Vf::ZERO, span: F::ZERO, word_24: 0, word_28: 0 },
                        next: None,
                        before: records[r].last_part,
                    });
                    let s = parts.len() - 1;
                    match part_hook {
                        Hook::None => return Err(Refused::Stray),
                        Hook::Head(q) => records[q].parts = Some(s),
                        Hook::After(q) => parts[q].next = Some(s),
                    }
                    part_hook = Hook::After(s);
                    records[r].last_part = Some(s);
                    part = Some(s);
                }
                0x23 | 0x25 | 0x26 => {
                    let s = part.ok_or(Refused::Fails)?;
                    let v = w.word()?;
                    let it = &mut parts[s].part;
                    match tag {
                        0x23 => it.word_04 = v,
                        0x25 => it.word_24 = v,
                        _ => it.word_28 = v,
                    }
                }
                0x24 => {
                    let (Some(s), Some(r)) = (part, record) else { return Err(Refused::Fails) };
                    parts[s].part.point = t.point(&mut w)?;
                    let last = records[r].last_part.ok_or(Refused::Stray)?;
                    if let Some(before) = parts[last].before {
                        parts[before].part.span = flat_span(parts[last].part.point, parts[before].part.point);
                    }
                }
                0x0e => {
                    let p = cur.ok_or(Refused::Stray)?;
                    if paths[p].path.links.is_none() {
                        return Err(Refused::Fails);
                    }
                    let (c, v) = (w.word()? as i32, w.word()? as i32);
                    if c < 0 || link_count < c || v < 0 || count < v {
                        return Err(Refused::Fails);
                    }
                    let links = paths[p].path.links.as_mut().expect("links");
                    match links.get_mut(c as usize) {
                        Some(l) => *l = Link::Raw(v),
                        None => return Err(Refused::PastLinks),
                    }
                }
                0x0f => t.grid = Some(t.gate(&mut w)?),
                0x10 => t.line = Some(t.gate(&mut w)?),
                0x19 => t.third = Some(t.gate(&mut w)?),
                0x13 => t.tunables[0] = w.f()?,
                0x14 => t.tunables[1] = w.f()?,
                0x15 => t.tunables[2] = w.f()?,
                0x16 => t.tunables[3] = w.f()?,
                0x28 => t.tunables[4] = w.f()?,
                _ => {}
            }
        }
        let slots = slots.ok_or(Refused::Stray)?;
        let count = slots.len() as i32;
        let mut out: Vec<Option<TrackPath>> = Vec::with_capacity(slots.len());
        for slot in &slots {
            out.push(slot.map(|p| {
                let mut path = paths[p].path.clone();
                if let Some(links) = path.links.as_mut() {
                    for l in links.iter_mut() {
                        if let Link::Raw(v) = *l {
                            if (0..count).contains(&v) {
                                *l = Link::Path(v as usize);
                            }
                        }
                    }
                }
                let mut r = paths[p].checkpoints;
                while let Some(k) = r {
                    let mut rec = records[k].rec.clone();
                    let mut s = records[k].parts;
                    while let Some(j) = s {
                        rec.parts.push(parts[j].part.clone());
                        s = parts[j].next;
                    }
                    path.checkpoints.push(rec);
                    r = records[k].next;
                }
                path
            }));
        }
        t.paths = out;
        for g in [&mut t.grid, &mut t.line, &mut t.third].into_iter().flatten() {
            g.height = F(150.0);
        }
        Ok(t)
    }

    /// Stand the file's paths and gates on the ground, as the race activity's load does once the file
    /// is read (S296). `terrain` is the world's terrain, which only the terrain answers (the props are
    /// not asked); `None` is a world with no terrain, which leaves every node at height 0.
    ///
    /// Every node's three points are dropped to height 0 and then taken to the terrain under them, and
    /// a point the terrain answers below 0 is put back at 0. A point the terrain does not reach (off
    /// its field) stays at 0, as the original's query leaves it where it was. Then the finish line's
    /// centre and the grid gate's are taken to the terrain, as they are, with no floor; the third gate
    /// stays as read.
    ///
    /// A node whose `word_04` carries `0x80` is one the original goes on to raise onto the scene's
    /// props: a downward sweep from 900 above each of its points, which lifts the node's *first*
    /// point to the highest prop it meets — all three sweeps write the first point's height (the
    /// original passes the same address each time). Those nodes are returned, as (path index, node
    /// index) pairs, after their terrain snap, for [`TrackFile::raise_on_props`] (S296a), which the
    /// original runs on each one as the walk reaches it; sx01's file has none.
    pub fn snap_to_ground(&mut self, mut terrain: Option<&mut dyn crate::world::World>) -> Vec<(usize, usize)> {
        let mut raise = Vec::new();
        for (k, path) in self.paths.iter_mut().enumerate() {
            let Some(path) = path else { continue };
            for (n, node) in path.nodes.iter_mut().enumerate() {
                for p in node.points.iter_mut() {
                    p.0[1] = 0.0;
                }
                if let Some(t) = terrain.as_deref_mut() {
                    for p in node.points.iter_mut() {
                        ground_y(t, p);
                        // `c.lt.s` reads a denormal as zero: a tiny negative height stays as it is.
                        if F::from_bits(p.y().to_bits()) < F::ZERO {
                            p.0[1] = 0.0;
                        }
                    }
                }
                if node.word_04 & 0x80 != 0 {
                    raise.push((k, n));
                }
            }
        }
        if let Some(t) = terrain {
            for g in [&mut self.line, &mut self.grid].into_iter().flatten() {
                ground_y(t, &mut g.centre);
            }
        }
        raise
    }

    /// Raise the nodes [`TrackFile::snap_to_ground`] handed back onto the scene's props, as the race
    /// activity's load does once a flagged node is on the terrain (S296a).
    ///
    /// For each of the node's three points in turn, a probe 1000 long points straight down from 900
    /// above the point, in a bundle whose sphere is centred on the point with radius 1000. The search
    /// grid gathers what is near it (the put-back's own gather and per-object sweep,
    /// [`back_search::query_each`]: a fresh search each time, since the probe's reach is past its
    /// bound), and every mesh prop the probe meets lifts the height to its hit point's when that is
    /// higher. The height is the node's *first* point's on all three sweeps, so the second and third
    /// points never move off the terrain, while their own sweeps can still lift the first. A placed
    /// group the search gathers changes nothing.
    ///
    /// The props are the world's as they stand at the race's load: the scene's collision meshes and the
    /// knockable props' ([`knockable_meshes`]), where their models stand.
    ///
    /// [`back_search::query_each`]: crate::back_search::query_each
    pub fn raise_on_props(&mut self, nodes: &[(usize, usize)], scene: crate::back_search::Scene<'_>) {
        for &(k, n) in nodes {
            let Some(node) = self.paths.get_mut(k).and_then(|p| p.as_mut()).and_then(|p| p.nodes.get_mut(n)) else { continue };
            for i in 0..3 {
                let at = node.points[i];
                let mut bundle = crate::collide::Bundle { count: 1, centre: at, radius: F(1000.0), ..Default::default() };
                bundle.probes[0] = crate::collide::Probe {
                    origin: Vf::new(at.x(), (F(at.y()) + F(900.0)).0, at.z(), 0.0),
                    dir: Vf::new(0.0, -1.0, 0.0, 0.0),
                    length: F(1000.0),
                };
                let mut cache = crate::back_search::Cache::default();
                let mut found = crate::collide::Record::new();
                let y = &mut node.points[0].0[1];
                crate::back_search::query_each(scene, &bundle, &mut cache, crate::back_search::Race::default(), &mut found, |(_, record)| {
                    let hit = record.point[0].y();
                    // `c.lt.s`: both heights read as FPU operands, a denormal as zero.
                    if F::from_bits(y.to_bits()) < F::from_bits(hit.to_bits()) {
                        *y = hit;
                    }
                });
            }
        }
    }
}

/// The knockable props' collidable meshes as the race activity's load finds them (S296a): each body
/// with a collision object and an `f.col`, stood where its node stands it ([`PropSet::matrix`]) —
/// at the load, where the scene put its model. The prop raise ([`TrackFile::raise_on_props`]) searches
/// them with the scene's collision meshes: on sx20 a hay bale lifts a node.
///
/// [`PropSet::matrix`]: crate::prop_set::PropSet::matrix
pub fn knockable_meshes(set: &crate::prop_set::PropSet) -> Vec<crate::world::Prop> {
    let mut out = Vec::new();
    for (coll, shapes) in set.collections.iter().zip(set.shapes.iter()) {
        for (object, mesh) in coll.objects.iter().zip(shapes) {
            if let Some(mesh) = mesh.as_ref().filter(|_| object.collision.is_some()) {
                out.push(crate::world::Prop::on(mesh.clone(), &crate::prop_set::PropSet::matrix(&object.node)));
            }
        }
    }
    out
}

/// The world's ground query on a point in place: it takes the surface's height where the terrain
/// reaches, and is left as it was where it does not.
fn ground_y(terrain: &mut dyn crate::world::World, p: &mut Vf) {
    if terrain.keeps(*p) {
        p.0[1] = terrain.ground(*p).0.y();
    }
}

impl Default for TrackFile {
    fn default() -> TrackFile {
        TrackFile::new()
    }
}

/// Where two flat lines cross: the line from `a` along `d` and the line from `b` along `e` (x and z).
/// The fractions along each, `(t, s)`, or `None` when they run parallel. The determinant goes through
/// the FPU accumulator (`mula`, `msub`), as does `t`'s numerator; `s` is measured on whichever of
/// `e`'s lanes is not zero, x first.
fn flat_crossing(a: (F, F), d: (F, F), b: (F, F), e: (F, F)) -> Option<(F, F)> {
    use ps2_float::fpu::Acc;
    let det = Acc::mula(d.1, e.0).msub(e.1, d.0);
    if det == F::ZERO {
        return None;
    }
    let t = Acc::mula(e.0, b.1 - a.1).madd(e.1, a.0 - b.0) / det;
    let s = if e.0 == F::ZERO { (a.1 + d.1 * t - b.1) / e.1 } else { (a.0 + d.0 * t - b.0) / e.0 };
    Some((t, s))
}

impl TrackPaths {
    /// The spot a gate stands on: where the gate's bottom edge, from one end of its width to the other
    /// on the flat, crosses a stretch of path (the first points of two nodes in a row).
    ///
    /// The paths are walked depth first from path 0 along their links, one route-pool entry per path on
    /// the walk's stack, as [`TrackPaths::mark_reached`] walks them (no path is left out for its flags).
    /// On each path the first stretch the edge crosses, both fractions in 0..1, gives the spot, `along`
    /// the stretch's fraction; a later path's crossing replaces an earlier one's. The walk's
    /// [`path_flags::OPENED`] marks come off every path when it ends.
    ///
    /// With no crossing the answer is the path spot nearest the gate's centre
    /// ([`crate::ai::follow::spot`], every stretch), and `out` is what that leaves. False, `out`
    /// untouched, with no paths or an empty pool at the start; false too, `out` untouched and the
    /// walk's entries and marks left where they are, when the pool runs dry halfway.
    pub fn gate_spot(&mut self, gate: &Gate, out: &mut Spot) -> bool {
        if self.paths.is_empty() || self.free_routes == 0 {
            return false;
        }
        self.free_routes -= 1;
        let (dx, dz) = (F(gate.across.x()) * gate.width, F(gate.across.z()) * gate.width);
        let a = (F(gate.centre.x()) - F(0.5) * dx, F(gate.centre.z()) - F(0.5) * dz);
        let mut found = None;
        let mut stack = vec![0];
        while let Some(&p) = stack.last() {
            if self.paths[p].flags & path_flags::OPENED != 0 {
                stack.pop();
                self.free_routes += 1;
                continue;
            }
            self.paths[p].flags |= path_flags::OPENED;
            let nodes = &self.paths[p].nodes;
            for i in 0..nodes.len().saturating_sub(1) {
                let (b, n) = (nodes[i].points[0], nodes[i + 1].points[0]);
                let e = (F(n.x()) - F(b.x()), F(n.z()) - F(b.z()));
                let Some((t, s)) = flat_crossing(a, (dx, dz), (F(b.x()), F(b.z())), e) else { continue };
                if t < F::ZERO || !(t <= F(1.0)) || s < F::ZERO || !(s <= F(1.0)) {
                    continue;
                }
                found = Some(Spot::on(p, i, s));
                break;
            }
            for k in 0..self.paths[p].links.len() {
                let l = self.paths[p].links[k];
                if self.paths[l].flags & path_flags::OPENED != 0 {
                    continue;
                }
                if self.free_routes == 0 {
                    return false;
                }
                self.free_routes -= 1;
                stack.push(l);
            }
        }
        for path in &mut self.paths {
            path.flags &= !path_flags::OPENED;
        }
        match found {
            Some(s) => {
                *out = s;
                true
            }
            None => crate::ai::follow::spot(self, gate.centre, false, out, None),
        }
    }

    /// The track object once its race file is loaded: the file's paths walked from path 0
    /// ([`TrackPaths::new`]), then each gate the file has — the grid's, the line's, the third, in that
    /// order — given its spot ([`TrackPaths::gate_spot`], and the path spot at its centre asked a second
    /// time when that fails), then the lap's length: the route search from the line's spot, a hair
    /// (`0.0001`) along, round to the same spot, kept-off paths left out. With no line the lap runs
    /// from path 0's first node. A route that finds no way leaves the length 0.
    ///
    /// The spots come back as `[grid, line, third]`, `None` for a gate the file does not have. A gate
    /// whose spot both searches refused (the route pool run dry) keeps the zeros the reader gave it,
    /// [`Spot::default`].
    ///
    /// `None` where [`TrackPaths::new`] refuses, and where the line's spot is still those zeros: the
    /// original measures the lap from a null path there.
    pub fn load(file: &TrackFile) -> Option<(TrackPaths, [Option<Spot>; 3])> {
        let mut t = TrackPaths::new(file)?;
        let mut spots = [None; 3];
        for (k, gate) in [&file.grid, &file.line, &file.third].into_iter().enumerate() {
            let Some(gate) = gate else { continue };
            let mut s = Spot::default();
            if !t.gate_spot(gate, &mut s) {
                crate::ai::follow::spot(&mut t, gate.centre, false, &mut s, None);
            }
            spots[k] = Some(s);
        }
        let from = spots[1].unwrap_or(Spot::on(0, 0, F::ZERO));
        from.at()?;
        let mut length = t.lap_length;
        t.route(Spot { along: F(f32::from_bits(0x38d1_b717)), ..from }, Spot { along: F::ZERO, ..from }, None, Some(&mut length), true);
        t.lap_length = length;
        Some((t, spots))
    }
}

/// A prop of the track's scene the supercross loader stands a gate on (the drop gate, the finish
/// gate): its frame's across and look rows and its position (`+0x80`, `+0xa0`, `+0xb0`), and its
/// model's bound — half its width, and its height.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Prop {
    pub across: Vf,
    pub look: Vf,
    pub at: Vf,
    pub half_width: F,
    pub height: F,
}

/// The world's up, as the grid gate's normal is crossed with it.
const UP: Vf = Vf([0.0, 1.0, 0.0, 1.0]);

/// `a × b`, keeping `a`'s `w`: the `vopmula`/`vopmsub` pair writes only `xyz` of the register that
/// held `a`.
fn cross(a: Vf, b: Vf) -> Vf {
    a.merge(Dest::XYZ, crate::air::cross(a, b))
}

impl Supercross {
    /// The supercross loader's gates off the drop-gate prop: the track's grid gate (when the file had
    /// one) stood in it, facing `across × up`; and the start gate, flagged `0x02`, 1000 high, facing
    /// the prop's look and set back 4.5 behind it. Both are the prop's width (twice its half width).
    pub fn place_drop_gate(drop: &Prop, grid: Option<&mut Gate>, start: &mut Gate) {
        let width = F(fpu::mul(2.0, drop.half_width.0));
        if let Some(g) = grid {
            g.centre = drop.at;
            g.width = width;
            g.height = drop.height;
            g.across = drop.across;
            g.normal = cross(drop.across, UP);
        }
        start.flags |= 0x02;
        start.centre = start.centre.merge(Dest::XYZ, drop.at);
        start.width = width;
        start.height = F(1000.0);
        start.across = start.across.merge(Dest::XYZ, drop.across);
        start.normal = start.normal.merge(Dest::XYZ, drop.look);
        let back = start.normal.mul_q(4.5);
        start.centre = start.centre.merge(Dest::XYZ, start.centre.sub(back));
    }

    /// The finish line off the finish-gate prop: stood at the prop, its width and height, across it,
    /// and facing the way the riders go there — `ahead` (the track's path direction at the line's
    /// spot, which the caller finds from the line's new centre) made square to the across direction:
    /// `normalize(across × (ahead × across))`.
    pub fn place_finish_line(finish: &Prop, ahead: Vf, line: &mut Gate) {
        line.centre = line.centre.merge(Dest::XYZ, finish.at);
        line.width = F(fpu::mul(2.0, finish.half_width.0));
        line.height = finish.height;
        line.across = line.across.merge(Dest::XYZ, finish.across);
        let side = cross(ahead, line.across);
        line.normal = crate::air::normalize(cross(line.across, side));
    }
}

// --- the gates' props: the scene's lookup and the prop's bound (S297) --------------------------------

/// The name the supercross loader asks for the finish-gate prop by.
pub const FINISH_GATE: &[u8] = b"finishgate";
/// The drop gate's name when the track's world names none of its own.
pub const DROP_GATE: &[u8] = b"dropgate";

/// Which bytes past `0x7f` the game's `tolower` takes for capitals, bit `b - 0x80` for byte `b`: it reads
/// them as negative characters, so its character table is indexed below its start, where the bytes
/// are the program's other constants and bit 0 of each says "capital".
const HIGH_CAPITALS: u128 = 0x06c3_eed5_7c61_00d5_5df6_f321_e969_2180;

/// The game's `tolower` on one byte: `A`–`Z` and the bytes [`HIGH_CAPITALS`] marks have `0x20` added,
/// stored back as a byte (so `0xe0` and up wrap round, `0xe0` to the terminator).
fn tolower(c: u8) -> u8 {
    let capital = c.is_ascii_uppercase() || (c >= 0x80 && HIGH_CAPITALS >> (c - 0x80) & 1 != 0);
    if capital { c.wrapping_add(0x20) } else { c }
}

/// A C string: the bytes up to the first terminator.
fn c_str(s: &[u8]) -> &[u8] {
    &s[..s.iter().position(|&b| b == 0).unwrap_or(s.len())]
}

/// One of the game's lowercasing loops over a string where it lies: every byte up to the terminator
/// the string had when the loop began, a byte it turns into a terminator (and the bytes after it)
/// included — the string that is left ends at the first one.
fn lower_pass(s: &mut [u8]) {
    let n = c_str(s).len();
    for b in &mut s[..n] {
        *b = tolower(*b);
    }
}

/// The game's `strstr`, as a yes or no: does `hay` hold `needle` (both C strings)? An empty needle is
/// held by anything, an empty hay holds only that.
fn holds(hay: &[u8], needle: &[u8]) -> bool {
    let (hay, needle) = (c_str(hay), c_str(needle));
    needle.is_empty() || hay.windows(needle.len()).any(|w| w == needle)
}

/// A name copied out and lowercased, as both lookups compare it.
fn lowered(name: &[u8]) -> Vec<u8> {
    let mut v = c_str(name).to_vec();
    lower_pass(&mut v);
    v
}

/// **The scene's prop lookup**: the first of `names` (each holder's prop's node name) that holds
/// `needle` once lowercased; the needle itself is taken as it stands. A `None` is a holder with no
/// prop, passed over.
pub fn find_prop<'a>(names: impl IntoIterator<Item = Option<&'a [u8]>>, needle: &[u8]) -> Option<usize> {
    names.into_iter().position(|n| n.is_some_and(|n| holds(&lowered(n), needle)))
}

/// **The toy list's lookup**, the loader's second try for the finish gate: the first of `names` (each
/// toy's own name) that holds the needle once both are lowercased. The needle is lowercased where it
/// lies, once for every toy looked at, which only a byte past `0x7f` notices: `needle` is left as the
/// lookup leaves it.
pub fn find_toy<'a>(names: impl IntoIterator<Item = &'a [u8]>, needle: &mut [u8]) -> Option<usize> {
    names.into_iter().position(|n| {
        let hay = lowered(n);
        lower_pass(needle);
        holds(&hay, needle)
    })
}

/// Where the loader found a gate's prop: the scene holder's, or a toy's (the prop is the toy's model
/// node).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PropAt {
    Scene(usize),
    Toy(usize),
}

impl Supercross {
    /// **The props the supercross loader stands the gates on**, as indices into the scene's prop
    /// holders (`scene`, by their props' names) and the track's toys (`toys`, by name): the drop gate,
    /// in the scene alone ([`find_prop`]), by the name the world gives it (`own_drop`, lowercased; an
    /// empty name finds the first holder with a prop) or else [`DROP_GATE`]; and the finish gate by
    /// [`FINISH_GATE`], in the scene, and in the toys ([`find_toy`]) when the scene has none.
    pub fn gate_props(scene: &[Option<&[u8]>], toys: &[&[u8]], own_drop: Option<&[u8]>) -> (Option<usize>, Option<PropAt>) {
        let drop_name = own_drop.map_or(DROP_GATE.to_vec(), lowered);
        let drop = find_prop(scene.iter().copied(), &drop_name);
        let finish = find_prop(scene.iter().copied(), FINISH_GATE)
            .map(PropAt::Scene)
            .or_else(|| find_toy(toys.iter().copied(), &mut FINISH_GATE.to_vec()).map(PropAt::Toy));
        (drop, finish)
    }
}

/// The bound bits of a scene node's flag byte (`+0x110`).
pub mod bound_flags {
    /// The node has a box of its own (centre `+0xc0`, half extent `+0xd0`).
    pub const BOXED: u8 = 0x04;
    /// Rebuild a stale bound even when it is sized.
    pub const REBUILD: u8 = 0x08;
    /// The node is bounded by a sphere, not a box.
    pub const SPHERE: u8 = 0x10;
    /// The last rebuild found a radius above zero.
    pub const SIZED: u8 = 0x40;
    /// The bound is stale: the node or one under it has moved since.
    pub const STALE: u8 = 0x80;
}

/// A prop's bound as its node keeps it: the centre and half extent (`+0xe0`, `+0xf0`), the radius
/// (`+0x118`) and the flag byte ([`bound_flags`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PropBound {
    pub centre: Vf,
    pub half: Vf,
    pub radius: F,
    pub flags: u8,
}

impl PropBound {
    /// **The prop's bound query**: the centre and half extent, rebuilt first from the node's tree when
    /// they are stale and either [`bound_flags::REBUILD`] is set or the bound is not yet sized. The box
    /// rebuild is [`crate::prop_world::node_bounds`] over `node` (whose `own` box is there exactly
    /// when [`bound_flags::BOXED`] is set) and its own children (the node's child array) alone: the
    /// rebuild does not carry the merge below them, so their children are not looked at. Its radius is
    /// `sqrt(hx² + hy² + hz²)` by the FPU's accumulator, and [`bound_flags::SIZED`] is set when that is
    /// above zero (never cleared).
    ///
    /// A sphere-bounded node ([`bound_flags::SPHERE`]) rebuilds as a sphere instead, from its own
    /// sphere and its children's (`radii`, see [`PropBound::sphere`]); the box rebuild does not read
    /// `radii`.
    pub fn query(&mut self, node: &crate::prop_world::BoundsNode, radii: SphereRadii) -> (Vf, Vf) {
        use bound_flags::*;
        let f = self.flags;
        if f & STALE != 0 && (f & REBUILD != 0 || f & SIZED == 0) {
            if f & SPHERE != 0 {
                self.sphere(node, radii);
                return (self.centre, self.half);
            }
            use crate::prop_world::BoundsNode;
            let alone = |c: &BoundsNode| BoundsNode { own: c.own, world: c.world, children: Vec::new() };
            let b = crate::prop_world::node_bounds(&BoundsNode { children: node.children.iter().map(alone).collect(), ..alone(node) });
            let (x, y, z) = (b.half_extent.x(), b.half_extent.y(), b.half_extent.z());
            let r = fpu::sqrt(fpu::madd(fpu::madda(fpu::mula(x, x), y, y), z, z));
            self.centre = b.centre;
            self.half = b.half_extent;
            self.radius = F(r);
            // `c.ole.s r, 0` and the branch over the set (the FPU has no NaN to tell `>` apart).
            if r > 0.0 {
                self.flags |= SIZED;
            }
            self.flags &= !STALE;
        }
        (self.centre, self.half)
    }

    /// **The sphere rebuild** of a stale sphere-bounded node, as [`PropBound::query`] runs it. The
    /// sphere starts as the node's own (its own box's centre, `+0xc0`, through its world rows, and
    /// `radii.own`) when it has a box ([`bound_flags::BOXED`]), else at radius 0. Then each child of
    /// the node's child array that has a box, in order, and not their children:
    /// - while the radius is not above zero, the child's sphere replaces it (centre and radius);
    /// - else the radius grows to the child's radius plus the longest of `|dx|`, `|dy|`, `|dz|` from
    ///   the kept centre to the child's, when that is more; the centre stays where it is.
    ///
    /// The node keeps the centre taken back into its own frame, the radius in the half extent's
    /// `x`, `y` and `z` (its `w` kept) and as the radius, [`bound_flags::SIZED`] set when it is above
    /// zero (never cleared), and the stale bit cleared.
    ///
    /// With no box on the node or any child the original's centre is a stack word nothing wrote; the
    /// port starts it at `(0, 0, 0, 1)`.
    fn sphere(&mut self, node: &crate::prop_world::BoundsNode, radii: SphereRadii) {
        use crate::prop_world::BoundsNode;
        assert_eq!(radii.children.len(), node.children.len(), "a radius for each child");
        let at = |n: &BoundsNode| n.own.map(|b| orientation_point(&n.world, b.centre));
        let (mut centre, mut radius) = (Vf::VF0, F::ZERO);
        if let Some(c) = at(node) {
            (centre, radius) = (c, radii.own);
        }
        for (child, &r) in node.children.iter().zip(radii.children) {
            let Some(c) = at(child) else { continue };
            if le(radius, F::ZERO) {
                (centre, radius) = (c, r);
                continue;
            }
            let grown = F(fpu::add(ps2_float::vu::max_abs3(c.sub(centre).0), r.0));
            if !le(grown, radius) {
                radius = grown;
            }
        }
        self.centre = unpoint(&node.world, centre);
        self.half = self.half.merge(Dest::XYZ, Vf::splat(radius.0));
        self.radius = radius;
        if !le(radius, F::ZERO) {
            self.flags |= bound_flags::SIZED;
        }
        self.flags &= !bound_flags::STALE;
    }
}

/// What the sphere rebuild ([`PropBound::query`] on a [`bound_flags::SPHERE`] node) reads beside the
/// node's tree: the node's own sphere radius (`+0x114`) and each array child's, in the child array's
/// order. The box rebuild reads neither.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SphereRadii<'a> {
    pub own: F,
    pub children: &'a [F],
}

/// A node's point into the world, as the transform's point call does it: the origin into the
/// accumulator (`vaddax` of `vf0`'s zero `x`), then rows 0, 1 and 2 times the point's `x`, `y` and
/// `z`; `w` the point's.
fn orientation_point(m: &crate::math::Mat4, v: Vf) -> Vf {
    use ps2_float::Field;
    let acc = m.0[3].add(Vf::VF0.bc(Field::X));
    let acc = Vf::madd(acc, m.0[0], v.bc(Field::X));
    let acc = Vf::madd(acc, m.0[1], v.bc(Field::Y));
    v.merge(Dest::XYZ, Vf::madd(acc, m.0[2], v.bc(Field::Z)))
}

/// A world point back into a node's frame, as the transform's unpoint call does it: the origin taken
/// off (`w` the point's), then the rotation's transpose (lanes moved, not added), `vmulax` first.
fn unpoint(m: &crate::math::Mat4, p: Vf) -> Vf {
    use ps2_float::Field;
    let [r0, r1, r2, r3] = m.0;
    let d = p.merge(Dest::XYZ, p.sub(r3));
    let (a, b, c) = (Vf::new(r0.x(), r1.x(), r2.x(), 0.0), Vf::new(r0.y(), r1.y(), r2.y(), 0.0), Vf::new(r0.z(), r1.z(), r2.z(), 0.0));
    let acc = a.mul(d.bc(Field::X));
    let acc = Vf::madd(acc, b, d.bc(Field::Y));
    d.merge(Dest::XYZ, Vf::madd(acc, c, d.bc(Field::Z)))
}

impl Prop {
    /// A gate prop off its node's frame rows (across, look, position: `+0x80`, `+0xa0`, `+0xb0`) and
    /// the half extent its bound query answered: half its width is the half extent's `x`, its height
    /// the half extent's `y` (the loader takes the half, not the whole).
    pub fn new(across: Vf, look: Vf, at: Vf, half: Vf) -> Prop {
        Prop { across, look, at, half_width: F(half.x()), height: F(half.y()) }
    }
}

// --- the machine race's handler (S292a) -------------------------------------------------------------

/// The ranking's own sort, given which of two cards is further on (`ahead(p, q)`: `q` is ahead of `p`),
/// then the places and their notices: see [`LapRules::rank`].
fn rank_by<T: AsRef<LapCard> + AsMut<LapCard>>(cards: &mut Vec<T>, ahead: impl Fn(&LapCard, &LapCard) -> bool) -> Vec<FinishNotice> {
    let n = cards.len();
    let mut p = 0;
    while p + 1 < n {
        if cards[p].as_ref().flags & card_flags::OUT == 0 {
            let mut q = p + 1;
            while q < n {
                if ahead(cards[p].as_ref(), cards[q].as_ref()) {
                    let c = cards.remove(q);
                    cards.insert(p, c);
                    q += 2;
                } else {
                    q += 1;
                }
            }
        }
        p += 1;
    }
    let mut said = Vec::new();
    for k in 0..n {
        let card = cards[k].as_mut();
        let place = k as i32 + 1;
        let was = card.place;
        card.place = place;
        if was != 0 && place > was {
            said.push(FinishNotice::PlaceLost { card: k, ahead: k.checked_sub(1) });
        } else if place < was {
            said.push(FinishNotice::PlaceGained { card: k, behind: (k + 1 < n).then_some(k + 1) });
        }
        if place == 1 && was != 1 {
            said.push(FinishNotice::Lead { card: k });
        }
    }
    said
}

impl AsRef<LapCard> for LapCard {
    fn as_ref(&self) -> &LapCard {
        self
    }
}

impl AsMut<LapCard> for LapCard {
    fn as_mut(&mut self) -> &mut LapCard {
        self
    }
}

impl AsRef<LapCard> for RaceCard {
    fn as_ref(&self) -> &LapCard {
        &self.lap
    }
}

impl AsMut<LapCard> for RaceCard {
    fn as_mut(&mut self) -> &mut LapCard {
        &mut self.lap
    }
}

/// The score manager's flag bit that, with a track, points the machine race's riders along the
/// track's paths rather than at their next gate ([`LapRules::machine_path_aim`]; `0x80_0000`).
pub const PATH_STEER: u32 = 0x80_0000;

/// Within this many feet of its next gate a rider aims past it, toward the gate after (the
/// machine race's 50 ft), by [`AIM_LEAD`] of the gate-to-gate step per foot closer.
const AIM_NEAR: F = F(50.0);
const AIM_LEAD: F = F(0.02);

/// What the machine race's handler tells one card's listeners, in the order it tells them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MachineNotice {
    /// Every card, first thing each tick: the card's owner and its chain look at it (their slot
    /// `+8`, handed the card).
    Look,
    /// The gate line's ([`LapRules::gate_line`]).
    Line(LineNotice),
    /// The rider's step went through or past a live zone ([`zone_crossings`]).
    Zone { zone: usize, crossing: Crossing },
    /// The card's jump watch ([`RaceRules::jumps`], for a card with
    /// [`race_card_flags::WATCHES_JUMPS`]): one of its take-off, landing and best notices.
    Jump(RaceNotice),
    /// The card's aim at its gate is new ([`RaceCard::to_track`]): the manager's listener hears it
    /// first, then the card's owner and its chain.
    Aimed,
    /// Where the rider is and the way it is to go (the card's owner and its chain): its aim for a
    /// racing card, its look ahead ([`RaceCard::look`]) once more for a done one, or the path aim
    /// ([`LapRules::machine_path_aim`]).
    Aim { point: Vf, ahead: Vf },
    /// The card's time limit ran out ([`LapRules::time_limit`]; told as [`FinishNotice::TimeUp`]).
    TimeUp,
}

/// One tick of the machine race's handler, as [`LapRules::machine_tick`] hands it back.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MachineTick {
    /// The handler's answer: false when it stopped early (no cards, no gates, or a card's gate line
    /// said no; nothing after that card was done) — otherwise true.
    pub went_on: bool,
    /// What each card was told, by its place in the list as the tick began.
    pub said: Vec<(usize, MachineNotice)>,
    /// What the close after the cards told (the finish, the ranking), the cards by their place after
    /// it.
    pub finish: Vec<FinishNotice>,
}

impl LapRules {
    /// The gate race's ranking: as [`LapRules::rank`], but a card is further on for more gates passed
    /// in the whole run ([`LapCard::gates_passed`]), and on as many for being nearer its next gate
    /// ([`LapCard::to_line`], the machine race's distance from the rider to it).
    pub fn gate_rank<T: AsRef<LapCard> + AsMut<LapCard>>(cards: &mut Vec<T>) -> Vec<FinishNotice> {
        rank_by(cards, |p, q| p.gates_passed < q.gates_passed || (q.gates_passed == p.gates_passed && lt(q.to_line, p.to_line)))
    }

    /// The machine race's handler (the score manager's mode 1), once a tick: the over check
    /// ([`LapRules::check_over`]), each card in list order ([`LapRules::machine_card`]; the list's
    /// head's race clock times the made-up finishes), and the close ([`LapRules::machine_close`]).
    /// `ghosts` are the cards' owners' ghost cards, by place in the list; `gates` the race's chain of
    /// gates, `zones` the manager's zone list; `jump_settle` the manager's
    /// [`WatchRules::jump_settle`]; `track` the manager's track, if it holds one.
    ///
    /// With no cards or no gates the handler does nothing at all; a card whose gate line says no stops
    /// it there (see [`MachineTick::went_on`]).
    #[allow(clippy::too_many_arguments)]
    pub fn machine_tick(
        &mut self,
        dt: F,
        cards: &mut Vec<RaceCard>,
        ghosts: &mut [Option<LapCard>],
        gates: &[Gate],
        zones: &[Gate],
        jump_settle: F,
        mut track: Option<&mut TrackPaths>,
        rng: &mut Rng,
    ) -> MachineTick {
        let mut tick = MachineTick::default();
        if cards.is_empty() || gates.is_empty() {
            return tick;
        }
        let flags: Vec<LapCard> = cards.iter().map(|c| LapCard { flags: c.lap.flags, ..LapCard::default() }).collect();
        self.check_over(&flags);
        for k in 0..cards.len() {
            let leader = (k > 0).then(|| cards[0].lap.race_time);
            let ghost = ghosts.get_mut(k).and_then(|g| g.as_mut());
            let (go_on, said) = self.machine_card(dt, &mut cards[k], ghost, gates, zones, leader, jump_settle, track.as_deref_mut());
            tick.said.extend(said.into_iter().map(|n| (k, n)));
            if !go_on {
                return tick;
            }
        }
        let refs: Vec<Option<&LapCard>> = ghosts.iter().map(|g| g.as_ref()).collect();
        tick.finish = self.machine_close(dt, cards, &refs, rng);
        tick.went_on = true;
        tick
    }

    /// The machine race's handler on one card, `dt` long, its rider already moved to
    /// `card.lap.seen.now`. False: the card's gate line said no, and the handler stops.
    ///
    /// Every card is looked at ([`MachineNotice::Look`]). A done card ([`card_flags::OUT`] or
    /// [`card_flags::TIMED_OUT`]) tells where its rider is and its look ahead; a card not taking part,
    /// or in a fast-lap attack without [`card_flags::FAST_LAP`], does nothing more there. A racing card:
    ///
    /// * its odometer runs by the step's length, and with [`race_card_flags::WATCHES_JUMPS`] the jump
    ///   watch runs ([`RaceRules::jumps`], judging after `jump_settle`; told [`MachineNotice::Jump`]);
    /// * unless where it was seen the tick before is at a negative `x` (not yet seen), its gate line
    ///   ([`LapRules::gate_line`]); then a done card the race waits for ([`card_flags::PLAYER`] or
    ///   [`card_flags::PLAYER_TOO`]) starts the finish countdown ([`race_flags::PLAYER_DONE`]), and with
    ///   the zone list live ([`race_flags::ZONES`]) each zone the step crossed is told;
    /// * its distances to its gate from the tick before's place ([`LapCard::to_line_kept`]) and from
    ///   now ([`LapCard::to_line`]);
    /// * its aim ([`RaceCard::to_track`]), the unit step from the rider to its gate — or, within 50 ft
    ///   of it, to a point past the gate toward the next one (the first after the last), 0.02 of the
    ///   gate-to-gate step for each foot closer; told [`MachineNotice::Aimed`];
    /// * its progress, the length of the laps behind it less its distance to its gate, and the tick
    ///   before's place moved to now;
    /// * its clocks, or once the race is [`race_flags::OVER`] and the card not done, its finish made up
    ///   from its gap as [`LapRules::clocks`] does (but a card on its laps already takes its race time
    ///   less its lap's start as the lap, and no kind of race is spared); the fast-lap attack clock.
    ///
    /// Then any card's time limit ([`LapRules::time_limit`]) and, for every card, where its rider is
    /// and its aim ([`MachineNotice::Aim`]) — or, with a `track` and [`PATH_STEER`], the path aim
    /// ([`LapRules::machine_path_aim`]). `leader_time` is the list head's race clock (`None`: this
    /// card is the head, and its own is read when needed).
    ///
    /// The original reads low memory for a card waiting at no gate whose gate line it skips; the port
    /// stops the handler there.
    #[allow(clippy::too_many_arguments)]
    pub fn machine_card(
        &mut self,
        dt: F,
        card: &mut RaceCard,
        ghost: Option<&mut LapCard>,
        gates: &[Gate],
        zones: &[Gate],
        leader_time: Option<F>,
        jump_settle: F,
        track: Option<&mut TrackPaths>,
    ) -> (bool, Vec<MachineNotice>) {
        let mut said = vec![MachineNotice::Look];
        let fl = card.lap.flags;
        let done = card_flags::OUT | card_flags::TIMED_OUT;
        if fl & card_flags::TAKING_PART == 0 || (self.kind == race_kind::FAST_LAP && fl & card_flags::FAST_LAP == 0) || fl & done != 0 {
            if fl & done != 0 {
                said.push(MachineNotice::Aim { point: card.lap.seen.now, ahead: card.look });
            }
        } else if !self.machine_step(dt, card, ghost, gates, zones, leader_time, jump_settle, &mut said) {
            return (false, said);
        }
        if self.time_limit(dt, &mut card.lap) {
            said.push(MachineNotice::TimeUp);
        }
        match track {
            Some(track) if self.flags & PATH_STEER != 0 => said.push(Self::machine_path_aim(card, track)),
            _ => said.push(MachineNotice::Aim { point: card.lap.seen.now, ahead: card.to_track }),
        }
        (true, said)
    }

    /// The machine race's path aim, for every card when the manager holds a track and has
    /// [`PATH_STEER`]: the card's spot ([`LapCard::spot`]) is found afresh, the nearest place on the
    /// paths to its rider ([`crate::ai::follow::spot`], every stretch; left as it was when there is
    /// none). From there the aim walks on node by node (each at its start) past nodes whose `+4` word
    /// has bit 0, stopping at a path's last node — and from a last node it steps back to the end of
    /// the stretch before (a path of one node leaves the spot naming no node, at 1). That spot is the
    /// card's [`RaceCard::aim`]. Its point (the rider's own when it has none) and the path's way ahead
    /// at its node (none: `(0, 0, 0, 1)`) are told; within 10 of the gate from the tick before's place
    /// ([`LapCard::to_line_kept`]) the point is drawn back along the way by what is left of the 10.
    ///
    /// A spot naming no node after the search (no paths, or the search's pool empty, on a spot that
    /// named none) has the original read low memory; the port takes it as walking no further.
    pub fn machine_path_aim(card: &mut RaceCard, track: &mut TrackPaths) -> MachineNotice {
        let now = card.lap.seen.now;
        crate::ai::follow::spot(track, now, false, &mut card.lap.spot, None);
        let mut aim = card.lap.spot;
        if let Some((p, first)) = aim.at() {
            let nodes = &track.paths[p].nodes;
            let mut node = first;
            while node + 1 < nodes.len() && nodes[node].word_04 & 1 != 0 {
                node += 1;
                aim.along = F::ZERO;
            }
            if node + 1 == nodes.len() {
                aim.piece = node as u32;
                aim.along = F::ONE;
            } else {
                aim.piece = node as u32 + 1;
            }
        }
        card.aim = aim;
        let mut point = now;
        if !track.spot_point(&mut aim, &mut point) {
            point = now;
        }
        let mut ahead = Vf::new(0.0, 0.0, 0.0, 1.0);
        if !track.path_ahead(aim, &mut ahead) {
            ahead = Vf::new(0.0, 0.0, 0.0, 1.0);
        }
        if lt(card.lap.to_line_kept, AIM_PULL_NEAR) {
            let pull = ahead.mul(Vf::splat((AIM_PULL_NEAR - card.lap.to_line_kept).0));
            point = point.merge(Dest::XYZ, point.sub(pull));
        }
        MachineNotice::Aim { point, ahead }
    }

    /// A racing card's work in the machine race, up to its clocks.
    #[allow(clippy::too_many_arguments)]
    fn machine_step(
        &mut self,
        dt: F,
        card: &mut RaceCard,
        ghost: Option<&mut LapCard>,
        gates: &[Gate],
        zones: &[Gate],
        leader_time: Option<F>,
        jump_settle: F,
        said: &mut Vec<MachineNotice>,
    ) -> bool {
        let step = card.lap.seen.now.sub(card.lap.seen.last);
        card.odometer = F(fpu::add(card.odometer.0, fpu::sqrt(dot3(step, step).0)));
        if card.lap.flags & race_card_flags::WATCHES_JUMPS != 0 {
            let mut watch = RaceRules { lap: *self, watch: WatchRules { jump_settle, ..WatchRules::default() }, ..RaceRules::default() };
            said.extend(watch.jumps(dt, card).into_iter().map(MachineNotice::Jump));
            self.flags = watch.lap.flags;
        }
        if !lt(F(card.lap.seen.last.x()), F::ZERO) {
            let (go_on, heard) = self.gate_line(&mut card.lap, ghost, gates);
            said.extend(heard.into_iter().map(MachineNotice::Line));
            if !go_on {
                return false;
            }
            let fl = card.lap.flags;
            if fl & card_flags::OUT != 0 && fl & (card_flags::PLAYER | card_flags::PLAYER_TOO) != 0 {
                self.flags |= race_flags::PLAYER_DONE;
            }
            if self.flags & race_flags::ZONES != 0 {
                said.extend(
                    zone_crossings(card.lap.seen, zones).into_iter().map(|(zone, crossing)| MachineNotice::Zone { zone, crossing }),
                );
            }
        }
        let Some(at) = card.lap.gate else { return false };
        let gate = gates[at].centre;
        let c = &mut card.lap;
        let from_last = gate.sub(c.seen.last);
        c.to_line_kept = F(fpu::sqrt(dot3(from_last, from_last).0));
        let from_now = gate.sub(c.seen.now);
        c.to_line = F(fpu::sqrt(dot3(from_now, from_now).0));
        let target = if le(c.to_line_kept, AIM_NEAR) {
            let next = gates[if at + 1 < gates.len() { at + 1 } else { 0 }].centre;
            let on = next.merge(Dest::XYZ, next.sub(gate));
            let lead = F(fpu::mul(AIM_LEAD.0, fpu::sub(AIM_NEAR.0, c.to_line_kept.0)));
            let on = on.merge(Dest::XYZ, on.mul(Vf::splat(lead.0)));
            gate.merge(Dest::XYZ, gate.add(on))
        } else {
            gate
        };
        card.to_track = unit(target.merge(Dest::XYZ, target.sub(c.seen.now)));
        said.push(MachineNotice::Aimed);
        c.progress = F(fpu::sub(c.laps_length.0, c.to_line.0));
        c.seen.last = c.seen.last.merge(Dest::XYZ, c.seen.now);
        let out = c.flags & card_flags::OUT != 0;
        if self.flags & race_flags::OVER != 0 && !out {
            let leader = leader_time.unwrap_or(c.race_time);
            c.race_time = F(fpu::add(leader.0, c.gap.0));
            let lap = fpu::sub(c.race_time.0, c.lap_start.0);
            c.lap_time = if c.laps < self.laps {
                F(fpu::div(lap, fpu::from_i32(self.laps.wrapping_sub(c.laps))))
            } else {
                F(lap)
            };
            if lt(c.lap_time, c.best_lap) || is_zero(c.best_lap) {
                c.best_lap = c.lap_time;
            }
            let laps = F(fpu::from_i32(self.laps));
            if lt(c.race_time, F(fpu::mul(laps.0, c.best_lap.0))) {
                c.best_lap = F(fpu::div(c.race_time.0, laps.0));
            }
            c.laps = self.laps;
            c.flags |= card_flags::OUT;
        } else if !out {
            let behind = c.flags & card_flags::BEHIND_LINE != 0;
            if self.kind != race_kind::GHOST_RACE || !behind {
                c.race_time = F(fpu::add(c.race_time.0, dt.0));
            }
            if !behind {
                c.lap_clock = F(fpu::add(c.lap_clock.0, dt.0));
            }
        }
        if self.kind == race_kind::FAST_LAP && c.flags & card_flags::ATTACK_CLOCK != 0 {
            c.attack_clock = F(fpu::add(c.attack_clock.0, dt.0));
        }
        true
    }

    /// The machine race's close each tick, after its cards: as [`LapRules::close`], but the finish
    /// countdown runs in a ghost race too, and the ranking is [`LapRules::gate_rank`]'s.
    pub fn machine_close(
        &mut self,
        dt: F,
        cards: &mut Vec<RaceCard>,
        ghosts: &[Option<&LapCard>],
        rng: &mut Rng,
    ) -> Vec<FinishNotice> {
        let mut said = Vec::new();
        if self.flags & race_flags::PLAYER_DONE != 0 && self.flags & race_flags::OVER == 0 && !le(self.finish_wait, F::ZERO) {
            if lt(self.finish_clock, self.finish_wait) {
                self.finish_clock = F(fpu::add(self.finish_clock.0, dt.0));
            } else {
                self.flags |= race_flags::OVER;
                for c in cards.iter_mut() {
                    c.lap.flags |= card_flags::OUT;
                }
            }
        }
        if self.flags & race_flags::OVER != 0 && self.flags & race_flags::OVER_TOLD == 0 {
            self.flags |= race_flags::OVER_TOLD;
            for k in 0..cards.len() {
                if k + 1 < cards.len() && !le(cards[k].lap.race_time, cards[k + 1].lap.race_time) {
                    let draw = rng.unit();
                    cards[k + 1].lap.race_time = F(fpu::add(cards[k].lap.race_time.0, draw.0));
                }
                said.push(FinishNotice::Over { card: k });
            }
        }
        if self.kind == race_kind::GHOST_RACE {
            if self.flags & race_flags::FINISHED == 0 {
                for (c, g) in cards.iter_mut().zip(ghosts) {
                    if let Some(g) = g {
                        Self::ghost_gap(&mut c.lap, g);
                    }
                }
            }
        } else {
            if self.flags & race_flags::RANKED != 0 {
                said.extend(Self::gate_rank(cards));
            }
            if self.flags & race_flags::FINISHED == 0 {
                gaps(cards);
            }
        }
        said
    }
}

// --- the race's results (S13d) ------------------------------------------------------------------------

/// The Hall of Fame's tables, as [`HallOfFame::beats`] names them. Each keeps five entries per track:
/// the race tables (best lap, and the race's time for 3, 5 and 10 laps, one set per league) per
/// track and bike class; the last three per arena, with no class.
pub mod fame_table {
    pub const SX_BEST_LAP: u32 = 0;
    pub const SX_3_LAPS: u32 = 1;
    pub const SX_5_LAPS: u32 = 2;
    pub const SX_10_LAPS: u32 = 3;
    pub const NATIONALS_BEST_LAP: u32 = 4;
    pub const NATIONALS_3_LAPS: u32 = 5;
    pub const NATIONALS_5_LAPS: u32 = 6;
    pub const NATIONALS_10_LAPS: u32 = 7;
    /// Scores, where higher is better.
    pub const SCORE: u32 = 8;
    /// Whole counts, where higher is better.
    pub const COUNT: u32 = 9;
    /// Times, where lower is better.
    pub const TIME: u32 = 10;
}

/// The Hall of Fame's kept entries, word for word as the front end keeps them. Kept raw because the
/// original reads it by byte offset and nothing more: where each table starts, 0x50 bytes a track
/// and 0x14 a class (five words) in the race tables, 0x14 an arena in the last three.
#[derive(Clone, Debug, PartialEq)]
pub struct HallOfFame {
    pub words: Vec<u32>,
}

impl HallOfFame {
    /// The tables' whole length, in bytes.
    pub const SIZE: usize = 0x3ab4;

    /// An empty Hall of Fame (every word 0).
    pub fn new() -> HallOfFame {
        HallOfFame { words: vec![0; Self::SIZE / 4] }
    }

    /// Where `table`'s five entries for `track` and `class` start, in bytes; `None` for a table past
    /// the last, or entries that would lie outside the tables.
    pub fn offset(table: u32, track: i32, class: i32) -> Option<usize> {
        let (start, per_track, per_class) = match table {
            fame_table::SX_BEST_LAP => (0x0000, 0x50, 0x14),
            fame_table::SX_3_LAPS => (0x0f00, 0x50, 0x14),
            fame_table::SX_5_LAPS => (0x0780, 0x50, 0x14),
            fame_table::SX_10_LAPS => (0x1680, 0x50, 0x14),
            fame_table::NATIONALS_BEST_LAP => (0x1e04, 0x50, 0x14),
            fame_table::NATIONALS_3_LAPS => (0x2bc4, 0x50, 0x14),
            fame_table::NATIONALS_5_LAPS => (0x24e4, 0x50, 0x14),
            fame_table::NATIONALS_10_LAPS => (0x32a4, 0x50, 0x14),
            fame_table::SCORE => (0x3988, 0x14, 0),
            fame_table::COUNT => (0x3a50, 0x14, 0),
            fame_table::TIME => (0x39ec, 0x14, 0),
            _ => return None,
        };
        let at = start + i64::from(track) * per_track + i64::from(class) * per_class;
        (0..=(Self::SIZE as i64 - 0x14)).contains(&at).then_some(at as usize)
    }

    /// Whether `time` would earn a place in `table`'s five entries for `track` (and `class`, in the
    /// race tables): it beats any one of them. The supercross tables compare whole seconds (the time
    /// cut to an integer and back); the nationals' and [`fame_table::TIME`] the time itself; the
    /// scores want more than the entry, and the counts more than the entry as whole numbers. A table
    /// past the last, or a track or class that lands outside the tables, earns nothing.
    pub fn beats(&self, table: u32, track: i32, class: i32, time: F) -> bool {
        let Some(at) = Self::offset(table, track, class) else { return false };
        let entries = &self.words[at / 4..at / 4 + 5];
        let whole = fpu::to_i32(time.0);
        entries.iter().any(|&w| {
            let kept = F(f32::from_bits(w));
            match table {
                fame_table::SX_BEST_LAP..=fame_table::SX_10_LAPS => lt(F(fpu::from_i32(whole)), kept),
                fame_table::SCORE => !le(time, kept),
                fame_table::COUNT => (w as i32) < whole,
                _ => lt(time, kept),
            }
        })
    }
}

impl Default for HallOfFame {
    fn default() -> HallOfFame {
        HallOfFame::new()
    }
}

/// The front end's event, as the race's end reads it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ResultEvent {
    /// The league (the event's `+0`): 0 supercross, anything else the nationals' tables.
    pub league: i32,
    /// The event's activity type (`+4`): only a single race (2) has a podium.
    pub activity: i32,
    /// The bike class (`+0x10c`), which picks the race tables' column.
    pub class: i32,
    /// The race's laps (`+0x115`): a race of 3, 5 or 10 laps keeps its time.
    pub laps: u8,
    /// The front end's play mode (its `+4`): a win counts in a rider's record only at 0.
    pub mode: i32,
    /// The event's `+0x116` byte, which picks the odd outro scenes at the race's end
    /// ([`Supercross::race_end`]). What it marks was not traced.
    pub alt_outro: bool,
}

/// What the race's end knows of the seat a player's card belongs to: the seat's number (the
/// interface item's `+0x6b0`), whether the activity keeps that seat's records (its `+0x4d0` word per
/// seat), and whether the seat has a rider profile to count a win in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ResultSeat {
    pub seat: i32,
    pub keeps_records: bool,
    pub profile: bool,
}

/// The podium's camera flashes (the activity's `+0x414`, only on a track whose name holds "sx"): each
/// podium finisher sets them going again toward a brightness of its own.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PodiumFlashes {
    /// Where the brightness starts (`+0x5c`).
    pub from: F,
    /// How long they run (`+0x64`), at least the track's shortest.
    pub length: F,
    /// How fast the brightness climbs (`+0x68`), and half the length (`+0x6c`).
    pub rate: F,
    pub half: F,
}

/// The track's words the flashes read: their shortest run (`+0x538`) and the brightness for a player
/// who won (`+0x53c`) and for anyone else on the podium (`+0x544`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FlashLevels {
    pub shortest: F,
    pub player_win: F,
    pub podium: F,
}

/// A new Hall of Fame entry the front end is told of: whose seat, on which track, in which table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FameEntry {
    pub seat: i32,
    pub track: i32,
    pub table: u32,
}

/// What a card's finish hands on: the fireworks and the race overlays put away (the winner of a
/// single race), a win counted in the seat's record, and the Hall of Fame entries it earned.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RaceOver {
    pub fireworks: bool,
    pub win: Option<i32>,
    pub fame: Vec<FameEntry>,
}

impl Supercross {
    /// The activity's answer to [`LineNotice::Finished`], told as a card crosses the line on its last
    /// lap (not to the race's [`FinishNotice::Over`]: a finish made up when the race ends is never
    /// answered, so a rider still out then gets no podium, win or record). In a single race
    /// the card in first place sets the fireworks off, and a card on the podium (place under 4) sets
    /// the camera flashes going, toward the winner's brightness if it is a player's card that won and
    /// the podium's otherwise. Then, for a player's card only (`seat`, its seat; `track`, the event's
    /// track in its league's list, −1 for none): a single race won in mode 0 counts a win if the
    /// seat has a profile, and — in a single race, where the activity keeps the seat's records — its
    /// best lap is tried on the league's best-lap table and, in a race of 3, 5 or 10 laps, its race
    /// time on that length's table ([`HallOfFame::beats`]); each one it beats is a [`FameEntry`].
    #[allow(clippy::too_many_arguments)]
    pub fn race_over(
        &self,
        card: &LapCard,
        seat: Option<ResultSeat>,
        event: &ResultEvent,
        track: i32,
        fame: &HallOfFame,
        flashes: Option<&mut PodiumFlashes>,
        levels: &FlashLevels,
    ) -> RaceOver {
        let mut out = RaceOver::default();
        let player = card.flags & card_flags::PLAYER != 0;
        if event.activity == 2 {
            if card.place == 1 {
                out.fireworks = true;
            }
            if let Some(f) = flashes {
                if card.place < 4 {
                    let to = if player && card.place == 1 { levels.player_win } else { levels.podium };
                    f.length = F(fpu::max(levels.shortest.0, f.length.0));
                    f.half = F(fpu::mul(0.5, f.length.0));
                    f.rate = F(fpu::div(fpu::sub(to.0, f.from.0), f.half.0));
                }
            }
        }
        let Some(seat) = seat.filter(|_| player) else { return out };
        if event.mode == 0 && event.activity == 2 && card.place == 1 && seat.profile {
            out.win = Some(seat.seat);
        }
        if event.activity != 2 || !seat.keeps_records {
            return out;
        }
        let nationals = event.league != 0;
        let mut try_table = |table: u32, time: F| {
            if fame.beats(table, track, event.class, time) {
                out.fame.push(FameEntry { seat: seat.seat, track, table });
            }
        };
        let base = if nationals { fame_table::NATIONALS_BEST_LAP } else { fame_table::SX_BEST_LAP };
        try_table(base, card.best_lap);
        let length = match event.laps {
            3 => Some(1),
            5 => Some(2),
            10 => Some(3),
            _ => None,
        };
        if let Some(k) = length {
            try_table(base + k, card.race_time);
        }
        out
    }
}

/// A player's card as the race's end reads it (its seat item's `+0x34` is 1): the seat (`+0x6b0`)
/// and its rider's statistics tracker's preload and clutch words (`+0x38`, `+0x3c`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EndSeat {
    pub seat: i32,
    pub preloads: u32,
    pub clutches: u32,
}

/// A seat's two words on the preload and clutch menu: set when the rider never used the preload, and
/// the clutch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EndTip {
    pub seat: i32,
    pub no_preload: bool,
    pub no_clutch: bool,
}

/// What the race's end hands the front end.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RaceEnd {
    /// A single race: the race results menu is handed the score manager (its cards, as they stand)
    /// and the preload and clutch menu is shown.
    pub results: bool,
    /// The preload and clutch menu's words, for each player's card not in first, in list order (a
    /// later card on the same seat writes over an earlier one).
    pub tips: Vec<EndTip>,
    /// The outro scene cued (an index into the activity's scene cues), if one is.
    pub cue: Option<i32>,
}

/// How long the activity waits on an outro whose cue has nothing to play (`+0x410`), in seconds.
const OUTRO_WAIT: F = F(7.0);

impl Supercross {
    /// The activity's answer to [`FinishNotice::Over`], once, when the race ends. In a single race it
    /// hands the results menu the score manager, walks the cards in list order (`cards`, each card's
    /// place and its seat if a player's) for the best place a player took (4 if none took a better
    /// one) and for each player not in first the preload and clutch menu's words, and picks the outro
    /// scene by that place: 2, 4 and 6 for first, second and third or worse (1, 3 and 5 with the
    /// event's [`ResultEvent::alt_outro`]), kept in [`Supercross::hud_stage`]. Then, with a scene
    /// picked and not yet armed, it tells every rider the race is over and cues the scene; a cue
    /// with nothing to play (`cue_ends`) arms it at once, with [`Supercross::hud_fade`] at 7 s.
    pub fn race_end(&mut self, cards: &[(i32, Option<EndSeat>)], event: &ResultEvent, cue_ends: bool) -> RaceEnd {
        let mut out = RaceEnd::default();
        if event.activity == 2 {
            out.results = true;
            let mut best = 4;
            for (place, seat) in cards {
                let Some(seat) = seat else { continue };
                best = best.min(*place);
                if *place != 1 {
                    out.tips.push(EndTip { seat: seat.seat, no_preload: seat.preloads == 0, no_clutch: seat.clutches == 0 });
                }
            }
            self.hud_stage = match (best, event.alt_outro) {
                (1, false) => 2,
                (2, false) => 4,
                (_, false) => 6,
                (1, true) => 1,
                (2, true) => 3,
                (_, true) => 5,
            };
        }
        if self.hud_stage == 0 || self.hud_armed != 0 {
            return out;
        }
        out.cue = Some(self.hud_stage);
        if cue_ends {
            self.cue_ended();
        }
        out
    }

    /// The outro's cue had nothing to play: the scene armed at once, the tip 7 s away.
    pub fn cue_ended(&mut self) {
        self.hud_armed = 1;
        self.hud_fade = OUTRO_WAIT;
    }

    /// The length of outro scene `cue` (from 1), if it has something to play ([`Supercross::outros`]).
    pub fn outro_length(&self, cue: i32) -> Option<F> {
        let k = usize::try_from(cue).ok()?.checked_sub(1)?;
        self.outros.get(k).copied().flatten()
    }
}

/// The preload and clutch popup's words as the race's end leaves them (`tip_popup_arm`): each tip
/// writes its seat's preload word at `+0xc0 + 4 × seat` and its clutch word at `+0xc8 + 4 × seat`,
/// in list order, and the popup has a word to show when any of `+0xc0`..`+0xcc` is set — the first
/// two seats' words, and a third and fourth seat's preload words, which land on the clutch slots.
pub fn tip_words(tips: &[EndTip]) -> bool {
    let mut words = [false; 8];
    for t in tips {
        let Ok(seat) = usize::try_from(t.seat) else { continue };
        if let Some(w) = words.get_mut(seat) {
            *w = t.no_preload;
        }
        if let Some(w) = words.get_mut(seat + 2) {
            *w = t.no_clutch;
        }
    }
    words[..4].iter().any(|&w| w)
}

// --- a race's laps in a ride (P313) -----------------------------------------------------------------

/// A score card as the ride keeps it: the race handler's card and the player it scores. The list is
/// kept in the original's order, which the ranking re-sorts into places.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub player: usize,
    pub card: RaceCard,
    /// The bike's statistics tracker (S319): what its card's notices and its frames count.
    pub stats: Tracker,
}

impl AsRef<LapCard> for Entry {
    fn as_ref(&self) -> &LapCard {
        &self.card.lap
    }
}

impl AsMut<LapCard> for Entry {
    fn as_mut(&mut self) -> &mut LapCard {
        &mut self.card.lap
    }
}

/// The track a race's laps are counted on before it is read: no paths. Nothing walks it; it stands
/// in for the track a snapshot leaves off the wire until the decoder puts this machine's back.
impl Default for TrackPaths {
    fn default() -> TrackPaths {
        TrackPaths {
            word_34: 0,
            ahead: F(200.0),
            behind: F(200.0),
            lap_length: F::ZERO,
            pick: 3,
            paths: Vec::new(),
            free_routes: 0,
            free_parents: 0,
            free_candidates: 0,
        }
    }
}

/// The score manager's words on a supercross race, as sx01's live race holds them (S282c's image,
/// C31's boot): a ranked race (`0x5e00`; the drop sets bit 1) of `laps` laps keeping ten lap records,
/// a 30-second finish wait, no time limit, no below-the-path limit, five seconds off the track, an aim
/// one reach ahead, and the jump watch's and the warnings' words as C31's manager holds them.
pub fn supercross_rules(laps: i32) -> RaceRules {
    RaceRules {
        lap: LapRules {
            flags: 0x5e00,
            kind: race_kind::RACE,
            laps,
            ghost_runs: 1,
            record_limit: 10,
            free_records: 10,
            finish_wait: F(30.0),
            finish_clock: F::ZERO,
            time_limit: F::ZERO,
        },
        below_limit: F(-1.0),
        time_limit: F::ZERO,
        off_limit: F(5.0),
        aim_reach: F(1.0),
        watch: WatchRules {
            jump_settle: F(0.5),
            off_after: F(-1.0),
            off_blink: F(-1.0),
            off_nag: F(1.0),
            wrong_after: F(1.0),
            wrong_blink: F(-1.0),
            aim_ahead: F(45.0),
        },
    }
}

/// A human's score card flags before the drop, as sx01's live race holds them: a player the race
/// waits for, with the off-track limit, the jump watch and the computer aim, standing on the ground
/// (`0x400`, `0x800`). The bike's word ([`RaceCard::feed`]) sets and clears `0x400` every tick.
pub const HUMAN_CARD: u64 = 0x0188_0c04;
/// A computer rider's: no player bit, `0x08` and `0x10_0000` beside the rest.
pub const COMPUTER_CARD: u64 = 0x0198_0c08;

/// How far ahead and behind its last spot a race card's spot search looks: sx01's track object in a
/// live race (its `+0x38`, `+0x3c`), where the track is made with 200 each.
pub const RACE_REACH: (F, F) = (F(125.0), F(75.0));

/// **A race's laps** (P313): the score manager's race handler over the ride's riders — every card's
/// spot on the track's paths, its lap line, checkpoints, clocks and progress, then the finish wait,
/// the places and the gaps ([`RaceRules::card_on_lines`], [`LapRules::close`]). It runs from the
/// tick after the drop, as the original's handler does once the countdown has set the manager's
/// started bit.
#[derive(Clone, Debug, PartialEq)]
pub struct Laps {
    pub rules: RaceRules,
    pub course: Course,
    pub lists: LineLists,
    /// In list order: places, once ranked.
    pub cards: Vec<Entry>,
    /// The track's paths. Shared with every copy of the ride until one walks them.
    pub track: std::sync::Arc<TrackPaths>,
}

/// What one tick of a race's laps told, by player.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LapsFrame {
    pub cards: Vec<(usize, RaceNotice)>,
    /// The finish notices, their cards turned into players.
    pub finish: Vec<FinishNotice>,
}

impl Laps {
    /// The laps of a race on `track`, its line `course`, one card per rider in `riders` (where each
    /// stands and its card flags, in player order), each joined as the manager's reset joins it
    /// ([`RaceRules::join`]), its bike's word that of a rider standing there. The lap line reads the
    /// lap's length off the track, as the load measured it ([`TrackPaths::load`]).
    ///
    /// The port's own: a fresh card's spot starts at the line's, so a rider on no stretch keeps a spot
    /// on the paths (the original's fresh card holds none).
    pub fn new(mut rules: RaceRules, mut course: Course, mut track: TrackPaths, riders: &[(Vf, u64)]) -> Laps {
        (track.ahead, track.behind) = RACE_REACH;
        course.lap_length = track.lap_length;
        let lists = LineLists { reach: F(20.0), ..LineLists::default() };
        let mut cards = Vec::with_capacity(riders.len());
        for (player, &(at, flags)) in riders.iter().enumerate() {
            let lap = LapCard { flags, seen: Seen { now: at, last: at }, spot: course.line_spot, ..LapCard::default() };
            let mut card = RaceCard { lap, ..RaceCard::default() };
            let feed = CardFeed::standing(at, Vf::default());
            rules.join(&mut card, Some(&feed), &mut track, Some(course.line_spot), &lists);
            cards.push(Entry { player, card, stats: Tracker::default() });
        }
        Laps { rules, course, lists, cards, track: std::sync::Arc::new(track) }
    }

    /// The drop: the manager started, and every card that takes a line test taking part.
    pub fn start(&mut self) {
        self.rules.lap.flags |= 1;
        for e in &mut self.cards {
            if e.card.lap.flags & card_flags::NO_LINE == 0 {
                e.card.lap.flags |= card_flags::TAKING_PART;
            }
        }
    }

    /// One tick of the race handler, `dt` long, every rider's bike as `riders` tells it (in player
    /// order): the opening look for a rider still raced, each card in list order — its owner's riding
    /// bit and word ([`RaceCard::riding_bit`], [`RaceCard::feed`]), then the card's step timed off the list head's clock — and the close.
    pub fn tick(&mut self, dt: F, riders: &[CardFeed], rng: &mut Rng) -> LapsFrame {
        let mut frame = LapsFrame::default();
        if self.cards.is_empty() {
            return frame;
        }
        let track = std::sync::Arc::make_mut(&mut self.track);
        self.rules.look_for_waited_for(self.cards.iter().map(|e| e.card.lap.flags));
        for k in 0..self.cards.len() {
            let leader_time = self.cards[0].card.lap.race_time;
            let e = &mut self.cards[k];
            if let Some(f) = riders.get(e.player) {
                e.card.riding_bit(f);
                e.card.feed(f);
            }
            let said = self.rules.card_on_lines(dt, &mut e.card, None, track, &self.course, &self.lists, leader_time);
            // The owner hears its lap with the place the last close left on the card.
            for _ in said.iter().filter(|n| **n == RaceNotice::Line(LineNotice::Lap)) {
                e.stats.lap(e.card.lap.place);
            }
            frame.cards.extend(said.into_iter().map(|n| (e.player, n)));
        }
        let before: Vec<usize> = self.cards.iter().map(|e| e.player).collect();
        let said = self.rules.lap.close(dt, &mut self.cards, &[], rng);
        // Each place change, to the card's owner, with the card's place as the ranking left it.
        for n in &said {
            if let FinishNotice::PlaceLost { card, .. } | FinishNotice::PlaceGained { card, .. } = *n {
                let place = self.cards[card].card.lap.place;
                self.cards[card].stats.place_changed(matches!(n, FinishNotice::PlaceLost { .. }), place);
            }
        }
        let after = |k: usize| self.cards[k].player;
        frame.finish = said
            .into_iter()
            .map(|n| match n {
                FinishNotice::Over { card } => FinishNotice::Over { card: before[card] },
                FinishNotice::TimeUp { card } => FinishNotice::TimeUp { card: before[card] },
                FinishNotice::PlaceLost { card, ahead } => FinishNotice::PlaceLost { card: after(card), ahead: ahead.map(after) },
                FinishNotice::PlaceGained { card, behind } => FinishNotice::PlaceGained { card: after(card), behind: behind.map(after) },
                FinishNotice::Lead { card } => FinishNotice::Lead { card: after(card) },
            })
            .collect();
        frame
    }

    /// Player `player`'s card.
    pub fn card(&self, player: usize) -> Option<&LapCard> {
        self.cards.iter().find(|e| e.player == player).map(|e| &e.card.lap)
    }

    /// The race's end has been told: every rider it waits for is done (or the finish wait ran out),
    /// and the others' times are made up from their gaps.
    pub fn over(&self) -> bool {
        self.rules.lap.flags & race_flags::OVER_TOLD != 0
    }

    /// **Whether the course keeps player `player`'s put-back pose** (F109): once the race has started,
    /// a card with [`race_card_flags::COMPUTER_AIM`] (every card of sx01's live race) has its bike's
    /// saved pose ([`crate::ride::Ride::back`]) written only from what the course tells it
    /// ([`RaceNotice::Aim`], through [`aim_back`]), never from the bike's own spot. SLUS-20767's saved
    /// pose writer `FUN_0027e9d0` takes the told position in place of the bike's when the card's
    /// flag `0x800000` is set (journal/2026-12-06-R81-put-back-gate); the course tells it only while
    /// the rider is on the track ([`RaceRules::computer_aim`]), so off it the pose is the last one
    /// kept there.
    pub fn keeps_back(&self, player: usize) -> bool {
        self.rules.lap.flags & 1 != 0 && self.card(player).is_some_and(|c| c.flags & race_card_flags::COMPUTER_AIM != 0)
    }
}

/// **The put-back pose the course's aim keeps** (F109): SLUS-20767's `FUN_0027e9d0` on a card with
/// the computer aim, handed the aim's `point` and its way `ahead`. The put-back record's clearance
/// test ([`crate::ride::clearance`], `FUN_0027e530`) sets the point on the ground there; a spot it
/// refuses, or ground steeper than up.y 0.8, keeps nothing (`None`). The pose is that spot, the way
/// with its height zeroed and made unit, and the ground's normal. The original lifts the spot along
/// the old up by the bike's `+0x13a0`, which only its constructor writes, with 0 (R81), so no lift
/// is added; and it skips the overhead test it runs on the bike's own spot. The world must keep the
/// spot ([`crate::world::World::keeps`]), as for the bike's own record.
pub(crate) fn aim_back(point: Vf, ahead: Vf, world: &mut dyn crate::world::World, curve: &crate::camera::CurveTable,
                       cache: &mut Option<Box<crate::back_search::Cache>>) -> Option<crate::ride::Back> {
    let (spot, normal, clear) = crate::ride::clearance(point, ahead, world, curve, cache);
    if !clear || !(F(normal.y()) > F(0.8)) || !world.keeps(spot) {
        return None;
    }
    Some(crate::ride::Back { at: spot, facing: crate::ride::flat_unit(ahead), up: normal })
}

// --- the rider's statistics tracker (S319) -----------------------------------------------------------

/// **A bike's statistics tracker** (S319): the counts the results menu shows beside each card, kept
/// in the bike itself (the tracker inside a motocross bike, which its card's owner listeners and its
/// own update write). Only the words the results read are kept, and the two latches behind the
/// preload and clutch counts; the tracker's air clock, top speed, wheelie clocks and per-lap list are
/// not ported.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Tracker {
    /// Laps counted while the card held first place (`+0x24`).
    pub laps_led: i32,
    /// Places gained into first (`+0x28`).
    pub times_in_lead: i32,
    /// Places gained (`+0x2c`) and lost (`+0x30`).
    pub passes: i32,
    pub times_passed: i32,
    /// Wreck entries, every one, re-wrecks and a reason of 0 among them (`+0x34`).
    pub wrecks: i32,
    /// Preloads (`+0x38`) and clutch pulls (`+0x3c`): each counted once as it starts.
    pub preloads: i32,
    pub clutches: i32,
    /// Whether the preload (`+0x50`) and the clutch (`+0x54`) are being held, as last counted.
    pub preload_held: bool,
    pub clutch_held: bool,
    /// The odometer (`+0x78`, S386): feet ridden forward since the grid placed the bike
    /// ([`Tracker::ride`]). The results' stats commit counts it as the feet ridden.
    pub odometer: F,
    /// The ride's wreck entries ([`crate::state::Ride::entries`]) as last seen, which
    /// [`Tracker::bike`] counts on from. The port's own: the original counts in the wreck entry
    /// itself. `None` until the first look, which only takes the baseline.
    pub entries_seen: Option<i32>,
}

impl Tracker {
    /// The card's owner heard that its lap was counted: one more lap led if the card is first.
    pub fn lap(&mut self, place: i32) {
        if place == 1 {
            self.laps_led = self.laps_led.wrapping_add(1);
        }
    }

    /// The card's owner heard that it lost (`lost`) or gained a place, `place` being its card's place
    /// as it is told: a gain into first is a time in the lead as well as a pass.
    pub fn place_changed(&mut self, lost: bool, place: i32) {
        if lost {
            self.times_passed = self.times_passed.wrapping_add(1);
        } else {
            self.passes = self.passes.wrapping_add(1);
            if place == 1 {
                self.times_in_lead = self.times_in_lead.wrapping_add(1);
            }
        }
    }

    /// The rider came off (any wreck entry).
    pub fn wrecked(&mut self) {
        self.wrecks = self.wrecks.wrapping_add(1);
    }

    /// The bike's update, after its physics: a preload counts as the preload timer (`+0x4b0`) leaves
    /// 0, a clutch pull as the clutch lever (`+0x644`) does, each once until it is back at or under 0.
    pub fn controls(&mut self, preload_timer: F, clutch: F) {
        fn edge(held: &mut bool, count: &mut i32, x: F) {
            if !*held {
                if !le(x, F::ZERO) {
                    *count = count.wrapping_add(1);
                    *held = true;
                }
            } else if le(x, F::ZERO) {
                *held = false;
            }
        }
        edge(&mut self.preload_held, &mut self.preloads, preload_timer);
        edge(&mut self.clutch_held, &mut self.clutches, clutch);
    }

    /// The bike's update is starting, before its physics: the odometer goes on by the bike's
    /// forward speed ([`odometer_speed`]) over `dt`, a speed under zero counted as zero.
    pub fn ride(&mut self, dt: F, speed: F) {
        let speed = if lt(speed, F::ZERO) { F::ZERO } else { speed };
        self.odometer = F(fpu::add(self.odometer.0, fpu::mul(speed.0, dt.0)));
    }

    /// The race grid placed the bike: the counts, latches and odometer start over, except in a freestyle event,
    /// which keeps them. The port's own baseline of wreck entries is kept either way.
    pub fn placed(&mut self, freestyle: bool) {
        if !freestyle {
            *self = Tracker { entries_seen: self.entries_seen, ..Tracker::default() };
        }
    }

    /// The bike's frame is over: the wreck entries since the last look counted, then the preload and
    /// clutch latches. A count of entries that went back is taken as a fresh ride's.
    pub fn bike(&mut self, b: BikeCounts) {
        if let Some(seen) = self.entries_seen {
            let new = if b.wreck_entries >= seen { b.wreck_entries - seen } else { b.wreck_entries };
            (0..new).for_each(|_| self.wrecked());
        }
        self.entries_seen = Some(b.wreck_entries);
        self.controls(b.preload_timer, b.clutch);
    }
}

/// What a bike's frame leaves for its [`Tracker`]: its preload timer, its clutch lever, and its ride's
/// wreck entries so far.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct BikeCounts {
    pub preload_timer: F,
    pub clutch: F,
    pub wreck_entries: i32,
}

/// **The bike's forward speed as its odometer reads it** (S386), at the top of the bike's update:
/// with the front wheel touching, the bike's speed (`+0x438`, [`crate::air::Air::contact_vel`]'s
/// `z`); off it, the chassis' velocity along the transform's forward row with its height taken out
/// and made unit length — the up row instead while the forward row points straight up or down.
pub fn odometer_speed(ride: &crate::ride::Ride) -> F {
    let m = ride.transform();
    forward_speed(ride.front.w.contact, F(ride.air.contact_vel.z()), m.0[2], m.0[1], ride.chassis.vel)
}

/// [`odometer_speed`] off the words it reads: whether the front wheel is touching, the bike's speed,
/// the transform's forward and up rows and the chassis' velocity.
pub fn forward_speed(touching: bool, speed: F, forward: Vf, up: Vf, vel: Vf) -> F {
    if touching {
        return speed;
    }
    let y = F(forward.y());
    let row = if le(y, F(-1.0)) || !lt(y, F::ONE) { up } else { forward };
    let flat = Vf::new(row.x(), 0.0, row.z(), row.w());
    let dir = flat.merge(Dest::XYZ, flat.mul_q(vu::rsqrt(1.0, vu::dot3(flat.0, flat.0))));
    F(fpu::madd(fpu::mula(vel.x(), dir.x()), vel.z(), dir.z()))
}

impl Laps {
    /// Player `player`'s bike is starting its frame: its tracker's odometer goes on by `speed`
    /// ([`odometer_speed`], measured before the frame) over `dt` ([`Tracker::ride`]).
    pub fn ride(&mut self, player: usize, dt: F, speed: F) {
        if let Some(e) = self.cards.iter_mut().find(|e| e.player == player) {
            e.stats.ride(dt, speed);
        }
    }

    /// Player `player`'s bike has had its frame ([`Tracker::bike`]).
    pub fn bike(&mut self, player: usize, b: BikeCounts) {
        if let Some(e) = self.cards.iter_mut().find(|e| e.player == player) {
            e.stats.bike(b);
        }
    }

    /// Player `player`'s tracker.
    pub fn stats(&self, player: usize) -> Option<&Tracker> {
        self.cards.iter().find(|e| e.player == player).map(|e| &e.stats)
    }
}

// --- the card join (S301) ----------------------------------------------------------------------------

/// Flag bits the card join reads beside [`card_flags`] and [`race_flags`].
pub mod join_flags {
    /// The card's flags a join keeps; every other bit is cleared and [`JOINED`] set.
    pub const KEPT: u64 = 0x1a8_801c;
    /// Set by every join: the jump watch's [`super::race_card_flags::WAS_GROUNDED`].
    pub const JOINED: u64 = 0x800;
    /// A card that keeps its best lap through a join (what sets it was not traced).
    pub const KEEPS_BEST: u64 = 0x20_0000;
    /// The score manager's: every card keeps its best lap, its odometer and its jump bests through a
    /// join (what sets it was not traced).
    pub const KEEP_CARDS: u32 = 0x1_0000;
    /// The track's [`super::TrackPaths::word_34`] bits a join reads, for a card that takes the line
    /// test: the card starts [`super::card_flags::BEHIND_LINE`], and its first lap cannot be its best,
    /// [`super::card_flags::NO_BEST`].
    pub const TRACK_BEHIND_LINE: u32 = 0x4;
    pub const TRACK_NO_BEST: u32 = 0x8;
}

impl TrackPaths {
    /// [`TrackPaths::find_spot`] asked for no spot, with `ahead` and `behind` negative (the card
    /// join's on-track word): 1 when any searched stretch's ring holds `point`, else 0. With no out the
    /// original takes the first candidate and measures nothing, so the paths' scratch words are
    /// untouched; the candidates are gathered (and a pool that runs dry is left short) as there.
    pub fn holds_any(&mut self, ahead: F, behind: F, point: Vf) -> i32 {
        let (px, pz) = (F(point.x()), F(point.z()));
        let reach = ahead + behind;
        let mut taken = 0;
        for i in 0..self.paths.len() {
            if self.paths[i].flags & path_flags::NOT_SEARCHED != 0 {
                continue;
            }
            for n in 0..self.paths[i].nodes.len() - 1 {
                let (here, next) = (&self.paths[i].nodes[n], &self.paths[i].nodes[n + 1]);
                let (hx, hz) = (F(here.points[0].x()), F(here.points[0].z()));
                let r = here.span + reach;
                if !(flat_sq(hx - px, hz - pz) < r * r) || !ring_holds(point, here, next) {
                    continue;
                }
                if self.free_candidates == 0 {
                    return 0;
                }
                self.free_candidates -= 1;
                taken += 1;
            }
        }
        self.free_candidates += taken;
        i32::from(taken != 0)
    }
}

impl RaceRules {
    /// **The card join** of a path race (the score manager's mode 2, with a track), as the manager's
    /// reset runs it on each card before the countdown.
    ///
    /// The card's flags keep [`join_flags::KEPT`] and take [`join_flags::JOINED`]; a card that takes
    /// the line test starts behind the line in a ghost race or on a track that says so, and on its
    /// track's word without a best lap ([`join_flags`]). The distances to the line are a million, the
    /// race's counts and clocks 0, the best lap gone (unless the card or the manager keeps it), the
    /// time left the race's limit, the next checkpoint the first, and the checkpoint words cleared
    /// under [`race_flags::CHECKPOINTS`]. Then the owner's look at the card, its bike's word (`feed`,
    /// [`RaceCard::feed`]; `None` for an owner that says nothing), and the card sees its rider where
    /// it is, now and the tick before.
    ///
    /// Then the path: the rider's spot (the path spot at its position, holding stretches only —
    /// [`crate::ai::follow::spot`] — left as it was when there is none) is kept and aimed at; on the
    /// track by the spot search with no reach ([`TrackPaths::holds_any`]); and the lap is the path
    /// distance from the spot to the line (`line_spot`; the track's lap length with no line), none of
    /// it behind. Unless the manager keeps them, the odometer and the jump count and bests go. The
    /// last jump, the height and speed words, the look and the path's way ahead (`(0, 0, 0, 1)`), the
    /// warnings' clocks, the attack clock, the take-off and landing (`(0, 0, 0, 1)`) and the time on
    /// the ground go too, the way back to the track is `(0, 0, 1)` (`w` kept), and the lap records go
    /// back to the manager's pool.
    ///
    /// Left out: the words of the card the port does not keep, the listeners' calls, and a gate race's
    /// or fast-lap attack's own work.
    pub fn join(&mut self, card: &mut RaceCard, feed: Option<&CardFeed>, track: &mut TrackPaths, line_spot: Option<Spot>, lists: &LineLists) {
        let c = &mut card.lap;
        c.flags = c.flags & join_flags::KEPT | join_flags::JOINED;
        if c.flags & card_flags::NO_LINE == 0 {
            if self.lap.kind == race_kind::GHOST_RACE || track.word_34 & join_flags::TRACK_BEHIND_LINE != 0 {
                c.flags |= card_flags::BEHIND_LINE;
            }
            if track.word_34 & join_flags::TRACK_NO_BEST != 0 {
                c.flags |= card_flags::NO_BEST;
            }
        }
        c.to_line_kept = F(1.0e6);
        c.to_line = F(1.0e6);
        card.on_path = F::ZERO;
        c.progress = F::ZERO;
        c.place = 0;
        c.laps = 0;
        c.runs = 0;
        c.gates_passed = 0;
        c.lap_time = F::ZERO;
        c.lap_start = F::ZERO;
        let keep = self.lap.flags & join_flags::KEEP_CARDS != 0;
        if c.flags & join_flags::KEEPS_BEST == 0 && !keep {
            c.best_lap = F::ZERO;
            c.best_lap_no = -1;
        }
        c.race_time = F::ZERO;
        c.lap_clock = F::ZERO;
        c.gap = F::ZERO;
        c.off_track = F::ZERO;
        c.time_left = self.time_limit;
        c.gates_this_lap = 0;
        c.gate = (!lists.checkpoints.is_empty()).then_some(0);
        if self.lap.flags & race_flags::CHECKPOINTS != 0 {
            let n = lists.checkpoints.len();
            if c.lines_passed.is_empty() {
                c.lines_passed = vec![0; n];
            } else {
                c.lines_passed.iter_mut().take(n).for_each(|w| *w = 0);
            }
        }
        if let Some(f) = feed {
            card.feed(f);
        }
        let c = &mut card.lap;
        c.seen.last = c.seen.now;
        crate::ai::follow::spot(track, c.seen.now, true, &mut c.spot, None);
        c.kept_spot = c.spot;
        card.aim = c.kept_spot;
        // The original hands the spot search no answer to write, which skips its measuring.
        c.on_track = track.holds_any(F(-1.0), F(-1.0), c.seen.now);
        c.lap_length = match line_spot {
            Some(line) => track.distance(c.spot, line, true),
            None => track.lap_length,
        };
        c.laps_length = F::ZERO;
        let j = &mut card.jumps;
        if !keep {
            card.odometer = F::ZERO;
            j.count = 0;
            j.best_length = F::ZERO;
            j.best_height = F::ZERO;
            j.best_air_time = F::ZERO;
        }
        j.length = F::ZERO;
        j.height = F::ZERO;
        j.air_time = F::ZERO;
        j.rise = F::ZERO;
        c.record_word = 0;
        // The path's way ahead the join asks for at the spot is written over here: neither is kept.
        let unit_w = Vf([0.0, 0.0, 0.0, 1.0]);
        card.look = unit_w;
        card.ahead = unit_w;
        card.warnings = Warnings::default();
        c.attack_clock = F::ZERO;
        j.grounded = F::ZERO;
        card.to_track = Vf([0.0, 0.0, 1.0, card.to_track.w()]);
        j.takeoff = unit_w;
        j.landing = unit_w;
        self.lap.free_records = self.lap.free_records.wrapping_add(c.records.len() as u32);
        c.records.clear();
    }
}

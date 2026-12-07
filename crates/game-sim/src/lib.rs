//! **This is the crate you fill in: the game's own logic, ported.**
//!
//! It starts nearly empty on purpose. What is here is the shape that has survived contact with a real
//! port — the rules that are annoying to adopt later and cheap to adopt now. Delete the examples as you
//! replace them; keep the rules.
//!
//! # The shape
//!
//! ```text
//! crates/game-sim/src/
//!   lib.rs        this: the state type, the tick, the hash
//!   physics.rs    one module per subsystem of the original, named after what it does
//!   player.rs     …not after the file it was found in, and never after an address
//!   rules.rs
//!   replay.rs     the acceptance test: same input, same hash
//! ```
//!
//! Five rules, each of which exists because breaking it costs a week:
//!
//! 1. **No `f32` arithmetic operators anywhere in here.** Every float goes through [`ps2_float`]: `F` for
//!    scalars, `Vf` for VU0 vectors. The PS2's FPU chops where IEEE rounds and saturates where IEEE makes
//!    an infinity, so `a + b * c` in plain Rust is *a different number* from the original's, usually in
//!    the last bit and occasionally not. Every module in this crate starts with
//!    `#![deny(clippy::float_arithmetic)]`, which turns "I forgot" into a build failure.
//! 2. **No `std` transcendentals.** `sinf`, `atan2f`, `powf` and friends come from [`ps2_float::libm`],
//!    which is the algorithm the PS2 SDK shipped. `f32::sin` is accurate to whatever the host's libm
//!    feels like, which differs between x86-64 and aarch64, between glibc versions, and between debug and
//!    release — and each difference is a test that passes on your machine and fails in CI.
//! 3. **No hidden state.** Everything the simulation reads lives in one state value (here [`Sim`]), so a
//!    snapshot is a copy and a replay is a loop. `static mut`, thread locals, lazily-initialised caches
//!    and "I'll just read the clock" all end the same way: a desync nobody can reproduce.
//! 4. **No rendering, no input polling, no files, no time.** This crate is a pure function of (state,
//!    input). The app layer draws it and feeds it. That is what lets a test run ten thousand ticks a
//!    second, and what lets the same code run in a browser or in a netplay rollback.
//! 5. **Every ported function is proved.** `ps2-oracle` calls the original over generated inputs and
//!    compares bit for bit; `replay` proves whole matches. "It looks right" is not a result.
//!
//! # The loop
//!
//! ```
//! use game_sim::{Sim, Input};
//! let mut sim = Sim::new(0x1234_5678);
//! for _ in 0..60 {
//!     sim.tick(Input::default());
//! }
//! assert_eq!(sim.ticks, 60);
//! ```
//!
//! [`Sim::hash`] is the whole state in 64 bits, identical on every platform (see
//! [`state_hash`]). It is the single most useful thing in a port: print it per tick and a divergence
//! from the original — or between two machines — has an exact frame number instead of a vague
//! "sometime in the second rally".

#![forbid(unsafe_code)]
// Float operators are denied per module (see each `mod` below) rather than crate-wide, so that the few
// places that legitimately need host arithmetic — a hash, a test's statistics — can opt out knowingly.

use std::fmt;
use std::sync::Arc;

use ps2_float::{F, Vf};

use crate::input::{AXIS_CENTRE, Manager, PADS, Report};
use crate::phy::Phy;
use crate::ride::Controls;
use crate::rider::{Rider, Tables};
use crate::trick::Set;
use crate::world::{Flat, World};

/// One frame of controller input. Replace with the game's own buttons; keep it `Copy` and small, because
/// a replay fixture is a list of these.
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq, Hash)]
pub struct Input {
    pub buttons: u16,
    /// The left stick's two bytes less the centre, right and down positive, modulo 256: full right
    /// or down (`0xff`, +128) is the one an `i8` cannot hold, and wraps to -128 (S94).
    pub stick: (i8, i8),
}

/// The entire simulation state: the bike, the person on it, and the pads they are holding.
///
/// **This is the value the harness drives and the value the shell drives.** `replay::verify` steps
/// one of these; `crates/openmx` holds one and steps it with the track under it instead of a flat
/// floor. There is no second simulation and no example state beside it: a measurement taken off the
/// shell is a measurement of the thing a fixture compares.
///
/// Three of its fields are the run's *parameters* rather than its state, and are not in the walk
/// ([`crate::hash`]): [`Sim::tables`], which is read-only arithmetic built once, and [`Sim::phy`],
/// which is the vehicle's numbers as the disc carries them. Two runs of different bikes diverge in
/// the first tick's `bike.pos` regardless, which is the failure a reader wants to see.
pub struct Sim {
    /// How many simulation passes this state has been through. Tick 0 is the state a run starts
    /// from.
    pub ticks: u64,
    /// What the run was seeded with. The original's generator is [`rng::Rng`] and the ride draws
    /// nothing from it (see [`tick`]'s own docs); this is the word a fixture carries, kept in the
    /// state so that two runs from two seeds differ from tick 0 even where nothing has drawn yet.
    pub rng: u32,
    /// The tables the ride and the trick decoder read: built once, never written, and shared by
    /// every clone of this state rather than rebuilt per snapshot. Thirty thousand entries of arc
    /// cosine is not something a per-tick snapshot should copy, and a shared *immutable* table is
    /// not the hidden mutable state rule 3 is about.
    pub tables: Arc<Tables>,
    /// The bike's own parameters, off its `.phy`: shared by every clone of this state like the
    /// tables, because nothing in a ride writes them ([`snapshot`]).
    pub phy: Arc<Phy>,
    /// The binding table the bike's commands are read through (P73, P79): [`bindings::Table::SHIPPED`]
    /// unless a player picked another controller preset ([`Sim::set_presets`]). The original builds
    /// it when a ride starts and when the Controller Presets screen is left, never during a frame, so
    /// it is a constant of the ride like the bike's numbers: copied with a snapshot, kept local by a
    /// resync, and not hashed. A plane ride reads preset 0 whatever this says ([`Sim::table`]).
    pub bindings: bindings::Table,
    /// The input layer, read once a frame *before* the simulation — which is where the original
    /// reads it ([`tick`]). It is state and not a parameter: the press and release timers and the
    /// one-frame event queue are what a gesture is decoded out of.
    pub input: Manager,
    /// The bike and the rider on it.
    pub rider: Rider,
    /// The biplane, when the ride is a plane's: with one here [`Sim::step`] flies it and leaves the
    /// bike where it stands, as the original's Switch To Machine does. `None` is a bike ride, which
    /// walks and hashes exactly as it did before the plane was a lane ([`flight`]).
    pub plane: Option<flight::Flight>,
    /// The car, while the seat drives one online (S249, [`car::Lane`]): with one here the bike stands
    /// where it was left and is not stepped. `None`, a walk and the bytes are what they were before.
    pub car: Option<Box<car::Lane>>,
    /// The quad, while the seat rides one online (MD152, [`quad::Lane`]): with one here the bike stands
    /// where it was left and is not stepped. `None`, a walk and the bytes are what they were before.
    pub quad: Option<Box<quad::Lane>>,
    /// Players 2 to 8, in player order ([`Sim::add_player`]). Player 1 is [`Sim::rider`], on
    /// [`Sim::phy`], as it always was; an empty list is a one-player session, which steps, walks and
    /// hashes exactly as the simulation did before there could be a second ([`Sim::step_all`]).
    pub others: Vec<Player>,
    /// This player's session markers (P88): five saved spots and the d-pad's selection, stepped by
    /// [`markers::frame`] after the tick. Untouched, it is not walked or sent, so every state that
    /// never used them hashes and encodes as before.
    pub markers: markers::Markers,
    /// Where this ride's machines start, every seat's (P132): marker slot 1 while the player has put
    /// nothing there. A constant of the map like [`Sim::phy`], shared by every clone, never hashed
    /// or sent: every machine derives the same, and a resync keeps this one's ([`snapshot`]).
    pub home: Arc<markers::Home>,
    /// The track's path cars (S81): the train and the trucks that drive a clip's path, stepped at the
    /// top of every tick, before the riders, which is where the original's scene walk moves them.
    /// Empty on a track without them, and then not walked or sent ([`traffic`]).
    pub traffic: traffic::Traffic,
    /// The freestyle event (P155): the track's stunt zones, and the competition a rider riding into
    /// one starts, stepped at the top of every tick before the riders. A ride without zones never
    /// starts one, and a fresh event is not walked or sent ([`event::Event::fresh`]).
    pub event: event::Event,
    /// A race's start (S13b): the start gate, its watch over the riders while it is closed and the
    /// countdown that drops it, stepped at the top of every tick before the riders, after the event.
    /// `None` — every ride but a race — steps, walks and encodes as before ([`race::Race`]).
    pub race: Option<Box<race::Race>>,
    /// The AI riders (S323, [`ai::Lane`]): each one's brain thinks before its bike's frame and
    /// hands it the controls ([`Sim::step_all`]). `None` — every ride with no AI rider — steps and
    /// hashes as before. Not on the wire yet: a resync keeps this machine's lane. In a race the
    /// brains draw on [`race::Race::rng`], the one generator, after the race manager's tick (S333).
    /// The lane's own is for a ride with no race. So do the riders' own draws in their frames, the
    /// riding ragdoll's with them, the bodies', notes' and dust's, and a plane's (S387,
    /// [`Sim::lend_rng`]).
    pub ai: Option<Box<ai::Lane>>,
    /// A free ride's seeker world (S316): the map's jumps, targets and start zones the AI riders
    /// seek from, with a set per rider, built once at the map's load ([`Sim::load_seek`]). `None` —
    /// a map with no hit data, or a session that never loaded it — is what every state was before.
    /// Nothing steps it yet (the AI lane, S323), so it is not walked or sent.
    pub seek: Option<Box<ai::seek::World>>,
    /// The players' engine notes (S328b, [`engine_note`]): their sample picks draw on the race's
    /// generator. `None` — a ride whose shell plays its own note — draws nothing for them, as every
    /// state did before. Not on the wire yet, like the lane.
    pub notes: Option<Box<engine_note::Notes>>,
    /// The bikes' particle emitters (S328c, [`dust`]): those that place particles draw on the race's
    /// generator. `None` — a ride whose shell runs its own particles — draws nothing for them, as every
    /// state did before. Not on the wire yet, like the notes.
    pub dust: Option<Box<dust::Dust>>,
    /// The bikes' tyre tracks (S448, [`tire_track`]): their render-pass updates draw on the race's
    /// generator, one a row handed to a strip. `None` draws nothing for them, as before. Not on the
    /// wire yet, like the dust.
    pub tracks: Option<Box<tire_track::Tracks>>,
    /// The machines parked on the map, nobody in them (S461): each one's hull where its body rests
    /// ([`ai::parked_hull`]), which the AI riders' avoidance walks and sweeps ([`ai::WorldScene`]).
    /// free09's monster truck is one. Empty — what every ride had before — walks as it did. Fixed
    /// for the ride, like [`Sim::home`]: not walked, hashed or sent.
    pub parked: Arc<[world::Prop]>,
    /// The parked cars as the riders' bikes meet them (S485, [`car::Parked`]): each one's hull in
    /// the bikes' list, struck, woken and pushed, and stepped while awake. Empty — what every ride
    /// had before — steps and hashes as it did. On the wire behind their own tag since S486, the
    /// `.phy`, hull and ray probe kept this machine's ([`snapshot::encode`]).
    pub parked_cars: Vec<car::Parked>,
    /// The parked planes as the riders' bikes meet them (S494, [`parked_plane`]): free10's biplane
    /// with nobody aboard, stepped every frame, its hull in the bikes' list after the parked cars'
    /// and its body pushed. Empty — what every ride had before — steps and hashes as it did. On the
    /// wire behind their own tag, the ray probe, hull and wreck kept this machine's.
    pub parked_planes: Vec<flight::Flight>,
    /// The parked helicopters the same (S494a, [`parked_heli`]): free06's Kiowa with nobody aboard,
    /// stepped every frame after the parked planes, its hull in the bikes' list after theirs. Empty
    /// steps and hashes as before; on the wire behind their own tag, the rotor's rays and the hull
    /// kept this machine's.
    pub parked_helis: Vec<parked_heli::ParkedHeli>,
    /// The other local seats' bikes when several seats ride with this Sim's AI riders (F79,
    /// [`ai::Ridden`]), told by the shell before this Sim's pass as it tells [`race::Race::guests`]:
    /// the AI riders' scene walk hands them out after the Sim's own players' ([`Sim::think`]), as
    /// the original's walks every bike in its moving structure. Empty — one seat, or no AI rider —
    /// thinks as before. Refilled every pass, so not in the state hash or on the wire.
    pub ridden_guests: Vec<ai::Ridden>,
    /// The parked cars held outside this Sim's step (F75b): split screen's seats share one copy of
    /// them, which the shell frames before every seat's bike and sleeps after them all, and lends to
    /// the Sim with AI riders for its pass. Raised, its bikes still strike, push and wreck on
    /// [`Sim::parked_cars`], but its step neither frames them ahead of its bikes nor sleeps them after
    /// ([`Sim::parked_cars_frame`], [`Sim::parked_cars_sleep`]). Lowered — one seat — steps as before.
    /// The shell's, set every pass, so not in the state hash or on the wire.
    pub parked_cars_held: bool,
    /// The order the original's collision node lists the riders' bikes in (S513,
    /// [`node_order`]), which their searches go in: followed every pass from the riders' wrecks and
    /// put-backs. In the state hash and on the wire only once a put-back has moved it from player
    /// order; a state with P2 first (C10's 2p state, S504) is seeded with [`node_order::NodeOrder::saved`].
    pub bike_order: node_order::NodeOrder,
    /// The other seats' wreck bikes' strikes on this Sim's bike (S511, [`ridden_wreck::wreck_meets`]):
    /// split screen's and online's seats are Sims of their own, whose downed riders' wreck bikes the
    /// shell ticks among every seat's bike ahead of the bikes' frames; the seat's step files their
    /// mirrors on its bike's list after its own strikes ([`ridden_wreck::file_struck`]). Made and
    /// spent within one tick, so not in the state hash or on the wire.
    pub struck_wrecks: Vec<ridden_wreck::Struck>,
}

/// On a world that wraps (MD29), the copy of the point `at` nearest `from`, one width over on each
/// wrapped axis where that is nearer: where another rider is, seen across a seam. `at` itself on
/// every world that does not wrap.
pub fn nearest_copy(world: &dyn world::World, from: Vf, at: Vf) -> Vf {
    let wrap = world.wrap();
    let Some(area) = world.area().filter(|_| wrap != [false, false]) else { return at };
    let near = |on: bool, from: F, at: F, side: F| -> F {
        if !on {
            return at;
        }
        let half = side * F(0.5);
        if at - from > half {
            at - side
        } else if from - at > half {
            at + side
        } else {
            at
        }
    };
    Vf::new(
        near(wrap[0], F(from.x()), F(at.x()), area.width).0,
        at.y(),
        near(wrap[1], F(from.z()), F(at.z()), area.depth).0,
        at.w(),
    )
}

/// The most riders a session holds: the original's start fills a field of up to eight.
pub const MAX_PLAYERS: usize = 8;

/// A player after the first: their own bike's numbers and the rider on it — controls, bike, tricks,
/// wreck and recovery all inside the [`Rider`].
#[derive(Clone, Debug)]
pub struct Player {
    /// The bike this player rides, off its `.phy`. A parameter of the run like [`Sim::phy`], left
    /// out of the walk for the same reason, and shared by every clone of the state the same way
    /// ([`snapshot`]).
    pub phy: Arc<Phy>,
    pub rider: Rider,
}

impl Sim {
    /// A fresh state from a seed, on the stand-in bike and a level floor ([`stock`]).
    ///
    /// A seed is not enough to describe a ride — the bike, its wheel mounts, the spawn and the
    /// track all come off the user's own disc — so what a bare seed builds is the bike this crate
    /// can build without one. A fixture that means to prove the port against a recording of the
    /// original carries a whole state in [`replay::Fixture::start`] instead.
    pub fn new(seed: u32) -> Sim {
        let tables = Arc::new(Tables::build());
        let phy = stock::phy(&tables.ride.curve);
        let mut sim = Sim::ride(seed, tables, phy, stock::SPAWN, stock::FACING, Set::default());
        // The wreck test off, which is the stand-in's own doing and not the original's: a bike
        // placed on a start line has no velocity and has not asked the ground anything yet, and
        // S10's airborne test answers `NoseDive` on the first frame of exactly that state
        // ([`stock`] has the reproducer). A down rider is not integrated, so with the test on, the
        // state a bare seed builds would stop being a ride on its first tick — and every fixture
        // the port records against itself starts here.
        sim.rider.sense.wrecks_enabled = false;
        sim
    }

    /// A state built around a bike somebody has read off a disc: the shell's constructor.
    ///
    /// `set` is the rider's own 24 stunts ([`trick::Stunts::selection`]); the wheel mounts are
    /// [`stock::mounts`]'s, because the model's own wheel nodes are the renderer's side of the disc.
    pub fn ride(
        seed: u32,
        tables: Arc<Tables>,
        phy: Phy,
        at: Vf,
        facing: Vf,
        set: Set,
    ) -> Sim {
        let mounts = stock::mounts(&phy);
        let rider = Rider::new(&phy, mounts, at, facing, set);
        Sim::with_rider(seed, tables, phy, rider)
    }

    /// A state around a rider somebody else built.
    ///
    /// The shell takes the wheel mounts off the bike *model's* own nodes rather than off the `.phy`
    /// (`crates/openmx/src/main.rs`, S22) and turns the wreck test on or off from its command line,
    /// so it builds the [`Rider`] itself and hands it over. Everything else about a state is the
    /// same whichever way the bike arrived.
    pub fn with_rider(seed: u32, tables: Arc<Tables>, phy: Phy, rider: Rider) -> Sim {
        let mut input = Manager::new();
        // Pad 0 plugged in and pad 1 not, which is the shape every capture of this game was taken
        // in and the shape a one-player session has.
        input.pad_mut(0).connected = true;
        Sim {
            ticks: 0,
            rng: seed,
            tables,
            phy: Arc::new(phy),
            bindings: bindings::Table::SHIPPED,
            input,
            rider,
            plane: None,
            car: None,
            quad: None,
            others: Vec::new(),
            markers: markers::Markers::default(),
            home: Arc::default(),
            traffic: traffic::Traffic::default(),
            event: event::Event::default(),
            race: None,
            ai: None,
            seek: None,
            notes: None,
            dust: None,
            tracks: None,
            parked: Arc::default(),
            parked_cars: Vec::new(),
            parked_planes: Vec::new(),
            parked_helis: Vec::new(),
            ridden_guests: Vec::new(),
            parked_cars_held: false,
            bike_order: node_order::NodeOrder::default(),
            struck_wrecks: Vec::new(),
        }
    }

    /// **One frame of the simulation**, in the original's order: the pads are read, and then the
    /// world moves ([`tick`] is what calls this, and says why that order is not negotiable).
    ///
    /// The world is an argument rather than a field because it is the one thing in a ride that
    /// cannot be a snapshot: the shell's is a track's terrain and its collision meshes borrowed out
    /// of the disc's archives, and a fixture's is a flat floor. Everything else a frame touches is
    /// in `self`.
    pub fn frame(
        &mut self,
        dt: F,
        reports: &[Report; PADS],
        world: &mut dyn World,
    ) -> crate::rider::Frame {
        let controls = self.poll(dt, reports);
        self.step(dt, &controls, world)
    }

    /// **The map's parked machines** (S484): [`Sim::parked`] built from each car settled with nobody
    /// in it ([`car::Machine::settle`]) and its `f.col` hull ([`car::Kind::hull`]), stood where its
    /// body sleeps ([`ai::parked_hull`]), in the order given.
    pub fn park<'m>(&mut self, machines: impl IntoIterator<Item = (track::Mesh, &'m car::Machine)>) {
        self.parked = machines.into_iter().map(|(hull, m)| ai::parked_hull(hull, &m.body)).collect();
    }

    /// **The map's parked cars as the riders' bikes meet them** (S485, [`car::Parked`]): held in
    /// [`Sim::parked_cars`], their hulls in the bikes' list, and [`Sim::parked`] the AI riders' hulls of
    /// them where they rest ([`car::Parked::ai_hull`]), in the order given.
    pub fn park_cars(&mut self, cars: Vec<car::Parked>) {
        self.parked = cars.iter().map(car::Parked::ai_hull).collect();
        self.parked_cars = cars;
    }

    /// **[`Sim::park_cars`] with the parked fliers** (F80): the helicopter and plane the original parks
    /// in play, each one's hull where it settled with nobody aboard, after the cars' in
    /// [`Sim::parked`], what the AI riders sweep. Fixed for the ride: the bikes do not strike them
    /// yet, and nothing steps them.
    pub fn park_cars_and_fliers(&mut self, cars: Vec<car::Parked>, fliers: impl IntoIterator<Item = world::Prop>) {
        self.parked = cars.iter().map(car::Parked::ai_hull).chain(fliers).collect();
        self.parked_cars = cars;
    }

    /// [`Sim::parked`] with its parked cars' hulls (its head, one a car, [`Sim::park_cars`]) stood
    /// where `cars` rest, and what follows them (the fliers, F80) kept; `None` where `parked` is
    /// shorter than `cars`, a list [`Sim::park`] made.
    pub fn parked_over(parked: &[world::Prop], cars: &[car::Parked]) -> Option<Arc<[world::Prop]>> {
        (parked.len() >= cars.len()).then(|| cars.iter().map(car::Parked::ai_hull).chain(parked[cars.len()..].iter().map(Sim::parked_copy)).collect())
    }

    /// A copy of a parked machine's hull (F80): every field but [`world::Prop::heard`], which no
    /// tick leaves raised, lowered.
    pub fn parked_copy(p: &world::Prop) -> world::Prop {
        world::Prop {
            mesh: p.mesh.clone(),
            to_world: p.to_world,
            from_world: p.from_world,
            centre: p.centre,
            radius: p.radius,
            moving: p.moving,
            heard: std::sync::atomic::AtomicBool::new(false),
            stadium: p.stadium,
        }
    }

    /// The woken parked cars' frame, ahead of the bikes' (S485, [`car::Parked::frame`]): which of them
    /// stepped and are at rest, for [`Sim::parked_cars_sleep`] after the bikes. Held outside the Sim
    /// ([`Sim::parked_cars_held`]), none: the shell framed them before every seat's bike.
    fn parked_cars_frame(&mut self, dt: F, world: &mut dyn World) -> Vec<bool> {
        if self.parked_cars_held {
            return Vec::new();
        }
        let tables = &self.tables.ride;
        // A sleeping car's tires' sort meets the knockable props and wakes them (B108).
        let props = &mut self.traffic.props;
        self.parked_cars.iter_mut().map(|p| p.frame_among(world, dt, &tables.acos, &tables.curve, Some(&mut *props))).collect()
    }

    /// The parked cars [`Sim::parked_cars_frame`] found at rest put to sleep, after the bikes struck
    /// them (S486, [`car::Parked::sleep`]); when one does, [`Sim::parked`] (one hull a car) stands
    /// the AI riders' hulls where they now rest. Held outside the Sim ([`Sim::parked_cars_held`]),
    /// nothing: the shell sleeps them after every seat's bike.
    fn parked_cars_sleep(&mut self, resting: &[bool]) {
        if self.parked_cars_held {
            return;
        }
        let mut slept = false;
        for (p, _) in self.parked_cars.iter_mut().zip(resting).filter(|(_, r)| **r) {
            p.sleep();
            slept = true;
        }
        if slept && let Some(parked) = Sim::parked_over(&self.parked, &self.parked_cars) {
            self.parked = parked;
        }
    }

    /// [`Sim::parked_cars_sleep`] for the cars a driven car's frame stepped (S499,
    /// [`car::cars_from_car`]), whose Sim is not stepped while its car is up.
    pub fn parked_cars_rest(&mut self, resting: &[bool]) {
        self.parked_cars_sleep(resting);
    }

    /// The pad half of a frame: the device manager's update, and the rider's hands off it.
    ///
    /// Split out of [`Sim::frame`] for the shell, which reads the pad on every frame and rides on
    /// only some of them (its pause is a page over a running frame in the original, and a stopped
    /// ride in a shell with no pages).
    pub fn poll(&mut self, dt: F, reports: &[Report; PADS]) -> Controls {
        self.input.tick(dt, reports);
        self.hands(0)
    }

    /// Player `i`'s hands off pad `i`: [`Controls::through`], and on a bike with a trick pack laid
    /// over it (MD16, [`Phy::tricks`]) the two extra trick buttons, which ride the report's R2 and L2
    /// — the shell's new layout moves the pad's Cross and Square there ([`trick_pack::EXTRA_CONTROLS`]).
    /// A bike on the original's tricks reads exactly what it always did.
    fn hands(&self, i: usize) -> Controls {
        let pad = self.input.pad(i);
        let phy = if i == 0 { &self.phy } else { &self.others[i - 1].phy };
        let mut c = Controls::through_stick(pad, self.table(), &phy.stick);
        if phy.tricks.is_some() && self.plane.is_none() {
            c.extra = trick_pack::EXTRA_CONTROLS.map(|k| pad.held(k));
        }
        c
    }

    /// Build the binding table on each pad's controller preset, pad 0 first, as the original's builder
    /// does when a ride starts or the Controller Presets screen is left (P79): the preset's eight
    /// commands on that pad, the fixed ones on both. Preset 0 on both is [`bindings::Table::SHIPPED`].
    pub fn set_presets(&mut self, presets: [usize; PADS]) {
        self.bindings = bindings::Table::built(presets.map(|p| p.min(bindings::PRESETS - 1)));
    }

    /// The table the pads are read through this frame: [`Sim::bindings`] on the bike, and preset 0 in
    /// a plane — on any vehicle but the bike the original builds preset 0 whatever the profile says.
    pub fn table(&self) -> &bindings::Table {
        if self.plane.is_some() { &bindings::Table::SHIPPED } else { &self.bindings }
    }

    /// The simulation half: one frame of the rider, and the tick counter behind it.
    ///
    /// With other players in the session they are stepped too, after player 1, each on what their
    /// own pad holds ([`Sim::step_all`]; a player with no pad of their own holds nothing). A caller
    /// that has every player's controls — online play, a fixture of several — calls `step_all`.
    pub fn step(&mut self, dt: F, controls: &Controls, world: &mut dyn World) -> crate::rider::Frame {
        // A lone rider among parked cars rides `step_all` too, which strikes them (S485), and among
        // parked planes (S494) and helicopters (S494a).
        if (!self.others.is_empty() || self.parks_fliers_or_cars()) && self.plane.is_none() {
            let mut all = self.pad_controls();
            all[0] = *controls;
            return self.step_all(dt, &all, world).swap_remove(0);
        }
        // The props' step waits for the bike's strike and push (S197, [`prop_contact`]). A downed
        // rider's wreck bike is on the props' node, struck by their rays in their pass (S243,
        // [`prop_wreck`]); a plane ride has none. A physical car's node update meets the bikes first (S251).
        self.cars_among(world, dt);
        let mut prop_movers = match self.plane {
            Some(_) => {
                self.hear_ridden();
                self.traffic.frame_held(dt, world)
            }
            None => self.frame_held_wrecked(dt, world, &[(0, self.players())]),
        };
        self.lend_cars();
        self.event_frame(dt);
        if self.plane.is_some() {
            // The other riders' bikes, where they stand, are in the plane's world (S95). Player 1's
            // own bike is not: the original takes it out of the world when its rider switches to the
            // machine (biplane.p2m2's state). A downed rider's bike and a ghost's are out too. On a
            // world that wraps (MD44), each where it is nearest the plane.
            let flying = self.plane.as_ref().map_or(Vf::ZERO, |p| p.body.position);
            // The bikes are searched in the list's order, player 1's slot its wreck bike's while it
            // flies and its landing back on the bike a put-back (S514, [`node_order`]).
            self.follow_bike_order();
            let bikes: Vec<flight_search::Bike> = self
                .others
                .iter()
                .map(|p| {
                    let mut transform = p.rider.ride.transform();
                    transform.0[3] = nearest_copy(&*world, flying, transform.0[3]);
                    flight_search::Bike { transform, in_world: p.rider.state.wreck.is_none() && !p.rider.ghost.on }
                })
                .collect();
            // The bikes are their riders' collision records, as split's are (N22b; B9 found the AI
            // bikes' frame collidables owned by their records in biplane.p2m2's state): the plane's
            // own rays name the bike they strike, its resolve pushes that bike's chassis, and the
            // mirrors go to the bike's record. Player 1's own bike is never one of them.
            // And the plane's hull is in the bikes' world, as split's is (N22a): their contacts and
            // its mirrors gathered from where the last tick left them all, before anyone is stepped,
            // player 1's bike out (B9a).
            let mut hulls: Vec<rider_contact::Hull<'_>> = self.plane.as_ref().and_then(|p| p.hull(0)).into_iter().collect();
            // And the parked cars' hulls after the plane's (S486): one a bike strikes is woken.
            let planes = hulls.len();
            let n = self.players();
            hulls.extend(self.parked_cars.iter().enumerate().map(|(k, p)| p.hull(n + planes + k)));
            let order = self.bike_order.of(n);
            let seated: Vec<(&Rider, bool)> = std::iter::once((&self.rider, false)).chain(self.others.iter().map(|p| (&p.rider, true))).collect();
            let (lists, mirrors, parked) = match rider_contact::contacts_met_in(&seated, &hulls, &order, dt, &*world) {
                Some((lists, mut mirrors)) => {
                    let parked = mirrors.split_off(planes.min(mirrors.len()));
                    (Some(lists), mirrors.into_iter().next().unwrap_or_default(), parked)
                }
                None => (None, Vec::new(), Vec::new()),
            };
            drop((seated, hulls));
            self.parked_struck(&parked);
            let riders: Vec<(&Rider, &Phy)> =
                std::iter::once((&self.rider, &*self.phy)).chain(self.others.iter().map(|p| (&p.rider, &*p.phy))).collect();
            let mut met = rider_contact::met_plane(&riders, 0, riders.len(), mirrors, flying, &*world);
            drop(riders);
            // The parked cars in the plane's world (S486a): their hulls struck by its rays and its
            // downed wreck bikes', their bodies on both resolves.
            let cars = self.parked_in_plane(flying, &*world);
            let plane = self.plane.as_mut().expect("a plane ride");
            // In a race the plane draws on the race's generator, the original's one `rand()` (S387).
            if let Some(race) = self.race.as_deref_mut() {
                std::mem::swap(&mut plane.rng, &mut race.rng);
            }
            // The plane's input step: the player's pad, through I6's mapping, into the five fields the
            // controls read. The bike's `controls` are not the plane's: the plane reads the pad itself.
            // What the bikes' struck listeners kept is for their wreck tests, which never wreck on a
            // plane's probe ([`flight_search::struck_wreck`]), so it goes no further.
            // The input slot runs before the frame, and the reset chord with it (S193: the shell's
            // `Plane::step` ran it, this lane did not, so a replay waited out a wreck the original's
            // L1+R1 had already put back).
            // The plane's put-back is player 1's poof too, for Props Put Back (S475).
            if plane.reset_chord(controls.respawn, &self.tables.ride.acos) {
                self.traffic.props.put_back_due = true;
            }
            let pad = flight::pad_through(self.input.pad(0), &self.phy.stick);
            // A downed rider's wreck bike meets the plane (S276, [`wreck_plane`]): its search with the
            // hull in its world before the plane's frame, its mirrors on the plane's list, and its
            // step, the plane's body on its resolve, after, which the rider's own step below does not
            // repeat.
            let mut riders: Vec<&mut crate::rider::Rider> = self.others.iter_mut().map(|p| &mut p.rider).collect();
            let (downed, wrecked_cars) = wreck_plane::search_downed_parked(&mut riders, plane, &cars, dt, world, &mut met);
            // The parked cars step in the plane's world (S489). A car woken by this frame's searches
            // steps in it and may sleep after it (S510): R53's oracle sets the controller's woken word
            // (car +0x50 +0x1b0, which holds off the rest test 0x15b400) in the enable, but each
            // substep clears it (0x15af5c), so a truck woken in a frame sleeps on it (R53's row 361).
            for (p, _) in self.parked_cars.iter_mut().zip(&wrecked_cars).filter(|(_, s)| **s) {
                p.struck();
            }
            met.cars = std::mem::take(&mut self.parked_cars).into_iter().enumerate().map(|(k, p)| car::InPlane::new(p, k)).collect();
            let meets = Some(&mut met);
            let (_struck, seam) = if self.traffic.props.is_empty() {
                plane.frame_met(dt, pad, world, &self.tables.ride, &bikes, meets)
            } else {
                // The plane's rays strike the knockable props, and theirs its hull; its world steps
                // ahead of theirs, which resolve their mirrors against it as their striker 0 (S241).
                // A prop it wakes searches in the props' pass (B34).
                plane.frame_props_in(dt, pad, world, &self.tables.ride, &bikes, meets, &mut self.traffic.props, 0, &mut prop_movers)
            };
            let stepped: Vec<bool> = met.cars.iter().map(|c| c.stepped).collect();
            // A car asleep and not stepped probed its ground in the plane's frame (B97, B102).
            self.parked_cars = std::mem::take(&mut met.cars).into_iter().map(|c| c.parked).collect();
            wreck_plane::step_downed(&mut riders, plane, downed, &mut met, dt, &*world, true);
            drop(riders);
            // The bikes the plane's resolve pushed take their chassis back; its mirrors on their
            // records (`met.struck`) go ahead of their own lists in their steps, below.
            let mut riders: Vec<&mut Rider> = std::iter::once(&mut self.rider).chain(self.others.iter_mut().map(|p| &mut p.rider)).collect();
            rider_contact::pushed_riders(&mut riders, &met);
            drop(riders);
            if let (Some(plane), Some(race)) = (self.plane.as_mut(), self.race.as_deref_mut()) {
                std::mem::swap(&mut plane.rng, &mut race.rng);
            }
            // The original steps its bike world after the plane's post every tick (S99's clock), so
            // the other riders ride on while player 1 flies (B9a).
            self.parked_from_plane(&met, &wrecked_cars);
            let resting: Vec<bool> = self.parked_cars.iter().zip(&stepped).map(|(p, s)| *s && p.machine.at_rest(&p.car)).collect();
            self.step_flown_riders(dt, std::mem::take(&mut met.struck), lists, world, &mut prop_movers);
            self.parked_cars_sleep(&resting);
            // The props' step after the riders, as on the ground: the plane its striker 0 and the
            // other riders' bikes theirs by player (S479). A plane that struck across a seam is seen
            // a width over by those it struck (MD254).
            self.props_step_flown(dt, &prop_movers);
            self.traffic.frame_late(dt, world);
            self.ticks += 1;
            return crate::rider::Frame { seam, ..crate::rider::Frame::default() };
        }
        let back_kept = self.race_ride(0, dt);
        // The bike's body rays against the cars (S137), gathered as the rider-against-rider contacts
        // are, before the bike is stepped.
        let cars = self.car_contacts(0, world, dt);
        // And against the knockable props (S197): what they strike is woken, and pushed in the frame.
        let mut strike = self.prop_strike_in(0, dt, &*world);
        // A woken car's rays' hits on the bike go on its list too (S251, [`Sim::cars_probed`]).
        let probed = self.traffic.probed.iter().any(|p| p.1 == 0);
        let said = if cars.is_empty() && strike.contacts.is_empty() && !probed {
            // The wheels stand on the props for the frame (S210, [`prop_wheel`]).
            self.lend_props(0);
            let kept = self.lend_rng(0);
            let said = self.rider.frame(&self.phy, &self.tables, controls, dt, world);
            self.rng_back(0, kept);
            self.props_back(0);
            said
        } else {
            let props = self.traffic.props.strike_in(&mut strike, dt, world, &mut prop_movers);
            let mut bump = self.bump(0, mover_contact::merged(cars, strike.contacts));
            bump.props = props;
            self.cars_probed(0, &mut bump);
            self.lend_props(0);
            let kept = self.lend_rng(0);
            let said = self.rider.frame_bumped(&self.phy, &self.tables, controls, dt, world, &[], Some(&mut bump));
            self.rng_back(0, kept);
            self.props_back(0);
            self.traffic.props.pushed(&bump.props);
            said
        };
        self.props_put_back_on(0, said.respawned);
        self.race_bike(0, controls.clutch, back_kept);
        // The bike's particle emitters, after the bike (S328c).
        self.dust_frame(0, dt);
        // Its tyre tracks' manager pass, beside the emitters (S448).
        self.tracks_switch(0);
        // What the wreck bike's rays pushed in its frame (S244).
        self.wreck_pushed_back(0);
        // The body's look-around clock, after the bike (S328a).
        self.bodies_look(dt, std::slice::from_ref(controls));
        // The engine note, after the body (S328b).
        self.notes_frame(dt, std::slice::from_ref(controls));
        // The race manager walks after the bikes (S291): it sees where this frame left them.
        let put_back = self.race_frame(dt, world);
        self.props_step(dt, &prop_movers);
        self.traffic.frame_late(dt, world);
        let mut said = said;
        said.respawned |= put_back.contains(&0);
        said.seam = self.rider.wrap_round(&*world);
        // The tyre tracks' rows, in the render pass after the sim half (S448).
        self.tracks_render();
        self.ticks += 1;
        said
    }

    /// Player `i` as the freestyle event's start reads them (P155): where their bike is, its speed,
    /// whether they are up on it, and their Circle.
    pub fn event_rider(&self, i: usize) -> event::Rider {
        let r = self.rider_of(i);
        event::Rider {
            at: r.ride.position(),
            speed: r.ride.chassis.speed,
            riding: self.plane.is_none() && r.state.wreck.is_none() && r.crash.is_none(),
            circle: i < input::PADS && self.input.pad(i).held(input::Control::Circle),
        }
    }

    /// The freestyle event's tick (P155, [`event::Event::tick`]): every rider where the last tick
    /// left them and every rider's card, in player order.
    fn event_frame(&mut self, dt: F) {
        if self.event.zones.is_empty() && self.event.on.is_none() {
            return;
        }
        let riders: Vec<event::Rider> = (0..self.players()).map(|i| self.event_rider(i)).collect();
        let mut cards: Vec<&mut crate::score::Score> = std::iter::once(&mut self.rider.score)
            .chain(self.others.iter_mut().map(|p| &mut p.rider.score))
            .collect();
        self.event.tick(dt, &riders, &mut cards);
    }

    /// **The bodies' look-around clocks** (S328a, [`crate::rider::Rider::body_look`]): every rider's
    /// body, after every bike's frame, with the controls each bike rode in `rode`. The original's
    /// bodies are actors of their own, walked after the riders in the game's player order — C33's
    /// four bodies run human, then the AI riders by their interfaces' player numbers — so a human
    /// (no pilot) goes first, in Sim order, and an AI rider by its seat's player number. Each draws
    /// on the game's one generator: the race's, or the AI lane's when there is no race (S387); with neither
    /// it is a free ride's presentation, and each body draws on its own pool.
    fn bodies_look(&mut self, dt: F, rode: &[Controls]) {
        let seat = |i: usize| self.ai.as_deref().and_then(|l| l.pilots.iter().find(|(p, _)| *p == i)).map(|(_, p)| p.seat.player);
        let mut order: Vec<(bool, usize, usize)> =
            (0..rode.len()).map(|i| seat(i).map_or((false, i, i), |player| (true, player, i))).collect();
        order.sort();
        for (_, _, i) in order {
            let rider = if i == 0 { &mut self.rider } else { &mut self.others[i - 1].rider };
            let rng = match (self.ai.as_deref_mut(), self.race.as_deref_mut()) {
                // In a race, the race's: the lane's own is for a ride with no race (S387).
                (_, Some(race)) => Some(&mut race.rng),
                (Some(lane), None) => Some(&mut lane.rng),
                (None, None) => None,
            };
            rider.body_look(dt, &rode[i], rng);
        }
    }

    /// **The race's generator lent to player `i`'s frame** (S387): in a race the rider's own draws —
    /// the wreck's throws, clanks and voices off [`Rider::idles`], and the riding ragdoll's at the
    /// frame's end ([`ragdoll_riding::Riding`]) — come off the original's one `rand()` in the order
    /// the frame makes them, between the AI brains' and the race manager's. Answers what the rider's
    /// pool held, for [`Sim::rng_back`]; `None`, with no race, lends nothing and the rider draws on
    /// its own as before.
    fn lend_rng(&mut self, i: usize) -> Option<(rng::Rng, bool)> {
        let shared = self.race.as_deref()?.rng;
        let rider = if i == 0 { &mut self.rider } else { &mut self.others[i - 1].rider };
        let kept = (rider.idles.rng, rider.idles.seeded);
        rider.idles.rng = shared;
        rider.idles.seeded = true;
        rider.lent_rng = true;
        Some(kept)
    }

    /// The race's generator back from player `i`'s frame, where its draws left it, and the rider's
    /// own pool as [`Sim::lend_rng`] found it.
    fn rng_back(&mut self, i: usize, kept: Option<(rng::Rng, bool)>) {
        let Some((own, seeded)) = kept else { return };
        let rider = if i == 0 { &mut self.rider } else { &mut self.others[i - 1].rider };
        let drawn = rider.idles.rng;
        (rider.idles.rng, rider.idles.seeded, rider.lent_rng) = (own, seeded, false);
        if let Some(race) = self.race.as_deref_mut() {
            race.rng = drawn;
        }
    }

    /// The race manager's tick (S13b, [`race::Race::tick`]): after every rider's frame, so each
    /// rider where this tick left it (S291's live sx01 start: the cards see the bikes' new places and
    /// a push is the chassis' velocity at the tick's end); a rider the closed gate caught is thrown
    /// back ([`race::push`]) and gets its penalty on its card, already run down a tick as the score
    /// manager's tick inside the race's does; when the countdown called the start's timeline (S304), every rider's
    /// chassis takes what it did ([`race::StartStep::apply`]: held at the countdown's zero, freed in
    /// the warning window); and on the drop every rider is let go ([`race::release`]). With laps, each
    /// bike tells its card where it is, its speed, its height over the world's ground and whether a
    /// wheel is down ([`race::RaceCard::feed`], S302a). Answers the players it put back on the track
    /// ([`Sim::off_too_long`], P403), whose frames the caller marks put back.
    fn race_frame(&mut self, dt: F, world: &mut dyn World) -> Vec<usize> {
        let Some(race) = &self.race else { return Vec::new() };
        let laps = race.laps.is_some();
        let players = self.players();
        // P350: and the riders of the other seats after the Sim's own, as their holder told them.
        let guests = race.guests.clone();
        let mut riders: Vec<race::CardFeed> = (0..players).map(|i| race::CardFeed::of(self.rider_of(i), world, laps)).collect();
        riders.extend(guests.iter().copied());
        let frame = self.race.as_mut().expect("a race").tick(dt, &riders);
        // S475: a human through the lap line puts every prop back, with the switch on.
        let lap = |n: &race::RaceNotice| matches!(n, race::RaceNotice::Line(race::LineNotice::Lap | race::LineNotice::Started));
        if frame.laps.cards.iter().any(|(i, n)| *i < players && lap(n) && self.levers_of(*i).is_none()) {
            self.traffic.props.put_back_due = true;
        }
        self.aims_kept(&frame.laps.cards, players, world);
        let put_back = self.off_too_long(&frame.laps.cards, players);
        let mut all: Vec<&mut Rider> = std::iter::once(&mut self.rider).chain(self.others.iter_mut().map(|p| &mut p.rider)).collect();
        for &(i, hit) in frame.caught.iter().filter(|(i, _)| *i < players) {
            race::push(&mut all[i].ride.chassis, hit.push);
            // The score manager's tick runs every card's penalty down after the watch, in the same
            // race tick; the card's own run-down (`Score::grow`) is in its rider's frame, before it.
            all[i].score.gate_penalty = hit.penalty - dt;
        }
        if let Some(step) = frame.start {
            all.iter_mut().for_each(|r| step.apply(&mut r.ride.chassis));
        }
        if frame.dropped {
            all.iter_mut().for_each(|r| race::release(&mut r.ride.chassis));
        }
        // P313c: the drop gate's sink, a scene object's update after the race manager's (the order
        // between the two was not traced), its collision pieces stood on each tick it runs.
        if let Some(race) = self.race.as_mut()
            && let (Some(sink), Some(laps)) = (race.sink.as_deref_mut(), race.laps.as_deref())
            && sink.tick(dt, &laps.cards)
            && let Some(props) = world.moving()
        {
            sink.stand(props);
        }
        // V134: the bale raiser after the sink (the order between the two was not traced), its
        // groups placed now when the Sim holds the props, else by the seats' holder before the step.
        if let Some(race) = self.race.as_mut()
            && let (Some(raiser), Some(laps)) = (race.raiser.as_deref_mut(), race.laps.as_deref())
        {
            raiser.tick(dt, &laps.cards);
            if !self.traffic.props.is_empty() {
                raiser.place(&mut self.traffic.props);
            }
        }
        if !guests.is_empty() {
            let caught = frame.caught.iter().filter(|(i, _)| *i >= players).map(|&(i, hit)| (i - players, hit)).collect();
            let did = race::Frame { caught, dropped: frame.dropped, start: frame.start, ..race::Frame::default() };
            self.race.as_mut().expect("a race").guests_did = did;
        }
        put_back
    }

    /// **The course's aims keep the put-back pose** (F109): each [`race::RaceNotice::Aim`] the race
    /// handler told a rider of this Sim whose card the course keeps the pose for
    /// ([`race::Laps::keeps_back`]) writes the bike's saved pose ([`ride::Ride::back`]) from the
    /// aim's point and way, when the spot is fit ([`race::aim_back`]); else the last one stays.
    /// SLUS-20767's course update calls the bike's listener with them (`FUN_0027e9d0`).
    fn aims_kept(&mut self, said: &[(usize, race::RaceNotice)], players: usize, world: &mut dyn World) {
        for &(i, n) in said.iter().filter(|(i, _)| *i < players) {
            let race::RaceNotice::Aim { point, ahead } = n else { continue };
            if !self.race.as_deref().and_then(|r| r.laps.as_deref()).is_some_and(|l| l.keeps_back(i)) {
                continue;
            }
            let curve = &self.tables.ride.curve;
            let rider = if i == 0 { &mut self.rider } else { &mut self.others[i - 1].rider };
            if let Some(back) = race::aim_back(point, ahead, world, curve, &mut rider.ride.back_search) {
                rider.ride.back = back;
            }
        }
    }

    /// **Too long off the track** (P403): each rider of this Sim whose card the race handler told
    /// [`race::RaceNotice::OffTooLong`] is put back ([`Rider::put_back_on`]) at the bike's saved
    /// pose ([`ride::Ride::back`]), unless the card has [`race::card_flags::NO_LINE`] — SLUS-20767's
    /// bike listener's `OffTooLong` slot asks for the reset unless its card has `0x10`, and the reset
    /// sets the bike down at its saved pose (R79). In a race the course's aims keep that pose
    /// ([`Sim::aims_kept`], F109): the last fit spot it told while the rider was on the track. A bike
    /// with no pose kept yet is left where it is. A human's put-back puts the props back as a poof
    /// does (S475).
    ///
    /// The AI riders too (F105): the listener is every bike's, so a computer card
    /// ([`race::COMPUTER_CARD`], which has the off-track limit) is put back the same way; its brain
    /// reads its bike where the put-back left it on its next think. Answers the players put back.
    fn off_too_long(&mut self, said: &[(usize, race::RaceNotice)], players: usize) -> Vec<usize> {
        let mut put_back = Vec::new();
        for &(i, _) in said.iter().filter(|(i, n)| *i < players && *n == race::RaceNotice::OffTooLong) {
            let Some(laps) = self.race.as_deref().and_then(|r| r.laps.as_deref()) else { break };
            if laps.card(i).is_none_or(|c| c.flags & race::card_flags::NO_LINE != 0) {
                continue;
            }
            let rider = if i == 0 { &mut self.rider } else { &mut self.others[i - 1].rider };
            let back = rider.ride.back;
            if back == ride::Back::default() {
                continue;
            }
            if rider.put_back_on(back) {
                self.props_put_back_on(i, true);
                put_back.push(i);
            }
        }
        put_back
    }

    /// Every rider's card fed, for the AI riders' brains to read each other off (S330,
    /// [`ai::Lane::feed_cards`]); nothing without AI riders.
    fn feed_cards(&mut self) {
        let Some(mut lane) = self.ai.take() else { return };
        let riders: Vec<&Rider> = (0..self.players()).map(|j| self.rider_of(j)).collect();
        lane.feed_cards(&riders);
        self.ai = Some(lane);
    }

    /// Player `i`'s bike is starting its frame of `dt`: its race card's statistics tracker's odometer
    /// goes on by the bike's forward speed as the frame finds it ([`race::Laps::ride`], S386), as the
    /// original's bike update does before its physics.
    ///
    /// F109: answers the bike's saved pose when the course keeps it ([`race::Laps::keeps_back`]),
    /// for [`Sim::race_bike`] to hand back after the frame.
    fn race_ride(&mut self, i: usize, dt: F) -> Option<ride::Back> {
        let speed = race::odometer_speed(&self.rider_of(i).ride);
        let laps = self.race.as_mut().and_then(|r| r.laps.as_mut())?;
        laps.ride(i, dt, speed);
        laps.keeps_back(i).then(|| self.rider_of(i).ride.back)
    }

    /// Player `i`'s bike has had its frame, on `clutch` for a lever: its race card's statistics
    /// tracker counts on ([`race::Laps::bike`], S319), as the original's bike update does after its
    /// physics.
    ///
    /// F109: `kept`, the saved pose [`Sim::race_ride`] answered, goes back on the bike: on a card
    /// the course keeps the pose for, the original writes it only from the course's aim
    /// ([`Sim::aims_kept`]), and the frame's own record update off the bike's spot
    /// ([`ride::Ride::keep_back`]) does not count. Not in a cannonball: the original's writer keeps
    /// that branch off the wreck bike whatever the card's flag (`bike+0xc84` = 0xd).
    fn race_bike(&mut self, i: usize, clutch: F, kept: Option<ride::Back>) {
        if let Some(back) = kept {
            let rider = if i == 0 { &mut self.rider } else { &mut self.others[i - 1].rider };
            if rider.state.wreck != Some(trick::Wreck::CANNONBALL) {
                rider.ride.back = back;
            }
        }
        let r = self.rider_of(i);
        let b = race::BikeCounts { preload_timer: r.ride.air.preload_timer, clutch, wreck_entries: r.state.entries };
        if let Some(laps) = self.race.as_mut().and_then(|r| r.laps.as_mut()) {
            laps.bike(i, b);
        }
    }

    /// Player `i`'s frame put the rider back on the bike (`respawned`, a poof): a human's puts every
    /// prop back in the props' step when the Props Put Back switch is on (S475,
    /// [`prop_set::PropSet::put_back_with_rider`]). An AI rider's poof does not.
    pub fn props_put_back_on(&mut self, i: usize, respawned: bool) {
        if respawned && self.levers_of(i).is_none() {
            self.traffic.props.put_back_due = true;
        }
    }

    /// How many riders the session holds: player 1 and the others.
    pub fn players(&self) -> usize {
        1 + self.others.len()
    }

    /// Put another player in the session, at the end of the order: the original spawns its humans
    /// in player order and every list a frame is walked in appends at the tail, so the player added
    /// last is stepped last. Answers the new player's index (1 for player 2).
    ///
    /// Pads are not touched: plugging a second controller in is the caller's, through
    /// [`Sim::input`], because a player may as well be somebody on the other end of a connection.
    pub fn add_player(&mut self, phy: Phy, rider: Rider) -> usize {
        assert!(self.players() < MAX_PLAYERS, "a session holds at most {MAX_PLAYERS} riders");
        self.others.push(Player { phy: Arc::new(phy), rider });
        self.others.len()
    }

    /// **A free-ride map's seeker world, at the map's load** (S316): [`ai::seek::load`] over the
    /// map's `hit.dat`, the hit and hit-set databases it names (`read` answers a file of the track's
    /// folder by the name `hit.dat` gives), the session's riders as the sets' owners and `slots`
    /// done flags per target — the original's load takes the activity's player count, which on
    /// recording2's free09 is its four riders and one more player. Player 1 owns the first set as
    /// kind 1, the human the pick lists centre on, and every other player kind 2, as the original's
    /// AI riders are; each owner is where its bike is now, and none answers "HitFreeride". `open`
    /// is a zone's open flag per player ([`ai::seek::Zone`]). A `hit.dat` that names no databases,
    /// or a database `read` does not find, loads nothing and answers false.
    pub fn load_seek(
        &mut self,
        hit_dat: &phy::Ini,
        read: &mut dyn FnMut(&str) -> Option<Vec<u8>>,
        slots: usize,
        open: &dyn Fn(usize, ai::seek::Zone) -> bool,
        ground: &mut dyn World,
    ) -> bool {
        let (Some(hits), Some(hit_sets)) = ai::seek::databases(hit_dat) else {
            return false;
        };
        let (Some(hits), Some(hit_sets)) = (read(hits), read(hit_sets)) else {
            return false;
        };
        let owners: Vec<ai::seek::Owner> = (0..self.players())
            .map(|player| ai::seek::Owner {
                kind: if player == 0 { 1 } else { 2 },
                player,
                position: self.rider_of(player).ride.position(),
                hit_freeride: false,
            })
            .collect();
        let (hits, hit_sets) = (phy::Ini::parse_bytes(&hits), phy::Ini::parse_bytes(&hit_sets));
        self.seek = Some(Box::new(ai::seek::load(hit_dat, &hits, &hit_sets, &owners, slots, open, ground)));
        true
    }

    /// Player `i`'s rider: 0 is [`Sim::rider`].
    pub fn rider_of(&self, i: usize) -> &Rider {
        if i == 0 { &self.rider } else { &self.others[i - 1].rider }
    }

    /// [`Sim::poll`] for every player: the device manager's update, then each player's hands off
    /// their own pad — player `i` on pad `i`, and neutral controls for a player past the pads there
    /// are ([`input::PADS`]).
    pub fn poll_all(&mut self, dt: F, reports: &[Report; PADS]) -> Vec<Controls> {
        self.input.tick(dt, reports);
        self.pad_controls()
    }

    fn pad_controls(&self) -> Vec<Controls> {
        (0..self.players())
            .map(|i| if i < PADS { self.hands(i) } else { Controls::default() })
            .collect()
    }

    /// **One frame of every rider**, the last player first, and the tick counter behind them: the
    /// last player, then the one before, down to player 1, each one's whole frame before the next
    /// one's starts — the order the original's update walk visits them in: S54 read player order
    /// statically, but every split-screen image runs player 2's vehicle, both substeps, before player
    /// 1's (`research/oracle.txt`, S88; `tests/rider_rider_capture.rs`). `controls[i]` is player `i`'s,
    /// and the frames come back in player order.
    ///
    /// Each rider's frame sees every other rider where they stand *now*: the ones after it in player
    /// order already moved this frame, the ones before it not yet, which is what a sequential walk
    /// of the scene gives the original. That is the one way riders reach one another — their head
    /// ray striking another's body ([`ride::hits_among`]), which is [`air::Wreck::Joust`] when the
    /// one struck is high enough above.
    ///
    /// With one player this is [`Sim::step`] and nothing else, so a one-player hash does not move. A
    /// plane ride is one player's: with a plane up, only it is stepped, as before.
    pub fn step_all(&mut self, dt: F, controls: &[Controls], world: &mut dyn World) -> Vec<crate::rider::Frame> {
        self.step_all_posed(dt, controls, world, &mut |_, _, _| {})
    }

    /// [`Sim::step_all`] with each rider's body posed inside its frame (S490,
    /// [`rider::Rider::frame_posed`]): `pose(i, rider, levers)` runs for player `i` before its riding
    /// ragdoll's tick, with the levers its bike rode. Only the walk of several riders calls it: with
    /// one player, or a plane up, this is [`Sim::step`] and `pose` is not called.
    pub fn step_all_posed(&mut self, dt: F, controls: &[Controls], world: &mut dyn World,
                          pose: &mut dyn FnMut(usize, &mut rider::Rider, &Controls)) -> Vec<crate::rider::Frame> {
        assert_eq!(controls.len(), self.players(), "one set of controls per player");
        // The other seats' wreck bikes' strikes on this Sim's riders (S511), spent this tick; with a
        // plane flown they are left to the plane lane's walk ([`Sim::step_flown_riders`]).
        let handed = if self.plane.is_some() { Vec::new() } else { std::mem::take(&mut self.struck_wrecks) };
        if (self.others.is_empty() && !self.parks_fliers_or_cars()) || self.plane.is_some() {
            return vec![self.step(dt, &controls[0], world)];
        }
        // The props' step waits for every bike's strike and push (S197a, [`prop_contact`]); every
        // downed rider's wreck bike is on the props' node (S243, [`prop_wreck`]).
        let sides: Vec<(usize, usize)> = (0..self.players()).map(|i| (i, self.players() + i)).collect();
        // A physical car's node update meets the bikes first (S251, [`Sim::cars_among`]).
        self.cars_among(world, dt);
        let mut prop_movers = self.frame_held_wrecked(dt, world, &sides);
        // And for a prop a bike's strike files in that pass, where the pass had them (S384).
        let hulls = self.wreck_hulls(&sides);
        self.lend_cars();
        self.event_frame(dt);
        let mut frames = Vec::with_capacity(controls.len());
        if self.ai.as_ref().is_some_and(|l| l.cards.is_empty()) {
            self.feed_cards();
        }
        let mut rode = controls.to_vec();
        // The parked cars a bike woke, stepped ahead of the bikes (S485).
        let resting = self.parked_cars_frame(dt, world);
        // And the parked planes, every frame (S494).
        self.parked_planes_frame(dt, world);
        // And the parked helicopters after them (S494a).
        self.parked_helis_frame(dt, world);
        // Rider against rider (S78): every bike's contacts, from where the last tick left them all.
        // On a world that wraps (MD44), each bike against every other's nearest copy. The parked
        // cars' hulls are in the same list (S485): one a bike strikes is woken. The parked planes'
        // after them (S494). The bikes are searched in the order the original's list holds them,
        // which the riders' put-backs move (S513).
        self.follow_bike_order();
        let (mut lists, parked) = self.bike_contacts_parked(dt, &*world);
        self.parked_struck(&parked);
        let first = self.players() + self.parked_cars.len() + self.parked_planes.len() + self.parked_helis.len();
        // And every bike's body rays against the cars (S137), from the same tick's places.
        let mut cars: Vec<Vec<contact::Contact>> = Vec::with_capacity(self.players());
        for i in 0..self.players() {
            cars.push(self.car_contacts(i, world, dt));
        }
        // The downed riders' wreck bikes among the riding bikes (S502), ahead of every rider's frame:
        // their worlds step before the riders', and the mirrors go on the struck riders' lists.
        // The other seats' wreck bikes ticked before this Sim's step (S511), so theirs first.
        let mut wrecked = handed;
        wrecked.extend((0..self.players()).rev().filter_map(|i| self.wreck_meets_riders(i, dt, world)));
        for (i, c) in controls.iter().enumerate().rev() {
            // And its body rays against the knockable props (S197a), where the riders walked before
            // it left them: what it strikes is woken, and pushed in its frame.
            let strike = self.prop_strike_after(i, first, dt, &*world);
            let probed = self.traffic.probed.iter().any(|p| p.1 == i);
            let struck = ridden_wreck::struck_on(&wrecked, i);
            let mut bump = Some(lists.as_mut().map(|l| std::mem::take(&mut l[i])).unwrap_or_default())
                .map(|l| mover_contact::merged(l, std::mem::take(&mut cars[i])))
                .filter(|l| !l.is_empty() || !strike.contacts.is_empty() || probed || struck)
                .map(|l| {
                    let mut b = self.bump_in(i, l, &*world);
                    // The parked cars' bodies, which its resolve pushes (S485), and the parked
                    // planes' after them (S494).
                    b.planes = self.parked_flown(i, &*world);
                    b.planes.extend(self.parked_planes_flown(i, &*world));
                    // And the parked helicopters' after the planes' (S494a).
                    b.planes.extend(self.parked_helis_flown(i, &*world));
                    b
                });
            if let Some(b) = bump.as_mut() {
                // The riders after it in player order framed already (the walk is backwards).
                self.strike_into_among(b, strike, dt, world, &mut prop_movers, &hulls, &|j| j > i);
                self.cars_probed(i, b);
                // And the wreck bikes' mirrors, ahead of its own entries (S502).
                let at = self.rider_of(i).ride.transform().0[3];
                ridden_wreck::file_struck(b, i, &wrecked, at, &*world);
            }
            let rivals: Vec<ride::Rival> = (0..self.players())
                .filter(|&j| j != i)
                .map(|j| self.rider_of(j))
                .filter(|r| r.state.wreck.is_none())
                // A ghost is nobody's rival: its bodies ignore the vehicle class, and the pair
                // filter reads both bodies' lists (S63, `ghost`).
                .filter(|r| !r.ghost.on)
                .map(|r| r.ride.rival())
                // On a world that wraps (MD29), each rival where it is nearest this rider.
                .map(|mut r| {
                    r.centre = nearest_copy(&*world, self.rider_of(i).ride.chassis.cofg_world, r.centre);
                    r
                })
                .collect();
            // A downed rider's wreck bike by a parked car, searched and stepped with it (S486).
            self.wreck_meets_parked(i, dt, world);
            // The wheels stand on the props for the frame (S210, [`prop_wheel`]).
            self.lend_props(i);
            // A downed rider's bones meet the parked cars (F73).
            self.lend_parked(i, &*world);
            // An AI rider's levers are the bike's controls (S323); its brain thinks after the frame.
            let c = &self.levers_of(i).unwrap_or(*c);
            rode[i] = *c;
            let back_kept = self.race_ride(i, dt);
            let kept = self.lend_rng(i);
            let tables = &self.tables;
            let pose = &mut |r: &mut rider::Rider| pose(i, r, c);
            let frame = if i == 0 {
                self.rider.frame_posed(&self.phy, tables, c, dt, world, &rivals, bump.as_mut(), pose)
            } else {
                let p = &mut self.others[i - 1];
                p.rider.frame_posed(&p.phy, tables, c, dt, world, &rivals, bump.as_mut(), pose)
            };
            self.rng_back(i, kept);
            self.props_back(i);
            self.parked_back(i);
            self.think(i, dt, world);
            // Its particle emitters, after its brain (S328c).
            self.dust_frame(i, dt);
            // Its tyre tracks' manager pass, beside the emitters (S448).
            self.tracks_switch(i);
            self.race_bike(i, c.clutch, back_kept);
            if let Some(b) = &bump {
                self.bumped(b);
                self.traffic.props.pushed(&b.props);
                self.parked_pushed(b);
            }
            self.wreck_pushed_back(i);
            self.props_put_back_on(i, frame.respawned);
            frames.push(frame);
        }
        frames.reverse();
        // The parked cars that stepped to rest sleep, whatever struck them since (S486).
        self.parked_cars_sleep(&resting);
        // The bodies' look-around clocks, after every bike (S328a).
        self.bodies_look(dt, &rode);
        // The engine notes, after the bodies (S328b).
        self.notes_frame(dt, &rode);
        // The race manager walks after every bike (S291).
        for i in self.race_frame(dt, world) {
            frames[i].respawned = true;
        }
        // A free ride's keeper times the AI riders' jumps, after every bike (S482).
        self.watch_jumps(dt);
        self.props_step(dt, &prop_movers);
        self.traffic.frame_late(dt, world);
        // Over a seam (MD29), each rider after every rider has moved.
        for (i, frame) in frames.iter_mut().enumerate() {
            let rider = if i == 0 { &mut self.rider } else { &mut self.others[i - 1].rider };
            frame.seam = rider.wrap_round(&*world);
        }
        self.feed_cards();
        // The tyre tracks' rows, in the render pass after the sim half (S448).
        self.tracks_render();
        self.ticks += 1;
        frames
    }

    /// **The other riders while player 1 flies** (B9a): each one's whole frame, the last player
    /// first, as [`Sim::step_all`] walks them, after the plane's frame — the original steps its bike
    /// world after the plane's post (S99's clock). Each bike's list is the plane's mirrors on its
    /// record (`struck`, by player) ahead of its own `lists` entry ([`rider_contact::struck_first`]),
    /// then its strikes on the cars; its resolve has the plane's body among its others, written back
    /// to the plane after. Player 1's bike is out of the world: nobody's rival. An AI rider rides its
    /// brain's levers and its brain thinks after its frame; anyone else rides their own pad.
    ///
    /// S479 (biplane.p2m2's frame run whole, `tests/ai/flown.rs`): the original goes on with all of
    /// its riders' actors while player 1 flies. Each bike's record collides on the plane's node, so
    /// the bikes strike the knockable props, each before its frame as on the ground (`movers` the
    /// props' pass's), and the props' step after has them for its strikers by player
    /// ([`Sim::props_step_flown`]). After every bike, every body's look-around clock (player 1's
    /// too, on no levers) and every engine note ([`Sim::notes_frame`], player 1's camera on the
    /// plane). The state has no race, and no race manager runs.
    fn step_flown_riders(
        &mut self,
        dt: F,
        struck: Vec<Vec<contact::Contact>>,
        mut lists: Option<Vec<Vec<contact::Contact>>>,
        world: &mut dyn World,
        movers: &mut prop_set::PropMovers,
    ) {
        // The other seats' wreck bikes' strikes on this Sim's riders (S511), spent this tick.
        let handed = std::mem::take(&mut self.struck_wrecks);
        if self.others.is_empty() {
            return;
        }
        let mut rode = vec![Controls::default(); self.players()];
        if self.ai.as_ref().is_some_and(|l| l.cards.is_empty()) {
            self.feed_cards();
        }
        let pads = self.pad_controls();
        // Whether the plane's hull is in the bikes' world, ahead of the parked cars' (S486).
        let hulled = self.plane.as_ref().is_some_and(|p| p.hull(0).is_some());
        let mut cars: Vec<Vec<contact::Contact>> = (0..self.players()).map(|i| if i == 0 { Vec::new() } else { self.car_contacts(i, world, dt) }).collect();
        // The downed riders' wreck bikes among the riding bikes (S511), as on the ground (S502), ahead
        // of every rider's frame and after the plane's: player 1's bike is out of the world, and one
        // the plane's lane ticked already is left as it left it.
        let on: Vec<bool> = (0..self.players()).map(|j| j != 0).collect();
        let mut wrecked = handed;
        wrecked.extend((1..self.players()).rev().filter_map(|i| self.wreck_meets_riders_on(i, &on, dt, world)));
        for i in (1..self.players()).rev() {
            let at = self.rider_of(i).ride.transform().0[3];
            let firsts = [struck.get(i).cloned().unwrap_or_default()];
            let own = lists.as_mut().map(|l| std::mem::take(&mut l[i])).unwrap_or_default();
            let list = mover_contact::merged(rider_contact::struck_first(&firsts, own, at, &*world), std::mem::take(&mut cars[i]));
            // Its body rays against the knockable props (S479): the struck bodies after the players'
            // vehicles, the plane's body and the parked cars'.
            let strike = self.prop_strike_after(i, self.players() + 1 + self.parked_cars.len(), dt, &*world);
            let probed = self.traffic.probed.iter().any(|p| p.1 == i);
            let struck = ridden_wreck::struck_on(&wrecked, i);
            let mut bump = Some(list).filter(|l| !l.is_empty() || !strike.contacts.is_empty() || probed || struck).map(|l| {
                let mut b = self.bump_in(i, l, &*world);
                b.planes = self.plane.as_ref().map(|p| p.flown(0, at, &*world)).into_iter().collect();
                // The parked cars' bodies after the plane's, as their hulls follow its (S486); a
                // plane with no hull is no entry's other, and the cars come first.
                if !self.parked_cars.is_empty() {
                    let cars = self.parked_flown(i, &*world);
                    if hulled {
                        b.planes.extend(cars);
                    } else {
                        b.planes.splice(0..0, cars);
                    }
                }
                b
            });
            if let Some(b) = bump.as_mut() {
                self.strike_into(b, strike, dt, world, movers);
                self.cars_probed(i, b);
                // And the wreck bikes' mirrors, ahead of its own entries (S511).
                ridden_wreck::file_struck(b, i, &wrecked, at, &*world);
            }
            let rivals: Vec<ride::Rival> = (1..self.players())
                .filter(|&j| j != i)
                .map(|j| self.rider_of(j))
                .filter(|r| r.state.wreck.is_none() && !r.ghost.on)
                .map(|r| r.ride.rival())
                .map(|mut r| {
                    r.centre = nearest_copy(&*world, self.rider_of(i).ride.chassis.cofg_world, r.centre);
                    r
                })
                .collect();
            // A downed rider's wreck bike by a parked car, unless the plane's lane ticked it (S486).
            self.wreck_meets_parked(i, dt, world);
            self.lend_props(i);
            self.lend_parked(i, &*world);
            let c = self.levers_of(i).unwrap_or(pads[i]);
            rode[i] = c;
            let back_kept = self.race_ride(i, dt);
            let kept = self.lend_rng(i);
            let p = &mut self.others[i - 1];
            let frame = p.rider.frame_bumped(&p.phy, &self.tables, &c, dt, world, &rivals, bump.as_mut());
            self.rng_back(i, kept);
            self.props_put_back_on(i, frame.respawned);
            self.props_back(i);
            // Its bones' strikes come after the parked cars' controls steps (S510c).
            self.parked_back_in_plane(i);
            self.think(i, dt, world);
            self.dust_frame(i, dt);
            self.race_bike(i, c.clutch, back_kept);
            if let Some(b) = &bump {
                self.bumped(b);
                self.traffic.props.pushed(&b.props);
                let cars = self.parked_cars.len();
                let (plane_at, cars_at) = if hulled || cars == 0 { (0, 1) } else { (cars, 0) };
                if let (Some(plane), Some(flown)) = (self.plane.as_mut(), b.planes.get(plane_at)) {
                    plane.pushed(flown);
                }
                for (p, f) in self.parked_cars.iter_mut().zip(b.planes.iter().skip(cars_at)) {
                    p.pushed(f);
                }
            }
            self.wreck_pushed_back(i);
        }
        // The bodies' look-around clocks and the engine notes after every bike, as on the ground
        // (S328a, S328b).
        self.bodies_look(dt, &rode);
        self.notes_frame(dt, &rode);
        for p in &mut self.others {
            p.rider.wrap_round(&*world);
        }
        self.watch_jumps(dt);
        self.feed_cards();
    }

    /// Advance one frame from a fixture's own input, over a flat floor.
    ///
    /// What a [`replay::Fixture`] can express, and so what [`replay::verify`] drives: an
    /// [`Input`] is a button mask and a stick, which is rebuilt into the pad report the game would
    /// have read ([`Sim::reports`]). The step is the 30 Hz clamp, because that is the step every
    /// capture of the original in this project was taken at — a fixed-step port cannot replay a run
    /// the original measured frame by frame, and `tests/replay.rs` refuses a capture that is not at
    /// the clamp.
    pub fn tick(&mut self, input: Input) {
        self.tick_at(F(tick::DeltaTime::CAP_30), input);
    }

    /// [`Sim::tick`] with the frame length the caller measured: what [`tick::Engine`] hands its
    /// game, and so the path a live loop with no track loaded takes.
    pub fn tick_at(&mut self, dt: F, input: Input) {
        self.tick_frame(dt, &Sim::reports(input));
    }

    /// One frame over a flat floor from the pad reports the platform layer actually read: what a
    /// [`replay::PadTape`] carries, which an [`Input`] cannot (the twelve pressures, and the frame
    /// length the engine measured).
    pub fn tick_frame(&mut self, dt: F, reports: &[Report; PADS]) -> crate::rider::Frame {
        self.frame(dt, reports, &mut Flat::default())
    }

    /// [`Sim::tick`] over a world the caller owns: the fixed 30 Hz step and a fixture's own
    /// [`Input`], but the ground under the wheels is whatever was handed in.
    ///
    /// This is the step [`replay::verify_in`] drives, and the difference between replaying a
    /// *recording* and replaying a ride: a recording of the original is a minute over a track at
    /// some height, and over [`Flat`]'s floor at y = 0 the same input free-falls instead (S28).
    pub fn tick_in(&mut self, input: Input, world: &mut dyn World) -> crate::rider::Frame {
        self.frame(F(tick::DeltaTime::CAP_30), &Sim::reports(input), world)
    }

    /// A fixture's [`Input`] as the pad reports the game would have read.
    ///
    /// Lossy in the direction that matters and exact in the direction a fixture is used: a digital
    /// press is full pressure, so a session played on buttons rebuilds byte for byte, and a
    /// throttle held *half* way cannot be expressed by a mask and does not survive. A recording
    /// that needs the strengths is a [`replay::PadTape`] and not a list of [`Input`]s.
    pub fn reports(input: Input) -> [Report; PADS] {
        let mut report = Report::from_buttons(input.buttons);
        // Modulo 256, as [`Input::stick`] holds it: -128 is `0xff`, not a second `0x00`.
        let byte = |v: i8| AXIS_CENTRE.wrapping_add(v as u8);
        report.set_axis(2, byte(input.stick.0));
        report.set_axis(3, byte(input.stick.1));
        let mut reports = [Report::missing(); PADS];
        reports[0] = report;
        reports
    }

    /// Where the bike is: the chassis transform's origin, which is the row 3 of the world transform
    /// a capture of the original records.
    pub fn bike_pos(&self) -> Vf {
        self.rider.ride.position()
    }

    /// What the bike is doing: the body's velocity, which is the quad beside that transform.
    pub fn bike_vel(&self) -> Vf {
        self.rider.ride.chassis.vel
    }

    /// The state in 64 bits. Add a field to [`hash`]'s walk the moment you add it to the state, or a
    /// replay test will pass over a divergence it cannot see.
    ///
    /// One line, because the walk that produces it lives in [`hash`] and is shared with the dump mode
    /// that says *which* field differed.
    pub fn hash(&self) -> u64 {
        hash::of(self)
    }
}

impl Clone for Sim {
    /// A snapshot. The tables and the bike's parameters are shared rather than copied — they are
    /// immutable — so this is a copy of the bike, the rider and the pads and nothing else.
    fn clone(&self) -> Sim {
        Sim {
            ticks: self.ticks,
            rng: self.rng,
            tables: Arc::clone(&self.tables),
            phy: Arc::clone(&self.phy),
            bindings: self.bindings,
            input: self.input,
            rider: self.rider.clone(),
            plane: self.plane.clone(),
            car: self.car.clone(),
            quad: self.quad.clone(),
            others: self.others.clone(),
            markers: self.markers.clone(),
            home: Arc::clone(&self.home),
            traffic: self.traffic.clone(),
            event: self.event.clone(),
            race: self.race.clone(),
            ai: self.ai.clone(),
            seek: self.seek.clone(),
            notes: self.notes.clone(),
            dust: self.dust.clone(),
            tracks: self.tracks.clone(),
            parked: self.parked.clone(),
            parked_cars: self.parked_cars.clone(),
            parked_planes: self.parked_planes.clone(),
            parked_helis: self.parked_helis.clone(),
            ridden_guests: self.ridden_guests.clone(),
            parked_cars_held: self.parked_cars_held,
            bike_order: self.bike_order.clone(),
            struck_wrecks: self.struck_wrecks.clone(),
        }
    }
}

impl fmt::Debug for Sim {
    /// The state a human wants in a failure message: which tick, and where the bike is. The whole
    /// state is [`hash::Dump`], which prints it field by field; the tables have no `Debug` of their
    /// own and thirty thousand entries of one would not help anybody.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Sim")
            .field("ticks", &self.ticks)
            .field("rng", &self.rng)
            .field("bike.pos", &self.bike_pos())
            .field("bike.vel", &self.bike_vel())
            .field("phase", &self.rider.phase())
            .finish_non_exhaustive()
    }
}

/// FNV-1a over bytes, seeded with the running value: integer-only, so the answer is the same on x86-64,
/// aarch64 and wasm32, which is the entire point.
///
/// Floats are hashed as their *bit patterns*, never as values: `0.0 == -0.0` is true, and a port that has
/// drifted to `-0.0` has drifted. Equally, never hash a `f64`, a `HashMap`'s iteration order, or a
/// pointer; all three vary between runs of the same binary.
pub fn state_hash(bytes: &[u8], seed: u64) -> u64 {
    let mut h = if seed == 0 {
        0xcbf2_9ce4_8422_2325
    } else {
        seed
    };
    for &b in bytes {
        h ^= b as u64;
        // 2⁴⁰ + 2⁸ + 0xb3, FNV-64's prime, written in full so a missing digit cannot hide in it. The
        // standard constant matters beyond pedantry: a capture tool or a script outside this crate can
        // reproduce a state hash from any FNV-1a implementation, and `tests/hash.rs` checks it against
        // the published vectors.
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

/// An example subsystem, and the only thing in this crate that does any arithmetic. Written the way a
/// ported function should be: PS2 floats, the original's operation order, and a comment saying where it
/// came from in words — never an address or a decompiler's name for it.
pub mod physics {
    #![deny(clippy::float_arithmetic)] // the lint that keeps a bit-exact port bit-exact

    use super::*;

    /// Gravity, in units per frame squared, as the original's data table holds it.
    const GRAVITY: f32 = -0.15;
    /// How much of its spin a ball keeps each frame.
    const SPIN_DECAY: f32 = 0.98;

    /// A thing that flies. Two vectors and nothing else; the original's object is bigger, and the rest of
    /// it belongs to whichever subsystem actually reads it.
    #[derive(Clone, Copy, Debug, Default)]
    pub struct Ball {
        pub pos: Vf,
        pub vel: Vf,
        pub spin: F,
    }

    impl Ball {
        /// One frame of free flight: `vel += gravity`, then `pos += vel`.
        ///
        /// Note the order and the lack of a `dt`: a PS2 game's integration step is one frame, and
        /// "improving" this to `pos += vel * dt` changes every trajectory in the game.
        pub fn step(&mut self) {
            // Vectors through `Vf` (VU0's adder), scalars through `F` (the EE FPU's). They are not the
            // same model — see `ps2_float` — so which one a value goes through is part of the port.
            self.vel = self.vel.add(Vf([0.0, GRAVITY, 0.0, 0.0]));
            self.pos = self.pos.add(self.vel);
            self.spin *= SPIN_DECAY;
        }

        /// Hashed as bit patterns, in a fixed order — by the subsystem's own walk in [`super::hash`],
        /// so that there is one description of this struct's state and not two to keep in step.
        pub fn hash(&self, seed: u64) -> u64 {
            crate::hash::of_with_seed(self, seed)
        }
    }
}

/// Actor lifetime: the two linked lists a level's live objects hang in, how the world build puts an
/// actor in them and takes it out again, and the order everything afterwards walks them in — which is
/// the order random draws and collision tie-breaks resolve in. Also the interned name that an actor's
/// "kind" actually is.
pub mod actor;

/// The bike in the air: where the sim decides the wheels have left the ground, what the stick may still
/// do up there, the preload and backflip carried off the lip, and the test a landing has to pass for the
/// rider to stay on. Half of how riding around feels is in here.
pub mod air;

/// The opponent riders (S12): the roster the world start draws — which rider-database entries race
/// and at what skill, from the event's AI difficulty.
pub mod ai;

/// The disc's two archive formats: the one container holding the game, and the compressed containers
/// holding each track, bike and menu. Pure parsing over byte slices — see the module's own docs for why
/// it hands back offsets instead of reading files.
pub mod archive;

/// The biplane: the pad into its control surfaces through the rate limits, the pitch-rate autopilot,
/// the engine's thrust and the aerodynamic coefficients into the body-frame force and moment; and its
/// crash: the test that decides it has hit something, the wreck it flies on in, and the reset that puts
/// it back at its spawn.
pub mod biplane;

/// The camera for normal play: the preset record the disc ships one of per camera, what the camera
/// points at, the eight first-order lags that make it follow rather than snap, and the limits on its
/// angles, its distance and its field of view. Presentation, not simulation — the module's own docs
/// say how that was checked, and what it costs.
pub mod camera;

/// The chassis under the bike: the rigid body the ground step pushes on. The step that turns a
/// substep's force and torque into motion — two integrations, the limits and the freedom flags that
/// pin them, the transform brought along — plus the per-frame speed measure, the transform's
/// rotate/unrotate pair, the two-step integrator itself and the contact distributor that spreads a
/// frame's collision contacts onto the two wheels.
pub mod chassis;

/// Collision against the world: the shape test the original sweeps a bundle of probe segments
/// through a collision mesh's tree with, how a hit resolves into a push-out, and the limits the
/// sweep allows itself. The question every wheel, bale and rider asks once a substep.
pub mod collide;

/// The sweep probe's narrow phase: its segments stood in the world and wrapped in a sphere, then swept
/// through a mesh or a hierarchy's meshes in their own space and taken back out — what a collision
/// object's sweep back finds.
pub mod sweep_probe;

/// A dynamics body's collision object resolving its contacts every substep: the relative velocity at
/// each contact, the damped spring or the impulse along the normal, the friction across it, and the
/// damping a contact lowers. What makes the biplane stop at what it hits.
pub mod contact;

/// A collision object's contact search, once a frame before the world steps: the sweep back out of
/// what the body flew into, the rays against the terrain's cells, and the rays against the world —
/// the list [`contact`] resolves, and the flags the crash test reads.
pub mod contact_search;

/// The nearby search a collision object's probes make: the pair filter, the candidates within a
/// probe's reach handed to its narrow phase, placed groups part by part, and who hears about a hit.
pub mod world_search;
/// A ray probe's narrow phase: its tree of segments against a mesh's tree of triangles, one contact
/// per segment, against a mesh or a placed group part by part.
pub mod ray_probe;

/// The broad phase under it: the world's collidable tree and moving-object list, the query that walks
/// them, the gather that fills a nearby search from them, and a probe tested straight against the
/// world when it keeps no nearby search.
pub mod broad_phase;

/// How the world fills it: the static tree laid over a track's field and a collidable keyed and put in
/// (S96), which decides the order a gather hands candidates out in.
pub mod broad_build;

/// The worked example from `docs/EXAMPLE.md`: three functions of the synthetic program that `./kit demo`
/// generates, ported, with `tests/demo.rs` proving them bit-exact against the original's instructions.
/// Delete it once your own port has something real in it.
pub mod demo;

/// The state hash: one walk over the whole simulation state, hashed into 64 bits for a per-tick
/// comparison, or dumped field by field to say which field first differed. Every port after this one is
/// checked with it.
pub mod hash;

/// The matrix and quaternion helpers everything with a bone or a camera is built out of: the 4x4
/// product, the point transform, the look-at frame, a quaternion to a matrix and back, the angular
/// velocity derivative, and the spherical interpolation a blended bone goes through. All of them in the
/// original's arithmetic and its instruction order, because that order is what fixes the last bit.
pub mod math;

/// Movement on the ground: the step that turns the throttle, the brake and the rider's lean into forces
/// on the chassis — the centre of gravity moving with the stick, the steering fading out with speed, the
/// gearbox and the clutch's launch ramp, the drag that sets the top speed — and, because every one of
/// them reads what the last wrote, the order the whole ground frame runs in.
pub mod r#move;

/// The input layer: the pad read once a frame, before the simulation, and mapped into the game's own
/// bitmask. Sixteen controls per pad with "held", their press and release timers, and the one-frame
/// event queue the front end reacts to — the original keeps no "pressed this frame" mask, so the module
/// says exactly which frame latches what. A pure function of (state, pad report): nothing here touches
/// the hardware.
pub mod input;

/// The original's binding table (P73): which of a pad's sixteen controls each of the game's commands
/// is on, built from a per-player preset, and the two ways the game reads a command through it.
pub mod bindings;

/// Animation driving: which motion plays for the state the rider is in, how far into it the frame is,
/// and how one motion blends into the next. The tail of the rider update that the trick clocks stop
/// short of: the selection per action id, the cross-fade a restarted motion starts with, the clip's own
/// dt advance beside the phase the trick's progress drives it at, and the inclusive window a frame
/// fires its action frames from. Timing, not looks: the pose the airborne blend lands on is the one the
/// landing test judges.
pub mod motion;

/// The bike's own numbers, off the disc: the `.phy` file every vehicle's physics is written in, the
/// reader the engine reads it with, and the whole key-to-parameter map the loader walks — which is
/// where the ground step's and the air step's parameters come from, instead of from a test.
pub mod phy;

/// MX vs. ATV Untamed's binary INI (BPB, MD69): every text INI of the earlier games compiled to a
/// table, read into the same [`phy::Ini`] the text reader gives.
pub mod bpb;

/// The acceptance test for the whole port: a fixture of recorded inputs plus the state it starts from,
/// replayed through the simulation and compared tick by tick against the recording's hashes or its
/// watched fields. A failure is one line — `tick 413: bike.vel[1] -58.94952 vs -58.949516` — not a diff of two
/// files. The module's own docs say how a fixture is made and where one lives.
pub mod replay;

/// The whole bike, assembled: the four views of the chassis and the two of each wheel lined up into
/// one state, the tuning the `.phy` reader leaves, and one frame of the ground step driven in the
/// order `move.rs` drives it with the engine's own callees dispatched where the original calls them.
/// This is the module a shell rides; everything it does is somebody else's proved port, bar the
/// handful of engine helpers nobody has read yet, which it marks as its own.
pub mod ride;

/// A rider on the bike: the trick machine, the airborne wreck test and the ride state machine wired
/// onto `ride` in the order the original's ridden actor runs them, so that one value is a person who
/// can gesture for a stunt, hold it, land it and come off. The joining is all this module is — every
/// decision inside it belongs to one of the four ported modules it calls.
pub mod rider;

/// The rider's *own* animation state machine: the function in front of `vehicle_anim`'s step, which
/// is what decides the state it is handed. The gate's get-ready sequence, the wreck family, the
/// reverse pair and the look-around idle — the clips in a rider's own motion file that nothing the
/// bike asks for could ever reach. Also the body actor's identity: the actor `vehicle_anim` ports the
/// step of is the rider's body, and this is the half of it that chooses.
pub mod rider_anim;

/// The rider's ragdoll: the eighteen bones and seventeen joints the rider is thrown off the bike as,
/// their records for riding and for the wreck, and the two entries that switch between them.
pub mod ragdoll;

/// The ragdoll's nine bone collisions: each bone's sphere pushed out of the ground and the scene,
/// with an impulse at the contact that turns the bone as well as moving it.
pub mod ragdoll_contact;
/// Where the ragdoll's bones start from, and the reset that puts them back there.
pub mod ragdoll_pose;
/// The ragdoll run in the ride while the rider is down (S53).
pub mod ragdoll_ride;
/// The rider body actor's whole tick round the ragdoll's step: the mode machine and the settle (S61).
pub mod ragdoll_body;
/// The bones' spheres against the wreck bike's collision mesh, the ride's ragdoll scene (S105).
pub mod ragdoll_scene;
/// The ragdoll run on every riding tick, the skeleton the rider is drawn with (S109).
pub mod ragdoll_riding;
/// The riding body's foot switch on its own: a stopped or slow, tipped bike's rider lets a foot off
/// its peg (V36).
pub mod foot_down;

/// The game's random numbers: the C library's 64-bit LCG that every subsystem calls, plus the two
/// shapes its call sites wrap it in (a float in `[0, 1)`, and a uniform index into a list). Everything
/// later that involves chance reads this sequence, so it is ported before anything that uses it.
pub mod rng;

/// The whole ride saved, put back and sent to another machine: what online play's rollback copies
/// every tick and a resync carries. The constants stay shared and out of the bytes.
pub mod snapshot;

/// The main actor's state machine: riding, down after a wreck, waiting, put back — the one axis the
/// rest of the actor hangs off, since a down rider's physics does not step at all. The reasons a rider
/// comes off, the two clocks that decide when it goes back on, the pad chord beside them, and which of
/// those transitions share a frame.
pub mod state;

/// The bike and the floor a simulation rides when nobody has handed it a disc: the stand-in `.phy`
/// a bare [`Sim::new`] builds its ride out of, and where it stands it. Hand-written, and not the
/// disc's — the module's own head says why one has to exist at all.
pub mod stock;

/// The fixed update: one frame of the game as the original runs it — one mode request serviced, the
/// wall clock sampled and averaged into `dt`, the pads read, and then the simulation. The top-level
/// step everything else in this crate hangs off, and the place to look for what runs before what.
pub mod tick;

/// One track as the disc stores it: the scene that lists what is on it, the collision shapes the
/// simulation tests against, and the terrain the wheels run on. Pure parsing over borrowed bytes — the
/// app layer reads them out of the archives and hands them over.
pub mod track;

/// Tricks: the table of stunts the disc ships, the stick-and-button gesture that names one, the clocks
/// that decide whether it counts, and the trick's own half of what makes a landing a crash.
pub mod trick;

/// MX vs. ATV's tricks as a pack laid over the original's (MD16): the extra stunts, the 360 and
/// front flip's numbers, the whip's auto-level. Off unless a pack is laid over a bike.
pub mod trick_pack;

/// Handling (MD40): the original's, or MX vs. ATV's — the setting, and the bike steps MX vs. ATV
/// changed, ported from its own ELF. Nothing here runs on the original's handling.
pub mod handling;

/// The ATV (MD37b): MX vs. ATV's quad's own ground steps — stand-upright, wheelie and stoppie, ground
/// push, rear-pair flag — ported from its ELF.
pub mod quad;

/// The ATV's wheels (MD37b): MX vs. ATV's wheel suspension and tire forces on its rigid body.
pub mod atv_wheel;

/// The ATV's rigid body (MD75): MX vs. ATV's build of the dynamics body the quad rides on, its
/// integrate and end-of-substep calls.
pub mod atv_body;

/// The ATV's ground (MD76): MX vs. ATV's ground query under the quad's wheels and the terrain's
/// cell reader, ported from its ELF.
pub mod atv_ground;

/// Desert Oasis's collidables (MD76a1): SLUS-21104's static collision world for MC02 (the scene's
/// meshes, then the ecosystem's plants, in its quadtree) and the gather that fills the quad's
/// nearby list from it.
pub mod atv_world;

/// The quad's wheel-ray search (MD76a2): SLUS-21104's nearby search with the quad's trigger probe over
/// the gathered list, and its record read out as the contact distributor's contacts.
pub mod atv_search;

/// A map's prop world for the bike (F34): SLUS-21104's Free Ride world built from the map's files, and
/// the bike's ray probes searched over it.
pub mod atv_props;

/// The quad's Moto, part 2 (MD75b): SLUS-21104's gearbox, head and tail, gravity, engine, air drag,
/// wheel clear, rev limiter and peak rates, answered in [`quad::Steps`].
pub mod atv_moto;

/// The world's spatial database (MD75c1): SLUS-21104's move of an entry's box through its cells, portals,
/// moving-entry lists and link pool, answered for the quad in [`quad::Steps`].
pub mod atv_spatial;

/// A collidable brought up to date (MD75c2): SLUS-21104's part sync — the ray probe or mesh stood at its
/// node's frame, and its box handed to the world's spatial database — answered in [`quad::Steps`].
pub mod atv_sync;

/// The bike's sweep probe (F46c): SLUS-21104's sweep probe set, placed and searched as the collision
/// record sweeps back — MX Unleashed's [`sweep_probe`] clear on its moved fields.
pub mod atv_sweep;

/// The bike's part search (F46d): SLUS-21104's ray probe (the riding or wreck part) searched over the
/// collision record's nearby list — MX Unleashed's [`ray_probe`] clear and pair on its moved fields.
pub mod atv_part;

/// A rider part's sphere (S279): SLUS-21104's sphere collidable placed, refreshed, cleared and
/// searched as the rider ragdoll world's bone collisions ask.
pub mod atv_sphere;

/// A plant group's part stood at its plant (F54): SLUS-21104's eco part stand, a sphere's scales and
/// position or a mesh's frame and turn, then the part's stand slot.
pub mod atv_plant;

/// What hears the bike's riding part hit (F54): SLUS-21104's two listeners on it, the bike's own and
/// the log of the pairs with their category kind.
pub mod atv_hear;

/// The quad's collision record's contacts (MD75e1): SLUS-21104's resolution of them (the record's vt
/// `+0x88`, the gravity's call), MX Unleashed's [`contact`] resolution on the ATV's record and body.
pub mod atv_contact;

/// MX vs. ATV's cars' physics frame (MD106): SLUS-21104's world step over MXVehicleCar's three
/// listeners, MX Unleashed's car pieces handed out as calls.
pub mod atv_car;

/// The wheel, in the order the ground step drives it: the suspension ray that looks for the ground
/// under the wheel and picks between its answer and the collision sweep's, the tire forces that come
/// out of the contact it settled on, and the wheel's own spin and steering. The ten fields the ground
/// step empties every substep and keeps by offset get their names here.
pub mod wheel;

/// The tire's grip: the frame at the contact patch the tire pushes along, and the per-surface force
/// law that says how hard it pushes across and along it.
pub mod tire;

/// The vehicle's own animation state machine, which is what the animation library was written for:
/// the sixty-entry switch on the bike's animation state, its own clip table, the two lags the rows are
/// mixed along, and the two entry points of that library — the four-clip blend and a sixth arm — that
/// nothing else in the game reaches. `motion` is the rider's half of the same library; this is the
/// bike's, and the bigger of the two.
pub mod vehicle_anim;

/// The biplane's moving parts and its pilot: the plane's request block, which turns a rider's body
/// into a pilot leaning with the stick, and the flaps, rudder and prop posed from the controls. Here
/// rather than in alphabetical order, beside the step it drives.
pub mod biplane_anim;

/// The Kiowa helicopter's own flight, beginning with its flight controller: the pad turned into
/// rate commands, chased with the cyclic and the pedal, and the collective's climb and height hold.
pub mod kiowa;

/// The world outside the bike, as the ride asks about it: where the ground is under a point, and the
/// scene's collision meshes stood where the scene puts them, with the sweep against the lot.
pub mod world;

/// Worlds bigger than one terrain (MD8): several tracks' terrains at offsets with join ground
/// between them, each queried in its own coordinates, loaded and dropped by distance.
pub mod tiles;

/// The biplane as a ride: the state a plane session carries between ticks, built off `biplane.phy`,
/// and the frame [`Sim::step`] runs while the plane has the controller.
pub mod flight;

/// The biplane's world search (S48): its collision object's ray and sweep probes against the
/// track's collision meshes.
pub mod flight_search;

/// The engine's shared smooth noise: 1-D gradient noise over tables the game builds off its own
/// `rand()` on the first sample, which the plane's engine note and the rider's balance wobble read.
pub mod noise;

/// The wreck sound's pick: which of the rider's wreck sounds plays, and the one draw from the
/// generator it costs.
pub mod wreck_sound;

/// The material table's collision sounds (F27): which of a frame's probe hits play, and how loud.
pub mod material_hit;

/// The wreck bike (S69): `Wreckbike.phy`'s body and collision object, and the world node's tick that
/// moves them.
pub mod wreck_bike;

/// The wreck bike meets a flown plane (S274): the plane's hull in the wreck bike's search, its body
/// on the wreck bike's resolve.
pub mod wreck_plane;

/// A downed rider's wreck bike meets the parked cars (S486): their hulls in its search, their bodies
/// on its resolve.
pub mod parked_wreck;

/// A downed rider's wreck bike meets the riding bikes (S502): their frames in its search, its mirrors
/// on the struck riders' lists.
pub mod ridden_wreck;

/// The parked plane in the riders' world (S494): stepped every frame, struck and pushed by the bikes.
pub mod parked_plane;

/// The parked helicopter in the riders' world (S494a): stepped every frame, struck and pushed by the
/// bikes, as the parked plane.
pub mod parked_heli;

/// Knockable props (S80): the `.toy`'s physics collections, the `.pco` each reads, the scene models
/// they claim, and each prop's body at rest where its model stands.
pub mod props;

/// The props' tick (S130): a knocked prop's collection world, its pins, its sleep, countdown and
/// put-back, and the node box merged over a node's children.
pub mod prop_world;

/// A track's knockable props in a ride (S131): every collection the `.toy` makes, held in the state,
/// ticked with the track's cars, hashed and sent with a rollback snapshot.
pub mod prop_set;

/// The riding bike's body rays striking the knockable props' meshes (S197): the struck body woken
/// and pushed, the bike pushed back.
pub mod prop_contact;

/// The knockable props' rays striking the wreck bike's mesh (S197b): the entries on the props, the
/// mirrors on the wreck bike, the push both ways.
pub mod prop_wreck;
/// A knockable prop's rays on another prop's mesh (S242): ball on ball, the push both ways.
pub mod prop_props;
/// The riding bike's wheels on the knockable props (S210): the wheel probe searches them, wakes what
/// it strikes, and a wheel on one rides its motion.
pub mod prop_wheel;
/// The seats' one prop set (S197c): online's and split screen's one-player Sims strike and step the
/// same props, and every seat holds them between ticks.
pub mod prop_seats;
/// The riding bike's wheels on a woken `HasPhysics` truck (S208): its `f.col` in the wheel probe's
/// search while it is physical, and a wheel on it rides the truck's body.
pub mod truck_wheel;

/// The bike's ghost after a put-back: the fade back in to solid, and the other riders passing
/// through it until it has.
pub mod ghost;

/// The track's path cars (S81): the `.toy`'s cars on a clip's path, moved bit-exact each tick.
pub mod toys;
pub mod traffic;
/// A struck `HasPhysics` path car's rigid body (S186): its wake, its world node's step, its settle
/// and its put-back.
pub mod physics_car;
pub mod mover_contact;
/// Session markers (P88): five spots a player saves on the d-pad and rides back to, and the other
/// players to ride to.
pub mod markers;

/// The ecosystem's trunks (S97): each tree species' solid cylinder, built by the engine's
/// collision-tree builder and stood under every plant of the species.
pub mod eco;

/// Game modifiers (P55): percentages on the loaded files' numbers, set before a ride starts, and
/// nothing at all at their defaults.
pub mod modifiers;

/// Off the map: the bike's cannonball, the throw back toward the middle of a map a rider has left.
pub mod off_map;

/// The wreck page: the viewport fade a wreck's reset asks for, and the put-back it hands back three
/// ticks later.
pub mod wreck_page;

/// The put-back's mesh query (S83): the bundle against the bike's own gathered search list, as the
/// original asks it, rather than against every prop.
pub mod back_search;

/// The points (S79): what a trick, a wheelie, a stoppie and a backflip score, the combo they add up
/// in, and the rider's total it is banked into — or lost from, on a wreck.
pub mod score;

/// The riding bike's collidables (S86): its body rays and the shape other riders' rays strike, off
/// the disc, with the masks the ride gives them.
pub mod bike_col;

/// Rider against rider (S78): the bikes' body rays against each other's frames, and the contacts
/// resolved in each bike's ground step.
pub mod rider_contact;
/// The order the level's collision node lists the riders' bikes in (S513).
pub mod node_order;

/// Over a seam (MD44): the plane, the riding ragdoll and a wreck's bodies moved by a world's width,
/// as the rider's chassis is.
pub mod seam;

#[cfg(test)]
mod tests {
    use super::*;

    /// A hundred ticks of the state a bare seed builds: the stand-in bike dropped a foot onto a
    /// level floor with nobody touching the pad ([`the_stand_in_bike_is_dropped_onto_the_floor`]
    /// says what that is).
    ///
    /// The same literal as `tests/hash.rs`' own, and it moves whenever the state type or the ride
    /// does. What it is here for is the *platform*: see the test below it.
    const HUNDRED_TICKS: u64 = 0x3187_ee14_660a_da3c;

    /// The hash is a constant of the code, not of the machine: this value must be the same on x86-64,
    /// aarch64 and wasm32. When a change to the state type changes it, that is expected — update it. When
    /// a *platform* changes it, something in here is using host arithmetic, and that is the bug this test
    /// exists to catch.
    #[test]
    fn a_hundred_ticks_hash_the_same_everywhere() {
        let mut sim = Sim::new(1);
        for _ in 0..100 {
            sim.tick(Input::default());
        }
        assert_eq!(sim.hash(), HUNDRED_TICKS, "{sim:?}");
    }

    /// What a bare seed's state actually does, written down because every fixture the port records
    /// against itself starts here ([`stock`]): the bike is dropped a foot onto a level floor, the
    /// wheels take the landing and it settles there with nobody on the pad — a ride, not a wreck.
    #[test]
    fn the_stand_in_bike_is_dropped_onto_the_floor() {
        let mut sim = Sim::new(1);
        assert_eq!(sim.bike_pos(), stock::SPAWN, "a fresh state is on the start line");
        assert_eq!(sim.bike_vel(), Vf::ZERO, "with nothing moving");

        let mut wrecked = None;
        for k in 0..100u64 {
            let said = sim.tick_frame(F(tick::DeltaTime::CAP_30), &Sim::reports(Input::default()));
            if said.wreck.is_some() && wrecked.is_none() {
                wrecked = Some((k, said.wreck));
            }
        }
        assert_eq!(wrecked, None, "the stand-in's wreck test is off: {sim:?}");
        assert_eq!(sim.ticks, 100);
        assert_eq!(sim.rider.phase(), crate::state::Phase::Riding, "{sim:?}");
        // And it has come to rest on the floor it was dropped above, on both wheels, under its own
        // suspension: three hundred more ticks do not move it by a bit. (The origin rests a little
        // *below* the floor plane because it is the chassis' own reference point and not the lowest
        // part of the bike — what is on the floor is the wheels.)
        let (front, rear) = (&sim.rider.ride.front, &sim.rider.ride.rear);
        assert!(front.mv.contact && rear.mv.contact, "both wheels on the floor: {sim:?}");
        let rest = format!("{:.3}", sim.bike_pos().y());
        for _ in 0..300 {
            sim.tick(Input::default());
        }
        let now = format!("{:.3}", sim.bike_pos().y());
        assert_eq!(now, rest, "it stays where it settled: {sim:?}");
    }

    #[test]
    fn a_replay_reports_the_first_frame_that_differs() {
        let mut sim = Sim::new(7);
        let inputs = vec![Input::default(); 10];
        let hashes: Vec<u64> = inputs
            .iter()
            .map(|&i| {
                sim.tick(i);
                sim.hash()
            })
            .collect();
        let good = replay::Fixture {
            seed: 7,
            inputs: inputs.clone(),
            hashes: hashes.clone(),
            ..Default::default()
        };
        assert!(replay::verify(&good).is_ok());

        let mut bad = good.clone();
        bad.hashes[4] ^= 1;
        let d = replay::verify(&bad).expect_err("a changed hash must be noticed");
        assert_eq!(d.tick, 5, "the fifth tick is the one that differs");
    }
}

/// The freestyle event (S92): the stunt competition's countdown, its 120-second clock, the track's
/// target and the verdict, around the freeride card's points.
pub mod event;

/// The bike's engine note (S328b): the machine that picks its samples, on the game's generator.
pub mod engine_note;

/// The bikes' particle emitters' draws on the game's generator (S328c).
pub mod dust;

/// The tyre tracks' rows and their draws on the game's generator (S448).
pub mod tire_track;

/// The race activities (S13): the gates a race is counted through — the start gate and its penalty.
pub mod race;

/// A supercross stadium's camera flashes (V127): the crowd's flashes the race activity shows all race
/// long and bursts at each podium finish, a batch at a time off the track's `cameraflash` props.
pub mod camera_flash;

/// The drop gate's sink (P313c): on a track whose `[DropGate]` sets `MoveGateDown`, the gate's
/// pieces lowered and its collision meshes moved off once a rider is past the `[LowerGate]`.
pub mod drop_gate;

/// The race's bale raiser (V134): on a track with `[Funnel_Up]` and `[Funnel_Down]`, the `up_bale`
/// props raised 50 ft and the `down_bale` ones lowered once a rider is past each section's spot.
pub mod prop_raise;

/// The four-wheeled machines (S149): the monster truck's, the buggy's and the baja's shared `.phy`
/// loader — part, tires and their surfaces, engine and gearbox, airborne controls, steer tables.
pub mod car;

//! **Session markers** (P88): a spot saved on the d-pad and ridden back to, to line a trick up and
//! keep trying it. The port's own: the original has nothing like it, so there is nothing here to be
//! 1:1 with — only the d-pad it shares with the ride, which keeps every meaning it has there.
//!
//! Each player has [`SLOTS`] markers for the session, and a selection that steps through them and
//! then through the other players in the ride — a seat nobody rides is skipped (P94). Left and
//! Right are a d-pad direction's **press** (P93): each fires on the tick the direction goes down
//! ([`crate::bindings::Table::pressed`]). Down and Up, which put a marker down and ride the bike away,
//! are a **hold of [`HOLD_MS`]** (P106, P88's hold at 200 ms rather than 250), read off the input
//! layer's own held timer ([`crate::input::ControlState::held_ms`]) and fired on the tick that timer
//! crosses it — a shorter tap does nothing. Each fires once, however long it is held after:
//!
//! - **Down** puts a marker in the selected slot: the whole bike as the tick left it ([`Ride`]) —
//!   where it is, which way it faces, its speed and its spin — so a run-up repeats;
//! - **Up** rides back to the selected slot's marker, or to the selected player where they are —
//!   at their speed and spin while they ride (P111, [`Spot::motion`]), [`CLEARANCE`] under their
//!   plane at its velocity while they fly it (P141, [`Spot::flight`]), stopped where they will be
//!   put back while they are down;
//! - **Left** and **Right** step the selection, through the spawn, the slots and then the other
//!   players, round.
//!
//! **The spawn** (P135, [`Pick::Spawn`]) is an entry of its own before the five slots, always there:
//! Up on it rides back to where the machine started this map ([`Home`], P132's), at rest; Down on it
//! places nothing, and held [`CLEAR_MS`] — longer than a slot's hold, against a brushed clear — it
//! empties every slot on every machine ([`Markers::clear`], the pause's Clear Markers). A ride starts
//! on slot 1, not on the spawn, so a first Down still puts a marker down.
//!
//! **More slots** (P139): a player starts with [`SLOTS`], and once every one of them is set the
//! selection reaches a **+** past the last ([`Pick::More`]) while there are fewer than
//! [`MAX_SLOTS`]. Down held on it appends a slot holding the marker put there and leaves the
//! selection on it (the + moves one on); Up on it does nothing. A slot added is kept until the
//! pause's Clear Markers ([`Markers::clear`]), which goes back to five.
//!
//! The d-pad is the original's in a ride (P73's table, commands 0–3): a digital stick (lean, steer,
//! the rider fore and aft) and the direction half of a trick's gesture. In the shell the markers have
//! it instead of the stick: the shell rides on [`Controls::stick_alone`], so the left stick alone
//! leans and steers and a d-pad press moves no bike. Since P129 that includes the gesture: a press
//! with a trick button down is the markers' too and does no trick (the stick names the gesture's
//! direction). P93 had Up and Down fire on the press too; P106 put their hold back, against a brushed
//! d-pad placing over a marker or teleporting (see both journals). A seat with its Markers switch off
//! (P129, the shell's) runs none of this, and its d-pad rides as the original's.
//!
//! A teleport sets the bike down the way a put-back does ([`crate::rider::Rider::teleport`]): out of
//! any wreck, the trick machine cleared, and ghosted (P57's poof, S63's pass-through), so a rider
//! landed on another collides with nothing. It runs **after** the tick's step, so the next tick
//! starts from exactly the state the marker kept — the tick after a placement, ridden again.
//!
//! Markers are pad input on the ticks the session agrees, and their state is the simulation's
//! ([`crate::Sim::markers`]): saved with a rollback snapshot, sent with a resync, hashed. A session
//! that never touches them walks, hashes and encodes exactly as it did before there were any.
//!
//! **Every machine has a set of its own** (P107): the bike's five slots and selection, and the
//! plane's five and its own selection, never shared. [`Markers::slots`] and [`Markers::at`] are
//! always the set of the machine that is up ([`Markers::on`]); the others wait in [`Markers::away`]
//! until their machine is taken again ([`Markers::up`]). So everything that shows the markers — the
//! slot display, the radar, the world's portals — shows the machine that is up's and only those. A
//! plane's marker is its whole flight ([`Mark::Plane`]: where it is, its attitude, its speed and
//! spin, its throttle and surfaces), and Up puts the plane back into it in the air ([`fly`]).
//!
//! **The three cars have a set each too** (P402): the monster truck's, the buggy's and the Baja's
//! ([`Vehicle::MonsterTruck`] and on). A car's marker is the whole car ([`Mark::Car`]: its body,
//! engine and corners), and the d-pad does in a car what it does on the bike ([`drive`]).
//!
//! **So do MX vs. ATV's quad and its car** (F103a): [`Vehicle::Quad`] and [`Vehicle::MxvatvCar`],
//! their markers the whole quad ([`Mark::Quad`]) and the whole car ([`Mark::MxvatvCar`]), on the
//! same d-pad ([`ride_quad`], [`drive_mxvatv`]).
//!
//! **And the Kiowa helicopter** (F107): [`Vehicle::Kiowa`], its marker the whole helicopter
//! ([`Mark::Heli`]: its flight, its body and measure, its collision object, its random numbers and
//! MX vs. ATV's extra), on the same d-pad ([`fly_kiowa`]). The shell flies it on the stick alone
//! while the markers are on, as F103b settled.
#![deny(clippy::float_arithmetic)] // the lint that keeps a bit-exact port bit-exact

use ps2_float::Vf;

use crate::bindings::Command;
use crate::flight::Flight;
use crate::hash::{State, Walk};
use crate::ride::{Controls, Ride};
use crate::rider::Rider;
use crate::Sim;

/// How many markers each player starts with, on each machine.
pub const SLOTS: usize = 5;

/// How many a machine's set grows to at most, a slot at a time off the + (P139).
pub const MAX_SLOTS: usize = 64;

/// How long Down or Up is held before it fires, in the input layer's milliseconds (P106).
pub const HOLD_MS: u32 = 200;

/// How long Down is held on the spawn before it clears the player's markers (P135): its own hold,
/// longer than [`HOLD_MS`], so a clear is never a brushed d-pad.
pub const CLEAR_MS: u32 = 500;

/// [`Markers::at`] while the selection is on the spawn (P135): past any slot or player, so every
/// selection a session had before the spawn was an entry reads as it did.
pub const SPAWN: u8 = u8::MAX;

/// One player's markers: the slots and what is selected, of the machine that is up, and every other
/// machine's set beside them (P107).
#[derive(Clone, Debug)]
pub struct Markers {
    /// The slots of the machine that is up ([`Markers::on`]), each the machine as it was when the
    /// marker was put down, or empty: [`SLOTS`] of them, more once the + has added some (P139).
    pub slots: Vec<Option<Box<Mark>>>,
    /// The selection: below the slots' count a slot, then the + while it is there, past it the other
    /// players in seat order ([`Markers::pick`]), [`SPAWN`] the spawn.
    pub at: u8,
    /// The machine [`Markers::slots`] and [`Markers::at`] are the set of.
    pub on: Vehicle,
    /// The other machines' sets, in [`Vehicle`] order: only ones that hold a marker or a selection
    /// off the first slot, so a session that never touched another machine's markers has none here.
    pub away: Vec<Set>,
}

impl Default for Markers {
    fn default() -> Markers {
        Markers { slots: vec![None; SLOTS], at: 0, on: Vehicle::default(), away: Vec::new() }
    }
}

/// The machines a player keeps markers on (P107), each its own set. The bike is the first: a
/// session that never left it has only the bike's.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Vehicle {
    #[default]
    Bike,
    Plane,
    /// The three cars (P402), each its own set.
    MonsterTruck,
    Buggy,
    Baja,
    /// MX vs. ATV's quad (F103a), whichever quad pack is ridden.
    Quad,
    /// MX vs. ATV's car (F103a): one set for its five machines, each marker saying which it is.
    MxvatvCar,
    /// The Kiowa helicopter (F107), MX Unleashed's or MX vs. ATV's.
    Kiowa,
}

impl Vehicle {
    /// Every machine with markers, in order.
    pub const ALL: [Vehicle; 8] =
        [Vehicle::Bike, Vehicle::Plane, Vehicle::MonsterTruck, Vehicle::Buggy, Vehicle::Baja, Vehicle::Quad, Vehicle::MxvatvCar, Vehicle::Kiowa];

    /// The set a car keeps its markers in (P402).
    pub fn of_car(kind: crate::car::Kind) -> Vehicle {
        match kind {
            crate::car::Kind::MonsterTruck => Vehicle::MonsterTruck,
            crate::car::Kind::Buggy => Vehicle::Buggy,
            crate::car::Kind::Baja => Vehicle::Baja,
        }
    }

    /// The car whose set it is, for a car's.
    pub fn car(self) -> Option<crate::car::Kind> {
        match self {
            Vehicle::MonsterTruck => Some(crate::car::Kind::MonsterTruck),
            Vehicle::Buggy => Some(crate::car::Kind::Buggy),
            Vehicle::Baja => Some(crate::car::Kind::Baja),
            Vehicle::Bike | Vehicle::Plane | Vehicle::Quad | Vehicle::MxvatvCar | Vehicle::Kiowa => None,
        }
    }

    /// The byte a saved-markers file names it by.
    pub fn byte(self) -> u8 {
        self as u8
    }

    /// [`Vehicle::byte`] back.
    pub fn of_byte(b: u8) -> Option<Vehicle> {
        Vehicle::ALL.get(b as usize).copied()
    }
}

/// What a plane's markers are kept under (P107): its `.phy`'s name, as a bike's are under theirs
/// (`Biplane\biplane.phy`, [`crate::phy::BIPLANE_PHY`], is `biplane`).
pub const PLANE: &str = "biplane";

/// What the cars' markers are kept under (P402): their `.phy`s' names, as the plane's
/// ([`crate::car::MONSTER_TRUCK_PHY`] is `monstertruck`), in [`Vehicle::ALL`]'s order.
pub const CARS: [(Vehicle, &str); 3] = [(Vehicle::MonsterTruck, "monstertruck"), (Vehicle::Buggy, "buggy"), (Vehicle::Baja, "baja")];

/// What the quad's markers are kept under (F103a): the shell's word for the machine, `atv`.
pub const QUAD: &str = "atv";

/// What MX vs. ATV's car's markers are kept under (F103a): the shell's word for it, `mxvatv_car`.
pub const MXVATV_CAR: &str = "mxvatv_car";

/// What the helicopter's markers are kept under (F107): its `.phy`'s name, `kiowa`.
pub const KIOWA: &str = "kiowa";

/// **A kept helicopter** (F107): what of the flown Kiowa a marker holds, the whole of what its frame
/// steps but the constants of the disc. Its flight ([`crate::kiowa::Kiowa`]: controller, rotor and
/// aerodynamics with their states), its body, measure and crash ([`crate::kiowa::Ride`]), its
/// collision object ([`crate::kiowa::Collision`], whose ray probe the codec leaves out and the
/// put-back gives back), its random numbers and MX vs. ATV's extra. Its wreckage (the thrown blades,
/// the put-back's place) is not kept: a helicopter is kept whole, never wrecked.
#[derive(Clone, Debug)]
pub struct Heli {
    pub kiowa: crate::kiowa::Kiowa,
    pub ride: crate::kiowa::Ride,
    pub collision: crate::kiowa::Collision,
    pub rng: crate::rng::Rng,
    pub mxvatv: Option<crate::kiowa::Mxvatv>,
}

impl Heli {
    /// Wrecked or thrown: Down keeps nothing.
    pub fn down(&self) -> bool {
        self.ride.crash.reason != 0 || self.kiowa.wrecked
    }
}

/// One marker: the whole machine as the tick left it.
#[derive(Clone)]
pub enum Mark {
    /// The bike ([`Ride`]): where it is, which way it faces, its speed and its spin.
    Bike(Ride),
    /// The plane's whole flight ([`Flight`]): its body (where it is, its attitude, its speed and
    /// spin), the throttle and the surfaces, the engine, the wheels and the collision object's search.
    Plane(Flight),
    /// A car (P402): which of the three, and the whole car ([`crate::car::Machine`]): its body
    /// (where it is, its attitude, its speed and spin), its controls, engine and corners.
    Car(crate::car::Kind, crate::car::Machine),
    /// MX vs. ATV's quad (F103a): the whole quad ([`crate::quad::Ride`]): its body, its bike's
    /// controls and engine, its wheels, its collision record, tail and wreck.
    Quad(Box<crate::quad::Ride>),
    /// MX vs. ATV's car (F103a): which of its five, and the whole car ([`crate::atv_car::Ride`]):
    /// its body, controls, engine, tires, scene and collision record.
    MxvatvCar(crate::car::MxvatvMachine, Box<crate::atv_car::Ride>),
    /// The Kiowa helicopter (F107): the whole helicopter as [`Heli`] keeps it.
    Heli(Box<Heli>),
}

impl std::fmt::Debug for Mark {
    /// The bike's, plane's and car's as their own; the quad and MX vs. ATV's car, which print no
    /// state of their own, by machine and place.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Mark::Bike(ride) => f.debug_tuple("Bike").field(ride).finish(),
            Mark::Plane(flight) => f.debug_tuple("Plane").field(flight).finish(),
            Mark::Car(kind, m) => f.debug_tuple("Car").field(kind).field(m).finish(),
            Mark::Quad(_) => f.debug_tuple("Quad").field(&self.position()).finish(),
            Mark::MxvatvCar(machine, _) => f.debug_tuple("MxvatvCar").field(machine).field(&self.position()).finish(),
            Mark::Heli(_) => f.debug_tuple("Heli").field(&self.position()).finish(),
        }
    }
}

impl Mark {
    /// The machine it is a marker of.
    pub fn vehicle(&self) -> Vehicle {
        match self {
            Mark::Bike(_) => Vehicle::Bike,
            Mark::Plane(_) => Vehicle::Plane,
            Mark::Car(kind, _) => Vehicle::of_car(*kind),
            Mark::Quad(_) => Vehicle::Quad,
            Mark::MxvatvCar(..) => Vehicle::MxvatvCar,
            Mark::Heli(_) => Vehicle::Kiowa,
        }
    }

    /// The scene node's world rows, for the quad's and MX vs. ATV car's markers (F103a): what the
    /// shell draws them by. The helicopter's measure's matrix (F107), where the original draws it.
    fn node(&self) -> Option<[Vf; 4]> {
        match self {
            Mark::Quad(q) => Some(q.bike.parts.scene.nodes[0].world),
            Mark::MxvatvCar(_, r) => Some(r.vehicle.scene.nodes[0].world),
            Mark::Heli(h) => Some(h.ride.measure.matrix.0),
            Mark::Bike(_) | Mark::Plane(_) | Mark::Car(..) => None,
        }
    }

    /// Where the machine was put down: the bike's origin, the plane model's, the car's frame's.
    pub fn position(&self) -> Vf {
        match self {
            Mark::Bike(ride) => ride.position(),
            Mark::Plane(f) => {
                let at = f.pose().1;
                Vf::new(at.x(), at.y(), at.z(), 1.0)
            }
            Mark::Car(_, m) => {
                let at = m.matrix.0[3];
                Vf::new(at.x(), at.y(), at.z(), 1.0)
            }
            Mark::Quad(_) | Mark::MxvatvCar(..) | Mark::Heli(_) => {
                let at = self.node().expect("a node")[3];
                Vf::new(at.x(), at.y(), at.z(), 1.0)
            }
        }
    }

    /// Its forward and its up, as [`Ride::axes`] gives a bike's: a plane's nose and up as the measure
    /// left them, a car's frame's forward and up rows.
    pub fn axes(&self) -> (Vf, Vf) {
        match self {
            Mark::Bike(ride) => ride.axes(),
            Mark::Plane(f) => {
                let (n, u) = (f.measure.forward, f.measure.up);
                (Vf::new(n.x(), n.y(), n.z(), 0.0), Vf::new(u.x(), u.y(), u.z(), 0.0))
            }
            Mark::Car(_, m) => {
                let (n, u) = (m.matrix.0[2], m.matrix.0[1]);
                (Vf::new(n.x(), n.y(), n.z(), 0.0), Vf::new(u.x(), u.y(), u.z(), 0.0))
            }
            Mark::Quad(_) | Mark::MxvatvCar(..) | Mark::Heli(_) => {
                let m = self.node().expect("a node");
                let (n, u) = (m[2], m[1]);
                (Vf::new(n.x(), n.y(), n.z(), 0.0), Vf::new(u.x(), u.y(), u.z(), 0.0))
            }
        }
    }

    /// The bike, for a bike's marker.
    pub fn ride(&self) -> Option<&Ride> {
        match self {
            Mark::Bike(ride) => Some(ride),
            _ => None,
        }
    }

    /// The flight, for a plane's marker.
    pub fn flight(&self) -> Option<&Flight> {
        match self {
            Mark::Plane(f) => Some(f),
            _ => None,
        }
    }

    /// The car, for a car's marker (P402).
    pub fn car(&self) -> Option<&crate::car::Machine> {
        match self {
            Mark::Car(_, m) => Some(m),
            _ => None,
        }
    }

    /// The quad, for the quad's marker (F103a).
    pub fn quad(&self) -> Option<&crate::quad::Ride> {
        match self {
            Mark::Quad(q) => Some(q),
            _ => None,
        }
    }

    /// Which of MX vs. ATV's cars, and the car, for its marker (F103a).
    pub fn mxvatv_car(&self) -> Option<(crate::car::MxvatvMachine, &crate::atv_car::Ride)> {
        match self {
            Mark::MxvatvCar(machine, r) => Some((*machine, r)),
            _ => None,
        }
    }

    /// The helicopter, for its marker (F107).
    pub fn heli(&self) -> Option<&Heli> {
        match self {
            Mark::Heli(h) => Some(h),
            _ => None,
        }
    }
}

/// One machine's markers while another is up ([`Markers::away`]).
#[derive(Clone, Debug)]
pub struct Set {
    pub on: Vehicle,
    pub slots: Vec<Option<Box<Mark>>>,
    pub at: u8,
}

impl Default for Set {
    fn default() -> Set {
        Set { on: Vehicle::default(), slots: vec![None; SLOTS], at: 0 }
    }
}

impl Set {
    /// Nothing placed and the first slot selected.
    pub fn fresh(&self) -> bool {
        self.at == 0 && unplaced(&self.slots)
    }
}

/// Five slots and none of them set: a set as it starts.
fn unplaced(slots: &[Option<Box<Mark>>]) -> bool {
    slots.len() <= SLOTS && slots.iter().all(Option::is_none)
}

/// Whether a set of `slots` shows the + (P139): every slot set and fewer than [`MAX_SLOTS`].
pub fn has_more(slots: &[Option<Box<Mark>>]) -> bool {
    slots.len() < MAX_SLOTS && slots.iter().all(Option::is_some)
}

/// Every slot of a set emptied and the five it started with left (P99's Clear Markers, P139's
/// added slots gone), and its selection `at` kept on what it was on where that is still there:
/// the spawn and a player stay, a slot past the five or the + goes to the first slot.
fn clear_set(slots: &mut Vec<Option<Box<Mark>>>, at: &mut u8) {
    let past = slots.len() + has_more(slots) as usize;
    let a = *at as usize;
    *at = match a {
        a if a == SPAWN as usize => a,
        a if a < SLOTS => a,
        a if a < past => 0,
        a => a - past + SLOTS,
    } as u8;
    *slots = vec![None; SLOTS];
}

/// What the selection is on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pick {
    /// The machine's spawn (P135): the first entry, before the slots.
    Spawn,
    /// One of the player's own slots.
    Slot(usize),
    /// The + past the last slot, while every slot is set and there are fewer than [`MAX_SLOTS`]
    /// (P139): Down on it adds a slot.
    More,
    /// Another player, by their seat (0 is the first).
    Player(usize),
}

/// What a tick's d-pad did, for whoever shows it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Did {
    /// Left or Right moved the selection.
    Stepped(Pick),
    /// Down put a marker in this slot — on the + (P139), the slot it added.
    Placed(usize),
    /// Up rode back to this.
    Teleported(Pick),
    /// Down or Up fired and did nothing: Up on an empty slot or on the +, Down on a player, or Down
    /// with the rider off the bike.
    Refused(Pick),
    /// Down held [`CLEAR_MS`] on the spawn emptied every slot on every machine (P135).
    Cleared,
}

/// Where a teleport onto a player puts the bike: their bike's origin, its forward and its up, and
/// while they ride it the bike's motion (P111), which the teleport rides on with. For a player
/// flying the plane (P141) the spot is [`CLEARANCE`] under it, upright along its level heading, and
/// [`Spot::flight`] the plane itself, whose velocity a bike teleported there falls on with.
#[derive(Clone, Debug, PartialEq)]
pub struct Spot {
    pub at: Vf,
    pub forward: Vf,
    pub up: Vf,
    /// The bike the player rides, as the tick before the teleport left it, for the teleporter to
    /// ride on as ([`crate::ride::Ride::ride_as`]): its speed, its spin, its wheels'. `None` for a
    /// player who is down or flies the plane, who has no bike motion to take.
    pub motion: Option<Motion>,
    /// The plane the player flies, as the tick before the teleport left it, while it is in the air
    /// and unwrecked (P141): a bike teleported there is thrown at its velocity
    /// ([`crate::ride::Ride::launch`]), a plane flies on as it does ([`Flight::fly_as`]). `None` for
    /// a rider, and for a plane on or near the ground or wrecked, where the spot is the ground under
    /// it and a teleport there is set down stopped, as it was before P141.
    pub flight: Option<std::sync::Arc<Flight>>,
}

/// **How far apart a teleport onto a player puts the two machines** (P141), feet: a bike sent to a
/// flying plane appears this far under the plane's origin, and a plane sent to a moving rider this
/// far over the bike's origin. Enough that the biplane (about 7 ft from its wheels to its top wing)
/// and the bike do not touch on the first tick; the port's own number.
pub const CLEARANCE: f32 = 20.0;

/// **How far beside a flying plane a plane sent to it appears** (P141), feet, along the target's
/// right wing (its orientation's first row): more than the biplane's span, so the two fly on side by
/// side without overlapping. The port's own number.
pub const BESIDE: f32 = 40.0;

/// **A rider slower than this is at rest** (P141), feet a second, while on the ground: a plane
/// teleported to them lands beside them, as it did before P141, rather than appearing over them.
pub const REST_SPEED: f32 = 2.0;

/// **Where each seat's machines start on this map** (P132): the spawn's spot ([`Pick::Spawn`], P135;
/// P132's slot 1 while nothing was put there), so an Up on it rides back to the start at rest. The bike's is the map's
/// start line (a world's spawn, a mod map's: whatever the place's reader gave) or the seat's place
/// beside it; the plane's the seat's own bay off `machine.txt` ([`Flight::reset`]'s origin and
/// facing). A constant of the ride like the bike's `.phy` ([`Sim::home`]): every machine derives
/// the same from the same map, so it is never hashed, encoded or sent, and a resync keeps this
/// machine's. Empty — a fixture's, a tape's harness — an Up on the spawn does nothing.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Home {
    /// Each seat's bike start, in seat order, still. A seat past the end starts where the first
    /// does, as every online seat does (N5).
    pub bikes: Vec<Spot>,
    /// Each seat's plane bay, its origin and its facing, in seat order; a seat past the end has none.
    pub planes: Vec<(Vf, Vf)>,
}

impl Home {
    /// Seat `seat`'s bike start, the first seat's where the list has none of its own.
    pub fn bike(&self, seat: usize) -> Option<&Spot> {
        self.bikes.get(seat).or(self.bikes.first())
    }

    /// Seat `seat`'s plane bay.
    pub fn plane(&self, seat: usize) -> Option<(Vf, Vf)> {
        self.planes.get(seat).copied()
    }

    /// Whether seat `seat` has a start for machine `on`, for the spawn to ride to.
    pub fn has(&self, on: Vehicle, seat: usize) -> bool {
        match on {
            Vehicle::Bike => self.bike(seat).is_some(),
            Vehicle::Plane => self.plane(seat).is_some(),
            // A car's spawn is its bay, or the bike's start where it has none (P402): the bays are
            // the shell's, which this does not hold, so this answers the bike's start only; the
            // shell asks its garage, which knows the bay (F103's `Garage::has_home`).
            Vehicle::MonsterTruck | Vehicle::Buggy | Vehicle::Baja => self.bike(seat).is_some(),
            // The quad and MX vs. ATV's car have no bay on any MX Unleashed track (F103a): their
            // spawn is the bike's start.
            Vehicle::Quad | Vehicle::MxvatvCar => self.bike(seat).is_some(),
            // The helicopter's is its bay, or the bike's start where it has none (F107): the bay is
            // the shell's, as a car's is, which asks its garage (`Garage::has_home`).
            Vehicle::Kiowa => self.bike(seat).is_some(),
        }
    }

    /// The first seat's bike start only, and `planes`: an online ride's, where every seat's bike is
    /// a copy of the first's and every seat has its bay (N18).
    pub fn online(&self, planes: Vec<(Vf, Vf)>) -> Home {
        Home { bikes: self.bikes.first().cloned().into_iter().collect(), planes }
    }
}

/// A riding player's bike, for [`Spot::motion`]: shared, as every peer's spot of them is the same.
#[derive(Clone, Debug)]
pub struct Motion(pub std::sync::Arc<Ride>);

impl PartialEq for Motion {
    /// The same bike, field for field, as the state hash walks it.
    fn eq(&self, other: &Motion) -> bool {
        std::sync::Arc::ptr_eq(&self.0, &other.0) || crate::hash::Dump::of(&*self.0) == crate::hash::Dump::of(&*other.0)
    }
}

impl Spot {
    /// A spot with no motion: the bike is set down there stopped.
    pub fn still(at: Vf, forward: Vf, up: Vf) -> Spot {
        Spot { at, forward, up, motion: None, flight: None }
    }

    /// Where a player is: their bike while they ride it, with its motion, and the put-back record —
    /// where they will be put back — while they are down, with none.
    pub fn of(rider: &Rider) -> Spot {
        if rider.state.wreck.is_some() || rider.crash.is_some() {
            let b = rider.ride.back;
            return Spot::still(b.at, b.facing, b.up);
        }
        let (forward, up) = rider.ride.axes();
        Spot {
            at: rider.ride.position(),
            forward,
            up,
            motion: Some(Motion(std::sync::Arc::new(rider.ride.clone()))),
            flight: None,
        }
    }

    /// Where a player flying `flight` is, for a teleport onto them (P141): [`CLEARANCE`] under the
    /// plane's origin, upright along `forward` (the plane's heading flattened, which the caller
    /// works out with the bike's to fall back on), carrying the flight. The caller makes sure the
    /// plane is flying: unwrecked and that far over the ground.
    pub fn of_flight(flight: &Flight, forward: Vf) -> Spot {
        let (_, origin) = flight.pose();
        let at = Vf::new(origin.x(), origin.y(), origin.z(), 1.0).sub(Vf::new(0.0, CLEARANCE, 0.0, 0.0));
        Spot {
            at,
            forward,
            up: Vf::new(0.0, 1.0, 0.0, 0.0),
            motion: None,
            flight: Some(std::sync::Arc::new(flight.clone())),
        }
    }

    /// Whether a plane teleported here lands at rest (P141): the player is down, or on the ground
    /// slower than [`REST_SPEED`]. A player in the air or moving is flown to instead.
    pub fn at_rest(&self) -> bool {
        match (&self.motion, &self.flight) {
            (Some(m), _) => !m.0.air.airborne && !(m.0.chassis.speed > ps2_float::F(REST_SPEED)),
            (None, Some(_)) => false,
            (None, None) => true,
        }
    }
}

impl Markers {
    /// Nothing placed and the first slot selected, on every machine: a session that has not touched
    /// the markers.
    pub fn fresh(&self) -> bool {
        self.at == 0 && unplaced(&self.slots) && self.away.is_empty()
    }

    /// Whether the + shows past the slots of the machine up (P139, [`has_more`]).
    pub fn more(&self) -> bool {
        has_more(&self.slots)
    }

    /// **The machine up changes** (P107): its own set out of [`Markers::away`] into
    /// [`Markers::slots`] and [`Markers::at`] — empty, on the first slot, for a machine that has
    /// none — and the set it replaces put away. The switch calls it, and so does each machine's
    /// tick ([`frame`], [`fly`]), so the set shown is always the machine up's.
    pub fn up(&mut self, on: Vehicle) {
        if on == self.on {
            return;
        }
        let gone = Set { on: self.on, slots: std::mem::take(&mut self.slots), at: self.at };
        let back = match self.away.iter().position(|s| s.on == on) {
            Some(i) => self.away.remove(i),
            None => Set { on, ..Set::default() },
        };
        if !gone.fresh() {
            self.away.push(gone);
            self.away.sort_by_key(|s| s.on);
        }
        (self.slots, self.at, self.on) = (back.slots, back.at, on);
    }

    /// `on`'s slots, whether it is up or away; `None` for a machine with no set.
    pub fn slots_of(&self, on: Vehicle) -> Option<&[Option<Box<Mark>>]> {
        if on == self.on {
            return Some(&self.slots);
        }
        self.away.iter().find(|s| s.on == on).map(|s| s.slots.as_slice())
    }

    /// Whether `on`'s set holds any marker.
    pub fn any_on(&self, on: Vehicle) -> bool {
        self.slots_of(on).is_some_and(|s| s.iter().any(Option::is_some))
    }

    /// Whether any machine's set holds a marker.
    pub fn any(&self) -> bool {
        Vehicle::ALL.iter().any(|&v| self.any_on(v))
    }

    /// How many markers are placed, every machine's.
    pub fn placed(&self) -> usize {
        Vehicle::ALL.iter().filter_map(|&v| self.slots_of(v)).flatten().flatten().count()
    }

    /// `set` as its machine's, in place of whatever that machine had: a saved file's slots, loaded
    /// for a machine that may or may not be up.
    pub fn put(&mut self, set: Set) {
        if set.on == self.on {
            (self.slots, self.at) = (set.slots, set.at);
            return;
        }
        self.away.retain(|s| s.on != set.on);
        if !set.fresh() {
            self.away.push(set);
            self.away.sort_by_key(|s| s.on);
        }
    }

    /// How many places a fresh set's selection has with `players` in the session, every one of them
    /// riding: the spawn, the five slots, then everybody else.
    pub fn places(players: usize) -> usize {
        1 + SLOTS + players.saturating_sub(1)
    }

    /// What the selection is on, for the player in seat `me` of `players`, every one of them riding:
    /// [`Markers::pick_among`] with nobody left out.
    pub fn pick(&self, me: usize, players: usize) -> Pick {
        self.pick_among(me, &vec![true; players])
    }

    /// The seats the selection reaches past the slots, for the player in seat `me`: every other seat
    /// in the ride (P94), in seat order. `riding[s]` says whether seat `s` is in it — an online seat
    /// nobody sits in rides on with an idle pad and is not drawn, so it is no pick — and a seat past
    /// the end of `riding` is in.
    pub fn others(me: usize, seats: usize, riding: &[bool]) -> Vec<usize> {
        (0..seats).filter(|&s| s != me && riding.get(s).copied().unwrap_or(true)).collect()
    }

    /// What the selection is on, for the player in seat `me` with `riding` saying who is in the ride
    /// (its length the seat count): past the slots, the other riders in seat order
    /// ([`Markers::others`]), after the + while it is there (P139). A selection past the end
    /// (somebody left) is the first slot.
    pub fn pick_among(&self, me: usize, riding: &[bool]) -> Pick {
        if self.at == SPAWN {
            return Pick::Spawn;
        }
        let (at, n) = (self.at as usize, self.slots.len());
        if at < n {
            return Pick::Slot(at);
        }
        let more = self.more() as usize;
        if at < n + more {
            return Pick::More;
        }
        match Markers::others(me, riding.len(), riding).get(at - n - more) {
            Some(&p) => Pick::Player(p),
            None => Pick::Slot(0),
        }
    }

    /// Whether a slot holds a marker.
    pub fn holds(&self, slot: usize) -> bool {
        self.slots.get(slot).is_some_and(Option::is_some)
    }

    /// Left or Right through `places` places — the spawn first, then the slots and the players —
    /// round; a selection already past them starts from the first slot.
    fn step(&mut self, by: isize, places: usize) {
        let n = places as isize;
        // The places in the bar's order: the spawn is 0, slot `s` is `s + 1`.
        let order = match self.at {
            SPAWN => 0,
            at if (at as isize) < n - 1 => at as isize + 1,
            _ => 1,
        };
        self.at = match (order + by).rem_euclid(n) {
            0 => SPAWN,
            o => (o - 1) as u8,
        };
    }
}

/// The four d-pad directions that fired this tick — left, right, up, down — off the pad the player's
/// controls were read from: Left and Right the tick they went down, Up and Down the tick their held
/// timer crosses [`HOLD_MS`]. A trick button held with it changes nothing (P129): the d-pad is no
/// part of a trick's gesture in the shell ([`Controls::stick_alone`]).
pub fn fired(pad: &crate::input::Pad, table: &crate::bindings::Table) -> [bool; 4] {
    let crossed = |c| crossed(pad, table, c, HOLD_MS);
    [table.pressed(pad, Command::LEFT), table.pressed(pad, Command::RIGHT), crossed(Command::UP), crossed(Command::DOWN)]
}

/// Whether `command`'s held timer crosses `ms` this tick.
fn crossed(pad: &crate::input::Pad, table: &crate::bindings::Table, command: Command, ms: u32) -> bool {
    table.control(pad.index as usize, command).is_some_and(|control| {
        let s = pad.control(control);
        s.is_held() && s.prev_held_ms < ms && s.held_ms >= ms
    })
}

/// Whether Down's held timer crosses [`CLEAR_MS`] this tick: the spawn's clear (P135).
pub fn clear_fired(pad: &crate::input::Pad, table: &crate::bindings::Table) -> bool {
    crossed(pad, table, Command::DOWN, CLEAR_MS)
}

/// Whether a d-pad direction is down for the markers, for a display that stays up while it is.
pub fn held(pad: &crate::input::Pad, table: &crate::bindings::Table) -> bool {
    DIRECTIONS.iter().any(|&c| table.held(pad, c))
}

/// How far Down or Up is through its hold, `0..=HOLD_MS`, for a bar that fills while the player
/// holds: the longer-held of the two, 0 with neither held. Left and Right fire on the press and
/// have no hold to show.
pub fn holding(pad: &crate::input::Pad, table: &crate::bindings::Table) -> u32 {
    [Command::UP, Command::DOWN]
        .iter()
        .filter_map(|&c| table.control(pad.index as usize, c))
        .map(|control| pad.control(control))
        .filter(|s| s.is_held())
        .map(|s| s.held_ms.min(HOLD_MS))
        .max()
        .unwrap_or(0)
}

/// [`holding`] for the bar with the selection on `pick`, still `0..=HOLD_MS`: on the spawn Down's
/// hold is the clear's (P135), so it counts towards [`CLEAR_MS`] and fills the bar only when it
/// clears — scaled down to the bar's [`HOLD_MS`] — while Up there fills as on a slot.
pub fn holding_on(pad: &crate::input::Pad, table: &crate::bindings::Table, pick: Pick) -> u32 {
    if pick != Pick::Spawn {
        return holding(pad, table);
    }
    let held = |c| {
        table.control(pad.index as usize, c).map(|control| pad.control(control)).filter(|s| s.is_held()).map_or(0, |s| s.held_ms)
    };
    let up = held(Command::UP).min(HOLD_MS);
    let down = held(Command::DOWN).min(CLEAR_MS) * HOLD_MS / CLEAR_MS;
    up.max(down)
}

const DIRECTIONS: [Command; 4] = [Command::LEFT, Command::RIGHT, Command::UP, Command::DOWN];

/// **One tick of a player's markers**, after the tick's step: the player in seat `me` of
/// `spots.len()`, `hands` the controls the tick was stepped with (which since P129 change nothing
/// here: a trick button no longer holds the markers' d-pad), `spots` where every player was
/// ([`Spot::of`], taken before anybody's tick), every one of them in the ride. On the bike only: a
/// plane ride has none.
pub fn frame(sim: &mut Sim, me: usize, spots: &[Spot], hands: &Controls) -> Option<Did> {
    frame_among(sim, me, spots, &[], hands)
}

/// [`frame`] with `riding` saying which seats are in the ride ([`Markers::others`]): a seat not in
/// it is never a pick, so the selection steps past it (P94). A seat past the end of `riding` is in.
pub fn frame_among(sim: &mut Sim, me: usize, spots: &[Spot], riding: &[bool], _hands: &Controls) -> Option<Did> {
    if sim.plane.is_some() {
        return None;
    }
    sim.markers.up(Vehicle::Bike);
    let fired = fired(sim.input.pad(0), sim.table());
    let clear = clear_fired(sim.input.pad(0), sim.table());
    let m = &mut sim.markers;
    let (mut did, pick) = select(m, fired, me, spots.len(), riding);
    let [_, _, up, down] = fired;
    if pick == Pick::Spawn {
        return spawn(m, did, up, clear, || match sim.home.bike(me) {
            Some(start) => {
                sim.rider.teleport_to(Spot::still(start.at, start.forward, start.up));
                true
            }
            None => false,
        });
    }
    if down {
        did = Some(match pick {
            Pick::Slot(s) if sim.rider.state.wreck.is_none() && sim.rider.crash.is_none() => {
                m.slots[s] = Some(Box::new(Mark::Bike(sim.rider.ride.clone())));
                Did::Placed(s)
            }
            // The + (P139): a slot more, holding the bike, and the selection on it where the + was.
            Pick::More if sim.rider.state.wreck.is_none() && sim.rider.crash.is_none() => {
                m.slots.push(Some(Box::new(Mark::Bike(sim.rider.ride.clone()))));
                Did::Placed(m.slots.len() - 1)
            }
            _ => Did::Refused(pick),
        });
    }
    if up {
        did = Some(match pick {
            Pick::Slot(s) => match m.slots[s].as_deref() {
                Some(Mark::Bike(ride)) => {
                    sim.rider.teleport(ride.clone());
                    Did::Teleported(pick)
                }
                _ => Did::Refused(pick),
            },
            Pick::Player(p) => match spots.get(p) {
                Some(spot) => {
                    sim.rider.teleport_to(spot.clone());
                    Did::Teleported(pick)
                }
                None => Did::Refused(pick),
            },
            Pick::More => Did::Refused(pick),
            Pick::Spawn => unreachable!("the spawn answered above"),
        });
    }
    did
}

/// The d-pad on the spawn (P135), either machine's: Up rides home (`home`, which says whether the
/// seat has a start to ride to), Down's [`HOLD_MS`] does nothing, and `clear`, Down crossing
/// [`CLEAR_MS`], empties every slot on every machine. `did` is Left and Right's step onto it.
fn spawn(m: &mut Markers, did: Option<Did>, up: bool, clear: bool, home: impl FnOnce() -> bool) -> Option<Did> {
    if clear {
        m.clear();
        return Some(Did::Cleared);
    }
    if up {
        return Some(if home() { Did::Teleported(Pick::Spawn) } else { Did::Refused(Pick::Spawn) });
    }
    did
}

/// Left and Right's step, for the player in seat `me` of `seats` with `riding` saying who is in the
/// ride (a seat past its end is in): what it did, if it fired, and what the selection is on after it.
fn select(m: &mut Markers, [left, right, ..]: [bool; 4], me: usize, seats: usize, riding: &[bool]) -> (Option<Did>, Pick) {
    let seats = seats.max(1);
    let riding: Vec<bool> = (0..seats).map(|s| riding.get(s).copied().unwrap_or(true)).collect();
    let places = 1 + m.slots.len() + m.more() as usize + Markers::others(me, seats, &riding).len();
    let mut did = None;
    if left != right {
        m.step(if left { -1 } else { 1 }, places);
        did = Some(Did::Stepped(m.pick_among(me, &riding)));
    }
    (did, m.pick_among(me, &riding))
}

/// **One tick of a player's markers in the plane** (P107), after the plane's step: [`frame_among`]'s
/// d-pad on the plane's own set, `flight` the plane the player flies and `pad` the pad it was flown
/// on. The plane has no tricks, so every press is the markers' (and the shell's plane does not read
/// the d-pad: `vehicle::Plane::step`); its pad is read through the shipped table, as the plane's is
/// on any profile.
///
/// - **Down** keeps the whole flight in the selected slot ([`Mark::Plane`]), unless the plane is
///   wrecked — as a rider off the bike places nothing;
/// - **Up** on a slot puts the plane back into the flight it kept, in the air where it was, at the
///   speed and attitude and throttle it had ([`Flight::put_back`]): out of whatever wreck it is in,
///   and the tick after it the tick after the placement flown again;
/// - **Up** on a player answers [`Did::Teleported`] and leaves the plane where it is: putting it
///   where the player is reads the ground and the plane's wheels, which is the garage's
///   (`vehicle::arrive`, P141) — beside a flying plane flying on as it does ([`Flight::fly_as`]),
///   over a moving rider at their velocity ([`Flight::launch`]), and landed on the ground by a
///   rider at rest ([`Spot::at_rest`]) as the switch onto the plane is.
///
/// The spawn ([`Pick::Spawn`], P135) is the plane's bay ([`Home::plane`] of `home`, P132's): Up stands
/// the plane there at rest, unwrecked and its throttle shut ([`Flight::reset`], on `acos`), as an
/// online seat starts in it; Down held [`CLEAR_MS`] there clears every machine's markers, as on the
/// bike.
#[allow(clippy::too_many_arguments)]
pub fn fly(
    markers: &mut Markers,
    flight: &mut Flight,
    pad: &crate::input::Pad,
    me: usize,
    spots: &[Spot],
    riding: &[bool],
    home: &Home,
    acos: &crate::air::AcosTable,
) -> Option<Did> {
    markers.up(Vehicle::Plane);
    let fired = fired(pad, &crate::bindings::Table::SHIPPED);
    let clear = clear_fired(pad, &crate::bindings::Table::SHIPPED);
    let (mut did, pick) = select(markers, fired, me, spots.len(), riding);
    let [_, _, up, down] = fired;
    if pick == Pick::Spawn {
        return spawn(markers, did, up, clear, || match home.plane(me) {
            Some((at, facing)) => {
                flight.reset(at, facing, acos);
                true
            }
            None => false,
        });
    }
    if down {
        did = Some(match pick {
            Pick::Slot(s) if flight.crash.reason == 0 => {
                markers.slots[s] = Some(Box::new(Mark::Plane(flight.clone())));
                Did::Placed(s)
            }
            Pick::More if flight.crash.reason == 0 => {
                markers.slots.push(Some(Box::new(Mark::Plane(flight.clone()))));
                Did::Placed(markers.slots.len() - 1)
            }
            _ => Did::Refused(pick),
        });
    }
    if up {
        did = Some(match pick {
            Pick::Slot(s) => match markers.slots[s].as_deref() {
                Some(Mark::Plane(kept)) => {
                    flight.put_back(kept);
                    Did::Teleported(pick)
                }
                _ => Did::Refused(pick),
            },
            Pick::Player(p) if p < spots.len() => Did::Teleported(pick),
            Pick::Player(_) | Pick::More => Did::Refused(pick),
            Pick::Spawn => unreachable!("the spawn answered above"),
        });
    }
    did
}

/// **One tick of a player's markers in a car** (P402), after the car's step: [`frame_among`]'s
/// d-pad on the car's own set ([`Vehicle::of_car`] of `kind`), `car` the car the player drives,
/// `pad` the pad it was driven on and `table` the table it was read through (the ride's, as the
/// car's own controls are). The shell steps the car without the d-pad while markers are on, so every
/// press is the markers', as on the bike.
///
/// - **Down** keeps the whole car in the selected slot ([`Mark::Car`]), unless it is wrecked — as a
///   rider off the bike places nothing;
/// - **Up** on a slot puts the car back as it was kept, at the speed and attitude it had; the shell
///   then puts its collision object where the car now is;
/// - **Up** on a player answers [`Did::Teleported`] and leaves the car where it is: standing it on
///   the ground by the player is the shell's, which has the ground;
/// - on the spawn, **Up** asks `home` to stand the car at its start (it answers whether there is
///   one), and Down held [`CLEAR_MS`] clears every machine's markers, as on the bike.
#[allow(clippy::too_many_arguments)]
pub fn drive(
    markers: &mut Markers,
    kind: crate::car::Kind,
    car: &mut crate::car::Machine,
    pad: &crate::input::Pad,
    table: &crate::bindings::Table,
    me: usize,
    spots: &[Spot],
    riding: &[bool],
    home: impl FnOnce(&mut crate::car::Machine) -> bool,
) -> Option<Did> {
    markers.up(Vehicle::of_car(kind));
    let fired = fired(pad, table);
    let clear = clear_fired(pad, table);
    let (mut did, pick) = select(markers, fired, me, spots.len(), riding);
    let [_, _, up, down] = fired;
    if pick == Pick::Spawn {
        return spawn(markers, did, up, clear, || home(car));
    }
    if down {
        did = Some(match pick {
            Pick::Slot(s) if !car.wrecked => {
                markers.slots[s] = Some(Box::new(Mark::Car(kind, car.clone())));
                Did::Placed(s)
            }
            Pick::More if !car.wrecked => {
                markers.slots.push(Some(Box::new(Mark::Car(kind, car.clone()))));
                Did::Placed(markers.slots.len() - 1)
            }
            _ => Did::Refused(pick),
        });
    }
    if up {
        did = Some(match pick {
            Pick::Slot(s) => match markers.slots[s].as_deref() {
                Some(Mark::Car(k, kept)) if *k == kind => {
                    *car = kept.clone();
                    Did::Teleported(pick)
                }
                _ => Did::Refused(pick),
            },
            Pick::Player(p) if p < spots.len() => Did::Teleported(pick),
            Pick::Player(_) | Pick::More => Did::Refused(pick),
            Pick::Spawn => unreachable!("the spawn answered above"),
        });
    }
    did
}

/// **One tick of a player's markers on MX vs. ATV's quad** (F103a), after its step: [`drive`]'s
/// d-pad on the quad's own set ([`Vehicle::Quad`]), `quad` the quad the player rides. Down keeps
/// the whole quad ([`Mark::Quad`]) unless it is down (wrecked); Up on a slot puts it back as it was
/// kept; Up on a player or the spawn as [`drive`] does, `home` standing the quad at its start.
#[allow(clippy::too_many_arguments)]
pub fn ride_quad(
    markers: &mut Markers,
    quad: &mut crate::quad::Ride,
    pad: &crate::input::Pad,
    table: &crate::bindings::Table,
    me: usize,
    spots: &[Spot],
    riding: &[bool],
    home: impl FnOnce(&mut crate::quad::Ride) -> bool,
) -> Option<Did> {
    let kept = Kept {
        down: |q: &crate::quad::Ride| q.down(),
        keep: |q: &crate::quad::Ride| Mark::Quad(Box::new(q.clone())),
        put: |m: &Mark, q: &mut crate::quad::Ride| match m {
            Mark::Quad(kept) => {
                *q = (**kept).clone();
                true
            }
            _ => false,
        },
    };
    drive_kept(markers, Vehicle::Quad, quad, kept, pad, table, me, spots, riding, home)
}

/// **One tick of a player's markers in MX vs. ATV's car** (F103a), after its step: [`drive`]'s
/// d-pad on the car's own set ([`Vehicle::MxvatvCar`]), `car` the car the player drives, `machine`
/// which of the five it is. Down keeps the whole car ([`Mark::MxvatvCar`]) unless it is down
/// (wrecked); Up on a slot puts it back as it was kept, refused on another machine's marker; Up on a
/// player or the spawn as [`drive`] does, `home` standing the car at its start.
#[allow(clippy::too_many_arguments)]
pub fn drive_mxvatv(
    markers: &mut Markers,
    machine: crate::car::MxvatvMachine,
    car: &mut crate::atv_car::Ride,
    pad: &crate::input::Pad,
    table: &crate::bindings::Table,
    me: usize,
    spots: &[Spot],
    riding: &[bool],
    home: impl FnOnce(&mut crate::atv_car::Ride) -> bool,
) -> Option<Did> {
    let kept = Kept {
        down: |r: &crate::atv_car::Ride| r.down(),
        keep: move |r: &crate::atv_car::Ride| Mark::MxvatvCar(machine, Box::new(r.clone())),
        put: move |m: &Mark, r: &mut crate::atv_car::Ride| match m {
            Mark::MxvatvCar(k, kept) if *k == machine => {
                *r = (**kept).clone();
                true
            }
            _ => false,
        },
    };
    drive_kept(markers, Vehicle::MxvatvCar, car, kept, pad, table, me, spots, riding, home)
}

/// **One tick of a player's markers in the Kiowa helicopter** (F107), after its step: [`drive`]'s
/// d-pad on the helicopter's own set ([`Vehicle::Kiowa`]), `heli` the helicopter the player flies
/// as [`Heli`] keeps it. The shell flies it without the four directions while the markers are on, so
/// every press is the markers'. Down keeps the whole helicopter ([`Mark::Heli`]) unless it is
/// wrecked or thrown ([`Heli::down`]); Up on a slot puts the kept one into `heli`, for the shell to
/// stand where it was kept (its wreckage and the disc's ray probe are the shell's); Up on a player
/// or the spawn as [`drive`] does, `home` standing the helicopter at its start.
#[allow(clippy::too_many_arguments)]
pub fn fly_kiowa(
    markers: &mut Markers,
    heli: &mut Heli,
    pad: &crate::input::Pad,
    table: &crate::bindings::Table,
    me: usize,
    spots: &[Spot],
    riding: &[bool],
    home: impl FnOnce(&mut Heli) -> bool,
) -> Option<Did> {
    let kept = Kept {
        down: |h: &Heli| h.down(),
        keep: |h: &Heli| Mark::Heli(Box::new(h.clone())),
        put: |m: &Mark, h: &mut Heli| match m {
            Mark::Heli(kept) => {
                *h = (**kept).clone();
                true
            }
            _ => false,
        },
    };
    drive_kept(markers, Vehicle::Kiowa, heli, kept, pad, table, me, spots, riding, home)
}

/// How [`drive_kept`] reads and writes one machine `T`: whether it is down (Down places nothing),
/// it as a marker, and it put back from a marker (answering whether the marker is one it takes).
struct Kept<D, K, P> {
    down: D,
    keep: K,
    put: P,
}

/// [`drive`]'s d-pad for a machine kept whole as a [`Mark`] (F103a), on set `on`.
#[allow(clippy::too_many_arguments)]
fn drive_kept<T, D, K, P>(
    markers: &mut Markers,
    on: Vehicle,
    machine: &mut T,
    kept: Kept<D, K, P>,
    pad: &crate::input::Pad,
    table: &crate::bindings::Table,
    me: usize,
    spots: &[Spot],
    riding: &[bool],
    home: impl FnOnce(&mut T) -> bool,
) -> Option<Did>
where
    D: Fn(&T) -> bool,
    K: Fn(&T) -> Mark,
    P: Fn(&Mark, &mut T) -> bool,
{
    markers.up(on);
    let fired = fired(pad, table);
    let clear = clear_fired(pad, table);
    let (mut did, pick) = select(markers, fired, me, spots.len(), riding);
    let [_, _, up, down] = fired;
    if pick == Pick::Spawn {
        return spawn(markers, did, up, clear, || home(machine));
    }
    let wrecked = (kept.down)(machine);
    if down {
        did = Some(match pick {
            Pick::Slot(s) if !wrecked => {
                markers.slots[s] = Some(Box::new((kept.keep)(machine)));
                Did::Placed(s)
            }
            Pick::More if !wrecked => {
                markers.slots.push(Some(Box::new((kept.keep)(machine))));
                Did::Placed(markers.slots.len() - 1)
            }
            _ => Did::Refused(pick),
        });
    }
    if up {
        did = Some(match pick {
            Pick::Slot(s) => match markers.slots[s].as_deref() {
                Some(m) if (kept.put)(m, machine) => Did::Teleported(pick),
                _ => Did::Refused(pick),
            },
            Pick::Player(p) if p < spots.len() => Did::Teleported(pick),
            Pick::Player(_) | Pick::More => Did::Refused(pick),
            Pick::Spawn => unreachable!("the spawn answered above"),
        });
    }
    did
}

impl State for Mark {
    /// A bike's marker walks as its ride, under the name P88's slots gave it, so a bike's markers
    /// hash as they did before a plane could have any.
    fn walk(&self, w: &mut Walk<'_>) {
        match self {
            Mark::Bike(ride) => ride.walk(w),
            Mark::Plane(f) => f.walk(w),
            // A car walks as one blob of its codec, as the Sim's driven car does (S249).
            Mark::Car(kind, m) => {
                w.u8("car", Vehicle::of_car(*kind).byte());
                w.blob("machine", &crate::snapshot::machine_bytes(m));
            }
            // The quad and MX vs. ATV's car likewise (F103a), each one blob of its codec.
            Mark::Quad(q) => w.blob("quad", &crate::snapshot::quad_ride_bytes(q)),
            Mark::MxvatvCar(machine, r) => {
                w.blob("machine", &crate::snapshot::mxvatv_machine_bytes(*machine));
                w.blob("car", &crate::snapshot::mxvatv_car_bytes(r));
            }
            // The helicopter likewise (F107), one blob of its codec.
            Mark::Heli(h) => w.blob("heli", &crate::snapshot::heli_bytes(h)),
        }
    }
}

impl State for Markers {
    fn walk(&self, w: &mut Walk<'_>) {
        w.u8("at", self.at);
        walk_slots(w, &self.slots);
        // P107's: only once a machine but the bike has had markers, so a bike's alone walk as before.
        if self.on != Vehicle::Bike || !self.away.is_empty() {
            w.u8("on", self.on.byte());
            for set in &self.away {
                w.group(AWAY_NAMES[set.on.byte() as usize], |w| {
                    w.u8("at", set.at);
                    walk_slots(w, &set.slots);
                });
            }
        }
    }
}

/// The first five slots under P88's names, so a set of five walks as it did before there could be
/// more; the slots the + added (P139) after them as a list, its length first.
fn walk_slots(w: &mut Walk<'_>, slots: &[Option<Box<Mark>>]) {
    for (i, slot) in slots.iter().take(SLOTS).enumerate() {
        w.group(SLOT_NAMES[i], |w| SlotWalk(slot).walk(w));
    }
    if slots.len() > SLOTS {
        let more: Vec<SlotWalk<'_>> = slots[SLOTS..].iter().map(SlotWalk).collect();
        w.list("more", &more);
    }
}

/// One slot as the hash walks it: whether it is set, then its machine.
struct SlotWalk<'a>(&'a Option<Box<Mark>>);

impl State for SlotWalk<'_> {
    fn walk(&self, w: &mut Walk<'_>) {
        w.bool("set", self.0.is_some());
        match self.0.as_deref() {
            Some(Mark::Bike(ride)) => w.field("ride", ride),
            Some(Mark::Plane(f)) => w.field("plane", f),
            Some(mark @ Mark::Car(..)) => w.field("car", mark),
            Some(mark @ Mark::Quad(_)) => w.field("quad", mark),
            Some(mark @ Mark::MxvatvCar(..)) => w.field("mxvatv_car", mark),
            Some(mark @ Mark::Heli(_)) => w.field("kiowa", mark),
            None => {}
        }
    }
}

const AWAY_NAMES: [&str; Vehicle::ALL.len()] = ["away_bike", "away_plane", "away_monster_truck", "away_buggy", "away_baja", "away_quad", "away_mxvatv_car", "away_kiowa"];

const SLOT_NAMES: [&str; SLOTS] = ["slot0", "slot1", "slot2", "slot3", "slot4"];

// ---------------------------------------------------------------------------------------------------
// Saved between sessions (P99).
// ---------------------------------------------------------------------------------------------------

/// What a saved-markers file begins with.
const FILE_MAGIC: [u8; 8] = *b"OMXmarks";

/// The saved-markers file's format. Bump it when the file changes shape; a file of another version
/// is dropped ([`Markers::from_file`] says why), never read as this one. A change to the machine's own
/// codec is caught too: the slots are [`crate::snapshot::encode_slots`]'s (a plane's
/// [`crate::snapshot::encode_flights`]'s), which carry the snapshot's format and must read back to
/// the last byte. Version 2 (P107) names the machine after the name; P99's version 1, which has no
/// machine, is still read, as the bike's. Version 3 (P139) counts the slots, five or more; the
/// five-slot files of 1 and 2 are still read.
pub const FILE_VERSION: u32 = 3;

/// What a bundle of saved-markers files begins with ([`Markers::to_files`]).
const BUNDLE_MAGIC: [u8; 8] = *b"OMXmarkS";

impl Markers {
    /// Every slot emptied (P99, the pause's Clear Markers) on every machine and back to five (P139),
    /// the selections left on what they were on where it is still there ([`clear_set`]).
    pub fn clear(&mut self) {
        clear_set(&mut self.slots, &mut self.at);
        for set in &mut self.away {
            clear_set(&mut set.slots, &mut set.at);
        }
        self.away.retain(|s| !s.fresh());
    }

    /// The bike's slots as a file ([`Markers::set_file`]).
    pub fn to_file(&self, bike: &str) -> Vec<u8> {
        self.set_file(Vehicle::Bike, bike)
    }

    /// `on`'s slots as a file, for keeping between sessions: [`FILE_MAGIC`], [`FILE_VERSION`], the
    /// machine they were placed on by name (`name`, the `.phy`'s — a marker is the whole machine, and
    /// another bike's is no use to this one) and kind, then the slots. The selection is not kept: a
    /// ride starts on the first slot.
    pub fn set_file(&self, on: Vehicle, name: &str) -> Vec<u8> {
        let mut out = Vec::with_capacity(8 * 1024);
        out.extend_from_slice(&FILE_MAGIC);
        out.extend_from_slice(&FILE_VERSION.to_le_bytes());
        out.extend_from_slice(&(name.len() as u32).to_le_bytes());
        out.extend_from_slice(name.as_bytes());
        out.push(on.byte());
        let empty = vec![None; SLOTS];
        let slots = self.slots_of(on).unwrap_or(&empty);
        match on {
            Vehicle::Bike => {
                let rides: Vec<_> = slots.iter().map(|m| m.as_deref().and_then(Mark::ride).map(|r| Box::new(r.clone()))).collect();
                out.extend_from_slice(&crate::snapshot::encode_slots(&rides));
            }
            Vehicle::Plane => {
                let flights: Vec<_> = slots.iter().map(|m| m.as_deref().and_then(Mark::flight).map(|f| Box::new(f.clone()))).collect();
                out.extend_from_slice(&crate::snapshot::encode_flights(&flights));
            }
            Vehicle::MonsterTruck | Vehicle::Buggy | Vehicle::Baja => {
                let cars: Vec<_> = slots.iter().map(|m| m.as_deref().and_then(Mark::car).map(|c| Box::new(c.clone()))).collect();
                out.extend_from_slice(&crate::snapshot::encode_cars(&cars));
            }
            Vehicle::Quad => {
                let quads: Vec<_> = slots.iter().map(|m| m.as_deref().and_then(Mark::quad).map(|q| Box::new(q.clone()))).collect();
                out.extend_from_slice(&crate::snapshot::encode_quads(&quads));
            }
            Vehicle::MxvatvCar => {
                let cars: Vec<_> = slots.iter().map(|m| m.as_deref().and_then(Mark::mxvatv_car).map(|(k, r)| (k, Box::new(r.clone())))).collect();
                out.extend_from_slice(&crate::snapshot::encode_mxvatv_cars(&cars));
            }
            Vehicle::Kiowa => {
                let helis: Vec<_> = slots.iter().map(|m| m.as_deref().and_then(Mark::heli).map(|h| Box::new(h.clone()))).collect();
                out.extend_from_slice(&crate::snapshot::encode_helis(&helis));
            }
        }
        out
    }

    /// [`Markers::set_file`]'s bytes back, on the first slot, if they are this format's and `name`'s
    /// (P99's of a bike); an error saying why not otherwise, for the caller to drop the file on. The
    /// set is its machine's, whichever is up.
    pub fn from_file(bytes: &[u8], name: &str) -> Result<Markers, String> {
        let (named, markers) = Markers::read_file(bytes)?;
        if named != name {
            return Err(format!("markers of the {named}, not the {name}"));
        }
        Ok(markers)
    }

    /// [`Markers::set_file`]'s bytes back whatever machine they name, and its name: a tape's
    /// ([`crate::replay::PadTape::markers`]), which rides the machines it was made on. A bundle
    /// ([`Markers::to_files`]) reads too, every machine's set in it, under the first file's name.
    pub fn read_file(bytes: &[u8]) -> Result<(String, Markers), String> {
        if bytes.starts_with(&BUNDLE_MAGIC) {
            let mut markers = Markers::default();
            let mut first = None;
            for file in bundle(bytes)? {
                let (named, set) = Markers::read_file(file)?;
                first.get_or_insert(named);
                markers.join(set);
            }
            return Ok((first.unwrap_or_default(), markers));
        }
        let head = FILE_MAGIC.len() + 8;
        if bytes.len() < head || bytes[..FILE_MAGIC.len()] != FILE_MAGIC {
            return Err("not a markers file".into());
        }
        let word = |at: usize| u32::from_le_bytes(bytes[at..at + 4].try_into().expect("four bytes"));
        let version = word(FILE_MAGIC.len());
        if !(1..=FILE_VERSION).contains(&version) {
            return Err(format!("markers format {version}, this build reads {FILE_VERSION}"));
        }
        let n = word(FILE_MAGIC.len() + 4) as usize;
        let mut end = head.checked_add(n).filter(|&e| e <= bytes.len()).ok_or("the markers file ends early")?;
        let named = String::from_utf8(bytes[head..end].to_vec()).map_err(|_| "the markers file's machine is not text")?;
        let on = if version == 1 {
            Vehicle::Bike
        } else {
            let b = *bytes.get(end).ok_or("the markers file ends early")?;
            end += 1;
            Vehicle::of_byte(b).ok_or_else(|| format!("markers of a machine {b} this build has not"))?
        };
        // Before version 3 a file is five slots, uncounted.
        let five = version < 3;
        let slots: Vec<Option<Box<Mark>>> = match on {
            Vehicle::Bike => crate::snapshot::decode_slots_of(&bytes[end..], five)?.into_iter().map(|r| r.map(|r| Box::new(Mark::Bike(*r)))).collect(),
            Vehicle::Plane => crate::snapshot::decode_flights_of(&bytes[end..], five)?.into_iter().map(|f| f.map(|f| Box::new(Mark::Plane(*f)))).collect(),
            Vehicle::MonsterTruck | Vehicle::Buggy | Vehicle::Baja => {
                let kind = on.car().expect("a car's set");
                crate::snapshot::decode_cars_of(&bytes[end..])?.into_iter().map(|c| c.map(|c| Box::new(Mark::Car(kind, *c)))).collect()
            }
            Vehicle::Quad => crate::snapshot::decode_quads_of(&bytes[end..])?.into_iter().map(|q| q.map(|q| Box::new(Mark::Quad(q)))).collect(),
            Vehicle::MxvatvCar => {
                crate::snapshot::decode_mxvatv_cars_of(&bytes[end..])?.into_iter().map(|c| c.map(|(k, r)| Box::new(Mark::MxvatvCar(k, r)))).collect()
            }
            Vehicle::Kiowa => crate::snapshot::decode_helis_of(&bytes[end..])?.into_iter().map(|h| h.map(|h| Box::new(Mark::Heli(h)))).collect(),
        };
        check_count(slots.len())?;
        let mut markers = Markers::default();
        markers.put(Set { on, slots, at: 0 });
        Ok((named, markers))
    }

    /// Every machine's slots in one (P107), for a tape and an online pick: `names` names each
    /// machine's file ([`Markers::set_file`]). Only the machines with a marker go in; with only the
    /// first's (or none), it is that machine's file alone, so a ride of bike markers only carries the
    /// bytes it did before a plane could have any. [`Markers::read_file`] reads either.
    pub fn to_files(&self, names: &[(Vehicle, &str)]) -> Vec<u8> {
        let with: Vec<&(Vehicle, &str)> = names.iter().filter(|(v, _)| self.any_on(*v)).collect();
        match (with.as_slice(), names.first()) {
            ([], Some(&(v, n))) => self.set_file(v, n),
            ([(v, n)], Some(first)) if *v == first.0 => self.set_file(*v, n),
            _ => {
                let mut out = BUNDLE_MAGIC.to_vec();
                out.extend_from_slice(&(with.len() as u32).to_le_bytes());
                for (v, n) in with {
                    let file = self.set_file(*v, n);
                    out.extend_from_slice(&(file.len() as u32).to_le_bytes());
                    out.extend_from_slice(&file);
                }
                out
            }
        }
    }

    /// [`Markers::to_files`]'s bytes back, every machine's file checked against its name in `names`
    /// ([`Markers::from_file`]).
    pub fn from_files(bytes: &[u8], names: &[(Vehicle, &str)]) -> Result<Markers, String> {
        let files = if bytes.starts_with(&BUNDLE_MAGIC) { bundle(bytes)? } else { vec![bytes] };
        let mut markers = Markers::default();
        for file in files {
            let (named, set) = Markers::read_file(file)?;
            let on = Vehicle::ALL.into_iter().find(|&v| set.any_on(v)).unwrap_or_default();
            match names.iter().find(|(v, _)| *v == on) {
                Some((_, n)) if *n == named => markers.join(set),
                Some((_, n)) => return Err(format!("markers of the {named}, not the {n}")),
                None => return Err(format!("markers of the {named}, which this ride has not")),
            }
        }
        Ok(markers)
    }

    /// `other`'s sets put in as their machines' ([`Markers::put`]), the ones it has no marker on left
    /// alone.
    pub fn join(&mut self, other: Markers) {
        let Markers { slots, at, on, away } = other;
        for set in std::iter::once(Set { on, slots, at }).chain(away) {
            if !set.fresh() {
                self.put(set);
            }
        }
    }
}

/// Whether a set of `n` slots is one a session can make: [`SLOTS`] to [`MAX_SLOTS`].
pub fn check_count(n: usize) -> Result<(), String> {
    if (SLOTS..=MAX_SLOTS).contains(&n) { Ok(()) } else { Err(format!("a marker set of {n} slots")) }
}

/// A bundle's files, all of them or an error.
fn bundle(bytes: &[u8]) -> Result<Vec<&[u8]>, String> {
    let short = || "the markers bundle ends early".to_string();
    let word = |at: usize| bytes.get(at..at + 4).map(|b| u32::from_le_bytes(b.try_into().expect("four bytes")) as usize);
    let n = word(BUNDLE_MAGIC.len()).ok_or_else(short)?;
    if n > Vehicle::ALL.len() {
        return Err(format!("a markers bundle of {n} files"));
    }
    let mut at = BUNDLE_MAGIC.len() + 4;
    let mut files = Vec::with_capacity(n);
    for _ in 0..n {
        let len = word(at).ok_or_else(short)?;
        let file = bytes.get(at + 4..at + 4 + len).ok_or_else(short)?;
        files.push(file);
        at += 4 + len;
    }
    if at != bytes.len() {
        return Err(format!("{} bytes left over after the markers bundle", bytes.len() - at));
    }
    Ok(files)
}

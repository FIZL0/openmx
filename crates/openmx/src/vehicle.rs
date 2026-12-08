//! Which machine the player is on: the bike, or the freeride's biplane (P19).
//!
//! A freeride world carries more machines than the one the rider starts on. The track's own
//! `machine.txt` parks them — on free06 a biplane, `[Biplane1]`, standing on the dirt well away from
//! the start line — and the original lets the rider take one over in two ways: a prompt when the
//! rider stops within 30 ft of a driverless one ("Would you like to switch to the Biplane?",
//! `STR_SWITCH_BIPLANE`), and the pause menu's "Switch To Machine". Both answer through the one swap
//! routine (R8's reading, `research/oracle.txt`'s `machine_swap`), which hides the bike where it was
//! left and resets the plane to where `machine.txt` parked it.
//!
//! The port's switch is not that swap (P102, the user's, 2026-10-21): [`Garage::switch`] names the
//! machine wanted and **spawns it on the player** — a plane taken from the bike stands landed where
//! the bike was, on its wheels on the ground at rest, nose along the bike's heading; a bike taken
//! from the plane is stood upright on the ground under it, at rest, along the plane's heading. The
//! machine left goes: it is not stepped, not drawn ([`Garage::plane_shown`]) and, as nothing in the
//! port collides with a machine, not collided with. A plane nobody has taken yet still stands in its
//! bay. The original has no such switch.
//!
//! The shell's key and the pause are the menu's path: the switch with no 30 ft and no 40 mph gate,
//! which belong to the prompt.
//!
//! # The bays and the prompt (P103)
//!
//! The lot's machines stand at their bays as markers: drawn see-through ([`BAY_ALPHA`]), colliding
//! with nothing, and there whether or not their player has taken their own copy out — the switch
//! spawns the player's copy on them, so the bay stays where it can be come back to. Riding up to
//! one, slowly and upright, offers it with the original's own pop-up ([`offer`], [`offer_text`];
//! drawn by `overlay.rs`), and its button, Circle, is the switch. A setting turns the bays off, and
//! with them the pop-up; the pause's switch stays.
//!
//! # The plane's flight
//!
//! [`Plane`] carries the plane's own simulation, [`game_sim::flight::Flight`] built off the disc's
//! `biplane.phy`, and [`Garage::step`] runs one frame of it every tick the plane has the controller,
//! on the seat's pad through I6's mapping ([`flight::pad`]) and over the same `world` the bike asks
//! (P31). The plane touches that world only through its three wheels: the collision search its body's
//! contacts would come from is S45/S46/S48's, so over a track it flies over the heightfield alone and
//! passes through anything standing on it. A plane built without its file (`Plane::parked` alone, as
//! the unit tests below do) has no flight and stands where it was parked.
//!
//! The plane is not [`Sim::plane`]: the shell's `Sim` is the bike's ride, which a plane session never
//! steps, so its tick count stays where the switch found it.
//!
//! # One of each per player (P87)
//!
//! The original parks two of every machine on a freeride track, one for each of its two players
//! (`[Biplane1]`, `[Biplane2]`, the same for the helicopter, the buggy, the monster truck and the
//! baja), and its second player's wears the disc's alternate livery. The port's rides have as many
//! players as join, so a [`Lot`] parks one of each machine per player: the file's spots first, then
//! beside them ([`park`]), the liveries alternating ([`livery`]). Copy `n` is player `n`'s, which is
//! what keeps two players off one machine: the swap only ever takes the player's own.
//!
//! This file is std and `game_sim` only, for the same reason `pad.rs` is: the ride test compiles it
//! in by path, because a binary crate has nothing a test can `use`.

use game_sim::Sim;
use game_sim::biplane_anim;
use game_sim::flight::{self, Flight};
use game_sim::phy::Ini;
use game_sim::ride::Controls;
use game_sim::rider;
use game_sim::markers::{self, Did, Pick, Spot};
use game_sim::world::World;
use ps2_float::{F, Vf};

/// The two machines the shell can put the player on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// The motocross bike: the ride, the rider and everything the shell did before P19.
    Bike,
    /// The freeride's biplane: the original's machine kind 1.
    Biplane,
    /// The cars (S149e): the dune buggy, the monster truck and the baja truck, kinds 3, 4 and 5
    /// ([`CarRide`]).
    Buggy,
    Monster,
    Baja,
    /// The Kiowa helicopter (P216), the original's machine kind 2 ([`KiowaRide`]).
    Kiowa,
    /// MX vs. ATV's quad off a machine pack (MD37d, [`AtvRide`]): an addition, there only when the
    /// Garage's Quad row picks one.
    Atv,
    /// One of MX vs. ATV's five cars off a car pack (MD39c, [`MxvatvCarRide`]): an addition, there
    /// only when `--mxvatv-car` (settings' `mxvatv_car`) picks one.
    MxvatvCar,
}

impl Kind {
    /// `--vehicle`'s word for it.
    pub fn parse(word: &str) -> Result<Kind, String> {
        match word.to_ascii_lowercase().as_str() {
            "bike" => Ok(Kind::Bike),
            "biplane" | "plane" => Ok(Kind::Biplane),
            "buggy" => Ok(Kind::Buggy),
            "monster" | "truck" | "monstertruck" => Ok(Kind::Monster),
            "baja" => Ok(Kind::Baja),
            "helicopter" | "kiowa" | "heli" => Ok(Kind::Kiowa),
            "atv" | "quad" => Ok(Kind::Atv),
            "mxvatv_car" => Ok(Kind::MxvatvCar),
            _ => Err(format!("--vehicle: {word:?} is not a vehicle; it is bike, biplane, helicopter, buggy, monster, baja, atv or mxvatv_car")),
        }
    }

    /// What the shell and its overlay call it.
    pub fn name(self) -> &'static str {
        match self {
            Kind::Bike => "bike",
            Kind::Biplane => "biplane",
            Kind::Buggy => "buggy",
            Kind::Monster => "monster",
            Kind::Baja => "baja",
            Kind::Kiowa => "helicopter",
            Kind::Atv => "atv",
            Kind::MxvatvCar => "mxvatv_car",
        }
    }

    /// The machine a swap goes to from this one: the bike and the plane each other's, a car or the
    /// helicopter the bike.
    pub fn other(self) -> Kind {
        match self {
            Kind::Bike => Kind::Biplane,
            Kind::Biplane | Kind::Buggy | Kind::Monster | Kind::Baja | Kind::Kiowa | Kind::Atv | Kind::MxvatvCar => Kind::Bike,
        }
    }

    /// The car it is, for a car.
    pub fn car(self) -> Option<Machine> {
        match self {
            Kind::Buggy => Some(Machine::Buggy),
            Kind::Monster => Some(Machine::Monster),
            Kind::Baja => Some(Machine::Baja),
            Kind::Bike | Kind::Biplane | Kind::Kiowa | Kind::Atv | Kind::MxvatvCar => None,
        }
    }
}

/// Where a track's `machine.txt` parks a machine: its `Position` and its `Direction`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spawn {
    pub at: Vf,
    pub facing: Vf,
}

impl Spawn {
    /// Player `player`'s biplane out of a track's `machine.txt`: the section the original's machine
    /// placement reads when that player's vehicle kind is 1, `[Biplane<n>]` with `n` counting from
    /// one. `None` for a track whose file has no such section — of the freeride tracks, free06, 07,
    /// 09, 10 and 11 have one (R8).
    ///
    /// Its `SetGroundHeight` is [`ground_heights`]'s, which the plane's first step reads ([`Plane::step`]).
    pub fn biplane(machine_txt: &[u8], player: usize) -> Option<Spawn> {
        Spawn::machine(machine_txt, Machine::Biplane, player)
    }

    /// Copy `copy` of `machine` out of a track's `machine.txt`: the section the original's machine
    /// placement reads for a player whose vehicle kind is that machine's, its section word and the
    /// player counting from one (`[Helicopter2]`, `[Monster1]`). `None` where the file stops.
    pub fn machine(machine_txt: &[u8], machine: Machine, copy: usize) -> Option<Spawn> {
        Spawn::section(&Ini::parse_bytes(machine_txt), &format!("{}{}", machine.section(), copy + 1))
    }

    fn section(ini: &Ini, name: &str) -> Option<Spawn> {
        if !ini.names().iter().any(|n| n.eq_ignore_ascii_case(name)) {
            return None;
        }
        let s = ini.section(name);
        s.text("Position")?;
        let at = s.vector("Position", Vf::default());
        let facing = s.vector("Direction", Vf::new(0.0, 0.0, 1.0, 0.0));
        Some(Spawn {
            at: Vf::new(at.x(), at.y(), at.z(), 1.0),
            facing: Vf::new(facing.x(), facing.y(), facing.z(), 0.0),
        })
    }
}

/// Every machine the disc carries besides the bike: `machine.res` has a directory for each (model,
/// collision, `.phy`), and the vehicle factory builds them by the original's kind number, 1 to 5
/// (R8, `research/oracle.txt`'s `vehicle_factory`). Every freeride track's `machine.txt` (free06, 07,
/// 09, 10 and 11) parks two of each, `[<section>1]` and `[<section>2]`, one per player of the
/// original's two. Every one is ported ([`Machine::kind`]); the port parks each car only on its own
/// track ([`Machine::home`], S245).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Machine {
    /// Kind 1, MXBiplane: `biplane\`.
    Biplane,
    /// Kind 2, the Kiowa helicopter: `helicopter\`, `kiowa.phy`.
    Helicopter,
    /// Kind 3, the dune buggy: `buggy\`.
    Buggy,
    /// Kind 4, MXMonsterTruck: `monstertruck\`, sections `[Monster<n>]`.
    Monster,
    /// Kind 5, the baja truck: `baja\`.
    Baja,
}

impl Machine {
    /// In the original's kind order.
    pub const ALL: [Machine; 5] = [Machine::Biplane, Machine::Helicopter, Machine::Buggy, Machine::Monster, Machine::Baja];

    /// The original's kind number: the vehicle factory's switch and the event's per-player kind.
    #[allow(dead_code)] // the disc test's, until a second machine is ported
    pub fn number(self) -> u32 {
        match self {
            Machine::Biplane => 1,
            Machine::Helicopter => 2,
            Machine::Buggy => 3,
            Machine::Monster => 4,
            Machine::Baja => 5,
        }
    }

    /// The word the placement's sections start with, and the `Type` the file gives them.
    pub fn section(self) -> &'static str {
        match self {
            Machine::Biplane => "Biplane",
            Machine::Helicopter => "Helicopter",
            Machine::Buggy => "Buggy",
            Machine::Monster => "Monster",
            Machine::Baja => "Baja",
        }
    }

    /// Its directory in `machine.res`.
    #[allow(dead_code)] // the disc test's, until a second machine is ported
    pub fn dir(self) -> &'static str {
        match self {
            Machine::Biplane => "biplane",
            Machine::Helicopter => "helicopter",
            Machine::Buggy => "buggy",
            Machine::Monster => "monstertruck",
            Machine::Baja => "baja",
        }
    }

    /// Its four models, `<dir>\anim\<name>.psg`, in the factory's skin order: the livery, the
    /// alternate livery, and the split-screen texture sets of the same two (`_ss`, whose textures are
    /// the first two's with `_ss` on the name).
    pub fn models(self) -> [&'static str; 4] {
        match self {
            Machine::Biplane => ["biplane", "biplane2", "biplane_ss", "biplane2_ss"],
            Machine::Helicopter => ["kiowa", "kiowa2", "kiowa_ss", "kiowa2_ss"],
            Machine::Buggy => ["buggy", "buggy2", "buggy_ss", "buggy2_ss"],
            Machine::Monster => ["monstertruck", "monstertruck2", "monstertruck_ss", "monstertruck2_ss"],
            Machine::Baja => ["baja", "baja2", "baja_ss", "baja2_ss"],
        }
    }

    /// The model its physics is built from, in livery `livery`, on a ride of `players` (B106): the
    /// livery's own with one player, its split-screen twin (`_ss`) with two or more. The original's
    /// machine placement hands the factory skin 0 or 1 when the session event's player count is 1,
    /// and 2 or 3 otherwise, and the factory builds the machine, physics and all, off that skin's
    /// model. Only the monster truck's twin differs much: its bounds are 0.022 ft shorter in half y
    /// and z, which moves its inertia and its bounds' centre (R69). What is drawn stays the
    /// livery's own model ([`crate::car_draw`]).
    pub fn physics_model(self, livery: usize, players: usize) -> &'static str {
        let split = if players > 1 { LIVERIES } else { 0 };
        self.models()[livery % LIVERIES + split]
    }

    /// The shell's machine for it, where the port has one: what the bays draw and offer. Every
    /// machine since S245, the cars too.
    pub fn kind(self) -> Option<Kind> {
        match self {
            Machine::Biplane => Some(Kind::Biplane),
            Machine::Helicopter => Some(Kind::Kiowa),
            Machine::Buggy | Machine::Monster | Machine::Baja => self.car_kind(),
        }
    }

    /// The one track the port parks a car on (S245): the monster truck on free09, the baja on
    /// free07, the buggy on free11, the tracks whose RAM images hold that car parked (S149a's
    /// captures). Every freeride track's `machine.txt` parks two of each car, but the port stands a
    /// car only on its own, so each freeride has one car to ride up to. `None` for the plane and the
    /// helicopter, which stand wherever the file parks them.
    pub fn home(self) -> Option<&'static str> {
        match self {
            Machine::Monster => Some("free09"),
            Machine::Baja => Some("free07"),
            Machine::Buggy => Some("free11"),
            Machine::Biplane | Machine::Helicopter => None,
        }
    }

    /// Whether the port parks this machine by a `machine.txt` named `file` (a member name,
    /// `tracks\free09\machine.txt`): the plane and the helicopter by any, a car by its own track's
    /// alone ([`Machine::home`]).
    pub fn parks_by(self, file: &str) -> bool {
        match self.home() {
            None => true,
            Some(track) => file.to_ascii_lowercase().replace('/', "\\").split('\\').any(|part| part == track),
        }
    }

    /// The shell's machine for a car (S149e).
    pub fn car_kind(self) -> Option<Kind> {
        match self {
            Machine::Buggy => Some(Kind::Buggy),
            Machine::Monster => Some(Kind::Monster),
            Machine::Baja => Some(Kind::Baja),
            Machine::Biplane | Machine::Helicopter => None,
        }
    }

    /// The car's own physics in `game_sim`, for a car.
    pub fn car_physics(self) -> Option<game_sim::car::Kind> {
        match self {
            Machine::Buggy => Some(game_sim::car::Kind::Buggy),
            Machine::Monster => Some(game_sim::car::Kind::MonsterTruck),
            Machine::Baja => Some(game_sim::car::Kind::Baja),
            Machine::Biplane | Machine::Helicopter => None,
        }
    }

    /// How far apart the port parks the copies it adds past the file's ([`park`]), feet: more than
    /// the machine is across, so no two stand in each other. The port's own numbers, from the
    /// models' size and the file's own pairs (its trucks stand 18 ft apart, its planes 25 to 60).
    pub fn spacing(self) -> f32 {
        match self {
            Machine::Biplane => 40.0,
            Machine::Helicopter => 50.0,
            Machine::Buggy | Machine::Baja => 18.0,
            Machine::Monster => 22.0,
        }
    }
}

impl Machine {
    /// The word a machine pack's `mod.json` gives its kind (`skins[].machine`, `fliers.<kind>`), and a
    /// seat's flier pick names it by (P315): the fliers', as openmx-mods' importers write it. `None` for
    /// the cars, which no pack brings yet.
    pub fn pack_word(self) -> Option<&'static str> {
        match self {
            Machine::Biplane => Some("biplane"),
            Machine::Helicopter => Some("kiowa"),
            Machine::Buggy | Machine::Monster | Machine::Baja => None,
        }
    }
}

/// **A flier off a machine pack in the ride** (MD80e, P315): the skin a seat picked of one flier kind
/// (the Garage's Fliers tab) in a pack the mods folder has, every file of it named by the pack's
/// `mod.json` and none by this code: its `.phy` (`fliers.<kind>.phy`), read as SLUS-21104 reads it for
/// the skin's model ([`game_sim::phy::Plane::read_mxvatv`], [`game_sim::kiowa::Phy::read_mxvatv`]) and
/// flown on its steps ([`Flight::new_mxvatv`], [`game_sim::kiowa::Kiowa::tick_mxvatv`]), the skin's
/// collision pair and its model. MX Unleashed's own skins are not this: they are the disc's.
pub struct PackFlier {
    /// The pack's `mod.json` id.
    pub id: String,
    /// The pack's files, by their disc paths.
    pub files: game_render::disc::Res,
    /// The `.phy` of the kind, as the manifest names it.
    pub phy: String,
    /// The skin's model name (`biplane3`), what the seat's copy is drawn in, and the other skin of
    /// the same model, which a second seat that picked the same skin wears instead ([`tell_apart`]).
    pub skin: String,
    pub second: String,
    /// 1 or 2: the `.phy`'s `ModelOne` or `ModelTwo` figures.
    pub model_number: u32,
    /// The skin's model, its hull (`…F.col`, what the world meets) and its ray probe (`…M.col`).
    pub psg: String,
    pub hull: String,
    pub rays: String,
    /// The kind's own follow-camera file (`Cam/FC_BiplaneDefault.pb`) and particle list
    /// (`Part/biplaneparticles.dat`), as the manifest names them (MD108): empty where it names none.
    pub cameras: String,
    pub particles: String,
    /// The pack's folder, which its sounds are read out of with its `mod.json` (MD108).
    pub folder: std::path::PathBuf,
}

impl PackFlier {
    /// The pack's member at `name`, a manifest's path (`/` or `\` between folders).
    pub fn read(&self, name: &str) -> Option<Vec<u8>> {
        self.files.read(&name.replace('/', "\\")).ok()
    }

    /// Whether the skin is model one, MX Unleashed's machine: what both `.phy` readers key by.
    pub fn model_one(&self) -> bool {
        self.model_number == 1
    }

    pub fn hull(&self) -> Option<Vec<u8>> {
        self.read(&self.hull)
    }

    pub fn rays(&self) -> Option<Vec<u8>> {
        self.read(&self.rays)
    }

    pub fn psg(&self) -> Option<Vec<u8>> {
        self.read(&self.psg)
    }

    pub fn phy_bytes(&self) -> Option<Vec<u8>> {
        self.read(&self.phy)
    }

    /// The plane's SLUS-21104 collision record off the pack (MD110a1, [`mxvatv_record`]): its `.phy`,
    /// the skin's model and its ray probe. `None` where the pack lacks one of them or one does not
    /// read (said on stderr).
    pub fn mxvatv_record(&self) -> Option<flight::MxvatvRecord> {
        mxvatv_record(&self.phy_bytes()?, &self.psg()?, &self.rays()?).map_err(|e| eprintln!("{}: {}: {e}", self.id, self.skin)).ok()
    }

    /// The kind's own follow-camera file's bytes (MD108), `None` where the pack has none.
    pub fn camera_bytes(&self) -> Option<Vec<u8>> {
        Some(&self.cameras).filter(|c| !c.is_empty()).and_then(|c| self.read(c))
    }
}

/// One seat's fliers (P315, P315b), its garage's picks: each kind off its pack ([`PackFlier`]), or
/// MX Unleashed's, the disc's, in the livery picked. A ride has one a seat (P315h), each flying and
/// drawn in its own ([`flier_slot`]); a seat that joins past those the ride built flies the picks of
/// the seat whose livery it wears.
#[derive(Default)]
pub struct Fliers {
    pub plane: Option<PackFlier>,
    pub kiowa: Option<PackFlier>,
    /// The disc's livery the seat's copy wears where the kind is MX Unleashed's, the plane's then the
    /// helicopter's: 0, or 1 for its second livery.
    pub original: [usize; 2],
}

impl Fliers {
    /// The seat's flier of `machine` off a pack, `None` where it is MX Unleashed's.
    pub fn pack(&self, machine: Machine) -> Option<&PackFlier> {
        match machine {
            Machine::Helicopter => self.kiowa.as_ref(),
            _ => self.plane.as_ref(),
        }
    }

    /// The disc livery the seat's `machine` is drawn in, where it is MX Unleashed's.
    pub fn original_of(&self, machine: Machine) -> usize {
        match machine {
            Machine::Helicopter => self.original[1],
            _ => self.original[0],
        }
    }

    /// The model the seat's `machine` is drawn in: its pack skin's, else the disc's in its livery
    /// (`models`, [`Machine::models`]' order).
    pub fn model<'a>(&'a self, machine: Machine, models: &[&'a str]) -> &'a str {
        match self.pack(machine) {
            Some(f) => &f.skin,
            None => models[self.original_of(machine) % models.len()],
        }
    }
}

/// Every seat's fliers told apart (P315b), `seats` in seat order, two by two (P315h): a seat of the
/// alternate livery ([`livery`]: the second, the fourth, …) that picked the very skin of a kind the
/// seat before it did wears the other — a pack's the other skin of the same model
/// ([`PackFlier::second`], so it flies the same figures), the disc's its other livery — as the
/// original parks its second player's machine in the alternate livery. A pack with one skin of the
/// model leaves both alike. The third seat keeps the skin it picked, as copy 3 wears the first
/// livery; the original has no third player.
pub fn tell_apart(seats: &mut [Fliers]) {
    for pair in seats.chunks_exact_mut(LIVERIES) {
        let [first, seat] = pair else { continue };
        for k in 0..2 {
            let (mine, theirs) = match k {
                0 => (seat.plane.as_mut(), first.plane.as_ref()),
                _ => (seat.kiowa.as_mut(), first.kiowa.as_ref()),
            };
            match (mine, theirs) {
                (Some(m), Some(t)) if m.id == t.id && m.skin == t.skin => std::mem::swap(&mut m.skin, &mut m.second),
                (None, None) if seat.original[k] == first.original[k] => seat.original[k] = (seat.original[k] + 1) % LIVERIES,
                _ => {}
            }
        }
    }
}

/// The plane's flight off MX vs. ATV's `biplane.phy` bytes (MD80e): read for model one or two, with
/// `modify` on the plane it shares with MX Unleashed's (the Game Modifiers, P272), flown on
/// SLUS-21104's steps.
pub fn mxvatv_flight(phy: &[u8], model_one: bool, modify: impl FnOnce(&mut game_sim::phy::Plane)) -> Flight {
    let mut plane = game_sim::phy::Plane::read_mxvatv_bytes(phy, model_one);
    modify(&mut plane.plane);
    Flight::new_mxvatv(&plane)
}

/// **SLUS-21104's plane record off a pack's files** (MD110a1, [`flight::MxvatvRecord::read`], which
/// MD110a proved against biplane3's image): the `.phy`, the skin's `.psg` and its `…M.col`.
pub fn mxvatv_record(phy: &[u8], psg: &[u8], rays: &[u8]) -> Result<flight::MxvatvRecord, String> {
    flight::MxvatvRecord::read(phy, psg, rays, &game_sim::camera::CurveTable::build())
}

/// Whether a plane flown over `world` takes SLUS-21104's record (MD110a1): only where the world is
/// SLUS-21104's terrain ([`World::mxvatv_terrain`]). The record's pass then stands in for MX
/// Unleashed's search and resolution, and it asks nothing but that terrain, so over any other world
/// a plane with it would meet neither the ground nor the track's meshes.
pub fn takes_mxvatv_record(world: &dyn World) -> bool {
    world.mxvatv_terrain().is_some()
}

/// `flight` with `record` where the world it flies is SLUS-21104's terrain (`on_mxvatv_ground`,
/// [`takes_mxvatv_record`]), so its hull strikes that ground; as it was otherwise.
pub fn with_mxvatv_record_on(flight: Flight, record: Option<&flight::MxvatvRecord>, on_mxvatv_ground: bool) -> Flight {
    match record.filter(|_| on_mxvatv_ground) {
        Some(r) => flight.with_mxvatv_record(r.clone()),
        None => flight,
    }
}

/// How many liveries the disc has of each machine: the factory's skins 0 and 1. Its 2 and 3 are the
/// same two in split-screen textures, which the port does not draw; a split-screen car's physics
/// is built off them ([`Machine::physics_model`], B106).
pub const LIVERIES: usize = 2;

/// The livery copy `copy` of a machine wears, as an index into [`Machine::models`]. The original
/// parks its second player's machine in skin 1, the alternate (`biplane2`, `kiowa2`, …), and its
/// first in skin 0 (the event's own pick, 0 by default); the port's copies past two cycle the two.
pub fn livery(copy: usize) -> usize {
    copy % LIVERIES
}

/// Which of a ride's per-seat fliers seat `copy` flies and wears (P315h), `built` of them: its own,
/// or for a seat past those (one who joined after the load) the one of the seat whose livery it
/// wears ([`livery`]). The plane's and helicopter's files, models, lift and stock files are kept one
/// a seat in this order ([`Fliers`], [`Lot::lift`], [`Lot::kiowa`], [`Plane::flier`]).
pub fn flier_slot(copy: usize, built: usize) -> usize {
    if copy < built { copy } else { livery(copy) }
}

/// Seat `copy`'s entry of a per-seat flier list ([`flier_slot`]), the first where neither it nor
/// its livery's is there.
pub fn own_flier<T>(list: &[T], copy: usize) -> Option<&T> {
    list.get(flier_slot(copy, list.len())).or(list.first())
}

/// One parked machine: which, which copy of it (and so whose: copy `n` is player `n`'s), where it
/// stands, and the livery it wears.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bay {
    pub machine: Machine,
    pub copy: usize,
    pub spawn: Spawn,
    pub livery: usize,
    /// Whether the spot is the file's own, rather than one the port found beside it.
    pub original: bool,
}

/// The original's spots for `machine` on a track: `[<section>1]`, `[<section>2]`, … for as many as
/// the file has.
pub fn spots(machine_txt: &[u8], machine: Machine) -> Vec<Spawn> {
    let ini = Ini::parse_bytes(machine_txt);
    (0..).map_while(|i| Spawn::section(&ini, &format!("{}{}", machine.section(), i + 1))).collect()
}

/// Whether the original's placement puts each of `machine`'s spots on a track onto the ground, in
/// [`spots`]' order: the section's `SetGroundHeight`, on unless the file says otherwise (S205). On,
/// the spot's height is the ground's under it; off, the file's height is kept, and only the ground's
/// normal there is taken. Every freeride track's `machine.txt` leaves it out.
pub fn ground_heights(machine_txt: &[u8], machine: Machine) -> Vec<bool> {
    let ini = Ini::parse_bytes(machine_txt);
    (0..spots(machine_txt, machine).len())
        .map(|i| ini.section(&format!("{}{}", machine.section(), i + 1)).flag("SetGroundHeight", true))
        .collect()
}

/// `players` copies of `machine`, one a player: the first as many as the file has stand where it
/// parks them, exactly, and the rest beside those in turn — copy `k` beside the file's spot
/// `k % spots`, stepped sideways (across its `Direction`) one [`Machine::spacing`] at a time, right
/// then left, to the first place at least that far from every copy already parked. The height keeps
/// the file spot's clearance over the ground, which `ground` gives (feet, the dirt's height at a
/// point). There is no cap: a ride of any size parks one each. A copy's place depends only on the
/// copies before it, so a ride that grows keeps every machine where it was.
///
/// The original has no copies past two and the nearby rule is the port's; a track whose file parks
/// none of the machine gets none.
#[allow(dead_code)] // the rule the docs name; the lot parks through `Lot::around` since MD24
pub fn park(machine_txt: &[u8], machine: Machine, players: usize, ground: &mut dyn FnMut(Vf) -> f32) -> Vec<Bay> {
    park_around(&spots(machine_txt, machine), machine, players, ground)
}

/// [`park`]'s rule over spots given as `file`: the first as many copies as there are spots stand on
/// them, and the rest beside them.
fn park_around(file: &[Spawn], machine: Machine, players: usize, ground: &mut dyn FnMut(Vf) -> f32) -> Vec<Bay> {
    let mut bays: Vec<Bay> = Vec::with_capacity(players);
    if file.is_empty() {
        return bays;
    }
    let gap = machine.spacing();
    for copy in 0..players {
        let livery = livery(copy);
        if let Some(&spawn) = file.get(copy) {
            bays.push(Bay { machine, copy, spawn, livery, original: true });
            continue;
        }
        let base = file[copy % file.len()];
        let (fx, fz) = (base.facing.x(), base.facing.z());
        let len = fx.hypot(fz);
        // Across the nose, flat; a spot facing straight up or down steps along x.
        let (rx, rz) = if len > 1e-6 { (-fz / len, fx / len) } else { (1.0, 0.0) };
        let clear = base.at.y() - ground(base.at);
        // A step's own distance comes out a hair either side of `gap`, so a spot one step away counts.
        let free = |x: f32, z: f32, bays: &[Bay]| bays.iter().all(|b| (b.spawn.at.x() - x).hypot(b.spawn.at.z() - z) >= gap - 0.01);
        let (x, z) = (1..)
            .flat_map(|step: i32| [step, -step])
            .map(|step| (base.at.x() + rx * gap * step as f32, base.at.z() + rz * gap * step as f32))
            .find(|&(x, z)| free(x, z, &bays))
            .expect("an unbounded row always has a free place");
        let y = ground(Vf::new(x, base.at.y(), z, 1.0)) + clear;
        let spawn = Spawn { at: Vf::new(x, y, z, 1.0), facing: base.facing };
        bays.push(Bay { machine, copy, spawn, livery, original: false });
    }
    bays
}

/// Where each of `players` copies of `machine` starts on a map whose `machine.txt` parks none of it
/// (P113: a race track, a free track without the section, a mod map): the ride's start line `start`
/// taken as if it were the file's one spot — copy 0 on it, where the first player starts, and the
/// rest beside it one [`Machine::spacing`] apart, as [`park`] stands the copies past the file's — each
/// with its origin `rest` feet over the ground there ([`Plane::rest_height`]: on its wheels), nose
/// along the start's heading flattened. Nothing is parked or drawn there: these are only where a
/// player who starts the ride on the machine (`--vehicle`, the setup's pick, an online seat's) is
/// put, since a switch mid-ride spawns it on the player wherever they are. The port's own spots.
pub fn start_spots(start: Spawn, machine: Machine, players: usize, rest: f32, ground: &mut dyn FnMut(Vf) -> f32) -> Vec<Spawn> {
    let facing = level(start.facing).unwrap_or(Vf::new(0.0, 0.0, 1.0, 0.0));
    let base = Spawn { at: Vf::new(start.at.x(), ground(start.at) + rest, start.at.z(), 1.0), facing };
    park_around(&[base], machine, players, ground).into_iter().map(|b| b.spawn).collect()
}

/// A home tile's `machine.txt` spots in a world (MD24), one list a machine in [`Machine::ALL`]'s
/// order. The file's coordinates are its own track's, and a world neither starts where that track
/// does nor puts the tile at the origin, so its spots are moved as one: by the step that stands
/// `[Biplane1]` one [`Machine::spacing`] to the right of the world's spawn `start` (across its
/// heading flattened, as [`park`] steps a copy), every other spot keeping its place beside it. Each
/// keeps the clearance it had over its own ground, which in the world is the home tile's ground at
/// the spot moved by the tile's offset `home` (`x`, `z`); `ground` is the world's. A home tile whose
/// ground does not reach the file's place (a mod tile smaller than the track the file is for, MD55)
/// has no clearance to keep there, and the spot stands `rest` feet over the world's ground instead
/// ([`Plane::rest_height`]: on its wheels). A file with no plane is moved by the first spot it does
/// have. The port's own placement: the original has no worlds.
pub fn world_spots(machine_txt: &[u8], home: [f32; 2], start: Spawn, rest: f32, ground: &mut dyn FnMut(Vf) -> f32) -> Vec<Vec<Spawn>> {
    let file: Vec<Vec<Spawn>> = Machine::ALL.iter().map(|&m| spots(machine_txt, m)).collect();
    let Some(anchor) = file.iter().find_map(|s| s.first().copied()) else {
        return file;
    };
    let facing = level(start.facing).unwrap_or(Vf::new(0.0, 0.0, 1.0, 0.0));
    let gap = Machine::Biplane.spacing();
    let (x, z) = (start.at.x() - facing.z() * gap, start.at.z() + facing.x() * gap);
    let (dx, dz) = (x - anchor.at.x(), z - anchor.at.z());
    file.into_iter()
        .map(|s| {
            s.into_iter()
                .map(|spot| {
                    let under = ground(Vf::new(spot.at.x() + home[0], spot.at.y(), spot.at.z() + home[1], 1.0));
                    let clear = if under > NO_GROUND { spot.at.y() - under } else { rest };
                    let (x, z) = (spot.at.x() + dx, spot.at.z() + dz);
                    let y = ground(Vf::new(x, spot.at.y(), z, 1.0)) + clear;
                    Spawn { at: Vf::new(x, y, z, 1.0), facing: spot.facing }
                })
                .collect()
        })
        .collect()
}

/// `file`'s spots, one list a machine in [`Machine::ALL`]'s order ([`spots`], [`world_spots`]), with
/// those of a machine the port does not park by the `machine.txt` named `name` emptied
/// ([`Machine::parks_by`]): a car's away from its own track (S245).
pub fn parked_by(name: &str, file: Vec<Vec<Spawn>>) -> Vec<Vec<Spawn>> {
    file.into_iter().zip(Machine::ALL).map(|(s, m)| if m.parks_by(name) { s } else { Vec::new() }).collect()
}

/// A world's lot with each car parked at its own track's tile (S266): `file` is the home tile's
/// spots ([`world_spots`] then [`parked_by`]), and `tiles` each tile's `machine.txt`, by its member
/// name, with the tile's offset (`x`, `z`). A car whose home track ([`Machine::home`]) is a tile here
/// is parked by that tile's file, its spots moved by the tile's offset alone: the tile keeps its own
/// heights in the world, so each spot keeps its own and stands where it stands on the track. A car
/// with no tile of its own keeps `file`'s list (empty, unless the home tile is its track). The
/// port's own placement: the original has no worlds.
pub fn tile_cars(file: Vec<Vec<Spawn>>, tiles: &[(&str, &[u8], [f32; 2])]) -> Vec<Vec<Spawn>> {
    file.into_iter()
        .zip(Machine::ALL)
        .map(|(s, m)| {
            let Some(&(_, txt, at)) = m.home().and_then(|_| tiles.iter().find(|(name, ..)| m.parks_by(name))) else {
                return s;
            };
            spots(txt, m).into_iter().map(|spot| Spawn { at: Vf::new(spot.at.x() + at[0], spot.at.y(), spot.at.z() + at[1], 1.0), facing: spot.facing }).collect()
        })
        .collect()
}

/// Every machine a ride parks, one of each per player, sized to the player count as players join and
/// leave.
#[derive(Clone, Debug, Default)]
pub struct Lot {
    /// The spots each machine of [`Machine::ALL`] is parked around, in that order: the file's own
    /// ([`spots`]), or the same moved into a world ([`world_spots`]).
    file: Vec<Vec<Spawn>>,
    pub bays: Vec<Bay>,
    /// How far over the ground the original stands its plane's body when it spawns it on a file
    /// spot ([`flight::spawn_lift`] off the disc's model, S164), which every plane [`Lot::plane`]
    /// stands in such a bay carries ([`Plane::lift`]); `None` without the model. One a seat
    /// ([`own_flier`]), as each seat's plane is its own skin's model (P315b, P315h).
    pub lift: Vec<Option<F>>,
    /// The file's planes' `SetGroundHeight`s, in copy order ([`ground_heights`]); a copy past them is
    /// put on the ground.
    pub ground_heights: Vec<bool>,
    /// Every car the disc has in each of its liveries, built once off `machine.res` ([`car_kit`]),
    /// which each player's garage takes its cars from ([`Lot::cars_for`]). Empty without the files.
    pub cars: Vec<CarRide>,
    /// The helicopter as the disc builds it (P216), off `machine.res`'s `kiowa.phy`, which each
    /// player's garage takes a copy of ([`Lot::heli_for`]): one a seat, its picked skin's (a pack's,
    /// P315b, P315h; [`Lot::kiowa_of`]). Empty without the file.
    pub kiowa: Vec<KiowaRide>,
    /// Every online seat's cars (S249), seat `i`'s [`Lot::cars_for`] of the lot parked for the most
    /// seats a ride has, as the online biplane bays are: the same on every machine off the same disc.
    /// What an online seat's car is taken from and stepped with ([`switch_lane_among`],
    /// [`drive_lane`]). Empty offline and without the files.
    pub online_cars: Vec<Vec<CarRide>>,
    /// The models the helicopter is drawn in, one a seat: its pick, a pack's (MD80e) or the disc's
    /// in the livery picked (P315, P315b, P315h).
    pub mxvatv_kiowa: Vec<String>,
    /// The machines the original parks on the ride, by player slot ([`in_play`], P378), moved as
    /// the lot's are; what each seat's [`InPlay`] is settled from.
    pub in_play: Vec<(usize, Machine, Spawn)>,
    /// Each of [`Lot::in_play`]'s `SetGroundHeight` (F80, [`in_play_ground_heights`]): where a flier
    /// is stored ([`flier_spot`]).
    pub in_play_ground: Vec<bool>,
}

impl Lot {
    /// A track's lot for `players`: [`park`] for every machine in [`Machine::ALL`].
    pub fn new(machine_txt: &[u8], players: usize, ground: &mut dyn FnMut(Vf) -> f32) -> Lot {
        let mut lot = Lot::around(Machine::ALL.iter().map(|&m| spots(machine_txt, m)).collect(), players, ground);
        lot.ground_heights = ground_heights(machine_txt, Machine::Biplane);
        lot
    }

    /// [`Lot::new`] over spots already found, one list a machine in [`Machine::ALL`]'s order: a
    /// world's ([`world_spots`]).
    pub fn around(file: Vec<Vec<Spawn>>, players: usize, ground: &mut dyn FnMut(Vf) -> f32) -> Lot {
        let mut lot = Lot { file, bays: Vec::new(), lift: Vec::new(), ground_heights: Vec::new(), cars: Vec::new(), kiowa: Vec::new(), online_cars: Vec::new(), mxvatv_kiowa: Vec::new(), in_play: Vec::new(), in_play_ground: Vec::new() };
        lot.resize(players, ground);
        lot
    }

    /// Re-park for a new player count: a player joining adds one of each machine, beside the rest,
    /// and the last one leaving takes theirs away. Every copy that stays keeps its place.
    pub fn resize(&mut self, players: usize, ground: &mut dyn FnMut(Vf) -> f32) {
        let file = &self.file;
        self.bays = Machine::ALL
            .iter()
            .enumerate()
            .flat_map(|(i, &m)| park_around(file.get(i).map_or(&[][..], |s| &s[..]), m, players, ground))
            .collect();
    }

    /// The copies of `machine`, in copy order.
    pub fn of(&self, machine: Machine) -> impl Iterator<Item = &Bay> {
        self.bays.iter().filter(move |b| b.machine == machine)
    }

    /// Player `player`'s own copy of `machine`: the one they take and nobody else does.
    pub fn bay(&self, machine: Machine, player: usize) -> Option<&Bay> {
        self.of(machine).find(|b| b.copy == player)
    }

    /// Player `player`'s plane wherever the map is (P113): their own bay's ([`Lot::plane`]) where the
    /// track's `machine.txt` parks one for them, and otherwise a copy of the disc's plane standing at
    /// `start` (their [`start_spots`] spot), in their copy's livery, with no bay drawn anywhere. A
    /// missing section only means no parked copy: `None` only with no bay and no `flight` (a disc
    /// without `biplane.phy`), where there is nothing to fly.
    pub fn plane_anywhere(&self, player: usize, flight: Option<Flight>, start: Spawn) -> Option<Plane> {
        if self.bay(Machine::Biplane, player).is_some() {
            return self.plane(player, flight);
        }
        Some(Plane { flier: player, ..Plane::flying(start, flight?) })
    }

    /// Where the original stands the body of a plane in `bay` (B6), as [`Plane::ready`]'s first
    /// placement has it: on a file bay with the model's [`Lot::lift`], the body over the ground
    /// under the spot (or at the file's height, without `SetGroundHeight`) and its up the ground's
    /// normal there, `ground` answering a query from [`PROBE`] over the spot with the point and the
    /// normal. `None` for a spot the port found, without the model, or with no ground under it, where
    /// the model's origin stands on the spot.
    pub fn body_spot(&self, bay: &Bay, ground: &mut dyn FnMut(Vf) -> (Vf, Vf)) -> Option<(Vf, Vf)> {
        let lift = self.lift_of(bay.copy).filter(|_| bay.original)?;
        let at = bay.spawn.at;
        let (on, normal) = ground(Vf::new(at.x(), at.y() + PROBE, at.z(), 1.0));
        let y = if self.ground_heights.get(bay.copy).copied().unwrap_or(true) { on.y() } else { at.y() };
        (on.y() > NO_GROUND).then(|| (flight::bay_spot(Vf::new(at.x(), y, at.z(), 1.0), lift), normal))
    }

    /// Player `player`'s plane, standing in their bay: parked, or flying when `flight` is given.
    pub fn plane(&self, player: usize, flight: Option<Flight>) -> Option<Plane> {
        let bay = self.bay(Machine::Biplane, player)?;
        let mut plane = match flight {
            Some(f) => Plane::flying(bay.spawn, f),
            None => Plane::parked(bay.spawn),
        };
        plane.flier = bay.copy;
        plane.lift = self.lift_of(bay.copy).filter(|_| bay.original);
        plane.ground_height = self.ground_heights.get(bay.copy).copied().unwrap_or(true);
        Some(plane)
    }

    /// The lift of seat `copy`'s plane model ([`Lot::lift`], [`own_flier`]).
    pub fn lift_of(&self, copy: usize) -> Option<F> {
        own_flier(&self.lift, copy).copied().flatten()
    }
}

/// How near the rider has to be to a parked machine for the original's switch pop-up, feet: the
/// trigger's `< 30.0`, a straight-line distance in three dimensions (R8, P103).
pub const OFFER_RANGE: f32 = 30.0;

/// Above this the pop-up is not shown, feet a second: the prompt's 58.667, 40 mph (R8, P103).
pub const OFFER_TOP_SPEED: f32 = 58.667;

/// The alpha a machine standing in its bay is drawn at (P103): the put-back ghost's own starting
/// alpha ([`Ghost::START`]), held. The original draws its parked machines solid and they collide;
/// these are markers of the port's, see-through and colliding with nothing.
pub const BAY_ALPHA: f32 = Ghost::START.0;

/// The alpha a paused rider's machine and body are drawn at (P84): the put-back ghost's starting
/// alpha, held while their pause is open. A port's own state with nothing of the original's in it —
/// the original's pause stops the whole game — so the rider's own [`Ghost`] is left alone and the
/// fade a put-back runs is not started.
pub const PAUSED_ALPHA: f32 = Ghost::START.0;

/// What a seat's machine and rider are drawn at: the put-back ghost's alpha (1 when it is off), no
/// more than [`PAUSED_ALPHA`] while the seat is paused (P84).
pub fn shown_alpha(ghost: f32, paused: bool) -> f32 {
    if paused { ghost.min(PAUSED_ALPHA) } else { ghost }
}

/// The machine the original's switch pop-up offers a rider at `at` going `speed` (feet a second,
/// either way), `wrecked` or not, who is on `up` (P103): `freeride_near_machine`'s scan in
/// `research/oracle.txt`. Kind by kind in the original's order ([`Machine::ALL`]), the nearest bay
/// of that machine, any player's copy; the first kind whose nearest is closer than [`OFFER_RANGE`]
/// (and not on top of the rider, which the original's nearest-actor search skips) is offered. A
/// wrecked rider, or one faster than [`OFFER_TOP_SPEED`], is offered nothing.
///
/// Only the ported machines are looked at ([`Machine::kind`]), and never the one the rider is on.
/// The original also skips a machine its profile has not unlocked and one somebody is driving; the
/// port has no unlocks, and a bay's machine is a marker nobody drives (the switch spawns the
/// player's own copy on them, [`Garage::switch`]).
pub fn offer(bays: &[Bay], up: Kind, at: Vf, speed: f32, wrecked: bool) -> Option<Machine> {
    if wrecked || speed.abs() > OFFER_TOP_SPEED {
        return None;
    }
    let distance = |b: &Bay| {
        let (dx, dy, dz) = (b.spawn.at.x() - at.x(), b.spawn.at.y() - at.y(), b.spawn.at.z() - at.z());
        (dx * dx + dy * dy + dz * dz).sqrt()
    };
    Machine::ALL.into_iter().filter(|m| m.kind().is_some_and(|k| k != up)).find(|&m| {
        let nearest = bays.iter().filter(|b| b.machine == m).map(distance).filter(|&d| d > 1e-6).reduce(f32::min);
        nearest.is_some_and(|d| d < OFFER_RANGE)
    })
}

/// The pop-up's button, one a seat (P103): Circle answers it on the frame it goes down, and only
/// then, so a Circle held into range does not take the machine, and a press with nothing offered
/// does nothing.
#[derive(Clone, Copy, Debug, Default)]
pub struct Answer {
    was: bool,
}

impl Answer {
    /// This frame's Circle — `held` now, or `tapped` (down and up again) since the last frame — and
    /// what is offered: the machine to switch to, on a press while one is.
    pub fn take(&mut self, held: bool, tapped: bool, offered: Option<Machine>) -> Option<Kind> {
        let pressed = (held && !self.was) || tapped;
        self.was = held;
        offered.filter(|_| pressed).and_then(Machine::kind)
    }
}

/// The bays a ride shows (P103): every bay of a machine the port has ([`Machine::kind`]) while the
/// setting is `on`, and none when it is off — no ghost there, nothing on the radar, no pop-up.
pub fn bays_shown(lot: &Lot, on: bool) -> Vec<Bay> {
    match on {
        true => lot.bays.iter().filter(|b| b.machine.kind().is_some()).copied().collect(),
        false => Vec::new(),
    }
}

/// The plane a bay shows, standing exactly where it is parked in its copy's seat's flier (P315h):
/// what is drawn see-through there ([`BAY_ALPHA`]). It has no flight and is never stepped, so
/// nothing it could touch is ever asked.
pub fn bay_plane(bay: &Bay) -> Plane {
    Plane { flier: bay.copy, ..Plane::parked(bay.spawn) }
}

/// The original's pop-up for `machine`, as the disc's English UI text has it: `STR_SWITCH_BIPLANE`
/// and the rest (`appstart.res`'s `loc\l_ui_eng.bin`).
pub fn offer_text(machine: Machine) -> &'static str {
    match machine {
        Machine::Biplane => "Would you like to switch to the Biplane?",
        Machine::Helicopter => "Would you like to switch to the Helicopter?",
        Machine::Buggy => "Would you like to switch to the Dune Buggy?",
        Machine::Monster => "Would you like to switch to the Monster Truck?",
        Machine::Baja => "Would you like to switch to the Trophy Truck?",
    }
}

/// How far past the horizon the plane's up has to go before [`Plane::inverted`] changes its answer:
/// the sine of about 11 degrees of roll past knife edge. The port's own feel, not the original's,
/// which never asks (P50).
pub const INVERTED_MARGIN: f32 = 0.2;

/// The plane's elevator and aileron off the left stick read round (P89, the plane-relative scheme):
/// `pad` is what the original's input step made of the same pad ([`flight::pad`]), and the stick's
/// two fields of it are replaced unless the d-pad holds them.
///
/// The original reads each axis on its own: a dead zone of 0.3 on each (a square, so a stick 17
/// degrees off straight back has no roll at all), then each axis cubed. A round gate's corner is
/// 0.71 on each axis, which that reading leaves at 0.19 of the pull and 0.20 of the roll — a held
/// diagonal had a fifth of what either straight push has. Read round, the stick's distance from
/// centre goes through the same 0.3, the same segment and the same cube, and its direction is
/// stretched out to the square, so the gate's edge is full travel in every direction: a held corner
/// is the full pull and the full roll, a half tilt the same part of each in the stick's own
/// proportion, and straight along an axis it is the original's reading to within rounding.
///
/// The centre byte reads `-1/255` through the original's arithmetic, which the dead zone hides; the
/// stretch would not, so an axis one byte either side of the centre is centred.
pub fn round_stick(input: &game_sim::input::Pad, pad: game_sim::biplane::Pad) -> game_sim::biplane::Pad {
    round_stick_through(input, pad, &game_sim::input::AxisRange::PLAYER)
}

/// [`round_stick`] on a dead zone of the rider's own, `range` (I8's experimental one, or the
/// original's [`game_sim::input::AxisRange::PLAYER`]): the round zone is `range`'s width.
pub fn round_stick_through(input: &game_sim::input::Pad, mut pad: game_sim::biplane::Pad, range: &game_sim::input::AxisRange) -> game_sim::biplane::Pad {
    use game_sim::bindings::{Command, Table};
    use game_sim::input::{Axis, AxisRange, PlaneInput};
    let range = *range;
    let straight = AxisRange { dead_hi: F::ZERO, dead_lo: F::ZERO, ..range };
    let read = |axis: Axis| {
        let v = input.axis_through(axis, &straight);
        if v.abs() < ROUND_STICK_CENTRE { F::ZERO } else { v }
    };
    let (x, y) = (read(Axis::LeftX), read(Axis::LeftY));
    let r = (x * x + y * y).sqrt().min(range.hi);
    let (sx, sy) = if r <= range.dead_hi {
        (F::ZERO, F::ZERO)
    } else {
        let m = (r - range.dead_hi) * ((range.hi - range.centre) / (range.hi - range.dead_hi)) + range.centre;
        let k = m * (m * m) / x.abs().max(y.abs());
        (x * k, y * k)
    };
    // The d-pad's bank and climb still win over the stick, as in the input step: what the step
    // makes of a centred stick is the d-pad's alone.
    let dpad = PlaneInput::from_sticks((F::ZERO, F::ZERO), |c| Table::SHIPPED.value(input, Command(c as u8)));
    if dpad.aileron == F::ZERO {
        pad.aileron = -sx;
    }
    if dpad.elevator == F::ZERO {
        pad.elevator = -sy;
    }
    pad
}

/// A seat's hands off its poll (P129): with its Markers switch on, the d-pad out of the ride
/// ([`Controls::stick_alone`]) — it is the markers' — and the left stick alone steers, leans and names
/// a trick's direction; off, the poll as it is ([`Controls::through`]), the d-pad the original's.
pub fn hands(polled: Controls, markers: bool) -> Controls {
    if markers { polled.stick_alone() } else { polled }
}

/// A seat's hands with its Preload Axis (P367) handed in as Untamed's analogue preload
/// ([`Controls::with_preload`]), read off player 0's pad through the bike's stick range, on a bike
/// with Untamed's handling alone; any other bike, or `axis` `None`, leaves it unbound, as Untamed
/// ships it.
pub fn with_preload(controls: Controls, sim: &Sim, axis: Option<game_sim::input::Axis>) -> Controls {
    match axis {
        Some(_) if sim.phy.handling == game_sim::handling::Handling::Untamed && sim.plane.is_none() => {
            controls.with_preload(sim.input.pad(0), axis, &sim.phy.stick)
        }
        _ => controls,
    }
}

/// `pad` with its four d-pad directions let go (P107): what the shell's plane flies on, the d-pad
/// being the session markers' (`game_sim::markers::fly`). Everything else is the pad as it was.
pub fn without_dpad(pad: &game_sim::input::Pad) -> game_sim::input::Pad {
    use game_sim::input::{Control, ControlState};
    let mut pad = pad.clone();
    for c in [Control::Up, Control::Down, Control::Left, Control::Right] {
        pad.controls[c.index()] = ControlState::default();
    }
    pad
}

/// `pad` with whatever `table` binds the four marker directions to let go (P402): what a car drives
/// on while the markers are on, the car reading its directions through the ride's table (so a
/// profile that moved them off the d-pad has those controls let go instead). Everything else is the
/// pad as it was.
pub fn without_markers(pad: &game_sim::input::Pad, table: &game_sim::bindings::Table) -> game_sim::input::Pad {
    use game_sim::bindings::Command;
    let mut out = pad.clone();
    for c in [Command::UP, Command::DOWN, Command::LEFT, Command::RIGHT] {
        if let Some(control) = table.control(pad.index as usize, c) {
            out.controls[control.index()] = game_sim::input::ControlState::default();
        }
    }
    out
}

/// How far from 0 an axis read without a dead zone can be and still be the centre byte or its
/// neighbour (one byte is `2/255` of the travel): [`round_stick`].
const ROUND_STICK_CENTRE: f32 = 0.005;

/// What [`Plane::step`] scales the autopilot's `MaxPitchRate` by under the round stick (P108). The
/// file's 1.25 radians a second is less than full elevator pitches the biplane at speed, so the loop
/// reached it and took the elevator back off: banked 90 degrees at 121 ft/s, a held full pull turned
/// the plane 34 degrees in a second where full elevator turns it 75. At 2.5 times the loop asked for
/// more than full elevator reaches at any speed the plane flies, which the user found pulled a little
/// too hard (2026-10-22); 2.0 keeps most of that pull, and a partial pull still asks the loop for a
/// rate.
const ROUND_STICK_PITCH_RATE: f32 = 2.0;

/// The biplane: where it was parked, where it is, and the flight that moves it.
#[derive(Clone, Debug, PartialEq)]
pub struct Plane {
    /// Where it was last put down: its bay until it is taken, and from then where the switch spawned
    /// it, which is also where its reset chord and a wreck's recovery put it back.
    pub spawn: Spawn,
    /// Its bay in the lot: where `machine.txt` (or [`park`]) stands it before anybody takes it.
    pub bay: Spawn,
    /// Where the model's origin is now, which way its nose points, and its orientation.
    pub at: Vf,
    pub facing: Vf,
    pub quat: Vf,
    /// Its up, the orientation's second row: world up while it is parked.
    pub up: Vf,
    /// Its velocity, feet a second.
    pub vel: Vf,
    /// The plane's own simulation, when the disc's `biplane.phy` was there to build it.
    pub flight: Option<Flight>,
    /// The flight has been put back at the spawn since the last reset (which cannot place it itself:
    /// placing measures, and the measure's table is the `Sim`'s).
    pub placed: bool,
    /// The stick's elevator answers at every bank (P69, `pad::PlaneScheme::every_bank`): the
    /// plane-relative scheme lifts the original's knife-edge fade for each step by flying it as if the
    /// file's `MinElevator` were 1, which makes the fade exactly 1 at every roll. Off, the flight
    /// reads its file as the original does.
    pub every_bank: bool,
    /// The plane's stick is read round and its pitch loop never lets go (P89,
    /// `pad::PlaneScheme::round_stick`): [`round_stick`] in place of the original's square reading,
    /// and the autopilot's `AileronDeadZone` lifted for each step, so the elevator asks for a pitch
    /// rate whatever the aileron does — with the loop's coordinated-turn pull faded out as the
    /// aileron leaves the original's dead zone. Off, the flight reads the pad and its file as the
    /// original does.
    pub round_stick: bool,
    /// The plane reads the d-pad as the original's does (P129): its seat's Markers switch is off,
    /// so the d-pad is no marker's. Off — markers on, the default — it flies on [`without_dpad`].
    pub dpad: bool,
    /// The seat whose flier it is (P315h): the copy's own, an index into the ride's per-seat fliers
    /// ([`own_flier`]) — the drawn model, the lift and the files its flight is built off. Which skin
    /// that is (a pack's, or the disc's in a livery) is the seat's [`Fliers`]'.
    pub flier: usize,
    /// Its bay is one of `machine.txt`'s own spots, and this is the lift the original spawns its body
    /// at over the ground there ([`Lot::lift`], S164): while it is put back at the bay its flight
    /// stands where the original's does ([`flight::bay_spot`]), not with the model's origin on the
    /// spot.
    pub lift: Option<F>,
    /// Its bay's `SetGroundHeight` ([`ground_heights`]): with a [`Plane::lift`], whether the bay's
    /// spot is moved onto the ground or keeps the file's height (S205).
    pub ground_height: bool,
}

impl Plane {
    /// A plane standing where it was parked, with no flight in it.
    pub fn parked(spawn: Spawn) -> Plane {
        Plane {
            spawn,
            bay: spawn,
            at: spawn.at,
            facing: spawn.facing,
            quat: Vf::new(0.0, 0.0, 0.0, 1.0),
            up: Vf::new(0.0, 1.0, 0.0, 0.0),
            vel: Vf::new(0.0, 0.0, 0.0, 0.0),
            flight: None,
            placed: false,
            every_bank: false,
            round_stick: false,
            dpad: false,
            flier: 0,
            lift: None,
            ground_height: true,
        }
    }

    /// The plane with its flight: `flight` is [`Flight::new`] off the disc's file, which the next
    /// [`Plane::step`] stands at the spawn.
    pub fn flying(spawn: Spawn, mut flight: Flight) -> Plane {
        // The player's plane: the controls read the pad (an unflown one is the autopilot's alone).
        flight.attitude.flown = true;
        Plane { flight: Some(flight), ..Plane::parked(spawn) }
    }

    /// Stood at `spawn` as where it starts and stands (P113's [`start_spots`], once the ride's ground
    /// is there to measure them on), at rest; its flight is put there by its next step.
    pub fn stand_at(&mut self, spawn: Spawn) {
        (self.spawn, self.bay) = (spawn, spawn);
        self.reset();
    }

    /// The unwreck-and-reset: back to the spawn transform, at rest. The flight is put back by the
    /// next step ([`Flight::reset`]), which is the one with the `Sim`'s tables.
    pub fn reset(&mut self) {
        let (flight, every_bank, round_stick, dpad, flier, bay, lift) =
            (self.flight.take(), self.every_bank, self.round_stick, self.dpad, self.flier, self.bay, self.lift);
        *self = Plane { flight, every_bank, round_stick, dpad, flier, bay, lift, ..Plane::parked(self.spawn) };
    }

    /// How high its origin stands over the ground under it when it is parked, feet. With its flight,
    /// the lowest of its tires' bottoms is on the ground (the tires' centres are in the origin's
    /// frame); without one, the clearance its bay has over the ground there, `bay_ground` being the
    /// ground's height under the bay.
    pub fn rest_height(&self, bay_ground: f32) -> f32 {
        match &self.flight {
            Some(f) => wheels_height(f),
            None => self.bay.at.y() - bay_ground,
        }
    }

    /// One frame of the plane with the controller on it: the reset chord ([`Flight::reset_chord`],
    /// S57) and [`Flight::frame`] on the seat's pad, over `world`, and the drawn transform off its
    /// body. A plane with no flight stands where it is. Whether the chord or a wreck's recovery put it
    /// back at its spawn this frame: both are the original's plane reset, which snaps its camera (V29).
    pub fn step(&mut self, sim: &Sim, dt: F, world: &mut dyn World) -> bool {
        self.step_among(sim, dt, world, &[])
    }

    /// [`Plane::step`] with the other players' `bikes` in the plane's world (S225,
    /// [`Flight::frame_among`]): it strikes them as it strikes any vehicle. What their struck
    /// listeners keep goes no further, as in [`Sim::step`]: a plane's probe never wrecks a bike
    /// ([`game_sim::flight_search::struck_wreck`]).
    pub fn step_among(&mut self, sim: &Sim, dt: F, world: &mut dyn World, bikes: &[game_sim::flight_search::Bike]) -> bool {
        self.step_met(sim, dt, world, bikes, None)
    }

    /// [`Plane::step_among`] with the riders' bikes that struck its hull this tick (N22a,
    /// [`Flight::frame_met`]): their mirrors on its list, resolved against their chassis. A `met`
    /// that names the bikes ([`flight::Met::bikes`], N22b) has the plane's own strikes on them push
    /// their chassis too, and leaves the mirrors for their lists in [`flight::Met::struck`]; the
    /// struck bike's wreck is still only [`game_sim::flight_search::struck_wreck`]'s.
    pub fn step_met(
        &mut self,
        sim: &Sim,
        dt: F,
        world: &mut dyn World,
        bikes: &[game_sim::flight_search::Bike],
        met: Option<&mut flight::Met>,
    ) -> bool {
        let Some(ready) = self.ready(sim, world) else { return false };
        let f = self.flight.as_mut().expect("a readied plane has its flight");
        let _struck = f.frame_met(dt, ready.pad, world, &sim.tables.ride, bikes, met);
        self.settle(ready)
    }

    /// **The track's traffic and the plane, among the knockable props** (S241): the traffic's
    /// held frame ([`game_sim::traffic::Traffic::frame_held`]), the plane's ([`Plane::step_met`],
    /// its frame [`Flight::frame_props`]: its rays strike the props, theirs its hull), then the
    /// props' step with the plane as their striker 0, and the traffic's late frame. With no props
    /// on the track, [`game_sim::traffic::Traffic::frame`] then [`Plane::step_met`], as before.
    pub fn step_traffic(
        &mut self,
        sim: &mut Sim,
        dt: F,
        world: &mut dyn World,
        bikes: &[game_sim::flight_search::Bike],
        met: Option<&mut flight::Met>,
    ) -> bool {
        self.step_traffic_shared(sim, dt, world, bikes, met, None)
    }

    /// [`Plane::step_traffic`] for seat `seat` of seats that share one prop set (S259,
    /// [`game_sim::prop_seats`]): the set is lent to the seat for the plane's frame, which strikes it
    /// naming the plane by its seat, and the props' step is the set's, once a tick, with the plane
    /// as the seat's striker ([`game_sim::prop_seats::Shared::finish`]).
    pub fn step_traffic_shared(
        &mut self,
        sim: &mut Sim,
        dt: F,
        world: &mut dyn World,
        bikes: &[game_sim::flight_search::Bike],
        met: Option<&mut flight::Met>,
        shared: Option<(&mut game_sim::prop_seats::Shared, usize)>,
    ) -> bool {
        if let Some((shared, seat)) = shared {
            shared.lend(sim, dt, world);
            let mut props = std::mem::take(&mut sim.traffic.props);
            let respawned = match self.ready(sim, world) {
                Some(ready) => {
                    let f = self.flight.as_mut().expect("a readied plane has its flight");
                    // A prop it wakes searches in the set's pass (B34a), once a seat has run it.
                    let _struck = match shared.movers_mut() {
                        Some(movers) => f.frame_props_in(dt, ready.pad, world, &sim.tables.ride, bikes, met, &mut props, seat, movers),
                        None => f.frame_props(dt, ready.pad, world, &sim.tables.ride, bikes, met, &mut props, seat),
                    };
                    self.settle(ready)
                }
                None => false,
            };
            sim.traffic.props = props;
            shared.back(sim);
            sim.traffic.frame_late(dt, world);
            self.pose();
            return respawned;
        }
        if sim.traffic.props.is_empty() || self.flight.is_none() {
            sim.traffic.frame(dt, world);
            return self.step_met(sim, dt, world, bikes, met);
        }
        let mut movers = sim.traffic.frame_held(dt, world);
        let mut props = std::mem::take(&mut sim.traffic.props);
        let respawned = match self.ready(sim, world) {
            Some(ready) => {
                let f = self.flight.as_mut().expect("a readied plane has its flight");
                let _struck = f.frame_props_in(dt, ready.pad, world, &sim.tables.ride, bikes, met, &mut props, 0, &mut movers);
                self.settle(ready)
            }
            None => false,
        };
        if let Some(f) = &mut self.flight {
            props.step_flown(dt, &movers, &mut f.collider, &mut f.body, f.mass);
        }
        sim.traffic.props = props;
        sim.traffic.frame_late(dt, world);
        self.pose();
        respawned
    }

    /// [`Plane::step_met`] up to the frame (N22a1): the plane placed, the chord read, the seat's
    /// scheme put on the flight for the frame and the pad it flies it with. What
    /// [`Plane::settle`] needs after the frame, `None` with no flight.
    pub fn ready(&mut self, sim: &Sim, world: &mut dyn World) -> Option<Readied> {
        let f = self.flight.as_mut()?;
        if !self.placed {
            // At its file bay the original's spot: the body on the ground under the spot (or at the
            // file's height, without `SetGroundHeight`), lifted by the model's bounds (S164), its
            // up the ground's normal there (S205). Anywhere else, and with no ground under the
            // bay, the model's origin on the spot.
            let at = self.spawn.at;
            let ground = self.lift.filter(|_| self.spawn == self.bay).and_then(|lift| {
                let (on, normal) = world.ground(Vf::new(at.x(), at.y() + PROBE, at.z(), 1.0));
                let y = if self.ground_height { on.y() } else { at.y() };
                (on.y() > NO_GROUND).then(|| (flight::bay_spot(Vf::new(at.x(), y, at.z(), 1.0), lift), normal))
            });
            match ground {
                Some((body, up)) => f.reset_body(body, self.spawn.facing, up, &sim.tables.ride.acos),
                None => f.reset(at, self.spawn.facing, &sim.tables.ride.acos),
            }
            self.placed = true;
        }
        // The input slot runs before the frame. L1 and R1 are the chord under either scheme: P40's
        // new one moves the gas and the brake, not the shoulder buttons.
        let chord = f.reset_chord(Controls::from_pad(sim.input.pad(0)).respawn, &sim.tables.ride.acos);
        let wrecked = f.crash.reason != 0;
        // The control law's fade runs from 1 down to `MinElevator`; with that 1 too it is 1 at every
        // roll. Put back after the frame, so the flight still holds its file's value.
        let min_elevator = f.joystick.min_elevator;
        if self.every_bank {
            f.joystick.min_elevator = F::ONE;
        }
        // The autopilot's pitch loop runs while the aileron is inside its dead zone, and no aileron
        // is outside one wider than the stick's whole travel. Its coordinated-turn pull is for a bank
        // that is held, not one being rolled through: past the dead zone it fades out over the same
        // width again, or a held roll would have it pushing as the plane goes over the top (it is a
        // push banked past 110 degrees). Both put back after the frame.
        // The loop's full-stick pitch rate is raised too (P108): at the file's own the loop reaches
        // it at speed and takes the elevator back off, so a hard pull on its side turned no faster
        // than a slow one. All three put back after the frame.
        let (dead_zone, feed_forward, max_pitch_rate) =
            (f.autopilot.aileron_dead_zone, f.autopilot.feed_forward, f.autopilot.max_pitch_rate);
        // The d-pad is the session markers' (P107), as the bike's has been since P93: the plane
        // reads the pad without it, under every scheme, and the left stick alone banks and climbs.
        // With the seat's markers off (P129) it is the original's again.
        let input = if self.dpad { sim.input.pad(0).clone() } else { without_dpad(sim.input.pad(0)) };
        let mut pad = flight::pad_through(&input, &sim.phy.stick);
        if self.round_stick {
            pad = round_stick_through(&input, pad, &sim.phy.stick);
            let held = ((dead_zone + dead_zone - pad.aileron.abs()) / dead_zone).max(F::ZERO).min(F::ONE);
            f.autopilot.aileron_dead_zone = F(2.0);
            f.autopilot.feed_forward = feed_forward * held;
            f.autopilot.max_pitch_rate = max_pitch_rate * F(ROUND_STICK_PITCH_RATE);
        }
        Some(Readied { chord, wrecked, min_elevator, dead_zone, feed_forward, max_pitch_rate, pad })
    }

    /// [`Plane::step_met`] after the frame (N22a1): the flight's own scheme put back, the plane
    /// posed, and whether it was put back on its spawn (the chord, or a wreck recovered).
    pub fn settle(&mut self, ready: Readied) -> bool {
        let Some(f) = self.flight.as_mut() else { return false };
        let Readied { chord, wrecked, min_elevator, dead_zone, feed_forward, max_pitch_rate, .. } = ready;
        f.joystick.min_elevator = min_elevator;
        (f.autopilot.aileron_dead_zone, f.autopilot.feed_forward, f.autopilot.max_pitch_rate) =
            (dead_zone, feed_forward, max_pitch_rate);
        let recovered = wrecked && f.crash.reason == 0;
        self.pose();
        chord || recovered
    }

    /// The drawn transform off the flight's body: where it is, its nose, its up and its velocity.
    fn pose(&mut self) {
        let Some(f) = &self.flight else { return };
        let (quat, origin) = f.pose();
        let nose = f.measure.forward;
        (self.quat, self.at) = (quat, Vf::new(origin.x(), origin.y(), origin.z(), 1.0));
        self.facing = Vf::new(nose.x(), nose.y(), nose.z(), 0.0);
        let up = f.measure.up;
        self.up = Vf::new(up.x(), up.y(), up.z(), 0.0);
        let v = f.body.velocity;
        self.vel = Vf::new(v.x(), v.y(), v.z(), 0.0);
    }

    /// A plane round a flight already placed (N17's online seat, whose flight is its [`Sim::plane`]):
    /// its spawn the flight's own, the transform off its body, flown on the pad.
    fn around(flight: Flight) -> Plane {
        let (at, facing) = (flight.spawn_origin(), flight.spawn.1);
        let mut plane = Plane { placed: true, ..Plane::flying(Spawn { at, facing }, flight) };
        plane.pose();
        plane
    }

    /// Whether the plane is standing on something: any wheel down at the last measure. A plane with
    /// no flight is parked, and so is.
    pub fn on_ground(&self) -> bool {
        self.flight.as_ref().is_none_or(|f| f.measure.grounded)
    }

    /// Whether the plane is upside down as the player sees it, for the pad's remap
    /// (`pad::PlaneScheme::fly`, P50): its up pointing below the horizon. `was` is last frame's
    /// answer, and the answer only changes once the up is [`INVERTED_MARGIN`] past the horizon the
    /// other way, so a plane flown along knife edge does not swap its stick back and forth every frame.
    ///
    /// The camera that follows the plane keeps the world's up, so this is the attitude at which
    /// the plane's own climb and the screen's part company. It reads the plane after the last step,
    /// which is the attitude the player was looking at when they moved the stick.
    pub fn inverted(&self, was: bool) -> bool {
        let up = self.up.y();
        if was { up < INVERTED_MARGIN } else { up < -INVERTED_MARGIN }
    }

    /// Its speed over everything, feet a second.
    pub fn speed(&self) -> F {
        F(self.vel.x().hypot(self.vel.y()).hypot(self.vel.z()))
    }

    /// The throttle, `0..1`, and the airspeed, feet a second, as the plane's own simulation holds them.
    pub fn gauges(&self) -> Option<(F, F)> {
        self.flight.as_ref().map(|f| (f.surfaces.throttle, f.measure.airspeed))
    }

    /// The prop's angle, radians, as the engine turns it, or `None` once the plane is wrecked and
    /// the prop is not turned (S35). A parked plane's prop stands at zero.
    pub fn prop_angle(&self) -> Option<F> {
        match &self.flight {
            None => Some(F::ZERO),
            Some(f) => (f.crash.reason == 0).then_some(f.engine.prop_angle),
        }
    }

    /// Its moving parts as the original's surface step poses them (S35, V38): the ailerons on the
    /// wing flaps, the elevator on the rear flaps, the rudder, and the prop — off the plane's own
    /// control state and engine, which the stick and L1/R1 reach through the flight's controls. A
    /// parked plane's are all at rest, its prop at zero; a wrecked one's prop is not turned and wears
    /// the bent cone, the same test [`Plane::prop_angle`] makes.
    pub fn surfaces(&self) -> biplane_anim::Surfaces {
        match &self.flight {
            None => biplane_anim::surfaces(F::ZERO, F::ZERO, F::ZERO, F::ZERO, F::ZERO, false),
            Some(f) => biplane_anim::surfaces(
                f.surfaces.elevator,
                f.joystick.max_elevator,
                f.surfaces.aileron,
                f.surfaces.rudder,
                f.engine.prop_angle,
                f.crash.reason != 0,
            ),
        }
    }
}

/// **The pilot's lean** (V78): what the original's plane asks its pilot's body for every tick and
/// how the body eases it, kept per seat by the drawing side, which has no body step of its own for
/// the pilot ([`biplane_anim::Lean`]).
///
/// The plane's measure step runs before its controls, so the pilot leans to the pad the *previous*
/// tick's controls left, a tick behind the surfaces; a plane reset — the chord, a wreck's recovery,
/// and the swap onto the plane — raises the plane's reset flag, which snaps both axes onto the stick
/// for the two measures that see it ([`biplane_anim::Reset`]). Presentation only: it reads the flight
/// and writes nothing back.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PilotLean {
    pub lean: biplane_anim::Lean,
    pub reset: biplane_anim::Reset,
    /// The flight's pad as the last tick's controls left it, elevator and aileron; `None` while no
    /// plane is flown.
    pub stick: Option<(F, F)>,
}

impl PilotLean {
    /// One tick, after the plane's step: `plane` the seat's flown plane ([`Garage::plane_flown`]), or
    /// `None` on the bike, which lets go of the lean so the next swap onto the plane snaps it again;
    /// `put_back` whether this tick's step reset the plane.
    pub fn step(&mut self, dt: F, plane: Option<&Plane>, put_back: bool) {
        let Some(plane) = plane else {
            *self = PilotLean::default();
            return;
        };
        if self.stick.is_none() || put_back {
            self.reset.reset();
        }
        // The controls zero the pad while the plane is not flown, which is the pad a swap's first
        // measure reads.
        let (elevator, aileron) = self.stick.unwrap_or((F::ZERO, F::ZERO));
        let pilot = biplane_anim::Pilot { elevator, aileron, held: self.reset.just, ..Default::default() };
        self.lean.step(dt, &pilot);
        self.reset.frame();
        self.stick = Some(plane.flight.as_ref().map_or((F::ZERO, F::ZERO), |f| (f.pad.elevator, f.pad.aileron)));
    }

    /// [`PilotLean::step`] for a seat flying the helicopter (P216b), whose pilot is posed by the
    /// plane's two clips too (the original loads them for both kinds). The helicopter's pilot request
    /// (P216b1) writes the plane's two targets from its own pad: `0.5 * (1 - lateral)` on the phase
    /// axis and `0.5 * (1 + longitudinal)` on the mix axis, so the lateral stick stands in for the
    /// aileron and the longitudinal for the elevator, as the pad's figures are. It runs in the
    /// helicopter's measure, which reads the pad the last input step left, a tick behind. It never
    /// raises the request's holding flag, so neither a swap nor a put-back snaps the lean: both axes
    /// only ease.
    pub fn step_heli(&mut self, dt: F, heli: &KiowaRide) {
        let Some(h) = &heli.flown else {
            *self = PilotLean::default();
            return;
        };
        let (elevator, aileron) = self.stick.unwrap_or((F::ZERO, F::ZERO));
        let pilot = biplane_anim::Pilot { elevator, aileron, held: false, ..Default::default() };
        self.lean.step(dt, &pilot);
        self.stick = Some((h.kiowa.pad.longitudinal, h.kiowa.pad.lateral));
    }

    /// [`PilotLean::step`] for a seat driving a car (S265). The car's measure (boot 0x003a02f0, the
    /// truck's 0x003e1710) ends in its driver request (0x0039e850, 0x003e02a0), after the controls
    /// step, so the driver leans to this tick's steer: the phase target `0.5 * (1 + steer)`, the
    /// steer after its rate limit (car +0x4c0), and the measure's latch (+0x2c0, raised by the
    /// unwreck) as the holding flag that snaps it. The mix target is never written past the
    /// constructor's 0 (0x0039d424), and the car's one-clip record never reads it. Off the car the
    /// lean is let go, as the plane's.
    pub fn step_car(&mut self, dt: F, car: Option<&CarRide>) {
        let Some(m) = car.and_then(|c| c.driven.as_ref()) else {
            *self = PilotLean::default();
            return;
        };
        let phase = F(0.5) * (F::ONE + m.controls.steer_input);
        self.lean.ease(dt, phase, F::ZERO, m.latch);
    }

    /// [`PilotLean::step_car`] for a seat driving an MX vs. ATV car (F101): SLUS-21104's car request
    /// writes the phase target [`game_render::car::mxvatv_driver_phase`] of the steer after its rate
    /// limit, and copies the car's latch (`+0x31c`) as the holding flag, as MX Unleashed's car does.
    /// Off the car the lean is let go.
    pub fn step_mxvatv_car(&mut self, dt: F, car: Option<&MxvatvCarRide>) {
        let Some(r) = car.and_then(|c| c.ridden.as_ref()) else {
            *self = PilotLean::default();
            return;
        };
        let phase = game_render::car::mxvatv_driver_phase(r.state.steer_input);
        self.lean.ease(dt, phase, F::ZERO, r.car.latch);
    }

    /// The two weights the pilot's clips are drawn at, `(phase, mix)` ([`game_render::biplane::seat`]).
    pub fn weights(&self) -> (f32, f32) {
        let (phase, mix) = self.lean.weights();
        (phase.0, mix.0)
    }
}

/// Which machine has the player's controller, and the plane beside the bike.
///
/// The bike is the [`Sim`] the shell already runs — its ride, its rider, its pad — and stays there;
/// the garage only decides whether a frame reaches it.
#[derive(Clone, Debug)]
pub struct Garage {
    pub up: Kind,
    /// This player's own copy of the track's biplane ([`Lot::plane`]), if its `machine.txt` parks one.
    pub plane: Option<Plane>,
    /// Whether the player has taken their plane out of its bay. Until they do it stands there parked
    /// and is drawn there; once they have, it goes wherever they take it and is nowhere while they
    /// are on the bike.
    pub taken: bool,
    /// This player's cars (S149e), one of each the disc has ([`CarRide`]).
    pub cars: Vec<CarRide>,
    /// This player's helicopter (P216), where the disc has its `kiowa.phy` ([`KiowaRide`]).
    pub heli: Option<KiowaRide>,
    /// This player's quad (MD37d), where the Garage picks one off a quad pack ([`AtvRide`]).
    pub atv: Option<AtvRide>,
    /// This player's MX vs. ATV car (MD39c), where `--mxvatv-car` picks one off a car pack
    /// ([`MxvatvCarRide`]).
    pub mxvatv_car: Option<MxvatvCarRide>,
    /// The machines the original parks on the ride, which this seat's Sim is handed (P378, [`InPlay`]).
    pub in_play: InPlay,
}

/// How far above a machine's origin the ground under it is looked for when the other is spawned
/// there, feet: enough for a bike's origin sitting below a ridge it leans over, and not so much that
/// a machine under a bridge comes out on top of it. The port's own number.
const PROBE: f32 = 20.0;

/// Below this the ground query found nothing ([`game_sim::world::World::ground`]'s no-ground answer is
/// a million feet down).
const NO_GROUND: f32 = -1.0e5;

/// How high a plane's origin stands over the ground on its wheels, feet: the lowest of its tires'
/// bottoms is on the ground (the tires' centres are in the origin's frame). [`Plane::rest_height`]
/// with its flight.
pub fn wheels_height(flight: &Flight) -> f32 {
    -flight.tires.iter().map(|t| t.center.y() - t.radius.0).fold(f32::MAX, f32::min)
}

/// A heading flattened onto the ground plane, or `None` straight up or down.
fn level(v: Vf) -> Option<Vf> {
    let (x, z) = (v.x(), v.z());
    let len = x.hypot(z);
    (len > 1e-4).then(|| Vf::new(x / len, 0.0, z / len, 0.0))
}

/// The ground's height under `at`, looked for from [`PROBE`] above it, or `None` off the map.
fn ground_under(world: &mut dyn World, at: Vf) -> Option<f32> {
    let (on, _) = world.ground(Vf::new(at.x(), at.y() + PROBE, at.z(), 1.0));
    (on.y() > NO_GROUND).then_some(on.y())
}

/// The plane put down landed at `spot` (P102's switch onto it, P107's marker onto a player at rest
/// since P141, [`arrive`]): nose
/// along `spot`'s heading, level — its bay's heading where that points straight up or down — on its
/// wheels on the ground and at rest ([`Plane::rest_height`]), unwrecked and its throttle shut, as a
/// parked plane stands. Its flight is put there by its next step ([`Plane::reset`]). `None`, and
/// nothing moves, with no ground there.
fn land(plane: &mut Plane, spot: Spot, world: &mut dyn World) -> Option<()> {
    let ground = ground_under(world, spot.at)?;
    let bay_ground = ground_under(world, plane.bay.at).unwrap_or(plane.bay.at.y());
    let facing = level(spot.forward).or_else(|| level(plane.bay.facing)).unwrap_or(Vf::new(0.0, 0.0, 1.0, 0.0));
    let y = ground + plane.rest_height(bay_ground);
    plane.spawn = Spawn { at: Vf::new(spot.at.x(), y, spot.at.z(), 1.0), facing };
    plane.reset();
    Some(())
}

/// **The plane sent to another player** (P141, a marker's Up onto them, `spot` being
/// [`Garage::spot`]'s): where they are as their machine is that tick. Beside a flying plane
/// ([`Spot::flight`]), [`markers::BESIDE`] feet off its right wing, flying on as it flies
/// ([`Flight::fly_as`]: its speed, attitude and spin, this plane's own livery and throttle, out of
/// any wreck); over a rider who is moving or in the air, [`markers::CLEARANCE`] feet over their
/// bike, level along their heading and at their velocity, which stalls it ([`Flight::launch`]); and
/// by a rider at rest or down ([`Spot::at_rest`]) landed on the ground there at rest, as before
/// ([`land`]). The flight is placed at once, its spawn the plane's, and the drawn transform off it.
/// `None`, and nothing moves, where the landing finds no ground.
fn arrive(plane: &mut Plane, spot: Spot, world: &mut dyn World, acos: &game_sim::air::AcosTable) -> Option<()> {
    let at_rest = spot.at_rest();
    match (plane.flight.as_mut(), &spot.flight, &spot.motion) {
        (Some(f), Some(theirs), _) => f.fly_as(theirs, F(markers::BESIDE), acos),
        (Some(f), None, Some(m)) if !at_rest => {
            let facing = level(spot.forward).or_else(|| level(f.spawn.1)).unwrap_or(Vf::new(0.0, 0.0, 1.0, 0.0));
            let at = spot.at.add(Vf::new(0.0, markers::CLEARANCE, 0.0, 0.0));
            f.launch(at, facing, m.0.chassis.vel, acos);
        }
        _ => {
            land(plane, spot, world)?;
            if let Some(f) = plane.flight.as_mut() {
                f.reset(plane.spawn.at, plane.spawn.facing, acos);
            }
        }
    }
    if let Some(f) = &plane.flight {
        plane.spawn = Spawn { at: f.spawn_origin(), facing: f.spawn.1 };
    }
    plane.placed = true;
    plane.pose();
    Some(())
}

/// A plane's marker as the plane it kept (P107), to draw see-through where it was put down: in
/// seat `flier`'s flier ([`Plane::flier`]), at the flight's pose.
pub fn marked_plane(flight: &Flight, flier: usize) -> Plane {
    Plane { flier, ..Plane::around(flight.clone()) }
}

/// A quad's marker as the quad it kept (F103a), to draw see-through where it was put down: the
/// seat's quad `atv` (its files and look) with the kept ride out, at rest in its clips.
pub fn marked_quad(atv: &AtvRide, ride: &game_sim::quad::Ride) -> AtvRide {
    let segments = atv.ridden.as_ref().map_or([[Vf::new(0.0, 0.0, 0.0, 0.0); 2]; 4], |q| q.segments);
    let quad = Quad { ride: ride.clone(), segments, was_down: ride.down(), clips: None };
    AtvRide { ridden: Some(Box::new(quad)), ..atv.clone() }
}

/// An MX vs. ATV car's marker as the car it kept (F103a), to draw see-through where it was put
/// down: the seat's car `car` (its files) with the kept ride out. `None` for a marker of another of
/// the five cars, whose model the seat has not loaded.
pub fn marked_mxvatv_car(car: &MxvatvCarRide, machine: game_sim::car::MxvatvMachine, ride: &game_sim::atv_car::Ride) -> Option<MxvatvCarRide> {
    (machine == car.machine).then(|| MxvatvCarRide { ridden: Some(Box::new(ride.clone())), was_down: ride.down(), ..car.clone() })
}

/// A helicopter's marker as the shell draws it (F107), see-through where it was put down: the
/// matrix it is drawn by (its measure's, rows `x`, `y`, `z` and the origin) and its rotor as
/// [`KiowaRide::rotor`] gives it (the angle, the main blades on, never wrecked: a wreck is never kept).
pub fn marked_heli(mark: &markers::Heli) -> (game_sim::math::Mat4, (f32, bool, bool)) {
    (mark.ride.measure.matrix, (mark.ride.rotor_angle.0, !mark.ride.rotor_hidden, false))
}

/// **Where every seat's machines start on this map** (P132), for [`Sim::home`]: each bike stood at
/// its start — `starts`, in seat order, the origins the shell placed them at — along `heading` and
/// upright, which is the placement a ride begins with ([`game_sim::ride::Ride::place`]); and each
/// seat's plane in its bay, `bays` in seat order. Marker slot 1 rides there while nothing is put in
/// it. A disc's track, a mod map and a world all give their start through the place's reader, and
/// their bays through `machine.txt`'s.
pub fn home(starts: &[Vf], heading: Vf, bays: &[Spawn]) -> markers::Home {
    let up = Vf::new(0.0, 1.0, 0.0, 0.0);
    markers::Home {
        bikes: starts.iter().map(|&at| Spot::still(at, heading, up)).collect(),
        planes: bays.iter().map(|b| (b.at, b.facing)).collect(),
    }
}

/// The markers' word for a machine (P107): each has its own set.
pub fn markers_of(kind: Kind) -> markers::Vehicle {
    match kind {
        Kind::Bike => markers::Vehicle::Bike,
        Kind::Biplane => markers::Vehicle::Plane,
        // Each car its own set (P402).
        Kind::Monster => markers::Vehicle::MonsterTruck,
        Kind::Buggy => markers::Vehicle::Buggy,
        Kind::Baja => markers::Vehicle::Baja,
        // So does the helicopter (P216, F107).
        Kind::Kiowa => markers::Vehicle::Kiowa,
        // The quad and MX vs. ATV's car each their own set (F103a).
        Kind::Atv => markers::Vehicle::Quad,
        Kind::MxvatvCar => markers::Vehicle::MxvatvCar,
    }
}

/// Where the bike stands when it is put under `plane` (P102's switch, P104's marker onto a plane on
/// or near the ground since P141, [`Garage::spot`]): on the ground
/// under it, upright, along its heading flattened — the bike's own while the plane points straight
/// up or down — or `None` with no ground there.
fn under(plane: &Plane, sim: &Sim, world: &mut dyn World) -> Option<Spot> {
    let ground = ground_under(world, plane.at)?;
    let (forward, _) = sim.rider.ride.axes();
    let forward = level(plane.facing).or_else(|| level(forward)).unwrap_or(Vf::new(0.0, 0.0, 1.0, 0.0));
    let at = Vf::new(plane.at.x(), ground, plane.at.z(), 1.0);
    Some(Spot::still(at, forward, Vf::new(0.0, 1.0, 0.0, 0.0)))
}

/// The bike's ghost after a put-back (P57): the rider's own since S63, which moved it into the
/// simulation when it started to decide who passes through whom. The garage's part is only that a
/// bike the plane has the controller from is not updated, and so neither is its ghost.
pub use game_sim::ghost::Ghost;

impl Garage {
    /// A session that starts on `up`. Starting in a plane the ride does not have is an error rather
    /// than a quiet bike, so that `--vehicle biplane` cannot pass for a session it is not. Since P113
    /// every map has one ([`Lot::plane_anywhere`]) when the disc has the plane's `biplane.phy`.
    pub fn new(up: Kind, plane: Option<Plane>) -> Result<Garage, String> {
        if up == Kind::Biplane && plane.is_none() {
            return Err("--vehicle biplane: this ride has no biplane (the disc's machine.res has no biplane.phy)".into());
        }
        if up.car().is_some() || up == Kind::Kiowa || up == Kind::Atv || up == Kind::MxvatvCar {
            return Err(format!("--vehicle {}: a ride starts on the bike or the plane; switch to it from the pause", up.name()));
        }
        Ok(Garage { up, plane, taken: up == Kind::Biplane, cars: Vec::new(), heli: None, atv: None, mxvatv_car: None, in_play: InPlay::default() })
    }

    /// **The plane put in the air** (V96's `--fly-at`, a measurement start): stood at `at` along
    /// `facing`, wings level, flying at `speed` feet a second along it ([`Flight::launch`]), its spawn
    /// left where the ride put it. Nothing for a ride with no plane.
    pub fn launch_plane(&mut self, at: Vf, facing: Vf, speed: f32, acos: &game_sim::air::AcosTable) {
        let Some(plane) = self.plane.as_mut() else { return };
        let Some(f) = plane.flight.as_mut() else { return };
        f.launch(at, facing, facing.mul(Vf::splat(speed)), acos);
        plane.placed = true;
        plane.pose();
    }

    /// The machines this player can be put on: the bike, and the plane whenever the ride has one —
    /// on every map since P113, parked copy or not.
    pub fn machines(&self) -> Vec<Kind> {
        let mut out = vec![Kind::Bike];
        if self.plane.is_some() {
            out.push(Kind::Biplane);
        }
        if self.heli.is_some() {
            out.push(Kind::Kiowa);
        }
        if self.atv.is_some() {
            out.push(Kind::Atv);
        }
        if self.mxvatv_car.is_some() {
            out.push(Kind::MxvatvCar);
        }
        out.extend(self.cars.iter().filter_map(|c| c.machine.car_kind()));
        out
    }

    /// **The switch** (P102): the controller moves to `to`, which is spawned where the player is now
    /// and on their heading, and the machine left goes. `sim` is the bike's ride and `world` the
    /// ground both stand on.
    ///
    /// * Onto the plane: it stands landed where the bike is — where the rider will be put back, if
    ///   they are down — nose along the bike's heading, level, on its wheels on the ground and at
    ///   rest ([`Plane::rest_height`]), unwrecked and its throttle shut, as a parked plane stands.
    /// * Onto the bike: it is stood on the ground under the plane, upright, along the plane's
    ///   heading and stopped, the rider up out of any wreck ([`rider::Rider::teleport_to`], which
    ///   ghosts it, so it passes through whoever is standing there).
    ///
    /// Switching to the machine already up does nothing. A ride with no plane (a disc without its
    /// `biplane.phy`), or no ground under the player, refuses with the reason and nothing moves. The machine now up, otherwise.
    pub fn switch(&mut self, to: Kind, sim: &mut Sim, world: &mut dyn World) -> Result<Kind, String> {
        if to == self.up {
            return Ok(to);
        }
        if detour(to) || detour(self.up) {
            return self.switch_car(to, sim, world);
        }
        match to {
            Kind::Biplane => {
                let plane = self.plane.as_mut().ok_or("this ride has no biplane")?;
                land(plane, Spot::of(&sim.rider), world).ok_or("there is no ground under the bike to land the plane on")?;
                self.taken = true;
            }
            Kind::Bike => {
                // A plane switch only ever starts from a garage with a plane.
                let plane = self.plane.as_ref().ok_or("there is no plane to leave")?;
                let spot = under(plane, sim, world).ok_or("there is no ground under the plane to stand the bike on")?;
                sim.rider.teleport_to(spot);
            }
            Kind::Buggy | Kind::Monster | Kind::Baja | Kind::Kiowa | Kind::Atv | Kind::MxvatvCar => return self.switch_car(to, sim, world),
        }
        // A trick or combo in progress fails as a bail fails it (P161): the trick stopped, the
        // chain's points lost and not banked, so the HUD plays the pop-up out as a bail's and the
        // bike taken back finds no trick going.
        sim.rider.trick_lost();
        self.up = to;
        // Each machine its own markers (P107): the set shown is the one of the machine up.
        sim.markers.up(markers_of(to));
        Ok(to)
    }

    /// **One tick of the plane's markers** (P107), after the pass that flew it: [`markers::fly`] on
    /// the plane's own set, the pad the seat polled, and an Up onto another player put where they
    /// are (`spots[p]`, [`Garage::spot`]'s) by [`arrive`] — in the air beside a flying plane or over a
    /// moving rider (P141), landed by a rider at rest as the switch onto the plane lands it by the
    /// bike, refused with no ground there. A put-back's flight stands as it is: the plane's spawn is the
    /// flight's own again, and its drawn transform off it. Nothing with the bike up.
    pub fn markers(&mut self, sim: &mut Sim, me: usize, spots: &[Spot], riding: &[bool], world: &mut dyn World) -> Option<Did> {
        let (Kind::Biplane, Some(plane)) = (self.up, &mut self.plane) else { return None };
        let f = plane.flight.as_mut()?;
        let did = markers::fly(&mut sim.markers, f, sim.input.pad(0), me, spots, riding, &sim.home, &sim.tables.ride.acos);
        Some(match did? {
            Did::Teleported(Pick::Slot(_)) => {
                plane.placed = true;
                plane.spawn = Spawn { at: f.spawn_origin(), facing: f.spawn.1 };
                plane.pose();
                did?
            }
            // Placed on the tick it lands (P125), as `lane_markers` places it online: left to the
            // next step's reset, the plane was drawn and filmed at the flight it left for a tick, and
            // its camera snapped onto that rather than onto the plane standing by the player.
            Did::Teleported(Pick::Player(p)) => match arrive(plane, spots[p].clone(), world, &sim.tables.ride.acos) {
                Some(()) => did?,
                None => Did::Refused(Pick::Player(p)),
            },
            other => other,
        })
    }

    /// **The car's session markers** (P402), after its step: [`markers::drive`] on the car's own set
    /// and the pad the seat polled, through the ride's table as the car reads it. A put-back's car
    /// gets its collision object again where it now is; Up on the spawn stands a fresh car at rest in
    /// its bay, or at the bike's start away from its own track; Up onto another player stands it at
    /// rest on the ground where they are (`spots[p]`), refused with no ground there. Nothing with no
    /// car up.
    pub fn car_markers(&mut self, sim: &mut Sim, me: usize, spots: &[Spot], riding: &[bool], world: &mut dyn World) -> Option<Did> {
        let m = self.up.car()?;
        let car = self.cars.iter_mut().find(|c| c.machine == m)?;
        car_ride_markers(car, sim, me, spots, riding, world)
    }
}

/// [`Garage::car_markers`] on the car `car` out in seat `me`: offline's garage car, or online a
/// seat's lane car held as a [`CarRide`] for the tick (F103c, [`lane_car_markers`]).
fn car_ride_markers(car: &mut CarRide, sim: &mut Sim, me: usize, spots: &[Spot], riding: &[bool], world: &mut dyn World) -> Option<Did> {
    {
        let kind = car.machine.car_physics()?;
        let home = car.bay.map(|b| (b.at, b.facing)).or_else(|| sim.home.bike(me).map(|s| (s.at, s.forward)));
        let driven = car.driven.as_mut()?;
        let mut set = std::mem::take(&mut sim.markers);
        let mut stood = None;
        let did = markers::drive(&mut set, kind, driven, sim.input.pad(0), sim.table(), me, spots, riding, |_| {
            // Whether there is a start with ground under it; the car is stood there below.
            stood = home.filter(|(at, _)| ground_under(world, *at).is_some());
            stood.is_some()
        });
        sim.markers = set;
        Some(match did? {
            Did::Teleported(Pick::Slot(_)) => {
                car.restrike(world);
                did?
            }
            Did::Teleported(Pick::Spawn) => match stood.and_then(|(at, facing)| car.stand(at, facing, world)) {
                Some(()) => did?,
                None => Did::Refused(Pick::Spawn),
            },
            Did::Teleported(Pick::Player(p)) => match car.stand(spots[p].at, spots[p].forward, world) {
                Some(()) => did?,
                None => Did::Refused(Pick::Player(p)),
            },
            other => other,
        })
    }
}

impl Garage {
    /// **Whether the spawn has somewhere to ride to** for the machine up, in seat `me` (P132's
    /// spawn bar): the Sim's [`markers::Home::has`] for its set, except a car's, whose start is its
    /// own bay or, with none, the bike's — the start [`Garage::car_markers`] stands it at (F103).
    pub fn has_home(&self, sim: &Sim, me: usize) -> bool {
        if let Some(heli) = self.heli_up() {
            // The helicopter's likewise its bay, or the bike's start (F107).
            return heli.bay.is_some() || sim.home.bike(me).is_some();
        }
        match self.car_up() {
            Some(car) => car.bay.is_some() || sim.home.bike(me).is_some(),
            None => sim.home.has(sim.markers.on, me),
        }
    }

    /// **One riding pass of the shell's** (`Seat::pass` past its poll, P125): [`Garage::step`] on
    /// whichever machine has the controller, then that machine's session markers — the bike's
    /// ([`markers::frame`]) or the plane's ([`Garage::markers`]) — for the player in seat `me`,
    /// `spots` being where every player was before the pass, every one of them in the ride. What the
    /// rider did, and what the d-pad did if it did anything.
    pub fn pass(&mut self, sim: &mut Sim, dt: F, controls: &Controls, me: usize, spots: &[Spot], world: &mut dyn World) -> (rider::Frame, Option<Did>) {
        self.pass_marked(sim, dt, controls, me, spots, world, true)
    }

    /// [`Garage::pass`] with the seat's Markers switch (P129): off, the pass is the machine's step
    /// alone and the d-pad does nothing of the markers'.
    #[allow(clippy::too_many_arguments)]
    pub fn pass_marked(
        &mut self,
        sim: &mut Sim,
        dt: F,
        controls: &Controls,
        me: usize,
        spots: &[Spot],
        world: &mut dyn World,
        markers: bool,
    ) -> (rider::Frame, Option<Did>) {
        self.pass_among(sim, dt, controls, me, spots, world, markers, Among::default())
    }

    /// [`Garage::pass_marked`] among the other seats (N22): their contacts, rivals and bikes.
    #[allow(clippy::too_many_arguments)]
    pub fn pass_among(
        &mut self,
        sim: &mut Sim,
        dt: F,
        controls: &Controls,
        me: usize,
        spots: &[Spot],
        world: &mut dyn World,
        markers: bool,
        among: Among<'_>,
    ) -> (rider::Frame, Option<Did>) {
        // A car's d-pad is the markers' while they are on (P402), as the plane's is: the car steps
        // with the controls the ride's table binds to the four directions let go.
        // So is MX vs. ATV's car's (F103a), which reads its pad through the same table. The quad
        // steps on the seat's controls, whose d-pad the Markers switch already took out (`hands`).
        // So is the helicopter's (F107), which reads its directions through the same table: it
        // flies on the stick alone, as F103b settled.
        let said = if markers && (self.car_up().is_some() || self.mxvatv_car_up().is_some() || self.heli_up().is_some()) {
            let polled = sim.input.pad(0).clone();
            *sim.input.pad_mut(0) = without_markers(&polled, sim.table());
            let said = self.step_among(sim, dt, controls, world, among);
            *sim.input.pad_mut(0) = polled;
            said
        } else {
            self.step_among(sim, dt, controls, world, among)
        };
        if !markers {
            return (said, None);
        }
        let did = match self.up {
            Kind::Bike => markers::frame(sim, me, spots, controls),
            // The plane's own set (P107), on the d-pad the plane no longer reads.
            Kind::Biplane => self.markers(sim, me, spots, &[], world),
            // Each car its own set (P402), on the d-pad the car no longer reads.
            Kind::Buggy | Kind::Monster | Kind::Baja => self.car_markers(sim, me, spots, &[], world),
            // The helicopter's own set (F107), on the d-pad it no longer reads.
            Kind::Kiowa => self.heli_markers(sim, me, spots, &[], world),
            // The quad's and MX vs. ATV's car's own sets (F103a).
            Kind::Atv => self.quad_markers(sim, me, spots, &[], world),
            Kind::MxvatvCar => self.mxvatv_car_markers(sim, me, spots, &[], world),
        };
        (said, did)
    }

    /// **The quad's session markers** (F103a), after its step: [`markers::ride_quad`] on the quad's
    /// own set and the pad the seat polled. A put-back's quad counts as down or not as the kept one
    /// was; Up on the spawn takes a fresh quad at rest at the bike's start (no MX Unleashed track has
    /// a quad bay); Up onto another player takes one at rest on the ground where they are
    /// (`spots[p]`). Either is refused with no ground there. Nothing with no quad out.
    pub fn quad_markers(&mut self, sim: &mut Sim, me: usize, spots: &[Spot], riding: &[bool], world: &mut dyn World) -> Option<Did> {
        let atv = self.atv.as_mut().filter(|_| self.up == Kind::Atv)?;
        let home = sim.home.bike(me);
        let q = atv.ridden.as_deref_mut()?;
        let mut set = std::mem::take(&mut sim.markers);
        let mut stood = None;
        let did = markers::ride_quad(&mut set, &mut q.ride, sim.input.pad(0), sim.table(), me, spots, riding, |_| {
            stood = home.filter(|s| ground_under(world, s.at).is_some());
            stood.is_some()
        });
        sim.markers = set;
        Some(match did? {
            Did::Teleported(Pick::Slot(_)) => {
                q.was_down = q.ride.down();
                did?
            }
            Did::Teleported(Pick::Spawn) => match stood.and_then(|s| atv.take(&s, world)) {
                Some(()) => did?,
                None => Did::Refused(Pick::Spawn),
            },
            Did::Teleported(Pick::Player(p)) => match atv.take(&spots[p], world) {
                Some(()) => did?,
                None => Did::Refused(Pick::Player(p)),
            },
            other => other,
        })
    }

    /// **The helicopter's session markers** (F107), after its step: [`markers::fly_kiowa`] on the
    /// helicopter's own set and the pad the seat polled, through the ride's table as the helicopter
    /// reads it. A put-back's helicopter stands as it was kept ([`KiowaRide::put_marked`]). Up on the
    /// spawn takes a fresh helicopter at rest in its bay, or at the bike's start with none; Up onto
    /// another player takes one at rest on the ground where they are (`spots[p]`). Either is refused
    /// with no ground there. Nothing with no helicopter out.
    pub fn heli_markers(&mut self, sim: &mut Sim, me: usize, spots: &[Spot], riding: &[bool], world: &mut dyn World) -> Option<Did> {
        let heli = self.heli.as_mut().filter(|_| self.up == Kind::Kiowa)?;
        let up = Vf::new(0.0, 1.0, 0.0, 0.0);
        let home = heli.bay.map(|b| Spot::still(b.at, b.facing, up)).or_else(|| sim.home.bike(me).cloned());
        let mut kept = heli.kept()?;
        let mut set = std::mem::take(&mut sim.markers);
        let mut stood = None;
        let did = markers::fly_kiowa(&mut set, &mut kept, sim.input.pad(0), sim.table(), me, spots, riding, |_| {
            stood = home.filter(|s| ground_under(world, s.at).is_some());
            stood.is_some()
        });
        sim.markers = set;
        Some(match did? {
            Did::Teleported(Pick::Slot(_)) => {
                heli.put_marked(&kept, world);
                did?
            }
            Did::Teleported(Pick::Spawn) => match stood.and_then(|s| heli.take(&s, world)) {
                Some(()) => did?,
                None => Did::Refused(Pick::Spawn),
            },
            Did::Teleported(Pick::Player(p)) => match heli.take(&spots[p], world) {
                Some(()) => did?,
                None => Did::Refused(Pick::Player(p)),
            },
            other => other,
        })
    }

    /// **MX vs. ATV's car's session markers** (F103a), after its step: [`markers::drive_mxvatv`] on
    /// the car's own set and the pad the seat polled, through the ride's table as the car reads it.
    /// A marker of another of the five cars is refused. Up on the spawn takes a fresh car at rest at
    /// the bike's start (no MX Unleashed track has its bay); Up onto another player takes one at rest
    /// on the ground where they are (`spots[p]`). Either is refused with no ground there. Nothing
    /// with no car out.
    pub fn mxvatv_car_markers(&mut self, sim: &mut Sim, me: usize, spots: &[Spot], riding: &[bool], world: &mut dyn World) -> Option<Did> {
        let car = self.mxvatv_car.as_mut().filter(|_| self.up == Kind::MxvatvCar)?;
        let home = sim.home.bike(me);
        let machine = car.machine;
        let r = car.ridden.as_deref_mut()?;
        let mut set = std::mem::take(&mut sim.markers);
        let mut stood = None;
        let did = markers::drive_mxvatv(&mut set, machine, r, sim.input.pad(0), sim.table(), me, spots, riding, |_| {
            stood = home.filter(|s| ground_under(world, s.at).is_some());
            stood.is_some()
        });
        sim.markers = set;
        Some(match did? {
            Did::Teleported(Pick::Slot(_)) => {
                car.was_down = car.ridden.as_deref().is_some_and(|r| r.down());
                did?
            }
            Did::Teleported(Pick::Spawn) => match stood.and_then(|s| car.take(&s, world)) {
                Some(()) => did?,
                None => Did::Refused(Pick::Spawn),
            },
            Did::Teleported(Pick::Player(p)) => match car.take(&spots[p], world) {
                Some(()) => did?,
                None => Did::Refused(Pick::Player(p)),
            },
            other => other,
        })
    }

    /// **Where the player is**, for a marker's Up onto them (P104): with the bike up, the bike's
    /// spot ([`Spot::of`], with its motion while they ride, their put-back spot while they are down).
    /// With the plane up and flying — unwrecked, off its wheels and more than [`markers::CLEARANCE`]
    /// over the ground — the plane as it is that tick (P141, [`Spot::of_flight`]): a bike sent there
    /// appears that far under it, upright along its flattened heading, and falls on at its velocity;
    /// a plane sent there flies on beside it. A plane on or near the ground, or wrecked, is where the
    /// switch back to the bike would stand it — on the ground under the plane, upright, along its
    /// flattened heading, stopped — and with no ground under it, the plane's own spot.
    pub fn spot(&self, sim: &Sim, world: &mut dyn World) -> Spot {
        if let Some(car) = self.car_up() {
            return car.spot(world);
        }
        if let (Kind::Kiowa, Some(heli)) = (self.up, &self.heli) {
            return heli.spot(world);
        }
        if let Some(atv) = self.atv_up() {
            return atv.spot(world);
        }
        if let Some(car) = self.mxvatv_car_up() {
            return car.spot(world);
        }
        match (self.up, &self.plane) {
            (Kind::Biplane, Some(plane)) => {
                if let Some(f) = plane.flight.as_ref().filter(|f| f.crash.reason == 0 && !f.measure.grounded) {
                    let high = ground_under(world, plane.at).is_none_or(|g| plane.at.y() - g > markers::CLEARANCE);
                    if high {
                        let (forward, _) = sim.rider.ride.axes();
                        let forward =
                            level(plane.facing).or_else(|| level(forward)).unwrap_or(Vf::new(0.0, 0.0, 1.0, 0.0));
                        return Spot::of_flight(f, forward);
                    }
                }
                under(plane, sim, world).unwrap_or(Spot::still(plane.at, plane.facing, plane.up))
            }
            _ => Spot::of(&sim.rider),
        }
    }

    /// The plane where it is drawn, if it is drawn at all: while the player flies it, and in its bay
    /// until they first take it. A plane they have left is drawn nowhere. The shell draws the bays'
    /// own planes instead since P103 ([`Garage::plane_flown`], [`bay_plane`]).
    #[allow(dead_code)] // the tests'
    pub fn plane_shown(&self) -> Option<&Plane> {
        self.plane.as_ref().filter(|_| self.up == Kind::Biplane || !self.taken)
    }

    /// The plane while the player flies it, and nowhere else: what is drawn solid once the bays
    /// show their own see-through machines (P103), the untaken plane's among them.
    pub fn plane_flown(&self) -> Option<&Plane> {
        self.plane.as_ref().filter(|_| self.up == Kind::Biplane)
    }

    /// Where the machine the player is in stands, while it is not the bike: the flown plane, or
    /// the car, helicopter or quad they took. A world loads its tiles and fine ground round it as
    /// round the rider (B121): the rider waits where they left the bike, so a car taken far from it
    /// was driven over the coarse ground, drawn off the real ground's levels.
    pub fn machine_at(&self) -> Option<Vf> {
        if let Some(plane) = self.plane_flown() {
            return Some(plane.at);
        }
        self.car_up()
            .and_then(|c| c.place())
            .or_else(|| self.heli_up().and_then(|h| h.place()))
            .or_else(|| self.atv_up().and_then(|q| q.place()))
            .or_else(|| self.mxvatv_car_up().and_then(|c| c.place()))
            .map(|(at, _)| at)
    }

    /// The flight of the plane the player flies, once it is placed (N22a): what the riders' bikes
    /// meet ([`Flight::hull`], [`Flight::flown`]).
    pub fn flight_flown(&self) -> Option<&Flight> {
        self.plane_flown().filter(|p| p.placed)?.flight.as_ref()
    }

    /// The flight of the plane the player flies, to push (S259): what strikes the seats' shared
    /// props in their step ([`game_sim::prop_seats::Shared::finish_flying`]).
    pub fn flight_flown_mut(&mut self) -> Option<&mut Flight> {
        let up = self.up;
        self.plane.as_mut().filter(|p| up == Kind::Biplane && p.placed)?.flight.as_mut()
    }

    /// The plane posed again after the shared props' step pushed it (S259).
    pub fn plane_reposed(&mut self) {
        if let Some(p) = self.plane.as_mut() {
            p.pose();
        }
    }

    /// Its plane's body as a rider's bike pushed it (N22a, [`Flight::pushed`]), written back.
    pub fn plane_pushed(&mut self, by: &game_sim::rider_contact::Flown) {
        if let Some(p) = self.plane.as_mut()
            && let Some(f) = p.flight.as_mut()
        {
            f.pushed(by);
            p.pose();
        }
    }

    /// Whether the bike is drawn: only while it is up, since a switch away leaves it nowhere.
    pub fn bike_shown(&self) -> bool {
        self.up == Kind::Bike
    }

    /// [`Plane::inverted`] for the plane with the controller; never, with the bike up.
    pub fn inverted(&self, was: bool) -> bool {
        match (self.up, &self.plane) {
            (Kind::Biplane, Some(plane)) => plane.inverted(was),
            _ => false,
        }
    }

    /// Whether the plane's elevator answers at every bank (P69): the seat's biplane scheme, which the
    /// shell sets before each pass ([`Plane::every_bank`]). A garage with no plane has nothing to set.
    pub fn set_every_bank(&mut self, on: bool) {
        if let Some(plane) = &mut self.plane {
            plane.every_bank = on;
        }
    }

    /// Whether the plane's stick is read round and its pitch loop kept (P89): the seat's biplane
    /// scheme, set beside [`Garage::set_every_bank`] ([`Plane::round_stick`]).
    pub fn set_round_stick(&mut self, on: bool) {
        if let Some(plane) = &mut self.plane {
            plane.round_stick = on;
        }
    }

    /// Whether the plane reads the d-pad (P129, [`Plane::dpad`]): the seat's Markers switch off.
    pub fn set_dpad(&mut self, on: bool) {
        if let Some(plane) = &mut self.plane {
            plane.dpad = on;
        }
    }

    /// One simulation pass for whichever machine has the controller. With the bike up this is
    /// exactly [`Sim::step`] and nothing else, which is what keeps a `--vehicle bike` session the
    /// shell it was before P19. With the plane up the bike is not stepped at all, the plane flies on
    /// the pad `sim` polled, and the frame the rider reports is empty.
    pub fn step(&mut self, sim: &mut Sim, dt: F, controls: &Controls, world: &mut dyn World) -> rider::Frame {
        self.step_among(sim, dt, controls, world, Among::default())
    }

    /// [`Garage::step`] among the other seats (N22): the bike with their contacts and rivals
    /// ([`Sim::step_among`]), the plane with their bikes ([`Plane::step_among`]). Alone, it is
    /// [`Garage::step`] exactly.
    pub fn step_among(&mut self, sim: &mut Sim, dt: F, controls: &Controls, world: &mut dyn World, among: Among<'_>) -> rider::Frame {
        // The quad (MD37d) on the seat's controls as the bike's pad maps them; the track's path cars
        // run as they do under a car.
        if let (Kind::Atv, Some(atv)) = (self.up, self.atv.as_mut()) {
            sim.traffic.frame(dt, world);
            // Among the seats, with the mirrors of the bikes' strikes on its hull (MD179).
            atv.step_met(controls, dt, world, among.met.as_deref());
            return rider::Frame::default();
        }
        // MX vs. ATV's car (MD39c) on the seat's pad through the ride's bindings, as a car's.
        if let (Kind::MxvatvCar, Some(car)) = (self.up, self.mxvatv_car.as_mut()) {
            sim.traffic.frame(dt, world);
            car.step(sim.input.pad(0), sim.table(), dt, world);
            return rider::Frame::default();
        }
        if detour(self.up) {
            return self.drive_met(sim, dt, world, among.met);
        }
        match (self.up, &mut self.plane) {
            (Kind::Biplane, Some(plane)) => {
                // The track's path cars run on whichever machine is up (S81).
                let respawned = plane.step_traffic_shared(sim, dt, world, among.bikes, among.met, among.props);
                rider::Frame { respawned, ..rider::Frame::default() }
            }
            // The bike's ghost ticks inside its update (`Rider::frame`), so a bike the plane has the
            // controller from does not count its ghost down either.
            _ => match among.props {
                Some((props, seat)) => sim.step_shared(dt, controls, world, among.bump, among.rivals, props, seat),
                None => sim.step_among(dt, controls, world, among.bump, among.rivals),
            },
        }
    }

    /// [`Garage::step_among`] on the plane up to its frame (N22a1): the track's path cars, then
    /// [`Plane::ready`]. `None` but with the plane up, and then nothing ran. Among seats that share
    /// one prop set (S259a), the seat's traffic is [`game_sim::prop_seats::Shared::traffic`]'s, and
    /// the set waits for [`fly_together`].
    pub fn ready_plane(
        &mut self,
        sim: &mut Sim,
        dt: F,
        world: &mut dyn World,
        props: Option<&mut game_sim::prop_seats::Shared>,
    ) -> Option<Readied> {
        if detour(self.up) || self.up != Kind::Biplane {
            return None;
        }
        let plane = self.plane.as_mut()?;
        match props {
            Some(p) => p.traffic(sim, dt, world),
            None => sim.traffic.frame(dt, world),
        }
        plane.ready(sim, world)
    }

    /// The flight [`Garage::ready_plane`] readied, for [`fly_together`] to fly.
    pub fn readied_flight(&mut self) -> Option<&mut Flight> {
        self.plane.as_mut()?.flight.as_mut()
    }

    /// [`Garage::pass_among`] on the plane after its frame (N22a1): [`Plane::settle`], then the
    /// plane's markers if the seat has them on.
    pub fn settle_plane(
        &mut self,
        sim: &mut Sim,
        me: usize,
        spots: &[Spot],
        world: &mut dyn World,
        markers: bool,
        ready: Readied,
    ) -> (rider::Frame, Option<Did>) {
        let respawned = self.plane.as_mut().is_some_and(|p| p.settle(ready));
        let said = rider::Frame { respawned, ..rider::Frame::default() };
        let did = if markers { self.markers(sim, me, spots, &[], world) } else { None };
        (said, did)
    }
}

/// **The ride's flown planes' frames, together** (N22a1): every [`Plane::ready`]'d plane in one
/// [`flight::frames_together`], so they strike each other as the original's level node has its
/// planes meet — one dynamics step, their resolves interleaved substep by substep. One plane alone
/// flies its own [`Flight::frame_met`], as [`Plane::step_met`] does. Among the seats' one prop set
/// (S259a, `props`: the set and each plane's seat) they strike it as a lone plane does
/// ([`flight::frames_together_props`], [`Flight::frame_props`]); the set's step is
/// [`game_sim::prop_seats::Shared::finish`]'s.
pub fn fly_together(
    dt: F,
    fleet: &mut [flight::Fly<'_>],
    world: &mut dyn World,
    tables: &game_sim::ride::Tables,
    props: Option<(&mut game_sim::prop_set::PropSet, &[usize])>,
) {
    fly_together_in(dt, fleet, world, tables, props, None)
}

/// [`fly_together`] in the seats' set's collide pass (B34a): with its `movers`
/// ([`game_sim::prop_seats::Shared::set_in`]) a prop a plane wakes searches at once
/// ([`Flight::frame_props_in`], [`flight::frames_together_props_in`]).
pub fn fly_together_in(
    dt: F,
    fleet: &mut [flight::Fly<'_>],
    world: &mut dyn World,
    tables: &game_sim::ride::Tables,
    props: Option<(&mut game_sim::prop_set::PropSet, &[usize])>,
    movers: Option<&mut game_sim::prop_set::PropMovers>,
) {
    match (fleet, props, movers) {
        ([], ..) => {}
        ([one], None, _) => {
            let _ = one.flight.frame_met(dt, one.pad, world, tables, one.bikes, one.met.as_deref_mut());
        }
        ([one], Some((set, seats)), Some(movers)) => {
            let _ = one.flight.frame_props_in(dt, one.pad, world, tables, one.bikes, one.met.as_deref_mut(), set, seats[0], movers);
        }
        ([one], Some((set, seats)), None) => {
            let _ = one.flight.frame_props(dt, one.pad, world, tables, one.bikes, one.met.as_deref_mut(), set, seats[0]);
        }
        (fleet, props, movers) => {
            let _ = flight::frames_together_props_in(dt, fleet, world, tables, props, movers);
        }
    }
}

/// **A plane readied for its frame** (N22a1, [`Plane::ready`]): the pad it flies, whether the chord
/// put it back, whether it was wrecked going in, and the flight's own values the seat's scheme
/// stands in for during the frame ([`Plane::settle`] puts them back).
pub struct Readied {
    pub pad: game_sim::biplane::Pad,
    chord: bool,
    wrecked: bool,
    min_elevator: F,
    dead_zone: F,
    feed_forward: F,
    max_pitch_rate: F,
}

/// **The other seats, as one seat's step meets them** (N22, S224, S225): what split screen hands
/// each seat's pass, as the online ride does each seat's step — this seat's share of the tick's
/// rider-against-rider contacts ([`game_sim::rider_contact::Bump`]), the riders it can joust, and the
/// bikes in its plane's world. Empty, a seat steps as it does alone.
#[derive(Default)]
pub struct Among<'a> {
    pub bump: Option<&'a mut game_sim::rider_contact::Bump>,
    pub rivals: &'a [game_sim::ride::Rival],
    pub bikes: &'a [game_sim::flight_search::Bike],
    /// The bikes that struck its plane's hull this tick (N22a): their mirrors and chassis.
    pub met: Option<&'a mut flight::Met>,
    /// The seats' one prop set and this seat's place among them (S197c, [`game_sim::prop_seats`]):
    /// its bike strikes the set the others do.
    pub props: Option<(&'a mut game_sim::prop_seats::Shared, usize)>,
}

/// **The switch online** (N17): a seat's machine is a rollback input, and its plane is session state.
///
/// Online a seat's whole state is its [`Sim`], which the session saves, rolls back, hashes and sends:
/// so the plane a seat flies is the `Sim`'s own lane, [`Sim::plane`] — `None` on the bike — and not a
/// [`Garage`] beside it. What the player asks for travels in the seat's pad, one byte past the
/// original's ([`Wanted`]), and every machine switches the seat at the tick that byte first asks
/// for another machine than the one the seat is on ([`switch_lane`]), as P102's switch does offline.
/// The shell's garage only follows the lane for the picture ([`Garage::follow`]).
///
/// The byte says which machine the player wants, not that they pressed something: a pad ggrs has
/// to guess repeats the last one, and a guessed repeat of "the plane" is the plane already up.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Wanted {
    /// The machine the player last picked, `None` before they picked one (the seat stays on what
    /// it is on: an idle pad, an unplugged one, a peer's before its first).
    pub to: Option<Kind>,
    /// The seat's biplane scheme ([`Plane::every_bank`], [`Plane::round_stick`]): how its plane reads
    /// its stick is the seat's choice on its own machine, and a step on every machine must read it
    /// the same, so it rides in the same byte, a tick at a time.
    pub every_bank: bool,
    pub round_stick: bool,
    /// The seat's Markers switch is off (P129): its d-pad fires no marker and rides as the original's,
    /// on the bike and in the plane. A seat's own choice that every step must read the same, so it
    /// rides in the byte too; 0, an idle pad's, is markers on, as offline's default.
    pub dpad_rides: bool,
    /// The seat rides the new layout's reset chord (P67, `Controls::chord_together`): its two halves
    /// pressed together, so a clutch held on L1 and then R1 is a trick and not the put-back. A seat's
    /// own layout that every step must read the same, so it rides in the byte too; 0, an idle pad's,
    /// is the original's chord.
    pub together: bool,
    /// The seat's player has their pause open (P84): on every machine, from the tick the byte lands
    /// on, the seat is frozen where it is — not polled, not stepped, in no other bike's contacts —
    /// and drawn see-through, until a tick whose byte has it off. 0 rides, as an idle pad does.
    pub paused: bool,
}

impl Wanted {
    /// The byte: the machine in the low two bits and the top one (0 none, 1 the bike, 2 the biplane,
    /// 3 the buggy, 4 the monster truck, 5 the baja: S249, the cars past the two bits the bike and
    /// plane had, in the one bit left; 6 the seat's quad, MD152), then the two scheme bits, then the markers-off bit, then the
    /// together chord's, then the paused bit.
    pub fn byte(self) -> u8 {
        let to: u8 = match self.to {
            None => 0,
            Some(Kind::Bike) => 1,
            Some(Kind::Biplane) => 2,
            Some(Kind::Buggy) => 3,
            Some(Kind::Monster) => 4,
            Some(Kind::Baja) => 5,
            // Online flies no helicopter (P216): its pick is no pick.
            Some(Kind::Kiowa) => 0,
            // The quad (MD152): the seat's own, which every machine holds a copy of.
            Some(Kind::Atv) => 6,
            // Nor any MX vs. ATV car (MD39c): an offline addition.
            Some(Kind::MxvatvCar) => 0,
        };
        (to & 3) | (to >> 2) << 7 | (self.every_bank as u8) << 2 | (self.round_stick as u8) << 3 | (self.dpad_rides as u8) << 4 | (self.together as u8) << 5 | (self.paused as u8) << 6
    }

    /// [`Wanted::byte`] read back; a machine number this build does not know is no pick.
    pub fn of(byte: u8) -> Wanted {
        let to = match (byte & 3) | (byte >> 7) << 2 {
            1 => Some(Kind::Bike),
            2 => Some(Kind::Biplane),
            3 => Some(Kind::Buggy),
            4 => Some(Kind::Monster),
            5 => Some(Kind::Baja),
            6 => Some(Kind::Atv),
            _ => None,
        };
        Wanted { to, every_bank: byte & 4 != 0, round_stick: byte & 8 != 0, dpad_rides: byte & 16 != 0, together: byte & 32 != 0, paused: byte & 64 != 0 }
    }
}

/// The machine a seat's [`Sim`] is on online: the plane while its lane holds one, the car while it
/// holds a car (S249), the quad while it holds one (MD152).
pub fn lane_up(sim: &Sim) -> Kind {
    match (&sim.plane, &sim.car) {
        (Some(_), _) => Kind::Biplane,
        (None, Some(car)) => car_of(car.kind).unwrap_or(Kind::Bike),
        (None, None) if sim.quad.is_some() => Kind::Atv,
        (None, None) => Kind::Bike,
    }
}

/// The car [`Kind`] whose physics are `kind` (S249).
fn car_of(kind: game_sim::car::Kind) -> Option<Kind> {
    [Machine::Buggy, Machine::Monster, Machine::Baja].into_iter().find(|m| m.car_physics() == Some(kind))?.car_kind()
}

/// [`Garage::switch`] for a seat whose plane is its [`Sim::plane`] (N17): onto the plane, a copy of
/// `template` (the ride's biplane as built, never flown) put down where the bike is, landed and at
/// rest, into the lane; onto the bike, the bike stood under the plane and the lane emptied. The
/// same spawn as offline, which is the same [`Garage::switch`]; the flight is placed at once rather
/// than by the next step, which is the same thing a tick earlier in the same tick. `Err`, and nothing
/// moves, where offline refuses too, or there is no template to take the plane from.
pub fn switch_lane(to: Kind, template: Option<&Flight>, sim: &mut Sim, world: &mut dyn World) -> Result<Kind, String> {
    switch_lane_among(to, template, &[], sim, world)
}

/// [`switch_lane`] with the seat's `cars` (S249), its [`Lot::cars_for`] copies as built, never
/// driven: onto a car, the car taken as offline takes it ([`CarRide::take`]: in the seat's bay on its
/// own track, where the player is off it), into the seat's [`Sim::car`]; off one, the machine taken
/// spawned where the car is and the lane's car gone. The same [`Garage::switch`] as offline.
pub fn switch_lane_among(to: Kind, template: Option<&Flight>, cars: &[CarRide], sim: &mut Sim, world: &mut dyn World) -> Result<Kind, String> {
    switch_lane_quad(to, template, cars, None, sim, world)
}

/// [`switch_lane_among`] with the seat's `quad` (MD152), its copy of the quad as read at the ride's
/// start, never ridden: onto the quad, taken where the player is as offline takes it
/// ([`AtvRide::take`]), into the seat's [`Sim::quad`]; off it, the machine taken spawned where the
/// quad is and the lane's quad gone. The same [`Garage::switch`] as offline. `None`, a seat asking
/// for the quad stays where it is.
pub fn switch_lane_quad(
    to: Kind,
    template: Option<&Flight>,
    cars: &[CarRide],
    quad: Option<&AtvRide>,
    sim: &mut Sim,
    world: &mut dyn World,
) -> Result<Kind, String> {
    let up = lane_up(sim);
    if to == up {
        return Ok(to);
    }
    let plane = match sim.plane.take() {
        Some(f) => Some(Plane::around(f)),
        None => match template {
            Some(f) => Some(Plane::flying(Spawn { at: f.spawn_origin(), facing: f.spawn.1 }, f.clone())),
            None if to == Kind::Biplane => return Err("this ride has no biplane to take".into()),
            None => None,
        },
    };
    let wanted = |m: Machine| Some(m) == to.car() || Some(m) == up.car();
    let mut cars: Vec<CarRide> = cars.iter().filter(|c| wanted(c.machine)).cloned().collect();
    if let Some(lane) = sim.car.take() {
        if let Some(c) = cars.iter_mut().find(|c| c.machine.car_physics() == Some(lane.kind)) {
            let lane = *lane;
            c.driven = Some(lane.machine);
            c.struck = lane.struck;
        }
    }
    // The quad only where it is wanted or up, its lane's quad in it if it is out.
    let atv = match sim.quad.take() {
        Some(lane) => match quad {
            Some(q) => Some(lane_atv_of(*lane, q)),
            None => {
                sim.quad = Some(lane);
                return Err("this seat has no quad to leave".into());
            }
        },
        None => quad.filter(|_| to == Kind::Atv).cloned(),
    };
    let mut garage = Garage { up, plane, taken: true, cars, heli: None, atv, mxvatv_car: None, in_play: InPlay::default() };
    let result = garage.switch(to, sim, world);
    // Refused, the seat stays on what it was on, the lane as it was.
    let now = garage.up;
    if now == Kind::Atv
        && let Some(atv) = garage.atv.as_mut()
        && let Some(q) = atv.ridden.take()
    {
        let Quad { ride, segments, was_down, .. } = *q;
        sim.quad = Some(Box::new(game_sim::quad::Lane { ride, segments, was_down, taken_at: atv.taken_at, wrecks: atv.wrecks }));
    }
    if now == Kind::Biplane {
        let mut plane = garage.plane.take().expect("the switch keeps the plane");
        let spawn = plane.spawn;
        if let Some(f) = &mut plane.flight {
            f.reset(spawn.at, spawn.facing, &sim.tables.ride.acos);
        }
        sim.plane = plane.flight.take();
    }
    if let Some(m) = now.car() {
        if let Some(c) = garage.cars.iter_mut().find(|c| c.machine == m) {
            if let (Some(machine), Some(kind)) = (c.driven.take(), m.car_physics()) {
                sim.car = Some(Box::new(game_sim::car::Lane { kind, machine, struck: c.struck.take() }));
            }
        }
    }
    result
}

/// **One tick of a seat's car online** (S249): [`Garage::drive`] on the car in its [`Sim::car`]: the
/// track's path cars, then the car on the seat's pad, through `cars`' copy of it (the seat's
/// [`Lot::cars_for`], whose `.phy`, model and probe the car is stepped with). The bike is not
/// stepped. A seat not in a car does nothing; `false` then.
pub fn drive_lane(sim: &mut Sim, cars: &[CarRide], dt: F, world: &mut dyn World) -> bool {
    drive_lane_met(sim, cars, dt, world, None)
}

/// [`drive_lane`] among the riders' bikes (F23): `met`, the mirrors of their strikes on the car's
/// hull, filed after its own search and resolved against their chassis ([`CarRide::step_met`]), as
/// split screen's [`Garage::drive_met`] has them.
pub fn drive_lane_met(sim: &mut Sim, cars: &[CarRide], dt: F, world: &mut dyn World, met: Option<&mut flight::Met>) -> bool {
    let Some(lane) = sim.car.take() else { return false };
    let Some(template) = cars.iter().find(|c| c.machine.car_physics() == Some(lane.kind)) else {
        sim.car = Some(lane);
        return false;
    };
    let lane = *lane;
    let mut car = CarRide { driven: Some(lane.machine), struck: lane.struck, ..template.clone() };
    car.step_traffic(sim, dt, world, met);
    let kind = lane.kind;
    sim.car = car.driven.take().map(|machine| Box::new(game_sim::car::Lane { kind, machine, struck: car.struck.take() }));
    true
}

/// **One tick of an online seat's car markers** (F103c), after [`drive_lane_met`]: the offline
/// garage's [`Garage::car_markers`] on the car in its [`Sim::car`], through `cars`' copy of it (the
/// seat's [`Lot::cars_for`], whose bay a spawn's Up stands it in, else at the seat's bike start in
/// the ride's [`markers::Home`]). Everything it reads is in the seat's state or the session's pads,
/// so every machine places, puts back and spawns the same. Nothing out of a car.
pub fn lane_car_markers(sim: &mut Sim, cars: &[CarRide], me: usize, spots: &[Spot], riding: &[bool], world: &mut dyn World) -> Option<Did> {
    let lane = sim.car.take()?;
    let Some(template) = cars.iter().find(|c| c.machine.car_physics() == Some(lane.kind)) else {
        sim.car = Some(lane);
        return None;
    };
    let lane = *lane;
    let kind = lane.kind;
    let mut car = CarRide { driven: Some(lane.machine), struck: lane.struck, ..template.clone() };
    let did = car_ride_markers(&mut car, sim, me, spots, riding, world);
    sim.car = car.driven.take().map(|machine| Box::new(game_sim::car::Lane { kind, machine, struck: car.struck.take() }));
    did
}

/// **Seat `seat`'s car out among the riders' bikes** (F23): its hull ([`CarRide::hull`]) off its
/// lane, the mesh `cars`' copy of it (the seat's [`Lot::cars_for`]): `None` on the bike or the
/// plane, or for a car with no collision object or no hull mesh, which is in no bike's world.
pub fn lane_hull<'a>(sim: &Sim, cars: &'a [CarRide], seat: usize) -> Option<game_sim::rider_contact::Hull<'a>> {
    let lane = sim.car.as_ref()?;
    let template = cars.iter().find(|c| c.machine.car_physics() == Some(lane.kind))?;
    Some(lane.machine.hull(seat, template.hull.as_deref()?, lane.struck.as_ref()?))
}

/// Its body as a bike's resolve pushes it (F23, [`CarRide::flown`]), the copy nearest `from`.
pub fn lane_flown(sim: &Sim, seat: usize, from: Vf, world: &dyn World) -> Option<game_sim::rider_contact::Flown> {
    let lane = sim.car.as_ref()?;
    Some(lane.machine.flown(seat, lane.struck.as_ref()?, from, world))
}

/// The body a bike's resolve pushed, written back to the seat's car (F23, [`CarRide::pushed`]).
pub fn lane_pushed(sim: &mut Sim, by: &game_sim::rider_contact::Flown) {
    if let Some(lane) = sim.car.as_deref_mut()
        && let Some(c) = lane.struck.as_mut()
    {
        lane.machine.pushed(c, by);
    }
}

/// A seat's car from its lane (S249), as `cars` (its [`Lot::cars_for`]) has it: the copy of the
/// car the lane drives, out. `None` on the bike or the plane, or a car the seat has no copy of.
pub fn lane_car(sim: &Sim, cars: &[CarRide]) -> Option<CarRide> {
    let lane = sim.car.as_ref()?;
    let template = cars.iter().find(|c| c.machine.car_physics() == Some(lane.kind))?;
    Some(CarRide { driven: Some(lane.machine.clone()), struck: lane.struck.clone(), ..template.clone() })
}

/// A seat's quad from its lane (MD152) on its copy `quad` (the files and modifiers it was made on):
/// the [`AtvRide`] offline would hold with that quad out.
fn lane_atv_of(lane: game_sim::quad::Lane, quad: &AtvRide) -> AtvRide {
    let game_sim::quad::Lane { ride, segments, was_down, taken_at, wrecks } = lane;
    AtvRide { ridden: Some(Box::new(Quad { ride, segments, was_down, clips: None })), taken_at, wrecks, ..quad.clone() }
}

/// [`AtvRide::spot`] off a seat's lane (MD152): on the ground under the quad, upright, along its
/// heading flattened, stopped.
fn quad_spot(lane: &game_sim::quad::Lane, world: &mut dyn World) -> Spot {
    let m = lane.ride.bike.parts.scene.nodes[0].world;
    let (at, forward) = (Vf::new(m[3].x(), m[3].y(), m[3].z(), 1.0), Vf::new(m[2].x(), m[2].y(), m[2].z(), 0.0));
    let up = Vf::new(0.0, 1.0, 0.0, 0.0);
    let forward = level(forward).unwrap_or(Vf::new(0.0, 0.0, 1.0, 0.0));
    match ground_under(world, at) {
        Some(g) => Spot::still(Vf::new(at.x(), g, at.z(), 1.0), forward, up),
        None => Spot::still(at, forward, up),
    }
}

/// **One tick of a seat's quad online** (MD152): [`Garage::step_among`]'s quad on the quad in its
/// [`Sim::quad`]: the track's path cars, then the quad on the seat's `controls` (its bike's hands,
/// as offline), the bike not stepped. A seat not on its quad does nothing; `false` then.
pub fn ride_lane(sim: &mut Sim, controls: &Controls, dt: F, world: &mut dyn World) -> bool {
    ride_lane_met(sim, controls, dt, world, None)
}

/// [`ride_lane`] among the riders' bikes (MD173): `met`, the mirrors of their strikes on the quad's
/// hull and their chassis ([`AtvRide::step_met`]), as split screen's [`Garage::step_among`] has them.
pub fn ride_lane_met(sim: &mut Sim, controls: &Controls, dt: F, world: &mut dyn World, met: Option<&flight::Met>) -> bool {
    let Some(lane) = sim.quad.as_deref_mut() else { return false };
    sim.traffic.frame(dt, world);
    lane.ride.rest.clear();
    lane.ride.step_met(controls, dt, world, lane.segments, met);
    let down = lane.ride.down();
    if down && !lane.was_down {
        lane.wrecks += 1;
    }
    lane.was_down = down;
    true
}

/// What a seat's quad's record goes by to the other seats' quads' (N29): this plus the seat. The
/// original names a record by its address; any name no other record goes by will do, and 1 is the
/// name of a quad alone ([`game_sim::quad::Ride::step`]).
pub const QUAD_NAME: u32 = 0x0100_0000;

/// **A seat's quad among the other seats' quads** (N29, [`quads_abreast`]): its ride and trigger
/// segments, the seat's controls, the seat, its chassis' frame mesh (what the others' records
/// strike, [`AtvRide::hull`]), its riding `.col` (whose stored tree its pass strikes them with) and
/// the mirrors of the riders' bikes' strikes on its hull (MD179).
pub struct Abreast<'a> {
    pub ride: &'a mut game_sim::quad::Ride,
    pub segments: [[Vf; 2]; 4],
    pub controls: Controls,
    pub seat: usize,
    pub hull: &'a game_sim::track::Mesh,
    pub riding: &'a game_sim::track::Rays,
    pub met: Option<&'a flight::Met>,
}

/// **The seats' quads, one frame together** (N29): [`game_sim::quad::step_together_met`] in seat
/// order whatever order `quads` comes in, so every machine steps them alike: every record cleared,
/// every pass (each striking the others' hulls where they stand, the mirrors on the struck one's
/// record), one world step that pushes each where the others' resolution leaves it, then every
/// tail. Each record goes by [`QUAD_NAME`] plus its seat, and strikes with its riding `.col`'s
/// stored tree ([`game_sim::flight_search::Rays::of`]), so the hits file in the original's order.
/// What follows the step for each seat (its clips, its wreck count) is the caller's
/// ([`AtvRide::abreast_after`], [`lane_abreast_after`]).
pub fn quads_abreast(quads: &mut [Abreast<'_>], dt: F, world: &mut dyn World) {
    quads.sort_by_key(|a| a.seat);
    let trees: Vec<[game_sim::flight_search::Rays; 1]> = quads.iter().map(|a| [game_sim::flight_search::Rays::of(a.riding)]).collect();
    let mets: Vec<Option<&flight::Met>> = quads.iter().map(|a| a.met).collect();
    let mut among: Vec<game_sim::quad::Among<'_, _>> = quads
        .iter_mut()
        .zip(&trees)
        .map(|(a, trees)| {
            a.ride.rest.clear();
            let me = QUAD_NAME + a.seat as u32;
            game_sim::quad::Among { ride: &mut *a.ride, controls: a.controls, segments: a.segments, me, hull: a.hull, trees }
        })
        .collect();
    game_sim::quad::step_together_met(&mut among, &mets, dt, world);
}

/// A seat's quad online among the other seats' (N29, [`quads_abreast`]): its lane on its copy
/// `quad` (for the hull and the riding `.col`). `None` with no hull mesh: that quad is in no other
/// quad's world, and steps alone ([`ride_lane_met`]).
pub fn lane_abreast<'a>(lane: &'a mut game_sim::quad::Lane, quad: &'a AtvRide, controls: Controls, seat: usize, met: Option<&'a flight::Met>) -> Option<Abreast<'a>> {
    let hull = quad.hull.as_deref()?;
    Some(Abreast { segments: lane.segments, ride: &mut lane.ride, controls, seat, hull, riding: &quad.riding, met })
}

/// A lane's quad after [`quads_abreast`]: its wreck counted, as [`ride_lane_met`] counts it.
pub fn lane_abreast_after(lane: &mut game_sim::quad::Lane) {
    let down = lane.ride.down();
    if down && !lane.was_down {
        lane.wrecks += 1;
    }
    lane.was_down = down;
}

/// **A seat that starts the ride in the plane online** (N18): a copy of `template` (the ride's
/// biplane as built, never flown) into its [`Sim::plane`], standing in `bay`, the seat's own bay in
/// the lot. Offline a player whose ride setup picked the plane starts in it in their bay (P41,
/// [`Lot::plane`]), placed there by its first step; here it is placed before the first tick, which
/// is the same flight before the same first frame ([`switch_lane`] places its plane at once too).
pub fn start_lane(template: &Flight, bay: Spawn, sim: &mut Sim) {
    start_lane_on(template, bay, None, sim);
}

/// [`start_lane`] with the body's spot and up the original gives a file bay (B6, [`Lot::body_spot`]):
/// with one, the plane stands as an offline plane in the same bay does at its first step; without,
/// the model's origin on `bay`, world up.
pub fn start_lane_on(template: &Flight, bay: Spawn, body: Option<(Vf, Vf)>, sim: &mut Sim) {
    let mut plane = Plane::flying(bay, template.clone());
    if let Some(f) = &mut plane.flight {
        match body {
            Some((at, up)) => f.reset_body(at, bay.facing, up, &sim.tables.ride.acos),
            None => f.reset(bay.at, bay.facing, &sim.tables.ride.acos),
        }
    }
    sim.plane = plane.flight.take();
}

/// One tick of a seat's plane online (N17): [`Plane::step`] on the flight in its [`Sim::plane`], the
/// seat's pad and its biplane scheme, the bike not stepped. Whether the reset chord or a wreck's
/// recovery put the plane back this tick. A seat on the bike does nothing.
pub fn fly_lane(sim: &mut Sim, dt: F, wanted: Wanted, world: &mut dyn World) -> bool {
    fly_lane_among(sim, dt, wanted, world, &[])
}

/// [`fly_lane`] with the other seats' `bikes` in the plane's world (S225, [`Plane::step_among`]).
pub fn fly_lane_among(sim: &mut Sim, dt: F, wanted: Wanted, world: &mut dyn World, bikes: &[game_sim::flight_search::Bike]) -> bool {
    fly_lane_met(sim, dt, wanted, world, bikes, None)
}

/// [`fly_lane_among`] with the bikes that struck the seat's plane this tick (N22a, [`Plane::step_met`]).
pub fn fly_lane_met(
    sim: &mut Sim,
    dt: F,
    wanted: Wanted,
    world: &mut dyn World,
    bikes: &[game_sim::flight_search::Bike],
    met: Option<&mut flight::Met>,
) -> bool {
    fly_lane_shared(sim, dt, wanted, world, bikes, met, None)
}

/// [`fly_lane_met`] for seat `seat` of seats that share one prop set (S259,
/// [`Plane::step_traffic_shared`]).
pub fn fly_lane_shared(
    sim: &mut Sim,
    dt: F,
    wanted: Wanted,
    world: &mut dyn World,
    bikes: &[game_sim::flight_search::Bike],
    met: Option<&mut flight::Met>,
    shared: Option<(&mut game_sim::prop_seats::Shared, usize)>,
) -> bool {
    let Some(f) = sim.plane.take() else { return false };
    let mut plane =
        Plane { every_bank: wanted.every_bank, round_stick: wanted.round_stick, dpad: wanted.dpad_rides, ..Plane::around(f) };
    let respawned = plane.step_traffic_shared(sim, dt, world, bikes, met, shared);
    sim.plane = plane.flight.take();
    respawned
}

/// [`fly_lane_met`] up to the frame (N22a1): the track's path cars, then [`Plane::ready`] on the
/// seat's flight, which the plane holds until [`settle_lane`]. `None` on the bike. Among seats that
/// share one prop set (S259a), as [`Garage::ready_plane`].
pub fn ready_lane(
    sim: &mut Sim,
    dt: F,
    wanted: Wanted,
    world: &mut dyn World,
    props: Option<&mut game_sim::prop_seats::Shared>,
) -> Option<(Plane, Readied)> {
    let f = sim.plane.take()?;
    match props {
        Some(p) => p.traffic(sim, dt, world),
        None => sim.traffic.frame(dt, world),
    }
    let mut plane =
        Plane { every_bank: wanted.every_bank, round_stick: wanted.round_stick, dpad: wanted.dpad_rides, ..Plane::around(f) };
    match plane.ready(sim, world) {
        Some(ready) => Some((plane, ready)),
        None => {
            sim.plane = plane.flight.take();
            None
        }
    }
}

/// [`fly_lane_met`] after the frame (N22a1): [`Plane::settle`], the flight back in the seat's lane.
pub fn settle_lane(sim: &mut Sim, mut plane: Plane, ready: Readied) -> bool {
    let respawned = plane.settle(ready);
    sim.plane = plane.flight.take();
    respawned
}

/// **Where an online seat is**, for another player's marker Up onto them (P107): [`Garage::spot`]
/// for a seat whose plane is its [`Sim::plane`] — the plane as it flies (P141), or the ground under
/// it while it is on or near the ground, the bike's spot on the bike.
pub fn lane_spot(sim: &Sim, world: &mut dyn World) -> Spot {
    match &sim.plane {
        Some(f) => Garage { up: Kind::Biplane, plane: Some(Plane::around(f.clone())), taken: true, cars: Vec::new(), heli: None, atv: None, mxvatv_car: None, in_play: InPlay::default() }.spot(sim, world),
        None => match &sim.car {
            // In a car (S249), [`CarRide::spot`]'s: on the ground under it, upright, stopped.
            Some(car) => car_spot(&car.machine, world),
            // On the quad (MD152), [`AtvRide::spot`]'s, the same.
            None => match &sim.quad {
                Some(q) => quad_spot(q, world),
                None => Spot::of(&sim.rider),
            },
        },
    }
}

/// One tick of an online seat's plane markers (P107): [`Garage::markers`] on the flight in its
/// [`Sim::plane`]. An Up onto another player puts the plane where they are ([`arrive`]: beside their
/// plane, over a moving rider, landed by one at rest) and places its flight there at once, as
/// [`switch_lane`] does. Nothing on the bike.
pub fn lane_markers(sim: &mut Sim, me: usize, spots: &[Spot], riding: &[bool], world: &mut dyn World) -> Option<Did> {
    let mut f = sim.plane.take()?;
    let mut did = markers::fly(&mut sim.markers, &mut f, sim.input.pad(0), me, spots, riding, &sim.home, &sim.tables.ride.acos);
    if let Some(Did::Teleported(Pick::Player(p))) = did {
        let mut plane = Plane::around(f);
        if arrive(&mut plane, spots[p].clone(), world, &sim.tables.ride.acos).is_none() {
            did = Some(Did::Refused(Pick::Player(p)));
        }
        f = plane.flight.take().expect("the teleport keeps the flight");
    }
    sim.plane = Some(f);
    did
}

impl Garage {
    /// The shell's garage following a seat online (N17): the machine its [`Sim`]'s lane says is up,
    /// and the plane drawn where that flight is. The plane keeps this seat's livery and scheme. The
    /// machine now up when that changed (the shell snaps the camera onto it), `None` otherwise.
    pub fn follow(&mut self, sim: &Sim) -> Option<Kind> {
        let up = lane_up(sim);
        match (&sim.plane, &mut self.plane) {
            (Some(f), Some(plane)) => {
                plane.flight = Some(f.clone());
                plane.placed = true;
                plane.spawn = Spawn { at: f.spawn_origin(), facing: f.spawn.1 };
                plane.pose();
                self.taken = true;
            }
            // A seat this machine parked no plane for (a track with fewer bays than seats) is
            // still drawn in the one it flies, in the plain livery.
            (Some(f), None) => {
                self.plane = Some(Plane::around(f.clone()));
                self.taken = true;
            }
            (None, _) => {}
        }
        // The car the lane drives, drawn where it is (S249); the cars it does not, put away.
        for c in &mut self.cars {
            match sim.car.as_ref().filter(|l| c.machine.car_physics() == Some(l.kind)) {
                Some(l) => {
                    if c.driven.is_none() {
                        let at = l.machine.matrix.0[3];
                        c.taken_at = Vf::new(at.x(), at.y(), at.z(), 1.0);
                    }
                    c.driven = Some(l.machine.clone());
                    c.struck = l.struck.clone();
                }
                None => {
                    c.driven = None;
                    c.struck = None;
                }
            }
        }
        // The quad the lane rides, drawn where it is (MD152); none, put away.
        if let Some(atv) = self.atv.as_mut() {
            match sim.quad.as_deref() {
                Some(l) => {
                    let clips = atv.ridden.take().and_then(|q| q.clips);
                    atv.ridden = Some(Box::new(Quad { ride: l.ride.clone(), segments: l.segments, was_down: l.was_down, clips }));
                    (atv.taken_at, atv.wrecks) = (l.taken_at, l.wrecks);
                }
                None => atv.ridden = None,
            }
        }
        let was = std::mem::replace(&mut self.up, up);
        (was != up).then_some(up)
    }
}

// ---- the cars (S149e) ----------------------------------------------------------------------------

/// **One of a player's cars** (S149e): the buggy, the monster truck or the baja, its `.phy` and its
/// model off `machine.res`, the bay `machine.txt` parks this player's copy in, and the car itself
/// once the player has taken it ([`game_sim::car::Machine`]).
///
/// The switch takes it out of its bay (S245): a fresh car ([`game_sim::car::Machine::new`]) stood on
/// the ground where `machine.txt` parks it, at rest. Away from its own track it has no bay
/// ([`Machine::home`]) and the switch spawns it on the player as it spawns the plane (P102). The car
/// left goes, as the plane left does. Its bay is drawn see-through as the plane's and offered by the
/// pop-up ([`offer`]).
#[derive(Clone, Debug)]
pub struct CarRide {
    pub machine: Machine,
    /// The livery it wears, an index into [`Machine::models`] ([`livery`]).
    pub livery: usize,
    pub car: game_sim::car::Car,
    pub model: game_sim::car::CarModel,
    pub bay: Option<Spawn>,
    /// The car while it is out: from the switch onto it until the switch off.
    pub driven: Option<game_sim::car::Machine>,
    /// Where it was last taken (its origin).
    pub taken_at: Vf,
    /// Its collision object's ray probe, the car's `m.col` ([`game_sim::car::Kind::rays`]), and the
    /// object itself while the car is out (S229). A disc without the file leaves the car to its tires.
    pub rays: Option<game_sim::flight_search::Rays>,
    pub struck: Option<game_sim::car::Collision>,
    /// Its collidable mesh, the car's `f.col` ([`game_sim::car::Kind::hull`]): what the riders' bikes
    /// strike while it is out (F26). A disc without the file leaves the car out of their world.
    pub hull: Option<std::sync::Arc<game_sim::track::Mesh>>,
    /// The engine's shared smooth noise under the sound's pitch (S247), built off [`CarRide::rng`] on
    /// its first sample, as the original builds it off `rand()` wherever the session's generator
    /// stands then; kept from one take to the next, as the original's is for the session.
    pub noise: Option<game_sim::noise::SmoothNoise>,
    /// The generator the noise's tables are drawn from: the port's own seed, the session's `rand()`
    /// being the wall clock's.
    pub rng: game_sim::rng::Rng,
}

/// The seed of a car's [`CarRide::rng`]. The port's own number.
const CAR_NOISE_SEED: u32 = 0x0247_6361;

/// How far over the ground a car taken is stood, past where its tires' bottoms hang, feet: it drops
/// onto its springs from there. The port's own number.
const CAR_DROP: f32 = 0.5;

impl CarRide {
    /// Copy `copy` of `machine`, in its livery ([`livery`]), out of `machine.res` (`read` answers a
    /// member's bytes by name), parked at `bay`. An error for a machine that is no car, or a disc
    /// without the car's files.
    pub fn new(machine: Machine, copy: usize, bay: Option<Spawn>, read: &mut dyn FnMut(&str) -> Option<Vec<u8>>) -> Result<CarRide, String> {
        CarRide::for_players(machine, copy, 1, bay, read)
    }

    /// [`CarRide::new`] on a ride of `players`: with two or more its physics is built off the
    /// livery's split-screen model ([`Machine::physics_model`], B106), as the original's is.
    pub fn for_players(
        machine: Machine, copy: usize, players: usize, bay: Option<Spawn>, read: &mut dyn FnMut(&str) -> Option<Vec<u8>>,
    ) -> Result<CarRide, String> {
        let kind = machine.car_physics().ok_or_else(|| format!("{machine:?} is not a car"))?;
        let phy = read(kind.phy()).ok_or_else(|| format!("machine.res has no {}", kind.phy()))?;
        let name = format!("{}\\anim\\{}.psg", machine.dir(), machine.physics_model(livery(copy), players));
        let psg = read(&name).ok_or_else(|| format!("machine.res has no {name}"))?;
        let model = game_sim::car::CarModel::read(&psg).map_err(|e| format!("{name}: {e}"))?;
        let rays = read(kind.rays()).and_then(|col| match game_sim::track::Rays::parse(&col) {
            Ok(r) => Some(game_sim::flight_search::Rays::of(&r)),
            Err(e) => {
                eprintln!("car: {}: {e}", kind.rays());
                None
            }
        });
        let hull = read(kind.hull()).and_then(|col| match game_sim::track::Mesh::parse(&col) {
            Ok(m) => Some(std::sync::Arc::new(m)),
            Err(e) => {
                eprintln!("car: {}: {e}", kind.hull());
                None
            }
        });
        Ok(CarRide {
            machine,
            livery: livery(copy),
            car: game_sim::car::Car::read_bytes(&phy, kind),
            model,
            bay,
            driven: None,
            taken_at: Vf::default(),
            rays,
            struck: None,
            hull,
            noise: None,
            rng: game_sim::rng::Rng::from_seed(CAR_NOISE_SEED),
        })
    }

    /// How high the car's origin stands over the ground with its tires' bottoms on it and its springs
    /// unloaded, and [`CAR_DROP`] more. A tire's bottom is one radius under its node, where the car's
    /// suspension hangs it ([`game_sim::car::Wheel::drop`]); two radii stood each car a radius too
    /// high, and the drop spun a driven car's wheels up enough that over 100% Car acceleration held
    /// it on landing (P370a).
    pub fn rest_height(&self) -> f32 {
        let lowest = (0..4).map(|k| self.model.tire_nodes[k].y() - self.car.tires[k].radius.0).fold(f32::MAX, f32::min);
        CAR_DROP - lowest
    }

    /// The car taken: a fresh one, driven, standing in its bay where it has one (S245: where
    /// `machine.txt` parks it, along the bay's heading flattened, as the original's swap resets a
    /// machine to its spot), and otherwise at `spot`, along its heading flattened (or +z, where that
    /// points straight up or down); on the ground there either way. `None`, and nothing changes, with
    /// no ground there.
    pub fn take(&mut self, spot: &Spot, world: &mut dyn World) -> Option<()> {
        let (place, heading) = match self.bay {
            Some(bay) => (bay.at, bay.facing),
            None => (spot.at, spot.forward),
        };
        self.stand(place, heading, world)
    }

    /// A fresh car, driven, standing at rest on the ground under `place` along `heading` flattened
    /// (or +z, where that points straight up or down), its collision object there: what [`CarRide::take`]
    /// does in the bay, and a marker's Up onto the spawn or a player (P402). `None`, and nothing
    /// changes, with no ground there.
    pub fn stand(&mut self, place: Vf, heading: Vf, world: &mut dyn World) -> Option<()> {
        let ground = ground_under(world, place)?;
        let facing = level(heading).unwrap_or(Vf::new(0.0, 0.0, 1.0, 0.0));
        let up = Vf::new(0.0, 1.0, 0.0, 0.0);
        let at = Vf::new(place.x(), ground + self.rest_height(), place.z(), 1.0);
        let lift = game_sim::car::cofg_ai_lift(&self.car, facing, up);
        let at = at.merge(ps2_float::Dest::XYZ, at.add(lift));
        let mut m = game_sim::car::Machine::new(&self.car, &self.model, at, facing, up);
        m.drive(true);
        self.driven = Some(m);
        self.restrike(world);
        self.taken_at = at;
        Some(())
    }

    /// Its collision object built again where the car now is: after it is stood somewhere, or put
    /// back into a marker (P402), so the object's search starts there rather than where it was.
    pub fn restrike(&mut self, world: &mut dyn World) {
        let Some(m) = self.driven.as_ref() else { return };
        // The car's nose and up as its turn holds them: after a marker's put-back the stand's pair is
        // not to hand (S512).
        let turn = game_sim::math::quat_to_mat4(m.body.quat, m.body.position);
        self.struck = self.rays.clone().map(|rays| {
            let mut c = game_sim::car::collision_of_model(&self.car, &self.model, &m.body, turn.0[2], turn.0[1], rays);
            c.refresh(&m.body, world);
            c
        });
    }

    /// Its hull as the riders' bikes meet it while it is out (F26,
    /// [`game_sim::car::Machine::hull`]), for seat `seat`: `None` for a car not out, or with no
    /// collision object or no hull mesh.
    pub fn hull(&self, seat: usize) -> Option<game_sim::rider_contact::Hull<'_>> {
        let (m, c, mesh) = (self.driven.as_ref()?, self.struck.as_ref()?, self.hull.as_deref()?);
        Some(m.hull(seat, mesh, c))
    }

    /// Its body as a bike's resolve pushes it (F26, [`game_sim::car::Machine::flown`]), the copy
    /// nearest `from`.
    pub fn flown(&self, seat: usize, from: Vf, world: &dyn World) -> Option<game_sim::rider_contact::Flown> {
        let (m, c) = (self.driven.as_ref()?, self.struck.as_ref()?);
        Some(m.flown(seat, c, from, world))
    }

    /// The body a bike's resolve pushed, written back (F26, [`game_sim::car::Machine::pushed`]).
    pub fn pushed(&mut self, by: &game_sim::rider_contact::Flown) {
        if let (Some(m), Some(c)) = (self.driven.as_mut(), self.struck.as_mut()) {
            m.pushed(c, by);
        }
    }

    /// Where the car's origin is and which way it points: its frame's, once it has stepped.
    pub fn place(&self) -> Option<(Vf, Vf)> {
        let m = self.driven.as_ref()?;
        let at = m.matrix.0[3];
        let forward = m.matrix.0[2];
        Some((Vf::new(at.x(), at.y(), at.z(), 1.0), Vf::new(forward.x(), forward.y(), forward.z(), 0.0)))
    }

    /// What its engine voice reads while it is out (S247): the drivetrain's sound pitch and top revs,
    /// the gas after its rate limit, and where the body is and how fast it goes. Nothing for a car not
    /// out.
    pub fn engine_sound(&self) -> Option<EngineSound> {
        let m = self.driven.as_ref()?;
        let (at, _) = self.place()?;
        let v = m.body.velocity;
        Some(EngineSound {
            profile: self.machine.dir(),
            pitch: m.drivetrain.pitch.0,
            top: m.drivetrain.redline.0,
            throttle: m.controls.throttle.0,
            at: [at.x(), at.y(), at.z()],
            vel: [v.x(), v.y(), v.z()],
        })
    }

    /// What the shell says of it while it is out: how far it has gone from where it was taken, how
    /// fast, whether a tire is down and how upright it is.
    pub fn report(&self) -> Option<String> {
        let m = self.driven.as_ref()?;
        let (at, _) = self.place()?;
        let gone = (at.x() - self.taken_at.x()).hypot(at.z() - self.taken_at.z());
        let down = if m.grounded { "on its tires" } else { "off the ground" };
        Some(format!(
            "car: {} {gone:.1} ft from where it was taken, at {:.1}, {:.1}, {:.1}, {:.1} ft/s, {down}, up {:.3}",
            self.machine.section().to_ascii_lowercase(),
            at.x(),
            at.y(),
            at.z(),
            m.ground_speed.0,
            m.up.y()
        ))
    }

    /// The player in it, for whatever is put where they are: on the ground under the car, upright,
    /// along its heading flattened, stopped; the car's own place with no ground under it.
    pub fn spot(&self, world: &mut dyn World) -> Spot {
        let up = Vf::new(0.0, 1.0, 0.0, 0.0);
        let Some((at, forward)) = self.place() else {
            let bay = self.bay.unwrap_or(Spawn { at: Vf::new(0.0, 0.0, 0.0, 1.0), facing: Vf::new(0.0, 0.0, 1.0, 0.0) });
            return Spot::still(bay.at, bay.facing, up);
        };
        let forward = level(forward).unwrap_or(Vf::new(0.0, 0.0, 1.0, 0.0));
        match ground_under(world, at) {
            Some(g) => Spot::still(Vf::new(at.x(), g, at.z(), 1.0), forward, up),
            None => Spot::still(at, forward, up),
        }
    }
}

/// [`CarRide::spot`] of a car out, `m`.
fn car_spot(m: &game_sim::car::Machine, world: &mut dyn World) -> Spot {
    let up = Vf::new(0.0, 1.0, 0.0, 0.0);
    let (at, forward) = (m.matrix.0[3], m.matrix.0[2]);
    let at = Vf::new(at.x(), at.y(), at.z(), 1.0);
    let forward = level(Vf::new(forward.x(), forward.y(), forward.z(), 0.0)).unwrap_or(Vf::new(0.0, 0.0, 1.0, 0.0));
    match ground_under(world, at) {
        Some(g) => Spot::still(Vf::new(at.x(), g, at.z(), 1.0), forward, up),
        None => Spot::still(at, forward, up),
    }
}

impl CarRide {

    /// One frame of the car on `pad` through `table` (the ride's bindings): the stick steers and
    /// leans, the commands are the pedals ([`game_sim::car::Controls::input`]), then the car's step
    /// over `world`, against the world's objects through its collision object where it has one
    /// ([`game_sim::car::Machine::step_struck`]). The engine's sound pitch samples the shared smooth
    /// noise ([`CarRide::noise`]). Nothing for a car not out.
    pub fn step(&mut self, pad: &game_sim::input::Pad, table: &game_sim::bindings::Table, tables: &game_sim::ride::Tables, dt: F, world: &mut dyn World) {
        self.step_met(pad, &game_sim::input::AxisRange::PLAYER, table, tables, dt, world, None);
    }

    /// [`CarRide::step`] among the riders' bikes (F26): the mirrors of their strikes on its hull
    /// filed after its own search, and resolved against their chassis
    /// ([`game_sim::car::Machine::step_met`]). A car with no collision object meets nothing. The
    /// stick reads through `stick`, the rider's range (I8's experimental dead zone, or the original's).
    #[allow(clippy::too_many_arguments)]
    pub fn step_met(
        &mut self,
        pad: &game_sim::input::Pad,
        stick: &game_sim::input::AxisRange,
        table: &game_sim::bindings::Table,
        tables: &game_sim::ride::Tables,
        dt: F,
        world: &mut dyn World,
        met: Option<&mut flight::Met>,
    ) {
        use game_sim::input::Axis;
        let Some(m) = self.driven.as_mut() else { return };
        let stick = (pad.axis_through(Axis::LeftX, stick), pad.axis_through(Axis::LeftY, stick));
        m.controls.input(&self.car, stick, F::ZERO, m.ground_speed, m.side_slip, |c| table.value(pad, c));
        let (noise, rng) = (&mut self.noise, &mut self.rng);
        let mut sample = |t: F| noise.get_or_insert_with(|| game_sim::noise::SmoothNoise::build(rng)).at(t);
        match self.struck.as_mut() {
            // The parked cars in its met meet it (S499).
            Some(c) if met.as_deref().is_some_and(|m| !m.cars.is_empty()) => {
                let met = met.expect("checked");
                m.step_cars(&self.car, &mut Through(world), c, met, self.hull.as_deref(), dt, &tables.acos, &tables.curve, &mut sample);
            }
            Some(c) => m.step_met(&self.car, &mut Through(world), c, met, dt, &tables.acos, &tables.curve, &mut sample),
            None => m.step(&self.car, &mut Through(world), dt, &tables.acos, &tables.curve, &mut sample),
        }
        throw_at_edge(m, world, &mut self.rng);
    }
}

/// **The edge throw** (S337): a car its step found near the map's edge ([`game_sim::car::CarEvent::Thrown`])
/// is thrown back toward the middle and wrecked ([`game_sim::car::Machine::throw_back`]), drawing on
/// `rng`, the stand-in for the session's `rand()`. Run straight after the car's step, as the
/// original's wreck step ends its post.
fn throw_at_edge(m: &mut game_sim::car::Machine, world: &dyn World, rng: &mut game_sim::rng::Rng) {
    if m.event != Some(game_sim::car::CarEvent::Thrown) {
        return;
    }
    if let Some(area) = world.area() {
        m.throw_back(&area, rng);
    }
}

impl CarRide {
    /// **The track's path cars, then [`CarRide::step_met`] among the knockable props** (S335): the
    /// props held out of the traffic's frame ([`game_sim::traffic::Traffic::frame_held`]) while the
    /// car strikes and pushes them ([`game_sim::car::Machine::step_props`], the car the props' one
    /// striker), then their own step with the car's body as that striker, then the traffic's late
    /// half — as the plane's [`Plane::step_traffic`] has them. A track with no props, or a car with
    /// no collision object, is the traffic's frame and [`CarRide::step_met`].
    ///
    /// S499: and the Sim's parked cars (S485, [`Sim::parked_cars`]) meet it, as a flown plane's
    /// world has them (S489): handed to its step in its met ([`game_sim::car::Machine::step_cars`]),
    /// and back after, those that stepped to rest asleep. The Sim, not stepped while its car is up,
    /// frames them no other way. Held outside the Sim ([`Sim::parked_cars_held`]), split screen's
    /// shared copy is the caller's to hand.
    pub fn step_traffic(&mut self, sim: &mut Sim, dt: F, world: &mut dyn World, met: Option<&mut flight::Met>) {
        if sim.parked_cars_held || sim.parked_cars.is_empty() || self.struck.is_none() || self.driven.is_none() {
            return self.traffic_among(sim, dt, world, met);
        }
        let mut alone = flight::Met::default();
        let m = match met {
            Some(m) => m,
            None => &mut alone,
        };
        let awake = game_sim::car::cars_in_car(&mut sim.parked_cars, m);
        self.traffic_among(sim, dt, world, Some(&mut *m));
        let resting = game_sim::car::cars_from_car(&mut sim.parked_cars, m, &awake);
        sim.parked_cars_rest(&resting);
    }

    /// [`CarRide::step_traffic`] with whatever parked cars `met` holds.
    fn traffic_among(&mut self, sim: &mut Sim, dt: F, world: &mut dyn World, met: Option<&mut flight::Met>) {
        if sim.traffic.props.is_empty() || self.struck.is_none() || self.driven.is_none() {
            sim.traffic.frame(dt, world);
            self.step_met(sim.input.pad(0), &sim.phy.stick, sim.table(), &sim.tables.ride, dt, world, met);
            return;
        }
        use game_sim::input::Axis;
        let mut movers = sim.traffic.frame_held(dt, world);
        let mut set = std::mem::take(&mut sim.traffic.props);
        let (pad, table) = (sim.input.pad(0), sim.table());
        let (m, c) = (self.driven.as_mut().expect("checked"), self.struck.as_mut().expect("checked"));
        let stick = (pad.axis_through(Axis::LeftX, &sim.phy.stick), pad.axis_through(Axis::LeftY, &sim.phy.stick));
        m.controls.input(&self.car, stick, F::ZERO, m.ground_speed, m.side_slip, |k| table.value(pad, k));
        let (noise, rng) = (&mut self.noise, &mut self.rng);
        let mut sample = |t: F| noise.get_or_insert_with(|| game_sim::noise::SmoothNoise::build(rng)).at(t);
        let props = game_sim::car::CarProps { set: &mut set, me: 0, hull: self.hull.as_deref() };
        let tables = &sim.tables.ride;
        m.step_props_in(&self.car, &mut Through(world), c, met, props, &mut movers, dt, &tables.acos, &tables.curve, &mut sample);
        throw_at_edge(m, world, &mut self.rng);
        let mut weighed = game_sim::contact::Weighed { body: &mut m.body, mass: c.mass };
        let mut strikers = [game_sim::contact::Other { collider: &mut c.collider, side: game_sim::contact::Side::Body(&mut weighed) }];
        set.step_with(dt, &movers, &mut strikers);
        sim.traffic.props = set;
        sim.traffic.frame_late(dt, world);
    }
}

/// What a driven car's engine voice reads ([`CarRide::engine_sound`]).
#[derive(Clone, Copy, Debug)]
pub struct EngineSound {
    /// The machine's directory name, its `carengine.aud` profile.
    pub profile: &'static str,
    pub pitch: f32,
    pub top: f32,
    pub throttle: f32,
    pub at: [f32; 3],
    pub vel: [f32; 3],
}

/// A `dyn World` for the car's step, which takes its world by type: every query passed through.
struct Through<'a>(&'a mut dyn World);

impl World for Through<'_> {
    fn ground(&mut self, at: Vf) -> (Vf, Vf) {
        self.0.ground(at)
    }
    fn surface(&mut self, at: Vf) -> u8 {
        self.0.surface(at)
    }
    fn wheel_surface(&mut self, at: Vf) -> Option<u8> {
        self.0.wheel_surface(at)
    }
    fn solid(&mut self, bundle: &game_sim::collide::Bundle, record: &mut game_sim::collide::Record) -> bool {
        self.0.solid(bundle, record)
    }
    fn groups(&mut self, bundle: &game_sim::collide::Bundle, record: &mut game_sim::collide::Record) -> bool {
        self.0.groups(bundle, record)
    }
    fn crowded(&mut self, centre: Vf, radius: F) -> bool {
        self.0.crowded(centre, radius)
    }
    fn area(&self) -> Option<game_sim::biplane::Area> {
        self.0.area()
    }
    fn wrap(&self) -> [bool; 2] {
        self.0.wrap()
    }
    fn off_world(&self, at: Vf, margin: F) -> bool {
        self.0.off_world(at, margin)
    }
    fn keeps(&mut self, at: Vf) -> bool {
        self.0.keeps(at)
    }
    fn heightfield(&mut self) -> Option<Box<dyn game_sim::contact_search::Heightfield + '_>> {
        self.0.heightfield()
    }
    fn collision(&mut self) -> (Option<Box<dyn game_sim::contact_search::Heightfield + '_>>, Option<&game_sim::world::Props>) {
        self.0.collision()
    }
    fn wooded(
        &mut self,
    ) -> (Option<Box<dyn game_sim::contact_search::Heightfield + '_>>, Option<&game_sim::world::Props>, Option<&game_sim::eco::Trees>) {
        self.0.wooded()
    }
    fn wooded_near(
        &mut self,
        at: Vf,
    ) -> (Option<Box<dyn game_sim::contact_search::Heightfield + '_>>, Option<&game_sim::world::Props>, Option<&game_sim::eco::Trees>) {
        self.0.wooded_near(at)
    }
    fn near_set(&self, at: Vf) -> Option<[i32; 2]> {
        self.0.near_set(at)
    }
    fn moving(&mut self) -> Option<&mut game_sim::world::Props> {
        self.0.moving()
    }
}

/// The cars the disc has, the buggy, the monster truck and the baja, each in every livery (copy `n`
/// is livery `n`'s), those whose files `read` finds: what a [`Lot`] keeps ([`Lot::cars`]).
pub fn car_kit(read: &mut dyn FnMut(&str) -> Option<Vec<u8>>) -> Vec<CarRide> {
    car_kit_for(1, read)
}

/// [`car_kit`] for a ride of `players`: with two or more each car's physics off its split-screen
/// model ([`CarRide::for_players`], B106).
pub fn car_kit_for(players: usize, read: &mut dyn FnMut(&str) -> Option<Vec<u8>>) -> Vec<CarRide> {
    let mut out = Vec::new();
    for m in [Machine::Buggy, Machine::Monster, Machine::Baja] {
        for copy in 0..LIVERIES {
            match CarRide::for_players(m, copy, players, None, read) {
                Ok(c) => out.push(c),
                Err(e) => eprintln!("cars: {e}"),
            }
        }
    }
    out
}

impl Lot {
    /// Player `copy`'s cars: one of each car [`Lot::cars`] has, in their livery, parked in their bay.
    /// Each car's bay stood on the ground under it (S245), where the file's height is not: free07's
    /// `machine.txt` parks its bajas at a height of 0, under the dirt. The car stands on its tires
    /// with its springs unloaded ([`CarRide::rest_height`] less [`CAR_DROP`]) over the ground
    /// `ground` finds asked from [`PROBE`] over the spot, which is what a take stands it on; a spot
    /// off the map keeps the file's height. Bays without the car's files are left as they are.
    pub fn stand_cars(&mut self, ground: &mut dyn FnMut(Vf) -> (Vf, Vf)) {
        for bay in self.bays.iter_mut().filter(|b| b.machine.car_kind().is_some()) {
            let Some(car) = self.cars.iter().find(|c| c.machine == bay.machine) else { continue };
            let at = bay.spawn.at;
            let (on, _) = ground(Vf::new(at.x(), at.y() + PROBE, at.z(), 1.0));
            if on.y() > NO_GROUND {
                bay.spawn.at = Vf::new(at.x(), on.y() + car.rest_height() - CAR_DROP, at.z(), 1.0);
            }
        }
    }

    pub fn cars_for(&self, copy: usize) -> Vec<CarRide> {
        [Machine::Buggy, Machine::Monster, Machine::Baja]
            .into_iter()
            .filter_map(|m| {
                let mut car = self.cars.iter().filter(|c| c.machine == m).nth(livery(copy))?.clone();
                car.bay = self.bay(m, copy).map(|b| b.spawn);
                Some(car)
            })
            .collect()
    }
}

// --- the machines parked in play (P378) -----------------------------------------------------------

/// **The machines the original parks on a ride** (P378), in its order: its machine placement
/// (`research/oracle.txt`'s `machine_placement`) walks the first `[Machines] NumberOfMachines`
/// players, and player `i` on the plane is stood at `[Biplane<i+1>]` as their own; anyone else's
/// slot parks `[Machine<i+1>]`, its `Type` the machine. Every freeride track's file says 1, so a ride
/// on the bike parks one machine: free09's `[Machine1]` monster truck, the one recording2's moving
/// list holds (S461), not the `[<Type><n>]` bays a [`Lot`] stands, which the original spawns only for
/// a switch. Each with its slot `i`, which [`InPlay::settled`] leaves empty for a player starting on
/// the plane. A `Type` that is no machine is left out.
pub fn in_play(machine_txt: &[u8]) -> Vec<(usize, Machine, Spawn)> {
    let ini = Ini::parse_bytes(machine_txt);
    let n = ini.section("Machines").int("NumberOfMachines").unwrap_or(0).max(0) as usize;
    (0..n)
        .filter_map(|i| {
            let name = format!("Machine{}", i + 1);
            let word = ini.section(&name).text("Type")?.trim().to_string();
            let machine = Machine::ALL.into_iter().find(|m| m.section().eq_ignore_ascii_case(&word))?;
            Some((i, machine, Spawn::section(&ini, &name)?))
        })
        .collect()
}

/// How many frames a parked flier settles with nobody aboard (F80), at the load's frame time
/// ([`game_sim::car::LOAD_DT`]): R52's images are 300 emulator frames after "in game", 150 of the
/// game's. The original's fliers never sleep (their sleep thresholds are `0.3, 0.3, MAX..`), so they
/// are stepped every frame; the port stands each where this many leave it.
pub const FLIER_SETTLE_FRAMES: usize = 150;

/// **Where the original stores a parked flier** (F80, R52), and its up: its body's centre on the
/// ground under `at` (the world's ground query), or at the file's height where its section turns
/// `SetGroundHeight` off (`ground_height`, as free06's `[Machine1]` helicopter), lifted by its
/// model's bounds' centre ([`flight::spawn_lift`] of its `.psg`), as the machine factory raises a
/// plane's spot (S164); the up the ground's normal there. free10's plane is stored there bit for
/// bit; free06's helicopter 0.00003 ft under (its lift reads 5.88528 there, the model's box 5.885306).
/// `None` with no ground under it.
pub fn flier_spot(world: &mut dyn World, at: Vf, ground_height: bool, lift: F) -> Option<(Vf, Vf)> {
    let (on, normal) = world.ground(Vf::new(at.x(), at.y() + PROBE, at.z(), 1.0));
    let y = if ground_height { on.y() } else { at.y() };
    (on.y() > NO_GROUND).then(|| (flight::bay_spot(Vf::new(at.x(), y, at.z(), 1.0), lift), normal))
}

/// Each machine [`in_play`] parks, in its order: its section's `SetGroundHeight`, on unless the file
/// says otherwise (F80, [`flier_spot`]).
pub fn in_play_ground_heights(machine_txt: &[u8]) -> Vec<bool> {
    let ini = Ini::parse_bytes(machine_txt);
    let n = ini.section("Machines").int("NumberOfMachines").unwrap_or(0).max(0) as usize;
    (0..n)
        .filter_map(|i| {
            let name = format!("Machine{}", i + 1);
            let word = ini.section(&name).text("Type")?.trim().to_string();
            Machine::ALL.into_iter().find(|m| m.section().eq_ignore_ascii_case(&word))?;
            Spawn::section(&ini, &name)?;
            Some(ini.section(&name).flag("SetGroundHeight", true))
        })
        .collect()
}

/// **A parked helicopter, settled** (F80): built with its body's centre on `body_at` along `facing`
/// ([`KiowaRide::built`]), nobody aboard (unflown: the controller asks nothing of the rotor), and
/// stepped `frames` frames of `dt` on its own frame ([`game_sim::kiowa::Kiowa::tick`] over
/// [`game_sim::kiowa::Grounded`], its collision object searched first). What a crash test asks for
/// is left undone: a helicopter set down on its skids asks for nothing.
pub fn parked_heli(heli: &KiowaRide, body_at: Vf, facing: Vf, world: &mut dyn World, tables: &game_sim::ride::Tables, dt: F, frames: usize) -> Heli {
    let up = Vf::new(0.0, 1.0, 0.0, 0.0);
    let quat = game_sim::math::mat4_to_quat(&game_sim::math::basis(body_at, facing, up, true, false));
    let c = rotate(quat, heli.phy.mass_properties.cofg);
    let mut h = heli.built(Vf::new(body_at.x() - c[0], body_at.y() - c[1], body_at.z() - c[2], 1.0), facing, world);
    (h.ride.body.position, h.ride.body.last_position) = (body_at, body_at);
    h.ride.flown = false;
    h.collision.refresh(&h.ride.body, world);
    for _ in 0..frames {
        let movers = h.collision.search(&mut h.ride.body, world, dt);
        let mut ground = game_sim::kiowa::Grounded { collision: &mut h.collision, world: &mut *world, movers: &movers, rotor: &heli.phy.wreck_rotor.rays, asked: Vec::new() };
        h.kiowa.tick(&mut h.ride, &KIOWA_WORLD, None, &tables.curve, &tables.acos, &mut h.rng, dt, &mut ground);
    }
    h
}

/// **A parked plane, settled** (F80): `flight` stood with its body's centre on `body_at` along
/// `facing`, its up `up` ([`Flight::reset_body`], as its file bay stands it), nobody aboard
/// (unflown: the controls zero the pad), and stepped `frames` frames of `dt` ([`Flight::frame`]).
pub fn parked_plane(mut flight: Flight, body_at: Vf, facing: Vf, up: Vf, world: &mut dyn World, tables: &game_sim::ride::Tables, dt: F, frames: usize) -> Flight {
    flight.reset_body(body_at, facing, up, &tables.acos);
    flight.attitude.flown = false;
    for _ in 0..frames {
        flight.frame(dt, game_sim::biplane::Pad::default(), world, tables);
    }
    flight
}

/// **A flier [`in_play`] parks, settled** (F80): the helicopter or the plane off `machine.res`
/// (`read`; its `.phy`, ray probe, hull and model), stored at its spot ([`flier_spot`]) and
/// settled with nobody aboard ([`parked_heli`], [`parked_plane`]) for [`FLIER_SETTLE_FRAMES`]; the
/// answer its hull where its body then stands ([`game_sim::ai::parked_hull`]), what the AI riders
/// sweep, and a plane's whole flight as it settled, what a bike strikes (S494,
/// [`Sim::park_planes`]), or the helicopter's (S494a, [`Sim::park_helis`]: settled by
/// [`game_sim::parked_heli::ParkedHeli::settled`], the same as [`parked_heli`]). `None` for a car,
/// or with a file missing or no ground under the spot.
#[allow(clippy::type_complexity)]
pub fn parked_flier(
    m: Machine, spot: Spawn, ground_height: bool, read: &mut dyn FnMut(&str) -> Option<Vec<u8>>, world: &mut dyn World, tables: &game_sim::ride::Tables,
) -> Option<(game_sim::biplane::Body, game_sim::world::Prop, Option<Flight>, Option<game_sim::parked_heli::ParkedHeli>)> {
    let dt = F(game_sim::car::LOAD_DT);
    let (model, hull) = match m {
        Machine::Helicopter => (game_sim::kiowa::KIOWA_MODEL, game_sim::kiowa::KIOWA_HULL),
        Machine::Biplane => (flight::BIPLANE_MODEL, flight::HULL),
        _ => return None,
    };
    let lift = flight::spawn_lift(&read(model)?).map_err(|e| eprintln!("parked: {model}: {e}")).ok()?;
    let hull = game_sim::track::Mesh::parse(&read(hull)?).map_err(|e| eprintln!("parked: {hull}: {e}")).ok()?;
    let (at, normal) = flier_spot(world, spot.at, ground_height, lift)?;
    let (body, flight, heli) = match m {
        Machine::Helicopter => {
            let k = KiowaRide::new(&read(game_sim::kiowa::KIOWA_PHY)?, 0, None).with_rays(&read(game_sim::kiowa::KIOWA_RAYS)?);
            let heli = game_sim::parked_heli::ParkedHeli::settled(&k.phy, k.rays, hull.clone(), at, spot.facing, world, tables, dt, FLIER_SETTLE_FRAMES);
            (heli.ride.body, None, Some(heli))
        }
        _ => {
            let rays = game_sim::track::Rays::parse(&read(game_sim::flight_search::BIPLANE_RAYS)?).ok()?;
            let plane = game_sim::phy::Plane::read_bytes(&read(game_sim::phy::BIPLANE_PHY)?);
            let flight = Flight::new(&plane).with_rays(game_sim::flight_search::Rays::of(&rays)).with_hull(hull.clone());
            let flight = parked_plane(flight, at, spot.facing, normal, world, tables, dt, FLIER_SETTLE_FRAMES);
            (flight.body, Some(flight), None)
        }
    };
    Some((body, game_sim::ai::parked_hull(hull, &body), flight, heli))
}

/// **The parked machines in a seat's Sim** (P378, P380): each car [`in_play`] parks, settled where it
/// was parked ([`game_sim::car::Parked`]), and which machine it is; [`InPlay::hand_to`] parks those
/// nobody drives in a Sim ([`Sim::park_cars`]): a ridden bike strikes, wakes and pushes them, and
/// [`Sim::parked`], what its AI riders' feelers sweep, holds their hulls where they rest.
///
/// The fliers (free06's helicopter, free10's plane; F80, [`InPlay::with_fliers`]) are settled once
/// ([`parked_flier`]) and their hulls handed to [`Sim::parked`] after the cars'
/// ([`Sim::park_cars_and_fliers`]), for the AI riders. A bike strikes and pushes the plane too
/// (S494, [`Sim::park_planes`]; split screen's too, S494b), and the helicopter (S494a,
/// [`Sim::park_helis`]; split screen's too, S494c).
#[derive(Clone, Debug, Default)]
pub struct InPlay {
    /// The cars as the load settled them.
    parked: std::sync::Arc<[(Kind, game_sim::car::Parked)]>,
    /// The fliers as the load settled them (F80): each one's hull and its body where it came to rest
    /// ([`game_sim::ai::parked_hull`] of the two what the Sim is handed), and a plane's flight (S494).
    fliers: std::sync::Arc<[(Kind, game_sim::track::Mesh, game_sim::biplane::Body, Option<Flight>)]>,
    /// Each flier's helicopter as the load settled it (S494a), in `fliers`' order: `None` for a plane.
    helis: std::sync::Arc<[Option<game_sim::parked_heli::ParkedHeli>]>,
    /// Each one as this seat's Sim last held it (S494a), as `kept_planes` for the planes.
    kept_helis: Vec<Option<game_sim::parked_heli::ParkedHeli>>,
    /// Each car as this seat's Sim last held it (P380), once it has been handed one: where a car taken
    /// out of the Sim while a player drives its kind is put back from.
    kept: Vec<game_sim::car::Parked>,
    /// Each flier's plane as this seat's Sim last held it (S494), as `kept` for the cars.
    kept_planes: Vec<Option<Flight>>,
    /// Which of them the Sim was last handed, once it has been.
    handed: Option<Vec<bool>>,
    /// Each car's put-back query state for its safe-spot recorder (S501, [`InPlay::record`]), and
    /// whether this seat's driving has recorded into its store this ride.
    caches: Vec<Option<Box<game_sim::back_search::Cache>>>,
    recorded: Vec<bool>,
    /// A race (S501): its cars do not record. The original's car in a race holds an activity and
    /// takes the recorder's other branch, which is not ported.
    pub racing: bool,
}

impl InPlay {
    /// The cars of `spots` ([`in_play`]) settled where they are parked, built off `machine.res`
    /// (`read` answers a member's bytes by name, [`CarRide::new`]) in the file's livery: spawned over
    /// `world`'s ground and stepped with nobody in them until their bodies sleep, as the load leaves
    /// them ([`game_sim::car::Parked::settled`]). A slot whose player starts on the plane (`flying`)
    /// parks nothing; a car without its files, its `m.col` or its `f.col` is left out, as are the
    /// fliers ([`InPlay::with_fliers`] parks those).
    pub fn settled(
        spots: &[(usize, Machine, Spawn)], flying: &[bool], read: &mut dyn FnMut(&str) -> Option<Vec<u8>>, world: &mut dyn World,
        tables: &game_sim::ride::Tables,
    ) -> InPlay {
        InPlay::settled_after(spots, flying, read, world, tables, 0)
    }

    /// **The same after `restarts` pause-menu Restarts of the ride** (S500): each car put back that
    /// many times more ([`game_sim::car::Parked::settled_after`]), so it is turned by its store
    /// squared once more each time, as the original's world reset leaves it. The fliers' actor
    /// reset leaves them alone (R67).
    pub fn settled_after(
        spots: &[(usize, Machine, Spawn)], flying: &[bool], read: &mut dyn FnMut(&str) -> Option<Vec<u8>>, world: &mut dyn World,
        tables: &game_sim::ride::Tables, restarts: usize,
    ) -> InPlay {
        InPlay::settled_from(spots, flying, read, world, tables, restarts, &[])
    }

    /// **The same after a Restart from the stores the last ride ended with** (S501,
    /// [`InPlay::stores`]): a car with one in `carried` is put back from it once
    /// ([`game_sim::car::Parked::settled_from`]), so a car driven off and recorded somewhere comes
    /// back there; one without is put back `restarts` times from the load's.
    pub fn settled_from(
        spots: &[(usize, Machine, Spawn)], flying: &[bool], read: &mut dyn FnMut(&str) -> Option<Vec<u8>>, world: &mut dyn World,
        tables: &game_sim::ride::Tables, restarts: usize, carried: &[(Kind, game_sim::car::Store)],
    ) -> InPlay {
        InPlay::settled_for(1, spots, flying, read, world, tables, restarts, carried)
    }

    /// **The same on a ride of `players`** (B106): with two or more, each car's physics is built
    /// off its split-screen model ([`CarRide::for_players`]), as the original's split screen
    /// builds R53's truck off `monstertruck_ss` (R69).
    #[allow(clippy::too_many_arguments)]
    pub fn settled_for(
        players: usize, spots: &[(usize, Machine, Spawn)], flying: &[bool], read: &mut dyn FnMut(&str) -> Option<Vec<u8>>, world: &mut dyn World,
        tables: &game_sim::ride::Tables, restarts: usize, carried: &[(Kind, game_sim::car::Store)],
    ) -> InPlay {
        // Each car takes the carried store of its own place among the cars of its kind.
        let mut seen: Vec<Kind> = Vec::new();
        let parked = spots
            .iter()
            .filter(|(slot, ..)| !flying.get(*slot).copied().unwrap_or(false))
            .filter_map(|&(_, m, spot)| {
                let kind = m.car_kind()?;
                let c = CarRide::for_players(m, 0, players, None, read).map_err(|e| eprintln!("parked: {e}")).ok()?;
                let (Some(rays), Some(hull)) = (c.rays, c.hull) else {
                    eprintln!("parked: {} has no collision files, not parked", m.section());
                    return None;
                };
                let car = std::sync::Arc::new(c.car);
                let nth = seen.iter().filter(|k| **k == kind).count();
                seen.push(kind);
                let store = carried.iter().filter(|(k, _)| *k == kind).nth(nth).map(|(_, s)| *s);
                let p = game_sim::car::Parked::settled_from(car, &c.model, rays, hull, world, spot.at, spot.facing, &tables.acos, &tables.curve, restarts, store);
                Some((kind, p))
            })
            .collect();
        InPlay { parked, ..InPlay::default() }
    }

    /// **The same with the fliers of `spots`** (F80): each helicopter or plane settled with nobody
    /// aboard ([`parked_flier`]), its section's `SetGroundHeight` the same place in `ground_heights`
    /// ([`in_play_ground_heights`]; on past them). A slot whose player starts on the plane (`flying`)
    /// parks nothing, as for the cars; a flier without its files or ground under it is left out.
    pub fn with_fliers(
        mut self, spots: &[(usize, Machine, Spawn)], ground_heights: &[bool], flying: &[bool], read: &mut dyn FnMut(&str) -> Option<Vec<u8>>,
        world: &mut dyn World, tables: &game_sim::ride::Tables,
    ) -> InPlay {
        let (fliers, helis): (Vec<_>, Vec<_>) = (spots.iter().enumerate())
            .filter(|(_, (slot, m, _))| m.car_kind().is_none() && !flying.get(*slot).copied().unwrap_or(false))
            .filter_map(|(i, &(_, m, spot))| {
                let (body, hull, flight, heli) = parked_flier(m, spot, ground_heights.get(i).copied().unwrap_or(true), read, world, tables)?;
                Some(((m.kind()?, hull.mesh, body, flight), heli))
            })
            .unzip();
        (self.fliers, self.helis) = (fliers.into(), helis.into());
        self
    }

    /// How many machines are parked.
    pub fn len(&self) -> usize {
        self.parked.len()
    }

    /// Where machine `k` rests: its node's origin.
    pub fn at(&self, k: usize) -> Option<(Kind, Vf)> {
        self.parked.get(k).map(|(kind, p)| (*kind, p.rest.0[3]))
    }

    /// The machines [`InPlay::hand_to`] last parked in the Sim, in [`Sim::parked_cars`]' order (F72):
    /// what the shell draws each of them as. Empty before it has handed any.
    pub fn handed(&self) -> Vec<Machine> {
        let Some(on) = &self.handed else { return Vec::new() };
        (self.parked.iter().zip(on)).filter(|(_, on)| **on).filter_map(|((kind, _), _)| kind.car()).collect()
    }

    /// The same machines, not yet handed to any Sim: what a seat's garage starts with.
    pub fn fresh(&self) -> InPlay {
        InPlay {
            parked: std::sync::Arc::clone(&self.parked),
            fliers: std::sync::Arc::clone(&self.fliers),
            helis: std::sync::Arc::clone(&self.helis),
            racing: self.racing,
            ..InPlay::default()
        }
    }

    /// **The safe-spot recorder of a car `kind` a player drives** (S501, R68,
    /// [`game_sim::car::Store::record`]): from its root node's `place` and `nose`, into the store of
    /// the parked copy of it, which is out of the Sim while it is driven and goes back to it with
    /// the store. The original's car keeps recording while it holds the human's score card, which
    /// the switch off it takes away (the switch gives it the spare slot's card, none in free ride),
    /// so a car left rolling records no more. `true` when it stored; a kind not parked here stores
    /// nothing.
    pub fn record(&mut self, kind: Kind, place: Vf, nose: Vf, world: &mut dyn World, curve: &game_sim::camera::CurveTable) -> bool {
        let Some(k) = self.parked.iter().position(|(c, _)| *c == kind).filter(|_| !self.racing) else { return false };
        if self.kept.len() != self.parked.len() {
            self.kept = self.parked.iter().map(|(_, p)| p.clone()).collect();
        }
        self.caches.resize(self.parked.len(), None);
        self.recorded.resize(self.parked.len(), false);
        let stored = self.kept[k].store.record(&mut self.caches[k], place, nose, world, curve);
        self.recorded[k] |= stored;
        stored
    }

    /// Each car's put-back store as this seat holds it ([`game_sim::car::Parked::store`]), and
    /// whether its driving recorded into it this ride ([`InPlay::record`]): what a Restart puts the
    /// cars back from ([`InPlay::settled_from`]).
    pub fn stores(&self) -> Vec<(Kind, game_sim::car::Store, bool)> {
        (self.parked.iter().enumerate())
            .map(|(k, (kind, p))| (*kind, self.kept.get(k).map_or(p.store, |p| p.store), self.recorded.get(k).copied().unwrap_or(false)))
            .collect()
    }

    /// **`sim`'s parked cars** ([`Sim::park_cars`], P380): every one but those a player is up on
    /// (`driven`, every seat's machine), which the original's player has taken out of its spot, and
    /// back once they leave it, as the Sim last held it (struck, pushed or asleep). Only when that
    /// changes; a ride that parks nothing leaves the Sim alone. The fliers' hulls follow the cars'
    /// in [`Sim::parked`] (F80, [`Sim::park_cars_and_fliers`]), but for a flier whose kind a player
    /// is up on.
    ///
    /// The shown planes go to [`Sim::park_planes`] too (S494), as the Sim last held them, as for the
    /// cars; split screen's seats share one copy of them as of the cars (S494b, `World::planes_out`).
    /// The shown helicopters go to [`Sim::park_helis`] the same (S494a), split screen's seats sharing
    /// one copy of them too (S494c, `World::helis_out`).
    pub fn hand_to(&mut self, sim: &mut Sim, driven: &[Kind]) {
        if self.parked.is_empty() && self.fliers.is_empty() {
            return;
        }
        let cars = self.parked.len();
        let shown: Vec<bool> = (self.parked.iter().map(|(kind, _)| kind).chain(self.fliers.iter().map(|(kind, ..)| kind))).map(|kind| !driven.contains(kind)).collect();
        if self.handed.as_ref() == Some(&shown) {
            return;
        }
        if self.kept.len() != self.parked.len() {
            self.kept = self.parked.iter().map(|(_, p)| p.clone()).collect();
        }
        if self.kept_planes.len() != self.fliers.len() {
            self.kept_planes = self.fliers.iter().map(|(.., f)| f.clone()).collect();
        }
        if self.kept_helis.len() != self.helis.len() {
            self.kept_helis = self.helis.to_vec();
        }
        // What the Sim did to the cars it held since it was last handed them, kept for their return.
        if let Some(was) = &self.handed {
            let held: Vec<usize> = (0..cars).filter(|&k| was[k]).collect();
            if held.len() == sim.parked_cars.len() {
                for (k, p) in held.into_iter().zip(std::mem::take(&mut sim.parked_cars)) {
                    self.kept[k] = p;
                }
            }
            // And to the planes (S494).
            let held: Vec<usize> = (0..self.fliers.len()).filter(|&k| was[cars + k] && self.kept_planes[k].is_some()).collect();
            if held.len() == sim.parked_planes.len() {
                for (k, p) in held.into_iter().zip(std::mem::take(&mut sim.parked_planes)) {
                    self.kept_planes[k] = Some(p);
                }
            }
            // And to the helicopters (S494a).
            let held: Vec<usize> = (0..self.kept_helis.len()).filter(|&k| was[cars + k] && self.kept_helis[k].is_some()).collect();
            if held.len() == sim.parked_helis.len() {
                for (k, h) in held.into_iter().zip(std::mem::take(&mut sim.parked_helis)) {
                    self.kept_helis[k] = Some(h);
                }
            }
        }
        let fliers = (self.fliers.iter().zip(&shown[cars..])).filter(|(_, on)| **on).map(|((_, hull, body, _), _)| game_sim::ai::parked_hull(hull.clone(), body));
        sim.park_cars_and_fliers((self.kept.iter().zip(&shown)).filter(|(_, on)| **on).map(|(p, _)| p.clone()).collect(), fliers);
        let handed = (self.kept_planes.iter().zip(&shown[cars..])).filter(|(_, on)| **on).filter_map(|(p, _)| p.clone()).collect();
        sim.park_planes(handed);
        let handed = (self.kept_helis.iter().zip(&shown[cars..])).filter(|(_, on)| **on).filter_map(|(h, _)| h.clone()).collect();
        sim.park_helis(handed);
        self.handed = Some(shown);
    }
}

impl Garage {
    /// The car up, if one is.
    pub fn car_up(&self) -> Option<&CarRide> {
        let m = self.up.car()?;
        self.cars.iter().find(|c| c.machine == m)
    }

    /// The body a bike's resolve pushed (F26), written back to the machine it is: the quad up (MD179),
    /// the car up, or else the plane ([`Garage::plane_pushed`]).
    pub fn hull_pushed(&mut self, by: &game_sim::rider_contact::Flown) {
        // The quad up (MD179), whose body the flown copy carries.
        if by.quad.is_some() {
            if let Some(atv) = self.atv.as_mut().filter(|_| self.up == Kind::Atv) {
                atv.pushed(by);
            }
            return;
        }
        let m = self.up.car();
        match self.cars.iter_mut().find(|c| Some(c.machine) == m) {
            Some(car) => car.pushed(by),
            None => self.plane_pushed(by),
        }
    }

    /// [`Garage::switch`] onto or off a car (S149e): the machine taken spawned where the player is
    /// ([`Garage::spot`]), the car left gone. Onto the bike from a car, the bike stands on the ground
    /// under it; onto the plane, the plane is landed there.
    fn switch_car(&mut self, to: Kind, sim: &mut Sim, world: &mut dyn World) -> Result<Kind, String> {
        let from = self.spot(sim, world);
        match to.car() {
            Some(m) => {
                let car = self.cars.iter_mut().find(|c| c.machine == m).ok_or_else(|| format!("this ride has no {}", to.name()))?;
                car.take(&from, world).ok_or("there is no ground here to stand the car on")?;
            }
            None if to == Kind::Biplane => {
                let plane = self.plane.as_mut().ok_or("this ride has no biplane")?;
                land(plane, from, world).ok_or("there is no ground under the car to land the plane on")?;
                self.taken = true;
            }
            None if to == Kind::Kiowa => {
                let heli = self.heli.as_mut().ok_or("this ride has no helicopter")?;
                heli.take(&from, world).ok_or("there is no ground here to stand the helicopter on")?;
            }
            None if to == Kind::MxvatvCar => {
                let car = self.mxvatv_car.as_mut().ok_or("this ride has no MX vs. ATV car")?;
                car.take(&from, world).ok_or("there is no ground here to stand the car on")?;
            }
            None if to == Kind::Atv => {
                let atv = self.atv.as_mut().ok_or("this ride has no quad")?;
                atv.take(&from, world).ok_or("there is no ground here to stand the quad on")?;
            }
            None => sim.rider.teleport_to(from),
        }
        let left = self.up.car();
        if let Some(c) = self.cars.iter_mut().find(|c| Some(c.machine) == left) {
            c.driven = None;
            c.struck = None;
        }
        if let (Kind::Kiowa, Some(heli)) = (self.up, self.heli.as_mut()) {
            heli.flown = None;
        }
        if let (Kind::Atv, Some(atv)) = (self.up, self.atv.as_mut()) {
            atv.ridden = None;
        }
        if let (Kind::MxvatvCar, Some(car)) = (self.up, self.mxvatv_car.as_mut()) {
            car.ridden = None;
        }
        sim.rider.trick_lost();
        self.up = to;
        sim.markers.up(markers_of(to));
        Ok(to)
    }

    /// One pass of the car up: the track's path cars, then the car on the seat's pad. The bike is
    /// not stepped, and the frame the rider reports is empty.
    /// With a car up, `met` is the riders' bikes that struck its hull this tick (F26,
    /// [`CarRide::step_met`]).
    fn drive_met(&mut self, sim: &mut Sim, dt: F, world: &mut dyn World, met: Option<&mut flight::Met>) -> rider::Frame {
        // The helicopter strikes the knockable props in the traffic's frame too (S471).
        if let (Kind::Kiowa, Some(heli)) = (self.up, self.heli.as_mut()) {
            heli.step_traffic(sim, dt, world);
            return rider::Frame::default();
        }
        let m = self.up.car();
        match self.cars.iter_mut().find(|c| Some(c.machine) == m) {
            // The car strikes the knockable props in the traffic's frame (S335).
            Some(car) => {
                car.step_traffic(sim, dt, world, met);
                // Its safe spot (S501): the car's post and the score manager each record it, from
                // its root node's place and nose.
                if let Some(d) = &car.driven {
                    let node = game_sim::wreck_bike::node_of(&d.body);
                    for _ in 0..2 {
                        self.in_play.record(self.up, node.origin, node.rows[2], world, &sim.tables.ride.curve);
                    }
                }
            }
            None => sim.traffic.frame(dt, world),
        }
        rider::Frame::default()
    }
}

// ---- the Kiowa (P216) ----------------------------------------------------------------------------

/// The helicopter's body's inverse inertia, as the original holds it once the helicopter is built
/// (C14's start state, `c14-kiowa` in `context/states/`): the
/// original works it out of the model's box, which `game_sim` does not read, so the built value is
/// carried, as [`flight`]'s plane carries its own.
/// The same as the Sim's parked helicopter carries ([`game_sim::kiowa::BUILT_INV_INERTIA`], S494a).
const KIOWA_INV_INERTIA: Vf = game_sim::kiowa::BUILT_INV_INERTIA;

/// The collective's filter as the constructor builds it (value 0.5, time 1).
const KIOWA_FILTER: game_sim::kiowa::Filter = game_sim::kiowa::BUILT_FILTER;

/// The engine's dynamics world the helicopter is stepped in: the plane's, 115 substeps a second.
const KIOWA_WORLD: game_sim::biplane::World = game_sim::kiowa::WORLD;

/// The helicopter's body's inertia tensor as the built helicopter holds it (the body's `+0x110` in
/// C14's start state), which its collision object's response is tuned by
/// ([`game_sim::kiowa::Collision::new`]); the inverse is [`KIOWA_INV_INERTIA`].
const KIOWA_INERTIA: Vf = game_sim::kiowa::BUILT_INERTIA;

/// How far over the ground a helicopter taken is stood, feet: it settles onto its skids from there.
/// The port's own number.
const KIOWA_DROP: f32 = 0.25;

/// The world round a flown helicopter for [`game_sim::kiowa::Kiowa::tick`]: the original's ground
/// (C14a's [`game_sim::kiowa::Grounded`]: [`game_sim::contact::resolve`] on the collision record,
/// its touching flag and entries, the rotor's wreck rays' ends in the ground for the strike), and what
/// the crash test asks for done as the original's MX helicopter does it (S220a1's
/// [`game_sim::kiowa::Wreckage::act`]): the wreck (the reason, the body's damping, inertia and wreck
/// gravity, the blades thrown with their three `rand()`s each, the nodes swapped), and the put-back
/// (the body stood still at its place, the unwreck, the spawn copied over the place).
struct KiowaAround<'a> {
    ground: game_sim::kiowa::Grounded<'a>,
    wreckage: &'a mut game_sim::kiowa::Wreckage,
    /// The put-back's altitude fraction, if the helicopter was put back: the controls' share
    /// ([`game_sim::kiowa::Kiowa::put_back_controls`]) is done after the tick.
    put_back: Option<F>,
    /// The model's nodes the blades are thrown from ([`KiowaRide::with_model`]), and the curve table
    /// the rotor's turn is read off.
    tree: Option<&'a game_sim::kiowa::RotorTree>,
    curve: &'a game_sim::camera::CurveTable,
    /// The movers the thrown blades' contacts name, for their share of its world's step (C21).
    blade_movers: &'a [game_sim::contact::Mover],
    /// The knockable props it struck this frame (S471, [`game_sim::kiowa::Collision::strike_props`]):
    /// its resolve pushes their bodies, after the blades'.
    props: &'a mut [game_sim::prop_contact::Pushed],
}

/// Where the blades are thrown from: the blade nodes' rows as the original's nodes have them on the
/// wreck frame ([`game_sim::kiowa::Throw::of`], S270). With no model read, every row is the
/// measure's matrix (the model's, as the helicopter is drawn). Where the shell built no blade bodies
/// ([`KiowaRide::with_blades`]) the rows move nothing, and the throw's `rand()`s are drawn all the same.
fn kiowa_throw(ride: &game_sim::kiowa::Ride, tree: Option<&game_sim::kiowa::RotorTree>, curve: &game_sim::camera::CurveTable) -> game_sim::kiowa::Throw {
    match tree {
        Some(t) => game_sim::kiowa::Throw::of(t, &ride.body, ride.rotor_angle, curve),
        None => {
            let m = ride.measure.matrix;
            game_sim::kiowa::Throw { blades: [m; 4], model: m }
        }
    }
}

/// `v` (`xyz`) turned by the unit quaternion `q` (`x, y, z, w`), in plain arithmetic.
fn rotate(q: Vf, v: Vf) -> [f32; 3] {
    let (qx, qy, qz, qw) = (q.x(), q.y(), q.z(), q.w());
    let (vx, vy, vz) = (v.x(), v.y(), v.z());
    let (tx, ty, tz) = (2.0 * (qy * vz - qz * vy), 2.0 * (qz * vx - qx * vz), 2.0 * (qx * vy - qy * vx));
    [vx + qw * tx + (qy * tz - qz * ty), vy + qw * ty + (qz * tx - qx * tz), vz + qw * tz + (qx * ty - qy * tx)]
}

use game_sim::kiowa::Surroundings as _;

impl game_sim::kiowa::Surroundings for KiowaAround<'_> {
    fn post(&mut self, body: &game_sim::biplane::Body) {
        self.ground.post(body);
        self.wreckage.blades.gather_round(self.ground.collision, body);
    }
    fn wrap_round(&mut self, body: &mut game_sim::biplane::Body) -> [i8; 2] {
        self.ground.wrap_round(body)
    }
    fn wrap(&self) -> [bool; 2] {
        self.ground.wrap()
    }
    fn resolve(&mut self, body: &mut game_sim::biplane::Body) {
        let ground = &mut self.ground;
        self.wreckage.blades.with_others_among(self.props, |others| ground.resolve_among(body, others));
    }
    fn among(&mut self) -> Option<game_sim::kiowa::Among<'_>> {
        Some(self.wreckage.blades.among(blade_tables(), self.blade_movers, &mut *self.ground.collision))
    }
    fn among_listed(&self, list: game_sim::biplane::List) -> i32 {
        self.wreckage.blades.set.listed(list)
    }
    fn touching(&self) -> bool {
        self.ground.touching()
    }
    fn ignored(&self) -> bool {
        self.ground.ignored()
    }
    fn entries(&self) -> Vec<game_sim::kiowa::Touch> {
        self.ground.entries()
    }
    fn strike(&mut self, matrix: &game_sim::math::Mat4) -> game_sim::kiowa::Strike {
        self.ground.strike(matrix)
    }
    fn crashed(&mut self, asked: &game_sim::kiowa::Crashed, ride: &mut game_sim::kiowa::Ride, rng: &mut game_sim::rng::Rng) {
        self.ground.crashed(asked, ride, rng);
        // A player's helicopter has no owner (S148's has none, +0xb94 0), so the put-back goes to
        // the spawn: where it was taken.
        let throw = kiowa_throw(ride, self.tree, self.curve);
        // MX vs. ATV's put-back snaps to the helicopter's ground, SLUS-21104's terrain (MD214).
        let terrain = self.ground.world.mxvatv_terrain();
        if let Some(f) = self.wreckage.act_on(asked, ride, &throw, false, rng, terrain.as_ref()) {
            self.put_back = Some(f);
        }
    }
}

/// The world round an MX vs. ATV helicopter flown on SLUS-21104's record (MD115a,
/// [`KiowaRide::step_on_record`]): the record's ground ([`game_sim::kiowa::OnMxvatv`]) for its
/// response, touching flag, entries and strike; the wreck and put-back as [`KiowaAround`]'s, the
/// put-back snapped to the record's terrain (MD214). Beside the record, MX Unleashed's collision
/// object as [`KiowaAround`]'s, searched without the heightfield (B39,
/// [`game_sim::kiowa::Collision::search_beside_record`]): the props, trees, bikes and thrown blades,
/// which the record's pass does not strike in the port, resolved after the record's contacts, its
/// touch counting with the record's and its struck object for the speed test's spare, its rotor
/// search in the strike; its nearby list gathered in the post, as MD249 gives the plane.
struct KiowaOnRecord<'a> {
    record: &'a mut flight::MxvatvRecord,
    centres: &'a [Vf],
    beside: game_sim::kiowa::Grounded<'a>,
    wreckage: &'a mut game_sim::kiowa::Wreckage,
    put_back: Option<F>,
    tree: Option<&'a game_sim::kiowa::RotorTree>,
    curve: &'a game_sim::camera::CurveTable,
    blade_movers: &'a [game_sim::contact::Mover],
}

impl KiowaOnRecord<'_> {
    /// The record on the world's SLUS-21104 terrain, as [`KiowaRide::step_on_record`]'s pass had it:
    /// asked again each time, the world being the search's too.
    fn on(&mut self) -> game_sim::kiowa::OnMxvatv<'_> {
        game_sim::kiowa::OnMxvatv { record: &mut *self.record, terrain: self.beside.world.mxvatv_terrain(), centres: self.centres, asked: Vec::new() }
    }
}

impl game_sim::kiowa::Surroundings for KiowaOnRecord<'_> {
    fn post(&mut self, body: &game_sim::biplane::Body) {
        self.beside.post(body);
        self.wreckage.blades.gather_round(self.beside.collision, body);
    }
    fn resolve(&mut self, body: &mut game_sim::biplane::Body) {
        self.on().resolve(body);
        let beside = &mut self.beside;
        self.wreckage.blades.with_others(|others| beside.resolve_among(body, others));
    }
    fn among(&mut self) -> Option<game_sim::kiowa::Among<'_>> {
        Some(self.wreckage.blades.among(blade_tables(), self.blade_movers, &mut *self.beside.collision))
    }
    fn among_listed(&self, list: game_sim::biplane::List) -> i32 {
        self.wreckage.blades.set.listed(list)
    }
    fn touching(&self) -> bool {
        self.record.record.touching || self.beside.touching()
    }
    /// What MX Unleashed's search struck, on a frame it touched something (the record strikes no
    /// object; MD249's rule for the plane).
    fn ignored(&self) -> bool {
        self.beside.touching() && self.beside.ignored()
    }
    fn entries(&self) -> Vec<game_sim::kiowa::Touch> {
        let record = self.record.record.contacts.iter().map(|c| game_sim::kiowa::Touch { kind: c.kind, t: F(c.to.y()) });
        record.chain(self.beside.entries()).collect()
    }
    fn strike(&mut self, matrix: &game_sim::math::Mat4) -> game_sim::kiowa::Strike {
        let in_ground = self.on().strike(matrix).in_ground;
        let b = &mut self.beside;
        let struck = b.collision.rotor_struck(b.rotor, matrix, &mut *b.world);
        game_sim::kiowa::Strike { in_ground, struck }
    }
    fn crashed(&mut self, asked: &game_sim::kiowa::Crashed, ride: &mut game_sim::kiowa::Ride, rng: &mut game_sim::rng::Rng) {
        self.on().crashed(asked, ride, rng);
        let throw = kiowa_throw(ride, self.tree, self.curve);
        let terrain = self.beside.world.mxvatv_terrain();
        if let Some(f) = self.wreckage.act_on(asked, ride, &throw, false, rng, terrain.as_ref()) {
            self.put_back = Some(f);
        }
    }
}

/// A flown helicopter: its flight ([`game_sim::kiowa::Kiowa`]), the frame's state round it, its
/// collision object, and the `rand()` its wreck and touchdown draw from.
#[derive(Clone, Debug)]
pub struct Heli {
    pub kiowa: game_sim::kiowa::Kiowa,
    pub ride: game_sim::kiowa::Ride,
    pub collision: game_sim::kiowa::Collision,
    pub rng: game_sim::rng::Rng,
    /// What its wreck, unwreck and put-back read and write besides the ride (S220a1).
    pub wreckage: game_sim::kiowa::Wreckage,
    /// What SLUS-21104's helicopter carries besides (MD80e): there for MX vs. ATV's, which then flies
    /// [`game_sim::kiowa::Kiowa::tick_mxvatv`]; `None` for MX Unleashed's.
    pub mxvatv: Option<game_sim::kiowa::Mxvatv>,
    /// SLUS-21104's collision record (MD115a, [`KiowaRide::with_mxvatv_record`]), where an MX vs. ATV
    /// helicopter was taken over SLUS-21104's terrain ([`takes_mxvatv_record`]): its frames then meet
    /// that ground with it ([`game_sim::kiowa::OnMxvatv`]) in place of [`Heli::collision`].
    pub record: Option<Box<flight::MxvatvRecord>>,
}

impl Heli {
    /// Its collision record's touching flag, as the last tick left it: SLUS-21104's record's where it
    /// flies on one, or MX Unleashed's beside it (B39: the props, trees and bikes).
    pub fn touching(&self) -> bool {
        match &self.record {
            Some(r) => r.record.touching || self.collision.record.touching,
            None => self.collision.record.touching,
        }
    }
}

/// **A player's helicopter** (P216): `kiowa.phy`, the bay `machine.txt` parks their copy in and
/// whose flier it is, and the helicopter itself while the player has it.
///
/// The switch spawns it on the player as it spawns a car (S149e): stood on the ground where they
/// are, nose along their heading, level, at rest, its rotor turning, a fresh helicopter. It flies on
/// the seat's pad through the ride's bindings ([`game_sim::kiowa::Pad::from_sticks`]): Cross climbs,
/// Square descends, L1 and R1 are the rudder, the left stick (or the d-pad) asks for ground speed
/// forward and back and a bank left and right. The helicopter left goes, as the plane left does.
#[derive(Clone, Debug)]
pub struct KiowaRide {
    pub phy: game_sim::kiowa::Phy,
    /// The seat whose flier it is (P315h), an index into the ride's per-seat helicopters and their
    /// drawn models ([`own_flier`], [`Plane::flier`]).
    pub flier: usize,
    pub bay: Option<Spawn>,
    pub flown: Option<Heli>,
    /// Where it was last taken (its model's origin).
    pub taken_at: Vf,
    /// Its collision object's ray probe, `kiowam.col` ([`KiowaRide::with_rays`]): without it the
    /// helicopter meets nothing, ground or wall.
    pub rays: game_sim::flight_search::Rays,
    /// How many times it has wrecked since it was last taken.
    pub wrecks: u32,
    /// The model's nodes its wreck throws the blades from ([`KiowaRide::with_model`]).
    pub tree: Option<game_sim::kiowa::RotorTree>,
    /// The four blades its wreck throws, as built ([`KiowaRide::with_blades`]): each helicopter
    /// taken gets a copy, with the world's edge ([`KiowaRide::built`]).
    pub blades: Option<game_sim::kiowa::Blades>,
    /// MX vs. ATV's pedal figures (MD80e, [`KiowaRide::new_mxvatv`]): there, each helicopter taken flies
    /// SLUS-21104's steps.
    pub mxvatv: Option<game_sim::kiowa::Pedal>,
    /// SLUS-21104's collision record off the skin's files (MD115a, [`KiowaRide::with_mxvatv_record`]),
    /// as built: each MX vs. ATV helicopter taken over SLUS-21104's terrain gets a copy.
    pub record: Option<flight::MxvatvRecord>,
}

impl KiowaRide {
    /// The helicopter off `kiowa.phy`'s bytes, seat `flier`'s, parked at `bay`.
    pub fn new(phy: &[u8], flier: usize, bay: Option<Spawn>) -> KiowaRide {
        let rays = game_sim::flight_search::Rays::default();
        KiowaRide { phy: game_sim::kiowa::Phy::read_bytes(phy), flier, bay, flown: None, taken_at: Vf::default(), rays, wrecks: 0, tree: None, blades: None, mxvatv: None, record: None }
    }

    /// MX vs. ATV's helicopter (MD80e) off its `kiowa.phy`'s bytes, read for model one or two
    /// ([`game_sim::kiowa::Phy::read_mxvatv`]), seat `flier`'s, parked at `bay`: flown on
    /// SLUS-21104's steps.
    pub fn new_mxvatv(phy: &[u8], model_one: bool, flier: usize, bay: Option<Spawn>) -> KiowaRide {
        let read = game_sim::kiowa::Phy::read_mxvatv_bytes(phy, model_one);
        KiowaRide { phy: read.phy, mxvatv: Some(read.pedal), ..KiowaRide::new(&[], flier, bay) }
    }

    /// It with its collision object's ray probe off `kiowam.col`'s bytes
    /// ([`game_sim::kiowa::KIOWA_RAYS`]); as it was where they do not parse.
    pub fn with_rays(mut self, col: &[u8]) -> KiowaRide {
        match game_sim::track::Rays::parse(col) {
            Ok(r) => self.rays = game_sim::flight_search::Rays::of(&r),
            Err(e) => eprintln!("kiowa: {}: {e}", game_sim::kiowa::KIOWA_RAYS),
        }
        self
    }

    /// It with SLUS-21104's collision record (MD115a, [`game_sim::kiowa::mxvatv_record`], proved
    /// against kiowa's and kiowa3's images) off the skin's `.phy`, `.psg` and `…M.col` bytes; as it
    /// was where they do not read (said on stderr). Only an MX vs. ATV helicopter's frames use it.
    pub fn with_mxvatv_record(mut self, phy: &[u8], psg: &[u8], col: &[u8]) -> KiowaRide {
        match game_sim::kiowa::mxvatv_record(phy, psg, col, &game_sim::camera::CurveTable::build()) {
            Ok(r) => self.record = Some(r),
            Err(e) => eprintln!("kiowa: the MX vs. ATV collision record: {e}"),
        }
        self
    }

    /// It with the model's nodes its wreck throws the blades from, off `kiowa.psg`'s bytes
    /// ([`game_sim::kiowa::KIOWA_MODEL`]); as it was where they do not read.
    pub fn with_model(mut self, psg: &[u8]) -> KiowaRide {
        match game_sim::kiowa::RotorTree::read(psg) {
            Ok(t) => self.tree = Some(t),
            Err(e) => eprintln!("kiowa: {}: {e}", game_sim::kiowa::KIOWA_MODEL),
        }
        self
    }

    /// It with the four blades its wreck throws (P265), off `wreckblade.phy`'s, `bladebent.psg`'s,
    /// `bladebentm.col`'s and `bladebentf.col`'s bytes ([`game_sim::kiowa::Blades::new`]); with no
    /// `bladebentm.col`, blades that meet nothing, and with no `bladebentf.col`, blades nothing
    /// meets. The world's edge is the terrain's, put on where it is built. As it was where they do
    /// not read.
    pub fn with_blades(mut self, phy: &[u8], psg: &[u8], rays: Option<&[u8]>, shape: Option<&[u8]>) -> KiowaRide {
        match game_sim::kiowa::Blades::new(phy, psg, rays, shape, None) {
            Ok(b) => self.blades = Some(b),
            Err(e) => eprintln!("kiowa: {}: {e}", game_sim::kiowa::WRECK_BLADE_PHY),
        }
        self
    }

    /// It with the hull its thrown blades meet (C21), off `kiowaf.col`'s bytes
    /// ([`game_sim::kiowa::KIOWA_HULL`], [`game_sim::kiowa::Blades::search_on`]); as it was where they
    /// do not read or no blades were built.
    pub fn with_hull(mut self, col: &[u8]) -> KiowaRide {
        let Some(b) = self.blades.as_mut() else { return self };
        match game_sim::track::Mesh::parse(col) {
            Ok(m) => b.hull = Some(std::sync::Arc::new(m)),
            Err(e) => eprintln!("kiowa: {}: {e}", game_sim::kiowa::KIOWA_HULL),
        }
        self
    }

    /// The helicopter taken at `spot`: a fresh one built off the file ([`KiowaRide::built`]) on the
    /// ground there along the spot's heading flattened (its bay's, or +z, where that points straight
    /// up or down), flown. `None`, and nothing changes, with no ground there.
    pub fn take(&mut self, spot: &Spot, world: &mut dyn World) -> Option<()> {
        let ground = ground_under(world, spot.at)?;
        let facing = level(spot.forward).or_else(|| self.bay.and_then(|b| level(b.facing))).unwrap_or(Vf::new(0.0, 0.0, 1.0, 0.0));
        let at = Vf::new(spot.at.x(), ground + KIOWA_DROP, spot.at.z(), 1.0);
        self.flown = Some(self.built(at, facing, world));
        self.taken_at = at;
        self.wrecks = 0;
        Some(())
    }

    /// The flown helicopter as a marker keeps it (F107, [`markers::Heli`]); `None` with none out.
    pub fn kept(&self) -> Option<markers::Heli> {
        let h = self.flown.as_ref()?;
        Some(markers::Heli { kiowa: h.kiowa, ride: h.ride, collision: h.collision.clone(), rng: h.rng, mxvatv: h.mxvatv })
    }

    /// **The helicopter put back into a marker** (F107): a fresh one built at the kept one's model
    /// origin along its heading flattened ([`KiowaRide::built`]: its wreckage whole, its blades and
    /// MX vs. ATV's record fresh), then the kept flight, ride, random numbers and MX vs. ATV's extra,
    /// and the kept collision object with this helicopter's own ray probe. Its wreckage's place and
    /// spawn stay the ones it had, so a wreck after puts it back where it was taken, as before the
    /// marker. Where it was taken and how often it wrecked since stay too.
    pub fn put_marked(&mut self, mark: &markers::Heli, world: &mut dyn World) {
        let m = &mark.ride.measure.matrix;
        let origin = Vf::new(m.0[3].x(), m.0[3].y(), m.0[3].z(), 1.0);
        let facing = level(m.0[2]).unwrap_or(Vf::new(0.0, 0.0, 1.0, 0.0));
        let old = self.flown.as_ref().map(|h| (h.wreckage.place, h.wreckage.spawn));
        let mut h = self.built(origin, facing, world);
        h.kiowa = mark.kiowa;
        h.ride = mark.ride;
        h.rng = mark.rng;
        h.mxvatv = mark.mxvatv;
        let rays = std::sync::Arc::clone(&h.collision.rays);
        h.collision = game_sim::kiowa::Collision { rays, ..mark.collision.clone() };
        if let Some((place, spawn)) = old {
            h.wreckage.place = place;
            h.wreckage.spawn = spawn;
        }
        self.flown = Some(h);
    }

    /// The helicopter as the constructor leaves it, its model's origin at `origin` along `facing`,
    /// upright and at rest, being flown: the file's controller, rotor and aerodynamics with their
    /// states zero but the collective's filter ([`KIOWA_FILTER`]) and the held height (where it
    /// stands); the body off `[Mass Properties]` (its mass, centre of gravity, gravity scale and
    /// gravity force; undamped, as C14's state holds it) with the built inertia
    /// ([`KIOWA_INV_INERTIA`]); the file's wreck figures; the throw's scale 0, as C14's state holds
    /// it; the rotor at angle 0; its collision object off `[Mass Properties]`, the body, the built
    /// inertia ([`KIOWA_INERTIA`]) and the ray probe ([`KiowaRide::rays`]), its nearby list gathered
    /// where it stands, its record empty.
    pub fn built(&self, origin: Vf, facing: Vf, world: &mut dyn World) -> Heli {
        use game_sim::kiowa::{Kiowa, Loop, Measure, Ride};
        let p = &self.phy;
        let part = &p.mass_properties;
        let up = Vf::new(0.0, 1.0, 0.0, 0.0);
        let quat = game_sim::math::mat4_to_quat(&game_sim::math::basis(origin, facing, up, true, false));
        let c = rotate(quat, part.cofg);
        let position = Vf::new(origin.x() + c[0], origin.y() + c[1], origin.z() + c[2], 1.0);
        let clear = Vf::new(0.0, 0.0, 0.0, 1.0);
        let body = game_sim::biplane::Body {
            enabled: true,
            inv_mass: if part.mass.0 > 0.0 { F(1.0 / part.mass.0) } else { F::ZERO },
            damping: Vf::new(1.0, 1.0, 1.0, 1.0),
            last_position: position,
            position,
            velocity: clear,
            last_force: clear,
            force: clear,
            shock_peak: clear,
            shock: clear,
            inv_inertia: KIOWA_INV_INERTIA,
            ang_damping: Vf::new(1.0, 1.0, 1.0, 1.0),
            last_quat: quat,
            quat,
            cofg: part.cofg,
            moment: clear,
            last_moment: clear,
            rates: clear,
            twist_peak: clear,
            twist: clear,
            ..Default::default()
        };
        let mut measure = Measure::default();
        measure.flight(&body, &game_sim::air::AcosTable::build());
        let kiowa = Kiowa {
            controller: p.controller,
            rotor: p.rotor,
            aero: p.aero,
            control: Loop { filter: KIOWA_FILTER, hold_altitude: F(position.y()), ..Loop::default() },
            ..Kiowa::default()
        };
        let ride = Ride {
            body,
            measure,
            crash: p.crash(),
            flown: true,
            gravity_scale: part.gravity_scale,
            throw_scale: F::ZERO,
            // MX vs. ATV's player's helicopter is taken with the unwreck's gravity (MD63f).
            gravity: taken_gravity(self.mxvatv.is_some(), part),
            area: world.area(),
            // Its sound is V114's: no clips, no draw.
            touchdown_sound: false,
            rotor_angle: F::ZERO,
            rotor_hidden: false,
        };
        let mut collision = game_sim::kiowa::Collision::new(part, &ride.body, KIOWA_INERTIA, self.rays.clone());
        collision.refresh(&ride.body, world);
        // The body wrapper's place and the MX spawn are where it was built, as S148's helicopter
        // holds both (equal) where it was set down.
        let mut wreckage = game_sim::kiowa::Wreckage::new(p, KIOWA_INERTIA, part.mass);
        wreckage.place = [position, facing, up];
        wreckage.spawn = wreckage.place;
        // MX vs. ATV's puts it back as SLUS-21104 does (MD214): its place and spawn the model's
        // origin, which its put-back snaps to the terrain and stands the body by.
        if self.mxvatv.is_some() {
            wreckage.mxvatv = true;
            wreckage.place = [Vf::new(origin.x(), origin.y(), origin.z(), 1.0), facing, up];
            wreckage.spawn = wreckage.place;
        }
        // Its blades (P265), the world's edge the terrain's, as the MX constructor gives them.
        if let Some(mut blades) = self.blades.clone() {
            blades.set.edge = world.area().map(|a| game_sim::prop_world::Edge { min: [F::ZERO, F::ZERO], max: [a.width, a.depth] });
            wreckage.blades = blades;
        }
        let mxvatv = self.mxvatv.map(|pedal| game_sim::kiowa::Mxvatv { pedal, unmanned: false });
        // SLUS-21104's record (MD115a), fresh, where it flies SLUS-21104's terrain: what MD110a1
        // gives the plane there. Its resolution's body is the helicopter's, handed in each substep.
        let record = self.record.clone().filter(|_| self.mxvatv.is_some() && takes_mxvatv_record(world)).map(Box::new);
        Heli { kiowa, ride, collision, rng: game_sim::rng::Rng::from_seed(0x0216_6b69), wreckage, mxvatv, record }
    }

    /// One frame of the helicopter on `pad` through `table`: the input step
    /// ([`game_sim::kiowa::Pad::from_sticks`], the left stick through the player's range), then its
    /// frame over `world` ([`game_sim::kiowa::Kiowa::tick`], [`KiowaAround`]), its collision object
    /// searched first ([`game_sim::kiowa::Collision::search`]), as the level's collision node searches
    /// every object before any dynamics world runs. What the crash test asks for is done in the tick
    /// ([`KiowaAround`]); after it, a put-back's share on the controls, and its collision object's
    /// nearby list gathered again where it was put (the reset's probes put back in). The placed body
    /// steps from the next frame, once, as in the original (R26). Nothing for a helicopter not out.
    ///
    /// Its thrown blades (P265) share its world: its rays offered the ones its nearby list holds
    /// ([`game_sim::kiowa::Collision::search_knocking`], [`game_sim::kiowa::Blades::gather_round`],
    /// C24), their collide pass after its own, their rays meeting
    /// its hull ([`game_sim::kiowa::Blades::search_on`], C21), and their step after its body's in its
    /// world's step ([`game_sim::kiowa::Surroundings::among`]), before the crash test's answer is
    /// acted on in it, then their posts
    /// ([`game_sim::kiowa::Blades::post`]), so a blade thrown this frame is posted where it was
    /// thrown and steps from the next. While none is out none of it runs: none is in the world's
    /// lists.
    pub fn step(&mut self, pad: &game_sim::input::Pad, table: &game_sim::bindings::Table, tables: &game_sim::ride::Tables, dt: F, world: &mut dyn World) {
        self.step_through(pad, &game_sim::input::AxisRange::PLAYER, table, tables, dt, world);
    }

    /// [`KiowaRide::step`] with the stick read through `stick`, the rider's range (I8's experimental
    /// dead zone, or the original's).
    pub fn step_through(
        &mut self,
        pad: &game_sim::input::Pad,
        stick: &game_sim::input::AxisRange,
        table: &game_sim::bindings::Table,
        tables: &game_sim::ride::Tables,
        dt: F,
        world: &mut dyn World,
    ) {
        self.step_among(pad, stick, table, tables, dt, world, None);
    }

    /// **The helicopter's frame among the track's knockable props** (S471), as the car's
    /// ([`CarRide::step_traffic`]): the props held out of the traffic's frame
    /// ([`game_sim::traffic::Traffic::frame_held`]) while its search meets them after the world and
    /// the struck are woken and searched in the pass, their rays on its hull
    /// ([`game_sim::kiowa::Collision::search_among`], [`game_sim::kiowa::Collision::strike_props`]),
    /// its resolve pushing their bodies; then their own step with its body as their one striker, then
    /// the traffic's late half. Bit-exact on C43's capture (`kiowa_capture.rs`). A track with no props,
    /// a helicopter not flown, or one on MX vs. ATV's record is the traffic's frame and
    /// [`KiowaRide::step_through`].
    pub fn step_traffic(&mut self, sim: &mut Sim, dt: F, world: &mut dyn World) {
        let on_record = self.flown.as_ref().is_some_and(|h| h.record.is_some() && h.mxvatv.is_some()) && takes_mxvatv_record(world);
        if sim.traffic.props.is_empty() || self.flown.is_none() || on_record {
            sim.traffic.frame(dt, world);
            self.step_through(sim.input.pad(0), &sim.phy.stick, sim.table(), &sim.tables.ride, dt, world);
            return;
        }
        let mut movers = sim.traffic.frame_held(dt, world);
        let mut set = std::mem::take(&mut sim.traffic.props);
        self.step_among(sim.input.pad(0), &sim.phy.stick, sim.table(), &sim.tables.ride, dt, world, Some((&mut set, &mut movers)));
        let h = self.flown.as_mut().expect("checked");
        let mut weighed = game_sim::contact::Weighed { body: &mut h.ride.body, mass: h.collision.mass };
        let mut strikers = [game_sim::contact::Other { collider: &mut h.collision.collider, side: game_sim::contact::Side::Body(&mut weighed) }];
        set.step_with(dt, &movers, &mut strikers);
        sim.traffic.props = set;
        sim.traffic.frame_late(dt, world);
    }

    /// [`KiowaRide::step_through`]'s frame, with `props` the knockable props held out of the
    /// traffic's frame and their movers ([`KiowaRide::step_traffic`]); their bodies are written back
    /// as its resolve pushed them, their step left to the caller.
    #[allow(clippy::too_many_arguments)]
    fn step_among(
        &mut self,
        pad: &game_sim::input::Pad,
        stick: &game_sim::input::AxisRange,
        table: &game_sim::bindings::Table,
        tables: &game_sim::ride::Tables,
        dt: F,
        world: &mut dyn World,
        props: Option<(&mut game_sim::prop_set::PropSet, &mut game_sim::prop_set::PropMovers)>,
    ) {
        use game_sim::input::Axis;
        let Some(h) = self.flown.as_mut() else { return };
        let stick = (pad.axis_through(Axis::LeftX, stick), pad.axis_through(Axis::LeftY, stick));
        let input = game_sim::kiowa::Pad::from_sticks(stick, |c| table.value(pad, c));
        if h.record.is_some() && h.mxvatv.is_some() && takes_mxvatv_record(world) {
            return self.step_on_record(input, tables, dt, world);
        }
        // Its rays meet the blades its nearby list holds (C24), and the knockable props after the
        // world (S471).
        let (mut set, prop_movers) = match props {
            Some((s, m)) => (Some(s), Some(m)),
            None => (None, None),
        };
        let (movers, struck, knocked) = h.collision.search_among(&mut h.ride.body, world, dt, &h.wreckage.blades.gathered(), set.as_deref());
        let blades_out = h.wreckage.blades.started.iter().any(|s| s.out);
        let mut blade_movers = Vec::new();
        if blades_out {
            let (field, props, trees) = world.wooded();
            h.wreckage.blades.search_on(dt, field.as_deref(), props, trees, &mut h.collision, &h.ride.body);
            h.wreckage.blades.file_struck(struck);
            blade_movers = props.map(|p| game_sim::flight_search::movers(&p.props)).unwrap_or_default();
        }
        // The struck props woken and searched in the pass, their rays on its hull, after the blades'.
        let mut pushed = Vec::new();
        if let (Some(set), Some(prop_movers)) = (set.as_deref_mut(), prop_movers) {
            let hull = h.wreckage.blades.hull.clone();
            let mut props = game_sim::kiowa::KiowaProps { set, me: 0, hull: hull.as_deref() };
            pushed = h.collision.strike_props(&mut props, h.wreckage.blades.others(), knocked, Some((dt, &mut *world, prop_movers)));
        }
        let ground = game_sim::kiowa::Grounded { collision: &mut h.collision, world: &mut *world, movers: &movers, rotor: &self.phy.wreck_rotor.rays, asked: Vec::new() };
        let mut around = KiowaAround {
            ground,
            wreckage: &mut h.wreckage,
            put_back: None,
            tree: self.tree.as_ref(),
            curve: &tables.curve,
            blade_movers: &blade_movers,
            props: &mut pushed,
        };
        let asked = match h.mxvatv.as_mut() {
            Some(m) => h.kiowa.tick_mxvatv(m, &mut h.ride, &KIOWA_WORLD, Some(input), &tables.curve, &tables.acos, &mut h.rng, dt, &mut around),
            None => h.kiowa.tick(&mut h.ride, &KIOWA_WORLD, Some(input), &tables.curve, &tables.acos, &mut h.rng, dt, &mut around),
        };
        self.wrecks += u32::from(asked.wreck.is_some());
        let put_back = around.put_back;
        if let Some(set) = set {
            set.pushed(&pushed);
        }
        if blades_out || h.wreckage.blades.started.iter().any(|s| s.out) {
            h.wreckage.blades.post(dt);
        }
        if let Some(fraction) = put_back {
            h.kiowa.put_back_controls(fraction);
            h.collision.refresh(&h.ride.body, world);
            h.wreckage.blades.gather_round(&h.collision, &h.ride.body);
        }
    }

    /// **[`KiowaRide::step_through`]'s frame on SLUS-21104's record** (MD115a), as MD115's replay flies
    /// it ([`game_sim::kiowa::OnMxvatv`]): the record's pass on the world's SLUS-21104 terrain before
    /// the frame, its resolve in the body wrapper, the rotor's spheres
    /// ([`game_sim::kiowa::WreckRotor::centres`]) asked of that terrain for the strike; the wreck and
    /// put-back as [`KiowaAround`] does them, the put-back snapped to the terrain. MX Unleashed's
    /// collision object is searched first beside it, without the heightfield (B39,
    /// [`KiowaOnRecord`]): the props, trees, bikes and thrown blades, which then meet its hull as
    /// on [`KiowaRide::step_through`]'s own frame.
    fn step_on_record(&mut self, input: game_sim::kiowa::Pad, tables: &game_sim::ride::Tables, dt: F, world: &mut dyn World) {
        let Some(h) = self.flown.as_mut() else { return };
        let (movers, struck) = h.collision.search_beside_record(&mut h.ride.body, world, dt, &h.wreckage.blades.gathered());
        let blades_out = h.wreckage.blades.started.iter().any(|s| s.out);
        let mut blade_movers = Vec::new();
        if blades_out {
            let (field, props, trees) = world.wooded();
            h.wreckage.blades.search_on(dt, field.as_deref(), props, trees, &mut h.collision, &h.ride.body);
            h.wreckage.blades.file_struck(struck);
            blade_movers = props.map(|p| game_sim::flight_search::movers(&p.props)).unwrap_or_default();
        }
        let (Some(m), Some(record), Some(terrain)) = (h.mxvatv.as_mut(), h.record.as_deref_mut(), world.mxvatv_terrain()) else { return };
        let centres = self.phy.wreck_rotor.centres();
        game_sim::kiowa::OnMxvatv { record: &mut *record, terrain: Some(terrain), centres: &centres, asked: Vec::new() }.pass(&mut h.ride, dt);
        let beside = game_sim::kiowa::Grounded { collision: &mut h.collision, world: &mut *world, movers: &movers, rotor: &self.phy.wreck_rotor.rays, asked: Vec::new() };
        let mut around = KiowaOnRecord {
            record,
            centres: &centres,
            beside,
            wreckage: &mut h.wreckage,
            put_back: None,
            tree: self.tree.as_ref(),
            curve: &tables.curve,
            blade_movers: &blade_movers,
        };
        let asked = h.kiowa.tick_mxvatv(m, &mut h.ride, &KIOWA_WORLD, Some(input), &tables.curve, &tables.acos, &mut h.rng, dt, &mut around);
        let put_back = around.put_back;
        self.wrecks += u32::from(asked.wreck.is_some());
        if blades_out || h.wreckage.blades.started.iter().any(|s| s.out) {
            h.wreckage.blades.post(dt);
        }
        if let Some(fraction) = put_back {
            h.kiowa.put_back_controls(fraction);
            h.collision.refresh(&h.ride.body, world);
            h.wreckage.blades.gather_round(&h.collision, &h.ride.body);
        }
    }

    /// Each thrown blade shown (P265): its node's rows (`x`, `y`, `z` and the origin), where its
    /// `bladebent` is drawn. None while the helicopter is whole.
    pub fn blades(&self) -> Vec<game_sim::math::Mat4> {
        let Some(h) = &self.flown else { return Vec::new() };
        let b = &h.wreckage.blades;
        b.set.objects.iter().zip(&b.started).filter(|(_, s)| s.shown).map(|(o, _)| game_sim::math::Mat4([o.node.rows[0], o.node.rows[1], o.node.rows[2], o.node.origin])).collect()
    }

    /// Where the helicopter's model's origin is and which way its nose points: the measure's matrix,
    /// which is where the original draws it.
    pub fn place(&self) -> Option<(Vf, Vf)> {
        let m = &self.flown.as_ref()?.ride.measure.matrix;
        let (at, forward) = (m.0[3], m.0[2]);
        Some((Vf::new(at.x(), at.y(), at.z(), 1.0), Vf::new(forward.x(), forward.y(), forward.z(), 0.0)))
    }

    /// Where the ground stand-in ([`KiowaAround`]) asks for the ground: under the skids, the body's
    /// centre less its centre of gravity turned into the world. The particles' body contact (V114).
    pub fn skids(&self) -> Option<Vf> {
        let body = &self.flown.as_ref()?.ride.body;
        let c = rotate(body.quat, body.cofg);
        let p = body.position;
        Some(Vf::new(p.x() - c[0], p.y() - c[1], p.z() - c[2], 1.0))
    }

    /// The matrix it is drawn by (rows `x`, `y`, `z` and the origin), while it is out.
    pub fn matrix(&self) -> Option<game_sim::math::Mat4> {
        Some(self.flown.as_ref()?.ride.measure.matrix)
    }

    /// Its rotor as the drawing wants it: the angle, whether the main blades are on, whether it is
    /// wrecked (the tail rotor bent). A parked one's is at rest and whole.
    pub fn rotor(&self) -> (f32, bool, bool) {
        match &self.flown {
            Some(h) => (h.ride.rotor_angle.0, !h.ride.rotor_hidden, !h.wreckage.nodes.wrecked),
            None => (0.0, true, false),
        }
    }

    /// What the shell says of it while it is out: how far it went from where it was taken, how high
    /// it is over that, how fast, whether it is on the ground or wrecked, and how many times it
    /// wrecked since it was taken.
    pub fn report(&self) -> Option<String> {
        let h = self.flown.as_ref()?;
        let (at, _) = self.place()?;
        let gone = (at.x() - self.taken_at.x()).hypot(at.z() - self.taken_at.z());
        let state = match (h.ride.crash.reason, h.touching()) {
            (0, true) => "on its skids",
            (0, false) => "flying",
            _ => "wrecked",
        };
        Some(format!(
            "kiowa: {gone:.1} ft from where it was taken, {:.1} ft over it, at {:.1}, {:.1}, {:.1}, {:.1} ft/s, {state}, wrecked {} times",
            at.y() - self.taken_at.y(),
            at.x(),
            at.y(),
            at.z(),
            h.ride.measure.speed.0,
            self.wrecks,
        ))
    }

    /// What the shell says of its thrown blades (P265) while any is shown: how many, how many are
    /// still moving (their bodies awake), and how high the lowest and highest stand over the ground
    /// under each, feet.
    pub fn blades_report(&self, world: &mut dyn World) -> Option<String> {
        let b = &self.flown.as_ref()?.wreckage.blades;
        let shown: Vec<usize> = (0..b.started.len()).filter(|&k| b.started[k].shown).collect();
        if shown.is_empty() {
            return None;
        }
        let awake = shown.iter().filter(|&&k| b.set.bones[k].body.enabled).count();
        let over: Vec<f32> = shown.iter().map(|&k| b.set.bones[k].body.position).map(|p| p.y() - ground_under(world, p).unwrap_or(f32::NAN)).collect();
        let (low, high) = over.iter().fold((f32::MAX, f32::MIN), |(l, h), &o| (l.min(o), h.max(o)));
        Some(format!("kiowa: blades: {} shown, {awake} moving, {low:.1} to {high:.1} ft over the ground", shown.len()))
    }

    /// The player in it, for whatever is put where they are: on the ground under the helicopter,
    /// upright, along its heading flattened, stopped; its own place with no ground under it.
    pub fn spot(&self, world: &mut dyn World) -> Spot {
        let up = Vf::new(0.0, 1.0, 0.0, 0.0);
        let Some((at, forward)) = self.place() else {
            let bay = self.bay.unwrap_or(Spawn { at: Vf::new(0.0, 0.0, 0.0, 1.0), facing: Vf::new(0.0, 0.0, 1.0, 0.0) });
            return Spot::still(bay.at, bay.facing, up);
        };
        let forward = level(forward).unwrap_or(Vf::new(0.0, 0.0, 1.0, 0.0));
        match ground_under(world, at) {
            Some(g) => Spot::still(Vf::new(at.x(), g, at.z(), 1.0), forward, up),
            None => Spot::still(at, forward, up),
        }
    }
}

/// The thrown blades' tables ([`game_sim::ragdoll::Tables`]), built the first time a blade steps.
fn blade_tables() -> &'static game_sim::ragdoll::Tables {
    static TABLES: std::sync::OnceLock<game_sim::ragdoll::Tables> = std::sync::OnceLock::new();
    TABLES.get_or_init(game_sim::ragdoll::Tables::build)
}

/// The gravity a helicopter is taken with off its `[Mass Properties]`: MX vs. ATV's player's with
/// the unwreck's (MD63f), MX Unleashed's with the part's force.
fn taken_gravity(mxvatv: bool, part: &game_sim::phy::Part) -> Vf {
    match mxvatv {
        true => game_sim::kiowa::mxvatv_taken_gravity(part.gravity_scale, part.mass),
        false => part.gravity,
    }
}

/// A machine the switch spawns on the player and takes away again: a car or the helicopter.
fn detour(kind: Kind) -> bool {
    kind.car().is_some() || kind == Kind::Kiowa || kind == Kind::Atv || kind == Kind::MxvatvCar
}

impl Garage {
    /// **Player `seat`'s modifiers on their cars and helicopter** (P272): each car's file and the
    /// helicopter's are `lot`'s stock ones with `mods` on them ([`game_sim::modifiers::Mods::car`],
    /// [`game_sim::modifiers::Mods::kiowa`]), so moving onto a set and back leaves the stock file. The
    /// helicopter being flown takes the new controller, rotor and aerodynamics at once (the step reads
    /// nothing else of the file); a car being driven takes its tires' grip and springs at once, which
    /// it reads off the file every step, and its engine and gearing, which its drivetrain copied when
    /// it was taken, at its next take. Both take the world's gravity at once (P371). With every knob
    /// at its default the files are the stock ones.
    pub fn modify(&mut self, lot: &Lot, mods: &game_sim::modifiers::Mods, seat: usize) {
        for car in &mut self.cars {
            if let Some(stock) = lot.cars.iter().find(|c| c.machine == car.machine && c.livery == car.livery) {
                car.car = stock.car.clone();
                mods.car(seat, &mut car.car);
                // The world's gravity (P371), which the car copies when it is taken and nothing
                // else writes after: the one being driven takes it at once.
                if let Some(driven) = car.driven.as_mut() {
                    driven.gravity = car.car.mass_properties.gravity;
                }
            }
        }
        if let Some(heli) = self.heli.as_mut()
            && let Some(stock) = lot.kiowa_of(heli.flier)
        {
            heli.phy = stock.phy.clone();
            mods.kiowa(seat, &mut heli.phy);
            if let Some(flown) = heli.flown.as_mut() {
                flown.kiowa.controller = heli.phy.controller;
                flown.kiowa.rotor = heli.phy.rotor;
                flown.kiowa.aero = heli.phy.aero;
                // And its gravity (P371) as the take gives it ([`KiowaRide::built`]); a wrecked one
                // keeps the wreck's, and its unwreck works the scale's out again.
                let part = &heli.phy.mass_properties;
                flown.ride.gravity_scale = part.gravity_scale;
                if !flown.wreckage.wrecked {
                    flown.ride.gravity = taken_gravity(flown.mxvatv.is_some(), part);
                }
            }
        }
        // The quad's (P287) are read as it is made: a quad already out keeps its numbers until the
        // next take, as a car out does.
        if let Some(atv) = self.atv.as_mut() {
            (atv.mods, atv.seat) = (*mods, seat);
        }
        // MX vs. ATV's car's (P288) likewise, as it is made.
        if let Some(car) = self.mxvatv_car.as_mut() {
            (car.mods, car.seat) = (*mods, seat);
        }
    }
}

impl Lot {
    /// The helicopter seat `copy` flies ([`Lot::kiowa`], [`own_flier`]).
    pub fn kiowa_of(&self, copy: usize) -> Option<&KiowaRide> {
        own_flier(&self.kiowa, copy)
    }

    /// Player `copy`'s helicopter: their own ([`Lot::kiowa_of`]), parked in their bay.
    pub fn heli_for(&self, copy: usize) -> Option<KiowaRide> {
        let mut heli = self.kiowa_of(copy)?.clone();
        heli.flier = copy;
        heli.bay = self.bay(Machine::Helicopter, copy).map(|b| b.spawn);
        Some(heli)
    }
}

impl Garage {
    /// The helicopter up, if it is.
    pub fn heli_up(&self) -> Option<&KiowaRide> {
        self.heli.as_ref().filter(|_| self.up == Kind::Kiowa)
    }
}

// ---- MX vs. ATV's quad (MD37d) -------------------------------------------------------------------

/// The word a quad pack's `mod.json` gives its kind, `machine: "atv"`.
pub const ATV_PACK_WORD: &str = "atv";

/// What the Garage's Quad row and the shell call a quad pick: its `.phy`'s stem with the `atv_`
/// taken off, the driving model and the class spaced out, and the sport twin (`atv_s_`) said:
/// `atv_Race250P` is "Race 250 P", `atv_s_Pro250A` "Pro 250 A Sport".
pub fn atv_label(phy: &str) -> String {
    let stem = atv_stem(phy);
    let lower = stem.to_ascii_lowercase();
    let (sport, rest) = match lower.strip_prefix("atv_s_") {
        Some(_) => (true, &stem[6..]),
        None => (false, stem.get(4..).filter(|_| lower.starts_with("atv_")).unwrap_or(stem)),
    };
    let mut out = String::new();
    let mut last: Option<char> = None;
    for c in rest.chars() {
        if let Some(l) = last
            && (l.is_ascii_digit() != c.is_ascii_digit() || (c.is_ascii_uppercase() && l.is_ascii_lowercase()))
        {
            out.push(' ');
        }
        out.push(c);
        last = Some(c);
    }
    if sport {
        out.push_str(" Sport");
    }
    out
}

/// The stem a pick is kept by (`atv_Race250P`), off a `.phy`'s path in the pack.
pub fn atv_stem(phy: &str) -> &str {
    let stem = phy.rsplit(['/', '\\']).next().unwrap_or(phy);
    // MX vs. ATV Untamed's quads' are BPBs (MD144: `Veh/atv_Race250P.phy.bpb`).
    let stem = stem.strip_suffix(".bpb").unwrap_or(stem);
    stem.strip_suffix(".phy").unwrap_or(stem)
}

/// The chassis model and its collision object's ray probe a quad's `.phy` rides with, by the build
/// its name says: `atv_s_*` the sport chassis (`ATV_S.mcf`'s `atv_s_chasis`), the rest the race
/// chassis (`ATV_R.mcf`'s `250R_atv_chasis`); each `Veh\Col\ATV_<R|S>_ChasisM.col`, its `m.col`.
pub fn atv_chassis(phy: &str) -> (&'static str, &'static str) {
    match atv_stem(phy).to_ascii_lowercase().starts_with("atv_s_") {
        true => ("atv_s_chasis.psg", "ATV_S_ChasisM.col"),
        false => ("250r_atv_chasis.psg", "ATV_R_ChasisM.col"),
    }
}

/// **MX vs. ATV's quad in the ride** (MD37d): one `.phy` of a quad pack (openmx-mods'
/// `mxvatv_atv`), its chassis model and its two collision objects, made into a quad each time it is
/// taken ([`game_sim::quad::Ride::spawn`] and [`game_sim::quad::Ride::rig`], MD123's, from the
/// files alone) and stepped on the world the bike rides ([`game_sim::quad::Ride::step`]). Like a car,
/// the switch spawns it on the player and takes it away again; nothing parks one, as no MX
/// Unleashed track has an ATV bay.
#[derive(Clone)]
pub struct AtvRide {
    /// The pack's `mod.json` id.
    pub pack: String,
    /// The `.phy`'s stem (`atv_Race250P`).
    pub phy: String,
    pub ini: Ini,
    pub model: std::sync::Arc<game_sim::quad::Model>,
    /// The chassis' `m.col` and `WreckATVm.col`, parsed.
    pub riding: game_sim::track::Rays,
    pub wreck: game_sim::track::Rays,
    /// The quad while the player is on it.
    pub ridden: Option<Box<Quad>>,
    /// Where it was last taken.
    pub taken_at: Vf,
    /// How many times it has wrecked since it was last taken.
    pub wrecks: u32,
    /// The game modifiers it is made on (P287) and whose: [`Garage::modify`] sets them, and the next
    /// take reads them ([`game_sim::modifiers::Mods::atv`]); the original's until then.
    pub mods: game_sim::modifiers::Mods,
    pub seat: usize,
    /// MD138a: the rider's stunt table as the quad's clips read it, which the drawn quad's look sets
    /// (`quad_draw::stunts`); empty, no clips are ticked.
    pub stunts: Vec<game_render::quad::Stunt>,
    /// MD144: whether it rides on MX vs. ATV Untamed's step ([`game_sim::quad::Ride::untamed`]), as an
    /// Untamed quad pack's `step` says.
    pub untamed: bool,
    /// MD165: the length of the rider's get-ready pause clip, which ends the pause; the look sets it.
    pub rider_pause: f32,
    /// MD179: the chassis' frame mesh (`Veh/Col/ATV_<R|S>_ChasisF.col`, [`game_sim::quad::hull_file`]),
    /// what the riders' bikes strike ([`AtvRide::hull`]); `None` for a pack without it, whose quad is in
    /// no bike's world.
    pub hull: Option<std::sync::Arc<game_sim::track::Mesh>>,
}

impl std::fmt::Debug for AtvRide {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AtvRide").field("pack", &self.pack).field("phy", &self.phy).field("ridden", &self.ridden.is_some()).field("wrecks", &self.wrecks).finish()
    }
}

/// A quad out: the ride and its trigger probe's segments, which every step sweeps.
#[derive(Clone)]
pub struct Quad {
    pub ride: game_sim::quad::Ride,
    pub segments: [[Vf; 2]; 4],
    /// Whether it was down (wrecked) last tick, for counting wrecks.
    pub was_down: bool,
    /// MD138a: its clips, ticked after each step ([`game_render::quad::Driver`]); `None` with no
    /// stunt table ([`AtvRide::stunts`]).
    pub clips: Option<game_render::quad::Driver>,
}

impl AtvRide {
    /// The quad off a pack's files (`read` by their paths in the pack), its `.phy` `phy`: the
    /// `.phy`, the chassis and both collision objects ([`atv_chassis`], [`game_sim::quad::WRECK_FILE`]),
    /// each checked by building a quad at the origin. `Err` with what is missing or does not read.
    pub fn read(pack: &str, phy: &str, read: &mut dyn FnMut(&str) -> Option<Vec<u8>>) -> Result<AtvRide, String> {
        let (psg, col) = atv_chassis(phy);
        let mut file = |name: &str| read(name).ok_or_else(|| format!("{pack} has no {name}"));
        let ini = match phy.to_ascii_lowercase().ends_with(".bpb") {
            true => game_sim::bpb::ini(&file(phy)?).map_err(|e| format!("{phy}: {e}"))?,
            false => Ini::parse_bytes(&file(phy)?),
        };
        let model = game_sim::quad::Model::parse(&file(&format!("Veh/Anim/{psg}"))?).map_err(|e| format!("{psg}: {e}"))?;
        let rays = |b: Vec<u8>, what: &str| game_sim::track::Rays::parse(&b).map_err(|e| format!("{what}: {e}"));
        let riding = rays(file(&format!("Veh/Col/{col}"))?, col)?;
        let wreck = rays(file(&format!("Veh/Col/{}", game_sim::quad::WRECK_FILE))?, game_sim::quad::WRECK_FILE)?;
        let hull = game_sim::quad::hull_file(col).and_then(|f| {
            let bytes = read(&format!("Veh/Col/{f}"))?;
            match game_sim::track::Mesh::parse(&bytes) {
                Ok(m) => Some(std::sync::Arc::new(m)),
                Err(e) => {
                    eprintln!("atv: {f}: {e}");
                    None
                }
            }
        });
        let atv = AtvRide { pack: pack.to_string(), phy: atv_stem(phy).to_string(), ini, model: std::sync::Arc::new(model), riding, wreck, ridden: None, taken_at: Vf::default(), wrecks: 0, mods: game_sim::modifiers::Mods::original(), seat: 0, stunts: Vec::new(), untamed: false, rider_pause: 0.0, hull };
        atv.made(Vf::new(0.0, 0.0, 0.0, 1.0), Vf::new(0.0, 0.0, 1.0, 1.0), None)?;
        Ok(atv)
    }

    /// The quad made standing at `at` facing `heading`, the world's box `bounds`, with its record,
    /// tail and wreck.
    fn made(&self, at: Vf, heading: Vf, bounds: Option<(Vf, Vf)>) -> Result<Quad, String> {
        let curve = game_sim::camera::CurveTable::build();
        // MD261: an Untamed quad's part reader box is Untamed's.
        let read = if self.untamed { game_sim::quad::Load::read_untamed_model } else { game_sim::quad::Load::read_model };
        let mut load = read(&self.ini, &self.model, at, heading, &curve).map_err(|e| format!("{}: {e}", self.phy))?;
        self.mods.atv(self.seat, &mut load);
        let mut ride = game_sim::quad::Ride::spawn(&load, &self.model, at, heading, bounds, Vec::new());
        ride.rig(&load, &self.riding, &self.wreck);
        if self.untamed {
            ride.untamed();
        }
        let segments = ride.trigger_segments().ok_or_else(|| format!("{}: no trigger probe", self.phy))?;
        self.mods.atv_body(self.seat, &mut ride.body);
        let clips = (!self.stunts.is_empty()).then(|| {
            let mut d = game_render::quad::Driver::new(self.stunts.clone());
            d.motion.pause_length = self.rider_pause;
            d
        });
        Ok(Quad { ride, segments, was_down: false, clips })
    }

    /// The quad made to ride on MX vs. ATV Untamed's step (MD144, [`game_sim::quad::Ride::untamed`]: its
    /// preload, backflip, 360, hazard clock, node update and stunt ids), as an Untamed quad pack's `step`
    /// says.
    pub fn on_untamed_step(mut self) -> AtvRide {
        self.untamed = true;
        self
    }

    /// The quad taken at `from`: made standing on the ground under the spot, facing along it, at
    /// rest. `None`, and nothing taken, with no ground there.
    pub fn take(&mut self, from: &Spot, world: &mut dyn World) -> Option<()> {
        let g = ground_under(world, from.at)?;
        let at = Vf::new(from.at.x(), g, from.at.z(), 1.0);
        let f = level(from.forward).unwrap_or(Vf::new(0.0, 0.0, 1.0, 0.0));
        let bounds = world.area().map(|a| (Vf::new(0.0, 0.0, 0.0, 1.0), Vf::new(a.width.0, 0.0, a.depth.0, 1.0)));
        let quad = self.made(at, Vf::new(f.x(), 0.0, f.z(), 1.0), bounds).ok()?;
        self.ridden = Some(Box::new(quad));
        self.taken_at = at;
        self.wrecks = 0;
        Some(())
    }

    /// One tick of it on the seat's `controls` (the bike's, as its pad maps them), over `world`.
    pub fn step(&mut self, controls: &Controls, dt: F, world: &mut dyn World) {
        self.step_met(controls, dt, world, None);
    }

    /// [`AtvRide::step`] among the riders' bikes (MD179): `met` the mirrors of their strikes on its
    /// hull and their chassis ([`game_sim::quad::Ride::step_met`]).
    pub fn step_met(&mut self, controls: &Controls, dt: F, world: &mut dyn World, met: Option<&flight::Met>) {
        let Some(q) = self.ridden.as_deref_mut() else { return };
        q.ride.rest.clear();
        q.ride.step_met(controls, dt, world, q.segments, met);
        if let Some(clips) = &mut q.clips {
            clips.tick(&q.ride, dt.0);
        }
        let down = q.ride.down();
        if down && !q.was_down {
            self.wrecks += 1;
        }
        q.was_down = down;
    }

    /// It among the other seats' quads while it is out (N29, [`quads_abreast`]), for seat `seat`.
    /// `None` for a quad not out, or with no hull mesh, which steps alone ([`AtvRide::step_met`]).
    pub fn abreast<'a>(&'a mut self, controls: Controls, seat: usize, met: Option<&'a flight::Met>) -> Option<Abreast<'a>> {
        let hull = self.hull.as_deref()?;
        let q = self.ridden.as_deref_mut()?;
        Some(Abreast { segments: q.segments, ride: &mut q.ride, controls, seat, hull, riding: &self.riding, met })
    }

    /// After [`quads_abreast`]: its clips ticked and its wreck counted, as [`AtvRide::step_met`] does.
    pub fn abreast_after(&mut self, dt: F) {
        let Some(q) = self.ridden.as_deref_mut() else { return };
        if let Some(clips) = &mut q.clips {
            clips.tick(&q.ride, dt.0);
        }
        let down = q.ride.down();
        if down && !q.was_down {
            self.wrecks += 1;
        }
        q.was_down = down;
    }

    /// Its hull as the riders' bikes meet it while it is out (MD179, [`game_sim::quad::Ride::hull`]),
    /// for seat `seat`: `None` for a quad not out, or with no hull mesh or no record.
    pub fn hull(&self, seat: usize) -> Option<game_sim::rider_contact::Hull<'_>> {
        self.ridden.as_ref()?.ride.hull(seat, self.hull.as_deref()?)
    }

    /// Its body as a bike's resolve pushes it (MD179, [`game_sim::quad::Ride::flown`]), the copy
    /// nearest `from`.
    pub fn flown(&self, seat: usize, from: Vf, world: &dyn World) -> Option<game_sim::rider_contact::Flown> {
        self.ridden.as_ref()?.ride.flown(seat, from, world)
    }

    /// The body a bike's resolve pushed, written back (MD179, [`game_sim::quad::Ride::pushed`]).
    pub fn pushed(&mut self, by: &game_sim::rider_contact::Flown) {
        if let Some(q) = self.ridden.as_deref_mut() {
            q.ride.pushed(by);
        }
    }

    /// Its ride, while it is out.
    pub fn quad(&self) -> Option<&game_sim::quad::Ride> {
        Some(&self.ridden.as_ref()?.ride)
    }

    /// The matrix it is drawn by: its scene node's world rows and origin, while it is out.
    pub fn matrix(&self) -> Option<game_sim::math::Mat4> {
        Some(game_sim::math::Mat4(self.ridden.as_ref()?.ride.bike.parts.scene.nodes[0].world))
    }

    /// Its scene node's origin and forward row, while it is out.
    fn place(&self) -> Option<(Vf, Vf)> {
        let m = self.matrix()?.0;
        Some((Vf::new(m[3].x(), m[3].y(), m[3].z(), 1.0), Vf::new(m[2].x(), m[2].y(), m[2].z(), 0.0)))
    }

    /// What the shell says of it while it is out: how far it went from where it was taken, how
    /// fast, whether all four are down, in the air or wrecked, and how many times it wrecked.
    pub fn report(&self) -> Option<String> {
        let q = self.ridden.as_ref()?;
        let (at, _) = self.place()?;
        let gone = (at.x() - self.taken_at.x()).hypot(at.z() - self.taken_at.z());
        let state = match (q.ride.down(), q.ride.q.airborne, q.ride.q.all_down) {
            (true, _, _) => "wrecked",
            (false, true, _) => "in the air",
            (false, false, true) => "on all four",
            (false, false, false) => "on some wheels",
        };
        Some(format!(
            "atv: {} {gone:.1} ft from where it was taken, at {:.1}, {:.1}, {:.1}, {:.1} ft/s, {state}, wrecked {} times",
            self.phy,
            at.x(),
            at.y(),
            at.z(),
            q.ride.q.speed_len.0,
            self.wrecks,
        ))
    }

    /// The player on it, for whatever is put where they are: on the ground under the quad,
    /// upright, along its heading flattened, stopped; its own place with no ground under it.
    pub fn spot(&self, world: &mut dyn World) -> Spot {
        let up = Vf::new(0.0, 1.0, 0.0, 0.0);
        let Some((at, forward)) = self.place() else {
            return Spot::still(self.taken_at, Vf::new(0.0, 0.0, 1.0, 0.0), up);
        };
        let forward = level(forward).unwrap_or(Vf::new(0.0, 0.0, 1.0, 0.0));
        match ground_under(world, at) {
            Some(g) => Spot::still(Vf::new(at.x(), g, at.z(), 1.0), forward, up),
            None => Spot::still(at, forward, up),
        }
    }
}

impl Garage {
    /// The quad, while it is up.
    pub fn atv_up(&self) -> Option<&AtvRide> {
        self.atv.as_ref().filter(|_| self.up == Kind::Atv)
    }

    /// [`Garage::atv_up`] to step (N29, [`AtvRide::abreast`]).
    pub fn atv_up_mut(&mut self) -> Option<&mut AtvRide> {
        self.atv.as_mut().filter(|_| self.up == Kind::Atv)
    }
}

// ---- MX vs. ATV's cars (MD39c) -----------------------------------------------------------------

/// The machine a car pack's `cars` word is (openmx-mods' `import-atv cars`): `buggy`,
/// `monstertruck`, `baja`, `golfcart` or `sandrail`, any case.
pub fn mxvatv_machine(word: &str) -> Option<game_sim::car::MxvatvMachine> {
    use game_sim::car::MxvatvMachine as M;
    match word.to_ascii_lowercase().as_str() {
        "buggy" => Some(M::Buggy),
        "monstertruck" => Some(M::MonsterTruck),
        "baja" => Some(M::Baja),
        "golfcart" => Some(M::GolfCart),
        "sandrail" => Some(M::Sandrail),
        _ => None,
    }
}

/// One of the five's profile in MX vs. ATV's `Aud\\carengine.aud`, spelt as the file spells it (MD157).
pub fn mxvatv_car_profile(machine: game_sim::car::MxvatvMachine) -> &'static str {
    use game_sim::car::MxvatvMachine as M;
    match machine {
        M::Buggy => "buggy",
        M::MonsterTruck => "monstertruck",
        M::Baja => "baja",
        M::GolfCart => "golfcart",
        M::Sandrail => "SandRail",
    }
}

/// The name the shell keeps one of the five's engine under among the ride's car engines (MD157):
/// its own, as MX Unleashed's cars' `carengine.aud` has a `[buggy]` and a `[baja]` of its own.
pub fn mxvatv_car_voice(machine: game_sim::car::MxvatvMachine) -> &'static str {
    use game_sim::car::MxvatvMachine as M;
    match machine {
        M::Buggy => "mxvatv:buggy",
        M::MonsterTruck => "mxvatv:monstertruck",
        M::Baja => "mxvatv:baja",
        M::GolfCart => "mxvatv:golfcart",
        M::Sandrail => "mxvatv:sandrail",
    }
}

/// What the shell calls one of the five.
pub fn mxvatv_car_label(machine: game_sim::car::MxvatvMachine) -> &'static str {
    use game_sim::car::MxvatvMachine as M;
    match machine {
        M::Buggy => "Buggy",
        M::MonsterTruck => "Monster Truck",
        M::Baja => "Baja",
        M::GolfCart => "Golf Cart",
        M::Sandrail => "Sandrail",
    }
}

/// **One of MX vs. ATV's five cars in the ride** (MD39c): its `.phy` and chassis model off a car
/// pack (openmx-mods' `mxvatv_cars`), built into the car as it loads with no RAM image
/// ([`game_sim::atv_car::Load`], MD150's) and, each time it is taken, made into the car SLUS-21104's
/// step drives on an MX Unleashed world ([`game_sim::atv_car::Ride`], MD149's), stepped on the
/// seat's pad. Like the quad, the switch spawns it on the player and takes it away again; nothing
/// parks one.
#[derive(Clone)]
pub struct MxvatvCarRide {
    /// The pack's `mod.json` id.
    pub pack: String,
    pub machine: game_sim::car::MxvatvMachine,
    /// The car as its files build it, standing at the origin.
    pub load: std::sync::Arc<game_sim::atv_car::Load>,
    /// The car while the player is in it.
    pub ridden: Option<Box<game_sim::atv_car::Ride>>,
    /// Where it was last taken, and the flattened heading it was taken along.
    pub taken_at: Vf,
    pub taken_along: Vf,
    /// How many times it has wrecked since it was last taken, and whether it was down last tick.
    pub wrecks: u32,
    was_down: bool,
    /// The modifiers it is made on, and whose (P288, [`Garage::modify`]): read as it is taken.
    pub mods: game_sim::modifiers::Mods,
    pub seat: usize,
    /// Its `<car>m.col` ray probe (MD149b, [`MxvatvCarRide::with_record`]): each car made is rigged
    /// with its collision record on it. `None`, and the car meets only the ground, by its tires.
    pub riding: Option<game_sim::track::Rays>,
}

impl std::fmt::Debug for MxvatvCarRide {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MxvatvCarRide").field("pack", &self.pack).field("machine", &self.machine).field("ridden", &self.ridden.is_some()).field("wrecks", &self.wrecks).finish()
    }
}

impl MxvatvCarRide {
    /// The car `car` (a car pack's word for it) off a car pack, its `.phy` `phy` and its chassis
    /// model `psg` (`read` by their paths in the pack): the `.phy` read as MX vs. ATV's car and the
    /// model's tire nodes and box, placed at the origin facing `+z` as the car's setup places them
    /// ([`game_sim::atv_car::tire_points`]). `Err` with what is missing or does not read.
    pub fn read(pack: &str, car: &str, phy: &str, psg: &str, read: &mut dyn FnMut(&str) -> Option<Vec<u8>>) -> Result<MxvatvCarRide, String> {
        let machine = mxvatv_machine(car).ok_or_else(|| format!("{pack}: {car:?} is none of MX vs. ATV's five cars"))?;
        let mut file = |name: &str| read(name).ok_or_else(|| format!("{pack} has no {name}"));
        // MX vs. ATV Untamed's `.phy` is a BPB (MD161's pack: `Veh/monstertruck.phy.bpb`).
        let ini = if phy.to_ascii_lowercase().ends_with(".bpb") { game_sim::bpb::ini(&file(phy)?).map_err(|e| format!("{phy}: {e}"))? } else { Ini::parse_bytes(&file(phy)?) };
        let model = game_sim::quad::Model::parse(&file(psg)?).map_err(|e| format!("{psg}: {e}"))?;
        let origin = game_sim::quad::spawn_frame(Vf::new(0.0, 0.0, 0.0, 1.0), Vf::new(0.0, 0.0, 1.0, 1.0));
        let points = game_sim::atv_car::tire_points(&model, &origin).map_err(|e| format!("{psg}: {e}"))?;
        let curve = game_sim::camera::CurveTable::build();
        let load = game_sim::atv_car::Load::read(&ini, machine, model.half_box(&origin), points, &curve);
        Ok(MxvatvCarRide { pack: pack.to_string(), machine, load: std::sync::Arc::new(load), ridden: None, taken_at: Vf::default(), taken_along: Vf::default(), wrecks: 0, was_down: false, mods: game_sim::modifiers::Mods::original(), seat: 0, riding: None })
    }

    /// The car with its collision record (MD149b): `col`, its `<car>m.col` (`read` by its path in the
    /// pack), the ray probe every car made is rigged on ([`game_sim::atv_car::Ride::rig`]). An empty
    /// `col` (a pack listing none) leaves it without. `Err` with a `col` that is missing or does not read.
    pub fn with_record(mut self, col: &str, read: &mut dyn FnMut(&str) -> Option<Vec<u8>>) -> Result<MxvatvCarRide, String> {
        if col.is_empty() {
            return Ok(self);
        }
        let bytes = read(col).ok_or_else(|| format!("{} has no {col}", self.pack))?;
        self.riding = Some(game_sim::track::Rays::parse(&bytes).map_err(|e| format!("{col}: {e}"))?);
        Ok(self)
    }

    /// What the shell calls it.
    pub fn label(&self) -> &'static str {
        mxvatv_car_label(self.machine)
    }

    /// The car made to ride on MX vs. ATV Untamed's car step (MD161, [`game_sim::atv_car::Load::untamed`]:
    /// the preload cue, the vehicle force, the hazard clock, the input step's clutch, the PostProcess's
    /// yaw hold and the body's per-time angular damping), as an Untamed car pack's `step` says.
    pub fn on_untamed_step(mut self) -> MxvatvCarRide {
        std::sync::Arc::make_mut(&mut self.load).untamed = true;
        self
    }

    /// Whether it rides on MX vs. ATV Untamed's car step.
    pub fn untamed(&self) -> bool {
        self.load.untamed
    }

    /// How high over the ground its node stands for its lowest tire bottom to be a foot over it.
    pub fn lift(&self) -> f32 {
        let car = self.load.car();
        car.tires.iter().map(|t| t.radius.0 - t.mount.y()).fold(0.0f32, f32::max) + 1.0
    }

    /// The car made standing over `at` (on its ground) facing `forward` (flattened), still, on the
    /// seat's modifiers (P288): with every one of its knobs at the default, on the pack's file as read.
    pub fn made(&self, at: Vf, forward: Vf) -> game_sim::atv_car::Ride {
        let yaw = forward.x().atan2(forward.z());
        let quat = Vf::new(0.0, (yaw / 2.0).sin(), 0.0, (yaw / 2.0).cos());
        let at = Vf::new(at.x(), at.y() + self.lift(), at.z(), 1.0);
        let world = [game_sim::modifiers::Knob::Gravity, game_sim::modifiers::Knob::AirDrag];
        let modded = game_sim::modifiers::Category::MxvatvCars.knobs().into_iter().chain(world).any(|k| self.mods.get(self.seat, k) != game_sim::modifiers::ORIGINAL);
        let rigged = |load: &game_sim::atv_car::Load| {
            let mut ride = load.ride(at, quat, F::ZERO);
            if let Some(riding) = &self.riding {
                ride.rig(load, riding);
            }
            ride
        };
        if !modded {
            return rigged(&self.load);
        }
        let mut load = (*self.load).clone();
        self.mods.mxvatv_car(self.seat, &mut load.file.car);
        self.mods.mxvatv_car_part(self.seat, &mut load.part);
        rigged(&load)
    }

    /// The car taken at `from`: made standing over the ground under the spot, facing along it, at
    /// rest. `None`, and nothing taken, with no ground there.
    pub fn take(&mut self, from: &Spot, world: &mut dyn World) -> Option<()> {
        let g = ground_under(world, from.at)?;
        let at = Vf::new(from.at.x(), g, from.at.z(), 1.0);
        let f = level(from.forward).unwrap_or(Vf::new(0.0, 0.0, 1.0, 0.0));
        self.ridden = Some(Box::new(self.made(at, f)));
        (self.taken_at, self.taken_along, self.wrecks, self.was_down) = (at, f, 0, false);
        Some(())
    }

    /// One tick of it on `pad` through `table` (the ride's bindings), over `world`.
    pub fn step(&mut self, pad: &game_sim::input::Pad, table: &game_sim::bindings::Table, dt: F, world: &mut dyn World) {
        let Some(r) = self.ridden.as_deref_mut() else { return };
        r.rest.clear();
        r.step(pad, table, dt, world);
        self.count_wreck();
    }

    /// One more wreck when it went down this tick.
    fn count_wreck(&mut self) {
        let Some(r) = self.ridden.as_deref() else { return };
        let down = r.down();
        if down && !self.was_down {
            self.wrecks += 1;
        }
        self.was_down = down;
    }

    /// The car seeded as `ride` (MD159: a car read off a RAM image of the original's), taken where its
    /// node stands, along its forward row flattened, with no wrecks yet.
    pub fn seed(&mut self, ride: game_sim::atv_car::Ride) {
        self.was_down = ride.down();
        self.ridden = Some(Box::new(ride));
        let (at, forward) = self.place().expect("a car is out");
        (self.taken_at, self.taken_along, self.wrecks) = (at, level(forward).unwrap_or(Vf::new(0.0, 0.0, 1.0, 0.0)), 0);
    }

    /// **One tick of it on `pad` through `table`, the car's frame answered by `rest`** (MD159): the
    /// pad's input step as [`MxvatvCarRide::step`] takes it, then the car's frame alone through the
    /// Ride's own chain with `rest` in place of an MX Unleashed world
    /// ([`game_sim::atv_car::Ride::frame_with`]: no collision record, world box, class update or
    /// put-back spot), and its wrecks counted; `rest` back, `None` with no car out.
    pub fn step_with<R: game_sim::atv_car::Steps>(&mut self, pad: &game_sim::input::Pad, table: &game_sim::bindings::Table, dt: F, rest: R) -> Option<R> {
        let r = self.ridden.as_deref_mut()?;
        r.rest.clear();
        r.pad(pad, &game_sim::input::AxisRange::PLAYER, table);
        let rest = r.frame_with(dt, rest);
        self.count_wreck();
        Some(rest)
    }

    /// The matrix it is drawn by: its scene node's world rows and origin, while it is out.
    pub fn matrix(&self) -> Option<game_sim::math::Mat4> {
        Some(game_sim::math::Mat4(self.ridden.as_ref()?.vehicle.scene.nodes[0].world))
    }

    /// Its scene node's origin and forward row, while it is out.
    fn place(&self) -> Option<(Vf, Vf)> {
        let m = self.matrix()?.0;
        Some((Vf::new(m[3].x(), m[3].y(), m[3].z(), 1.0), Vf::new(m[2].x(), m[2].y(), m[2].z(), 0.0)))
    }

    /// What its engine voice reads while it is out (MD157), as [`CarRide::engine_sound`] a car's: the
    /// step's sound pitch, the engine's redline, the gas after its rate limit, where its node is and
    /// how fast its body goes. The profile is [`mxvatv_car_voice`]'s, which the shell keys the pack's
    /// `carengine.aud` profile under. `None` without an engine.
    pub fn engine_sound(&self) -> Option<EngineSound> {
        let r = self.ridden.as_ref()?;
        let (at, _) = self.place()?;
        let v = r.body.velocity;
        Some(EngineSound {
            profile: mxvatv_car_voice(self.machine),
            pitch: r.state.engine.pitch.0,
            top: r.keys.engine.as_ref()?.redline.0,
            throttle: r.state.gas.0,
            at: [at.x(), at.y(), at.z()],
            vel: [v.x(), v.y(), v.z()],
        })
    }

    /// What the shell says of it while it is out: which car, how far it went from where it was
    /// taken, how fast, whether all four are down, in the air or wrecked, how many times it
    /// wrecked, its body's position and velocity words, and the ground point and heading it was taken
    /// at (the bits, for comparing runs and for making the same car again).
    pub fn report(&self) -> Option<String> {
        let r = self.ridden.as_ref()?;
        let (at, _) = self.place()?;
        let gone = (at.x() - self.taken_at.x()).hypot(at.z() - self.taken_at.z());
        let grounded = r.car.tires.iter().filter(|t| t.grounded).count();
        let state = match (r.down(), grounded) {
            (true, _) => "wrecked",
            (false, 0) => "in the air",
            (false, 4) => "on all four",
            (false, _) => "on some wheels",
        };
        let (p, v) = (r.body.position, r.body.velocity);
        let speed = v.x().hypot(v.z());
        Some(format!(
            "mxvatv car: {} {gone:.1} ft from where it was taken, at {:.1}, {:.1}, {:.1}, {speed:.1} ft/s, {state}, wrecked {} times, body {:08x} {:08x} {:08x} {:08x} {:08x} {:08x}, taken at {:08x} {:08x} {:08x} along {:08x} {:08x}",
            mxvatv_car_label(self.machine),
            at.x(),
            at.y(),
            at.z(),
            self.wrecks,
            p.x().to_bits(),
            p.y().to_bits(),
            p.z().to_bits(),
            v.x().to_bits(),
            v.y().to_bits(),
            v.z().to_bits(),
            self.taken_at.x().to_bits(),
            self.taken_at.y().to_bits(),
            self.taken_at.z().to_bits(),
            self.taken_along.x().to_bits(),
            self.taken_along.z().to_bits(),
        ))
    }

    /// The player in it, for whatever is put where they are: on the ground under the car, upright,
    /// along its heading flattened, stopped; its own place with no ground under it.
    pub fn spot(&self, world: &mut dyn World) -> Spot {
        let up = Vf::new(0.0, 1.0, 0.0, 0.0);
        let Some((at, forward)) = self.place() else {
            return Spot::still(self.taken_at, Vf::new(0.0, 0.0, 1.0, 0.0), up);
        };
        let forward = level(forward).unwrap_or(Vf::new(0.0, 0.0, 1.0, 0.0));
        match ground_under(world, at) {
            Some(g) => Spot::still(Vf::new(at.x(), g, at.z(), 1.0), forward, up),
            None => Spot::still(at, forward, up),
        }
    }
}

impl Garage {
    /// The MX vs. ATV car, while it is up.
    pub fn mxvatv_car_up(&self) -> Option<&MxvatvCarRide> {
        self.mxvatv_car.as_ref().filter(|_| self.up == Kind::MxvatvCar)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A `machine.txt` in the disc's shape, with numbers of this file's own rather than a track's.
    const MACHINES: &str = "[Machines]\nNumberOfMachines = 1\n\n[Biplane1]\nType = Biplane\n\
        Position = 100, 20, -50\nDirection = 0, 0, -1\nHasPlayer = 1\n";

    #[test]
    fn the_biplane_is_parked_where_machine_txt_says() {
        let s = Spawn::biplane(MACHINES.as_bytes(), 0).unwrap();
        assert_eq!((s.at.x(), s.at.y(), s.at.z(), s.at.w()), (100.0, 20.0, -50.0, 1.0));
        assert_eq!((s.facing.x(), s.facing.y(), s.facing.z()), (0.0, 0.0, -1.0));
        assert_eq!(Spawn::biplane(MACHINES.as_bytes(), 1), None, "there is no second player's plane");
        assert_eq!(Spawn::biplane(b"[Machines]\n", 0), None);
    }

    #[test]
    fn mx_unleasheds_second_seat_on_the_first_seats_livery_wears_the_other() {
        // P315b: each seat its own livery, and the second on the first's the alternate.
        let mut seats = [Fliers { original: [1, 0], ..Fliers::default() }, Fliers { original: [1, 1], ..Fliers::default() }];
        tell_apart(&mut seats);
        assert_eq!([seats[0].original_of(Machine::Biplane), seats[1].original_of(Machine::Biplane)], [1, 0]);
        assert_eq!([seats[0].original_of(Machine::Helicopter), seats[1].original_of(Machine::Helicopter)], [0, 1]);
        assert_eq!(seats[1].model(Machine::Biplane, &Machine::Biplane.models()[..LIVERIES]), "biplane");
        assert_eq!(Machine::Helicopter.pack_word(), Some("kiowa"));
        assert_eq!(Machine::Buggy.pack_word(), None);
    }

    #[test]
    fn four_seats_on_mx_unleasheds_first_skins_alternate_the_liveries() {
        // P315h: one flier a seat, told apart two by two: the second on the first's skin and the
        // fourth on the third's wear the alternate, as the copies' liveries cycle.
        let mut seats: Vec<Fliers> = (0..4).map(|_| Fliers::default()).collect();
        tell_apart(&mut seats);
        let worn: Vec<usize> = seats.iter().map(|s| s.original_of(Machine::Biplane)).collect();
        assert_eq!(worn, [0, 1, 0, 1]);
        // A third seat that picked the alternate keeps it, and a fourth on it too wears the first.
        let mut seats: Vec<Fliers> = [0, 0, 1, 1].into_iter().map(|o| Fliers { original: [o, o], ..Fliers::default() }).collect();
        tell_apart(&mut seats);
        let worn: Vec<usize> = seats.iter().map(|s| s.original_of(Machine::Helicopter)).collect();
        assert_eq!(worn, [0, 1, 1, 0]);
    }

    #[test]
    fn every_seat_finds_its_own_flier_and_a_late_one_its_liverys() {
        // P315h: a seat's entry of a per-seat list; one past the list takes its livery's, then the first.
        let four = ["p1", "p2", "p3", "p4"];
        assert_eq!((0..4).map(|i| *own_flier(&four, i).unwrap()).collect::<Vec<_>>(), four);
        assert_eq!((own_flier(&four, 4), own_flier(&four, 5)), (Some(&"p1"), Some(&"p2")));
        assert_eq!(own_flier(&["p1"], 1), Some(&"p1"));
        assert_eq!(own_flier::<&str>(&[], 0), None);
        let mut ground = |_: Vf| 0.0;
        let mut lot = Lot::new(TWO_OF_EACH.as_bytes(), 4, &mut ground);
        lot.lift = vec![Some(F(1.0)), Some(F(2.0)), Some(F(3.0)), Some(F(4.0))];
        // The file parks two: the copies beside them carry none.
        let lifts: Vec<Option<F>> = (0..4).map(|p| lot.plane(p, None).unwrap().lift).collect();
        assert_eq!(lifts, [Some(F(1.0)), Some(F(2.0)), None, None]);
        assert_eq!((0..4).map(|p| lot.plane(p, None).unwrap().flier).collect::<Vec<_>>(), [0, 1, 2, 3]);
        assert_eq!((lot.lift_of(2), lot.lift_of(5)), (Some(F(3.0)), Some(F(2.0))));
    }

    #[test]
    fn mxvatv_fliers_fly_slus_21104s_steps_and_mx_unleasheds_do_not() {
        // MD80e: the plane built off MX vs. ATV's file carries the switch MD80b's steps branch on, and
        // the helicopter the pedal MD80c's do; MX Unleashed's builds carry neither.
        use game_sim::world::Flat;
        let plane = "[Aero]\nChord = 4\nModelOneChord = 5\nModelTwoChord = 6\n";
        let one = mxvatv_flight(plane.as_bytes(), true, |_| {});
        let two = mxvatv_flight(plane.as_bytes(), false, |_| {});
        assert!(one.mxvatv && two.mxvatv);
        assert!(!Flight::new(&game_sim::phy::Plane::read_bytes(plane.as_bytes())).mxvatv);
        let heli = "[Mass Properties]\nMass = 10\n";
        let mut floor = Flat::default();
        let at = Vf::new(0.0, 0.0, 0.0, 1.0);
        let forward = Vf::new(0.0, 0.0, 1.0, 0.0);
        let atv = KiowaRide::new_mxvatv(heli.as_bytes(), false, 0, None);
        assert!(atv.mxvatv.is_some() && atv.built(at, forward, &mut floor).mxvatv.is_some());
        let mxu = KiowaRide::new(heli.as_bytes(), 0, None);
        assert!(mxu.mxvatv.is_none() && mxu.built(at, forward, &mut floor).mxvatv.is_none());
    }

    #[test]
    fn an_mxvatv_helicopter_puts_back_as_slus_21104_by_its_model_origin() {
        // MD214: MX vs. ATV's helicopter is built with SLUS-21104's put-back, its spawn the model's
        // origin (the body's centre is that plus its turned centre of gravity); MX Unleashed's keeps
        // its own, its spawn the centre.
        use game_sim::world::Flat;
        let heli = "[Mass Properties]\nMass = 10\nCofG = 0, 5.5, 0\n";
        let mut floor = Flat::default();
        let at = Vf::new(3.0, 1.0, -2.0, 1.0);
        let forward = Vf::new(0.0, 0.0, 1.0, 0.0);
        let atv = KiowaRide::new_mxvatv(heli.as_bytes(), false, 0, None).built(at, forward, &mut floor);
        assert!(atv.wreckage.mxvatv);
        assert_eq!(atv.wreckage.spawn[0], at);
        assert_eq!(atv.wreckage.place, atv.wreckage.spawn);
        let mxu = KiowaRide::new(heli.as_bytes(), 0, None).built(at, forward, &mut floor);
        assert!(!mxu.wreckage.mxvatv);
        assert_eq!(mxu.wreckage.spawn[0], mxu.ride.body.position);
    }

    #[test]
    fn a_pack_plane_takes_slus_21104s_record_only_over_its_terrain() {
        // MD110a1: the record's pass asks only SLUS-21104's terrain, so a world without it keeps MX
        // Unleashed's search and resolution.
        use game_sim::world::Flat;
        let terrain = game_sim::atv_ground::Terrain {
            map: None,
            min: Vf::ZERO,
            max: Vf::ZERO,
            margin: F::ZERO,
            per_sample: F::ONE,
            height_scale: F::ONE,
            coarse: false,
            split_one_way: true,
        };
        assert!(takes_mxvatv_record(&game_sim::handling::ground::Under(terrain)));
        assert!(!takes_mxvatv_record(&Flat::default()));
        let record = flight::MxvatvRecord::default();
        let plane = || mxvatv_flight(b"[Aero]\nChord = 4\n", true, |_| {});
        assert!(with_mxvatv_record_on(plane(), Some(&record), true).record_mxvatv.is_some());
        assert!(with_mxvatv_record_on(plane(), Some(&record), false).record_mxvatv.is_none());
        assert!(with_mxvatv_record_on(plane(), None, true).record_mxvatv.is_none());
    }

    #[test]
    fn an_mxvatv_helicopter_flies_slus_21104s_record_only_over_its_terrain() {
        // MD115a: as MD110a1's plane, the record's pass asks only SLUS-21104's terrain, so the
        // helicopter takes it only there; MX Unleashed's helicopter never does.
        use game_sim::world::Flat;
        let terrain = game_sim::atv_ground::Terrain {
            map: None,
            min: Vf::ZERO,
            max: Vf::ZERO,
            margin: F::ZERO,
            per_sample: F::ONE,
            height_scale: F::ONE,
            coarse: false,
            split_one_way: true,
        };
        let heli = "[Mass Properties]\nMass = 10\n[Wrecks]\nWreckRotorRadius = 20.0\nWreckRotorHeight = 11.0\n";
        let (at, forward) = (Vf::new(0.0, 5.0, 0.0, 1.0), Vf::new(0.0, 0.0, 1.0, 0.0));
        let with = |mut k: KiowaRide| {
            k.record = Some(flight::MxvatvRecord::default());
            k
        };
        let mut under = game_sim::handling::ground::Under(terrain);
        let mut atv = with(KiowaRide::new_mxvatv(heli.as_bytes(), false, 0, None));
        assert!(atv.built(at, forward, &mut under).record.is_some());
        assert!(atv.built(at, forward, &mut Flat::default()).record.is_none());
        assert!(with(KiowaRide::new(heli.as_bytes(), 0, None)).built(at, forward, &mut under).record.is_none());
        assert!(KiowaRide::new_mxvatv(heli.as_bytes(), false, 0, None).built(at, forward, &mut under).record.is_none());
        // A frame over the terrain runs the record's pass and resolve: with no map under it nothing
        // is met, and it falls.
        atv.flown = Some(atv.built(at, forward, &mut under));
        let tables = game_sim::ride::Tables::build();
        let table = game_sim::bindings::Table::SHIPPED;
        let before = atv.flown.as_ref().unwrap().ride.body.position.y();
        atv.step(&game_sim::input::Pad::default(), &table, &tables, F(1.0 / 30.0), &mut under);
        let h = atv.flown.as_ref().unwrap();
        assert!(h.record.as_ref().unwrap().record.terrain, "the record's pass ran on the terrain");
        assert!(!h.touching() && h.ride.body.position.y() < before, "the record met nothing; it fell");
    }

    #[test]
    fn mx_unleasheds_search_beside_slus_21104s_record_leaves_it_the_ground() {
        // B39: on SLUS-21104's terrain the record meets the ground, so MX Unleashed's search beside it
        // leaves the heightfield out (and meets the props, trees and bikes); its own frame meets it.
        use game_sim::ray_probe::Segment;
        use game_sim::world::Flat;
        let down = |x: f32| Segment { from: Vf::new(x, 0.0, 0.0, 1.0), to: Vf::new(x, -3.0, 0.0, 1.0) };
        let mut atv = KiowaRide::new_mxvatv(b"[Mass Properties]\nMass = 10\n", false, 0, None);
        atv.rays = game_sim::kiowa::ray_tree(&[down(-1.0), down(1.0)]);
        let mut floor = Flat::default();
        let mut h = atv.built(Vf::new(0.0, 1.0, 0.0, 1.0), Vf::new(0.0, 0.0, 1.0, 0.0), &mut floor);
        let dt = F(1.0 / 30.0);
        h.collision.search_beside_record(&mut h.ride.body, &mut floor, dt, &[]);
        assert!(!h.collision.record.touching, "beside the record the ground is not searched");
        h.collision.search_knocking(&mut h.ride.body, &mut floor, dt, &[]);
        assert!(h.collision.record.touching, "MX Unleashed's own search meets it");
    }

    /// P367: the seat's Preload Axis reaches the ride on Untamed's handling alone, read off pad 0
    /// through the bike's stick range; any other handling, or no axis, leaves it unbound.
    #[test]
    fn the_preload_axis_binds_on_untamed_handling_alone() {
        use game_sim::handling::Handling;
        use game_sim::input::{Axis, PADS, Report};
        let mut sim = Sim::new(0);
        let mut report = Report::idle();
        report.set_axis(1, 255); // the right stick's Y, pulled all the way back
        sim.input.tick(F(1.0 / 60.0), &[report; PADS]);
        let polled = Controls::from_pad(sim.input.pad(0));
        assert_eq!(with_preload(polled, &sim, Some(Axis::RightY)).preload, None, "MX Unleashed's handling");
        std::sync::Arc::make_mut(&mut sim.phy).handling = Handling::Untamed;
        assert_eq!(with_preload(polled, &sim, None).preload, None, "Off");
        assert_eq!(with_preload(polled, &sim, Some(Axis::RightY)).preload, Some(sim.phy.stick.hi));
        assert_eq!(with_preload(polled, &sim, Some(Axis::LeftY)).preload, Some(F(0.0)), "a centred axis");
    }

    #[test]
    fn a_switch_spawns_on_the_player_and_a_track_without_a_plane_refuses() {
        use game_sim::world::Flat;
        let bay = Spawn::biplane(MACHINES.as_bytes(), 0).unwrap();
        let mut sim = Sim::new(0);
        let mut floor = Flat::default();
        let mut g = Garage::new(Kind::Bike, Some(Plane::parked(bay))).unwrap();
        assert_eq!(g.plane_shown().map(|p| p.at), Some(bay.at), "an untaken plane stands in its bay");
        assert!(g.bike_shown());

        // Onto the plane: where the bike is, along its heading, as high over the floor as the bay
        // stands over its ground (a plane with no flight has no wheels to stand on).
        let bike = sim.rider.ride.position();
        assert_eq!(g.switch(Kind::Biplane, &mut sim, &mut floor), Ok(Kind::Biplane));
        let p = g.plane.as_ref().unwrap();
        assert_eq!((p.at.x(), p.at.y(), p.at.z()), (bike.x(), bay.at.y(), bike.z()));
        assert_eq!((p.facing.x(), p.facing.y(), p.facing.z()), (0.0, 0.0, 1.0));
        assert_eq!(p.bay, bay, "the bay stays the file's");
        assert!(!g.bike_shown());
        assert!(g.plane_shown().is_some());

        // Onto the bike: under the plane, on the floor, along its heading, stopped.
        g.plane.as_mut().unwrap().at = Vf::new(-30.0, 400.0, 70.0, 1.0);
        g.plane.as_mut().unwrap().facing = Vf::new(-1.0, 0.3, 0.0, 0.0);
        assert_eq!(g.switch(Kind::Bike, &mut sim, &mut floor), Ok(Kind::Bike));
        let at = sim.rider.ride.position();
        assert_eq!((at.x(), at.y(), at.z()), (-30.0, 0.0, 70.0));
        let (forward, up) = sim.rider.ride.axes();
        assert!((forward.x() + 1.0).abs() < 1e-5 && forward.y().abs() < 1e-5, "{forward:?}");
        assert!((up.y() - 1.0).abs() < 1e-5, "{up:?}");
        assert_eq!(sim.rider.ride.chassis.speed, F::ZERO);
        assert!(g.bike_shown());
        assert_eq!(g.plane_shown(), None, "a plane left is drawn nowhere");
        assert_eq!(g.switch(Kind::Bike, &mut sim, &mut floor), Ok(Kind::Bike), "already on it");

        assert!(Garage::new(Kind::Biplane, None).is_err());
        let mut g = Garage::new(Kind::Bike, None).unwrap();
        assert!(g.switch(Kind::Biplane, &mut sim, &mut floor).is_err());
        assert_eq!(g.up, Kind::Bike);
        assert_eq!(g.machines(), vec![Kind::Bike]);
    }

    #[test]
    fn a_flying_players_spot_is_under_their_plane_not_at_the_bike_they_left() {
        use game_sim::world::Flat;
        let bay = Spawn::biplane(MACHINES.as_bytes(), 0).unwrap();
        let mut sim = Sim::new(0);
        let mut floor = Flat::default();
        let mut g = Garage::new(Kind::Bike, Some(Plane::parked(bay))).unwrap();
        assert_eq!(g.spot(&sim, &mut floor), Spot::of(&sim.rider), "on the bike, the bike's spot");

        let bike = sim.rider.ride.position();
        g.switch(Kind::Biplane, &mut sim, &mut floor).unwrap();
        let plane = g.plane.as_mut().unwrap();
        plane.at = Vf::new(-30.0, 400.0, 70.0, 1.0);
        plane.facing = Vf::new(0.0, 0.6, -0.8, 0.0);
        let spot = g.spot(&sim, &mut floor);
        assert_eq!((spot.at.x(), spot.at.y(), spot.at.z()), (-30.0, 0.0, 70.0), "on the floor under the plane");
        assert!(spot.forward.z() + 1.0 < 1e-5 && spot.forward.y() == 0.0, "{:?}", spot.forward);
        assert_eq!((spot.up.x(), spot.up.y(), spot.up.z()), (0.0, 1.0, 0.0));
        assert_ne!(spot.at.x(), bike.x(), "not where the bike was left");

        // A rider ridden there by a marker's Up lands where the switch back would stand the bike, at
        // rest: a plane with no flight in it carries no motion to take (P111). A flown one in the air
        // is the plane as it flies (P141, `tests/teleport_air.rs`).
        assert_eq!(spot.motion, None, "a flying player's spot carries no bike motion");
        let mut other = Sim::new(0);
        other.rider.ride.chassis.vel = Vf::new(0.0, 0.0, 9.0, 0.0);
        other.rider.teleport_to(spot);
        assert_eq!(other.rider.ride.chassis.vel.to_bits(), Vf::ZERO.to_bits(), "landed at rest");
        g.switch(Kind::Bike, &mut sim, &mut floor).unwrap();
        assert_eq!(other.rider.ride.position(), sim.rider.ride.position());
    }

    /// Two of each, as the disc's files have them, with the heights of this file's own.
    const TWO_OF_EACH: &str = "[Machines]\nNumberOfMachines = 1\n\n\
        [Machine1]\nType = Helicopter\nPosition = 1, 2, 3\nDirection = 0, 0, 1\n\
        [Buggy1]\nPosition = 0, 0, 0\nDirection = 0, 0, 1\n[Buggy2]\nPosition = 20, 0, 0\nDirection = 0, 0, 1\n\
        [Biplane1]\nPosition = 100, 20, -50\nDirection = 0, 0, -1\n\
        [Biplane2]\nPosition = 80, 20, -25\nDirection = -1, 0, 0\n\
        [Helicopter1]\nPosition = 300, 5, 0\nDirection = 1, 0, 0\n[Helicopter2]\nPosition = 300, 5, 60\nDirection = 1, 0, 0\n\
        [Monster1]\nPosition = -100, 0, 0\nDirection = 0, 0, 1\n[Monster2]\nPosition = -80, 0, 0\nDirection = 0, 0, 1\n\
        [Baja1]\nPosition = 0, 0, 200\nDirection = 0, 0, 1\n[Baja2]\nPosition = 20, 0, 200\nDirection = 0, 0, 1\n";

    #[test]
    fn the_lot_parks_one_of_each_a_player() {
        // A ground that slopes up along x, so a copy stepped sideways is lifted with it.
        let mut ground = |at: Vf| at.x() * 0.1;
        for players in [1, 2, 3, 4, 8, 16, 33] {
            let lot = Lot::new(TWO_OF_EACH.as_bytes(), players, &mut ground);
            for m in Machine::ALL {
                let bays: Vec<&Bay> = lot.of(m).collect();
                assert_eq!(bays.len(), players, "{players} players, {m:?}");
                let file = spots(TWO_OF_EACH.as_bytes(), m);
                for (i, b) in bays.iter().enumerate() {
                    assert_eq!((b.copy, b.livery, b.original), (i, i % 2, i < 2));
                    assert_eq!(lot.bay(m, i), Some(*b));
                    if i < 2 {
                        assert_eq!(b.spawn, file[i], "the file's own spot, exactly");
                    } else {
                        let base = file[i % 2];
                        let clear = base.at.y() - base.at.x() * 0.1;
                        assert!((b.spawn.at.y() - (b.spawn.at.x() * 0.1 + clear)).abs() < 1e-3, "{m:?} {i} keeps its clearance");
                        assert_eq!(b.spawn.facing, base.facing);
                    }
                    for c in &bays[..i] {
                        let apart = (b.spawn.at.x() - c.spawn.at.x()).hypot(b.spawn.at.z() - c.spawn.at.z());
                        assert!(c.original && b.original || apart >= m.spacing() - 0.01, "{m:?} {i} and {} are {apart} ft apart", c.copy);
                    }
                }
            }
            // A ride that grows keeps every machine where it was.
            let more = Lot::new(TWO_OF_EACH.as_bytes(), players + 3, &mut ground);
            for b in &lot.bays {
                assert_eq!(more.bay(b.machine, b.copy), Some(b));
            }
        }
        // A file with only the first player's plane parks the rest beside it, and one with none, none.
        let lot = Lot::new(MACHINES.as_bytes(), 4, &mut ground);
        assert_eq!(lot.of(Machine::Biplane).count(), 4);
        assert_eq!(lot.of(Machine::Helicopter).count(), 0);
        let mut lot = Lot::new(b"[Machines]\n", 4, &mut ground);
        assert!(lot.bays.is_empty());
        lot.resize(0, &mut ground);
        assert!(lot.plane(0, None).is_none());
    }

    #[test]
    fn a_world_parks_the_plane_beside_its_spawn() {
        // The home tile sits 5000, 3000 feet into the world, whose ground slopes up along z there.
        let home = [5000.0, 3000.0];
        let mut ground = |at: Vf| at.z() * 0.05;
        // The world's spawn faces +x, so its right (as park steps a copy) is +z.
        let start = Spawn { at: Vf::new(7000.0, 0.0, 9000.0, 1.0), facing: Vf::new(2.0, 0.5, 0.0, 0.0) };
        let moved = world_spots(TWO_OF_EACH.as_bytes(), home, start, 4.0, &mut ground);
        let gap = Machine::Biplane.spacing();
        for (i, m) in Machine::ALL.iter().enumerate() {
            let file = spots(TWO_OF_EACH.as_bytes(), *m);
            assert_eq!(moved[i].len(), file.len(), "{m:?}");
            for (a, b) in file.iter().zip(&moved[i]) {
                // One step for every spot: the file's layout is kept.
                assert_eq!((b.at.x() - a.at.x(), b.at.z() - a.at.z()), (7000.0 - 100.0, 9000.0 + gap + 50.0), "{m:?}");
                assert_eq!(b.facing, a.facing);
                // Its clearance over the home tile's ground, moved by the tile's offset.
                let clear = a.at.y() - (a.at.z() + home[1]) * 0.05;
                assert!((b.at.y() - (b.at.z() * 0.05 + clear)).abs() < 1e-2, "{m:?} keeps its clearance");
            }
        }
        // The first plane stands one spacing to the right of the spawn, out of the offer's reach.
        let lot = Lot::around(moved, 2, &mut ground);
        let first = lot.bay(Machine::Biplane, 0).unwrap().spawn.at;
        assert_eq!((first.x(), first.z()), (7000.0, 9000.0 + gap));
        assert!(gap > OFFER_RANGE);
        assert_eq!(lot.of(Machine::Helicopter).count(), 2);
        // A file with no spots stays empty.
        assert!(world_spots(b"[Machines]\n", home, start, 4.0, &mut ground).iter().all(Vec::is_empty));
    }

    #[test]
    fn a_world_parks_each_car_on_its_own_tile() {
        // The home tile is free06, which parks no car; free09 and free07 are tiles too, free11 not.
        let home = "tracks\\free06\\machine.txt";
        let mut ground = |_: Vf| 0.0;
        let start = Spawn { at: Vf::new(7000.0, 0.0, 9000.0, 1.0), facing: Vf::new(1.0, 0.0, 0.0, 0.0) };
        let file = parked_by(home, world_spots(TWO_OF_EACH.as_bytes(), [0.0, 0.0], start, 4.0, &mut ground));
        let truck = "[Monster1]\nPosition = 300, 25, 400\nDirection = 0, 0, 1\n[Biplane1]\nPosition = 1, 2, 3\nDirection = 1, 0, 0\n";
        let tiles: [(&str, &[u8], [f32; 2]); 3] = [
            (home, TWO_OF_EACH.as_bytes(), [0.0, 0.0]),
            ("tracks\\free09\\machine.txt", truck.as_bytes(), [15840.0, -720.0]),
            ("tracks\\free07\\machine.txt", b"[Machines]\n", [10368.0, -720.0]),
        ];
        let lot = tile_cars(file.clone(), &tiles);
        for (i, m) in Machine::ALL.iter().enumerate() {
            match m {
                // Free09's own spot, moved by free09's offset, its height its own.
                Machine::Monster => {
                    assert_eq!(lot[i].len(), 1);
                    assert_eq!(lot[i][0].at, Vf::new(300.0 + 15840.0, 25.0, 400.0 - 720.0, 1.0));
                    assert_eq!(lot[i][0].facing, Vf::new(0.0, 0.0, 1.0, 0.0));
                }
                // Free07's file parks no baja, and free11 is no tile: none.
                Machine::Baja | Machine::Buggy => assert!(lot[i].is_empty(), "{m:?}"),
                // The fliers keep the home tile's spots, not free09's plane.
                _ => assert_eq!(lot[i], file[i], "{m:?}"),
            }
        }
        // With no tiles, the home lot is as it was.
        assert_eq!(tile_cars(file.clone(), &[]), file);
    }

    #[test]
    fn a_spot_off_the_home_ground_stands_on_the_worlds_ground() {
        // A home tile 1143 feet square at 5000, 3000 in a world sloping up along z: the file's spots,
        // for a bigger track, sit past the tile's edge, where it answers no ground.
        let (home, size) = ([5000.0, 3000.0], 1143.0);
        let mut ground = |at: Vf| {
            let (x, z) = (at.x() - home[0], at.z() - home[1]);
            let tile = (0.0..size).contains(&x) && (0.0..size).contains(&z);
            if tile || at.z() > 8000.0 { at.z() * 0.05 } else { -1.0e6 }
        };
        let start = Spawn { at: Vf::new(7000.0, 0.0, 9000.0, 1.0), facing: Vf::new(1.0, 0.0, 0.0, 0.0) };
        let txt = "[Biplane1]\nPosition = 2000, 40, 1500\nDirection = 1, 0, 0\n";
        let rest = 4.0;
        let plane = Machine::ALL.iter().position(|&m| m == Machine::Biplane).unwrap();
        let at = world_spots(txt.as_bytes(), home, start, rest, &mut ground)[plane][0].at;
        assert_eq!((at.x(), at.z()), (7000.0, 9000.0 + Machine::Biplane.spacing()));
        assert!((at.y() - (at.z() * 0.05 + rest)).abs() < 1e-2, "on its wheels on the world's ground, not {}", at.y());
        // A spot the tile does cover keeps its own clearance.
        let txt = "[Biplane1]\nPosition = 500, 40, 500\nDirection = 1, 0, 0\n";
        let at = world_spots(txt.as_bytes(), home, start, rest, &mut ground)[plane][0].at;
        assert!((at.y() - (at.z() * 0.05 + 40.0 - 3500.0 * 0.05)).abs() < 1e-2, "{}", at.y());
    }

    #[test]
    fn each_player_takes_their_own_plane() {
        let mut ground = |_: Vf| 0.0;
        let lot = Lot::new(TWO_OF_EACH.as_bytes(), 8, &mut ground);
        let mut garages: Vec<Garage> = (0..8).map(|p| Garage::new(Kind::Bike, lot.plane(p, None)).unwrap()).collect();
        let planes: Vec<&Plane> = garages.iter().map(|g| g.plane_shown().unwrap()).collect();
        for (i, p) in planes.iter().enumerate() {
            assert_eq!(p.at, lot.bay(Machine::Biplane, i).unwrap().spawn.at, "player {i}'s plane is in their own bay");
            assert_eq!(p.flier, i, "each plane is its own seat's flier (P315h)");
            for q in &planes[..i] {
                assert_ne!(p.at, q.at, "two players in one plane");
            }
        }
        // Taking it leaves every other player's in its bay, and keeps whose flier it is.
        let (mut sim, mut floor) = (Sim::new(0), game_sim::world::Flat::default());
        garages[1].switch(Kind::Biplane, &mut sim, &mut floor).unwrap();
        garages[1].switch(Kind::Bike, &mut sim, &mut floor).unwrap();
        garages[1].switch(Kind::Biplane, &mut sim, &mut floor).unwrap();
        assert_eq!(garages[1].plane.as_ref().unwrap().flier, 1);
        for (i, g) in garages.iter().enumerate().filter(|(i, _)| *i != 1) {
            assert_eq!(g.plane_shown().unwrap().at, lot.bay(Machine::Biplane, i).unwrap().spawn.at);
        }
        assert_eq!(Machine::Biplane.models()[livery(1)], "biplane2");
    }

    #[test]
    fn the_words() {
        assert_eq!(Kind::parse("bike"), Ok(Kind::Bike));
        assert_eq!(Kind::parse("Biplane"), Ok(Kind::Biplane));
        assert_eq!(Kind::parse("helicopter"), Ok(Kind::Kiowa));
        assert!(Kind::parse("tank").is_err());
    }
}

#[cfg(test)]
mod in_play_tests {
    use super::*;

    /// free09's `machine.txt`, cut to its placement header, one race slot and two freeride bays.
    const FREE09: &str = "[Machines]\nNumberOfMachines = 1\n\n[Machine2]\nType      = Biplane\n\
        Position  = 2754.95, 179.32, 2870.41\nDirection = -0.296, -0.042, 0.954\n\n[Machine1]\nType      = Monster\n\
        Position  = 4594.0, 135.0, 3838.0\nDirection = 0.00, 0.00, -1.0\nMachineRacer = TRUE\n\n\
        [Biplane1]\nType      = Biplane\nPosition  = 4632.0, 135.0, 3451.0\nDirection = 1.0, 0.0, 0.0\n\n\
        [Buggy1]\nType      = Buggy\nPosition  = 4659.0, 135.0, 3600.0\nDirection = 0.0, 0.0, 1.0\n";

    /// P378: the original parks `[Machine1]` alone, NumberOfMachines being 1: free09's monster truck,
    /// not its `[Machine2]` plane nor the freeride bays.
    #[test]
    fn free09_parks_its_machine1_truck_alone() {
        let parked = in_play(FREE09.as_bytes());
        assert_eq!(parked.len(), 1, "{parked:?}");
        let (slot, m, s) = parked[0];
        assert_eq!((slot, m), (0, Machine::Monster));
        assert_eq!((s.at.x(), s.at.y(), s.at.z()), (4594.0, 135.0, 3838.0));
        assert_eq!((s.facing.x(), s.facing.y(), s.facing.z()), (0.0, 0.0, -1.0));
        assert!(in_play(b"[Machine1]\nType = Monster\nPosition = 1, 2, 3\n").is_empty(), "no NumberOfMachines, nothing parked");
    }

    /// P378, P380: the truck settled on a floor, parked in a Sim, dropped while a seat drives a
    /// monster truck and back once it leaves it; nothing parked for a first player on the plane.
    #[test]
    fn the_parked_truck_leaves_the_sims_list_while_driven() {
        use game_render::disc::Disc;
        let Ok(mut disc) = Disc::open_configured() else {
            eprintln!("skipped: no disc configured");
            return;
        };
        let name = disc.entries().iter().find(|e| e.name.eq_ignore_ascii_case("machine.res")).expect("machine.res").name.clone();
        let machines = disc.res(&name).expect("machine.res");
        let read = &mut |n: &str| machines.read_suffix(n).ok();
        let tables = game_sim::ride::Tables::build();
        let spots = in_play(FREE09.as_bytes());
        let mut floor = game_sim::world::Flat { y: F(135.0), ..Default::default() };
        assert_eq!(InPlay::settled(&spots, &[true], read, &mut floor, &tables).len(), 0, "the first player's slot is their plane");
        let mut parked = InPlay::settled(&spots, &[false], read, &mut floor, &tables);
        assert_eq!(parked.len(), 1);
        let (kind, at) = parked.at(0).unwrap();
        assert_eq!(kind, Kind::Monster);
        assert!((at.x() - 4594.0).abs() < 1.0 && (at.z() - 3838.0).abs() < 1.0, "the truck rests at {at:?}");
        // Dropped from its spawn (the floor plus the model's bounds centre, 141.39) onto its tires; the
        // node is the model's origin, which hangs under the body.
        assert!(at.y() > 130.0 && at.y() < 140.0, "the truck's node rests at y {}, on the floor at 135", at.y());
        let mut sim = Sim::new(0x378);
        parked.hand_to(&mut sim, &[Kind::Bike]);
        assert_eq!((sim.parked.len(), sim.parked_cars.len()), (1, 1), "nobody drives it");
        // P380: the truck as the Sim left it is what comes back.
        sim.parked_cars[0].struck();
        parked.hand_to(&mut sim, &[Kind::Bike, Kind::Monster]);
        assert_eq!((sim.parked.len(), sim.parked_cars.len()), (0, 0), "the second seat drives a truck");
        parked.hand_to(&mut sim, &[Kind::Buggy, Kind::Bike]);
        assert_eq!((sim.parked.len(), sim.parked_cars.len()), (1, 1), "back once nobody drives a truck");
        assert!(sim.parked_cars[0].awake(), "the truck came back as the Sim left it, woken");
    }

    /// S500: after two Restarts the truck's store is the load's squared twice more, and it is turned
    /// by the once-more-squared pair before it settles again.
    #[test]
    fn a_restart_puts_the_parked_truck_back_from_its_store() {
        use game_render::disc::Disc;
        let Ok(mut disc) = Disc::open_configured() else {
            eprintln!("skipped: no disc configured");
            return;
        };
        let name = disc.entries().iter().find(|e| e.name.eq_ignore_ascii_case("machine.res")).expect("machine.res").name.clone();
        let machines = disc.res(&name).expect("machine.res");
        let read = &mut |n: &str| machines.read_suffix(n).ok();
        let tables = game_sim::ride::Tables::build();
        let spots = in_play(FREE09.as_bytes());
        let mut floor = game_sim::world::Flat { y: F(135.0), ..Default::default() };
        let loaded = InPlay::settled(&spots, &[false], read, &mut floor, &tables);
        let restarted = InPlay::settled_after(&spots, &[false], read, &mut floor, &tables, 2);
        let (load, again) = (&loaded.parked[0].1.store, &restarted.parked[0].1.store);
        let squared = |(n, u): (Vf, Vf)| game_sim::flight::spawn_axes(n, u);
        let want = squared(squared((load.nose, load.up)));
        assert_eq!((again.nose.to_bits(), again.up.to_bits()), (want.0.to_bits(), want.1.to_bits()), "the store squared twice more");
        assert_eq!(again.at.to_bits(), load.at.to_bits(), "the spot is kept");
    }

    /// S501: a driven truck records its safe spot into its parked copy's store, which goes back to
    /// the Sim with it when the seat leaves it, and a Restart from the stores the ride ended with
    /// puts the truck there, not at its bay. A kind not parked records nothing.
    #[test]
    fn a_driven_truck_records_where_a_restart_puts_it() {
        use game_render::disc::Disc;
        let Ok(mut disc) = Disc::open_configured() else {
            eprintln!("skipped: no disc configured");
            return;
        };
        let name = disc.entries().iter().find(|e| e.name.eq_ignore_ascii_case("machine.res")).expect("machine.res").name.clone();
        let machines = disc.res(&name).expect("machine.res");
        let read = &mut |n: &str| machines.read_suffix(n).ok();
        let tables = game_sim::ride::Tables::build();
        let spots = in_play(FREE09.as_bytes());
        let mut floor = game_sim::world::Flat { y: F(135.0), ..Default::default() };
        let mut parked = InPlay::settled(&spots, &[false], read, &mut floor, &tables);
        let bay = parked.stores()[0].1;
        let mut sim = Sim::new(0x501);
        parked.hand_to(&mut sim, &[Kind::Monster]);
        assert_eq!(sim.parked_cars.len(), 0, "driven, out of the Sim");
        let (place, nose) = (Vf::new(4700.0, 138.0, 3700.0, 1.0), Vf::new(0.6, 0.1, 0.8, 0.0));
        assert!(!parked.record(Kind::Buggy, place, nose, &mut floor, &tables.curve), "no buggy is parked");
        assert!(parked.record(Kind::Monster, place, nose, &mut floor, &tables.curve), "a flat floor is safe");
        let (kind, store, recorded) = parked.stores()[0];
        assert_eq!((kind, recorded), (Kind::Monster, true));
        // Half a foot up the floor's normal over the ground under the probe, the nose flattened.
        assert_eq!((store.at.x(), store.at.y(), store.at.z()), (4700.0, 135.5, 3700.0));
        assert_eq!((store.up.x(), store.up.y(), store.up.z()), (0.0, 1.0, 0.0));
        assert!(store.nose.y().abs() < 1e-6 && (store.nose.x() - 0.6).abs() < 1e-5 && (store.nose.z() - 0.8).abs() < 1e-5, "{:?}", store.nose);
        assert_ne!(store.at.to_bits(), bay.at.to_bits());
        // Left: back in the Sim with the store it recorded.
        parked.hand_to(&mut sim, &[Kind::Bike]);
        assert_eq!(sim.parked_cars[0].store, store);
        // A Restart puts it back there.
        let carried: Vec<(Kind, game_sim::car::Store)> = parked.stores().into_iter().map(|(k, s, _)| (k, s)).collect();
        let restarted = InPlay::settled_from(&spots, &[false], read, &mut floor, &tables, 1, &carried);
        let (_, at) = restarted.at(0).unwrap();
        assert!((at.x() - 4700.0).abs() < 1.0 && (at.z() - 3700.0).abs() < 1.0, "the truck rests at {at:?}, where it recorded");
        let squared = game_sim::flight::spawn_axes(store.nose, store.up);
        let again = restarted.parked[0].1.store;
        assert_eq!((again.nose.to_bits(), again.up.to_bits()), (squared.0.to_bits(), squared.1.to_bits()), "squared once by the put-back");
        assert_eq!(again.at.to_bits(), store.at.to_bits());
        // A race's car records nothing.
        let mut racing = restarted.fresh();
        racing.racing = true;
        assert!(!racing.fresh().record(Kind::Monster, place, nose, &mut floor, &tables.curve), "racing");
    }

    /// F80: free06's `[Machine1]` helicopter, at the file's height (`SetGroundHeight = FALSE`), settled
    /// on a floor and its hull handed to the Sim's [`Sim::parked`] with no parked car; dropped while a
    /// seat flies a helicopter, and for a first player on the plane.
    #[test]
    fn the_parked_helicopter_is_swept_but_not_while_flown() {
        use game_render::disc::Disc;
        const FREE06: &str = "[Machines]\nNumberOfMachines = 1\n\n[Machine1]\nType = Helicopter\n\
            Position = 2570.0, 271.0, 2734.0\nDirection = 0.0, 0.0, 1.0\nSetGroundHeight = FALSE\nMachineRacer = TRUE\n";
        assert_eq!(in_play_ground_heights(FREE06.as_bytes()), [false]);
        assert_eq!(in_play_ground_heights(FREE09.as_bytes()), [true]);
        let Ok(mut disc) = Disc::open_configured() else {
            eprintln!("skipped: no disc configured");
            return;
        };
        let name = disc.entries().iter().find(|e| e.name.eq_ignore_ascii_case("machine.res")).expect("machine.res").name.clone();
        let machines = disc.res(&name).expect("machine.res");
        let read = &mut |n: &str| machines.read_suffix(n).ok();
        let tables = game_sim::ride::Tables::build();
        let spots = in_play(FREE06.as_bytes());
        let ground = in_play_ground_heights(FREE06.as_bytes());
        let mut floor = game_sim::world::Flat { y: F(269.3), ..Default::default() };
        let none = InPlay::settled(&spots, &[true], read, &mut floor, &tables).with_fliers(&spots, &ground, &[true], read, &mut floor, &tables);
        let mut sim = Sim::new(0xf80);
        none.fresh().hand_to(&mut sim, &[Kind::Biplane]);
        assert!(sim.parked.is_empty(), "the first player's slot is their plane");
        let mut parked = InPlay::settled(&spots, &[false], read, &mut floor, &tables).with_fliers(&spots, &ground, &[false], read, &mut floor, &tables);
        assert_eq!(parked.len(), 0, "no car");
        parked.hand_to(&mut sim, &[Kind::Bike]);
        assert_eq!((sim.parked.len(), sim.parked_cars.len()), (1, 0), "nobody flies it");
        let o = sim.parked[0].to_world.0[3];
        assert!((o.x() - 2570.0).abs() < 1.0 && (o.z() - 2734.0).abs() < 1.0 && o.y() > 265.0 && o.y() < 275.0, "the helicopter stands at {o:?}");
        parked.hand_to(&mut sim, &[Kind::Bike, Kind::Kiowa]);
        assert!(sim.parked.is_empty(), "the second seat flies a helicopter");
        parked.hand_to(&mut sim, &[Kind::Bike]);
        assert_eq!(sim.parked.len(), 1, "back once nobody flies one");
    }
}

#[cfg(test)]
mod untamed_box_tests {
    use super::*;

    /// MD261: a quad pack on Untamed's step is read with Untamed's part reader box
    /// ([`game_sim::quad::Load::read_untamed_model`], proved against MD147's spawn record in
    /// game-sim's untamed_atv route tests); off it, with SLUS-21104's. The untamed_atv pack's race quad,
    /// made at Rocksbury's start spot, where the two boxes give different inverse inertias.
    #[test]
    fn a_quad_on_untamed_step_takes_untamed_part_reader_box() {
        let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods/machines/untamed_atv");
        let mut read = |p: &str| std::fs::read(dir.join(p)).ok();
        let Ok(atv) = AtvRide::read("untamed_atv", "Veh/atv_Race250P.phy.bpb", &mut read) else {
            eprintln!("skip: {} has not the race quad's files (the untamed_atv pack, off Untamed's disc)", dir.display());
            return;
        };
        let (at, heading) = (Vf::new(395.76, 3.76, 155.86, 1.0), Vf::new(0.0, 0.0, 1.0, 1.0));
        let inertia = |a: &AtvRide| a.made(at, heading, None).unwrap().ride.recorded.expect("the quad's record").held.record.collider.inv_inertia;
        let curve = game_sim::camera::CurveTable::build();
        let reads = |untamed: bool| {
            let load = match untamed {
                true => game_sim::quad::Load::read_untamed_model(&atv.ini, &atv.model, at, heading, &curve),
                false => game_sim::quad::Load::read_model(&atv.ini, &atv.model, at, heading, &curve),
            };
            let load = load.unwrap();
            let mut r = game_sim::quad::Ride::spawn(&load, &atv.model, at, heading, None, Vec::new());
            r.rig(&load, &atv.riding, &atv.wreck);
            r.recorded.expect("the quad's record").held.record.collider.inv_inertia
        };
        assert_ne!(reads(true), reads(false), "the two boxes agree here: the test proves nothing");
        assert_eq!(inertia(&atv), reads(false), "off Untamed's step: SLUS-21104's box");
        assert_eq!(inertia(&atv.clone().on_untamed_step()), reads(true), "on Untamed's step: Untamed's box");    }
}

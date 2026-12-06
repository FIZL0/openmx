//! The whole ride, saved and put back (N1): what online play's rollback copies every tick and puts
//! back when a late input arrives, and the bytes a host sends a peer that has fallen out of step.
//!
//! Taken from opentennis (`crates/hst-play/src/play/snapshot.rs`), with the shape changed where this
//! crate already had the answer:
//!
//! * **`save` and `restore` are a copy.** Everything a tick reads and writes is in [`Sim`] (lib.rs's
//!   rule 3), so a [`Snapshot`] is one and [`restore`] copies it back. opentennis needed a walk over a
//!   Bevy world's resources and entities for the same thing.
//! * **The ride's constants are shared, not copied.** [`Sim::tables`], [`Sim::phy`] and every other
//!   player's [`crate::Player::phy`] sit behind an `Arc`: a snapshot points at the same tables and the
//!   same bikes as the state it came from, and the hash ([`crate::hash`]) has never walked any of
//!   them. The rider's four disc-read constants (the stunt
//!   set, the clip table, the wreck files and the body's numbers) are plain fields of
//!   [`crate::rider::Rider`] and are copied with it; they are a few hundred bytes.
//! * **The hash is the one the replay harness already uses**, [`Sim::hash`]. It is integer-only and
//!   the same on every machine (`tests/platforms.rs`), which is what a desync check between two
//!   machines needs and what opentennis's `Debug`-text hash could not promise.
//! * **[`encode`] and [`decode`] are this module's own byte codec**, not bincode: this crate takes no
//!   dependency that is not a sibling. Each struct's codec names every one of its fields — encoding
//!   destructures it and decoding builds it with a struct literal — so a field added to the state and
//!   not to its codec is a build failure, and a resync can never quietly drop it. The constants stay
//!   this machine's own, as opentennis's `Const` does: [`decode`] keeps the local ones.
//!
//! What is *not* here, because it is not the simulation's: the world under the wheels is an argument
//! of [`Sim::frame`], read and never written (the terrain and the collision meshes; nothing on a track
//! moves yet), and the follow camera is the shell's — nothing in a tick reads it back.

#![deny(clippy::float_arithmetic)] // the lint that keeps a bit-exact port bit-exact

use std::sync::Arc;

use ps2_float::{F, Vf};

use crate::Sim;

/// Everything a tick reads and writes, copied. The constants inside it are shared with the state it
/// was saved from (see the module docs).
#[derive(Clone, Debug)]
pub struct Snapshot(Sim);

impl Snapshot {
    /// The state as it was saved: what a desync report or a test reads without restoring it.
    pub fn sim(&self) -> &Sim {
        &self.0
    }

    /// The saved state's hash, without restoring it: what rollback hands its session as the
    /// checksum of the frame it saved.
    pub fn hash(&self) -> u64 {
        self.0.hash()
    }
}

/// The state now, for [`restore`] to put back.
pub fn save(sim: &Sim) -> Snapshot {
    Snapshot(sim.clone())
}

/// Put a saved state back.
pub fn restore(sim: &mut Sim, s: &Snapshot) {
    sim.clone_from(&s.0);
}

/// [`save`] into a snapshot that already exists: what a rollback ring that saves every tick wants.
pub fn save_into(sim: &Sim, s: &mut Snapshot) {
    s.0.clone_from(sim);
}

/// What a resync's bytes begin with: the format, so that two builds that would read each other's
/// state differently refuse rather than desync again. Bump it when the codec changes shape in a way
/// the field list does not already catch.
const MAGIC: [u8; 4] = *b"OMX1";

/// The state for another machine: every field a tick reads and writes, as bytes, the constants
/// ([`Sim::tables`], [`Sim::phy`], [`Sim::bindings`] and the rider's four disc-read fields) left out.
pub fn encode(sim: &Sim) -> Vec<u8> {
    let mut out = Vec::with_capacity(16 * 1024);
    out.extend_from_slice(&MAGIC);
    let Sim { ticks, rng, tables: _, phy: _, bindings: _, input, rider, plane, car, quad, others, markers, home: _, traffic, event, race, ai, seek: _, notes: _, dust: _, tracks: _, parked: _, parked_cars, parked_planes, parked_helis, ridden_guests: _, parked_cars_held: _, bike_order, struck_wrecks: _ } = sim;
    ticks.put(&mut out);
    rng.put(&mut out);
    input.put(&mut out);
    rider.put(&mut out);
    plane.put(&mut out);
    // S54's players after the first, only when there are any, so a one-player state's bytes are
    // what they were before there could be a second. Each one's `.phy` is a constant, kept local.
    if !others.is_empty() {
        let riders: Vec<&Rider> = others.iter().map(|p| &p.rider).collect();
        riders.len().put(&mut out);
        riders.iter().for_each(|r| r.put(&mut out));
    }
    // The session markers (P88), only once they have been touched and behind a tag no player count
    // can be, so a state that never used them is the bytes it was before.
    if !markers.fresh() {
        MARKERS.put(&mut out);
        markers.at.put(&mut out);
        markers.slots.put(&mut out);
        // P107's: the machine up and the other machines' sets.
        markers.on.put(&mut out);
        markers.away.put(&mut out);
    }
    // The track's path cars (S81), on a track that has any, behind their own tag: a state on a track
    // without them is the bytes it was before.
    if !traffic.cars.is_empty() {
        CARS.put(&mut out);
        traffic.cars.put(&mut out);
    }
    // The animated toys (V43) the same way, behind theirs.
    if !traffic.toys.is_empty() {
        TOYS.put(&mut out);
        traffic.toys.clocks.put(&mut out);
        traffic.toys.hints.put(&mut out);
        traffic.toys.bodies.put(&mut out);
    }
    // The knockable props (S131) the same way, behind theirs.
    if !traffic.props.is_empty() {
        PROPS.put(&mut out);
        traffic.props.collections.put(&mut out);
        traffic.props.listeners.put(&mut out);
    }
    // The `HasPhysics` cars' physics objects (S186) the same way, behind theirs.
    if !traffic.physics.is_empty() {
        PHYSICS.put(&mut out);
        traffic.physics.put(&mut out);
    }
    // The freestyle event (P155), once a rider has been in a stunt zone, behind its own tag; the
    // zones and the target are the map's, kept local.
    if !event.fresh() {
        EVENT.put(&mut out);
        event.holds.put(&mut out);
        event.on.put(&mut out);
        event.verdicts.put(&mut out);
        event.shown.put(&mut out);
    }
    // A seat's car while it is out (S249), behind its own tag: a state with none is the bytes it was.
    if let Some(car) = car {
        CAR_LANE.put(&mut out);
        car.put(&mut out);
    }
    // A seat's quad while it is out (MD172) the same way, behind its own.
    if let Some(quad) = quad {
        QUAD_LANE.put(&mut out);
        quad.put(&mut out);
    }
    // A race's start (S13b) the same way, behind its own.
    if let Some(race) = race {
        RACE.put(&mut out);
        race.put(&mut out);
    }
    // The AI riders (S327) the same way, behind theirs.
    if let Some(ai) = ai {
        AI_LANE.put(&mut out);
        ai_put(ai, &mut out);
    }
    // The parked cars the bikes strike (S486), on a ride that parks any, behind their own tag.
    if !parked_cars.is_empty() {
        PARKED.put(&mut out);
        parked_put(parked_cars, &mut out);
    }
    // The parked planes (S494) the same way, behind theirs.
    if !parked_planes.is_empty() {
        PARKED_PLANES.put(&mut out);
        parked_planes.put(&mut out);
    }
    // And the parked helicopters (S494a), behind theirs.
    if !parked_helis.is_empty() {
        PARKED_HELIS.put(&mut out);
        parked_helis.put(&mut out);
    }
    // And the riders' bikes' list order (S513), behind its tag: only once a put-back has moved it
    // from player order, so every other state is the bytes it was before.
    if !bike_order.plain() {
        BIKE_ORDER.put(&mut out);
        out.extend(bike_order.bytes());
    }
    out
}

/// What begins [`encode`]'s parked helicopters section.
const PARKED_HELIS: u64 = u64::from_le_bytes(*b"S494heli");

/// What begins [`encode`]'s riders' list order section.
const BIKE_ORDER: u64 = u64::from_le_bytes(*b"S513ordr");

/// The Sim's parked helicopters in [`encode`]'s codec, which the state's hash walks as one blob
/// (S494a).
pub(crate) fn parked_helis_bytes(helis: &[crate::parked_heli::ParkedHeli]) -> Vec<u8> {
    let mut out = Vec::new();
    helis.to_vec().put(&mut out);
    out
}

/// [`encode`]'s parked helicopters onto `here`'s, as many as here or an error: what one keeps off
/// the wire (its collision object's ray probe, the rotor's rays and its hull) stays this machine's.
fn parked_helis_take(r: &mut Reader<'_>, here: &[crate::parked_heli::ParkedHeli]) -> Result<Vec<crate::parked_heli::ParkedHeli>, String> {
    let mut helis: Vec<crate::parked_heli::ParkedHeli> = Wire::take(r)?;
    if helis.len() != here.len() {
        return Err(format!("{} parked helicopters in the state, {} here", helis.len(), here.len()));
    }
    for (h, mine) in helis.iter_mut().zip(here) {
        h.collision.rays = Arc::clone(&mine.collision.rays);
        h.rotor = mine.rotor;
        h.hull = mine.hull.clone();
    }
    Ok(helis)
}

impl Wire for crate::parked_heli::ParkedHeli {
    /// Less the rotor's rays and the hull, constants of the disc [`parked_helis_take`] puts back.
    fn put(&self, out: &mut Vec<u8>) {
        let crate::parked_heli::ParkedHeli { kiowa, ride, collision, rng, rotor: _, hull: _ } = self;
        kiowa.put(out);
        ride.put(out);
        collision.put(out);
        rng.put(out);
    }
    fn take(r: &mut Reader<'_>) -> Result<Self, String> {
        Ok(crate::parked_heli::ParkedHeli {
            kiowa: Wire::take(r)?,
            ride: Wire::take(r)?,
            collision: Wire::take(r)?,
            rng: Wire::take(r)?,
            rotor: [[Vf::ZERO; 2]; 8],
            hull: None,
        })
    }
}

/// What begins [`encode`]'s parked planes section.
const PARKED_PLANES: u64 = u64::from_le_bytes(*b"S494plan");

/// The Sim's parked planes in [`encode`]'s codec, which the state's hash walks as one blob (S494).
pub(crate) fn parked_planes_bytes(planes: &[crate::flight::Flight]) -> Vec<u8> {
    let mut out = Vec::new();
    planes.to_vec().put(&mut out);
    out
}

/// [`encode`]'s parked planes onto `here`'s, as many as here or an error: what a plane keeps off the
/// wire (its ray probe, bike mesh, hull, wreck, game and skin) stays this machine's, as the flown
/// plane's does.
fn parked_planes_take(r: &mut Reader<'_>, here: &[crate::flight::Flight]) -> Result<Vec<crate::flight::Flight>, String> {
    let mut planes: Vec<crate::flight::Flight> = Wire::take(r)?;
    if planes.len() != here.len() {
        return Err(format!("{} parked planes in the state, {} here", planes.len(), here.len()));
    }
    for (p, h) in planes.iter_mut().zip(here) {
        p.rays = h.rays.clone();
        p.bike = h.bike.clone();
        p.hull = h.hull.clone();
        p.wreck = h.wreck.clone();
        p.mxvatv = h.mxvatv;
        p.skin = h.skin;
    }
    Ok(planes)
}

/// What begins [`encode`]'s parked cars section.
const PARKED: u64 = u64::from_le_bytes(*b"S486park");

/// The Sim's parked cars in [`encode`]'s codec, which the state's hash walks as one blob (S486):
/// how many, then each one's machine, collision object (less its ray probe) and resting place; its
/// `.phy` and hull are the disc's, kept local.
pub(crate) fn parked_bytes(cars: &[crate::car::Parked]) -> Vec<u8> {
    let mut out = Vec::new();
    parked_put(cars, &mut out);
    out
}

fn parked_put(cars: &[crate::car::Parked], out: &mut Vec<u8>) {
    cars.len().put(out);
    for p in cars {
        let crate::car::Parked { car: _, hull: _, machine, collision, rest, store: _, model: _ } = p;
        machine.put(out);
        collision.put(out);
        rest.put(out);
    }
}

/// [`parked_put`]'s bytes onto `here`'s parked cars, as many as here or an error: the `.phy`, hull
/// and ray probe stay this machine's.
fn parked_take(r: &mut Reader<'_>, here: &[crate::car::Parked]) -> Result<Vec<crate::car::Parked>, String> {
    let n: usize = Wire::take(r)?;
    if n != here.len() {
        return Err(format!("{n} parked cars in the state, {} here", here.len()));
    }
    here.iter()
        .map(|h| {
            let machine = Wire::take(r)?;
            let mut collision: crate::car::Collision = Wire::take(r)?;
            collision.rays = Arc::clone(&h.collision.rays);
            collision.record.rays.clone_from(&h.collision.record.rays);
            let rest = Wire::take(r)?;
            // The put-back store moves only on a Restart, which loads the ride again (S500).
            Ok(crate::car::Parked { car: Arc::clone(&h.car), hull: Arc::clone(&h.hull), machine, collision, rest, store: h.store, model: Arc::clone(&h.model) })
        })
        .collect()
}

/// What begins [`encode`]'s AI riders section.
const AI_LANE: u64 = u64::from_le_bytes(*b"S327ai\0\0");

/// The Sim's AI riders in [`encode`]'s codec, which the state's hash walks as one blob (S327): every
/// field of the lane but its tables and its race's edge net, which this machine works out itself.
pub(crate) fn ai_bytes(ai: &crate::ai::Lane) -> Vec<u8> {
    let mut out = Vec::new();
    ai_put(ai, &mut out);
    out
}

fn ai_put(ai: &crate::ai::Lane, out: &mut Vec<u8>) {
    let crate::ai::Lane { seek, tables: _, rng, pilots, net, cards, edge: _ } = ai;
    seek.put(out);
    rng.put(out);
    pilots.put(out);
    net.put(out);
    cards.put(out);
}

/// [`ai_put`]'s bytes into a lane on `here`'s tables and edge net.
fn ai_take(r: &mut Reader<'_>, here: &crate::ai::Lane) -> Result<crate::ai::Lane, String> {
    Ok(crate::ai::Lane {
        seek: Wire::take(r)?,
        tables: Arc::clone(&here.tables),
        rng: Wire::take(r)?,
        pilots: Wire::take(r)?,
        net: Wire::take(r)?,
        cards: Wire::take(r)?,
        edge: here.edge.clone(),
    })
}

/// What begins [`encode`]'s race section.
const RACE: u64 = u64::from_le_bytes(*b"S13brace");

/// What begins [`encode`]'s ridden quad section.
const QUAD_LANE: u64 = u64::from_le_bytes(*b"MD172qd\0");

/// What begins [`encode`]'s driven car section.
const CAR_LANE: u64 = u64::from_le_bytes(*b"S249car\0");

/// A seat's driven car in [`encode`]'s codec, which the state's hash walks as one blob (S249).
pub(crate) fn car_bytes(car: &crate::car::Lane) -> Vec<u8> {
    let mut out = Vec::new();
    car.put(&mut out);
    out
}

/// What begins [`encode`]'s knockable props section.
const PROPS: u64 = u64::from_le_bytes(*b"S131prop");

/// What begins [`encode`]'s `HasPhysics` cars section.
const PHYSICS: u64 = u64::from_le_bytes(*b"S186phys");

/// What begins [`encode`]'s freestyle event section.
const EVENT: u64 = u64::from_le_bytes(*b"P155evnt");

/// What begins [`encode`]'s cars section.
const CARS: u64 = u64::from_le_bytes(*b"S81cars\0");

/// What begins [`encode`]'s animated toys section.
const TOYS: u64 = u64::from_le_bytes(*b"V43toys\0");

/// What begins [`encode`]'s markers section: a word no length of the players' list can be. P139's
/// word since its slots are counted (five, or more off the +): a state of P88's five-slot layout,
/// tagged `P88marks`, is no tag here and is refused as a corrupt players' list, never misread.
const MARKERS: u64 = u64::from_le_bytes(*b"P139mrks");

/// [`encode`]'s bytes into this machine's state. The constants stay this machine's own: the session
/// agreed them before the ride began (the bike, the stunt set, the track), and a peer's are not this
/// one's to overwrite. Nothing is written unless the whole state decodes.
pub fn decode(sim: &mut Sim, bytes: &[u8]) -> Result<(), String> {
    let mut r = Reader { bytes, at: 0 };
    if r.bytes(4)? != MAGIC {
        return Err("not a ride state (or another build's)".into());
    }
    let ticks = Wire::take(&mut r)?;
    let rng = Wire::take(&mut r)?;
    let input = Wire::take(&mut r)?;
    let mut rider: crate::rider::Rider = Wire::take(&mut r)?;
    let mut plane: Option<crate::flight::Flight> = Wire::take(&mut r)?;
    let tagged = |r: &Reader<'_>| r.bytes.get(r.at..r.at + 8) == Some(&MARKERS.to_le_bytes()[..]);
    // No players' list ahead of any tagged section (S131: the props' tag was read as one; P155: nor
    // the event's).
    let section = |r: &Reader<'_>| [MARKERS, CARS, TOYS, PROPS, PHYSICS, EVENT, CAR_LANE, QUAD_LANE, RACE, PARKED, PARKED_PLANES, PARKED_HELIS, BIKE_ORDER].iter().any(|t| r.bytes.get(r.at..r.at + 8) == Some(&t.to_le_bytes()[..]));
    let mut others_riders: Vec<Rider> =
        if r.at < bytes.len() && !section(&r) { Wire::take(&mut r)? } else { Vec::new() };
    let mut markers = crate::markers::Markers::default();
    if r.at < bytes.len() && tagged(&r) {
        r.at += 8;
        markers.at = Wire::take(&mut r)?;
        markers.slots = Wire::take(&mut r)?;
        markers.on = Wire::take(&mut r)?;
        markers.away = Wire::take(&mut r)?;
        let sets = std::iter::once(&markers.slots).chain(markers.away.iter().map(|s| &s.slots));
        sets.map(Vec::len).try_for_each(crate::markers::check_count)?;
    }
    let mut traffic = sim.traffic.clone();
    if r.bytes.get(r.at..r.at + 8) == Some(&CARS.to_le_bytes()[..]) {
        r.at += 8;
        let cars: Vec<crate::traffic::Car> = Wire::take(&mut r)?;
        if cars.len() != traffic.cars.len() {
            return Err(format!("{} path cars in the state, {} here", cars.len(), traffic.cars.len()));
        }
        traffic.cars = cars;
    } else if !traffic.cars.is_empty() {
        return Err(format!("no path cars in the state, {} here", traffic.cars.len()));
    }
    if r.bytes.get(r.at..r.at + 8) == Some(&TOYS.to_le_bytes()[..]) {
        r.at += 8;
        let clocks: Vec<crate::toys::Clock> = Wire::take(&mut r)?;
        let hints: Vec<crate::toys::Hint> = Wire::take(&mut r)?;
        let bodies: Vec<crate::toys::Bodies> = Wire::take(&mut r)?;
        let toys = &mut traffic.toys;
        if clocks.len() != toys.clocks.len() || hints.len() != toys.hints.len() || bodies.len() != toys.bodies.len() {
            return Err(format!("{} animated toys in the state, {} here", clocks.len(), toys.clocks.len()));
        }
        (toys.clocks, toys.hints, toys.bodies) = (clocks, hints, bodies);
    } else if !traffic.toys.is_empty() {
        return Err(format!("no animated toys in the state, {} here", traffic.toys.clocks.len()));
    }
    if r.bytes.get(r.at..r.at + 8) == Some(&PROPS.to_le_bytes()[..]) {
        r.at += 8;
        let collections: Vec<crate::prop_world::Collection> = Wire::take(&mut r)?;
        let listeners: Vec<(usize, crate::prop_world::Listener)> = Wire::take(&mut r)?;
        let here = &traffic.props.collections;
        let shape = |c: &crate::prop_world::Collection| {
            (c.objects.len(), c.joints.len(), c.objects.iter().map(|o| o.collision.is_some()).collect::<Vec<_>>())
        };
        if collections.len() != here.len() || collections.iter().map(shape).ne(here.iter().map(shape)) {
            return Err(format!("{} prop collections in the state, {} here", collections.len(), here.len()));
        }
        // An index past a collection's bodies would be a panic in the next tick, not a desync.
        for c in &collections {
            let n = c.objects.len();
            let lists = [&c.bodies, &c.forces, &c.preforce, &c.posts];
            let listed = lists.iter().flat_map(|l| l.iter().copied());
            let heard = c.listeners.iter().filter_map(|l| match *l {
                crate::prop_world::Listener::Object(k) => Some(k),
                crate::prop_world::Listener::Settle => None,
            });
            let pinned = c.joints.iter().flat_map(|j| std::iter::once(j.pin.first).chain(j.pin.second));
            if listed.chain(heard).chain(pinned).any(|k| k >= n) || c.bones.len() != n {
                return Err("a prop collection names a body it does not have".into());
            }
        }
        // The node's list holds what each collection says is on, once.
        let on = |c: usize, l: crate::prop_world::Listener| collections.get(c).is_some_and(|x| x.listeners.contains(&l));
        let heard: usize = collections.iter().map(|c| c.listeners.len()).sum();
        if listeners.len() != heard || listeners.iter().any(|&(c, l)| !on(c, l)) || (1..listeners.len()).any(|i| listeners[..i].contains(&listeners[i])) {
            return Err("the props' node listeners are not their collections'".into());
        }
        let mut collections = collections;
        for (c, h) in collections.iter_mut().zip(here) {
            // The torsion springs are the track's, as read here.
            c.springs.clone_from(&h.springs);
            for (o, h) in c.objects.iter_mut().zip(&h.objects) {
                if let (Some(c), Some(h)) = (o.collision.as_mut(), h.collision.as_ref()) {
                    c.record.rays.clone_from(&h.record.rays);
                }
            }
        }
        traffic.props.collections = collections;
        traffic.props.listeners = listeners;
    } else if !traffic.props.is_empty() {
        return Err(format!("no props in the state, {} here", traffic.props.collections.len()));
    }
    if r.bytes.get(r.at..r.at + 8) == Some(&PHYSICS.to_le_bytes()[..]) {
        r.at += 8;
        let mut physics: Vec<Option<crate::physics_car::PhysicsCar>> = Wire::take(&mut r)?;
        let here = &traffic.physics;
        let shape = |p: &Option<crate::physics_car::PhysicsCar>| {
            p.as_ref().map(|p| (p.set.objects.len(), p.set.bones.len(), p.set.objects.iter().map(|o| o.collision.is_some()).collect::<Vec<_>>()))
        };
        if physics.len() != here.len() || physics.iter().map(shape).ne(here.iter().map(shape)) {
            return Err(format!("{} physics cars in the state, {} here", physics.len(), here.len()));
        }
        for p in physics.iter().flatten() {
            let c = &p.set;
            let listed = [&c.bodies, &c.forces, &c.preforce, &c.posts].into_iter().flat_map(|l| l.iter().copied());
            if listed.into_iter().any(|k| k >= c.objects.len()) {
                return Err("a physics car names a body it does not have".into());
            }
        }
        // The rays, the shape and the tables are the track's, as read here.
        for (p, h) in physics.iter_mut().zip(here) {
            let (Some(p), Some(h)) = (p.as_mut(), h.as_ref()) else { continue };
            p.rays = Arc::clone(&h.rays);
            p.shape = Arc::clone(&h.shape);
            p.tables.clone_from(&h.tables);
            p.set.springs.clone_from(&h.set.springs);
            for (o, h) in p.set.objects.iter_mut().zip(&h.set.objects) {
                if let (Some(c), Some(h)) = (o.collision.as_mut(), h.collision.as_ref()) {
                    c.record.rays.clone_from(&h.record.rays);
                }
            }
        }
        traffic.physics = physics;
    } else if !traffic.physics.is_empty() {
        return Err(format!("no physics cars in the state, {} here", traffic.physics.len()));
    }
    let mut event = crate::event::Event { zones: Arc::clone(&sim.event.zones), target: sim.event.target, ..Default::default() };
    if r.bytes.get(r.at..r.at + 8) == Some(&EVENT.to_le_bytes()[..]) {
        r.at += 8;
        event.holds = Wire::take(&mut r)?;
        event.on = Wire::take(&mut r)?;
        event.verdicts = Wire::take(&mut r)?;
        event.shown = Wire::take(&mut r)?;
    }
    let mut car: Option<Box<crate::car::Lane>> = None;
    if r.bytes.get(r.at..r.at + 8) == Some(&CAR_LANE.to_le_bytes()[..]) {
        r.at += 8;
        car = Some(Box::new(Wire::take(&mut r)?));
    }
    let mut quad: Option<Box<crate::quad::Lane>> = None;
    if r.bytes.get(r.at..r.at + 8) == Some(&QUAD_LANE.to_le_bytes()[..]) {
        r.at += 8;
        quad = Some(Box::new(Wire::take(&mut r)?));
    }
    let mut race: Option<Box<crate::race::Race>> = None;
    if r.bytes.get(r.at..r.at + 8) == Some(&RACE.to_le_bytes()[..]) {
        r.at += 8;
        race = Some(Box::new(Wire::take(&mut r)?));
    }
    // The AI riders keep this machine's tables, so a state with them needs a lane here.
    let mut ai: Option<Box<crate::ai::Lane>> = None;
    if r.bytes.get(r.at..r.at + 8) == Some(&AI_LANE.to_le_bytes()[..]) {
        r.at += 8;
        let here = sim.ai.as_deref().ok_or("AI riders in the state, none here")?;
        ai = Some(Box::new(ai_take(&mut r, here)?));
    }
    // The parked cars keep this machine's `.phy`, hull and probe, so a state with them needs them here.
    let mut parked_cars = None;
    if r.bytes.get(r.at..r.at + 8) == Some(&PARKED.to_le_bytes()[..]) {
        r.at += 8;
        parked_cars = Some(parked_take(&mut r, &sim.parked_cars)?);
    } else if !sim.parked_cars.is_empty() {
        return Err(format!("no parked cars in the state, {} here", sim.parked_cars.len()));
    }
    // The parked planes (S494) the same.
    let mut parked_planes = Vec::new();
    if r.bytes.get(r.at..r.at + 8) == Some(&PARKED_PLANES.to_le_bytes()[..]) {
        r.at += 8;
        parked_planes = parked_planes_take(&mut r, &sim.parked_planes)?;
    } else if !sim.parked_planes.is_empty() {
        return Err(format!("no parked planes in the state, {} here", sim.parked_planes.len()));
    }
    // The parked helicopters (S494a) the same.
    let mut parked_helis = Vec::new();
    if r.bytes.get(r.at..r.at + 8) == Some(&PARKED_HELIS.to_le_bytes()[..]) {
        r.at += 8;
        parked_helis = parked_helis_take(&mut r, &sim.parked_helis)?;
    } else if !sim.parked_helis.is_empty() {
        return Err(format!("no parked helicopters in the state, {} here", sim.parked_helis.len()));
    }
    // The riders' bikes' list order (S513): a state without one holds them in player order, which
    // the default rebuilds on the next pass.
    let mut bike_order = crate::node_order::NodeOrder::default();
    if r.bytes.get(r.at..r.at + 8) == Some(&BIKE_ORDER.to_le_bytes()[..]) {
        r.at += 8;
        let (order, n) = crate::node_order::NodeOrder::from_bytes(&r.bytes[r.at..])?;
        bike_order = order;
        r.at += n;
    }
    // The collision's ray probe is the car's `m.col`, a constant of the disc: this machine's, where
    // this seat drives the same car here; otherwise left empty for the shell to put back.
    if let (Some(c), Some(here)) = (car.as_mut(), sim.car.as_ref())
        && c.kind == here.kind
        && let (Some(s), Some(h)) = (c.struck.as_mut(), here.struck.as_ref())
    {
        s.rays = Arc::clone(&h.rays);
        s.record.rays.clone_from(&h.record.rays);
    }
    // A plane's marker keeps no ray probe or bike mesh, as the plane does not: this machine's.
    let probe = sim.plane.as_ref().map(|here| (here.rays.clone(), here.bike.clone(), here.hull.clone(), here.mxvatv));
    if let Some((rays, bike, hull, mxvatv)) = &probe {
        let sets = std::iter::once(&mut markers.slots).chain(markers.away.iter_mut().map(|s| &mut s.slots));
        for slot in sets.flatten().flatten() {
            if let crate::markers::Mark::Plane(f) = &mut **slot {
                f.rays = rays.clone();
                f.bike = bike.clone();
                f.hull = hull.clone();
                f.mxvatv = *mxvatv;
                f.skin = sim.plane.as_ref().map_or(0, |here| here.skin);
                f.wreck = sim.plane.as_ref().and_then(|here| here.wreck.clone());
            }
        }
    }
    if r.at != bytes.len() {
        return Err(format!("{} bytes left over after the state", bytes.len() - r.at));
    }
    if let (Some(p), Some(here)) = (plane.as_mut(), sim.plane.as_ref()) {
        p.rays = here.rays.clone();
        p.bike = here.bike.clone();
        p.hull = here.hull.clone();
        p.wreck = here.wreck.clone();
        // Which game's steps fly it (MD100) is the machine's, as its probe is: off the wire, so MX
        // Unleashed's bytes are unchanged, and this machine's again.
        p.mxvatv = here.mxvatv;
        p.skin = here.skin;
    }
    let here = &sim.rider;
    rider.set = here.set.clone();
    rider.clips = here.clips;
    rider.wreckage = here.wreckage;
    rider.ragdoll_kit = here.ragdoll_kit.clone();
    rider.wreck_kit = here.wreck_kit.clone();
    rider.bike_col = here.bike_col.clone();
    rider.fifty = here.fifty;
    rider.skeleton = here.skeleton.clone();
    rider.holds = here.holds.clone();
    rider.body_numbers = here.body_numbers;
    rider.edge_armed = here.edge_armed;
    rider.cut_put_back = here.cut_put_back;
    if others_riders.len() != sim.others.len() {
        return Err(format!("{} players in the state, {} here", 1 + others_riders.len(), sim.players()));
    }
    let mut others = sim.others.clone();
    for (p, mut r) in others.iter_mut().zip(others_riders.drain(..)) {
        r.set = p.rider.set.clone();
        r.clips = p.rider.clips;
        r.wreckage = p.rider.wreckage;
        r.ragdoll_kit = p.rider.ragdoll_kit.clone();
        r.wreck_kit = p.rider.wreck_kit.clone();
        r.bike_col = p.rider.bike_col.clone();
        r.fifty = p.rider.fifty;
        r.skeleton = p.rider.skeleton.clone();
        r.holds = p.rider.holds.clone();
        r.body_numbers = p.rider.body_numbers;
        r.edge_armed = p.rider.edge_armed;
        r.cut_put_back = p.rider.cut_put_back;
        p.rider = r;
    }
    *sim = Sim {
        ticks,
        rng,
        tables: Arc::clone(&sim.tables),
        phy: Arc::clone(&sim.phy),
        bindings: sim.bindings,
        input,
        rider,
        plane,
        car,
        quad,
        others,
        markers,
        home: Arc::clone(&sim.home),
        traffic,
        event,
        race,
        ai,
        // The seeker world (S316) is not sent: nothing steps it yet, so this machine's is the map's.
        seek: sim.seek.take(),
        // The engine notes (S328b) are not sent either, like the seeker world.
        notes: sim.notes.take(),
        // Nor the dust (S328c).
        dust: sim.dust.take(),
        // Nor the tyre tracks (S448).
        tracks: sim.tracks.take(),
        // The parked machines' hulls (S461) are this machine's, but where a parked car slept they
        // stand where the state's slept (S486, [`crate::car::Parked::rest`]).
        // The parked fliers after them (F80) are this machine's.
        parked: parked_cars.as_ref().and_then(|cars| Sim::parked_over(&sim.parked, cars)).unwrap_or_else(|| Arc::clone(&sim.parked)),
        // The parked cars (S486), as the state has them.
        parked_cars: parked_cars.unwrap_or_default(),
        // The parked planes (S494), as the state has them.
        parked_planes,
        // The parked helicopters (S494a), as the state has them.
        parked_helis,
        // The other seats' bikes (F79) are this machine's shell's, told each pass.
        ridden_guests: std::mem::take(&mut sim.ridden_guests),
        // And whether its parked cars are held outside it (F75b), the shell's.
        parked_cars_held: sim.parked_cars_held,
        // The riders' bikes' list order (S513), as the state has it.
        bike_order,
        // And the other seats' wreck bikes' strikes (S511), spent within the tick.
        struck_wrecks: std::mem::take(&mut sim.struck_wrecks),
    };
    Ok(())
}

// ---------------------------------------------------------------------------------------------------
// The codec.
// ---------------------------------------------------------------------------------------------------

/// The bytes being decoded, and how far in.
pub struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    fn bytes(&mut self, n: usize) -> Result<&'a [u8], String> {
        let end = self.at.checked_add(n).filter(|&e| e <= self.bytes.len());
        let end = end.ok_or_else(|| format!("the state ends early (byte {} of {})", self.at, self.bytes.len()))?;
        let b = &self.bytes[self.at..end];
        self.at = end;
        Ok(b)
    }

    fn array<const N: usize>(&mut self) -> Result<[u8; N], String> {
        Ok(self.bytes(N)?.try_into().expect("a slice of N bytes"))
    }
}

/// A part of the state that can go to another machine and back. Little-endian, a float as its bit
/// pattern, a length as eight bytes whatever a `usize` is — the same rules as the hash, so the bytes
/// are the same on every machine the port runs on.
pub trait Wire: Sized {
    fn put(&self, out: &mut Vec<u8>);
    fn take(r: &mut Reader<'_>) -> Result<Self, String>;
}

macro_rules! wire_int {
    ($($t:ty),*) => {$(
        impl Wire for $t {
            fn put(&self, out: &mut Vec<u8>) {
                out.extend_from_slice(&self.to_le_bytes());
            }
            fn take(r: &mut Reader<'_>) -> Result<Self, String> {
                Ok(<$t>::from_le_bytes(r.array()?))
            }
        }
    )*};
}

wire_int!(u8, u16, u32, u64, i8, i16, i32, i64);

impl Wire for usize {
    fn put(&self, out: &mut Vec<u8>) {
        (*self as u64).put(out);
    }
    fn take(r: &mut Reader<'_>) -> Result<Self, String> {
        usize::try_from(u64::take(r)?).map_err(|_| "a length too long for this machine".to_string())
    }
}

impl Wire for bool {
    fn put(&self, out: &mut Vec<u8>) {
        out.push(u8::from(*self));
    }
    fn take(r: &mut Reader<'_>) -> Result<Self, String> {
        match u8::take(r)? {
            0 => Ok(false),
            1 => Ok(true),
            b => Err(format!("a flag of {b}")),
        }
    }
}

impl Wire for f32 {
    fn put(&self, out: &mut Vec<u8>) {
        self.to_bits().put(out);
    }
    fn take(r: &mut Reader<'_>) -> Result<Self, String> {
        Ok(f32::from_bits(u32::take(r)?))
    }
}

impl Wire for F {
    fn put(&self, out: &mut Vec<u8>) {
        self.to_bits().put(out);
    }
    fn take(r: &mut Reader<'_>) -> Result<Self, String> {
        Ok(F::from_bits(u32::take(r)?))
    }
}

impl Wire for Vf {
    fn put(&self, out: &mut Vec<u8>) {
        self.to_bits().put(out);
    }
    fn take(r: &mut Reader<'_>) -> Result<Self, String> {
        Ok(Vf::from_bits(Wire::take(r)?))
    }
}

impl Wire for String {
    fn put(&self, out: &mut Vec<u8>) {
        self.len().put(out);
        out.extend_from_slice(self.as_bytes());
    }
    fn take(r: &mut Reader<'_>) -> Result<Self, String> {
        let n = usize::take(r)?;
        String::from_utf8(r.bytes(n)?.to_vec()).map_err(|e| e.to_string())
    }
}

impl<T: Wire, const N: usize> Wire for [T; N] {
    fn put(&self, out: &mut Vec<u8>) {
        self.iter().for_each(|x| x.put(out));
    }
    fn take(r: &mut Reader<'_>) -> Result<Self, String> {
        let v = (0..N).map(|_| T::take(r)).collect::<Result<Vec<_>, _>>()?;
        Ok(v.try_into().unwrap_or_else(|_| unreachable!("N items were taken")))
    }
}

impl<T: Wire> Wire for Vec<T> {
    fn put(&self, out: &mut Vec<u8>) {
        self.len().put(out);
        self.iter().for_each(|x| x.put(out));
    }
    fn take(r: &mut Reader<'_>) -> Result<Self, String> {
        let n = usize::take(r)?;
        // Each item is at least a byte, so a length past what is left is a corrupt state, not a
        // reason to reserve gigabytes.
        if n > r.bytes.len() - r.at {
            return Err(format!("a list of {n} with {} bytes left", r.bytes.len() - r.at));
        }
        (0..n).map(|_| T::take(r)).collect()
    }
}

impl<T: Wire> Wire for Box<T> {
    fn put(&self, out: &mut Vec<u8>) {
        (**self).put(out);
    }
    fn take(r: &mut Reader<'_>) -> Result<Self, String> {
        Ok(Box::new(T::take(r)?))
    }
}

impl<T: Wire> Wire for Option<T> {
    fn put(&self, out: &mut Vec<u8>) {
        self.is_some().put(out);
        if let Some(x) = self {
            x.put(out);
        }
    }
    fn take(r: &mut Reader<'_>) -> Result<Self, String> {
        Ok(if bool::take(r)? { Some(T::take(r)?) } else { None })
    }
}

impl<A: Wire, B: Wire> Wire for (A, B) {
    fn put(&self, out: &mut Vec<u8>) {
        self.0.put(out);
        self.1.put(out);
    }
    fn take(r: &mut Reader<'_>) -> Result<Self, String> {
        Ok((A::take(r)?, B::take(r)?))
    }
}

impl<A: Wire, B: Wire, C: Wire> Wire for (A, B, C) {
    fn put(&self, out: &mut Vec<u8>) {
        self.0.put(out);
        self.1.put(out);
        self.2.put(out);
    }
    fn take(r: &mut Reader<'_>) -> Result<Self, String> {
        Ok((A::take(r)?, B::take(r)?, C::take(r)?))
    }
}

/// A struct's codec from the list of its fields. The list must be complete: encoding destructures
/// the struct by it and decoding builds the struct from it, so a missing field does not compile.
macro_rules! wire {
    // The same, less the fields after `skip`: left off the wire and rebuilt as their default, for
    // what is worked out afresh before anything reads it. A field in neither list still does not
    // compile.
    ($t:ty { $($f:ident),* $(,)? } skip { $($s:ident),* $(,)? }) => {
        impl Wire for $t {
            fn put(&self, out: &mut Vec<u8>) {
                let Self { $($f,)* .. } = self;
                $( $f.put(out); )*
            }
            fn take(r: &mut Reader<'_>) -> Result<Self, String> {
                Ok(Self { $($f: Wire::take(r)?,)* $($s: Default::default()),* })
            }
        }
    };
    ($t:ty { $($f:ident),* $(,)? }) => {
        impl Wire for $t {
            fn put(&self, out: &mut Vec<u8>) {
                let Self { $($f),* } = self;
                $( $f.put(out); )*
            }
            fn take(r: &mut Reader<'_>) -> Result<Self, String> {
                Ok(Self { $($f: Wire::take(r)?),* })
            }
        }
    };
    ($t:ty; $($f:ident),* $(,)?) => {
        impl Wire for $t {
            fn put(&self, out: &mut Vec<u8>) {
                let Self ( $($f),* ) = self;
                $( $f.put(out); )*
            }
            fn take(r: &mut Reader<'_>) -> Result<Self, String> {
                Ok(Self ( $(wire!(@take r $f)),* ))
            }
        }
    };
    (@take $r:ident $f:ident) => { Wire::take($r)? };
}

/// An enum whose variants carry nothing, as its variant's position in the list. The list must be
/// complete: the encoding matches on it.
macro_rules! wire_enum {
    ($t:ty { $($v:ident),* $(,)? }) => {
        impl Wire for $t {
            fn put(&self, out: &mut Vec<u8>) {
                let all = [$(<$t>::$v),*];
                let i = match self { $(<$t>::$v => all.iter().position(|x| matches!(x, <$t>::$v)),)* };
                (i.expect("listed") as u8).put(out);
            }
            fn take(r: &mut Reader<'_>) -> Result<Self, String> {
                let all = [$(<$t>::$v),*];
                let i = u8::take(r)?;
                all.into_iter().nth(usize::from(i)).ok_or_else(|| format!("{} has no variant {i}", stringify!($t)))
            }
        }
    };
}

// ---------------------------------------------------------------------------------------------------
// The state's own types, field by field.
// ---------------------------------------------------------------------------------------------------

use crate::rider::Rider;

impl Wire for Rider {
    /// The rider's disc-read constants (the stunt set, the clip table, the wreck files and the body's
    /// numbers) and the map edge's arm are not sent: [`decode`] puts this machine's own back.
    fn put(&self, out: &mut Vec<u8>) {
        let Rider {
            ride,
            tricks,
            state,
            motion,
            packed_pose,
            packed_fore_aft,
            set: _,
            clips: _,
            sense,
            racing,
            wreckage: _,
            crash,
            ragdoll_kit: _,
            bike_col: _,
            fifty: _,
            ragdoll,
            skeleton: _,
            drawn,
            riding,
            holds: _,
            wreck_sounds,
            wreck_kit: _,
            wreck_clocks,
            animation,
            body,
            body_numbers: _,
            body_rates,
            idles,
            lent_rng: _,
            poser: _,
            body_clocked,
            feet,
            body_request,
            flight,
            airborne,
            ghost,
            cars: _,
            edge_armed: _,
            page,
            put_back,
            cut_put_back: _,
            ragdoll_shown: _,
            score,
        } = self;
        ride.put(out);
        tricks.put(out);
        state.put(out);
        motion.put(out);
        packed_pose.put(out);
        packed_fore_aft.put(out);
        sense.put(out);
        racing.put(out);
        crash.put(out);
        ragdoll.put(out);
        drawn.put(out);
        riding.put(out);
        wreck_sounds.put(out);
        wreck_clocks.put(out);
        animation.put(out);
        body.put(out);
        body_rates.put(out);
        idles.put(out);
        body_clocked.put(out);
        feet.put(out);
        body_request.put(out);
        flight.put(out);
        airborne.put(out);
        ghost.put(out);
        page.put(out);
        put_back.put(out);
        score.put(out);
    }
    fn take(r: &mut Reader<'_>) -> Result<Self, String> {
        Ok(Rider {
            ride: Wire::take(r)?,
            tricks: Wire::take(r)?,
            state: Wire::take(r)?,
            motion: Wire::take(r)?,
            packed_pose: Wire::take(r)?,
            packed_fore_aft: Wire::take(r)?,
            set: Default::default(),
            clips: Default::default(),
            sense: Wire::take(r)?,
            racing: Wire::take(r)?,
            wreckage: None,
            crash: Wire::take(r)?,
            ragdoll_kit: None,
            bike_col: None,
            fifty: false,
            ragdoll: Wire::take(r)?,
            skeleton: None,
            drawn: Wire::take(r)?,
            riding: Wire::take(r)?,
            holds: None,
            wreck_sounds: Wire::take(r)?,
            wreck_kit: Default::default(),
            wreck_clocks: Wire::take(r)?,
            animation: Wire::take(r)?,
            body: Wire::take(r)?,
            body_numbers: Default::default(),
            body_rates: Wire::take(r)?,
            idles: Wire::take(r)?,
            body_clocked: Wire::take(r)?,
            feet: Wire::take(r)?,
            body_request: Wire::take(r)?,
            flight: Wire::take(r)?,
            airborne: Wire::take(r)?,
            ghost: Wire::take(r)?,
            cars: None,
            edge_armed: false,
            page: Wire::take(r)?,
            put_back: Wire::take(r)?,
            cut_put_back: false,
            ragdoll_shown: None,
            score: Wire::take(r)?,
            lent_rng: false,
            poser: Default::default(),
        })
    }
}

wire!(crate::Input { buttons, stick });
wire!(crate::traffic::Car { clock, seg, point, head, normal, first, pose, stale, level });
wire!(crate::traffic::Level { y, last, held });
wire!(crate::toys::Clock { time, prev, finished });
wire!(crate::toys::Hint; at);
wire!(crate::toys::Bodies; n);
wire!(crate::ghost::Ghost { clock, alpha, on });
wire!(crate::foot_down::Feet { held, fade, weight });
wire!(crate::rider::PutBack { placed, filled, held, wreck, reverse });
wire!(crate::event::Seat { left, ridden, taking_part, out, paused, reached, warning, saved });
wire!(crate::event::Competition { target, seats, limit, length, interval, elapsed, tally, counting, running, over, timed_out, ended, clock, leader, tie, heard });
wire_enum!(crate::event::Verdict { Win, Lose, Tie });
wire!(crate::score::Score { nodes, combo, scoring, growing, combo_time, total, combo_points, wheelie, stoppie, flip, shut, out, gate_penalty, lockout, pending, settling });
wire!(crate::score::Node { flags, id, points, base, rate, mult, extra, held, granularity });
wire!(crate::ragdoll_ride::Down { reason, ragdoll, contacts, held_at, sensed, fade, touching, search, statics });
wire!(crate::ragdoll_scene::BikeSearch { stood, centre, bound, built, listed, distance });
wire!(crate::ragdoll_scene::Statics { props, bike_at });
wire!(crate::ragdoll_body::Fade { length, left });
wire!(crate::ragdoll_riding::Riding { actor, drawn, was, rng, main_rest });
wire!(crate::ragdoll_body::Actor { ragdoll, contacts, mode, prev, posed, latched, idle, look_pose, clip, touching, fade, foot_fade, foot_weight, look, pose_spring, pose_damping, pose_damping_base, stand_speed, slow_speed, gate_step, gate_clock, foot_points, hold_targets, hold_velocity, bike_box, bike_frame, placed, active, repose, cut, impact, model, gravity_scale, torques });
wire!(crate::ragdoll_body::Look { on, fast, slow, target, at });
wire!(crate::ragdoll_body::Model { glow, glow_level, alpha });
wire!(crate::ragdoll_body::Cut { now, was });
wire!(crate::ragdoll::Ragdoll { records, bones, joints, collisions, world, holds, bike_box, throwing, launch, ignores_bike, entered, stiff, riding, off_bike, flung, settled, roll, pins, pull });
wire!(crate::ragdoll::Records { parts, joints, collisions });
wire!(crate::ragdoll::PartRecord { ride_mass, wreck_mass, ride_inertia, wreck_inertia, ride_angular_damping, settled_angular_damping, limp_angular_damping });
wire!(crate::ragdoll::JointRecord { part1, part2, max_angle, ride_spring, ride_damping, wreck_spring, wreck_damping });
wire!(crate::ragdoll::Bone { body, mass, inertia, reference });
wire!(crate::ragdoll::Joint { wrecked, max_angle, spring, damping, critical });
wire!(crate::ragdoll::Collision { bone, enabled, touching });
wire!(crate::ragdoll::Launch { force, force_time, hand_hold, target, world_frame, other_frame });
wire!(crate::ragdoll::Pin { first, second, anchors, target, target_velocity, lower, upper, hit, sticky, gains });
wire!(crate::biplane::World { iterations, rate });
wire!(crate::prop_world::Collection { world, bones, objects, joints, bodies, forces, preforce, posts, listeners, active, pin_to_body, reset_time, countdown, edge } skip { springs, heard });
wire!(crate::prop_world::Object { place, look, up, gravity, collision_enabled, detect_when_disabled, reset_off_edge, reset_time, countdown, thresholds, fresh, listens, filed, filed_at, node, collision });

impl Wire for crate::prop_world::Collision {
    /// The record less its rays: the model's `m.col`, a constant of the track [`decode`] puts back.
    fn put(&self, out: &mut Vec<u8>) {
        self.collider.put(out);
        let crate::contact_search::Record { search_ground, search, sweep_back, touching, touching_other, on_ground, on_object, damp, rest_linear, rest_angular, offset, lead, push_out, facing, swept_from, swept_to, node, contacts, capacity, nearby, rays: _, sweeps, struck } = &self.record;
        search_ground.put(out);
        search.put(out);
        sweep_back.put(out);
        touching.put(out);
        touching_other.put(out);
        on_ground.put(out);
        on_object.put(out);
        damp.put(out);
        rest_linear.put(out);
        rest_angular.put(out);
        offset.put(out);
        lead.put(out);
        push_out.put(out);
        facing.put(out);
        swept_from.put(out);
        swept_to.put(out);
        node.put(out);
        contacts.put(out);
        capacity.put(out);
        nearby.put(out);
        sweeps.put(out);
        struck.put(out);
        self.categories.put(out);
        self.nearby.put(out);
        self.regather.put(out);
        self.wrecks.put(out);
        self.gathered_bikes.put(out);
    }
    fn take(r: &mut Reader<'_>) -> Result<Self, String> {
        let collider = Wire::take(r)?;
        let record = crate::contact_search::Record {
            search_ground: Wire::take(r)?,
            search: Wire::take(r)?,
            sweep_back: Wire::take(r)?,
            touching: Wire::take(r)?,
            touching_other: Wire::take(r)?,
            on_ground: Wire::take(r)?,
            on_object: Wire::take(r)?,
            damp: Wire::take(r)?,
            rest_linear: Wire::take(r)?,
            rest_angular: Wire::take(r)?,
            offset: Wire::take(r)?,
            lead: Wire::take(r)?,
            push_out: Wire::take(r)?,
            facing: Wire::take(r)?,
            swept_from: Wire::take(r)?,
            swept_to: Wire::take(r)?,
            node: Wire::take(r)?,
            contacts: Wire::take(r)?,
            capacity: Wire::take(r)?,
            nearby: Wire::take(r)?,
            rays: None,
            sweeps: Wire::take(r)?,
            struck: Wire::take(r)?,
        };
        let categories = Wire::take(r)?;
        Ok(crate::prop_world::Collision { collider, record, categories, nearby: Wire::take(r)?, regather: Wire::take(r)?, wrecks: Wire::take(r)?, gathered_bikes: Wire::take(r)? })
    }
}
wire!(crate::prop_world::Joint { pin, on, limited });
wire!(crate::physics_car::PhysicsCar { set, physical, was_physical, last } skip { rays, shape, tables });
wire!(crate::world_search::Categories { mode, list });
wire!(crate::prop_world::Edge { min, max });

impl Wire for crate::prop_world::Listener {
    fn put(&self, out: &mut Vec<u8>) {
        match *self {
            crate::prop_world::Listener::Settle => None,
            crate::prop_world::Listener::Object(k) => Some(k),
        }
        .put(out);
    }
    fn take(r: &mut Reader<'_>) -> Result<Self, String> {
        Ok(match <Option<usize> as Wire>::take(r)? {
            None => crate::prop_world::Listener::Settle,
            Some(k) => crate::prop_world::Listener::Object(k),
        })
    }
}
// The surface byte is the particles' alone, and every solve over the terrain writes it before they
// read it.
wire!(crate::ragdoll_contact::Contact { touched, ground, scene, swept, point, normal, dv } skip { surface });
wire!(crate::rider_anim::Thrown { throw, touching, vel, clearance, launch });
wire!(crate::wreck_sound::Emitter { crash, fall });
wire!(crate::wreck_sound::List { count, last });
wire!(crate::wreck_sound::Clocks { voice, clank, clank_last, was });
wire!(crate::rider_anim::Clocked { played, snapshot });

/// The plane by hand: its ray probe's geometry (S48's) is a constant of the disc, kept local like the
/// rider's set, and so is which game's steps fly it ([`crate::flight::Flight::mxvatv`], the machine's
/// skin's); [`decode`] puts this machine's back.
impl Wire for crate::flight::Flight {
    fn put(&self, out: &mut Vec<u8>) {
        let Self { joystick, autopilot, engine, aero, body, measure, tires, cg_braking, max_g, max_g_roll, pad, surfaces, attitude, air, crash, gravity, gravity_scale, mass, inv_inertia, edge_scale, wrecks, spawn, spawn_up, area, noise, rng, collider, record, rays: _, nearby, bike: _, hull: _, heard: _, wreck: _, mxvatv: _, skin: _, record_mxvatv: _, posts: _ } = self;
        joystick.put(out);
        autopilot.put(out);
        engine.put(out);
        aero.put(out);
        body.put(out);
        measure.put(out);
        tires.put(out);
        cg_braking.put(out);
        max_g.put(out);
        max_g_roll.put(out);
        pad.put(out);
        surfaces.put(out);
        attitude.put(out);
        air.put(out);
        crash.put(out);
        gravity.put(out);
        gravity_scale.put(out);
        mass.put(out);
        inv_inertia.put(out);
        edge_scale.put(out);
        wrecks.put(out);
        spawn.put(out);
        spawn_up.put(out);
        area.put(out);
        noise.put(out);
        rng.put(out);
        collider.put(out);
        record.put(out);
        nearby.put(out);
    }
    fn take(r: &mut Reader<'_>) -> Result<Self, String> {
        Ok(Self {
            joystick: Wire::take(r)?,
            autopilot: Wire::take(r)?,
            engine: Wire::take(r)?,
            aero: Wire::take(r)?,
            body: Wire::take(r)?,
            measure: Wire::take(r)?,
            tires: Wire::take(r)?,
            cg_braking: Wire::take(r)?,
            max_g: Wire::take(r)?,
            max_g_roll: Wire::take(r)?,
            pad: Wire::take(r)?,
            surfaces: Wire::take(r)?,
            attitude: Wire::take(r)?,
            air: Wire::take(r)?,
            crash: Wire::take(r)?,
            gravity: Wire::take(r)?,
            gravity_scale: Wire::take(r)?,
            mass: Wire::take(r)?,
            inv_inertia: Wire::take(r)?,
            edge_scale: Wire::take(r)?,
            wrecks: Wire::take(r)?,
            spawn: Wire::take(r)?,
            spawn_up: Wire::take(r)?,
            area: Wire::take(r)?,
            noise: Wire::take(r)?,
            rng: Wire::take(r)?,
            collider: Wire::take(r)?,
            record: Wire::take(r)?,
            rays: None,
            nearby: Wire::take(r)?,
            bike: None,
            hull: None,
            heard: Default::default(),
            wreck: None,
            mxvatv: false,
            skin: 0,
            // SLUS-21104's record (MD110) is no shell plane's: none rides the wire.
            record_mxvatv: None,
            posts: Default::default(),
        })
    }
}
wire!(crate::input::Manager { pads, events, time_ms });
wire!(crate::rider_anim::Pool { used, count, rng, seeded });
wire!(crate::state::Sense { ai_route, owner, wrecks_enabled, air_wrecks, backwards_bail, settles });
wire!(crate::trick::Trick; f0);
wire!(crate::trick::Tricks { gesture, queue, requested, current, restart, seq, prev_seq, elapsed, progress, hold_elapsed, wiggle_time, held, hold_done, in_progress, safe, no_hander, hand_hold });
wire!(crate::motion::Driver { action, ramp, faded, fore_aft, pose, shown_crossup });
wire!(crate::motion::Frame { blend, restart });
wire!(crate::ride::Crash { reason, hit, throw, clock, holding, throwing, bike, origin, rider, rider_vel, landed, ground, resting, facing });
wire!(crate::wreck_bike::WreckBike { body, mass, gravity, collider, record } skip { struck, flown });
wire!(crate::contact::Collider { damp, damp_linear, damp_angular, mass, inv_mass, inv_inertia, cofg, cofg_world, actors, collides_with, collidable, max_depth, scenery, actor, surfaces, normal_speed, relative });
wire!(crate::contact::Response { stiffness, damping, restitution, angular, friction, spring_mask, friction_mask });
wire!(crate::contact::Contact { kind, from, on_body, normal, point, arm, other_arm, surface, other, mover });
wire!(crate::contact::Node { rows, origin });
wire!(crate::broad_phase::Search { nearby, centre, bound, least, extra, no_groups, built, capacity, gathered });
wire!(crate::world_search::Nearby { found, prepare });
wire!(crate::world_search::Candidate { object, distance });
wire!(crate::contact_search::Record { search_ground, search, sweep_back, touching, touching_other, on_ground, on_object, damp, rest_linear, rest_angular, offset, lead, push_out, facing, swept_from, swept_to, node, contacts, capacity, nearby, rays, sweeps, struck });
wire!(crate::ride::Ride { mv, chassis, engine, air, front, rear, origin, node, held, spawn, spawn_facing, back, near, touching, stunt, drag_halved, riding_speed_sq, tricks, mxvatv, back_search, nearby, nearby_trucks }
    // The rear wheel's material is the drive-on sound's, set again in every substep's contacts.
    // The props are lent only for the bike's frame (S210) and are the Sim's between frames. What
    // the body rays' material listener heard is the collision sound's queue (F27a), and the impact
    // that queue reads as the bike's speed is its too (B27).
    skip { rear_material, heard, impact, props, struck_stadium, parked });
wire!(crate::back_search::Cache { at, moved, list, world });
wire!(crate::handling::Flip { clip, wrecked, cut, came_round, struck, stunt, preload_cue, gas_cut, gas_cut_timer, steer_ramp_timer });
wire!(crate::trick_pack::State { spin, flip_row, side, side_flick, front_watch, score });
wire!(crate::score::Atv { scales, bank, held, wheel });
wire!(crate::score::Scale { id, scale });
wire!(crate::air::Spin { applied, ramp, active, armed, grace, dir, start, torque, clip, came_round, wrecked, forward, cut, starts, held, with_flip });
wire!(crate::ride::Back { at, facing, up });
wire!(crate::rider_anim::Body { veh, player, ready, picked, look, looking, settled, machine });
wire!(crate::state::Ride { wreck, counting, elapsed, kind, pending, fresh, wrecking, wrecks, entries });
wire!(crate::vehicle_anim::Params { rate_stunt, rate_default, rate_pose, rate_hold, rate_ready, cross_cap, start_phase, band });
wire!(crate::vehicle_anim::Request { held, at_base, cut, offset, base, rotation, phase_axis, mix_axis, band, progress, seq } skip { spin_starts, spin_hold });
wire!(crate::biplane::Area { width, depth });
wire!(crate::biplane::Attitude { flown, grounded, nose_y, roll, speed, pitch_rate });
wire!(crate::input::EventQueue { count, events });
wire!(crate::ride::Held { gas, brake, front_brake, rear_brake, clutch, stick, digital, lean, flick, ring, reverse, lock });
wire!(crate::ride::Lock { steer, throttle, steer_was, latch });
wire!(crate::rider_anim::Machine { mode, prev, places_itself, thrown, loose, spin, roll, touching, flung, stiff });
wire!(crate::biplane::Measure { grounded, was_grounded, airspeed, alpha, beta, world_rates, velocity, forward, up, euler, matrix });
wire!(crate::state::Owner { human, screen });
wire!(crate::phy::PlaneWrecks { wreck_time, min_wreck_speed, wreck_gravity, wreck_damping, wreck_inertia });
wire!(crate::motion::Played { window, fade, looped, finished });
wire!(crate::motion::Player { clip, last, time, prev, finished, fade });
wire!(crate::noise::SmoothNoise { perm, g1 });
wire!(crate::phy::Throw { force_time, hand_hold_time, force, force_time_delta, hand_hold_time_delta, force_delta });
wire!(crate::air::Air { on_ground, both_wheels, airborne, was_airborne, hang_time, contact_vel, crossup, authority, preload_ready, preload_firing, preload_armed, preload_timer, preload_force, flip_torque_applied, flipping, flip_active, flip_armed, flip_grace, flip_torque, wreck_impact });
wire!(crate::biplane::Aero { true_speed, density, chord, span, area, default_alpha, cm_break_alpha, lift_alpha, lift_round_off, lift_drop_off, lift_scale, lift_angle_scale, lift_q, lift_de, drag0, drag1, drag_de, side_beta, side_da, side_dr, side_p, side_r, cl_beta, cl_p, cl_r, cl_da, cl_dr, cm0, cm_alpha, cm_q, cm_de, cm_stall, cn_beta, cn_p, cn_r, cn_dr, cn_da, lift, drag, side, roll, pitch });
wire!(crate::biplane::Air { alpha, beta, speed, elevator, aileron, rudder, rates });
wire!(crate::biplane::Autopilot { aileron_dead_zone, max_pitch_rate, max_roll, feed_forward, gain, integrator_gain });
wire!(crate::biplane::Body { enabled, inv_mass, damping, last_position, position, velocity, last_force, force, accel, shock_peak, shock, step, inv_inertia, ang_damping, last_quat, quat, cofg, moment, last_moment, rates, ang_accel, twist_peak, twist });
wire!(crate::biplane::Crash { reason, landed, min_wreck_speed, wreck_time, clock });
wire!(crate::biplane::Engine { min_efficiency, full_efficiency_speed, prop_rpm, prop_angle, max_power, fade_altitude, max_altitude, power, rpm, idle_rpm, max_rpm, thrust, note, clock });
wire!(crate::biplane::Joystick { throttle_increment, reverse_throttle, aileron_rate, elevator_rate, rudder_rate, max_elevator, max_aileron, max_rudder, ramp_off_roll, off_roll, min_elevator });
wire!(crate::biplane::Pad { forward, back, elevator, aileron, rudder });
wire!(crate::biplane::Surfaces { throttle, brake, elevator, elevator_command, aileron, rudder, steer, pitch_integral });
wire!(crate::biplane::Tire { max_compression, max_decompression_rate, spring, bounce, rebound, center, radius, inv_radius, max_braking, side_force, brake_friction, steering_moment, braked, steered, offset, below, held, touching, compression, last_compression, spring_force, bottom, low, surface, ground, normal, contact, hub, contact_velocity, angle, spin, last_normal, slip, friction, frame });
wire!(crate::chassis::Chassis { speed, cofg_world, accel, ang_accel, euler, inv_inertia, force, torque, impulse, correction, cofg, quat, awake, contacts, inv_mass, max_speed_sq, max_ang_speed_sq, ang_vel_max, ang_vel_min, vel, local_vel, world_ang_vel, ang_vel, free, ang_free, pos_hist, vel_hist, ang_hist, quat_hist });
wire!(crate::input::Pad { device, index, connected, controls, axis_raw, axis_value, axes_centred });
wire_enum!(crate::phy::Hit { Front, Side, Back, Bottom, FallOffFront, FallOffBack, Stunt });
wire!(crate::r#move::Engine { gear, gears, final_drive, gear_ratios, ratio, inv_ratio, clutch_torque_scale, clutch_locked, rev_limit, idle_throttle, engine_braking, inv_inertia, clutch_static, clutch_kinetic, min_rpm, curve_rpm, curve_torque, curve, torque, wheel_torque, rpm, road_rpm, torque_scale });
wire!(crate::r#move::Ride { g_peak, clutch_timer, clutch_scale_start, clutch_cofg_weight, clutch_in, collision_near, balance_inertia, balance_command, balance_point, balance_noise_time, pitch_integral, stoppie });
wire!(crate::ride::Wheel { mv, w, surface, inv_inertia, steer_axis, slip, gyro, angle, chassis_local_velocity, local_velocity, local_force, frame, side_per_load });
wire!(crate::tire::Slip { spinning, locked, sliding });
wire!(crate::rng::Rng { state });
wire!(crate::race::Race { gate, cards, music_in, music_held, tip_in, stage, tip_armed, tip_words, outro, countdown, activity, scene_clock, clock, rng, laps, flashes, sink, raiser } skip { guests, guests_did });
wire!(crate::prop_raise::Raiser { up, down } skip { due });
wire!(crate::prop_raise::Group { trigger, armed, count, on, t, length, move_time, rises, bodies });
wire!(crate::drop_gate::Sink { trigger, armed, count, t, length, on, y, move_time, move_down, pieces });
wire!(crate::camera_flash::CameraFlashes { burst, floor, ready, pool, times, lit, head, count, fade });
wire!(crate::race::PodiumFlashes { from, length, rate, half });
// A race's laps (P313): the track's paths go with them, as their checkpoint marks and route words
// change on the way round.
wire!(crate::race::Laps { rules, course, lists, cards, track });
wire!(crate::race::RaceRules { lap, below_limit, time_limit, off_limit, aim_reach, watch });
wire!(crate::race::WatchRules { jump_settle, off_after, off_blink, off_nag, wrong_after, wrong_blink, aim_ahead });
wire!(crate::race::LapRules { flags, kind, laps, ghost_runs, record_limit, free_records, finish_wait, finish_clock, time_limit });
wire!(crate::race::Course { line, line_spot, lap_length });
wire!(crate::race::LineLists { checkpoints, others, reach });
wire!(crate::race::ListGate { gate, spot, side, speed });
wire!(crate::race::Entry { player, card, stats });
// A bike's statistics tracker (S319): what the results menu shows at the race's end.
wire!(crate::race::Tracker { laps_led, times_in_lead, passes, times_passed, wrecks, preloads, clutches, preload_held, clutch_held, entries_seen, odometer });
wire!(crate::race::RaceCard { lap, on_path, odometer, aim, look, ahead, to_track, jumps, warnings });
wire!(crate::race::Jumps { count, length, best_length, height, best_height, air_time, best_air_time, rise, takeoff, landing, grounded });
wire!(crate::race::Warnings { off, off_blink, off_nag, wrong, wrong_blink });
wire!(crate::race::LapCard { flags, to_line_kept, to_line, progress, laps_length, lap_length, place, laps, runs, on_track, lap_time, lap_start, best_lap, best_lap_no, seen, spot, kept_spot, race_time, lap_clock, gap, off_track, time_left, attack_clock, record_word, lines_passed, records, gate, gates_this_lap, gates_passed });
wire!(crate::race::LapRecord { time, start, word, lap, place });
wire!(crate::race::Spot { path, piece, along });
wire!(crate::race::TrackPaths { word_34, ahead, behind, lap_length, pick, paths, free_routes, free_parents, free_candidates });
wire!(crate::race::RacePath { flags, length, word_0c, nodes, links, dist, best });
wire!(crate::race::PathNode { id, word_04, points, span, word_44, word_48, word_4c });

impl<T: Wire + Clone> Wire for std::sync::Arc<T> {
    fn put(&self, out: &mut Vec<u8>) {
        (**self).put(out);
    }
    fn take(r: &mut Reader<'_>) -> Result<Self, String> {
        Ok(std::sync::Arc::new(T::take(r)?))
    }
}
wire!(crate::race::Gate { flags, centre, normal, across, width, height, reach_sq });
wire!(crate::race::Seen { now, last });
wire!(crate::race::Countdown { length, elapsed, running, interval, acc });
wire!(crate::race::Supercross { start_delay, start_cue, weight, lane_offsets, lanes, hud_fade, hud_stage, hud_armed, intro_clips, intro, drop_times, call, lights_on, lights_off, warn_on, warn_off, countdown, intro_seen, intro_queued, fresh, seat_flags, first_start, outros });
wire_enum!(crate::state::Kind { Plain, Wrecked });
wire!(crate::wreck_page::Page { fade, updates });
wire_enum!(crate::wreck_page::Fade { Off, Out, In });
wire!(crate::trick::Gesture { group, dir, stick, look, armed });
wire!(crate::trick::Wreck; f0);
wire!(crate::vehicle_anim::Driver { want, state, prev, seq, spin_starts, hold, shake, rate, ramp, started, holding, from_table, cross, cross_prev, cross_start, reverse, extra, mix, phase });
wire!(crate::motion::ClipId; f0);
wire!(crate::input::ControlState { held, strength, since_release_ms, held_ms, prev_since_release_ms, prev_held_ms });

wire!(crate::input::Event { control, kind, device, index, pressed, stamp });
wire!(crate::motion::Fade { on, from, clock, delay, length, end });
wire!(crate::ride::Flick { now, head, at, value });
wire!(crate::trick::Look { angle, reach, dir });
wire!(crate::chassis::Mat3 { rows });
wire!(crate::math::Mat4; f0);
wire_enum!(crate::rider_anim::Mode { Held, Riding, Wrecked, Posed, Gate });
wire!(crate::trick::Stick { x, y, digital });
wire!(crate::motion::Cross { weight, from, at });
wire!(crate::r#move::Wheel { balancing, donut_scale, spring, max_steer_angle, steer_command, inv_radius, spin, contact, other_tire_down, drive_torque, radius, spin_from_torque, contact_force_fwd, contact_normal, steered, fresh });
wire_enum!(crate::trick::Dir { None, Up, Down, Left, Right });
wire!(crate::vehicle_anim::Lag { value, tau, ratio });
wire!(crate::wheel::Wheel { has_ground, mount, mount_world, probe, probe_end, probe_end_world, probe_length, ground_normal, ray_steps, ray_hit, swept_contact, terrain_wins, contact_point, contact_normal, max_compression, max_damper_speed, extension_rate, spring_rate, damping_out, damping_in, contact, compression, last_compression, spring_force, load_point, contact_velocity, chassis_velocity, steered, balancing, steer_torque, steer_damping, steer_inv_inertia, max_steer_angle, min_steer_angle, steer_angle, steer_rate });
wire!(crate::r#move::Curve { points, index, frac_bits });
wire!(crate::r#move::Fresh { scalars, vectors });

impl<const N: usize> Wire for crate::chassis::Deriv<N> {
    fn put(&self, out: &mut Vec<u8>) {
        let Self { dx, prev } = self;
        dx.put(out);
        prev.put(out);
    }
    fn take(r: &mut Reader<'_>) -> Result<Self, String> {
        Ok(Self { dx: Wire::take(r)?, prev: Wire::take(r)? })
    }
}

impl<T: Wire> Wire for std::collections::VecDeque<T> {
    fn put(&self, out: &mut Vec<u8>) {
        self.len().put(out);
        self.iter().for_each(|x| x.put(out));
    }
    fn take(r: &mut Reader<'_>) -> Result<Self, String> {
        Ok(Vec::<T>::take(r)?.into())
    }
}

impl Wire for crate::motion::Window {
    fn put(&self, out: &mut Vec<u8>) {
        use crate::motion::Window::*;
        match self {
            None => 0u8.put(out),
            Span(a, b) => {
                1u8.put(out);
                (*a, *b).put(out);
            }
            Wrapped { tail, head } => {
                2u8.put(out);
                (*tail, *head).put(out);
            }
        }
    }
    fn take(r: &mut Reader<'_>) -> Result<Self, String> {
        use crate::motion::Window::*;
        Ok(match u8::take(r)? {
            0 => None,
            1 => {
                let (a, b) = Wire::take(r)?;
                Span(a, b)
            }
            2 => Wrapped { tail: Wire::take(r)?, head: Wire::take(r)? },
            t => return Err(format!("motion::Window has no variant {t}")),
        })
    }
}

impl Wire for crate::motion::Slot {
    fn put(&self, out: &mut Vec<u8>) {
        use crate::motion::Slot::*;
        match self {
            Stunt(i) => {
                0u8.put(out);
                i.put(out);
            }
            AirFwd => 1u8.put(out),
            AirMid => 2u8.put(out),
            AirBck => 3u8.put(out),
        }
    }
    fn take(r: &mut Reader<'_>) -> Result<Self, String> {
        use crate::motion::Slot::*;
        Ok(match u8::take(r)? {
            0 => Stunt(Wire::take(r)?),
            1 => AirFwd,
            2 => AirMid,
            3 => AirBck,
            t => return Err(format!("motion::Slot has no variant {t}")),
        })
    }
}

impl Wire for crate::motion::Blend {
    fn put(&self, out: &mut Vec<u8>) {
        use crate::motion::Blend::*;
        match self {
            Free => 0u8.put(out),
            One { phase, ramp, clip } => {
                1u8.put(out);
                (*phase, *ramp, *clip).put(out);
            }
            Two { phase, mix, ramp, a, b } => {
                2u8.put(out);
                (*phase, *mix, *ramp).put(out);
                (*a, *b).put(out);
            }
            Three { phase, mix, cross, ramp, a, b, c, d } => {
                3u8.put(out);
                (*phase, *mix, *cross).put(out);
                ramp.put(out);
                (*a, *b).put(out);
                (*c, *d).put(out);
            }
        }
    }
    fn take(r: &mut Reader<'_>) -> Result<Self, String> {
        use crate::motion::Blend::*;
        let t = u8::take(r)?;
        Ok(match t {
            0 => Free,
            1 => One { phase: Wire::take(r)?, ramp: Wire::take(r)?, clip: Wire::take(r)? },
            2 => Two { phase: Wire::take(r)?, mix: Wire::take(r)?, ramp: Wire::take(r)?, a: Wire::take(r)?, b: Wire::take(r)? },
            3 => Three {
                phase: Wire::take(r)?,
                mix: Wire::take(r)?,
                cross: Wire::take(r)?,
                ramp: Wire::take(r)?,
                a: Wire::take(r)?,
                b: Wire::take(r)?,
                c: Wire::take(r)?,
                d: Wire::take(r)?,
            },
            t => return Err(format!("motion::Blend has no variant {t}")),
        })
    }
}

/// A marker (P107): which machine, then the machine as it was.
impl Wire for crate::markers::Mark {
    fn put(&self, out: &mut Vec<u8>) {
        self.vehicle().put(out);
        match self {
            crate::markers::Mark::Bike(ride) => ride.put(out),
            crate::markers::Mark::Plane(f) => f.put(out),
            crate::markers::Mark::Car(_, m) => m.put(out),
            crate::markers::Mark::Quad(q) => q.put(out),
            crate::markers::Mark::MxvatvCar(machine, car) => {
                machine.put(out);
                car.put(out);
            }
            crate::markers::Mark::Heli(h) => h.put(out),
        }
    }
    fn take(r: &mut Reader<'_>) -> Result<Self, String> {
        use crate::markers::Vehicle;
        Ok(match Vehicle::take(r)? {
            Vehicle::Bike => crate::markers::Mark::Bike(Wire::take(r)?),
            Vehicle::Plane => crate::markers::Mark::Plane(Wire::take(r)?),
            on @ (Vehicle::MonsterTruck | Vehicle::Buggy | Vehicle::Baja) => crate::markers::Mark::Car(on.car().expect("a car's set"), Wire::take(r)?),
            Vehicle::Quad => crate::markers::Mark::Quad(Wire::take(r)?),
            Vehicle::MxvatvCar => crate::markers::Mark::MxvatvCar(Wire::take(r)?, Wire::take(r)?),
            Vehicle::Kiowa => crate::markers::Mark::Heli(Wire::take(r)?),
        })
    }
}

// A kept helicopter (F107): its collision object less its ray probe, as the parked one's.
wire!(crate::markers::Heli { kiowa, ride, collision, rng, mxvatv });
wire!(crate::kiowa::Mxvatv { pedal, unmanned });
wire!(crate::kiowa::Pedal { cy_beta, cn_beta, cn_r, time, timer });

impl Wire for crate::markers::Vehicle {
    fn put(&self, out: &mut Vec<u8>) {
        self.byte().put(out);
    }
    fn take(r: &mut Reader<'_>) -> Result<Self, String> {
        let b = u8::take(r)?;
        crate::markers::Vehicle::of_byte(b).ok_or_else(|| format!("a machine of {b}"))
    }
}

wire!(crate::markers::Set { on, slots, at });

// ---------------------------------------------------------------------------------------------------
// The session markers' slots on their own (P99).
// ---------------------------------------------------------------------------------------------------

/// A player's marker slots as bytes, for the saved-markers file ([`crate::markers::Markers::to_file`]):
/// [`MAGIC`] first, then how many (P139: five, or more off the +) and each slot's
/// [`crate::ride::Ride`] in [`encode`]'s codec, so a slot reads back as the bike it was, bit for bit.
pub fn encode_slots(slots: &[Option<Box<crate::ride::Ride>>]) -> Vec<u8> {
    encode_list(slots)
}

/// [`encode_slots`]'s bytes back, all of them or an error: another build's codec ([`MAGIC`]), a
/// file cut short, or bytes left over — which is what a field added to the ride makes of an old file.
pub fn decode_slots(bytes: &[u8]) -> Result<Vec<Option<Box<crate::ride::Ride>>>, String> {
    decode_slots_of(bytes, false)
}

/// [`decode_slots`], or with `five` the uncounted five slots a saved file wrote before P139.
pub fn decode_slots_of(bytes: &[u8], five: bool) -> Result<Vec<Option<Box<crate::ride::Ride>>>, String> {
    decode_list(bytes, five)
}

/// A plane's marker slots as bytes (P107), as [`encode_slots`] has a bike's: [`MAGIC`] first, then
/// how many and each slot's flight in [`encode`]'s codec — the ray probe and bike mesh left out, as a
/// snapshot leaves them, for the reader to put the plane's own back.
pub fn encode_flights(slots: &[Option<Box<crate::flight::Flight>>]) -> Vec<u8> {
    encode_list(slots)
}

/// [`encode_flights`]'s bytes back, all of them or an error, as [`decode_slots`].
pub fn decode_flights(bytes: &[u8]) -> Result<Vec<Option<Box<crate::flight::Flight>>>, String> {
    decode_flights_of(bytes, false)
}

/// [`decode_flights`], or with `five` the uncounted five slots of a file before P139.
pub fn decode_flights_of(bytes: &[u8], five: bool) -> Result<Vec<Option<Box<crate::flight::Flight>>>, String> {
    decode_list(bytes, five)
}

/// A car's marker slots as bytes (P402), as [`encode_slots`] has a bike's: [`MAGIC`] first, then
/// how many and each slot's whole car in [`encode`]'s codec. Which car is the file's machine.
pub fn encode_cars(slots: &[Option<Box<crate::car::Machine>>]) -> Vec<u8> {
    encode_list(slots)
}

/// [`encode_cars`]'s bytes back, all of them or an error, as [`decode_slots`]. Car markers began
/// after P139, so a car's file is always counted.
pub fn decode_cars_of(bytes: &[u8]) -> Result<Vec<Option<Box<crate::car::Machine>>>, String> {
    decode_list(bytes, false)
}

/// One car in [`encode`]'s codec, which a car's marker walks the state's hash as (P402).
pub(crate) fn machine_bytes(car: &crate::car::Machine) -> Vec<u8> {
    let mut out = Vec::new();
    car.put(&mut out);
    out
}

/// The quad's marker slots as bytes (F103a), as [`encode_cars`] a car's: [`MAGIC`] first, then how
/// many and each slot's whole quad in [`encode`]'s codec.
pub fn encode_quads(slots: &[Option<Box<crate::quad::Ride>>]) -> Vec<u8> {
    encode_list(slots)
}

/// [`encode_quads`]'s bytes back, all of them or an error. Quad markers began after P139, so the
/// file is always counted.
pub fn decode_quads_of(bytes: &[u8]) -> Result<Vec<Option<Box<crate::quad::Ride>>>, String> {
    decode_list(bytes, false)
}

/// MX vs. ATV's car's marker slots as bytes (F103a), as [`encode_cars`] a car's: each slot which of
/// the five it is and the whole car.
pub fn encode_mxvatv_cars(slots: &[Option<(crate::car::MxvatvMachine, Box<crate::atv_car::Ride>)>]) -> Vec<u8> {
    encode_list(slots)
}

/// [`encode_mxvatv_cars`]'s bytes back, all of them or an error.
pub fn decode_mxvatv_cars_of(bytes: &[u8]) -> Result<Vec<Option<(crate::car::MxvatvMachine, Box<crate::atv_car::Ride>)>>, String> {
    decode_list(bytes, false)
}

/// The helicopter's marker slots as bytes (F107), as [`encode_quads`] the quad's: [`MAGIC`] first,
/// then how many and each slot's whole helicopter in [`encode`]'s codec, its ray probe left out.
pub fn encode_helis(slots: &[Option<Box<crate::markers::Heli>>]) -> Vec<u8> {
    encode_list(slots)
}

/// [`encode_helis`]'s bytes back, all of them or an error. Helicopter markers began after P139, so
/// the file is always counted. Each one's ray probe is empty, for the shell to give back.
pub fn decode_helis_of(bytes: &[u8]) -> Result<Vec<Option<Box<crate::markers::Heli>>>, String> {
    decode_list(bytes, false)
}

/// One kept helicopter in [`encode`]'s codec (F107): what its marker walks the state's hash as, and
/// what "bit for bit" compares.
pub fn heli_bytes(heli: &crate::markers::Heli) -> Vec<u8> {
    let mut out = Vec::new();
    heli.put(&mut out);
    out
}

/// One quad in [`encode`]'s codec (F103a): what its marker walks the state's hash as, and what
/// "bit for bit" compares.
pub fn quad_ride_bytes(quad: &crate::quad::Ride) -> Vec<u8> {
    let mut out = Vec::new();
    quad.put(&mut out);
    out
}

/// One MX vs. ATV car in [`encode`]'s codec (F103a), as [`quad_ride_bytes`] a quad: every word of
/// it but its arc cosine table (a constant) and the calls its last step left ([`crate::atv_car::Ride::rest`],
/// which the next step clears before it runs).
pub fn mxvatv_car_bytes(car: &crate::atv_car::Ride) -> Vec<u8> {
    let mut out = Vec::new();
    car.put(&mut out);
    out
}

/// Which of MX vs. ATV's cars, as one byte in [`encode`]'s codec (F103a).
pub(crate) fn mxvatv_machine_bytes(machine: crate::car::MxvatvMachine) -> Vec<u8> {
    let mut out = Vec::new();
    machine.put(&mut out);
    out
}

fn encode_list<T: Wire>(slots: &[T]) -> Vec<u8> {
    let mut out = Vec::with_capacity(8 * 1024);
    out.extend_from_slice(&MAGIC);
    slots.len().put(&mut out);
    slots.iter().for_each(|s| s.put(&mut out));
    out
}

fn decode_list<T: Wire>(bytes: &[u8], five: bool) -> Result<Vec<T>, String> {
    let mut r = Reader { bytes, at: 0 };
    if r.bytes(4)? != MAGIC {
        return Err("not a ride state (or another build's)".into());
    }
    let slots: Vec<T> = if five { <[T; crate::markers::SLOTS]>::take(&mut r)?.into() } else { Wire::take(&mut r)? };
    if r.at != bytes.len() {
        return Err(format!("{} bytes left over after the slots", bytes.len() - r.at));
    }
    Ok(slots)
}

// The driven car (S249).
wire_enum!(crate::car::Kind { MonsterTruck, Buggy, Baja });
wire_enum!(crate::car::CarEvent { Thrown, Reset, Unwreck });
wire!(crate::car::Lane { kind, machine, struck });
wire!(crate::car::Machine { body, gravity, controls, drivetrain, wheels, last_cofg, human, steering_wheel, wrecked, wreck_lifted, touching, airborne_touch, stuck_time, launch, preload, latch, latched, grounded, was_grounded, ground_speed, velocity, ground_velocity, world_rates, alpha, side_slip, euler, matrix, forward, up, event, edge_scale });
wire!(crate::car::Controls { driven, square_steering, stick, lean, dpad, pad_word, gas, brake, clutch, hand_brake, steer_input, steer, rear_steer, front_brake, rear_brake, throttle, engaged_clutch, hand_brake_fade, yaw_rate_limit, rear_friction });
wire!(crate::car::Drivetrain { rpm_points, torque, redline, gear_ratios, final_gear_ratio, four_wheel, idle_throttle, engine_braking, transmission_loss, inv_inertia, min_rpm, pump_torque_scale, max_pump_torque, max_k, launch_boost, tcs, min_traction_slip, max_traction_slip, nox_on, nox_left, nox_burn_rate, nox_hp_boost, shift_points, high_load_rpm, shift_timer, shifting_up, shift_throttle_timer, reverse, gear, ratio, inv_ratio, wheel_rpm, converter_torque, multiplication, output_torque, cursor_index, cursor_frac, engine_torque, braking_torque, drive_torque, rpm, slip_rpm, sound_clock, pitch });
wire!(crate::car::Shift { low_load_rpm, low_load_up_shift_rpm, low_load_down_shift_rpm, high_load_rpm, high_load_up_shift_rpm, high_load_down_shift_rpm, shift_time, shift_up_duration, shift_up_throttle, shift_down_duration, shift_down_throttle });
wire!(crate::car::Wheel { s, mount, top_wheel_speed, probe_normal, car_normal, drop, lever, upper, lower, probes, solid, ground_point, ground_normal, point_velocity, body_velocity, local_velocity, frame, lone_front, sorted, terrain_held });
wire!(crate::car::TireState { surface, grounded, handoff, compression, last_compression, load, contact, angle, spin, torque, last_torque, slip_ratio, slip_angle, slip_tan, velocity, last_velocity, force, last_force, steer, side_ratio, camber, friction_scale, low_speed_grip, slipping, sliding, locked });
wire!(crate::car::Launch { timer, start, time, max_scale, max_scale_speed });
wire!(crate::car::PreloadState { ready, active, armed, time, timer, min_time, max_time, max_preload, force });

impl Wire for crate::kiowa::Collision {
    /// Less its ray probe, the machine's `m.col`: a constant of the disc [`decode`] puts back.
    fn put(&self, out: &mut Vec<u8>) {
        let crate::kiowa::Collision { collider, record, rays: _, nearby, mass } = self;
        collider.put(out);
        record.put(out);
        nearby.put(out);
        mass.put(out);
    }
    fn take(r: &mut Reader<'_>) -> Result<Self, String> {
        Ok(crate::kiowa::Collision {
            collider: Wire::take(r)?,
            record: Wire::take(r)?,
            rays: Arc::new(crate::flight_search::Rays::default()),
            nearby: Wire::take(r)?,
            mass: Wire::take(r)?,
        })
    }
}

// The parked helicopter's flight (S494a, [`crate::parked_heli::ParkedHeli`]).
wire!(crate::kiowa::Kiowa { controller, rotor, aero, pad, commands, control, rotor_state, aero_state, wrecked });
wire!(crate::kiowa::Controller { lateral_cyclic_gain, longitudinal_cyclic_gain, pedal_gain, max_altitude, hold_delay, collective_gain, climb_rate, descent_rate, altitude_hold_gain, integrator_gain, min_collective, max_pitch, max_roll, pitch_gain, roll_gain, speed_command_rate, min_speed_command, max_speed_command, speed_gain, min_feed_forward_speed, min_feed_forward_scale, max_feed_forward_speed, max_feed_forward_scale, min_rate, max_rate });
wire!(crate::kiowa::Rotor { max_lateral_cyclic, max_longitudinal_cyclic, max_collective, max_tail_pitch, lift_curve_slope, blade_chord, blades, radius, radius_squared, angular_rate, max_moment });
wire!(crate::kiowa::Aero { density, chord, span, area, cl_alpha, cd0, cy_beta, cl_beta, cl_p, cl_da, cm0, cm_alpha, cm_q, cm_de, cn_beta, cn_r, cn_dr, low_speed_drag, low_speed_aero, high_speed_aero });
wire!(crate::kiowa::Pad { climb, descend, lateral, longitudinal, pedal });
wire!(crate::kiowa::Commands { collective, lateral, longitudinal, pedal, filtered, altitude_fraction });
wire!(crate::kiowa::Loop { speed_command, last_longitudinal, hold_altitude, hold_timer, integral, filter });
wire!(crate::kiowa::Filter { value, time, step });
wire!(crate::kiowa::RotorState { collective_pitch, tail_pitch, tilt, thrust, force });
wire!(crate::kiowa::AeroState { fade, lift, drag, side, roll, pitch, yaw });
wire!(crate::kiowa::Ride { body, measure, crash, flown, gravity_scale, throw_scale, gravity, area, touchdown_sound, rotor_angle, rotor_hidden });
wire!(crate::kiowa::Measure { speed, alpha, beta, world_rates, velocity, forward, up, euler, matrix, was_touching });
wire!(crate::kiowa::Crash { reason, down, min_wreck_speed, wreck_time, clock });

// A seat's quad (MD172, [`crate::quad::Lane`]).
wire!(crate::quad::Lane { ride, segments, was_down, taken_at, wrecks });

impl Wire for crate::quad::Ride {
    /// Less its arc cosine table, a constant [`decode`] builds again.
    fn put(&self, out: &mut Vec<u8>) {
        let crate::quad::Ride { p, q, body, bike, rest, table: _, recorded, tailed, wrecked } = self;
        p.put(out);
        q.put(out);
        body.put(out);
        bike.put(out);
        rest.put(out);
        recorded.put(out);
        tailed.put(out);
        wrecked.put(out);
    }
    fn take(r: &mut Reader<'_>) -> Result<Self, String> {
        Ok(crate::quad::Ride {
            p: Wire::take(r)?,
            q: Wire::take(r)?,
            body: Wire::take(r)?,
            bike: Wire::take(r)?,
            rest: Wire::take(r)?,
            table: crate::air::AcosTable::build(),
            recorded: Wire::take(r)?,
            tailed: Wire::take(r)?,
            wrecked: Wire::take(r)?,
        })
    }
}
wire!(crate::quad::Params { max_pitch_command, pitch_gain, pitch_rate_gain, inv_wheelie_top_speed, max_stoppie_pitch_command, stoppie_pitch_gain, stoppie_yaw_rate_scale, stoppie_top_speed, steer_speed_1, steer_scale_1, steer_speed_2, steer_scale_2, full_lock, full_lock_angle, full_lock_time, max_donut_speed, donut_angle, donut_angle_back, front_spring, rear_spring });
wire!(crate::quad::Quad { on_ground, all_down, front_down, rear_down, balancing, contact_vel, brake, gas, gas_limited, euler, world_ang_vel, front_brake, rear_brake, clutch_in, lean, lean_fore_aft, pitch_integral, stoppie, push, push_target, push_gain, push_gate, gravity, wheels, active, control_off, speed_len, steer_command, full_lock_timer, stick_angle, deflection, attitude, local_vel, heading, up, was_airborne, airborne, hang_time, crossup, flipping, spinning, authority, authority_time, tipped, node_pos, node_pos_kept, node_local });
wire!(crate::quad::Wheel { steered, rear_pair, touching, normal, contact_vel, balancing, max_steer_angle, steer_command, donut, spring, inv_radius });
wire!(crate::quad::Bike { held, gas_cut, cut_time, joystick, stick, clutch, gate_cut, clutch_keys, ride, engine, air_keys, air, stick_hold, preload_cue, spin_applied, spin_active, touching, struck_class, buttons, right_y, up_y, stunt_id, rider_stunt, flip_clip, flip_stunt, gas_gyro_torque, gyro, wheels, more, ground, ground_of, cofg, spins, parts, contacts });
wire!(crate::atv_body::Body { enabled, linear_axes, inv_mass, damping, last_position, position, velocity, last_force, force, accel, correction_peak, correction, max_speed, max_accel, angular_axes, inv_inertia, ang_damping, last_quat, quat, moment, last_moment, rates, ang_accel, twist_peak, twist, max_rates, max_ang_accel });
wire!(crate::quad::Recorded { record, held, riding, wreck, rays, parts, kept });
wire!(crate::quad::Tailed { tail, vehicle, put_back, untamed });
wire!(crate::handling::untamed::PutBack { position, orientation, up, saved_position, saved_orientation, saved_up, respawn, driver_respawn, hold, saved_hold, has_ground, has_attachment });
wire!(crate::quad::Wrecked { reason, clock, max_time, class, category, spot, node, counting, edge, wrecks, small, limits, balance, wanted, blend, trick_wrecked, racing, crossup, rng, back, search });
wire!(crate::quad::Rays { active, active_too, record, wreck, riding });
wire!(crate::quad::WreckParts { body, trigger, wreck, segments });
wire!(crate::quad::Tail { vehicle_state, rider_held, stunt_speed, surfaces, wheel_surface, wheel_sunk, wheel_squeeze, on_hazard, request, request_was, pad, rumble_on, wheelie_clock, stoppie_clock, wheelie_stunt, stoppie_stunt, wheelie_time, stoppie_time, wheelie_dist, stoppie_dist, best_wheelie_time, best_stoppie_time, best_wheelie_dist, best_stoppie_dist, player, race, ride_time, top_speed, distance, word_falls, word_was, node_up, node_forward, second_on, second_countdown, clock, post, untamed });
wire!(crate::quad::PutBack { flags, hung, respawn, player_respawn, settle, request });
wire!(crate::quad::Limits { front, back, side, racing_down, freestyle_down, ground_pitch_down, ground_pitch_up, airborne_pitch_down, airborne_pitch_up, airborne_roll, no_hander, no_hander_max_roll, joust_height, crossup, crossup_time });
wire!(crate::quad::BackSearch; cache);
wire!(crate::handling::step::GasCut { latched, timer });
wire!(crate::handling::Gyro { brake, gas });
wire!(crate::quad::Made { made, flags, hung, on_node });
wire!(crate::quad::WreckBody { riding, frame, sweep, trigger, wreck, wreck_category, wreck_owned, wreck_record, trigger_owned, riding_kept });
wire!(crate::air::Params { airborne_control_moment, airborne_damping, airborne_control_force, brake_gyro_torque, unroll_gain, unroll_torque, unyaw_gain, unyaw_torque, control_authority_time, preload_time, max_preload, min_preload_time, max_preload_time, min_dpad_preload_time, max_dpad_preload_time, min_backflip_time, max_backflip_time, min_backflip_torque, max_backflip_torque, backflip_torque_rate_increase, backflip_torque_rate_decrease, front_wreck_speed_limit, back_wreck_speed_limit, side_wreck_speed_limit, racing_down_wreck_speed_limit, freestyle_down_wreck_speed_limit, ground_pitch_down_wreck_angle, ground_pitch_up_wreck_angle, airborne_pitch_down_wreck_angle, airborne_pitch_up_wreck_angle, airborne_roll_wreck_angle, no_hander_wreck_speed_limit, no_hander_max_roll_angle, joust_wreck_height, crossup_wreck, crossup_wreck_time, rotation_speed });
wire!(crate::atv_contact::Held { record, entries, movers, mass, body } skip { bikes, bodies });
wire!(crate::atv_moto::Parts { drive, driven, cofg_off, last_position, body_on, flags, record, spin, scene, bounds, spatial, collidables, rear_node });
wire!(crate::atv_wheel::More { record, kept, chassis_velocity_local, ground_known, ground_velocity, ground_point_velocity, steer_axis });
wire!(crate::atv_wheel::Spin { brake, parametric, donut, inv_inertia, tire_inertia, arm, no_moment, rear_pair, other_load_scale, slip, angle, spin, torque, cleared, side_per_load, surfaces, inv_radius, local_velocity, local_force, frame });
wire!(crate::phy::Joystick { x_axis_rate_limit, y_axis_rate_limit, x_dpad_rate_limit, y_dpad_rate_limit, gas_rate_limit, brake_rate_limit, clutch_in_rate_limit, clutch_out_rate_limit });
wire!(crate::quad::Player { flags, step, word, speed, countdown, listeners });
wire!(crate::quad::Race { clock, watchers });
wire!(crate::quad::Surface { hazard, time });
wire!(crate::r#move::Params { cofg, balance_cofg, cofg_travel_forward, cofg_travel_back, brake_cofg_travel_forward, clutch_cofg_travel_back, steer_speed_1, steer_scale_1, steer_speed_2, steer_scale_2, max_donut_speed, donut_angle, donut_angle_back, front_spring_when_stopped, front_spring, rear_spring_when_stopped, rear_spring, clutch_torque_scale_time, max_clutch_torque_scale_speed, max_clutch_torque_scale, up_shift_rpm, down_shift_rpm, reverse_speed, reverse_gain, drag, gravity, donut_roll_angle_scale, max_roll_command, max_roll_speed, roll_gain, min_stand_upright_speed, max_stand_upright_speed, roll_control_gain, roll_control_rate_gain, roll_control_max_cg, max_roll_rate_disturbance, max_pitch_command, pitch_gain, pitch_rate_gain, inv_wheelie_top_speed, max_stoppie_pitch_command, stoppie_pitch_gain, stoppie_yaw_rate_scale, stoppie_top_speed, balance_inertia_rate, min_balance_inertia, max_balance_inertia, input_inertia, max_balance_point, balance_noise_amplitude, balance_noise_time_scale });
wire!(crate::handling::record::Record { heightfield, world_rays, rays, sweep, touching, touching_other, on_ground, on_object, damp, rest_linear, rest_angular, offset, lead, push_out, facing, swept_from, swept_to, body, terrain, contacts, capacity, nearby, mask, part, probe, struck });
wire!(crate::handling::tail::Vehicle { state, kind, rumbler, speed, slow_below, speed_len, side, ahead, body_position, body_velocity, wheels, held, put_back_due, put_back_was, free, stuck, stuck_time, last_free, on_ground, airborne, hang_time, wreck_reason, wheelie_clock, stoppie_clock, wheelie, stoppie, wheelie_distance, stoppie_distance, best_wheelie, best_stoppie, best_wheelie_distance, best_stoppie_distance, wheelie_trick, stoppie_trick, run, player, run_flags, run_step, run_top_speed, run_landed, run_left, player_left, run_time, top_speed, distance, landings, landed, lap, lap_left, clock, id, countdown, fade, fade_object, frame_word, ride_clock, down, up, cleared });
wire!(crate::handling::FlipClip; clip);
wire!(crate::atv_wheel::Chassis { cofg, velocity, spin, node });
wire!(crate::atv_wheel::Mover { node, origin, velocity, spin });

impl Wire for crate::atv_wheel::Ground {
    fn put(&self, out: &mut Vec<u8>) {
        use crate::atv_wheel::Ground;
        match self {
            Ground::Still => 0u8.put(out),
            Ground::Object { cofg, cofg_world, on } => {
                1u8.put(out);
                cofg.put(out);
                cofg_world.put(out);
                on.put(out);
            }
            Ground::Mover(m) => {
                2u8.put(out);
                m.put(out);
            }
        }
    }
    fn take(r: &mut Reader<'_>) -> Result<Self, String> {
        use crate::atv_wheel::Ground;
        Ok(match u8::take(r)? {
            0 => Ground::Still,
            1 => Ground::Object { cofg: Wire::take(r)?, cofg_world: Wire::take(r)?, on: Wire::take(r)? },
            2 => Ground::Mover(Wire::take(r)?),
            i => return Err(format!("a quad wheel's ground has no variant {i}")),
        })
    }
}

impl Wire for crate::atv_wheel::Holder {
    fn put(&self, out: &mut Vec<u8>) {
        use crate::atv_wheel::Holder;
        match self {
            Holder::Body(b) => {
                0u8.put(out);
                b.put(out);
            }
            Holder::Chassis(c) => {
                1u8.put(out);
                c.put(out);
            }
        }
    }
    fn take(r: &mut Reader<'_>) -> Result<Self, String> {
        use crate::atv_wheel::Holder;
        Ok(match u8::take(r)? {
            0 => Holder::Body(Wire::take(r)?),
            1 => Holder::Chassis(Wire::take(r)?),
            i => return Err(format!("a quad wheel's holder has no variant {i}")),
        })
    }
}

// MX vs. ATV's car (F103a, [`crate::atv_car::Ride`]), for its session markers.
impl Wire for crate::atv_car::Ride {
    /// Less its arc cosine table, a constant [`Wire::take`] builds again, and the calls its last step
    /// left, which the next step clears before it runs: read back, it has none.
    fn put(&self, out: &mut Vec<u8>) {
        let crate::atv_car::Ride { keys, state, input_keys, input, car, body, vehicle, update, updated, table: _, noise, back, cache, spot, recorded, rest: _ } = self;
        keys.put(out);
        state.put(out);
        input_keys.put(out);
        input.put(out);
        car.put(out);
        body.put(out);
        vehicle.put(out);
        update.put(out);
        updated.put(out);
        noise.put(out);
        back.put(out);
        cache.put(out);
        spot.put(out);
        recorded.put(out);
    }
    fn take(r: &mut Reader<'_>) -> Result<Self, String> {
        Ok(crate::atv_car::Ride {
            keys: Wire::take(r)?,
            state: Wire::take(r)?,
            input_keys: Wire::take(r)?,
            input: Wire::take(r)?,
            car: Wire::take(r)?,
            body: Wire::take(r)?,
            vehicle: Wire::take(r)?,
            update: Wire::take(r)?,
            updated: Wire::take(r)?,
            table: crate::air::AcosTable::build(),
            noise: Wire::take(r)?,
            back: Wire::take(r)?,
            cache: Wire::take(r)?,
            spot: Wire::take(r)?,
            recorded: Wire::take(r)?,
            rest: Vec::new(),
        })
    }
}
wire_enum!(crate::car::MxvatvMachine { Buggy, MonsterTruck, Baja, GolfCart, Sandrail });
wire!(crate::atv_car::Keys { square_steering, brake_rate_limit, gas_rate_limit, x_dpad_rate_limit_on, x_dpad_rate_limit_off, x_axis_rate_limit, steer, wheel_steer, dpad_steer, rear_steer, yaw_rate_limit, hand_brake_yaw_rate_limit, hand_brake_friction_scale, hand_brake_brake_scale, hand_brake_fade_time, cofg, cofg_ai, cofg_travel_forward, cofg_travel_back, preload_time, min_preload_time, max_preload_time, max_preload, clutch_torque_scale_time, max_clutch_torque_scale, max_clutch_torque_scale_speed, aero_surface_area, airborne_damping, unroll_gain, unroll_torque, unyaw_gain, unyaw_torque, airborne_control_moment, brake_gyro_torque, wings, tires, engine, untamed });
wire!(crate::atv_car::Wing { lift_slope, angle_of_attack, basic_drag, induced_drag, position });
wire_enum!(crate::atv_car::Lever { Brake, BrakeForce, Steer, RearSteer });
wire!(crate::atv_car::TireKeys { brake, steer, max_compression, max_compression_rate, max_decompression_rate, spring, bounce_damping, rebound_damping, inv_inertia, max_steer_angle, top_wheel_speed, max_tire_angle_rate, abs, min_braking_slip, max_braking_slip, friction_scale, camber_roll_ratio, surfaces });
wire!(crate::car::Surface { c1, c2, c3, c4, a0, a1, inv_a2, a3, inv_a4, moment_scale, cornering_stiffness, max_normal_load, friction_peak, friction_end_point, max_braking_torque, wheel_friction });
wire!(crate::atv_car::EngineKeys { drive, drive_more, rpm, torque, redline, gear_ratios, final_gear_ratio, idle_throttle, engine_braking, transmission_loss, inv_inertia, min_rpm, pump_torque_scale, max_pump_torque, max_k, tcs, min_traction_slip, max_traction_slip, nox_burn_rate, nox_hp_boost, shift, sound });
wire!(crate::atv_car::State { human, driven, wheel, dpad, start_penalty, lean, stick, pad_word, clutch, gas_pedal, gas, vehicle_brake, brake, brake_force, hand_brake, steer_input, steer, rear_steer, engaged_clutch, hand_brake_fade, rear_friction, held, reverse_enabled, throttle_enabled, reversing, gravity, touching, preload, launch_timer, launch_start, launch_boost, tires, engine });
wire!(crate::atv_car::PreloadState { ready, active, armed, timer, force, cued });
wire!(crate::atv_car::TireState { compression, last_compression, contact, point_velocity, body_velocity, angle, spin, low_speed_grip, slipping, sliding, locked, torque, last_torque, slip_ratio, slip_angle, slip_tan, velocity, last_velocity, force, last_force, steer, frame, side_ratio, camber });
wire!(crate::atv_car::EngineState { nox_on, nox_left, shift_timer, shifting_up, shift_throttle_timer, gear, ratio, inv_ratio, wheel_rpm, converter_torque, multiplication, output_torque, cursor_index, cursor_frac, engine_torque, braking_torque, drive_torque, rpm, slip_rpm, sound_clock, pitch });
wire!(crate::atv_car::InputKeys { max_analog_throttle, digital_throttle_speed, digital_side_slip_angle });
wire!(crate::atv_car::Input { stick, lean, pad_word, gas_pedal, vehicle_brake, hand_brake, clutch, dpad, gassed });
wire!(crate::atv_car::Car { state, yaw_rate_limit, was_grounded, grounded, one_side, landing_sound, speed, velocity, world_rates, ground_velocity, alpha, side_slip, euler, matrix, forward, up, cofg, ground_normal, tipped, latch, latched, latch_count, node_pos, tires, sort_rays, sort, noise, stood_on });
wire!(crate::atv_car::Tire { solid, sorted, stands_on, grounded, lone_front, handed, handed_load, handed_on, load, local_velocity, mount, radius, on_ground, probe_normal, car_normal, drop, lever, upper, lower, probes, ground_point, ground_normal, held, surface, hit, query });
wire!(crate::atv_car::SortAnswer { found, count, hits });
wire!(crate::atv_car::SortHit { from, point, normal, object, mover, mover_kind, record });
wire!(crate::atv_car::Vehicle { wrecks_on, bounded, clock, max_wreck_time, counting, tipped_wreck, kind, wreck_damping, wreck_inertia, inertia, body_inertia, rumble, look, touching, record, gravity, drag, flags, scene, subtree, bounds, out_of_bounds, area, rng, spatial, collidables, reset_flags, flag_word, owned, held, below, untamed, back });
wire!(crate::atv_car::Back { spot, at, run_spot, run, terrain, ghost, ghost_time, trail, parts, staged_position, staged_velocity, staged_spin, staged_quat });
wire!(crate::atv_car::Below { child, sibling, flags });
wire!(crate::atv_car::Update { still_camera, vehicle_state, surfaces, tire_surface, on_hazard, untamed });
wire!(crate::atv_car::Updated { ghost, ghost_length, probe, inside, vehicle, carried, collision_word, listed, collision_flags });
wire!(crate::atv_car::Recorded { record, riding });

impl Wire for crate::atv_car::Under {
    fn put(&self, out: &mut Vec<u8>) {
        use crate::atv_car::Under;
        match self {
            Under::Still => 0u8.put(out),
            Under::Object { cofg, on } => {
                1u8.put(out);
                cofg.put(out);
                on.put(out);
            }
            Under::Mover { node, origin, spin, velocity } => {
                2u8.put(out);
                node.put(out);
                origin.put(out);
                spin.put(out);
                velocity.put(out);
            }
        }
    }
    fn take(r: &mut Reader<'_>) -> Result<Self, String> {
        use crate::atv_car::Under;
        Ok(match u8::take(r)? {
            0 => Under::Still,
            1 => Under::Object { cofg: Wire::take(r)?, on: Wire::take(r)? },
            2 => Under::Mover { node: Wire::take(r)?, origin: Wire::take(r)?, spin: Wire::take(r)?, velocity: Wire::take(r)? },
            i => return Err(format!("an MX vs. ATV car's ground has no variant {i}")),
        })
    }
}

impl Wire for crate::atv_car::Holder {
    fn put(&self, out: &mut Vec<u8>) {
        use crate::atv_car::Holder;
        match self {
            Holder::Body { position, velocity, quat, rates } => {
                0u8.put(out);
                position.put(out);
                velocity.put(out);
                quat.put(out);
                rates.put(out);
            }
            Holder::Chassis { cofg, velocity, rates, node } => {
                1u8.put(out);
                cofg.put(out);
                velocity.put(out);
                rates.put(out);
                node.put(out);
            }
        }
    }
    fn take(r: &mut Reader<'_>) -> Result<Self, String> {
        use crate::atv_car::Holder;
        Ok(match u8::take(r)? {
            0 => Holder::Body { position: Wire::take(r)?, velocity: Wire::take(r)?, quat: Wire::take(r)?, rates: Wire::take(r)? },
            1 => Holder::Chassis { cofg: Wire::take(r)?, velocity: Wire::take(r)?, rates: Wire::take(r)?, node: Wire::take(r)? },
            i => return Err(format!("an MX vs. ATV car's holder has no variant {i}")),
        })
    }
}
wire!(crate::quad::Col { handle, objects, categories });
wire!(crate::atv_moto::Collidables { sync, riding, frame, active, states });
wire!(crate::quad::TireSurface { drive, side, drag });
wire!(crate::atv_contact::Entry { contact, relative });
wire!(crate::atv_contact::Record { collider, impulse_mask });
wire!(crate::atv_moto::Bounds { floor, area });
wire!(crate::atv_moto::Drive { spin, torque, from_torque, forward });
wire!(crate::atv_moto::Scene { nodes, untamed });
wire!(crate::atv_moto::Spin { armed, min_time, max_time, grace, min_pitch, max_pitch, min_yaw, max_yaw, rate, moment, heading, dir, flick, stunt_right, stunt_left, clip });
wire!(crate::atv_wheel::Body { position, velocity, force, moment, correction, orientation, cofg, spin });
wire!(crate::contact::Mover { spin, velocity, node, origin });
wire!(crate::handling::record::Contact { kind, from, to, normal, point, surface, other, mover });
wire!(crate::handling::tail::Wheel { ray_hit, touching, rough, surface_holds, stuck_limit });
wire!(crate::air::RotationSpeed; speed);
wire!(crate::atv_moto::Node { local, world, parent, child, sibling, flags, spatial, centre, half, more, reach, own_centre, own_half, radius, list, listed });
wire!(crate::atv_sync::Collidable { kind, frame, centre, reach, spatial });
wire!(crate::quad::List { mode, list });
wire_enum!(crate::quad::Part { Riding, Frame, Sweep, Trigger, Wreck }); 

impl Wire for crate::atv_sync::Kind {
    fn put(&self, out: &mut Vec<u8>) {
        use crate::atv_sync::Kind;
        match self {
            Kind::Rays { tree, bound } => {
                0u8.put(out);
                tree.put(out);
                bound.put(out);
            }
            Kind::Mesh { local, centre, half, stood, before } => {
                1u8.put(out);
                local.put(out);
                centre.put(out);
                half.put(out);
                stood.put(out);
                before.put(out);
            }
        }
    }
    fn take(r: &mut Reader<'_>) -> Result<Self, String> {
        use crate::atv_sync::Kind;
        Ok(match u8::take(r)? {
            0 => Kind::Rays { tree: Wire::take(r)?, bound: Wire::take(r)? },
            1 => Kind::Mesh { local: Wire::take(r)?, centre: Wire::take(r)?, half: Wire::take(r)?, stood: Wire::take(r)?, before: Wire::take(r)? },
            i => return Err(format!("a quad collidable has no kind {i}")),
        })
    }
}
impl Wire for crate::quad::Call {
    /// As the variant's place in the list, then what it carries.
    fn put(&self, out: &mut Vec<u8>) {
        use crate::quad::Call;
        match self {
            Call::InputLimiter(a) => {
                0u8.put(out);
                a.put(out);
            }
            Call::AutoShift { dt, inv_radius } => {
                1u8.put(out);
                dt.put(out);
                inv_radius.put(out);
            }
            Call::Clutch(a) => {
                2u8.put(out);
                a.put(out);
            }
            Call::HeadTail => 3u8.put(out),
            Call::Gravity => 4u8.put(out),
            Call::Preload(a) => {
                5u8.put(out);
                a.put(out);
            }
            Call::Backflip(a) => {
                6u8.put(out);
                a.put(out);
            }
            Call::SpinAir(a) => {
                7u8.put(out);
                a.put(out);
            }
            Call::EngineUpdate(a) => {
                8u8.put(out);
                a.put(out);
            }
            Call::AirDrag(a) => {
                9u8.put(out);
                a.put(out);
            }
            Call::AirborneControl(a) => {
                10u8.put(out);
                a.put(out);
            }
            Call::WheelClear(a) => {
                11u8.put(out);
                a.put(out);
            }
            Call::Contacts => 12u8.put(out),
            Call::Suspension(a, b) => {
                13u8.put(out);
                a.put(out);
                b.put(out);
            }
            Call::TireForces(a, b) => {
                14u8.put(out);
                a.put(out);
                b.put(out);
            }
            Call::WheelIntegrate(a, b) => {
                15u8.put(out);
                a.put(out);
                b.put(out);
            }
            Call::RevLimit => 16u8.put(out),
            Call::PeakRates => 17u8.put(out),
            Call::VehiclePost(a) => {
                18u8.put(out);
                a.put(out);
            }
            Call::NodePosition => 19u8.put(out),
            Call::BikeVehicleUpdate(a) => {
                20u8.put(out);
                a.put(out);
            }
            Call::HazardSurface { dt, time, sunk } => {
                21u8.put(out);
                dt.put(out);
                time.put(out);
                sunk.put(out);
            }
            Call::UntamedHazardSurface { dt, time, sunk, grounded } => {
                22u8.put(out);
                dt.put(out);
                time.put(out);
                sunk.put(out);
                grounded.put(out);
            }
            Call::Rumble { soft, strength } => {
                23u8.put(out);
                soft.put(out);
                strength.put(out);
            }
            Call::StartStunt(a) => {
                24u8.put(out);
                a.put(out);
            }
            Call::EndStunt => 25u8.put(out),
            Call::CountdownOut => 26u8.put(out),
            Call::CountdownListener(a) => {
                27u8.put(out);
                a.put(out);
            }
            Call::CountdownWatcher(a) => {
                28u8.put(out);
                a.put(out);
            }
            Call::Post(a) => {
                29u8.put(out);
                a.put(out);
            }
            Call::WheelReset(a) => {
                30u8.put(out);
                a.put(out);
            }
            Call::Detach => 31u8.put(out),
            Call::VehiclePutBack { place, keep, flags } => {
                32u8.put(out);
                place.put(out);
                keep.put(out);
                flags.put(out);
            }
            Call::Reattach => 33u8.put(out),
            Call::ReadFrame(a) => {
                34u8.put(out);
                a.put(out);
            }
            Call::SetFrame { hung, frame } => {
                35u8.put(out);
                hung.put(out);
                frame.put(out);
            }
            Call::NetPack => 36u8.put(out),
            Call::ActorMoved => 37u8.put(out),
            Call::NodeOrientation => 38u8.put(out),
            Call::NodeLocal => 39u8.put(out),
            Call::NetPost(a) => {
                40u8.put(out);
                a.put(out);
            }
            Call::PreloadCue => 41u8.put(out),
            Call::Wreck(a) => {
                42u8.put(out);
                a.put(out);
            }
            Call::SurfaceDrag(a, b) => {
                43u8.put(out);
                a.put(out);
                b.put(out);
            }
            Call::SpinIntegrate(a, b) => {
                44u8.put(out);
                a.put(out);
                b.put(out);
            }
            Call::GravityRecord => 45u8.put(out),
            Call::BodyReset => 46u8.put(out),
            Call::Respawn => 47u8.put(out),
            Call::SpatialUpdate => 48u8.put(out),
            Call::NodeBounds => 49u8.put(out),
            Call::CollisionSync => 50u8.put(out),
            Call::NodeRebound => 51u8.put(out),
            Call::SpatialMove { node, centre, half, reach } => {
                52u8.put(out);
                node.put(out);
                centre.put(out);
                half.put(out);
                reach.put(out);
            }
            Call::PartSync(a) => {
                53u8.put(out);
                a.put(out);
            }
            Call::Gather(a) => {
                54u8.put(out);
                a.put(out);
            }
            Call::PartMove { part, centre, half, reach } => {
                55u8.put(out);
                part.put(out);
                centre.put(out);
                half.put(out);
                reach.put(out);
            }
            Call::PartMade(a) => {
                56u8.put(out);
                a.put(out);
            }
            Call::PartFlags(a, b) => {
                57u8.put(out);
                a.put(out);
                b.put(out);
            }
            Call::PartHung(a) => {
                58u8.put(out);
                a.put(out);
            }
            Call::PartLoad(a) => {
                59u8.put(out);
                a.put(out);
            }
            Call::PartReady(a) => {
                60u8.put(out);
                a.put(out);
            }
            Call::PartHide(a) => {
                61u8.put(out);
                a.put(out);
            }
            Call::PartShow(a) => {
                62u8.put(out);
                a.put(out);
            }
            Call::PartOffWorld(a) => {
                63u8.put(out);
                a.put(out);
            }
            Call::PartInWorld(a) => {
                64u8.put(out);
                a.put(out);
            }
            Call::LevelSetup => 65u8.put(out),
            Call::NetInterpolate { older, newer, t } => {
                66u8.put(out);
                older.put(out);
                newer.put(out);
                t.put(out);
            }
            Call::NetUnpack(a) => {
                67u8.put(out);
                a.put(out);
            }
            Call::NetPutBack => 68u8.put(out),
            Call::AnimStop => 69u8.put(out),
            Call::PlayClip { clip, weight, fade } => {
                70u8.put(out);
                clip.put(out);
                weight.put(out);
                fade.put(out);
            }
            Call::BlendClips { clips, weight, mix, fade } => {
                71u8.put(out);
                clips.put(out);
                weight.put(out);
                mix.put(out);
                fade.put(out);
            }
            Call::PoseNodes => 72u8.put(out),
            Call::AttachmentMoved => 73u8.put(out),
        }
    }
    fn take(r: &mut Reader<'_>) -> Result<Self, String> {
        use crate::quad::Call;
        Ok(match u8::take(r)? {
            0 => Call::InputLimiter(Wire::take(r)?),
            1 => Call::AutoShift { dt: Wire::take(r)?, inv_radius: Wire::take(r)? },
            2 => Call::Clutch(Wire::take(r)?),
            3 => Call::HeadTail,
            4 => Call::Gravity,
            5 => Call::Preload(Wire::take(r)?),
            6 => Call::Backflip(Wire::take(r)?),
            7 => Call::SpinAir(Wire::take(r)?),
            8 => Call::EngineUpdate(Wire::take(r)?),
            9 => Call::AirDrag(Wire::take(r)?),
            10 => Call::AirborneControl(Wire::take(r)?),
            11 => Call::WheelClear(Wire::take(r)?),
            12 => Call::Contacts,
            13 => Call::Suspension(Wire::take(r)?, Wire::take(r)?),
            14 => Call::TireForces(Wire::take(r)?, Wire::take(r)?),
            15 => Call::WheelIntegrate(Wire::take(r)?, Wire::take(r)?),
            16 => Call::RevLimit,
            17 => Call::PeakRates,
            18 => Call::VehiclePost(Wire::take(r)?),
            19 => Call::NodePosition,
            20 => Call::BikeVehicleUpdate(Wire::take(r)?),
            21 => Call::HazardSurface { dt: Wire::take(r)?, time: Wire::take(r)?, sunk: Wire::take(r)? },
            22 => Call::UntamedHazardSurface { dt: Wire::take(r)?, time: Wire::take(r)?, sunk: Wire::take(r)?, grounded: Wire::take(r)? },
            23 => Call::Rumble { soft: Wire::take(r)?, strength: Wire::take(r)? },
            24 => Call::StartStunt(Wire::take(r)?),
            25 => Call::EndStunt,
            26 => Call::CountdownOut,
            27 => Call::CountdownListener(Wire::take(r)?),
            28 => Call::CountdownWatcher(Wire::take(r)?),
            29 => Call::Post(Wire::take(r)?),
            30 => Call::WheelReset(Wire::take(r)?),
            31 => Call::Detach,
            32 => Call::VehiclePutBack { place: Wire::take(r)?, keep: Wire::take(r)?, flags: Wire::take(r)? },
            33 => Call::Reattach,
            34 => Call::ReadFrame(Wire::take(r)?),
            35 => Call::SetFrame { hung: Wire::take(r)?, frame: Wire::take(r)? },
            36 => Call::NetPack,
            37 => Call::ActorMoved,
            38 => Call::NodeOrientation,
            39 => Call::NodeLocal,
            40 => Call::NetPost(Wire::take(r)?),
            41 => Call::PreloadCue,
            42 => Call::Wreck(Wire::take(r)?),
            43 => Call::SurfaceDrag(Wire::take(r)?, Wire::take(r)?),
            44 => Call::SpinIntegrate(Wire::take(r)?, Wire::take(r)?),
            45 => Call::GravityRecord,
            46 => Call::BodyReset,
            47 => Call::Respawn,
            48 => Call::SpatialUpdate,
            49 => Call::NodeBounds,
            50 => Call::CollisionSync,
            51 => Call::NodeRebound,
            52 => Call::SpatialMove { node: Wire::take(r)?, centre: Wire::take(r)?, half: Wire::take(r)?, reach: Wire::take(r)? },
            53 => Call::PartSync(Wire::take(r)?),
            54 => Call::Gather(Wire::take(r)?),
            55 => Call::PartMove { part: Wire::take(r)?, centre: Wire::take(r)?, half: Wire::take(r)?, reach: Wire::take(r)? },
            56 => Call::PartMade(Wire::take(r)?),
            57 => Call::PartFlags(Wire::take(r)?, Wire::take(r)?),
            58 => Call::PartHung(Wire::take(r)?),
            59 => Call::PartLoad(Wire::take(r)?),
            60 => Call::PartReady(Wire::take(r)?),
            61 => Call::PartHide(Wire::take(r)?),
            62 => Call::PartShow(Wire::take(r)?),
            63 => Call::PartOffWorld(Wire::take(r)?),
            64 => Call::PartInWorld(Wire::take(r)?),
            65 => Call::LevelSetup,
            66 => Call::NetInterpolate { older: Wire::take(r)?, newer: Wire::take(r)?, t: Wire::take(r)? },
            67 => Call::NetUnpack(Wire::take(r)?),
            68 => Call::NetPutBack,
            69 => Call::AnimStop,
            70 => Call::PlayClip { clip: Wire::take(r)?, weight: Wire::take(r)?, fade: Wire::take(r)? },
            71 => Call::BlendClips { clips: Wire::take(r)?, weight: Wire::take(r)?, mix: Wire::take(r)?, fade: Wire::take(r)? },
            72 => Call::PoseNodes,
            73 => Call::AttachmentMoved,
            i => return Err(format!("the quad's step log has no call {i}")),
        })
    }
}

// The Sim's AI riders (S327): each pilot's brain, character and card words, the seeker world they
// learn into, the cards they read each other off and the track's AI path net, every word a think
// writes; the controllers' tables and the race track's edge net are worked out here, kept local.
wire!(crate::ai::Pilot { racer, character, wander, levers, recovery, card, seat, ignore });
wire!(crate::ai::Racer { brain, senses, moves, seeker, reach, min_speed, assist_x, assist_z, controls, bar_rest, tuning, avoid, vehicle, plan, habits, filter, weights, listening, listeners, follower, driver });
wire!(crate::ai::Brain { kind, mode, flags, speed, forward_y, stuck, climb, steer, pitch, throttle, brake });
wire!(crate::ai::Climb { hold, steep, timer, speed });
wire!(crate::ai::Senses { last_position, frame, velocity, acceleration, spin, speed, ground_normal, ground, flags, bumps });
wire!(crate::ai::seek::Seeker { flags, flags2, set, target, last_target, jump, index, state, tries, tolerance, learnt, aim_step, speed_step, learn_step, last_miss, miss, lead, distance, follow, aim, heading, speed });
wire!(crate::ai::seek::Reach { base, max, gain });
wire!(crate::ai::Controls { steer, pitch, throttle, brake, heading, aim, roll, flat_forward, target_speed });
wire!(crate::ai::Tuning { steering_gain, oversteer_gain, aim_gain, pitch_distance, pitch_gain, pitch_filter, landing_pitch, slow_tolerance, fast_tolerance, cruise_base, cruise_gain, brake_gain, steer_scale, pitch_scale });
wire!(crate::ai::AvoidTuning { near_range, far_range, far_radius, far_response, far_approach_limit, far_min_braking_speed, far_braking_response, near_separation, near_response, near_braking_response, passing_speed, near_min_braking_speed, front_window, rear_window, drift_match, far_heading_cos, edge_look_ahead, edge_push, feelers, feeler_height, feeler_length });
wire!(crate::ai::VehicleTuning { probe_ahead, drop_run, climb_limit, climb_speed, drop_limit, turn_limit });
wire!(crate::ai::TrickPlan { cooldown, since, chance, estimate, slot, air });
wire!(crate::ai::Habits { mode, node, start_state, start_preload, flags, moves, speed, steer, pitch, throttle, brake, position, forward, ground, low_air, direction, preload_base, preload_per_speed, preload, pull_back_amount, lag_hang_time, lag_chance, lag_time, lag, horse_power, brilliant_chance, brilliant_min, brilliant_random, brilliant, brilliant_roll, gate_delay, gate_clock, gate_wait, wheelie_max, wheelie, wheelie_lean, cross_up_side, cross_up_time, cross_up, cross_up_chance, cross_up_min, cross_up_max, cross_up_height, low_air_bar, power_scale, preload_force, preload_firing, preload_clock, preload_clock_start, max_preload, clutch, forward_speed, air_time, racing, lag_clock, keeper_state });
wire!(crate::ai::HabitNode { flags, speed, gain });
wire!(crate::ai::SteerFilter { rate, jitter, gain, out });
wire!(crate::ai::Weights { heading, aim });
wire!(crate::ai::Listener { state, wants });
wire!(crate::ai::follow::Follower { flags, state, position, forward, own_speed, spot, draws, aim, heading, speed, angles, drift, kick, kick_time, kick_decay, kick_clock, drift_target, drift_low, drift_high, drift_rate, drift_max, drift_clock, period_low, period_high, period, reach, cruise, look, look_cone });
wire!(crate::ai::DriverWords { gate_gain, goal_word, goal_speed, last_speed });
wire!(crate::ai::Character { tuning, avoid, alod, steering_jitter_filter, steering_rate_filter, min_random_offset, max_random_offset, max_drift_size, max_drift_rate, no_track_look_ahead, no_track_min_turn, min_look_ahead, max_look_ahead, roll_gain, roll_distance, min_stunt_interval, stunt_probability, profile });
wire!(crate::ai::Alod { window, lower_limit, upper_limit, speed, lead_window });
wire!(crate::ai::Profile { alod_window, alod_lower_limit, alod_upper_limit, alod_speed, alod_lead_window, look_ahead_gain, near_response, preload_success, pull_back_speed, pull_back_amount, landing_lag_hang_time, landing_lag, landing_lag_time, horse_power, turn_rate_tweak, velocity_tweak, brilliant_moment, brilliant_min_duration, brilliant_random_duration, preload_per_speed, g_load_wreck, start_gate_delay, clutch_start_probability, wheelie_start_probability, wheelie_start_min, wheelie_start_max, wheelie_pull_back_clutch, wheelie_pull_back, crossup_probability, crossup_min_duration, crossup_max_duration, crossup_min_height });
wire!(crate::ai::Pair { min, max });
wire!(crate::ai::Triple { min, max, overdrive });
wire!(crate::ai::Spread { min, max, overdrive, value });
wire!(crate::ai::Wander { draws, drift, kick, kick_time, kick_decay, kick_clock, drift_target, drift_clock, period_low, period_high, period, cruise });
wire!(crate::ai::Levers { steer, lean, gas, brake, reverse });
wire!(crate::ai::Recovery { back_up, swerve, swerve_bar });
wire!(crate::ai::Card { flags, settle, bike_word, progress });
wire!(crate::ai::Seat { speed_scale, slow_radius, slow_speed, player, air_cone, look_ahead, bump_chance, race_phase, path_net, live });
wire!(crate::ai::Other { active, marked, position, velocity, heading, speed, progress });
wire!(crate::ai::seek::World { sets, targets, jumps, sequence, groups });
wire!(crate::ai::seek::Set { picks, course, owner });
wire!(crate::ai::seek::Course { targets, chance });
wire!(crate::ai::seek::Owner { kind, player, position, hit_freeride });
wire!(crate::ai::seek::Target { jump, done });
wire!(crate::ai::seek::Jump { take_off, landing, setup });
wire!(crate::ai::seek::Leg { velocity, aim, point, facing, learnt, spot });
wire!(crate::ai::seek::Group { targets, point, active, open });

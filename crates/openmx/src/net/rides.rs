//! The ride online: one [`Sim`] a seat, stepped in seat order over one world.
//!
//! A seat is a whole [`Sim`] of its own — its own input manager, bike and rider. The bikes push each
//! other apart (S78, [`rider_contact::among`]): every seat's contacts are found from the tick's start
//! and each seat's step resolves its own, pushing the others' chassis, and meets the others as rivals,
//! whose head-on joust wrecks as S54's one Sim of N riders does (S224); a seat's plane has the
//! others' bikes in its world (S225). Split screen steps its seats the same (N22). Each reads its seat's pad as pad 0, the shape every one-player capture of
//! the original has. In bytes (a resync, a restart) each seat is [`game_sim::snapshot`]'s codec.
//!
//! The frame length is the tick's own: every machine must hand every tick the same `dt`, and a wall
//! clock is a different number on each. It is [`tick_dt`], what the engine hands the simulation on
//! the offline ride's schedule (P52, `pace.rs`): one tick per 30 Hz frame of a PS2 holding 30 fps,
//! the clock a steady PS2 reads, a world load before the first. So an online ride is the ride the
//! same pads ride offline, tick for tick and `dt` for `dt` (N6).

use std::sync::{Arc, OnceLock};

use game_sim::input::{PADS, Report};
use game_sim::markers::{self, Spot};
use game_sim::ride::Controls;
use game_sim::tick::{Engine, Timer0, clock_ms};
use game_sim::flight::Flight;
use game_sim::world::World;
use game_sim::rider_contact;
use game_sim::{Input, Sim};
use ps2_float::{F, Vf};

use super::Game;
use crate::vehicle::{self, Wanted};

/// The seats' states: what ggrs keeps a copy of every tick (each [`Sim`] shares its tables).
pub type State = Arc<Vec<Sim>>;

pub struct Rides<'a> {
    pub sims: &'a mut Vec<Sim>,
    pub world: &'a mut dyn World,
    /// After each seat's tick (the seat, the frame length, its state and the hands it rode with): the
    /// shell's body machine, which is the simulation's too ([`game_sim::rider::Rider::body_frame`])
    /// but needs the clip table the renderer holds.
    pub after: Option<&'a mut dyn FnMut(usize, F, &mut Sim, &Controls)>,
    /// The host's time-scale modifier (P55), [`game_sim::modifiers::Mods::time_scale`]: `None`, the
    /// original's, leaves [`tick_dt`] as it is.
    pub time_scale: Option<F>,
    /// The ride's biplane as built and never flown (N17, [`plane_on`]), which a seat's switch to
    /// the plane takes a copy of into its [`Sim::plane`]: `None` on a track that parks none, or a
    /// ride with no `biplane.phy`, where a seat asking for the plane stays on its bike.
    pub plane: Option<&'a mut Flight>,
    /// Every seat's cars as built and never driven (S249, [`crate::vehicle::Lot::online_cars`]), by
    /// seat: what a seat's switch to a car takes its copy from into its [`Sim::car`], and what that
    /// car is stepped with. A seat with none here stays where it is when it asks for a car.
    pub cars: &'a [Vec<vehicle::CarRide>],
    /// The flier packs' planes every machine holds (P318, [`Flier`]), as built and never flown: a
    /// seat whose pad's [`super::FLIER`] byte names one takes a copy of it, not of
    /// [`Rides::plane`], at its next switch onto the plane. Empty, every seat flies the ride's own.
    pub fliers: &'a mut [Flier],
    /// Every seat's quad as read at the ride's start and never ridden (MD152,
    /// [`crate::vehicle::AtvRide`]), by seat: what a seat's switch to the quad takes it from into its
    /// [`Sim::quad`], and whose files that quad is stepped with. A seat with `None` (or past the end)
    /// stays where it is when it asks for the quad.
    pub quads: &'a mut [Option<vehicle::AtvRide>],
}

/// **A flier pack's plane online** (P318): the skin's plane as the ride built it on its modifiers,
/// never flown, under the byte a seat's pad picks it by ([`super::FLIER`],
/// [`Flight::skin`]), and the skin's `.phy` before the modifiers, which a change of them retunes it
/// and every plane of it in flight from, as [`Modded::stock_plane`] is the ride's own plane's.
///
/// `closed` (P318a): a seat that joined since lacks its pack, so no switch takes it any more —
/// the ride's own plane in its place — and a seat already up in it is turned onto the ride's own
/// where it is ([`turn_closed`], N26). Every machine closes it at one tick: the join's restart,
/// whose state says it ([`Rides::encode`]).
#[derive(Clone)]
pub struct Flier {
    pub byte: u8,
    pub stock: game_sim::phy::Plane,
    pub flight: Flight,
    pub closed: bool,
}

/// The plane a seat's switch takes (P318): the flier its pad's byte `byte` names among `fliers`,
/// else (0, or a byte no flier here has) the ride's own `plane`.
pub fn template_for<'f>(byte: u8, plane: Option<&'f Flight>, fliers: &'f [Flier]) -> Option<&'f Flight> {
    match fliers.iter().find(|f| byte != 0 && f.byte == byte) {
        Some(f) => Some(&f.flight),
        None => plane,
    }
}

/// **The seats up in a closed flier turned onto the ride's own plane** (N26): a join closes the
/// fliers its machine lacks the pack of ([`Flier::closed`]), but the handshake let it in off the
/// packs the host's ride last said it flies, so a seat may have switched onto one since. That seat's
/// flight goes on where and how it is ([`Flight::put_back`]) in a copy of `plane`: its numbers, ray
/// probe, steps and skin the ride's own, which every machine holds. A ride with no plane of its own
/// leaves it be.
pub fn turn_closed(sims: &mut [Sim], plane: Option<&Flight>, fliers: &[Flier]) {
    let Some(plane) = plane else { return };
    for sim in sims.iter_mut() {
        if let Some(f) = sim.plane.as_mut()
            && f.skin != 0
            && fliers.iter().any(|t| t.closed && t.byte == f.skin)
        {
            let mut own = plane.clone();
            own.put_back(f);
            *f = own;
        }
    }
}

/// [`template_for`] for a switch onto the plane (P318a): a closed flier's byte takes the ride's
/// own `plane`.
pub fn template_to<'f>(byte: u8, plane: Option<&'f Flight>, fliers: &'f [Flier]) -> Option<&'f Flight> {
    match fliers.iter().find(|f| byte != 0 && f.byte == byte && !f.closed) {
        Some(f) => Some(&f.flight),
        None => plane,
    }
}

/// **A flying seat's step, held at its plane's frame** (N22a1): its plane readied
/// ([`vehicle::ready_lane`]), and what [`fly_held`] needs to fly it with the others and finish it.
struct Held {
    seat: usize,
    /// Its place among the flown planes.
    k: Option<usize>,
    plane: vehicle::Plane,
    ready: vehicle::Readied,
    met: Option<game_sim::flight::Met>,
    bikes: Vec<game_sim::flight_search::Bike>,
    wanted: Wanted,
}

/// S511: every seat's downed rider's wreck bike among the riding bikes, the last seat first, as a
/// Sim's own step ticks its riders' (S502, `Sim::wreck_meets_riders`): ahead of every bike's step and
/// after the flown planes'. A seat in the ride (`touching`) on its bike only, and one in reach of its
/// Sim's parked cars is left to its own step's parked cars' lane (S486). What their rays put on each
/// seat's record, by seat: the same on every machine, as every seat's state is.
fn wrecks_among(sims: &mut [Sim], touching: &[bool], dt: F, world: &mut dyn World) -> Vec<game_sim::ridden_wreck::Struck> {
    let n = sims.len();
    let on: Vec<bool> = sims.iter().zip(touching).map(|(s, &t)| t && s.plane.is_none() && s.car.is_none() && s.quad.is_none()).collect();
    let mut wrecked = Vec::new();
    for i in (0..n).rev().filter(|&i| on[i]) {
        let reach = {
            let s = &sims[i];
            let by_cars = |c: &game_sim::ride::Crash| game_sim::ridden_wreck::by_parked(&s.parked_cars, 1, c.bike.origin(), &*world);
            if s.rider.crash.as_ref().is_none_or(by_cars) {
                continue;
            }
            let riders: Vec<(&game_sim::rider::Rider, &game_sim::phy::Phy)> = sims.iter().map(|s| (&s.rider, &*s.phy)).collect();
            game_sim::ridden_wreck::wreck_reaches(&riders, &on, i, &*world)
        };
        if let Some(s) = reach.and_then(|r| game_sim::ridden_wreck::wreck_meets(&mut sims[i].rider, i, r, dt, world)) {
            wrecked.push(s);
        }
    }
    wrecked
}

/// The held flying seats' steps finished (N22a1): their planes in one [`vehicle::fly_together`], in
/// the walk's order, then each seat's flight back in its lane, its markers, and its plane's pushes
/// on the bikes and the mirrors for their lists, as [`Rides::step`] has a lone plane's. The downed
/// riders of the other seats `touching` holds in the ride meet the planes, as a lone plane's
/// ([`game_sim::wreck_plane::search_downed_by`]).
#[allow(clippy::too_many_arguments)]
fn fly_held(
    sims: &mut [Sim],
    world: &mut dyn World,
    dt: F,
    spots: &[Spot],
    riding: &[bool],
    touching: &[bool],
    mut held: Vec<Held>,
    struck: &mut [Vec<Vec<game_sim::contact::Contact>>],
    props: Option<&mut game_sim::prop_seats::Shared>,
) {
    if let Some(first) = held.first() {
        let tables = sims[first.seat].tables.clone();
        // The downed riders of the other seats in the ride meet every plane (S276a): their wreck
        // bikes searched with the hulls before the joint frame and stepped with the bodies after,
        // which their own steps later this tick do not repeat.
        let mut riders: Vec<&mut game_sim::rider::Rider> = sims
            .iter_mut()
            .enumerate()
            .filter(|&(j, _)| touching.get(j).copied().unwrap_or(true) && held.iter().all(|h| h.seat != j))
            .map(|(_, s)| &mut s.rider)
            .collect();
        let mut flown = Vec::new();
        let mut fleet: Vec<game_sim::flight::Fly<'_>> = held
            .iter_mut()
            .filter_map(|h| {
                let pad = h.ready.pad;
                let flight = h.plane.flight.as_mut()?;
                flown.push(h.seat);
                Some(game_sim::flight::Fly { flight, pad, met: h.met.as_mut(), bikes: &h.bikes })
            })
            .collect();
        // Among the seats' one prop set (S259a) the planes strike it, each named by its seat.
        let (planes, mut mets): (Vec<&game_sim::flight::Flight>, Vec<&mut game_sim::flight::Met>) = fleet
            .iter_mut()
            .filter_map(|f| {
                let game_sim::flight::Fly { flight, met, .. } = f;
                Some((&**flight, met.as_deref_mut()?))
            })
            .unzip();
        let downed = game_sim::wreck_plane::search_downed_by(&mut riders, &planes, dt, &mut *world, &mut mets);
        drop((planes, mets));
        // In the set's pass (B34a): a prop a plane wakes searches at once.
        let (props, movers) = match props.map(|p| p.set_in()) {
            Some((set, movers)) => (Some((set, &flown[..])), movers),
            None => (None, None),
        };
        vehicle::fly_together_in(dt, &mut fleet, world, &tables.ride, props, movers);
        if !downed.is_empty() {
            let (mut planes, mut mets): (Vec<&mut game_sim::flight::Flight>, Vec<&mut game_sim::flight::Met>) = fleet
                .iter_mut()
                .filter_map(|f| {
                    let game_sim::flight::Fly { flight, met, .. } = f;
                    Some((&mut **flight, met.as_deref_mut()?))
                })
                .unzip();
            game_sim::wreck_plane::step_downed_by(&mut riders, &mut planes, downed, &mut mets, dt, &*world, true);
        }
    }
    for Held { seat, k, plane, ready, met, wanted, .. } in held {
        let sim = &mut sims[seat];
        vehicle::settle_lane(sim, plane, ready);
        if !wanted.dpad_rides {
            vehicle::lane_markers(sim, seat, spots, riding, world);
        }
        if let (Some(k), Some(m)) = (k, met) {
            rider_contact::pushed_among(sims, &m);
            struck[k] = m.struck;
        }
    }
}

impl Game for Rides<'_> {
    type State = State;

    fn save(&self) -> State {
        Arc::new(self.sims.clone())
    }

    fn restore(&mut self, s: &State) {
        self.sims.clone_from(&**s);
    }

    fn step(&mut self, tick: usize, pads: &[Report]) {
        let dt = game_sim::modifiers::scaled_dt(tick_dt(tick), self.time_scale);
        // B60: the bikes searched in the order the original's node lists them, which every seat's
        // put-back moves (`game_sim::node_order`), kept across the seats' Sims as split screen's
        // (S514). It rides in the first seat's Sim ([`seats_bike_order`]), out of it while the seats
        // step so that Sim's own one-rider following cannot touch it, and back in at the tick's end.
        let mut bike_order = self.sims.first_mut().map(|s| std::mem::take(&mut s.bike_order)).unwrap_or_default();
        bike_order.follow(&seat_slots(self.sims));
        // Where every seat's rider is before anybody's tick, which is where a marker's Up rides to
        // (P88): the same on every machine, as every seat's state is. A flying seat's is its plane
        // as it flies (P141; the ground under it while it is on or near the ground, P107, as
        // offline P104's), not at the bike it left.
        let spots: Vec<Spot> = self.sims.iter().map(|s| vehicle::lane_spot(s, self.world)).collect();
        // Who is in the ride (P94): a seat nobody sits in has the missing pad ([`Game::step`]), and is
        // no marker's pick. The pads are the session's, so every machine counts the same.
        let riding: Vec<bool> = (0..self.sims.len()).map(|s| pads.get(s).is_some_and(|p| p.0[0] != Report::missing().0[0])).collect();
        // A seat whose player has their pause open (P84, in its byte) is frozen where it is: not
        // polled, not stepped, and out of every bike's contacts, so the others pass through it.
        let paused: Vec<bool> = (0..self.sims.len()).map(|s| pads.get(s).is_some_and(|p| Wanted::of(p.0[super::SWITCH]).paused)).collect();
        let touching: Vec<bool> = riding.iter().zip(&paused).map(|(&r, &p)| r && !p).collect();
        // Rider against rider (S78): every seat's contacts, from where the last tick left every bike.
        // On a world that wraps (MD44), each bike against every other's nearest copy.
        // A flying seat's plane is in it too (N22a): its hull struck by the bikes, the mirrors on its
        // list. The planes step first, as the original's dynamics world steps before its riders.
        let aloft: Vec<bool> = self.sims.iter().zip(&touching).map(|(s, &t)| t && s.plane.as_ref().is_some_and(|f| f.hull(0).is_some())).collect();
        // And a seat's car out (F23), after the planes', as split screen's (F26): its `f.col` struck
        // by the bikes' body rays, its body pushed by their resolve, the mirrors on its record after
        // its own search. A seat in a car or the plane has left its bike, which is in nobody's world.
        let flown: Vec<usize> = (0..self.sims.len()).filter(|&i| aloft[i]).collect();
        let cars = self.cars;
        let mut hulls: Vec<rider_contact::Hull<'_>> =
            self.sims.iter().enumerate().filter(|&(i, _)| touching[i]).filter_map(|(i, s)| s.plane.as_ref()?.hull(i)).collect();
        hulls.extend(
            (self.sims.iter().enumerate())
                .filter(|&(i, _)| touching[i])
                .filter_map(|(i, s)| vehicle::lane_hull(s, cars.get(i)?, i)),
        );
        let driven: Vec<usize> = hulls[flown.len()..].iter().map(|h| h.seat).collect();
        // And a seat's quad out (MD173), after the cars', as split screen's (MD179): its chassis'
        // `F.col` (the seat's own copy of the quad has the mesh) struck by the bikes' body rays, its
        // body pushed by their resolve, the mirrors on its record after its own pass.
        let quads = &*self.quads;
        hulls.extend(
            (self.sims.iter().enumerate())
                .filter(|&(i, _)| touching[i])
                .filter_map(|(i, s)| s.quad.as_ref()?.ride.hull(i, quads.get(i)?.as_ref()?.hull.as_deref()?)),
        );
        let quadded: Vec<usize> = hulls[flown.len() + driven.len()..].iter().map(|h| h.seat).collect();
        let on: Vec<(&game_sim::rider::Rider, bool)> =
            self.sims.iter().zip(&touching).map(|(s, &t)| (&s.rider, t && s.plane.is_none() && s.car.is_none() && s.quad.is_none())).collect();
        let met = rider_contact::contacts_met_in(&on, &hulls, &bike_order.of(self.sims.len()), dt, &*self.world);
        drop((on, hulls));
        let (mut lists, mut mirrors) = match met {
            Some((l, m)) => (Some(l), m),
            None => (None, Vec::new()),
        };
        // The last seat first, as the original walks its riders (S88, `Sim::step_all`), after the
        // flying seats (N22a), which fly in seat order: seat 0's plane searches and resolves first in
        // their joint frame (N28).
        let n = self.sims.len();
        // A seat's car steps after the planes and before every bike, whichever seat it is (F78, as
        // split screen's since F76: R22's node steps the cars in its dynamics world before the riders).
        let order: Vec<usize> = (0..n)
            .filter(|&i| aloft[i])
            .chain(driven.iter().copied())
            .chain((0..n).rev().filter(|&i| !aloft[i] && !driven.contains(&i)))
            .collect();
        // What each flown plane's own rays put on each bike's list (N22b), by plane, then by seat:
        // ahead of the bike's own entries, as the original searches its planes first. And what each
        // seat's car's own rays put on them (F78), after the planes'.
        let mut struck: Vec<Vec<Vec<game_sim::contact::Contact>>> = vec![Vec::new(); flown.len() + driven.len()];
        // The seats' one prop set for the tick (S197c): every seat's bike strikes it, and it steps
        // once after them all.
        let mut props = game_sim::prop_seats::Shared::take(&mut self.sims.iter_mut().collect::<Vec<_>>());
        // Two planes or more fly their frames together (N22a1), as the original's level node steps
        // its planes in one dynamics world: every flying seat's pad first, then one step of all
        // their planes, then each seat's markers, before the first seat on its bike.
        let together = flown.len() > 1;
        let mut held: Vec<Held> = Vec::new();
        // Two quads or more step their frames together after the walk (N29), in seat order, as
        // split screen's: every quad seat's hands at its turn, then one frame of them all.
        let abreast = quadded.len() > 1;
        let mut held_quads: Vec<(usize, Controls, Option<game_sim::flight::Met>)> = Vec::new();
        // S511: the downed riders' wreck bikes among the riding bikes, once the flown planes' frames
        // are done and ahead of every other seat's step ([`wrecks_among`]).
        let mut wrecked: Option<Vec<game_sim::ridden_wreck::Struck>> = None;
        for seat in order {
            if !aloft[seat] && !held.is_empty() {
                fly_held(self.sims, &mut *self.world, dt, &spots, &riding, &touching, std::mem::take(&mut held), &mut struck, props.as_mut());
            }
            if wrecked.is_none() && !aloft[seat] {
                wrecked = Some(wrecks_among(self.sims, &touching, dt, &mut *self.world));
            }
            let at = self.sims[seat].rider.ride.transform().0[3];
            let firsts: Vec<Vec<game_sim::contact::Contact>> = struck.iter_mut().map(|s| s.get_mut(seat).map(std::mem::take).unwrap_or_default()).collect();
            let own = lists.as_mut().map(|l| std::mem::take(&mut l[seat]));
            let wreck_struck = wrecked.as_deref().is_some_and(|w| game_sim::ridden_wreck::struck_on(w, seat));
            let mut bump = own.map(|l| rider_contact::struck_first(&firsts, l, at, &*self.world)).filter(|l| !l.is_empty() || wreck_struck).map(|l| {
                let mut b = rider_contact::bump_among_in(self.sims, seat, l, &*self.world);
                let from = self.sims[seat].rider.ride.transform().0[3];
                b.planes = (flown.iter().filter_map(|&j| Some(self.sims[j].plane.as_ref()?.flown(j, from, &*self.world))))
                    .chain(driven.iter().filter_map(|&j| vehicle::lane_flown(&self.sims[j], j, from, &*self.world)))
                    .chain(quadded.iter().filter_map(|&j| self.sims[j].quad.as_ref()?.ride.flown(j, from, &*self.world)))
                    .collect();
                b
            });
            // A flown plane meets the bikes both ways (N22a, N22b): the mirrors of their strikes on
            // its hull, and the bikes its own rays strike, which it pushes.
            let plane = flown.iter().position(|&j| j == seat);
            let mut met = plane.and_then(|k| {
                let m = mirrors.get_mut(k).map(std::mem::take).unwrap_or_default();
                let at = self.sims[seat].plane.as_ref()?.body.position;
                Some(rider_contact::met_plane_among(self.sims, seat, n + k, m, at, &*self.world))
            });
            // A seat's car meets them by the mirrors of their strikes on its hull (F23), and by its
            // own rays on their bikes, whose chassis its resolve pushes (F78, split screen's F76): its
            // place among the bikes' others is its hull's.
            let car = driven.iter().position(|&j| j == seat);
            if let Some(j) = car {
                let m = mirrors.get_mut(flown.len() + j).map(std::mem::take).unwrap_or_default();
                let on: Vec<bool> =
                    self.sims.iter().zip(&touching).map(|(s, &t)| t && s.plane.is_none() && s.car.is_none() && s.quad.is_none()).collect();
                let named = n + flown.len() + j;
                met = (self.sims[seat].car.as_ref())
                    .map(|c| rider_contact::met_car_among(self.sims, &on, seat, named, m, c.machine.body.position, &*self.world));
            }
            // A seat's quad the same, by the mirrors on its record (MD173).
            if let Some(j) = quadded.iter().position(|&j| j == seat) {
                let m = mirrors.get_mut(flown.len() + driven.len() + j).map(std::mem::take).unwrap_or_default();
                met = (self.sims[seat].quad.as_ref()).map(|q| rider_contact::met_among(self.sims, m, q.ride.body.position, &*self.world));
            }
            if paused[seat] {
                continue;
            }
            // The other seats where they stand now, the ones after this one already stepped, as the
            // original's walk meets them (S88): the riders this one can joust (S224), and the bikes
            // in its plane's world if it flies (S225). A seat on the plane has left its bike.
            let on: Vec<(&game_sim::rider::Rider, bool)> =
                self.sims.iter().zip(&touching).map(|(s, &t)| (&s.rider, t && s.plane.is_none() && s.car.is_none() && s.quad.is_none())).collect();
            let rivals = rider_contact::rivals_among(&on, seat, &*self.world);
            let flying = self.sims[seat].plane.as_ref().map(|f| f.body.position);
            let bikes = flying.map(|at| rider_contact::plane_bikes(&on, seat, at, &*self.world)).unwrap_or_default();
            drop(on);
            // A downed rider's wreck bike meets a lone flown plane (S276): its search with the hull in
            // its world before the plane's frame, the mirrors on the plane's list, and its step after,
            // which the rider's own step later this tick does not repeat.
            let downed = match met.as_mut().filter(|_| plane.is_some() && !together) {
                Some(m) => game_sim::wreck_plane::search_downed_among(self.sims, seat, &touching, dt, &mut *self.world, m),
                None => game_sim::wreck_plane::Downed::default(),
            };
            let sim = &mut self.sims[seat];
            let mut reports = [Report::missing(); PADS];
            reports[0] = pads.get(seat).copied().unwrap_or(Report::missing());
            // The machine the seat's player wants (N17), switched to before the tick's step, as
            // the shell switches between frames offline (P102). A switch that cannot be had (no
            // plane, no ground) leaves the seat where it is, and is asked again next tick.
            let wanted = Wanted::of(reports[0].0[super::SWITCH]);
            let cars = self.cars.get(seat).map_or(&[][..], |c| &c[..]);
            // The plane it takes is the flier its pad picked (P318), else the ride's own.
            // The quad it takes is its own (MD152), read at the ride's start.
            if let Some(to) = wanted.to {
                let template = template_to(reports[0].0[super::FLIER], self.plane.as_deref(), self.fliers);
                let quad = self.quads.get(seat).and_then(Option::as_ref);
                let _ = vehicle::switch_lane_quad(to, template, cars, quad, sim, self.world);
            }
            // The shell's hands, the d-pad the markers' and not the ride's (P93) — unless the seat's
            // Markers switch is off (P129, in its byte), and then the d-pad is the original's.
            let mut hands = vehicle::hands(sim.poll(dt, &reports), !wanted.dpad_rides);
            // And the new layout's reset chord, pressed together (P67), if the seat rides it.
            if wanted.together {
                hands = hands.chord_together(sim.input.pad(0), sim.table());
            }
            // On the plane the bike is not stepped, its markers do not run and its rider's body
            // does not move, as offline (`Seat::pass`); the plane's own markers do (P107).
            if together && aloft[seat]
                && let Some((readied, ready)) = vehicle::ready_lane(sim, dt, wanted, self.world, props.as_mut())
            {
                held.push(Held { seat, k: plane, plane: readied, ready, met, bikes, wanted });
                continue;
            }
            // On the quad (MD152) neither, as offline's quad has none: the quad on the bike's hands,
            // with the mirrors of the bikes' strikes on its hull (MD173). Among other quads, held
            // for their frame together (N29), its path cars at its turn as ride_lane_met runs them.
            if abreast && quadded.contains(&seat) && sim.quad.is_some() {
                sim.traffic.frame(dt, self.world);
                held_quads.push((seat, hands, met));
                continue;
            }
            if vehicle::ride_lane_met(sim, &hands, dt, self.world, met.as_ref()) {
                continue;
            }
            // In a car (S249) the bike is not stepped either, nor are the bike's markers.
            if sim.car.is_some() {
                // Its d-pad the markers' while they are on (F103c), as offline's car (P402): the car
                // drives with the four directions let go, and its own set's markers run after.
                if wanted.dpad_rides {
                    vehicle::drive_lane_met(sim, cars, dt, self.world, met.as_mut());
                } else {
                    let polled = sim.input.pad(0).clone();
                    *sim.input.pad_mut(0) = vehicle::without_markers(&polled, sim.table());
                    vehicle::drive_lane_met(sim, cars, dt, self.world, met.as_mut());
                    let sim = &mut self.sims[seat];
                    *sim.input.pad_mut(0) = polled;
                    vehicle::lane_car_markers(sim, cars, seat, &spots, &riding, self.world);
                }
                // What its own rays did to the bikes (F78): their chassis pushed, the mirrors for
                // their lists, as a flown plane's.
                if let (Some(j), Some(m)) = (car, met) {
                    rider_contact::pushed_among(self.sims, &m);
                    struck[flown.len() + j] = m.struck;
                }
                continue;
            }
            if sim.plane.is_some() {
                vehicle::fly_lane_shared(sim, dt, wanted, self.world, &bikes, met.as_mut(), props.as_mut().map(|p| (p, seat)));
                if let Some(m) = met.as_mut() {
                    game_sim::wreck_plane::step_downed_among(self.sims, seat, &touching, downed, m, dt, &*self.world);
                }
                let sim = &mut self.sims[seat];
                if !wanted.dpad_rides {
                    vehicle::lane_markers(sim, seat, &spots, &riding, self.world);
                }
                if let (Some(k), Some(m)) = (plane, met) {
                    rider_contact::pushed_among(self.sims, &m);
                    struck[k] = m.struck;
                }
                continue;
            }
            // S511: the wreck bikes' strikes on its bike, for its step to file on its list.
            if wreck_struck && bump.is_some() {
                sim.struck_wrecks = wrecked.clone().unwrap_or_default();
            }
            match props.as_mut() {
                Some(p) => sim.step_shared(dt, &hands, self.world, bump.as_mut(), &rivals, p, seat),
                None => sim.step_among(dt, &hands, self.world, bump.as_mut(), &rivals),
            };
            if !wanted.dpad_rides {
                markers::frame_among(sim, seat, &spots, &riding, &hands);
            }
            if let Some(after) = &mut self.after {
                after(seat, dt, sim, &hands);
            }
            if let Some(b) = &bump {
                rider_contact::bumped_among(self.sims, b);
                for f in &b.planes {
                    let to = &mut self.sims[f.seat];
                    match (to.plane.as_mut(), to.quad.as_deref_mut()) {
                        // A quad's body (MD173), which the flown copy carries.
                        (_, Some(q)) if f.quad.is_some() => q.ride.pushed(f),
                        (Some(p), _) => p.pushed(f),
                        _ => vehicle::lane_pushed(to, f),
                    }
                }
            }
        }
        if !held.is_empty() {
            fly_held(self.sims, &mut *self.world, dt, &spots, &riding, &touching, held, &mut struck, props.as_mut());
        }
        if !held_quads.is_empty() {
            let quads = &*self.quads;
            {
                let mut abreast: Vec<vehicle::Abreast<'_>> = (self.sims.iter_mut().enumerate())
                    .filter_map(|(i, s)| {
                        let (_, hands, met) = held_quads.iter().find(|h| h.0 == i)?;
                        vehicle::lane_abreast(s.quad.as_deref_mut()?, quads.get(i)?.as_ref()?, *hands, i, met.as_ref())
                    })
                    .collect();
                vehicle::quads_abreast(&mut abreast, dt, &mut *self.world);
            }
            for &(i, ..) in &held_quads {
                if let Some(lane) = self.sims[i].quad.as_deref_mut() {
                    vehicle::lane_abreast_after(lane);
                }
            }
        }
        if let Some(p) = props {
            p.finish(&mut self.sims.iter_mut().collect::<Vec<_>>(), dt, self.world);
        }
        if let Some(s) = self.sims.first_mut() {
            s.bike_order = bike_order;
        }
    }

    /// Every seat's hash, and its put-back ghost beside it (P59): a one-player [`Sim`]'s walk leaves
    /// the ghost out (S63), and online every seat is one, so the checksum peers compare names it here.
    /// And the seats' bikes' list order (B60, [`seats_bike_order`]) after them, only once a put-back
    /// has moved it from seat order, so every other ride hashes as before.
    fn hash(&self) -> u64 {
        let h = self.sims.iter().fold(0, |h, s| {
            let g = &s.rider.ghost;
            let mut bytes = s.hash().to_le_bytes().to_vec();
            bytes.extend(g.clock.0.to_bits().to_le_bytes());
            bytes.extend(g.alpha.0.to_bits().to_le_bytes());
            bytes.push(g.on as u8);
            game_sim::state_hash(&bytes, h)
        });
        match seats_bike_order(self.sims) {
            Some(o) if !o.plain() => game_sim::state_hash(&o.bytes(), h),
            _ => h,
        }
    }

    /// Every seat's state in [`game_sim::snapshot`]'s codec (N1): the seat count, then each seat's
    /// bytes behind its length ([`seat_bytes`]: its controller preset, then its state). What a resync
    /// sends a peer that fell out of step and a restart sends everyone; the constants (tables, bike,
    /// the rider's disc files) stay each machine's own, all but the preset (N13), which a seat a
    /// join added on another machine could not know otherwise.
    /// A seat's quad out (MD172) goes in its state as a car does.
    fn encode(&self) -> Option<Vec<u8>> {
        let mut out = (self.sims.len() as u32).to_le_bytes().to_vec();
        for sim in self.sims.iter() {
            let bytes = seat_bytes(sim);
            out.extend((bytes.len() as u32).to_le_bytes());
            out.extend(bytes);
        }
        // The fliers closed by a join (P318a), after the seats where there are any: their count,
        // then their bytes. A ride with none says its state as before.
        let closed: Vec<u8> = self.fliers.iter().filter(|f| f.closed).map(|f| f.byte).collect();
        if !closed.is_empty() {
            out.push(closed.len() as u8);
            out.extend(closed);
        }
        Some(out)
    }

    /// [`Rides::encode`]'s bytes back, onto this machine's seats. Nothing is written unless every
    /// seat decodes, so a broken state leaves the ride as it was. A state with more seats than here
    /// is a ride someone joined (N10): the seats past this machine's are added on the first seat's
    /// constants, as [`Rides::seat`] adds them on the host; one with fewer is refused.
    fn decode(&mut self, bytes: &[u8]) -> Result<(), String> {
        let word = |at: usize, what: &str| -> Result<usize, String> {
            let w = bytes.get(at..at + 4).ok_or(format!("the state ends before {what}"))?;
            Ok(u32::from_le_bytes(w.try_into().unwrap()) as usize)
        };
        let seats = word(0, "its seat count")?;
        if seats < self.sims.len() || self.sims.is_empty() || seats > super::SEATS {
            return Err(format!("{seats} seats in the state, {} here", self.sims.len()));
        }
        let mut at = 4;
        let mut sims = self.sims.clone();
        // Each seat's skin before (N26): a seat the state has in another plane than here (a join's
        // turn, [`turn_closed`]) takes that plane's ray probe and steps, not the ones it had.
        let skins: Vec<u8> = self.sims.iter().map(|s| s.plane.as_ref().map_or(0, |f| f.skin)).collect();
        sims.resize(seats, self.sims[0].clone());
        for (seat, sim) in sims.iter_mut().enumerate() {
            let n = word(at, "a seat's length")?;
            let one = bytes.get(at + 4..at + 4 + n).ok_or(format!("seat {}'s state is cut short", seat + 1))?;
            from_seat_bytes(sim, one).map_err(|e| format!("seat {}: {e}", seat + 1))?;
            if let Some(f) = sim.plane.as_mut()
                && skins.get(seat).is_some_and(|&s| s != f.skin)
            {
                f.rays = None;
            }
            at += 4 + n;
        }
        // And the fliers the state says are closed (P318a), every other one open: every machine
        // decoding it holds the same set.
        let closed = match bytes.get(at..) {
            Some([]) | None => &[][..],
            Some([n, rest @ ..]) if *n > 0 && rest.len() == *n as usize => rest,
            Some(rest) => return Err(format!("{} bytes left over after the seats", rest.len())),
        };
        sims.iter_mut().for_each(|sim| self.probe(sim));
        *self.sims = sims;
        for f in self.fliers.iter_mut() {
            f.closed = closed.contains(&f.byte);
        }
        Ok(())
    }

    /// A new rider on seat `seat` (N10's join): the first seat's constants — its tables, its bike's
    /// `.phy`, the rider's files, which every machine has the same of — in `spawn`'s state, one
    /// seat in [`spawn_on`]'s bytes, which say the joiner's own preset for each of its seats (N13). Seats between the last and it are added the same,
    /// nobody's (their pads unplugged).
    fn seat(&mut self, seat: usize, spawn: &[u8]) -> Result<(), String> {
        if seat >= super::SEATS {
            return Err(format!("seat {} of {}", seat + 1, super::SEATS));
        }
        let mut sim = self.sims.first().ok_or("no seat to take the constants from")?.clone();
        let (&n, rest) = spawn.split_first().ok_or("the spawn is empty")?;
        let (presets, rest) = rest.split_at_checked(2 * (n & !CLOSING) as usize).ok_or("the spawn's presets are cut short")?;
        // The fliers the joiner's machine lacks the pack of (P318a), closed from this join on.
        let state = match n & CLOSING {
            0 => rest,
            _ => {
                let (&m, rest) = rest.split_first().ok_or("the spawn's closed fliers are cut short")?;
                let (closed, state) = rest.split_at_checked(m as usize).ok_or("the spawn's closed fliers are cut short")?;
                self.fliers.iter_mut().filter(|f| closed.contains(&f.byte)).for_each(|f| f.closed = true);
                // And a seat up in one of them now (N26): a switch the handshake's check missed,
                // which the joiner could not fly, turned onto the ride's own plane at this tick.
                turn_closed(self.sims, self.plane.as_deref(), self.fliers);
                state
            }
        };
        let first = sim.plane.as_ref().map_or(0, |f| f.skin);
        from_seat_bytes(&mut sim, state).map_err(|e| format!("the spawn: {e}"))?;
        // The seats' list order (B60) stays the first seat's: a spawn taken from it brings none.
        sim.bike_order = match seat {
            0 => self.sims[0].bike_order.clone(),
            _ => Default::default(),
        };
        // Flying in another plane than the first seat's (N26), its own plane's probe and steps.
        if let Some(f) = sim.plane.as_mut()
            && f.skin != first
        {
            f.rays = None;
        }
        if let Some(p) = presets.chunks(2).find(|p| p[0] as usize == seat) {
            sim.set_presets([p[1] as usize, 0]);
        }
        self.probe(&mut sim);
        while self.sims.len() < seat {
            self.sims.push(sim.clone());
        }
        match self.sims.get_mut(seat) {
            Some(s) => *s = sim,
            None => self.sims.push(sim),
        }
        Ok(())
    }
}

impl Rides<'_> {
    /// A seat decoded flying (N17) whose plane came without its ray probe, a constant of the disc
    /// the codec leaves out and puts back only onto a seat that was flying here too: the ride's own.
    fn probe(&self, sim: &mut Sim) {
        // The plane its skin was built as (P318): a flier pack's, or the ride's own.
        let skin = sim.plane.as_ref().map_or(0, |f| f.skin);
        if let (Some(f), Some(t)) = (sim.plane.as_mut(), template_for(skin, self.plane.as_deref(), self.fliers))
            && f.rays.is_none()
        {
            f.rays = t.rays.clone();
            // And which game's steps fly it (MD100), the ride's plane's too.
            f.mxvatv = t.mxvatv;
        }
        // And a seat decoded in a car (S249) whose collision came without its ray probe, the car's
        // `m.col`, another constant the codec leaves out: any seat's copy's, the file being the car's.
        if let Some(lane) = sim.car.as_mut()
            && let Some(struck) = lane.struck.as_mut()
            && struck.rays.segments.is_empty()
            && let Some(rays) = self.cars.iter().flatten().find(|c| c.machine.car_physics() == Some(lane.kind)).and_then(|c| c.rays.as_ref())
        {
            struck.rays = Arc::new(rays.clone());
        }
    }
}

/// The ride's biplane for [`Rides::plane`] (N17): `stock`, the disc's `biplane.phy`, on 1P's
/// modifiers `mods` (every seat's online, [`Modded`]), built as the shell builds a seat's plane — the
/// flight off the file, then the ray probe and the track's area of `like` (any plane of this ride's) —
/// so every machine, and a machine the host's change rebuilt it on, holds the same one.
pub fn plane_on(stock: &game_sim::phy::Plane, mods: &game_sim::modifiers::Mods, like: &Flight) -> Flight {
    let mut file = *stock;
    mods.plane(0, &mut file);
    let mut f = Flight::new(&file);
    if let Some(rays) = &like.rays {
        f = f.with_rays((**rays).clone());
    }
    f.area = like.area;
    f
}

/// A flier pack's plane for [`Rides::fliers`] (P318), as [`plane_on`] builds the ride's own: its
/// `stock` file on 1P's modifiers, flown on `like`'s steps (MX vs. ATV's, [`Flight::mxvatv`]), with
/// `like`'s ray probe, area and skin — `like` carrying the skin's own probe, off its pack. What
/// else the ride's own plane leaves off online (its hull, the bikes' mesh) this leaves off too.
pub fn flier_on(stock: &game_sim::phy::Plane, mods: &game_sim::modifiers::Mods, like: &Flight) -> Flight {
    let mut f = plane_on(stock, mods, like);
    (f.mxvatv, f.skin) = (like.mxvatv, like.skin);
    f
}

/// Every seat's cars for [`Rides::cars`] (P289): `stock`, each seat's copies as the disc builds them
/// ([`crate::vehicle::Lot::online_cars`]), seat `s`'s on row `s` of the ride's modifiers `mods`
/// ([`game_sim::modifiers::Mods::car`]), as the shell's `Garage::modify` puts a seat's offline. A
/// seat past the rows rides the last row's, as its bike does; at every knob's default the stock cars.
pub fn cars_on(stock: &[Vec<vehicle::CarRide>], mods: &game_sim::modifiers::Mods) -> Vec<Vec<vehicle::CarRide>> {
    stock
        .iter()
        .enumerate()
        .map(|(seat, cars)| {
            let mut cars = cars.clone();
            cars.iter_mut().for_each(|c| mods.car(seat, &mut c.car));
            cars
        })
        .collect()
}

/// One seat in bytes (N13): its controller preset (P79), which its binding table is built on,
/// then its state in [`game_sim::snapshot`]'s codec. A seat's preset is a constant of the ride like
/// its bike, and every machine builds the seat's table on it; it travels with the state because a
/// seat a join adds is decoded onto another seat's constants. A table built on none of them —
/// which no online seat is: each is built by [`from_seat_bytes`] or `Sim::set_presets([p, 0])` —
/// goes as preset 0.
///
/// A seat flying a flier pack's plane (P318, [`Flight::skin`], which the codec leaves out) has the
/// preset byte's top bit set and its skin's byte after it, so a joiner puts that skin's constants
/// back ([`Rides::probe`]); every other seat's bytes are as before.
pub fn seat_bytes(sim: &Sim) -> Vec<u8> {
    let skin = sim.plane.as_ref().map_or(0, |f| f.skin);
    let preset = preset(sim).unwrap_or(0) as u8;
    let mut out = match skin {
        0 => vec![preset],
        s => vec![preset | SKINNED, s],
    };
    out.extend(game_sim::snapshot::encode(sim));
    out
}

/// [`seat_bytes`]' flag on the preset byte: a flier pack's skin's byte follows (P318).
const SKINNED: u8 = 0x80;

/// [`seat_bytes`] back onto `sim`: its state, and its binding table built on the preset.
pub fn from_seat_bytes(sim: &mut Sim, bytes: &[u8]) -> Result<(), String> {
    let (&p, state) = bytes.split_first().ok_or("no controller preset")?;
    let (p, skin, state) = match p & SKINNED {
        0 => (p, 0, state),
        _ => {
            let (&s, state) = state.split_first().ok_or("no flier skin")?;
            (p & !SKINNED, s, state)
        }
    };
    if p as usize >= game_sim::bindings::PRESETS {
        return Err(format!("controller preset {p}"));
    }
    game_sim::snapshot::decode(sim, state)?;
    if let Some(f) = sim.plane.as_mut() {
        f.skin = skin;
    }
    sim.set_presets([p as usize, 0]);
    Ok(())
}

/// A joiner's spawn for [`Rides::seat`] (N13): `spawn`, [`seat_bytes`] of where the ride starts,
/// behind the controller preset of each of the joiner's seats as (seat, preset) — their count,
/// then the pairs. A seat not in the list rides the spawn's own preset.
pub fn spawn_on(spawn: &[u8], presets: &[(usize, u8)]) -> Vec<u8> {
    spawn_closing(spawn, presets, &[])
}

/// [`spawn_on`] for a joiner whose machine lacks the packs of the fliers `closed` (P318a, their
/// bytes): the preset count's top bit set, and after the pairs their count and bytes. The seat it
/// spawns closes them ([`Flier::closed`]), and the state the join sends every machine says so.
pub fn spawn_closing(spawn: &[u8], presets: &[(usize, u8)], closed: &[u8]) -> Vec<u8> {
    let flag = if closed.is_empty() { 0 } else { CLOSING };
    let mut out = vec![presets.len() as u8 | flag];
    for &(seat, preset) in presets {
        out.extend([seat as u8, preset]);
    }
    if !closed.is_empty() {
        out.push(closed.len() as u8);
        out.extend(closed);
    }
    out.extend(spawn);
    out
}

/// [`spawn_closing`]'s flag on the preset count: closed fliers follow the pairs (P318a).
const CLOSING: u8 = 0x80;

/// A joiner's seat (P105): `spawn` ([`seat_bytes`] of where the ride starts) decoded onto `first`'s
/// constants with `markers` — the joiner's player's saved markers, as its handshake brought them —
/// put on it, in [`seat_bytes`] again, for [`spawn_on`]. The state every machine is sent at the join
/// carries them, so every machine seats the same slots.
pub fn spawn_marked(first: &Sim, spawn: &[u8], markers: markers::Markers) -> Result<Vec<u8>, String> {
    let mut sim = first.clone();
    from_seat_bytes(&mut sim, spawn)?;
    sim.markers = markers;
    Ok(seat_bytes(&sim))
}

/// A joiner's seat that starts in the biplane (N19): `spawn` ([`seat_bytes`] of where the ride
/// starts, or [`spawn_marked`]'s) decoded onto `first`'s constants with a copy of the ride's plane
/// `template` ([`plane_on`]) standing in `bay` in its [`Sim::plane`] ([`vehicle::start_lane`], N18's
/// start), in [`seat_bytes`] again, for [`spawn_on`]. The state every machine is sent at the join
/// carries the flight, so every machine seats the joiner flying from the same place.
pub fn spawn_flying(first: &Sim, spawn: &[u8], template: &Flight, bay: vehicle::Spawn) -> Result<Vec<u8>, String> {
    spawn_flying_on(first, spawn, template, bay, None)
}

/// [`spawn_flying`] with the body's spot and up of a file bay (B6, [`vehicle::start_lane_on`]).
pub fn spawn_flying_on(
    first: &Sim,
    spawn: &[u8],
    template: &Flight,
    bay: vehicle::Spawn,
    body: Option<(Vf, Vf)>,
) -> Result<Vec<u8>, String> {
    let mut sim = first.clone();
    from_seat_bytes(&mut sim, spawn)?;
    vehicle::start_lane_on(template, bay, body, &mut sim);
    Ok(seat_bytes(&sim))
}

/// Which controller preset a seat's bike is read through: the one whose table on pad 0 (and the
/// shipped one on pad 1, which no online seat reads) is the seat's.
pub fn preset(sim: &Sim) -> Option<usize> {
    (0..game_sim::bindings::PRESETS).find(|&p| game_sim::bindings::Table::built([p, 0]) == sim.bindings)
}

/// **The seats' bikes' list order** (B60, `game_sim::node_order`): the order the original's node
/// lists the riders' bikes in, and so the order their searches go in, across the seats' Sims. Every
/// online seat is a one-rider Sim, whose own order never leaves player order, so the seats' order
/// rides in the first seat's [`Sim::bike_order`]: a rollback's copy of the seats keeps it, the
/// first seat's bytes carry it to a resync or a restart, and only once a put-back moves it from
/// seat order ([`game_sim::snapshot`]'s rule), so every other state is the bytes it was.
pub fn seats_bike_order(sims: &[Sim]) -> Option<&game_sim::node_order::NodeOrder> {
    sims.first().map(|s| &s.bike_order)
}

/// What stands in each seat's slot of the node's list (B60): its bike, or its wreck bike while it is
/// down or up on its plane, a car or a quad (S514, [`rider_contact::slot_on`]).
pub fn seat_slots(sims: &[Sim]) -> Vec<game_sim::node_order::Slot> {
    sims.iter().map(|s| rider_contact::slot_on(&s.rider, s.plane.is_some() || s.car.is_some() || s.quad.is_some())).collect()
}

/// The Timer 0 a PS2 holding 30 fps reads at its `frame`th frame: two NTSC fields a frame, 19,219.2
/// counts of the 576 kHz timer, in integers. `pace::ps2_clock`'s clock (the shell's offline one,
/// which this module cannot reach from the tests that mount it alone); `pace.rs`'s
/// `the_online_ticks_are_the_offline_ones` holds the two to the same `dt` tick for tick.
fn ps2_clock(frame: u64) -> Timer0 {
    let counts = frame * (2 * 1001 * 576) / 60;
    Timer0 { ticks: (counts / 57_600) as u32, count: (counts % 57_600) as u32 }
}

/// How many ticks of [`tick_dt`]'s ramp are worked out; every later tick is the last of them.
const RAMP: usize = 64;

/// The frame length of the ride's `tick`th tick (the first is 0), as the engine works it out on
/// pace's schedule (P52): the frame before the first is the menu's, a world load earlier, so the
/// first tick is the long-frame rule's 0.033 and the ticks average their way up to the 30 Hz cap.
/// There they stay for good: any thirty frames of this clock are 576,576 counts, 1001 ms exactly,
/// whose average is over the cap. The same bits on every machine: integer timer arithmetic and the
/// port's own float.
pub fn tick_dt(tick: usize) -> F {
    static DTS: OnceLock<Vec<F>> = OnceLock::new();
    let dts = DTS.get_or_init(|| {
        struct Idle;
        impl game_sim::tick::Game for Idle {
            fn simulate(&mut self, _: F, _: Input, _: &mut game_sim::rng::Rng) -> bool {
                true
            }
        }
        let mut engine = Engine::new();
        engine.prev_clock_ms = clock_ms(ps2_clock(1));
        (0..RAMP as u64).map(|t| engine.step(ps2_clock(1 + 19 * 30 + t), Input::default(), &mut Idle).dt).collect()
    });
    dts[tick.min(RAMP - 1)]
}

/// The ride with its game modifiers (P55), which the host changes mid-ride (P100): [`Rides`] as it
/// is, and the set every seat rides on with each seat's stock bike file, so that a restart that
/// changes the set ([`Game::remodify`]) moves every seat onto it from where it is. Online every seat
/// rides 1P's modifiers (each seat's rider is built on them), so the change is 1P's for all of them.
pub struct Modded<'a, 'b> {
    pub rides: &'a mut Rides<'b>,
    /// Each seat's bike file before any modifier; a seat past the last rides the first's, as
    /// [`Rides::seat`] and [`Rides::decode`] build it on the first seat's constants.
    pub stock: &'a [game_sim::phy::Phy],
    pub mods: &'a mut game_sim::modifiers::Mods,
    /// The disc's `biplane.phy` before any modifier (N17), which [`Rides::plane`] and every seat's
    /// plane in flight are moved onto a change from; `None` with no plane in the ride.
    pub stock_plane: Option<&'a game_sim::phy::Plane>,
    /// Every seat's cars as the disc builds them and the ones the ride drives, those on [`Modded::mods`]
    /// ([`cars_on`], P289), which a change builds again; the ride steps with these, not
    /// [`Rides::cars`]. `None` steps with [`Rides::cars`] as they are.
    pub cars: Option<(&'a [Vec<vehicle::CarRide>], &'a mut Vec<Vec<vehicle::CarRide>>)>,
}

impl Modded<'_, '_> {
    /// `f` on [`Modded::rides`], its cars the modified ones ([`Modded::cars`]) if there are.
    fn with<R>(&mut self, f: impl FnOnce(&mut Rides<'_>) -> R) -> R {
        let Some((_, cars)) = self.cars.as_ref() else { return f(self.rides) };
        let r = &mut *self.rides;
        let after: Option<&mut dyn FnMut(usize, F, &mut Sim, &Controls)> = match r.after.as_mut() {
            Some(a) => Some(&mut **a),
            None => None,
        };
        let mut on = Rides { quads: &mut *r.quads, fliers: &mut *r.fliers, sims: &mut *r.sims, world: &mut *r.world, after, time_scale: r.time_scale, plane: r.plane.as_deref_mut(), cars: &cars[..] };
        f(&mut on)
    }
}

impl Game for Modded<'_, '_> {
    type State = State;

    fn save(&self) -> State {
        self.rides.save()
    }

    fn restore(&mut self, s: &State) {
        self.rides.restore(s)
    }

    fn step(&mut self, tick: usize, pads: &[Report]) {
        self.with(|r| r.step(tick, pads))
    }

    fn hash(&self) -> u64 {
        self.rides.hash()
    }

    fn encode(&self) -> Option<Vec<u8>> {
        self.rides.encode()
    }

    fn decode(&mut self, bytes: &[u8]) -> Result<(), String> {
        self.with(|r| r.decode(bytes))
    }

    fn seat(&mut self, seat: usize, spawn: &[u8]) -> Result<(), String> {
        self.with(|r| r.seat(seat, spawn))
    }

    /// Every seat's bike built again from its stock file on `to` and its ride retuned where it is
    /// ([`game_sim::modifiers::Mods::resim`], as the pause does offline, P98), from the state the
    /// host had on `was`; the ticks after it scaled by `to`'s time scale. A machine already on `to`
    /// with no change in it (a joiner the room told the set it is on) is left as it is.
    fn remodify(&mut self, was: &str, to: &str) -> Result<(), String> {
        use game_sim::modifiers::Mods;
        let (was, to) = (Mods::parse(was)?, Mods::parse(to)?);
        if was == to && *self.mods == to {
            return Ok(());
        }
        let first = self.stock.first().ok_or("no stock bike file to build the modifiers on")?;
        for (seat, sim) in self.rides.sims.iter_mut().enumerate() {
            // Each seat on its own row (P134); a ride whose rows are all 1P's is as before.
            to.resim(&was, seat, self.stock.get(seat).unwrap_or(first), sim);
            // A plane in flight retuned where it is, as the pause does offline (P98, `replane`).
            // A flier pack's plane (P318) on its own skin's file.
            let skin = sim.plane.as_ref().map_or(0, |f| f.skin);
            let file = match self.rides.fliers.iter().find(|t| skin != 0 && t.byte == skin) {
                Some(t) => Some(&t.stock),
                None => self.stock_plane,
            };
            if let (Some(file), Some(f)) = (file, sim.plane.as_mut()) {
                to.replane(seat, file, f);
            }
        }
        // And the plane a switch takes from here built on the new set.
        if let (Some(file), Some(t)) = (self.stock_plane, self.rides.plane.as_deref_mut()) {
            *t = plane_on(file, &to, t);
        }
        // And the flier packs' (P318), each on its own file.
        for t in self.rides.fliers.iter_mut() {
            t.flight = flier_on(&t.stock, &to, &t.flight);
        }
        // And every seat's cars on its own row (P289): a car being driven takes them at its next
        // step, which reads its file off them.
        if let Some((stock, cars)) = self.cars.as_mut() {
            **cars = cars_on(stock, &to);
        }
        // And each seat's quad (MD152), which reads them as its next take makes it.
        for quad in self.rides.quads.iter_mut().flatten() {
            quad.mods = to;
        }
        *self.mods = to;
        self.rides.time_scale = to.time_scale();
        Ok(())
    }
}

// ---- every seat's own modifiers online (P134) ------------------------------------------------------

/// The per-seat sets an online ride rides, kept beside [`Mods`](game_sim::modifiers::Mods) so the
/// menu can read them too.
pub use game_sim::modifiers::online::{host_set, own_row, own_set, ride_set, with_own};

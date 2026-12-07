impl<P: sim_world::World> Game for World<P> {
    /// One simulation pass: each player's pad, then their bike, in player order.
    ///
    /// `input` is the engine's own sampled pad, which this shell does not use — the full 32-byte
    /// reports are in each seat and the port's manager is what reads them. Nothing here draws
    /// from `rng`: the only thing that moves is the bikes, and the riders decide where they go.
    ///
    /// The riders meet as online's seats do (N22, `net::rides`): every bike's contacts from where
    /// the last pass left them (S78), each seat's pass resolving its own and pushing the others,
    /// the riders it can joust head-on (S224), and the bikes in its plane's world (S225). The last
    /// seat first, as the original walks its riders (S88). A seat waiting for its pad, frozen on
    /// Start, or on the plane has no bike in the others' world; a ghost is in none (P57).
    fn simulate(&mut self, dt: F, _input: Input, _rng: &mut Rng) -> bool {
        // Riding a tape: the frame is as long as the tape says it was, not as long as this machine
        // took to draw the last one. Everything below reads this `dt` and nothing reads the engine's.
        let dt = self.played_dt.unwrap_or(dt);
        // P378: every seat's Sim holds the parked machines nobody is up on (P380: as cars its bike meets).
        let driven: Vec<Kind> = self.seats.iter().map(|s| s.garage.up).collect();
        for s in &mut self.seats {
            s.garage.in_play.hand_to(&mut s.sim, &driven);
        }
        // F72: split screen's seats share one copy of them, as the original has one truck: out of the
        // seats for the pass ([`World::parked_out`]), the woken ones stepped ahead of the bikes as a
        // Sim's own step has them (S485), their hulls in the riders' world after the vehicles', and
        // struck and pushed by every seat's bike, and by its downed rider's wreck bike (F75, in
        // [`Seat::pass`]); back in every seat after ([`World::parked_back`]).
        let mut parked = self.parked_out();
        // F75a: with one plane flown (one with a hull, as `flown` below) they step in its world
        // instead, as a Sim's plane lane has them (S489), and its pass says which went to rest.
        // F75a1: two planes flown together the same, in their joint frame ([`World::fly_held`]).
        let hulled = (self.seats.iter())
            .filter(|s| !s.waiting && s.riding && s.garage.flight_flown().is_some_and(|f| f.hull(0).is_some()))
            .count();
        let lone_plane = hulled == 1;
        let planes_cars = hulled > 1;
        // S499: with no lone plane and one car driven (one with a hull and a collision object) they
        // step in its world instead, as a lone plane's (`CarRide::step_traffic`), and its pass says
        // which went to rest.
        let meets_cars = |s: &Seat| !s.waiting && s.riding && s.garage.car_up().is_some_and(|c| c.hull.is_some() && c.struck.is_some() && c.driven.is_some());
        let lone_car = !lone_plane && !planes_cars && self.seats.iter().filter(|s| meets_cars(s)).count() == 1;
        let mut resting: Vec<bool> = match parked.as_mut() {
            Some(cars) if lone_plane || lone_car || planes_cars => vec![false; cars.len()],
            Some(cars) => {
                // B109: among the seats' one prop set, seat 0's until the pass takes it below
                // (`prop_seats::Shared::take`), as a Sim's own lane frames them (B108).
                let sim = &mut self.seats[0].sim;
                let t = &sim.tables.ride;
                let props = &mut sim.traffic.props;
                cars.iter_mut().map(|p| p.frame_among(&mut self.place, dt, &t.acos, &t.curve, Some(&mut *props))).collect()
            }
            None => Vec::new(),
        };
        // S494b: and the parked planes the same, one copy for every seat ([`World::planes_out`]),
        // stepped every frame after the cars, as a Sim's own step has them (S494); their hulls
        // after the cars', struck and pushed by every seat's bike; back in every seat after.
        let mut planes = self.planes_out();
        if let Some(ps) = planes.as_mut() {
            let t = &self.seats[0].sim.tables.ride;
            for p in ps.iter_mut() {
                p.frame(dt, game_sim::biplane::Pad::default(), &mut self.place, t);
            }
        }
        // S494c: and the parked helicopters the same ([`World::helis_out`]), after the planes, as a
        // Sim's own step has them (S494a); their hulls after the planes'.
        let mut helis = self.helis_out();
        if let Some(hs) = helis.as_mut() {
            let t = &self.seats[0].sim.tables.ride;
            for h in hs.iter_mut() {
                h.frame(dt, &mut self.place, t);
            }
        }
        // Writing one: the pass's own `dt` and the reports it is about to read, which is what a
        // replay of this tape will be handed (`game_sim::replay::Recorder`).
        // A tape is the first player's, so a pass where they wait for their pad is not on it: the
        // frames it holds are the passes the first player rode, with no hole where they were paused.
        if let Some(tape) = &mut self.tape
            && !self.seats[0].waiting
        {
            tape.frame(dt, &self.seats[0].reports);
        }
        let spots: Vec<Spot> = self.seats.iter().map(|s| s.garage.spot(&s.sim, &mut self.place)).collect();
        let on: Vec<bool> = self.seats.iter().map(|s| !s.waiting && s.riding && s.garage.up == Kind::Bike).collect();
        // S514: the riders' list order after the last pass: each seat's put-back, and its return
        // from another machine, takes it out swap-last and puts it on the end.
        self.bike_order.follow(&bike_slots(&self.seats));
        // P350a: and the first seat's race AI riders after the seats, every one in the world.
        fn riders<'a>(seats: &'a [Seat], on: &[bool]) -> Vec<(&'a rider::Rider, bool)> {
            let ai = race_ai(seats).iter().map(|p| (&p.rider, true));
            seats.iter().zip(on).map(|(s, &o)| (&s.sim.rider, o)).chain(ai).collect()
        }
        // Where the hulls' names start in the riders' world: after the seats and those AI riders.
        let named_from = self.seats.len() + race_ai(&self.seats).len();
        let on_all: Vec<bool> = on.iter().copied().chain(race_ai(&self.seats).iter().map(|_| true)).collect();
        // A flown plane is in the riders' world too (N22a): its hull struck by their bikes, and the
        // planes stepped before the bikes, as the original's dynamics world steps before its riders.
        let flying: Vec<bool> = self.seats.iter().map(|s| !s.waiting && s.riding && s.garage.flight_flown().is_some()).collect();
        let mut hulls: Vec<game_sim::rider_contact::Hull<'_>> = (self.seats.iter().enumerate())
            .filter(|&(i, _)| flying[i])
            .filter_map(|(i, s)| s.garage.flight_flown()?.hull(i))
            .collect();
        let flown: Vec<usize> = hulls.iter().map(|h| h.seat).collect();
        // And a driven car's (F26), after the planes': its `f.col` struck by the bikes' body rays,
        // its body pushed by their resolve, and the mirrors on its record after its own search.
        hulls.extend(
            (self.seats.iter().enumerate())
                .filter(|&(_, s)| !s.waiting && s.riding)
                .filter_map(|(i, s)| s.garage.car_up()?.hull(i)),
        );
        let driven: Vec<usize> = hulls[flown.len()..].iter().map(|h| h.seat).collect();
        // And a ridden quad's (MD179), after the cars': its chassis' `F.col` struck by the bikes' body
        // rays, its body pushed by their resolve, and the mirrors on its record after its own pass.
        hulls.extend(
            (self.seats.iter().enumerate())
                .filter(|&(_, s)| !s.waiting && s.riding)
                .filter_map(|(i, s)| s.garage.atv_up()?.hull(i)),
        );
        let quads: Vec<usize> = hulls[flown.len() + driven.len()..].iter().map(|h| h.seat).collect();
        // And the shared parked cars' (F72), last: car `k` named `seats + k`.
        let cars_at = hulls.len();
        hulls.extend(parked.iter().flatten().enumerate().map(|(k, p)| p.hull(self.seats.len() + k)));
        // And the shared parked planes' after them (S494b): plane `k` named `seats + cars + k`.
        let cars = parked.as_ref().map_or(0, Vec::len);
        hulls.extend(planes.iter().flatten().enumerate().filter_map(|(k, p)| p.hull(self.seats.len() + cars + k)));
        // And the shared parked helicopters' after them (S494c): helicopter `k` named `seats + cars + planes + k`.
        let fliers = cars + planes.as_ref().map_or(0, Vec::len);
        hulls.extend(helis.iter().flatten().enumerate().filter_map(|(k, h)| h.hull(self.seats.len() + fliers + k)));
        // S514: the bikes searched in the order the original's node lists them, which every seat's
        // put-back moves (`game_sim::node_order`), kept across the seats' Sims.
        let order = self.bike_order.of(named_from);
        let met = game_sim::rider_contact::contacts_met_in(&riders(&self.seats, &on), &hulls, &order, dt, &self.place);
        drop(hulls);
        let (mut lists, mut mirrors) = match met {
            Some((l, m)) => (Some(l), m),
            None => (None, Vec::new()),
        };
        // A parked car a bike's body rays struck is woken (S485, `Sim::parked_struck`).
        for (p, m) in parked.iter_mut().flatten().zip(mirrors.iter().skip(cars_at)) {
            if !m.is_empty() {
                p.struck();
            }
        }
        let n = self.seats.len();
        // What each flown plane's own rays put on each bike's list (N22b), by plane, then by seat:
        // ahead of the bike's own entries, as the original searches its planes first.
        // And what each driven car's own rays put on them (F76), after the planes'.
        let mut struck: Vec<Vec<Vec<game_sim::contact::Contact>>> = vec![Vec::new(); flown.len() + driven.len()];
        // The flying seats first in seat order, so seat 0's plane searches and resolves first in
        // their joint frame (N28, as c16_fly.rs's MEETS holds), then the bikes last seat first.
        // A driven car steps after the planes and before every bike, whichever seat it is (F76: R22's
        // node steps the cars in its dynamics world before the player updates).
        let order = pass_order(&flying, &driven);
        // The seats' one prop set for the pass (S197c): every seat's bike strikes it, it steps once
        // after them all, and seat 0's, which is drawn, is every seat's.
        let mut props = game_sim::prop_seats::Shared::take(&mut self.seats.iter_mut().map(|s| &mut s.sim).collect::<Vec<_>>());
        // Two planes or more fly their frames together (N22a1), as the original's level node steps
        // its planes in one dynamics world: every flying seat's pad first, then one step of all
        // their planes, then each seat's markers, in the walk's order.
        let together = flown.len() > 1;
        let mut held: Vec<Held> = Vec::new();
        // Two quads or more step their frames together after the walk (N29), in seat order: every
        // quad's pad at its turn, then one frame of them all among each other.
        let abreast = quads.len() > 1;
        let mut held_quads: Vec<HeldQuad> = Vec::new();
        // S511: the downed riders' wreck bikes among the riding bikes, once the flown planes' frames
        // are done and ahead of every other seat's pass ([`wrecks_among`]).
        let mut wrecked: Option<Vec<game_sim::ridden_wreck::Struck>> = None;
        for (step, &me) in order.iter().enumerate() {
            if wrecked.is_none() && !flying[me] {
                wrecked = Some(wrecks_among(&mut self.seats, &on, &on_all, parked.as_deref(), dt, &mut self.place));
            }
            // P350: a race over several seats is the first's Sim's: the others' riders are told to it
            // before its pass, where theirs left them.
            if me == 0 {
                self.race_guests_in(dt);
            }
            let at = self.seats[me].sim.rider.ride.transform().0[3];
            let firsts: Vec<Vec<game_sim::contact::Contact>> = struck.iter_mut().map(|s| s.get_mut(me).map(std::mem::take).unwrap_or_default()).collect();
            let own = lists.as_mut().map(|l| std::mem::take(&mut l[me]));
            // P350a: the first seat's Sim walks its AI riders' contacts itself and leaves the seats'
            // bump unread, so it has none: written back after its pass, its stale chassis would
            // undo what the AI riders' frames and the race (`race_guests_out`) did.
            let unread = me == 0 && !race_ai(&self.seats).is_empty();
            let wreck_struck = wrecked.as_deref().is_some_and(|w| game_sim::ridden_wreck::struck_on(w, me));
            let mut bump = own.filter(|_| !unread).map(|l| game_sim::rider_contact::struck_first(&firsts, l, at, &self.place)).filter(|l| !l.is_empty() || wreck_struck).map(|l| {
                let phys = seats_phys(&self.seats);
                let mut b = game_sim::rider_contact::bump_riders(&phys, me, l, &self.place);
                let from = self.seats[me].sim.rider.ride.transform().0[3];
                b.planes = flown
                    .iter()
                    .filter_map(|&j| Some(self.seats[j].garage.flight_flown()?.flown(j, from, &self.place)))
                    .chain(driven.iter().filter_map(|&j| self.seats[j].garage.car_up()?.flown(j, from, &self.place)))
                    .chain(quads.iter().filter_map(|&j| self.seats[j].garage.atv_up()?.flown(j, from, &self.place)))
                    // The shared parked cars' bodies, which its resolve pushes (F72).
                    .chain(parked.iter().flatten().enumerate().map(|(k, p)| p.flown(n + k, from, &self.place)))
                    // And the shared parked planes' after them (S494b).
                    .chain(planes.iter().flatten().enumerate().map(|(k, p)| p.flown(n + cars + k, from, &self.place)))
                    // And the shared parked helicopters' after them (S494c).
                    .chain(helis.iter().flatten().enumerate().map(|(k, h)| h.flown(n + fliers + k, from, &self.place)))
                    .collect();
                b
            });
            // A flown plane meets the bikes both ways (N22a, N22b): the mirrors of their strikes on
            // its hull, and the bikes its own rays strike, which it pushes.
            let plane = flown.iter().position(|&j| j == me);
            let mut met = plane.and_then(|k| {
                let m = mirrors.get_mut(k).map(std::mem::take).unwrap_or_default();
                let phys = seats_phys(&self.seats);
                let at = self.seats[me].garage.flight_flown()?.body.position;
                Some(game_sim::rider_contact::met_plane(&phys, me, named_from + k, m, at, &self.place))
            });
            // A driven car meets them by the mirrors of their strikes on its hull (F26), and by its
            // own rays on their bikes, whose chassis its resolve pushes (F76): its place among the
            // bikes' others is its hull's.
            let car = driven.iter().position(|&j| j == me);
            if let Some(j) = car {
                let m = mirrors.get_mut(flown.len() + j).map(std::mem::take).unwrap_or_default();
                let phys = seats_phys(&self.seats);
                let named = named_from + flown.len() + j;
                met = (self.seats[me].garage.car_up().and_then(|c| c.driven.as_ref()))
                    .map(|c| game_sim::rider_contact::met_car(&phys, &on_all, me, named, m, c.body.position, &self.place));
            }
            // A ridden quad the same, by the mirrors on its record (MD179).
            if let Some(j) = quads.iter().position(|&j| j == me) {
                let m = mirrors.get_mut(flown.len() + driven.len() + j).map(std::mem::take).unwrap_or_default();
                let phys = seats_phys(&self.seats);
                met = (self.seats[me].garage.atv_up().and_then(|a| a.quad()))
                    .map(|q| game_sim::rider_contact::met_riders(&phys, m, q.body.position, &self.place));
            }
            let near = riders(&self.seats, &on);
            let rivals = game_sim::rider_contact::rivals_among(&near, me, &self.place);
            let bikes = self.seats[me]
                .garage
                .plane_flown()
                .map(|p| game_sim::rider_contact::plane_bikes(&near, me, p.at, &self.place))
                .unwrap_or_default();
            drop(near);
            if abreast && quads.contains(&me) {
                let seat = &mut self.seats[me];
                let controls = seat.pass_front(dt);
                // The track's path cars at its turn, as a quad alone runs them (Garage::step_among).
                let ride = controls.is_some() && seat.riding;
                if ride {
                    seat.sim.traffic.frame(dt, &mut self.place);
                }
                held_quads.push(HeldQuad { me, controls, ride, met, bump });
                if me == 0 {
                    self.race_guests_out(dt);
                }
                continue;
            }
            if together && flying[me] {
                let seat = &mut self.seats[me];
                let controls = seat.pass_front(dt);
                let ready = controls.as_ref().filter(|_| seat.riding).and_then(|_| seat.garage.ready_plane(&mut seat.sim, dt, &mut self.place, props.as_mut()));
                held.push(Held { me, plane, controls, ready, met, bikes, bump });
                if order.get(step + 1).is_none_or(|&j| !flying[j]) {
                    let cars = parked.as_mut().filter(|_| planes_cars);
                    self.fly_held(dt, &spots, &on, std::mem::take(&mut held), &mut struck, props.as_mut(), cars, &mut resting);
                }
                continue;
            }
            // A downed rider's wreck bike meets a lone flown plane (S276): its search with the hull in
            // its world before the plane's frame, the mirrors on the plane's list, and its step after,
            // which the rider's own pass later in the walk does not repeat.
            // F75a: and the shared parked cars meet a lone flown plane as a Sim's plane lane has them
            // (S486a, S489): their hulls and bodies first in its met, struck by its rays and by the
            // downed wreck bikes it searches, and the cars stepped in its world for its frame. Kept:
            // which cars a wreck bike struck.
            let mut lane: Option<Vec<bool>> = None;
            let downed = match met.as_mut().filter(|_| plane.is_some()) {
                Some(m) => match (flown_among(&mut self.seats, me, &on), parked.as_mut().filter(|c| lone_plane && !c.is_empty())) {
                    ((mut riders, Some(f)), Some(cars)) => {
                        let ins = game_sim::parked_wreck::cars_in_plane(cars, n, f.body.position, &self.place);
                        let (downed, wrecked) = game_sim::wreck_plane::search_downed_parked(&mut riders, f, &ins, dt, &mut self.place, m);
                        for (p, _) in cars.iter_mut().zip(&wrecked).filter(|(_, s)| **s) {
                            p.struck();
                        }
                        m.cars = std::mem::take(cars).into_iter().enumerate().map(|(k, p)| game_sim::car::InPlane::new(p, k)).collect();
                        lane = Some(wrecked);
                        downed
                    }
                    ((mut riders, Some(f)), None) => game_sim::wreck_plane::search_downed(&mut riders, f, dt, &mut self.place, m),
                    _ => game_sim::wreck_plane::Downed::default(),
                },
                None => game_sim::wreck_plane::Downed::default(),
            };
            // S499: and a lone driven car meets them in its world (`CarRide::step_traffic`): handed to
            // its pass in its met, and back after it. Kept: which were awake before.
            let in_car = match (car.filter(|_| lone_car && meets_cars(&self.seats[me])), met.as_mut(), parked.as_mut()) {
                (Some(_), Some(m), Some(cars)) if !cars.is_empty() => Some(game_sim::car::cars_in_car(cars, m)),
                _ => None,
            };
            // S511: the wreck bikes' strikes on its bike, for its step to file on its list.
            if wreck_struck && bump.is_some() {
                self.seats[me].sim.struck_wrecks = wrecked.clone().unwrap_or_default();
            }
            // The first seat's Sim with AI riders walks them itself, and files the strikes on its own
            // players (it and its AI riders) in its own walk's order.
            if unread && let Some(w) = wrecked.as_deref() {
                self.seats[me].sim.struck_wrecks = wrecks_for_first(w, n, race_ai(&self.seats).len());
            }
            let among = vehicle::Among { bump: bump.as_mut(), rivals: &rivals, bikes: &bikes, met: met.as_mut(), props: props.as_mut().map(|p| (p, me)) };
            // F75b: the first seat's Sim walks its AI riders' bikes in its own step, so on the bike the
            // shared cars are lent to it for its pass, held outside it (`Sim::parked_cars_held`): its
            // bikes strike, push and wreck on them there, but the cars were framed above, before
            // every seat's bike, and sleep after them all ([`World::parked_back`]), as a single
            // Sim's step has them. Its downed rider's wreck bike meets them in that step too.
            let lent = unread && self.seats[me].riding && self.seats[me].garage.up == Kind::Bike;
            if lent && let Some(cars) = parked.as_mut() {
                let sim = &mut self.seats[me].sim;
                sim.parked_cars = std::mem::take(cars);
                sim.parked_cars_held = true;
            }
            self.seats[me].pass(dt, &mut self.place, me, &spots, among, parked.as_deref_mut().filter(|_| !lent));
            if lent && let Some(cars) = parked.as_mut() {
                let sim = &mut self.seats[me].sim;
                *cars = std::mem::take(&mut sim.parked_cars);
                sim.parked_cars_held = false;
            }
            if me == 0 {
                self.race_guests_out(dt);
            }
            if let (Some(awake), Some(m), Some(cars)) = (in_car, met.as_mut(), parked.as_mut()) {
                resting = game_sim::car::cars_from_car(cars, m, &awake);
            }
            if let (Some(wrecked), Some(m), Some(cars)) = (lane, met.as_mut(), parked.as_mut()) {
                // The cars back out of its world, its wreck bikes' step after (which leaves the cars'
                // bodies in its wrecks), then what both did written back, and those that stepped to
                // rest put to sleep after the bikes ([`World::parked_back`]), as `Sim::step` has them:
                // one woken this frame too (S510, S515: the original sleeps it on that frame).
                let stepped: Vec<bool> = m.cars.iter().map(|c| c.stepped).collect();
                *cars = std::mem::take(&mut m.cars).into_iter().map(|c| c.parked).collect();
                if let (mut riders, Some(f)) = flown_among(&mut self.seats, me, &on) {
                    game_sim::wreck_plane::step_downed(&mut riders, f, downed, m, dt, &self.place, true);
                    self.seats[me].garage.plane_reposed();
                }
                game_sim::parked_wreck::cars_from_plane(cars, m, &wrecked);
                resting = cars.iter().zip(&stepped).map(|(p, s)| *s && p.machine.at_rest(&p.car)).collect();
            } else if !downed.is_empty()
                && let Some(m) = met.as_mut()
                && let (mut riders, Some(f)) = flown_among(&mut self.seats, me, &on)
            {
                game_sim::wreck_plane::step_downed(&mut riders, f, downed, m, dt, &self.place, true);
                self.seats[me].garage.plane_reposed();
            }
            self.met_after(plane.or(car.map(|j| flown.len() + j)), met, bump.as_ref(), &mut struck);
            // What its resolve did to the shared parked cars, written back (F72, `Sim::parked_pushed`).
            if let (Some(held), Some(b)) = (parked.as_mut(), bump.as_ref()) {
                for f in b.planes.iter().filter(|f| f.seat >= n && f.seat < n + cars) {
                    held[f.seat - n].pushed(f);
                }
            }
            // And to the shared parked planes (S494b).
            if let (Some(ps), Some(b)) = (planes.as_mut(), bump.as_ref()) {
                for f in b.planes.iter().filter(|f| f.seat >= n + cars && f.seat < n + fliers) {
                    ps[f.seat - n - cars].pushed(f);
                }
            }
            // And to the shared parked helicopters (S494c).
            if let (Some(hs), Some(b)) = (helis.as_mut(), bump.as_ref()) {
                for f in b.planes.iter().filter(|f| f.seat >= n + fliers) {
                    hs[f.seat - n - fliers].pushed(f);
                }
            }
        }
        if !held_quads.is_empty() {
            self.quads_held(dt, held_quads, &mut struck);
        }
        // A flying seat's plane is its striker in the set's step (S259); the garage holds it.
        if let Some(p) = props {
            let (mut sims, flights): (Vec<&mut Sim>, Vec<Option<&mut game_sim::flight::Flight>>) =
                self.seats.iter_mut().map(|s| (&mut s.sim, s.garage.flight_flown_mut())).unzip();
            p.finish_flying(&mut sims, flights, dt, &mut self.place);
            for s in &mut self.seats {
                s.garage.plane_reposed();
            }
        }
        if let Some(cars) = parked {
            self.parked_back(cars, &resting);
        }
        if let Some(ps) = planes {
            for s in &mut self.seats {
                s.sim.parked_planes.clone_from(&ps);
            }
        }
        if let Some(hs) = helis {
            for s in &mut self.seats {
                s.sim.parked_helis.clone_from(&hs);
            }
        }
        true
    }
}

/// The order split screen's seats pass in ([`World::simulate`]): the flying seats in seat order
/// (N28), then the driving seats `driven` holds in seat order, then the rest last seat first. A car
/// steps before every rider whatever its seat (F76, F77: R22's level node steps the cars in its
/// dynamics world before any player's update), so a seat-0 car steps before a seat-1 bike.
fn pass_order(flying: &[bool], driven: &[usize]) -> Vec<usize> {
    let n = flying.len();
    (0..n)
        .filter(|&i| flying[i])
        .chain(driven.iter().copied())
        .chain((0..n).rev().filter(|&i| !flying[i] && !driven.contains(&i)))
        .collect()
}

/// P350a: the first seat's AI riders as the other seats meet them: a race over several seats is
/// the first's Sim's (P350), so its AI riders are its players after its human. Every list of the
/// riders [`World::simulate`] walks has them after the seats, so the hulls are named after them.
/// None with one seat, whose Sim meets its own AI riders.
fn race_ai(seats: &[Seat]) -> &[game_sim::Player] {
    match seats {
        [first, _, ..] => &first.sim.others,
        _ => &[],
    }
}

/// S514: what stands in each rider's slot of the node's list (`game_sim::node_order`), in the
/// riders' order [`World::simulate`] walks: every seat's, its wreck bike's while it is up on another
/// machine as while it is down, then the first seat's AI riders' ([`race_ai`]).
fn bike_slots(seats: &[Seat]) -> Vec<game_sim::node_order::Slot> {
    let ai = race_ai(seats).iter().map(|p| game_sim::rider_contact::slot_of(&p.rider));
    seats.iter().map(|s| game_sim::rider_contact::slot_on(&s.sim.rider, s.garage.up != Kind::Bike)).chain(ai).collect()
}

/// Every seat's rider and bike, then the first seat's AI riders' ([`race_ai`]).
fn seats_phys(seats: &[Seat]) -> Vec<(&rider::Rider, &game_sim::phy::Phy)> {
    let ai = race_ai(seats).iter().map(|p| (&p.rider, &*p.phy));
    seats.iter().map(|s| (&s.sim.rider, &*s.sim.phy)).chain(ai).collect()
}

/// [`seats_phys`]'s riders to write a resolve's pushes back to.
fn seats_riders_mut(seats: &mut [Seat]) -> Vec<&mut rider::Rider> {
    let guests = seats.len() > 1;
    let Some((first, rest)) = seats.split_first_mut() else { return Vec::new() };
    let sim = &mut first.sim;
    let mut all = vec![&mut sim.rider];
    all.extend(rest.iter_mut().map(|s| &mut s.sim.rider));
    if guests {
        all.extend(sim.others.iter_mut().map(|p| &mut p.rider));
    }
    all
}

/// S511: every seat's downed rider's wreck bike among the riding bikes, the last seat first, as a
/// Sim's own step ticks its riders' (S502, `Sim::wreck_meets_riders`): ahead of every bike's frame and
/// after the flown planes', every seat's bike and the first seat's AI riders' (`on_all`) where they
/// stand. A seat in the ride on its bike (`on`) only, and one in reach of a shared parked car is left
/// to the parked cars' lane in its pass (F75). What their rays put on each seat's record, by seat.
fn wrecks_among(
    seats: &mut [Seat],
    on: &[bool],
    on_all: &[bool],
    parked: Option<&[game_sim::car::Parked]>,
    dt: F,
    place: &mut dyn sim_world::World,
) -> Vec<game_sim::ridden_wreck::Struck> {
    let n = seats.len();
    let mut wrecked = Vec::new();
    for i in (0..n).rev().filter(|&i| on[i]) {
        let reach = {
            let rider = &seats[i].sim.rider;
            let by_cars = |c: &game_sim::ride::Crash| game_sim::ridden_wreck::by_parked(parked.unwrap_or(&[]), n, c.bike.origin(), &*place);
            if rider.crash.as_ref().is_none_or(by_cars) {
                continue;
            }
            let phys = seats_phys(seats);
            game_sim::ridden_wreck::wreck_reaches(&phys, on_all, i, &*place)
        };
        if let Some(s) = reach.and_then(|r| game_sim::ridden_wreck::wreck_meets(&mut seats[i].sim.rider, i, r, dt, place)) {
            wrecked.push(s);
        }
    }
    wrecked
}

/// S511: [`wrecks_among`]'s strikes as the first seat's Sim numbers its players: its own rider, then
/// its `ai` AI riders, which [`seats_phys`] puts after the `seats`. Only those that struck one of them.
fn wrecks_for_first(wrecked: &[game_sim::ridden_wreck::Struck], seats: usize, ai: usize) -> Vec<game_sim::ridden_wreck::Struck> {
    wrecked
        .iter()
        .map(|s| {
            let at = |j: usize| s.mirrors.get(j).cloned().unwrap_or_default();
            let mirrors = std::iter::once(at(0)).chain((0..ai).map(|k| at(seats + k))).collect();
            game_sim::ridden_wreck::Struck { by: s.by.clone(), mirrors }
        })
        .filter(|s| s.mirrors.iter().any(|m| !m.is_empty()))
        .collect()
}

/// Seat `me`'s flown plane and the riders of the other seats `on` holds in the ride (S276,
/// [`game_sim::wreck_plane`]): the downed among them meet the plane.
fn flown_among<'s>(seats: &'s mut [Seat], me: usize, on: &[bool]) -> (Vec<&'s mut rider::Rider>, Option<&'s mut game_sim::flight::Flight>) {
    let mut flight = None;
    let mut riders = Vec::new();
    for (j, s) in seats.iter_mut().enumerate() {
        if j == me {
            flight = s.garage.flight_flown_mut();
        } else if on[j] {
            riders.push(&mut s.sim.rider);
        }
    }
    (riders, flight)
}

/// **A flying seat's pass, held at its plane's frame** (N22a1): what [`World::fly_held`] needs to
/// fly it with the other planes and finish the seat's pass.
struct Held {
    me: usize,
    /// Its place among the flown planes.
    plane: Option<usize>,
    controls: Option<Controls>,
    ready: Option<vehicle::Readied>,
    met: Option<game_sim::flight::Met>,
    bikes: Vec<game_sim::flight_search::Bike>,
    bump: Option<game_sim::rider_contact::Bump>,
}

/// **A quad seat's pass, held for the quads' frame together** (N29, [`World::quads_held`]).
struct HeldQuad {
    me: usize,
    controls: Option<Controls>,
    /// Whether its quad steps: a seat frozen on this pass (Start) does not.
    ride: bool,
    met: Option<game_sim::flight::Met>,
    bump: Option<game_sim::rider_contact::Bump>,
}

impl<P: sim_world::World> World<P> {
    /// The quad seats' held passes finished (N29): their quads stepped one frame together
    /// ([`vehicle::quads_abreast`], in seat order, each among the others and the bikes that struck
    /// its hull), then each seat's clips and wreck count, its fader, and its bike's bumps handed on.
    fn quads_held(&mut self, dt: F, held: Vec<HeldQuad>, struck: &mut [Vec<Vec<game_sim::contact::Contact>>]) {
        {
            let mut quads = Vec::new();
            for (i, s) in self.seats.iter_mut().enumerate() {
                let Some(h) = held.iter().find(|h| h.me == i && h.ride) else { continue };
                let Some(controls) = h.controls else { continue };
                if let Some(a) = s.garage.atv_up_mut().and_then(|a| a.abreast(controls, i, h.met.as_ref())) {
                    quads.push(a);
                }
            }
            vehicle::quads_abreast(&mut quads, dt, &mut self.place);
        }
        for h in held {
            let HeldQuad { me, controls, ride, bump, .. } = h;
            let Some(controls) = controls else { continue };
            let seat = &mut self.seats[me];
            if ride && let Some(a) = seat.garage.atv_up_mut() {
                a.abreast_after(dt);
            }
            seat.pass_back(dt, me, controls, None);
            self.met_after(None, None, bump.as_ref(), struck);
        }
    }

    /// P350: the other seats' riders told to the first seat's race before its pass, as its own
    /// players' bikes tell their cards after their frames ([`game_sim::race::CardFeed::of`]), and each
    /// that rode its bike this pass counted on its card's tracker as a player's bike counts in its
    /// Sim's step (S319). Nothing without a race, or with the first seat alone. Its AI riders'
    /// avoidance is told their bikes too, race or not, as the original's walk holds every bike (F79,
    /// [`game_sim::Sim::ridden_guests`]); with the first seat alone that list is emptied.
    fn race_guests_in(&mut self, dt: F) {
        let (first, rest) = self.seats.split_first_mut().expect("a seat");
        let players = first.sim.players();
        // F79: and their avoidance's scene walks the other seats' bikes after the Sim's own players'.
        first.sim.ridden_guests = match first.sim.ai {
            Some(_) => rest.iter().filter_map(|s| game_sim::ai::Ridden::of(&s.sim.rider)).collect(),
            None => Vec::new(),
        };
        // P350a: the AI riders' brains read the other seats off cards after the Sim's own players',
        // each its race player (`race_player`), as the Sim's last feed left theirs; its next feed
        // drops them again (`ai::Lane::feed_cards`).
        if let Some(lane) = first.sim.ai.as_deref_mut().filter(|l| !rest.is_empty() && l.cards.len() >= players) {
            let kept: Vec<game_sim::ai::Other> = lane.cards.drain(players..).collect();
            for (k, s) in rest.iter().enumerate() {
                let card = kept.get(k).copied().unwrap_or(game_sim::ai::Other::FRESH);
                lane.cards.push(card.fed(&s.sim.rider));
            }
        }
        let Some(race) = first.sim.race.as_deref_mut().filter(|_| !rest.is_empty()) else { return };
        let laps = race.laps.is_some();
        race.guests = rest.iter().map(|s| game_sim::race::CardFeed::of(&s.sim.rider, &mut self.place, laps)).collect();
        race.guests_did = game_sim::race::Frame::default();
        if let Some(l) = race.laps.as_deref_mut() {
            for (k, s) in rest.iter().enumerate().filter(|(_, s)| !s.waiting && s.riding && s.garage.up == Kind::Bike) {
                let r = &s.sim.rider;
                let b = game_sim::race::BikeCounts { preload_timer: r.ride.air.preload_timer, clutch: s.hands.clutch, wreck_entries: r.state.entries };
                // S386: the odometer reads the bike as its frame left it, this pass's dt on.
                l.ride(race_player(k + 1, players), dt, game_sim::race::odometer_speed(&r.ride));
                l.bike(race_player(k + 1, players), b);
            }
        }
    }

    /// P350: what the first seat's race did to the other seats' riders on its pass, done to their
    /// bikes as its Sim does to its own: a caught rider thrown back with the penalty on its card, the
    /// start's step, and the drop's release.
    fn race_guests_out(&mut self, dt: F) {
        let (first, rest) = self.seats.split_first_mut().expect("a seat");
        let Some(race) = first.sim.race.as_deref_mut() else { return };
        let did = std::mem::take(&mut race.guests_did);
        for (g, hit) in did.caught {
            let Some(s) = rest.get_mut(g) else { continue };
            println!("race: gate caught player {}", g + 2);
            game_sim::race::push(&mut s.sim.rider.ride.chassis, hit.push);
            s.sim.rider.score.gate_penalty = hit.penalty - dt;
        }
        for s in rest.iter_mut() {
            if let Some(step) = did.start {
                step.apply(&mut s.sim.rider.ride.chassis);
            }
            if did.dropped {
                game_sim::race::release(&mut s.sim.rider.ride.chassis);
            }
        }
        if did.dropped {
            for (k, s) in rest.iter().enumerate() {
                let at = s.sim.rider.ride.transform().0[3];
                println!("race: player {} at {:.2},{:.2},{:.2} at the drop", k + 2, at.x(), at.y(), at.z());
            }
        }
    }

    /// F72: the parked cars out of the seats for a pass of several, one copy for them all: seat 0's,
    /// which every seat holds between passes ([`World::parked_back`]); the others' are dropped. A
    /// lone seat's Sim steps its own (S485, `Sim::step`): `None` then. The first seat's AI riders
    /// meet the shared copy inside its Sim's step, lent to it for its pass (F75b, [`race_ai`]); AI
    /// riders in any later seat's Sim, which no pass lends them, keep every seat's own: `None` too.
    fn parked_out(&mut self) -> Option<Vec<game_sim::car::Parked>> {
        if self.seats.len() < 2 || self.seats[0].sim.parked_cars.is_empty() || self.seats[1..].iter().any(|s| !s.sim.others.is_empty()) {
            return None;
        }
        for s in &mut self.seats[1..] {
            s.sim.parked_cars.clear();
        }
        Some(std::mem::take(&mut self.seats[0].sim.parked_cars))
    }

    /// S494b: the parked planes out of the seats for a pass of several, as [`World::parked_out`] the
    /// cars: seat 0's, which every seat holds between passes; `None` when that one does not share them.
    /// The others' are dropped either way: while any seat has AI riders, seat 0's Sim steps its own
    /// copy, which its AI riders' bikes meet, and a copy in each seat would drift apart.
    fn planes_out(&mut self) -> Option<Vec<game_sim::flight::Flight>> {
        if self.seats.len() < 2 {
            return None;
        }
        for s in &mut self.seats[1..] {
            s.sim.parked_planes.clear();
        }
        if self.seats[0].sim.parked_planes.is_empty() || self.seats.iter().any(|s| !s.sim.others.is_empty()) {
            return None;
        }
        Some(std::mem::take(&mut self.seats[0].sim.parked_planes))
    }

    /// S494c: the parked helicopters out of the seats for a pass of several, as [`World::planes_out`]
    /// the planes: seat 0's, which every seat holds between passes; `None` when that one does not
    /// share them. The others' are dropped either way, as the planes' are.
    fn helis_out(&mut self) -> Option<Vec<game_sim::parked_heli::ParkedHeli>> {
        if self.seats.len() < 2 {
            return None;
        }
        for s in &mut self.seats[1..] {
            s.sim.parked_helis.clear();
        }
        if self.seats[0].sim.parked_helis.is_empty() || self.seats.iter().any(|s| !s.sim.others.is_empty()) {
            return None;
        }
        Some(std::mem::take(&mut self.seats[0].sim.parked_helis))
    }

    /// F72: the shared parked cars back in every seat after the pass, those that stepped to rest
    /// asleep (S486, `Sim::parked_cars_sleep`); when one sleeps, every seat's AI riders' hulls stand
    /// where they now rest (`Sim::park_cars`).
    fn parked_back(&mut self, mut cars: Vec<game_sim::car::Parked>, resting: &[bool]) {
        let mut slept = false;
        for (p, _) in cars.iter_mut().zip(resting).filter(|(_, r)| **r) {
            p.sleep();
            slept = true;
        }
        for s in &mut self.seats {
            if slept {
                // The parked fliers' hulls after the cars' (F80) kept.
                if let Some(parked) = game_sim::Sim::parked_over(&s.sim.parked, &cars) {
                    s.sim.parked = parked;
                }
                s.sim.parked_cars.clone_from(&cars);
            } else {
                s.sim.parked_cars.clone_from(&cars);
            }
        }
    }

    /// What a seat's pass leaves for the others (N22a, N22b): its plane's pushes on the riders'
    /// bikes and the mirrors of its strikes for their lists, and its bike's bumps. A driven car's
    /// the same as a plane's (F76), `plane` then its place in `struck`.
    fn met_after(
        &mut self,
        plane: Option<usize>,
        met: Option<game_sim::flight::Met>,
        bump: Option<&game_sim::rider_contact::Bump>,
        struck: &mut [Vec<Vec<game_sim::contact::Contact>>],
    ) {
        if let (Some(k), Some(m)) = (plane, met) {
            let mut all = seats_riders_mut(&mut self.seats);
            game_sim::rider_contact::pushed_riders(&mut all, &m);
            struck[k] = m.struck;
        }
        if let Some(b) = bump {
            let mut all = seats_riders_mut(&mut self.seats);
            game_sim::rider_contact::bumped_riders(&mut all, b);
            // The shared parked cars after the seats' (F72) are the caller's.
            let seats = self.seats.len();
            for f in b.planes.iter().filter(|f| f.seat < seats) {
                self.seats[f.seat].garage.hull_pushed(f);
            }
        }
    }

    /// The flying seats' held passes finished (N22a1): their readied planes flown in one
    /// [`vehicle::fly_together`], in the walk's order, then each seat's settle, markers and fader,
    /// and what its plane met handed on ([`World::met_after`]). Among the seats' one prop set
    /// (S259a) the planes strike it, each named by its seat. The downed riders of the seats `on` holds
    /// in the ride meet them (S276a, [`game_sim::wreck_plane::search_downed_by`]): each wreck bike
    /// searched with every plane's hull before the frame and stepped with every plane's body after,
    /// which the rider's own pass later in the walk does not repeat.
    ///
    /// F75a1: the shared parked `cars` meet them as a lone plane's frame has them (F75a, S489): each
    /// car's hull and body first in every plane's met, struck by every plane's rays and by the
    /// downed wreck bikes, and the cars, handed to the first plane's met, stepped in the planes' one
    /// world ([`game_sim::flight::frames_together`]); then back, `resting` saying which went to rest.
    #[allow(clippy::too_many_arguments)]
    fn fly_held(
        &mut self,
        dt: F,
        spots: &[Spot],
        on: &[bool],
        mut held: Vec<Held>,
        struck: &mut [Vec<Vec<game_sim::contact::Contact>>],
        mut props: Option<&mut game_sim::prop_seats::Shared>,
        mut cars: Option<&mut Vec<game_sim::car::Parked>>,
        resting: &mut Vec<bool>,
    ) {
        let n = self.seats.len();
        {
            let mut seats: Vec<Option<&mut Seat>> = self.seats.iter_mut().map(Some).collect();
            let mut tables = None;
            let mut fleet = Vec::new();
            let mut flown = Vec::new();
            for h in held.iter_mut().filter(|h| h.ready.is_some()) {
                let Some(seat) = seats[h.me].take() else { continue };
                let Some(flight) = seat.garage.readied_flight() else { continue };
                tables.get_or_insert_with(|| seat.sim.tables.clone());
                let pad = h.ready.as_ref().expect("filtered on ready").pad;
                fleet.push(game_sim::flight::Fly { flight, pad, met: h.met.as_mut(), bikes: &h.bikes });
                flown.push(h.me);
            }
            let mut riders: Vec<&mut rider::Rider> =
                seats.iter_mut().zip(on).filter(|&(_, &o)| o).filter_map(|(s, _)| Some(&mut s.take()?.sim.rider)).collect();
            let (planes, mut mets): (Vec<&game_sim::flight::Flight>, Vec<&mut game_sim::flight::Met>) = fleet
                .iter_mut()
                .filter_map(|f| {
                    let game_sim::flight::Fly { flight, met, .. } = f;
                    Some((&**flight, met.as_deref_mut()?))
                })
                .unzip();
            // Kept: which cars a wreck bike struck.
            let mut lane: Option<Vec<bool>> = None;
            let downed = match cars.as_deref_mut().filter(|c| !c.is_empty() && !mets.is_empty()) {
                Some(cars) => {
                    let ins: Vec<Vec<game_sim::wreck_plane::ParkedIn>> =
                        planes.iter().map(|p| game_sim::parked_wreck::cars_in_plane(cars, n, p.body.position, &self.place)).collect();
                    let (downed, wrecked) = game_sim::wreck_plane::search_downed_parked_by(&mut riders, &planes, &ins, dt, &mut self.place, &mut mets);
                    for (p, _) in cars.iter_mut().zip(&wrecked).filter(|(_, s)| **s) {
                        p.struck();
                    }
                    mets[0].cars = std::mem::take(cars).into_iter().enumerate().map(|(k, p)| game_sim::car::InPlane::new(p, k)).collect();
                    lane = Some(wrecked);
                    downed
                }
                None => game_sim::wreck_plane::search_downed_by(&mut riders, &planes, dt, &mut self.place, &mut mets),
            };
            drop((planes, mets));
            if let Some(tables) = tables {
                // In the set's pass (B34a): a prop a plane wakes searches at once.
                let (props, movers) = match props.as_deref_mut().map(|p| p.set_in()) {
                    Some((set, movers)) => (Some((set, &flown[..])), movers),
                    None => (None, None),
                };
                vehicle::fly_together_in(dt, &mut fleet, &mut self.place, &tables.ride, props, movers);
            }
            if !downed.is_empty() {
                let (mut planes, mut mets): (Vec<&mut game_sim::flight::Flight>, Vec<&mut game_sim::flight::Met>) = fleet
                    .iter_mut()
                    .filter_map(|f| {
                        let game_sim::flight::Fly { flight, met, .. } = f;
                        Some((&mut **flight, met.as_deref_mut()?))
                    })
                    .unzip();
                game_sim::wreck_plane::step_downed_by(&mut riders, &mut planes, downed, &mut mets, dt, &self.place, true);
            }
            // The cars back out of the planes' world after the wreck bikes' step (which leaves the
            // cars' bodies in the first met's wrecks), what the frame did written back, every car any
            // plane's rays struck woken, and those that stepped to rest put to sleep after the bikes
            // ([`World::parked_back`]), as the lone plane's pass has them: one woken this frame too
            // (S515).
            match (lane, cars) {
                (Some(wrecked), Some(cars)) => {
                    let mut mets: Vec<&mut game_sim::flight::Met> = fleet.iter_mut().filter_map(|f| f.met.as_deref_mut()).collect();
                    let stepped: Vec<bool> = mets[0].cars.iter().map(|c| c.stepped).collect();
                    *cars = std::mem::take(&mut mets[0].cars).into_iter().map(|c| c.parked).collect();
                    game_sim::parked_wreck::cars_from_plane(cars, mets[0], &wrecked);
                    for m in &mets[1..] {
                        for (p, _) in cars.iter_mut().zip(&m.hit).filter(|(_, h)| !h.is_empty()) {
                            p.struck();
                        }
                    }
                    *resting = cars.iter().zip(&stepped).map(|(p, s)| *s && p.machine.at_rest(&p.car)).collect();
                }
                // No plane flew to meet them: framed on their own, as a pass with no lone plane has
                // them, among the seats' one prop set (B109).
                (None, Some(cars)) => {
                    let t = &self.seats[0].sim.tables.ride;
                    let mut set = props.map(|p| p.set_mut());
                    *resting = cars.iter_mut().map(|p| p.frame_among(&mut self.place, dt, &t.acos, &t.curve, set.as_deref_mut())).collect();
                }
                _ => {}
            }
        }
        for h in held {
            let Held { me, plane, controls, ready, met, bump, .. } = h;
            let Some(controls) = controls else { continue };
            let seat = &mut self.seats[me];
            let mut did = None;
            if let Some(ready) = ready {
                (seat.said, did) = seat.garage.settle_plane(&mut seat.sim, me, spots, &mut self.place, seat.markers, ready);
            }
            seat.pass_back(dt, me, controls, did);
            self.met_after(plane, met, bump.as_ref(), struck);
        }
    }
}

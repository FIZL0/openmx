#[cfg(test)]
mod split_contact {
    //! N22, S224: split screen's seats meet as online's do — their bikes push apart, and a rider
    //! under another jousts.
    use super::{Controls, Garage, Kind, PADS, PageShade, Report, Seat, World};
    use game_sim::tick::Game;
    use game_sim::rider::Rider;
    use game_sim::world::Flat;
    use game_sim::{Input, Sim};
    use ps2_float::{F, Vf};

    const DT: F = F(game_sim::tick::DeltaTime::CAP_30);

    fn seat(sim: Sim) -> Seat {
        Seat {
            reports: [Report::idle(); PADS],
            sim,
            garage: Garage::new(Kind::Bike, None).unwrap(),
            riding: true,
            start_freezes: false,
            waiting: false,
            paused: false,
            said: Default::default(),
            inverted: false,
            hands: Controls::default(),
            teleported: false,
            clears: 0,
            markers: false,
            together: false,
            preload: None,
            shade: PageShade::default(),
        }
    }

    /// A rider on the stock bike at `at`, moving at `vel`, wrecks on but for the airborne clause:
    /// placed in the air, the stand-in bike's answers `NoseDive` on its first frame (`Sim::new` says
    /// why), and a landing clause's wreck is asked before the hit (S191a).
    fn rider_at(at: Vf, vel: Vf) -> Sim {
        let mut sim = Sim::new(0x5354);
        let mounts = game_sim::stock::mounts(&sim.phy);
        sim.rider = Rider::new(&sim.phy, mounts, at, game_sim::stock::FACING, Default::default());
        sim.rider.sense.wrecks_enabled = true;
        sim.rider.sense.air_wrecks = false;
        sim.rider.ride.chassis.vel = vel;
        sim
    }

    fn split(sims: Vec<Sim>) -> World<Flat> {
        World { place: Flat::default(), seats: sims.into_iter().map(seat).collect(), tape: None, played_dt: None, bike_order: Default::default() }
    }

    /// `game-sim/tests/ride.rs`'s stack, one seat each: the lower rider's head ray strikes the body
    /// of the one above, who is higher by more than `JoustWreckHeight`, and it comes off with the
    /// original's joust (reason 7) on the first pass. With the upper seat waiting for its pad, its
    /// bike is in nobody's world and the lower rider rides on.
    #[test]
    fn a_split_rider_under_another_jousts() {
        let s = game_sim::stock::SPAWN;
        let joust = Some(game_sim::trick::Wreck::from(game_sim::air::Wreck::Joust));
        let two = || {
            split(vec![
                rider_at(Vf::new(s.x(), s.y() + 3.0, s.z(), 1.0), Vf::new(0.0, 0.0, 0.0, 0.0)),
                rider_at(s, Vf::new(1.0, 0.0, 2.0, 0.0)),
            ])
        };
        let mut world = two();
        world.simulate(DT, Input::default(), &mut Default::default());
        assert_eq!(world.seats[1].said.wreck, joust, "the lower seat");
        assert_ne!(world.seats[0].said.wreck, joust, "the upper seat has nobody above");
        let mut world = two();
        world.seats[0].waiting = true;
        world.simulate(DT, Input::default(), &mut Default::default());
        assert_ne!(world.seats[1].said.wreck, joust, "nobody above a seat whose pad is out");
    }

    /// `netplay.rs`'s pair: two seats 1.5 ft apart with the disc's bike collision files push apart
    /// in split screen as online, where the same two without the files stay where they stood.
    #[test]
    fn split_riders_push_apart() {
        use game_render::disc::Disc;
        use game_sim::bike_col::{self, BikeCol};
        let Ok(mut disc) = Disc::open_configured() else {
            eprintln!("skipped: no disc configured");
            return;
        };
        let res = disc.res("Tracks\\free09_ss_2.res").expect("the split track's archive");
        let read = |name: String| res.read_suffix(&name).unwrap_or_else(|e| panic!("{e}"));
        let col = std::sync::Arc::new(
            BikeCol::load(&read(bike_col::rays_file(bike_col::MODEL)), &read(bike_col::shape_file(bike_col::MODEL)))
                .expect("the bike's collision files"),
        );
        let bikes: Vec<String> =
            disc.entries().iter().map(|e| e.name.clone()).filter(|n| n.to_ascii_lowercase().starts_with("bike\\")).collect();
        let phy = bikes.iter().find_map(|b| disc.res(b).ok()?.read_suffix("race125p.phy").ok()).expect("race125p.phy");
        let tables = game_sim::ride::Tables::build();
        let phy = game_sim::phy::Phy::read_bytes(&phy, &tables.curve);
        let s = game_sim::stock::SPAWN;
        let ride = |files: bool| {
            let sims = (0..2)
                .map(|i| {
                    let mut sim = Sim::new(0x5378);
                    std::sync::Arc::make_mut(&mut sim.phy).collisions = phy.collisions;
                    let mounts = game_sim::stock::mounts(&sim.phy);
                    let at = Vf::new(s.x() + 1.5 * i as f32, s.y(), s.z(), 1.0);
                    sim.rider = Rider::new(&sim.phy, mounts, at, game_sim::stock::FACING, Default::default());
                    sim.rider.sense.wrecks_enabled = false;
                    if files {
                        sim.rider.carries_bike_col(std::sync::Arc::clone(&col));
                    }
                    sim
                })
                .collect();
            let mut world = split(sims);
            for _ in 0..30 {
                world.simulate(DT, Input::default(), &mut Default::default());
            }
            let gap = world.seats[1].sim.rider.ride.position().x() - world.seats[0].sim.rider.ride.position().x();
            (world.seats[1].sim.rider.ride.chassis.clone(), gap)
        };
        let ((pushed, gap), (alone, still)) = (ride(true), ride(false));
        assert_ne!(pushed, alone, "side by side with the files, the riders push apart");
        assert!(gap > still, "the gap {gap} is no wider than {still} without the files");
    }

    /// S514: split screen's seats are a Sim each, and the riders' list order is kept across them:
    /// after the first seat's put-back the second seat's bike is searched first, as the original's
    /// node holds it; the second seat leaving for another machine and coming back is a put-back too.
    #[test]
    fn a_split_put_back_searches_the_second_seat_first() {
        use game_render::disc::Disc;
        use game_sim::bike_col::{self, BikeCol};
        let Ok(mut disc) = Disc::open_configured() else {
            eprintln!("skipped: no disc configured");
            return;
        };
        let res = disc.res("Tracks\\free09_ss_2.res").expect("the split track's archive");
        let read = |name: String| res.read_suffix(&name).unwrap_or_else(|e| panic!("{e}"));
        let col = std::sync::Arc::new(
            BikeCol::load(&read(bike_col::rays_file(bike_col::MODEL)), &read(bike_col::shape_file(bike_col::MODEL)))
                .expect("the bike's collision files"),
        );
        let s = game_sim::stock::SPAWN;
        let sims = (0..2)
            .map(|i| {
                let mut sim = rider_at(Vf::new(s.x() + 40.0 * i as f32, s.y(), s.z(), 1.0), Vf::new(0.0, 0.0, 0.0, 0.0));
                sim.rider.sense.wrecks_enabled = false;
                sim.rider.carries_bike_col(std::sync::Arc::clone(&col));
                sim
            })
            .collect();
        let mut world = split(sims);
        world.simulate(DT, Input::default(), &mut Default::default());
        assert_eq!(world.bike_order.of(2), [0, 1], "a fresh session searches in seat order");
        // the first seat down, then put back
        world.seats[0].sim.rider.state.wreck = Some(game_sim::trick::Wreck(5));
        world.bike_order.follow(&super::bike_slots(&world.seats));
        assert_eq!(world.bike_order.of(2), [0, 1], "the wreck bike stands in the bike's slot");
        world.seats[0].sim.rider.state.wreck = None;
        world.simulate(DT, Input::default(), &mut Default::default());
        assert_eq!(world.bike_order.of(2), [1, 0], "after the first seat's put-back");
        world.simulate(DT, Input::default(), &mut Default::default());
        assert_eq!(world.bike_order.of(2), [1, 0], "riding on keeps it");
        // the second seat up on another machine and back
        world.seats[1].garage.up = Kind::Buggy;
        world.bike_order.follow(&super::bike_slots(&world.seats));
        assert_eq!(world.bike_order.of(2), [1, 0], "up on the buggy, its slot is held");
        world.seats[1].garage.up = Kind::Bike;
        world.simulate(DT, Input::default(), &mut Default::default());
        assert_eq!(world.bike_order.of(2), [0, 1], "back on the bike: on the end");
    }

    /// P350a: a race's AI riders are players in the first seat's Sim, and the other seats meet them
    /// as they meet each other: seat 1's rider 1.5 ft from the first seat's second player (its human
    /// far off) is pushed away from it with the bike collision files, and stays where it stood without.
    #[test]
    fn a_split_seat_meets_the_first_seats_ai_rider() {
        use game_render::disc::Disc;
        use game_sim::bike_col::{self, BikeCol};
        let Ok(mut disc) = Disc::open_configured() else {
            eprintln!("skipped: no disc configured");
            return;
        };
        let res = disc.res("Tracks\\free09_ss_2.res").expect("the split track's archive");
        let read = |name: String| res.read_suffix(&name).unwrap_or_else(|e| panic!("{e}"));
        let col = std::sync::Arc::new(
            BikeCol::load(&read(bike_col::rays_file(bike_col::MODEL)), &read(bike_col::shape_file(bike_col::MODEL)))
                .expect("the bike's collision files"),
        );
        let bikes: Vec<String> =
            disc.entries().iter().map(|e| e.name.clone()).filter(|n| n.to_ascii_lowercase().starts_with("bike\\")).collect();
        let phy = bikes.iter().find_map(|b| disc.res(b).ok()?.read_suffix("race125p.phy").ok()).expect("race125p.phy");
        let tables = game_sim::ride::Tables::build();
        let phy = game_sim::phy::Phy::read_bytes(&phy, &tables.curve);
        let s = game_sim::stock::SPAWN;
        let ride = |files: bool| {
            let rider = |sim: &Sim, dx: f32| {
                let mounts = game_sim::stock::mounts(&sim.phy);
                let at = Vf::new(s.x() + dx, s.y(), s.z(), 1.0);
                let mut r = Rider::new(&sim.phy, mounts, at, game_sim::stock::FACING, Default::default());
                r.sense.wrecks_enabled = false;
                if files {
                    r.carries_bike_col(std::sync::Arc::clone(&col));
                }
                r
            };
            let sim = || {
                let mut sim = Sim::new(0x5378);
                std::sync::Arc::make_mut(&mut sim.phy).collisions = phy.collisions;
                sim
            };
            let mut first = sim();
            first.rider = rider(&first, 60.0);
            let ai = rider(&first, 0.0);
            first.add_player((*first.phy).clone(), ai);
            let mut second = sim();
            second.rider = rider(&second, 1.5);
            let mut world = split(vec![first, second]);
            for _ in 0..30 {
                world.simulate(DT, Input::default(), &mut Default::default());
            }
            let gap = world.seats[1].sim.rider.ride.position().x() - world.seats[0].sim.others[0].rider.ride.position().x();
            (world.seats[1].sim.rider.ride.chassis.clone(), gap)
        };
        let ((pushed, gap), (alone, still)) = (ride(true), ride(false));
        assert_ne!(pushed, alone, "beside the AI rider with the files, seat 1's rider is pushed");
        assert!(gap > still, "the gap {gap} is no wider than {still} without the files");
    }

    /// N22a1: split screen's planes meet as online's do (`netplay.rs`'s
    /// `two_online_planes_strike_each_other`): seat 1 flies level at seat 2's plane, which flies back
    /// at it, high over the ground, and the two strike each other's hulls and are held apart. With
    /// seat 2 waiting for its pad, its plane is in nobody's world and seat 1's flies on past where
    /// it was held.
    #[test]
    fn split_planes_strike_each_other() {
        use game_render::disc::Disc;
        use game_sim::flight_search::{self, PLANES, Rays};
        let Ok(mut disc) = Disc::open_configured() else {
            eprintln!("skipped: no disc configured");
            return;
        };
        let name = disc.entries().iter().find(|e| e.name.eq_ignore_ascii_case("machine.res")).expect("machine.res").name.clone();
        let res = disc.res(&name).expect("machine.res");
        let plane = game_sim::phy::Plane::read_bytes(&res.read_suffix(game_sim::phy::BIPLANE_PHY).expect("biplane.phy"));
        let rays = game_sim::track::Rays::parse(&res.read_suffix(flight_search::BIPLANE_RAYS).expect("biplanem.col")).expect("its rays");
        let hull = game_sim::track::Mesh::parse(&res.read_suffix(game_sim::flight::HULL).expect("biplanef.col")).expect("its hull");
        let flight = game_sim::flight::Flight::new(&plane).with_rays(Rays::of(&rays)).with_hull(hull);
        let fly = |seat_two: bool| {
            let tables = game_sim::ride::Tables::build();
            let at = |z: f32, v: f32| {
                let mut f = flight.clone();
                f.place(Vf::new(0.0, 200.0, z, 1.0), Vf::new(0.0, 0.0, v.signum(), 0.0), &tables.acos);
                f.body.velocity = Vf::new(0.0, 0.0, v, 1.0);
                let mut s = seat(Sim::new(0x2a1));
                // the garage takes the flight as online's follows a seat's (N17)
                s.sim.plane = Some(f);
                s.garage.follow(&s.sim);
                s.sim.plane = None;
                s
            };
            let mut world = World { place: Flat::default(), seats: vec![at(0.0, 120.0), at(80.0, -120.0)], tape: None, played_dt: None, bike_order: Default::default() };
            world.seats[1].waiting = !seat_two;
            let mut struck = [None, None];
            for _ in 0..20 {
                world.simulate(DT, Input::default(), &mut Default::default());
                for (s, seat) in world.seats.iter().enumerate() {
                    struck[s] = struck[s].or(seat.garage.flight_flown().unwrap().record.struck);
                }
            }
            let z: Vec<f32> = world.seats.iter().map(|s| s.garage.flight_flown().unwrap().body.position.z()).collect();
            (z, struck)
        };
        let (z, struck) = fly(true);
        assert!(struck.iter().all(|s| s.is_some_and(|s| s >= PLANES)), "the planes' records struck {struck:?}, not each other");
        assert!(z[0] < z[1], "the planes flew through each other: z {z:?}");
        let (away, struck) = fly(false);
        assert_eq!(struck[0], None, "nothing was struck");
        assert!(away[0] > z[0] + 30.0, "seat 1's plane stopped at z {} with no plane in its way (held at {})", away[0], z[0]);
    }

    /// F77: a seat's car steps before every rider whatever its seat, as R22's node steps its cars
    /// before the player updates: seat 0's car ahead of seat 1's bike, which the bikes' last-first
    /// walk alone would have passed first; the planes still lead in seat order.
    #[test]
    fn a_car_steps_before_every_bike_whatever_its_seat() {
        assert_eq!(super::pass_order(&[false, false], &[0]), [0, 1]);
        assert_eq!(super::pass_order(&[false, false], &[1]), [1, 0]);
        assert_eq!(super::pass_order(&[false, false], &[]), [1, 0]);
        assert_eq!(super::pass_order(&[false, false, false], &[0, 2]), [0, 2, 1]);
        assert_eq!(super::pass_order(&[false, true, false], &[0]), [1, 0, 2]);
        assert_eq!(super::pass_order(&[true, false, true, false], &[3]), [0, 2, 3, 1]);
    }

    /// F26: a split-screen bike meets the other seat's car as it meets a flown plane (N22a). Seat 1
    /// takes the buggy where its bike stands, 25 ft up seat 0's way and facing along it, and leaves
    /// it parked; seat 0's bike rolls into its tail at 30 ft/s. Its body rays strike the car's hull (`buggyf.col`):
    /// the bike is stopped short of where it rolls on to through a car with no hull, and its
    /// resolve pushes the car along its way, where the car with no hull stands still.
    #[test]
    fn a_split_bike_is_stopped_by_the_other_seats_car() {
        use game_render::disc::Disc;
        use game_sim::bike_col::{self, BikeCol};
        let Ok(mut disc) = Disc::open_configured() else {
            eprintln!("skipped: no disc configured");
            return;
        };
        let res = disc.res("Tracks\\free09_ss_2.res").expect("the split track's archive");
        let read = |name: String| res.read_suffix(&name).unwrap_or_else(|e| panic!("{e}"));
        let col = std::sync::Arc::new(
            BikeCol::load(&read(bike_col::rays_file(bike_col::MODEL)), &read(bike_col::shape_file(bike_col::MODEL)))
                .expect("the bike's collision files"),
        );
        let bikes: Vec<String> =
            disc.entries().iter().map(|e| e.name.clone()).filter(|n| n.to_ascii_lowercase().starts_with("bike\\")).collect();
        let phy = bikes.iter().find_map(|b| disc.res(b).ok()?.read_suffix("race125p.phy").ok()).expect("race125p.phy");
        let tables = game_sim::ride::Tables::build();
        let phy = game_sim::phy::Phy::read_bytes(&phy, &tables.curve);
        let name = disc.entries().iter().find(|e| e.name.eq_ignore_ascii_case("machine.res")).expect("machine.res").name.clone();
        let machines = disc.res(&name).expect("machine.res");
        let buggy = crate::vehicle::CarRide::new(crate::vehicle::Machine::Buggy, 0, None, &mut |n| machines.read_suffix(n).ok())
            .expect("the buggy's files");
        assert!(buggy.hull.is_some(), "machine.res has no buggyf.col");
        let ride = |hull: bool| {
            let sims: Vec<Sim> = [(0.0, game_sim::stock::FACING), (25.0, game_sim::stock::FACING)]
                .into_iter()
                .map(|(z, facing)| {
                    let mut sim = Sim::new(0xf26);
                    std::sync::Arc::make_mut(&mut sim.phy).collisions = phy.collisions;
                    let mounts = game_sim::stock::mounts(&sim.phy);
                    sim.rider = Rider::new(&sim.phy, mounts, Vf::new(0.0, 1.0, z, 1.0), facing, Default::default());
                    sim.rider.sense.wrecks_enabled = false;
                    sim.rider.carries_bike_col(std::sync::Arc::clone(&col));
                    sim
                })
                .collect();
            let mut world = split(sims);
            let mut car = buggy.clone();
            if !hull {
                car.hull = None;
            }
            let seat = &mut world.seats[1];
            seat.garage.cars.push(car);
            seat.garage.switch(Kind::Buggy, &mut seat.sim, &mut world.place).expect("the buggy is taken");
            // Settled on its springs before the bike sets off.
            for _ in 0..30 {
                world.simulate(DT, Input::default(), &mut Default::default());
            }
            let parked = world.seats[1].garage.car_up().and_then(|c| c.driven.as_ref()).expect("the buggy is out").body.position;
            world.seats[0].sim.rider.ride.chassis.vel = Vf::new(0.0, 0.0, 30.0, 0.0);
            let mut fastest = 0.0f32;
            for _ in 0..45 {
                world.simulate(DT, Input::default(), &mut Default::default());
                let car = world.seats[1].garage.car_up().and_then(|c| c.driven.as_ref()).expect("the buggy is out");
                fastest = fastest.max(car.body.velocity.z());
            }
            let bike = world.seats[0].sim.rider.ride.position().z();
            let car = world.seats[1].garage.car_up().and_then(|c| c.driven.as_ref()).expect("the buggy is out").body.position;
            (bike, car.z() - parked.z(), fastest)
        };
        let ((bike, pushed, fastest), (through, still, idle)) = (ride(true), ride(false));
        println!(
            "bike at z {bike}, the car pushed {pushed} ft, at most {fastest} ft/s; with no hull the bike at z {through}, the car moved {still} ft, at most {idle} ft/s"
        );
        assert!(through > 30.0, "with no hull the bike stopped at z {through}, short of the car's far side");
        assert!(bike < 25.0, "the bike went on to z {bike}, through the car at z 25");
        // Parked on an idle pad the buggy creeps on along its nose a little either way.
        assert!(fastest > idle + 1.0, "the car was pushed to {fastest} ft/s along the bike's way (with no hull {idle})");
        assert!(pushed > still + 0.5, "the car moved {pushed} ft along the bike's way (with no hull {still})");
    }

    /// P380: the shell's lone bike meets the truck the original parks in play as the Sim's own (S485).
    /// The disc's monster truck is settled 25 ft up the bike's way, nose along it, and parked in the
    /// seat's Sim; the bike rolls into its tail at 30 ft/s. Its body rays strike the truck's hull: the
    /// bike is stopped short of where it rolls on to with nothing parked, and the truck is woken and
    /// pushed along its way.
    #[test]
    fn the_shells_bike_wakes_and_pushes_the_parked_truck() {
        use game_render::disc::Disc;
        use game_sim::bike_col::{self, BikeCol};
        let Ok(mut disc) = Disc::open_configured() else {
            eprintln!("skipped: no disc configured");
            return;
        };
        let res = disc.res("Tracks\\free09_ss_2.res").expect("the split track's archive");
        let read = |name: String| res.read_suffix(&name).unwrap_or_else(|e| panic!("{e}"));
        let col = std::sync::Arc::new(
            BikeCol::load(&read(bike_col::rays_file(bike_col::MODEL)), &read(bike_col::shape_file(bike_col::MODEL)))
                .expect("the bike's collision files"),
        );
        let bikes: Vec<String> =
            disc.entries().iter().map(|e| e.name.clone()).filter(|n| n.to_ascii_lowercase().starts_with("bike\\")).collect();
        let phy = bikes.iter().find_map(|b| disc.res(b).ok()?.read_suffix("race125p.phy").ok()).expect("race125p.phy");
        let tables = game_sim::ride::Tables::build();
        let phy = game_sim::phy::Phy::read_bytes(&phy, &tables.curve);
        let name = disc.entries().iter().find(|e| e.name.eq_ignore_ascii_case("machine.res")).expect("machine.res").name.clone();
        let machines = disc.res(&name).expect("machine.res");
        let spots = crate::vehicle::in_play(b"[Machines]\nNumberOfMachines = 1\n[Machine1]\nType = Monster\nPosition = 0, 5, 25\nDirection = 0, 0, 1\n");
        let ride = |parked: bool| {
            let mut sim = Sim::new(0x380);
            std::sync::Arc::make_mut(&mut sim.phy).collisions = phy.collisions;
            let mounts = game_sim::stock::mounts(&sim.phy);
            sim.rider = Rider::new(&sim.phy, mounts, Vf::new(0.0, 1.0, 0.0, 1.0), game_sim::stock::FACING, Default::default());
            sim.rider.sense.wrecks_enabled = false;
            sim.rider.carries_bike_col(std::sync::Arc::clone(&col));
            let mut world = split(vec![sim]);
            if parked {
                let in_play = crate::vehicle::InPlay::settled(&spots, &[false], &mut |n| machines.read_suffix(n).ok(), &mut world.place, &tables);
                assert_eq!(in_play.len(), 1, "the truck is parked");
                world.seats[0].garage.in_play = in_play;
            }
            world.simulate(DT, Input::default(), &mut Default::default());
            let rest = world.seats[0].sim.parked_cars.first().map(|p| p.machine.body.position);
            assert_eq!(rest.is_some(), parked, "the seat's Sim holds the truck");
            world.seats[0].sim.rider.ride.chassis.vel = Vf::new(0.0, 0.0, 30.0, 0.0);
            let mut woken = false;
            for _ in 0..45 {
                world.simulate(DT, Input::default(), &mut Default::default());
                woken |= world.seats[0].sim.parked_cars.first().is_some_and(|p| p.awake());
            }
            let bike = world.seats[0].sim.rider.ride.position().z();
            let pushed = rest.map_or(0.0, |r| world.seats[0].sim.parked_cars[0].machine.body.position.z() - r.z());
            (bike, woken, pushed)
        };
        let ((bike, woken, pushed), (through, ..)) = (ride(true), ride(false));
        println!("bike at z {bike}, the truck woken {woken}, pushed {pushed} ft; with nothing parked the bike at z {through}");
        assert!(through > 30.0, "with nothing parked the bike stopped at z {through}");
        assert!(bike < 25.0, "the bike went on to z {bike}, through the truck at z 25");
        assert!(woken, "the bike's strike never woke the truck");
        // Asleep it does not move at all; the 125's strike at 30 ft/s shoves it 0.09 ft on.
        assert!(pushed > 0.03, "the truck moved {pushed} ft along the bike's way");
    }

    /// S499: the shell's lone driven car meets the truck the original parks in play. The disc's
    /// monster truck is settled 25 ft up the seat's way, nose along it, and parked in the seat's Sim;
    /// the seat takes the buggy and rolls it into the truck's tail at 30 ft/s. The buggy's rays strike
    /// the truck's hull: it is stopped short of where it rolls on to with nothing parked, and the
    /// truck is woken and pushed along its way.
    #[test]
    fn the_shells_car_wakes_and_pushes_the_parked_truck() {
        use game_render::disc::Disc;
        let Ok(mut disc) = Disc::open_configured() else {
            eprintln!("skipped: no disc configured");
            return;
        };
        let tables = game_sim::ride::Tables::build();
        let name = disc.entries().iter().find(|e| e.name.eq_ignore_ascii_case("machine.res")).expect("machine.res").name.clone();
        let machines = disc.res(&name).expect("machine.res");
        let buggy = crate::vehicle::CarRide::new(crate::vehicle::Machine::Buggy, 0, None, &mut |n| machines.read_suffix(n).ok())
            .expect("the buggy's files");
        assert!(buggy.hull.is_some() && buggy.rays.is_some(), "machine.res has no buggy collision files");
        let spots = crate::vehicle::in_play(b"[Machines]\nNumberOfMachines = 1\n[Machine1]\nType = Monster\nPosition = 0, 5, 25\nDirection = 0, 0, 1\n");
        let ride = |parked: bool| {
            let mut sim = Sim::new(0x499);
            let mounts = game_sim::stock::mounts(&sim.phy);
            sim.rider = Rider::new(&sim.phy, mounts, Vf::new(0.0, 1.0, 0.0, 1.0), game_sim::stock::FACING, Default::default());
            sim.rider.sense.wrecks_enabled = false;
            let mut world = split(vec![sim]);
            if parked {
                let in_play = crate::vehicle::InPlay::settled(&spots, &[false], &mut |n| machines.read_suffix(n).ok(), &mut world.place, &tables);
                assert_eq!(in_play.len(), 1, "the truck is parked");
                world.seats[0].garage.in_play = in_play;
            }
            let seat = &mut world.seats[0];
            seat.garage.cars.push(buggy.clone());
            seat.garage.switch(Kind::Buggy, &mut seat.sim, &mut world.place).expect("the buggy is taken");
            // Settled on its springs before it sets off.
            for _ in 0..30 {
                world.simulate(DT, Input::default(), &mut Default::default());
            }
            let rest = world.seats[0].sim.parked_cars.first().map(|p| p.machine.body.position);
            assert_eq!(rest.is_some(), parked, "the seat's Sim holds the truck");
            assert!(!world.seats[0].sim.parked_cars.first().is_some_and(|p| p.awake()), "the truck sleeps until struck");
            fn car(world: &mut World<Flat>) -> &mut game_sim::car::Machine {
                let m = world.seats[0].garage.car_up().map(|c| c.machine).expect("the buggy is out");
                world.seats[0].garage.cars.iter_mut().find(|c| c.machine == m).and_then(|c| c.driven.as_mut()).expect("driven")
            }
            car(&mut world).body.velocity = Vf::new(0.0, 0.0, 30.0, 1.0);
            let mut woken = false;
            for _ in 0..45 {
                world.simulate(DT, Input::default(), &mut Default::default());
                woken |= world.seats[0].sim.parked_cars.first().is_some_and(|p| p.awake());
            }
            let at = car(&mut world).body.position.z();
            let pushed = rest.map_or(0.0, |r| world.seats[0].sim.parked_cars[0].machine.body.position.z() - r.z());
            (at, woken, pushed)
        };
        let ((at, woken, pushed), (through, ..)) = (ride(true), ride(false));
        println!("the buggy at z {at}, the truck woken {woken}, pushed {pushed} ft; with nothing parked the buggy at z {through}");
        // Idling, the buggy rolls on to z 19.2 with nothing parked; the truck's tail stops it at 15.5
        // and the strike shoves the truck 2.35 ft on.
        assert!(through > 17.0, "with nothing parked the buggy stopped at z {through}");
        assert!(at < through - 2.0, "the buggy went on to z {at}, about as far as with nothing parked (z {through})");
        assert!(woken, "the buggy's strike never woke the truck");
        assert!(pushed > 1.0, "the truck moved {pushed} ft along the buggy's way");
    }

    /// F72: split screen's seats share one parked truck, as the original has one. The disc's truck is
    /// settled 25 ft up seat 1's way and every seat is handed it; seat 0 stands 100 ft off. Seat 1's
    /// bike rolls into its tail at 30 ft/s through the multi-seat step: the bike is stopped short of
    /// it, the truck woken and pushed, and both seats' Sims hold that one truck where it went.
    #[test]
    fn split_seats_share_the_parked_truck_the_second_seat_pushes() {
        use game_render::disc::Disc;
        use game_sim::bike_col::{self, BikeCol};
        let Ok(mut disc) = Disc::open_configured() else {
            eprintln!("skipped: no disc configured");
            return;
        };
        let res = disc.res("Tracks\\free09_ss_2.res").expect("the split track's archive");
        let read = |name: String| res.read_suffix(&name).unwrap_or_else(|e| panic!("{e}"));
        let col = std::sync::Arc::new(
            BikeCol::load(&read(bike_col::rays_file(bike_col::MODEL)), &read(bike_col::shape_file(bike_col::MODEL)))
                .expect("the bike's collision files"),
        );
        let bikes: Vec<String> =
            disc.entries().iter().map(|e| e.name.clone()).filter(|n| n.to_ascii_lowercase().starts_with("bike\\")).collect();
        let phy = bikes.iter().find_map(|b| disc.res(b).ok()?.read_suffix("race125p.phy").ok()).expect("race125p.phy");
        let tables = game_sim::ride::Tables::build();
        let phy = game_sim::phy::Phy::read_bytes(&phy, &tables.curve);
        let name = disc.entries().iter().find(|e| e.name.eq_ignore_ascii_case("machine.res")).expect("machine.res").name.clone();
        let machines = disc.res(&name).expect("machine.res");
        let spots = crate::vehicle::in_play(b"[Machines]\nNumberOfMachines = 1\n[Machine1]\nType = Monster\nPosition = 0, 5, 25\nDirection = 0, 0, 1\n");
        let rider = |x: f32| {
            let mut sim = Sim::new(0xf72);
            std::sync::Arc::make_mut(&mut sim.phy).collisions = phy.collisions;
            let mounts = game_sim::stock::mounts(&sim.phy);
            sim.rider = Rider::new(&sim.phy, mounts, Vf::new(x, 1.0, 0.0, 1.0), game_sim::stock::FACING, Default::default());
            sim.rider.sense.wrecks_enabled = false;
            sim.rider.carries_bike_col(std::sync::Arc::clone(&col));
            sim
        };
        let mut world = split(vec![rider(100.0), rider(0.0)]);
        let in_play = crate::vehicle::InPlay::settled(&spots, &[false, false], &mut |n| machines.read_suffix(n).ok(), &mut world.place, &tables);
        assert_eq!(in_play.len(), 1, "the truck is parked");
        for s in &mut world.seats {
            s.garage.in_play = in_play.fresh();
        }
        world.simulate(DT, Input::default(), &mut Default::default());
        let rest = world.seats[1].sim.parked_cars.first().expect("seat 1's Sim holds the truck").machine.body.position;
        assert_eq!(world.seats[0].garage.in_play.handed(), vec![crate::vehicle::Machine::Monster], "the first seat draws it as the truck");
        world.seats[1].sim.rider.ride.chassis.vel = Vf::new(0.0, 0.0, 30.0, 0.0);
        let mut woken = false;
        for _ in 0..45 {
            world.simulate(DT, Input::default(), &mut Default::default());
            woken |= world.seats[1].sim.parked_cars.first().is_some_and(|p| p.awake());
            let at = |i: usize| world.seats[i].sim.parked_cars.first().map(|p| p.machine.body.position);
            assert_eq!(at(0), at(1), "the seats hold one truck");
        }
        let bike = world.seats[1].sim.rider.ride.position().z();
        let pushed = world.seats[0].sim.parked_cars[0].machine.body.position.z() - rest.z();
        println!("seat 1's bike at z {bike}, the truck woken {woken}, pushed {pushed} ft");
        assert!(bike < 25.0, "the bike went on to z {bike}, through the truck at z 25");
        assert!(woken, "the bike's strike never woke the truck");
        assert!(pushed > 0.03, "the truck moved {pushed} ft along the bike's way");
    }

    /// S499: split screen's lone driven car meets the seats' one parked truck. The disc's truck is
    /// settled 25 ft up seat 1's way and every seat is handed it; seat 0's bike stands 100 ft off.
    /// Seat 1 takes the buggy and rolls it into the truck's tail at 30 ft/s through the multi-seat
    /// step: the truck is woken and pushed, and both seats' Sims hold that one truck where it went.
    #[test]
    fn split_seats_share_the_parked_truck_the_second_seats_car_pushes() {
        use game_render::disc::Disc;
        let Ok(mut disc) = Disc::open_configured() else {
            eprintln!("skipped: no disc configured");
            return;
        };
        let tables = game_sim::ride::Tables::build();
        let name = disc.entries().iter().find(|e| e.name.eq_ignore_ascii_case("machine.res")).expect("machine.res").name.clone();
        let machines = disc.res(&name).expect("machine.res");
        let buggy = crate::vehicle::CarRide::new(crate::vehicle::Machine::Buggy, 0, None, &mut |n| machines.read_suffix(n).ok())
            .expect("the buggy's files");
        let spots = crate::vehicle::in_play(b"[Machines]\nNumberOfMachines = 1\n[Machine1]\nType = Monster\nPosition = 0, 5, 25\nDirection = 0, 0, 1\n");
        let rider = |x: f32| {
            let mut sim = Sim::new(0x499);
            let mounts = game_sim::stock::mounts(&sim.phy);
            sim.rider = Rider::new(&sim.phy, mounts, Vf::new(x, 1.0, 0.0, 1.0), game_sim::stock::FACING, Default::default());
            sim.rider.sense.wrecks_enabled = false;
            sim
        };
        let mut world = split(vec![rider(100.0), rider(0.0)]);
        let in_play = crate::vehicle::InPlay::settled(&spots, &[false, false], &mut |n| machines.read_suffix(n).ok(), &mut world.place, &tables);
        assert_eq!(in_play.len(), 1, "the truck is parked");
        for s in &mut world.seats {
            s.garage.in_play = in_play.fresh();
        }
        let seat = &mut world.seats[1];
        seat.garage.cars.push(buggy);
        seat.garage.switch(Kind::Buggy, &mut seat.sim, &mut world.place).expect("the buggy is taken");
        for _ in 0..30 {
            world.simulate(DT, Input::default(), &mut Default::default());
        }
        let rest = world.seats[1].sim.parked_cars.first().expect("seat 1's Sim holds the truck").machine.body.position;
        assert!(!world.seats[1].sim.parked_cars[0].awake(), "the truck sleeps until struck");
        let m = world.seats[1].garage.car_up().map(|c| c.machine).expect("the buggy is out");
        let car = world.seats[1].garage.cars.iter_mut().find(|c| c.machine == m).and_then(|c| c.driven.as_mut()).expect("driven");
        car.body.velocity = Vf::new(0.0, 0.0, 30.0, 1.0);
        let mut woken = false;
        for _ in 0..45 {
            world.simulate(DT, Input::default(), &mut Default::default());
            woken |= world.seats[1].sim.parked_cars.first().is_some_and(|p| p.awake());
            let at = |i: usize| world.seats[i].sim.parked_cars.first().map(|p| p.machine.body.position);
            assert_eq!(at(0), at(1), "the seats hold one truck");
        }
        let pushed = world.seats[0].sim.parked_cars[0].machine.body.position.z() - rest.z();
        println!("seat 1's buggy woke the truck {woken}, pushed it {pushed} ft");
        assert!(woken, "the buggy's strike never woke the truck");
        // The lone seat's buggy shoves it 2.35 ft on.
        assert!(pushed > 1.0, "the truck moved {pushed} ft along the buggy's way");
    }

    /// F75b: with AI riders in the first seat's Sim, split screen's seats still share one parked truck,
    /// framed before every bike and slept after them all. The disc's truck is settled 25 ft up the
    /// pusher's way. Seat 1's bike rolls into its tail at 30 ft/s with an AI rider in seat 0's Sim
    /// 200 ft off: the truck goes tick for tick where it goes with no AI rider, and both seats hold
    /// it. Then the AI rider rolls into it with seat 1 200 ft off: woken and pushed, both seats hold
    /// that one truck. Before F75b every seat kept its own copy and seat 1's push never reached seat 0's.
    #[test]
    fn split_seats_share_the_parked_truck_beside_ai_riders() {
        use game_render::disc::Disc;
        use game_sim::bike_col::{self, BikeCol};
        let Ok(mut disc) = Disc::open_configured() else {
            eprintln!("skipped: no disc configured");
            return;
        };
        let res = disc.res("Tracks\\free09_ss_2.res").expect("the split track's archive");
        let read = |name: String| res.read_suffix(&name).unwrap_or_else(|e| panic!("{e}"));
        let col = std::sync::Arc::new(
            BikeCol::load(&read(bike_col::rays_file(bike_col::MODEL)), &read(bike_col::shape_file(bike_col::MODEL)))
                .expect("the bike's collision files"),
        );
        let bikes: Vec<String> =
            disc.entries().iter().map(|e| e.name.clone()).filter(|n| n.to_ascii_lowercase().starts_with("bike\\")).collect();
        let phy = bikes.iter().find_map(|b| disc.res(b).ok()?.read_suffix("race125p.phy").ok()).expect("race125p.phy");
        let tables = game_sim::ride::Tables::build();
        let phy = game_sim::phy::Phy::read_bytes(&phy, &tables.curve);
        let name = disc.entries().iter().find(|e| e.name.eq_ignore_ascii_case("machine.res")).expect("machine.res").name.clone();
        let machines = disc.res(&name).expect("machine.res");
        let spots = crate::vehicle::in_play(b"[Machines]\nNumberOfMachines = 1\n[Machine1]\nType = Monster\nPosition = 0, 5, 25\nDirection = 0, 0, 1\n");
        let rider = |sim: &Sim, x: f32| {
            let mounts = game_sim::stock::mounts(&sim.phy);
            let mut r = Rider::new(&sim.phy, mounts, Vf::new(x, 1.0, 0.0, 1.0), game_sim::stock::FACING, Default::default());
            r.sense.wrecks_enabled = false;
            r.carries_bike_col(std::sync::Arc::clone(&col));
            r
        };
        let sim = |x: f32| {
            let mut sim = Sim::new(0xf75b);
            std::sync::Arc::make_mut(&mut sim.phy).collisions = phy.collisions;
            sim.rider = rider(&sim, x);
            sim
        };
        // Per tick: the truck's z in each seat's Sim. `ai` is the AI rider's x in seat 0's Sim, if any;
        // `pusher` the bike sent at the truck: the AI rider (player 1 of seat 0) or seat 1's.
        let ride = |ai: Option<f32>, seat1: f32, pusher_is_ai: bool| {
            let mut first = sim(100.0);
            if let Some(x) = ai {
                let r = rider(&first, x);
                first.add_player((*first.phy).clone(), r);
            }
            let mut world = split(vec![first, sim(seat1)]);
            let in_play = crate::vehicle::InPlay::settled(&spots, &[false, false], &mut |n| machines.read_suffix(n).ok(), &mut world.place, &tables);
            assert_eq!(in_play.len(), 1, "the truck is parked");
            for s in &mut world.seats {
                s.garage.in_play = in_play.fresh();
            }
            world.simulate(DT, Input::default(), &mut Default::default());
            let go = Vf::new(0.0, 0.0, 30.0, 0.0);
            if pusher_is_ai {
                world.seats[0].sim.others[0].rider.ride.chassis.vel = go;
            } else {
                world.seats[1].sim.rider.ride.chassis.vel = go;
            }
            let mut woken = false;
            let mut track = Vec::new();
            for t in 0..45 {
                world.simulate(DT, Input::default(), &mut Default::default());
                let at = |i: usize| world.seats[i].sim.parked_cars.first().map(|p| p.machine.body.position).expect("every seat holds the truck");
                assert_eq!(at(0), at(1), "tick {t}: the seats hold one truck");
                assert!(world.seats.iter().all(|s| !s.sim.parked_cars_held), "tick {t}: a seat's Sim still holds the cars outside it");
                woken |= world.seats[0].sim.parked_cars[0].awake();
                track.push(at(0).z());
            }
            (track, woken)
        };
        let (alone, woken) = ride(None, 0.0, false);
        assert!(woken, "seat 1's bike never woke the truck");
        let (beside, _) = ride(Some(200.0), 0.0, false);
        for (t, (a, b)) in alone.iter().zip(&beside).enumerate() {
            assert_eq!(a.to_bits(), b.to_bits(), "tick {t}: beside the AI rider the truck at z {b}, with none {a}");
        }
        let (by_ai, woken) = ride(Some(0.0), 200.0, true);
        let pushed = by_ai[44] - by_ai[0];
        println!("seat 1 pushes the truck {} ft; the AI rider {pushed} ft", alone[44] - alone[0]);
        assert!(woken, "the AI rider's bike never woke the truck");
        assert!(pushed > 0.03, "the truck moved {pushed} ft along the AI rider's way");
    }

    /// F75: a split-screen seat's downed rider's wreck bike meets the shared parked truck as a lone
    /// seat's does in its Sim's own step (S486). The disc's truck is settled 25 ft up the bike's way;
    /// the bike rolls into its tail at 60 ft/s and its rider wrecks on the strike. Alone, and as seat
    /// 1 with seat 0 standing 100 ft off, the wreck bike tumbles on along the same track into the
    /// truck's tail and slides back off it, the truck where the lone seat's is.
    #[test]
    fn a_split_seats_wreck_bike_meets_the_shared_truck_as_a_lone_seats() {
        use game_render::disc::Disc;
        use game_sim::bike_col::{self, BikeCol};
        let Ok(mut disc) = Disc::open_configured() else {
            eprintln!("skipped: no disc configured");
            return;
        };
        let res = disc.res("Tracks\\free09_ss_2.res").expect("the split track's archive");
        let read = |name: String| res.read_suffix(&name).unwrap_or_else(|e| panic!("{e}"));
        let col = std::sync::Arc::new(
            BikeCol::load(&read(bike_col::rays_file(bike_col::MODEL)), &read(bike_col::shape_file(bike_col::MODEL)))
                .expect("the bike's collision files"),
        );
        let bikes: Vec<String> =
            disc.entries().iter().map(|e| e.name.clone()).filter(|n| n.to_ascii_lowercase().starts_with("bike\\")).collect();
        let phy = bikes.iter().find_map(|b| disc.res(b).ok()?.read_suffix("race125p.phy").ok()).expect("race125p.phy");
        let tables = game_sim::ride::Tables::build();
        let phy = game_sim::phy::Phy::read_bytes(&phy, &tables.curve);
        let name = disc.entries().iter().find(|e| e.name.eq_ignore_ascii_case("machine.res")).expect("machine.res").name.clone();
        let machines = disc.res(&name).expect("machine.res");
        let spots = crate::vehicle::in_play(b"[Machines]\nNumberOfMachines = 1\n[Machine1]\nType = Monster\nPosition = 0, 5, 25\nDirection = 0, 0, 1\n");
        // The wreck bike and the rider's throw, found by suffix as the shell finds them; no ragdoll
        // (its bones: `a_split_seats_thrown_rider_wakes_the_shared_truck_as_a_lone_seats`).
        let archives: Vec<String> = disc.entries().iter().map(|e| e.name.clone()).filter(|n| n.to_ascii_lowercase().ends_with(".res")).collect();
        let mut suffixed = |s: &str| archives.iter().find_map(|n| disc.res(n).ok()?.read_suffix(s).ok()).unwrap_or_else(|| panic!("no {s}"));
        let (wreck_bike, thrown) = (suffixed("wreckbike.phy"), suffixed("mrider.phy"));
        let rider = |x: f32| {
            let mut sim = Sim::new(0xf75);
            std::sync::Arc::make_mut(&mut sim.phy).collisions = phy.collisions;
            let mounts = game_sim::stock::mounts(&sim.phy);
            sim.rider = Rider::new(&sim.phy, mounts, Vf::new(x, 1.0, 0.0, 1.0), game_sim::stock::FACING, Default::default());
            sim.rider.carries_bike_col(std::sync::Arc::clone(&col));
            let (part, wrecks) = (game_sim::phy::Part::read_bytes(&wreck_bike, "PhysicsPart1"), game_sim::phy::Wrecks::read_bytes(&thrown));
            sim.rider.carries_wreck(part, wrecks, game_sim::ride::WRECK_INERTIA);
            // Off while the bike settles and sets off; on for the strike.
            sim.rider.sense.wrecks_enabled = false;
            sim
        };
        // Per tick from the strike on: the wreck bike's z (None while the rider is up) and the truck's.
        let ride = |two: bool| {
            let me = usize::from(two);
            let sims = if two { vec![rider(100.0), rider(0.0)] } else { vec![rider(0.0)] };
            let mut world = split(sims);
            let in_play = crate::vehicle::InPlay::settled(&spots, &vec![false; me + 1], &mut |n| machines.read_suffix(n).ok(), &mut world.place, &tables);
            assert_eq!(in_play.len(), 1, "the truck is parked");
            for s in &mut world.seats {
                s.garage.in_play = in_play.fresh();
            }
            world.simulate(DT, Input::default(), &mut Default::default());
            world.seats[me].sim.rider.ride.chassis.vel = Vf::new(0.0, 0.0, 60.0, 0.0);
            let mut track = Vec::new();
            for t in 0..60 {
                world.seats[me].sim.rider.sense.wrecks_enabled = t >= 4;
                world.simulate(DT, Input::default(), &mut Default::default());
                let s = &world.seats[me].sim;
                let wreck = s.rider.crash.as_ref().map(|c| c.bike.origin().z());
                track.push((wreck, s.parked_cars[0].machine.body.position.z()));
            }
            println!("seat {me} of {}: the bike at z {}", world.seats.len(), world.seats[me].sim.rider.ride.position().z());
            track
        };
        let (alone, seat1) = (ride(false), ride(true));
        let from = alone.iter().position(|t| t.0.is_some()).expect("the lone seat's rider wrecks on the truck");
        assert_eq!(seat1.iter().position(|t| t.0.is_some()), Some(from), "seat 1's rider wrecks on the same tick");
        for k in 0..12 {
            let ((a, at), (s, st)) = (alone[from + k], seat1[from + k]);
            println!("strike+{k}: wreck bike z {a:?} / {s:?} (alone / split), truck z {at} / {st}");
            let (a, s) = (a.expect("the lone seat's wreck bike"), s.expect("seat 1's wreck bike"));
            assert!((a - s).abs() < 1e-4, "strike+{k}: seat 1's wreck bike at z {s}, the lone seat's {a}");
            assert!((at - st).abs() < 1e-4, "strike+{k}: the shared truck at z {st}, the lone seat's {at}");
        }
        // The truck's tail stops it and it slides back off, nudging the truck on.
        let z: Vec<f32> = alone[from..from + 12].iter().filter_map(|t| t.0).collect();
        assert!(z.windows(2).any(|w| w[1] < w[0]), "the wreck bike never turned back off the truck: {z:?}");
        assert!(alone[from + 11].1 > alone[from].1, "the wreck bike never pushed the truck");
    }

    /// F75c: a split-screen seat's thrown rider's bones meet the shared parked truck as a lone seat's
    /// do in its Sim's own step (F73): lent the truck for the frame, the truck woken when a bone
    /// strikes it. F75's ride with the rider's ragdoll on: the bike rolls into the truck's tail at
    /// 60 ft/s and its rider wrecks on the strike. Alone, and as seat 1 with seat 0 standing 100 ft
    /// off, the truck wakes on the same ticks and goes where the lone seat's goes; without the ragdoll
    /// it wakes on others, so the bones are what wake it. Before F75c seat 1's bones passed through.
    #[test]
    fn a_split_seats_thrown_rider_wakes_the_shared_truck_as_a_lone_seats() {
        use game_render::disc::Disc;
        use game_sim::bike_col::{self, BikeCol};
        let Ok(mut disc) = Disc::open_configured() else {
            eprintln!("skipped: no disc configured");
            return;
        };
        let res = disc.res("Tracks\\free09_ss_2.res").expect("the split track's archive");
        let read = |name: String| res.read_suffix(&name).unwrap_or_else(|e| panic!("{e}"));
        let col = std::sync::Arc::new(
            BikeCol::load(&read(bike_col::rays_file(bike_col::MODEL)), &read(bike_col::shape_file(bike_col::MODEL)))
                .expect("the bike's collision files"),
        );
        let archives: Vec<String> = disc.entries().iter().map(|e| e.name.clone()).filter(|n| n.to_ascii_lowercase().ends_with(".res")).collect();
        let phy = archives.iter().filter(|n| n.to_ascii_lowercase().starts_with("bike\\")).find_map(|b| disc.res(b).ok()?.read_suffix("race125p.phy").ok()).expect("race125p.phy");
        let tables = game_sim::ride::Tables::build();
        let phy = game_sim::phy::Phy::read_bytes(&phy, &tables.curve);
        let name = disc.entries().iter().find(|e| e.name.eq_ignore_ascii_case("machine.res")).expect("machine.res").name.clone();
        let machines = disc.res(&name).expect("machine.res");
        let spots = crate::vehicle::in_play(b"[Machines]\nNumberOfMachines = 1\n[Machine1]\nType = Monster\nPosition = 0, 5, 25\nDirection = 0, 0, 1\n");
        let mut suffixed = |s: &str| archives.iter().find_map(|n| disc.res(n).ok()?.read_suffix(s).ok()).unwrap_or_else(|| panic!("no {s}"));
        let (wreck_bike, thrown, wreck_col) = (suffixed("wreckbike.phy"), suffixed("mrider.phy"), suffixed("wreckbikef.col"));
        // The rider's bones as the shell builds them, off the thq1 body.
        let rider_name = archives.iter().filter(|n| n.to_ascii_lowercase().ends_with("thq1.res")).min_by_key(|n| n.len()).expect("the rider archive").clone();
        let body_res = disc.res(&rider_name).expect("the rider archive opens");
        let mut body = game_render::rider::Body::load(vec![disc.res(&rider_name).expect("the rider archive opens")], "thq1", game_render::rider::Sex::Male, "", &[], game_sim::motion::Params::default())
            .expect("the rider's body loads");
        let model = game_render::psg::Model::parse(&body_res.read_suffix(&format!("{}.psg", body.geometry())).expect("its model")).expect("the model parses");
        let doll = body.ragdoll_rig(&model, &thrown).expect("every part names a node");
        let mut kit = game_sim::ragdoll_ride::Kit::new(&thrown, doll.rig);
        kit.bike = game_sim::ragdoll_ride::bike_sphere(&wreck_col);
        kit.bike_mesh = game_sim::ragdoll_scene::Bike::parse(&wreck_col).map(std::sync::Arc::new);
        let kit = std::sync::Arc::new(kit);
        let rider = |x: f32, bones: bool| {
            let mut sim = Sim::new(0xf75c);
            std::sync::Arc::make_mut(&mut sim.phy).collisions = phy.collisions;
            let mounts = game_sim::stock::mounts(&sim.phy);
            sim.rider = Rider::new(&sim.phy, mounts, Vf::new(x, 1.0, 0.0, 1.0), game_sim::stock::FACING, Default::default());
            sim.rider.carries_bike_col(std::sync::Arc::clone(&col));
            let (part, wrecks) = (game_sim::phy::Part::read_bytes(&wreck_bike, "PhysicsPart1"), game_sim::phy::Wrecks::read_bytes(&thrown));
            sim.rider.carries_wreck(part, wrecks, game_sim::ride::WRECK_INERTIA);
            if bones {
                sim.rider.carries_ragdoll(std::sync::Arc::clone(&kit));
            }
            sim.rider.sense.wrecks_enabled = false;
            sim
        };
        // Per tick: whether the rider is down, the truck's z and whether it is awake.
        let ride = |two: bool, bones: bool| {
            let me = usize::from(two);
            let sims = if two { vec![rider(100.0, bones), rider(0.0, bones)] } else { vec![rider(0.0, bones)] };
            let mut world = split(sims);
            let in_play = crate::vehicle::InPlay::settled(&spots, &vec![false; me + 1], &mut |n| machines.read_suffix(n).ok(), &mut world.place, &tables);
            assert_eq!(in_play.len(), 1, "the truck is parked");
            for s in &mut world.seats {
                s.garage.in_play = in_play.fresh();
            }
            world.simulate(DT, Input::default(), &mut Default::default());
            world.seats[me].sim.rider.ride.chassis.vel = Vf::new(0.0, 0.0, 60.0, 0.0);
            let mut track = Vec::new();
            for t in 0..60 {
                world.seats[me].sim.rider.sense.wrecks_enabled = t >= 4;
                world.simulate(DT, Input::default(), &mut Default::default());
                let s = &world.seats[me].sim;
                assert!(s.rider.ride.parked.is_empty(), "tick {t}: the lent cars were not taken back");
                let p = &s.parked_cars[0];
                track.push((s.rider.crash.is_some(), p.machine.body.position.z(), p.awake()));
            }
            track
        };
        let (alone, seat1, alone_boneless) = (ride(false, true), ride(true, true), ride(false, false));
        let from = alone.iter().position(|t| t.0).expect("the lone seat's rider wrecks on the truck");
        assert_eq!(seat1.iter().position(|t| t.0), Some(from), "seat 1's rider wrecks on the same tick");
        let woken = |track: &[(bool, f32, bool)]| track.iter().enumerate().filter(|(_, t)| t.2).map(|(k, _)| k).collect::<Vec<_>>();
        println!("truck awake on ticks {:?} alone, {:?} as seat 1, {:?} without bones", woken(&alone), woken(&seat1), woken(&alone_boneless));
        assert_ne!(woken(&alone), woken(&alone_boneless), "the lone seat's bones never woke the truck");
        assert_eq!(woken(&seat1), woken(&alone), "seat 1's bones wake the shared truck on other ticks than the lone seat's");
        for (t, ((_, a, _), (_, s, _))) in alone.iter().zip(&seat1).enumerate() {
            assert!((a - s).abs() < 1e-4, "tick {t}: the shared truck at z {s}, the lone seat's {a}");
        }
    }

    /// F75a: a split-screen seat's lone flown plane meets the shared parked truck as a Sim's plane lane
    /// does (S486a, S489, c16_fly.rs's `the_plane_flown_into_a_parked_truck_wakes_and_pushes_it`): the
    /// disc's truck is settled 25 ft up the plane's way; seat 0 flies the disc's biplane at it low and
    /// level at 40 ft/s while seat 1's bike stands 100 ft off. The plane's rays strike the truck's hull:
    /// the truck is woken, steps in the plane's world and is shoved along the plane's way, and the plane
    /// is held behind it; both seats' Sims hold the one truck. Before F75a the plane flew through.
    #[test]
    fn a_split_seats_flown_plane_wakes_and_pushes_the_shared_truck() {
        use game_render::disc::Disc;
        use game_sim::flight_search::{self, Rays};
        let Ok(mut disc) = Disc::open_configured() else {
            eprintln!("skipped: no disc configured");
            return;
        };
        let tables = game_sim::ride::Tables::build();
        let name = disc.entries().iter().find(|e| e.name.eq_ignore_ascii_case("machine.res")).expect("machine.res").name.clone();
        let machines = disc.res(&name).expect("machine.res");
        let plane = game_sim::phy::Plane::read_bytes(&machines.read_suffix(game_sim::phy::BIPLANE_PHY).expect("biplane.phy"));
        let rays = game_sim::track::Rays::parse(&machines.read_suffix(flight_search::BIPLANE_RAYS).expect("biplanem.col")).expect("its rays");
        let hull = game_sim::track::Mesh::parse(&machines.read_suffix(game_sim::flight::HULL).expect("biplanef.col")).expect("its hull");
        let mut flight = game_sim::flight::Flight::new(&plane).with_rays(Rays::of(&rays)).with_hull(hull);
        flight.place(Vf::new(0.0, 4.0, -10.0, 1.0), Vf::new(0.0, 0.0, 1.0, 0.0), &tables.acos);
        flight.body.velocity = Vf::new(0.0, 0.0, 40.0, 1.0);
        let spots = crate::vehicle::in_play(b"[Machines]\nNumberOfMachines = 1\n[Machine1]\nType = Monster\nPosition = 0, 5, 25\nDirection = 0, 0, 1\n");
        let mut bike = Sim::new(0xf75a);
        let mounts = game_sim::stock::mounts(&bike.phy);
        bike.rider = Rider::new(&bike.phy, mounts, Vf::new(100.0, 1.0, 0.0, 1.0), game_sim::stock::FACING, Default::default());
        bike.rider.sense.wrecks_enabled = false;
        let mut world = split(vec![Sim::new(0xf75a), bike]);
        let in_play = crate::vehicle::InPlay::settled(&spots, &[false, false], &mut |n| machines.read_suffix(n).ok(), &mut world.place, &tables);
        assert_eq!(in_play.len(), 1, "the truck is parked");
        for s in &mut world.seats {
            s.garage.in_play = in_play.fresh();
        }
        world.simulate(DT, Input::default(), &mut Default::default());
        let rest = world.seats[0].sim.parked_cars.first().expect("seat 0's Sim holds the truck").machine.body.position;
        // The garage takes the flight as online's follows a seat's (N17).
        let s = &mut world.seats[0];
        s.sim.plane = Some(flight);
        s.garage.follow(&s.sim);
        s.sim.plane = None;
        let mut woken = None;
        for t in 0..30 {
            world.simulate(DT, Input::default(), &mut Default::default());
            let at = |i: usize| world.seats[i].sim.parked_cars.first().map(|p| p.machine.body.position);
            assert_eq!(at(0), at(1), "the seats hold one truck");
            if woken.is_none() && world.seats[0].sim.parked_cars[0].awake() {
                woken = Some(t);
            }
        }
        let truck = world.seats[0].sim.parked_cars[0].machine.body.position;
        let flown = world.seats[0].garage.flight_flown().expect("seat 0 flies").body.position;
        println!("the truck woken at tick {woken:?}, pushed {} ft; the plane at z {}", truck.z() - rest.z(), flown.z());
        assert!(woken.is_some(), "the plane's strike never woke the truck");
        assert!(truck.z() - rest.z() > 0.5, "the truck moved {} ft along the plane's way", truck.z() - rest.z());
        assert!(flown.z() < truck.z(), "the plane flew through the truck: z {}, the truck's body at z {}", flown.z(), truck.z());
    }

    /// F75a1: split screen's two planes flown together meet the shared parked truck in their joint
    /// frame as a lone plane does (F75a): the disc's truck is settled 25 ft up one plane's way, and
    /// that seat flies the disc's biplane at it low and level at 40 ft/s while the other seat flies
    /// its own 100 ft off. Whichever seat flies at it (the first plane, whose met holds the cars, or
    /// the second), its rays strike the truck's hull: the truck is woken and shoved along the plane's
    /// way, the plane is held behind it, and both seats' Sims hold the one truck. And it goes where
    /// a lone plane's truck goes.
    #[test]
    fn split_screens_planes_flown_together_wake_and_push_the_shared_truck() {
        use game_render::disc::Disc;
        use game_sim::flight_search::{self, Rays};
        let Ok(mut disc) = Disc::open_configured() else {
            eprintln!("skipped: no disc configured");
            return;
        };
        let tables = game_sim::ride::Tables::build();
        let name = disc.entries().iter().find(|e| e.name.eq_ignore_ascii_case("machine.res")).expect("machine.res").name.clone();
        let machines = disc.res(&name).expect("machine.res");
        let plane = game_sim::phy::Plane::read_bytes(&machines.read_suffix(game_sim::phy::BIPLANE_PHY).expect("biplane.phy"));
        let rays = game_sim::track::Rays::parse(&machines.read_suffix(flight_search::BIPLANE_RAYS).expect("biplanem.col")).expect("its rays");
        let hull = game_sim::track::Mesh::parse(&machines.read_suffix(game_sim::flight::HULL).expect("biplanef.col")).expect("its hull");
        let flight = |x: f32| {
            let mut f = game_sim::flight::Flight::new(&plane).with_rays(Rays::of(&rays)).with_hull(hull.clone());
            f.place(Vf::new(x, 4.0, -10.0, 1.0), Vf::new(0.0, 0.0, 1.0, 0.0), &tables.acos);
            f.body.velocity = Vf::new(0.0, 0.0, 40.0, 1.0);
            f
        };
        let spots = crate::vehicle::in_play(b"[Machines]\nNumberOfMachines = 1\n[Machine1]\nType = Monster\nPosition = 0, 5, 25\nDirection = 0, 0, 1\n");
        // Seat `me` flies at the truck, the other seat 100 ft off, flying with `both` (else its bike
        // stands there, F75a's lone plane); per tick the truck's body, whether it is awake, and the
        // plane's z.
        let ride = |both: bool, me: usize| {
            let sims = (0..2)
                .map(|_| {
                    let mut sim = Sim::new(0xf75a1);
                    let mounts = game_sim::stock::mounts(&sim.phy);
                    sim.rider = Rider::new(&sim.phy, mounts, Vf::new(100.0, 1.0, 0.0, 1.0), game_sim::stock::FACING, Default::default());
                    sim.rider.sense.wrecks_enabled = false;
                    sim
                })
                .collect();
            let mut world = split(sims);
            let in_play = crate::vehicle::InPlay::settled(&spots, &[false, false], &mut |n| machines.read_suffix(n).ok(), &mut world.place, &tables);
            assert_eq!(in_play.len(), 1, "the truck is parked");
            for s in &mut world.seats {
                s.garage.in_play = in_play.fresh();
            }
            world.simulate(DT, Input::default(), &mut Default::default());
            // The garage takes the flight as online's follows a seat's (N17).
            for (i, s) in world.seats.iter_mut().enumerate().filter(|&(i, _)| both || i == me) {
                s.sim.plane = Some(flight(if i == me { 0.0 } else { 100.0 }));
                s.garage.follow(&s.sim);
                s.sim.plane = None;
            }
            let mut track = Vec::new();
            for _ in 0..30 {
                world.simulate(DT, Input::default(), &mut Default::default());
                let at = |i: usize| world.seats[i].sim.parked_cars.first().map(|p| p.machine.body.position);
                assert_eq!(at(0), at(1), "the seats hold one truck");
                let p = &world.seats[0].sim.parked_cars[0];
                track.push((p.machine.body.position, p.awake(), world.seats[me].garage.flight_flown().expect("the seat flies").body.position.z()));
            }
            track
        };
        let alone = ride(false, 0);
        for me in 0..2 {
            let two = ride(true, me);
            let woken = two.iter().position(|t| t.1);
            let (rest, (truck, _, flown)) = (two[0].0, two[29]);
            println!("seat {me} flies at it: the truck woken at tick {woken:?}, pushed {} ft (alone {}); the plane at z {flown} (alone {})", truck.z() - rest.z(), alone[29].0.z() - alone[0].0.z(), alone[29].2);
            assert!(woken.is_some(), "seat {me}'s plane's strike never woke the truck");
            assert!(truck.z() - rest.z() > 0.5, "the truck moved {} ft along seat {me}'s plane's way", truck.z() - rest.z());
            assert!(flown < truck.z(), "seat {me}'s plane flew through the truck: z {flown}, the truck's body at z {}", truck.z());
            assert_eq!(woken, alone.iter().position(|t| t.1), "seat {me}'s plane wakes the truck on another tick than a lone plane");
            assert!((truck.z() - alone[29].0.z()).abs() < 0.05, "seat {me}'s truck at z {}, a lone plane's at {}", truck.z(), alone[29].0.z());
        }
    }

    /// T19: in split screen's two planes' joint frame (F75a1) a third seat's downed rider's wreck bike
    /// meets the shared parked truck as it does beside a lone plane (F75a, S486a). F75's ride as seat
    /// 2: the disc's truck is settled 25 ft up the bike's way and the bike sets off at it at 60 ft/s;
    /// its rider is down the tick wrecks are switched on (tick 4, short of the truck) and the wreck bike
    /// tumbles on into the truck's tail, while seats 0 and 1 fly the disc's biplane 100 ft off to
    /// either side (else seat 1's bike stands there, a lone plane). With both flying the rider wrecks
    /// on the same tick, the wreck bike tumbles on along the same track, and the truck is woken on the
    /// same ticks and goes where the lone plane's truck goes: pushed along the bike's way.
    #[test]
    fn split_screens_planes_flown_together_meet_a_wreck_bike_at_the_shared_truck() {
        use game_render::disc::Disc;
        use game_sim::bike_col::{self, BikeCol};
        use game_sim::flight_search::{self, Rays};
        let Ok(mut disc) = Disc::open_configured() else {
            eprintln!("skipped: no disc configured");
            return;
        };
        let res = disc.res("Tracks\\free09_ss_2.res").expect("the split track's archive");
        let read = |name: String| res.read_suffix(&name).unwrap_or_else(|e| panic!("{e}"));
        let col = std::sync::Arc::new(
            BikeCol::load(&read(bike_col::rays_file(bike_col::MODEL)), &read(bike_col::shape_file(bike_col::MODEL)))
                .expect("the bike's collision files"),
        );
        let archives: Vec<String> = disc.entries().iter().map(|e| e.name.clone()).filter(|n| n.to_ascii_lowercase().ends_with(".res")).collect();
        let phy = archives.iter().filter(|n| n.to_ascii_lowercase().starts_with("bike\\")).find_map(|b| disc.res(b).ok()?.read_suffix("race125p.phy").ok()).expect("race125p.phy");
        let tables = game_sim::ride::Tables::build();
        let phy = game_sim::phy::Phy::read_bytes(&phy, &tables.curve);
        let name = disc.entries().iter().find(|e| e.name.eq_ignore_ascii_case("machine.res")).expect("machine.res").name.clone();
        let machines = disc.res(&name).expect("machine.res");
        let plane = game_sim::phy::Plane::read_bytes(&machines.read_suffix(game_sim::phy::BIPLANE_PHY).expect("biplane.phy"));
        let rays = game_sim::track::Rays::parse(&machines.read_suffix(flight_search::BIPLANE_RAYS).expect("biplanem.col")).expect("its rays");
        let hull = game_sim::track::Mesh::parse(&machines.read_suffix(game_sim::flight::HULL).expect("biplanef.col")).expect("its hull");
        let flight = |x: f32| {
            let mut f = game_sim::flight::Flight::new(&plane).with_rays(Rays::of(&rays)).with_hull(hull.clone());
            f.place(Vf::new(x, 4.0, -10.0, 1.0), Vf::new(0.0, 0.0, 1.0, 0.0), &tables.acos);
            f.body.velocity = Vf::new(0.0, 0.0, 40.0, 1.0);
            f
        };
        let spots = crate::vehicle::in_play(b"[Machines]\nNumberOfMachines = 1\n[Machine1]\nType = Monster\nPosition = 0, 5, 25\nDirection = 0, 0, 1\n");
        let mut suffixed = |s: &str| archives.iter().find_map(|n| disc.res(n).ok()?.read_suffix(s).ok()).unwrap_or_else(|| panic!("no {s}"));
        let (wreck_bike, thrown) = (suffixed("wreckbike.phy"), suffixed("mrider.phy"));
        let rider = |x: f32| {
            let mut sim = Sim::new(0x719);
            std::sync::Arc::make_mut(&mut sim.phy).collisions = phy.collisions;
            let mounts = game_sim::stock::mounts(&sim.phy);
            sim.rider = Rider::new(&sim.phy, mounts, Vf::new(x, 1.0, 0.0, 1.0), game_sim::stock::FACING, Default::default());
            sim.rider.carries_bike_col(std::sync::Arc::clone(&col));
            let (part, wrecks) = (game_sim::phy::Part::read_bytes(&wreck_bike, "PhysicsPart1"), game_sim::phy::Wrecks::read_bytes(&thrown));
            sim.rider.carries_wreck(part, wrecks, game_sim::ride::WRECK_INERTIA);
            // Off while the bike settles and sets off; on for the strike (seat 2's only).
            sim.rider.sense.wrecks_enabled = false;
            sim
        };
        // Per tick: seat 2's wreck bike's z (None while its rider is up), the truck's z and whether
        // it is awake.
        let ride = |both: bool| {
            let mut world = split(vec![rider(-100.0), rider(100.0), rider(0.0)]);
            let in_play = crate::vehicle::InPlay::settled(&spots, &[false, false, false], &mut |n| machines.read_suffix(n).ok(), &mut world.place, &tables);
            assert_eq!(in_play.len(), 1, "the truck is parked");
            for s in &mut world.seats {
                s.garage.in_play = in_play.fresh();
            }
            world.simulate(DT, Input::default(), &mut Default::default());
            // The garage takes the flight as online's follows a seat's (N17).
            for (i, s) in world.seats.iter_mut().enumerate().take(if both { 2 } else { 1 }) {
                s.sim.plane = Some(flight(if i == 0 { -100.0 } else { 100.0 }));
                s.garage.follow(&s.sim);
                s.sim.plane = None;
            }
            world.seats[2].sim.rider.ride.chassis.vel = Vf::new(0.0, 0.0, 60.0, 0.0);
            let mut track = Vec::new();
            for t in 0..60 {
                world.seats[2].sim.rider.sense.wrecks_enabled = t >= 4;
                world.simulate(DT, Input::default(), &mut Default::default());
                let at = |i: usize| world.seats[i].sim.parked_cars.first().map(|p| p.machine.body.position);
                assert_eq!(at(0), at(2), "tick {t}: the seats hold one truck");
                assert_eq!(at(1), at(2), "tick {t}: the seats hold one truck");
                for i in 0..if both { 2 } else { 1 } {
                    assert!(world.seats[i].garage.flight_flown().is_some(), "tick {t}: seat {i} flies on");
                }
                let s = &world.seats[2].sim;
                let p = &s.parked_cars[0];
                track.push((s.rider.crash.as_ref().map(|c| c.bike.origin().z()), p.machine.body.position.z(), p.awake()));
            }
            track
        };
        let (lone, together) = (ride(false), ride(true));
        let from = lone.iter().position(|t| t.0.is_some()).expect("beside a lone plane seat 2's rider wrecks on the truck");
        assert_eq!(together.iter().position(|t| t.0.is_some()), Some(from), "beside two planes seat 2's rider wrecks on the same tick");
        let woken = |track: &[(Option<f32>, f32, bool)]| track.iter().enumerate().filter(|(_, t)| t.2).map(|(k, _)| k).collect::<Vec<_>>();
        println!("strike on tick {from}; truck awake on ticks {:?} beside a lone plane, {:?} beside two", woken(&lone), woken(&together));
        for k in 0..12 {
            let ((a, at, _), (s, st, _)) = (lone[from + k], together[from + k]);
            println!("strike+{k}: wreck bike z {a:?} / {s:?} (lone plane / two), truck z {at} / {st}");
            let (a, s) = (a.expect("the wreck bike beside a lone plane"), s.expect("the wreck bike beside two planes"));
            assert!((a - s).abs() < 1e-6, "strike+{k}: the wreck bike at z {s} beside two planes, {a} beside a lone plane");
        }
        assert_eq!(woken(&together), woken(&lone), "beside two planes the truck wakes on other ticks than beside a lone plane");
        for (t, ((_, a, _), (_, s, _))) in lone.iter().zip(&together).enumerate() {
            // The push is some 0.001 ft: matched to a thousandth of it.
            assert!((a - s).abs() < 1e-6, "tick {t}: the shared truck at z {s} beside two planes, {a} beside a lone plane");
        }
        // The wreck bike turns back off the truck's tail, which it woke and pushed along its way.
        let z: Vec<f32> = together[from..from + 12].iter().filter_map(|t| t.0).collect();
        assert!(z.windows(2).any(|w| w[1] < w[0]), "the wreck bike never turned back off the truck: {z:?}");
        assert!(together[from..].iter().any(|t| t.2), "the wreck bike never woke the truck");
        assert!(together[from + 11].1 > together[from].1, "the wreck bike never pushed the truck");
    }

    /// S494b: split screen's seats share one parked plane (as F72 the truck), and a seat's bike strikes
    /// and pushes it as a lone seat's does in its Sim's own step (S494). The disc's biplane is settled
    /// 25 ft up the bike's way, as the shell parks free10's (F80); the bike rolls into it at 30 ft/s.
    /// Alone, and as seat 1 with seat 0 standing 100 ft off, the bike and the plane go the same way
    /// tick for tick, both seats' Sims hold the one plane, and the plane is pushed along the bike's way.
    #[test]
    fn a_split_seats_bike_pushes_the_shared_parked_plane_as_a_lone_seats() {
        use game_render::disc::Disc;
        use game_sim::bike_col::{self, BikeCol};
        let Ok(mut disc) = Disc::open_configured() else {
            eprintln!("skipped: no disc configured");
            return;
        };
        let res = disc.res("Tracks\\free09_ss_2.res").expect("the split track's archive");
        let read = |name: String| res.read_suffix(&name).unwrap_or_else(|e| panic!("{e}"));
        let col = std::sync::Arc::new(
            BikeCol::load(&read(bike_col::rays_file(bike_col::MODEL)), &read(bike_col::shape_file(bike_col::MODEL)))
                .expect("the bike's collision files"),
        );
        let bikes: Vec<String> =
            disc.entries().iter().map(|e| e.name.clone()).filter(|n| n.to_ascii_lowercase().starts_with("bike\\")).collect();
        let phy = bikes.iter().find_map(|b| disc.res(b).ok()?.read_suffix("race125p.phy").ok()).expect("race125p.phy");
        let tables = game_sim::ride::Tables::build();
        let phy = game_sim::phy::Phy::read_bytes(&phy, &tables.curve);
        let name = disc.entries().iter().find(|e| e.name.eq_ignore_ascii_case("machine.res")).expect("machine.res").name.clone();
        let machines = disc.res(&name).expect("machine.res");
        let spots = crate::vehicle::in_play(b"[Machines]\nNumberOfMachines = 1\n[Machine1]\nType = Biplane\nPosition = 0, 5, 25\nDirection = 0, 0, 1\n");
        let rider = |x: f32| {
            let mut sim = Sim::new(0x494b);
            std::sync::Arc::make_mut(&mut sim.phy).collisions = phy.collisions;
            let mounts = game_sim::stock::mounts(&sim.phy);
            sim.rider = Rider::new(&sim.phy, mounts, Vf::new(x, 1.0, 0.0, 1.0), game_sim::stock::FACING, Default::default());
            sim.rider.sense.wrecks_enabled = false;
            sim.rider.carries_bike_col(std::sync::Arc::clone(&col));
            sim
        };
        // Per tick: the bike's z and the plane's body.
        let ride = |two: bool| {
            let me = usize::from(two);
            let sims = if two { vec![rider(100.0), rider(0.0)] } else { vec![rider(0.0)] };
            let mut world = split(sims);
            let flying = vec![false; me + 1];
            let in_play = crate::vehicle::InPlay::settled(&spots, &flying, &mut |n| machines.read_suffix(n).ok(), &mut world.place, &tables)
                .with_fliers(&spots, &[true], &flying, &mut |n| machines.read_suffix(n).ok(), &mut world.place, &tables);
            for s in &mut world.seats {
                s.garage.in_play = in_play.fresh();
            }
            world.simulate(DT, Input::default(), &mut Default::default());
            assert!(world.seats.iter().all(|s| s.sim.parked_planes.len() == 1), "every seat's Sim holds the plane");
            world.seats[me].sim.rider.ride.chassis.vel = Vf::new(0.0, 0.0, 30.0, 0.0);
            let mut track = Vec::new();
            for _ in 0..45 {
                world.simulate(DT, Input::default(), &mut Default::default());
                let at = |i: usize| world.seats[i].sim.parked_planes.first().map(|p| p.body.position);
                assert_eq!(at(0), at(me), "the seats hold one plane");
                track.push((world.seats[me].sim.rider.ride.position().z(), world.seats[me].sim.parked_planes[0].body.position));
            }
            track
        };
        let (alone, seat1) = (ride(false), ride(true));
        for (t, ((a, ap), (s, sp))) in alone.iter().zip(&seat1).enumerate() {
            assert!((a - s).abs() < 1e-4, "tick {t}: seat 1's bike at z {s}, the lone seat's {a}");
            assert!([ap.x() - sp.x(), ap.y() - sp.y(), ap.z() - sp.z()].iter().all(|d| d.abs() < 1e-4),"tick {t}: the shared plane at {sp:?}, the lone seat's {ap:?}");
        }
        let (rest, last) = (alone[0].1, alone[44].1);
        let bike = seat1[44].0;
        println!("seat 1's bike at z {bike}, the plane pushed {} ft", last.z() - rest.z());
        assert!(bike < rest.z(), "the bike rode through the plane: z {bike}, the plane's body at z {}", rest.z());
        assert!(last.z() - rest.z() > 0.1, "the plane moved {} ft along the bike's way", last.z() - rest.z());
    }

    /// S494c: split screen's seats share one parked helicopter (as S494b the plane), and a seat's bike
    /// strikes and pushes it as a lone seat's does in its Sim's own step (S494a). The disc's helicopter
    /// is settled 25 ft up the bike's way, nose to the bike; the bike rolls into it at 30 ft/s. Alone,
    /// and as seat 1 with seat 0 standing 100 ft off, the bike and the helicopter go the same way tick
    /// for tick, both seats' Sims hold the one helicopter, and it is pushed along the bike's way.
    #[test]
    fn a_split_seats_bike_pushes_the_shared_parked_helicopter_as_a_lone_seats() {
        use game_render::disc::Disc;
        use game_sim::bike_col::{self, BikeCol};
        let Ok(mut disc) = Disc::open_configured() else {
            eprintln!("skipped: no disc configured");
            return;
        };
        let res = disc.res("Tracks\\free09_ss_2.res").expect("the split track's archive");
        let read = |name: String| res.read_suffix(&name).unwrap_or_else(|e| panic!("{e}"));
        let col = std::sync::Arc::new(
            BikeCol::load(&read(bike_col::rays_file(bike_col::MODEL)), &read(bike_col::shape_file(bike_col::MODEL)))
                .expect("the bike's collision files"),
        );
        let bikes: Vec<String> =
            disc.entries().iter().map(|e| e.name.clone()).filter(|n| n.to_ascii_lowercase().starts_with("bike\\")).collect();
        let phy = bikes.iter().find_map(|b| disc.res(b).ok()?.read_suffix("race125p.phy").ok()).expect("race125p.phy");
        let tables = game_sim::ride::Tables::build();
        let phy = game_sim::phy::Phy::read_bytes(&phy, &tables.curve);
        let name = disc.entries().iter().find(|e| e.name.eq_ignore_ascii_case("machine.res")).expect("machine.res").name.clone();
        let machines = disc.res(&name).expect("machine.res");
        let spots = crate::vehicle::in_play(b"[Machines]\nNumberOfMachines = 1\n[Machine1]\nType = Helicopter\nPosition = 0, 5, 25\nDirection = 0, 0, -1\n");
        let rider = |x: f32| {
            let mut sim = Sim::new(0x494c);
            std::sync::Arc::make_mut(&mut sim.phy).collisions = phy.collisions;
            let mounts = game_sim::stock::mounts(&sim.phy);
            sim.rider = Rider::new(&sim.phy, mounts, Vf::new(x, 1.0, 0.0, 1.0), game_sim::stock::FACING, Default::default());
            sim.rider.sense.wrecks_enabled = false;
            sim.rider.carries_bike_col(std::sync::Arc::clone(&col));
            sim
        };
        // Per tick: the bike's z and the helicopter's body.
        let ride = |two: bool| {
            let me = usize::from(two);
            let sims = if two { vec![rider(100.0), rider(0.0)] } else { vec![rider(0.0)] };
            let mut world = split(sims);
            let flying = vec![false; me + 1];
            let in_play = crate::vehicle::InPlay::settled(&spots, &flying, &mut |n| machines.read_suffix(n).ok(), &mut world.place, &tables)
                .with_fliers(&spots, &[true], &flying, &mut |n| machines.read_suffix(n).ok(), &mut world.place, &tables);
            for s in &mut world.seats {
                s.garage.in_play = in_play.fresh();
            }
            world.simulate(DT, Input::default(), &mut Default::default());
            assert!(world.seats.iter().all(|s| s.sim.parked_helis.len() == 1), "every seat's Sim holds the helicopter");
            world.seats[me].sim.rider.ride.chassis.vel = Vf::new(0.0, 0.0, 30.0, 0.0);
            let mut track = Vec::new();
            for _ in 0..45 {
                world.simulate(DT, Input::default(), &mut Default::default());
                let at = |i: usize| world.seats[i].sim.parked_helis.first().map(|h| h.ride.body.position);
                assert_eq!(at(0), at(me), "the seats hold one helicopter");
                track.push((world.seats[me].sim.rider.ride.position().z(), world.seats[me].sim.parked_helis[0].ride.body.position));
            }
            track
        };
        let (alone, seat1) = (ride(false), ride(true));
        for (t, ((a, ap), (s, sp))) in alone.iter().zip(&seat1).enumerate() {
            assert!((a - s).abs() < 1e-4, "tick {t}: seat 1's bike at z {s}, the lone seat's {a}");
            assert!([ap.x() - sp.x(), ap.y() - sp.y(), ap.z() - sp.z()].iter().all(|d| d.abs() < 1e-4), "tick {t}: the shared helicopter at {sp:?}, the lone seat's {ap:?}");
        }
        let (rest, last) = (alone[0].1, alone[44].1);
        let bike = seat1[44].0;
        println!("seat 1's bike at z {bike}, the helicopter pushed {} ft", last.z() - rest.z());
        assert!(bike < rest.z(), "the bike stopped short of the helicopter: z {bike}, its body at z {}", rest.z());
        assert!(last.z() - rest.z() > 0.1, "the helicopter moved {} ft along the bike's way", last.z() - rest.z());
    }

    /// MD179: a split-screen bike meets the other seat's quad as it meets a car (F26). Seat 1 takes
    /// openmx-mods' Race 250 P where its bike stands, 25 ft up seat 0's way and facing along it, and
    /// leaves it standing; seat 0's bike rolls into its tail at 30 ft/s. Its body rays strike the
    /// quad's hull (`ATV_R_ChasisF.col`): the bike is held behind the quad, short of where it rolls on
    /// to through a quad with no hull, and its resolve pushes the quad along its way, where the quad
    /// with no hull stands still. Skips without the disc or the pack in this checkout's mods folder.
    #[test]
    fn a_split_bike_is_stopped_by_the_other_seats_quad() {
        use game_render::disc::Disc;
        use game_sim::bike_col::{self, BikeCol};
        let pack = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../mods/machines/mxvatv_atv");
        if !pack.join("mod.json").is_file() {
            eprintln!("skipped: no mods/machines/mxvatv_atv (openmx-mods' import-atv makes it)");
            return;
        }
        let Ok(mut disc) = Disc::open_configured() else {
            eprintln!("skipped: no disc configured");
            return;
        };
        let res = disc.res("Tracks\\free09_ss_2.res").expect("the split track's archive");
        let read = |name: String| res.read_suffix(&name).unwrap_or_else(|e| panic!("{e}"));
        let col = std::sync::Arc::new(
            BikeCol::load(&read(bike_col::rays_file(bike_col::MODEL)), &read(bike_col::shape_file(bike_col::MODEL)))
                .expect("the bike's collision files"),
        );
        let bikes: Vec<String> =
            disc.entries().iter().map(|e| e.name.clone()).filter(|n| n.to_ascii_lowercase().starts_with("bike\\")).collect();
        let phy = bikes.iter().find_map(|b| disc.res(b).ok()?.read_suffix("race125p.phy").ok()).expect("race125p.phy");
        let tables = game_sim::ride::Tables::build();
        let phy = game_sim::phy::Phy::read_bytes(&phy, &tables.curve);
        let files = game_render::disc::Res::folder(&pack).expect("the pack's folder reads");
        let quad = crate::vehicle::AtvRide::read("mxvatv_atv", "Veh/atv_Race250P.phy", &mut |n| files.read(&n.replace('/', "\\")).ok())
            .expect("the quad builds");
        assert!(quad.hull.is_some(), "the pack has no ATV_R_ChasisF.col");
        let at = |world: &World<Flat>| world.seats[1].garage.atv_up().and_then(|a| a.quad()).expect("the quad is out").body;
        let ride = |hull: bool| {
            let sims: Vec<Sim> = [0.0, 25.0]
                .into_iter()
                .map(|z| {
                    let mut sim = Sim::new(0x179);
                    std::sync::Arc::make_mut(&mut sim.phy).collisions = phy.collisions;
                    let mounts = game_sim::stock::mounts(&sim.phy);
                    sim.rider = Rider::new(&sim.phy, mounts, Vf::new(0.0, 1.0, z, 1.0), game_sim::stock::FACING, Default::default());
                    sim.rider.sense.wrecks_enabled = false;
                    sim.rider.carries_bike_col(std::sync::Arc::clone(&col));
                    sim
                })
                .collect();
            let mut world = split(sims);
            let mut atv = quad.clone();
            if !hull {
                atv.hull = None;
            }
            let seat = &mut world.seats[1];
            seat.garage.atv = Some(atv);
            seat.garage.switch(Kind::Atv, &mut seat.sim, &mut world.place).expect("the quad is taken");
            // Settled on its wheels before the bike sets off.
            for _ in 0..30 {
                world.simulate(DT, Input::default(), &mut Default::default());
            }
            let parked = at(&world).position;
            world.seats[0].sim.rider.ride.chassis.vel = Vf::new(0.0, 0.0, 30.0, 0.0);
            let mut fastest = 0.0f32;
            for _ in 0..45 {
                world.simulate(DT, Input::default(), &mut Default::default());
                fastest = fastest.max(at(&world).velocity.z());
            }
            let bike = world.seats[0].sim.rider.ride.position().z();
            (bike, at(&world).position.z() - parked.z(), fastest, parked.z())
        };
        let ((bike, pushed, fastest, parked), (through, still, idle, _)) = (ride(true), ride(false));
        println!(
            "quad parked at z {parked}; bike at z {bike}, the quad pushed {pushed} ft, at most {fastest} ft/s; with no hull the bike at z {through}, the quad moved {still} ft, at most {idle} ft/s"
        );
        assert!(through > parked + 5.0, "with no hull the bike stopped at z {through}, short of the quad's far side");
        // The quad is light beside a car: shoved ahead, the bike follows it on but stays behind it.
        assert!(bike < parked + pushed, "the bike went on to z {bike}, through the quad at z {}", parked + pushed);
        assert!(bike < through - 3.0, "the bike reached z {bike}, as far as with no hull (z {through})");
        assert!(fastest > idle + 1.0, "the quad was pushed to {fastest} ft/s along the bike's way (with no hull {idle})");
        assert!(pushed > still + 0.5, "the quad moved {pushed} ft along the bike's way (with no hull {still})");
    }

    /// N29: split screen's seats' quads meet each other. Both seats take openmx-mods' Race 250 P
    /// where their bikes stand, seat 1's 25 ft up seat 0's way, both facing along it; seat 1's stands
    /// and seat 0's opens its throttle into its tail. Stepped together (`vehicle::quads_abreast`),
    /// seat 0's quad never gets inside seat 1's and pushes it along its way; with no hull meshes
    /// (each stepped alone, as before N29) it drives through and seat 1's stands. Skips without the
    /// disc or the pack in this checkout's mods folder.
    #[test]
    fn two_split_seats_quads_meet() {
        use game_render::disc::Disc;
        let pack = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../mods/machines/mxvatv_atv");
        if !pack.join("mod.json").is_file() {
            eprintln!("skipped: no mods/machines/mxvatv_atv (openmx-mods' import-atv makes it)");
            return;
        }
        if Disc::open_configured().is_err() {
            eprintln!("skipped: no disc configured");
            return;
        }
        let files = game_render::disc::Res::folder(&pack).expect("the pack's folder reads");
        let quad = crate::vehicle::AtvRide::read("mxvatv_atv", "Veh/atv_Race250P.phy", &mut |n| files.read(&n.replace('/', "\\")).ok())
            .expect("the quad builds");
        assert!(quad.hull.is_some(), "the pack has no ATV_R_ChasisF.col");
        let at = |world: &World<Flat>, s: usize| world.seats[s].garage.atv_up().and_then(|a| a.quad()).expect("the quad is out").body.position;
        let ride = |hull: bool| {
            let sims: Vec<Sim> = [0.0, 25.0]
                .into_iter()
                .map(|z| {
                    let mut sim = Sim::new(0x29);
                    let mounts = game_sim::stock::mounts(&sim.phy);
                    sim.rider = Rider::new(&sim.phy, mounts, Vf::new(0.0, 1.0, z, 1.0), game_sim::stock::FACING, Default::default());
                    sim.rider.sense.wrecks_enabled = false;
                    sim
                })
                .collect();
            let mut world = split(sims);
            for s in 0..2 {
                let mut atv = quad.clone();
                if !hull {
                    atv.hull = None;
                }
                let seat = &mut world.seats[s];
                seat.garage.atv = Some(atv);
                seat.garage.switch(Kind::Atv, &mut seat.sim, &mut world.place).expect("the quad is taken");
            }
            // Settled on their wheels before seat 0's sets off.
            for _ in 0..30 {
                world.simulate(DT, Input::default(), &mut Default::default());
            }
            let parked = at(&world, 1).z();
            world.seats[0].reports[0] = Report::from_buttons(0x0040);
            // A quad is some 6 ft long: middles in one lane (within 2 ft across) nearer than 3 ft
            // along it are one quad inside the other.
            let mut inside = false;
            for _ in 0..130 {
                world.simulate(DT, Input::default(), &mut Default::default());
                let (a, b) = (at(&world, 0), at(&world, 1));
                inside |= (a.x() - b.x()).abs() < 2.0 && a.z() > b.z() - 3.0;
            }
            (parked, at(&world, 0).z(), at(&world, 1).z() - parked, inside)
        };
        let ((parked, host, pushed, inside), (_, past, still, crossed)) = (ride(true), ride(false));
        println!("seat 1's quad parked at z {parked}; seat 0's at z {host}, seat 1's pushed {pushed} ft; with no hulls seat 0's at z {past}, seat 1's moved {still} ft");
        assert!(past > parked + 5.0 && crossed, "with no hulls seat 0's quad never drove through seat 1's (it is at z {past})");
        assert!(!inside, "seat 0's quad drove into seat 1's");
        assert!(pushed > still + 5.0, "seat 1's quad moved {pushed} ft along seat 0's way (with no hulls {still})");
    }

    /// S515: split screen's plane lanes sleep a parked car woken in a frame on that frame, as a lone
    /// Sim's plane lane does since S510 (R53's oracle: the original's sleep test reads only the
    /// car's step, not whether it was awake before). R53's shape on the flat: a lone Sim's player 1
    /// flies the disc's biplane 100 ft off while player 2's rider wrecks on the way to the disc's
    /// truck (tick 4) and the wreck bike tumbles into its tail, as R53's lone-Sim ride
    /// (c16_fly.rs's `r53_ride`) has it. The same ride in split screen, with a lone plane (seat 0
    /// flies, seat 1 wrecks) and with two flown together (seats 0 and 1 fly, seat 2 wrecks), has the
    /// truck awake on the same ticks as the lone Sim's, and asleep on the rest.
    #[test]
    fn split_screens_plane_lanes_sleep_the_truck_on_a_lone_sims_ticks() {
        use game_render::disc::Disc;
        use game_sim::bike_col::{self, BikeCol};
        use game_sim::flight_search::{self, Rays};
        let Ok(mut disc) = Disc::open_configured() else {
            eprintln!("skipped: no disc configured");
            return;
        };
        let res = disc.res("Tracks\\free09_ss_2.res").expect("the split track's archive");
        let read = |name: String| res.read_suffix(&name).unwrap_or_else(|e| panic!("{e}"));
        let col = std::sync::Arc::new(
            BikeCol::load(&read(bike_col::rays_file(bike_col::MODEL)), &read(bike_col::shape_file(bike_col::MODEL)))
                .expect("the bike's collision files"),
        );
        let archives: Vec<String> = disc.entries().iter().map(|e| e.name.clone()).filter(|n| n.to_ascii_lowercase().ends_with(".res")).collect();
        let phy = archives.iter().filter(|n| n.to_ascii_lowercase().starts_with("bike\\")).find_map(|b| disc.res(b).ok()?.read_suffix("race125p.phy").ok()).expect("race125p.phy");
        let tables = game_sim::ride::Tables::build();
        let phy = game_sim::phy::Phy::read_bytes(&phy, &tables.curve);
        let name = disc.entries().iter().find(|e| e.name.eq_ignore_ascii_case("machine.res")).expect("machine.res").name.clone();
        let machines = disc.res(&name).expect("machine.res");
        let plane = game_sim::phy::Plane::read_bytes(&machines.read_suffix(game_sim::phy::BIPLANE_PHY).expect("biplane.phy"));
        let rays = game_sim::track::Rays::parse(&machines.read_suffix(flight_search::BIPLANE_RAYS).expect("biplanem.col")).expect("its rays");
        let hull = game_sim::track::Mesh::parse(&machines.read_suffix(game_sim::flight::HULL).expect("biplanef.col")).expect("its hull");
        let flight = |x: f32| {
            let mut f = game_sim::flight::Flight::new(&plane).with_rays(Rays::of(&rays)).with_hull(hull.clone());
            f.place(Vf::new(x, 4.0, -10.0, 1.0), Vf::new(0.0, 0.0, 1.0, 0.0), &tables.acos);
            f.body.velocity = Vf::new(0.0, 0.0, 40.0, 1.0);
            f
        };
        let spots = crate::vehicle::in_play(b"[Machines]\nNumberOfMachines = 1\n[Machine1]\nType = Monster\nPosition = 0, 5, 25\nDirection = 0, 0, 1\n");
        let mut suffixed = |s: &str| archives.iter().find_map(|n| disc.res(n).ok()?.read_suffix(s).ok()).unwrap_or_else(|| panic!("no {s}"));
        let (wreck_bike, thrown) = (suffixed("wreckbike.phy"), suffixed("mrider.phy"));
        let rider = |x: f32| {
            let mut sim = Sim::new(0x515);
            std::sync::Arc::make_mut(&mut sim.phy).collisions = phy.collisions;
            let mounts = game_sim::stock::mounts(&sim.phy);
            sim.rider = Rider::new(&sim.phy, mounts, Vf::new(x, 1.0, 0.0, 1.0), game_sim::stock::FACING, Default::default());
            sim.rider.carries_bike_col(std::sync::Arc::clone(&col));
            let (part, wrecks) = (game_sim::phy::Part::read_bytes(&wreck_bike, "PhysicsPart1"), game_sim::phy::Wrecks::read_bytes(&thrown));
            sim.rider.carries_wreck(part, wrecks, game_sim::ride::WRECK_INERTIA);
            // Off while the bike settles and sets off; on for the strike (the wrecking rider's only).
            sim.rider.sense.wrecks_enabled = false;
            sim
        };
        const TICKS: usize = 90;
        // Per tick: whether the wrecking rider is down, the truck's z and whether it is awake.
        type Track = Vec<(bool, f32, bool)>;
        // The lone Sim: player 1 flies (its bike stands 100 ft off), player 2 wrecks.
        let lone_sim = |speed: f32| -> Track {
            let mut world = Flat::default();
            let mut sim = rider(100.0);
            let other = rider(0.0).rider;
            sim.add_player((*sim.phy).clone(), other);
            let in_play = crate::vehicle::InPlay::settled(&spots, &[false], &mut |n| machines.read_suffix(n).ok(), &mut world, &tables);
            assert_eq!(in_play.len(), 1, "the truck is parked");
            in_play.fresh().hand_to(&mut sim, &[Kind::Bike, Kind::Bike]);
            assert_eq!(sim.parked_cars.len(), 1, "the lone Sim holds the truck");
            let pads = [Report::idle(); PADS];
            let controls = sim.poll(DT, &pads);
            sim.step(DT, &controls, &mut world);
            sim.plane = Some(flight(100.0));
            sim.others[0].rider.ride.chassis.vel = Vf::new(0.0, 0.0, speed, 0.0);
            let mut track = Vec::new();
            for t in 0..TICKS {
                sim.others[0].rider.sense.wrecks_enabled = t >= 4;
                let controls = sim.poll(DT, &pads);
                sim.step(DT, &controls, &mut world);
                assert!(sim.plane.is_some(), "tick {t}: player 1 flies on");
                let p = &sim.parked_cars[0];
                track.push((sim.others[0].rider.crash.is_some(), p.machine.body.position.z(), p.awake()));
            }
            track
        };
        // Split screen: `fliers` seats fly 100 ft off to either side, the last seat wrecks.
        let split_ride = |fliers: usize, speed: f32| -> Track {
            let xs = [100.0, -100.0];
            let mut sims: Vec<Sim> = xs[..fliers].iter().map(|&x| rider(x)).collect();
            sims.push(rider(0.0));
            let me = fliers;
            let mut world = split(sims);
            let in_play = crate::vehicle::InPlay::settled(&spots, &vec![false; me + 1], &mut |n| machines.read_suffix(n).ok(), &mut world.place, &tables);
            for s in &mut world.seats {
                s.garage.in_play = in_play.fresh();
            }
            world.simulate(DT, Input::default(), &mut Default::default());
            // The garage takes the flight as online's follows a seat's (N17).
            for (s, &x) in world.seats.iter_mut().zip(&xs[..fliers]) {
                s.sim.plane = Some(flight(x));
                s.garage.follow(&s.sim);
                s.sim.plane = None;
            }
            world.seats[me].sim.rider.ride.chassis.vel = Vf::new(0.0, 0.0, speed, 0.0);
            let mut track = Vec::new();
            for t in 0..TICKS {
                world.seats[me].sim.rider.sense.wrecks_enabled = t >= 4;
                world.simulate(DT, Input::default(), &mut Default::default());
                for i in 0..fliers {
                    assert!(world.seats[i].garage.flight_flown().is_some(), "tick {t}: seat {i} flies on");
                }
                let s = &world.seats[me].sim;
                let p = &s.parked_cars[0];
                track.push((s.rider.crash.is_some(), p.machine.body.position.z(), p.awake()));
            }
            track
        };
        let woken = |track: &Track| track.iter().enumerate().filter(|(_, t)| t.2).map(|(k, _)| k).collect::<Vec<_>>();
        // At 25 and 35 ft/s the wreck bike's later taps wake the truck and it steps to rest in the
        // same frame: with S487's rule a lone plane's truck was awake on ticks [25, 26, 27, 29, 31]
        // and [15, 17, 19], a lone Sim's on [25, 26, 27] and [15]. At 60 ft/s it is shoved and
        // sleeps some ticks later (the same with or without the rule).
        for speed in [25.0, 35.0, 60.0] {
            let (sim, lone, together) = (lone_sim(speed), split_ride(1, speed), split_ride(2, speed));
            println!("{speed} ft/s: truck awake on ticks {:?} in a lone Sim, {:?} beside a lone plane, {:?} beside two", woken(&sim), woken(&lone), woken(&together));
            let from = sim.iter().position(|t| t.0).expect("the lone Sim's player 2 wrecks");
            assert_eq!(lone.iter().position(|t| t.0), Some(from), "{speed} ft/s: beside a lone plane the rider wrecks on the lone Sim's tick");
            assert_eq!(together.iter().position(|t| t.0), Some(from), "{speed} ft/s: beside two planes the rider wrecks on the lone Sim's tick");
            assert!(!woken(&sim).is_empty(), "{speed} ft/s: the wreck bike never woke the lone Sim's truck");
            assert!(woken(&sim).last() < Some(&(TICKS - 1)), "{speed} ft/s: the lone Sim's truck never went back to sleep");
            assert_eq!(woken(&lone), woken(&sim), "{speed} ft/s: beside a lone plane the truck is awake on other ticks than in a lone Sim");
            assert_eq!(woken(&together), woken(&sim), "{speed} ft/s: beside two planes the truck is awake on other ticks than in a lone Sim");
        }
    }

    // T21: R53's own image in split screen, beside a lone Sim.
    include!("split_contact_r53_tests.rs");
}

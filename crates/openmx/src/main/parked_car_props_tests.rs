#[cfg(test)]
mod parked_car_props {
    //! B109: split screen's shared parked cars meet the knockable props in their tires' sort, as a
    //! lone seat's Sim has them since B108 (`Parked::frame_among`): free09's sleeping truck stood
    //! over a sleeping prop wakes it in the shell's pass. Skips without the disc.
    use super::{Controls, Garage, Kind, PADS, PageShade, Report, Seat, World};
    use game_render::disc::Disc;
    use game_sim::air::AcosTable;
    use game_sim::biplane::Area;
    use game_sim::camera::CurveTable;
    use game_sim::car::{self, Car, CarModel, Machine, Parked, Store, collision_of_model};
    use game_sim::flight_search::Rays;
    use game_sim::phy::Ini;
    use game_sim::prop_set::PropSet;
    use game_sim::rider::Rider;
    use game_sim::tick::Game;
    use game_sim::track::{self, Scene};
    use game_sim::world::{Flat, Prop};
    use game_sim::{Input, Sim};
    use ps2_float::{F, Vf};
    use std::sync::Arc;

    const DT: F = F(game_sim::tick::DeltaTime::CAP_30);
    /// free09's terrain area, as `free09.scn` lays it.
    const FREE09: (f32, f32, f32, f32) = (3.0, 3.0, 9.0, 9.0);
    /// The heights (in the prop's reach, over its centre) the truck's tire is stood at, highest first (R83's).
    const UPS: [f32; 5] = [1.0, 0.6, 0.3, 0.0, -0.3];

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

    /// A rider on the stock bike at `at`, standing, wrecks off.
    fn rider_at(at: Vf) -> Sim {
        let mut sim = Sim::new(0xb109);
        let mounts = game_sim::stock::mounts(&sim.phy);
        sim.rider = Rider::new(&sim.phy, mounts, at, game_sim::stock::FACING, Default::default());
        sim.rider.sense.wrecks_enabled = false;
        sim
    }

    /// free09's knockable props off the disc, every one asleep where the scene put it.
    fn knockables(disc: &mut Disc) -> PropSet {
        let name = disc.entries().iter().find(|e| e.name.eq_ignore_ascii_case("Tracks\\free09.res")).map(|e| e.name.clone()).expect("free09.res");
        let res = disc.res(&name).expect("free09's archive");
        let toy = Ini::parse_bytes(&res.read_suffix("free09.toy").expect("free09.toy"));
        let scene = Scene::parse(&res.read_suffix("free09.scn").expect("free09.scn")).expect("free09.scn parses");
        let (x, z, sx, sz) = FREE09;
        let (set, said) = PropSet::load(
            &toy,
            "Tracks\\Free09\\",
            &scene.models,
            &mut |p| res.read(p).ok(),
            &mut |p| res.read_suffix(p).ok(),
            Some(Area::new(F(x), F(z), F(sx), F(sz))),
        );
        assert!(said.is_empty(), "free09 loads whole: {said:?}");
        set
    }

    /// free09's monster truck off the disc, parked asleep at the origin.
    fn truck(disc: &mut Disc) -> Parked {
        let res = disc.res("machine.res").expect("machine.res");
        let kind = car::Kind::MonsterTruck;
        let car = Arc::new(Car::read_bytes(&res.read(kind.phy()).expect("the truck's phy"), kind));
        let model = CarModel::read(&res.read("monstertruck\\anim\\monstertruck.psg").expect("the truck's model")).expect("the truck's model reads");
        let rays = track::Rays::parse(&res.read(kind.rays()).expect("the truck's rays")).expect("the truck's rays parse");
        let hull = Arc::new(track::Mesh::parse(&res.read(kind.hull()).expect("the truck's hull")).expect("the truck's hull parses"));
        let (at, nose, up) = (Vf::new(0.0, 0.0, 0.0, 1.0), Vf::new(0.0, 0.0, 1.0, 0.0), Vf::new(0.0, 1.0, 0.0, 0.0));
        let mut machine = Machine::new(&car, &model, at, nose, up);
        machine.body.enabled = false;
        let collision = collision_of_model(&car, &model, &machine.body, nose, up, Rays::of(&rays));
        let rest = machine.matrix;
        Parked { car, hull, machine, collision, rest, store: Store { at, nose, up }, model: Arc::new(model) }
    }

    /// Which props of `set` are awake, by (collection, object).
    fn awake(set: &PropSet) -> Vec<(usize, usize)> {
        (set.collections.iter().enumerate())
            .flat_map(|(c, coll)| coll.bones.iter().enumerate().filter(|(_, b)| b.body.enabled).map(move |(o, _)| (c, o)))
            .collect()
    }

    /// The truck's machine matrix moved so one of its tires stands over one of `set`'s sleeping props,
    /// a few heights, until its frame among the props (game-sim's own, `Parked::frame_among`) wakes
    /// one: the truck so stood, and the prop it wakes.
    fn over_a_prop(parked: &Parked, set: &PropSet, place: &mut Flat) -> Option<(Parked, (usize, usize), Vf)> {
        let (acos, curve) = (AcosTable::build(), CurveTable::build());
        for (c, coll) in set.collections.iter().enumerate() {
            for (o, object) in coll.objects.iter().enumerate() {
                let Some(mesh) = set.shapes[c][o].as_ref() else { continue };
                let (_, centre, F(reach)) = Prop::posed(mesh, &PropSet::matrix(&object.node));
                // Over the flat floor, so the prop is what a sort ray meets first.
                if centre.y() < reach + 1.0 {
                    continue;
                }
                for k in 0..parked.machine.wheels.len() {
                    for up in UPS {
                        let mut p = parked.clone();
                        let mount = p.machine.wheels[k].mount;
                        let at = Vf::new(centre.x() + 0.13 - mount.x(), centre.y() + up * reach - mount.y(), centre.z() + 0.07 - mount.z(), 1.0);
                        p.machine.matrix.0[3] = at;
                        let mut tried = set.clone();
                        p.frame_among(place, DT, &acos, &curve, Some(&mut tried));
                        if awake(&tried).contains(&(c, o)) {
                            let mut p = parked.clone();
                            p.machine.matrix.0[3] = at;
                            return Some((p, (c, o), centre));
                        }
                    }
                }
            }
        }
        None
    }

    /// **The shell's shared sleeping truck wakes a sleeping prop under it** (B109). Two seats ride
    /// free09's props far off; seat 0 holds the parked truck, asleep, its machine matrix over a prop
    /// that game-sim's own frame of it wakes. One pass of the shell's world with no plane or car up
    /// frames it among the seats' one prop set, and the prop is awake after.
    #[test]
    fn the_shells_shared_sleeping_truck_wakes_a_prop_under_it() {
        let Ok(mut disc) = Disc::open_configured() else {
            eprintln!("skipped: no disc configured");
            return;
        };
        let set = knockables(&mut disc);
        assert!(awake(&set).is_empty(), "free09's props load asleep");
        let parked = truck(&mut disc);
        let mut place = Flat::default();
        let (parked, prop, centre) = over_a_prop(&parked, &set, &mut place).expect("a prop the sleeping truck's sort wakes");
        // Its frame alone (`Parked::frame`) meets no prop.
        let mut alone = parked.clone();
        alone.frame(&mut place, DT, &AcosTable::build(), &CurveTable::build());
        assert!(!alone.awake(), "the truck sleeps on");
        let far = |dx: f32| rider_at(Vf::new(centre.x() + dx, 1.0, centre.z() + 400.0, 1.0));
        let mut sims = vec![far(0.0), far(40.0)];
        sims[0].traffic.props = set;
        sims[0].parked_cars = vec![parked];
        let mut world = World { place, seats: sims.into_iter().map(seat).collect(), tape: None, played_dt: None, bike_order: Default::default() };
        world.simulate(DT, Input::default(), &mut Default::default());
        let truck = world.seats[0].sim.parked_cars.first().expect("seat 0 holds the truck after the pass");
        assert!(!truck.awake(), "the truck sleeps on");
        let woken = awake(&world.seats[0].sim.traffic.props);
        println!("prop {prop:?} at {centre:?}; awake after the pass: {woken:?}");
        assert!(woken.contains(&prop), "the shell's pass framed the sleeping truck among no props: prop {prop:?} sleeps on");
    }
}

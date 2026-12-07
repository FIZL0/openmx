//! A parked car asleep in a driven car's world, or in two planes' joint world, still gets its
//! preforce every frame (B102), as on the ground (B97a) and in a lone plane's world (B97): the
//! original's node update runs the sleeping car's whole `car_preforce` (its controls, cofg travel,
//! the tires' clear, the contact sort and the four probes) whatever else is in its node.
//!
//! The ground lane's sleeping frame ([`Parked::frame`], proved bit for bit against free09's node
//! update by tests/asleep_car_preforce.rs) is the reference: the same sleeping truck in the other
//! lanes moves its tires' probe normals and normals as the car sees them as it does.

use std::sync::Arc;

use game_render::disc::Disc;
use game_sim::air::AcosTable;
use game_sim::archive::Res;
use game_sim::camera::CurveTable;
use game_sim::car::{self, Car, CarModel, InPlane, Kind, Machine, Parked, Store, collision_of_model, parked_spawn};
use game_sim::eco::{Trees, Wooded};
use game_sim::flight::{self, Flight, Fly, Met};
use game_sim::flight_search::{self, Rays};
use game_sim::phy::{self, Plane};
use game_sim::track::{self, Scene, Terrain};
use game_sim::world::{Ground, Place, Props};
use ps2_float::{F, Vf};
use ps2_oracle::skip;

const TRUCK_MODEL: &str = "monstertruck\\anim\\monstertruck.psg";
/// The original's frame time while free09 loads.
const DT: f32 = 0.03333;
/// Frames the truck sleeps in the lane under test.
const ASLEEP: usize = 6;

fn bits3(v: Vf) -> [u32; 3] {
    [v.x().to_bits(), v.y().to_bits(), v.z().to_bits()]
}

/// free09's terrain, props and trees, out of the disc's two track archives.
fn on_free09<R>(disc: &mut Disc, f: impl FnOnce(&mut Wooded<Place<'_>>) -> R) -> R {
    let names = ["Tracks\\free09.res", "Tracks\\free09_2.res"];
    let parts: Vec<(Vec<u8>, Res)> = names.iter().filter_map(|n| disc.member(n).ok()).filter_map(|b| Res::parse(&b).ok().map(|r| (b, r))).collect();
    let by_end = |end: &str| {
        let want = end.to_ascii_lowercase();
        parts.iter().find_map(|(b, r)| {
            let e = r.entries.iter().find(|e| {
                let n = e.name.to_ascii_lowercase();
                n == want || n.ends_with(&format!("\\{want}"))
            })?;
            r.read(b, e).ok()
        })
    };
    let (bytes, res) = &parts[0];
    let member = |end: &str| res.read(bytes, res.entries.iter().find(|e| e.name.to_ascii_lowercase().ends_with(end)).unwrap()).unwrap();
    let scene = Scene::parse(&member(".scn")).unwrap();
    let leaf = scene.terrain_file.to_ascii_lowercase().replace(".trn", ".ps2.trn");
    let terrain_file = by_end(leaf.rsplit('\\').next().unwrap()).unwrap();
    let terrain = Terrain::parse(&terrain_file).unwrap();
    let (props, _) = Props::load(&scene, |want| by_end(want).ok_or_else(|| format!("no {want}")));
    let ground = Ground::new(&terrain, &scene.terrain);
    let (trees, _) = Trees::on_ground(&member(".esb"), &ground, &CurveTable::build()).unwrap();
    f(&mut Wooded { world: Place { ground, props }, trees })
}

/// The truck's parts out of machine.res: its car, model, rays and hull.
struct Truck {
    car: Arc<Car>,
    model: CarModel,
    rays: track::Rays,
    hull: Arc<track::Mesh>,
}

impl Truck {
    /// A truck standing at the ground under `near`, as a parked car is put down.
    fn parked(&self, world: &mut Wooded<Place<'_>>, near: Vf) -> Parked {
        let at = parked_spawn(world, &self.model, near);
        let (nose, up) = (Vf::new(0.0, 0.0, 1.0, 0.0), Vf::new(0.0, 1.0, 0.0, 0.0));
        let machine = Machine::new(&self.car, &self.model, at, nose, up);
        let collision = collision_of_model(&self.car, &self.model, &machine.body, nose, up, Rays::of(&self.rays));
        let rest = game_sim::math::Mat4::IDENTITY;
        Parked { car: self.car.clone(), hull: self.hull.clone(), machine, collision, rest, store: Store { at, nose, up }, model: Arc::new(self.model.clone()) }
    }
}

/// The disc's machine.res, the truck out of it and the biplane, or a skip.
fn parts() -> Option<(Disc, Truck, Flight)> {
    let mut disc = Disc::open_configured().map_err(|why| skip(&why)).ok()?;
    let res = disc.res("machine.res").unwrap();
    let kind = Kind::MonsterTruck;
    let truck = Truck {
        car: Arc::new(Car::read_bytes(&res.read(kind.phy()).unwrap(), kind)),
        model: CarModel::read(&res.read(TRUCK_MODEL).unwrap()).unwrap(),
        rays: track::Rays::parse(&res.read(kind.rays()).unwrap()).unwrap(),
        hull: Arc::new(track::Mesh::parse(&res.read(kind.hull()).unwrap()).unwrap()),
    };
    let plane = Plane::read_bytes(&res.read(phy::BIPLANE_PHY).unwrap());
    let rays = track::Rays::parse(&res.read(flight_search::BIPLANE_RAYS).unwrap()).unwrap();
    let hull = track::Mesh::parse(&res.read(flight::HULL).unwrap()).unwrap();
    let plane = Flight::new(&plane).with_rays(Rays::of(&rays)).with_hull(hull);
    Some((disc, truck, plane))
}

/// The truck on free09's ground stepped by the ground lane until it rests, then put to sleep.
fn asleep(world: &mut Wooded<Place<'_>>, truck: &Truck, acos: &AcosTable, curve: &CurveTable) -> Parked {
    let mut p = truck.parked(world, Vf::new(4594.0, 135.0, 3838.0, 1.0));
    for _ in 0..400 {
        if p.frame(world, F(DT), acos, curve) {
            p.sleep();
            return p;
        }
    }
    panic!("the truck never came to rest on free09");
}

/// Its tires' probe normals and normals as the car sees them.
fn tires(p: &Parked) -> Vec<[[u32; 3]; 2]> {
    p.machine.wheels.iter().map(|w| [bits3(w.probe_normal), bits3(w.car_normal)]).collect()
}

/// Steps `lane`'s sleeping truck beside the ground lane's for [`ASLEEP`] frames and asserts their
/// tires stay one, and that the ground lane's sleeping preforce moved them at all (so a lane that
/// skips it is caught).
fn matches_the_ground_lane(
    world: &mut Wooded<Place<'_>>,
    asleep: Parked,
    acos: &AcosTable,
    curve: &CurveTable,
    what: &str,
    mut lane: impl FnMut(&mut Wooded<Place<'_>>, Parked) -> Parked,
) {
    let mut want = asleep.clone();
    let mut got = asleep;
    let before = tires(&want);
    for frame in 0..ASLEEP {
        assert!(!want.frame(world, F(DT), acos, curve), "{what} frame {frame}: the ground lane's truck sleeps on");
        got = lane(world, got);
        assert!(!got.awake(), "{what} frame {frame}: the truck sleeps on");
        assert_eq!(tires(&got), tires(&want), "{what} frame {frame}: the tires' probe normals and normals as the car sees them");
        assert_eq!(bits3(got.machine.body.position), bits3(want.machine.body.position), "{what} frame {frame}: the body stays put");
    }
    assert_ne!(tires(&want), before, "the sleeping preforce moves the tires' normals at all");
}

/// **A sleeping truck in a driven car's world probes as on the ground** (B102): a second truck
/// driven 200 ft off ([`Machine::step_cars`], the parked cars handed in and back as the shell's
/// car ride does, [`car::cars_in_car`]) never strikes it, and the sleeping truck's tires move as the
/// ground lane's sleeping frame moves them.
#[test]
fn a_sleeping_truck_in_a_driven_cars_world_probes_as_on_the_ground() {
    let Some((mut disc, truck, _)) = parts() else { return };
    on_free09(&mut disc, |world| {
        let (acos, curve) = (AcosTable::build(), CurveTable::build());
        let parked = asleep(world, &truck, &acos, &curve);
        let mut driven = truck.parked(world, Vf::new(4594.0 + 200.0, 135.0, 3838.0, 1.0));
        matches_the_ground_lane(world, parked, &acos, &curve, "driven car's world", |world, p| {
            let mut cars = vec![p];
            let mut met = Met::default();
            let awake = car::cars_in_car(&mut cars, &mut met);
            let Parked { car, machine, collision, hull, .. } = &mut driven;
            machine.step_cars(car, world, collision, &mut met, Some(hull), F(DT), &acos, &curve, &mut |_| F::ZERO);
            assert!(met.cars.iter().all(|c| !c.stepped), "the driven truck never reaches the sleeping one");
            let _ = car::cars_from_car(&mut cars, &mut met, &awake);
            cars.pop().unwrap()
        });
    });
}

/// **A sleeping truck in two planes' joint world probes as on the ground** (B102): split screen's
/// two planes flown together 600 ft over it ([`flight::frames_together`], the cars handed in as
/// the shell's world pass does, [`game_sim::wreck_plane::search_downed_parked_by`]) never strike
/// it, and the sleeping truck's tires move as the ground lane's sleeping frame moves them.
#[test]
fn a_sleeping_truck_in_two_planes_world_probes_as_on_the_ground() {
    let Some((mut disc, truck, plane)) = parts() else { return };
    on_free09(&mut disc, |world| {
        let (acos, curve) = (AcosTable::build(), CurveTable::build());
        let tables = game_sim::Sim::new(0x5241).tables;
        let parked = asleep(world, &truck, &acos, &curve);
        let over = parked.machine.body.position;
        let facing = Vf::new(0.0, 0.0, 1.0, 0.0);
        let (mut one, mut two) = (plane.clone(), plane.clone());
        one.place(over.add(Vf::new(0.0, 600.0, 0.0, 0.0)), facing, &acos);
        two.place(over.add(Vf::new(60.0, 600.0, 0.0, 0.0)), facing, &acos);
        matches_the_ground_lane(world, parked, &acos, &curve, "two planes' world", |world, p| {
            let mut cars = vec![p];
            let (mut m1, mut m2) = (Met::default(), Met::default());
            let ins: Vec<Vec<_>> = [&one, &two].iter().map(|f| game_sim::parked_wreck::cars_in_plane(&cars, 2, f.body.position, &*world)).collect();
            let (_downed, wrecked) = game_sim::wreck_plane::search_downed_parked_by(&mut [], &[&one, &two], &ins, F(DT), world, &mut [&mut m1, &mut m2]);
            assert!(wrecked.iter().all(|s| !s), "no wreck bike strikes it");
            m1.cars = std::mem::take(&mut cars).into_iter().enumerate().map(|(k, p)| InPlane::new(p, k)).collect();
            {
                let mut fleet = [
                    Fly { flight: &mut one, pad: Default::default(), met: Some(&mut m1), bikes: &[] },
                    Fly { flight: &mut two, pad: Default::default(), met: Some(&mut m2), bikes: &[] },
                ];
                let _ = flight::frames_together(F(DT), &mut fleet, world, &tables.ride);
            }
            assert!(m1.cars.iter().all(|c| !c.stepped), "the planes never reach the sleeping truck");
            m1.cars.pop().unwrap().parked
        });
    });
}

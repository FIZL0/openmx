//! B110: an awake parked car stepped in a plane's world meets the knockable props in its tires'
//! sort and wakes a sleeping one it struck, as on the ground (B108, [`Parked::frame_among`]): the
//! original's sort (0x00397120) is the same code awake or asleep (R83), whatever world the car's
//! node is in.
//!
//! free09's truck in recording2's image, woken, its machine matrix (`+0x5c0`) stood over a sleeping
//! prop where the original's sort meets it (tests/parked_car_sort_props.rs), its body where it
//! stands, far from the prop, so its search strikes nothing. A lone biplane flies 600 ft over it,
//! never reaching it or the prop, and the truck steps in the plane's world
//! ([`Flight::frame_props`], the cars handed in as the Sim's lane does): the prop wakes.
//!
//! Skipped with a line where the disc, the kit or the state is not there.

use std::sync::Arc;

use game_render::disc::Disc;
use game_sim::air::AcosTable;
use game_sim::archive::Res;
use game_sim::biplane::Area;
use game_sim::camera::CurveTable;
use game_sim::car::{Car, CarModel, InPlane, Kind, Machine, Parked, Store, collision_of_model};
use game_sim::eco::{Trees, Wooded};
use game_sim::flight::{self, Flight, Met};
use game_sim::flight_search::{self, Rays};
use game_sim::math::Mat4;
use game_sim::phy::{self, Ini, Plane};
use game_sim::prop_set::PropSet;
use game_sim::track::{self, Scene, Terrain};
use game_sim::world::{Ground, Place, Props};
use ps2_float::{F, Vf};
use ps2_oracle::{Ee, Kit, addr, skip};

const STATE: &str = "recording2.p2m2_SaveState.eeMemory.bin";
/// free09's truck in recording2's image, asleep.
const TRUCK: u32 = 0x00e1_e210;
const TRUCK_MODEL: &str = "monstertruck\\anim\\monstertruck.psg";
/// The original's tire contact sort and a tire's clear (research/oracle.txt S229a).
const SORT: u32 = 0x0039_7120;
const TIRE_CLEAR: u32 = 0x0039_af70;
const BUDGET: u64 = 200_000_000;
/// The car's body, spawn (position, nose, up), nearby search, machine matrix and four tires.
const BODY: u32 = 0x160;
const SEARCH: u32 = 0x16c;
const SPAWN: u32 = 0x270;
const FACING: u32 = 0x280;
const UP: u32 = 0x290;
const MATRIX: u32 = 0x5c0;
const TIRES: [u32; 4] = [0x548, 0x54c, 0x550, 0x554];
/// A tire's mount, sorted word and struck collision object.
const MOUNT: u32 = 0x80;
const SORTED: u32 = 0xb8;
const STRUCK: u32 = 0x1ac;
/// A collidable's class, centre, reach, mover, collision object, category and flags; a knockable
/// prop's category, and the flag its body's wake sets.
mod col {
    pub const CLASS: u32 = 2;
    pub const CENTRE: u32 = 0x40;
    pub const REACH: u32 = 0x60;
    pub const MOVER: u32 = 0x7c;
    pub const OBJECT: u32 = 0x80;
    pub const CATEGORY: u32 = 0x84;
    pub const FLAGS: u32 = 0x116;
    pub const PROP: u32 = 0x18;
    pub const AWAKE: u8 = 0x10;
}
/// free09's terrain area, as `free09.scn` lays it.
const FREE09: (f32, f32, f32, f32) = (3.0, 3.0, 9.0, 9.0);
/// The heights (in the prop's reach, over its centre) the truck is stood at, highest first, R83's.
const UPS: [f32; 5] = [1.0, 0.6, 0.3, 0.0, -0.3];
/// How far (x, z ft) off the prop's centre the sort ray is stood.
const OFF: [f32; 2] = [0.13, 0.07];
/// The original's frame time while free09 loads.
const DT: f32 = 0.03333;

fn quad(ee: &Ee, at: u32) -> Vf {
    Vf::from_bits([0, 4, 8, 12].map(|i| ee.u32_at(at + i)))
}

fn bits3(v: Vf) -> [u32; 3] {
    [v.x().to_bits(), v.y().to_bits(), v.z().to_bits()]
}

/// free09's terrain, props and trees, out of the disc's two track archives (tests/asleep_car_preforce.rs).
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

/// free09's knockable props off the disc, every one asleep where the scene put it (tests/prop_wheel_gather.rs).
fn knockables(disc: &mut Disc) -> PropSet {
    let name = disc.entries().iter().find(|e| e.name.eq_ignore_ascii_case("Tracks\\free09.res")).map(|e| e.name.clone()).unwrap();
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

/// The port's prop (collection, object) whose collidable's centre and reach have these bits.
fn port_prop(set: &PropSet, centre: Vf, reach: F) -> Option<(usize, usize)> {
    for (c, coll) in set.collections.iter().enumerate() {
        for (o, object) in coll.objects.iter().enumerate() {
            let Some(mesh) = set.shapes[c][o].as_ref() else { continue };
            let (_, at, radius) = game_sim::world::Prop::posed(mesh, &PropSet::matrix(&object.node));
            if bits3(at) == bits3(centre) && radius.to_bits() == reach.to_bits() {
                return Some((c, o));
            }
        }
    }
    None
}

fn awake(set: &PropSet, (c, o): (usize, usize)) -> bool {
    set.collections[c].bones[o].body.enabled
}

/// The machine matrix at which the original's sort, sleeping prop `prop` at the head of the
/// truck's list, hands one of its tires the prop's contact: the truck level, stood over it at each
/// of [`UPS`] until a tire takes it (tests/parked_car_sort_props.rs's run).
fn original(ee: &mut Ee, prop: u32) -> Option<Mat4> {
    let c = TRUCK;
    let search = ee.u32_at(c + SEARCH);
    let first = ee.u32_at(search);
    let mount = quad(ee, ee.u32_at(c + TIRES[1]) + MOUNT);
    let centre = quad(ee, prop + col::CENTRE);
    let reach = ee.f32_at(prop + col::REACH);
    let obj = ee.u32_at(prop + col::OBJECT);
    ee.mark();
    ee.set_u32(first, prop);
    ee.set_f32(first + 4, 0.0);
    let tires = TIRES.map(|o| ee.u32_at(c + o));
    let mut met = None;
    for up in UPS {
        let at = [centre.x() - mount.x() + OFF[0], centre.y() + up * reach - 4.0, centre.z() - mount.z() + OFF[1]];
        for r in 0..4u32 {
            for k in 0..3u32 {
                let v = if r == 3 { at[k as usize] } else if r == k { 1.0 } else { 0.0 };
                ee.set_f32(c + MATRIX + 16 * r + 4 * k, v);
            }
            ee.set_f32(c + MATRIX + 16 * r + 12, if r == 3 { 1.0 } else { 0.0 });
        }
        for t in tires {
            ee.call(TIRE_CLEAR, &[u64::from(t)], &[], BUDGET);
        }
        ee.call(SORT, &[u64::from(c)], &[], BUDGET);
        if tires.iter().any(|&t| ee.u32_at(t + SORTED) == 1 && ee.u32_at(t + STRUCK) == obj) {
            met = Some(Mat4([0, 1, 2, 3].map(|r| quad(ee, c + MATRIX + 16 * r))));
            break;
        }
    }
    ee.undo();
    met
}

/// The sleeping props of recording2's image a tire's sort can meet: prop mesh collidables (class 2,
/// category 0x18) with a collision object, no mover, can be struck, asleep.
fn sleeping_props(ee: &Ee) -> Vec<u32> {
    (0x0010_0000..0x01ff_0000u32)
        .step_by(16)
        .filter(|&o| {
            ee.u8_at(o + col::CLASS) == 2
                && ee.u32_at(o + col::CATEGORY) == col::PROP
                && (0x0010_0000..0x01ff_0000).contains(&ee.u32_at(o + col::OBJECT))
                && ee.u8_at(o + col::FLAGS) & 0x1c != 0
                && ee.u8_at(o + col::FLAGS) & col::AWAKE == 0
                && ee.u32_at(o + col::MOVER) == 0
        })
        .collect()
}

/// The truck, its parked car, free09's props and the biplane, for `f`; skipped without the kit,
/// disc or state.
fn with_truck(f: impl FnOnce(&mut Ee, &mut Wooded<Place<'_>>, Parked, PropSet, Flight)) {
    let Some(kit) = Kit::load().map_err(|why| skip(&why)).ok() else { return };
    let Some(mut disc) = Disc::open_configured().map_err(|why| skip(&why)).ok() else { return };
    let Some(mut ee) = Ee::from_ram(&kit.ctx("states").join(STATE)).map_err(|why| skip(&why)).ok() else { return };
    ee.set(28, u64::from(addr("boot_gp").unwrap()));
    assert_eq!(ee.u32_at(ee.u32_at(TRUCK + BODY)), 0, "the image's truck is asleep");
    let res = disc.res("machine.res").unwrap();
    let kind = Kind::MonsterTruck;
    let car = Arc::new(Car::read_bytes(&res.read(kind.phy()).unwrap(), kind));
    let model = CarModel::read(&res.read(TRUCK_MODEL).unwrap()).unwrap();
    let rays = track::Rays::parse(&res.read(kind.rays()).unwrap()).unwrap();
    let hull = Arc::new(track::Mesh::parse(&res.read(kind.hull()).unwrap()).unwrap());
    let plane = Plane::read_bytes(&res.read(phy::BIPLANE_PHY).unwrap());
    let plane_rays = track::Rays::parse(&res.read(flight_search::BIPLANE_RAYS).unwrap()).unwrap();
    let plane_hull = track::Mesh::parse(&res.read(flight::HULL).unwrap()).unwrap();
    let plane = Flight::new(&plane).with_rays(Rays::of(&plane_rays)).with_hull(plane_hull);
    let set = knockables(&mut disc);
    on_free09(&mut disc, |world| {
        let (spawn, nose, up) = (quad(&ee, TRUCK + SPAWN), quad(&ee, TRUCK + FACING), quad(&ee, TRUCK + UP));
        let mut machine = Machine::new(&car, &model, spawn, nose, up);
        machine.body.enabled = false;
        let collision = collision_of_model(&car, &model, &machine.body, nose, up, Rays::of(&rays));
        let rest = Mat4::IDENTITY;
        let parked = Parked { car, hull, machine, collision, rest, store: Store { at: spawn, nose, up }, model: Arc::new(model) };
        f(&mut ee, world, parked, set, plane);
    });
}

/// **A woken parked truck stepped in a plane's world wakes a sleeping prop under its tires** (B110):
/// one lone plane's frame among the props ([`Flight::frame_props`]), the plane 600 ft over the
/// truck, the truck awake with its machine matrix over the prop and its body far from it: the prop
/// wakes through the truck's tires' sort alone, as [`Parked::frame_among`] wakes it on the ground.
#[test]
fn an_awake_parked_truck_in_a_planes_world_wakes_a_prop_under_it() {
    with_truck(|ee, world, parked, set, mut plane| {
        let (prop, matrix) = sleeping_props(ee).into_iter().find_map(|p| Some((p, original(ee, p)?))).expect("a prop the original's sort meets");
        let theirs = port_prop(&set, quad(ee, prop + col::CENTRE), F(ee.f32_at(prop + col::REACH))).unwrap();
        let far = parked.machine.body.position.sub(matrix.0[3]);
        assert!(far.x().hypot(far.z()) > 30.0, "the truck's body stands {far:?} off the prop");
        let acos = AcosTable::build();
        let tables = game_sim::Sim::new(0x5241).tables;
        let over = parked.machine.body.position;
        plane.place(over.add(Vf::new(0.0, 600.0, 0.0, 0.0)), Vf::new(0.0, 0.0, 1.0, 0.0), &acos);
        let mut p = parked.clone();
        let mut set = set.clone();
        p.machine.body.enabled = true;
        p.machine.matrix = matrix;
        assert!(p.awake(), "the truck is woken");
        assert!(!awake(&set, theirs), "{prop:#x}: the port's prop {theirs:?} asleep before");
        // The Sim's lane (S489): the cars' hulls and bodies into the plane's met, then the cars.
        let mut met = Met::default();
        let cars = vec![p];
        let ins = game_sim::parked_wreck::cars_in_plane(&cars, 1, plane.body.position, &*world);
        let (_downed, wrecked) = game_sim::wreck_plane::search_downed_parked(&mut [], &plane, &ins, F(DT), world, &mut met);
        assert!(wrecked.iter().all(|s| !s), "no wreck bike strikes it");
        met.cars = cars.into_iter().enumerate().map(|(k, p)| InPlane::new(p, k)).collect();
        let _ = plane.frame_props(F(DT), Default::default(), world, &tables.ride, &[], Some(&mut met), &mut set, 0);
        assert!(met.cars[0].stepped, "the woken truck steps in the plane's world");
        assert!(awake(&set, theirs), "{prop:#x}: the awake truck's sort in the plane's world wakes its prop {theirs:?}");
    });
}

/// **The same in two planes' joint world** (B110): split screen's two planes flown together 600 ft
/// over the woken truck ([`flight::frames_together_props`], the cars handed in as the shell's world
/// pass does, [`game_sim::wreck_plane::search_downed_parked_by`]): the prop under its tires wakes.
#[test]
fn an_awake_parked_truck_in_two_planes_world_wakes_a_prop_under_it() {
    with_truck(|ee, world, parked, set, plane| {
        let (prop, matrix) = sleeping_props(ee).into_iter().find_map(|p| Some((p, original(ee, p)?))).expect("a prop the original's sort meets");
        let theirs = port_prop(&set, quad(ee, prop + col::CENTRE), F(ee.f32_at(prop + col::REACH))).unwrap();
        let acos = AcosTable::build();
        let tables = game_sim::Sim::new(0x5241).tables;
        let over = parked.machine.body.position;
        let facing = Vf::new(0.0, 0.0, 1.0, 0.0);
        let (mut one, mut two) = (plane.clone(), plane);
        one.place(over.add(Vf::new(0.0, 600.0, 0.0, 0.0)), facing, &acos);
        two.place(over.add(Vf::new(60.0, 600.0, 0.0, 0.0)), facing, &acos);
        let mut p = parked.clone();
        let mut set = set.clone();
        p.machine.body.enabled = true;
        p.machine.matrix = matrix;
        assert!(!awake(&set, theirs), "{prop:#x}: the port's prop {theirs:?} asleep before");
        let mut cars = vec![p];
        let (mut m1, mut m2) = (Met::default(), Met::default());
        let ins: Vec<Vec<_>> = [&one, &two].iter().map(|f| game_sim::parked_wreck::cars_in_plane(&cars, 2, f.body.position, &*world)).collect();
        let (_downed, wrecked) = game_sim::wreck_plane::search_downed_parked_by(&mut [], &[&one, &two], &ins, F(DT), world, &mut [&mut m1, &mut m2]);
        assert!(wrecked.iter().all(|s| !s), "no wreck bike strikes it");
        m1.cars = std::mem::take(&mut cars).into_iter().enumerate().map(|(k, p)| InPlane::new(p, k)).collect();
        {
            let mut fleet = [
                flight::Fly { flight: &mut one, pad: Default::default(), met: Some(&mut m1), bikes: &[] },
                flight::Fly { flight: &mut two, pad: Default::default(), met: Some(&mut m2), bikes: &[] },
            ];
            let _ = flight::frames_together_props(F(DT), &mut fleet, world, &tables.ride, Some((&mut set, &[0, 1])));
        }
        assert!(m1.cars[0].stepped, "the woken truck steps in the planes' world");
        assert!(awake(&set, theirs), "{prop:#x}: the awake truck's sort in two planes' world wakes its prop {theirs:?}");
    });
}

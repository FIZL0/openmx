//! B111: an awake parked car stepped in a driven car's world meets the knockable props in its
//! tires' sort and wakes a sleeping one it struck, as on the ground (B108) and in a plane's world
//! (B110, tests/awake_parked_car_sort_props.rs): the original's sort (0x00397120) is the same code
//! awake or asleep (R83), whatever world the car's node is in.
//!
//! free09's truck in recording2's image, woken, its machine matrix (`+0x5c0`) stood over a sleeping
//! prop where the original's sort meets it (tests/parked_car_sort_props.rs), its body where it
//! stands, far from the prop, so its search strikes nothing. A second truck is driven 600 ft over
//! it, never reaching it or the prop, and the parked truck steps in the driven truck's world
//! among the props ([`Machine::step_props_in`], the shell's car ride with traffic props; the cars
//! handed in as [`car::cars_in_car`] does): the prop wakes. [`Machine::step_cars`] is the same
//! world with no props at all, so it has none to wake.
//!
//! Skipped with a line where the disc, the kit or the state is not there.

use std::sync::Arc;

use game_render::disc::Disc;
use game_sim::air::AcosTable;
use game_sim::archive::Res;
use game_sim::biplane::Area;
use game_sim::camera::CurveTable;
use game_sim::car::{self, Car, CarModel, CarProps, Kind, Machine, Parked, Store, collision_of_model};
use game_sim::eco::{Trees, Wooded};
use game_sim::flight::Met;
use game_sim::flight_search::Rays;
use game_sim::math::Mat4;
use game_sim::phy::Ini;
use game_sim::prop_set::{PropMovers, PropSet};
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

/// The truck, its parked car, free09's props and a second truck 600 ft over it to drive, for `f`;
/// skipped without the kit, disc or state.
fn with_truck(f: impl FnOnce(&mut Ee, &mut Wooded<Place<'_>>, Parked, PropSet, Parked)) {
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
    let model = Arc::new(model);
    let set = knockables(&mut disc);
    let truck = |at: Vf, nose: Vf, up: Vf| {
        let machine = Machine::new(&car, &model, at, nose, up);
        let collision = collision_of_model(&car, &model, &machine.body, nose, up, Rays::of(&rays));
        let (car, hull, model) = (Arc::clone(&car), Arc::clone(&hull), Arc::clone(&model));
        Parked { car, hull, machine, collision, rest: Mat4::IDENTITY, store: Store { at, nose, up }, model }
    };
    on_free09(&mut disc, |world| {
        let (spawn, nose, up) = (quad(&ee, TRUCK + SPAWN), quad(&ee, TRUCK + FACING), quad(&ee, TRUCK + UP));
        let mut parked = truck(spawn, nose, up);
        parked.machine.body.enabled = false;
        let driven = truck(spawn.add(Vf::new(0.0, 600.0, 0.0, 0.0)), nose, up);
        f(&mut ee, world, parked, set, driven);
    });
}

/// **A woken parked truck stepped in a driven car's world wakes a sleeping prop under its tires**
/// (B111): one frame of a second truck driven 600 ft over it among the props
/// ([`Machine::step_props_in`], as the shell's car ride with traffic props steps it), the parked
/// truck awake with its machine matrix over the prop and its body far from it: the prop wakes
/// through the parked truck's tires' sort alone, as in a plane's world (B110).
#[test]
fn an_awake_parked_truck_in_a_driven_cars_world_wakes_a_prop_under_it() {
    with_truck(|ee, world, parked, set, mut driven| {
        let (prop, matrix) = sleeping_props(ee).into_iter().find_map(|p| Some((p, original(ee, p)?))).expect("a prop the original's sort meets");
        let theirs = port_prop(&set, quad(ee, prop + col::CENTRE), F(ee.f32_at(prop + col::REACH))).unwrap();
        let far = parked.machine.body.position.sub(matrix.0[3]);
        assert!(far.x().hypot(far.z()) > 30.0, "the truck's body stands {far:?} off the prop");
        let (acos, curve) = (AcosTable::build(), CurveTable::build());
        let mut p = parked;
        let mut set = set;
        p.machine.body.enabled = true;
        p.machine.matrix = matrix;
        assert!(p.awake(), "the truck is woken");
        assert!(!awake(&set, theirs), "{prop:#x}: the port's prop {theirs:?} asleep before");
        // The shell's car ride (S499): the parked cars into the driven car's met, then its step.
        let mut cars = vec![p];
        let mut met = Met::default();
        let was = car::cars_in_car(&mut cars, &mut met);
        let Parked { car, machine, collision, hull, .. } = &mut driven;
        let props = CarProps { set: &mut set, me: 0, hull: Some(hull) };
        let mut movers = PropMovers::default();
        machine.step_props_in(car, world, collision, Some(&mut met), props, &mut movers, F(DT), &acos, &curve, &mut |_| F::ZERO);
        assert!(met.cars[0].stepped, "the woken truck steps in the driven car's world");
        let _ = car::cars_from_car(&mut cars, &mut met, &was);
        assert!(awake(&set, theirs), "{prop:#x}: the awake truck's sort in the driven car's world wakes its prop {theirs:?}");
    });
}

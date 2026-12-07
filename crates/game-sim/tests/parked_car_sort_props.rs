//! B108: a parked car's tire contact sort meets the knockable props, and a hit wakes a sleeping
//! one, the port against the original's sort (0x00397120) run in the interpreter on recording2's
//! parked truck (R83, research/r83/r83_probe.rs).
//!
//! Each of free09's sleeping props is written into the truck's own nearby list (entry 0, distance
//! 0) and the truck's machine matrix (`+0x5c0`) set level over it, a few heights, until one of the
//! original's tires takes the prop's contact. The port's truck, asleep, sorts with the same matrix
//! among the same props ([`Machine::sort_contacts_waking`]): the same tire takes the same point and
//! normal, bit for bit, and the prop wakes in both.
//!
//! Skipped with a line where the disc, the kit or the state is not there.

use std::sync::Arc;

use game_render::disc::Disc;
use game_sim::air::AcosTable;
use game_sim::archive::Res;
use game_sim::biplane::Area;
use game_sim::camera::CurveTable;
use game_sim::car::{Car, CarModel, CarProps, Kind, Machine, Parked, Store, collision_of_model};
use game_sim::eco::{Trees, Wooded};
use game_sim::flight_search::{Knock, Rays};
use game_sim::math::Mat4;
use game_sim::phy::Ini;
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
/// A tire's mount, sorted word, ground point, normal and struck collision object.
mod tire {
    pub const MOUNT: u32 = 0x80;
    pub const SORTED: u32 = 0xb8;
    pub const POINT: u32 = 0x110;
    pub const NORMAL: u32 = 0x120;
    pub const STRUCK: u32 = 0x1ac;
}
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

/// The port's prop `(c, o)` as a tire's sort meets it alone: its mesh where its node stands it.
fn knock_of(set: &PropSet, (c, o): (usize, usize)) -> Knock<'_> {
    let mesh = set.shapes[c][o].as_ref().unwrap();
    let object = &set.collections[c].objects[o];
    let (to_world, centre, radius) = game_sim::world::Prop::posed(mesh, &PropSet::matrix(&object.node));
    let capacity = object.collision.as_ref().unwrap().record.capacity;
    Knock { mesh, to_world, centre, radius, velocity: set.collections[c].bones[o].body.velocity, capacity }
}

fn awake(set: &PropSet, (c, o): (usize, usize)) -> bool {
    set.collections[c].bones[o].body.enabled
}

/// What the original's sort did with the prop under it: the tire that took its contact, the
/// contact's point and normal, the matrix it stood at, and whether the prop woke.
struct Met {
    tire: usize,
    point: Vf,
    normal: Vf,
    matrix: Mat4,
    woke: bool,
}

/// The original's sort with sleeping prop `prop` at the head of the truck's list, the truck stood
/// over it at each of [`UPS`] until a tire takes it.
fn original(ee: &mut Ee, prop: u32) -> Option<Met> {
    let c = TRUCK;
    let search = ee.u32_at(c + SEARCH);
    let first = ee.u32_at(search);
    let mount = quad(ee, ee.u32_at(c + TIRES[1]) + tire::MOUNT);
    let centre = quad(ee, prop + col::CENTRE);
    let reach = ee.f32_at(prop + col::REACH);
    let obj = ee.u32_at(prop + col::OBJECT);
    ee.mark();
    ee.set_u32(first, prop);
    ee.set_f32(first + 4, 0.0);
    let tires = TIRES.map(|o| ee.u32_at(c + o));
    let mut met = None;
    for up in UPS {
        // Level, the front right tire's sort ray over the prop, a little off its centre (a ray down
        // a symmetric prop's apex meets two facets at one point, a tie either may win).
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
        if let Some(k) = tires.iter().position(|&t| ee.u32_at(t + tire::SORTED) == 1 && ee.u32_at(t + tire::STRUCK) == obj) {
            let t = tires[k];
            let matrix = Mat4([0, 1, 2, 3].map(|r| quad(ee, c + MATRIX + 16 * r)));
            let woke = ee.u8_at(prop + col::FLAGS) & col::AWAKE != 0;
            met = Some(Met { tire: k, point: quad(ee, t + tire::POINT), normal: quad(ee, t + tire::NORMAL), matrix, woke });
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

/// The truck, its parked car and free09's props, for `f`; skipped (None) without the kit, disc or state.
fn with_truck(f: impl FnOnce(&mut Ee, &mut Wooded<Place<'_>>, Parked, PropSet)) {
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
    let set = knockables(&mut disc);
    on_free09(&mut disc, |world| {
        let (spawn, nose, up) = (quad(&ee, TRUCK + SPAWN), quad(&ee, TRUCK + FACING), quad(&ee, TRUCK + UP));
        let mut machine = Machine::new(&car, &model, spawn, nose, up);
        machine.body.enabled = false;
        for (k, o) in TIRES.into_iter().enumerate() {
            let want = quad(&ee, ee.u32_at(TRUCK + o) + tire::MOUNT);
            assert_eq!(bits3(machine.wheels[k].mount), bits3(want), "tire {k}'s mount");
        }
        let collision = collision_of_model(&car, &model, &machine.body, nose, up, Rays::of(&rays));
        let rest = Mat4::IDENTITY;
        let parked = Parked { car, hull, machine, collision, rest, store: Store { at: spawn, nose, up }, model: Arc::new(model) };
        f(&mut ee, world, parked, set);
    });
}

/// **A sleeping parked truck's tire sort meets a sleeping prop and wakes it, as the original's**
/// (B108). For each of free09's sleeping props the original's sort meets, the port's sleeping truck
/// at the same matrix hands the same tire the same point and normal, and the prop wakes in both.
#[test]
fn a_parked_trucks_sort_meets_and_wakes_a_sleeping_prop_as_the_original() {
    with_truck(|ee, world, parked, set| {
        let props = sleeping_props(ee);
        assert!(props.len() >= 40, "recording2's sleeping props: {}", props.len());
        let mut compared = 0;
        for prop in props {
            let Some(want) = original(ee, prop) else { continue };
            let theirs = port_prop(&set, quad(ee, prop + col::CENTRE), F(ee.f32_at(prop + col::REACH)))
                .unwrap_or_else(|| panic!("the image's prop {prop:#x} is none of the port's"));
            assert!(!awake(&set, theirs), "{prop:#x}: the port's prop {theirs:?} asleep before");
            // The contact: the prop alone among the scene's, as the original's list has it.
            let mut p = parked.clone();
            p.machine.matrix = want.matrix;
            for w in &mut p.machine.wheels {
                w.sorted = false;
            }
            let Parked { car, machine, collision, .. } = &mut p;
            let struck = machine.sort_contacts_struck(car, collision, world, &[knock_of(&set, theirs)]);
            assert_eq!(struck, [0], "{prop:#x}: the port's sort strikes it");
            let w = &machine.wheels[want.tire];
            assert!(w.sorted, "{prop:#x}: the port's tire {} takes no contact", want.tire);
            assert_eq!(bits3(w.ground_point), bits3(want.point), "{prop:#x}: tire {}'s point {:?} want {:?}", want.tire, w.ground_point, want.point);
            assert_eq!(bits3(w.ground_normal), bits3(want.normal), "{prop:#x}: tire {}'s normal {:?} want {:?}", want.tire, w.ground_normal, want.normal);
            // The wake: among all of free09's props, the sleeping truck's sort wakes it.
            let mut p = parked.clone();
            let mut set = set.clone();
            p.machine.matrix = want.matrix;
            let Parked { car, machine, collision, .. } = &mut p;
            machine.sort_contacts_waking(car, collision, world, &mut set);
            assert!(machine.wheels[want.tire].sorted, "{prop:#x}: among all the props, tire {} takes a contact", want.tire);
            assert!(want.woke, "{prop:#x}: the original's sort wakes it");
            assert!(awake(&set, theirs), "{prop:#x}: the port's sort wakes its prop {theirs:?}");
            compared += 1;
        }
        eprintln!("{compared} sleeping props met and woken as the original's");
        assert!(compared >= 40, "only {compared} props compared (R83's run met 52)");
    });
}

/// **The sleeping truck's preforce reaches the sort with the props** ([`Parked::preforce_asleep_among`],
/// B97a's asleep frame): stood over a sleeping prop, its preforce wakes it.
#[test]
fn a_sleeping_trucks_preforce_wakes_a_prop_under_it() {
    with_truck(|ee, world, parked, set| {
        let (prop, want) = sleeping_props(ee).into_iter().find_map(|p| Some((p, original(ee, p)?))).expect("a prop the original's sort meets");
        let theirs = port_prop(&set, quad(ee, prop + col::CENTRE), F(ee.f32_at(prop + col::REACH))).unwrap();
        let mut p = parked.clone();
        let mut set = set.clone();
        p.machine.matrix = want.matrix;
        p.preforce_asleep_among(world, F(0.03333), &CurveTable::build(), Some(&mut set));
        assert!(!p.awake(), "the truck sleeps on");
        assert!(awake(&set, theirs), "{prop:#x}: the sleeping truck's preforce wakes its prop {theirs:?}");
    });
}

/// **A woken parked car's sort wakes a sleeping prop too** (B108): the original's sort is the same
/// code awake or asleep. The truck awake, its body far from the prop (its search strikes nothing)
/// and its machine matrix over it: one [`Parked::frame_among`] wakes the prop through its sort alone.
#[test]
fn an_awake_parked_trucks_frame_wakes_a_prop_under_it() {
    with_truck(|ee, world, parked, set| {
        let (prop, want) = sleeping_props(ee).into_iter().find_map(|p| Some((p, original(ee, p)?))).expect("a prop the original's sort meets");
        let theirs = port_prop(&set, quad(ee, prop + col::CENTRE), F(ee.f32_at(prop + col::REACH))).unwrap();
        let far = parked.machine.body.position.sub(want.matrix.0[3]);
        assert!(far.x().hypot(far.z()) > 30.0, "the truck's body stands {far:?} off the prop");
        let mut p = parked.clone();
        let mut set = set.clone();
        p.machine.body.enabled = true;
        p.machine.matrix = want.matrix;
        p.frame_among(world, F(0.03333), &AcosTable::build(), &CurveTable::build(), Some(&mut set));
        assert!(awake(&set, theirs), "{prop:#x}: the awake truck's frame wakes its prop {theirs:?}");
    });
}

/// **A driven car's sort wakes a sleeping prop too** (B108): the original's sort is the same code
/// driven or parked. The truck awake, its body where it stands (far from the prop, so its body's
/// search strikes nothing) and its machine matrix over the prop: one step among the props
/// ([`Machine::step_props`]) wakes the prop only through its tires' sort.
#[test]
fn a_driven_cars_sort_wakes_a_sleeping_prop() {
    with_truck(|ee, world, parked, set| {
        let (prop, want) = sleeping_props(ee).into_iter().find_map(|p| Some((p, original(ee, p)?))).expect("a prop the original's sort meets");
        let theirs = port_prop(&set, quad(ee, prop + col::CENTRE), F(ee.f32_at(prop + col::REACH))).unwrap();
        let far = parked.machine.body.position.sub(want.matrix.0[3]);
        assert!(far.x().hypot(far.z()) > 30.0, "the truck's body stands {far:?} off the prop");
        let Parked { car, mut machine, mut collision, .. } = parked.clone();
        let mut set = set.clone();
        machine.body.enabled = true;
        machine.matrix = want.matrix;
        let (acos, curve) = (AcosTable::build(), CurveTable::build());
        let props = CarProps { set: &mut set, me: 0, hull: None };
        machine.step_props(&car, world, &mut collision, None, Some(props), F(0.03333), &acos, &curve, &mut |_| F::ZERO);
        assert!(awake(&set, theirs), "{prop:#x}: the driven truck's sort wakes its prop {theirs:?}");
    });
}

//! A parked car asleep on the ground still gets its preforce every frame (B97a), as in the plane's
//! world (B97): free09's truck settled and put to sleep beside the original's, stepped by free09's
//! node update in the interpreter, then woken again.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::Arc;

use game_render::disc::Disc;
use game_sim::air::AcosTable;
use game_sim::archive::Res;
use game_sim::camera::CurveTable;
use game_sim::car::{Car, CarModel, Kind, Machine, Parked, Store, collision_of_model, parked_spawn};
use game_sim::eco::{Trees, Wooded};
use game_sim::flight_search::Rays;
use game_sim::track::{self, Scene, Terrain};
use game_sim::world::{Ground, Place, Props};
use ps2_float::{F, Vf};
use ps2_oracle::{Ee, Kit, addr, skip};

/// free09's truck in recording2's image.
const TRUCK: u32 = 0x00e1e210;
const TRUCK_MODEL: &str = "monstertruck\\anim\\monstertruck.psg";
/// The car's body, spawn (position, nose, up) and its four tires.
const BODY: u32 = 0x160;
const SPAWN: u32 = 0x270;
const FACING: u32 = 0x280;
const UP: u32 = 0x290;
const TIRES: [u32; 4] = [0x548, 0x54c, 0x550, 0x554];
/// A tire's normal as the car sees it, and its probe normal.
const TIRE_CAR_NORMAL: u32 = 0x130;
const TIRE_PROBE_NORMAL: u32 = 0x1d0;
/// The car's physics object wrapper: where it is in the car, its vtable and world node, and the
/// vtable's store, put-back and enable.
const WRAPPER: u32 = 0x50;
const WRAPPER_VTABLE: u32 = 0x38;
const WRAPPER_NODE: u32 = 0x134;
const WRAPPER_STORE: u32 = 0xe0;
const WRAPPER_PUT_BACK: u32 = 0xdc;
const WRAPPER_ENABLE: u32 = 0x124;
/// The original's frame time while free09 loads.
const LOAD_DT: f32 = 0.03333;
/// The frame the original's truck falls asleep on (S484).
const SLEEPS_ON: usize = 56;
/// Frames it sleeps, then frames after it is woken.
const ASLEEP: usize = 6;
const WOKEN: usize = 40;

/// The car's frame functions in the original (research/oracle.txt S149d, S229a).
const CAR_FUNCTIONS: [(&str, u32); 8] = [
    ("preforce", 0x0039_7500),
    ("controls", 0x0039_6870),
    ("cofg travel", 0x0039_7390),
    ("tire clear", 0x0039_af70),
    ("contact sort", 0x0039_7120),
    ("tire probe", 0x0039_b090),
    ("force", 0x0039_7f40),
    ("post", 0x003a_02f0),
];

fn quad(ee: &Ee, at: u32) -> Vf {
    Vf::from_bits([0, 4, 8, 12].map(|i| ee.u32_at(at + i)))
}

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

/// A hook that runs the function it stands on as a nested call, counting its calls on `car` (its
/// first argument) into `seen` under `name`.
fn count_calls(ee: &mut Ee, at: u32, name: &'static str, car: u32, seen: Rc<RefCell<BTreeMap<&'static str, usize>>>) {
    ee.hooks.insert(
        at,
        Box::new(move |ee: &mut Ee| {
            // The tires' own functions take the tire first and the car second.
            if (4..6).any(|k| ee.r(k) as u32 == car) || TIRES.iter().any(|&o| ee.u32_at(car + o) == ee.r(4) as u32) {
                *seen.borrow_mut().entry(name).or_default() += 1;
            }
            let (ra, sp, steps, stack) = (ee.r(31), ee.r(29), ee.steps, ee.stack);
            let args: Vec<u64> = (4..12).map(|k| ee.r(k)).collect();
            let floats: Vec<f32> = (12..16).map(|k| ee.f(k)).collect();
            ee.stack = (sp as u32 - 0x800) & !0xf;
            ee.call(at, &args, &floats, 2_000_000_000);
            ee.set(31, ra);
            ee.set(29, sp);
            (ee.steps, ee.stack, ee.pc) = (steps, stack, at);
        }),
    );
}

/// **The truck asleep on free09's ground still runs its preforce, and wakes as the original's**
/// (B97a). recording2's truck is put back at its spawn with its own calls and stepped by free09's
/// node update beside the port's [`Parked`] stepped by [`Parked::frame`], the ground lane's step
/// ([`game_sim::Sim`]'s parked cars' frame). Both sleep on frame 56. Asleep, the original runs the
/// truck's whole `car_preforce` (its controls, cofg travel, the tires' clear, the contact sort and
/// the four probes) but no force and no post, and the port's tires' probe normals and normals as
/// the car sees them are the original's bit for bit after each frame. Woken again with its own
/// enable, the truck's body is the original's bit for bit every frame after.
#[test]
fn a_sleeping_truck_on_the_ground_probes_and_wakes_as_the_original() {
    let Some(kit) = Kit::load().map_err(|why| skip(&why)).ok() else { return };
    let Some(mut disc) = Disc::open_configured().map_err(|why| skip(&why)).ok() else { return };
    let path = kit.ctx("states").join("recording2.p2m2_SaveState.eeMemory.bin");
    let Some(mut ee) = Ee::from_ram(&path).map_err(|why| skip(&why)).ok() else { return };
    ee.set(28, u64::from(addr("boot_gp").unwrap()));
    let res = disc.res("machine.res").unwrap();
    let kind = Kind::MonsterTruck;
    let car = Arc::new(Car::read_bytes(&res.read(kind.phy()).unwrap(), kind));
    let model = CarModel::read(&res.read(TRUCK_MODEL).unwrap()).unwrap();
    let rays = track::Rays::parse(&res.read(kind.rays()).unwrap()).unwrap();
    let hull = Arc::new(track::Mesh::parse(&res.read(kind.hull()).unwrap()).unwrap());
    on_free09(&mut disc, |world| {
        let (acos, curve) = (AcosTable::build(), CurveTable::build());
        let c = TRUCK;
        let w = c + WRAPPER;
        let vt = ee.u32_at(w + WRAPPER_VTABLE);
        let node = ee.u32_at(w + WRAPPER_NODE);
        let spot = ee.scratch(0);
        for (i, o) in [SPAWN, FACING, UP].into_iter().enumerate() {
            let v = ee.read(c + o, 16);
            ee.write(spot + 16 * i as u32, 16, v);
        }
        let (pos, dir, up) = (u64::from(spot), u64::from(spot + 16), u64::from(spot + 32));
        ee.call(ee.u32_at(vt + WRAPPER_STORE), &[u64::from(w), pos, dir, up], &[], 50_000_000);
        ee.call(ee.u32_at(vt + WRAPPER_PUT_BACK), &[u64::from(w)], &[], 50_000_000);
        ee.call(ee.u32_at(vt + WRAPPER_ENABLE), &[u64::from(w)], &[], 50_000_000);
        // The put-back leaves a few tire words from the image's own settle; a fresh tire has them zero.
        for t in TIRES.map(|o| ee.u32_at(c + o)) {
            for o in [0xe0, 0x1a0, 0x1e0, 0x1f4, 0x214, 0x230, 0x234, 0x238, 0x250, 0x254, 0x258, 0x2b0] {
                ee.set_u32(t + o, 0);
            }
        }
        let app = ee.u32_at(addr("app_pointer").unwrap());
        ee.set_f32(app + 0x344, LOAD_DT);
        ee.set_f32(app + 0x348, 1.0 / LOAD_DT);
        let b = ee.u32_at(c + BODY);
        let node_update = addr("collision_node_update").unwrap();

        let spawn = parked_spawn(world, &model, Vf::new(4594.0, 135.0, 3838.0, 1.0));
        assert_eq!(bits3(spawn), bits3(quad(&ee, c + SPAWN)), "spawn {spawn:?}");
        let (nose, up) = (quad(&ee, c + FACING), quad(&ee, c + UP));
        let machine = Machine::new(&car, &model, spawn, nose, up);
        let collision = collision_of_model(&car, &model, &machine.body, nose, up, Rays::of(&rays));
        // Where it last slept moves only the AI riders' hull of it, which this test leaves alone.
        let rest = game_sim::math::Mat4::IDENTITY;
        let mut p = Parked { car: car.clone(), hull, machine, collision, rest, store: Store { at: spawn, nose, up }, model: Arc::new(model.clone()) };

        let body_matches = |p: &Parked, ee: &Ee, when: &str| {
            let m = &p.machine.body;
            for (name, o, v) in [("position", 0x60, m.position), ("velocity", 0x70, m.velocity), ("quat", 0x170, m.quat), ("rates", 0x1b0, m.rates)] {
                let want = quad(ee, b + o);
                assert_eq!(bits3(v), bits3(want), "{when}: the truck's {name} {v:?} want {want:?}");
            }
        };
        let tires_match = |p: &Parked, ee: &Ee, when: &str| {
            for (k, o) in TIRES.into_iter().enumerate() {
                let t = ee.u32_at(c + o);
                let wheel = &p.machine.wheels[k];
                for (name, at, v) in [("probe normal", TIRE_PROBE_NORMAL, wheel.probe_normal), ("normal as the car sees it", TIRE_CAR_NORMAL, wheel.car_normal)] {
                    let want = quad(ee, t + at);
                    assert_eq!(bits3(v), bits3(want), "{when}: tire {k}'s {name} {v:?} want {want:?}");
                }
            }
        };

        // The settle: both step until they sleep, on the same frame.
        let mut slept = None;
        for frame in 0..200 {
            ee.call(node_update, &[u64::from(node)], &[LOAD_DT], 2_000_000_000);
            let resting = p.frame(world, F(LOAD_DT), &acos, &curve);
            body_matches(&p, &ee, &format!("settle frame {frame}"));
            let asleep = ee.u32_at(b) == 0;
            assert_eq!(resting, asleep, "settle frame {frame}: at rest");
            if resting {
                p.sleep();
                slept = Some(frame);
                break;
            }
        }
        assert_eq!(slept, Some(SLEEPS_ON));
        tires_match(&p, &ee, "the frame it falls asleep");

        // Asleep: which of the car's functions the original's node update runs on it.
        let seen = Rc::new(RefCell::new(BTreeMap::new()));
        for (name, at) in CAR_FUNCTIONS {
            count_calls(&mut ee, at, name, c, seen.clone());
        }
        let before = tire_normals(&ee, c);
        for frame in 0..ASLEEP {
            ee.call(node_update, &[u64::from(node)], &[LOAD_DT], 2_000_000_000);
            assert_eq!(ee.u32_at(b), 0, "asleep frame {frame}: the original's truck stays asleep");
            let resting = p.frame(world, F(LOAD_DT), &acos, &curve);
            assert!(!resting && !p.awake(), "asleep frame {frame}: the port's truck stays asleep");
            body_matches(&p, &ee, &format!("asleep frame {frame}"));
            tires_match(&p, &ee, &format!("asleep frame {frame}"));
        }
        for (_, at) in CAR_FUNCTIONS {
            ee.hooks.remove(&at);
        }
        let seen = seen.borrow().clone();
        eprintln!("the original's car functions on the sleeping truck over {ASLEEP} frames: {seen:?}");
        eprintln!("tire probe normals before sleeping {before:?}, after {:?}", tire_normals(&ee, c));
        let calls = |name| seen.get(name).copied().unwrap_or(0);
        for name in ["preforce", "controls", "cofg travel", "contact sort"] {
            assert_eq!(calls(name), ASLEEP, "{name} once a sleeping frame");
        }
        for name in ["tire clear", "tire probe"] {
            assert_eq!(calls(name), 4 * ASLEEP, "{name} once a tire a sleeping frame");
        }
        for name in ["force", "post"] {
            assert_eq!(calls(name), 0, "no {name} while asleep");
        }

        // Woken by its own enable (the struck listener's), it steps on as the original's.
        ee.call(ee.u32_at(vt + WRAPPER_ENABLE), &[u64::from(w)], &[], 50_000_000);
        p.struck();
        for frame in 0..WOKEN {
            ee.call(node_update, &[u64::from(node)], &[LOAD_DT], 2_000_000_000);
            let resting = p.frame(world, F(LOAD_DT), &acos, &curve);
            body_matches(&p, &ee, &format!("woken frame {frame}"));
            tires_match(&p, &ee, &format!("woken frame {frame}"));
            if resting {
                p.sleep();
            }
            assert_eq!(p.awake(), ee.u32_at(b) != 0, "woken frame {frame}: awake");
        }
    });
}

/// Each tire's probe normal in the original.
fn tire_normals(ee: &Ee, c: u32) -> Vec<[f32; 3]> {
    TIRES.map(|o| quad(ee, ee.u32_at(c + o) + TIRE_PROBE_NORMAL)).iter().map(|v| [v.x(), v.y(), v.z()]).collect()
}

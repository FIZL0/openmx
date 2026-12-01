//! **S505a: the bike's nearby search says when it gathered afresh.** The ride's truck list
//! ([`game_sim::ride::Ride::nearby_trucks`]) is refilled only on a whole gather, so the gather itself
//! reports one (`broad_phase::Search::gathered`): a gather forced in place, after the list named
//! more collidables than the world now has, keeps its centre and bound but is a whole gather too. And
//! a car put away leaves the kept list ([`truck_wheel::drop_put_away`]).

use game_sim::contact::Node as Frame;
use game_sim::flight_search::{self, Knocks, Rays};
use game_sim::math::{self, Mat4};
use game_sim::ray_probe;
use game_sim::track::{self, Mesh, Node, Placement, Points, Triangle};
use game_sim::truck_wheel::{self, Trucks};
use game_sim::world::{Prop, Props};
use ps2_float::{F, Vf};

/// A wall facing −z, ten feet wide and ten high, in its own space at the origin.
fn post() -> Mesh {
    let v = |x: f32, y: f32| [F(x), F(y), F::ZERO];
    Mesh {
        version: 0,
        surface: None,
        transform: [[F::ONE, F::ZERO, F::ZERO], [F::ZERO, F::ONE, F::ZERO], [F::ZERO, F::ZERO, F::ONE], [F::ZERO, F::ZERO, F::ZERO]],
        vertices: Points::Wide(vec![v(-5.0, 0.0), v(5.0, 0.0), v(5.0, 10.0), v(-5.0, 10.0)]),
        normals: None,
        nodes: vec![Node { volume: F::ZERO, centre: [F::ZERO, F(5.0), F::ZERO], half_extent: [F(5.0), F(5.0), F(0.5)], children: [0x8000, 0x8001] }],
        triangles: vec![
            Triangle { distance: F::ZERO, normal: [F::ZERO, F::ZERO, F(-1.0)], vertices: [0, 2, 1] },
            Triangle { distance: F::ZERO, normal: [F::ZERO, F::ZERO, F(-1.0)], vertices: [0, 3, 2] },
        ],
    }
}

fn at(x: f32, z: f32) -> Prop {
    let p = Placement { position: [F(x), F::ZERO, F(z)], look: [F::ZERO, F::ZERO, F::ONE], up: [F::ZERO, F::ONE, F::ZERO], ..Placement::default() };
    Prop::place(post(), &p)
}

/// `n` posts on a grid ten feet apart around the origin.
fn posts(n: usize) -> Props {
    Props { props: (0..n).map(|i| at((i % 6) as f32 * 10.0 - 25.0, (i / 6) as f32 * 10.0 - 25.0)).collect() }
}

/// A cross of rays twelve feet across.
fn rays() -> Rays {
    let p = |x: f32, y: f32, z: f32| Vf::new(x, y, z, 1.0);
    Rays {
        root: 0,
        nodes: vec![track::Node { volume: F::ZERO, centre: [F::ZERO, F(4.0), F::ZERO], half_extent: [F(6.0), F(1.0), F(6.0)], children: [0x8000, 0x8001] }],
        segments: vec![
            ray_probe::Segment { from: p(-6.0, 4.0, 0.0), to: p(6.0, 4.0, 0.0) },
            ray_probe::Segment { from: p(0.0, 4.0, -6.0), to: p(0.0, 4.0, 6.0) },
        ],
    }
}

fn node(x: f32, z: f32) -> Frame {
    let m: Mat4 = math::basis(Vf::new(x, 2.0, z, 1.0), Vf::new(0.0, 0.0, 1.0, 0.0), Vf::new(0.0, 1.0, 0.0, 0.0), false, true);
    Frame { rows: [m.0[0], m.0[1], m.0[2]], origin: m.0[3] }
}

/// A list first gathered says so, the same place again only measures it, and a list forgotten for
/// naming more collidables than the shrunk world has is gathered again in place, at the same centre
/// and bound, and says so.
#[test]
fn a_gather_forced_in_place_is_a_whole_gather() {
    flight_search::forget_worlds();
    let rays = rays();
    let here = node(0.0, 0.0);
    let field = Some(([F(-500.0), F(-500.0)], [F(500.0), F(500.0)]));
    let mut search = flight_search::search();
    let mut gathered = |props: &Props, search: &mut game_sim::broad_phase::Search| {
        flight_search::refresh_knocked(Some(props), None, Knocks::default(), field, &rays, &here, search, &[]);
        std::mem::take(&mut search.gathered)
    };
    let many = posts(36);
    assert!(gathered(&many, &mut search), "the first gather");
    let (centre, bound) = (search.centre, search.bound);
    let most = search.nearby.found.iter().map(|c| c.object).max().expect("posts gathered");
    assert!(!gathered(&many, &mut search), "the same place only measures again");
    let few = posts(2);
    assert!(most >= flight_search::FIRST + few.props.len(), "the list names a post past the shrunk world's: {most}");
    assert!(gathered(&few, &mut search), "the forced gather");
    assert_eq!((search.centre, search.bound), (centre, bound), "gathered in place: the old centre and bound");
}

/// The wheel scene's own forced gather on the bike's search (a fresh bike's seed) reports itself
/// too, so the ride's next once-a-tick gather, which only measures the list again, still refills
/// the truck list.
#[test]
fn a_scene_seed_gather_reports_itself() {
    flight_search::forget_worlds();
    let rays = rays();
    let here = node(0.0, 0.0);
    let field = Some(([F(-500.0), F(-500.0)], [F(500.0), F(500.0)]));
    let many = posts(36);
    let mut search = flight_search::search();
    drop(flight_search::Scene::ridden(Some(&many), None, Knocks::default(), field, &rays, &here, &mut search, false));
    assert!(search.built, "the scene seeded the list");
    flight_search::refresh_knocked(Some(&many), None, Knocks::default(), field, &rays, &here, &mut search, &[]);
    assert!(search.gathered, "the seed is still reported after a gather that only measured again");
}

/// A car put away (its slot empty, or no longer physical) leaves the kept list.
#[test]
fn a_put_away_car_leaves_the_list() {
    let trucks = Trucks { cars: vec![None, None, None], meshes: vec![None; 3] };
    let mut listed = vec![0, 2, 5];
    truck_wheel::drop_put_away(&mut listed, &trucks);
    assert!(listed.is_empty(), "{listed:?}");
}

/// A car still in its slot but put away (no longer physical) leaves the list, so the slot woken again
/// is not listed till a whole gather; a physical one stays. free06's company truck.
#[test]
fn a_put_away_car_in_its_slot_leaves_the_list() {
    use game_render::disc::Disc;
    use game_sim::physics_car::{self, PhysicsCar};
    let Some(mut disc) = Disc::open_configured().map_err(|why| ps2_oracle::skip(&why)).ok() else { return };
    let parts: Vec<_> = ["Tracks\\free06.res", "Tracks\\free06_2.res"].iter().filter_map(|n| disc.res(n).ok()).collect();
    let read = |want: &str| parts.iter().find_map(|r| r.read_suffix(want).ok()).unwrap_or_else(|| panic!("{want} in free06"));
    let model = "ctruck.psg";
    let (pco, psg) = (read(&physics_car::pco_file(model)), read(&game_sim::props::model_file("ctruck")));
    let (rays, shape) = (read(&game_sim::props::rays_file(model)), read(&game_sim::props::shape_file(model)));
    let truck = |physical: bool| {
        let mut t = PhysicsCar::load(&pco, &psg, Some(&rays), Some(&shape), None).expect("the truck");
        t.physical = physical;
        Some(t)
    };
    let trucks = Trucks { cars: vec![truck(true), truck(false), truck(true)], meshes: vec![None; 3] };
    let mut listed = vec![0, 1];
    truck_wheel::drop_put_away(&mut listed, &trucks);
    assert_eq!(listed, [0], "the put-away car's slot dropped, the physical one kept; slot 2 never listed");
    assert_eq!(truck_wheel::woken(&trucks), [0, 2], "a whole gather takes in every physical car");
}

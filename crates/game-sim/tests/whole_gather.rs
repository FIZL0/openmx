//! **S505a: the bike's nearby search says when it gathered afresh.** The ride's truck list
//! ([`game_sim::ride::Ride::nearby_trucks`]) is refilled only on a whole gather, so the gather itself
//! reports one ([`flight_search::refresh_knocked`]): a gather forced in place, after the list named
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
    let many = posts(36);
    assert!(flight_search::refresh_knocked(Some(&many), None, Knocks::default(), field, &rays, &here, &mut search, &[]), "the first gather");
    let (centre, bound) = (search.centre, search.bound);
    let most = search.nearby.found.iter().map(|c| c.object).max().expect("posts gathered");
    assert!(!flight_search::refresh_knocked(Some(&many), None, Knocks::default(), field, &rays, &here, &mut search, &[]), "the same place only measures again");
    let few = posts(2);
    assert!(most >= flight_search::FIRST + few.props.len(), "the list names a post past the shrunk world's: {most}");
    assert!(flight_search::refresh_knocked(Some(&few), None, Knocks::default(), field, &rays, &here, &mut search, &[]), "the forced gather");
    assert_eq!((search.centre, search.bound), (centre, bound), "gathered in place: the old centre and bound");
}

/// A car put away (its slot empty, or no longer physical) leaves the kept list.
#[test]
fn a_put_away_car_leaves_the_list() {
    let trucks = Trucks { cars: vec![None, None, None], meshes: vec![None; 3] };
    let mut listed = vec![0, 2, 5];
    truck_wheel::drop_put_away(&mut listed, &trucks);
    assert!(listed.is_empty(), "{listed:?}");
}

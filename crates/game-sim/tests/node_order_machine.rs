//! S514: a machine change in the riders' list order ([`game_sim::node_order`]), against the images
//! of riders who left the bike for another machine and of one who came back to it.
//!
//! The original's Switch To Machine wrecks the bike with reason `0xe`: its wreck bike's object
//! stands in the bike's slot of the level's collision node while the rider is up on the machine, as
//! a downed rider's does, and the way back is a put-back. C34's free06 ride shows the slot holding
//! the wreck bike on the buggy and the bike again once back on it; biplane.p2m2's state shows
//! player 1's wreck bike in its slot among three AI riders, between them, while player 1 flies. The
//! machine's own record is listed ahead of every rider's slot (it is built with the level).

use game_render::disc::Disc;
use game_sim::bike_col::{self, BikeCol};
use game_sim::node_order::{NodeOrder, Slot};
use game_sim::rider::Rider;
use game_sim::rider_contact::{slot_of, slot_on};
use game_sim::trick::Wreck;
use game_sim::Sim;
use ps2_oracle::{Ee, Kit, addr, skip};
use std::sync::Arc;

/// The wreck reason Switch To Machine leaves on the bike.
const SWITCHED: u32 = 0xe;

/// An image of the shared context's `states`, or `None` (a skip) when it is not there.
fn image(name: &str) -> Option<Ee> {
    let kit = Kit::load().map_err(|w| skip(&w)).ok()?;
    let path = kit.ctx("states").join(name);
    if !path.exists() {
        skip(&format!("{} is not there", path.display()));
        return None;
    }
    let mut ee = Ee::from_ram(&path).unwrap_or_else(|e| panic!("{e}"));
    ee.set(28, u64::from(addr("boot_gp").unwrap()));
    Some(ee)
}

/// A rider of the image: its player index, its wreck reason (`+0x748`), its bike's collision record
/// (`+0x7d0`) and its wreck bike's (the wreck part `+0x7a8`'s `+0x120`).
struct Player {
    index: usize,
    wreck: u32,
    bike: u32,
    wreck_bike: u32,
}

/// The ridden vehicles (type 2) down the game manager's actor list (`tests/two_p_world.rs`).
fn players(ee: &Ee) -> Vec<Player> {
    let manager = addr("game_manager").expect("kit.toml's game_manager");
    let mut out = Vec::new();
    let mut a = ee.u32_at(ee.u32_at(ee.u32_at(manager) + 0x34) + 0x34);
    while a != 0 && out.len() < 16 {
        let v = ee.u32_at(a);
        if ee.u32_at(v) == 2 {
            out.push(Player {
                index: ee.u32_at(ee.u32_at(v + 0x20) + 0x30) as usize,
                wreck: ee.u32_at(v + 0x748),
                bike: ee.u32_at(v + 0x7d0),
                wreck_bike: ee.u32_at(ee.u32_at(v + 0x7a8) + 0x120),
            });
        }
        a = ee.u32_at(a + 8);
    }
    out.sort_by_key(|p| p.index);
    out
}

/// The node's list (`+0x30` count, `+0x38` array): each object, as the rider whose slot it is and
/// what stands there, or `None` for an object that is no rider's (a machine's).
fn listed(ee: &Ee, node: u32, pl: &[Player]) -> Vec<Option<(usize, Slot)>> {
    (0..ee.u32_at(node + 0x30))
        .map(|k| ee.u32_at(ee.u32_at(node + 0x38) + 4 * k))
        .map(|o| {
            pl.iter().find_map(|p| match o {
                _ if o == p.bike => Some((p.index, Slot::Riding)),
                _ if o == p.wreck_bike => Some((p.index, Slot::Down)),
                _ => None,
            })
        })
        .collect()
}

/// The riders in the list's order, each with its slot, and whether every machine's object is
/// ahead of every rider's.
fn riders_listed(ee: &Ee, node: u32, pl: &[Player]) -> (Vec<(usize, Slot)>, bool) {
    let l = listed(ee, node, pl);
    let first_rider = l.iter().position(Option::is_some).unwrap_or(l.len());
    let machines_first = l[first_rider..].iter().all(Option::is_some);
    (l.into_iter().flatten().collect(), machines_first)
}

/// **C34's free06 ride: on the buggy and back on the bike.** Switched, the one rider's bike is
/// wrecked with [`SWITCHED`] and its wreck bike stands in its slot, behind the buggy's record; back
/// on the bike (`c34-free06-later`), the bike stands there. The port's order follows the same:
/// [`Slot::Down`] while up on the machine, a put-back on the way back.
#[test]
fn a_rider_on_the_buggy_holds_its_slot_with_the_wreck_bike() {
    // free06's level node; `c34-buggy-switched` is another free06 session's.
    let rides: [(&str, u32, Slot); 4] = [
        ("free06-switched.eeMemory.bin", 0x007d_0c00, Slot::Down),
        ("c34-free06-buggy-switched.ee.bin", 0x007d_0c00, Slot::Down),
        ("c34-free06-later.ee.bin", 0x007d_0c00, Slot::Riding),
        ("c34-buggy-switched.ee.bin", 0x007d_0d50, Slot::Down),
    ];
    let mut seen = 0;
    for (name, node, want) in rides {
        let Some(ee) = image(name) else { continue };
        let pl = players(&ee);
        assert_eq!(pl.len(), 1, "{name}: one rider");
        assert_eq!(pl[0].wreck, if want == Slot::Down { SWITCHED } else { 0 }, "{name}: the bike's wreck reason");
        let l = listed(&ee, node, &pl);
        assert_eq!(l.len(), 2, "{name}: the buggy's record and the rider's slot");
        assert_eq!(l[0], None, "{name}: the buggy's record first");
        assert_eq!(l[1], Some((0, want)), "{name}: what stands in the rider's slot");
        let mut order = NodeOrder::saved(&[0], 1);
        order.follow(&[want]);
        assert_eq!(order.listed(), [0], "{name}: the port's order");
        seen += 1;
    }
    if seen > 0 {
        assert_eq!(seen, 4, "every image");
    }
}

/// **biplane.p2m2's state: player 1 flies among three AI riders.** Player 1's bike is wrecked with
/// [`SWITCHED`], and its wreck bike stands in its slot between the AI riders' (one of them down
/// too), behind the plane's record: player 1 leaving did not move the others. The port's order,
/// started from that list and followed with player 1 [`Slot::Down`] while it flies, keeps it; the
/// landing back on the bike is a put-back, swap-last and on the end.
#[test]
fn a_flying_rider_holds_its_slot_among_the_ai_riders() {
    let Some(ee) = image("biplane.p2m2_SaveState.eeMemory.bin") else { return };
    let pl = players(&ee);
    assert_eq!(pl.iter().map(|p| p.index).collect::<Vec<_>>(), [0, 1, 2, 3], "four riders");
    assert_eq!(pl[0].wreck, SWITCHED, "player 1's bike is switched away from");
    let (riders, machines_first) = riders_listed(&ee, 0x0060_b200, &pl);
    assert!(machines_first, "the plane's record is ahead of the riders");
    assert_eq!(riders, [(1, Slot::Down), (2, Slot::Riding), (0, Slot::Down), (3, Slot::Riding)], "the riders' slots");
    let mut order = NodeOrder::saved(&[1, 2, 0, 3], 4);
    let flying = [Slot::Down, Slot::Down, Slot::Riding, Slot::Riding];
    order.follow(&flying);
    assert_eq!(order.listed(), [1, 2, 0, 3], "flying moves nobody");
    order.follow(&[Slot::Riding, Slot::Down, Slot::Riding, Slot::Riding]);
    assert_eq!(order.listed(), [1, 2, 3, 0], "back on the bike: swap-last, on the end");
}

/// The port's slot of a rider up on another machine is its downed one's, whatever its own wreck.
#[test]
fn the_ports_rider_on_a_machine_stands_down_in_its_slot() {
    let Ok(mut disc) = Disc::open_configured() else {
        skip("no disc configured");
        return;
    };
    let res = disc.res("Tracks\\free09_ss_2.res").expect("the split track's archive");
    let read = |name: String| res.read_suffix(&name).unwrap_or_else(|e| panic!("{e}"));
    let col = Arc::new(
        BikeCol::load(&read(bike_col::rays_file(bike_col::MODEL)), &read(bike_col::shape_file(bike_col::MODEL)))
            .expect("the bike's collision files"),
    );
    let sim = Sim::new(0x5354);
    let mounts = game_sim::stock::mounts(&sim.phy);
    let mut r = Rider::new(&sim.phy, mounts, game_sim::stock::SPAWN, game_sim::stock::FACING, Default::default());
    assert_eq!(slot_on(&r, true), Slot::Away, "no files, in no slot");
    r.carries_bike_col(col);
    assert_eq!((slot_of(&r), slot_on(&r, true)), (Slot::Riding, Slot::Down));
    r.state.wreck = Some(Wreck(5));
    assert_eq!((slot_of(&r), slot_on(&r, true)), (Slot::Down, Slot::Down));
}

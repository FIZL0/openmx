//! S88: the two riders' collisions in the original's split screen, replayed in the port bit for bit.
//!
//! S93 captured two rides with both riders in every row (`tests/split.rs`) and saved the original's
//! RAM at the tick before each named contact. The rider-against-rider ones are the long ride's 3403
//! (P1 at speed into P2 standing: P1 goes over the bars) and the short ride's 5998 (P2 into P1: P2 goes
//! over). Each image is the row before its contact, and the interpreter running the level's collision
//! node from it (every object's list emptied, every object's search, then the bikes' updates, each
//! resolving its own list at the top of its substeps) lands on the contact row for both chassis. So:
//!
//! - [`the_original_tick_from_each_image_is_the_contact_row`]: the image, the tick and the wreck;
//! - [`the_port_finds_the_originals_contacts`]: [`rider_contact::gather_in`] on the frames, in the
//!   original's list order, against the original's search, every field, and the captured entries;
//! - [`the_port_resolves_every_rider_call_as_the_original`]: every resolve the original makes for a
//!   rider in the tick, the port's [`Bump::resolve`] on the same RAM gives the same bits, for both
//!   chassis;
//! - [`the_tick_with_the_ports_resolve_is_the_contact_row`]: the port's resolve standing in for the
//!   original's, the tick still lands on the row and the same rider wrecks;
//! - [`the_original_steps_the_last_player_first`]: the order (S78's open question), which the port's
//!   `Sim::step_all` follows.
//!
//! The long ride's 3414 (P2 sliding into P1's wreck) is the original's side only
//! ([`the_original_tick_into_the_wreck_is_row_3414`]); the biplane wrecks are S87's. The images and
//! captures are game data, git-ignored (`s93-long-3413.ram` is S88's own, made the way S93 made the
//! others): absent, the tests skip.
//!
//! S158 adds a contact in C10's 2p state ([`TWO_P`]: Race500P, 60 Hz, no person needed): the rear
//! strike, a generated two-pad tape (`context/recordings/split/s158/rear.p2m2`) steering P2 into
//! P1's back, captured as `capture/2p/s158-rear.csv` with an image a frame
//! (`states/s158/rear-<frame>.ram`). Its 128378 (P2's frame struck by P1's body ray, P1 thrown off
//! the back) is a third [`NAMED`] contact through all the tests above;
//! [`the_rear_strikes_images_are_one_ride`] ties the images to each other and to the capture, and
//! [`the_original_tick_into_the_wreck_is_row_128380`] is P2 riding on into P1's wreck, the original's
//! side only, as 3414.
//!
//! S504 adds three more in that state, tapes grown by `research/s504/pilot.py`: a head-on (128255), P2
//! landing on P1 (128315) and a side swipe (129028), each a [`NAMED`] contact. The 2p state's node
//! lists P2's bike before P1's, S93's the other way (they swap in the middle of the long ride), and the
//! search goes in that order, so the port is given it ([`rider_contact::gather_in`]).
//!
//! S513: what moves that order is the riders' put-backs ([`game_sim::node_order`]), which the port's
//! sim follows; [`the_ports_list_order_is_every_images`] follows each capture's wrecks to every image.

use game_render::disc::Disc;
use game_sim::bike_col::{self, BikeCol};
use game_sim::contact::{Collider, Contact, Node, Ridden, Vehicle};
use game_sim::math::Mat4;
use game_sim::node_order::{NodeOrder, Slot};
use game_sim::phy::Phy;
use game_sim::ride::Tables;
use game_sim::rider_contact::{self, Bump, Seat};
use ps2_float::{F, Vf};
use ps2_oracle::{Ee, Kit, addr, skip};
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;

/// Whichever of `rels` is there, the first first (S93's images and captures moved into `states/s93/`
/// when the contexts were merged).
fn first_of(rels: &[String]) -> Option<PathBuf> {
    let kit = Kit::load().map_err(|why| skip(&why)).ok()?;
    let found = rels.iter().flat_map(|rel| [kit.root.join("context").join(rel), kit.ctx(rel)]).find(|p| p.exists());
    if found.is_none() {
        skip(&format!("none of {rels:?} is there"));
    }
    found
}

/// A RAM image S93 or S158 saved, ready to call into.
fn image(name: &str) -> Option<Ee> {
    let path = first_of(&[format!("states/s93/{name}.ram"), format!("states/{name}.ram")])?;
    let mut ee = Ee::from_ram(&path).unwrap_or_else(|e| panic!("{e}"));
    ee.set(28, u64::from(addr("boot_gp").unwrap()));
    Some(ee)
}

/// The split track's bike: `phy` (the ride's bikes' tuning) and the bike's collision files.
fn disc(tables: &Tables, phy: &str) -> Option<(Phy, BikeCol)> {
    let mut disc = match Disc::open_configured() {
        Ok(d) => d,
        Err(why) => {
            skip(&why);
            return None;
        }
    };
    let res = disc.res("Tracks\\free09_ss_2.res").expect("the split track's archive");
    let read = |name: String| res.read_suffix(&name).unwrap_or_else(|e| panic!("{e}"));
    let col = BikeCol::load(&read(bike_col::rays_file(bike_col::MODEL)), &read(bike_col::shape_file(bike_col::MODEL)))
        .expect("the bike's collision files");
    let bikes: Vec<String> = disc
        .entries()
        .iter()
        .map(|e| e.name.clone())
        .filter(|n| {
            let n = n.to_ascii_lowercase();
            n.starts_with("bike\\") && n.ends_with(".res")
        })
        .collect();
    let phy = bikes
        .iter()
        .find_map(|b| disc.res(b).ok()?.read_suffix(phy).ok())
        .unwrap_or_else(|| panic!("{phy} in a bike archive"));
    Some((Phy::read_bytes(&phy, &tables.curve), col))
}

/// One split capture's rows by column (the reader of `tests/split.rs`, cut to what this needs).
struct Split {
    cols: HashMap<String, usize>,
    rows: Vec<Vec<String>>,
}

impl Split {
    fn load(name: &str) -> Option<Split> {
        let leaf = name.rsplit('/').next().unwrap();
        let path = first_of(&[format!("capture/{name}.csv"), format!("states/s93/{leaf}.csv")])?;
        let text = std::fs::read_to_string(path).expect("read the capture");
        let mut lines = text.lines();
        let cols = lines.next().expect("a header").split(',').enumerate().map(|(i, c)| (c.to_string(), i)).collect();
        let rows = lines.map(|l| l.split(',').map(str::to_string).collect()).collect();
        Some(Split { cols, rows })
    }

    fn text(&self, row: usize, col: &str) -> &str {
        &self.rows[row][*self.cols.get(col).unwrap_or_else(|| panic!("no column {col}"))]
    }

    fn u32(&self, row: usize, col: &str) -> u32 {
        let s = self.text(row, col);
        s.parse().unwrap_or_else(|_| panic!("{col} in row {row}: {s:?}"))
    }

    /// The captured float, exact: the capture prints an f32 widened to f64.
    fn f32(&self, row: usize, col: &str) -> f32 {
        let s = self.text(row, col);
        let v = s.parse::<f64>().unwrap_or_else(|_| panic!("{col} in row {row}: {s:?}"));
        assert_eq!(f64::from(v as f32), v, "{col} in row {row} is not an f32");
        v as f32
    }

    fn row_at(&self, frame: u32) -> usize {
        (0..self.rows.len()).find(|&r| self.u32(r, "frame_counter") == frame).unwrap_or_else(|| panic!("no row for frame {frame}"))
    }

    fn vec3(&self, row: usize, col: &str) -> [u32; 3] {
        ["x", "y", "z"].map(|c| self.f32(row, &format!("{col}.{c}")).to_bits())
    }
}

/// A named rider-against-rider contact: the image of the tick before, its capture, the contact's
/// frame, and each rider's wreck reason after the tick (the one who strikes at speed goes over the
/// bars, 1; the one standing is shoved and stays up).
///
/// `p1_torn`: the row caught P1 between P2's update and its own. The capture is read while the game
/// runs, and 5998's row has P1 exactly as P2's push left it — its centre is 5997's to the bit, and
/// 5999's has moved by two ticks' worth — so P1 is compared there, P2 at the tick's end. (3403's row
/// is torn later on: both chassis are the tick's end, but P1's wreck shows a row late, at 3404.)
///
/// `before_torn`: what the row before caught mid-frame, so the image is not compared there (S158's
/// rear strike: see [`TWO_P`]).
///
/// `after`: the image of the contact's frame, where the rows around it were read after P2's update and
/// before P1's, so they hold P2 a frame on (S504's landing, however often it is recorded): before the
/// contact P2 is compared a row earlier, and after it, which no row holds, with this image.
struct Named {
    image: &'static str,
    capture: &'static str,
    frame: u32,
    wreck: [u32; 2],
    p1_torn: bool,
    before_torn: &'static [&'static str],
    after: Option<&'static str>,
    state: &'static State,
}

const NAMED: [Named; 6] = [
    Named {
        image: "s93-long-3402",
        capture: "split/splitscreen",
        frame: 3403,
        wreck: [1, 0],
        p1_torn: false,
        before_torn: &[],
        after: None,
        state: &SPLIT,
    },
    Named {
        image: "s93-short-5997",
        capture: "split/splitscreen2",
        frame: 5998,
        wreck: [0, 1],
        p1_torn: true,
        before_torn: &[],
        after: None,
        state: &SPLIT,
    },
    // S158's rear strike: P2 at 70 ft/s into P1 standing. One of P1's body rays finds P2's frame (the
    // mirror on P2's list), and P1 comes off the back (4); P2 rides on at half its speed.
    Named {
        image: "s158/rear-128377",
        capture: "2p/s158-rear",
        frame: 128378,
        wreck: [4, 0],
        p1_torn: false,
        before_torn: &["p2 force", "p2 moment"],
        after: None,
        state: &TWO_P,
    },
    // S504's head-on: P1 at 39 ft/s and P2 at 44 into each other in the air. Each has two rays of its
    // own and two mirrors of the other's on its list; P2 goes over the bars, P1 stays up.
    Named {
        image: "s504/head_on-128254",
        capture: "2p/s504-head_on",
        frame: 128255,
        wreck: [0, 1],
        p1_torn: false,
        before_torn: &[],
        after: None,
        state: &TWO_P,
    },
    // S504's landing: P2 comes down off a jump on P1 standing. One of P1's rays finds P2; P1 is crushed
    // (7) and P2 rides on.
    Named {
        image: "s504/landing-128314",
        capture: "2p/s504-landing",
        frame: 128315,
        wreck: [7, 0],
        p1_torn: false,
        before_torn: &[],
        after: Some("s504/landing-128315"),
        state: &TWO_P,
    },
    // S504's side swipe: the two alongside at 47 and 50 ft/s, leaning together. One ray each; both stay up.
    Named {
        image: "s504/swipe-129027",
        capture: "2p/s504-swipe",
        frame: 129028,
        wreck: [0, 0],
        p1_torn: false,
        before_torn: &[],
        after: None,
        state: &TWO_P,
    },
];

/// S158's rear strike's images by the frame each ends (`context/states/s158/rear-<frame>.ram`): the
/// ticks up to the contact, the contact's (128378), and P2 riding into P1's wreck after it — into
/// P1's frozen frame and the wreck bike, then (128392) the wreck bike alone.
const REAR: [u32; 9] = [128376, 128377, 128378, 128379, 128380, 128381, 128391, 128392, 128413];

fn rear(frame: u32) -> Option<Ee> {
    image(&format!("s158/rear-{frame}"))
}

/// The images are one ride: from each, the original's tick on the next frame's dt is the next image,
/// both riders' chassis, lists and wreck reasons to the bit; and the capture holds each image a row
/// on (see [`TWO_P`]), but for row 128378, read inside the contact's frame.
#[test]
fn the_rear_strikes_images_are_one_ride() {
    let Some(cap) = Split::load("2p/s158-rear") else { return };
    for f in REAR {
        let Some(ee) = rear(f) else { return };
        let pl = two_p_players(&ee);
        let row = cap.row_at(f) + 1;
        let off = against_row([quantities(&ee, pl, 0), quantities(&ee, pl, 1)], &cap, row);
        let torn: &[&str] = match f {
            128376 => &["p2 "],
            128377 => &["p2 force", "p2 moment"],
            _ => &[],
        };
        assert_eq!(off.into_iter().filter(|b| !torn.iter().any(|t| b.starts_with(t))).collect::<Vec<_>>(), Vec::<String>::new(), "image {f}");
    }
    // row 128377 was read after the node's update of P2 and before P1's: its P2 is image 128377's
    let (Some(ee), row) = (rear(128377), cap.row_at(128377)) else { return };
    let pl = two_p_players(&ee);
    let off = against_row([quantities(&ee, pl, 0), quantities(&ee, pl, 1)], &cap, row);
    assert_eq!(off.into_iter().filter(|b| b.starts_with("p2 ")).collect::<Vec<_>>(), Vec::<String>::new(), "row 128377's P2");
    for pair in REAR.windows(2).filter(|w| w[1] == w[0] + 1) {
        let (Some(mut ee), Some(next)) = (rear(pair[0]), rear(pair[1])) else { return };
        let pl = two_p_players(&ee);
        let recs = records(&ee, pl);
        let dt = cap.f32(cap.row_at(pair[1]), "dt");
        ee.call(NODE_UPDATE, &[u64::from(TWO_P.node)], &[dt], BUDGET);
        for p in 0..2 {
            assert_eq!(quantities(&ee, pl, p), quantities(&next, pl, p), "{} ticked: p{}'s chassis", pair[0], p + 1);
            let (got, want) = (list_at(&ee, recs[p], &recs), list_at(&next, recs[p], &recs));
            assert_eq!(got.len(), want.len(), "{} ticked: p{}'s list", pair[0], p + 1);
            for (k, (a, b)) in got.iter().zip(&want).enumerate() {
                assert_eq!(differ(a, b), Vec::<&str>::new(), "{} ticked: p{}'s contact {k}", pair[0], p + 1);
            }
        }
        assert_eq!(wrecks(&ee, pl), wrecks(&next, pl), "{} ticked: the wreck reasons", pair[0]);
    }
}

/// 128379: P2 rides on into P1's wreck, as S93's 3414 (`the_original_tick_into_the_wreck_is_row_3414`)
/// but in the 2p state. P1's riding object has left the node (the wreck bike's is in its place) and
/// is not resolved; P2's own ray strikes P1's frozen frame, and P2 resolves that and the wreck bike's
/// two mirrored hits. P1's frozen object is never emptied again, so it gathers the mirror of P2's ray
/// a tick until its list is full. The port has none of it (S88: a rider who is down is in no list,
/// and the ride has no wreck bike), so this is the original's side only.
#[test]
fn the_original_tick_into_the_wreck_is_row_128380() {
    let (Some(mut ee), Some(cap)) = (rear(128378), Split::load("2p/s158-rear")) else { return };
    let pl = two_p_players(&ee);
    let recs = records(&ee, pl);
    assert_eq!(wrecks(&ee, pl), [4, 0], "P1 is down from 128378's contact");
    let node = TWO_P.node;
    let count = ee.u32_at(node + 0x30);
    let objects: Vec<u32> = (0..count).map(|k| ee.u32_at(ee.u32_at(node + 0x38) + 4 * k)).collect();
    assert!(!objects.contains(&recs[0]) && objects[2] == recs[1], "the node's objects: {objects:x?}");
    let wreck_bike = objects[3];
    assert!(ee.u32_at(wreck_bike + 0xf0) == 0 && ee.u32_at(wreck_bike + 0xf4) != 0, "{wreck_bike:x} is no body's object");

    let lists = Rc::new(RefCell::new(Vec::<(u32, u32, Vec<(u32, u32)>)>::new()));
    let seen = Rc::clone(&lists);
    ee.hooks.insert(RESOLVE, Box::new(move |ee: &mut Ee| {
        let (r, first) = (ee.r(4) as u32, ee.r(5) as u32);
        if recs.contains(&r) {
            let (n, at) = (ee.u32_at(r + 0x100), ee.u32_at(r + 0x108));
            let list = (0..n).map(|k| (ee.u32_at(at + 0x80 * k), ee.u32_at(at + 0x80 * k + 0x74))).collect();
            seen.borrow_mut().push((r, first, list));
        }
        run_original(ee, r, first);
    }));
    let dt = cap.f32(cap.row_at(128379), "dt");
    ee.call(NODE_UPDATE, &[u64::from(node)], &[dt], BUDGET);
    let row = cap.row_at(128380);
    assert_eq!(against_row([quantities(&ee, pl, 0), quantities(&ee, pl, 1)], &cap, row), Vec::<String>::new(), "128378 ticked is not row 128380");
    assert_eq!(wrecks(&ee, pl), [4, 0], "P2 stays up");
    // only P2 resolves: its own ray into P1's frame, then the wreck bike's two mirrors
    let p2 = vec![(0, recs[0]), (1, wreck_bike), (1, wreck_bike)];
    assert_eq!(*lists.borrow(), [(recs[1], 1, p2.clone())]);
    for (k, &(kind, other)) in p2.iter().enumerate() {
        assert_eq!((cap.u32(row, &format!("p2_c{k}.kind")), cap.u32(row, &format!("p2_c{k}.other"))), (kind, other), "P2's entry {k}");
    }
    // P1's frozen object: the mirror of P2's ray from 128378's tick and from this one
    assert_eq!(cap.u32(row, "p1_rec_count"), 2);
    for k in 0..2 {
        assert_eq!((cap.u32(row, &format!("p1_c{k}.kind")), cap.u32(row, &format!("p1_c{k}.other"))), (1, recs[1]), "P1's entry {k}");
    }
}

/// Every image S93 saved in the split rides: the two above, the three biplane ones and the two the
/// rides were recorded from; and S158's and S504's, both riders up, before the contact.
const IMAGES: [(&str, &State); 17] = [
    ("s158/rear-128372", &TWO_P),
    ("s158/rear-128374", &TWO_P),
    ("s158/rear-128376", &TWO_P),
    ("s158/rear-128377", &TWO_P),
    ("s504/head_on-128253", &TWO_P),
    ("s504/head_on-128254", &TWO_P),
    ("s504/landing-128313", &TWO_P),
    ("s504/landing-128314", &TWO_P),
    ("s504/swipe-129026", &TWO_P),
    ("s504/swipe-129027", &TWO_P),
    ("s93-long-3402", &SPLIT),
    ("s93-long-4661", &SPLIT),
    ("s93-long-5074", &SPLIT),
    ("s93-long-5505", &SPLIT),
    ("s93-short-5997", &SPLIT),
    ("splitscreen", &SPLIT),
    ("splitscreen2_shortcolision", &SPLIT),
];

/// Where a save state keeps what the tests read: the level's collision node, the riders' ridden
/// vehicles, and the bikes' tuning.
/// `row_lag`: how many rows after an image's frame its capture holds that frame's end. `resolves`:
/// the riders' resolves in a tick, in order (player, first substep).
struct State {
    node: u32,
    players: fn(&Ee) -> [u32; 2],
    phy: &'static str,
    row_lag: usize,
    resolves: &'static [(usize, u32)],
}

/// S93's split state (oracle.txt, S88): its riders at fixed addresses, both on a Race125P, two
/// substeps a tick at 30 Hz.
const SPLIT: State = State {
    node: 0x0061_e720,
    players: |_| [0x00c1_f810, 0x012e_3ad0],
    phy: "race125p.phy",
    row_lag: 0,
    resolves: &[(2, 1), (2, 0), (1, 1), (1, 0)],
};

/// C10's 2p state (oracle.txt, S157), which S158's rides start from: its riders down the game
/// manager's actor list, both on a Race500P, one substep a tick at 60 Hz. The recorder reads a row
/// as the frame starts, after the counter's step and before the simulation (S176), so row f+1 holds
/// frame f's end; now and then it reads later, inside the frame (S158's row 128377 has P2 already
/// updated and P1 not, its row 128378 the search's lists and P2's force half built).
const TWO_P: State = State {
    node: 0x0061_e630,
    players: two_p_players,
    phy: "race500p.phy",
    row_lag: 1,
    resolves: &[(2, 1), (1, 1)],
};

/// P1's and P2's ridden vehicles in the 2p state: the actor list's fourth and third entries
/// (watch/2p.toml), each a ridden vehicle (type 2) whose player index says which (`tests/two_p_world.rs`).
fn two_p_players(ee: &Ee) -> [u32; 2] {
    let manager = addr("game_manager").expect("kit.toml's game_manager");
    let down = |hops: &[u32]| hops.iter().fold(ee.u32_at(manager), |a, &h| ee.u32_at(a + h));
    let out = [down(&[0x34, 0x34, 0x8, 0x8, 0x8, 0x0]), down(&[0x34, 0x34, 0x8, 0x8, 0x0])];
    for (p, &v) in out.iter().enumerate() {
        assert_eq!(ee.u32_at(v), 2, "p{}'s list entry is not a ridden vehicle", p + 1);
        assert_eq!(ee.u32_at(ee.u32_at(v + 0x20) + 0x30), p as u32, "the list's p{} is another player", p + 1);
    }
    out
}

/// The node's update (node, dt) and a collision object's resolve (object, first substep).
const NODE_UPDATE: u32 = 0x0026_f800;
const RESOLVE: u32 = 0x0027_0dc0;
const BUDGET: u64 = 2_000_000_000;

/// A captured chassis quantity: its column and its offset on the chassis.
const CHASSIS: [(&str, u32); 7] =
    [("centre", 0x60), ("force", 0x130), ("moment", 0x140), ("shock", 0x170), ("twist", 0x180), ("vel", 0x260), ("rates", 0x290)];

fn quad(ee: &Ee, a: u32) -> Vf {
    Vf([0, 4, 8, 12].map(|k| ee.f32_at(a + k)))
}

fn put(ee: &mut Ee, a: u32, v: Vf) {
    for (k, x) in v.0.iter().enumerate() {
        ee.set_f32(a + 4 * k as u32, *x);
    }
}

fn bits(v: Vf) -> [u32; 4] {
    v.to_bits()
}

/// P1's and P2's collision objects, of their ridden vehicles `pl`.
fn records(ee: &Ee, pl: [u32; 2]) -> [u32; 2] {
    pl.map(|v| ee.u32_at(v + 0x7d0))
}

fn chassis(ee: &Ee, pl: [u32; 2], p: usize) -> u32 {
    ee.u32_at(pl[p] + 0x7a4)
}

fn wrecks(ee: &Ee, pl: [u32; 2]) -> [u32; 2] {
    pl.map(|v| ee.u32_at(v + 0x748))
}

fn node_at(ee: &Ee, n: u32) -> Node {
    Node { rows: [0, 1, 2].map(|k| quad(ee, n + 0x80 + 16 * k)), origin: quad(ee, n + 0xb0) }
}

fn mat_at(ee: &Ee, n: u32) -> Mat4 {
    let node = node_at(ee, n);
    Mat4([node.rows[0], node.rows[1], node.rows[2], node.origin])
}

/// A list entry, its other side named by player (99: something not a rider).
fn contact_at(ee: &Ee, e: u32, recs: &[u32; 2]) -> Contact {
    let other = ee.u32_at(e + 0x74);
    Contact {
        kind: ee.u32_at(e),
        from: quad(ee, e + 0x10),
        on_body: quad(ee, e + 0x20),
        normal: quad(ee, e + 0x30),
        point: quad(ee, e + 0x40),
        arm: quad(ee, e + 0x50),
        other_arm: quad(ee, e + 0x60),
        surface: ee.u32_at(e + 0x70) as i32,
        other: (other != 0).then(|| recs.iter().position(|&o| o == other).unwrap_or(99)),
        mover: (ee.u32_at(e + 0x78) != 0).then_some(99),
    }
}

fn list_at(ee: &Ee, r: u32, recs: &[u32; 2]) -> Vec<Contact> {
    let n = ee.u32_at(r + 0x100);
    let at = ee.u32_at(r + 0x108);
    (0..n).map(|k| contact_at(ee, at + 0x80 * k, recs)).collect()
}

/// An object's chassis as the other side of a contact.
fn vehicle_at(ee: &Ee, rec: u32) -> Vehicle {
    let v = ee.u32_at(rec + 0xf0);
    Vehicle {
        node: node_at(ee, ee.u32_at(rec + 0xf8)),
        cofg: quad(ee, v + 0x190),
        mass: F(ee.f32_at(v + 0x210)),
        inv_mass: F(ee.f32_at(v + 0x214)),
        inv_inertia: [0xf0, 0x104, 0x118].map(|at| F(ee.f32_at(v + at))),
        velocity: quad(ee, v + 0x260),
        rates: quad(ee, v + 0x290),
        shock: quad(ee, v + 0x170),
        twist: quad(ee, v + 0x180),
    }
}

/// An object's chassis as the own side.
fn ridden_at(ee: &Ee, rec: u32) -> Ridden {
    let v = ee.u32_at(rec + 0xf0);
    Ridden { chassis: vehicle_at(ee, rec), position: quad(ee, v + 0x60), force: quad(ee, v + 0x130), torque: quad(ee, v + 0x140) }
}

/// Every field of two contacts that differs, by name.
fn differ(port: &Contact, orig: &Contact) -> Vec<&'static str> {
    let quads = [
        ("from", port.from, orig.from),
        ("on_body", port.on_body, orig.on_body),
        ("normal", port.normal, orig.normal),
        ("point", port.point, orig.point),
        ("arm", port.arm, orig.arm),
        ("other_arm", port.other_arm, orig.other_arm),
    ];
    let mut bad: Vec<&'static str> = quads.iter().filter(|(_, p, o)| bits(*p) != bits(*o)).map(|(n, _, _)| *n).collect();
    if port.kind != orig.kind {
        bad.push("kind");
    }
    if port.surface != orig.surface {
        bad.push("surface");
    }
    if port.other != orig.other {
        bad.push("other");
    }
    if port.mover != orig.mover {
        bad.push("mover");
    }
    bad
}

/// The port's resolve of one call the original makes: the object's list, both players' objects and
/// chassis, read off RAM as the call finds them.
fn port_resolve(ee: &Ee, recs: [u32; 2], me: usize, first: bool, colliders: &[Collider]) -> (Bump, Ridden) {
    let mut bump = Bump {
        me,
        contacts: list_at(ee, recs[me], &recs),
        colliders: colliders.to_vec(),
        vehicles: recs.iter().map(|&r| vehicle_at(ee, r)).collect(),
        movers: Vec::new(),
        planes: Vec::new(),
        props: Vec::new(),
        cars: Vec::new(),
    };
    let mut own = ridden_at(ee, recs[me]);
    bump.resolve(&mut own, first);
    (bump, own)
}

/// Run the original's resolve from inside a hook on it: the hooked call's registers and stack are put
/// back, so the hook returns to its caller as the call would have.
fn run_original(ee: &mut Ee, r: u32, first: u32) {
    let (ra, sp, stack) = (ee.r(31), ee.r(29), ee.stack);
    ee.stack = (sp as u32 - 0x400) & !0xf;
    ee.call(RESOLVE, &[u64::from(r), u64::from(first)], &[], 50_000_000);
    ee.stack = stack;
    ee.set(29, sp);
    ee.set(31, ra);
    ee.pc = RESOLVE;
}

/// A rider's captured chassis quantities as RAM holds them, in [`CHASSIS`]'s order.
type Quantities = [[u32; 3]; 7];

fn quantities(ee: &Ee, pl: [u32; 2], p: usize) -> Quantities {
    let ch = chassis(ee, pl, p);
    CHASSIS.map(|(_, at)| {
        let b = quad(ee, ch + at).to_bits();
        [b[0], b[1], b[2]]
    })
}

/// Both riders' quantities against a capture row: every one whose bits differ.
fn against_row(got: [Quantities; 2], cap: &Split, row: usize) -> Vec<String> {
    let mut bad = vec![];
    for p in 0..2 {
        for (k, (name, _)) in CHASSIS.iter().enumerate() {
            let want = cap.vec3(row, &format!("p{}_ch_{name}", p + 1));
            if got[p][k] != want {
                bad.push(format!("p{} {name}: {:?} vs captured {:?}", p + 1, got[p][k], want));
            }
        }
    }
    bad
}

/// The contact's tick against its row, and P2 against [`Named::after`] where there is one (whose P1
/// must be the row's).
fn against_contact(got: [Quantities; 2], named: &Named, cap: &Split) -> Vec<String> {
    let mut bad = against_row(got, cap, cap.row_at(named.frame) + named.state.row_lag);
    let Some(after) = named.after else { return bad };
    bad.retain(|b| b.starts_with("p1 "));
    let Some(ee) = image(after) else { return bad };
    let pl = (named.state.players)(&ee);
    for p in 0..2 {
        if quantities(&ee, pl, p) != got[p] {
            bad.push(format!("p{}: {:?} vs the image after {:?}", p + 1, got[p], quantities(&ee, pl, p)));
        }
    }
    bad
}

fn dt(ee: &Ee) -> f32 {
    ee.f32_at(addr("frame_dt").unwrap())
}

/// The dt the contact's frame runs on. S93's images hold it; a 2p image holds its own frame's, and
/// the next frame's is its row's (S176: frame f runs on row f's dt).
fn step_dt(ee: &Ee, named: &Named, cap: &Split) -> f32 {
    if named.state.row_lag == 0 { dt(ee) } else { cap.f32(cap.row_at(named.frame), "dt") }
}

/// A resolve, the original's or a stand-in: (machine, object, first substep).
type Resolve = Box<dyn FnMut(&mut Ee, u32, u32)>;

/// One tick of the node from the image, on `dt`, with `resolve` answering every object's resolve
/// call; then the riders as the contact's row should hold them (see [`Named::p1_torn`]) and their
/// wreck reasons.
fn tick(mut ee: Ee, named: &Named, dt: f32, mut resolve: Resolve) -> ([Quantities; 2], [u32; 2]) {
    let pl = (named.state.players)(&ee);
    let p2 = records(&ee, pl)[1];
    let torn = Rc::new(RefCell::new(None));
    let seen = Rc::clone(&torn);
    ee.hooks.insert(RESOLVE, Box::new(move |ee: &mut Ee| {
        let (r, first) = (ee.r(4) as u32, ee.r(5) as u32);
        resolve(ee, r, first);
        // P2's second substep's resolve is its last: P1 as the rest of P2's update leaves it
        if r == p2 && first == 0 {
            *seen.borrow_mut() = Some(quantities(ee, pl, 0));
        }
    }));
    ee.call(NODE_UPDATE, &[u64::from(named.state.node)], &[dt], BUDGET);
    let p1 = if named.p1_torn { torn.borrow().expect("P2 resolved") } else { quantities(&ee, pl, 0) };
    ([p1, quantities(&ee, pl, 1)], wrecks(&ee, pl))
}

#[test]
fn the_original_tick_from_each_image_is_the_contact_row() {
    for named in &NAMED {
        let (Some(ee), Some(cap)) = (image(named.image), Split::load(named.capture)) else { continue };
        let row = cap.row_at(named.frame) + named.state.row_lag;
        let pl = (named.state.players)(&ee);
        let before = [quantities(&ee, pl, 0), quantities(&ee, pl, 1)];
        let mut off = against_row(before, &cap, row - 1);
        if named.after.is_some() {
            off.retain(|b| b.starts_with("p1 "));
            off.extend(against_row(before, &cap, row - 2).into_iter().filter(|b| b.starts_with("p2 ")));
        }
        let off: Vec<String> =
            off.into_iter().filter(|b| !named.before_torn.iter().any(|t| b.starts_with(t))).collect();
        assert_eq!(off, Vec::<String>::new(), "{} is not the row before", named.image);
        assert_eq!(wrecks(&ee, pl), [0, 0], "{}: a rider is already down", named.image);
        let dt = step_dt(&ee, named, &cap);
        let (riders, wrecks) = tick(ee, named, dt, Box::new(run_original));
        assert_eq!(against_contact(riders, named, &cap), Vec::<String>::new(), "{} ticked is not {}", named.image, named.frame);
        assert_eq!(wrecks, named.wreck, "{}: who wrecks", named.image);
    }
}

#[test]
fn the_port_finds_the_originals_contacts() {
    let tables = Tables::build();
    for named in &NAMED {
        let Some((_, col)) = disc(&tables, named.state.phy) else { return };
        let (Some(mut ee), Some(cap)) = (image(named.image), Split::load(named.capture)) else { continue };
        let dt = step_dt(&ee, named, &cap);
        let node = named.state.node;
        let recs = records(&ee, (named.state.players)(&ee));
        let seats: Vec<Seat<'_>> = recs
            .iter()
            .map(|&r| Seat { col: Some(&col), at: mat_at(&ee, ee.u32_at(r + 0xf8)), ghost: false, riding: true })
            .collect();

        // the original's first half of the node's update: every object emptied, then every one searches
        let count = ee.u32_at(node + 0x30);
        let objects: Vec<u32> = (0..count).map(|k| ee.u32_at(ee.u32_at(node + 0x38) + 4 * k)).collect();
        assert!(
            objects[objects.len() - 2..].iter().all(|o| recs.contains(o)),
            "{}: the riders' objects are not the node's last two",
            named.image
        );
        // the search goes in list order: P1 first in S93's images, P2 first in the 2p state's (the
        // port's sim follows it, [`the_ports_list_order_is_every_images`])
        let order: Vec<usize> = objects.iter().filter_map(|o| recs.iter().position(|r| r == o)).collect();
        let port = rider_contact::gather_in(&seats, &order, F(dt));
        for &o in &objects {
            ee.call(ee.u32_at(ee.u32_at(o + 8) + 0x74), &[u64::from(o)], &[], 50_000_000);
        }
        for &o in &objects {
            ee.call(ee.u32_at(ee.u32_at(o + 8) + 0x7c), &[u64::from(o)], &[dt], 50_000_000);
        }

        // the row stamped with the contact's frame: S93's was read at the tick's end, the 2p one
        // inside the frame, after the search (see TWO_P)
        let row = cap.row_at(named.frame);
        for p in 0..2 {
            let orig = list_at(&ee, recs[p], &recs);
            assert!(!orig.is_empty(), "{}: p{} found nothing", named.image, p + 1);
            assert_eq!(port[p].len(), orig.len(), "{}: p{}'s contacts", named.image, p + 1);
            for (k, (a, b)) in port[p].iter().zip(&orig).enumerate() {
                assert_eq!(differ(a, b), Vec::<&str>::new(), "{}: p{} contact {k}\nport {a:?}\noriginal {b:?}", named.image, p + 1);
                // and what the capture kept of it
                let at = |f: &str| format!("p{}_c{k}.{f}", p + 1);
                assert_eq!(cap.u32(row, &at("kind")), a.kind);
                assert_eq!(cap.u32(row, &at("other")), recs[a.other.expect("a rider on the other side")]);
                for (name, v) in [("end", a.on_body), ("normal", a.normal), ("point", a.point)] {
                    assert_eq!(cap.vec3(row, &at(name)), <[u32; 3]>::try_from(&bits(v)[..3]).unwrap(), "{}: {}", named.image, at(name));
                }
            }
        }
    }
}

/// The riders' tuning, which is the port's [`rider_contact::collider`] for the ride's bike
/// (`tests/rider_contact.rs` proves it against both of S93's objects, race125p).
fn colliders(phy: &Phy) -> Vec<Collider> {
    vec![rider_contact::collider(&phy.collisions, phy.mass.mass); 2]
}

#[test]
fn the_port_resolves_every_rider_call_as_the_original() {
    let tables = Tables::build();
    for named in &NAMED {
        let Some((phy, _)) = disc(&tables, named.state.phy) else { return };
        let (Some(mut ee), Some(cap)) = (image(named.image), Split::load(named.capture)) else { continue };
        let dt = step_dt(&ee, named, &cap);
        let recs = records(&ee, (named.state.players)(&ee));
        let colliders = colliders(&phy);
        let log = Rc::new(RefCell::new(Vec::<(usize, u32, usize, Vec<String>)>::new()));
        let seen = Rc::clone(&log);
        ee.hooks.insert(RESOLVE, Box::new(move |ee: &mut Ee| {
            let (r, first) = (ee.r(4) as u32, ee.r(5) as u32);
            let port = recs.iter().position(|&x| x == r).map(|me| port_resolve(ee, recs, me, first != 0, &colliders));
            run_original(ee, r, first);
            let Some((bump, own)) = port else { return };
            let me = bump.me;
            let got = ridden_at(ee, r);
            let mut bad = vec![];
            let own_pairs = [
                ("velocity", own.chassis.velocity, got.chassis.velocity),
                ("rates", own.chassis.rates, got.chassis.rates),
                ("shock", own.chassis.shock, got.chassis.shock),
                ("twist", own.chassis.twist, got.chassis.twist),
                ("force", own.force, got.force),
                ("torque", own.torque, got.torque),
            ];
            let them = vehicle_at(ee, recs[1 - me]);
            let pushed = &bump.vehicles[1 - me];
            let other_pairs = [
                ("other's velocity", pushed.velocity, them.velocity),
                ("other's rates", pushed.rates, them.rates),
                ("other's shock", pushed.shock, them.shock),
                ("other's twist", pushed.twist, them.twist),
            ];
            for (what, p, o) in own_pairs.iter().chain(&other_pairs) {
                if bits(*p) != bits(*o) {
                    bad.push(format!("{what}: port {p:?} original {o:?}"));
                }
            }
            for (k, (p, o)) in bump.contacts.iter().zip(&list_at(ee, r, &recs)).enumerate() {
                if bits(p.arm) != bits(o.arm) || bits(p.other_arm) != bits(o.other_arm) {
                    bad.push(format!("contact {k}'s arms"));
                }
            }
            seen.borrow_mut().push((me, first, bump.contacts.len(), bad));
        }));
        ee.call(NODE_UPDATE, &[u64::from(named.state.node)], &[dt], BUDGET);
        let log = log.borrow();
        // both riders, every substep, with their contacts
        assert_eq!(log.len(), named.state.resolves.len(), "{}: {log:?}", named.image);
        for (me, first, n, bad) in log.iter() {
            assert!(*n > 0, "{}: p{} resolved an empty list", named.image, me + 1);
            assert!(bad.is_empty(), "{}: p{} substep {first}: {bad:#?}", named.image, me + 1);
        }
    }
}

#[test]
fn the_tick_with_the_ports_resolve_is_the_contact_row() {
    let tables = Tables::build();
    for named in &NAMED {
        let Some((phy, _)) = disc(&tables, named.state.phy) else { return };
        let (Some(ee), Some(cap)) = (image(named.image), Split::load(named.capture)) else { continue };
        let dt = step_dt(&ee, named, &cap);
        let recs = records(&ee, (named.state.players)(&ee));
        let colliders = colliders(&phy);
        let stood_in = Rc::new(RefCell::new(0));
        let count = Rc::clone(&stood_in);
        let port: Resolve = Box::new(move |ee: &mut Ee, r, first| {
            let Some(me) = recs.iter().position(|&x| x == r) else {
                run_original(ee, r, first);
                return;
            };
            // the port in the original's place: what it computes, written where the original would
            let (bump, own) = port_resolve(ee, recs, me, first != 0, &colliders);
            for (i, &rec) in recs.iter().enumerate() {
                let ch = ee.u32_at(rec + 0xf0);
                let v = if i == me { &own.chassis } else { &bump.vehicles[i] };
                put(ee, ch + 0x260, v.velocity);
                put(ee, ch + 0x290, v.rates);
                put(ee, ch + 0x170, v.shock);
                put(ee, ch + 0x180, v.twist);
            }
            let c = &bump.colliders[me];
            put(ee, r + 0xa0, c.cofg_world);
            ee.set_f32(r + 0x1d8, c.normal_speed.0);
            put(ee, r + 0x1e0, c.relative);
            let ch = ee.u32_at(r + 0xf0);
            put(ee, ch + 0x130, own.force);
            put(ee, ch + 0x140, own.torque);
            let at = ee.u32_at(r + 0x108);
            for (k, c) in bump.contacts.iter().enumerate() {
                put(ee, at + 0x80 * k as u32 + 0x50, c.arm);
                put(ee, at + 0x80 * k as u32 + 0x60, c.other_arm);
            }
            *count.borrow_mut() += 1;
            // and the hook returns to the caller, as the call would have
        });
        let (riders, wrecks) = tick(ee, named, dt, port);
        assert_eq!(*stood_in.borrow(), named.state.resolves.len(), "{}", named.image);
        assert_eq!(against_contact(riders, named, &cap), Vec::<String>::new(), "{} with the port's resolve", named.image);
        assert_eq!(wrecks, named.wreck, "{} with the port's resolve: who wrecks", named.image);
    }
}

/// S78 left it open which chassis resolves first; the images settle it: the node updates P2's
/// vehicle, both substeps, before P1's, so P1 meets P2's chassis already pushed — in S93's split
/// state and in the 2p state alike. The port's `Sim::step_all` steps the last player first for it.
/// (Only some of S93's images came through the contexts' merge: the test takes those there.)
#[test]
fn the_original_steps_the_last_player_first() {
    for (name, state) in IMAGES {
        let Some(mut ee) = image(name) else { continue };
        // the image's own dt, not the next frame's: only the order is asked, and these images have
        // no named row to take it from
        let dt = dt(&ee);
        let recs = records(&ee, (state.players)(&ee));
        let log = Rc::new(RefCell::new(Vec::<(usize, u32)>::new()));
        let seen = Rc::clone(&log);
        ee.hooks.insert(RESOLVE, Box::new(move |ee: &mut Ee| {
            let (r, first) = (ee.r(4) as u32, ee.r(5) as u32);
            if let Some(p) = recs.iter().position(|&x| x == r) {
                seen.borrow_mut().push((p + 1, first));
            }
            run_original(ee, r, first);
        }));
        ee.call(NODE_UPDATE, &[u64::from(state.node)], &[dt], BUDGET);
        assert_eq!(*log.borrow(), state.resolves, "{name}: the riders' resolves in order (player, first substep)");
    }
}

/// 3414: P2 slides back into P1's wreck (S93's image of 3413, saved for S88). The original's tick from
/// the image is the row for both riders, P1 still down. P1's riding object has left the node's list
/// (the wreck bike's is in its place) and is not resolved, yet P2's own rays strike its frozen frame
/// and the mirror goes into it, and P2 also resolves the wreck bike's mirrored hit. The port has
/// neither — a rider who is down is in no list and struck by nobody, and the ride has no wreck bike
/// (S105) — so only the original's side is proved here.
#[test]
fn the_original_tick_into_the_wreck_is_row_3414() {
    let (Some(mut ee), Some(cap)) = (image("s93-long-3413"), Split::load("split/splitscreen")) else { return };
    let pl = (SPLIT.players)(&ee);
    let recs = records(&ee, pl);
    let row = cap.row_at(3414);
    let before = [quantities(&ee, pl, 0), quantities(&ee, pl, 1)];
    assert_eq!(against_row(before, &cap, row - 1), Vec::<String>::new(), "the image is not 3413");
    assert_eq!(wrecks(&ee, pl), [1, 0], "P1 is down from 3403's contact");
    let node = SPLIT.node;
    let count = ee.u32_at(node + 0x30);
    let objects: Vec<u32> = (0..count).map(|k| ee.u32_at(ee.u32_at(node + 0x38) + 4 * k)).collect();
    assert!(!objects.contains(&recs[0]) && objects.contains(&recs[1]), "P1's riding object is still listed: {objects:x?}");
    let wreck_bike = objects[2];
    assert_eq!(objects[3], recs[1]);
    // the wreck bike's object: on a dynamics body, not a chassis
    assert!(ee.u32_at(wreck_bike + 0xf0) == 0 && ee.u32_at(wreck_bike + 0xf4) != 0, "{wreck_bike:x} is no body's object");

    let lists = Rc::new(RefCell::new(Vec::<(u32, u32, Vec<(u32, u32)>)>::new()));
    let seen = Rc::clone(&lists);
    ee.hooks.insert(RESOLVE, Box::new(move |ee: &mut Ee| {
        let (r, first) = (ee.r(4) as u32, ee.r(5) as u32);
        if recs.contains(&r) {
            let (n, at) = (ee.u32_at(r + 0x100), ee.u32_at(r + 0x108));
            let list = (0..n).map(|k| (ee.u32_at(at + 0x80 * k), ee.u32_at(at + 0x80 * k + 0x74))).collect();
            seen.borrow_mut().push((r, first, list));
        }
        run_original(ee, r, first);
    }));
    let dt = dt(&ee);
    ee.call(NODE_UPDATE, &[u64::from(node)], &[dt], BUDGET);
    assert_eq!(against_row([quantities(&ee, pl, 0), quantities(&ee, pl, 1)], &cap, row), Vec::<String>::new(), "3413 ticked is not 3414");
    assert_eq!(wrecks(&ee, pl), [1, 0], "P2 stays up");
    // only P2 resolves, both substeps: the wreck bike's mirror, then its own two rays into P1's frame
    let p2 = vec![(1, wreck_bike), (0, recs[0]), (0, recs[0])];
    assert_eq!(*lists.borrow(), [(recs[1], 1, p2.clone()), (recs[1], 0, p2)]);
    // and the capture has them, P1's frozen object holding the mirrors of P2's rays
    for (k, &(kind, other)) in [(1, wreck_bike), (0, recs[0]), (0, recs[0])].iter().enumerate() {
        assert_eq!((cap.u32(row, &format!("p2_c{k}.kind")), cap.u32(row, &format!("p2_c{k}.other"))), (kind, other), "P2's entry {k}");
    }
    for k in 0..2 {
        assert_eq!((cap.u32(row, &format!("p1_c{k}.kind")), cap.u32(row, &format!("p1_c{k}.other"))), (1, recs[1]), "P1's entry {k}");
    }
}

/// Every ride with its images in frame order, its first the image the order starts from: S93's two
/// from their start states (frame 0: before the capture's first row), S158's and S504's from their
/// first image.
const RIDES: [(&str, &State, &[(&str, u32)]); 6] = [
    (
        "split/splitscreen",
        &SPLIT,
        &[("splitscreen", 0), ("s93-long-3402", 3402), ("s93-long-3413", 3413), ("s93-long-4661", 4661), ("s93-long-5074", 5074), ("s93-long-5505", 5505)],
    ),
    ("split/splitscreen2", &SPLIT, &[("splitscreen2_shortcolision", 0), ("s93-short-5997", 5997)]),
    (
        "2p/s158-rear",
        &TWO_P,
        &[
            ("s158/rear-128372", 128372),
            ("s158/rear-128374", 128374),
            ("s158/rear-128376", 128376),
            ("s158/rear-128377", 128377),
            ("s158/rear-128378", 128378),
            ("s158/rear-128379", 128379),
            ("s158/rear-128380", 128380),
            ("s158/rear-128381", 128381),
            ("s158/rear-128391", 128391),
            ("s158/rear-128392", 128392),
            ("s158/rear-128413", 128413),
        ],
    ),
    (
        "2p/s504-head_on",
        &TWO_P,
        &[
            ("s504/head_on-128249", 128249),
            ("s504/head_on-128251", 128251),
            ("s504/head_on-128253", 128253),
            ("s504/head_on-128254", 128254),
            ("s504/head_on-128255", 128255),
            ("s504/head_on-128256", 128256),
        ],
    ),
    (
        "2p/s504-landing",
        &TWO_P,
        &[
            ("s504/landing-128309", 128309),
            ("s504/landing-128311", 128311),
            ("s504/landing-128313", 128313),
            ("s504/landing-128314", 128314),
            ("s504/landing-128315", 128315),
            ("s504/landing-128316", 128316),
        ],
    ),
    (
        "2p/s504-swipe",
        &TWO_P,
        &[
            ("s504/swipe-129022", 129022),
            ("s504/swipe-129024", 129024),
            ("s504/swipe-129026", 129026),
            ("s504/swipe-129027", 129027),
            ("s504/swipe-129028", 129028),
            ("s504/swipe-129029", 129029),
        ],
    ),
];

/// The riders in the image's node list, in its order, each with what stands in its slot: the bike's
/// object, or the wreck bike's (the wreck part `+0x7a8`'s `+0x120`) while the rider is down.
fn listed_riders(ee: &Ee, st: &State) -> Vec<(usize, Slot)> {
    let pl = (st.players)(ee);
    let recs = records(ee, pl);
    let wrecked = pl.map(|v| ee.u32_at(ee.u32_at(v + 0x7a8) + 0x120));
    (0..ee.u32_at(st.node + 0x30))
        .map(|k| ee.u32_at(ee.u32_at(st.node + 0x38) + 4 * k))
        .filter_map(|o| {
            let bike = recs.iter().position(|&r| r == o).map(|p| (p, Slot::Riding));
            bike.or_else(|| wrecked.iter().position(|&w| w == o).map(|p| (p, Slot::Down)))
        })
        .collect()
}

/// **S513: the port's list order is every image's.** The order starts from each ride's first image;
/// then every row's wreck reasons, as the capture holds them, are followed ([`NodeOrder::follow`]) up
/// to each later image, whose riders must be listed in the same order. A down rider's slot holds its
/// wreck bike's object, which the wreck put where the bike's was. S93's long ride wrecks P1 at 3404,
/// 4081 and 4662 and P2 at 5075, each put back 50-90 ticks on: its images hold P1 first, then P2
/// from P1's put-back at 3461, then P1 again from P2's at 5164.
#[test]
fn the_ports_list_order_is_every_images() {
    let mut seen = 0;
    for (capture, st, images) in &RIDES {
        let Some(cap) = Split::load(capture) else { continue };
        let Some(first) = image(images[0].0) else { continue };
        let start = listed_riders(&first, st);
        assert!(start.iter().all(|&(_, s)| s == Slot::Riding), "{}: a rider is down at the start", images[0].0);
        let players: Vec<usize> = start.iter().map(|&(p, _)| p).collect();
        let mut order = NodeOrder::saved(&players, 2);
        // the row an image is the state of: the row before its frame's end (see the first test)
        let row_of = |frame: u32| (frame != 0).then(|| cap.row_at(frame) + st.row_lag - 1);
        let mut next = row_of(images[0].1).map_or(0, |r| r + 1);
        for &(name, frame) in &images[1..] {
            let Some(ee) = image(name) else { continue };
            let upto = row_of(frame).expect("a later image");
            for row in next..=upto {
                let slots: Vec<Slot> =
                    (1..=2).map(|p| if cap.u32(row, &format!("p{p}_wreck_reason")) == 0 { Slot::Riding } else { Slot::Down }).collect();
                order.follow(&slots);
            }
            next = upto + 1;
            let listed = listed_riders(&ee, st);
            let wrecks = wrecks(&ee, (st.players)(&ee));
            for &(p, s) in &listed {
                assert_eq!(s == Slot::Down, wrecks[p] != 0, "{name}: p{}'s slot holds {s:?}, its wreck reason {}", p + 1, wrecks[p]);
            }
            let theirs: Vec<usize> = listed.iter().map(|&(p, _)| p).collect();
            assert_eq!(order.listed(), &theirs[..], "{name}: the riders' list order");
            seen += 1;
        }
    }
    if seen > 0 {
        assert_eq!(seen, 31, "every image but the rides' first");
    }
}

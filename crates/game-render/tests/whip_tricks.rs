//! **V64:** a trick started while the bike is whipped keeps the rider on the bike.
//!
//! The whip is the airborne row's crossup: the bike's `bike_air_*` clips at the phase axis turn the
//! chassis' root, and the rider's `air_*` clips at the same axis turn its pelvis with it. A trick
//! switches the rider to the trick's clip; these rides start one of each kind while whipped — a
//! gesture slot, a trick pack's extra, a 360 — with the body and the chassis stepped the way the
//! shell steps them, and measure the rider against the bike every frame.
//!
//! **V69:** a 360 fades back to the airborne row over the original's half second.
//!
//! **V98:** a No Footer started with the whip still on, and every other trick the same way.
//!
//! **V100:** a full whip alone keeps the riding ragdoll's hands on the bars, and it leans in to them
//! the original's way. What the shell draws of a riding body is that ragdoll (V63); the clips these
//! rides pose are drawn only as they were written, but for a trick the bike has no clip for (MD41).

use game_render::anim::PackClips;
use game_render::chassis::grips;
use game_render::disc::Disc;
use game_render::mat::{M4, V3, v3};
use game_render::rider::{Body, HAND_ANCHORS, Sex};
use game_render::scene::Vehicle;
use game_render::vehicle::{Chassis, Drive, FRONT, REAR, params};
use game_render::ini;
use game_sim::ride::Controls;
use game_sim::trick::{Set as Stunts24, Stunts};
use game_sim::collide::{Bundle, Record};
use game_sim::world::World;
use game_sim::{phy, phy::Phy, rider, trick_pack};
use ps2_float::{F, Vf};
use std::path::PathBuf;

const A_RIDER: &str = "thq1";
const A_BIKE: &str = "250sx";
const STUNT_ARCHIVE: &str = "appstart.res";
const STUNT_TABLE: &str = "rider\\anim\\stunts.ini";
const FRAME: F = F(1.0 / 60.0);

fn pack() -> Option<PathBuf> {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods/tricks");
    let mut folders: Vec<PathBuf> = std::fs::read_dir(&dir)
        .map(|d| d.filter_map(|e| e.ok().map(|e| e.path())).collect())
        .unwrap_or_default();
    folders.sort();
    let found = folders.into_iter().find(|f| {
        std::fs::read_to_string(f.join("mod.json")).is_ok_and(|t| t.contains("\"kind\": \"tricks\""))
    });
    if found.is_none() {
        println!("SKIPPED: no trick pack in {} (openmx-mods' tools/import-tricks makes one)", dir.display());
    }
    found
}

fn disc() -> Option<Disc> {
    match Disc::open_configured() {
        Ok(d) => Some(d),
        Err(why) => {
            println!("SKIPPED: {why}");
            None
        }
    }
}

fn member(disc: &Disc, ends: &str) -> String {
    let want = ends.to_ascii_lowercase();
    disc.entries()
        .iter()
        .filter(|e| e.name.to_ascii_lowercase().ends_with(&want))
        .min_by_key(|e| e.name.len())
        .map(|e| e.name.clone())
        .unwrap_or_else(|| panic!("the disc has no {ends}"))
}

/// Flat ground with `tests/ride.rs`'s flip ramp across +z: 108 feet of run-up, then 25 feet at a
/// slope of a half.
struct Ramp;

impl World for Ramp {
    fn ground(&mut self, at: Vf) -> (Vf, Vf) {
        let (start, slope, length) = (108.0, 0.5, 25.0);
        let t = at.z() - start;
        if !(0.0..=length).contains(&t) {
            return (Vf::new(at.x(), 0.0, at.z(), 1.0), Vf::new(0.0, 1.0, 0.0, 0.0));
        }
        let n = 1.0 / (1.0f32 + slope * slope).sqrt();
        (Vf::new(at.x(), t * slope, at.z(), 1.0), Vf::new(0.0, n, -slope * n, 0.0))
    }

    fn solid(&mut self, _bundle: &Bundle, _record: &mut Record) -> bool {
        false
    }
}

/// Everything a ride on the pack needs: the bike with the pack laid over it, the set with its
/// extras, and the body and chassis with the pack's clips.
struct Kit {
    tables: rider::Tables,
    phy: Phy,
    set: Stunts24,
    body: Body,
    chassis: Chassis,
    /// The stunts the pack has no bike clip for.
    bike_lacks: Vec<String>,
}

fn kit() -> Option<Kit> {
    let folder = pack()?;
    let mut disc = disc()?;
    let tables = rider::Tables::build();
    let res = disc.res(&member(&disc, STUNT_ARCHIVE)).expect("the app archive");
    let set = Stunts24::new(Stunts::parse(&res.read_suffix(STUNT_TABLE).unwrap()).unwrap().selection(0));
    let rows = trick_pack::table(&std::fs::read(folder.join("Rider/Anim/MX_Rider_Stunts.ini")).unwrap()).unwrap();
    let extras = trick_pack::extras(&rows, &set);
    let set = set.with_extras(extras);

    let bike = disc.res(&member(&disc, &format!("{A_BIKE}.res"))).expect("the bike archive");
    let phy_entry = bike.find_suffix(".phy").expect("a .phy").name.clone();
    let mut p = Phy::read_bytes(&bike.read(&phy_entry).unwrap(), &tables.ride.curve);
    let pack_phy = std::fs::read_dir(folder.join("Veh"))
        .unwrap()
        .filter_map(|e| e.ok().map(|e| e.path()))
        .find(|f| f.file_name().unwrap().to_string_lossy().to_ascii_lowercase() == trick_pack::phy_name_for(&phy_entry))
        .unwrap_or_else(|| panic!("the pack has no {}", trick_pack::phy_name_for(&phy_entry)));
    let ini = phy::Ini::parse(&std::fs::read_to_string(pack_phy).unwrap());
    let moves = trick_pack::moves(&ini, &rows).expect("the pack's moves");
    trick_pack::apply(&mut p, &ini, moves);

    let clips = PackClips::open(&folder, "MX").unwrap();
    let rider_res = disc.res(&member(&disc, &format!("{A_RIDER}.res"))).expect("the rider archive");
    let mut body = Body::load(vec![rider_res], A_RIDER, Sex::Male, "", &set.stunts, p.motion()).expect("the body");
    body.add_pack(&clips, &set.stunts);
    let sub = Vehicle::parse(&ini::text(&bike.read_suffix(&format!("{A_BIKE}.sub")).unwrap()));
    let mut chassis = Chassis::load(vec![bike], &sub.mcf, "bike_", &set.stunts, params()).expect("the chassis");
    let bike_lacks = chassis.add_pack(&clips, &set.stunts);
    Some(Kit { tables, phy: p, set, body, chassis, bike_lacks })
}

/// One frame as drawn: the body's state, the chassis', and the rider against the bike, in the
/// chassis root's own frame — which is the bike as drawn, whip and all.
#[derive(Debug, Clone, Copy)]
struct Seen {
    on_ground: bool,
    body: i32,
    bike: i32,
    /// The rider's two hand anchors as the clips posed them, and the chassis' two grips.
    hands: [V3; 2],
    grips: [V3; 2],
    /// The two hand anchors as [`Body::palette`] draws the clip: as it was written, or on the grips
    /// in a trick the bike has no clip for.
    drawn: [V3; 2],
    /// The rider's pelvis.
    pelvis: V3,
    /// The body is in a trick the bike has no clip for, or fading out of one ([`Body::bare`]).
    bare: bool,
    /// The body's machine's two axes (phase, mix) and the bike's, as the frame left them.
    axes: [(f32, f32); 2],
    /// The simulated bike's heading, radians about up from `+z` (its node's forward row, the one
    /// the 360 measures, flattened), the 360's clip state ([`game_sim::air::Spin::clip`]) and its yaw torque (MD36).
    heading: f32,
    clip: u8,
    spin_yaw: f32,
    /// The heading the 360 took off on, 0..2π ([`game_sim::air::Spin::start`]).
    spin_start: f32,
    /// The 360 is shown ([`game_sim::air::Spin::shown`], S467): its clip runs, or it started and the
    /// 360 has not ended yet — which on this ramp is the landing.
    shown: bool,
    /// The bike's flip is turning ([`game_sim::air::Air::flipping`]), MD262.
    flipping: bool,
}

impl Seen {
    /// How far each hand is off its grip, in feet.
    fn off(&self) -> f32 {
        (0..2).map(|i| self.hands[i].sub(self.grips[i]).len()).fold(0.0, f32::max)
    }

    /// How far each drawn hand is off its grip, in feet.
    fn drawn_off(&self) -> f32 {
        (0..2).map(|i| self.drawn[i].sub(self.grips[i]).len()).fold(0.0, f32::max)
    }

    /// How far this frame's rider is from `other`'s on the bike, in feet: the pelvis against the
    /// chassis' root and each hand against its own grip — the bars move with the whip — the
    /// furthest of the three.
    fn apart(&self, other: &Seen) -> f32 {
        let off = |s: &Seen, i: usize| s.hands[i].sub(s.grips[i]);
        let hands = (0..2).map(|i| off(self, i).sub(off(other, i)).len()).fold(0.0, f32::max);
        hands.max(self.pelvis.sub(other.pelvis).len())
    }
}

fn at(m: &M4) -> V3 {
    v3(m.0[3][0], m.0[3][1], m.0[3][2])
}

/// A point out of a rigid transform's frame.
fn into(m: &M4, p: V3) -> V3 {
    let q = p.sub(at(m));
    v3(
        q.x * m.0[0][0] + q.y * m.0[0][1] + q.z * m.0[0][2],
        q.x * m.0[1][0] + q.y * m.0[1][1] + q.z * m.0[1][2],
        q.x * m.0[2][0] + q.y * m.0[2][1] + q.z * m.0[2][2],
    )
}

/// The shell's frame, call for call (`main.rs`): the ride, the body ([`Body::ride`]), the chassis
/// under it ([`Chassis::want_under`] the body's state, at [`Chassis::riding_under`]'s request; V98)
/// and the body told whether the bike has a clip for its trick ([`Chassis::bare_under`], MD41), with
/// `script`'s hands from each tick on and the gas held. Wrecks off: what is measured is the rider on the bike.
fn ride(kit: &mut Kit, script: &[(usize, Controls)], frames: usize) -> Vec<Seen> {
    let p = &kit.phy;
    // The chassis model's own wheel nodes, which is what the shell hands the simulation (S22).
    let node = |name: &str| kit.chassis.node_rest(name).map(|v| Vf::new(v.x, v.y, v.z, 1.0));
    let mounts = (node(FRONT).expect("a TireFront"), node(REAR).expect("a TireRear"));
    let mut r = rider::Rider::new(p, mounts, Vf::new(0.0, 2.0, 0.0, 1.0), Vf::new(0.0, 0.0, 1.0, 0.0), kit.set.clone());
    r.sense.wrecks_enabled = false;
    r.body_rates = params();
    let mut world = Ramp;
    let mut now = Controls::default();
    let skel = kit.body.rig.set.skeleton.clone();
    let pelvis = skel.find("Pelvis").expect("a pelvis");
    let hands = HAND_ANCHORS.map(|n| skel.find(n).expect("a hand anchor"));
    let root = kit.chassis.nodes.root.expect("a chassis root");
    let mut out = Vec::new();
    for k in 0..frames {
        if let Some((_, c)) = script.iter().find(|(at, _)| *at == k) {
            now = c.clone();
        }
        let c = Controls { gas: F::ONE, ..now.clone() };
        r.frame(p, &kit.tables, &c, FRAME, &mut world);
        kit.body.ride(FRAME, &mut r, &c, rider::Gate::default());
        let want = kit.chassis.want_under(&r.ride, &r.tricks, r.body.veh.want);
        let request = kit.chassis.riding_under(&r, want);
        kit.chassis.ride(FRAME, want, &request, &r, Drive::of(&r.ride));
        kit.body.bare = kit.chassis.bare_under(&r.body.veh);
        let world = kit.body.rig.world();
        let g = grips(&kit.chassis);
        let drawn = kit.body.palette(Some(&g));
        let bike = kit.chassis.world[root];
        let grip = |i: usize| into(&bike, g[2 + i].expect("a grip"));
        out.push(Seen {
            on_ground: r.ride.air.on_ground,
            body: r.body.veh.state,
            bike: kit.chassis.stance.driver.state,
            hands: hands.map(|j| into(&bike, at(&world[j]))),
            grips: [grip(0), grip(1)],
            drawn: hands.map(|j| into(&bike, at(&drawn[j]))),
            pelvis: into(&bike, at(&world[pelvis])),
            bare: kit.body.bare,
            axes: [(r.body.veh.phase.value.0, r.body.veh.mix.value.0), {
                let d = &kit.chassis.stance.driver;
                (d.phase.value.0, d.mix.value.0)
            }],
            heading: {
                let f = r.ride.node[2];
                f.x().atan2(f.z())
            },
            clip: r.ride.tricks.as_ref().map_or(0, |t| t.spin.clip),
            spin_yaw: r.ride.tricks.as_ref().map_or(0.0, |t| t.spin.torque.y()),
            spin_start: r.ride.tricks.as_ref().map_or(0.0, |t| t.spin.start.0),
            shown: r.ride.tricks.as_ref().is_some_and(|t| t.spin.shown()),
            flipping: r.ride.air.flipping,
        });
    }
    out
}

/// When the tape whips: the stick hard right from just after take-off (the ramp's lip is left at
/// about frame 178) until the trick, which crosses the bike up a quarter of the sweep.
const WHIP: usize = 190;
/// When the trick is asked for, half a second into the flight and well before the landing (~305).
const TRICK: usize = 215;
/// The ride's length: past the landing, which ends what is measured.
const FRAMES: usize = 320;

/// How far the rider of a trick started whipped may be from the same trick's started square, on
/// the bike, once the trick's fade in is over: an inch and a half. Measured (V64): 0.000 ft for a
/// gesture slot and for the pack's extras, both the one the bike has a clip for and the one it has
/// not; the frame before the trick the two are 0.43 ft apart, which is the whip, and the fade closes
/// it. Before the fix the clipless extra held the bike crossed up under its clip and came 1.9 ft
/// apart.
const APART: f32 = 0.125;

/// How many frames a trick's fade in takes to have the whip out of the pose: the bike's, which is
/// the longer. Measured (V64): the gesture slot's gap closes from 0.43 ft to 0 by its fourteenth
/// frame, at the body's rate of 4 a second. Since B10 the bike fades in at its own object's rate of
/// 3, a third of a second, and draws each frame at the weight the frame before left (S217's capture
/// of the original): 20 frames and one.
const FADE: usize = 21;

/// How much the gap between the two riders may grow in one frame while the fade closes it: next to
/// none. Before the fix the clipless extra's bike snapped square on the trick's first frame and the
/// gap jumped by 0.55 ft. Since S253a the whipped bike is drawn off the motion driver, which plays
/// the crossup with no lag, while the body's machine lags it. A pack extra's fade starts from that
/// bike and runs at 3 a second, against the body's 4. So the 9oclockindianair's gap grows 0.011 ft
/// in one frame, seven frames in (0.548 to 0.559): hence 0.015.
const STEP: f32 = 0.015;

/// How far off its grip a hand may be and still count as drawn on it: a hundredth of a foot, which is
/// the limb solve's own rounding.
const ON_THE_GRIP: f32 = 0.01;

fn hands(trick: [bool; 3], extra: [bool; 2], stick: (f32, f32)) -> Controls {
    Controls { trick, stunt: trick.iter().any(|&b| b), extra, stick: (F(stick.0), F(stick.1)), ..Controls::default() }
}

/// **The brief's ride:** off the flip ramp, whipped, then a gesture slot, a pack extra the bike has
/// its own clip for, one it has not, and a 360. Through every one of them the bike runs the state
/// the body runs, and the rider sits on the bike where the same trick started square puts it, every
/// frame, within [`APART`] — the pelvis over the seat and the hands where that trick has them,
/// which for a clip that keeps them on is the grips. The 360 is [`a_360_holds_its_row_to_the_landing`].
#[test]
fn a_whipped_trick_keeps_the_rider_on_the_bike() {
    let Some(first) = kit() else { return };
    let whip = hands([false; 3], [false; 2], (1.0, 0.0));
    let tricks = [
        ("a gesture slot (Up on the first button)", hands([true, false, false], [false; 2], (0.0, -1.0))),
        ("9oclockindianair, Cross Up", hands([false; 3], [true, false], (0.0, -1.0))),
        ("cliffhanger, Cross Left", hands([false; 3], [true, false], (-1.0, 0.0))),
    ];
    assert_eq!(first.set.stunts[game_sim::trick::SLOTS + 2].name, "cliffhanger", "Cross Left is cliffhanger");
    assert!(first.bike_lacks.iter().any(|n| n == "cliffhanger"), "the bike has a cliffhanger clip: {:?}", first.bike_lacks);
    assert!(!first.bike_lacks.iter().any(|n| n == "9oclockindianair"), "the bike has no 9oclockindianair clip");

    let fresh = || kit().expect("the kit loaded once");
    for (name, trick) in tricks {
        let rest = Controls::default();
        let whipped = ride(&mut fresh(), &[(WHIP, whip.clone()), (TRICK, trick.clone()), (TRICK + 25, rest.clone())], FRAMES);
        let square = ride(&mut fresh(), &[(TRICK, trick), (TRICK + 25, rest)], FRAMES);
        let started = whipped[TRICK].body;
        assert!(started != whipped[TRICK - 1].body && started != game_sim::vehicle_anim::AIR,
                "{name}: no trick started at {TRICK}: {} then {}", whipped[TRICK - 1].body, started);
        // Up to the landing: wrecks are off, and a trick still running there would have put the
        // rider down.
        let down = TRICK + whipped[TRICK..].iter().position(|s| s.on_ground).expect("a landing");
        // The frame before the trick the two riders differ by the whip itself; the trick's fade
        // takes that away, so through it the gap only closes, and past it the two are together.
        let whip_gap = whipped[TRICK - 1].apart(&square[TRICK - 1]);
        let (mut worst, mut last) = ((0.0f32, 0usize), whip_gap);
        for k in TRICK..down {
            let (w, s) = (&whipped[k], &square[k]);
            // The body's state, or the airborne row under a trick the bike has no clip for (MD41).
            assert!(w.bike == w.body || (w.bare && w.bike == game_sim::vehicle_anim::AIR),
                    "{name} at {k}: the bike runs {} under a body in {}", w.bike, w.body);
            assert_eq!(w.body, s.body, "{name} at {k}: the two rides are in different states");
            let apart = w.apart(s);
            assert!(apart <= last + STEP, "{name} at {k}: the whipped rider jumped from {last:.3} to {apart:.3} ft off the square one's place");
            last = apart;
            if k >= TRICK + FADE && apart > worst.0 {
                worst = (apart, k);
            }
        }
        println!("{name}: whipped against square {whip_gap:.3} ft apart before the trick, at worst {:.3} past its fade, at {}",
                 worst.0, worst.1);
        assert!(worst.0 <= APART, "{name}: the whipped rider came {:.3} ft off the square one's place, at {}", worst.0, worst.1);
    }
}

/// **V69:** a 360 and its exit fade, with MX vs. ATV's gesture (MD30: R1 held into the lip, the stick
/// left then right on it, centred). Since S467 the 360's row is held while the 360 is shown
/// ([`game_sim::air::Spin::shown`]), which on this ramp is to the landing (K87): no fade back to the
/// airborne row in the air; the row hands over to a ground row the frame after the wheels come down,
/// and the exit's fade (MD248: the original's half second, linear) runs on the ground. The clips part
/// the hands from the grips — measured 0.86 ft at worst, 0.81 on the exit's fade — because each
/// skeleton blends its own two poses and a blend of two poses with the hands on the bars is not a
/// pose with the hands on the bars. The body is riding through all of it
/// ([`game_sim::rider_anim::Mode::Riding`], the 360 is no pose off the clip table), so what holds the
/// drawn hands on is the riding ragdoll's pins.
#[test]
fn a_360_holds_its_row_to_the_landing() {
    let Some(mut kit) = kit() else { return };
    let r1 = hands([false, false, true], [false; 2], (0.0, 0.0));
    let left = hands([false, false, true], [false; 2], (-1.0, 0.0));
    let right = hands([false, false, true], [false; 2], (1.0, 0.0));
    // Past the landing by the exit's whole fade.
    let frames = FRAMES + EXIT;
    let spin = ride(&mut kit, &[(130, r1.clone()), (150, left), (158, right), (166, r1), (180, Controls::default())], frames);
    let turning: Vec<usize> = (0..frames).filter(|&k| spin[k].body == game_sim::vehicle_anim::SPIN_RIGHT).collect();
    assert!(turning.len() > 30, "the body played threesixtyR for {} frames", turning.len());
    let from = turning[0];
    let down = from + spin[from..].iter().position(|s| s.on_ground).expect("a landing");
    // S467: the 360 row holds to the landing — no fade back in the air on this ramp.
    assert!((from..down).all(|k| spin[k].body == game_sim::vehicle_anim::SPIN_RIGHT),
            "the 360 left its row in the air before the landing at {down}");
    // The exit: the first frame out of the 360's row, at the landing.
    let exit = from + spin[from..].iter().position(|s| s.body != game_sim::vehicle_anim::SPIN_RIGHT).expect("an exit");
    assert!((down..=down + 1).contains(&exit), "the 360 left its row at {exit}, the landing at {down}");
    let mut clips = (0.0f32, 0usize);
    for (k, s) in spin.iter().enumerate().take(exit + EXIT).skip(from) {
        assert_eq!(s.bike, s.body, "the 360 at {k}: the bike runs {} under a body in {}", s.bike, s.body);
        if s.off() > clips.0 {
            clips = (s.off(), k);
        }
    }
    let fade = (exit..exit + EXIT).map(|k| spin[k].off()).fold(0.0, f32::max);
    println!("the 360: {} frames of threesixtyR from {from}, landing at {down}, out of its row at {exit} into {}; the clips take a hand {:.2} ft off its grip at {}, {fade:.2} at worst on the exit's fade",
             turning.len(), spin[exit].body, clips.0, clips.1);
    // The exit's blend parts the clips' hands from the bars.
    assert!(fade > 0.4, "the exit's fade keeps the hands within {fade:.2} ft of the grips");
}

/// MD248: the 360's exit fade is the original's half second, 30 frames here.
const EXIT: usize = 30;

/// **MD262:** a 360 backflip looks like both. One diagonal flick under R1 (a round gate's 0.58 a
/// side) fires both moves; the body shows the backflip's clip while the flip turns and the 360 is
/// not yet past its angle, then `threesixtyR` once, in one run over the flip's turn, and the bike
/// runs the state the body runs the whole way.
#[test]
fn a_360_backflip_plays_the_360_once_over_the_flip() {
    let Some(mut kit) = kit() else { return };
    let r1 = |x: f32, y: f32| hands([false, false, true], [false; 2], (x, y));
    let frames = FRAMES + EXIT;
    let ride = ride(&mut kit, &[(130, r1(0.0, 0.0)), (158, r1(-0.58, -0.58)), (166, r1(0.58, 0.58)), (176, Controls::default())], frames);
    let flip = ride.iter().position(|s| s.flipping).expect("the flip turns");
    let spin: Vec<usize> = (0..frames).filter(|&k| ride[k].body == game_sim::vehicle_anim::SPIN_RIGHT).collect();
    let line: String = ride[flip.saturating_sub(4)..].iter().take(150).map(|s| match s.body {
        game_sim::vehicle_anim::SPIN_RIGHT => 'S',
        game_sim::vehicle_anim::BACKFLIP => 'B',
        game_sim::vehicle_anim::AIR => 'a',
        _ => '.',
    }).collect();
    println!("MD262: the flip from {flip}, the body's states from {}: {line}", flip.saturating_sub(4));
    assert!(spin.len() > 30, "the body played threesixtyR for {} frames", spin.len());
    let (from, to) = (spin[0], *spin.last().unwrap());
    assert_eq!(spin.len(), to - from + 1, "threesixtyR plays once, in one run: {line}");
    assert!((from..=to).any(|k| ride[k].flipping), "the 360's clip plays over the flip's turn: {line}");
    assert!((flip..from).any(|k| ride[k].body == game_sim::vehicle_anim::BACKFLIP), "the backflip's clip shows first: {line}");
    for (k, s) in ride.iter().enumerate().take(to + 1).skip(flip) {
        assert_eq!(s.bike, s.body, "MD262 at {k}: the bike runs {} under a body in {}", s.bike, s.body);
    }
    // Hands on the bars in the air: the clips keep them as close as the 360 alone does (0.86 ft at
    // worst, on its landing; [`a_360_holds_its_row_to_the_landing`]). This ride ends neither move,
    // so its landing, wrecks off, is no landing to measure.
    let down = from + ride[from..].iter().position(|s| s.on_ground).expect("a landing");
    let off = (from..down).map(|k| ride[k].off()).fold(0.0, f32::max);
    println!("MD262: in the air the clips keep the hands within {off:.2} ft of the grips");
    assert!(off < 0.86, "the hands come {off:.2} ft off the grips in the air");
}

/// The stick for each of [`game_sim::trick::slot_of`]'s directions: up, down, left, right.
const DIRS: [(f32, f32); 4] = [(0.0, -1.0), (0.0, 1.0), (-1.0, 0.0), (1.0, 0.0)];

/// The hands for trick id `t` ([`game_sim::trick::trick_of`]): its group's buttons and its direction.
fn gesture(t: usize) -> Controls {
    let (group, dir) = if t >= SLOTS { (7 + (t - SLOTS) / 4, (t - SLOTS) % 4) } else { (1 + t / 4, t % 4) };
    // The buttons that make the group: the original's three alone for 1..=6, and with the extras
    // (Cross, Square, both) over them past it ([`game_sim::trick::group_with`], MD77).
    let unders = (0..8u8).map(|b| [b & 1 != 0, b & 2 != 0, b & 4 != 0]);
    let (trick, extra) = [[false, false], [true, false], [false, true], [true, true]]
        .into_iter()
        .flat_map(|e| unders.clone().map(move |t| (t, e)))
        .find(|&(t, e)| usize::from(game_sim::trick::group_with(t, e)) == group)
        .unwrap_or_else(|| panic!("no buttons make group {group}"));
    hands(trick, extra, DIRS[dir])
}

use game_sim::trick::SLOTS;

/// How long the trick's buttons are down: a tap, three frames.
const TAP: usize = 3;

/// The frames before the landing that are left out: the wheels reach the ground first and the
/// suspension moves the grips, and a whipped bike comes down at another attitude than a square
/// one. Measured (V98): with a bike clip the two rides are 0.000 ft apart up to two frames out.
const LANDING: usize = 3;

/// How much further apart than the whip itself a whipped trick's rider may come in the trick's
/// fade in, in feet. Measured (V98): 0.015 at worst, the Superman's, where the two riders' clips
/// cross over; the Flatliner, with a bike clip of its own, 0.005. Since B10 the Flatliner's is
/// 0.062, ten frames in: the bike fades in at its own object's rate of 3 and the body at its
/// machine's 4, both read off the original (S217), so for a while the body is further out of the
/// whip than the bike it sits on. Since MD77 every extra of the pack has a gesture, and the Ninjanac,
/// with none before, comes 0.077 past the whip, seven frames in: hence 0.08.
///
/// Since S253a the whip is the motion driver's on the bike (unlagged) and stays lagged on the body.
/// The gap before the trick is 0.567 ft, not 0.432. The Ninjanac comes under 0.03 past it and the
/// Flatliner 0.180, eleven frames in ([`FLATLINER_OVER`]).
const OVER: f32 = 0.08;

/// [`OVER`] for the Flatliner: its bike clip fades in at the bike object's 3 a second from the
/// unlagged whip, and its body at 4 from the lagged one. Measured (S253a): 0.180 at 226.
const FLATLINER_OVER: f32 = 0.2;

/// How much further off its grip a hand of a trick the bike has no clip for may be drawn whipped
/// than square: the hold's rounding.
const HELD: f32 = 0.02;

/// **V98, the user's ride:** off the flip ramp, the stick hard right and held — the whip, not a
/// 360 — and Square tapped with it still held, which is the No Footer (the pack's extra on Square
/// Right, a stunt the bike has no clip for). Through the trick the bike stays on its airborne row
/// (MD41) and that row eases square ([`Chassis::riding_under`]), so the rider is where a No Footer
/// started square puts it, within [`APART`] past the fade, the drawn hands held on the grips; and
/// when the trick ends with the whip still held, both go back to the whip together and the rider
/// is where a whip with no trick puts it, within [`APART`] once that fade is over.
///
/// Before the fix the bike held the whip's crossup under the trick's square clip: the pelvis 0.68
/// ft off the square No Footer's for the whole trick.
#[test]
fn a_no_footer_started_whipped_keeps_the_rider_on_the_bike() {
    let Some(kit) = kit() else { return };
    let no_footer = SLOTS + 7;
    assert_eq!(kit.set.stunts[no_footer].name, "nofooter", "Square Right is the No Footer");
    assert!(kit.bike_lacks.iter().any(|n| n == "nofooter"), "the bike has a No Footer clip: {:?}", kit.bike_lacks);
    drop(kit);
    let w = whipped_trick(no_footer);
    println!("{w:?}");
    assert!(!w.bike_has && w.end > TRICK + FADE, "the No Footer ran {TRICK}..{} with a bike clip {}", w.end, w.bike_has);
    assert_whipped(&w);
}

/// [`Whipped`]'s bounds: through the fade the gap is never more than the whip's own, past it and
/// past the trick within [`APART`], and the hands drawn on the grips as square.
fn assert_whipped(w: &Whipped) {
    let over = if w.name == "flatliner" { FLATLINER_OVER } else { OVER };
    assert!(w.fading.0 <= w.whip + over, "{}: the whipped rider came {:.3} ft off the square one's place in the fade, at {}, from {:.3} before it",
            w.name, w.fading.0, w.fading.1, w.whip);
    assert!(w.past.0 <= APART, "{}: the whipped rider came {:.3} ft off the square one's place, at {}", w.name, w.past.0, w.past.1);
    assert!(w.after.0 == 0, "{}: past the trick the bike and the body ran {} frames on different axes, from {}", w.name, w.after.0, w.after.1);
    assert!(w.drawn.0 <= HELD, "{}: the whipped rider draws a hand {:.3} ft further off its grip than square, at {}", w.name, w.drawn.0, w.drawn.1);
}

/// **V98:** every trick a whip can start, the same way as [`a_no_footer_started_whipped_keeps_the_rider_on_the_bike`]:
/// the 24 gesture slots and every extra of the pack (8 before MD77), each tapped with the stick held right through it,
/// whether or not the bike has a clip for it.
#[test]
fn every_trick_started_whipped_keeps_the_rider_on_the_bike() {
    let Some(kit) = kit() else { return };
    let n = kit.set.stunts.len();
    drop(kit);
    let all: Vec<Whipped> = (0..n).map(whipped_trick).collect();
    for w in &all {
        println!("{:>20} state {:>2} {}..{} landing {} bike clip {:>5}: whip {:.3}, fade {:.3} at {}, past {:.3} at {}, apart {} from {}, drawn {:+.3}, off the plain whip {:.3} at the end",
                 w.name, w.state, TRICK, w.end, w.down, w.bike_has, w.whip, w.fading.0, w.fading.1, w.past.0, w.past.1, w.after.0, w.after.1, w.drawn.0, w.settled);
    }
    all.iter().for_each(assert_whipped);
}

/// What one trick started whipped came to ([`whipped_trick`]), each worst with its frame.
#[derive(Debug)]
struct Whipped {
    name: String,
    /// The trick's state, and the frames it ran from [`TRICK`] to (the landing at the latest).
    state: i32,
    end: usize,
    down: usize,
    /// The bike has its own clip for the trick.
    bike_has: bool,
    /// The two riders apart the frame before the trick: the whip itself.
    whip: f32,
    /// Apart through the trick's fade in, and past it.
    fading: (f32, usize),
    past: (f32, usize),
    /// Past the trick and its fade out, the frames the bike and the body ran the airborne row on
    /// two different pairs of axes, and the first of them.
    after: (usize, usize),
    /// How much further off its grip the whipped ride draws a hand than the square one, while the
    /// bike has no clip for the trick and the square one draws them on the grips.
    drawn: (f32, usize),
    /// Apart from the plain whip's rider on the last frame measured.
    settled: f32,
}

/// One trick id tapped at [`TRICK`] with the whip held from [`WHIP`] to the landing, against the
/// same tap with no whip before it and against the whip with no trick, measured frame by frame.
fn whipped_trick(t: usize) -> Whipped {
    let fresh = || kit().expect("the kit loaded once");
    let whip = hands([false; 3], [false; 2], (1.0, 0.0));
    let trick = gesture(t);
    let rest = Controls::default();
    let mut kit = fresh();
    let name = kit.set.stunts[t].name.clone();
    let whipped = ride(&mut kit, &[(WHIP, whip.clone()), (TRICK, trick.clone()), (TRICK + TAP, whip.clone())], FRAMES);
    let square = ride(&mut fresh(), &[(TRICK, trick), (TRICK + TAP, rest)], FRAMES);
    let plain = ride(&mut fresh(), &[(WHIP, whip)], FRAMES);
    let state = whipped[TRICK].body;
    assert!(state != whipped[TRICK - 1].body && state != game_sim::vehicle_anim::AIR,
            "{name}: no trick started at {TRICK}: {} then {}", whipped[TRICK - 1].body, state);
    let bike_has = !kit.chassis.lacks(state);
    let down = TRICK + whipped[TRICK..].iter().position(|s| s.on_ground).expect("a landing");
    // The trick runs until the body leaves its state; one still running at the landing is measured
    // up to it.
    let end = TRICK + whipped[TRICK..down].iter().position(|s| s.body != state).unwrap_or(down - TRICK);
    let worse = |m: &mut (f32, usize), v: f32, k: usize| {
        if v > m.0 {
            *m = (v, k);
        }
    };
    let mut w = Whipped {
        name, state, end, down, bike_has,
        whip: whipped[TRICK - 1].apart(&square[TRICK - 1]),
        fading: (0.0, 0), past: (0.0, 0), after: (0, 0), drawn: (0.0, 0), settled: 0.0,
    };
    for k in TRICK..end.min(down - LANDING) {
        let (a, b) = (&whipped[k], &square[k]);
        assert_eq!(a.body, b.body, "{} at {k}: the two rides are in different states", w.name);
        // The body's state, or the airborne row under a trick the bike has no clip for (MD41).
        assert!(a.bike == a.body || (a.bare && a.bike == game_sim::vehicle_anim::AIR),
                "{} at {k}: the bike runs {} under a body in {}", w.name, a.bike, a.body);
        let apart = a.apart(b);
        if k < TRICK + FADE {
            worse(&mut w.fading, apart, k);
        } else {
            worse(&mut w.past, apart, k);
        }
        // Where the square ride draws the hands on the grips: a no-hander's are off them on purpose.
        if a.bare && b.drawn_off() <= ON_THE_GRIP {
            worse(&mut w.drawn, a.drawn_off() - b.drawn_off(), k);
        }
    }
    // Past the trick, the whip still held: once the body's fade out is over, the two are on the
    // airborne row on one pair of axes again, as before the trick (P29), and whip on together.
    for (k, a) in whipped.iter().enumerate().take(down - LANDING).skip(end) {
        if a.body == game_sim::vehicle_anim::AIR && !a.bare && (a.bike != a.body || a.axes[0] != a.axes[1]) {
            w.after = (w.after.0 + 1, if w.after.0 == 0 { k } else { w.after.1 });
        }
    }
    // And the frame before the trick, too: the whip is the same on both, so whipped against
    // square is the whip alone.
    assert_eq!(whipped[TRICK - 1].axes[0], whipped[TRICK - 1].axes[1], "{}: the bike and the body whip on different axes", w.name);
    // The ride with no trick at all is where both end up: once the whip has crossed both rides up
    // all the way (the shown crossup at its end), the whipped trick's rider sits where the plain
    // whip's does.
    let last = down - LANDING - 1;
    w.settled = whipped[last].apart(&plain[last]);
    w
}


/// **MD36:** why V69's 360 plays `threesixtyR` twice on one jump — not a latch the port lacks, and
/// not the port turning too far: MX vs. ATV measures the turn as [`game_sim::air::spin_turned`] does
/// (the PC exe's 360 step), which folds only a heading wrapped downwards. This ramp's take-off heading
/// is a few degrees under 2π and the 360 turns up through 0, so the measure reads nearly a whole turn
/// off ~10° in: the clip starts there, comes round ~35° short of a whole turn, and starts again as the
/// heading crosses 0 the second time, ~10° past it. Both starts are asserted at their true turn (the
/// heading unwrapped from take-off), with the measure over [`game_sim::air::SPIN_CLIP`] at each.
#[test]
fn a_360_taking_off_under_two_pi_plays_its_clip_twice() {
    let Some(mut kit) = kit() else { return };
    let r1 = hands([false, false, true], [false; 2], (0.0, 0.0));
    let left = hands([false, false, true], [false; 2], (-1.0, 0.0));
    let right = hands([false, false, true], [false; 2], (1.0, 0.0));
    let spin = ride(&mut kit, &[(130, r1.clone()), (150, left), (158, right), (166, r1), (180, Controls::default())], FRAMES);
    // The bike is dropped onto the ramp at the start: the take-off is the first flight after the 360 fires.
    let up = 166 + spin[166..].iter().position(|s| !s.on_ground).expect("a take-off");
    let down = up + spin[up..].iter().position(|s| s.on_ground).expect("a landing");
    let tau = std::f32::consts::TAU;
    // The heading as the 360 reads it, 0..2π, and the turn from take-off unwrapped frame by frame.
    let h = |s: &Seen| s.heading.rem_euclid(tau);
    let mut path = vec![0.0f32; FRAMES];
    for k in up + 1..FRAMES {
        let d = (spin[k].heading - spin[k - 1].heading + std::f32::consts::PI).rem_euclid(tau) - std::f32::consts::PI;
        path[k] = path[k - 1] + if spin[k].on_ground { 0.0 } else { d };
    }
    // The body plays the clip exactly while the 360 is shown, in the air (S467: from its clip's
    // first start to the 360's end, here the landing).
    for k in up..down {
        assert_eq!(spin[k].body == game_sim::vehicle_anim::SPIN_RIGHT, spin[k].shown,
                   "frame {k}: body {} with the 360 shown {} (clip state {})", spin[k].body, spin[k].shown, spin[k].clip);
    }
    let starts: Vec<usize> = (up..down).filter(|&k| spin[k].clip == 1).collect();
    assert_eq!(starts.len(), 2, "the clip started at {starts:?}");
    let start = spin[starts[0]].spin_start;
    assert!(start > tau - 0.6108652 && spin[starts[0]].spin_yaw > 0.0,
            "the ramp leaves the ground {:.1}° under a whole turn, turning up", (tau - start).to_degrees());
    let turns: Vec<f32> = starts.iter().map(|&k| path[k].to_degrees()).collect();
    println!("the 360: off at {up} heading {:.1}°, clip started at {starts:?} ({:.1}° and {:.1}° turned), landed at {down} {:.1}° turned",
             start.to_degrees(), turns[0], turns[1], path[down].to_degrees());
    for (&k, &t) in starts.iter().zip(&turns) {
        let measured = game_sim::air::spin_turned(F(start), F(h(&spin[k]))).0;
        assert!(measured > 0.6108652, "frame {k}: the measure reads {:.1}°", measured.to_degrees());
        // Less than 35° from a whole number of turns: the wrap started it, not the turn.
        let off = (t - 360.0 * (t / 360.0).round()).abs();
        assert!(off < 35.0, "frame {k}: the clip started {t:.1}° into the turn");
    }
    assert!(turns[0] < 35.0 && (360.0..395.0).contains(&turns[1]));
}

/// One frame of [`whip_with_doll`]: the hands and pelvis as the clips pose them, and the riding
/// ragdoll's, all in the chassis root's frame.
#[derive(Debug, Clone, Copy)]
struct Doll {
    seen: Seen,
    /// The riding ragdoll's pelvis held to this frame's grips and pose, and how far each of its hands
    /// ends off the grip it is held to.
    doll_pelvis: V3,
    doll_off: [f32; 2],
}

/// The shell's and the original's tick (T4): [`whip_with_doll`] steps at it, two of [`ride`]'s frames a tick.
const TICK: F = F(1.0 / 30.0);
/// [`WHIP`] and [`FRAMES`] in [`TICK`]s.
const WHIP_TICK: usize = WHIP / 2;
const TICKS: usize = FRAMES / 2;

/// The plain whip ([`ride`]'s calls, the stick hard right from [`WHIP_TICK`]) with the riding ragdoll
/// stepped beside it as the shell steps it (`main.rs`), at the shell's [`TICK`]: the pose just drawn
/// is its skeleton and the grips just drawn its holds, and the rider's next tick steps it at the top.
/// So tick `k`'s ragdoll is read at the top of tick `k + 1`, placed by the ride as it was then.
fn whip_with_doll(kit: &mut Kit) -> Vec<Doll> {
    let mut disc = disc().expect("the disc opened once");
    let rider_res = disc.res(&member(&disc, &format!("{A_RIDER}.res"))).expect("the rider archive");
    let rider_file = rider_res.read_suffix("anim\\mrider.phy").expect("mrider.phy");
    let model = game_render::psg::Model::parse(&rider_res.read_suffix(&format!("{}.psg", kit.body.geometry())).expect("its model"))
        .expect("the model parses");
    let doll = kit.body.ragdoll_rig(&model, &rider_file).expect("every part names a node");
    let dk = std::sync::Arc::new(game_sim::ragdoll_ride::Kit::new(&rider_file, doll.rig.clone()));
    let p = &kit.phy;
    let node = |name: &str| kit.chassis.node_rest(name).map(|v| Vf::new(v.x, v.y, v.z, 1.0));
    let mounts = (node(FRONT).expect("a TireFront"), node(REAR).expect("a TireRear"));
    let mut r = rider::Rider::new(p, mounts, Vf::new(0.0, 2.0, 0.0, 1.0), Vf::new(0.0, 0.0, 1.0, 0.0), kit.set.clone());
    r.sense.wrecks_enabled = false;
    r.body_rates = params();
    r.ragdoll_kit = Some(dk.clone());
    let mut world = Ramp;
    let whip = hands([false; 3], [false; 2], (1.0, 0.0));
    let skel = kit.body.rig.set.skeleton.clone();
    let pelvis = skel.find("Pelvis").expect("a pelvis");
    let hand = HAND_ANCHORS.map(|n| skel.find(n).expect("a hand anchor"));
    let root = kit.chassis.nodes.root.expect("a chassis root");
    let mut out: Vec<Doll> = Vec::new();
    for k in 0..TICKS {
        let c = Controls { gas: F::ONE, ..if k >= WHIP_TICK { whip.clone() } else { Controls::default() } };
        r.frame(p, &kit.tables, &c, TICK, &mut world);
        // The ragdoll the frame's end stepped (S90) towards last frame's pose, grips and root, which are
        // all still here, under the ride it just moved, which is where the shell draws it.
        let placed = game_render::chassis::placed(&r.ride);
        if let (Some(last), Some(rd), Some(h)) = (out.last_mut(), &r.riding, &r.holds) {
            if rd.placed() {
                let bones = kit.body.ragdoll_palette(&doll, &rd.nodes(&dk), placed);
                let bike = kit.chassis.world[root];
                last.doll_pelvis = into(&bike, at(&bones[pelvis]));
                last.doll_off = [0, 1].map(|i| at(&bones[hand[i]]).sub(v3(h.hands[i].x(), h.hands[i].y(), h.hands[i].z())).len());
            }
        }
        kit.body.ride(TICK, &mut r, &c, rider::Gate::default());
        r.skeleton = Some(std::sync::Arc::new(kit.body.ragdoll_posed(&doll)));
        let want = kit.chassis.want_under(&r.ride, &r.tricks, r.body.veh.want);
        let request = kit.chassis.riding_under(&r, want);
        kit.chassis.ride(TICK, want, &request, &r, Drive::of(&r.ride));
        kit.body.bare = kit.chassis.bare_under(&r.body.veh);
        let g = grips(&kit.chassis);
        let drawn = kit.body.palette(Some(&g));
        let clip = kit.body.rig.world();
        let bike = kit.chassis.world[root];
        let grip = |i: usize| into(&bike, g[2 + i].expect("a grip"));
        let pt = |a: V3| Vf::new(a.x, a.y, a.z, 1.0);
        let [Some(foot_l), Some(foot_r), Some(hand_l), Some(hand_r)] = g else { panic!("the chassis lacks a hold") };
        r.holds = Some(std::sync::Arc::new(game_sim::ragdoll_riding::Holds {
            root: game_sim::math::Mat4(bike.0.map(Vf)),
            hands: [pt(hand_l), pt(hand_r)],
            feet: [pt(foot_l), pt(foot_r)],
        }));
        let d = &kit.chassis.stance.driver;
        out.push(Doll {
            seen: Seen {
                on_ground: r.ride.air.on_ground,
                body: r.body.veh.state,
                bike: d.state,
                hands: hand.map(|j| into(&bike, at(&clip[j]))),
                grips: [grip(0), grip(1)],
                drawn: hand.map(|j| into(&bike, at(&drawn[j]))),
                pelvis: into(&bike, at(&clip[pelvis])),
                bare: kit.body.bare,
                axes: [(r.body.veh.phase.value.0, r.body.veh.mix.value.0), (d.phase.value.0, d.mix.value.0)],
                heading: 0.0,
                clip: 0,
                spin_yaw: 0.0,
                spin_start: 0.0,
                shown: false,
                flipping: false,
            },
            doll_pelvis: v3(f32::NAN, f32::NAN, f32::NAN),
            doll_off: [f32::NAN; 2],
        });
    }
    out
}

/// Where the whip is all the way out: the crossup within a hundredth of the sweep's end.
const FULL: f32 = 0.01;

/// The original's pelvis off its clip's at a full whip, in the bike's frame, in feet: C20's capture
/// (a right whip off free09's second jump, thq1 on the 250sx), the mean over its 36 full-whip ticks.
/// The body rises along the bike's up; it does not slide to the bars or the side.
const C20_LEAN: V3 = V3 { x: -0.093, y: 0.345, z: 0.133 };
/// How close the ragdoll's mean full-whip lean comes to [`C20_LEAN`]'s direction. Measured: cosine
/// 0.882, (-0.089, 0.361, -0.050) ft. The rise and the shift back are the original's; the z part is
/// not, because the original's bike rolls through the flight and the ramp's keeps one attitude.
const LEAN_COS: f32 = 0.85;
/// How far the ragdoll's hands may be off the grips at the full whip, in feet: the original's own,
/// C20's 0.158 and 0.174 at worst. Measured: 0.126 and 0.151 at the shell's tick (0.086 and 0.144
/// when this ride stepped at 1/60).
const DOLL_HELD: f32 = 0.18;
/// How far the ragdoll's mean rise along the bike's up may be from [`C20_LEAN`]'s, in feet. Measured:
/// 0.361 against 0.345. Stepped at 1/60 it rose 0.48 (C20's probe): the step, not the body.
const RISE: f32 = 0.05;

/// **V100:** a full whip alone keeps the hands on the bars. The stick held hard right off the
/// flip ramp takes the airborne row's crossup to the sweep's end (phase 0) on the body and the bike
/// alike, and there the two clips pose the rider's right shoulder past its arm's reach of the grip:
/// the clips leave that hand 0.33 ft off. The original does not stretch the arm, and its grips are the
/// bike's: it draws the riding ragdoll, whose hand pins drag the body after the hands, and so does the
/// shell. Stepped beside the same ride (the port's ragdoll, proved tick for tick against the original,
/// S110), its hands stay within [`DOLL_HELD`] of the grips, and its lean, averaged over the full
/// whip, goes the original's way ([`C20_LEAN`], T4).
#[test]
fn a_full_whip_keeps_the_hands_on_the_bars() {
    let Some(mut kit) = kit() else { return };
    let ride = whip_with_doll(&mut kit);
    let up = WHIP_TICK + ride[WHIP_TICK..].iter().position(|d| !d.seen.on_ground).unwrap_or(0);
    let down = WHIP_TICK + ride[WHIP_TICK..].iter().position(|d| d.seen.on_ground).expect("a landing");
    assert!(up == WHIP_TICK, "the bike is on the ground at {WHIP_TICK}");
    let flight = WHIP_TICK..down - LANDING;
    let full: Vec<usize> = flight.clone().filter(|&k| ride[k].seen.axes[0].0 < FULL && ride[k].seen.axes[1].0 < FULL).collect();
    assert!(full.len() > 10, "the whip was all the way out {} ticks before the landing at {down}", full.len());
    let mut clips = (0.0f32, 0usize);
    for k in flight {
        if ride[k].seen.off() > clips.0 {
            clips = (ride[k].seen.off(), k);
        }
    }
    let last = *full.last().unwrap();
    let d = &ride[last];
    println!("the full whip {}..={last}, landing at {down}: the clips take a hand {:.3} ft off its grip at {}; \
              at {last} the ragdoll's pelvis is {:.3} ft off the clips', its hands {:.3} {:.3} off the grips",
             full[0], clips.0, clips.1, d.doll_pelvis.sub(d.seen.pelvis).len(), d.doll_off[0], d.doll_off[1]);
    // Since S253a the bike's crossup is the motion driver's, which has no lag, while the body's machine
    // lags it. So the clips part most while the whip comes in (0.658 ft at tick 112), before the full whip.
    assert!(clips.0 > 0.3, "the clips no longer take a hand off its grip in the whip: {:.3} ft at {}", clips.0, clips.1);
    // Placed by the ride it was stepped under (S90), the ragdoll's hands are on the grips. Since S253
    // its target skeleton hangs under the bike's transform and not the root node (the body's root joint
    // carries the crossup itself, -35° of roll here against the root node's -56°), so the hands are
    // held against a target that no longer leans the crossup twice: 0.09 and 0.14 ft off.
    assert!(d.doll_off.iter().all(|&o| o < DOLL_HELD), "the ragdoll's hands {:?} ft off the grips", d.doll_off);
    // T4: the ragdoll's lean, averaged over the full whip as C20's is, goes the original's way.
    let held: Vec<V3> = full.iter().map(|&k| ride[k].doll_pelvis.sub(ride[k].seen.pelvis)).filter(|v| v.x.is_finite()).collect();
    assert_eq!(held.len(), full.len(), "the ragdoll was not placed on every full-whip tick");
    let mean = held.iter().fold(v3(0.0, 0.0, 0.0), |m, v| m.add(*v)).scale(1.0 / held.len() as f32);
    let cos = mean.dot(C20_LEAN) / (mean.len() * C20_LEAN.len());
    println!("the ragdoll's mean full-whip lean {mean:?} ({:.3} ft), the original's {C20_LEAN:?} ({:.3} ft): cosine {cos:.3}",
             mean.len(), C20_LEAN.len());
    assert!(cos > LEAN_COS, "the ragdoll leans {mean:?} at the full whip, the original {C20_LEAN:?}: cosine {cos:.3}");
    assert!((mean.y - C20_LEAN.y).abs() < RISE, "the ragdoll rises {:.3} ft at the full whip, the original {:.3}", mean.y, C20_LEAN.y);
}

/// **MD78:** MX vs. ATV's 360 throws the rider off the bike and back. `MX_ThreeSixtyR` swings the
/// pelvis 1.2 ft out to the side and a foot down, the legs off the pegs, while `Bike_ThreeSixtyR`
/// turns the bars; the original's film (V69) shows exactly that. The cross into the clip is a quarter
/// second, so the swing is drawn at full weight: rider and bike play their 360 together and the body
/// leaves the seat and the pegs mid-clip. Measured on the clip, which is what the riding ragdoll is
/// pulled towards; what the clip leaves off the pegs after it is the pins' to hold (V63).
#[test]
fn a_360_throws_the_rider_off_the_pegs() {
    use game_render::rider::FOOT_ANCHORS;
    use game_sim::vehicle_anim::{AIR, SPIN_RIGHT};
    let Some(mut kit) = kit() else { return };
    let r1 = hands([false, false, true], [false; 2], (0.0, 0.0));
    let left = hands([false, false, true], [false; 2], (-1.0, 0.0));
    let right = hands([false, false, true], [false; 2], (1.0, 0.0));
    let script = [(130, r1.clone()), (150, left), (158, right), (166, r1), (180, Controls::default())];
    let p = kit.phy.clone();
    let node = |name: &str| kit.chassis.node_rest(name).map(|v| Vf::new(v.x, v.y, v.z, 1.0));
    let mounts = (node(FRONT).unwrap(), node(REAR).unwrap());
    let mut r = rider::Rider::new(&p, mounts, Vf::new(0.0, 2.0, 0.0, 1.0), Vf::new(0.0, 0.0, 1.0, 0.0), kit.set.clone());
    r.sense.wrecks_enabled = false;
    r.body_rates = params();
    let mut world = Ramp;
    let mut now = Controls::default();
    let skel = kit.body.rig.set.skeleton.clone();
    let feet = FOOT_ANCHORS.map(|n| skel.find(n).unwrap());
    let pelvis = skel.find("Pelvis").unwrap();
    let root = kit.chassis.nodes.root.unwrap();
    // Per frame: the body's state, the bike's, the clip's pelvis and feet against the bike.
    let mut seen = Vec::new();
    // Per frame: the wheels are down.
    let mut grounded = Vec::new();
    for k in 0..FRAMES {
        if let Some((_, c)) = script.iter().find(|(at, _)| *at == k) {
            now = c.clone();
        }
        let c = Controls { gas: F::ONE, ..now.clone() };
        r.frame(&p, &kit.tables, &c, FRAME, &mut world);
        kit.body.ride(FRAME, &mut r, &c, rider::Gate::default());
        let want = kit.chassis.want_under(&r.ride, &r.tricks, r.body.veh.want);
        let request = kit.chassis.riding_under(&r, want);
        kit.chassis.ride(FRAME, want, &request, &r, Drive::of(&r.ride));
        kit.body.bare = kit.chassis.bare_under(&r.body.veh);
        let g = grips(&kit.chassis);
        let drawn = kit.body.palette(Some(&g));
        let bike = kit.chassis.world[root];
        let off = |i: usize| into(&bike, at(&drawn[feet[i]])).sub(into(&bike, g[i].unwrap())).len();
        seen.push((r.body.veh.state, kit.chassis.stance.driver.state, into(&bike, at(&drawn[pelvis])), off(0).max(off(1))));
        grounded.push(r.ride.air.on_ground);
    }
    let spin: Vec<usize> = (0..FRAMES).filter(|&k| seen[k].0 == SPIN_RIGHT).collect();
    let (first, _) = (spin[0], spin[spin.len() - 1]);
    assert!(spin.len() > 60, "threesixtyR plays {} frames", spin.len());
    assert!(spin.iter().all(|&k| seen[k].1 == SPIN_RIGHT), "the bike plays Bike_ThreeSixtyR with the rider");
    let seat = seen[first - 1].2;
    let out = spin.iter().map(|&k| seen[k].2.sub(seat)).fold(v3(0.0, 0.0, 0.0), |a, d| if d.x.abs() > a.x.abs() { d } else { a });
    let lifted = spin.iter().map(|&k| seen[k].3).fold(0.0, f32::max);
    assert!(out.x.abs() > 0.8 && out.y < -0.5, "the pelvis swings {out:?} ft off the seat");
    assert!(lifted > 1.5, "the feet come {lifted} ft off the pegs");
    // S467: the 360's row holds to the landing, and hands back to a ground row there, not the airborne one.
    let exit = first + seen[first..].iter().position(|s| s.0 != SPIN_RIGHT).expect("the 360 hands back");
    println!("the 360's row from {first} to {exit}, landed at {:?}, then state {}", grounded.iter().skip(first).position(|&g| g).map(|d| first + d), seen[exit].0);
    assert!(grounded[exit] && seen[exit].0 != AIR, "the 360 hands back to state {} at {exit}, on the ground {}", seen[exit].0, grounded[exit]);
}

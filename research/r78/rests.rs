//! R78: the shell's ragdoll rests beside the original's. Not part of the gate (R78 is research and
//! changes no code). To run it, copy this file to `crates/game-render/tests/r78_rests.rs`, then
//!
//! `R78_IMAGES=<folder>:<folder> cargo test -p game-render --test r78_rests -- --ignored --nocapture`
//!
//! Each folder holds EE RAM images (`*.ee.bin`, `*.ram`). R78 used the captures `s62` and `r14`.
//!
//! The original's rest of part i is the quaternion of its joint record, read as stored. The test
//! writes that quaternion into the shell's live pose, calls `Body::ragdoll_posed`, and compares.

use game_render::disc::Disc;
use game_render::psg::Model;
use game_render::rider::{Body, Sex};
use game_render::skin::slerp;
use game_sim::math::{Mat4, mat4_to_quat};
use game_sim::rider;
use game_sim::trick::{Set as Stunts24, Stunts};
use ps2_float::Vf;
use ps2_oracle::{Ee, addr};

const PARTS: usize = 18;
const SCRATCH: u32 = 0x01f0_0000;

type Q = [f32; 4];

/// Every rider body actor in the image: 22 joint records at `+0x234`, 18 parts at `+0x2f4`.
fn actors(ee: &Ee) -> Vec<u32> {
    let ram = |p: u32| (0x0010_0000..0x01ff_0000).contains(&p) && p % 4 == 0;
    (0x0010_0000u32..0x01ff_0000)
        .step_by(16)
        .filter(|&a| ee.u32_at(a + 0x230) == 22 && ee.u32_at(a + 0x2e0) == PARTS as u32)
        .filter(|&a| ram(ee.u32_at(a + 0x234)) && ram(ee.u32_at(a + 0x2f4)))
        .collect()
}

fn stored(ee: &Ee, a: u32) -> Vec<Q> {
    let parts = ee.u32_at(a + 0x2f4);
    (0..PARTS as u32)
        .map(|i| {
            let at = ee.u32_at(a + 0x234) + 0x60 * ee.u32_at(parts + 0xb0 * i + 0x40) + 0x50;
            [0, 4, 8, 12].map(|k| ee.f32_at(at + k))
        })
        .collect()
}

fn lanes(q: Vf) -> Q {
    [q.x(), q.y(), q.z(), q.w()]
}

/// The largest lane gap, in units of the last place of 1.0 (2^-23), signs as they stand.
fn gap(a: Q, b: Q) -> f32 {
    (0..4).map(|k| (a[k] - b[k]).abs()).fold(0.0, f32::max) / f32::EPSILON
}

fn same(a: Q, b: Q) -> bool {
    (0..4).all(|k| a[k].to_bits() == b[k].to_bits())
}

#[derive(Default)]
struct Tally {
    equal: usize,
    worst: f32,
    flipped: usize,
}

impl Tally {
    fn add(&mut self, theirs: Q, ours: Q) {
        self.equal += usize::from(same(theirs, ours));
        let back = ours.map(|v| -v);
        if gap(theirs, back) < gap(theirs, ours) {
            self.flipped += 1;
            self.worst = self.worst.max(gap(theirs, back));
        } else {
            self.worst = self.worst.max(gap(theirs, ours));
        }
    }

    fn line(&self, name: &str, n: usize) {
        println!(
            "{name:<28} bit-equal {:>4}/{n}, sign flipped {:>3}, worst lane gap {:.1} x 2^-23",
            self.equal, self.flipped, self.worst
        );
    }
}

fn member(disc: &Disc, ends: &str) -> String {
    disc.entries()
        .iter()
        .filter(|e| e.name.to_ascii_lowercase().ends_with(ends))
        .min_by_key(|e| e.name.len())
        .map(|e| e.name.clone())
        .expect("the disc member")
}

fn shell_body(disc: &mut Disc) -> (Body, game_render::rider::Ragdolled) {
    let rider_name = member(disc, "thq1.res");
    let app = member(disc, "appstart.res");
    let bike = member(disc, "250sx.res");
    let table = disc.res(&app).unwrap().read_suffix("rider\\anim\\stunts.ini").unwrap();
    let set = Stunts24::new(Stunts::parse(&table).unwrap().selection(0));
    let tables = rider::Tables::build();
    let phy = disc.res(&bike).unwrap().read_suffix(".phy").unwrap();
    let phy = game_sim::phy::Phy::read_bytes(&phy, &tables.ride.curve);
    let res = disc.res(&rider_name).unwrap();
    let mut body = Body::load(vec![res], "thq1", Sex::Male, "", &set.stunts, phy.motion()).unwrap();
    let res = disc.res(&rider_name).unwrap();
    let file = res.read_suffix("anim\\mrider.phy").unwrap();
    let model = Model::parse(&res.read_suffix(&format!("{}.psg", body.geometry())).unwrap()).unwrap();
    let doll = body.ragdoll_rig(&model, &file).unwrap();
    (body, doll)
}

#[test]
#[ignore = "R78: prints; needs the disc and R78_IMAGES folders"]
fn r78_the_shells_rests_beside_the_originals() {
    let images = std::env::var("R78_IMAGES").expect("R78_IMAGES=<folder>:<folder>");
    let mut disc = Disc::open_configured().expect("the disc");
    let (mut body, doll) = shell_body(&mut disc);

    let (mut shell, mut unnormalised, mut neither, mut nodes_quat) =
        (Tally::default(), Tally::default(), Tally::default(), Tally::default());
    // Actors in wreck mode (`+0x47c == 2`), so the ragdoll's, out of all of them.
    let (mut wrecked, mut seen) = (0usize, 0usize);
    let mut all: Vec<Q> = Vec::new();
    let (mut unit, mut negative, mut off) = (0usize, 0usize, 0.0f64);
    let mut slerp_ee = None;
    let mut printed = false;
    let mut paths: Vec<std::path::PathBuf> = images
        .split(':')
        .flat_map(|dir| std::fs::read_dir(dir).expect("a folder of images").map(|e| e.unwrap().path()))
        .filter(|p| {
            let name = p.to_string_lossy();
            name.ends_with(".ee.bin") || name.ends_with(".ram")
        })
        .collect();
    paths.sort();
    for path in &paths {
        let path = path.display().to_string();
        let mut ee = Ee::from_ram(std::path::Path::new(&path)).unwrap_or_else(|e| panic!("{e}"));
        ee.set(28, u64::from(addr("boot_gp").unwrap()));
        let found = actors(&ee);
        println!("{path}: {} rider body actor(s) {:x?}", found.len(), found);
        for a in found {
            let theirs = stored(&ee, a);
            for (i, &node) in doll.nodes.iter().enumerate() {
                body.rig.set.pose.rot[node] = theirs[i];
                body.rig.set.pose.turned[node] = true;
            }
            seen += 1;
            wrecked += usize::from(ee.u32_at(a + 0x47c) == 2);
            let posed = body.ragdoll_posed(&doll);
            let locals = body.rig.set.skeleton.locals(&body.rig.set.pose);
            let nodes = body.rig.set.skeleton.nodes(&body.rig.set.pose);
            if !printed {
                println!("part: original as stored | Body::ragdoll_posed | normalise dropped, w >= 0 kept");
            }
            for (i, &node) in doll.nodes.iter().enumerate() {
                let q = theirs[i];
                let ours = lanes(posed.rests[i]);
                let rows = locals[node].0.map(|r| Vf::new(r[0], r[1], r[2], r[3]));
                let raw = lanes(mat4_to_quat(&Mat4(rows)));
                let kept = if raw[3] < 0.0 { raw.map(|v| -v) } else { raw };
                if !printed {
                    println!("{i:>2}: {q:?}\n    {ours:?}\n    {kept:?}");
                }
                shell.add(q, ours);
                unnormalised.add(q, kept);
                neither.add(q, raw);
                nodes_quat.add(q, nodes.rot[node]);
                let len = q.iter().map(|&v| f64::from(v) * f64::from(v)).sum::<f64>().sqrt();
                off = off.max((len - 1.0).abs());
                unit += usize::from((q.iter().map(|v| v * v).sum::<f32>()).sqrt() == 1.0);
                negative += usize::from(q[3] < 0.0);
                all.push(q);
            }
            printed = true;
        }
        slerp_ee.get_or_insert(ee);
    }

    let n = all.len();
    assert!(n > 0, "no rider body actor in any image");
    println!("\n{n} stored rests: {unit} of length exactly 1.0 in f32, {negative} with w < 0, worst |length - 1| {off:e}");
    println!("{wrecked} of {seen} actors read are in wreck mode");
    shell.line("Body::ragdoll_posed", n);
    unnormalised.line("normalise dropped", n);
    neither.line("normalise and w >= 0 dropped", n);
    nodes_quat.line("Skeleton::nodes", n);

    // The other half: would the shell's own animation write the same quaternion? Its blend is
    // `skin::slerp`, in host f32; the original's is `motion_slerp`, in the PS2's.
    let mut ee = slerp_ee.unwrap();
    let f = addr("motion_slerp").unwrap();
    let mut blend = Tally::default();
    let samples = 2000;
    let mut seed = 0x5eed_0078u32;
    let mut next = move || {
        seed = seed.wrapping_mul(0x41c6_4e6d).wrapping_add(0x3039);
        seed >> 8
    };
    for _ in 0..samples {
        let (from, to) = (all[next() as usize % n], all[next() as usize % n]);
        let t = (next() & 0xffff) as f32 / 65_536.0;
        for (at, q) in [(SCRATCH, from), (SCRATCH + 16, to)] {
            for k in 0..4 {
                ee.set_f32(at + 4 * k as u32, q[k]);
            }
        }
        let out = SCRATCH + 32;
        ee.call(f, &[u64::from(out), u64::from(SCRATCH), u64::from(SCRATCH + 16), 1], &[t], 200_000);
        blend.add([0, 4, 8, 12].map(|k| ee.f32_at(out + k)), slerp(t, from, to, true));
    }
    blend.line("skin::slerp vs motion_slerp", samples);
}

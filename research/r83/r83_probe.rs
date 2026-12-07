//! R83 probe: does the original's tire contact sort (0x00397120) on a parked car meet knockable
//! props? free09's parked monster truck in recording2's image, run in the interpreter.
//! To run: copy to crates/game-sim/tests/ and
//! `cargo test --release -p game-sim --test r83_probe -- --nocapture`.

use ps2_oracle::{Ee, Kit, addr, skip};

const TRUCK: u32 = 0x00e1_e210;
const SORT: u32 = 0x0039_7120;
const TIRE_CLEAR: u32 = 0x0039_af70;
const TIRES: [u32; 4] = [0x548, 0x54c, 0x550, 0x554];
/// A knockable prop's mesh collidable category.
const PROP: u32 = 0x18;

fn v3(ee: &Ee, a: u32) -> [f32; 3] {
    [ee.f32_at(a), ee.f32_at(a + 4), ee.f32_at(a + 8)]
}

/// A nearby search's entries: (collidable, distance, address of the distance).
fn list(ee: &Ee, search: u32) -> Vec<(u32, f32, u32)> {
    let (l, n) = (ee.u32_at(search), ee.u32_at(search + 4));
    (0..n).map(|i| (ee.u32_at(l + 8 * i), ee.f32_at(l + 8 * i + 4), l + 8 * i + 4)).collect()
}

#[test]
fn r83_probe() {
    let Some(kit) = Kit::load().map_err(|why| skip(&why)).ok() else { return };
    let path = kit.ctx("states").join("recording2.p2m2_SaveState.eeMemory.bin");
    let Some(mut ee) = Ee::from_ram(&path).map_err(|why| skip(&why)).ok() else { return };
    ee.set(28, u64::from(addr("boot_gp").unwrap()));
    let c = TRUCK;
    let b = ee.u32_at(c + 0x160);
    let search = ee.u32_at(c + 0x16c);

    // 1. The parked truck's list as the image holds it.
    let own = list(&ee, search);
    let held = own.iter().filter(|e| ee.u32_at(e.0 + 0x84) == PROP).count();
    eprintln!("truck body word {:#x}; its list: {} entries, {held} knockable props", ee.u32_at(b), own.len());

    let props: Vec<u32> = (0x0010_0000..0x01ff_0000u32)
        .step_by(16)
        .filter(|&o| {
            ee.u8_at(o + 2) == 2
                && ee.u32_at(o + 0x84) == PROP
                && (0x0010_0000..0x01ff_0000).contains(&ee.u32_at(o + 0x80))
                && ee.u8_at(o + 0x116) & 0x1c != 0
                && ee.u32_at(o + 0x7c) == 0
        })
        .collect();
    let mount = v3(&ee, ee.u32_at(c + TIRES[1]) + 0x80);
    let w = c + 0x50;
    let vt = ee.u32_at(w + 0x38);
    let spot = ee.scratch(0);

    // 2. Each prop in turn under the front right tire's sort ray.
    let (mut listed, mut met, mut asleep, mut woken) = (0, 0, 0, 0);
    for &prop in &props {
        let centre = v3(&ee, prop + 0x40);
        let reach = ee.f32_at(prop + 0x60);
        let obj = ee.u32_at(prop + 0x80);
        ee.mark();
        // Parked 30 ft aside with the original's store, put-back and wake (which gathers the list),
        // then put to sleep: the prop is in the list and not yet touched.
        let aside = [centre[0] - mount[0] + 30.0, centre[1] + 10.0, centre[2] - mount[2]];
        for (i, v) in [aside, [0.0, 0.0, 1.0], [0.0, 1.0, 0.0]].into_iter().enumerate() {
            for k in 0..3 {
                ee.set_f32(spot + 16 * i as u32 + 4 * k as u32, v[k]);
            }
            ee.set_f32(spot + 16 * i as u32 + 12, 1.0);
        }
        let (p, d, u) = (u64::from(spot), u64::from(spot + 16), u64::from(spot + 32));
        ee.call(ee.u32_at(vt + 0xe0), &[u64::from(w), p, d, u], &[], 50_000_000);
        ee.call(ee.u32_at(vt + 0xdc), &[u64::from(w)], &[], 50_000_000);
        ee.call(ee.u32_at(vt + 0x124), &[u64::from(w)], &[], 200_000_000);
        ee.set_u32(b, 0);
        let Some(entry) = list(&ee, search).into_iter().find(|e| e.0 == prop) else {
            eprintln!("{prop:#x} reach {reach:.2}: not gathered from 30 ft aside");
            ee.undo();
            continue;
        };
        listed += 1;
        // The distance a gather right over it measures.
        ee.set_f32(entry.2, 0.0);
        let before = ee.u8_at(prop + 0x116);
        let tires = TIRES.map(|o| ee.u32_at(c + o));
        let mut hit = None;
        'spots: for up in [1.0, 0.6, 0.3, 0.0, -0.3] {
            for side in [0.0, 1.0, -1.0] {
                // The machine matrix (+0x5c0), which places the sort's rays: level, over the prop.
                let at = [centre[0] - mount[0] + side, centre[1] + up * reach - 4.0, centre[2] - mount[2]];
                for r in 0..4u32 {
                    for k in 0..3u32 {
                        let v = if r == 3 { at[k as usize] } else if r == k { 1.0 } else { 0.0 };
                        ee.set_f32(c + 0x5c0 + 16 * r + 4 * k, v);
                    }
                }
                for t in tires {
                    ee.call(TIRE_CLEAR, &[u64::from(t)], &[], 50_000_000);
                }
                ee.call(SORT, &[u64::from(c)], &[], 200_000_000);
                hit = tires.iter().find(|&&t| ee.u32_at(t + 0xb8) == 1 && ee.u32_at(t + 0x1ac) == obj).copied();
                if hit.is_some() {
                    break 'spots;
                }
            }
        }
        let after = ee.u8_at(prop + 0x116);
        met += usize::from(hit.is_some());
        if before & 0x10 == 0 && hit.is_some() {
            asleep += 1;
            woken += usize::from(after & 0x10 != 0);
        }
        eprintln!(
            "{prop:#x} reach {reach:.2}: hit {} point {:?} flags {before:#x} -> {after:#x}",
            hit.is_some(),
            hit.map(|t| v3(&ee, t + 0x110)),
        );
        ee.undo();
    }
    eprintln!("{} props: listed {listed}, sort met {met}; of the met, asleep before {asleep}, woken by the sort {woken}", props.len());

    // 3. Does the sort's hit wake a sleeping prop? No park (it changes the props' flags): the prop
    //    written into the image's own list, still asleep.
    let (mut tried, mut met, mut woken) = (0, 0, 0);
    let first = ee.u32_at(search);
    for &prop in &props {
        if ee.u8_at(prop + 0x116) & 0x10 != 0 {
            continue;
        }
        let centre = v3(&ee, prop + 0x40);
        let reach = ee.f32_at(prop + 0x60);
        let obj = ee.u32_at(prop + 0x80);
        ee.mark();
        ee.set_u32(first, prop);
        ee.set_f32(first + 4, 0.0);
        let tires = TIRES.map(|o| ee.u32_at(c + o));
        'ups: for up in [1.0, 0.6, 0.3, 0.0, -0.3] {
            let at = [centre[0] - mount[0], centre[1] + up * reach - 4.0, centre[2] - mount[2]];
            for r in 0..4u32 {
                for k in 0..3u32 {
                    let v = if r == 3 { at[k as usize] } else if r == k { 1.0 } else { 0.0 };
                    ee.set_f32(c + 0x5c0 + 16 * r + 4 * k, v);
                }
            }
            for t in tires {
                ee.call(TIRE_CLEAR, &[u64::from(t)], &[], 50_000_000);
            }
            ee.call(SORT, &[u64::from(c)], &[], 200_000_000);
            if tires.iter().any(|&t| ee.u32_at(t + 0xb8) == 1 && ee.u32_at(t + 0x1ac) == obj) {
                met += 1;
                woken += usize::from(ee.u8_at(prop + 0x116) & 0x10 != 0);
                break 'ups;
            }
        }
        tried += 1;
        ee.undo();
    }
    eprintln!("sleeping props written into the truck's list: {tried}, sort met {met}, woken {woken}");
}

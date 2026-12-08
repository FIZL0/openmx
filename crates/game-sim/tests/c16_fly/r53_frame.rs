//! R76: the original's whole simulation step on R53's image, past the node update.
//!
//! The same sequence as `ragdoll_wrecks.rs`'s `whole_frame` (the engine tick's own order from the
//! device update to the second frame marker, the scene root's simulate slot in the middle), minus the
//! pads (R53's idle pads stay as the image has them). The clock is stepped on by the capture row's `dt`.
//! Render and sound time are not run, so the frame's `rand` draws there are missing.

use ps2_oracle::{Ee, addr};

/// `sceSifSetDma` and `sceSifDmaStat` (below 0: that transfer is done), and the data cache's
/// write-back over a range, which libpad's per-frame command send calls.
const SIF_SET_DMA: u32 = 0x003f_c3a0;
const SIF_DMA_STAT: u32 = 0x003f_c380;
const DCACHE_RANGE: u32 = 0x003f_c8d8;
/// The `lui $r, 0x1000` instructions in the frame that form Timer 0's register address.
const TIMER_READS: [u32; 2] = [0x0016_7dc0, 0x0013_21fc];
const TIMER_COUNT: u32 = 0;
const IOP_RPC_SEND_LEN: u32 = 344;

/// Run the hooked function itself from inside its hook, and come back as if nothing had been hooked.
pub fn through(ee: &mut Ee) {
    let (pc, ra, sp, steps, stack) = (ee.pc, ee.r(31), ee.r(29), ee.steps, ee.stack);
    let args: Vec<u64> = (4..12).map(|k| ee.r(k)).collect();
    ee.stack = (sp as u32 - 0x800) & !0xf;
    ee.call(pc, &args, &[], 2_000_000_000);
    ee.set(31, ra);
    ee.set(29, sp);
    (ee.steps, ee.stack, ee.pc) = (steps, stack, pc);
}

/// The frame whose counter the image holds, plus one: the original's whole step on `dt`. `f` is the
/// frame counter it ends on; `clock` the wall clock in ms, stepped on by `dt`.
pub fn whole_frame(ee: &mut Ee, f: u32, dt: f32, clock: &mut f64) {
    frame(ee, f, dt, clock, false);
}

/// [`whole_frame`] and then the render (the app's slot `0x38`, B112): its views' scene passes stamp
/// each drawn node with the frame's draw stamp, and next frame's particle emitters (`0x150540`) emit
/// only off a node stamped so (the stamp `$gp - 0x7f64` against the node's `+0xb4`). Without it the
/// emitters on P2's wreck bike emit nothing, and the frame draws fewer `rand` than the original's
/// (rows 351..=357, 381, 385 and 386). Call [`render_setup`] once first.
pub fn drawn_frame(ee: &mut Ee, f: u32, dt: f32, clock: &mut f64) {
    frame(ee, f, dt, clock, true);
}

/// The render's waits on the hardware, stubbed to return 0 (`tests/ai/draws.rs`'s, S328d).
const RENDER_WAITS: [&str; 3] = ["dma_channel_sync", "dma_vif1_drain", "vblank_wait"];

/// Make the render runnable in the interpreter, as `tests/ai/draws.rs`'s `render_setup`: the
/// hardware registers as storage (DMA over at once), the kernel's calls returning 0, and the
/// render's waits stubbed.
pub fn render_setup(ee: &mut Ee) {
    ee.io = Some(Default::default());
    for at in (0x0010_0000..0x0041_0000).step_by(4) {
        let (li, sys) = (ee.u32_at(at), ee.u32_at(at + 4));
        if li >> 16 == 0x2403 && sys == 0xc && !ee.hooks.contains_key(&at) {
            ee.hooks.insert(at, Box::new(|ee: &mut Ee| ee.set(2, 0)));
        }
    }
    for name in RENDER_WAITS {
        ee.hooks.insert(addr(name).unwrap(), Box::new(|ee: &mut Ee| ee.set(2, 0)));
    }
}

fn frame(ee: &mut Ee, f: u32, dt: f32, clock: &mut f64, render: bool) {
    let stubs = [addr("interrupts_off").unwrap(), addr("interrupts_on").unwrap(), SIF_SET_DMA, SIF_DMA_STAT, DCACHE_RANGE, addr("sceSifCheckStatRpc").unwrap()];
    ee.hooks.insert(stubs[0], Box::new(|ee: &mut Ee| ee.set(2, 1)));
    ee.hooks.insert(stubs[1], Box::new(|_: &mut Ee| {}));
    ee.hooks.insert(SIF_SET_DMA, Box::new(|ee: &mut Ee| ee.set(2, 1)));
    ee.hooks.insert(SIF_DMA_STAT, Box::new(|ee: &mut Ee| ee.set(2, u64::MAX)));
    ee.hooks.insert(DCACHE_RANGE, Box::new(|_: &mut Ee| {}));
    let (check, send) = (addr("sceSifCheckStatRpc").unwrap(), addr("iop_rpc_send").unwrap());
    let send_end = send + IOP_RPC_SEND_LEN;
    ee.hooks.insert(
        check,
        Box::new(move |ee: &mut Ee| {
            let ra = ee.r(31) as u32;
            if (send..send_end).contains(&ra) { ee.set(2, 0) } else { through(ee) }
        }),
    );
    for at in TIMER_READS {
        let word = ee.u32_at(at);
        assert!(word & 0xffe0_ffff == 0x3c00_1000 || word & 0xffe0_ffff == 0x3c00_0000, "{at:#x} is not a `lui $r, 0x1000`");
        ee.set_u32(at, word & 0xffff_0000);
    }
    *clock += f64::from(dt) * 1000.0;
    let wall = (*clock / 100.0).floor();
    ee.set_u32(addr("wall_ticks").unwrap(), wall as u32);
    ee.set_u32(TIMER_COUNT, ((*clock - wall * 100.0) * 576.0) as u32);
    let app = ee.u32_at(addr("app_pointer").unwrap());
    let virt = |ee: &Ee, obj: u32, table: u32, slot: u32| ee.u32_at(ee.u32_at(obj + table) + slot);
    let dev = ee.u32_at(app + 0x104);
    ee.call(virt(ee, dev, 0x65c, 0x10), &[u64::from(dev), 1], &[dt], 4_000_000_000);
    let marker = virt(ee, app, 0x3c4, 0x80);
    ee.call(marker, &[u64::from(app), 1], &[], 4_000_000_000);
    ee.set_u32(app + 0x32c, 2);
    ee.set_f32(app + 0x344, dt);
    ee.set_f32(app + 0x348, ps2_float::fpu::div(1.0, dt));
    ee.set_u32(app + 0x374, ee.u32_at(app + 0x374) + 1);
    assert_eq!(ee.u32_at(app + 0x374), f, "the image's frame counter is not the frame before {f}");
    let root = ee.u32_at(app + 0x378);
    ee.call(virt(ee, root, 0x8, 0x38), &[u64::from(root)], &[dt], 4_000_000_000);
    assert_ne!(ee.v0(), 0, "frame {f}: the simulation asked to stop");
    ee.set_u32(app + 0x32c, 0);
    ee.call(marker, &[u64::from(app), 2], &[], 4_000_000_000);
    if render {
        let at = virt(ee, app, 0x3c4, 0x38);
        assert_eq!(at, addr("app_render").unwrap(), "the application's render is not where it was");
        ee.call(at, &[u64::from(app)], &[], 4_000_000_000);
    }
    for at in stubs {
        ee.hooks.remove(&at);
    }
}

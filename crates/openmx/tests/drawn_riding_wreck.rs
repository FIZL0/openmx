//! B183 — an online seat's **drawn riding ragdoll** after a wreck: like the rider's own offline, the
//! put-back starts it on the wreck's bones, so its joints are damped by the wreck's bone inertia; a
//! wreck a re-run takes back leaves nothing. Needs the disc and skips without it, saying so.

#[path = "../src/net/riding.rs"]
mod riding;
#[path = "../../game-sim/tests/wreck_put_back/setup.rs"]
mod setup;

use game_sim::rider::Rider;
use riding::DrawnRiding;
use setup::{DT, Setup, holds, setup};

/// The session's rider as shown at `tick`: a copy, as the shell's seat is.
fn show(s: &mut Setup, drawn: &mut DrawnRiding, tick: u64, r: &Rider) -> Rider {
    let mut shown = r.clone();
    drawn.show(0, tick, &mut shown, None, DT, &mut s.world);
    drawn.hold(0, Some(holds()));
    shown
}

#[test]
fn an_online_seats_put_back_keeps_the_wrecks_bone_inertia() {
    let Some(mut s) = setup() else { return };
    let mut drawn = DrawnRiding::default();
    // The session's riders get no grips, and run no riding ragdoll of their own.
    let mut r = s.rider(None);
    let mut tick = 0;
    for _ in 0..4 {
        s.frame(&mut r, false);
        tick += 1;
        let shown = show(&mut s, &mut drawn, tick, &r);
        assert!(shown.riding.as_deref().is_none_or(|b| !s.from_the_wreck(b)), "tick {tick}: no wreck yet");
    }
    let before = r.clone();
    let mut thrown = 0;
    loop {
        // The test bike's file has no wreck limits, so it would wreck again on the put-back's tick.
        r.sense.wrecks_enabled = thrown <= 10;
        let out = s.frame(&mut r, thrown > 10);
        thrown += u32::from(r.ragdoll.is_some());
        tick += 1;
        let shown = show(&mut s, &mut drawn, tick, &r);
        assert!(r.ragdoll.is_none() || shown.riding.is_none(), "tick {tick}: no riding ragdoll while down");
        if out.respawned {
            break;
        }
        assert!(thrown < 200, "never put back");
    }
    for _ in 0..10 {
        s.frame(&mut r, false);
        tick += 1;
        let shown = show(&mut s, &mut drawn, tick, &r);
        let body = shown.riding.as_deref().expect("riding again");
        assert!(s.from_the_wreck(body), "tick {tick}: the put-back started a fresh riding ragdoll");
        assert!(r.riding.is_none(), "the session's rider has none");
    }
    // A wreck shown and then taken back by a re-run: the rider was never put back, though the ghost of
    // an earlier put-back may still be on.
    for ghost in [false, true] {
        let mut drawn = DrawnRiding::default();
        let mut before = before.clone();
        if ghost {
            before.ghost.start();
        }
        let mut wrecked = before.clone();
        wrecked.sense.wrecks_enabled = true;
        while wrecked.ragdoll.is_none() {
            s.frame(&mut wrecked, false);
        }
        s.frame(&mut before, false);
        assert_eq!(before.ghost.on, ghost);
        show(&mut s, &mut drawn, 1, &wrecked);
        for tick in 2..5 {
            s.frame(&mut before, false);
            let shown = show(&mut s, &mut drawn, tick, &before);
            let fresh = shown.riding.as_deref().is_none_or(|b| !s.from_the_wreck(b));
            assert!(fresh, "ghost {ghost}: a wreck that never was leaves no bones");
        }
    }
}

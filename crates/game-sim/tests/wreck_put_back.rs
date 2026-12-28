//! B183 — **the riding body a wreck's put-back leaves the rider on.** The original keeps one body
//! through a wreck, so the riding entry after it sets the joints' damping from the wreck's bone
//! inertia (R107, `riding_spring.rs` holds the captures). Here the game's own rider wrecks and is put
//! back, headless. Needs the disc and skips without it, saying so.

#[path = "wreck_put_back/setup.rs"]
mod setup;

use game_sim::rider::Rider;
use setup::{Setup, holds, setup};

/// What puts the wrecked rider back.
#[derive(Clone, Copy, Debug, PartialEq)]
enum By {
    /// The L1+R1 chord.
    Chord,
    /// The wreck's own clock.
    Clock,
    /// The wreck page, which the clock raises for a rider with a screen.
    Page,
    /// The race's off-track reset, between two ticks (P403).
    OffTrack,
}

/// `r` ridden three ticks, wrecked, and put back, up to and with the put-back.
fn wreck_and_put_back(s: &mut Setup, r: &mut Rider, by: By) {
    let owner = r.sense.owner.as_mut().expect("an owner");
    owner.screen = by == By::Page;
    for _ in 0..3 {
        s.frame(r, false);
    }
    assert!(!s.from_the_wreck(r.riding.as_deref().expect("riding")), "a body that never wrecked has the riding inertia");
    let mut thrown = 0;
    let mut paged = false;
    for _ in 0..2000 {
        if by == By::OffTrack && thrown > 10 {
            assert!(r.put_back_on(r.ride.back), "the off-track reset puts the rider back");
            r.sense.wrecks_enabled = false;
            return;
        }
        // The test bike's file has no wreck limits, so it would wreck again on the put-back's tick.
        r.sense.wrecks_enabled = thrown <= 10;
        let out = s.frame(r, by == By::Chord && thrown > 10);
        paged |= r.page != Default::default();
        thrown += u32::from(r.ragdoll.is_some());
        if out.respawned {
            assert!(thrown > 0, "{by:?}: put back with no wreck ridden");
            assert_eq!(paged, by == By::Page, "{by:?}: the wreck page");
            return;
        }
    }
    panic!("{by:?}: never put back");
}

/// However the rider is put back, and on both put-backs: the original's and the shell's that cuts
/// (P270).
#[test]
fn a_wrecks_put_back_keeps_the_wrecks_bone_inertia() {
    let Some(mut s) = setup() else { return };
    for (by, cut) in [By::Chord, By::Clock, By::Page, By::OffTrack].into_iter().flat_map(|by| [(by, false), (by, true)]) {
        let mut r = s.rider(Some(holds()));
        r.cut_put_back = cut;
        wreck_and_put_back(&mut s, &mut r, by);
        for tick in 1..=30 {
            s.frame(&mut r, false);
            let riding = r.riding.as_deref().expect("riding again");
            assert!(s.from_the_wreck(riding), "{by:?}, cut {cut}, tick {tick}: the put-back started a fresh riding body");
            let off = riding.main().sub(r.ride.position());
            assert!((0..3).all(|l| off[l].abs() < 6.0), "{by:?}, cut {cut}, tick {tick}: the body is {off:?} off the bike");
        }
        // Put back again with no wreck since: a fresh body, as before.
        let out = s.frame(&mut r, true);
        assert!(out.respawned, "{by:?}, cut {cut}: the chord puts a riding rider back");
        s.frame(&mut r, false);
        assert!(!s.from_the_wreck(r.riding.as_deref().expect("riding")), "{by:?}, cut {cut}: no wreck came before this put-back");
    }
}

/// The chord pressed while the wreck page fades puts the bike back, and the page puts it back again
/// (S84), a tick later: the original's body is still held then, on the wreck's bones.
#[test]
fn a_chord_and_then_the_page_keep_the_wrecks_bone_inertia() {
    let Some(mut s) = setup() else { return };
    for cut in [false, true] {
        let mut r = s.rider(Some(holds()));
        r.cut_put_back = cut;
        r.sense.owner.as_mut().expect("an owner").screen = true;
        r.sense.wrecks_enabled = true;
        // The tick before the page puts the rider back, found on a copy.
        let mut last = r.clone();
        for _ in 0..2000 {
            let mut next = r.clone();
            next.sense.wrecks_enabled = r.ragdoll.is_none();
            if s.frame(&mut next, false).respawned {
                break;
            }
            last = std::mem::replace(&mut r, next);
        }
        assert!(last.ragdoll.is_some() && last.page != Default::default(), "cut {cut}: the page is up");
        last.sense.wrecks_enabled = false;
        assert!(s.frame(&mut last, true).respawned, "cut {cut}: the chord");
        assert!(last.ragdoll.is_none());
        assert!(s.frame(&mut last, false).respawned, "cut {cut}: the page, after the chord");
        s.frame(&mut last, false);
        assert!(s.from_the_wreck(last.riding.as_deref().expect("riding")), "cut {cut}: the second put-back started a fresh body");
    }
}

/// The body is ride state: a snapshot taken on the put-back's tick rides on bit for bit, which a
/// replay's seek and an online resync need. A rider with no grips still has no riding body.
#[test]
fn the_put_backs_body_is_ride_state() {
    let Some(mut s) = setup() else { return };
    for (by, cut) in [(By::Chord, false), (By::Chord, true), (By::Clock, true), (By::OffTrack, false)] {
        let mut sim = game_sim::Sim::ride(
            0x183,
            std::sync::Arc::new(game_sim::rider::Tables::build()),
            s.phy.clone(),
            game_sim::stock::SPAWN,
            game_sim::stock::FACING,
            game_sim::trick::Set::default(),
        );
        sim.rider = s.rider(Some(holds()));
        sim.rider.cut_put_back = cut;
        let mut back = sim.clone();
        wreck_and_put_back(&mut s, &mut sim.rider, by);
        game_sim::snapshot::decode(&mut back, &game_sim::snapshot::encode(&sim)).expect("the state decodes");
        assert_eq!(back.rider.riding, sim.rider.riding, "{by:?}, cut {cut}: the body round-trips");
        for tick in 1..=10 {
            let idle = game_sim::ride::Controls::default();
            sim.step(setup::DT, &idle, &mut s.world);
            back.step(setup::DT, &idle, &mut s.world);
            assert_eq!(back.rider.riding, sim.rider.riding, "{by:?}, cut {cut}, tick {tick}: the two rides' bodies part");
            assert_eq!(back.hash(), sim.hash(), "{by:?}, cut {cut}, tick {tick}: the two rides part");
        }
        assert!(s.from_the_wreck(back.rider.riding.as_deref().expect("riding")), "{by:?}, cut {cut}: the wreck's inertia");
    }
    let mut bare = s.rider(None);
    bare.cut_put_back = true;
    for k in 0..100 {
        bare.sense.wrecks_enabled = k <= 20;
        let out = s.frame(&mut bare, k > 20);
        assert!(bare.riding.is_none(), "a rider with no grips has no riding body");
        if out.respawned && k > 20 {
            return;
        }
    }
    panic!("the bare rider was never put back");
}

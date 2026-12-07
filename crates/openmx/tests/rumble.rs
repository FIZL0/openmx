//! P183 — a wreck rumbles the rider's pad, as the original's does.
//!
//! The player's wreck entry asks a human's pad device for its big motor at 200 of 255 for a second
//! (`(1.0, pad, 0, 200)`), unless the options' vibration is off; the biplane's crash asks the same.
//! The shell's half is [`pad::WreckRumble`], which says which frames ask, and [`pad::Pads::rumble`],
//! which asks the device (its own unit tests: the seat's pad and no other, and a uinput motor turned
//! by hand). This is the ride between them: a real `game_sim` wreck, and the asks it makes.

use game_sim::phy::{self, Phy};
use game_sim::ride::Controls;
use game_sim::rider::{Rider, Tables};
use game_sim::stock;
use game_sim::trick::Set;
use ps2_float::{F, Vf};

// The shell's pad, compiled in as `tests/ride.rs` takes it: the crate is a binary.
#[allow(unused)]
#[path = "../src/clock.rs"]
mod clock;
#[allow(unused)]
#[path = "../src/files.rs"]
mod files;
#[allow(dead_code)]
#[path = "../src/window.rs"]
mod window;
#[allow(dead_code)]
#[path = "../src/pad.rs"]
mod pad;

use pad::{Rumble, WreckRumble};

/// `tests/audio.rs`' wreck fixture (P180): `game-sim`'s ridden test bike, a vertical limit low enough
/// that a drop onto flat ground wrecks, a wreck body and the rider's half. Plausible numbers, not the
/// disc's.
const WRECK_BIKE: &str = include_str!("../../game-sim/tests/freeride-bike.phy.txt");
const DROP_LIMITS: &str = "
[Wrecks]
MaxWreckTime = 2
CannonballWreckTime = 5
FrontWreckSpeedLimit = 400
BackWreckSpeedLimit = 400
SideWreckSpeedLimit = 400
RacingDownWreckSpeedLimit = 400
FreestyleDownWreckSpeedLimit = 5
GroundPitchDownWreckAngle = 85
GroundPitchUpWreckAngle = 85
AirbornePitchDownWreckAngle = 175
AirbornePitchUpWreckAngle = 175
AirborneRollWreckAngle = 175
NoHanderWreckSpeedLimit = 400
NoHanderMaxRollAngle = 45
JoustWreckHeight = 2
CrossupWreck = 1
CrossupWreckTime = 0.3
";
const DROP_PART: &str = "
[PhysicsPart1]
Type = RigidBody
Name = wreck_physics
Weight = 250.0
CollisionWeight = 0.0001
GravityScale = 1.0
InertiaScale = 1.0, 1.0, 1.0
SpringStiffness = 5.0
SpringDamping = 0.4
MaxPenetration = 0.5
CofG = 0.0, 1.5, 0.0
SpringMomentScale = 1.0, 1.0, 1.0
FrictionMomentScale = 1.0, 1.0, 1.0
FrictionZone1 = 0.5
Radius = 1.0
AccelerationThreshold = 0.01
AngularAccelerationThreshold = 0.01
";
const DROP_RIDER: &str = "
[Wrecks]
HitBottomForceTime = 0.1
HitBottomHandHoldTime = 0.3
HitBottomForce = 0.0, 800.0, 0.0
GroundAngularRateDamping = 1.0
RiderFlailHeight = 3.0
RiderRollTime = 0.75
RiderRollSpeed = 0.0
";

/// **A wreck ride's asks**: the bike dropped 30 ft onto flat ground with nobody on the pad, wrecked
/// by the landing, down and put back by the clock — 400 ticks at 30 Hz, each one's wreck entry handed
/// to the seat's [`WreckRumble`] as the shell's ride loop hands it, the asks going to a pad. Returns
/// the pad's asks and the ticks the wreck entry ran on.
fn ride_a_wreck(vibration: bool) -> (Vec<Rumble>, Vec<usize>) {
    let tables = Tables::build();
    let p = Phy::read_bytes(format!("{WRECK_BIKE}{DROP_LIMITS}").as_bytes(), &tables.ride.curve);
    let mut r = Rider::new(&p, stock::MOUNTS, Vf::new(0.0, 30.0, 0.0, 1.0), Vf::new(0.0, 0.0, 1.0, 0.0), Set::default());
    let part = phy::Part::read_bytes(DROP_PART.as_bytes(), "PhysicsPart1");
    r.carries_wreck(part, phy::Wrecks::read_bytes(DROP_RIDER.as_bytes()), part.inertia(Vf::new(2.5, 4.0, 7.0, 1.0)));
    let mut world = game_sim::world::Flat { y: F::ZERO, normal: Vf::new(0.0, 1.0, 0.0, 0.0) };
    let mut pads = pad::Pads::unplugged(pad::Wiring::default());
    let mut asks = WreckRumble::default();
    let mut entries = Vec::new();
    for tick in 0..400 {
        let f = r.frame(&p, &tables, &Controls::default(), F(0.03333), &mut world);
        if f.wreck.is_some() {
            entries.push(tick);
        }
        if let Some(ask) = asks.frame(f.wreck.is_some(), false, vibration) {
            pads.rumble(ask);
        }
    }
    (pads.rumbles().to_vec(), entries)
}

/// **A wreck asks the seat's pad for one rumble, the original's** (P183): one wreck entry in the
/// ride, and one ask — the big motor at 200 of 255 for a second, 1000 ms at 51400 of the kernel's
/// 65535 — and none with Vibration off.
#[test]
fn a_wreck_rumbles_the_pad_once_and_not_with_vibration_off() {
    let (asked, entries) = ride_a_wreck(true);
    assert_eq!(entries.len(), 1, "the drop wrecks once: {entries:?}");
    assert_eq!(asked, [Rumble::WRECK]);
    assert_eq!((asked[0].millis(), asked[0].magnitude()), (1000, 51400));
    let (asked, entries) = ride_a_wreck(false);
    assert_eq!(entries.len(), 1);
    assert_eq!(asked, []);
}

/// **The plane's crash rumbles once, as it goes up** (P183): the biplane's wreck wrapper asks on the
/// crash, not on every tick the crash word stands; a second crash after a put-back asks again; and
/// Vibration off holds it as it holds the bike's.
#[test]
fn a_plane_crash_rumbles_on_its_first_tick_only() {
    let mut asks = WreckRumble::default();
    let crashed = [false, true, true, true, false, false, true, true];
    let got: Vec<bool> = crashed.iter().map(|&c| asks.frame(false, c, true).is_some()).collect();
    assert_eq!(got, [false, true, false, false, false, false, true, false]);
    let mut asks = WreckRumble::default();
    assert!(crashed.iter().all(|&c| asks.frame(false, c, false).is_none()));
    // and the bike's entry on a frame the plane is down asks once, not twice
    let mut asks = WreckRumble::default();
    assert_eq!(asks.frame(true, true, true), Some(Rumble::WRECK));
}

/// **An MX vs. ATV plane rumbles on every wreck entry** (MD112): its count of entries going up asks,
/// a crashed plane thrown back from the edge (a second entry, the crash word still up) asks again,
/// the first frame a count is seen asks nothing, and Vibration off holds it.
#[test]
fn an_mxvatv_plane_rumbles_on_every_wreck_entry() {
    let mut asks = WreckRumble::default();
    let frames = [(false, 3), (true, 4), (true, 4), (true, 5), (false, 5), (true, 6)];
    let got: Vec<bool> = frames.iter().map(|&(c, n)| asks.frame_posted(false, c, Some(n), true).is_some()).collect();
    assert_eq!(got, [false, true, false, true, false, true]);
    let mut asks = WreckRumble::default();
    assert!(frames.iter().all(|&(c, n)| asks.frame_posted(false, c, Some(n), false).is_none()));
    // no such plane: the crash word's rule
    let mut asks = WreckRumble::default();
    assert_eq!(asks.frame_posted(false, true, None, true), Some(Rumble::WRECK));
}

/// **A held wreck asks once** (B83): the bike's wreck entry said on several frames in a row (a
/// frame whose pass did not run keeps the last one's words) is one entry and one rumble, with or
/// without an MX vs. ATV plane's count beside it; a new entry after it asks again.
#[test]
fn a_held_wreck_asks_once_not_every_frame() {
    let held = [false, true, true, true, true, false, true];
    let mut asks = WreckRumble::default();
    let got: Vec<bool> = held.iter().map(|&w| asks.frame(w, false, true).is_some()).collect();
    assert_eq!(got, [false, true, false, false, false, false, true]);
    let mut asks = WreckRumble::default();
    let got: Vec<bool> = held.iter().map(|&w| asks.frame_posted(w, false, Some(2), true).is_some()).collect();
    assert_eq!(got, [false, true, false, false, false, false, true]);
}

/// **A wreck's rumble is stopped once its second is up** (B83): a uinput pad, whose driver (as a
/// userspace or Bluetooth one may) does not time the effect's replay length, is told to play the
/// wreck's rumble and, at the first read of the pad past its second, to stop; not at a read before.
/// Before B83 the stop came only when the pad was let go. Needs `/dev/uinput` writable and the new
/// node's event device readable: without them it says so and passes.
#[cfg(target_os = "linux")]
#[test]
fn a_wreck_rumble_stops_on_a_uinput_pad() {
    use evdev::uinput::VirtualDevice;
    use evdev::{AbsInfo, AbsoluteAxisCode, AttributeSet, EventSummary, FFEffectCode, KeyCode, UInputCode, UinputAbsSetup};
    use std::time::{Duration, Instant};
    let mut ff = AttributeSet::<FFEffectCode>::new();
    ff.insert(FFEffectCode::FF_RUMBLE);
    let mut keys = AttributeSet::<KeyCode>::new();
    keys.insert(KeyCode::BTN_SOUTH);
    keys.insert(KeyCode::BTN_EAST);
    // a stick as well, or udev does not call it a joystick and the node is root's alone
    let stick = |code| UinputAbsSetup::new(code, AbsInfo::new(0, -32768, 32767, 0, 0, 0));
    let Ok(builder) = VirtualDevice::builder() else {
        eprintln!("skipped: /dev/uinput is not writable here");
        return;
    };
    let mut pad = builder
        .name("openmx rumble stop test")
        .with_keys(&keys)
        .unwrap()
        .with_absolute_axis(&stick(AbsoluteAxisCode::ABS_X))
        .unwrap()
        .with_absolute_axis(&stick(AbsoluteAxisCode::ABS_Y))
        .unwrap()
        .with_ff(&ff)
        .unwrap()
        .with_ff_effects_max(4)
        .build()
        .unwrap();
    let node = pad.enumerate_dev_nodes_blocking().unwrap().flatten().next().expect("an event node");
    let name = node.file_name().unwrap().to_str().unwrap().to_string();
    // the js node's sysfs entry, as the shell finds the event node beside it
    let sys = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("rumble-stop-{}", std::process::id()));
    std::fs::create_dir_all(sys.join("js9").join("device").join(&name)).unwrap();
    // The shell's side: the wreck's ask at 0 s on its clock, a read at 0.5 s, a read at 1 s, and
    // the pad let go a while after (its erase ends the watch below).
    // udev makes the node and its permissions a moment after the device: five seconds' tries.
    let shell = std::thread::spawn(move || {
        let mut pads = (0..100).find_map(|_| {
            pad::Pads::motor_only(node.parent().unwrap(), &sys, "js9").or_else(|| {
                std::thread::sleep(Duration::from_millis(50));
                None
            })
        })?;
        let none = |_: u8| false;
        // each step's time since the ask, as the pad's events are timed from its play
        pads.at(0);
        pads.rumble(Rumble::WRECK);
        let asked = Instant::now();
        std::thread::sleep(Duration::from_millis(300));
        pads.at(500_000);
        pads.report(&none);
        let early_rumbling = pads.rumbling();
        let early = asked.elapsed();
        std::thread::sleep(Duration::from_millis(300));
        pads.at(1_000_000);
        pads.report(&none);
        let late_rumbling = pads.rumbling();
        std::thread::sleep(Duration::from_millis(500));
        let let_go = asked.elapsed();
        drop(pads);
        Some((early_rumbling, late_rumbling, early, let_go))
    });
    // The pad's side, on a thread of its own: its read blocks until the shell writes, and a shell
    // that found no motor never does (the thread is left blocked, and the test passes as skipped).
    let (seen, plays_rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut plays = Vec::new();
        'watch: loop {
            for e in pad.fetch_events().unwrap().collect::<Vec<_>>() {
                match e.destructure() {
                    EventSummary::UInput(ev, UInputCode::UI_FF_UPLOAD, ..) => {
                        let mut up = pad.process_ff_upload(ev).unwrap();
                        up.set_retval(0);
                    }
                    EventSummary::UInput(ev, UInputCode::UI_FF_ERASE, ..) => {
                        pad.process_ff_erase(ev).unwrap();
                        break 'watch;
                    }
                    EventSummary::ForceFeedback(_, _, value) => plays.push((value, e.timestamp())),
                    _ => {}
                }
            }
        }
        let _ = seen.send(plays);
    });
    let Some((early_rumbling, late_rumbling, early, let_go)) = shell.join().unwrap() else {
        eprintln!("skipped: the uinput pad's event node did not open for reading");
        return;
    };
    let plays = plays_rx.recv_timeout(Duration::from_secs(30)).expect("the pad let go is erased");
    let values: Vec<i32> = plays.iter().map(|p| p.0).collect();
    // the pad let go stops it again (the kernel's erase), at the end
    assert_eq!(values[..2], [1, 0], "played, then stopped: {values:?}");
    // the stop's time after the play, on the kernel's own clock for both
    let stopped = plays[1].1.duration_since(plays[0].1).unwrap();
    assert!(stopped > early, "the stop came after the read at 0.5 s: {stopped:?} vs {early:?}");
    assert!(stopped < let_go, "the stop came at the read at 1 s, not as the pad was let go: {stopped:?} vs {let_go:?}");
    assert_eq!((early_rumbling, late_rumbling), (true, false));
}

/// B83a: a ride that ends with a wreck's rumble playing stops it (the shell's
/// [`pad::Seats::stop_rumbles`] at the ride loop's end), so no pad rumbles on into the menus or
/// the next load. A uinput pad with a js node, opened by the seats as `--pad` opens one and seated
/// as 1P by `--pads 0`: asked for the wreck's rumble, then the ride's end, then let go a while
/// after. Its stop is the ride's end, not the pad let go, and not a read past the rumble's second
/// (the seats are not read again after the ask). Without `/dev/uinput`, or the js and event nodes
/// readable, it says so and passes.
#[cfg(target_os = "linux")]
#[test]
fn a_ride_ending_with_a_rumble_stops_it_on_a_uinput_pad() {
    use evdev::uinput::VirtualDevice;
    use evdev::{AbsInfo, AbsoluteAxisCode, AttributeSet, EventSummary, FFEffectCode, KeyCode, UInputCode, UinputAbsSetup};
    use std::time::{Duration, Instant};
    let mut ff = AttributeSet::<FFEffectCode>::new();
    ff.insert(FFEffectCode::FF_RUMBLE);
    let mut keys = AttributeSet::<KeyCode>::new();
    keys.insert(KeyCode::BTN_SOUTH);
    keys.insert(KeyCode::BTN_EAST);
    let stick = |code| UinputAbsSetup::new(code, AbsInfo::new(0, -32768, 32767, 0, 0, 0));
    let Ok(builder) = VirtualDevice::builder() else {
        eprintln!("skipped: /dev/uinput is not writable here");
        return;
    };
    let mut pad = builder
        .name("openmx ride end rumble test")
        .with_keys(&keys)
        .unwrap()
        .with_absolute_axis(&stick(AbsoluteAxisCode::ABS_X))
        .unwrap()
        .with_absolute_axis(&stick(AbsoluteAxisCode::ABS_Y))
        .unwrap()
        .with_ff(&ff)
        .unwrap()
        .with_ff_effects_max(4)
        .build()
        .unwrap();
    // joydev's js node beside the event node, as the seats read a pad
    let syspath = pad.get_syspath().unwrap();
    let js = (0..100).find_map(|_| {
        let found = std::fs::read_dir(&syspath)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|e| e.file_name().into_string().ok())
            .find(|n| n.strip_prefix("js").is_some_and(|k| !k.is_empty() && k.bytes().all(|b| b.is_ascii_digit())));
        if found.is_none() {
            std::thread::sleep(Duration::from_millis(50));
        }
        found
    });
    let Some(js) = js else {
        eprintln!("skipped: the uinput pad has no js node (joydev not loaded)");
        return;
    };
    let path = format!("/dev/input/{js}");
    let event = pad.enumerate_dev_nodes_blocking().unwrap().flatten().find(|n| {
        n.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with("event"))
    });
    let Some(event) = event else {
        eprintln!("skipped: the uinput pad has no event node");
        return;
    };
    // udev gives the nodes their permissions a moment after the device: five seconds' tries for
    // the js node to read and the event node to write, as the seats open them
    let open = (0..100).any(|_| {
        let ok = std::fs::File::open(&path).is_ok() && std::fs::OpenOptions::new().read(true).write(true).open(&event).is_ok();
        if !ok {
            std::thread::sleep(Duration::from_millis(50));
        }
        ok
    });
    if !open {
        eprintln!("skipped: the uinput pad's js or event node did not open");
        return;
    }
    // The shell's side: the seats open the pad and seat it as 1P, the wreck's ask, the ride's end
    // a moment later, and the pad let go well after that.
    let shell = std::thread::spawn(move || {
        let mut seats =
            pad::Seats::open(Some(&path), Some(pad::Seat::parse_list("0").unwrap()), pad::Wiring::default(), pad::Bindings::default());
        seats.frame(&|_| false);
        assert!(seats.rumble(0, Rumble::WRECK), "1P's pad is asked for the rumble");
        let asked = Instant::now();
        std::thread::sleep(Duration::from_millis(100));
        seats.stop_rumbles();
        std::thread::sleep(Duration::from_millis(1500));
        let let_go = asked.elapsed();
        drop(seats);
        let_go
    });
    // The pad's side: its read blocks until the shell writes; the erase as it is let go ends it.
    let (seen, plays_rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut plays = Vec::new();
        'watch: loop {
            for e in pad.fetch_events().unwrap().collect::<Vec<_>>() {
                match e.destructure() {
                    EventSummary::UInput(ev, UInputCode::UI_FF_UPLOAD, ..) => {
                        let mut up = pad.process_ff_upload(ev).unwrap();
                        up.set_retval(0);
                    }
                    EventSummary::UInput(ev, UInputCode::UI_FF_ERASE, ..) => {
                        pad.process_ff_erase(ev).unwrap();
                        break 'watch;
                    }
                    EventSummary::ForceFeedback(_, _, value) => plays.push((value, e.timestamp())),
                    _ => {}
                }
            }
        }
        let _ = seen.send(plays);
    });
    let let_go = shell.join().unwrap();
    let plays = plays_rx.recv_timeout(Duration::from_secs(30)).expect("the pad let go is erased");
    let values: Vec<i32> = plays.iter().map(|p| p.0).collect();
    assert_eq!(values[..2], [1, 0], "played, then stopped: {values:?}");
    // the stop's time after the play, on the kernel's own clock for both
    let stopped = plays[1].1.duration_since(plays[0].1).unwrap();
    // the ride's end comes 1.5 s before the let-go, the play before `asked` and the drop's stop after
    // `let_go`: a second's margin tells the two stops apart however late the threads run
    assert!(
        stopped + Duration::from_secs(1) < let_go,
        "the stop came at the ride's end, not as the pad was let go: {stopped:?} vs {let_go:?}"
    );
}

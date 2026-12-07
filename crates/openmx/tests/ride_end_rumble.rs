//! T27 — the ride loop's end stops a pad's rumble (B83a), on the shell itself.
//!
//! `tests/rumble.rs` holds B83a at the seats' level: the seats asked for a rumble, then told to stop.
//! This rides the shell headless on a uinput pad named with `--pad`, a tape wrecking the bike near
//! the ride's end so the wreck's rumble is still playing when `--frames` ends the ride, and watches
//! the pad: the stop has to come at the ride's end, not only as the pad is let go when the shell
//! leaves.

/// The tape: 30 Hz ticks, Cross (the gas) held throughout, and from tick 61 Triangle with the left
/// stick up (the No Hander, `tests/auto_photos.rs`' trick) held to the end, so the bike comes down
/// off free06's first jump with the rider's hands off the bars.
#[cfg(target_os = "linux")]
fn tape(n: usize) -> String {
    let mut out = format!("# game-sim pad tape: {n} frames\nformat 1\ntape thq1 on free06 / 125sx\n");
    for t in 0..n {
        let mut b = [0u8; 32];
        b[..8].copy_from_slice(&[0x00, 0x79, 0xff, 0xbf, 0x7f, 0x7f, 0x7f, 0x7f]);
        b[14] = 0xff;
        if t > 60 {
            b[3] &= 0xef;
            b[12] = 0xff;
            b[7] = 0x00;
        }
        let hex: String = b.iter().map(|x| format!("{x:02x}")).collect();
        out += &format!("frame 0x3d08850a 0x{hex} -\n");
    }
    out
}

#[cfg(target_os = "linux")]
#[test]
fn a_ride_ending_in_a_wreck_stops_the_pads_rumble() {
    use evdev::uinput::VirtualDevice;
    use evdev::{AbsInfo, AbsoluteAxisCode, AttributeSet, EventSummary, FFEffectCode, KeyCode, UInputCode, UinputAbsSetup};
    use std::path::Path;
    use std::process::{Command, Stdio};
    use std::time::Duration;
    if let Err(e) = game_render::disc::Disc::open_configured() {
        eprintln!("skipped: {e}");
        return;
    }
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
        .name("openmx ride loop end rumble test")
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
    let js = format!("/dev/input/{js}");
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
        let ok = std::fs::File::open(&js).is_ok() && std::fs::OpenOptions::new().read(true).write(true).open(&event).is_ok();
        if !ok {
            std::thread::sleep(Duration::from_millis(50));
        }
        ok
    });
    if !open {
        eprintln!("skipped: the uinput pad's js or event node did not open");
        return;
    }

    // The pad's side: every play and stop with the kernel's time on it, until the shell lets the
    // pad go (the erase of its effect, which the kernel holds the shell's close on until answered).
    // uinput stamps what it hands its device on the monotonic clock (`ktime_get_ts64`), which
    // `evdev` hands back as a `SystemTime` from the epoch: the time since the epoch is that clock.
    let mono = |e: &evdev::InputEvent| e.timestamp().duration_since(std::time::UNIX_EPOCH).unwrap();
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
                        let at = mono(&e);
                        pad.process_ff_erase(ev).unwrap();
                        let _ = seen.send((plays, at));
                        break 'watch;
                    }
                    EventSummary::ForceFeedback(_, _, value) => plays.push((value, mono(&e))),
                    _ => {}
                }
            }
        }
    });

    // The shell's side: free06 in a folder of its own, ridden headless on the tape with the pad as 1P.
    let iso = game_render::disc::Disc::configured_path().expect("an opened disc has a path");
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("t27-ride-end-rumble");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("kit.toml"), "[game]\niso = \"disc.iso\"\n").unwrap();
    std::os::unix::fs::symlink(&iso, dir.join("disc.iso")).unwrap();
    std::fs::write(dir.join("wreck.tape"), tape(FRAMES)).unwrap();
    let frames = FRAMES.to_string();
    let mut child = Command::new(env!("CARGO_BIN_EXE_openmx"))
        .current_dir(&dir)
        .args(["--headless", "--steady-clock", "--sim-thread", "off", "--no-sound", "--size", "320x224"])
        .args(["--track", "free06", "--play", "wreck.tape", "--frames", &frames])
        .args(["--pad", &js, "--pads", "0"])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .spawn()
        .expect("the shell runs");
    // Its lines as they come (the shell's stdout is written a line at a time), and the monotonic
    // clock as the ride's `ride hash` line, printed after the ride loop has ended, is read.
    let mut said = String::new();
    let mut ride_over = None;
    for line in std::io::BufRead::lines(std::io::BufReader::new(child.stdout.take().unwrap())) {
        let line = line.unwrap();
        if ride_over.is_none() && line.starts_with("ride hash") {
            ride_over = Some(monotonic_now());
        }
        said += &line;
        said.push('\n');
    }
    let status = child.wait().unwrap();
    assert!(status.success(), "the shell failed:\n{said}");
    assert!(said.contains("wreck: reason"), "the tape did not wreck the bike:\n{said}");
    let ride_over = ride_over.unwrap_or_else(|| panic!("no ride hash line:\n{said}"));
    let (plays, erased) = plays_rx
        .recv_timeout(Duration::from_secs(10))
        .unwrap_or_else(|_| panic!("the pad was never rumbled and let go (was it seated as 1P?):\n{said}"));
    let values: Vec<i32> = plays.iter().map(|p| p.0).collect();
    assert_eq!(values.first(), Some(&1), "the wreck rumbled the pad first: {values:?}");
    let stop = plays.iter().position(|p| p.0 == 0).unwrap_or_else(|| panic!("the rumble was never stopped: {values:?}"));
    assert!(values[..stop].iter().all(|&v| v == 1), "one ask before the stop: {values:?}");
    // The tape reads no seats, so nothing stops the rumble when its second is up (B83's stop on a
    // pad read): the first stop is the ride's end or the pad let go. At the ride's end it is
    // written before the `ride hash` line is, so on one clock it is before that line was read
    // however late this thread reads it. Let go, it comes in the teardown after the line (some
    // 30 ms on), so only a read of the line lagging past that could miss it.
    let (stopped, played) = (plays[stop].1, plays[0].1);
    assert!(
        stopped < ride_over,
        "the rumble was stopped only as the pad was let go, not at the ride's end: stop {:?} after the play, \
         the ride's last line read {:?} after it, the pad let go {:?} after it",
        stopped - played,
        ride_over.saturating_sub(played),
        erased.saturating_sub(played),
    );
}

/// The monotonic clock now, which uinput stamps its events on.
#[cfg(target_os = "linux")]
fn monotonic_now() -> std::time::Duration {
    let mut ts = libc::timespec { tv_sec: 0, tv_nsec: 0 };
    // SAFETY: `ts` is a valid timespec for clock_gettime to fill.
    assert_eq!(unsafe { libc::clock_gettime(libc::CLOCK_MONOTONIC, &mut ts) }, 0);
    std::time::Duration::new(ts.tv_sec as u64, ts.tv_nsec as u32)
}

#[cfg(target_os = "linux")]
const FRAMES: usize = 240;

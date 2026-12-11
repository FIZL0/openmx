// T57: the temporary tests, pasted into crates/openmx/tests/audio.rs just above
// `b89_mix_moves_on_kept` for the runs, then removed. Not compiled from here.

// The old body of b89_the_device_stream_opens_again (before T53), for load.sh.
#[cfg(target_os = "linux")]
#[test]
#[ignore]
fn t57_old_device_stream_opens_again() {
    use audio::Opened;
    let _one = B89_DEVICE.lock().unwrap_or_else(|p| p.into_inner());
    let mixer = Arc::new(std::sync::Mutex::new(Mixer::new(Music::new(Vec::new(), 1))));
    let open = || audio::DeviceSound::start(audio::RATE, Box::new(audio::feed(mixer.clone())));
    let first = match open() {
        Ok(s) => s,
        Err(e) => return println!("skipped: no sound device: {e}"),
    };
    let mut kept = audio::KeptOpen::new(first);
    assert!(b89_mix_moves_on(&mixer, 10), "the device pulls the mix");
    kept.sound.as_ref().unwrap().fail();
    assert!(kept.tend(false, open), "a failed stream is opened again");
    assert!(!kept.sound.as_ref().unwrap().broken());
    assert!(b89_mix_moves_on(&mixer, 10), "the new stream pulls the mix");
}

// The open after the forced failure gives a dead stream (broken, never mixing), as the device's
// own POLLERR left it; `new_way` runs T53's body, else the old one.
#[cfg(target_os = "linux")]
fn t57_dead_reopen(new_way: bool) {
    let _one = B89_DEVICE.lock().unwrap_or_else(|p| p.into_inner());
    let mixer = Arc::new(std::sync::Mutex::new(Mixer::new(Music::new(Vec::new(), 1))));
    let opens = std::cell::Cell::new(0);
    let open = || {
        opens.set(opens.get() + 1);
        if opens.get() == 2 {
            let dead = audio::DeviceSound::start(audio::RATE, Box::new(|out: &mut [i16]| out.fill(0)))?;
            dead.fail();
            return Ok(dead);
        }
        audio::DeviceSound::start(audio::RATE, Box::new(audio::feed(mixer.clone())))
    };
    let first = match open() {
        Ok(s) => s,
        Err(e) => return println!("skipped: no sound device: {e}"),
    };
    let mut kept = audio::KeptOpen::new(first);
    if new_way {
        assert!(b89_mix_moves_on_kept(&mixer, &mut kept, &open, 10), "the device pulls the mix");
    } else {
        assert!(b89_mix_moves_on(&mixer, 10), "the device pulls the mix");
    }
    kept.sound.as_ref().unwrap().fail();
    assert!(kept.tend(false, &open), "a failed stream is opened again");
    if new_way {
        assert!(b89_mix_moves_on_kept(&mixer, &mut kept, &open, 10), "the new stream pulls the mix");
    } else {
        assert!(b89_mix_moves_on(&mixer, 10), "the new stream pulls the mix");
    }
}

#[cfg(target_os = "linux")]
#[test]
#[ignore]
fn t57_dead_reopen_old() {
    t57_dead_reopen(false);
}

#[cfg(target_os = "linux")]
#[test]
#[ignore]
fn t57_dead_reopen_new() {
    t57_dead_reopen(true);
}

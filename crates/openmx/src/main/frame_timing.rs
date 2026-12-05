/// The moment the next picture is posed at, from the frame's `end` (P340, P345): on the display's
/// `refresh` ([`pace::Refreshes`]) where a window's present waits for one, in the desktop's, the
/// iPhone's and the Android phone's windows; the frame's end in the browser, on a steady clock, or
/// with no refresh to keep to.
fn picture_moment(refreshes: &mut pace::Refreshes, end: Instant, refresh: Option<Duration>, steady: bool) -> Instant {
    match cfg!(target_arch = "wasm32") || steady {
        true => end,
        false => refreshes.moment(end, refresh),
    }
}

/// The window presented with VSync or without, live, and the least time a picture takes for the
/// frame limit (P90, [`pace::frame_floor`]). A display that does not say its refresh is taken as 60.
fn picture_floor(window: &mut Screen, (vsync, limit): (bool, menu::FrameLimit)) -> Option<Duration> {
    window.set_vsync(vsync);
    // A phone's screen runs at a limit that divides its refresh, which then reads as the refresh (P248)
    // where the iPhone's present keeps it; the menus' resting 30 there (B73), and any rate on the
    // Android one (F98), is a hint, its refresh still the top and the floor the loop's.
    #[cfg(any(target_os = "ios", target_os = "android"))]
    window.screen_rate(limit, vsync);
    let refresh = window.refresh().unwrap_or(60.0);
    pace::frame_floor(vsync, limit.fps(refresh), refresh, window.waits())
}

/// How long the window's last draw rested while the app was away (P397), for the frame's away
/// stage: only the iPhone's window rests inside its draw.
#[cfg_attr(not(target_os = "ios"), allow(unused_variables))]
fn gpu_rested(w: &gpuwin::GpuWindow) -> Duration {
    #[cfg(target_os = "ios")]
    {
        w.rested
    }
    #[cfg(not(target_os = "ios"))]
    Duration::ZERO
}

/// The menu's floor (P90): its counts — the key repeat, the slideshow — are 60 Hz frames, so it
/// keeps 60 whatever the ride's picture does, and only a lower limit slows it. A present that waits
/// on a 60 Hz display is that pace already, and a sleep on top of it would miss refreshes.
fn menu_floor(window: &Screen, picture: Option<Duration>) -> Option<Duration> {
    let refresh = window.refresh().unwrap_or(60.0);
    let own = match window.waits() && (refresh - 60.0).abs() < 1.0 {
        true => None,
        false => Some(FRAME),
    };
    own.max(picture)
}

/// The garage's picks on a ride (P37): the first seat's bike, set and rider are the ride's own, and
/// every other seat's go to that seat.
fn apply_picks(args: &mut Args, picks: &[roster::Pick]) {
    let Some((first, rest)) = picks.split_first() else { return };
    args.bike = first.bike.clone();
    args.rider = first.rider.clone();
    args.set = Some(first.set.ridden());
    args.look = first.look.clone();
    args.flier_picks = first.fliers.clone();
    args.handling_picks = first.handling.clone();
    args.others = rest.to_vec();
}

/// The first player's pick as the ride draws it (N16): what an online peer whose pick does not say
/// is drawn as.
fn own_pick(args: &Args) -> roster::Pick {
    roster::Pick {
        bike: args.bike.clone(),
        set: args.set.unwrap_or(roster::Set::FREERIDE),
        rider: args.rider.clone(),
        look: args.look.clone(),
        preset: String::new(),
        fliers: args.flier_picks.clone(),
        handling: args.handling_picks.clone(),
    }
}

/// The command line: the desktop's own, or in the browser what the page gave `openmx_run` (P48:
/// its `?args=`).
fn argv() -> Vec<String> {
    // the disc a player starts it with comes first, and is [`player::start`]'s (P190)
    #[cfg(not(target_arch = "wasm32"))]
    {
        let mut argv = std::env::args().skip(1).collect();
        player::take_disc(&mut argv);
        argv
    }
    #[cfg(target_arch = "wasm32")]
    return crate::page_args();
}

/// A phone (P324): its line a second says where the frame went, as `--timings` does on the desktop.
const PHONE: bool = cfg!(any(target_os = "ios", target_os = "android"));

/// The second's frames for the line a second (P324): the widest gap between two frames' ends —
/// the frame a rider sees stall, which waits on the display as well as on the work — and the GPU's
/// own time for each frame it timed, the average and the dearest.
#[derive(Default)]
struct FrameSecond {
    last: Option<Instant>,
    widest: Duration,
    gpu: Duration,
    gpu_worst: Duration,
    timed: u32,
    /// The frames it could not time, and why (P346).
    misses: game_render::gpu::GpuMisses,
    /// F96: the sun maps' GPU time over the frames that drew them, and how many.
    shadows: Duration,
    shadowed: u32,
    /// Whether the renderer has timestamps at all, for saying so rather than nothing.
    timer: bool,
    /// The present stage's wait on the window — a phone's acquire and present, the rest of that
    /// stage its draw's encoding — and the frames it counts over.
    waited: Duration,
    frames: u32,
    /// The most sprites a frame drew over the views (the HUD and the pause).
    sprites: usize,
    /// T18: the plants', maps' ground's and joins' ground's draws and triangles over the frames
    /// drawn, and the part [`game_render::gpu::PartsCycle`] has off, if it runs.
    parts: game_render::gpu::PartCounts,
    parts_frames: u32,
    off: Option<&'static str>,
}

impl FrameSecond {
    fn frame(&mut self, now: Instant, waited: Duration, sprites: usize) {
        self.waited += waited;
        self.frames += 1;
        self.sprites = self.sprites.max(sprites);
        if let Some(last) = self.last {
            self.widest = self.widest.max(now.duration_since(last));
        }
        self.last = Some(now);
    }

    fn gpu(&mut self, timer: bool, times: &[(Duration, f32)], misses: game_render::gpu::GpuMisses) {
        self.timer = timer;
        self.misses.busy += misses.busy;
        self.misses.unusable += misses.unusable;
        self.misses.raw = misses.raw.or(self.misses.raw);
        for (t, _) in times {
            self.gpu += *t;
            self.gpu_worst = self.gpu_worst.max(*t);
            self.timed += 1;
        }
    }

    /// A drawn frame's parts (T18).
    fn parts(&mut self, parts: game_render::gpu::PartCounts) {
        self.parts = self.parts.plus(parts);
        self.parts_frames += 1;
    }

    /// The sun maps' GPU time of each frame that drew them (F96).
    fn shadows(&mut self, times: &[Duration]) {
        self.shadows += times.iter().sum::<Duration>();
        self.shadowed += times.len() as u32;
    }

    /// `widest gap 25.0 ms, waited 6.10 ms a frame, 420 sprites, gpu 9.10 ms a frame (worst
    /// 12.40), shadows 0.80 ms before it`, and start again.
    fn line(&mut self) -> String {
        let ms = |d: Duration| d.as_secs_f64() * 1000.0;
        let gpu = match (self.timer, self.timed) {
            (false, _) => "gpu not timed here".to_string(),
            (true, 0) => "gpu no frame timed".to_string(),
            (true, n) => format!("gpu {:.2} ms a frame (worst {:.2})", ms(self.gpu) / f64::from(n), ms(self.gpu_worst)),
        };
        // F96: the sun maps, drawn before the views and not in their time.
        let gpu = match self.shadowed {
            0 => gpu,
            n => format!("{gpu}, shadows {:.2} ms before it", ms(self.shadows) / f64::from(n)),
        };
        // `, 3 untimed (2 busy, 1 unusable, ticks 0 18446744073709551615)`: what the timer lost
        let m = self.misses;
        let gpu = match (m.busy + m.unusable, m.raw) {
            (0, _) => gpu,
            (n, None) => format!("{gpu}, {n} untimed ({} busy)", m.busy),
            (n, Some([a, b])) => format!("{gpu}, {n} untimed ({} busy, {} unusable, ticks {a} {b})", m.busy, m.unusable),
        };
        let waited = ms(self.waited) / f64::from(self.frames.max(1));
        let mut line = format!("widest gap {:.1} ms, waited {waited:.2} ms a frame, {} sprites, {gpu}", ms(self.widest), self.sprites);
        // T18: `; parts plants 120 draws 310k tris, … (off: plants)`, a frame each.
        if self.parts_frames > 0 {
            line += &format!("; {}", self.parts.line(self.parts_frames));
        }
        if let Some(off) = self.off {
            line += &format!(" (off: {off})");
        }
        *self = FrameSecond { last: self.last, timer: self.timer, off: self.off, ..FrameSecond::default() };
        line
    }
}

/// A `--timings` line: standard output on the desktop; in the browser, whose standard output goes
/// nowhere, the page's console (P205: the ride's profile in headless chromium).
fn timing(line: String) {
    #[cfg(not(target_arch = "wasm32"))]
    println!("{line}");
    #[cfg(target_arch = "wasm32")]
    crate::host_say(&line);
}

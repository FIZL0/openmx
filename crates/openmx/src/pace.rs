//! The ride's own clock (P52): the simulation on a fixed schedule, the picture between its ticks.
//!
//! The shell used to step the game once per drawn frame and hand the engine the host's wall clock.
//! The engine's `dt` pipeline (`game_sim::tick::DeltaTime`) caps every frame at 1/30 s, so a picture
//! drawn at 5 fps ran the world at a sixth of real time while the sound ran on real time, and the
//! uneven frame times fed the thirty-frame average, so `dt` wandered. Now the two are apart:
//!
//! - **The ticks** run on the schedule a PS2 holding 30 fps keeps: one every two NTSC fields,
//!   1001/30000 s. A drawn frame runs as many as the wall clock owes ([`Pacer::owed`]), none at all
//!   when the picture is faster than the game, and several when it is slower.
//! - **The clock each tick reads** is not the host's: it is the Timer 0 a steady PS2 would have read
//!   at that frame ([`ps2_clock`]). Every tick is the same length whatever the host did, so a ride
//!   is the same ride at any drawn rate, and `dt` is the original's: its save states hold the last
//!   thirty frame deltas the engine measured, and they are 33 and 34 ms in exactly the order this
//!   clock gives them (the `the_ps2_clock_is_the_originals` test).
//! - **The picture** is drawn as fast as the machine allows and shows the world between the last two
//!   ticks ([`Blend`]), by how far the wall clock is past the last one. It is render-side only: the
//!   simulation never sees it.

use std::time::Duration;

use crate::clock::Instant;

use game_render::mat::{M4, V3};
use game_render::scene::Placement;
use game_render::world::Camera;
use game_sim::tick::{Engine, Timer0, clock_ms};

/// Timer 0's counts in a second: the 147,456,000 Hz bus clock over 256.
const TIMER0_HZ: u64 = 576_000;
/// Counts in one 100 ms period of Timer 0, when its interrupt takes it back to zero.
const TIMER0_PERIOD: u64 = 57_600;
/// One frame of a game holding 30 fps on an NTSC PS2 is two fields of 1001/60,000 s, so 2002/60,000 s:
/// 19,219.2 counts, which is this numerator over [`FRAME_COUNTS_DEN`]. Integer arithmetic, so the
/// same clock on every machine.
const FRAME_COUNTS_NUM: u64 = 2 * 1001 * TIMER0_HZ / 1000;
const FRAME_COUNTS_DEN: u64 = 60;

/// The wall time a tick of the ride stands for: the PS2's 30 fps frame, 1001/30,000 s.
pub const TICK: Duration = Duration::from_nanos(1_001_000_000_000 / 30_000);

/// The ride's first tick comes after the world load, which blocks the original's frame for about
/// nineteen seconds (`game_sim::tick`'s notes): the frame before it, the menu's, is this many frames
/// earlier. All the engine makes of it is a delta past its long-frame limit, as the original's does.
const LOAD_FRAMES: u64 = 19 * 30;

/// The Timer 0 pair a PS2 holding 30 fps reads at its `frame`th frame, counted from when its clock
/// read zero.
pub fn ps2_clock(frame: u64) -> Timer0 {
    let counts = frame * FRAME_COUNTS_NUM / FRAME_COUNTS_DEN;
    Timer0 { ticks: (counts / TIMER0_PERIOD) as u32, count: (counts % TIMER0_PERIOD) as u32 }
}

/// The clock the ride's `tick`th tick reads (the first is 0).
pub fn tick_clock(tick: u64) -> Timer0 {
    ps2_clock(1 + LOAD_FRAMES + tick)
}

/// Set the engine up as the original's is on the first frame of a ride: the frame before it was
/// the menu's, a whole world load ago. The first tick then measures a delta past
/// `DeltaTime::LONG_FRAME`, fills the average with 0.033 s, and the next second of ticks averages its
/// way up to the 30 Hz cap, which is what the original's ring does after every load.
pub fn after_load(engine: &mut Engine) {
    engine.prev_clock_ms = clock_ms(ps2_clock(1));
}

/// The most wall time the ride catches up in one go. Behind by more than this, the rest is
/// forgotten and the world goes on from where it was rather than running a burst of ticks to make
/// up a stall it would then have to make up again (a window dragged, the machine asleep). Half a
/// second keeps the ride in real time down to 2 fps drawn. How many of them run before one picture is
/// [`CatchUp`]'s. The original's own rule for a long frame
/// is harsher (`DeltaTime::LONG_FRAME`: past 0.1 s the time is simply lost), but that is a rule about
/// the PS2's own frame, which here never comes late: only the picture does.
pub const CATCH_UP: Duration = Duration::from_millis(500);

/// The ride's clock: the wall's, or with `--steady-clock` one that each picture moves on by exactly
/// its floor and nothing else. A test that rides the shell headless and counts its ticks or frames
/// read the wall clock, which a machine busy with other builds stalls past [`CATCH_UP`], and the ride
/// dropped a tick and parted from the one it was compared with (fixed_rate's 89 of 90, smooth
/// picture's shootoff never reached, at load 30–100). On the steady clock a ride is the same ride
/// however long its pictures really took, and no picture sleeps.
#[derive(Clone, Copy)]
pub struct Clock {
    start: Instant,
    /// The steady clock's time since the start; `None` on the wall's.
    steady: Option<Duration>,
}

impl Clock {
    pub fn wall(start: Instant) -> Clock {
        Clock { start, steady: None }
    }

    pub fn steady(start: Instant) -> Clock {
        Clock { start, steady: Some(Duration::ZERO) }
    }

    pub fn is_steady(&self) -> bool {
        self.steady.is_some()
    }

    /// The time since the start.
    pub fn elapsed(&self) -> Duration {
        self.steady.unwrap_or_else(|| self.start.elapsed())
    }

    /// Now, on this clock.
    pub fn now(&self) -> Instant {
        self.start + self.elapsed()
    }

    /// The end of a picture whose least time is `floor`: the wall clock sleeps the rest of it out
    /// (`limiter`), the steady one moves on by it.
    pub fn picture(&mut self, limiter: &mut Limiter, floor: Option<Duration>) {
        match &mut self.steady {
            Some(t) => *t += floor.unwrap_or(STEADY_PICTURE),
            None => limiter.wait(floor),
        }
    }
}

/// A steady clock's picture with no floor: a headless ride's 60 a second.
const STEADY_PICTURE: Duration = Duration::from_nanos(1_000_000_000 / 60);

/// The fixed schedule: when each tick is due, and how many have run.
pub struct Pacer {
    /// What one tick stands for in wall time.
    step: Duration,
    /// When tick 0 was due.
    start: Instant,
    /// The ticks run so far.
    done: u64,
    /// Wall time forgotten by stalls past [`CATCH_UP`], which every later tick is due that much later
    /// for.
    lost: Duration,
    /// As much of `lost` as [`Pacer::forgotten`] has not said yet.
    unsaid: Duration,
    /// No tick at or past this one, from `--frames`.
    most: Option<u64>,
    /// No tick due at or after this, from `--seconds`.
    until: Option<Duration>,
}

impl Pacer {
    pub fn new(step: Duration, start: Instant) -> Pacer {
        Pacer { step, start, done: 0, lost: Duration::ZERO, unsaid: Duration::ZERO, most: None, until: None }
    }

    /// Stop after `ticks` ticks.
    pub fn most(mut self, ticks: Option<u32>) -> Pacer {
        self.most = ticks.map(u64::from);
        self
    }

    /// Run no tick due `seconds` or more after the start: the ride is the same number of ticks
    /// whatever rate it was drawn at.
    pub fn until(mut self, seconds: Option<f32>) -> Pacer {
        self.until = seconds.map(Duration::from_secs_f32);
        self
    }

    /// The ticks run so far.
    pub fn ticks(&self) -> u64 {
        self.done
    }

    /// When tick `n` is due, after the start.
    fn due(&self, n: u64) -> Duration {
        self.step * n as u32 + self.lost
    }

    /// Whether a tick is owed at `now`. Behind by more than [`CATCH_UP`], the backlog is dropped and
    /// the next tick is due now.
    pub fn owed(&mut self, now: Instant) -> bool {
        if self.most.is_some_and(|most| self.done >= most) {
            return false;
        }
        let since = now.saturating_duration_since(self.start);
        let due = self.due(self.done);
        if self.until.is_some_and(|until| due >= until) || since < due {
            return false;
        }
        if since - due > CATCH_UP {
            self.lost += since - due;
            self.unsaid += since - due;
        }
        true
    }

    /// The whole ticks forgotten past [`CATCH_UP`] since this was last asked: the wall time an online
    /// session's other machines had and this one did not (B169).
    pub fn forgotten(&mut self) -> u32 {
        let n = (self.unsaid.as_nanos() / self.step.as_nanos()) as u32;
        self.unsaid -= self.step * n;
        n
    }

    /// Wall time `d` the ride did not run in (P150: the warm frame behind the loading screen): the
    /// ride starts that much later, so no tick is owed for it and `--seconds` still rides as many.
    pub fn hold(&mut self, d: Duration) {
        self.start += d;
    }

    /// Whether the tick after the one owed at `now` is owed then too: a backlog, which the loop runs
    /// through before it draws (N23a). Read after [`Pacer::owed`], with the catch-up it left.
    pub fn backlog(&self, now: Instant) -> bool {
        let next = self.done + 1;
        if self.most.is_some_and(|most| next >= most) {
            return false;
        }
        let due = self.due(next);
        !self.until.is_some_and(|until| due >= until) && now.saturating_duration_since(self.start) >= due
    }

    /// A tick has run.
    pub fn ran(&mut self) {
        self.done += 1;
    }

    /// How far the picture at `now` is from the tick before the last one to the last one: 0 shows the
    /// one before, 1 the last. The picture runs a tick behind the game, which is the price of drawing
    /// between two states that both exist.
    pub fn blend(&self, now: Instant) -> f32 {
        let Some(last) = self.done.checked_sub(1) else { return 1.0 };
        let past = now.saturating_duration_since(self.start).saturating_sub(self.due(last));
        (past.as_secs_f32() / self.step.as_secs_f32()).clamp(0.0, 1.0)
    }

    /// [`Pacer::blend`] a tick further behind (F24): while a tick that has run on the sim thread is
    /// held back until the next is due, the picture goes from the tick before the last to the last as
    /// it would once the held one had landed.
    pub fn ahead(&self, now: Instant) -> f32 {
        let past = now.saturating_duration_since(self.start).saturating_sub(self.due(self.done));
        (past.as_secs_f32() / self.step.as_secs_f32()).clamp(0.0, 1.0)
    }

    /// Whether the tick after the one held is due at `now`, or none after it ever will be: when a
    /// held tick lands (F24).
    pub fn next_due(&self, now: Instant) -> bool {
        let next = self.done + 1;
        if self.most.is_some_and(|most| next >= most) {
            return true;
        }
        let due = self.due(next);
        self.until.is_some_and(|until| due >= until) || now.saturating_duration_since(self.start) >= due
    }
}

/// How long the loop may run owed ticks before it draws (B167). It used to run every tick owed first,
/// so once a tick cost more than the time it stands for, each picture waited for [`CATCH_UP`]'s
/// fifteen of them and left as many owed again: a race on a slow PC locked near 2 fps, where a tick
/// and a picture in turn would have been ten times that. Now the ticks before a picture stop once they
/// have taken a tick's time, or as long as the last picture took to draw if that is longer, and what is
/// still owed waits for the next. A PC that can keep up still does (ticks of up to half their time
/// never lose any, however slow the picture); one that cannot rides a slower game, still drawn. Online
/// too (B169), where the others wait for it and the session is told what it lost
/// (`net::Netplay::pace_kept`). The ride leaves it out on the steady clock, whose ride is the same on any
/// machine.
#[derive(Default)]
pub struct CatchUp {
    /// What the ticks since the last picture took; `None` before the first, which always runs.
    spent: Option<Duration>,
    /// What the last picture took to draw, its pause to the frame's floor left out.
    picture: Duration,
}

impl CatchUp {
    /// Whether another owed tick runs before the picture.
    pub fn room(&self) -> bool {
        self.spent.is_none_or(|spent| spent < TICK.max(self.picture))
    }

    /// A tick has run, in `took`.
    pub fn ran(&mut self, took: Duration) {
        self.spent = Some(self.spent.unwrap_or_default() + took);
    }

    /// A picture has been drawn, in `took`.
    pub fn drew(&mut self, took: Duration) {
        (self.spent, self.picture) = (None, took);
    }
}

/// The least time one picture takes (P90), from the VSync and frame limit settings: `limit` is the
/// most pictures a second, if any, and `refresh` the display's. `waits` is whether the present itself
/// waits for the display when VSync is on — wgpu's Fifo does; the X11 window's `PutImage` does not,
/// so there VSync is a pace of the refresh's own. None of it reaches the ticks: [`Pacer`] owes them
/// by the wall clock whatever the picture's rate.
pub fn frame_floor(vsync: bool, limit: Option<f32>, refresh: f32, waits: bool) -> Option<Duration> {
    let limit = limit.filter(|fps| *fps > 0.0);
    let fps = match (vsync, limit) {
        // The present holds it to the refresh; only a limit below that is the loop's to keep.
        (true, limit) if waits => limit.filter(|fps| *fps < refresh),
        (true, limit) => Some(limit.map_or(refresh, |fps| fps.min(refresh))),
        (false, limit) => limit,
    };
    fps.map(|fps| Duration::from_secs_f64(1.0 / f64::from(fps)))
}

/// The rate to run a phone's screen at for a frame limit (P248), where its screen can be told: the
/// limit when it divides `top`, the screen's top rate, at least twice — 60 or 30 on 120 Hz, 30 on
/// 60 Hz — else None, the screen left at its top. A limit kept by a sleep against a faster screen
/// shows each picture after one, two or three refreshes; at the screen's own rate it is one each,
/// and the present's wait for the refresh is all the pacing: a sleep on top of it starts after that
/// wait and, with the picture's own time, misses refreshes.
pub fn screen_rate(top: f32, limit: Option<f32>) -> Option<f32> {
    let fps = limit.filter(|fps| *fps > 0.0 && *fps < top)?;
    let n = top / fps;
    (n >= 1.5 && (n - n.round()).abs() < 0.01).then_some(fps)
}

/// The rate the Android app asks its window for (F98, `ANativeWindow_setFrameRate`): the
/// [`screen_rate`] for `limit` on a screen whose top rate is `top`, where the present waits for the
/// refresh (`paced`, VSync on); else 0, which asks nothing of the screen and leaves it at its top.
/// A screen that does not say its rate (winit's monitor often does not there) is taken as 60, as
/// [`frame_floor`]'s callers take it: 30 divides any phone's 60, 90 or 120. The ask is only a hint
/// the phone may pass over, so the loop's floor still keeps the limit.
pub fn window_frame_rate(top: Option<f32>, limit: Option<f32>, paced: bool) -> f32 {
    let top = top.unwrap_or(60.0);
    paced.then(|| screen_rate(top, limit)).flatten().unwrap_or(0.0)
}

/// The lowest rate the iPhone's present is seen to keep when its screen is asked for it (B73): a
/// ride's 60 runs at 60, but the menus' resting 30 (P248's `preferredFrameRateRange` 30-30) is only
/// a hint iOS passes over while the Metal layer presents Fifo, and the pictures go on at 60.
pub const PRESENT_KEEPS: f32 = 60.0;

/// The refresh an iPhone's loop paces against (B73, P248): the rate its screen was `asked` for
/// ([`screen_rate`]) where the present keeps that ([`PRESENT_KEEPS`]), so the limit is the
/// present's and the loop puts no sleep on top; else the screen's `top`, as the Android window
/// (F98), so [`frame_floor`] keeps a limit below it with the loop's own sleep.
pub fn paced_refresh(top: Option<f32>, asked: Option<f32>) -> Option<f32> {
    asked.filter(|fps| *fps >= PRESENT_KEEPS).or(top)
}

/// Holds the pictures to a floor (P90): each frame ends no sooner than the floor after the last
/// one's end was due, so a frame limit of 60 is sixty pictures a second on average, the sleep's own
/// lateness not piling up. Behind, it starts again from now rather than hurrying to catch up.
#[derive(Default)]
pub struct Limiter {
    last: Option<Instant>,
}

impl Limiter {
    /// Sleep until this frame is due, `floor` after the last; none at all with no floor.
    pub fn wait(&mut self, floor: Option<Duration>) {
        let now = Instant::now();
        let Some(floor) = floor else {
            self.last = Some(now);
            return;
        };
        match self.last.map(|last| last + floor) {
            Some(due) if due > now => {
                // The browser's loop waits for the page's next frame instead ([`shown`]).
                #[cfg(not(target_arch = "wasm32"))]
                std::thread::sleep(due - now);
                self.last = Some(due);
            }
            _ => self.last = Some(now),
        }
    }
}

/// The moments a phone's pictures are of, on the display's refresh (P340). iOS's present waits for
/// the display in the next frame's drawable, after that frame's scene is already blended, so the
/// moment read after a present follows the CPU's frame ends, not the refreshes the pictures go up on:
/// the user's iPhone log (v0.13.0, the screen at 60) had about thirty of the sixty frame ends a
/// second over 16.7 ms apart and the widest 19-22 ms, while each picture still went up 16.7 ms after
/// the last. A ride blended at those moments moved by uneven steps on an even screen — the stutter.
/// Here each moment is the last one plus a whole number of refreshes, the number the wall clock is
/// nearest, drawn a thirty-second of the way to the wall clock so a refresh that is not quite its
/// nominal rate never drifts it off; a moment more than a refresh from the wall clock is taken
/// from it again (a frame ended early, with nothing to wait on), though never from before the last
/// one; a stall is so many refreshes missed and lands on the one nearest the wall clock.
#[derive(Default)]
pub struct Refreshes {
    last: Option<Instant>,
}

impl Refreshes {
    /// The moment the next picture is of, from the wall clock's `now` at the end of the last one,
    /// and the display's `refresh`; `now` itself with no refresh to keep to.
    pub fn moment(&mut self, now: Instant, refresh: Option<Duration>) -> Instant {
        let (Some(refresh), Some(last)) = (refresh.filter(|r| !r.is_zero()), self.last) else {
            self.last = Some(now);
            return now;
        };
        let r = refresh.as_secs_f64();
        let since = signed(now, last);
        let shown = (since / r).round().max(1.0) * r;
        let off = since - shown;
        // Never back past the last picture's moment: a frame ended early is shown no sooner.
        let moment = match off.abs() > r {
            true => now.max(last),
            false => last + Duration::from_secs_f64(shown + off / 32.0),
        };
        self.last = Some(moment);
        moment
    }
}

/// `a - b` in seconds, either way round.
fn signed(a: Instant, b: Instant) -> f64 {
    match a.checked_duration_since(b) {
        Some(d) => d.as_secs_f64(),
        None => -b.duration_since(a).as_secs_f64(),
    }
}

/// The end of a picture (P196): nothing on the desktop, whose loop has slept to its floor in
/// [`Limiter::wait`]; in the browser, the page's turn until its next animation frame, which is what
/// paces the page's pictures and lets it hand over keys, pads, sound and the network's messages.
pub async fn shown() {
    #[cfg(target_arch = "wasm32")]
    crate::web_host::next_frame().await;
}

/// A move longer than this between two ticks is a jump — a respawn, a swap, a camera cut — and is
/// shown where it lands rather than slid across. Faster than anything in the game rides or flies
/// (a bike at full speed covers about four feet a tick, the plane about eight).
pub const SNAP: f32 = 30.0;

/// Render-side blending between the tick before the last and the last.
pub struct Blend(pub f32);

impl Blend {
    pub fn f(&self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.0
    }

    pub fn v3(&self, a: V3, b: V3) -> V3 {
        V3 { x: self.f(a.x, b.x), y: self.f(a.y, b.y), z: self.f(a.z, b.z) }
    }

    /// A placement: its position blended, and its three axes blended and put back to their lengths,
    /// so a turn does not shrink the model halfway through it. A jump is not blended.
    pub fn at(&self, a: M4, b: M4) -> M4 {
        if place(&a).sub(place(&b)).len() > SNAP {
            return b;
        }
        self.slide(a, b)
    }

    /// [`Blend::at`] with no jump test: for what a seat's [`Cut`] has already said is no jump.
    pub fn slide(&self, a: M4, b: M4) -> M4 {
        let row = |m: &M4, i: usize| V3 { x: m.0[i][0], y: m.0[i][1], z: m.0[i][2] };
        let mut out = b;
        for i in 0..4 {
            let v = self.v3(row(&a, i), row(&b, i));
            let v = match i {
                3 => v,
                _ => {
                    let (len, want) = (v.len(), self.f(row(&a, i).len(), row(&b, i).len()));
                    if len > 1e-6 { v.scale(want / len) } else { row(&b, i) }
                }
            };
            out.0[i][..3].copy_from_slice(&[v.x, v.y, v.z]);
            out.0[i][3] = self.f(a.0[i][3], b.0[i][3]);
        }
        out
    }

    /// A scene prop's placement (V126): its transform blended as [`Blend::at`] does, a jump not
    /// blended, and read back as a place, a facing and an up.
    pub fn placement(&self, a: &Placement, b: &Placement) -> Placement {
        let m = self.at(a.transform(), b.transform());
        let row = |i: usize| V3 { x: m.0[i][0], y: m.0[i][1], z: m.0[i][2] };
        Placement { model: b.model.clone(), pos: row(3), look: row(2), up: row(1) }
    }

    /// A pose: every node's matrix blended as [`Blend::at`] does, when the two are poses of the same
    /// skeleton.
    pub fn pose(&self, a: &[M4], b: &[M4]) -> Vec<M4> {
        if a.len() != b.len() {
            return b.to_vec();
        }
        a.iter().zip(b).map(|(a, b)| self.at(*a, *b)).collect()
    }

    /// A camera: where it is and what it looks at. A cut is not blended.
    pub fn camera(&self, a: &Camera, b: &Camera) -> Camera {
        if a.eye.sub(b.eye).len() > SNAP || a.at.sub(b.at).len() > SNAP {
            return *b;
        }
        self.pan(a, b)
    }

    /// [`Blend::camera`] with no cut test: for a seat's [`Cut`] to have decided.
    pub fn pan(&self, a: &Camera, b: &Camera) -> Camera {
        Camera { eye: self.v3(a.eye, b.eye), at: self.v3(a.at, b.at), fov: self.f(a.fov, b.fov), ..*b }
    }

    /// A pose of the same skeleton in the space of a placement that moves under it, `a` in `a_at`'s
    /// and `b` in `b_at`'s, blended where the nodes are in the world and handed back in the space of
    /// `at`, the placement drawn (P120). It is how a thrown rider is blended: the ragdoll's bones are
    /// bodies of their own in the world, and the wrecked bike they are kept relative to tumbles. Blended
    /// in the bike's space instead, a rider lying still beside a spinning bike is swung round it
    /// between ticks and springs back on the next — seventy feet a frame, for a rider thrown far off a
    /// fast crash. The pose decides its jump as one: every node slid, or every node where it lands.
    pub fn thrown(&self, a: &[M4], a_at: M4, b: &[M4], b_at: M4, at: M4) -> Vec<M4> {
        if a.len() != b.len() {
            return b.to_vec();
        }
        let back = inverse(at);
        let world: Vec<(M4, M4)> = a.iter().zip(b).map(|(a, b)| (a.mul(a_at), b.mul(b_at))).collect();
        if world.iter().any(|(a, b)| place(a).sub(place(b)).len() > SNAP) {
            return world.iter().map(|(_, b)| b.mul(back)).collect();
        }
        world.iter().map(|(a, b)| self.slide(*a, *b).mul(back)).collect()
    }
}

/// Where a placement is: its translation row.
fn place(m: &M4) -> V3 {
    V3 { x: m.0[3][0], y: m.0[3][1], z: m.0[3][2] }
}

/// The inverse of a placement (an affine matrix, row vectors: `v * M`), scaled or not.
fn inverse(m: M4) -> M4 {
    let r = m.0;
    let det = r[0][0] * (r[1][1] * r[2][2] - r[1][2] * r[2][1]) - r[0][1] * (r[1][0] * r[2][2] - r[1][2] * r[2][0])
        + r[0][2] * (r[1][0] * r[2][1] - r[1][1] * r[2][0]);
    if det.abs() < 1e-12 {
        return M4::IDENTITY;
    }
    let k = 1.0 / det;
    let mut out = [[0.0f32; 4]; 4];
    out[0][0] = (r[1][1] * r[2][2] - r[1][2] * r[2][1]) * k;
    out[0][1] = (r[0][2] * r[2][1] - r[0][1] * r[2][2]) * k;
    out[0][2] = (r[0][1] * r[1][2] - r[0][2] * r[1][1]) * k;
    out[1][0] = (r[1][2] * r[2][0] - r[1][0] * r[2][2]) * k;
    out[1][1] = (r[0][0] * r[2][2] - r[0][2] * r[2][0]) * k;
    out[1][2] = (r[0][2] * r[1][0] - r[0][0] * r[1][2]) * k;
    out[2][0] = (r[1][0] * r[2][1] - r[1][1] * r[2][0]) * k;
    out[2][1] = (r[0][1] * r[2][0] - r[0][0] * r[2][1]) * k;
    out[2][2] = (r[0][0] * r[1][1] - r[0][1] * r[1][0]) * k;
    for c in 0..3 {
        out[3][c] = -(r[3][0] * out[0][c] + r[3][1] * out[1][c] + r[3][2] * out[2][c]);
    }
    out[3][3] = 1.0;
    M4(out)
}

/// Whether a move of `moved` feet between the last two ticks is a jump, when the tick before moved
/// `was` (P120): more than [`SNAP`] past what it was already doing, so that riding or flying
/// however fast is never one, and a put-back or a swap from a standstill is.
pub fn jumped(was: f32, moved: f32) -> bool {
    moved > SNAP + 2.0 * was
}

/// How far a machine jumped over a tick, from `was` to `now`, when it was moving `flying` feet a tick
/// (P125): the move, if it is a jump by [`jumped`] — a marker's put-back, say — or `None`.
pub fn jump(was: V3, now: V3, flying: f32) -> Option<V3> {
    let by = now.sub(was);
    jumped(flying, by.len()).then_some(by)
}

/// One seat's cut (P120): whether its picture is shown where the last tick left it rather than slid
/// there. Everything the seat's view shows — its machine, its rider, its camera — cuts or slides
/// together: tested one by one, a bike that crossed the jump distance a tick before the camera
/// following it would be drawn where it landed under a camera still sliding, and swing a tick's
/// travel across the screen and back. A move is measured against the one before it ([`jumped`]).
#[derive(Clone, Default)]
pub struct Cut {
    /// The spots at the tick before the last: the machine, the camera's eye and what it looks at.
    at: Option<[V3; 3]>,
    /// How far each moved over the tick before that.
    was: [f32; 3],
}

impl Cut {
    /// The spots the picture blends from, as the tick before the last left them.
    pub fn before(&mut self, spots: [V3; 3]) {
        if let Some(at) = self.at {
            self.was = moved(at, spots);
        }
        self.at = Some(spots);
    }

    /// The spots before moved `by`, with the machine they follow, over a wrapped world's seam
    /// (MD29): the whole width is no move of the picture's.
    pub fn carry(&mut self, by: V3) {
        if let Some(at) = &mut self.at {
            for s in at {
                *s = s.add(by);
            }
        }
    }

    /// Whether the last tick's spots, `now`, jumped from the ones before: a cut. `marked` is a jump
    /// the simulation says it made (a put-back), whatever the distance.
    pub fn cuts(&self, now: [V3; 3], marked: bool) -> bool {
        let Some(at) = self.at else { return true };
        marked || moved(at, now).iter().zip(self.was).any(|(m, was)| jumped(was, *m))
    }
}

fn moved(a: [V3; 3], b: [V3; 3]) -> [f32; 3] {
    std::array::from_fn(|i| a[i].sub(b[i]).len())
}

#[cfg(test)]
mod tests {
    use super::*;
    use game_sim::Input;
    use game_sim::tick::{DeltaTime, Game};
    use ps2_float::F;

    /// The thirty frame deltas, in milliseconds and oldest first, the original's engine was averaging
    /// when each of five of the project's save states was taken mid-ride: the dt ring read out of each
    /// state's RAM image, turned to start at its write index. `x` is 34 ms, `.` is 33.
    const RINGS: [&str; 5] = [
        "..x..x.x..x..x..x.x..x..x..x.x",
        ".x..x.x..x..x..x.x..x..x..x.x.",
        "x..x.x..x..x..x.x..x..x..x.x..",
        "x.x..x..x.x..x..x..x.x..x..x..",
        "..x..x..x.x..x..x..x.x..x..x.x",
    ];

    /// The deltas, in the rings' letters, of a clock `frame` counts of Timer 0 long.
    fn deltas(clock: impl Fn(u64) -> Timer0) -> String {
        (0..300u64)
            .map(|f| match clock_ms(clock(f + 1)) - clock_ms(clock(f)) {
                33 => '.',
                34 => 'x',
                _ => '?',
            })
            .collect()
    }

    /// The ride's loop over `secs` on a machine whose ticks take `tick` and pictures `draw`: the
    /// pictures a second it draws, those at its slowest picture, and the game's speed against the
    /// wall's.
    fn rides(bound: bool, tick: Duration, draw: Duration, secs: u64) -> (f64, f64, f64) {
        let start = Instant::now();
        let mut pacer = Pacer::new(TICK, start);
        let mut catch_up = CatchUp::default();
        let (mut now, mut pictures, mut longest) = (start, 0, Duration::ZERO);
        while now - start < Duration::from_secs(secs) {
            let moment = now;
            while (!bound || catch_up.room()) && pacer.owed(moment) {
                now += tick;
                catch_up.ran(tick);
                pacer.ran();
            }
            // The least a picture takes, on a 60 Hz screen.
            now = (now + draw).max(moment + Duration::from_millis(16));
            catch_up.drew(draw);
            pictures += 1;
            longest = longest.max(now - moment);
        }
        let took = (now - start).as_secs_f64();
        (f64::from(pictures) / took, 1.0 / longest.as_secs_f64(), pacer.ticks() as f64 * TICK.as_secs_f64() / took)
    }

    /// B167: ticks that cost more than their time locked the loop near 2 fps, each picture behind up
    /// to half a second of them.
    #[test]
    fn ticks_too_slow_for_their_time_still_let_the_picture_through() {
        let ms = Duration::from_millis;
        for (tick, after) in [(ms(36), 20.0), (ms(40), 19.0), (ms(60), 14.0), (ms(100), 9.0)] {
            let (average, locked, before) = rides(false, tick, ms(8), 60);
            let (fps, slowest, speed) = rides(true, tick, ms(8), 60);
            println!("ticks of {tick:?}: every one owed first {average:.1} fps, {locked:.1} at the slowest, {before:.2} of the speed; bound {fps:.1} fps, {slowest:.1} at the slowest, {speed:.2} of the speed");
            assert!(locked < 2.5, "ticks of {tick:?}, every one owed run first: {locked:.1} fps at the slowest");
            assert!(slowest > after, "ticks of {tick:?}: {slowest:.1} fps at the slowest");
            // The game slows with the machine, and no further than a picture a tick costs it.
            assert!(speed > 0.8 * TICK.as_secs_f64() / tick.as_secs_f64(), "ticks of {tick:?}: {speed:.2} of the speed");
        }
    }

    /// And a machine whose ticks take up to half their time runs the game at the speed it did before the
    /// bound, however slow its pictures: at full speed, until a picture alone nears [`CATCH_UP`].
    #[test]
    fn a_slow_picture_slows_no_game_the_ticks_can_keep_up() {
        let ms = Duration::from_millis;
        for draw in [5, 16, 30, 60, 120, 300] {
            for tick in [1, 5, 10, 16] {
                let (_, _, speed) = rides(true, ms(tick), ms(draw), 60);
                let (_, _, before) = rides(false, ms(tick), ms(draw), 60);
                let what = format!("ticks of {tick} ms, pictures of {draw} ms: {speed:.2} of the speed, {before:.2} before");
                assert!(speed > before - 0.02 && (speed > 0.98 || draw == 300), "{what}");
            }
        }
    }

    /// Every ring the original measured is thirty frames of this clock: the 34s fall exactly where
    /// a 19,219.2-count frame read in whole milliseconds puts them, 1001 ms every thirty frames.
    #[test]
    fn the_ps2_clock_is_the_originals() {
        let ours = deltas(ps2_clock);
        for ring in RINGS {
            assert!(ours.contains(ring), "{ring} is not a stretch of the PS2 clock {ours}");
        }
        // A clock of exactly 1/30 s a frame, 19,200 counts, makes 1000 ms of thirty frames and none
        // of the rings.
        let exact = deltas(|f| Timer0 { ticks: (f * 19_200 / TIMER0_PERIOD) as u32, count: (f * 19_200 % TIMER0_PERIOD) as u32 });
        assert!(RINGS.iter().all(|ring| !exact.contains(ring)), "{exact}");
    }

    struct Idle;
    impl Game for Idle {
        fn simulate(&mut self, _: F, _: Input, _: &mut game_sim::rng::Rng) -> bool {
            true
        }
    }

    /// The first tick follows a load: the long-frame rule fills the ring, and the ticks average their
    /// way up to the cap and stay on it.
    #[test]
    fn a_ride_starts_after_a_load_and_settles_on_the_cap() {
        let mut engine = Engine::new();
        after_load(&mut engine);
        let dts: Vec<F> = (0..300).map(|t| engine.step(tick_clock(t), Input::default(), &mut Idle).dt).collect();
        assert!((dts[0].0 - DeltaTime::AFTER_LONG_FRAME).abs() < 1e-6, "the first tick's dt is {:?}", dts[0]);
        let settled = dts.iter().position(|&dt| dt == F(DeltaTime::CAP_30)).expect("it reaches the cap");
        assert!(settled < 40, "it took {settled} ticks to reach the cap");
        assert!(dts[settled..].iter().all(|&dt| dt == F(DeltaTime::CAP_30)), "it left the cap");
        assert!(dts[..settled].windows(2).all(|w| w[0] <= w[1]), "the ramp is not a ramp");
    }

    /// N6: the frame length online is the one the offline ride's engine hands each tick, bit for
    /// bit, over a hundred thousand ticks (an hour of riding): an online ride on the same pads is the
    /// offline ride.
    #[test]
    fn the_online_ticks_are_the_offline_ones() {
        let mut engine = Engine::new();
        after_load(&mut engine);
        for t in 0..100_000u64 {
            let dt = engine.step(tick_clock(t), Input::default(), &mut Idle).dt;
            let online = crate::net::rides::tick_dt(t as usize);
            assert_eq!(online.0.to_bits(), dt.0.to_bits(), "tick {t}: online {online:?}, offline {dt:?}");
        }
    }

    /// The ticks owed are the wall clock's, however it is sampled; a stall past the catch-up limit is
    /// forgotten.
    #[test]
    fn the_schedule_owes_the_wall_clocks_ticks() {
        let start = Instant::now();
        let run = |every: Duration, until: Duration| {
            let mut p = Pacer::new(TICK, start);
            let mut now = start;
            while now <= start + until {
                while p.owed(now) {
                    p.ran();
                }
                now += every;
            }
            p.ticks()
        };
        let (fast, slow) = (run(Duration::from_millis(7), Duration::from_secs(3)), run(Duration::from_millis(200), Duration::from_secs(3)));
        assert_eq!(fast, slow);
        assert_eq!(fast, 3_000_000_000 / TICK.as_nanos() as u64 + 1);

        let mut p = Pacer::new(TICK, start).until(Some(1.0));
        for ms in (0..3000).step_by(100) {
            while p.owed(start + Duration::from_millis(ms)) {
                p.ran();
            }
        }
        assert_eq!(p.ticks(), 30, "the ticks due inside the first second");

        let mut p = Pacer::new(TICK, start);
        let mut n = 0;
        while p.owed(start + Duration::from_secs(10)) {
            p.ran();
            n += 1;
        }
        assert_eq!(n, 1, "a ten-second stall runs one tick, not three hundred");
        assert!(!p.owed(start + Duration::from_secs(10)));
        assert!(p.owed(start + Duration::from_secs(10) + TICK));
    }

    /// N23a: a backlog is the ticks owed after the one owed now, which the loop runs before it
    /// draws; the last of them, and a tick on time, have none behind them.
    #[test]
    fn a_backlog_is_a_tick_owed_behind_the_next() {
        let start = Instant::now();
        let mut p = Pacer::new(TICK, start);
        let late = start + TICK * 3 + TICK / 2;
        let mut behind = Vec::new();
        while p.owed(late) {
            behind.push(p.backlog(late));
            p.ran();
        }
        assert_eq!(behind, [true, true, true, false], "ticks 0 to 3 are owed, the last with none behind it");
        assert!(!p.backlog(late));
        let mut p = Pacer::new(TICK, start).most(Some(2));
        assert!(p.owed(late) && p.backlog(late), "tick 1 is the last --frames lets run");
        p.ran();
        assert!(p.owed(late) && !p.backlog(late), "and none after it");
    }

    /// F24: a tick held back on the sim thread lands as the next comes due, and the pictures held
    /// meanwhile run from 0 to 1 over that tick, as `blend`'s do over the tick after it once landed.
    #[test]
    fn a_held_tick_lands_as_the_next_is_due() {
        let start = Instant::now();
        let mut p = Pacer::new(TICK, start);
        p.ran();
        assert!(p.owed(start + TICK), "tick 1 is owed, and goes to the sim thread");
        assert_eq!(p.blend(start + TICK + TICK / 4), 1.0, "the held picture of before");
        assert!((p.ahead(start + TICK + TICK / 4) - 0.25).abs() < 1e-3);
        assert!(!p.next_due(start + TICK + TICK / 2));
        assert!(p.next_due(start + TICK * 2), "tick 2 due: tick 1 lands");
        assert_eq!(p.ahead(start + TICK * 2), 1.0);
        p.ran();
        assert!(p.owed(start + TICK * 2), "landed, tick 2 goes off in its turn");
        assert_eq!(p.ahead(start + TICK * 2), 0.0, "and the pictures go on from the tick 1 landed with");
        assert!((p.ahead(start + TICK * 2 + TICK / 4) - 0.25).abs() < 1e-3);
        let mut p = Pacer::new(TICK, start).most(Some(2));
        p.ran();
        assert!(p.next_due(start + TICK), "--frames runs no tick 2: tick 1 lands at once");
        let mut p = Pacer::new(TICK, start).until(Some(TICK.as_secs_f32() * 1.5));
        p.ran();
        assert!(p.next_due(start + TICK), "nor --seconds");
    }

    /// `--steady-clock`: the pictures alone move it, by their floor, however long they really take,
    /// so a ride at 5 pictures a second owes the ticks one at 60 does.
    #[test]
    fn the_steady_clock_moves_by_the_pictures_alone() {
        let start = Instant::now();
        let run = |fps: u32| {
            let mut clock = Clock::steady(start);
            let mut limiter = Limiter::default();
            let mut p = Pacer::new(TICK, start).until(Some(3.0));
            // As the ride's loop: the ticks owed now, then `--seconds`' test, then the picture's end.
            loop {
                while p.owed(clock.now()) {
                    p.ran();
                }
                if clock.elapsed() >= Duration::from_secs(3) {
                    break (p.ticks(), clock.elapsed());
                }
                clock.picture(&mut limiter, Some(Duration::from_secs(1) / fps));
            }
        };
        let (slow, fast) = (run(5), run(60));
        assert_eq!(slow.0, 90);
        assert_eq!(fast.0, 90);
        assert_eq!(slow.1, Duration::from_millis(200) * 15);
        let mut clock = Clock::steady(start);
        clock.picture(&mut Limiter::default(), None);
        assert_eq!(clock.elapsed(), STEADY_PICTURE, "no floor is a headless ride's 60 a second");
        assert!(!Clock::wall(start).is_steady());
    }

    /// P90: the VSync and frame limit settings, as a floor on the picture's time.
    #[test]
    fn a_phone_screen_runs_at_a_limit_that_divides_it() {
        assert_eq!(screen_rate(120.0, Some(60.0)), Some(60.0));
        assert_eq!(screen_rate(120.0, Some(30.0)), Some(30.0));
        assert_eq!(screen_rate(60.0, Some(30.0)), Some(30.0));
        assert_eq!(screen_rate(120.0, Some(90.0)), None);
        assert_eq!(screen_rate(120.0, Some(120.0)), None);
        assert_eq!(screen_rate(120.0, Some(240.0)), None);
        assert_eq!(screen_rate(120.0, None), None);
        assert_eq!(screen_rate(60.0, Some(60.0)), None);
    }

    /// F98: the Android window asks for the menus' resting 30, a ride's limit where it divides the
    /// screen's rate, and nothing (0) for a ride at the screen's own rate or with VSync off; a
    /// screen that does not say its rate is taken as 60.
    #[test]
    fn the_android_window_asks_for_the_resting_rate() {
        assert_eq!(window_frame_rate(Some(60.0), Some(30.0), true), 30.0);
        assert_eq!(window_frame_rate(Some(120.0), Some(30.0), true), 30.0);
        assert_eq!(window_frame_rate(Some(120.0), Some(60.0), true), 60.0);
        assert_eq!(window_frame_rate(Some(60.0), Some(60.0), true), 0.0);
        assert_eq!(window_frame_rate(Some(60.0), None, true), 0.0);
        assert_eq!(window_frame_rate(Some(90.0), Some(60.0), true), 0.0);
        assert_eq!(window_frame_rate(Some(60.0), Some(30.0), false), 0.0);
        assert_eq!(window_frame_rate(None, Some(30.0), true), 30.0);
        assert_eq!(window_frame_rate(None, Some(60.0), true), 0.0);
    }

    /// B73: an iPhone asked for the menus' resting 30 under a 60 (or 120) refresh still sleeps to a
    /// ~33 ms floor, since iOS does not keep that ask; a ride's 60 asked of a 120 screen is the
    /// present's to keep, with no sleep on top; a screen asked nothing paces against its top.
    #[test]
    fn an_iphone_asked_for_30_still_gets_the_loops_floor() {
        let ms = |d: Option<Duration>| d.map(|d| (d.as_secs_f64() * 1000.0 * 10.0).round() / 10.0);
        let floor = |top: f32, limit: f32| {
            let refresh = paced_refresh(Some(top), screen_rate(top, Some(limit))).unwrap();
            frame_floor(true, Some(limit), refresh, true)
        };
        assert_eq!(ms(floor(60.0, 30.0)), Some(33.3));
        assert_eq!(ms(floor(120.0, 30.0)), Some(33.3));
        assert_eq!(floor(120.0, 60.0), None);
        assert_eq!(floor(60.0, 60.0), None);
        assert_eq!(paced_refresh(Some(120.0), Some(60.0)), Some(60.0));
        assert_eq!(paced_refresh(Some(120.0), Some(30.0)), Some(120.0));
        assert_eq!(paced_refresh(Some(60.0), None), Some(60.0));
        assert_eq!(paced_refresh(None, None), None);
    }

    #[test]
    fn the_settings_make_the_pictures_floor() {
        let ms = |d: Option<Duration>| d.map(|d| (d.as_secs_f64() * 1000.0 * 10.0).round() / 10.0);
        // VSync on, a present that waits: nothing for the loop to keep but a limit below the refresh.
        assert_eq!(frame_floor(true, None, 144.0, true), None);
        assert_eq!(frame_floor(true, Some(240.0), 144.0, true), None);
        assert_eq!(frame_floor(true, Some(144.0), 144.0, true), None);
        assert_eq!(ms(frame_floor(true, Some(60.0), 144.0, true)), Some(16.7));
        // One that does not: the refresh's own pace, or the limit's below it.
        assert_eq!(ms(frame_floor(true, None, 60.0, false)), Some(16.7));
        assert_eq!(ms(frame_floor(true, Some(240.0), 60.0, false)), Some(16.7));
        assert_eq!(ms(frame_floor(true, Some(30.0), 60.0, false)), Some(33.3));
        // VSync off: the limit alone, or as fast as it draws.
        assert_eq!(frame_floor(false, None, 60.0, true), None);
        assert_eq!(ms(frame_floor(false, Some(120.0), 60.0, true)), Some(8.3));
        assert_eq!(ms(frame_floor(false, Some(120.0), 60.0, false)), Some(8.3));
    }

    /// P90: a 60 fps limit sleeps each frame to about 16.7 ms, and the ride under it is the same
    /// ticks as one drawn uncapped or at any other limit: the same count, each reading the same clock.
    #[test]
    fn a_60_fps_limit_sleeps_the_frame_and_leaves_the_ticks_alone() {
        let floor = frame_floor(false, Some(60.0), 144.0, true);
        let mut limiter = Limiter::default();
        limiter.wait(floor);
        let start = Instant::now();
        let (mut frames, mut ends) = (Vec::new(), Vec::new());
        for _ in 0..30 {
            let top = Instant::now();
            // A frame's work, well under the floor.
            std::thread::sleep(Duration::from_millis(2));
            limiter.wait(floor);
            frames.push(top.elapsed());
            ends.push(start.elapsed());
        }
        // No frame ends before it is due, a floor after the one before was: the n-th no sooner than
        // n floors in. One frame each on its own may be short — the one after a sleep that woke late
        // is, by design, so the late one is not piled onto every frame after — and under a busy
        // machine's late wakes a per-frame floor failed (10-29).
        let floor_d = floor.unwrap();
        for (n, end) in ends.iter().enumerate() {
            assert!(*end + Duration::from_micros(50) >= floor_d * (n as u32 + 1), "frame {n} ended early at {end:?}: {frames:?}");
        }
        // And the floor takes the work in, not on top of it: the middle frame is a floor long, where a
        // limiter that slept the whole floor after the work would make it 18.7 ms.
        let mut sorted = frames.clone();
        sorted.sort();
        let median = sorted[sorted.len() / 2].as_secs_f64() * 1000.0;
        assert!((16.0..18.0).contains(&median), "the middle frame took {median:.2} ms: {frames:?}");

        // The ticks over three seconds of wall clock, drawn at each limit (and uncapped, at 1 ms a
        // picture): the same ticks, and the engine's dt for each the same bits.
        let start = Instant::now();
        let ride = |floor: Duration| {
            let mut pacer = Pacer::new(TICK, start);
            let mut engine = Engine::new();
            after_load(&mut engine);
            let mut dts = Vec::new();
            let mut now = start;
            while now <= start + Duration::from_secs(3) {
                while pacer.owed(now) {
                    dts.push(engine.step(tick_clock(pacer.ticks()), Input::default(), &mut Idle).dt.0.to_bits());
                    pacer.ran();
                }
                now += floor;
            }
            dts
        };
        let uncapped = ride(Duration::from_millis(1));
        assert_eq!(uncapped.len() as u64, 3_000_000_000 / TICK.as_nanos() as u64 + 1);
        for fps in [30.0, 60.0, 120.0, 144.0, 240.0] {
            let floor = frame_floor(false, Some(fps), 60.0, true).unwrap();
            assert_eq!(ride(floor), uncapped, "the ride drawn at {fps} fps");
        }
    }

    /// Halfway round a quarter turn the model is still its own size, and a jump is shown where it
    /// lands.
    #[test]
    fn a_blend_turns_without_shrinking_and_does_not_slide_a_jump() {
        let v = |x, y, z| V3 { x, y, z };
        let a = M4::placement(v(0.0, 0.0, 0.0), v(0.0, 0.0, 1.0), v(0.0, 1.0, 0.0));
        let b = M4::placement(v(2.0, 0.0, 0.0), v(1.0, 0.0, 0.0), v(0.0, 1.0, 0.0));
        let half = Blend(0.5).at(a, b);
        assert_eq!(half.0[3][..3], [1.0, 0.0, 0.0]);
        for i in 0..3 {
            let len = v(half.0[i][0], half.0[i][1], half.0[i][2]).len();
            assert!((len - 1.0).abs() < 1e-5, "axis {i} is {len} long");
        }
        let far = M4::placement(v(SNAP + 1.0, 0.0, 0.0), v(1.0, 0.0, 0.0), v(0.0, 1.0, 0.0));
        assert_eq!(Blend(0.5).at(a, far), far);
        assert_eq!(Blend(0.0).at(a, b).0[3], a.0[3]);
    }

    /// P120: a rider lying still forty feet from a bike that turns a quarter round in a tick is drawn
    /// where they lie at every blend. In the bike's space they were pulled toward it, and a fast enough
    /// turn snapped some nodes and slid the rest.
    #[test]
    fn a_thrown_rider_stays_put_beside_a_tumbling_bike() {
        let v = |x, y, z| V3 { x, y, z };
        let bike_a = M4::placement(v(0.0, 10.0, 0.0), v(0.0, 0.0, 1.0), v(0.0, 1.0, 0.0));
        let bike_b = M4::placement(v(0.0, 10.0, 0.0), v(1.0, 0.0, 0.0), v(0.0, 1.0, 0.0));
        let lies = M4::placement(v(40.0, 0.0, 0.0), v(0.0, 0.0, 1.0), v(0.0, 1.0, 0.0));
        let in_space = |bike: M4| lies.mul(inverse(bike));
        let (a, b) = (vec![in_space(bike_a)], vec![in_space(bike_b)]);
        for k in 0..=10 {
            let by = Blend(k as f32 / 10.0);
            let bike = by.slide(bike_a, bike_b);
            let drawn = by.thrown(&a, bike_a, &b, bike_b, bike)[0].mul(bike);
            let off = place(&drawn).sub(place(&lies)).len();
            assert!(off < 1e-3, "at {}: drawn {off} ft from where the rider lies", by.0);
            let swung = by.pose(&a, &b)[0].mul(bike);
            if k == 5 {
                assert!(place(&swung).sub(place(&lies)).len() > 10.0, "the bike's-space blend no longer swings");
            }
        }
        // The affine inverse undoes a scaled placement too.
        let mut scaled = bike_b;
        for i in 0..3 {
            for c in 0..3 {
                scaled.0[i][c] *= 2.5;
            }
        }
        let round = scaled.mul(inverse(scaled));
        for i in 0..4 {
            for c in 0..4 {
                assert!((round.0[i][c] - M4::IDENTITY.0[i][c]).abs() < 1e-5, "{round:?}");
            }
        }
    }

    /// P120: riding however fast is not a cut, a put-back from a standstill is, and so is anything the
    /// simulation marks. The seat's three spots cut together.
    #[test]
    fn a_cut_is_a_jump_past_the_seats_own_speed() {
        let v = |z: f32| V3 { x: 0.0, y: 0.0, z };
        let spots = |z: f32| [v(z), v(z - 30.0), v(z + 5.0)];
        let mut cut = Cut::default();
        assert!(cut.cuts(spots(0.0), false), "nothing to blend from");
        // Fifty feet a tick, steadily: past [`SNAP`], and no jump once the speed is known.
        cut.before(spots(0.0));
        for t in 1..10 {
            cut.before(spots(50.0 * t as f32));
            assert!(!cut.cuts(spots(50.0 * (t + 1) as f32), false), "tick {t}");
        }
        assert!(cut.cuts(spots(550.0), true), "a put-back is a cut whatever the distance");
        // Standing still, then a put-back forty feet off.
        let mut cut = Cut::default();
        cut.before(spots(0.0));
        cut.before(spots(0.0));
        assert!(!cut.cuts(spots(0.0), false));
        assert!(cut.cuts(spots(40.0), false));
        // The camera alone jumping cuts the seat.
        let moved = [v(0.0), v(-30.0 + 40.0), v(5.0)];
        assert!(cut.cuts(moved, false));
    }

    /// P120: taking the ticks owed and the blend at one moment a frame, a ride at a steady speed is
    /// drawn exactly a tick behind the wall clock at every frame, at 45, 60 and 144 pictures a second,
    /// whatever the frames' own lengths: the blend never reaches 1 and the drawn spot never steps back.
    #[test]
    fn a_frames_moment_draws_a_steady_ride_a_tick_behind() {
        let start = Instant::now();
        for fps in [45.0f64, 60.0, 144.0] {
            let mut pacer = Pacer::new(TICK, start);
            // The spot after `n` ticks, at four feet a tick.
            let spot = |n: u64| 4.0 * n as f64;
            let (mut last, mut frame) = (f64::MIN, 0u32);
            while frame < (fps * 5.0) as u32 {
                // Uneven frames: every third one a third longer, as a frame that ran a tick is.
                let moment = start + Duration::from_secs_f64((frame as f64 + (frame % 3 == 0) as u8 as f64 / 3.0) / fps);
                frame += 1;
                while pacer.owed(moment) {
                    pacer.ran();
                }
                let Some(now) = pacer.ticks().checked_sub(1) else { continue };
                let f = pacer.blend(moment);
                assert!((0.0..1.0).contains(&f), "{fps} fps: blend {f}");
                let drawn = spot(now.saturating_sub(1)) + (spot(now) - spot(now.saturating_sub(1))) * f as f64;
                assert!(drawn >= last, "{fps} fps: drawn at {drawn}, back from {last}");
                last = drawn;
                if now >= 1 {
                    let wall = moment.duration_since(start).as_secs_f64() / TICK.as_secs_f64();
                    assert!((drawn - 4.0 * (wall - 1.0)).abs() < 1e-3, "{fps} fps: drawn at {drawn}, the clock says {}", 4.0 * (wall - 1.0));
                }
            }
        }
    }

    /// A knocked ball rolling (V126): drawn at blend 0.5 halfway between its two ticks' places,
    /// turned halfway with its axes kept whole, and a jump (a reset) drawn where it lands.
    #[test]
    fn a_rolling_prop_is_drawn_between_its_ticks() {
        let v = |x: f32, y: f32, z: f32| V3 { x, y, z };
        let at = |pos: V3, look: V3, up: V3| Placement { model: "ball".into(), pos, look, up };
        let (s, c) = (0.5f32.sin(), 0.5f32.cos());
        // A quarter-radian roll about x apart, and two feet down the hill.
        let before = at(v(10.0, 5.0, 20.0), v(0.0, 0.0, 1.0), v(0.0, 1.0, 0.0));
        let now = at(v(10.0, 4.0, 22.0), v(0.0, -s, c), v(0.0, c, s));
        let mid = Blend(0.5).placement(&before, &now);
        assert_eq!(mid.model, "ball");
        assert!(mid.pos.sub(v(10.0, 4.5, 21.0)).len() < 1e-5, "{:?}", mid.pos);
        let (s4, c4) = (0.25f32.sin(), 0.25f32.cos());
        let m = mid.transform();
        let row = |i: usize| v(m.0[i][0], m.0[i][1], m.0[i][2]);
        assert!(row(2).sub(v(0.0, -s4, c4)).len() < 1e-5, "{:?}", row(2));
        assert!(row(1).sub(v(0.0, c4, s4)).len() < 1e-5, "{:?}", row(1));
        // The ends are the two ticks.
        assert!(Blend(0.0).placement(&before, &now).pos.sub(before.pos).len() < 1e-6);
        assert!(Blend(1.0).placement(&before, &now).pos.sub(now.pos).len() < 1e-6);
        // Put back past SNAP: not slid across.
        let reset = at(v(10.0 + SNAP * 2.0, 5.0, 20.0), v(0.0, 0.0, 1.0), v(0.0, 1.0, 0.0));
        assert_eq!(Blend(0.5).placement(&now, &reset).pos, reset.pos);
    }

    /// Frame ends as the user's iPhone log has them (P340): a picture up every 16.7 ms refresh, the
    /// loop's end after it moved off it by 0-7 ms with each frame's work. `jitter(i)` is frame `i`'s.
    fn frame_ends(start: Instant, refresh: f64, frames: usize, jitter: impl Fn(usize) -> f64) -> Vec<Instant> {
        (0..frames).map(|i| start + Duration::from_secs_f64(i as f64 * refresh + 0.004 + jitter(i))).collect()
    }

    /// The steps between moments, in ms.
    fn steps(moments: &[Instant]) -> Vec<f64> {
        moments.windows(2).map(|w| w[1].duration_since(w[0]).as_secs_f64() * 1000.0).collect()
    }

    /// A cheap repeatable 0..1 for frame `i`.
    fn noise(i: usize) -> f64 {
        let x = (i as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15).rotate_left(17).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        (x >> 11) as f64 / (1u64 << 53) as f64
    }

    /// P340: frame ends that wander by the log's few ms make moments a whole refresh apart, so the
    /// picture moves by even steps on the even screen; the raw ends were 13-21 ms apart.
    #[test]
    fn a_phones_moments_keep_to_the_refresh() {
        let start = Instant::now();
        let r = 1.0 / 60.0;
        let ends = frame_ends(start, r, 600, |i| (noise(i) - 0.5) * 0.007);
        let raw = steps(&ends);
        let widest = raw.iter().cloned().fold(0.0, f64::max);
        let over = raw.iter().filter(|s| **s > 1000.0 * r + 0.05).count();
        assert!(widest > 19.0 && over > 200, "the frame ends are not the log's: widest {widest:.2} ms, {over} over 16.7");
        let mut clock = Refreshes::default();
        let moments: Vec<Instant> = ends.iter().map(|&now| clock.moment(now, Some(Duration::from_secs_f64(r)))).collect();
        let kept = steps(&moments[60..]);
        let (least, most) = kept.iter().fold((f64::MAX, 0.0f64), |(a, b), s| (a.min(*s), b.max(*s)));
        assert!(least > 16.3 && most < 17.05, "moments {least:.2}-{most:.2} ms apart");
        // And they stay with the wall clock.
        for (m, e) in moments.iter().zip(&ends) {
            assert!(signed(*m, *e).abs() < r, "a moment {:.2} ms off its frame's end", signed(*m, *e) * 1000.0);
        }
    }

    /// A refresh missed is a picture two refreshes on, and its moment is too; a refresh a little off
    /// its nominal rate never drifts the moments off the wall clock.
    #[test]
    fn a_phones_moments_follow_a_missed_refresh_and_a_drifting_one() {
        let start = Instant::now();
        let r = Duration::from_secs_f64(1.0 / 60.0);
        let mut ends = frame_ends(start, r.as_secs_f64(), 20, |i| (noise(i) - 0.5) * 0.004);
        for e in &mut ends[10..] {
            *e += r;
        }
        let mut clock = Refreshes::default();
        let moments: Vec<Instant> = ends.iter().map(|&now| clock.moment(now, Some(r))).collect();
        let s = steps(&moments);
        assert!((s[9] - 33.3).abs() < 0.6, "the missed refresh's step is {:.2} ms", s[9]);
        // A screen at 59.7 when it says 60, ten minutes of it.
        let true_r = 1.0 / 59.7;
        let ends = frame_ends(start, true_r, 36_000, |i| (noise(i) - 0.5) * 0.007);
        let mut clock = Refreshes::default();
        for (i, &now) in ends.iter().enumerate() {
            let m = clock.moment(now, Some(r));
            assert!(signed(m, now).abs() < r.as_secs_f64(), "frame {i}: {:.2} ms off", signed(m, now) * 1000.0);
        }
    }

    /// A stall or a frame with nothing to wait on: the moment comes back to the wall clock, and never
    /// goes back past the last one. A stall is so many refreshes missed: the moment lands on the
    /// refresh nearest the wall clock.
    #[test]
    fn a_phones_moments_take_up_a_stall_and_never_go_back() {
        let start = Instant::now();
        let r = Duration::from_secs_f64(1.0 / 60.0);
        let mut clock = Refreshes::default();
        assert_eq!(clock.moment(start, Some(r)), start);
        let late = start + Duration::from_millis(509);
        let after = clock.moment(late, Some(r));
        assert!(signed(after, late).abs() <= r.as_secs_f64() / 2.0, "{:.2} ms off after a stall", signed(after, late) * 1000.0);
        let mut last = after;
        for i in 1..50 {
            let m = clock.moment(late + Duration::from_micros(300 * i), Some(r));
            assert!(m >= last, "frame {i} went back");
            last = m;
        }
        // No refresh known: the wall clock as it is.
        let now = late + Duration::from_secs(1);
        assert_eq!(clock.moment(now, None), now);
    }
}

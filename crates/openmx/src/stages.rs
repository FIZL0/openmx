//! Where a frame's time goes (P47): the loop's stages, each charged the wall time since the stage
//! before it ended, and `--timings`' line a second of what each cost a frame on average.
//!
//! It is the shell's own stopwatch rather than a profiler's because the two questions it answers
//! are the shell's: which stage of *this* loop a slow frame spent its time in, on the machine the
//! complaint came from, with nothing installed; and whether a stage that should cost nothing after
//! the first frame — a file read, a texture decode — has started costing something again. Off by
//! default, and off it is one `Instant::now` a stage, which is nothing beside a frame.

use std::time::Duration;

use crate::clock::Instant;

/// The loop's stages, in the order a frame runs them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    /// The window's events and every seat's pad (P35's device scan among them).
    Input,
    /// The front end's pause, and the settings it saves.
    Menu,
    /// The fixed update: every seat's simulation (or online play's session).
    Sim,
    /// A world's streaming on the ride's thread (MD28): its tiles for the simulation, and its pieces'
    /// ground and props for the renderer as the riders come and go.
    Stream,
    /// The body's and the chassis' animation, and the chassis' skin.
    Animation,
    /// The follow cameras.
    Camera,
    /// Clearing the frame and drawing the sky.
    Sky,
    /// The ground.
    Ground,
    /// The scene's props, the machines and the riders, the riders' skin included.
    Scene,
    /// The overlay and the front end's art, and a split view's copy into the frame.
    Hud,
    /// Inside the GPU's frame (P342): the models it uploaded as it first saw them.
    Upload,
    /// Inside the GPU's frame (P342): its commands handed to the GPU.
    Submit,
    /// Inside the GPU's frame (P342): the window's wait for a picture to draw into and to show it, on
    /// a GPU still busy with the frames before.
    Wait,
    /// The frame onto the window: the GPU's frame, less what the stages above took of it, which is
    /// its encoding.
    Present,
    /// `--shot`'s file and the line a second.
    Log,
    /// Sleeping out the rest of a picture under `--draw-fps` (a headless ride's 60 a second). The
    /// ticks a frame runs are in `Input` to `Camera`, however many the wall clock owed it (P52).
    Pace,
    /// The iPhone's rest while the app is away (P397): its window waits up to 100 ms inside its draw
    /// for the app to come back, which is no frame's work.
    Away,
}

/// Every stage, for naming them in order.
pub const STAGES: [Stage; 17] = [
    Stage::Input,
    Stage::Menu,
    Stage::Sim,
    Stage::Stream,
    Stage::Animation,
    Stage::Camera,
    Stage::Sky,
    Stage::Ground,
    Stage::Scene,
    Stage::Hud,
    Stage::Upload,
    Stage::Submit,
    Stage::Wait,
    Stage::Present,
    Stage::Log,
    Stage::Pace,
    Stage::Away,
];

impl Stage {
    pub fn name(self) -> &'static str {
        match self {
            Stage::Input => "input",
            Stage::Menu => "menu",
            Stage::Sim => "sim",
            Stage::Stream => "stream",
            Stage::Animation => "anim",
            Stage::Camera => "camera",
            Stage::Sky => "sky",
            Stage::Ground => "ground",
            Stage::Scene => "scene",
            Stage::Hud => "hud",
            Stage::Upload => "upload",
            Stage::Submit => "submit",
            Stage::Wait => "wait",
            Stage::Present => "present",
            Stage::Log => "log",
            Stage::Pace => "pace",
            Stage::Away => "away",
        }
    }

    /// Whether the stage is the frame's work: all but [`Stage::Pace`] and [`Stage::Away`], which
    /// wait for the clock or for the app to come back.
    fn is_work(self) -> bool {
        !matches!(self, Stage::Pace | Stage::Away)
    }
}

/// The stopwatch: what each stage has cost since the last report, and how many frames that was.
pub struct Stages {
    spent: [Duration; STAGES.len()],
    /// Over the whole session, for the line it ends on.
    total: [Duration; STAGES.len()],
    frames: u32,
    total_frames: u32,
    last: Instant,
    /// This frame's stages so far, and the worst frame since the last report and over the session
    /// (MD28): an average a second hides the one frame a join costs.
    this: [Duration; STAGES.len()],
    worst: Worst,
    total_worst: Worst,
    /// The last frame, as a line, when its work went past [`OVER`] (MD28): which stages one slow
    /// frame spent it on, to say when it happened.
    slow: Option<String>,
    /// What each stage has cost since the last look at the ride's rate, and over how many frames
    /// (F125, [`Stages::slow_ride`]).
    rate: [Duration; STAGES.len()],
    rate_frames: u32,
    /// The slow seconds in a row so far.
    slow_for: u32,
}

/// The slowest frame's work — every stage but [`Stage::Pace`] and [`Stage::Away`] — and what it spent it on, and how many
/// frames' work went past a 60 Hz display's picture.
#[derive(Clone, Copy, Default)]
struct Worst {
    spent: [Duration; STAGES.len()],
    over: u32,
    /// Each stage's dearest frame, whichever frame that was.
    peak: [Duration; STAGES.len()],
}

impl Worst {
    fn work(spent: &[Duration; STAGES.len()]) -> Duration {
        STAGES.iter().zip(spent).filter(|(s, _)| s.is_work()).map(|(_, d)| *d).sum()
    }

    fn take(&mut self, frame: &[Duration; STAGES.len()]) {
        for (p, d) in self.peak.iter_mut().zip(frame) {
            *p = (*p).max(*d);
        }
        let work = Worst::work(frame);
        if work > OVER {
            self.over += 1;
        }
        if work > Worst::work(&self.spent) {
            self.spent = *frame;
        }
    }

    /// `worst 3.20 ms (ground 2.10, hud 0.80), 0 over 16.7`: the slowest frame, its two dearest stages.
    fn format(&self) -> String {
        let mut dear: Vec<(Stage, Duration)> = STAGES.iter().copied().zip(self.spent).filter(|(s, _)| s.is_work()).collect();
        dear.sort_by_key(|(_, d)| std::cmp::Reverse(*d));
        let ms = |d: Duration| d.as_secs_f64() * 1000.0;
        let parts: Vec<String> = dear.iter().take(2).map(|(s, d)| format!("{} {:.2}", s.name(), ms(*d))).collect();
        format!("worst {:.2} ms ({}), {} over {:.1}", ms(Worst::work(&self.spent)), parts.join(", "), self.over, ms(OVER))
    }

    /// `peaks: sim 2.10 ground 0.40 ...`: every stage's dearest frame but the pace's.
    fn peaks(&self) -> String {
        let parts: Vec<String> =
            STAGES.iter().zip(self.peak).filter(|(s, _)| s.is_work()).map(|(s, d)| format!("{} {:.2}", s.name(), d.as_secs_f64() * 1000.0)).collect();
        format!("peaks: {}", parts.join(" "))
    }
}

/// A 60 Hz display's picture: a frame whose work takes longer misses one.
pub const OVER: Duration = Duration::from_micros(16_667);

/// The pictures a second under which a ride is slow (F125).
pub const SLOW_FPS: f64 = 20.0;
/// A ride that stays slow is said again every this many slow seconds.
const SLOW_AGAIN: u32 = 10;

impl Default for Stages {
    fn default() -> Self {
        Stages::new()
    }
}

impl Stages {
    pub fn new() -> Stages {
        Stages {
            spent: [Duration::ZERO; STAGES.len()],
            total: [Duration::ZERO; STAGES.len()],
            frames: 0,
            total_frames: 0,
            last: Instant::now(),
            this: [Duration::ZERO; STAGES.len()],
            worst: Worst::default(),
            total_worst: Worst::default(),
            slow: None,
            rate: [Duration::ZERO; STAGES.len()],
            rate_frames: 0,
            slow_for: 0,
        }
    }

    /// Charge the time since the last mark to `stage`.
    pub fn mark(&mut self, stage: Stage) {
        let now = Instant::now();
        let i = STAGES.iter().position(|&s| s == stage).expect("every stage is listed");
        let d = now - self.last;
        self.spent[i] += d;
        self.total[i] += d;
        self.this[i] += d;
        self.last = now;
    }

    /// Charge the time since the last mark to no stage (P150): work that is not the ride's frame.
    pub fn skip(&mut self) {
        self.last = Instant::now();
    }

    /// Charge `d` of what `from` was charged to `to` instead: a stage measured inside another.
    pub fn shift(&mut self, from: Stage, to: Stage, d: Duration) {
        let [f, t] = [from, to].map(|s| STAGES.iter().position(|&x| x == s).expect("every stage is listed"));
        let d = d.min(self.this[f]);
        for spent in [&mut self.spent, &mut self.total, &mut self.this] {
            spent[f] -= d;
            spent[t] += d;
        }
    }

    /// One frame has ended.
    pub fn frame(&mut self) {
        self.frames += 1;
        self.total_frames += 1;
        self.worst.take(&self.this);
        self.total_worst.take(&self.this);
        self.slow = (Worst::work(&self.this) > OVER).then(|| Stages::format(&self.this, 1).replacen("ms a frame:", "slow frame, ms:", 1));
        for (r, d) in self.rate.iter_mut().zip(self.this) {
            *r += d;
        }
        self.rate_frames += 1;
        self.this = [Duration::ZERO; STAGES.len()];
    }

    /// Asked every frame, once a second of them: if their work alone held the ride under
    /// [`SLOW_FPS`], a line with the rate and the stages that took a millisecond a frame or more, the
    /// dearest first (F125). The waits that are no work (a frame limit, an app put away) make no
    /// ride slow. Said as the rate falls, then every [`SLOW_AGAIN`]th second it stays there.
    pub fn slow_ride(&mut self) -> Option<String> {
        let all: Duration = self.rate.iter().sum();
        if all < Duration::from_secs(1) {
            return None;
        }
        let spent = std::mem::replace(&mut self.rate, [Duration::ZERO; STAGES.len()]);
        let frames = f64::from(std::mem::take(&mut self.rate_frames).max(1));
        if frames / Worst::work(&spent).as_secs_f64() >= SLOW_FPS {
            self.slow_for = 0;
            return None;
        }
        self.slow_for += 1;
        if self.slow_for % SLOW_AGAIN != 1 {
            return None;
        }
        let mut dear: Vec<(Stage, f64)> = STAGES.iter().zip(spent).map(|(s, d)| (*s, d.as_secs_f64() * 1000.0 / frames)).filter(|(_, ms)| *ms >= 1.0).collect();
        dear.sort_by(|a, b| b.1.total_cmp(&a.1));
        let parts: Vec<String> = dear.iter().map(|(s, ms)| format!("{} {ms:.1}", s.name())).collect();
        Some(format!("slow ride: {:.1} fps, ms a frame: {}", frames / all.as_secs_f64(), parts.join(", ")))
    }

    /// The frame just ended, as a line, if its work went past [`OVER`].
    pub fn take_slow(&mut self) -> Option<String> {
        self.slow.take()
    }

    /// The slowest frame since the last [`Stages::worst_line`], and how many went over [`OVER`],
    /// and start again.
    pub fn worst_line(&mut self) -> String {
        std::mem::take(&mut self.worst).format()
    }

    /// The same over the whole session.
    pub fn session_worst(&self) -> String {
        format!("{}; {}", self.total_worst.format(), self.total_worst.peaks())
    }

    /// The milliseconds a frame each stage has cost since the last call, as one line, and start
    /// again.
    pub fn line(&mut self) -> String {
        let line = Stages::format(&self.spent, self.frames);
        self.spent = [Duration::ZERO; STAGES.len()];
        self.frames = 0;
        line
    }

    /// The phone's line a second (P324), shorter than [`Stages::line`] and [`Stages::worst_line`]
    /// together and starting both again: `ms a frame: sim 0.48 ground 0.83 present 5.78, all 7.40;
    /// worst …` — only the stages that cost a twentieth of a millisecond or more, since a log a
    /// phone sends is read a line a second for minutes.
    pub fn brief(&mut self) -> String {
        let frames = f64::from(self.frames.max(1));
        let mut parts = Vec::new();
        let mut sum = 0.0;
        for (stage, d) in STAGES.iter().zip(self.spent) {
            let ms = d.as_secs_f64() * 1000.0 / frames;
            sum += ms;
            if ms >= 0.05 {
                parts.push(format!("{} {ms:.2}", stage.name()));
            }
        }
        self.spent = [Duration::ZERO; STAGES.len()];
        self.frames = 0;
        format!("ms a frame: {}, all {sum:.2}; {}", parts.join(" "), self.worst_line())
    }

    /// The same line over the whole session.
    pub fn session(&self) -> String {
        Stages::format(&self.total, self.total_frames)
    }

    fn format(spent: &[Duration; STAGES.len()], frames: u32) -> String {
        let frames = frames.max(1) as f64;
        let mut line = String::from("ms a frame:");
        let mut sum = 0.0;
        for (stage, d) in STAGES.iter().zip(spent) {
            let ms = d.as_secs_f64() * 1000.0 / frames;
            sum += ms;
            line.push_str(&format!(" {} {ms:.2}", stage.name()));
        }
        line.push_str(&format!(", all {sum:.2}"));
        line
    }
}

/// Every byte this process has read so far, from any file, device or socket: `rchar` in
/// `/proc/self/io`. `None` where there is no such file.
pub fn bytes_read() -> Option<u64> {
    bytes_read_in("/proc/self/io")
}

/// The `rchar` count of one io file: `/proc/self/io` for the process, `/proc/thread-self/io` for
/// the calling thread alone.
fn bytes_read_in(file: &str) -> Option<u64> {
    let io = std::fs::read_to_string(file).ok()?;
    io.lines().find_map(|l| l.strip_prefix("rchar:")).and_then(|n| n.trim().parse().ok())
}

/// [`bytes_read`] as a mark to count from: the count the file showed plus the bytes this look at
/// it read, so a process that reads nothing in between is shown reading nothing (K79). The file's
/// text is one byte longer whenever any of its counters gains a digit, so the size of one look is no
/// guide to the next: the old mark took it for one and said "1 bytes read" of a ride that read none
/// whenever the load's reads ended just short of a power of ten.
pub fn bytes_read_mark() -> Option<u64> {
    bytes_read_mark_in("/proc/self/io")
}

/// [`bytes_read_mark`] of one io file, as [`bytes_read_in`].
fn bytes_read_mark_in(file: &str) -> Option<u64> {
    let io = std::fs::read_to_string(file).ok()?;
    mark_after(&io)
}

/// The mark [`bytes_read_mark`] makes of one read of `/proc/self/io`: its `rchar` is the count
/// before that read, which then read the whole text.
fn mark_after(io: &str) -> Option<u64> {
    let before: u64 = io.lines().find_map(|l| l.strip_prefix("rchar:")).and_then(|n| n.trim().parse().ok())?;
    Some(before + io.len() as u64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_names_every_stage_in_order_and_adds_them_up() {
        let mut s = Stages::new();
        s.spent[2] = Duration::from_millis(4);
        s.spent[7] = Duration::from_millis(6);
        s.frames = 2;
        let line = s.line();
        assert!(line.starts_with("ms a frame: input 0.00 menu 0.00 sim 2.00"), "{line}");
        assert!(line.contains(" ground 3.00 "), "{line}");
        assert!(line.ends_with(", all 5.00"), "{line}");
        // And it starts again.
        assert!(s.line().ends_with(", all 0.00"));
    }

    /// P324: the phone's line names only the stages that cost something, adds up all of them, and
    /// starts again.
    #[test]
    fn a_brief_line_names_the_stages_that_cost() {
        let mut s = Stages::new();
        s.spent[2] = Duration::from_millis(4);
        s.spent[0] = Duration::from_micros(40);
        s.frames = 2;
        let line = s.brief();
        assert!(line.starts_with("ms a frame: sim 2.00, all 2.02; worst "), "{line}");
        assert!(s.brief().starts_with("ms a frame: , all 0.00; "));
    }

    /// P397: the iPhone's away rest, shifted out of the present, is named on its own in the line
    /// and is no frame's work: neither the worst frame nor a slow one.
    #[test]
    fn an_away_rest_is_its_own_stage_and_no_work() {
        let mut s = Stages::new();
        let present = STAGES.iter().position(|&x| x == Stage::Present).unwrap();
        s.this[present] = Duration::from_millis(105);
        s.spent[present] = Duration::from_millis(105);
        s.total[present] = Duration::from_millis(105);
        s.shift(Stage::Present, Stage::Away, Duration::from_millis(100));
        s.frame();
        assert!(s.take_slow().is_none());
        let line = s.brief();
        assert!(line.starts_with("ms a frame: present 5.00 away 100.00, all 105.00; worst 5.00 ms (present 5.00, "), "{line}");
    }

    /// F125: a second of pictures under 20 a second is said once, with the stages that took the
    /// time, the dearest first; a fast second, and one slow only by its frame limit, are not.
    #[test]
    fn a_slow_ride_names_the_stages_that_took_the_time() {
        let mut s = Stages::new();
        let ride = |s: &mut Stages, frames: u32, spent: &[(Stage, u64)]| -> Vec<String> {
            let mut said = Vec::new();
            for _ in 0..frames {
                for &(stage, ms) in spent {
                    s.this[STAGES.iter().position(|&x| x == stage).unwrap()] = Duration::from_millis(ms);
                }
                s.frame();
                said.extend(s.slow_ride());
            }
            said
        };
        assert_eq!(ride(&mut s, 2, &[(Stage::Scene, 20), (Stage::Sim, 480)]), ["slow ride: 2.0 fps, ms a frame: sim 480.0, scene 20.0"]);
        assert!(ride(&mut s, 50, &[(Stage::Sim, 12), (Stage::Wait, 8)]).is_empty(), "50 fps");
        assert!(ride(&mut s, 10, &[(Stage::Sim, 10), (Stage::Pace, 90)]).is_empty(), "a 10 fps limit");
        // A ride that stays slow is said as it falls and every tenth second after, and a new fall at once.
        assert_eq!(ride(&mut s, 10 * 21, &[(Stage::Wait, 100)]).len(), 3);
        assert!(ride(&mut s, 50, &[(Stage::Sim, 20)]).is_empty());
        assert_eq!(ride(&mut s, 10, &[(Stage::Wait, 100)]).len(), 1);
    }

    /// K79: the mark is the count the text showed plus the text's own length, even where a counter
    /// in it is one byte longer than a look before.
    #[test]
    fn a_mark_counts_its_own_read_of_the_counters() {
        let io = "rchar: 999990\nwchar: 0\nsyscr: 99\nsyscw: 0\nread_bytes: 0\nwrite_bytes: 0\ncancelled_write_bytes: 0\n";
        assert_eq!(mark_after(io), Some(999_990 + io.len() as u64));
        assert_eq!(mark_after("wchar: 0\n"), None);
    }

    /// K79: a process that reads nothing between the mark and the next look is shown reading
    /// nothing, as the shell's ride after its first frame. Linux only. It reads this thread's own
    /// counters (`/proc/thread-self/io`), the same text as the process's, so the other tests'
    /// threads, whose reads all land in `/proc/self/io`, cannot come between the mark and the look
    /// (T50: under load they did, every one of 20 tries).
    #[cfg(target_os = "linux")]
    #[test]
    fn nothing_read_after_a_mark_reads_as_nothing() {
        const MINE: &str = "/proc/thread-self/io";
        for _ in 0..20 {
            let mark = bytes_read_mark_in(MINE).unwrap();
            assert_eq!(bytes_read_in(MINE).unwrap(), mark, "a look after a mark counted a read");
        }
    }
}

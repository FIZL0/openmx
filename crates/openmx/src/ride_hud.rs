//! The ride HUD (P121): `docs/hud-concept.html` drawn as vector shapes and our own type over each
//! view, sharp at any size on both paths.
//!
//! [`crate::overlay`] draws the original's HUD out of the disc's textures and bitmap fonts, which
//! are 640x448 pictures stretched to the frame and soft at 4K. This draws the same pieces at the
//! same places of the disc's layouts — the score bar where `stuntscoreoverlays.lyt` has it, the
//! trick pop-up where the Stunt movies play, the speedometer and the preload meter at
//! `speedometer.lyt`'s, the radar where `freestyleradar` sits — but as [`Sprite`]s of
//! [`crate::menu::ink`]'s shapes and type: Saira for the words, DSEG7 for the digital
//! speed. The GPU draws the sprites as they are; the software path rasters them into the view's
//! frame by the same rules ([`crate::menu::ink::raster`]), so the two are one picture.
//!
//! A view's layout is the disc's 640x448 scaled to fit the view (the smaller of its two ratios,
//! times the HUD scale), each piece held to its own corner as the disc's layouts hold them, so a
//! split view's HUD is that view's, shrunk with it.
//!
//! What moves with time — the trick pop-up's pop, its play-out, the score's flash on a bank and the
//! camera toast — is a [`Tracker`] a view, fed the rider's score card each frame.

use crate::menu::Speedometer;
use crate::menu::pads::{self, Buttons, Glyph, Style};
use crate::menu::ink::{self, Box4, Type, Weight};
use crate::menu::touch_room::Room;
use crate::overlay::{self, Activity, Blip, Gauges, Icon};
use crate::race_map;
use crate::vehicle::Machine;
use game_render::gpu::{Shape, Sprite};
use game_render::{Frame, Texture};
use game_sim::markers::{HOLD_MS, MAX_SLOTS, Pick};
use game_sim::input::Control;
use game_sim::score::Score;
use std::f32::consts::{FRAC_PI_2, TAU};
use std::time::Duration;

use crate::clock::Instant;

/// The layout's em: the concept's, a view's height over 45, at the disc's 448.
const EM: f32 = 448.0 / 45.0;

/// The original's trick text and preload charge, 255,153,0.
pub const ORANGE: [u8; 4] = [255, 153, 0, 255];
/// Its score text, 200,200,200.
pub const GREY: [u8; 4] = [200, 200, 200, 255];
/// The pop-up's ink once a combo is banked, and once it is lost. The original plays both out the
/// same way: its HUD listener answers a combo's end — landed or not — by setting the Stunt movie's
/// `Mode` to 1 and playing it, which shrinks the orange text away; nothing turns it green or red
/// (research/oracle.txt, P121, and a filmed recording2 playback: a land, a two-trick land and a
/// bail all stay 255,153,0 to the last frame). So both are the orange it was, and what tells them
/// apart is the "2 Stunt Combo Total" a landed chain of two or more holds up a second first.
pub const LAND_COLOUR: [u8; 4] = ORANGE;
pub const BAIL_COLOUR: [u8; 4] = ORANGE;
const OUTLINE: [u8; 4] = [0x2a, 0x12, 0x00, 255];
const MULT: [u8; 4] = [0xff, 0xd8, 0xa0, 255];
const CHALK: [u8; 4] = [0xf5, 0xf0, 0xe8, 255];
const BONE: [u8; 4] = [0xd8, 0xcf, 0xc2, 255];
const DUST: [u8; 4] = [0x9c, 0x8f, 0x80, 255];
const INK: [u8; 4] = [0x05, 0x03, 0x02, 255];
const WHITE: [u8; 4] = [255; 4];
/// The marker hold's bar once it has fired.
const FIRED: [u8; 4] = [0x5e, 0xe0, 0x5e, 255];
const MAROON: ([u8; 4], [u8; 4]) = ([0xb3, 0x1a, 0x23, 255], [0x5a, 0x07, 0x0c, 255]);
/// The Circle's ring.
const CIRCLE: [u8; 4] = [0xe0, 0x47, 0x3f, 255];
/// The Cross button's blue, for the join cue (P171).
const CROSS: [u8; 4] = [0x7c, 0xb2, 0xe8, 255];

const fn shade(a: u8) -> [u8; 4] {
    [0, 0, 0, a]
}

// ---- where things go, in the disc's 640x448 -------------------------------------------------------

/// The score bar (left, top, width, height) and where its darker label end stops: the original's.
const SCORE_BAR: Box4 = [14.0, 25.0, 168.0, 20.5];
const SCORE_LABEL_END: f32 = 82.0;
const SCORE_NUMBER: f32 = 90.0;
/// The lines under it, the rider's tag and MODIFIED: their left and the first one's baseline.
const UNDER_SCORE: (f32, f32) = (31.0, 58.0);
/// The Stunt and Stunt Combo movies' place: the pop-up's middle, low centre.
pub const TRICK_AT: (f32, f32) = (320.0, 373.0);
/// The radar's middle (the original's), its radius — where the original's marks stop — and the
/// concept's units a layout pixel is (its R of 86 to this).
const RADAR: (f32, f32) = overlay::RADAR_AT;
const RADAR_R: f32 = overlay::RADAR_RADIUS / 2.0;
const RK: f32 = RADAR_R / 86.0;
/// The dial's pivot (the original's), and the concept's units a layout pixel is: its 54-long
/// needle is the original's 40.4.
const PIVOT: (f32, f32) = (536.0, 357.0);
const DK: f32 = 0.75;
/// The prompts' foot.
const PROMPT_FOOT: f32 = 448.0 - 1.6 * EM;
/// The top-right column (the marker menu, the camera toast): its right edge and top.
const TOP_RIGHT: (f32, f32) = (640.0 - 3.2 * EM, 2.6 * EM);

/// How long a trick's name pops in, how long a banked chain's total holds before it plays out, and
/// how long the play-out takes: by eye off the filmed original, a name grows to full in about four
/// frames, the total stands about a second, and an ending shrinks and fades in about eight.
const POP: f32 = 0.15;
const HOLD: f32 = 1.0;
const OUT: f32 = 0.25;
/// What a name pops in from, and what the play-out shrinks to, over the full size.
const POP_FROM: f32 = 0.5;
const OUT_TO: f32 = 0.2;
/// How long the score flashes on a bank.
const FLASH: f32 = 0.7;
/// How long the camera toast stays, and the fade at its end: the original's info text's three
/// seconds (P68, [`overlay::INFO_SECONDS`]).
const TOAST: f32 = overlay::INFO_SECONDS;
const TOAST_FADE: f32 = 0.25;

// ---- what a view shows --------------------------------------------------------------------------

/// Another rider on the radar: where (`x`, `z`), and whether the game drives them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dot {
    pub at: [f32; 2],
    pub ai: bool,
}

/// The marker menu's state while it is up (P88, P94, P106, P107).
#[derive(Clone, Debug, PartialEq)]
pub struct Panel {
    pub pick: Pick,
    /// Each slot, whether it holds a marker: five, or more off the + (P139).
    pub filled: Vec<bool>,
    /// The spawn has a start to ride to for the machine up (P132, `hud::MarkerBar::home`). The spawn
    /// is its own entry before the slots (P135), drawn an `S` in a pale ring set apart from them; with
    /// no start it is drawn faint.
    pub home: bool,
    /// The spawn's Down has just cleared the markers (P135, `hud::MarkerBar::cleared`).
    pub cleared: bool,
    /// The other players in the ride, by seat, and their names where the lineup has them.
    pub others: Vec<(usize, Option<String>)>,
    /// How long a Down or Up hold has been down, in ms ([`game_sim::markers::holding`]).
    pub holding: u32,
    /// The machine whose set is up.
    pub machine: String,
}

impl Panel {
    /// Whether the + follows the last slot (P139): every slot set and fewer than [`MAX_SLOTS`].
    pub fn more(&self) -> bool {
        self.filled.len() < MAX_SLOTS && self.filled.iter().all(|&f| f)
    }
}

/// A challenge's start prompt: the activity, its name, what it asks, and how far a hold to start
/// it is, 0 to 1. The freestyle event is the one the port starts (P155).
#[derive(Clone, Debug, PartialEq)]
pub struct Challenge {
    pub activity: Activity,
    pub name: String,
    pub goal: String,
    pub hold: f32,
}

/// What one view's HUD is drawn from.
#[derive(Clone, Debug)]
pub struct Shown<'a> {
    /// The rider's speed, feet a second.
    pub speed: f32,
    pub gauges: &'a Gauges,
    /// The rider's ground position and the way it faces (`x`, `z`).
    pub own: [f32; 2],
    pub forward: [f32; 2],
    /// The other riders.
    pub riders: &'a [Dot],
    /// What the radar marks besides them.
    pub blips: &'a [Blip],
    /// The world the radar spans ([`overlay::radar_span`]).
    pub span: f32,
    /// The rider's name and number under the score.
    pub tag: Option<String>,
    /// The machine the switch prompt offers.
    pub offer: Option<Machine>,
    pub challenge: Option<Challenge>,
    pub markers: Option<Panel>,
    /// The HUD scale (1 is the disc's size) and whether the radar is drawn.
    pub scale: f32,
    pub minimap: bool,
    /// The map the rider is on, named in the radar, and the map that lies each way, N E S W,
    /// named inside the rim by its compass letter (MD42, MD46, `hud::MapNames::around`).
    pub map: Option<&'a str>,
    pub around: [Option<&'a str>; 4],
    /// Whether this view says how to join the ride (P171): a seat is free and a controller idle.
    pub join: bool,
    /// The freestyle event while one is on (P155).
    pub event: Option<EventShown>,
    /// The buttons this view's prompts draw (P281): its rider's controller's, under Button Icons;
    /// and the join cue's, a free controller's.
    pub buttons: Buttons,
    pub join_buttons: Buttons,
    /// Whether the Show FPS line is up over the frame: with the touch pad up the meters stand under
    /// it in the top right, and in its place without it (P323).
    pub fps: bool,
    /// The race's lap and place while one is on (P327).
    pub race: Option<RaceShown>,
    /// The race's map (B88), drawn in the radar's place while a race on a track that has one is on.
    pub race_map: Option<race_map::Shown<'a>>,
}

/// A race's readouts as a view shows them (P327): the lap of the laps and the place of the riders,
/// `None` where the simulation does not count them yet (S13c, S13d) and drawn as dashes.
#[derive(Clone, Debug, PartialEq)]
pub struct RaceShown {
    pub lap: Option<u32>,
    pub laps: u32,
    pub place: Option<u32>,
    pub riders: u32,
    /// The laps the view's card has run, which the flags go by (P328).
    pub run: u32,
    /// The seconds the 30 second board has been up (P375): from the start's lights to the drop,
    /// `None` outside them (`race_start::board_up`).
    pub board: Option<f32>,
    /// The warning up over the view's rider (B86): off the track, or riding the wrong way.
    pub warning: Option<RaceWarning>,
    /// The countdown and the arrow back to the track beside the off-track warning (P403).
    pub off: Option<OffTrackShown>,
}

/// What the race's HUD shows with its "Off Track" warning (P403), as the original's motocross bike
/// shows it off its score card's notices (SLUS-20767): the arrow back to the track, which the
/// off-track warning's slot (`0x0027f240`) turns on and aims along the card's way back to the track
/// while the warning is up; and the countdown, which the off-track nag's slot (`0x002814d0`) writes
/// into the `OffTrackCountdown` text of `racingoverlays.lyt` while the rider is off the track, in
/// any race but practice, and which the warning's slot hides with the warning.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OffTrackShown {
    /// The countdown's number, 5 down to 1 ([`off_count`]); `None` hides it.
    pub count: Option<u8>,
    /// Where the arrow points: the way back to the track, in radians clockwise on the screen off
    /// straight ahead into the view (0 ahead, `π/2` right, `±π` back at the viewer); `None` hides it.
    pub back: Option<f32>,
}

impl OffTrackShown {
    /// What a race of `kind` ([`game_sim::race::race_kind`]) shows over `card`, the view looking
    /// `look` along the ground (`x`, `z`): nothing unless the card's off-track warning is up
    /// ([`RaceWarning::of`]); then the arrow along the card's way back ([`RaceCard::to_track`]), and
    /// the countdown off its off-track clock while it is off the track and the clock runs, but in
    /// practice.
    ///
    /// [`RaceCard::to_track`]: game_sim::race::RaceCard::to_track
    pub fn of(card: &game_sim::race::RaceCard, kind: i32, look: [f32; 2]) -> Option<OffTrackShown> {
        if RaceWarning::of(&card.lap) != Some(RaceWarning::OffTrack) {
            return None;
        }
        // A clock at 0 off the track is the frame of the put-back (the race sets it back as it tells
        // the bike), which the original's nag, a second apart, never shows.
        let racing = kind != game_sim::race::race_kind::PRACTICE && card.lap.on_track == 0 && card.lap.off_track.0 > 0.0;
        let count = if racing { off_count(card.lap.off_track.0) } else { None };
        let to = [card.to_track.x(), card.to_track.z()];
        let back = (to != [0.0, 0.0] && look != [0.0, 0.0]).then(|| {
            let a = overlay::bearing(to[0], to[1]) - overlay::bearing(look[0], look[1]);
            (a + std::f32::consts::PI).rem_euclid(TAU) - std::f32::consts::PI
        });
        Some(OffTrackShown { count, back })
    }
}

/// The off-track countdown's number after `off` seconds off the track (P403): 5 for the first
/// second, down to 1 for the fifth, and none past it — the nag's slot (`0x002814d0`) writes "5" up
/// to 1 s, "4" up to 2 s, and so on, and hides the text past 5 s.
pub fn off_count(off: f32) -> Option<u8> {
    match off {
        f if f <= 1.0 => Some(5),
        f if f <= 2.0 => Some(4),
        f if f <= 3.0 => Some(3),
        f if f <= 4.0 => Some(2),
        f if f <= 5.0 => Some(1),
        _ => None,
    }
}

/// The warning the race's HUD puts up while the view's rider is off the track or rides the wrong
/// way (B86). The original's motocross bike hears its score card's notices (SLUS-20767: the off-track
/// warning's at `0x0027f240`, the wrong-way warning's at `0x0027f430`) and writes one line into the
/// `OffTrackWarning` text of `racingoverlays.lyt`: "Off Track" while the card's off-track warning is
/// up, else "Wrong Way!" while its wrong-way warning is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RaceWarning {
    OffTrack,
    WrongWay,
}

impl RaceWarning {
    /// The warning a card's flags put up: the off-track warning over the wrong-way one, and none on
    /// a card that is out of the race (its warnings are no longer run, so its flags stand still).
    pub fn of(card: &game_sim::race::LapCard) -> Option<RaceWarning> {
        use game_sim::race::{card_flags, race_card_flags};
        let f = card.flags;
        if f & (card_flags::OUT | race_card_flags::OUT_OF_TIME) != 0 {
            None
        } else if f & race_card_flags::OFF_WARNING != 0 {
            Some(RaceWarning::OffTrack)
        } else if f & race_card_flags::WRONG_WAY != 0 {
            Some(RaceWarning::WrongWay)
        } else {
            None
        }
    }

    /// The words, as the original writes them.
    pub fn text(self) -> &'static str {
        match self {
            RaceWarning::OffTrack => "Off Track",
            RaceWarning::WrongWay => "Wrong Way!",
        }
    }
}

/// The flag the race's HUD waves at a counted lap (P328): white as the last lap starts, checkered
/// as the laps are run. The original's race overlay watches its rider's card and, on a lap counted,
/// waves the one that fits for 4 s (its 10 s clock hides both under 6).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RaceFlag {
    White,
    Checkered,
}

/// How long a race flag waves.
pub const FLAG_UP: f32 = 4.0;

impl RaceFlag {
    /// The flag a card waves when its laps run reach `run` of `laps`, if any.
    pub fn at(run: u32, laps: u32) -> Option<RaceFlag> {
        if run == laps {
            Some(RaceFlag::Checkered)
        } else if run + 1 == laps {
            Some(RaceFlag::White)
        } else {
            None
        }
    }
}

impl RaceShown {
    /// The two readouts' words: `LAP 1/3`, `POS 2/4`, with a dash for a number not counted.
    pub fn words(&self) -> [String; 2] {
        let n = |v: Option<u32>| v.map_or_else(|| "-".to_string(), |v| v.to_string());
        [format!("LAP {}/{}", n(self.lap), self.laps), format!("POS {}/{}", n(self.place), self.riders)]
    }
}

/// The freestyle event as a view shows it (P155): [`EventShown::of`] off the ride's event and the
/// view's rider.
#[derive(Clone, Debug, PartialEq)]
pub struct EventShown {
    /// The track's target.
    pub target: i32,
    /// The countdown's number, 3 to 1, while it counts; 0 is its "GO!", up for the clock's first
    /// second.
    pub countdown: Option<u32>,
    /// Seconds left on the rider's clock while it runs.
    pub left: Option<f32>,
    /// The last-seconds warning is up.
    pub warning: bool,
    /// The target is reached.
    pub reached: bool,
    /// The rider's end: the verdict, the event's points and the freeride total with them put back.
    pub verdict: Option<(game_sim::event::Verdict, i32, i32)>,
}

impl EventShown {
    /// What `seat` of the ride's `event` shows, its card `card`; `None` with no competition on or a
    /// rider who is not in it.
    pub fn of(event: &game_sim::event::Event, seat: usize, card: &Score) -> Option<EventShown> {
        let c = event.on.as_ref()?;
        let s = c.seats.get(seat)?;
        let countdown = if c.counting {
            Some(3u32.saturating_sub(c.elapsed.0.max(0.0) as u32).max(1))
        } else if c.running && c.clock.0 < 1.0 {
            Some(0)
        } else {
            None
        };
        let verdict = event.verdicts.get(seat).copied().flatten().map(|(v, profile)| (v, profile.wrapping_sub(s.saved), card.total.0 as i32));
        Some(EventShown {
            target: c.target,
            countdown,
            left: (c.running && verdict.is_none()).then_some(s.left.0),
            warning: s.warning,
            reached: s.reached,
            verdict,
        })
    }
}

/// The speed the speedometer reads off its rider (P182): the ridden speed, and 0 while the rider is
/// down. The original's readout drops to 0 on the wreck's tick and stays there until the put-back
/// (S109's run2.mp4, 29.6–33.6 s); the port's target block follows the tumbling wreck body then
/// ([`crate::chase::wrecked`]), which is the camera's and not the HUD's.
pub fn speed_shown(speed: f32, down: bool) -> f32 {
    if down { 0.0 } else { speed }
}

/// The clock as the event's HUD spells it, `M:SS`, a second shown until it has gone.
pub fn clock_text(left: f32) -> String {
    let s = left.max(0.0).ceil() as u32;
    format!("{}:{:02}", s / 60, s % 60)
}

/// What a verdict says.
pub fn verdict_text(v: game_sim::event::Verdict) -> &'static str {
    match v {
        game_sim::event::Verdict::Win => "YOU WIN",
        game_sim::event::Verdict::Lose => "YOU LOSE",
        game_sim::event::Verdict::Tie => "TIE",
    }
}

/// The announcer's line when the target is reached.
pub const REACHED_TEXT: &str = "TARGET REACHED!";
/// How long it stays up, seconds.
const REACHED_UP: f32 = 3.0;

// ---- what moves with time -------------------------------------------------------------------------

/// How a combo ended.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Out {
    landed: bool,
    at: Instant,
    banked: f32,
    /// How many tricks the combo held: a landed chain of two or more shows its total first.
    tricks: usize,
}

impl Out {
    /// Whether the original's "N Stunt Combo Total" stands before the play-out.
    fn totals(self) -> bool {
        self.landed && self.tricks >= 2
    }
}

/// One view's HUD over time: the trick pop-up off the rider's score card, the score's flash and the
/// camera toast.
#[derive(Clone, Debug, Default)]
pub struct Tracker {
    /// The combo on screen: its nodes' ids and names, oldest first, and its points.
    ids: Vec<u8>,
    names: Vec<String>,
    points: f32,
    /// When its newest node came.
    popped: Option<Instant>,
    out: Option<Out>,
    /// The banked total last frame.
    total: Option<f32>,
    flashed: Option<Instant>,
    camera: Option<(String, Instant)>,
    /// A camera has been noted: the first, the ride's start, is not a change to show.
    camera_seen: bool,
    /// The newest node's points as the card last held them, and whether a backflip was coming round
    /// under it: what the original's Stunt movie writes (P68).
    newest_points: f32,
    flipping: bool,
    /// The event's target was reached at the last frame, and when it was (P155).
    reached: bool,
    reached_at: Option<Instant>,
    /// The laps the race's card had run at the last frame, and the flag waved at the last count
    /// with when (P328).
    race_run: u32,
    race_flag: Option<(RaceFlag, Instant)>,
}

/// The pop-up as it stands.
#[derive(Clone, Debug, PartialEq)]
pub struct Popup {
    /// The chain's entries, oldest first, repeats folded ([`folded`]).
    pub names: Vec<String>,
    pub points: String,
    /// The combo's length, shown beside the points from two on.
    pub mult: Option<usize>,
    /// `Some(true)` banked, `Some(false)` lost, `None` still going.
    pub outcome: Option<bool>,
    pub colour: [u8; 4],
    /// The whole pop-up's scale and alpha (its play-out), and the newest name's and the points' own
    /// (their pop in).
    pub scale: f32,
    pub alpha: f32,
    pub newest: (f32, f32),
}

/// The chain as the pop-up spells it: a trick done again straight after itself is one entry with its
/// count, `Backflip x2`, and the count grows in as a new name would. Only back-to-back repeats fold, so
/// a broken run keeps its order (`Backflip + Can Can + Backflip`). The original draws no chain at all —
/// only the newest name, over its points and the combo's `X n` — so this is ours; the score's nodes
/// and the multiplier still count every trick.
pub fn folded(names: &[String]) -> Vec<String> {
    let mut runs: Vec<(&String, usize)> = Vec::new();
    for n in names {
        match runs.last_mut() {
            Some((last, count)) if *last == n => *count += 1,
            _ => runs.push((n, 1)),
        }
    }
    runs.into_iter().map(|(n, count)| if count > 1 { format!("{n} x{count}") } else { n.clone() }).collect()
}

fn since(now: Instant, then: Instant) -> f32 {
    now.saturating_duration_since(then).as_secs_f32()
}

impl Tracker {
    /// A frame of the rider's `score`, `name` naming a node's id as the HUD does.
    pub fn update(&mut self, now: Instant, score: &Score, name: impl Fn(u8) -> String) {
        let total = score.total.0;
        let banked = self.total.map_or(0.0, |t| total - t);
        if banked > 0.0 {
            self.flashed = Some(now);
        }
        self.total = Some(total);
        if score.combo && !score.nodes.is_empty() {
            let ids: Vec<u8> = score.nodes.iter().rev().map(|n| n.id).collect();
            let same = self.out.is_none() && ids.len() >= self.ids.len() && ids[..self.ids.len()] == self.ids[..];
            if !same {
                self.ids.clear();
                self.out = None;
            }
            if ids.len() > self.ids.len() {
                self.popped = Some(now);
            }
            self.names = ids.iter().map(|&i| name(i)).collect();
            self.ids = ids;
            self.points = score.nodes.iter().map(|n| n.points.0).sum();
            let head = &score.nodes[0];
            self.newest_points = head.points.0;
            self.flipping = score.flip != 0 && head.id != game_sim::score::BACKFLIP;
        } else if !self.ids.is_empty() && self.out.is_none() && score.settling.0 <= 0.0 {
            // A landing's bank waiting out the crash lockout (P243) is neither yet: the chain stays
            // up as it was until the points go on the total, or a crash takes them and it is lost.
            self.out = Some(Out { landed: banked > 0.0, at: now, banked, tricks: self.ids.len() });
        }
        if let Some(o) = self.out
            && since(now, o.at) >= Tracker::length(o)
        {
            self.ids.clear();
            self.names.clear();
            self.out = None;
        }
    }

    /// How long an ended combo stays: a landed chain holds its total first.
    fn length(o: Out) -> f32 {
        if o.totals() { HOLD + OUT } else { OUT }
    }

    /// A frame of the freestyle event (P155): when its target was reached, for the announcer's line.
    pub fn note_event(&mut self, now: Instant, event: Option<&EventShown>) {
        let reached = event.is_some_and(|e| e.reached);
        if reached && !self.reached {
            self.reached_at = Some(now);
        }
        if event.is_none() {
            self.reached_at = None;
        }
        self.reached = reached;
    }

    /// A frame of the race (P328): a lap counted on the view's card waves the flag it fits, and a
    /// count that fits none takes the last one down, as the original's overlay does.
    pub fn note_race(&mut self, now: Instant, race: Option<&RaceShown>) {
        let Some(r) = race else {
            (self.race_run, self.race_flag) = (0, None);
            return;
        };
        if r.run > self.race_run {
            self.race_flag = RaceFlag::at(r.run, r.laps).map(|f| (f, now));
        }
        self.race_run = r.run;
    }

    /// The race flag waving at `now` and how long it has waved.
    pub fn race_flag(&self, now: Instant) -> Option<(RaceFlag, f32)> {
        self.race_flag.map(|(f, at)| (f, since(now, at))).filter(|&(_, t)| t < FLAG_UP)
    }

    /// Whether the announcer's target line is up at `now`.
    pub fn reached_line(&self, now: Instant) -> bool {
        self.reached_at.is_some_and(|t| since(now, t) < REACHED_UP)
    }

    /// A camera preset `name` came up.
    pub fn note_camera(&mut self, now: Instant, name: &str) {
        if self.camera_seen {
            self.camera = Some((name.to_string(), now));
        }
        self.camera_seen = true;
    }

    /// The pop-up at `now`, if there is one.
    pub fn popup(&self, now: Instant) -> Option<Popup> {
        if self.names.is_empty() {
            return None;
        }
        let popped = |at: Option<Instant>| {
            let pop = at.map_or(1.0, |p| (since(now, p) / POP).clamp(0.0, 1.0));
            let ease = 1.0 - (1.0 - pop).powi(3);
            (POP_FROM + (1.0 - POP_FROM) * ease, 0.1 + 0.9 * pop)
        };
        let n = self.names.len();
        let colour = |landed| if landed { LAND_COLOUR } else { BAIL_COLOUR };
        let (names, points, mult, outcome, colour, out, newest) = match self.out {
            None => (folded(&self.names), grouped(self.points), (n >= 2).then_some(n), None, ORANGE, 0.0, popped(self.popped)),
            // A landed chain's total pops in where the chain was, stands, then plays out.
            Some(o) if o.totals() => {
                let t = ((since(now, o.at) - HOLD) / OUT).clamp(0.0, 1.0);
                let total = vec![format!("{} Stunt Combo Total", o.tricks)];
                (total, grouped(o.banked), None, Some(true), colour(true), t, popped(Some(o.at)))
            }
            Some(o) => {
                let t = (since(now, o.at) / OUT).clamp(0.0, 1.0);
                (folded(&self.names), grouped(self.points), (n >= 2).then_some(n), Some(o.landed), colour(o.landed), t, (1.0, 1.0))
            }
        };
        Some(Popup { names, points, mult, outcome, colour, scale: 1.0 - (1.0 - OUT_TO) * out, alpha: 1.0 - out, newest })
    }

    /// What the original's HUD pops up at `now` (P68): its Stunt movie and its info text.
    ///
    /// The movie says what the original's text setter writes — the newest trick's name (after
    /// `BackFlip + ` while a flip comes round under it) over [`overlay::stunt_points`], or a landed
    /// chain's [`overlay::combo_total`] over the banked points — and moves as [`Tracker::popup`]
    /// does: the newest name pops in, an ended combo plays out. The info text is the camera toast.
    /// The original's HUD left the shell in P170; this stays for its drawing in `overlay.rs`.
    #[allow(dead_code)]
    pub fn pops(&self, now: Instant) -> overlay::Pops {
        let stunt = self.popup(now).map(|p| {
            let n = self.ids.len();
            let (name, points) = match self.out {
                Some(o) if o.totals() => (overlay::combo_total(o.tricks), (o.banked.max(0.0) as i32).to_string()),
                _ => {
                    let newest = self.names.last().map_or("", String::as_str);
                    (overlay::stunt_name(newest, self.flipping), overlay::stunt_points(self.newest_points, n))
                }
            };
            overlay::Stunt { name, points, scale: p.scale, alpha: p.alpha, newest: p.newest }
        });
        let info = self.toast(now).map(|(text, alpha)| overlay::Info { text: text.to_string(), alpha });
        overlay::Pops { stunt, info }
    }

    /// How far the score's flash is through, 0 at the bank to 1 when it is gone.
    fn flash(&self, now: Instant) -> Option<f32> {
        self.flashed.map(|f| since(now, f) / FLASH).filter(|k| *k < 1.0)
    }

    /// The camera toast and its alpha.
    fn toast(&self, now: Instant) -> Option<(&str, f32)> {
        let (name, at) = self.camera.as_ref()?;
        let t = since(now, *at);
        (t < TOAST).then(|| (name.as_str(), ((TOAST - t) / TOAST_FADE).min(1.0)))
    }
}

/// A count with thousands grouped, as the concept prints it: `128,450`.
pub fn grouped(points: f32) -> String {
    let digits = (points.max(0.0) as u64).to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// What the marker menu's label says: the slot and whether it holds a marker, or the player.
pub fn panel_label(p: &Panel) -> (String, String) {
    match p.pick {
        Pick::Spawn if p.cleared => ("Cleared".into(), "every marker".into()),
        Pick::Spawn => ("Spawn".into(), String::new()),
        Pick::Slot(s) => (format!("Marker {}", s + 1), if p.filled.get(s).copied().unwrap_or(false) { "set" } else { "empty" }.into()),
        // The + (P139): the slot a Down on it adds.
        Pick::More => (format!("Marker {}", p.filled.len() + 1), "new".into()),
        Pick::Player(seat) => {
            let name = p.others.iter().find(|(o, _)| *o == seat).and_then(|(_, n)| n.clone()).filter(|n| !n.trim().is_empty());
            match name {
                Some(n) => (format!("to {n}"), format!("P{}", seat + 1)),
                None => (format!("to P{}", seat + 1), String::new()),
            }
        }
    }
}

// ---- what was drawn where, for the tests ----------------------------------------------------------

/// A line of type as drawn: its text, its box in frame pixels (left, top, right, bottom) and colour.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Line {
    pub text: String,
    pub rect: [f32; 4],
    pub colour: [u8; 4],
}

/// The marker menu as drawn.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PanelDrawn {
    pub rect: [f32; 4],
    /// The spawn's middle, radius and whether it is selected (P135).
    pub spawn: ([f32; 2], f32, bool),
    /// Each slot drawn — from [`PanelDrawn::first`] on — its middle, radius, whether it is selected
    /// and whether it holds a marker.
    pub slots: Vec<([f32; 2], f32, bool, bool)>,
    /// The first of the row's entries drawn (the slots, the +, the players, in order): past 0 when
    /// the row has scrolled (P139), and while it is a slot, the first slot drawn.
    pub first: usize,
    /// The + after the last slot while it is there and in view: its middle, radius and whether it is
    /// selected.
    pub more: Option<([f32; 2], f32, bool)>,
    /// Whether an arrow says there is more off the row's left, and off its right.
    pub arrows: [bool; 2],
    /// Each other player's pill: their seat, whether it is selected, its box.
    pub players: Vec<(usize, bool, [f32; 4])>,
    pub label: String,
    /// The hold bar's fill, 0 to 1, and whether it has fired.
    pub hold: f32,
    pub fired: bool,
}

/// What [`sprites`] put where, in frame pixels.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Drawn {
    /// Layout pixels to frame pixels.
    pub scale: f32,
    pub score_bar: [f32; 4],
    pub score: Line,
    pub flash: bool,
    pub under_score: Vec<Line>,
    pub trick: Option<(Popup, Vec<Line>)>,
    /// The digital speed, in DSEG7.
    pub speed: Option<Line>,
    /// The dial: its pivot, the needle's angle (degrees anticlockwise off up) and the odometer's text.
    pub dial: Option<([f32; 2], f32, Option<String>)>,
    pub meter: Option<[f32; 4]>,
    pub preload: Option<f32>,
    /// The radar's middle and radius, its compass letters, the riders' dots (index, place, colour)
    /// and the icons.
    pub radar: Option<([f32; 2], f32)>,
    /// The race map in its place (B88): the box its picture fills (left, top, right, bottom), and
    /// each rider's icon's middle and colour, AI riders first and the first human last.
    pub race_map: Option<[f32; 4]>,
    pub race_dots: Vec<([f32; 2], [u8; 4])>,
    pub compass: Vec<(char, [f32; 2])>,
    /// The map's name in the radar, and each neighbour's inside the rim by its compass letter (MD42, MD46).
    pub map: Option<Line>,
    pub around: Vec<(char, Line)>,
    pub dots: Vec<(usize, [f32; 2], [u8; 4])>,
    pub icons: Vec<(Icon, [f32; 2])>,
    pub prompts: Vec<Line>,
    pub markers: Option<PanelDrawn>,
    pub camera: Option<Line>,
    /// The join cue (P171).
    pub join: Option<Line>,
    /// The freestyle event's lines (P155): the target, the countdown or the clock, the announcer's
    /// line and the verdict, as drawn.
    pub event: Vec<Line>,
    /// The race's lap and place (P327), as drawn.
    pub race: Vec<Line>,
    /// The race's warning (B86), as drawn.
    pub warning: Option<(RaceWarning, Line)>,
    /// The off-track countdown (P403), as drawn.
    pub off_count: Option<Line>,
    /// The arrow back to the track (P403): its turn (radians clockwise off straight ahead) and the
    /// box its top face fills (left, top, right, bottom, frame pixels).
    pub arrow: Option<(f32, [f32; 4])>,
    /// The race's flag (P328) and the box its cloth and pole fill.
    pub flag: Option<(RaceFlag, [f32; 4])>,
    /// The 30 second board (P375): its pivot, its scale, its turn (degrees anticlockwise) and the box
    /// its corners fill.
    pub board: Option<([f32; 2], f32, f32, [f32; 4])>,
}

// ---- the pen --------------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq)]
enum Corner {
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
    Bottom,
    Top,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Face {
    Words,
    Digits,
}

struct Pen<'a> {
    out: &'a mut Vec<Sprite>,
    /// The view in the frame: left, top, width, height.
    view: [f32; 4],
    s: f32,
    /// Where [`ink::ink`]'s atlas is among the pictures; [`ink::digits`]' is the next.
    base: usize,
    corner: Corner,
    /// What every tint's alpha is multiplied by.
    alpha: f32,
}

impl Pen<'_> {
    /// A layout point, held to the pen's corner, in frame pixels.
    fn px(&self, (x, y): (f32, f32)) -> [f32; 2] {
        let [vx, vy, w, h] = self.view;
        let (lw, lh) = overlay::LAYOUT;
        let s = self.s;
        match self.corner {
            Corner::TopLeft => [vx + x * s, vy + y * s],
            Corner::TopRight => [vx + w - (lw - x) * s, vy + y * s],
            Corner::BottomLeft => [vx + x * s, vy + h - (lh - y) * s],
            Corner::BottomRight => [vx + w - (lw - x) * s, vy + h - (lh - y) * s],
            Corner::Bottom => [vx + w / 2.0 + (x - lw / 2.0) * s, vy + h - (lh - y) * s],
            Corner::Top => [vx + w / 2.0 + (x - lw / 2.0) * s, vy + y * s],
        }
    }

    fn rect(&self, b: Box4) -> Box4 {
        let [x, y] = self.px((b[0], b[1]));
        [x, y, b[2] * self.s, b[3] * self.s]
    }

    fn tint(&self, c: [u8; 4]) -> [u8; 4] {
        [c[0], c[1], c[2], (c[3] as f32 * self.alpha).round() as u8]
    }

    fn round(&mut self, b: Box4, radius: f32, top: [u8; 4], bottom: [u8; 4]) {
        let (t, bt) = (self.tint(top), self.tint(bottom));
        ink::round(self.out, self.rect(b), radius * self.s, t, bt);
    }

    fn ring(&mut self, b: Box4, radius: f32, width: f32, colour: [u8; 4]) {
        let c = self.tint(colour);
        ink::ring(self.out, self.rect(b), radius * self.s, width * self.s, c);
    }

    fn disc(&mut self, (x, y): (f32, f32), r: f32, colour: [u8; 4]) {
        self.round([x - r, y - r, 2.0 * r, 2.0 * r], r, colour, colour);
    }

    fn circle(&mut self, (x, y): (f32, f32), r: f32, width: f32, colour: [u8; 4]) {
        self.ring([x - r, y - r, 2.0 * r, 2.0 * r], r, width, colour);
    }

    fn bar(&mut self, a: (f32, f32), b: (f32, f32), half: f32, tip_half: f32, colour: [u8; 4]) {
        let c = self.tint(colour);
        ink::bar(self.out, self.px(a), self.px(b), half * self.s, tip_half * self.s, c);
    }

    /// A stadium `b`, `left` up to `split` (layout x) and `right` from there.
    fn capsule(&mut self, b: Box4, left: [u8; 4], split: f32, right: [u8; 4]) {
        let [x, y, w, h] = self.rect(b);
        let at = (split - b[0]) * self.s;
        let (x0, y0, x1, y1) = (x - 1.0, y - 1.0, x + w + 1.0, y + h + 1.0);
        let shape = Shape::Capsule { size: [w, h], split: at, right: self.tint(right) };
        self.out.push(Sprite {
            corners: [[x0, y0], [x1, y0], [x1, y1], [x0, y1]],
            uv: [[0.0; 2]; 4],
            local: [[-1.0, -1.0], [w + 1.0, -1.0], [w + 1.0, h + 1.0], [-1.0, h + 1.0]],
            clamp: [0.0; 4],
            image: None,
            tint: self.tint(left),
            shape,
        });
    }

    fn face(face: Face) -> &'static Type {
        match face {
            Face::Words => ink::ink(),
            Face::Digits => ink::digits(),
        }
    }

    fn measure(face: Face, w: Weight, text: &str, size: f32) -> f32 {
        Pen::face(face).measure(w, text, size)
    }

    /// How far a line's capitals (or digits) stand above its baseline at `size`.
    fn cap(face: Face, size: f32) -> f32 {
        let c = if face == Face::Digits { '8' } else { 'H' };
        Pen::face(face).top(Weight::Heavy, c) * size
    }

    /// `text` from `x` on the baseline `y`, all in layout pixels; its box in frame pixels.
    #[allow(clippy::too_many_arguments)]
    fn text(&mut self, face: Face, w: Weight, text: &str, (x, y): (f32, f32), size: f32, slant: f32, colour: [u8; 4]) -> [f32; 4] {
        let [px, py] = self.px((x, y));
        let image = self.base + (face == Face::Digits) as usize;
        let c = self.tint(colour);
        Pen::face(face).text(self.out, image, w, text, px, py, size * self.s, slant, c);
        let width = Pen::measure(face, w, text, size) * self.s;
        [px, py - Pen::cap(face, size) * self.s, px + width, py]
    }

    /// [`Pen::text`] ringed in `edge` `by` layout pixels: the concept's text-shadow outline.
    #[allow(clippy::too_many_arguments)]
    fn edged(&mut self, face: Face, w: Weight, text: &str, (x, y): (f32, f32), size: f32, slant: f32, colour: [u8; 4], edge: [u8; 4], by: f32) -> [f32; 4] {
        for (dx, dy) in [(-by, -by), (by, -by), (-by, by), (by, by), (0.0, by), (0.0, -by), (by, 0.0), (-by, 0.0)] {
            self.text(face, w, text, (x + dx, y + dy), size, slant, edge);
        }
        self.text(face, w, text, (x, y), size, slant, colour)
    }

    /// Letters spaced `gap` layout pixels apart past their own advance; its width in layout pixels.
    #[allow(clippy::too_many_arguments)]
    fn spaced(&mut self, w: Weight, text: &str, (x, y): (f32, f32), size: f32, gap: f32, slant: f32, colour: [u8; 4]) -> f32 {
        let mut at = x;
        for c in text.chars() {
            let s = c.to_string();
            self.text(Face::Words, w, &s, (at, y), size, slant, colour);
            at += Pen::measure(Face::Words, w, &s, size) + gap;
        }
        at - gap - x
    }

    fn spaced_width(w: Weight, text: &str, size: f32, gap: f32) -> f32 {
        let n = text.chars().count();
        text.chars().map(|c| Pen::measure(Face::Words, w, &c.to_string(), size)).sum::<f32>() + gap * n.saturating_sub(1) as f32
    }
}

// ---- drawing --------------------------------------------------------------------------------------

/// The pictures [`sprites`] counts into from its `base`: the type's atlas, then the digits'.
pub fn images() -> [&'static Texture; 2] {
    [&ink::ink().atlas, &ink::digits().atlas]
}

/// The scale a view of `w` by `h` frame pixels draws the layout at.
pub fn scale_of(w: f32, h: f32, scale: f32) -> f32 {
    (w / overlay::LAYOUT.0).min(h / overlay::LAYOUT.1) * scale.max(0.1)
}

/// View `view`'s HUD (left, top, width, height in the frame) as sprites into `out`, [`images`]
/// counted from `base`, at `now`.
pub fn sprites(out: &mut Vec<Sprite>, base: usize, view: [f32; 4], shown: &Shown, tracker: &Tracker, now: Instant) -> Drawn {
    sprites_clear_of(out, base, view, None, shown, tracker, now)
}

/// [`sprites`], with the page's touch pad over the frame (P208) where `pad` says it is: the radar
/// right of the stick's resting base, and the speedometer and the preload meter up in the top right
/// corner (P304), clear of the pad's buttons, in a view at those corners of the frame.
#[allow(clippy::too_many_arguments)]
pub fn sprites_clear_of(out: &mut Vec<Sprite>, base: usize, view: [f32; 4], pad: Option<Room>, shown: &Shown, tracker: &Tracker, now: Instant) -> Drawn {
    let s = scale_of(view[2], view[3], shown.scale);
    let mut pen = Pen { out, view, s, base, corner: Corner::TopLeft, alpha: 1.0 };
    let mut drawn = Drawn { scale: s, ..Drawn::default() };
    if shown.minimap {
        // A race's own map in the radar's place (B88), where the track has one.
        let corner = |p: &mut Pen, d: &mut Drawn| match &shown.race_map {
            Some(m) => race_map(p, m, d),
            None => radar(p, shown, d),
        };
        if let Some(room) = pad {
            pen.view = right_of_the_stick(view, extent(&pen, corner), room);
        }
        corner(&mut pen, &mut drawn);
        pen.view = view;
    }
    score(&mut pen, shown, tracker, now, &mut drawn);
    let mut below = None;
    if let Some(room) = pad {
        let meters = |k: f32| {
            let mut aside = Vec::new();
            let at = Pen { out: &mut aside, view, s: s * k, base, corner: Corner::TopLeft, alpha: 1.0 };
            extent(&at, |p, d| speedometer(p, shown, d))
        };
        let line = fps_line(room.frame, shown.scale);
        let top = if shown.fps { line[3] + FPS_GAP * scale_of(room.frame.0, room.frame.1, shown.scale) } else { line[1] };
        if let Some((moved, k, bottom)) = to_the_top_right(view, top, room, meters) {
            (pen.view, pen.s, below) = (moved, s * k, Some(bottom));
        }
    }
    speedometer(&mut pen, shown, &mut drawn);
    (pen.view, pen.s) = (view, s);
    prompts(&mut pen, shown, &mut drawn);
    top_right(&mut pen, shown, tracker, now, below, pad, &mut drawn);
    if let Some(e) = &shown.event {
        event(&mut pen, e, tracker, now, &mut drawn);
    }
    if let Some(r) = &shown.race {
        race(&mut pen, r, &mut drawn);
        if let Some(w) = r.warning {
            warning(&mut pen, w, &mut drawn);
        }
        if let Some(o) = r.off {
            off_track(&mut pen, o, &mut drawn);
        }
        if let Some((f, t)) = tracker.race_flag(now) {
            flag(&mut pen, f, t, &mut drawn);
        }
        if let Some(up) = r.board {
            board(&mut pen, up, &mut drawn);
        }
    }
    if let Some(p) = tracker.popup(now) {
        let lines = trick(&mut pen, &p);
        drawn.trick = Some((p, lines));
    }
    drawn
}

/// [`sprites`] drawn into `frame`, which is the view's picture, on the CPU.
pub fn draw(frame: &mut Frame, shown: &Shown, tracker: &Tracker, now: Instant) -> Drawn {
    let mut out = Vec::new();
    let view = [0.0, 0.0, frame.width as f32, frame.height as f32];
    let drawn = sprites(&mut out, 0, view, shown, tracker, now);
    let mut pictures = images().to_vec();
    if let Some(m) = &shown.race_map {
        pictures.extend(m.map.images());
    }
    ink::raster(frame, &out, &pictures);
    drawn
}

/// A race's map (B88) at the original's place, from the bottom-left corner like the radar: the
/// track's picture, then its riders' icons ([`race_map::quads`]). Its pictures follow [`images`]'
/// two in the list the sprites count into.
fn race_map(pen: &mut Pen, m: &race_map::Shown, drawn: &mut Drawn) {
    pen.corner = Corner::BottomLeft;
    let pictures = m.map.images();
    for q in race_map::quads(&m.map.bounds, m.map.sizes(), &m.humans, &m.ai) {
        let [u0, v0, u1, v1] = q.src;
        let corners = q.corners.map(|c| pen.px(c));
        pen.out.push(Sprite {
            corners,
            uv: [[u0, v0], [u1, v0], [u1, v1], [u0, v1]],
            local: [[0.0; 2]; 4],
            clamp: game_render::gpu::clamp_of(pictures[q.image], q.src),
            image: Some(pen.base + images().len() + q.image),
            tint: pen.tint(q.tint),
            shape: Shape::Plain,
        });
        if q.image == 0 {
            drawn.race_map = Some([corners[0][0], corners[0][1], corners[2][0], corners[2][1]]);
        } else {
            drawn.race_dots.push((pen.px(q.at), q.tint));
        }
    }
}

/// Where `part` draws with `pen` as it stands: the frame box (left, top, right, bottom) of its
/// sprites, drawn aside and thrown away.
fn extent(pen: &Pen, part: impl FnOnce(&mut Pen, &mut Drawn)) -> Option<[f32; 4]> {
    let mut aside = Vec::new();
    let mut p = Pen { out: &mut aside, view: pen.view, s: pen.s, base: pen.base, corner: pen.corner, alpha: pen.alpha };
    part(&mut p, &mut Drawn::default());
    let corners = aside.iter().flat_map(|s| s.corners);
    corners.fold(None, |b, [x, y]| match b {
        None => Some([x, y, x, y]),
        Some([l, t, r, bt]) => Some([l.min(x), t.min(y), r.max(x), bt.max(y)]),
    })
}

/// Where the speedometer and the preload meter, which `meters` says draw in `view`'s bottom right
/// corner at a share of its scale `s`, stand in the top right instead while the touch pad is up
/// (P304), in a view whose bottom right corner is the frame's — the one the pad's buttons cover: the
/// view to draw them in, the share of `s` to draw them at, and the frame y they reach down to, for
/// the top-right column to start under. Their top is frame y `top`, directly under the Show FPS
/// line or up in its place when it is off, and their right edge stays where it was, under the line's
/// (P323, user 2026-11-06: 'top right below fps'); their foot clear over the face diamond's △ and
/// their left right of PAUSE along the top: at full size where they fit, else shrunk to fit. (P304
/// stood them left of △ or □ at full size; the user wants them under the fps line.) The frame is
/// inside the island's inset, so they are too.
fn to_the_top_right(view: [f32; 4], top: f32, room: Room, meters: impl Fn(f32) -> Option<[f32; 4]>) -> Option<([f32; 4], f32, f32)> {
    let [vx, vy, w, h] = view;
    let (fw, fh) = room.frame;
    if (vx + w - fw).abs() >= 1.0 || (vy + h - fh).abs() >= 1.0 {
        return None;
    }
    let b = meters(1.0)?;
    let (bw, bh) = (b[2] - b[0], b[3] - b[1]);
    let left_end = room.right_of_the_top();
    let k = ((room.over_the_faces() - top) / bh).min((b[2] - left_end) / bw).clamp(0.1, 1.0);
    let b = meters(k)?;
    let dy = b[1] - top;
    Some(([vx, vy - dy, w, h], k, b[3] - dy))
}

/// `view`, moved for what draws at `drawn` in its bottom left corner to stand right of the touch
/// pad's stick at rest (P208), in a view whose corner is the frame's.
fn right_of_the_stick(view: [f32; 4], drawn: Option<[f32; 4]>, room: Room) -> [f32; 4] {
    let [vx, vy, w, h] = view;
    let (_, fh) = room.frame;
    let Some(b) = drawn.filter(|_| vx.abs() < 1.0 && (vy + h - fh).abs() < 1.0) else { return view };
    let (right, up) = room.right_of_the_stick();
    if fh - b[3] >= up {
        return view;
    }
    let dx = (right - b[0]).max(0.0);
    [vx + dx, vy, w - dx, h]
}

/// The score, top left: the two-tone capsule, SCORE and the banked points, ringed orange a moment
/// on a bank; under it MODIFIED and the rider's tag.
fn score(pen: &mut Pen, shown: &Shown, tracker: &Tracker, now: Instant, drawn: &mut Drawn) {
    pen.corner = Corner::TopLeft;
    let [x, y, _, h] = SCORE_BAR;
    pen.capsule(SCORE_BAR, shade(0x80), SCORE_LABEL_END, shade(0x66));
    let mid = y + h / 2.0;
    let (size, gap) = (EM, 0.14 * EM);
    let lw = Pen::spaced_width(Weight::Heavy, "SCORE", size, gap);
    let base = mid + Pen::cap(Face::Words, size) / 2.0;
    pen.spaced(Weight::Heavy, "SCORE", ((x + SCORE_LABEL_END) / 2.0 - lw / 2.0, base), size, gap, 0.0, GREY);
    let flash = tracker.flash(now);
    let colour = match flash {
        Some(k) => mix(ORANGE, GREY, k),
        None => GREY,
    };
    let text = grouped(shown.gauges.score as f32);
    let size = 1.25 * EM;
    let rect = pen.text(Face::Words, Weight::Heavy, &text, (SCORE_NUMBER, mid + Pen::cap(Face::Words, size) / 2.0), size, 0.0, colour);
    if let Some(k) = flash {
        let a = ((1.0 - k) * 255.0) as u8;
        pen.ring(SCORE_BAR, h / 2.0, 0.14 * EM, [ORANGE[0], ORANGE[1], ORANGE[2], a]);
    }
    drawn.score_bar = pen.rect(SCORE_BAR);
    drawn.score = Line { text, rect, colour };
    drawn.flash = flash.is_some();
    let mut lines: Vec<String> = Vec::new();
    if shown.gauges.modified {
        lines.push("MODIFIED".into());
    }
    lines.extend(shown.tag.clone().filter(|t| !t.is_empty()));
    let size = 0.8 * EM;
    for (i, l) in lines.into_iter().enumerate() {
        let at = (UNDER_SCORE.0, UNDER_SCORE.1 + i as f32 * 1.4 * size);
        let r = pen.text(Face::Words, Weight::Heavy, &l, at, size, ink::SLANT, GREY);
        drawn.under_score.push(Line { text: l, rect: r, colour: GREY });
    }
}

/// The event's middle, top centre, under the score bar's line.
const EVENT_AT: (f32, f32) = (320.0, 25.0);

/// The freestyle event (P155), top centre: the target over the clock in a dark pill, the clock
/// maroon and blinking under the warning; the countdown's number big in the middle; the announcer's
/// line under the pill a while after the target is reached; and the verdict in the middle over the
/// event's points and the freeride total.
fn event(pen: &mut Pen, e: &EventShown, tracker: &Tracker, now: Instant, drawn: &mut Drawn) {
    pen.corner = Corner::TopLeft;
    let (cx, top) = EVENT_AT;
    let centred = |pen: &mut Pen, text: &str, y: f32, size: f32, colour: [u8; 4], drawn: &mut Drawn| {
        let w = Pen::measure(Face::Words, Weight::Heavy, text, size);
        let r = pen.edged(Face::Words, Weight::Heavy, text, (cx - w / 2.0, y), size, ink::SLANT, colour, OUTLINE, 0.1 * EM);
        drawn.event.push(Line { text: text.to_string(), rect: r, colour });
    };
    let target = format!("TARGET {}", grouped(e.target as f32));
    let clock = e.left.map(clock_text);
    let (small, big) = (0.8 * EM, 1.6 * EM);
    let w = Pen::measure(Face::Words, Weight::Heavy, &target, small).max(clock.as_ref().map_or(0.0, |c| Pen::measure(Face::Words, Weight::Heavy, c, big))) + 2.0 * EM;
    let h = if clock.is_some() { small + big + 1.4 * EM } else { small + 1.2 * EM };
    pen.round([cx - w / 2.0, top, w, h], 0.8 * EM, shade(128), shade(128));
    let colour = if e.reached { ORANGE } else { GREY };
    centred(pen, &target, top + 0.6 * EM + small, small, colour, drawn);
    let under = top + h + 1.6 * EM;
    if let Some(c) = &clock {
        // Blinking four times a second, on the clock's own time.
        let blink = e.left.is_some_and(|l| (l * 4.0) as u32 % 2 == 0);
        let colour = if e.warning { if blink { MAROON.0 } else { WHITE } } else { CHALK };
        centred(pen, c, top + 0.9 * EM + small + big, big, colour, drawn);
    }
    if tracker.reached_line(now) {
        centred(pen, REACHED_TEXT, under, 1.1 * EM, ORANGE, drawn);
    }
    if let Some(n) = e.countdown {
        let text = if n == 0 { "GO!".to_string() } else { n.to_string() };
        centred(pen, &text, 200.0, 4.0 * EM, ORANGE, drawn);
    }
    if let Some((v, points, total)) = e.verdict {
        centred(pen, verdict_text(v), 190.0, 3.0 * EM, ORANGE, drawn);
        centred(pen, &format!("EVENT {}", grouped(points as f32)), 190.0 + 2.2 * EM, 1.1 * EM, CHALK, drawn);
        centred(pen, &format!("FREERIDE TOTAL {}", grouped(total as f32)), 190.0 + 3.7 * EM, 1.1 * EM, CHALK, drawn);
    }
}

/// The race's lap and place (P327), top centre where the event's pill stands: the two side by side in
/// a dark pill.
fn race(pen: &mut Pen, r: &RaceShown, drawn: &mut Drawn) {
    pen.corner = Corner::TopLeft;
    let (cx, top) = EVENT_AT;
    let size = 1.1 * EM;
    let gap = 1.6 * EM;
    let words = r.words();
    let widths = words.each_ref().map(|w| Pen::measure(Face::Words, Weight::Heavy, w, size));
    let w = widths[0] + widths[1] + gap + 2.0 * EM;
    let h = size + 1.2 * EM;
    pen.round([cx - w / 2.0, top, w, h], 0.8 * EM, shade(128), shade(128));
    let mut x = cx - w / 2.0 + EM;
    for (text, width) in words.iter().zip(widths) {
        let rect = pen.edged(Face::Words, Weight::Heavy, text, (x, top + 0.6 * EM + size), size, ink::SLANT, CHALK, OUTLINE, 0.1 * EM);
        drawn.race.push(Line { text: text.clone(), rect, colour: CHALK });
        x += width + gap;
    }
}

/// Where the race's warning stands, in layout pixels: the middle of its line's top. The original's
/// `racingoverlays.lyt` puts its `OffTrackWarning` text there (x 320, y 83, centred, top-justified),
/// and `racingoverlays1.lyr` sets it in `yearlingdashboldoblique_18s`, orange (255,153,0).
const WARNING_AT: (f32, f32) = (320.0, 83.0);
const WARNING_SIZE: f32 = 18.0;

/// The race's warning (B86): one orange line, outlined, centred under the lap and place.
fn warning(pen: &mut Pen, w: RaceWarning, drawn: &mut Drawn) {
    pen.corner = Corner::TopLeft;
    let (cx, top) = WARNING_AT;
    let text = w.text();
    let width = Pen::measure(Face::Words, Weight::Heavy, text, WARNING_SIZE);
    let baseline = top + Pen::cap(Face::Words, WARNING_SIZE);
    let rect = pen.edged(Face::Words, Weight::Heavy, text, (cx - width / 2.0, baseline), WARNING_SIZE, ink::SLANT, ORANGE, OUTLINE, 0.1 * EM);
    drawn.warning = Some((w, Line { text: text.to_string(), rect, colour: ORANGE }));
}

/// Where the off-track countdown stands, in layout pixels: the middle of its line's top. The
/// original's `racingoverlays.lyt` puts its `OffTrackCountdown` text there (x 320, y 98, centred,
/// top-justified), in `yearlingdashboldoblique_32`, grey (200,200,200).
const OFF_COUNT_AT: (f32, f32) = (320.0, 98.0);
const OFF_COUNT_SIZE: f32 = 32.0;

/// The arrow back to the track, in layout pixels (P403): its middle, between the lap and place
/// (down to about 48) and the warning (from 83); its length nose to tail, its shaft's and its
/// head's half widths across, its head's length, and its thickness. The original's is a model
/// (the bike's arrow object, `+0xfd8`) drawn in the world; ours is a flat arrow on the ground seen
/// from `ARROW_TILT` (radians) above it, its side a darker orange under its top.
const ARROW_AT: (f32, f32) = (320.0, 64.0);
const ARROW_LENGTH: f32 = 34.0;
const ARROW_SHAFT: f32 = 5.0;
const ARROW_HEAD: f32 = 12.0;
const ARROW_HEAD_LENGTH: f32 = 15.0;
const ARROW_THICK: f32 = 6.0;
const ARROW_TILT: f32 = 0.87;
const ARROW_SIDE: [u8; 4] = [170, 85, 0, 255];

/// The off-track countdown and the arrow back to the track (P403), with the warning.
fn off_track(pen: &mut Pen, o: OffTrackShown, drawn: &mut Drawn) {
    pen.corner = Corner::TopLeft;
    if let Some(back) = o.back {
        let (sin, cos) = back.sin_cos();
        let (lift, drop) = ARROW_TILT.sin_cos();
        // A point on the arrow (`u` nose-ward off its middle, `v` to its right) as a layout point
        // `down` under its top face: turned on the ground, then seen from above at the tilt.
        let at = |u: f32, v: f32, down: f32| {
            let (right, ahead) = (u * sin + v * cos, u * cos - v * sin);
            (ARROW_AT.0 + right, ARROW_AT.1 - ahead * lift + down * drop)
        };
        let tail = -ARROW_LENGTH / 2.0;
        let neck = ARROW_LENGTH / 2.0 - ARROW_HEAD_LENGTH;
        let face = |pen: &mut Pen, down: f32, colour: [u8; 4]| {
            flat_needle(pen, &|u, v| at(u, v, down), tail, neck + 0.5, ARROW_SHAFT, ARROW_SHAFT, colour);
            flat_needle(pen, &|u, v| at(u, v, down), neck, ARROW_LENGTH / 2.0, ARROW_HEAD, 0.0, colour);
        };
        let steps = 4;
        for k in (1..=steps).rev() {
            face(pen, ARROW_THICK * k as f32 / steps as f32, ARROW_SIDE);
        }
        face(pen, 0.0, ORANGE);
        let pts = [at(tail, -ARROW_SHAFT, 0.0), at(tail, ARROW_SHAFT, 0.0), at(neck, -ARROW_HEAD, 0.0), at(neck, ARROW_HEAD, 0.0), at(-tail, 0.0, 0.0)];
        let px = pts.map(|p| pen.px(p));
        let (xs, ys) = (px.map(|p| p[0]), px.map(|p| p[1]));
        let min = |a: [f32; 5]| a.into_iter().fold(f32::MAX, f32::min);
        let max = |a: [f32; 5]| a.into_iter().fold(f32::MIN, f32::max);
        drawn.arrow = Some((back, [min(xs), min(ys), max(xs), max(ys)]));
    }
    if let Some(n) = o.count {
        let (cx, top) = OFF_COUNT_AT;
        let text = n.to_string();
        let width = Pen::measure(Face::Words, Weight::Heavy, &text, OFF_COUNT_SIZE);
        let baseline = top + Pen::cap(Face::Words, OFF_COUNT_SIZE);
        let rect = pen.edged(Face::Words, Weight::Heavy, &text, (cx - width / 2.0, baseline), OFF_COUNT_SIZE, ink::SLANT, GREY, OUTLINE, 0.1 * EM);
        drawn.off_count = Some(Line { text, rect, colour: GREY });
    }
}

/// A tapering bar on a plane (P403): along `u` from `from` to `to`, `from_half` either side of it at
/// `from` and `to_half` at `to`, the plane laid on the layout by `at` (`u`, `v`) — which must be
/// affine, as a needle sprite fills a parallelogram.
#[allow(clippy::too_many_arguments)]
fn flat_needle(pen: &mut Pen, at: &dyn Fn(f32, f32) -> (f32, f32), from: f32, to: f32, from_half: f32, to_half: f32, colour: [u8; 4]) {
    let s = pen.s;
    let len = to - from;
    let m = from_half.max(to_half) + 1.0;
    let local = [[-1.0, -m], [len + 1.0, -m], [len + 1.0, m], [-1.0, m]];
    let corners = local.map(|[u, v]| pen.px(at(from + u, v)));
    let shape = Shape::Needle { tail: 0.0, tip: len * s, tail_half: from_half * s, tip_half: to_half * s };
    let tint = pen.tint(colour);
    pen.out.push(Sprite { corners, uv: [[0.0; 2]; 4], local: local.map(|[u, v]| [u * s, v * s]), clamp: [0.0; 4], image: None, tint, shape });
}

/// Where the race flag's pole stands, in layout pixels: under the lap and place, at the middle.
/// The original's `racingoverlays.lyt` puts its `WhiteFlag` and `CheckerFlag` at 97,79, under its lap
/// readout top left; ours stands under ours.
const FLAG_FOOT: (f32, f32) = (320.0, 150.0);
const FLAG_POLE: f32 = 80.0;
const FLAG_CLOTH: (f32, f32) = (70.0, 52.0);
/// One swing of the pole, there and back, in seconds.
const FLAG_SWING: f32 = 1.44;

/// The race flag `f`, waved `t` seconds (P328): a cloth on a thin pole rocking from its foot, the
/// cloth trailing the swing and rippling, white with grey folds or checkered. The original plays
/// `flag_white.fsh` / `flag_checkered.fsh`, Flash movies of the same; this is drawn by eye off
/// PCSX2's frames, not off the movies.
fn flag(pen: &mut Pen, f: RaceFlag, t: f32, drawn: &mut Drawn) {
    pen.corner = Corner::TopLeft;
    let phase = TAU * t / FLAG_SWING;
    let lean = 0.35 * phase.sin();
    let (fx, fy) = FLAG_FOOT;
    let top = (fx + FLAG_POLE * lean.sin(), fy - FLAG_POLE * lean.cos());
    let (w, h) = FLAG_CLOTH;
    // The cloth trails the pole's way back: out to the left on the swing right, out to the right on
    // the swing left, flipping over quickly at the ends.
    let reach = -w * (1.6 * phase.cos()).clamp(-1.0, 1.0);
    const STRIPS: usize = 24;
    let rows = if f == RaceFlag::Checkered { 6 } else { 1 };
    let mut b = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
    let mut grow = |p: [f32; 2]| b = [b[0].min(p[0]), b[1].min(p[1]), b[2].max(p[0]), b[3].max(p[1])];
    pen.bar((fx, fy), top, 1.6, 1.3, [120, 78, 40, 255]);
    grow(pen.px((fx, fy)));
    grow(pen.px(top));
    // The ripple runs out along the cloth, stronger at the free end; a fold's light follows its slope.
    let wave = |k: f32| 1.6 * TAU * k - 2.5 * phase;
    let edge = |i: usize| {
        let k = i as f32 / STRIPS as f32;
        (top.0 + reach * k, top.1 + 5.0 * k * wave(k).sin() + 3.0 * k * k)
    };
    for i in 0..STRIPS {
        let ((x0, y0), (x1, y1)) = (edge(i), edge(i + 1));
        let light = 0.84 + 0.14 * wave((i as f32 + 0.5) / STRIPS as f32).cos();
        for r in 0..rows {
            let (v0, v1) = (h * r as f32 / rows as f32, h * (r + 1) as f32 / rows as f32);
            let cell = (i * rows / STRIPS + r) % 2 == 1;
            let base = if f == RaceFlag::White || !cell { 245.0 } else { 18.0 };
            let g = (base * light).round() as u8;
            let corners = [pen.px((x0, y0 + v0)), pen.px((x1, y1 + v0)), pen.px((x1, y1 + v1)), pen.px((x0, y0 + v1))];
            corners.iter().copied().for_each(&mut grow);
            let c = pen.tint([g, g, g, 255]);
            pen.out.push(Sprite { corners, uv: [[0.0; 2]; 4], local: [[0.0; 2]; 4], clamp: [0.0; 4], image: None, tint: c, shape: Shape::Plain });
        }
    }
    drawn.flag = Some((f, b));
}

/// Where the 30 second board stands, in layout pixels: the middle of its 128-pixel icon, which it
/// grows, turns and shrinks about. The original's `racingoverlays.lyt` centres its `CountdownBoard`
/// there, top centre; on a wider view it stays in the middle across.
pub const BOARD_AT: (f32, f32) = (320.0, 88.0);
/// The length of each of the board's three moves, in seconds: in, the turn, out.
const BOARD_MOVE: f32 = 0.25;
/// The board's clock past which it starts its turn, then its way out (the original's tests are
/// `up <= 0.75` to come in, then past 0.75 and past 1.5).
const BOARD_TURN_AT: f32 = 0.75;
const BOARD_OUT_AT: f32 = 1.5;
/// How far the board turns: a quarter, anticlockwise.
const BOARD_TURN: f32 = FRAC_PI_2;

/// The 30 second board `up` seconds after the lights showed it (P375): its scale, its alpha and its
/// turn (radians anticlockwise), or `None` while it is too small to see. The original's race overlay
/// grows it in over 0.25 s, fading in with it; turns it a quarter anticlockwise over 0.25 s once its
/// clock passes 0.75 s; and once past 1.5 s holds it 0.25 s more, then shrinks and fades it out over
/// 0.25 s. Each move starts on the first tick whose clock passes its mark and plays from the tick
/// after, its own clock read before the tick adds to it, so on the board's ticks each lags its mark
/// by two ticks or less.
pub fn board_look(up: f32) -> Option<(f32, f32, f32)> {
    let dt = game_sim::tick::DeltaTime::CAP_30;
    let tick = (up / dt).round();
    // The move's own clock: from the tick after the first tick (from the board's first, 1) whose
    // clock is past `mark`, less the tick that reads it.
    let clock = |mark: Option<f32>| {
        let first = mark.map_or(1.0, |m| (m / dt).floor() + 1.0);
        (tick - first - 1.0) * dt
    };
    let grown = (clock(None) / BOARD_MOVE).clamp(0.0, 1.0);
    let turned = (clock(Some(BOARD_TURN_AT)) / BOARD_MOVE).clamp(0.0, 1.0);
    let gone = ((clock(Some(BOARD_OUT_AT)) - BOARD_MOVE) / BOARD_MOVE).clamp(0.0, 1.0);
    let scale = if gone > 0.0 { 1.0 - gone } else { grown };
    let alpha = (scale * 255.0).round() / 255.0;
    (scale > 0.0).then_some((scale, alpha, turned * BOARD_TURN))
}

/// The 30 second board (P375), shown from the start's lights: a grey card with a big dark `30`, a
/// dark badge over it and a slot by each edge, grown in top centre, turned a quarter and shrunk away
/// ([`board_look`]). The original draws its `30secboard` texture, 128 pixels square; this is drawn by
/// eye off it in its place, the badge without the sponsor's name on it.
fn board(pen: &mut Pen, up: f32, drawn: &mut Drawn) {
    let Some((scale, alpha, turn)) = board_look(up) else { return };
    pen.corner = Corner::TopLeft;
    // The art at full size, in the icon's 128 pixels from its corner, then grown and turned about
    // the icon's middle.
    let (cx, cy) = BOARD_AT;
    let (ix, iy) = (cx - 64.0, cy - 64.0);
    let mut art = Vec::new();
    let mut at = Pen { out: &mut art, view: pen.view, s: pen.s, base: pen.base, corner: Corner::TopLeft, alpha: pen.alpha * alpha };
    let card = [ix + 24.0, iy + 1.0, 80.0, 101.0];
    at.round(card, 4.5, [206, 206, 206, 255], [172, 172, 172, 255]);
    at.ring(card, 4.5, 0.8, [128, 128, 128, 255]);
    let slot = [34, 34, 34, 255];
    for b in [[55.5, 4.0, 17.0, 3.2], [55.5, 95.0, 17.0, 3.2], [28.0, 42.0, 3.2, 18.0], [96.8, 42.0, 3.2, 18.0]] {
        at.round([ix + b[0], iy + b[1], b[2], b[3]], 1.6, slot, slot);
    }
    // The badge: a dark slant with a red rule along its foot.
    let badge = |x: f32, y: f32| at.px((ix + x, iy + y));
    let corners = [badge(43.0, 16.0), badge(89.0, 16.0), badge(85.0, 27.0), badge(39.0, 27.0)];
    let dark = at.tint([26, 26, 26, 255]);
    at.out.push(Sprite { corners, uv: [[0.0; 2]; 4], local: [[0.0; 2]; 4], clamp: [0.0; 4], image: None, tint: dark, shape: Shape::Plain });
    at.bar((ix + 46.5, iy + 24.0), (ix + 80.5, iy + 24.0), 0.6, 0.6, [196, 32, 32, 255]);
    // The `30`, 51 pixels tall, narrowed to the 54 the card's is wide.
    let from = at.out.len();
    let size = 51.0 / Pen::cap(Face::Words, 1.0);
    let wide = Pen::measure(Face::Words, Weight::Heavy, "30", size);
    let r = at.text(Face::Words, Weight::Heavy, "30", (ix + 64.0 - wide / 2.0, iy + 87.0), size, 0.0, [52, 52, 52, 255]);
    let narrow = (54.0 / wide).min(1.0);
    let mid = (r[0] + r[2]) / 2.0;
    for sp in &mut at.out[from..] {
        sp.corners.iter_mut().for_each(|c| c[0] = mid + (c[0] - mid) * narrow);
    }
    // Drawn about the layout's middle, stood at the view's: the original centres it across.
    let q = pen.px(BOARD_AT);
    let p = [pen.view[0] + pen.view[2] / 2.0, q[1]];
    let (sin, cos) = turn.sin_cos();
    let mut b = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
    for mut sp in art {
        for c in &mut sp.corners {
            let (dx, dy) = (c[0] - q[0], c[1] - q[1]);
            // Anticlockwise on the screen, whose y runs down.
            *c = [p[0] + scale * (dx * cos + dy * sin), p[1] + scale * (dy * cos - dx * sin)];
            b = [b[0].min(c[0]), b[1].min(c[1]), b[2].max(c[0]), b[3].max(c[1])];
        }
        pen.out.push(sp);
    }
    drawn.board = Some((p, scale, turn.to_degrees(), b));
}

fn mix(a: [u8; 4], b: [u8; 4], k: f32) -> [u8; 4] {
    let k = k.clamp(0.0, 1.0);
    std::array::from_fn(|i| (a[i] as f32 + (b[i] as f32 - a[i] as f32) * k).round() as u8)
}

/// The trick pop-up, low centre: the combo's names, a back-to-back repeat folded to `Name xN`
/// ([`folded`]), joined by `+` over its points and its length, in the original's orange ringed dark;
/// the newest name and the points grow in from half their size, and an ended combo shrinks away,
/// fading.
fn trick(pen: &mut Pen, p: &Popup) -> Vec<Line> {
    pen.corner = Corner::Bottom;
    pen.alpha = p.alpha;
    let (cx, cy) = TRICK_AT;
    // The names, the latest three folded entries, shrunk to fit across.
    let mut names: Vec<String> = p.names.iter().rev().take(3).rev().cloned().collect();
    if p.names.len() > 3 {
        names.insert(0, "…".into());
    }
    let mut size = 1.9 * EM;
    let plus = |size: f32| Pen::measure(Face::Words, Weight::Heavy, "+", size) + 0.4 * size;
    let width = |size: f32| names.iter().map(|n| Pen::measure(Face::Words, Weight::Heavy, n, size)).sum::<f32>() + plus(size) * (names.len() - 1) as f32;
    if width(size) > 600.0 {
        size *= 600.0 / width(size);
    }
    let points = 1.7 * EM;
    let chain_mid = cy - 0.6 * points;
    let points_mid = cy + 0.75 * points;
    let mut lines = Vec::new();
    // One piece at `(x, mid)` (its left and middle at scale 1), drawn at the pop-up's scale about
    // the pop-up's middle and at `own` about its own.
    let piece = |pen: &mut Pen, text: &str, x: f32, mid: f32, size: f32, colour: [u8; 4], own: (f32, f32)| {
        let w = Pen::measure(Face::Words, Weight::Heavy, text, size);
        let k = p.scale * own.0;
        let centre = (cx + (x + w / 2.0 - cx) * p.scale, cy + (mid - cy) * p.scale);
        let size = size * k;
        let at = (centre.0 - w * k / 2.0, centre.1 + Pen::cap(Face::Words, size) / 2.0);
        let alpha = pen.alpha;
        pen.alpha *= own.1;
        let shadow = [0, 0, 0, 128];
        pen.text(Face::Words, Weight::Heavy, text, (at.0 + 0.08 * size, at.1 + 0.12 * size), size, ink::SLANT, shadow);
        let r = pen.edged(Face::Words, Weight::Heavy, text, at, size, ink::SLANT, colour, OUTLINE, 0.06 * size);
        pen.alpha = alpha;
        r
    };
    let mut x = cx - width(size) / 2.0;
    let last = names.len() - 1;
    for (i, n) in names.iter().enumerate() {
        if i > 0 {
            piece(pen, "+", x + 0.2 * size, chain_mid, size, MULT, (1.0, 1.0));
            x += plus(size);
        }
        let own = if i == last { p.newest } else { (1.0, 1.0) };
        let r = piece(pen, n, x, chain_mid, size, p.colour, own);
        lines.push(Line { text: n.clone(), rect: r, colour: p.colour });
        x += Pen::measure(Face::Words, Weight::Heavy, n, size);
    }
    let mult = p.mult.map(|n| format!("x{n}"));
    let (pw, mw) = (Pen::measure(Face::Words, Weight::Heavy, &p.points, points), mult.as_ref().map_or(0.0, |m| Pen::measure(Face::Words, Weight::Heavy, m, 1.3 * EM) + 0.45 * EM));
    let left = cx - (pw + mw) / 2.0;
    let r = piece(pen, &p.points, left, points_mid, points, p.colour, p.newest);
    lines.push(Line { text: p.points.clone(), rect: r, colour: p.colour });
    if let Some(m) = mult {
        let r = piece(pen, &m, left + pw + 0.45 * EM, points_mid, 1.3 * EM, MULT, (1.0, 1.0));
        lines.push(Line { text: m, rect: r, colour: MULT });
    }
    pen.alpha = 1.0;
    lines
}

/// The speedometer, bottom right at `speedometer.lyt`'s places: the DSEG7 number with its right
/// edge at the layout's and centred on the meter's height, or the dial; and on the bike the preload meter
/// standing right of either, filling orange from the bottom with the charge (V53).
fn speedometer(pen: &mut Pen, shown: &Shown, drawn: &mut Drawn) {
    pen.corner = Corner::BottomRight;
    let g = shown.gauges;
    let ((right, _), (mx, my)) = overlay::Place::Full.speedometer();
    let (mw, mh) = (20.0, 85.0);
    if g.bike {
        let b = [mx, my, mw, mh];
        pen.capsule(b, shade(0xb3), f32::MAX, shade(0));
        let i = 3.0;
        let inner = mh - 2.0 * i;
        if g.preload.is_some() {
            pen.capsule([mx + i, my + i, mw - 2.0 * i, inner], [88, 44, 10, 255], f32::MAX, shade(0));
        }
        let fill = g.preload.unwrap_or(0.0).clamp(0.0, 1.0);
        if fill > 0.0 {
            let h = (inner * fill).max(mw - 2.0 * i);
            pen.capsule([mx + i, my + i + inner - h, mw - 2.0 * i, h], ORANGE, f32::MAX, shade(0));
        }
        drawn.meter = Some(pen.rect(b));
        drawn.preload = Some(fill);
    }
    if g.speedometer == Speedometer::Analog {
        dial(pen, shown, drawn);
        return;
    }
    let text = overlay::speed_text(shown.speed);
    let size = 4.6 * EM;
    let w = Pen::measure(Face::Digits, Weight::Heavy, &text, size);
    let at = (right - w, my + (mh + Pen::cap(Face::Digits, size)) / 2.0);
    pen.text(Face::Digits, Weight::Heavy, &text, (at.0 + 0.05 * size, at.1 + 0.06 * size), size, 0.0, [0, 0, 0, 115]);
    let rect = pen.text(Face::Digits, Weight::Heavy, &text, at, size, 0.0, WHITE);
    drawn.speed = Some(Line { text, rect, colour: WHITE });
}

/// A point `r` from the pivot at `degrees` anticlockwise off up.
fn polar(c: (f32, f32), r: f32, degrees: f32) -> (f32, f32) {
    let a = degrees.to_radians();
    (c.0 - r * a.sin(), c.1 - r * a.cos())
}

/// The dial as the concept draws it: white dashes and numbers 0 to 100 round from lower left to
/// lower right, on the original's needle angles; the orange needle off the grey hub; and on the
/// bike the odometer's `%07.1f` in a dark capsule under it.
fn dial(pen: &mut Pen, shown: &Shown, drawn: &mut Drawn) {
    let mph_angle = |mph: f32| overlay::NEEDLE_REST - mph * overlay::NEEDLE_PER_MPH;
    for i in 0..=10 {
        let a = mph_angle(i as f32 * 10.0);
        pen.bar(polar(PIVOT, 47.0 * DK, a), polar(PIVOT, 57.0 * DK, a), 2.5 * DK, 2.5 * DK, WHITE);
        let label = (i * 10).to_string();
        let size = 13.0 * DK;
        let (x, y) = polar(PIVOT, 71.0 * DK, a);
        let w = Pen::measure(Face::Words, Weight::Bold, &label, size);
        pen.edged(Face::Words, Weight::Bold, &label, (x - w / 2.0, y + Pen::cap(Face::Words, size) / 2.0), size, 0.0, WHITE, shade(255), DK);
    }
    let degrees = overlay::needle_degrees(shown.speed);
    let tip = polar(PIVOT, 54.0 * DK, degrees);
    pen.bar(PIVOT, polar(PIVOT, 55.0 * DK, degrees), 5.5 * DK, 0.0, [0x5a, 0x2a, 0x00, 255]);
    pen.bar(PIVOT, tip, 4.5 * DK, 0.0, ORANGE);
    pen.disc(PIVOT, 12.0 * DK, [0x2b, 0x2b, 0x2b, 255]);
    pen.disc(PIVOT, 10.0 * DK, [0x6b, 0x6b, 0x6b, 255]);
    pen.disc((PIVOT.0 - 2.0 * DK, PIVOT.1 - 2.0 * DK), 5.0 * DK, [0x9a, 0x9a, 0x9a, 255]);
    let mut odometer = None;
    if shown.gauges.bike {
        let b = [PIVOT.0 - 40.0 * DK, PIVOT.1 + 62.0 * DK, 80.0 * DK, 22.0 * DK];
        pen.round(b, 11.0 * DK, shade(0xb3), shade(0xb3));
        let text = overlay::odometer_text(shown.gauges.feet);
        let (size, gap) = (15.0 * DK, 1.6 * DK);
        let w = Pen::spaced_width(Weight::Heavy, &text, size, gap);
        pen.spaced(Weight::Heavy, &text, (PIVOT.0 - w / 2.0, PIVOT.1 + 78.0 * DK), size, gap, 0.0, WHITE);
        odometer = Some(text);
    }
    drawn.dial = Some((pen.px(PIVOT), degrees, odometer));
}

/// The radar, bottom left where the original's sits: a dark disc, the rose's two axes and N E S W
/// outside its rim turning with the heading, the zones as their letters in their colours, standing
/// machines and bikes, the markers in their slots' colours, the other riders' dots — yellow, the
/// game's red — and the player's arrow fixed pointing up. Anything held to the rim is a chevron.
fn radar(pen: &mut Pen, shown: &Shown, drawn: &mut Drawn) {
    pen.corner = Corner::BottomLeft;
    pen.disc(RADAR, RADAR_R, shade(140));
    let turn = overlay::radar_turn(shown.forward);
    for k in 0..4 {
        let a = turn + k as f32 * FRAC_PI_2;
        let e = (a.sin(), -a.cos());
        if k < 2 {
            let (p, q) = ((RADAR.0 + e.0 * RADAR_R, RADAR.1 + e.1 * RADAR_R), (RADAR.0 - e.0 * RADAR_R, RADAR.1 - e.1 * RADAR_R));
            pen.bar(p, q, 0.55 * RK, 0.55 * RK, [200, 200, 200, 140]);
        }
        let letter = ['N', 'E', 'S', 'W'][k];
        let at = (RADAR.0 + e.0 * 95.0 * RK, RADAR.1 + e.1 * 95.0 * RK);
        let size = 13.0 * RK;
        let w = Pen::measure(Face::Words, Weight::Heavy, &letter.to_string(), size);
        let base = at.1 + Pen::cap(Face::Words, size) / 2.0;
        pen.edged(Face::Words, Weight::Heavy, &letter.to_string(), (at.0 - w / 2.0, base), size, ink::SLANT, WHITE, shade(255), 1.3 * RK);
        drawn.compass.push((letter, pen.px(at)));
    }
    map_names(pen, shown, turn, drawn);
    let rim = |at: (f32, f32)| ((at.0 - RADAR.0).powi(2) + (at.1 - RADAR.1).powi(2)).sqrt() >= RADAR_R - 0.5;
    let chevron = |pen: &mut Pen, at: (f32, f32), colour: [u8; 4]| {
        let a = (at.1 - RADAR.1).atan2(at.0 - RADAR.0);
        let (c, s) = (a.cos(), a.sin());
        let r = RADAR_R - 3.0 * RK;
        let inner = (RADAR.0 + c * (r - 3.0 * RK), RADAR.1 + s * (r - 3.0 * RK));
        let outer = (RADAR.0 + c * (r + 3.5 * RK), RADAR.1 + s * (r + 3.5 * RK));
        let (i2, o2) = ((inner.0 - c * RK, inner.1 - s * RK), (outer.0 + c * RK, outer.1 + s * RK));
        pen.bar(i2, o2, 5.0 * RK, 0.0, INK);
        pen.bar(inner, outer, 4.0 * RK, 0.0, colour);
    };
    for &blip in shown.blips {
        let at = overlay::radar_mark(shown.own, shown.forward, blip.at, shown.span);
        let colour = match blip.icon {
            Icon::Activity(a) => overlay::activity_colour(a),
            Icon::Machine(m, livery) => overlay::machine_colour(m, livery),
            Icon::Bike => GREY,
            Icon::Point { done } => if done { [0x70, 0x70, 0x70, 255] } else { [0x30, 0xcf, 0x00, 255] },
            Icon::Marker { slot, .. } => overlay::marker_colour(slot),
        };
        if rim(at) {
            chevron(pen, at, colour);
        } else {
            match blip.icon {
                Icon::Activity(a) => {
                    pen.disc(at, 7.5 * RK, shade(153));
                    pen.circle(at, 8.5 * RK, 2.0 * RK, colour);
                    let letter = match a {
                        Activity::Hit => "H",
                        Activity::Run => "R",
                        Activity::Race => "M",
                        Activity::Stunt => "S",
                    };
                    let size = 10.0 * RK;
                    let w = Pen::measure(Face::Words, Weight::Heavy, letter, size);
                    pen.text(Face::Words, Weight::Heavy, letter, (at.0 - w / 2.0, at.1 + Pen::cap(Face::Words, size) / 2.0), size, 0.0, colour);
                }
                Icon::Machine(..) | Icon::Bike => {
                    let h = 7.5 * RK;
                    pen.round([at.0 - h, at.1 - h, 2.0 * h, 2.0 * h], 4.5 * RK, INK, INK);
                    let h = 6.5 * RK;
                    pen.round([at.0 - h, at.1 - h, 2.0 * h, 2.0 * h], 3.5 * RK, colour, colour);
                }
                Icon::Point { .. } => pen.disc(at, 4.0 * RK, colour),
                Icon::Marker { slot, selected } => {
                    if selected {
                        pen.circle(at, 9.4 * RK, 1.6 * RK, CHALK);
                    }
                    pen.disc(at, 6.6 * RK, INK);
                    pen.disc(at, 6.0 * RK, colour);
                    let n = (slot + 1).to_string();
                    let size = 8.0 * RK;
                    let w = Pen::measure(Face::Words, Weight::Heavy, &n, size);
                    pen.text(Face::Words, Weight::Heavy, &n, (at.0 - w / 2.0, at.1 + Pen::cap(Face::Words, size) / 2.0), size, 0.0, INK);
                }
            }
        }
        drawn.icons.push((blip.icon, pen.px(at)));
    }
    for (i, r) in shown.riders.iter().enumerate() {
        let at = overlay::radar_mark(shown.own, shown.forward, r.at, shown.span);
        let colour = if r.ai { overlay::AI_MARK } else { overlay::HUMAN_MARK };
        if rim(at) {
            chevron(pen, at, colour);
        } else {
            pen.disc(at, 4.0 * RK, colour);
        }
        drawn.dots.push((i, pen.px(at), colour));
    }
    // The player: the concept's arrow, ringed blue, pointing the way the rider faces.
    let (tail, tip) = ((RADAR.0, RADAR.1 + 5.0 * RK), (RADAR.0, RADAR.1 - 9.0 * RK));
    pen.bar((tail.0, tail.1 + 1.6 * RK), (tip.0, tip.1 - 2.2 * RK), 8.6 * RK, 0.0, [0x1b, 0x3f, 0xa8, 255]);
    pen.bar(tail, tip, 7.0 * RK, 0.0, overlay::HUMAN_MARK);
    drawn.radar = Some((pen.px(RADAR), RADAR_R * pen.s));
}

/// How near the radar's middle a neighbour's name may come, of the radius: nearer, it is no longer
/// by its letter.
const AROUND_IN: f32 = 0.6;

/// The radar's map names (MD42, inside the disc since MD46): the map the rider is on just under the
/// arrow, and each neighbour's just inside the rim by its compass letter, turning with the radar —
/// in small type, made smaller still (and at last cut short) until the box lies in the disc, by the
/// rim, and off the arrow, the map's own name and the labels already placed.
fn map_names(pen: &mut Pen, shown: &Shown, turn: f32, drawn: &mut Drawn) {
    let meets = |a: [f32; 4], b: [f32; 4]| a[0] < b[2] && b[0] < a[2] && a[1] < b[3] && b[1] < a[3];
    // Whether a box (left, top, right, bottom in layout pixels) lies in the disc, short of its rim.
    let inside = |b: [f32; 4]| {
        let r = RADAR_R - 2.5 * RK;
        [(b[0], b[1]), (b[2], b[1]), (b[0], b[3]), (b[2], b[3])].iter().all(|p| (p.0 - RADAR.0).powi(2) + (p.1 - RADAR.1).powi(2) <= r * r)
    };
    let boxed = |c: (f32, f32), w: f32, h: f32| [c.0 - w / 2.0, c.1 - h / 2.0, c.0 + w / 2.0, c.1 + h / 2.0];
    let arrow = [RADAR.0 - 6.0 * RK, RADAR.1 - 12.0 * RK, RADAR.0 + 6.0 * RK, RADAR.1 + 8.0 * RK];
    let write = |pen: &mut Pen, text: &str, b: [f32; 4], size: f32, colour: [u8; 4]| {
        let r = pen.edged(Face::Words, Weight::Heavy, text, (b[0], b[3]), size, ink::SLANT, colour, shade(255), 0.9 * RK);
        Line { text: text.to_string(), rect: r, colour }
    };
    // The text at each size from `big` down to `small`, then cut ever shorter at `small`.
    let tries = |name: &str, big: f32, small: f32| {
        let mut out: Vec<(String, f32)> = Vec::new();
        let mut size = big;
        while size > small {
            out.push((name.to_string(), size));
            size -= 0.5 * RK;
        }
        let chars: Vec<char> = name.chars().collect();
        for n in (1..=chars.len()).rev() {
            let cut: String = chars[..n].iter().collect();
            out.push((if n == chars.len() { cut } else { format!("{}.", cut.trim_end()) }, small));
        }
        out
    };
    let mut taken = vec![arrow];
    if let Some(name) = shown.map.filter(|n| !n.is_empty()) {
        let mut last = None;
        for (text, size) in tries(name, 9.0 * RK, 6.0 * RK) {
            let (w, h) = (Pen::measure(Face::Words, Weight::Heavy, &text, size), Pen::cap(Face::Words, size));
            let b = boxed((RADAR.0, arrow[3] + 4.0 * RK + h / 2.0), w, h);
            last = Some((text, size, b));
            if inside(b) {
                break;
            }
        }
        if let Some((text, size, b)) = last {
            drawn.map = Some(write(pen, &text, b, size, CHALK));
            taken.push(b);
        }
    }
    for (k, name) in shown.around.iter().enumerate() {
        let Some(name) = name.filter(|n| !n.is_empty()) else { continue };
        let a = turn + k as f32 * FRAC_PI_2;
        let e = (a.sin(), -a.cos());
        let mut last = None;
        'fit: for (text, size) in tries(name, 7.5 * RK, 5.0 * RK) {
            let (w, h) = (Pen::measure(Face::Words, Weight::Heavy, &text, size), Pen::cap(Face::Words, size));
            // In from the rim along `e`, the farthest out the box lies in the disc — no nearer the
            // middle than [`AROUND_IN`] of the radius, or the text is made smaller.
            let mut t = RADAR_R;
            while t >= AROUND_IN * RADAR_R {
                let b = boxed((RADAR.0 + e.0 * t, RADAR.1 + e.1 * t), w, h);
                if inside(b) {
                    last = Some((text.clone(), size, b));
                    if !taken.iter().any(|&o| meets(b, o)) {
                        break 'fit;
                    }
                    break;
                }
                t -= 0.5 * RK;
            }
        }
        let Some((text, size, b)) = last else { continue };
        let line = write(pen, &text, b, size, BONE);
        taken.push(b);
        drawn.around.push((['N', 'E', 'S', 'W'][k], line));
    }
}

/// How wide control `c` is drawn `d` across in `buttons`' style (P281): a key's cap is as wide as
/// its name.
fn button_wide(buttons: &Buttons, c: Control, d: f32) -> f32 {
    match buttons.glyph(c, false) {
        Some(Glyph::Cap(k)) => (Pen::measure(Face::Words, Weight::Heavy, &k, 0.48 * d) + 0.5 * d).max(0.9 * d),
        Some(Glyph::Shoulder(w) | Glyph::Small(w)) => Pen::measure(Face::Words, Weight::Heavy, w, 0.5 * d) + 0.6 * d,
        _ => d,
    }
}

/// Control `c`, [`button_wide`] across and `d` high, centred on `at`, in `buttons`' style (P281):
/// the PlayStation's as the HUD always drew it.
fn button(pen: &mut Pen, buttons: &Buttons, c: Control, at: (f32, f32), d: f32) {
    let r = d / 2.0;
    match buttons.glyph(c, false) {
        Some(Glyph::Face(Style::PlayStation, _)) | None if c == Control::Circle => circle_button(pen, at, d),
        Some(Glyph::Face(Style::PlayStation, _)) | None if c == Control::Cross => cross_button(pen, at, d),
        // The HUD has only Circle's and Cross's PlayStation glyphs.
        Some(Glyph::Face(Style::PlayStation, _)) | None => {}
        Some(Glyph::Face(Style::Generic, i)) => {
            pen.disc(at, r, [0x1b, 0x14, 0x10, 255]);
            pen.circle(at, r, 0.1 * d / 1.6, [255, 255, 255, 153]);
            for (k, [dx, dy]) in pads::GENERIC_DOTS.into_iter().enumerate() {
                let p = (at.0 + dx * r, at.1 + dy * r);
                if k == i as usize {
                    pen.disc(p, 0.22 * r, WHITE);
                } else {
                    pen.circle(p, 0.18 * r, 0.06 * r, [255, 255, 255, 140]);
                }
            }
        }
        Some(Glyph::Face(style, i)) => {
            let (fill, ink) = pads::face_colours(style, i);
            pen.disc(at, r, fill);
            pen.circle(at, r, 0.1 * d / 1.6, [255, 255, 255, 153]);
            let (letter, size) = (pads::face_letter(style, i), 0.6 * d);
            let lw = Pen::measure(Face::Words, Weight::Heavy, letter, size);
            pen.text(Face::Words, Weight::Heavy, letter, (at.0 - lw / 2.0, at.1 + Pen::cap(Face::Words, size) / 2.0), size, 0.0, ink);
        }
        Some(Glyph::Cap(k)) => {
            let w = button_wide(buttons, c, d);
            pen.round([at.0 - w / 2.0, at.1 - 0.42 * d, w, 0.84 * d], 0.18 * d, [0xf5, 0xf0, 0xe8, 255], [0xd8, 0xcf, 0xc2, 255]);
            let size = 0.48 * d;
            let kw = Pen::measure(Face::Words, Weight::Heavy, &k, size);
            pen.text(Face::Words, Weight::Heavy, &k, (at.0 - kw / 2.0, at.1 + Pen::cap(Face::Words, size) / 2.0), size, 0.0, INK);
        }
        Some(Glyph::Shoulder(word) | Glyph::Small(word)) => {
            let w = button_wide(buttons, c, d);
            pen.round([at.0 - w / 2.0, at.1 - 0.4 * d, w, 0.8 * d], 0.3 * d, [0x1b, 0x14, 0x10, 255], [0x1b, 0x14, 0x10, 255]);
            let size = 0.5 * d;
            let ww = Pen::measure(Face::Words, Weight::Heavy, word, size);
            pen.text(Face::Words, Weight::Heavy, word, (at.0 - ww / 2.0, at.1 + Pen::cap(Face::Words, size) / 2.0), size, 0.0, WHITE);
        }
    }
}

/// A Circle button centred on `at`, `d` across.
fn circle_button(pen: &mut Pen, at: (f32, f32), d: f32) {
    pen.disc(at, d / 2.0, [0x1b, 0x14, 0x10, 255]);
    pen.circle(at, d / 2.0, 0.1 * d / 1.6, [255, 255, 255, 153]);
    pen.circle(at, d * 0.2, d * 0.07, CIRCLE);
}

/// The prompts, low and small at the bottom's middle: the machine switch's question with its black
/// Circle Accept pill (P103), and a challenge's start held on Circle with a ring filling.
fn prompts(pen: &mut Pen, shown: &Shown, drawn: &mut Drawn) {
    pen.corner = Corner::Bottom;
    let pad = 0.3 * EM;
    let act = 0.85 * EM;
    let btn = 1.6 * act;
    let pill_h = btn + 0.4 * act;
    let height = pill_h + 2.0 * pad;
    // Each prompt's width and how to draw it from its left.
    let mut parts: Vec<(f32, Box<dyn Fn(&mut Pen, f32, f32) -> Line>)> = Vec::new();
    let bw = button_wide(&shown.buttons, Control::Circle, btn);
    let pill = |words: &str| bw + 0.25 * act + 0.35 * act + Pen::measure(Face::Words, Weight::Heavy, words, act) + 0.8 * act;
    if let Some(m) = shown.offer {
        let q = crate::vehicle::offer_text(m).to_string();
        let buttons = shown.buttons.clone();
        let qw = Pen::measure(Face::Words, Weight::Heavy, &q, EM);
        let w = pad + 0.35 * EM + qw + 0.6 * EM + pill("Accept") + pad;
        parts.push((
            w,
            Box::new(move |pen: &mut Pen, x: f32, top: f32| {
                pen.round([x, top, w, height], 0.8 * EM, shade(115), shade(115));
                let mid = top + height / 2.0;
                let r = pen.text(Face::Words, Weight::Heavy, &q, (x + pad + 0.35 * EM, mid + Pen::cap(Face::Words, EM) / 2.0), EM, ink::SLANT, WHITE);
                act_pill(pen, &buttons, x + pad + 0.35 * EM + qw + 0.6 * EM, mid, "Accept", None);
                Line { text: q.clone(), rect: r, colour: WHITE }
            }),
        ));
    }
    if let Some(c) = shown.challenge.clone() {
        let ico = 1.9 * 0.95 * EM;
        let buttons = shown.buttons.clone();
        let nw = Pen::measure(Face::Words, Weight::Heavy, &c.name, EM).max(Pen::measure(Face::Words, Weight::Bold, &c.goal, 0.72 * EM));
        let w = pad + ico + 0.6 * EM + nw + 0.6 * EM + pill("Hold to start") + pad;
        parts.push((
            w,
            Box::new(move |pen: &mut Pen, x: f32, top: f32| {
                pen.round([x, top, w, height], 0.8 * EM, shade(115), shade(115));
                let mid = top + height / 2.0;
                let colour = overlay::activity_colour(c.activity);
                let at = (x + pad + ico / 2.0, mid);
                pen.disc(at, ico / 2.0, colour);
                let letter = match c.activity {
                    Activity::Hit => "H",
                    Activity::Run => "R",
                    Activity::Race => "M",
                    Activity::Stunt => "S",
                };
                let lw = Pen::measure(Face::Words, Weight::Heavy, letter, 0.95 * EM);
                pen.text(Face::Words, Weight::Heavy, letter, (at.0 - lw / 2.0, mid + Pen::cap(Face::Words, 0.95 * EM) / 2.0), 0.95 * EM, 0.0, INK);
                let nx = x + pad + ico + 0.6 * EM;
                let r = pen.text(Face::Words, Weight::Heavy, &c.name, (nx, mid - 0.05 * EM), EM, ink::SLANT, WHITE);
                pen.text(Face::Words, Weight::Bold, &c.goal, (nx, mid + 0.85 * EM), 0.72 * EM, ink::SLANT, BONE);
                act_pill(pen, &buttons, nx + nw + 0.6 * EM, mid, "Hold to start", Some(c.hold));
                Line { text: c.name.clone(), rect: r, colour: WHITE }
            }),
        ));
    }
    if parts.is_empty() {
        return;
    }
    let gap = 0.8 * EM;
    let total: f32 = parts.iter().map(|p| p.0).sum::<f32>() + gap * (parts.len() - 1) as f32;
    let mut x = overlay::LAYOUT.0 / 2.0 - total / 2.0;
    let top = PROMPT_FOOT - height;
    for (w, f) in &parts {
        let line = f(pen, x, top);
        drawn.prompts.push(line);
        x += w + gap;
    }
}

/// The black pill with the Circle and its word, its left at `x` and its middle at `mid`; a hold's
/// ring round the button, filled to `hold`.
fn act_pill(pen: &mut Pen, buttons: &Buttons, x: f32, mid: f32, words: &str, hold: Option<f32>) {
    let act = 0.85 * EM;
    let btn = 1.6 * act;
    let bw = button_wide(buttons, Control::Circle, btn);
    let h = btn + 0.4 * act;
    let w = 0.25 * act + bw + 0.35 * act + Pen::measure(Face::Words, Weight::Heavy, words, act) + 0.8 * act;
    pen.round([x, mid - h / 2.0, w, h], h / 2.0, shade(255), shade(255));
    let at = (x + 0.25 * act + bw / 2.0, mid);
    button(pen, buttons, Control::Circle, at, btn);
    if let Some(k) = hold {
        // The ring: short dashes round the button, as far as the hold has come.
        let r = btn / 2.0 + 0.22 * act;
        let steps = 32;
        for i in 0..(k.clamp(0.0, 1.0) * steps as f32).round() as usize {
            let (a, b) = (i as f32 / steps as f32 * TAU, (i + 1) as f32 / steps as f32 * TAU);
            let p = |t: f32| (at.0 + r * t.sin(), at.1 - r * t.cos());
            pen.bar(p(a), p(b), 0.12 * act, 0.12 * act, CHALK);
        }
    }
    let tx = x + 0.25 * act + bw + 0.35 * act;
    pen.text(Face::Words, Weight::Heavy, words, (tx, mid + Pen::cap(Face::Words, act) / 2.0), act, ink::SLANT, WHITE);
}

/// How far left, in frame pixels, what draws at frame box `drawn` (left, top, right, bottom) moves
/// to stand clear of the touch pad's face diamond (B82): nothing when it ends over △'s top, else its
/// right edge left of △, or of □ once it reaches down that far.
fn left_of_the_faces(room: Room, drawn: Option<[f32; 4]>) -> f32 {
    let Some(b) = drawn else { return 0.0 };
    if b[3] <= room.over_the_faces() {
        return 0.0;
    }
    (b[2] - (room.frame.0 - room.left_of_the_faces(b[3]))).max(0.0)
}

/// The top right: the marker menu while it is up, and under it the camera toast.
/// `below`, a frame y the column starts under: the meters', moved up here for the touch pad (P304);
/// `pad`, the touch pad over the frame while it is up, which the marker menu (B82), the camera
/// toast and the join cue (B95) stand left of.
#[allow(clippy::too_many_arguments)]
fn top_right(pen: &mut Pen, shown: &Shown, tracker: &Tracker, now: Instant, below: Option<f32>, pad: Option<Room>, drawn: &mut Drawn) {
    pen.corner = Corner::TopRight;
    let (right, mut top) = TOP_RIGHT;
    if let Some(y) = below {
        top = top.max((y - pen.view[1]) / pen.s + 0.7 * EM);
    }
    if let Some(p) = &shown.markers {
        // Never nearer than an EM to the score bar's right (P139), in this corner's layout x.
        let least = overlay::LAYOUT.0 - pen.view[2] / pen.s + SCORE_BAR[0] + SCORE_BAR[2] + EM;
        // Left of the touch pad's face diamond while it is up (B82): it stood over △.
        let right = match pad {
            Some(room) => right - left_of_the_faces(room, extent(pen, |pen, _| drop(panel(pen, p, right, top, least)))) / pen.s,
            None => right,
        };
        let d = panel(pen, p, right, top, least);
        top = d.rect_layout_bottom + 0.7 * EM;
        drawn.markers = Some(d.drawn);
    }
    // Each piece under the menu stands left of the face diamond too while the pad is up (B95).
    let clear = |pen: &Pen, part: &dyn Fn(&mut Pen, f32)| match pad {
        Some(room) => right - left_of_the_faces(room, extent(pen, |pen, _| part(pen, right))) / pen.s,
        None => right,
    };
    if let Some((name, alpha)) = tracker.toast(now) {
        let right = clear(pen, &|pen, right| drop(camera_toast(pen, name, right, top)));
        pen.alpha = alpha;
        let (line, h) = camera_toast(pen, name, right, top);
        pen.alpha = 1.0;
        drawn.camera = Some(line);
        top += h + 0.5 * EM;
    }
    if shown.join {
        let right = clear(pen, &|pen, right| drop(join_cue(pen, &shown.join_buttons, right, top)));
        drawn.join = Some(join_cue(pen, &shown.join_buttons, right, top));
    }
}

/// The camera toast naming preset `name`, its right edge at `right` and its top at `top`, in the
/// pen's alpha: its line and its height.
fn camera_toast(pen: &mut Pen, name: &str, right: f32, top: f32) -> (Line, f32) {
    let size = 1.1 * EM;
    let w = Pen::measure(Face::Words, Weight::Heavy, name, size) + 1.35 * EM;
    let h = size * 1.2 + 0.7 * EM;
    pen.round([right - w, top, w, h], h / 2.0, shade(128), shade(128));
    let r = pen.text(Face::Words, Weight::Heavy, name, (right - w + 0.9 * EM, top + h / 2.0 + Pen::cap(Face::Words, size) / 2.0), size, ink::SLANT, GREY);
    (Line { text: name.to_string(), rect: r, colour: GREY }, h)
}

/// What the join cue says after its Cross (P171).
pub const JOIN_WORDS: &str = "to join";

/// The join cue (P171), its right edge at `right` and its top at `top`: a dark pill holding
/// "Press", the Cross button and [`JOIN_WORDS`] — the join screen's open seat's words.
fn join_cue(pen: &mut Pen, buttons: &Buttons, right: f32, top: f32) -> Line {
    let size = 0.95 * EM;
    let d = 1.45 * size;
    let btn = button_wide(buttons, Control::Cross, d);
    let gap = 0.35 * size;
    let (pw, jw) = (Pen::measure(Face::Words, Weight::Heavy, "Press", size), Pen::measure(Face::Words, Weight::Heavy, JOIN_WORDS, size));
    let w = 0.9 * EM + pw + gap + btn + gap + jw + 0.9 * EM;
    let h = btn + 0.5 * EM;
    let left = right - w;
    pen.round([left, top, w, h], h / 2.0, shade(128), shade(128));
    let (mid, base) = (top + h / 2.0, top + h / 2.0 + Pen::cap(Face::Words, size) / 2.0);
    let first = pen.text(Face::Words, Weight::Heavy, "Press", (left + 0.9 * EM, base), size, ink::SLANT, WHITE);
    button(pen, buttons, Control::Cross, (left + 0.9 * EM + pw + gap + btn / 2.0, mid), d);
    let last = pen.text(Face::Words, Weight::Heavy, JOIN_WORDS, (left + 0.9 * EM + pw + gap + btn + gap, base), size, ink::SLANT, WHITE);
    let word = if buttons.style == Style::PlayStation { "\u{2715}".to_string() } else { buttons.word(Control::Cross) };
    Line { text: format!("Press {word} {JOIN_WORDS}"), rect: [first[0], first[1].min(last[1]), last[2], first[3].max(last[3])], colour: WHITE }
}

/// The Cross button, `d` across, as the Circle's is drawn: a black disc, its rim and the blue X.
fn cross_button(pen: &mut Pen, at: (f32, f32), d: f32) {
    pen.disc(at, d / 2.0, [0x1b, 0x14, 0x10, 255]);
    pen.circle(at, d / 2.0, 0.1 * d / 1.6, [255, 255, 255, 153]);
    let k = d * 0.2;
    pen.bar((at.0 - k, at.1 - k), (at.0 + k, at.1 + k), d * 0.06, d * 0.06, CROSS);
    pen.bar((at.0 - k, at.1 + k), (at.0 + k, at.1 - k), d * 0.06, d * 0.06, CROSS);
}

/// The join cue alone (P171) in view `view`'s top right, for a ride drawn under the original's HUD,
/// which has none of the ride HUD's pieces to stand among: as sprites into `out`, [`images`] counted
/// from `base`, at the HUD scale `scale`, its Cross in `buttons`' style.
pub fn join_sprites(out: &mut Vec<Sprite>, base: usize, view: [f32; 4], scale: f32, buttons: &Buttons) -> Line {
    let s = scale_of(view[2], view[3], scale);
    let mut pen = Pen { out, view, s, base, corner: Corner::TopRight, alpha: 1.0 };
    let (right, top) = TOP_RIGHT;
    join_cue(&mut pen, buttons, right, top)
}

/// [`join_sprites`] drawn into `frame`, which is the view's picture, on the CPU.
pub fn join_draw(frame: &mut Frame, scale: f32, buttons: &Buttons) -> Line {
    let mut out = Vec::new();
    let view = [0.0, 0.0, frame.width as f32, frame.height as f32];
    let line = join_sprites(&mut out, 0, view, scale, buttons);
    ink::raster(frame, &out, &images());
    line
}

/// The Settings' Show FPS counter (2026-10-29): the pictures a second the ride has drawn, averaged
/// over each [`FpsMeter::EVERY`] and shown until the next, so the number holds still enough to read.
/// Before the first half second has gone it reads `-- FPS`.
#[derive(Clone, Debug, Default)]
pub struct FpsMeter {
    since: Option<Instant>,
    frames: u32,
    shown: Option<u32>,
}

impl FpsMeter {
    /// How long each average runs: the counter changes about twice a second.
    pub const EVERY: Duration = Duration::from_millis(500);

    /// One picture drawn at `now`.
    pub fn frame(&mut self, now: Instant) {
        let Some(since) = self.since else {
            self.since = Some(now);
            return;
        };
        self.frames += 1;
        let spent = now.duration_since(since);
        if spent >= FpsMeter::EVERY {
            self.shown = Some((self.frames as f32 / spent.as_secs_f32()).round() as u32);
            self.since = Some(now);
            self.frames = 0;
        }
    }

    /// What the counter says.
    pub fn text(&self) -> String {
        match self.shown {
            Some(n) => format!("{n} FPS"),
            None => "-- FPS".into(),
        }
    }
}

/// Where the counter's right edge and baseline are, in the disc's 640x448 held to the top right:
/// above [`TOP_RIGHT`]'s pieces, small, in the frame's own corner and not a split view's.
const FPS_AT: (f32, f32) = (640.0 - 0.9 * EM, 2.0 * EM);
/// Layout pixels between the Show FPS line and the meters under it on a touch layout (P323).
const FPS_GAP: f32 = 0.3 * EM;

/// The frame box (left, top, right, bottom) the Show FPS line takes in a `frame` (width, height) at
/// the HUD scale `scale`, its outline in: as [`fps_sprites`] draws it, at its widest reading.
pub fn fps_line(frame: (f32, f32), scale: f32) -> [f32; 4] {
    let mut out = Vec::new();
    let line = fps_sprites(&mut out, 0, [0.0, 0.0, frame.0, frame.1], scale, "000 FPS");
    let corners = out.iter().flat_map(|s| s.corners);
    corners.fold(line.rect, |[l, t, r, b], [x, y]| [l.min(x), t.min(y), r.max(x), b.max(y)])
}

/// The Show FPS counter `text` (a [`FpsMeter::text`]) in frame `view`'s top right, as sprites into
/// `out`, [`images`] counted from `base`, at the HUD scale `scale`: once over the whole frame, after
/// every view's HUD, on the GPU and (by [`fps_draw`]) the software path alike.
pub fn fps_sprites(out: &mut Vec<Sprite>, base: usize, view: [f32; 4], scale: f32, text: &str) -> Line {
    let s = scale_of(view[2], view[3], scale);
    let mut pen = Pen { out, view, s, base, corner: Corner::TopRight, alpha: 1.0 };
    let size = 1.1 * EM;
    let (right, base_y) = FPS_AT;
    let w = Pen::measure(Face::Words, Weight::Heavy, text, size);
    let rect = pen.edged(Face::Words, Weight::Heavy, text, (right - w, base_y), size, 0.0, CHALK, shade(200), 0.08 * EM);
    Line { text: text.to_string(), rect, colour: CHALK }
}

/// [`fps_sprites`] drawn into `frame`, the whole window's picture, on the CPU.
pub fn fps_draw(frame: &mut Frame, scale: f32, text: &str) -> Line {
    let mut out = Vec::new();
    let view = [0.0, 0.0, frame.width as f32, frame.height as f32];
    let line = fps_sprites(&mut out, 0, view, scale, text);
    ink::raster(frame, &out, &images());
    line
}

/// What the slow drawing notice says (B167): what is wrong, then what to do about it.
pub const SLOW_DRAWING: [&str; 2] = ["Running without your graphics card", "The game will be slow. Update your graphics driver, then restart."];
/// How long the slow drawing notice stays from the ride's first picture, and the fade at its end.
const NOTICE: f32 = 12.0;
const NOTICE_FADE: f32 = 0.5;
/// The slow drawing notice's middle and top.
const NOTICE_AT: (f32, f32) = (320.0, 84.0);

/// The slow drawing notice's clock (B173): it starts at the ride's first picture the player sees,
/// not at the warm frame drawn behind the loading screen, which can take the whole notice's time.
#[derive(Clone, Copy, Debug, Default)]
pub struct NoticeClock(Option<Instant>);

impl NoticeClock {
    /// How long the notice has been up at `now`, s, for the picture being drawn.
    pub fn shown(&self, now: Instant) -> f32 {
        self.0.map_or(0.0, |since| now.duration_since(since).as_secs_f32())
    }

    /// A picture with the notice on it went to the window at `now`.
    pub fn seen(&mut self, now: Instant) {
        self.0.get_or_insert(now);
    }
}

/// The slow drawing notice ([`SLOW_DRAWING`]) high in the middle of frame `view`, `shown` seconds
/// since it came up, as sprites into `out`, as [`fps_sprites`] draws: once over the whole frame, after
/// every view's HUD. Its lines, or none once it is over.
pub fn notice_sprites(out: &mut Vec<Sprite>, base: usize, view: [f32; 4], scale: f32, shown: f32) -> Vec<Line> {
    if shown >= NOTICE {
        return Vec::new();
    }
    let s = scale_of(view[2], view[3], scale);
    let alpha = ((NOTICE - shown) / NOTICE_FADE).clamp(0.0, 1.0);
    let mut pen = Pen { out, view, s, base, corner: Corner::Top, alpha };
    let sizes = [1.1 * EM, 0.85 * EM];
    let widths = [0, 1].map(|i| Pen::measure(Face::Words, Weight::Heavy, SLOW_DRAWING[i], sizes[i]));
    let (w, h) = (widths[0].max(widths[1]) + 2.0 * EM, 3.3 * EM);
    let (middle, top) = NOTICE_AT;
    pen.round([middle - w / 2.0, top, w, h], 0.6 * EM, shade(190), shade(190));
    let mut lines = Vec::new();
    for (i, (base_y, colour)) in [(1.45 * EM, ORANGE), (2.7 * EM, WHITE)].into_iter().enumerate() {
        let rect = pen.text(Face::Words, Weight::Heavy, SLOW_DRAWING[i], (middle - widths[i] / 2.0, top + base_y), sizes[i], 0.0, colour);
        lines.push(Line { text: SLOW_DRAWING[i].to_string(), rect, colour });
    }
    lines
}

/// [`notice_sprites`] drawn into `frame`, the whole window's picture, on the CPU.
pub fn notice_draw(frame: &mut Frame, scale: f32, shown: f32) -> Vec<Line> {
    let mut out = Vec::new();
    let view = [0.0, 0.0, frame.width as f32, frame.height as f32];
    let lines = notice_sprites(&mut out, 0, view, scale, shown);
    ink::raster(frame, &out, &images());
    lines
}

struct PanelOut {
    drawn: PanelDrawn,
    rect_layout_bottom: f32,
}

/// A d-pad, `d` across, centred on `at`, `lit` its arms that count: left, right, down, up.
fn dpad(pen: &mut Pen, at: (f32, f32), d: f32, lit: [bool; 4]) {
    let (t, l) = (d / 3.0, d / 2.0);
    let dim = [DUST[0], DUST[1], DUST[2], 110];
    pen.round([at.0 - l, at.1 - t / 2.0, d, t], t * 0.3, dim, dim);
    pen.round([at.0 - t / 2.0, at.1 - l, t, d], t * 0.3, dim, dim);
    let arms = [[at.0 - l, at.1 - t / 2.0, l - t / 2.0, t], [at.0 + t / 2.0, at.1 - t / 2.0, l - t / 2.0, t], [at.0 - t / 2.0, at.1 + t / 2.0, t, l - t / 2.0], [at.0 - t / 2.0, at.1 - l, t, l - t / 2.0]];
    for (arm, on) in arms.iter().zip(lit) {
        if on {
            pen.round(*arm, t * 0.3, BONE, BONE);
        }
    }
}

/// The marker menu (the concept's, for `hud::draw_markers`): the dark panel, MARKERS and the
/// machine whose set it is, the five slots in their colours — filled where a marker is, the
/// selected one grown and ringed — the other players' pills, the selection's label, the Down/Up
/// hold's bar filling over [`HOLD_MS`] and the d-pad's legend.
///
/// P139: the + after the last slot while [`Panel::more`], and a row that grows leftward a slot at a
/// time until its left edge would come past `least` (layout x, the pen's corner); past that it keeps
/// its width and scrolls, a window of the row — the slots, the + and the players' pills after them —
/// that always holds the selection, an arrow on a side with more off it; the spawn (P135) stays
/// before it.
fn panel(pen: &mut Pen, p: &Panel, right: f32, top: f32, least: f32) -> PanelOut {
    let (pad_x, pad_top, pad_bottom, gap) = (0.8 * EM, 0.55 * EM, 0.5 * EM, 0.45 * EM);
    let head = 0.72 * EM;
    let slot_d = 1.75 * 0.95 * EM;
    let slot_gap = 0.4 * EM;
    let pill_size = 0.85 * EM;
    let pill_h = pill_size * 1.7;
    let label_size = 1.05 * EM;
    let small = 0.78 * label_size;
    let keys = 0.72 * EM;
    let dp = 1.6 * keys;
    let (label, note) = panel_label(p);
    // Widths.
    let pill_w = |seat: usize, name: &Option<String>| {
        let tag = format!("P{}", seat + 1);
        let mut w = Pen::measure(Face::Words, Weight::Bold, &tag, pill_size) + 1.2 * pill_size;
        if let Some(n) = name.as_ref().filter(|n| !n.trim().is_empty()) {
            w += 0.3 * pill_size + Pen::measure(Face::Words, Weight::Bold, n, pill_size);
        }
        w
    };
    // The spawn (P135) and a rule like the players' after it, before the row and never scrolled.
    let spawn_w = slot_d + slot_gap + 0.5 * EM;
    let legend = if p.pick == Pick::Spawn {
        [("pick", [true, true, false, false]), ("long hold: clear all", [false, false, true, false]), ("hold: ride to", [false, false, false, true])]
    } else {
        [("pick", [true, true, false, false]), ("hold: place", [false, false, true, false]), ("hold: ride to", [false, false, false, true])]
    };
    let legend_w: f32 = legend.iter().map(|(w, _)| dp + 0.3 * keys + Pen::measure(Face::Words, Weight::Bold, w, keys)).sum::<f32>() + 2.0 * 0.9 * keys;
    let label_w = Pen::measure(Face::Words, Weight::Heavy, &label, label_size) + 0.4 * label_size + Pen::measure(Face::Words, Weight::Bold, &note, small);
    let head_w = Pen::spaced_width(Weight::Bold, "MARKERS", head, 0.16 * head) + EM + Pen::spaced_width(Weight::Heavy, &p.machine.to_uppercase(), head, 0.16 * head);
    // The row (P139): the slots, the +, then the players' pills, each its lead (the gap before it)
    // and its width. All of it while the panel fits right of `least`; past that a window of it that
    // holds the selection, grown from the selection outward as far as fits.
    let n = p.filled.len();
    let mut items: Vec<(Pick, f32, f32)> = (0..n).map(|s| (Pick::Slot(s), slot_gap, slot_d)).collect();
    if p.more() {
        items.push((Pick::More, slot_gap, slot_d));
    }
    // The first pill's lead holds the bar that sets the players apart.
    let parted = 0.2 * EM + 0.1 * EM + 0.3 * EM;
    for (i, (seat, name)) in p.others.iter().enumerate() {
        items.push((Pick::Player(*seat), if i == 0 { parted + slot_gap } else { slot_gap }, pill_w(*seat, name)));
    }
    let arrow_w = 0.9 * EM;
    let span = |a: usize, b: usize| items[a..b].iter().map(|i| i.1 + i.2).sum::<f32>() - items[a].1;
    let rest = legend_w.max(label_w).max(head_w);
    let room = ((right - least) - 2.0 * pad_x - spawn_w).max(rest - spawn_w);
    let on = items.iter().position(|i| i.0 == p.pick).unwrap_or(0);
    let (first, last) = if span(0, items.len()) <= room {
        (0, items.len())
    } else {
        let fits = |a: usize, b: usize| span(a, b) + ((a > 0) as u8 + (b < items.len()) as u8) as f32 * arrow_w <= room;
        let (mut a, mut b) = (on, on + 1);
        loop {
            let right_ok = b < items.len() && fits(a, b + 1);
            if right_ok {
                b += 1;
            }
            let left_ok = a > 0 && fits(a - 1, b);
            if left_ok {
                a -= 1;
            }
            if !right_ok && !left_ok {
                break;
            }
        }
        (a, b)
    };
    let arrows = [first > 0, last < items.len()];
    let arrows_w = arrows.iter().filter(|&&a| a).count() as f32 * arrow_w;
    let line_w = spawn_w + span(first, last) + arrows_w;
    let inner = line_w.max(rest);
    let w = inner + 2.0 * pad_x;
    let rows = [head * 1.2, slot_d * 1.18, label_size * 1.3, 0.3 * EM, dp];
    let h = pad_top + rows.iter().sum::<f32>() + gap * (rows.len() - 1) as f32 + pad_bottom;
    let (x, left) = (right - w, right - w + pad_x);
    pen.round([x, top, w, h], 1.2 * EM, shade(128), shade(128));
    let mut drawn = PanelDrawn { rect: pen.rect([x, top, w, h]), label: format!("{label} {note}").trim().to_string(), ..PanelDrawn::default() };
    // The head.
    let mut y = top + pad_top;
    let base = y + rows[0] / 2.0 + Pen::cap(Face::Words, head) / 2.0;
    pen.spaced(Weight::Bold, "MARKERS", (left, base), head, 0.16 * head, ink::SLANT, DUST);
    let machine = p.machine.to_uppercase();
    let mw = Pen::spaced_width(Weight::Heavy, &machine, head, 0.16 * head);
    pen.spaced(Weight::Heavy, &machine, (right - pad_x - mw, base), head, 0.16 * head, ink::SLANT, BONE);
    y += rows[0] + gap;
    // The slots, the + and the players.
    let mid = y + rows[1] / 2.0;
    drawn.first = first;
    drawn.arrows = arrows;
    let chevron = |pen: &mut Pen, at: f32, left: bool| {
        let (w, h) = (0.3 * EM, 0.55 * EM);
        let (tip, back) = if left { (at + 0.25 * EM, at + 0.25 * EM + w) } else { (at + arrow_w - 0.25 * EM, at + arrow_w - 0.25 * EM - w) };
        pen.bar((back, mid - h), (tip, mid), 0.07 * EM, 0.07 * EM, BONE);
        pen.bar((tip, mid), (back, mid + h), 0.07 * EM, 0.07 * EM, BONE);
    };
    let mut at = left;
    {
        let on = p.pick == Pick::Spawn;
        let c = (at + slot_d / 2.0, mid);
        let r = slot_d / 2.0 * if on { 1.18 } else { 1.0 };
        if on {
            pen.disc(c, r + 0.3 * EM, CHALK);
            pen.disc(c, r + 0.14 * EM, INK);
        }
        let ring = if p.home { BONE } else { [245, 240, 232, 89] };
        pen.disc(c, r, shade(77));
        pen.circle(c, r, 0.13 * EM, ring);
        let size = 0.95 * EM * if on { 1.18 } else { 1.0 };
        let nw = Pen::measure(Face::Words, Weight::Heavy, "S", size);
        pen.text(Face::Words, Weight::Heavy, "S", (c.0 - nw / 2.0, mid + Pen::cap(Face::Words, size) / 2.0), size, 0.0, if p.home { CHALK } else { DUST });
        drawn.spawn = (pen.px(c), r * pen.s, on);
        at += slot_d + slot_gap;
        pen.round([at, mid - 0.7 * EM, 0.1 * EM, 1.4 * EM], 0.05 * EM, [245, 240, 232, 64], [245, 240, 232, 64]);
        at += 0.5 * EM;
    }
    if arrows[0] {
        chevron(pen, at, true);
        at += arrow_w;
    }
    for (k, &(item, lead, width)) in items.iter().enumerate().take(last).skip(first) {
        if k > first {
            at += lead;
            if matches!(item, Pick::Player(_)) && lead > slot_gap {
                let bar = at - lead + 0.2 * EM;
                pen.round([bar, mid - 0.7 * EM, 0.1 * EM, 1.4 * EM], 0.05 * EM, [245, 240, 232, 64], [245, 240, 232, 64]);
            }
        }
        let on = p.pick == item;
        match item {
            Pick::Slot(_) | Pick::More => {
                let plus = item == Pick::More;
                let s = if let Pick::Slot(s) = item { s } else { n };
                let colour = if plus { CHALK } else { overlay::marker_colour(s) };
                let set = !plus && p.filled[s];
                let c = (at + slot_d / 2.0, mid);
                let r = slot_d / 2.0 * if on { 1.18 } else { 1.0 };
                if on {
                    pen.disc(c, r + 0.3 * EM, CHALK);
                    pen.disc(c, r + 0.14 * EM, INK);
                }
                if set {
                    pen.disc(c, r, colour);
                } else {
                    pen.disc(c, r, shade(77));
                    pen.circle(c, r, 0.13 * EM, if plus { [CHALK[0], CHALK[1], CHALK[2], 140] } else { colour });
                }
                if plus {
                    let arm = 0.45 * r;
                    pen.bar((c.0 - arm, mid), (c.0 + arm, mid), 0.09 * EM, 0.09 * EM, CHALK);
                    pen.bar((c.0, mid - arm), (c.0, mid + arm), 0.09 * EM, 0.09 * EM, CHALK);
                    drawn.more = Some((pen.px(c), r * pen.s, on));
                } else {
                    let label = (s + 1).to_string();
                    let size = 0.95 * EM * if on { 1.18 } else { 1.0 };
                    let nw = Pen::measure(Face::Words, Weight::Heavy, &label, size);
                    pen.text(Face::Words, Weight::Heavy, &label, (c.0 - nw / 2.0, mid + Pen::cap(Face::Words, size) / 2.0), size, 0.0, if set { INK } else { CHALK });
                    drawn.slots.push((pen.px(c), r * pen.s, on, set));
                }
            }
            Pick::Player(seat) => {
                let name = p.others.iter().find(|(o, _)| *o == seat).and_then(|(_, n)| n.as_ref());
                let b = [at, mid - pill_h / 2.0, width, pill_h];
                if on {
                    pen.round(b, pill_h / 2.0, MAROON.0, MAROON.1);
                }
                pen.ring(b, pill_h / 2.0, 0.1 * pill_size, if on { CHALK } else { [245, 240, 232, 89] });
                let tag = format!("P{}", seat + 1);
                let base = mid + Pen::cap(Face::Words, pill_size) / 2.0;
                let mut tx = at + 0.6 * pill_size;
                pen.text(Face::Words, Weight::Bold, &tag, (tx, base), pill_size, ink::SLANT, if on { BONE } else { DUST });
                tx += Pen::measure(Face::Words, Weight::Bold, &tag, pill_size) + 0.3 * pill_size;
                if let Some(n) = name.filter(|n| !n.trim().is_empty()) {
                    pen.text(Face::Words, Weight::Bold, n, (tx, base), pill_size, ink::SLANT, if on { CHALK } else { BONE });
                }
                drawn.players.push((seat, on, pen.rect(b)));
            }
            Pick::Spawn => unreachable!("the spawn is drawn before the row"),
        }
        at += width;
    }
    if arrows[1] {
        chevron(pen, at, false);
    }
    y += rows[1] + gap;
    // The label.
    let base = y + rows[2] / 2.0 + Pen::cap(Face::Words, label_size) / 2.0;
    pen.text(Face::Words, Weight::Heavy, &label, (left, base), label_size, ink::SLANT, GREY);
    let lw = Pen::measure(Face::Words, Weight::Heavy, &label, label_size);
    pen.text(Face::Words, Weight::Bold, &note, (left + lw + 0.4 * label_size, base), small, ink::SLANT, DUST);
    y += rows[2] + gap;
    // The hold.
    let k = p.holding.min(HOLD_MS) as f32 / HOLD_MS as f32;
    let fired = p.holding >= HOLD_MS;
    pen.round([left, y, inner, rows[3]], rows[3] / 2.0, [255, 255, 255, 31], [255, 255, 255, 31]);
    if k > 0.0 {
        let c = if fired { FIRED } else { BONE };
        pen.round([left, y, (inner * k).max(rows[3]), rows[3]], rows[3] / 2.0, c, c);
    }
    drawn.hold = k;
    drawn.fired = fired;
    y += rows[3] + gap;
    // The legend.
    let mid = y + dp / 2.0;
    let mut at = left;
    for (words, lit) in legend {
        dpad(pen, (at + dp / 2.0, mid), dp, lit);
        at += dp + 0.3 * keys;
        pen.text(Face::Words, Weight::Bold, words, (at, mid + Pen::cap(Face::Words, keys) / 2.0), keys, ink::SLANT, DUST);
        at += Pen::measure(Face::Words, Weight::Bold, words, keys) + 0.9 * keys;
    }
    PanelOut { drawn, rect_layout_bottom: top + h }
}

/// How long [`Tracker`]'s pieces last, for the tests: the pop in, a banked combo's hold, the
/// play-out, the score's flash and the camera toast.
pub const TIMES: [Duration; 5] = [
    Duration::from_millis((POP * 1000.0) as u64),
    Duration::from_millis((HOLD * 1000.0) as u64),
    Duration::from_millis((OUT * 1000.0) as u64),
    Duration::from_millis((FLASH * 1000.0) as u64),
    Duration::from_millis((TOAST * 1000.0) as u64),
];

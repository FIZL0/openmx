//! Video presets and the Auto preset (P223), as opentennis's `hst-base/src/graphics.rs` (its P53,
//! B412, B343, B345, B364, B538, B547, B644): the Graphics tab's rows that cost frames, set together
//! by a preset — High, Medium, Low, Deck or Phone — or by Auto, which picks one for the device it runs
//! on ([`Device::here`], [`pick`]) and, while it is on, times the first seconds of every ride and steps
//! the rows down a notch at a time ([`cheaper`], [`Tune`]) until the display's rate holds. Changing any
//! of the rows by hand turns Auto off. Drawing only: the simulation's tick and RNG never see any of it.
//!
//! What opentennis has and this does not: MSAA (the renderer has none) and a separate cull switch
//! (actors out of view are always culled now, `game_render::gpu`, as nothing is lost by it).

use super::{Filtering, FrameLimit, RenderScale, Settings};
use game_render::shadow::{ShadowQuality, Shadows};
use game_render::world::Graphics;
use game_sim::tiles::Reach;
use ps2_float::F;

/// How detailed the models are drawn (P223, opentennis's Mesh, B364): the disc's own level-of-detail
/// pick, or its coarser models at half the distance.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Detail {
    #[default]
    Full,
    Reduced,
}

impl Detail {
    pub const ALL: [Detail; 2] = [Detail::Full, Detail::Reduced];

    pub fn label(self) -> &'static str {
        match self {
            Detail::Full => "Full",
            Detail::Reduced => "Reduced",
        }
    }

    pub fn word(self) -> &'static str {
        match self {
            Detail::Full => "full",
            Detail::Reduced => "reduced",
        }
    }

    pub fn from_word(w: &str) -> Option<Detail> {
        Detail::ALL.into_iter().find(|d| d.word() == w)
    }

    /// The renderer's `lod_bias`.
    pub fn lod_bias(self) -> f32 {
        match self {
            Detail::Full => 1.0,
            Detail::Reduced => 2.0,
        }
    }

    /// The renderer's `sharp_reach` in feet, `None` for everywhere (F97). Every detail keeps the
    /// splat per pixel everywhere (B78): F97 had Reduced draw a world's disc maps' ground from their
    /// baked pages alone (iPhone 15 Pro at mxu_free07: GPU frame 9.5 -> 6.1 ms, research/f97), but
    /// on the phone the ground and roads went blurry, as before MD35, and the user called it a
    /// regression. 9.5 ms is still inside a 60 fps frame, and P399's scale ladder steps down when
    /// it is not. The renderer's switch stays for views-off.txt's "splat" step.
    pub fn sharp_reach(self) -> Option<f32> {
        match self {
            Detail::Full | Detail::Reduced => None,
        }
    }
}

/// The rows a preset sets: every Graphics tab row that costs frames. World Sky, Leaves and the
/// texture packs are looks rather than costs, and VSync is the player's, so no preset touches them.
/// The plants are always openmx's smooth ones (2026-10-29: the original's plant detail fades in
/// bushes that are not there), so there is no plants row for a preset to set either.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Look {
    pub draw: Graphics,
    pub filtering: Filtering,
    pub shadows: Shadows,
    pub shadow_quality: ShadowQuality,
    pub detail: Detail,
    pub scale: RenderScale,
    pub limit: FrameLimit,
}

impl Look {
    /// The rows as `s` has them.
    pub fn of(s: &Settings) -> Look {
        Look {
            draw: s.graphics,
            filtering: s.filtering,
            shadows: s.shadows,
            shadow_quality: s.shadow_quality,
            detail: s.detail,
            scale: s.render_scale,
            limit: s.frame_limit,
        }
    }

    /// Set the rows on `s`.
    pub fn apply(self, s: &mut Settings) {
        s.graphics = self.draw;
        s.filtering = self.filtering;
        s.shadows = self.shadows;
        s.shadow_quality = self.shadow_quality;
        s.detail = self.detail;
        s.render_scale = self.scale;
        s.frame_limit = self.limit;
    }
}

/// The presets, best looking first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Preset {
    /// Everything as openmx draws it at its best: every shadow (Shadows All, the baked world's too,
    /// at High quality: free09 at 1920x1080, 0.5 ms a frame over On, the frame rate held,
    /// 2026-10-30), 16x filtering, the resolution only dropped when frames run long (Render Scale
    /// Auto), and the fog eight times the original's (Farther), so the distance still hazes out
    /// (user 2026-11-03: Whole Map is a Draw Distance choice, no preset's). What a desktop GPU gets.
    High,
    /// High's look with the speed-ups on: the movers' shadows alone, Shadows On.
    Medium,
    /// The cheapest that still looks like the game: Far fog (four times the original's) and the
    /// movers' shadows at Low quality, at half scale, 2x filtering and coarser models. Not the
    /// original's near fog nor no shadows (2026-10-29): a weak device loses pixels instead.
    Low,
    /// The Steam Deck's: its native 1280×800 drawn whole, Far fog, the movers' shadows at High, 8x.
    Deck,
    /// A phone's (P215, opentennis's B351/B413): the movers' shadows at Low quality (two 1024 maps
    /// of a few models, about what the original's per racer cost: free09 at 1920x1080 on the
    /// desktop, 0.2 ms a frame over Original, 2026-10-30), 75% scale, the fog four times
    /// the original's, 4x filtering, coarser models and 60 frames a second at most (a 120 Hz
    /// screen's battery).
    Phone,
}

impl Preset {
    pub const ALL: [Preset; 5] = [Preset::High, Preset::Medium, Preset::Low, Preset::Deck, Preset::Phone];

    pub fn label(self) -> &'static str {
        match self {
            Preset::High => "High",
            Preset::Medium => "Medium",
            Preset::Low => "Low",
            Preset::Deck => "Steam Deck",
            Preset::Phone => "Phone",
        }
    }

    pub fn look(self) -> Look {
        let high = Look {
            draw: Graphics::Farther,
            filtering: Filtering::X16,
            shadows: Shadows::All,
            shadow_quality: ShadowQuality::High,
            detail: Detail::Full,
            scale: RenderScale::Auto,
            limit: FrameLimit::Off,
        };
        match self {
            Preset::High => high,
            Preset::Medium => Look { shadows: Shadows::On, ..high },
            Preset::Low => Look {
                draw: Graphics::Far,
                filtering: Filtering::X2,
                shadows: Shadows::On,
                shadow_quality: ShadowQuality::Low,
                detail: Detail::Reduced,
                scale: RenderScale::Half,
                limit: FrameLimit::Off,
            },
            Preset::Deck => Look { draw: Graphics::Far, filtering: Filtering::X8, shadows: Shadows::On, scale: RenderScale::Full, ..high },
            Preset::Phone => Look {
                draw: Graphics::Far,
                filtering: Filtering::X4,
                shadows: Shadows::On,
                shadow_quality: ShadowQuality::Low,
                detail: Detail::Reduced,
                scale: RenderScale::ThreeQuarters,
                limit: FrameLimit::Fps(60),
            },
        }
    }

    /// The preset whose rows `look` are, if any.
    pub fn of(look: Look) -> Option<Preset> {
        Preset::ALL.into_iter().find(|p| p.look() == look)
    }

    /// High's rows before P268, the whole map drawn: what a settings.txt that chose High then has,
    /// which [`Look::renewed`] reads as High's now.
    pub fn old_high() -> Look {
        Look { draw: Graphics::Full, ..Preset::High.look() }
    }
}

impl Look {
    /// `self` as a settings.txt read it: High's old rows ([`Preset::old_high`]) are High's now, so a
    /// player who chose High before P268 is not left on Custom; any other look as it is.
    pub fn renewed(self) -> Look {
        if self == Preset::old_high() { Preset::High.look() } else { self }
    }
}

/// The Preset row's choices: Auto, each preset, and Custom last (shown, never picked: a press from it
/// goes on to Auto).
pub fn row_labels() -> Vec<&'static str> {
    std::iter::once("Auto").chain(Preset::ALL.map(Preset::label)).chain(std::iter::once("Custom")).collect()
}

/// The Preset row's choice for `s`: 0 Auto, 1.. a preset, the last Custom.
pub fn row_at(s: &Settings) -> usize {
    if s.video_auto {
        return 0;
    }
    match Preset::of(Look::of(s)) {
        Some(p) => 1 + Preset::ALL.iter().position(|&q| q == p).unwrap_or(0),
        None => 1 + Preset::ALL.len(),
    }
}

/// The Preset row set to choice `i` of [`row_labels`]: Auto picks for this device again, a preset
/// sets its rows, and Custom (which a press only lands on by stepping past the ends) is Auto.
pub fn set_row(s: &mut Settings, i: usize) {
    match i.checked_sub(1).and_then(|i| Preset::ALL.get(i)) {
        Some(p) => {
            s.video_auto = false;
            p.look().apply(s);
        }
        None => {
            s.video_auto = true;
            pick(&Device::here()).apply(s);
            // Where the processor draws, its cheapest again (B171).
            if s.card_look.take().is_some() {
                without_card(s);
            }
        }
    }
}

// ---------------------------------------------------------------- the device

/// What the Auto preset picks from ([`pick`]), opentennis's P53. Safari hides the model and the GPU,
/// so the browser gives the screen (CSS px and DPR), the cores and `deviceMemory` (Chromium only); the
/// iPhone app gives the model and the memory.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Device {
    /// A phone or tablet: the browser on a touch screen, or the iPhone app.
    pub touch: bool,
    pub steam_deck: bool,
    /// The app's device model, iOS's `hw.machine` (`iPhone14,5`).
    pub model: Option<String>,
    /// The screen in CSS px, narrow side first; 0 unknown.
    pub css: [u32; 2],
    /// Device pixels per CSS px; 0 unknown.
    pub dpr: f32,
    /// CPU cores; 0 unknown.
    pub cores: u32,
    /// Memory in MB; 0 unknown (Safari, Firefox).
    pub ram_mb: u32,
}

impl Device {
    /// This device.
    pub fn here() -> Device {
        // Filled in further on a browser and an iPhone.
        #[allow(unused_mut)]
        let mut d = Device {
            touch: cfg!(any(target_os = "ios", target_os = "android")),
            steam_deck: std::env::var("SteamDeck").is_ok_and(|v| v == "1"),
            cores: std::thread::available_parallelism().map_or(0, |n| n.get() as u32),
            ..Device::default()
        };
        #[cfg(target_arch = "wasm32")]
        crate::host_device(&mut d);
        #[cfg(target_os = "ios")]
        {
            d.model = openmx_ios::model();
            d.ram_mb = openmx_ios::memory_mb();
        }
        // The Android phone's (P308): its model, and the memory /proc says it has.
        #[cfg(target_os = "android")]
        {
            d.model = openmx_android::model();
            let info = std::fs::read_to_string("/proc/meminfo").unwrap_or_default();
            let kb = info.lines().find_map(|l| l.strip_prefix("MemTotal:")?.trim().strip_suffix("kB")?.trim().parse::<u64>().ok());
            d.ram_mb = kb.map_or(0, |k| (k / 1024) as _);
        }
        d
    }

    /// How many [`cheaper`] steps below Phone a phone or tablet starts (0–5). Biased high: the timing
    /// in a ride steps down from there and never up, so only signs of a weaker device lower it.
    pub fn steps(&self) -> u32 {
        let mut n = match self.model.as_deref().and_then(ios_tier) {
            Some(n) => n,
            None => {
                let mut n = 0;
                // Chromium's deviceMemory: a core count only means something beside it (Safari's is
                // not the device's).
                if self.ram_mb > 0 {
                    if self.ram_mb <= 3 * 1024 || (1..=4).contains(&self.cores) {
                        n = 2;
                    } else if self.ram_mb <= 4 * 1024 {
                        n = 1;
                    }
                } else if self.model.is_none() {
                    // Safari on an iPhone: its screen narrows down the generation.
                    n = iphone_screen_tier(self.css, self.dpr);
                }
                n
            }
        };
        // A tablet's many pixels: one more.
        let px = self.css[0] as f32 * self.css[1] as f32 * self.dpr * self.dpr;
        if px > 4.5e6 {
            n += 1;
        }
        n.min(5)
    }
}

/// An iOS model identifier's steps below Phone: an iPhone 15 Pro (`iPhone16,1`) or newer, or an M1
/// iPad or newer, 0; an iPhone 13/14 (`iPhone14`/`15`) 1; older 2.
fn ios_tier(model: &str) -> Option<u32> {
    let (kind, rest) = model.split_at(model.find(|c: char| c.is_ascii_digit())?);
    let major: u32 = rest.split(',').next()?.parse().ok()?;
    match kind {
        "iPhone" => Some(if major >= 16 { 0 } else if major >= 14 { 1 } else { 2 }),
        "iPad" => Some(if major >= 13 { 0 } else { 2 }),
        _ => None,
    }
}

/// Safari on an iPhone, by its screen (CSS px at DPR 2 or 3): the sizes only iPhones up to the 14 and
/// the 16e have 1, the ones before the X and the XR/11 2, anything else 0.
fn iphone_screen_tier([w, h]: [u32; 2], dpr: f32) -> u32 {
    if dpr < 2.0 {
        return 0;
    }
    match (w.min(h), w.max(h)) {
        (375, 667) | (414, 736) | (414, 896) => 2,
        (375, 812) | (360, 780) | (390, 844) | (428, 926) => 1,
        _ => 0,
    }
}

/// The Auto preset's first pick on `d`: the Deck's on a Deck, High elsewhere off a touch screen, and
/// Phone stepped down by [`Device::steps`] on a phone or tablet.
pub fn pick(d: &Device) -> Look {
    if d.steam_deck {
        return Preset::Deck.look();
    }
    if !d.touch {
        return Preset::High.look();
    }
    let mut look = Preset::Phone.look();
    for _ in 0..d.steps() {
        look = cheaper(look).unwrap_or(look);
    }
    look
}

/// The biggest side a model's texture is uploaded at on `d` (P223, opentennis's B538): 512 on a phone
/// or tablet, whose memory a texture pack's 2048s fill; none elsewhere.
pub fn texture_cap(d: &Device) -> u32 {
    if d.touch { 512 } else { 0 }
}

/// How far a world's tiles, paint and ground are held from a rider on `d`, and how near its ground is
/// built at full detail (P301), or None for the desktop's (6000/9000 ft, fine to 2500/3500). A phone
/// or tablet holds half that: an iPhone 15 Pro was closed at a 5.2 GiB footprint in a world ride,
/// with the GPU's memory counted in it. On the desktop the shorter reach took world_mxvatv's load
/// from 2233 to 1644 MB (RSS and GPU) and world_ultra's from 3351 to 2774 MB, and the ride's hash
/// stayed the same: past the load reach the stand-in's coarse ground is drawn.
pub fn world_reach(d: &Device) -> Option<(Reach, Reach)> {
    d.touch.then_some((Reach { load: F(3000.0), drop: F(4500.0) }, Reach { load: F(1500.0), drop: F(2200.0) }))
}

/// Whether a world's ground is held lean on the GPU on `d` (P301a, [`game_render::gpu::WORLD_LEAN`]):
/// on a phone or tablet, its pages at 128 px and its detail maps at 256 at most, and its vertex
/// pages 32 MiB at most. On the desktop that took the GPU's share of a world ride at the phone's
/// reach down by a quarter or so (journal P301a); the ride's hash is the same.
pub fn world_lean(d: &Device) -> bool {
    d.touch
}

/// One step cheaper, or `None` at the bottom: the speed-ups first (Shadows All to On, the movers'
/// alone), then the fog in to Far, a fixed scale down to 75%, Shadow Quality High to Low, filtering
/// down to 4x, coarser models, half scale, 2x (Phone to Low), Shadow Quality Low to the original's,
/// 40% scale, filtering off. A frame limit under 60 is lifted to 60: a step is never a 30 cap.
///
/// The ladder never goes below Far fog or the original's shadow (2026-10-29): the original's near
/// fog and no shadows at all were what made a phone look bad, so a weak device gives up pixels and
/// filtering instead. A look already below them (picked by hand) is left there.
pub fn cheaper(l: Look) -> Option<Look> {
    let mut c = l;
    if l.shadows == Shadows::All {
        c.shadows = Shadows::On;
    } else if l.draw.multiple().is_none_or(|k| k > game_render::world::FAR_FOG) {
        // The Fog slider's further steps (P276) come in to Farther, then Far.
        c.draw = if l.draw.multiple().is_none_or(|k| k > game_render::world::FARTHER_FOG) { Graphics::Farther } else { Graphics::Far };
    } else if l.scale == RenderScale::Full {
        c.scale = RenderScale::ThreeQuarters;
    } else if l.shadows != Shadows::Off && l.shadow_quality == ShadowQuality::High {
        c.shadow_quality = ShadowQuality::Low;
    } else if matches!(l.filtering, Filtering::X16 | Filtering::X8) {
        c.filtering = Filtering::X4;
    } else if l.detail == Detail::Full {
        c.detail = Detail::Reduced;
    } else if matches!(l.scale, RenderScale::Auto | RenderScale::ThreeQuarters) {
        c.scale = RenderScale::Half;
    } else if l.filtering == Filtering::X4 {
        c.filtering = Filtering::X2;
    } else if l.shadows != Shadows::Off && l.shadow_quality == ShadowQuality::Low {
        c.shadow_quality = ShadowQuality::Original;
    } else if l.scale == RenderScale::Half {
        c.scale = RenderScale::Forty;
    } else if l.filtering != Filtering::Off {
        c.filtering = Filtering::Off;
    } else {
        return None;
    }
    if let FrameLimit::Fps(n) = c.limit
        && n < 60
    {
        c.limit = FrameLimit::Fps(60);
    }
    Some(c)
}

// ---------------------------------------------------------------- no graphics card

/// `l` at the bottom of [`cheaper`]'s ladder: what a ride starts on where the processor draws (B171),
/// Windows' Basic Render Driver or Mesa's llvmpipe, which are too slow for [`Tune`] to time and step
/// down (it takes a frame over 0.25 s for a pause). Still the ladder's floor: Far fog and the
/// original's shadow, or a look already below them as it is. The frame limit stays.
pub fn cheapest(l: Look) -> Look {
    let mut c = l;
    while let Some(next) = cheaper(c) {
        c = next;
    }
    Look { limit: l.limit, ..c }
}

/// The Auto preset where the processor draws (B171): the rows of `s` at their [`cheapest`], the ones
/// they had kept in [`Settings::card_look`] for the file. Rows picked by hand are left.
pub fn without_card(s: &mut Settings) {
    if s.video_auto && s.card_look.is_none() {
        let own = Look::of(s);
        s.card_look = Some(own);
        cheapest(own).apply(s);
    }
}

/// The rows the settings file gets: `s`'s, or under Auto where the processor draws, the ones its
/// graphics card had ([`without_card`]), so the ride looks as before once the driver works again. A
/// row changed since is written as it is.
pub fn saved(s: &Settings) -> Look {
    let now = Look::of(s);
    let Some(card) = s.card_look.filter(|_| s.video_auto) else { return now };
    let cheap = cheapest(card);
    Look {
        draw: if now.draw == cheap.draw { card.draw } else { now.draw },
        filtering: if now.filtering == cheap.filtering { card.filtering } else { now.filtering },
        shadows: if now.shadows == cheap.shadows { card.shadows } else { now.shadows },
        shadow_quality: if now.shadow_quality == cheap.shadow_quality { card.shadow_quality } else { now.shadow_quality },
        detail: if now.detail == cheap.detail { card.detail } else { now.detail },
        scale: if now.scale == cheap.scale { card.scale } else { now.scale },
        limit: now.limit,
    }
}

// ---------------------------------------------------------------- timing a ride

/// [`Tune`]: the ride before timing starts (its loading hitches), one timed window, the wait after a
/// step for it to take hold, and the most timed riding a ride, in seconds.
const AUTO_SKIP: f32 = 3.0;
const AUTO_WINDOW: f32 = 2.0;
const AUTO_SETTLE: f32 = 1.0;
const AUTO_SPAN: f32 = 16.0;
/// F96: a frame that took this many of the target's intervals or more missed the display's refresh.
const MISSED_AT: f32 = 1.5;
/// F96: the missed frames a 2 s window may have and still hold: an iPhone 15 Pro riding
/// world_mxu_free at Phone missed 1-3 a second (57-59 fps), which the 93% rule, its slowest 5% left
/// out, read as holding.
const AUTO_MISSES: usize = 2;
/// F96: after the timing is through, the ride is still watched in windows this long, s: a world's
/// heavier tiles come long after the first 16 s (the iPhone's GPU went from 5 to 14 ms a frame).
const WATCH_WINDOW: f32 = 10.0;
/// F96: the missed frames a watched window may have, per second of it, and still hold: 0.6 a
/// second, 6 in 10 s at 60 fps. Two such windows in a row step one notch cheaper.
const WATCH_MISSES: f32 = 0.6;

/// The Auto preset in a ride (opentennis's `auto_tune`): after its first seconds, times 2 s windows and
/// steps one notch cheaper ([`cheaper`]) after each that falls under 93% of 60 fps — or of the
/// display's rate when that is lower: a phone in Low Power Mode at 30 Hz is not the game's fault —
/// or that misses more than [`AUTO_MISSES`] frames (F96), until two in a row hold, the bottom is
/// reached, or 16 s have been timed. Then it watches the rest of the ride in 10 s windows, and two in
/// a row that each miss more than 0.6 frames a second step one notch cheaper too (F96). Never steps
/// up; each ride checks again (a heavier track).
#[derive(Default)]
pub struct Tune {
    /// The ride's time so far, s.
    played: f32,
    /// Timed riding this ride, s.
    timed: f32,
    /// Waiting after a step until this ride time.
    settle: f32,
    /// The window's frame times.
    window: Vec<f32>,
    /// Windows in a row that held.
    held: u32,
    /// Through for this ride.
    pub done: bool,
    /// What it last saw or set: another change (the pause menu's rows) starts its timing over.
    seen: Option<Look>,
    /// F96: after `done`, the watched window's time so far, s, and its missed frames.
    watch: (f32, usize),
    /// F96: watched windows in a row that missed too many frames.
    watch_bad: u32,
    /// F96: through for good: the bottom is reached.
    bottom: bool,
}

/// The frames in `window` that missed the display's refresh at `target` fps (F96).
fn missed(window: &[f32], target: f32) -> usize {
    window.iter().filter(|&&dt| dt >= MISSED_AT / target).count()
}

/// The rate a window held: its frames over its time, without its slowest 5% (a pipeline's first build
/// or a texture's upload is not the device's pace).
fn held_fps(window: &mut [f32]) -> f32 {
    window.sort_by(f32::total_cmp);
    let keep = &window[..window.len() - window.len() / 20];
    keep.len() as f32 / keep.iter().sum::<f32>().max(1e-6)
}

/// The rate the Auto preset aims at on a display of `refresh` Hz: 60, or the display's when lower.
pub fn target(refresh: Option<f32>) -> f32 {
    refresh.filter(|&r| r > 1.0).unwrap_or(60.0).min(60.0)
}

impl Tune {
    /// One frame of a ride, `dt` s apart from the last, at the `target` rate: the cheaper rows to
    /// switch to, if any.
    pub fn frame_time(&mut self, look: Look, dt: f32, target: f32) -> Option<Look> {
        self.played += dt;
        if self.seen.is_some_and(|s| s != look) {
            (self.window, self.held, self.settle) = (Vec::new(), 0, self.played + AUTO_SETTLE);
            (self.watch, self.watch_bad) = ((0.0, 0), 0);
        }
        self.seen = Some(look);
        if self.bottom || self.played < AUTO_SKIP.max(self.settle) {
            return None;
        }
        // A hidden page or a paused app: its gap is not a frame.
        if dt > 0.25 {
            self.window.clear();
            self.watch = (0.0, 0);
            return None;
        }
        if self.done {
            return self.watched(look, dt, target);
        }
        self.window.push(dt);
        self.timed += dt;
        if self.window.iter().sum::<f32>() < AUTO_WINDOW {
            return None;
        }
        let misses = missed(&self.window, target);
        let fps = held_fps(&mut self.window);
        self.window.clear();
        self.done = self.timed >= AUTO_SPAN;
        if fps >= target * 0.93 && misses <= AUTO_MISSES {
            self.held += 1;
            self.done |= self.held >= 2;
            if self.held >= 2 {
                println!("auto graphics: {fps:.0} fps holds at {}", name(look));
            }
            return None;
        }
        let Some(c) = cheaper(look) else {
            println!("auto graphics: {fps:.0} fps of {target:.0}, {misses} frames missed in 2 s, at the cheapest");
            (self.done, self.bottom) = (true, true);
            return None;
        };
        println!("auto graphics: {fps:.0} fps of {target:.0}, {misses} frames missed in 2 s: down to {}", name(c));
        (self.held, self.settle, self.seen) = (0, self.played + AUTO_SETTLE, Some(c));
        Some(c)
    }

    /// F96: one frame of the ride after the timing is through: two 10 s windows in a row that each
    /// miss more than 0.6 frames a second step one notch cheaper.
    fn watched(&mut self, look: Look, dt: f32, target: f32) -> Option<Look> {
        self.watch.0 += dt;
        self.watch.1 += missed(&[dt], target);
        if self.watch.0 < WATCH_WINDOW {
            return None;
        }
        let (secs, misses) = std::mem::take(&mut self.watch);
        if misses as f32 <= WATCH_MISSES * secs {
            self.watch_bad = 0;
            return None;
        }
        self.watch_bad += 1;
        println!("auto graphics: {misses} frames missed in {secs:.0} s at {}", name(look));
        if self.watch_bad < 2 {
            return None;
        }
        self.watch_bad = 0;
        let Some(c) = cheaper(look) else {
            println!("auto graphics: missing frames at the cheapest");
            self.bottom = true;
            return None;
        };
        println!("auto graphics: missing frames: down to {}", name(c));
        (self.settle, self.seen) = (self.played + AUTO_SETTLE, Some(c));
        Some(c)
    }
}

/// The most the GPU-timed scale ladder (P399) climbs back to under the Auto preset with the fixed
/// scale `saved`, where `first` is the Auto preset's first pick on this device ([`pick`]): the higher
/// of the two (B141). A step-down saved by an earlier ride (an iPhone 15 Pro kept `render_scale = 50`
/// and its GPU sat at 5 of 16.7 ms) is no ceiling: the ladder climbs from it to the device's own
/// pick (the Phone preset's 75%, whole on a desktop) while the GPU has room, and steps down from
/// there when it has not. A weaker phone's pick is lower, so it climbs no higher than that.
pub fn ladder_top(saved: RenderScale, first: Look) -> f32 {
    let whole = |s: RenderScale| s.fraction().unwrap_or(1.0);
    whole(saved).max(whole(first.scale))
}

/// A look as a log line says it.
pub fn name(l: Look) -> String {
    format!(
        "{} (draw {}, filtering {}, shadows {}, shadow quality {}, detail {}, scale {}, limit {})",
        Preset::of(l).map_or("Custom", Preset::label),
        l.draw.word(),
        l.filtering.word(),
        l.shadows.word(),
        l.shadow_quality.word(),
        l.detail.word(),
        l.scale.word(),
        l.limit.word()
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The Auto preset's pick per device (P223): a desktop High, a Deck its own, a phone Phone or
    /// below it by its model, screen or memory; the ladder never caps at 30 and goes through Phone and
    /// Low on its way down.
    #[test]
    fn auto_picks_per_device() {
        let phone = Device { touch: true, ..Device::default() };
        assert_eq!(pick(&Device::default()), Preset::High.look());
        assert_eq!(pick(&Device { cores: 16, ram_mb: 32768, ..Device::default() }), Preset::High.look());
        assert_eq!(pick(&Device { steam_deck: true, ..Device::default() }), Preset::Deck.look());
        assert_eq!(pick(&phone), Preset::Phone.look());
        let steps = |d: Device| d.steps();
        assert_eq!(steps(Device { model: Some("iPhone16,1".into()), ..phone.clone() }), 0);
        assert_eq!(steps(Device { model: Some("iPhone14,5".into()), ..phone.clone() }), 1);
        assert_eq!(steps(Device { model: Some("iPhone12,1".into()), ..phone.clone() }), 2);
        assert_eq!(steps(Device { model: Some("iPad8,1".into()), ..phone.clone() }), 2);
        assert_eq!(steps(Device { model: Some("iPad13,4".into()), ..phone.clone() }), 0);
        // Safari on an iPhone 13 (390×844 @3) one down; a 15 Pro's 393×852 stays at Phone.
        assert_eq!(steps(Device { css: [390, 844], dpr: 3.0, ..phone.clone() }), 1);
        assert_eq!(steps(Device { css: [844, 390], dpr: 3.0, ..phone.clone() }), 1);
        assert_eq!(steps(Device { css: [393, 852], dpr: 3.0, ..phone.clone() }), 0);
        // Chromium's memory and cores; a tablet's pixels one more.
        assert_eq!(steps(Device { ram_mb: 8192, cores: 8, ..phone.clone() }), 0);
        assert_eq!(steps(Device { ram_mb: 4096, cores: 8, ..phone.clone() }), 1);
        assert_eq!(steps(Device { ram_mb: 8192, cores: 4, ..phone.clone() }), 2);
        assert_eq!(steps(Device { ram_mb: 2048, cores: 8, ..phone.clone() }), 2);
        assert_eq!(steps(Device { css: [1024, 1366], dpr: 2.0, ..phone.clone() }), 1);
        assert!(ios_tier("Android").is_none() && ios_tier("iPhone").is_none());
        // An iPhone 13's pick is Phone a step down: half scale, its fog and shadow kept.
        let thirteen = pick(&Device { model: Some("iPhone14,5".into()), ..phone.clone() });
        assert_eq!(Some(thirteen), cheaper(Preset::Phone.look()));
        assert_eq!(thirteen.scale, RenderScale::Half);
        // The textures: 512 on a phone, as they come on the desktop and the Deck.
        assert_eq!((texture_cap(&phone), texture_cap(&Device::default()), texture_cap(&Device { steam_deck: true, ..Device::default() })), (512, 0, 0));
        // P301: a phone holds a world to half the desktop's reach; the desktop and the Deck keep theirs.
        assert_eq!(world_reach(&phone).map(|(r, f)| (r.load.0, r.drop.0, f.load.0, f.drop.0)), Some((3000.0, 4500.0, 1500.0, 2200.0)));
        assert_eq!((world_reach(&Device::default()), world_reach(&Device { steam_deck: true, ..Device::default() })), (None, None));
        assert_eq!((world_lean(&phone), world_lean(&Device::default()), world_lean(&Device { steam_deck: true, ..Device::default() })), (true, false, false));

        // The ladder from High to the bottom: every row once, no 30 cap, Medium on the way, and
        // never the original's near fog nor no shadows (2026-10-29): pixels go first.
        let mut l = Preset::High.look();
        let mut rungs = vec![l];
        while let Some(c) = cheaper(l) {
            assert!(!matches!(c.limit, FrameLimit::Fps(n) if n < 60), "{c:?}");
            assert_ne!(c.shadows, Shadows::Off, "{c:?}");
            assert_ne!(c.draw, Graphics::Original, "{c:?}");
            l = c;
            rungs.push(l);
        }
        assert!(rungs.len() <= 16, "{}", rungs.len());
        assert!(rungs.contains(&Preset::Medium.look()));
        assert_eq!(
            l,
            Look {
                draw: Graphics::Far,
                filtering: Filtering::Off,
                shadows: Shadows::On,
                shadow_quality: ShadowQuality::Original,
                detail: Detail::Reduced,
                scale: RenderScale::Forty,
                limit: FrameLimit::Off
            }
        );
        // The shadows step down All to On first, then High to Low to the original's, each once
        // (user 2026-10-30), and never to Off.
        let shadows: Vec<_> = rungs.iter().map(|r| (r.shadows, r.shadow_quality)).collect();
        let mut kept = shadows.clone();
        kept.dedup();
        assert_eq!(
            kept,
            [
                (Shadows::All, ShadowQuality::High),
                (Shadows::On, ShadowQuality::High),
                (Shadows::On, ShadowQuality::Low),
                (Shadows::On, ShadowQuality::Original)
            ]
        );
        assert_eq!(shadows[1], (Shadows::On, ShadowQuality::High));
        // The bottom's last rungs: 2x, the original's shadow, then 40%, then no filtering.
        let n = rungs.len();
        assert_eq!(
            rungs[n - 5..].iter().map(|r| (r.filtering, r.shadow_quality, r.scale)).collect::<Vec<_>>(),
            [
                (Filtering::X4, ShadowQuality::Low, RenderScale::Half),
                (Filtering::X2, ShadowQuality::Low, RenderScale::Half),
                (Filtering::X2, ShadowQuality::Original, RenderScale::Half),
                (Filtering::X2, ShadowQuality::Original, RenderScale::Forty),
                (Filtering::Off, ShadowQuality::Original, RenderScale::Forty)
            ]
        );
        // A look whose shadows are off by hand stays off.
        let off = Look { shadows: Shadows::Off, ..Preset::High.look() };
        let mut l = off;
        while let Some(c) = cheaper(l) {
            assert_eq!(c.shadows, Shadows::Off, "{c:?}");
            l = c;
        }
        // Every preset keeps Far fog or further and a shadow.
        for p in Preset::ALL {
            assert!(p.look().draw != Graphics::Original && p.look().shadows != Shadows::Off, "{p:?}");
        }
        // From Phone through Low's look (at Phone's 60 limit).
        let mut l = Preset::Phone.look();
        let mut lows = 0;
        while let Some(c) = cheaper(l) {
            assert!(c.shadows == Shadows::On && c.shadow_quality != ShadowQuality::High && c.draw == Graphics::Far, "{c:?}");
            l = c;
            lows +=usize::from(Look { limit: FrameLimit::Off, ..l } == Preset::Low.look());
        }
        assert_eq!(lows, 1);
        assert_eq!(cheaper(Look { limit: FrameLimit::Fps(30), ..Preset::Low.look() }).unwrap().limit, FrameLimit::Fps(60));
        // Each preset is told apart, so the row can name it.
        for p in Preset::ALL {
            assert_eq!(Preset::of(p.look()), Some(p));
        }
        // High keeps a far fog (P268, user 2026-11-03), Whole Map is no preset's, and Medium is
        // High but for its shadows.
        assert_eq!(Preset::High.look().draw, Graphics::Farther);
        assert!(Preset::ALL.iter().all(|p| p.look().draw != Graphics::Full));
        assert_eq!(Preset::Medium.look(), Look { shadows: Shadows::On, ..Preset::High.look() });
        // High's old rows read as High's now; any other look is left be.
        assert_eq!(Preset::of(Preset::old_high()), None);
        assert_eq!(Preset::old_high().renewed(), Preset::High.look());
        let whole = Look { draw: Graphics::Full, ..Preset::Low.look() };
        assert_eq!(whole.renewed(), whole);
    }

    /// The Preset row: a preset sets every row and turns Auto off, a row changed by hand is Custom,
    /// Auto picks again.
    #[test]
    fn the_preset_row() {
        let mut s = Settings::default();
        assert!(s.video_auto);
        assert_eq!(row_at(&s), 0);
        set_row(&mut s, 5);
        assert_eq!((Look::of(&s), s.video_auto, row_at(&s)), (Preset::Phone.look(), false, 5));
        s.shadow_quality = ShadowQuality::High;
        assert_eq!(row_at(&s), row_labels().len() - 1);
        set_row(&mut s, 0);
        assert!(s.video_auto);
        assert_eq!(Look::of(&s), pick(&Device::here()));
    }

    /// The timing waits out the ride's first seconds, steps down after a slow window, waits for the
    /// step to take, and is through after two windows that hold (a hitch or a hidden page's gap does
    /// not count).
    #[test]
    fn auto_timing() {
        let run = |t: &mut Tune, l: &mut Look, dt: f32, secs: f32| {
            let mut steps = 0;
            for _ in 0..(secs / dt).round() as u32 {
                if let Some(c) = t.frame_time(*l, dt, 60.0) {
                    *l = c;
                    steps += 1;
                }
            }
            steps
        };
        // 30 fps: a step a window plus the wait after it, then through within the 16 s.
        let (mut t, mut l) = (Tune::default(), Preset::Phone.look());
        assert_eq!(run(&mut t, &mut l, 1.0 / 30.0, AUTO_SKIP - 0.1), 0);
        assert_eq!(run(&mut t, &mut l, 1.0 / 30.0, 2.2), 1);
        assert_eq!(Some(l), cheaper(Preset::Phone.look()));
        assert!(run(&mut t, &mut l, 1.0 / 30.0, 30.0) >= 3);
        assert!(t.done);
        // 60 fps with a hitch: no step, through after two windows.
        let (mut t, mut l) = (Tune::default(), Preset::Phone.look());
        let mut steps = run(&mut t, &mut l, 1.0 / 60.0, 4.0);
        assert!(t.frame_time(l, 0.2, 60.0).is_none() && t.frame_time(l, 5.0, 60.0).is_none());
        steps += run(&mut t, &mut l, 1.0 / 60.0, 3.0);
        assert!(!t.done);
        steps += run(&mut t, &mut l, 1.0 / 60.0, 2.0);
        assert_eq!((steps, t.done, l), (0, true, Preset::Phone.look()));
        // A 30 Hz display (Low Power Mode) holds at 30.
        let mut t = Tune::default();
        assert!((0..300).all(|_| t.frame_time(Preset::Phone.look(), 1.0 / 30.0, target(Some(30.0))).is_none()) && t.done);
        assert_eq!((target(None), target(Some(144.0)), target(Some(30.0))), (60.0, 60.0, 30.0));
        // The window's slowest 5% left out.
        let mut w = vec![1.0 / 60.0; 95];
        w.extend([0.2; 5]);
        assert!((held_fps(&mut w) - 60.0).abs() < 0.01);
    }

    /// F96: missed frames step Auto down where the 93% rule saw none (an iPhone 15 Pro at 57-59 fps in
    /// world_mxu_free), in its first 16 s and after them; a hitch now and then does not.
    #[test]
    fn auto_steps_down_on_missed_frames() {
        // `secs` of 60 Hz frames, every `every`th of them a refresh late; the steps taken.
        let run = |t: &mut Tune, l: &mut Look, every: usize, secs: f32| {
            let mut steps = 0;
            for i in 0..(secs * 60.0).round() as usize {
                let dt = if every > 0 && i % every == every - 1 { 2.0 / 60.0 } else { 1.0 / 60.0 };
                if let Some(c) = t.frame_time(*l, dt, 60.0) {
                    *l = c;
                    steps += 1;
                }
            }
            steps
        };
        // Two missed a second (58 fps): the 93% rule alone holds it, the misses step it down.
        let (mut t, mut l) = (Tune::default(), Preset::Phone.look());
        assert_eq!(run(&mut t, &mut l, 30, AUTO_SKIP + AUTO_WINDOW + 0.1), 1);
        assert_eq!(Some(l), cheaper(Preset::Phone.look()));
        // One missed in 2 s holds.
        let (mut t, mut l) = (Tune::default(), Preset::Phone.look());
        assert_eq!(run(&mut t, &mut l, 120, 10.0), 0);
        assert!(t.done);
        // After the timing, the world grows heavy: two 10 s windows of misses step one down, then
        // the step's wait, and a cheaper look that holds stays.
        let (mut t, mut l) = (Tune::default(), Preset::Phone.look());
        assert_eq!(run(&mut t, &mut l, 0, 8.0), 0);
        assert!(t.done);
        assert_eq!(run(&mut t, &mut l, 0, 30.0), 0);
        assert_eq!(run(&mut t, &mut l, 40, 10.5), 0);
        assert_eq!(run(&mut t, &mut l, 40, 10.0), 1);
        assert_eq!(Some(l), cheaper(Preset::Phone.look()));
        assert_eq!(run(&mut t, &mut l, 0, 60.0), 0);
        // A hitch now and then (a world's tile coming in) is not missing frames; nor is one bad window.
        let (mut t, mut l) = (Tune::default(), Preset::Phone.look());
        assert_eq!(run(&mut t, &mut l, 300, 120.0), 0);
        assert_eq!(run(&mut t, &mut l, 40, 10.0) + run(&mut t, &mut l, 0, 10.0) + run(&mut t, &mut l, 40, 10.0), 0);
        // At the bottom it stops.
        let mut t = Tune { done: true, ..Tune::default() };
        let mut l = Preset::Phone.look();
        while let Some(c) = cheaper(l) {
            l = c;
        }
        assert_eq!(run(&mut t, &mut l, 10, 60.0), 0);
        assert!(t.bottom);
    }

    /// B141: under the Auto preset a saved stepped-down scale (50%) is no ceiling for the GPU-timed
    /// ladder: on an iPhone 15 Pro with the GPU at 5 of 16.7 ms it climbs back to the Phone preset's
    /// 75%, and no higher; a weaker phone's lower pick, or a higher saved scale, is its top.
    #[test]
    fn a_saved_step_down_climbs_back_to_the_devices_pick() {
        let iphone15 = Device { touch: true, model: Some("iPhone16,1".into()), ..Device::default() };
        let first = pick(&iphone15);
        assert_eq!(ladder_top(RenderScale::Half, first), 0.75);
        assert_eq!(ladder_top(RenderScale::Forty, first), 0.75);
        assert_eq!(ladder_top(RenderScale::Full, first), 1.0);
        assert_eq!(ladder_top(RenderScale::Half, pick(&Device::default())), 1.0);
        let iphone11 = Device { touch: true, model: Some("iPhone12,1".into()), ..Device::default() };
        assert_eq!(pick(&iphone11).scale, RenderScale::Half);
        assert_eq!(ladder_top(RenderScale::Forty, pick(&iphone11)), 0.5);
        // The phone's ride: the ladder under that top, the GPU at 5 ms a frame at 50%, climbs to 75%
        // and holds there.
        let mut ladder = game_render::gpu::AutoScale::new(std::time::Duration::from_secs_f32(0.8 / 60.0));
        ladder.stop();
        ladder.under(RenderScale::Half.fraction().unwrap());
        ladder.under(ladder_top(RenderScale::Half, first));
        let mut scale = ladder.scale;
        let mut seen = vec![];
        for _ in 0..600 {
            // The GPU's cost goes with the pixels: 5 ms at half scale.
            let ms = 5.0 * (scale / 0.5f32).powi(2);
            scale = ladder.gpu(std::time::Duration::from_secs_f32(ms / 1000.0), scale);
            seen.push(scale);
        }
        assert_eq!(scale, 0.75, "{seen:?}");
    }

    /// B78: the Phone preset (and Low, sharing its Reduced detail) keeps the disc maps' splat per
    /// pixel everywhere, as High does: F97's pages alone left the phone's ground blurry.
    #[test]
    fn the_phone_preset_keeps_the_maps_ground_sharp() {
        assert_eq!(Preset::Phone.look().detail.sharp_reach(), None);
        assert_eq!(Preset::Low.look().detail.sharp_reach(), None);
        assert_eq!(Preset::High.look().detail.sharp_reach(), None);
        assert_eq!(Preset::Deck.look().detail.sharp_reach(), None);
    }
}

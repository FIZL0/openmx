//! The on-screen pad of the iPhone app (P200): P197's `web/touch.js`, the browser's, in the shell
//! itself — the same layout, the same fingers, the same standard-mapping pad — for a window that
//! hands over its touches rather than a page that has a DOM to put buttons in.
//!
//!   the stick       axes 0/1    steer and lean (and the menus' cursor)
//!   GAS / BRAKE     R2 / L2     the throttle and the brake, full travel while held
//!   ✕ ○ □ △         0 1 2 3     OK and back in the menus; ○ △ tricks in a ride
//!   CLUTCH / MODIFIER  L1 / R1  the clutch, the third trick button
//!   CAMERA / PAUSE  Select / Start
//!   the small d-pad 12–15       the session markers: ◀ ▶ pick one, ▼ held puts it down, ▲ held rides back (P398);
//!                               top left, over the stick (P402), in a car as on the bike
//!
//! The pad is read as one more controller ([`crate::ios`] lists it while it is shown), so the shell
//! takes it through the same pad layer and bindings as a real one. A finger keeps the control it
//! landed on until it lifts, wherever it slides; a button stays down until a read has seen it, so a
//! tap shorter than a frame still counts once. A short tap on the stick's area that hardly moves is
//! a tap on the game — the menus' click — and so is a touch that lands on no control, or any touch
//! while the pad is hidden.
//!
//! Sizes are touch.js's in its `u`: `min(7vw, 12.5vh)`, in window pixels here, laid out from the
//! safe area's edges — the ones the HUD keeps (P240, [`crate::aspect::kept_insets`]): the island's
//! side, not the home indicator's foot.
#![cfg_attr(not(target_os = "ios"), allow(dead_code))]

use crate::menu::ink as menu_art;
use menu_art::Weight;
use game_render::gpu::Sprite;

/// A finger's part of a touch, as winit names them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Down,
    Move,
    Up,
    Cancel,
}

/// One touch event: which finger, what it did, and where, in window pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Touch {
    pub id: u64,
    pub phase: Phase,
    pub at: (f32, f32),
}

/// The standard mapping's button numbers of the pad's fourteen buttons.
const CROSS: usize = 0;
const CIRCLE: usize = 1;
const SQUARE: usize = 2;
const TRIANGLE: usize = 3;
const L1: usize = 4;
const R1: usize = 5;
const L2: usize = 6;
const R2: usize = 7;
const SELECT: usize = 8;
const START: usize = 9;
const UP: usize = 12;
const DOWN: usize = 13;
const LEFT: usize = 14;
const RIGHT: usize = 15;
/// The standard mapping's numbers up to the d-pad's last (10 and 11, the sticks' clicks, unused).
const BUTTONS: usize = 16;
/// How many buttons [`LAYOUT`] places.
const PLACED: usize = 14;

/// What a button looks like: a pedal (a rounded box), a face (a circle with its symbol), a small
/// pill along the top.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Look {
    Pedal(&'static str),
    Face,
    Small(&'static str),
    /// A d-pad cell: a square with an arrow.
    Arrow,
}

/// Where a button sits, in `u`: its right and bottom edges `x`, `y` in from the safe area's
/// bottom-right corner, its left and bottom edges in from the bottom-left corner, along the top
/// from the middle, or `x` in from the left under the HUD's score bar (12% of the height down).
#[derive(Clone, Copy, Debug)]
enum Place {
    Right { x: f32, y: f32 },
    Left { x: f32, y: f32 },
    TopMiddle(f32),
    UnderScore(f32),
}

/// The buttons: which, where, how big (`u`), what they look like. touch.js's `layout`, the
/// d-pad too (F89). A touch hits the first one whose box (with
/// its slop) holds it.
const LAYOUT: [(usize, Place, [f32; 2], Look); PLACED] = [
    (R2, Place::Right { x: 0.35, y: 0.35 }, [1.9, 2.5], Look::Pedal("GAS")),
    (L2, Place::Right { x: 2.5, y: 0.35 }, [1.6, 1.7], Look::Pedal("BRAKE")),
    (CROSS, Place::Right { x: 1.6, y: 3.1 }, [1.15, 1.15], Look::Face),
    (CIRCLE, Place::Right { x: 0.35, y: 4.2 }, [1.15, 1.15], Look::Face),
    (SQUARE, Place::Right { x: 2.85, y: 4.2 }, [1.15, 1.15], Look::Face),
    (TRIANGLE, Place::Right { x: 1.6, y: 5.3 }, [1.15, 1.15], Look::Face),
    (R1, Place::Right { x: 4.35, y: 0.35 }, [2.1, 1.2], Look::Pedal("MODIFIER")),
    (L1, Place::UnderScore(0.4), [1.6, 0.7], Look::Small("CLUTCH")),
    (SELECT, Place::TopMiddle(-2.6), [1.6, 0.7], Look::Small("CAMERA")),
    (START, Place::TopMiddle(-0.8), [1.6, 0.7], Look::Small("PAUSE")),
    // P398: a small d-pad for the session markers (Left/Right pick one, Up/Down held place it and
    // ride back to it), which live on the d-pad alone; top left over the stick since P402 (it stood
    // over MODIFIER, over the rider). Left and Right come first, so a thumb on a corner between
    // cells picks rather than places or rides back.
    (LEFT, Place::Left { x: DPAD_X, y: DPAD_Y + CELL }, [CELL, CELL], Look::Arrow),
    (RIGHT, Place::Left { x: DPAD_X + 2.0 * CELL, y: DPAD_Y + CELL }, [CELL, CELL], Look::Arrow),
    (UP, Place::Left { x: DPAD_X + CELL, y: DPAD_Y + 2.0 * CELL }, [CELL, CELL], Look::Arrow),
    (DOWN, Place::Left { x: DPAD_X + CELL, y: DPAD_Y }, [CELL, CELL], Look::Arrow),
];

/// The d-pad, in `u` (P402): its left edge in from the safe area's, centred over the stick's rest
/// ([`REST`]); its foot up from the bottom, over the stick's resting base ([`REST`] + [`BASE`]) and
/// a fifth of `u` more; a cell's side.
const DPAD_X: f32 = REST - 1.5 * CELL;
const DPAD_Y: f32 = REST + BASE + 0.2;
const CELL: f32 = 0.72;

/// How far past a button's edge a touch still hits it, in `u`.
const SLOP: f32 = 0.15;
/// The stick's base radius and its knob's, in `u`; where it waits, `u` in from the bottom-left.
const BASE: f32 = 1.3;
const KNOB: f32 = 0.6;
const REST: f32 = 1.8;
/// The stick's area: the left 42% of the window, its bottom 78%.
const ZONE: [f32; 2] = [0.42, 0.78];
/// A tap on the stick: down for less than this (seconds), and never more than this share of the
/// base's radius from where it landed.
const TAP_TIME: f32 = 0.35;
const TAP_FAR: f32 = 0.25;

/// What a finger is holding.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Held {
    Button(usize),
    Stick,
}

/// The stick while a finger is on it: where it landed and when, the farthest it went (in base
/// radii), and the finger.
#[derive(Clone, Copy, Debug)]
struct Stick {
    id: u64,
    at: (f32, f32),
    when: f32,
    far: f32,
    knob: (f32, f32),
    /// Whether reaching the base's edge ticks (F108a): not again until it comes back inside
    /// [`REARM`].
    armed: bool,
}

/// The phone's haptic tick a control asks for (F108a, as opentennis's touch pad): a light one for a
/// press, a smaller one for the stick reaching full deflection.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tick {
    Press,
    Edge,
}

/// The Vibration setting (P183) as the shell has it now, `--no-vibration` too: the front end and a
/// ride keep it, and the phone apps hand it to [`TouchPad::take_tick`].
pub static VIBRATION: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

/// The share of the base's radius the stick comes back inside before its edge ticks again.
const REARM: f32 = 0.9;

/// The pad: its layout for the window, its fingers and what the game is told.
#[derive(Debug, Default)]
pub struct TouchPad {
    /// The window's size and safe insets (left, top, right, bottom), in pixels.
    size: (f32, f32),
    safe: [f32; 4],
    /// Whether it is on screen: no real controller and no keyboard last.
    pub shown: bool,
    fingers: Vec<(u64, Held)>,
    /// Each button's fingers, whether it is down for the game, and whether a read has seen it down.
    holding: [Vec<u64>; BUTTONS],
    pressed: [bool; BUTTONS],
    seen: [bool; BUTTONS],
    stick: Option<Stick>,
    axes: [f32; 2],
    /// The finger whose tap the menus took as a click, while it stays down, and its presses and
    /// moves since the last [`TouchPad::take_drags`]: a drag, which turns the Tricks page's camera
    /// (P319).
    dragging: Option<u64>,
    drags: Vec<crate::window::MouseEvent>,
    /// The tick asked since the last [`TouchPad::take_tick`]: a press outranks the stick's edge.
    tick: Option<Tick>,
}

impl TouchPad {
    /// Lay it out for a window of `size` pixels with `safe` insets (left, top, right, bottom).
    pub fn layout(&mut self, size: (f32, f32), safe: [f32; 4]) {
        self.size = size;
        self.safe = safe;
    }

    /// touch.js's `u`.
    fn u(&self) -> f32 {
        (0.07 * self.size.0).min(0.125 * self.size.1)
    }

    /// A button's box (left, top, width, height) in window pixels.
    fn rect(&self, place: Place, size: [f32; 2]) -> [f32; 4] {
        let u = self.u();
        let (w, h) = (size[0] * u, size[1] * u);
        let [l, t, r, b] = self.safe;
        let top = t + 0.3 * u;
        let (x, y) = match place {
            Place::Right { x, y } => (self.size.0 - r - x * u - w, self.size.1 - b - y * u - h),
            Place::Left { x, y } => (l + x * u, self.size.1 - b - y * u - h),
            Place::TopMiddle(x) => (self.size.0 / 2.0 + x * u, top),
            Place::UnderScore(x) => (l + x * u, t + 0.12 * self.size.1),
        };
        [x, y, w, h]
    }

    fn button_at(&self, (x, y): (f32, f32)) -> Option<usize> {
        let slop = SLOP * self.u();
        LAYOUT.iter().find_map(|&(b, place, size, _)| {
            let [l, t, w, h] = self.rect(place, size);
            (x >= l - slop && x <= l + w + slop && y >= t - slop && y <= t + h + slop).then_some(b)
        })
    }

    fn in_zone(&self, (x, y): (f32, f32)) -> bool {
        x <= self.size.0 * ZONE[0] && y >= self.size.1 * (1.0 - ZONE[1])
    }

    /// Where the stick waits.
    fn rest(&self) -> (f32, f32) {
        let u = self.u();
        (self.safe[0] + REST * u, self.size.1 - self.safe[3] - REST * u)
    }

    /// One touch, `now` seconds into the run; the menus' clicks it makes go into `clicks`.
    pub fn touch(&mut self, t: Touch, now: f32, clicks: &mut Vec<(i32, i32)>) {
        let click = |clicks: &mut Vec<(i32, i32)>, (x, y): (f32, f32)| clicks.push((x.floor() as i32, y.floor() as i32));
        let at = (t.at.0.floor() as i32, t.at.1.floor() as i32);
        if self.dragging == Some(t.id) && t.phase != Phase::Down {
            use crate::window::Mouse;
            self.drags.push((if t.phase == Phase::Move { Mouse::Move } else { Mouse::Up }, at.0, at.1));
            if t.phase != Phase::Move {
                self.dragging = None;
            }
            return;
        }
        let drag = |pad: &mut TouchPad| {
            pad.dragging = Some(t.id);
            pad.drags.push((crate::window::Mouse::Down, at.0, at.1));
        };
        match t.phase {
            Phase::Down if !self.shown => {
                click(clicks, t.at);
                drag(self);
            }
            Phase::Down => {
                if self.fingers.iter().any(|(id, _)| *id == t.id) {
                    return;
                }
                if let Some(b) = self.button_at(t.at) {
                    // a second finger on a held button is no new press
                    if self.holding[b].is_empty() {
                        self.tick = Some(Tick::Press);
                    }
                    self.fingers.push((t.id, Held::Button(b)));
                    self.holding[b].push(t.id);
                    self.pressed[b] = true;
                } else if self.in_zone(t.at) && self.stick.is_none() {
                    self.fingers.push((t.id, Held::Stick));
                    self.stick = Some(Stick { id: t.id, at: t.at, when: now, far: 0.0, knob: t.at, armed: true });
                } else {
                    click(clicks, t.at);
                    drag(self);
                }
            }
            Phase::Move => {
                let radius = BASE * self.u();
                if let Some(s) = self.stick.as_mut().filter(|s| s.id == t.id) {
                    let (mut dx, mut dy) = (t.at.0 - s.at.0, t.at.1 - s.at.1);
                    let d = dx.hypot(dy);
                    s.far = s.far.max(d / radius.max(1.0));
                    if d >= radius && s.armed {
                        s.armed = false;
                        self.tick = self.tick.or(Some(Tick::Edge));
                    } else if d < REARM * radius {
                        s.armed = true;
                    }
                    if d > radius {
                        (dx, dy) = (dx * radius / d, dy * radius / d);
                    }
                    s.knob = (s.at.0 + dx, s.at.1 + dy);
                    self.axes = [dx / radius.max(1.0), dy / radius.max(1.0)];
                }
            }
            Phase::Up | Phase::Cancel => {
                let Some(i) = self.fingers.iter().position(|(id, _)| *id == t.id) else { return };
                match self.fingers.remove(i).1 {
                    Held::Button(b) => {
                        self.holding[b].retain(|id| *id != t.id);
                        self.settle(b);
                    }
                    Held::Stick => {
                        let s = self.stick.take().expect("a stick finger has a stick");
                        self.axes = [0.0; 2];
                        if t.phase == Phase::Up && s.far < TAP_FAR && now - s.when < TAP_TIME {
                            click(clicks, s.at);
                        }
                    }
                }
            }
        }
    }

    /// Let a button up once no finger holds it and a read has seen it down.
    fn settle(&mut self, b: usize) {
        if self.holding[b].is_empty() && self.pressed[b] && self.seen[b] {
            self.pressed[b] = false;
            self.seen[b] = false;
        }
    }

    /// The drag's presses and moves since the last call, in window pixels (P319).
    pub fn take_drags(&mut self) -> Vec<crate::window::MouseEvent> {
        std::mem::take(&mut self.drags)
    }

    /// The haptic tick asked since the last call, once (F108a): none while `vibration`, the
    /// Vibration setting (P183), is off.
    pub fn take_tick(&mut self, vibration: bool) -> Option<Tick> {
        self.tick.take().filter(|_| vibration)
    }

    /// Every finger off, everything up: the pad hidden, or the app sent away.
    pub fn reset(&mut self) {
        *self = TouchPad { size: self.size, safe: self.safe, shown: self.shown, ..TouchPad::default() };
    }

    /// The pad as the Gamepad API's standard mapping has it now — seventeen buttons (0 or 1) and
    /// the two sticks' four axes — for the pad layer's read. The buttons it hands over down count
    /// as seen, so a tap is let up on the next read.
    pub fn read(&mut self) -> ([f32; 17], [f32; 4]) {
        for b in 0..BUTTONS {
            self.settle(b);
        }
        let mut buttons = [0.0; 17];
        for b in 0..BUTTONS {
            if self.pressed[b] {
                self.seen[b] = true;
                buttons[b] = 1.0;
            }
        }
        (buttons, [self.axes[0], self.axes[1], 0.0, 0.0])
    }

    /// The pad drawn as sprites over the window (scale 1, window pixels), its type out of
    /// [`menu_art::ink`](crate::menu::ink::ink)'s atlas as picture `image`. Nothing while hidden.
    pub fn sprites(&self, image: usize) -> Vec<Sprite> {
        let mut out = Vec::new();
        if !self.shown || self.size.0 < 1.0 {
            return out;
        }
        let u = self.u();
        let white = |a: u8| [255, 255, 255, a];
        let line = (u * 0.03).max(2.0);
        // The stick: its base where the thumb landed (or waiting, half as strong), the knob.
        let (centre, knob, dim) = match &self.stick {
            Some(s) => (s.at, s.knob, 1.0),
            None => (self.rest(), self.rest(), 0.5),
        };
        let a = |v: f32| (v * dim) as u8;
        menu_art::disc(&mut out, centre.0, centre.1, BASE * u, white(a(17.0)));
        let base = [centre.0 - BASE * u, centre.1 - BASE * u, 2.0 * BASE * u, 2.0 * BASE * u];
        menu_art::ring(&mut out, base, BASE * u, line, white(a(68.0)));
        menu_art::disc(&mut out, knob.0, knob.1, KNOB * u, white(a(85.0)));
        for &(b, place, size, look) in &LAYOUT {
            let r = self.rect(place, size);
            let radius = match look {
                Look::Pedal(_) => 0.35 * u,
                Look::Face => r[2] / 2.0,
                Look::Small(_) => 0.3 * u,
                Look::Arrow => 0.15 * u,
            };
            let fill = if self.pressed[b] || !self.holding[b].is_empty() { white(102) } else { [0, 0, 0, 85] };
            // The small ones are a little see-through.
            let fade = |c: [u8; 4]| match look {
                Look::Small(_) => [c[0], c[1], c[2], (c[3] as f32 * 0.75) as u8],
                _ => c,
            };
            menu_art::round(&mut out, r, radius, fade(fill), fade(fill));
            menu_art::ring(&mut out, r, radius, line, fade(white(85)));
            let (cx, cy) = (r[0] + r[2] / 2.0, r[1] + r[3] / 2.0);
            let ink = fade(white(255));
            match look {
                Look::Pedal(word) | Look::Small(word) => {
                    let size = 0.3 * u * 1.2;
                    let ink_type = menu_art::ink();
                    let w = ink_type.measure(Weight::Heavy, word, size);
                    let baseline = cy + size * (ink_type.ascent - ink_type.descent.abs()) / 2.0;
                    ink_type.text(&mut out, image, Weight::Heavy, word, cx - w / 2.0, baseline, size, 0.0, ink);
                }
                Look::Face => symbol(&mut out, b, (cx, cy), 0.22 * u, line * 1.2, ink),
                Look::Arrow => arrow(&mut out, b, (cx, cy), 0.17 * u, line * 1.2, ink),
            }
        }
        out
    }
}

/// A face button's symbol, drawn: ✕, ○, □ or △, `r` from its middle.
fn symbol(out: &mut Vec<Sprite>, b: usize, (cx, cy): (f32, f32), r: f32, line: f32, colour: [u8; 4]) {
    let half = line / 2.0;
    match b {
        CROSS => {
            menu_art::bar(out, [cx - r, cy - r], [cx + r, cy + r], half, half, colour);
            menu_art::bar(out, [cx - r, cy + r], [cx + r, cy - r], half, half, colour);
        }
        CIRCLE => menu_art::ring(out, [cx - r, cy - r, 2.0 * r, 2.0 * r], r, line, colour),
        SQUARE => menu_art::ring(out, [cx - r * 0.9, cy - r * 0.9, 1.8 * r, 1.8 * r], line, line, colour),
        _ => {
            let top = [cx, cy - r];
            let left = [cx - r * 1.05, cy + r * 0.75];
            let right = [cx + r * 1.05, cy + r * 0.75];
            for (a, z) in [(top, left), (left, right), (right, top)] {
                menu_art::bar(out, a, z, half, half, colour);
            }
        }
    }
}

/// A d-pad cell's arrow: a chevron pointing its way, `r` from its middle.
fn arrow(out: &mut Vec<Sprite>, b: usize, (cx, cy): (f32, f32), r: f32, line: f32, colour: [u8; 4]) {
    let (dx, dy) = match b {
        UP => (0.0, -1.0),
        DOWN => (0.0, 1.0),
        LEFT => (-1.0, 0.0),
        _ => (1.0, 0.0),
    };
    // The tip, and the two back corners either side of the way it points.
    let tip = [cx + dx * r, cy + dy * r];
    let back = |side: f32| [cx - dx * r * 0.6 + dy * side * r, cy - dy * r * 0.6 - dx * side * r];
    let half = line / 2.0;
    menu_art::bar(out, back(1.0), tip, half, half, colour);
    menu_art::bar(out, back(-1.0), tip, half, half, colour);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An iPhone 15 Pro held landscape: 2556×1179 pixels, the Dynamic Island's 177 px either side and
    /// the home indicator's 63 under.
    fn phone() -> TouchPad {
        let mut p = TouchPad::default();
        p.layout((2556.0, 1179.0), [177.0, 0.0, 177.0, 63.0]);
        p.shown = true;
        p
    }

    fn centre(p: &TouchPad, button: usize) -> (f32, f32) {
        let &(_, place, size, _) = LAYOUT.iter().find(|l| l.0 == button).unwrap();
        let r = p.rect(place, size);
        (r[0] + r[2] / 2.0, r[1] + r[3] / 2.0)
    }

    fn down(id: u64, at: (f32, f32)) -> Touch {
        Touch { id, phase: Phase::Down, at }
    }

    fn up(id: u64, at: (f32, f32)) -> Touch {
        Touch { id, phase: Phase::Up, at }
    }

    /// P240: laid out from the insets the HUD keeps, the pad comes down over the home bar by its
    /// inset and stays clear of the island's sides.
    #[test]
    fn the_pad_sits_over_the_home_bar() {
        let mut p = TouchPad::default();
        p.layout((2556.0, 1179.0), crate::aspect::kept_insets([177, 0, 177, 63], false).map(|v| v as f32));
        let q = phone();
        let mut down = 0;
        for &(b, place, size, _) in &LAYOUT {
            let ([x, y, w, h], [_, was, ..]) = (p.rect(place, size), q.rect(place, size));
            assert!(x >= 177.0 && x + w <= 2556.0 - 177.0 && y + h <= 1179.0, "button {b} clear of the island");
            // those placed from the foot come down; the shoulders, from the top, stay
            assert!(y == was || y == was + 63.0, "button {b} at {y}, was {was}");
            down += (y == was + 63.0) as usize;
        }
        assert!(down * 2 > LAYOUT.len(), "only {down} of the buttons came down");
    }

    #[test]
    fn every_button_is_hit_at_its_middle_and_inside_the_window() {
        let p = phone();
        for &(b, place, size, _) in &LAYOUT {
            assert_eq!(p.button_at(centre(&p, b)), Some(b), "button {b}");
            let [x, y, w, h] = p.rect(place, size);
            assert!(x >= 177.0 && x + w <= 2556.0 - 177.0 && y >= 0.0 && y + h <= 1179.0 - 63.0, "button {b} in the safe area");
        }
        // No two buttons overlap where a finger lands.
        for &(a, ..) in &LAYOUT {
            for &(b, ..) in &LAYOUT {
                if a != b {
                    assert_ne!(p.button_at(centre(&p, a)), Some(b));
                }
            }
        }
    }

    #[test]
    fn the_modifier_sits_left_of_the_brake() {
        let p = phone();
        let at = |b: usize| {
            let &(_, place, size, _) = LAYOUT.iter().find(|l| l.0 == b).unwrap();
            p.rect(place, size)
        };
        let (modifier, brake) = (at(R1), at(L2));
        assert!(modifier[0] + modifier[2] < brake[0], "left of it, a gap between");
        assert_eq!(modifier[1] + modifier[3], brake[1] + brake[3], "along its foot");
    }

    #[test]
    fn a_tap_shorter_than_a_frame_is_read_once() {
        let mut p = phone();
        let mut clicks = Vec::new();
        let at = centre(&p, R2);
        p.touch(down(1, at), 0.0, &mut clicks);
        p.touch(up(1, at), 0.01, &mut clicks);
        assert_eq!(p.read().0[R2], 1.0);
        assert_eq!(p.read().0[R2], 0.0);
        assert!(clicks.is_empty());
    }

    #[test]
    fn a_second_finger_neither_presses_again_nor_lets_go() {
        let mut p = phone();
        let mut clicks = Vec::new();
        let at = centre(&p, CROSS);
        p.touch(down(1, at), 0.0, &mut clicks);
        p.touch(down(2, at), 0.1, &mut clicks);
        assert_eq!(p.read().0[CROSS], 1.0);
        p.touch(up(2, at), 0.2, &mut clicks);
        assert_eq!(p.read().0[CROSS], 1.0);
        p.touch(up(1, at), 0.3, &mut clicks);
        assert_eq!(p.read().0[CROSS], 0.0);
    }

    #[test]
    fn a_finger_keeps_its_button_wherever_it_slides() {
        let mut p = phone();
        let mut clicks = Vec::new();
        p.touch(down(1, centre(&p, L2)), 0.0, &mut clicks);
        p.touch(Touch { id: 1, phase: Phase::Move, at: centre(&p, R2) }, 0.1, &mut clicks);
        let (b, _) = p.read();
        assert_eq!((b[L2], b[R2]), (1.0, 0.0));
    }

    #[test]
    fn the_stick_tilts_to_full_at_its_base_radius() {
        let mut p = phone();
        let mut clicks = Vec::new();
        let at = (500.0, 900.0);
        let r = BASE * p.u();
        p.touch(down(7, at), 0.0, &mut clicks);
        p.touch(Touch { id: 7, phase: Phase::Move, at: (at.0 + r / 2.0, at.1) }, 0.1, &mut clicks);
        assert!((p.read().1[0] - 0.5).abs() < 1e-5);
        p.touch(Touch { id: 7, phase: Phase::Move, at: (at.0, at.1 - 3.0 * r) }, 0.2, &mut clicks);
        let axes = p.read().1;
        assert!(axes[0].abs() < 1e-5 && (axes[1] + 1.0).abs() < 1e-5);
        p.touch(up(7, at), 0.5, &mut clicks);
        assert_eq!(p.read().1, [0.0; 4]);
        // It moved: no click.
        assert!(clicks.is_empty());
    }

    #[test]
    fn taps_click_the_menus() {
        let mut p = phone();
        let mut clicks = Vec::new();
        // A short tap on the stick's area that hardly moved.
        p.touch(down(1, (400.0, 800.0)), 0.0, &mut clicks);
        p.touch(up(1, (402.0, 801.0)), 0.1, &mut clicks);
        // A touch on no control at all.
        p.touch(down(2, (1278.0, 500.0)), 0.2, &mut clicks);
        p.touch(up(2, (1278.0, 500.0)), 0.3, &mut clicks);
        // A long hold on the stick is not a tap.
        p.touch(down(3, (400.0, 800.0)), 1.0, &mut clicks);
        p.touch(up(3, (400.0, 800.0)), 2.0, &mut clicks);
        assert_eq!(clicks, vec![(400, 800), (1278, 500)]);
        // Hidden, every touch is a click, even on a button's place.
        let mut hidden = phone();
        hidden.shown = false;
        let at = centre(&hidden, R2);
        hidden.touch(down(4, at), 0.0, &mut clicks);
        assert_eq!(clicks.last(), Some(&(at.0.floor() as i32, at.1.floor() as i32)));
        assert_eq!(hidden.read().0, [0.0; 17]);
    }

    /// F38: a finger that lands on the menus drags as the mouse does, for the Controllers screen's
    /// cards (P214) as for the Tricks camera; one on a button or the stick drags nothing.
    #[test]
    fn a_finger_on_the_menus_drags() {
        use crate::window::Mouse;
        let mut p = phone();
        let mut clicks = Vec::new();
        p.touch(down(1, (1278.0, 500.0)), 0.0, &mut clicks);
        p.touch(Touch { id: 1, phase: Phase::Move, at: (1300.5, 520.0) }, 0.1, &mut clicks);
        p.touch(Touch { id: 1, phase: Phase::Move, at: (1400.0, 600.0) }, 0.2, &mut clicks);
        p.touch(up(1, (1400.0, 600.0)), 0.3, &mut clicks);
        assert_eq!(p.take_drags(), vec![(Mouse::Down, 1278, 500), (Mouse::Move, 1300, 520), (Mouse::Move, 1400, 600), (Mouse::Up, 1400, 600)]);
        assert_eq!(clicks, vec![(1278, 500)], "the press is a click too");
        assert!(p.take_drags().is_empty());
        // A cancelled finger lets the card go.
        p.touch(down(2, (1278.0, 500.0)), 1.0, &mut clicks);
        p.touch(Touch { id: 2, phase: Phase::Cancel, at: (1280.0, 500.0) }, 1.1, &mut clicks);
        assert_eq!(p.take_drags(), vec![(Mouse::Down, 1278, 500), (Mouse::Up, 1280, 500)]);
        // Fingers on a button and on the stick are the pad's.
        let at = centre(&p, CROSS);
        p.touch(down(3, at), 2.0, &mut clicks);
        p.touch(Touch { id: 3, phase: Phase::Move, at: (at.0 + 5.0, at.1) }, 2.1, &mut clicks);
        p.touch(up(3, at), 2.2, &mut clicks);
        p.touch(down(4, (400.0, 800.0)), 3.0, &mut clicks);
        p.touch(Touch { id: 4, phase: Phase::Move, at: (450.0, 800.0) }, 3.1, &mut clicks);
        p.touch(up(4, (450.0, 800.0)), 3.2, &mut clicks);
        assert!(p.take_drags().is_empty());
        // Hidden, any finger drags.
        p.shown = false;
        p.touch(down(5, at), 4.0, &mut clicks);
        p.touch(up(5, at), 4.1, &mut clicks);
        assert_eq!(p.take_drags().len(), 2);
    }

    /// P398: the d-pad is the standard mapping's 12–15, which the phones' pad layer reads as the
    /// hat; a held ▼ or ▲ stays down read after read, for the markers' hold, and a tap on ◀ or ▶
    /// is one read's press.
    #[test]
    fn the_d_pad_holds_for_the_markers_and_taps_to_pick() {
        let mut p = phone();
        let mut clicks = Vec::new();
        let at = centre(&p, DOWN);
        p.touch(down(1, at), 0.0, &mut clicks);
        for _ in 0..12 {
            let b = p.read().0;
            assert_eq!((b[UP], b[DOWN], b[LEFT], b[RIGHT]), (0.0, 1.0, 0.0, 0.0), "▼ held");
        }
        p.touch(up(1, at), 0.4, &mut clicks);
        assert_eq!(p.read().0[DOWN], 0.0);
        let at = centre(&p, RIGHT);
        p.touch(down(2, at), 1.0, &mut clicks);
        p.touch(up(2, at), 1.01, &mut clicks);
        assert_eq!(p.read().0[RIGHT], 1.0);
        assert_eq!(p.read().0[RIGHT], 0.0);
        assert!(clicks.is_empty(), "the d-pad is no click on the menus");
        // The arrows stand where their names say.
        let (u, d, l, r) = (centre(&p, UP), centre(&p, DOWN), centre(&p, LEFT), centre(&p, RIGHT));
        assert!(u.1 < l.1 && l.1 == r.1 && r.1 < d.1 && l.0 < u.0 && u.0 == d.0 && d.0 < r.0);
        // Where ▲ and ◀ meet, the touch picks.
        let half = CELL * p.u() / 2.0;
        assert_eq!(p.button_at((u.0 - half, u.1 + half)), Some(LEFT));
    }

    /// The windows the d-pad's place is checked in (P402): the phone of P398 and its kept insets, a
    /// small phone, an iPad, and the browser pad's wide and 16:10 windows.
    fn windows() -> Vec<(&'static str, TouchPad)> {
        let at = |size: (f32, f32), safe: [f32; 4]| {
            let mut p = TouchPad::default();
            p.layout(size, safe);
            p.shown = true;
            p
        };
        let kept = crate::aspect::kept_insets([177, 0, 177, 63], false).map(|v| v as f32);
        vec![
            ("phone", phone()),
            ("phone, kept insets", at((2556.0, 1179.0), kept)),
            ("small phone", at((1334.0, 750.0), [0.0; 4])),
            ("iPad", at((2048.0, 1536.0), [0.0, 24.0, 0.0, 20.0])),
            ("browser 2560x1080", at((2560.0, 1080.0), [0.0; 4])),
            ("browser 1280x800", at((1280.0, 800.0), [0.0; 4])),
        ]
    }

    /// A box (left, top, width, height) grown by the slop a touch still hits it by, as
    /// (left, top, right, bottom).
    fn with_slop(p: &TouchPad, [x, y, w, h]: [f32; 4]) -> [f32; 4] {
        let s = SLOP * p.u();
        [x - s, y - s, x + w + s, y + h + s]
    }

    fn rect_of(p: &TouchPad, button: usize) -> [f32; 4] {
        let &(_, place, size, _) = LAYOUT.iter().find(|l| l.0 == button).unwrap();
        p.rect(place, size)
    }

    /// The d-pad's four cells as one box, with their slop: (left, top, right, bottom).
    fn d_pad(p: &TouchPad) -> [f32; 4] {
        [UP, DOWN, LEFT, RIGHT].iter().map(|&b| with_slop(p, rect_of(p, b))).fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |a, r| {
            [a[0].min(r[0]), a[1].min(r[1]), a[2].max(r[2]), a[3].max(r[3])]
        })
    }

    /// P402 (user 2026-12-05): the d-pad stands top left, above the stick: centred over the stick's
    /// rest, its foot (slop and all) over the resting base's top, inside the safe area and in the
    /// window's left part, where the stick's area is.
    #[test]
    fn the_d_pad_stands_above_the_stick_on_the_left() {
        for (name, p) in windows() {
            let [l, t, r, b] = d_pad(&p);
            let (sx, sy) = p.rest();
            let base_top = sy - BASE * p.u();
            assert!(b < base_top, "{name}: the d-pad's foot {b} is not over the stick's base, top {base_top}");
            assert!(((l + r) / 2.0 - sx).abs() < 0.5, "{name}: the d-pad is not over the stick: {l}..{r}, stick at {sx}");
            assert!(l >= p.safe[0] && t >= p.safe[1], "{name}: the d-pad is outside the safe area");
            assert!(r < p.size.0 * ZONE[0] && r < p.size.0 / 2.0, "{name}: the d-pad is not on the left");
            // top left: in the window's upper part, over the stick
            assert!((t + b) / 2.0 < sy, "{name}");
        }
    }

    /// P402: the d-pad's place (slop and all) overlaps no other control's, nor the stick's resting
    /// base; and it stands clear of the HUD the pad keeps clear: under CLUTCH, which sits under the
    /// score bar, and left of where the radar stands while the pad is up (`touch_room`, right of the
    /// stick's base: 3.3 `u` in).
    #[test]
    fn the_d_pad_overlaps_no_other_control_nor_the_hud() {
        for (name, p) in windows() {
            let d = d_pad(&p);
            for &(b, place, size, _) in LAYOUT.iter().filter(|l| ![UP, DOWN, LEFT, RIGHT].contains(&l.0)) {
                let o = with_slop(&p, p.rect(place, size));
                let apart = o[2] <= d[0] || d[2] <= o[0] || o[3] <= d[1] || d[3] <= o[1];
                assert!(apart, "{name}: the d-pad {d:?} overlaps button {b} {o:?}");
            }
            // The stick's base, a circle: the box's nearest point to its centre is past its radius.
            let (sx, sy) = p.rest();
            let (nx, ny) = (sx.clamp(d[0], d[2]), sy.clamp(d[1], d[3]));
            assert!((nx - sx).hypot(ny - sy) > BASE * p.u(), "{name}: the d-pad overlaps the stick's base");
            let clutch = with_slop(&p, rect_of(&p, L1));
            assert!(clutch[3] < d[1], "{name}: the d-pad {d:?} reaches up to CLUTCH {clutch:?}");
            let radar = p.safe[0] + (REST + BASE + 0.2) * p.u();
            assert!(d[2] < radar, "{name}: the d-pad reaches right to the radar's place {radar}");
            // every arrow is its own at its middle
            for b in [UP, DOWN, LEFT, RIGHT] {
                assert_eq!(p.button_at(centre(&p, b)), Some(b), "{name}: button {b}");
            }
        }
    }

    #[test]
    fn it_draws_only_when_shown() {
        let mut p = phone();
        assert!(!p.sprites(0).is_empty());
        p.shown = false;
        assert!(p.sprites(0).is_empty());
    }

    fn slide(id: u64, at: (f32, f32)) -> Touch {
        Touch { id, phase: Phase::Move, at }
    }

    /// F108a: a press asks one tick on its press edge; held, read, or a second finger on it, no
    /// more; pressed again, one more.
    #[test]
    fn a_press_ticks_once() {
        let mut p = phone();
        let mut clicks = Vec::new();
        let gas = centre(&p, R2);
        assert_eq!(p.take_tick(true), None);
        p.touch(down(1, gas), 0.0, &mut clicks);
        assert_eq!(p.take_tick(true), Some(Tick::Press));
        p.read();
        assert_eq!(p.take_tick(true), None);
        p.touch(slide(1, (gas.0 + 5.0, gas.1)), 0.1, &mut clicks);
        p.touch(down(2, gas), 0.2, &mut clicks);
        p.read();
        assert_eq!(p.take_tick(true), None);
        p.touch(up(1, gas), 0.3, &mut clicks);
        p.touch(up(2, gas), 0.3, &mut clicks);
        assert_eq!(p.take_tick(true), None);
        p.read();
        p.touch(down(3, gas), 0.4, &mut clicks);
        assert_eq!(p.take_tick(true), Some(Tick::Press));
        // two presses in one frame are one tick
        p.touch(down(4, centre(&p, CROSS)), 0.4, &mut clicks);
        p.touch(down(5, centre(&p, L2)), 0.4, &mut clicks);
        assert_eq!(p.take_tick(true), Some(Tick::Press));
        assert_eq!(p.take_tick(true), None);
        // a touch on no control, or on the hidden pad, is the menus' click: no tick
        p.touch(down(6, (1278.0, 500.0)), 0.5, &mut clicks);
        p.shown = false;
        p.touch(down(7, gas), 0.5, &mut clicks);
        assert_eq!(clicks.len(), 2);
        assert_eq!(p.take_tick(true), None);
    }

    /// F108a: the stick ticks once at full deflection, held there or swung round no more, and again
    /// only after it comes back inside 90% of its base.
    #[test]
    fn the_stick_ticks_at_its_edge_until_it_comes_back_in() {
        let mut p = phone();
        let mut clicks = Vec::new();
        let at = (500.0, 900.0);
        let r = BASE * p.u();
        p.touch(down(7, at), 0.0, &mut clicks);
        assert_eq!(p.take_tick(true), None, "landing on the stick is no press");
        p.touch(slide(7, (at.0 + 0.95 * r, at.1)), 0.1, &mut clicks);
        assert_eq!(p.take_tick(true), None);
        p.touch(slide(7, (at.0 + r, at.1)), 0.2, &mut clicks);
        assert_eq!(p.take_tick(true), Some(Tick::Edge));
        p.touch(slide(7, (at.0 + 2.0 * r, at.1)), 0.3, &mut clicks);
        p.touch(slide(7, (at.0, at.1 - 2.0 * r)), 0.4, &mut clicks);
        assert_eq!(p.take_tick(true), None, "held at the edge");
        p.touch(slide(7, (at.0 + 0.92 * r, at.1)), 0.5, &mut clicks);
        p.touch(slide(7, (at.0 + 1.5 * r, at.1)), 0.6, &mut clicks);
        assert_eq!(p.take_tick(true), None, "not back inside 90%");
        p.touch(slide(7, (at.0 + 0.85 * r, at.1)), 0.7, &mut clicks);
        assert_eq!(p.take_tick(true), None);
        p.touch(slide(7, (at.0 - 1.2 * r, at.1)), 0.8, &mut clicks);
        assert_eq!(p.take_tick(true), Some(Tick::Edge));
        // a new finger on the stick is armed afresh
        p.touch(up(7, at), 0.9, &mut clicks);
        p.touch(down(8, at), 1.0, &mut clicks);
        p.touch(slide(8, (at.0, at.1 + r)), 1.1, &mut clicks);
        assert_eq!(p.take_tick(true), Some(Tick::Edge));
        // a press beside the edge in the same frame ticks as the press
        p.touch(slide(8, (at.0, at.1)), 1.2, &mut clicks);
        p.touch(slide(8, (at.0 + r, at.1)), 1.2, &mut clicks);
        p.touch(down(9, centre(&p, R2)), 1.2, &mut clicks);
        assert_eq!(p.take_tick(true), Some(Tick::Press));
    }

    /// F108a: with the Vibration setting off nothing ticks, and nothing saved comes after it is
    /// turned back on.
    #[test]
    fn no_tick_with_vibration_off() {
        let mut p = phone();
        let mut clicks = Vec::new();
        let at = (500.0, 900.0);
        p.touch(down(1, centre(&p, R2)), 0.0, &mut clicks);
        assert_eq!(p.take_tick(false), None);
        p.touch(down(2, at), 0.0, &mut clicks);
        p.touch(slide(2, (at.0 + BASE * p.u(), at.1)), 0.1, &mut clicks);
        assert_eq!(p.take_tick(false), None);
        assert_eq!(p.take_tick(true), None);
    }
}

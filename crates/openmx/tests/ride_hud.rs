//! P121 — the ride HUD redone from `docs/hud-concept.html`: vector shapes and our own type over each
//! view at the disc's 640x448 places, sharp at 4K.
//!
//! The pieces are held to where the disc's layouts put them, at 1080p and at 4K and in a split
//! view; the trick pop-up's land and bail, the speedometer's two styles, the marker menu through
//! every slot and player and its hold; the settings' new default and its migration; and the shell
//! itself drawing each `--overlay` (that one needs the disc and skips without it).

// the browser's own clock, threads and files, which are std's here (P196)
#[allow(unused)]
#[path = "../src/clock.rs"]
mod clock;
#[allow(unused)]
#[path = "../src/files.rs"]
mod files;
#[path = "../src/menu.rs"]
#[allow(dead_code)]
mod menu;
#[path = "../src/vehicle.rs"]
#[allow(dead_code)]
mod vehicle;
#[path = "../src/roster.rs"]
#[allow(dead_code)]
mod roster;
#[path = "../src/chase.rs"]
#[allow(dead_code)]
mod chase;
#[path = "../src/join.rs"]
#[allow(dead_code)]
mod join;
#[path = "../src/split.rs"]
#[allow(dead_code)]
mod split;
#[path = "../src/overlay.rs"]
#[allow(dead_code)]
mod overlay;
#[path = "../src/ride_hud.rs"]
#[allow(dead_code)]
mod ride_hud;
#[path = "../src/race_map.rs"]
#[allow(dead_code)]
mod race_map;
#[path = "../src/hud.rs"]
#[allow(dead_code)]
mod hud;

use game_render::Frame;
use game_render::gpu::Sprite;
use game_sim::markers::{HOLD_MS, Markers, Pick, SLOTS};
use game_sim::score::{Node, Score};
use menu::{Overlay, Settings, Speedometer};
use overlay::{Activity, Blip, Gauges, Icon};
use ps2_float::F;
use ride_hud::{Dot, Panel, Shown, Tracker};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

const SIZES: [(f32, f32); 2] = [(1920.0, 1080.0), (3840.0, 2160.0)];

fn gauges(speedometer: Speedometer) -> Gauges {
    Gauges { feet: 1234.5, bike: true, preload: Some(0.5), score: 128_450, modified: false, speedometer }
}

fn panel(pick: Pick, others: Vec<(usize, Option<String>)>, holding: u32) -> Panel {
    Panel { pick, filled: vec![true, false, true, false, false], home: false, cleared: false, others, holding, machine: "Bike".into() }
}

fn shown<'a>(g: &'a Gauges, riders: &'a [Dot], blips: &'a [Blip], markers: Option<Panel>) -> Shown<'a> {
    Shown {
        speed: 20.0,
        gauges: g,
        own: [0.0, 0.0],
        forward: [0.0, 1.0],
        riders,
        blips,
        span: 384.0,
        tag: None,
        offer: Some(vehicle::Machine::Biplane),
        challenge: None,
        markers,
        scale: 1.0,
        minimap: true,
        map: None,
        around: [None; 4],
        join: false,
        event: None,
        buttons: Default::default(),
        join_buttons: Default::default(),
        fps: false,
        race: None,
        race_map: None,
    }
}

/// A score card with a combo of `ids` open, or closed with `total` banked.
fn card(ids: &[u8], open: bool, total: f32) -> Score {
    let nodes = ids.iter().rev().map(|&id| Node { id, points: F(250.0), ..Node::default() }).collect();
    Score { nodes, combo: open, total: F(total), ..Score::default() }
}

fn name(id: u8) -> String {
    format!("Trick {id}")
}

/// A tracker with a two-trick combo up since `t0`.
fn combo_up(t0: Instant) -> Tracker {
    let mut t = Tracker::default();
    t.update(t0, &card(&[], false, 0.0), name);
    t.update(t0, &card(&[3], true, 0.0), name);
    t.update(t0 + Duration::from_millis(400), &card(&[3, 7], true, 0.0), name);
    t
}

fn near(a: f32, b: f32, by: f32) -> bool {
    (a - b).abs() <= by
}

/// The sprites' bounding box: left, top, right, bottom.
fn bounds<'a>(sprites: impl Iterator<Item = &'a Sprite>) -> [f32; 4] {
    let mut b = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
    for s in sprites {
        for [x, y] in s.corners {
            b = [b[0].min(x), b[1].min(y), b[2].max(x), b[3].max(y)];
        }
    }
    b
}

/// Every piece where the disc's layouts put it, at 1080p and at 4K: the score bar top left, the
/// trick pop-up low centre, the meter and the readout bottom right at `speedometer.lyt`'s places
/// with the readout left of the meter, the radar bottom left, the prompt low in the middle and the
/// marker menu top right.
#[test]
fn every_piece_sits_at_its_layout_place_at_1080p_and_4k() {
    let t0 = Instant::now();
    let tracker = combo_up(t0);
    let now = t0 + Duration::from_millis(500);
    let g = gauges(Speedometer::Digital);
    let riders = [Dot { at: [10.0, 30.0], ai: false }];
    let blips = [Blip { icon: Icon::Activity(Activity::Stunt), at: [-20.0, 10.0] }];
    for (w, h) in SIZES {
        let mut out = Vec::new();
        let s = ride_hud::scale_of(w, h, 1.0);
        // The layout fits the height: the sides take the slack, each piece held to its corner.
        assert!(near(s, h / 448.0, 1e-4), "{w}x{h}: scale {s}");
        let shown = shown(&g, &riders, &blips, Some(panel(Pick::Slot(1), vec![(1, Some("Ann".into()))], 0)));
        let d = ride_hud::sprites(&mut out, 0, [0.0, 0.0, w, h], &shown, &tracker, now);
        let at = format!("{w}x{h}");
        // The score bar, top left.
        let want = [14.0 * s, 25.0 * s, 168.0 * s, 20.5 * s];
        assert!(d.score_bar.iter().zip(want).all(|(a, b)| near(*a, b, 0.01)), "{at}: score bar {:?}, want {want:?}", d.score_bar);
        assert_eq!(d.score.text, "128,450");
        let r = d.score.rect;
        assert!(r[0] >= 82.0 * s && r[2] <= (14.0 + 168.0) * s, "{at}: the score's number {r:?} is out of its bar");
        assert!(r[1] >= 25.0 * s && r[3] <= 45.5 * s, "{at}: the score's number {r:?} is out of its bar");
        // The meter at speedometer.lyt's place from the bottom right, the readout left of it with
        // its right at the layout's and centred on the meter's height.
        let m = d.meter.expect("the bike's meter");
        let want = [w - (640.0 - 599.0) * s, h - (448.0 - 314.0) * s, 20.0 * s, 85.0 * s];
        assert!(m.iter().zip(want).all(|(a, b)| near(*a, b, 0.01)), "{at}: meter {m:?}, want {want:?}");
        assert_eq!(d.preload, Some(0.5));
        let speed = d.speed.as_ref().expect("the digital readout");
        assert!(near(speed.rect[2], w - (640.0 - 588.0) * s, 0.5), "{at}: the readout's right {:?}", speed.rect);
        assert!(speed.rect[2] < m[0], "{at}: the readout {:?} is not left of the meter {m:?}", speed.rect);
        let (mid, meter_mid) = ((speed.rect[1] + speed.rect[3]) / 2.0, m[1] + m[3] / 2.0);
        assert!(near(mid, meter_mid, 4.0 * s), "{at}: the readout's middle {mid} is not the meter's {meter_mid}");
        // The radar where the original's is, from the bottom left, N E S W outside its rim.
        let (c, r) = d.radar.expect("the radar");
        assert!(near(c[0], 87.0 * s, 0.01) && near(c[1], h - (448.0 - 363.0) * s, 0.01), "{at}: radar at {c:?}");
        assert!(near(r, 52.0 * s, 0.01), "{at}: radar radius {r}");
        assert_eq!(d.compass.iter().map(|c| c.0).collect::<String>(), "NESW");
        for (letter, p) in &d.compass {
            let off = ((p[0] - c[0]).powi(2) + (p[1] - c[1]).powi(2)).sqrt();
            assert!(off > r, "{at}: {letter} at {off} sits inside the rim {r}");
        }
        // Facing +z, north is up.
        assert!(d.compass[0].1[1] < c[1] && near(d.compass[0].1[0], c[0], 0.5), "{at}: N at {:?}", d.compass[0].1);
        assert_eq!(d.dots.len(), 1);
        assert_eq!(d.dots[0].2, overlay::HUMAN_MARK);
        assert_eq!(d.icons.len(), 1);
        // The pop-up: centred across, low, its lines between the radar's top and the frame's foot.
        let (popup, lines) = d.trick.as_ref().expect("the combo's pop-up");
        assert_eq!(popup.names, ["Trick 3", "Trick 7"]);
        assert_eq!(popup.mult, Some(2));
        let left = lines.iter().map(|l| l.rect[0]).fold(f32::MAX, f32::min);
        let right = lines.iter().map(|l| l.rect[2]).fold(f32::MIN, f32::max);
        assert!(near((left + right) / 2.0, w / 2.0, 8.0 * s), "{at}: the pop-up spans {left}..{right}");
        for l in lines {
            assert!(l.rect[1] > h * 0.7 && l.rect[3] < h, "{at}: {:?} at {:?} is not low", l.text, l.rect);
        }
        // The machine switch's prompt, low and small in the middle.
        assert_eq!(d.prompts.len(), 1);
        let p = &d.prompts[0];
        assert_eq!(p.text, vehicle::offer_text(vehicle::Machine::Biplane));
        assert!(p.rect[0] > w * 0.2 && p.rect[2] < w / 2.0 + w * 0.1, "{at}: prompt across {:?}", p.rect);
        assert!(p.rect[1] > h * 0.88 && p.rect[3] < h, "{at}: prompt at {:?}", p.rect);
        assert!(p.rect[3] - p.rect[1] < 16.0 * s, "{at}: the prompt is not small: {:?}", p.rect);
        // The marker menu, top right.
        let mk = d.markers.as_ref().expect("the marker menu");
        assert!(near(mk.rect[0] + mk.rect[2], w - 3.2 * 448.0 / 45.0 * s, 0.5), "{at}: menu {:?}", mk.rect);
        assert!(mk.rect[1] < h * 0.1 && mk.rect[0] > w / 2.0, "{at}: menu {:?}", mk.rect);
    }
}

/// A split view's HUD is that view's: the same pieces at the view's own scale and corners.
#[test]
fn a_split_view_draws_its_own_hud() {
    let (w, h) = (1920.0, 1080.0);
    let g = gauges(Speedometer::Digital);
    let t = Tracker::default();
    let now = Instant::now();
    for view in [[0.0, 0.0, w / 2.0, h], [w / 2.0, 0.0, w / 2.0, h], [0.0, h / 2.0, w, h / 2.0]] {
        let mut out = Vec::new();
        let d = ride_hud::sprites(&mut out, 0, view, &shown(&g, &[], &[], None), &t, now);
        let s = ride_hud::scale_of(view[2], view[3], 1.0);
        assert!(near(d.score_bar[0], view[0] + 14.0 * s, 0.01) && near(d.score_bar[1], view[1] + 25.0 * s, 0.01), "{view:?}: {:?}", d.score_bar);
        let (c, _) = d.radar.unwrap();
        assert!(near(c[0], view[0] + 87.0 * s, 0.01) && near(c[1], view[1] + view[3] - 85.0 * s, 0.01), "{view:?}: radar {c:?}");
        let m = d.meter.unwrap();
        assert!(near(m[0] + m[2], view[0] + view[2] - 21.0 * s, 0.01), "{view:?}: meter {m:?}");
        let b = bounds(out.iter());
        assert!(b[0] >= view[0] - 1.0 && b[2] <= view[0] + view[2] + 1.0, "{view:?}: drawn across {b:?}");
        assert!(b[1] >= view[1] - 1.0 && b[3] <= view[1] + view[3] + 1.0, "{view:?}: drawn down {b:?}");
    }
}

/// P281: the join cue's Cross and the switch prompt's Circle are drawn in the view's Button Icons
/// style: an Xbox pad's green A, a keyboard's Space key, the PlayStation's ✕ as before.
#[test]
fn the_hud_prompts_draw_each_styles_buttons() {
    use menu::pads::{Buttons, Style};
    let g = gauges(Speedometer::Digital);
    let t = Tracker::default();
    let now = Instant::now();
    let mut pills = Vec::new();
    for (style, word) in [(Style::PlayStation, "\u{2715}"), (Style::Xbox, "A"), (Style::Switch, "B"), (Style::Deck, "A"), (Style::Generic, "Bottom"), (Style::Keys, "Space")] {
        let mut shown = shown(&g, &[], &[], None);
        shown.join = true;
        shown.buttons = Buttons::of(style);
        shown.join_buttons = Buttons::of(style);
        let mut frame = Frame::new(1920, 1080, [0, 0, 0]);
        let d = ride_hud::draw(&mut frame, &shown, &t, now);
        let join = d.join.expect("a join cue");
        assert_eq!(join.text, format!("Press {word} {}", ride_hud::JOIN_WORDS), "{style:?}");
        let green = count(&frame, [join.rect[0], join.rect[1] - 30.0, join.rect[2], join.rect[3] + 30.0], [0x46, 0xaa, 0x3c, 255]);
        assert_eq!(green > 20, style == Style::Xbox, "{style:?}: {green} green pixels round the join cue");
        pills.push(d.prompts[0].rect[2] - d.prompts[0].rect[0]);
    }
    // Whatever the button, the switch prompt's question is the same width.
    assert!(pills.iter().all(|w| near(*w, pills[0], 0.5)), "{pills:?}");
}

/// web/touch.js's controls along the bottom (P197) in a `window`'s pixels, laid out here from its
/// own numbers rather than from `touch_room.rs`'s: GAS, BRAKE and MODIFIER, the four faces, the
/// small d-pad over the stick (P402), and the stick's base at rest, each with the 0.15 `u` a touch past its edge still hits. Left, top, right,
/// bottom.
fn touch_controls((w, h): (f32, f32)) -> Vec<[f32; 4]> {
    let u = (0.07 * w).min(0.125 * h);
    let slop = 0.15 * u;
    // right(x, y) with a width and height, all in u: the control's box from the bottom right
    let right = |x: f32, y: f32, bw: f32, bh: f32| [w - (x + bw) * u - slop, h - (y + bh) * u - slop, w - x * u + slop, h - y * u + slop];
    let face = 1.15;
    let mut boxes = vec![
        right(0.35, 0.35, 1.9, 2.5),
        right(2.5, 0.35, 1.6, 1.7),
        right(4.35, 0.35, 2.1, 1.2),
        right(1.6, 3.1, face, face),
        right(0.35, 4.2, face, face),
        right(2.85, 4.2, face, face),
        right(1.6, 5.3, face, face),
    ];
    // the small d-pad (P398, F89), over the stick since P402: ▲ ▼ ◀ ▶, from the left and bottom
    let cell = 0.72;
    let left = |x: f32, y: f32| [x * u - slop, h - (y + cell) * u - slop, (x + cell) * u + slop, h - y * u + slop];
    for (x, y) in [(0.72 + cell, 3.3 + 2.0 * cell), (0.72 + cell, 3.3), (0.72, 3.3 + cell), (0.72 + 2.0 * cell, 3.3 + cell)] {
        boxes.push(left(x, y));
    }
    let (c, r) = (1.8 * u, 1.3 * u);
    boxes.push([c - r, h - c - r, c + r, h - c + r]);
    boxes
}

/// With the page's touch pad up (P208), at a phone's 844x390 (the task's), a big phone's and a
/// tablet's, no part of the HUD's speedometer, either style, or of its radar is under a control
/// of the pad's along the bottom; the pieces it moves stay in the frame, and with no pad the HUD
/// is drawn where it always was.
#[test]
fn the_speedometer_and_the_radar_stand_clear_of_the_touch_pad() {
    let t = Tracker::default();
    let now = Instant::now();
    let riders = [Dot { at: [10.0, 30.0], ai: false }];
    for (w, h) in [(844.0, 390.0), (932.0, 430.0), (1180.0, 820.0), (1024.0, 768.0)] {
        for style in [Speedometer::Digital, Speedometer::Analog] {
            let g = gauges(style);
            let mut sh = shown(&g, &riders, &[], None);
            sh.offer = None;
            let view = [0.0, 0.0, w, h];
            let (mut plain, mut padded) = (Vec::new(), Vec::new());
            let before = ride_hud::sprites(&mut plain, 0, view, &sh, &t, now);
            let none = ride_hud::sprites_clear_of(&mut Vec::new(), 0, view, None, &sh, &t, now);
            assert_eq!(format!("{before:?}"), format!("{none:?}"), "{w}x{h}: no pad moved the HUD");
            let room = menu::touch_room::Room { window: (w, h), frame: (w, h) };
            let d = ride_hud::sprites_clear_of(&mut padded, 0, view, Some(room), &sh, &t, now);
            let at = format!("{w}x{h} {style:?}");
            // only the speedometer and the radar move
            assert_eq!(d.score_bar, before.score_bar, "{at}");
            let hits = |b: [f32; 4]| touch_controls((w, h)).into_iter().filter(move |c| b[0] < c[2] && c[0] < b[2] && b[1] < c[3] && c[1] < b[3]);
            let mut covered = 0;
            for s in &padded {
                let b = bounds(std::iter::once(s));
                assert!(b[0] >= -1.0 && b[1] >= -1.0 && b[2] <= w + 1.0 && b[3] <= h + 1.0, "{at}: drawn at {b:?}, off the frame");
                if let Some(c) = hits(b).next() {
                    panic!("{at}: a sprite at {b:?} is under the pad's control at {c:?}");
                }
            }
            for s in &plain {
                covered += hits(bounds(std::iter::once(s))).count();
            }
            assert!(covered > 0, "{at}: the pad covered nothing to start with, so this proves nothing");
            let (c, _) = d.radar.unwrap();
            assert!(c[0] > before.radar.unwrap().0[0] && near(c[1], before.radar.unwrap().0[1], 0.01), "{at}: the radar went right, not up: {c:?}");
        }
    }
    // a view that is not at the frame's corners keeps its places
    let g = gauges(Speedometer::Digital);
    let sh = shown(&g, &[], &[], None);
    let room = menu::touch_room::Room { window: (1920.0, 1080.0), frame: (1920.0, 1080.0) };
    let view = [0.0, 0.0, 1920.0, 540.0];
    let a = ride_hud::sprites(&mut Vec::new(), 0, view, &sh, &t, now);
    let b = ride_hud::sprites_clear_of(&mut Vec::new(), 0, view, Some(room), &sh, &t, now);
    assert_eq!(format!("{a:?}"), format!("{b:?}"), "the top view moved");
}

/// Every one of the touch pad's controls (P197's touch.js, and the iPhone's `touch_pad.rs` laid out
/// as it), in a `window`'s pixels, its pad laid out from the `safe` insets' edges (left, top, right,
/// bottom) and sized in the whole window's `u`: the seven along the bottom right and the stick's base
/// at rest, as [`touch_controls`] has them, and the three small ones along the top — CLUTCH under the
/// score bar, CAMERA and PAUSE either side of the middle — each with its 0.15 `u` of slop.
fn every_touch_control((w, h): (f32, f32), [l, t, r, b]: [f32; 4]) -> Vec<[f32; 4]> {
    let u = (0.07 * w).min(0.125 * h);
    let slop = 0.15 * u;
    let mut boxes: Vec<[f32; 4]> = touch_controls((w - l - r, h - t - b)).into_iter().map(|c| [c[0] + l, c[1] + t, c[2] + l, c[3] + t]).collect();
    // touch_controls sizes by the room it is given; the pad sizes by the whole window
    let room_u = (0.07 * (w - l - r)).min(0.125 * (h - t - b));
    assert!((room_u - u).abs() < 1e-3, "{w}x{h}: the room's u is not the window's");
    let small = |x: f32, y: f32| [x - slop, y - slop, x + 1.6 * u + slop, y + 0.7 * u + slop];
    boxes.push(small(l + 0.4 * u, t + 0.12 * h));
    boxes.push(small(w / 2.0 - 2.6 * u, t + 0.3 * u));
    boxes.push(small(w / 2.0 - 0.8 * u, t + 0.3 * u));
    boxes
}

/// P304: while the touch pad is shown, the speedometer — either style — and the preload meter are
/// drawn in the top-right quarter of the frame (the rect inside the kept insets, so clear of the
/// island), under none of the pad's ten controls, and the top-right column starts under them; on the
/// page's phones and on an iPhone whose pad stands in from the island's insets. With a real pad (no
/// pad shown) they are drawn where they always were, bottom right.
#[test]
fn with_the_touch_pad_up_the_meters_sit_top_right_clear_of_its_buttons() {
    let t = Tracker::default();
    let now = Instant::now();
    // (window, kept insets, frame pixels a window pixel is): three of the page's, and an iPhone 15
    // Pro's 2556x1179 at 3x with the island's 177 kept each side (the home bar's foot is not kept)
    let cases = [
        ((844.0, 390.0), [0.0; 4], 1.0),
        ((932.0, 430.0), [0.0; 4], 1.0),
        ((1180.0, 820.0), [0.0; 4], 1.0),
        ((2556.0, 1179.0), [177.0, 0.0, 177.0, 0.0], 3.0),
    ];
    for ((ww, wh), safe, k) in cases {
        let room = (ww - safe[0] - safe[2], wh - safe[1] - safe[3]);
        let (w, h) = (room.0 / k, room.1 / k);
        let controls: Vec<[f32; 4]> =
            every_touch_control((ww, wh), safe).into_iter().map(|c| [(c[0] - safe[0]) / k, (c[1] - safe[1]) / k, (c[2] - safe[0]) / k, (c[3] - safe[1]) / k]).collect();
        let pad = menu::touch_room::Room { window: room, frame: (w, h) };
        let view = [0.0, 0.0, w, h];
        for style in [Speedometer::Digital, Speedometer::Analog] {
            let at = format!("{ww}x{wh} {style:?}");
            let g = gauges(style);
            let mut sh = shown(&g, &[], &[], None);
            (sh.offer, sh.minimap) = (None, false);
            let (mut plain, mut padded) = (Vec::new(), Vec::new());
            let before = ride_hud::sprites(&mut plain, 0, view, &sh, &t, now);
            // a real pad: as they were
            let none = ride_hud::sprites_clear_of(&mut Vec::new(), 0, view, None, &sh, &t, now);
            assert_eq!(format!("{before:?}"), format!("{none:?}"), "{at}: no pad moved the HUD");
            let m = before.meter.unwrap();
            assert!(m[0] > w / 2.0 && m[1] > h / 2.0, "{at}: the meter was not bottom right to start with: {m:?}");
            let d = ride_hud::sprites_clear_of(&mut padded, 0, view, Some(pad), &sh, &t, now);
            assert_eq!(plain.len(), padded.len(), "{at}");
            assert_eq!(d.score_bar, before.score_bar, "{at}");
            // what moved is the meters, the dial with them; nothing else moved
            let moved: Vec<&Sprite> = plain.iter().zip(&padded).filter(|(a, b)| a.corners != b.corners).map(|(_, b)| b).collect();
            let meters = d.meter.unwrap();
            assert!(moved.len() > 2 && meters[1] < m[1], "{at}: the meters did not move up");
            match style {
                Speedometer::Digital => assert!(d.speed.as_ref().unwrap().rect[3] < h / 2.0, "{at}"),
                Speedometer::Analog => assert!(d.dial.as_ref().unwrap().0[1] < h / 2.0, "{at}"),
            }
            let b = bounds(moved.iter().copied());
            assert!(b[0] >= w / 2.0 && b[2] <= w + 0.5 && b[1] >= 0.0 && b[3] <= h / 2.0, "{at}: the meters at {b:?}, not in the top-right quarter of {w}x{h}");
            for s in &moved {
                let sb = bounds(std::iter::once(*s));
                if let Some(c) = controls.iter().find(|c| sb[0] < c[2] && c[0] < sb[2] && sb[1] < c[3] && c[1] < sb[3]) {
                    panic!("{at}: a meter sprite at {sb:?} is under the pad's control at {c:?}");
                }
            }
            // the marker menu starts under them
            let mut sh = shown(&g, &[], &[], Some(panel(Pick::Slot(0), vec![], 0)));
            (sh.offer, sh.minimap) = (None, false);
            let d = ride_hud::sprites_clear_of(&mut Vec::new(), 0, view, Some(pad), &sh, &t, now);
            let menu_rect = d.markers.unwrap().rect;
            assert!(menu_rect[1] >= b[3], "{at}: the marker menu at {menu_rect:?} is over the meters, down to {}", b[3]);
        }
    }
}

/// B82: with the touch pad up, no sprite of the marker menu is under any of the pad's controls (it
/// stood over △ since P398), on the iPhone's inset frame and the browser's phone, small phone and
/// desk windows, with the fps line on and off, few slots and many with other players' pills; and
/// with no pad it stands where it always did, top right.
#[test]
fn with_the_touch_pad_up_the_marker_menu_is_under_no_control() {
    let t = Tracker::default();
    let now = Instant::now();
    // (window, kept insets, frame pixels a window pixel is): the iPhone 15 Pro, the browser's
    // phone canvas (1688x780 at 2 to one), a small phone, a big phone and two desk windows
    let cases = [
        ((2556.0, 1179.0), [177.0, 0.0, 177.0, 0.0], 3.0),
        ((844.0, 390.0), [0.0; 4], 1.0),
        ((1688.0, 780.0), [0.0; 4], 2.0),
        ((667.0, 375.0), [0.0; 4], 1.0),
        ((932.0, 430.0), [0.0; 4], 1.0),
        ((2560.0, 1080.0), [0.0; 4], 1.0),
        ((1280.0, 800.0), [0.0; 4], 1.0),
    ];
    let many = Panel { filled: vec![true; 9], ..panel(Pick::Slot(7), vec![(1, Some("Ann".into())), (2, None)], 0) };
    for ((ww, wh), safe, k) in cases {
        let room = (ww - safe[0] - safe[2], wh - safe[1] - safe[3]);
        let (w, h) = (room.0 / k, room.1 / k);
        let controls: Vec<[f32; 4]> =
            every_touch_control((ww, wh), safe).into_iter().map(|c| [(c[0] - safe[0]) / k, (c[1] - safe[1]) / k, (c[2] - safe[0]) / k, (c[3] - safe[1]) / k]).collect();
        let pad = menu::touch_room::Room { window: room, frame: (w, h) };
        let view = [0.0, 0.0, w, h];
        for (p, fps, style) in [
            (panel(Pick::Slot(1), vec![], 0), false, Speedometer::Digital),
            (panel(Pick::Spawn, vec![], 0), true, Speedometer::Analog),
            (many.clone(), true, Speedometer::Digital),
        ] {
            let at = format!("{ww}x{wh} fps {fps} {:?}", p.pick);
            let g = gauges(style);
            let mut sh = shown(&g, &[], &[], Some(p));
            (sh.offer, sh.fps) = (None, fps);
            let plain = ride_hud::sprites(&mut Vec::new(), 0, view, &sh, &t, now);
            let none = ride_hud::sprites_clear_of(&mut Vec::new(), 0, view, None, &sh, &t, now);
            assert_eq!(format!("{plain:?}"), format!("{none:?}"), "{at}: no pad moved the HUD");
            // the menu's own sprites: those drawn with it shown, beyond those drawn without it
            let mut bare = sh.clone();
            bare.markers = None;
            let mut without = Vec::new();
            ride_hud::sprites_clear_of(&mut without, 0, view, Some(pad), &bare, &t, now);
            let mut with = Vec::new();
            let d = ride_hud::sprites_clear_of(&mut with, 0, view, Some(pad), &sh, &t, now);
            let r = d.markers.as_ref().unwrap().rect;
            let theirs: Vec<&Sprite> = with.iter().filter(|s| without.iter().all(|o| o.corners != s.corners)).collect();
            assert!(!theirs.is_empty(), "{at}: the menu drew nothing");
            for s in &theirs {
                let b = bounds(std::iter::once(*s));
                assert!(b[0] >= -0.5 && b[1] >= -0.5 && b[2] <= w + 0.5 && b[3] <= h + 0.5, "{at}: a menu sprite at {b:?} is off the {w}x{h} frame");
                if let Some(c) = controls.iter().find(|c| b[0] < c[2] && c[0] < b[2] && b[1] < c[3] && c[1] < b[3]) {
                    panic!("{at}: a marker menu sprite at {b:?} (menu {r:?}) is under the pad's control at {c:?}");
                }
            }
            // still up in the top right, clear of the score bar
            let score = d.score_bar;
            assert!(r[0] > score[0] + score[2] && r[1] < h / 2.0, "{at}: the menu at {r:?}, the score bar at {score:?}");
        }
    }
}

/// B95: with the touch pad up, no sprite of the camera toast or the join cue is under any of the
/// pad's controls (they stood over △ as the marker menu did before B82), on the same windows as
/// B82's test, alone, together and under the marker menu, the fps line on and off; with no pad the
/// HUD is drawn as it always was.
#[test]
fn with_the_touch_pad_up_the_toast_and_join_cue_are_under_no_control() {
    use menu::pads::{Buttons, Style};
    let now = Instant::now();
    let cases = [
        ((2556.0, 1179.0), [177.0, 0.0, 177.0, 0.0], 3.0),
        ((844.0, 390.0), [0.0; 4], 1.0),
        ((1688.0, 780.0), [0.0; 4], 2.0),
        ((667.0, 375.0), [0.0; 4], 1.0),
        ((932.0, 430.0), [0.0; 4], 1.0),
        ((2560.0, 1080.0), [0.0; 4], 1.0),
        ((1280.0, 800.0), [0.0; 4], 1.0),
    ];
    let mut toasting = Tracker::default();
    toasting.note_camera(now, "Chase");
    toasting.note_camera(now, "Original Far");
    let quiet = Tracker::default();
    for ((ww, wh), safe, k) in cases {
        let room = (ww - safe[0] - safe[2], wh - safe[1] - safe[3]);
        let (w, h) = (room.0 / k, room.1 / k);
        let controls: Vec<[f32; 4]> =
            every_touch_control((ww, wh), safe).into_iter().map(|c| [(c[0] - safe[0]) / k, (c[1] - safe[1]) / k, (c[2] - safe[0]) / k, (c[3] - safe[1]) / k]).collect();
        let pad = menu::touch_room::Room { window: room, frame: (w, h) };
        let view = [0.0, 0.0, w, h];
        for (toast, join, markers, fps, style) in [
            (true, false, false, false, Speedometer::Digital),
            (false, true, false, true, Speedometer::Analog),
            (true, true, false, true, Speedometer::Digital),
            (true, true, true, false, Speedometer::Analog),
        ] {
            let at = format!("{ww}x{wh} toast {toast} join {join} markers {markers} fps {fps}");
            let g = gauges(style);
            let mut sh = shown(&g, &[], &[], markers.then(|| panel(Pick::Slot(1), vec![], 0)));
            (sh.offer, sh.fps, sh.join) = (None, fps, join);
            sh.join_buttons = Buttons::of(Style::PlayStation);
            let t = if toast { &toasting } else { &quiet };
            let plain = ride_hud::sprites(&mut Vec::new(), 0, view, &sh, t, now);
            let none = ride_hud::sprites_clear_of(&mut Vec::new(), 0, view, None, &sh, t, now);
            assert_eq!(format!("{plain:?}"), format!("{none:?}"), "{at}: no pad moved the HUD");
            // their own sprites: those drawn with them shown, beyond those drawn without them
            let mut bare = sh.clone();
            bare.join = false;
            let mut without = Vec::new();
            ride_hud::sprites_clear_of(&mut without, 0, view, Some(pad), &bare, &quiet, now);
            let mut with = Vec::new();
            let d = ride_hud::sprites_clear_of(&mut with, 0, view, Some(pad), &sh, t, now);
            assert_eq!(d.camera.is_some(), toast, "{at}: the toast");
            assert_eq!(d.join.is_some(), join, "{at}: the join cue");
            let theirs: Vec<&Sprite> = with.iter().filter(|s| without.iter().all(|o| o.corners != s.corners)).collect();
            assert!(!theirs.is_empty(), "{at}: nothing drawn");
            for s in &theirs {
                let b = bounds(std::iter::once(*s));
                assert!(b[0] >= -0.5 && b[1] >= -0.5 && b[2] <= w + 0.5 && b[3] <= h + 0.5, "{at}: a sprite at {b:?} is off the {w}x{h} frame");
                if let Some(c) = controls.iter().find(|c| b[0] < c[2] && c[0] < b[2] && b[1] < c[3] && c[1] < b[3]) {
                    panic!("{at}: a toast or join cue sprite at {b:?} (toast {:?}, join {:?}) is under the pad's control at {c:?}", d.camera.as_ref().map(|l| l.rect), d.join.as_ref().map(|l| l.rect));
                }
            }
            // right of the score bar, and in the top half unless stacked under the marker menu
            for l in d.camera.iter().chain(d.join.iter()) {
                let top_half = markers || l.rect[1] < h / 2.0;
                assert!(l.rect[0] > d.score_bar[0] + d.score_bar[2] && top_half, "{at}: {:?} at {:?}, the score bar at {:?}", l.text, l.rect, d.score_bar);
            }
        }
    }
}

/// How many of `frame`'s pixels in `r` are `colour`'s, near enough.
fn count(frame: &Frame, r: [f32; 4], colour: [u8; 4]) -> usize {
    let (x0, y0) = (r[0].max(0.0) as usize, r[1].max(0.0) as usize);
    let (x1, y1) = ((r[2] as usize).min(frame.width), (r[3] as usize).min(frame.height));
    (y0..y1)
        .flat_map(|y| (x0..x1).map(move |x| 3 * (y * frame.width + x)))
        .filter(|&i| (0..3).all(|k| frame.color[i + k].abs_diff(colour[k]) <= 12))
        .count()
}

/// A landed chain shows its total in the land colour, as the original's "2 Stunt Combo Total", a
/// bailed one plays out in the bail colour with its points as they were; neither says LANDED or
/// BAILED, and both go when their play-out is through. The original plays both out in the orange
/// they were (research/oracle.txt, and the filmed playback in the P121 journal).
#[test]
fn a_landed_and_a_bailed_chain_play_out_in_their_colours_without_a_word() {
    let (w, h) = (1920usize, 1080usize);
    let g = gauges(Speedometer::Digital);
    for landed in [true, false] {
        let t0 = Instant::now();
        let mut t = combo_up(t0);
        let end = t0 + Duration::from_millis(800);
        t.update(end, &card(&[], false, if landed { 500.0 } else { 0.0 }), name);
        let colour = if landed { ride_hud::LAND_COLOUR } else { ride_hud::BAIL_COLOUR };
        let p = t.popup(end).expect("the pop-up is still up as it ends");
        assert_eq!(p.outcome, Some(landed));
        assert_eq!(p.colour, colour);
        assert_eq!(p.points, "500");
        assert_eq!(p.mult, if landed { None } else { Some(2) });
        let newest = if landed { "2 Stunt Combo Total" } else { "Trick 7" };
        assert_eq!(p.names.last().map(String::as_str), Some(newest));
        let mut frame = Frame::new(w, h, [0, 0, 0]);
        let mut shown = shown(&g, &[], &[], None);
        shown.offer = None;
        // Looked at once the total has grown in, and a bail as it starts going.
        let look = if landed { end + ride_hud::TIMES[0] } else { end };
        let d = ride_hud::draw(&mut frame, &shown, &t, look);
        let (_, lines) = d.trick.expect("drawn");
        for l in &lines {
            let upper = l.text.to_uppercase();
            assert!(!upper.contains("LANDED") && !upper.contains("BAILED"), "{landed}: says {:?}", l.text);
            // The multiplier keeps its own pale ink, as it has all along the chain.
            if l.text != "x2" {
                assert_eq!(l.colour, colour, "{landed}: {:?}", l.text);
            }
        }
        // The names drawn in that colour.
        let names = lines.iter().find(|l| l.text == newest).expect("the newest name");
        let n = count(&frame, names.rect, colour);
        assert!(n > 50, "{landed}: only {n} pixels of the colour in {:?}", names.rect);
        // A landing holds its total a second, then plays out; a bail plays out at once.
        let held = end + Duration::from_millis(900);
        assert_eq!(t.popup(held).is_some_and(|p| p.alpha > 0.9 && p.scale > 0.9), landed, "{landed}: held");
        let mut later = t.clone();
        later.update(end + ride_hud::TIMES[1] + ride_hud::TIMES[2] + Duration::from_millis(50), &card(&[], false, if landed { 500.0 } else { 0.0 }), name);
        assert!(later.popup(end + ride_hud::TIMES[1] + ride_hud::TIMES[2] + Duration::from_millis(50)).is_none(), "{landed}: still up");
        // On its way out it shrinks, fading, as the original's does.
        let going = end + if landed { ride_hud::TIMES[1] } else { Duration::ZERO } + ride_hud::TIMES[2] / 2;
        let p = t.popup(going).unwrap();
        assert!(near(p.scale, 0.6, 0.05) && near(p.alpha, 0.5, 0.05), "{landed}: {p:?}");
    }
    // A bank flashes the score.
    let t0 = Instant::now();
    let mut t = combo_up(t0);
    t.update(t0 + Duration::from_millis(800), &card(&[], false, 500.0), name);
    let mut out = Vec::new();
    let d = ride_hud::sprites(&mut out, 0, [0.0, 0.0, 1920.0, 1080.0], &shown(&g, &[], &[], None), &t, t0 + Duration::from_millis(900));
    assert!(d.flash);
    let d = ride_hud::sprites(&mut out, 0, [0.0, 0.0, 1920.0, 1080.0], &shown(&g, &[], &[], None), &t, t0 + Duration::from_millis(800) + ride_hud::TIMES[3]);
    assert!(!d.flash && d.score.colour == ride_hud::GREY);
}

/// The new trick grows in from half its size.
#[test]
fn a_new_trick_pops_in() {
    let t0 = Instant::now();
    let t = combo_up(t0);
    let at = t0 + Duration::from_millis(400);
    let p = t.popup(at).unwrap();
    assert!(near(p.newest.0, 0.5, 0.01) && p.newest.1 < 0.2, "{p:?}");
    let p = t.popup(at + ride_hud::TIMES[0]).unwrap();
    assert!(near(p.newest.0, 1.0, 0.01) && near(p.newest.1, 1.0, 0.01), "{p:?}");
}

/// The speedometer: Digital, the default, is the DSEG7 number left of the meter; Analog is the dial
/// with the odometer under it, and no number.
#[test]
fn digital_is_the_dseg7_number_left_of_the_meter_and_analog_the_dial() {
    assert_eq!(Gauges::default().speedometer, Speedometer::Digital);
    let t = Tracker::default();
    let now = Instant::now();
    let base = 7;
    for (w, h) in SIZES {
        let g = gauges(Speedometer::Digital);
        let mut out = Vec::new();
        let d = ride_hud::sprites(&mut out, base, [0.0, 0.0, w, h], &shown(&g, &[], &[], None), &t, now);
        let m = d.meter.unwrap();
        // The digits atlas is the second picture; only the readout uses it.
        let digits: Vec<&Sprite> = out.iter().filter(|s| s.image == Some(base + 1)).collect();
        assert!(digits.len() >= overlay::speed_text(20.0).len(), "{w}x{h}: {} DSEG7 glyphs", digits.len());
        let b = bounds(digits.into_iter());
        assert!(b[2] < m[0], "{w}x{h}: the DSEG7 glyphs {b:?} reach the meter {m:?}");
        assert!(d.dial.is_none());
        let g = gauges(Speedometer::Analog);
        let mut out = Vec::new();
        let d = ride_hud::sprites(&mut out, base, [0.0, 0.0, w, h], &shown(&g, &[], &[], None), &t, now);
        assert!(d.speed.is_none());
        assert!(out.iter().all(|s| s.image != Some(base + 1)), "{w}x{h}: the dial drew DSEG7");
        let (pivot, degrees, odometer) = d.dial.expect("the dial");
        let s = d.scale;
        assert!(near(pivot[0], w - (640.0 - 536.0) * s, 0.01) && near(pivot[1], h - (448.0 - 357.0) * s, 0.01), "{w}x{h}: pivot {pivot:?}");
        assert_eq!(degrees, overlay::needle_degrees(20.0));
        assert_eq!(odometer.as_deref(), Some(overlay::odometer_text(1234.5).as_str()));
        assert!(d.meter.is_some(), "the meter stands by the dial too");
    }
    // The plane has no meter and no odometer.
    let g = Gauges { bike: false, ..gauges(Speedometer::Analog) };
    let mut out = Vec::new();
    let d = ride_hud::sprites(&mut out, 0, [0.0, 0.0, 1920.0, 1080.0], &shown(&g, &[], &[], None), &t, now);
    assert!(d.meter.is_none() && d.dial.unwrap().2.is_none());
}

/// The marker menu follows the selection through every slot and every other player as Left and
/// Right step it, and its hold bar fills over HOLD_MS.
#[test]
fn the_marker_menu_follows_every_slot_and_player_and_its_hold_fills() {
    let riding = [true, true, true];
    let others = Markers::others(0, riding.len(), &riding);
    assert_eq!(others, vec![1, 2]);
    let named: Vec<(usize, Option<String>)> = others.iter().map(|&s| (s, (s == 1).then(|| "Ann".to_string()))).collect();
    let g = gauges(Speedometer::Digital);
    let t = Tracker::default();
    let now = Instant::now();
    let mut seen = Vec::new();
    // The spawn first (P135), then the slots and the players.
    for at in std::iter::once(game_sim::markers::SPAWN).chain(0..(SLOTS + others.len()) as u8) {
        let m = Markers { at, ..Markers::default() };
        let pick = m.pick_among(0, &riding);
        seen.push(pick);
        let mut out = Vec::new();
        let d = ride_hud::sprites(&mut out, 0, [0.0, 0.0, 3840.0, 2160.0], &shown(&g, &[], &[], Some(panel(pick, named.clone(), 0))), &t, now);
        let p = d.markers.unwrap();
        assert_eq!(p.slots.len(), SLOTS);
        assert_eq!(p.players.iter().map(|q| q.0).collect::<Vec<_>>(), others);
        let spawn = p.spawn.2.then_some(Pick::Spawn);
        let slots = p.slots.iter().enumerate().filter(|s| s.1.2).map(|s| Pick::Slot(s.0));
        let lit: Vec<Pick> = spawn.into_iter().chain(slots).chain(p.players.iter().filter(|q| q.1).map(|q| Pick::Player(q.0))).collect();
        assert_eq!(lit, vec![pick], "at {at}");
        let filled: Vec<bool> = p.slots.iter().map(|s| s.3).collect();
        assert_eq!(filled, [true, false, true, false, false]);
        let want = match pick {
            Pick::Spawn => "Spawn".into(),
            Pick::Slot(s) => format!("Marker {} {}", s + 1, if [0, 2].contains(&s) { "set" } else { "empty" }),
            Pick::Player(1) => "to Ann P2".into(),
            Pick::Player(s) => format!("to P{}", s + 1),
            Pick::More => unreachable!("no + with two slots empty"),
        };
        assert_eq!(p.label, want);
        // The selected slot is grown.
        if let Pick::Slot(s) = pick {
            let r = p.slots[s].1;
            assert!(p.slots.iter().enumerate().all(|(i, o)| i == s || o.1 < r));
            assert!(p.spawn.1 < r);
        }
        // The spawn is drawn apart, left of the slots by more than they are apart.
        let step = p.slots[1].0[0] - p.slots[0].0[0];
        assert!(p.slots[0].0[0] - p.spawn.0[0] > step, "the spawn set apart");
    }
    let want: Vec<Pick> = std::iter::once(Pick::Spawn).chain((0..SLOTS).map(Pick::Slot)).chain(others.iter().map(|&s| Pick::Player(s))).collect();
    assert_eq!(seen, want, "every slot and player, in order");
    for (holding, k, fired) in [(0, 0.0, false), (HOLD_MS / 4, 0.25, false), (HOLD_MS / 2, 0.5, false), (HOLD_MS, 1.0, true), (HOLD_MS * 3, 1.0, true)] {
        let mut out = Vec::new();
        let d = ride_hud::sprites(&mut out, 0, [0.0, 0.0, 1920.0, 1080.0], &shown(&g, &[], &[], Some(panel(Pick::Slot(0), vec![], holding))), &t, now);
        let p = d.markers.unwrap();
        assert!(near(p.hold, k, 1e-6) && p.fired == fired, "{holding} ms: {} {}", p.hold, p.fired);
    }
}

/// The camera toast shows a change of preset, not the ride's first.
#[test]
fn a_camera_change_toasts() {
    let g = gauges(Speedometer::Digital);
    let mut t = Tracker::default();
    let t0 = Instant::now();
    t.note_camera(t0, "Chase");
    let mut out = Vec::new();
    assert!(ride_hud::sprites(&mut out, 0, [0.0, 0.0, 1920.0, 1080.0], &shown(&g, &[], &[], None), &t, t0).camera.is_none());
    t.note_camera(t0, "Original");
    let d = ride_hud::sprites(&mut out, 0, [0.0, 0.0, 1920.0, 1080.0], &shown(&g, &[], &[], None), &t, t0);
    let c = d.camera.expect("the toast");
    assert_eq!(c.text, "Original");
    assert!(c.rect[0] > 960.0 && c.rect[1] < 200.0, "{:?}", c.rect);
    assert!(ride_hud::sprites(&mut out, 0, [0.0, 0.0, 1920.0, 1080.0], &shown(&g, &[], &[], None), &t, t0 + ride_hud::TIMES[4]).camera.is_none());
}

/// The overlay's default is the ride HUD, first of the two left since P170 (HUD and None); a file
/// that says `original` or `debug`, or P36's `on` or `off`, takes the ride HUD.
#[test]
fn the_ride_hud_is_the_default_and_old_files_move_to_it_once() {
    assert_eq!(Overlay::default(), Overlay::Hud);
    assert_eq!(Overlay::ALL, [Overlay::Hud, Overlay::None]);
    assert_eq!(Overlay::CHOICES, Overlay::ALL);
    assert_eq!(Overlay::Hud.word(), "hud");
    assert_eq!(Settings::default().overlay, Overlay::Hud);
    assert_eq!(Settings::parse("name = Rider\noverlay = original\n").overlay, Overlay::Hud);
    // And a file P121 wrote with its `hud = 1` beside the original's, which kept it then.
    assert_eq!(Settings::parse("overlay = original\nhud = 1\n").overlay, Overlay::Hud);
    for o in Overlay::CHOICES {
        let s = Settings { overlay: o, ..Settings::default() };
        assert_eq!(Settings::parse(&s.text()).overlay, o, "{o:?} written since");
        // Saved again, it stays.
        assert_eq!(Settings::parse(&Settings::parse(&s.text()).text()).overlay, o);
    }
    for (word, o) in [("debug", Overlay::Hud), ("on", Overlay::Hud), ("off", Overlay::Hud), ("none", Overlay::None), ("hud", Overlay::Hud)] {
        assert_eq!(Settings::parse(&format!("overlay = {word}\n")).overlay, o);
    }
}

/// How soft the edges of `colour`'s type on black in `frame` within `r` are: of the pixels part way
/// between, the share with no near-full and no near-empty pixel both among their eight neighbours
/// and themselves (tests/menu.rs's measure). An edge a pixel wide has nearly none.
fn soft_share(frame: &Frame, r: [f32; 4], full: u8) -> (f64, usize) {
    let at = |x: usize, y: usize| frame.color[(y * frame.width + x) * 3 + 1];
    let (hi, lo) = ((full as f32 * 0.9) as u8, (full as f32 * 0.1) as u8);
    let (x0, y0, x1, y1) = (r[0] as usize - 2, r[1] as usize - 2, r[2] as usize + 2, r[3] as usize + 2);
    let (mut partial, mut soft) = (0usize, 0usize);
    for y in y0..y1 {
        for x in x0..x1 {
            let v = at(x, y);
            if v <= lo || v >= hi {
                continue;
            }
            partial += 1;
            let (mut f, mut e) = (false, false);
            for dy in 0..3 {
                for dx in 0..3 {
                    let n = at(x + dx - 1, y + dy - 1);
                    f |= n >= hi;
                    e |= n <= lo;
                }
            }
            if !(f && e) {
                soft += 1;
            }
        }
    }
    (soft as f64 / partial.max(1) as f64, partial)
}

/// The type is sharp at 4K: the score's number and the DSEG7 readout step from the ground to
/// their ink within a pixel, on the software path that rasters the GPU's own sprites.
#[test]
fn text_edges_are_a_pixel_at_4k() {
    let g = Gauges { preload: None, bike: false, ..gauges(Speedometer::Digital) };
    let mut frame = Frame::new(3840, 2160, [0, 0, 0]);
    let mut shown = shown(&g, &[], &[], None);
    (shown.minimap, shown.offer, shown.speed) = (false, None, 40.0);
    let d = ride_hud::draw(&mut frame, &shown, &Tracker::default(), Instant::now());
    for (what, r, full) in [("score", d.score.rect, ride_hud::GREY[1]), ("readout", d.speed.unwrap().rect, 255)] {
        let (share, partial) = soft_share(&frame, r, full);
        assert!(partial > 20, "{what}: {partial} edge pixels in {r:?}");
        assert!(share < 0.1, "{what}: {:.0}% of {partial} edge pixels are more than a pixel from ink and ground", share * 100.0);
    }
}

/// A PNG the shell wrote, back to its RGB pixels: its rows are filter 0 in zlib stored blocks
/// (tests/hud.rs's reader).
fn read_png(path: &Path) -> (usize, usize, Vec<u8>) {
    let png = std::fs::read(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let be = |at: usize| u32::from_be_bytes(png[at..at + 4].try_into().unwrap()) as usize;
    let (mut at, mut size, mut idat) = (8, (0, 0), Vec::new());
    while at + 8 <= png.len() {
        let (len, tag) = (be(at), &png[at + 4..at + 8]);
        let data = &png[at + 8..at + 8 + len];
        match tag {
            b"IHDR" => size = (be(at + 8), be(at + 12)),
            b"IDAT" => idat.extend_from_slice(data),
            _ => {}
        }
        at += 12 + len;
    }
    let mut raw = Vec::new();
    let mut i = 2;
    loop {
        let last = idat[i] & 1 != 0;
        let n = u16::from_le_bytes([idat[i + 1], idat[i + 2]]) as usize;
        raw.extend_from_slice(&idat[i + 5..i + 5 + n]);
        i += 5 + n;
        if last {
            break;
        }
    }
    let (w, h) = size;
    let rgb = (0..h).flat_map(|y| raw[y * (1 + 3 * w) + 1..(y + 1) * (1 + 3 * w)].to_vec()).collect();
    (w, h, rgb)
}

/// The shell's first frame of a ride with these arguments, or `None` with no disc.
///
/// K80, as K46 did for tests/hud.rs: each run has a store of its own (a `kit.toml` naming a link to
/// the disc), so no `settings.txt`, `controls.txt` or mods beside the checkout's disc decide it, and
/// rides `--steady-clock`, so its two pictures are two sixtieths of a second of ride however long a
/// loaded machine took over them.
fn first_frame(name: &str, args: &[&str]) -> Option<Vec<u8>> {
    if let Err(e) = game_render::disc::Disc::open_configured() {
        eprintln!("skipped: {e}");
        return None;
    }
    let iso = game_render::disc::Disc::configured_path().expect("an opened disc has a path");
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("p121-{name}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("kit.toml"), "[game]\niso = \"disc.iso\"\n").unwrap();
    std::os::unix::fs::symlink(&iso, dir.join("disc.iso")).unwrap();
    let shot: PathBuf = dir.join("shot.png");
    let out = Command::new(env!("CARGO_BIN_EXE_openmx"))
        .current_dir(&dir)
        .args(["--headless", "--steady-clock", "--size", "640x448", "--frames", "2"])
        .args(args)
        .arg("--shot")
        .arg(&shot)
        .output()
        .expect("the shell runs");
    let said = String::from_utf8_lossy(&out.stdout);
    assert!(out.status.success(), "{name}: the shell failed: {}\n{said}", String::from_utf8_lossy(&out.stderr));
    let (w, h, rgb) = read_png(&shot);
    assert_eq!((w, h), (640, 448), "{name}");
    Some(rgb)
}

/// How many of a 640x448 box's pixels the two frames have apart.
fn apart(a: &[u8], b: &[u8], (x0, y0, x1, y1): (usize, usize, usize, usize)) -> usize {
    (y0..y1)
        .flat_map(|y| (x0..x1).map(move |x| 3 * (y * 640 + x)))
        .filter(|&i| (0..3).any(|k| a[i + k].abs_diff(b[i + k]) > 24))
        .count()
}

/// The shell draws each `--overlay` as its own on either renderer: the ride HUD's score bar, and
/// nothing for `none` — the frame the HUD is told from. (`original` and `debug` are refused since
/// P170, tests/hud.rs.)
#[test]
fn each_overlay_draws_its_own() {
    const SCORE: (usize, usize, usize, usize) = (14, 25, 182, 46);
    const METER: (usize, usize, usize, usize) = (599, 314, 619, 399);
    for renderer in ["software", "gpu"] {
        let run = |o: &str| first_frame(&format!("{renderer}-{o}"), &["--renderer", renderer, "--overlay", o]);
        let Some(none) = run("none") else { return };
        let hud = run("hud").unwrap();
        let whole = (0, 0, 640, 448);
        assert!(apart(&hud, &none, whole) > 500, "{renderer}: --overlay hud drew nothing");
        // The ride HUD's score bar and meter where the layout puts them.
        let area = |b: (usize, usize, usize, usize)| (b.2 - b.0) * (b.3 - b.1);
        for (part, b) in [("score bar", SCORE), ("meter", METER)] {
            let n = apart(&hud, &none, b);
            assert!(n * 4 > area(b), "{renderer}: only {n} of the {part}'s {} pixels drawn", area(b));
        }
    }
}

/// The settings' HUD scale and Minimap (V52) reach the ride HUD: at 150 every piece grows about its
/// own corner, and with the minimap off the radar goes while the rest stays.
#[test]
fn the_hud_scale_and_the_minimap_setting_reach_the_ride_hud() {
    let t0 = Instant::now();
    let tracker = combo_up(t0);
    let now = t0 + Duration::from_millis(500);
    let g = gauges(Speedometer::Digital);
    let (w, h) = (1920.0, 1080.0);
    let mut shown = shown(&g, &[], &[], None);
    let mut out = Vec::new();
    let one = ride_hud::sprites(&mut out, 0, [0.0, 0.0, w, h], &shown, &tracker, now);
    shown.scale = 1.5;
    let big = ride_hud::sprites(&mut out, 0, [0.0, 0.0, w, h], &shown, &tracker, now);
    assert!(near(big.scale, one.scale * 1.5, 1e-4), "{} vs {}", big.scale, one.scale);
    assert!(near(big.score_bar[2], one.score_bar[2] * 1.5, 0.01) && near(big.score_bar[0], one.score_bar[0] * 1.5, 0.01));
    let (m1, m2) = (one.meter.unwrap(), big.meter.unwrap());
    assert!(near(w - m2[0], (w - m1[0]) * 1.5, 0.01), "the meter grows from the bottom right: {m1:?} {m2:?}");
    shown.scale = 1.0;
    shown.minimap = false;
    let off = ride_hud::sprites(&mut out, 0, [0.0, 0.0, w, h], &shown, &tracker, now);
    assert!(off.radar.is_none() && one.radar.is_some());
    assert!(off.meter.is_some() && off.trick.is_some());
}

/// A chain of `ids` built up one trick at a time from `t0`, 400 ms apart, named as the stunt table
/// would: 24 the backflip, 2 the can-can.
fn chain(t0: Instant, ids: &[u8]) -> (Tracker, Instant) {
    let named = |id: u8| match id {
        24 => "Backflip".to_string(),
        2 => "Can Can".to_string(),
        id => name(id),
    };
    let mut t = Tracker::default();
    t.update(t0, &card(&[], false, 0.0), named);
    let mut at = t0;
    for k in 1..=ids.len() {
        at = t0 + Duration::from_millis(400 * k as u64);
        t.update(at, &card(&ids[..k], true, 0.0), named);
    }
    (t, at)
}

/// The names drawn on the pop-up's chain line, the points and the multiplier left out.
fn drawn_names(t: &Tracker, at: Instant) -> Vec<String> {
    let g = gauges(Speedometer::Digital);
    let mut frame = Frame::new(1920, 1080, [0, 0, 0]);
    let mut shown = shown(&g, &[], &[], None);
    shown.offer = None;
    let d = ride_hud::draw(&mut frame, &shown, t, at);
    let (p, lines) = d.trick.expect("drawn");
    lines.iter().map(|l| l.text.clone()).filter(|l| *l != p.points && !l.starts_with('x')).collect()
}

/// P140: a trick done again straight after itself reads `Backflip x2`, not `Backflip + Backflip`;
/// the latest-three window counts the folded entries, the multiplier still counts every trick, and
/// a run broken by another trick keeps its order.
#[test]
fn a_repeated_trick_reads_with_its_count() {
    let t0 = Instant::now();
    let cases: [(&[u8], &[&str], usize); 6] = [
        (&[24, 24], &["Backflip x2"], 2),
        (&[24, 24, 24, 2], &["Backflip x3", "Can Can"], 4),
        (&[24, 2, 24], &["Backflip", "Can Can", "Backflip"], 3),
        (&[3, 7, 24], &["Trick 3", "Trick 7", "Backflip"], 3),
        (&[2, 24, 24, 3, 3, 3, 7], &["…", "Backflip x2", "Trick 3 x3", "Trick 7"], 7),
        (&[24], &["Backflip"], 1),
    ];
    for (ids, want, mult) in cases {
        let (t, at) = chain(t0, ids);
        let p = t.popup(at).unwrap();
        let entries: Vec<&str> = want.iter().copied().filter(|w| *w != "…").collect();
        assert_eq!(p.names.iter().rev().take(entries.len()).rev().collect::<Vec<_>>(), entries, "{ids:?}");
        assert_eq!(p.mult, (mult >= 2).then_some(mult), "{ids:?}");
        assert_eq!(drawn_names(&t, at + Duration::from_millis(500)), *want, "{ids:?}");
    }
    assert_eq!(ride_hud::folded(&["A".into(), "A".into(), "B".into(), "A".into()]), ["A x2", "B", "A"]);
    // The count grows in as a new name does: the second backflip pops the folded entry.
    let (t, at) = chain(t0, &[24, 24]);
    let p = t.popup(at).unwrap();
    assert!(near(p.newest.0, 0.5, 0.01), "{p:?}");
    // A bailed run plays out still folded.
    let mut t = t;
    let end = at + Duration::from_millis(300);
    t.update(end, &card(&[], false, 0.0), name);
    assert_eq!(t.popup(end).unwrap().names, ["Backflip x2"]);
}

/// More markers (P139): with every slot set the row ends in a +; at 64 slots, at 1080p, 720p and
/// in split views, the panel stops an EM short of the score bar and scrolls, the selected slot, +
/// or player always drawn inside it and an arrow on each side with more off it.
#[test]
fn sixty_four_markers_scroll_short_of_the_score_bar_with_the_selection_in_view() {
    use game_sim::markers::MAX_SLOTS;
    let g = gauges(Speedometer::Digital);
    let t = Tracker::default();
    let now = Instant::now();
    let others: Vec<(usize, Option<String>)> = vec![(1, Some("Ann".into())), (2, None), (3, None)];
    let views = [[0.0, 0.0, 1920.0, 1080.0], [0.0, 0.0, 1280.0, 720.0], [960.0, 0.0, 960.0, 1080.0], [0.0, 540.0, 960.0, 540.0], [480.0, 0.0, 480.0, 540.0]];
    for view in views {
        for n in [SLOTS, 6, 40, MAX_SLOTS - 1, MAX_SLOTS] {
            let more = n < MAX_SLOTS;
            let mut picks: Vec<Pick> = [0, 1, n / 2, n - 2, n - 1].into_iter().map(Pick::Slot).collect();
            picks.extend(more.then_some(Pick::More));
            picks.extend([Pick::Player(1), Pick::Player(3)]);
            for pick in picks {
                let p = Panel { pick, filled: vec![true; n], home: false, cleared: false, others: others.clone(), holding: 0, machine: "Bike".into() };
                let mut out = Vec::new();
                let d = ride_hud::sprites(&mut out, 0, view, &shown(&g, &[], &[], Some(p)), &t, now);
                let m = d.markers.unwrap();
                let at = format!("{view:?} {n} slots, {pick:?}");
                let gap = m.rect[0] - (d.score_bar[0] + d.score_bar[2]);
                assert!(gap >= 448.0 / 45.0 * d.scale - 0.01, "{at}: the panel {:?} is {gap} px from the score bar", m.rect);
                assert!(m.rect[0] + m.rect[2] <= view[0] + view[2] + 0.5, "{at}: past the view {:?}", m.rect);
                let inside = |l: f32, r: f32| l >= m.rect[0] - 0.5 && r <= m.rect[0] + m.rect[2] + 0.5;
                match pick {
                    Pick::Slot(s) => {
                        let i = s.checked_sub(m.first).filter(|&i| i < m.slots.len()).unwrap_or_else(|| panic!("{at}: slot not drawn, first {}", m.first));
                        let (c, r, sel, set) = m.slots[i];
                        assert!(sel && set, "{at}");
                        assert!(inside(c[0] - r, c[0] + r), "{at}: slot at {c:?} r {r} outside {:?}", m.rect);
                        assert_eq!(m.slots.iter().filter(|q| q.2).count(), 1, "{at}");
                    }
                    Pick::More => {
                        let (c, r, sel) = m.more.unwrap_or_else(|| panic!("{at}: no + drawn"));
                        assert!(sel && inside(c[0] - r, c[0] + r), "{at}: + at {c:?} outside {:?}", m.rect);
                        assert_eq!(m.label, format!("Marker {} new", n + 1), "{at}");
                    }
                    Pick::Player(s) => {
                        let q = m.players.iter().find(|q| q.0 == s).unwrap_or_else(|| panic!("{at}: pill not drawn"));
                        assert!(q.1 && inside(q.2[0], q.2[0] + q.2[2]), "{at}: pill {:?} outside {:?}", q.2, m.rect);
                    }
                    Pick::Spawn => unreachable!("no spawn among the picks"),
                }
                if !more {
                    assert!(m.more.is_none(), "{at}: a + at 64");
                }
                if n == SLOTS {
                    assert!(m.first == 0 && m.slots.len() == SLOTS && m.arrows == [false; 2], "{at}: five slots scrolled");
                }
                assert_eq!(m.arrows[0], m.first > 0, "{at}: left arrow");
                let shown_all = m.first + m.slots.len() == n && (!more || m.more.is_some()) && m.players.len() == others.len();
                if n == MAX_SLOTS {
                    assert!(m.arrows[0] || m.arrows[1], "{at}: 64 slots and no arrow");
                }
                if m.first == 0 && shown_all {
                    assert_eq!(m.arrows, [false; 2], "{at}");
                }
            }
        }
    }
}

/// MD42, MD46: the radar names the map the rider is on and the map each way by its compass letter,
/// all inside the disc — at 1080p and 4K, facing each way: every label's box in the disc, the map's
/// name centred under the arrow, each neighbour's nearer its own letter than any other, no two on
/// each other or on the arrow; and a rider walked across a world's tile edge sees the name and the
/// neighbours change.
#[test]
fn the_radar_names_the_map_underfoot_and_the_map_each_way() {
    let t0 = Instant::now();
    let tracker = Tracker::default();
    let g = gauges(Speedometer::Digital);
    let mut out = Vec::new();
    let dist = |a: [f32; 2], b: [f32; 2]| ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt();
    let middle = |r: [f32; 4]| [(r[0] + r[2]) / 2.0, (r[1] + r[3]) / 2.0];
    let meets = |a: [f32; 4], b: [f32; 4]| a[0] < b[2] && b[0] < a[2] && a[1] < b[3] && b[1] < a[3];
    for (w, h) in SIZES {
        for k in 0..16 {
            let a = k as f32 * std::f32::consts::TAU / 16.0;
            let mut s = shown(&g, &[], &[], None);
            s.forward = [a.sin(), a.cos()];
            s.map = Some("Dallas");
            s.around = [Some("Norfolk"), Some("Bridgeport"), None, Some("MD42 Long Quarry Name")];
            let d = ride_hud::sprites(&mut out, 0, [0.0, 0.0, w, h], &s, &tracker, t0);
            let at = format!("{w}x{h} facing {k}/16");
            let (c, r) = d.radar.unwrap();
            let map = d.map.clone().unwrap_or_else(|| panic!("{at}: no map name"));
            assert_eq!(map.text, "Dallas");
            assert!(near(middle(map.rect)[0], c[0], 1.0), "{at}: map name {:?} not centred on {c:?}", map.rect);
            assert!(map.rect[1] > c[1], "{at}: map name {:?} not under the arrow", map.rect);
            let in_disc = |b: [f32; 4]| [[b[0], b[1]], [b[2], b[1]], [b[0], b[3]], [b[2], b[3]]].iter().all(|&p| dist(p, c) <= r);
            assert!(in_disc(map.rect), "{at}: map name {:?} outside the radar {c:?} r {r}", map.rect);
            let letters: Vec<char> = d.around.iter().map(|(l, _)| *l).collect();
            assert_eq!(letters, ['N', 'E', 'W'], "{at}");
            let mut placed = vec![map.rect];
            for (l, line) in &d.around {
                let want = s.around[['N', 'E', 'S', 'W'].iter().position(|x| x == l).unwrap()].unwrap();
                let shorter = line.text.strip_suffix('.').is_some_and(|t| want.starts_with(t.trim_end()));
                assert!(line.text == want || shorter, "{at}: {l} says {:?}, not {want:?}", line.text);
                assert!(in_disc(line.rect), "{at}: {l}'s {:?} outside the radar {c:?} r {r}", line.rect);
                let m = middle(line.rect);
                let own = d.compass.iter().find(|x| x.0 == *l).unwrap().1;
                for other in d.compass.iter().filter(|x| x.0 != *l) {
                    assert!(dist(m, own) < dist(m, other.1), "{at}: {l}'s {:?} nearer {}", line.rect, other.0);
                }
                assert!(dist(m, c) > r * 0.5, "{at}: {l}'s {:?} not by the rim", line.rect);
                for p in &placed {
                    assert!(!meets(line.rect, *p), "{at}: {l}'s {:?} on {p:?}", line.rect);
                }
                placed.push(line.rect);
            }
            // The player's arrow, ±12 radar units of 86 about the middle, is clear of every label.
            let u = r / 86.0;
            let arrow = [c[0] - 6.0 * u, c[1] - 12.0 * u, c[0] + 6.0 * u, c[1] + 8.0 * u];
            for p in &placed {
                assert!(!meets(arrow, *p), "{at}: {p:?} on the arrow");
            }
        }
    }

    // A world of four maps in a square: crossing from the south-west map's east edge.
    let maps = hud::MapNames {
        maps: vec![
            ([0.0, 0.0, 100.0, 100.0], "SW".into()),
            ([120.0, 0.0, 220.0, 100.0], "SE".into()),
            ([0.0, 120.0, 100.0, 220.0], "NW".into()),
            ([120.0, 120.0, 220.0, 220.0], "NE".into()),
        ],
    };
    let mut seen = Vec::new();
    for x in (50..=170).step_by(10) {
        let own = [x as f32, 50.0];
        let (map, around) = maps.around(own);
        let mut s = shown(&g, &[], &[], None);
        s.own = own;
        s.map = map;
        s.around = around;
        let d = ride_hud::sprites(&mut out, 0, [0.0, 0.0, 1920.0, 1080.0], &s, &tracker, t0);
        let named: Vec<(char, String)> = d.around.iter().map(|(l, line)| (*l, line.text.clone())).collect();
        seen.push((x, d.map.unwrap().text, named));
    }
    let on_sw = seen.iter().filter(|s| s.1 == "SW").count();
    assert!(seen[..on_sw].iter().all(|s| s.1 == "SW") && seen[on_sw..].iter().all(|s| s.1 == "SE"), "{seen:?}");
    assert_eq!(seen[0].2, [('N', "NW".to_string()), ('E', "SE".to_string())]);
    assert_eq!(seen.last().unwrap().2, [('N', "NE".to_string()), ('W', "SW".to_string())]);
    // The name changes in the join, at its middle.
    assert_eq!(seen[on_sw].0, 120, "{seen:?}");
}

/// MD46: on a wrapped world the label at a wrapped edge names the map across the seam — the first
/// over it — and an edge on an axis that does not wrap stays blank; drawn, every name is in the disc.
#[test]
fn a_wrapped_edge_names_the_map_across_the_seam() {
    let t0 = Instant::now();
    let tracker = Tracker::default();
    let g = gauges(Speedometer::Digital);
    let mut out = Vec::new();
    // Three maps in a row along x, a 100-foot seam join past the last; x wraps, z does not.
    let maps = hud::MapNames {
        maps: vec![([0.0, 0.0, 500.0, 500.0], "West".into()), ([500.0, 0.0, 1000.0, 500.0], "Middle".into()), ([1000.0, 0.0, 1500.0, 500.0], "East".into())],
    };
    let wrap = game_render::wrap::Wrap::of([true, false], [1600.0, 500.0]);
    let mut named = |at: [f32; 2], wrap| {
        let (map, around) = maps.around_in(at, wrap);
        let mut s = shown(&g, &[], &[], None);
        s.own = at;
        s.map = map;
        s.around = around;
        let d = ride_hud::sprites(&mut out, 0, [0.0, 0.0, 1920.0, 1080.0], &s, &tracker, t0);
        let (c, r) = d.radar.unwrap();
        let lines: Vec<&ride_hud::Line> = d.map.iter().chain(d.around.iter().map(|(_, l)| l)).collect();
        for l in &lines {
            let b = l.rect;
            for p in [[b[0], b[1]], [b[2], b[1]], [b[0], b[3]], [b[2], b[3]]] {
                assert!(((p[0] - c[0]).powi(2) + (p[1] - c[1]).powi(2)).sqrt() <= r, "{:?} {b:?} outside the radar", l.text);
            }
        }
        let ways: Vec<(char, String)> = d.around.iter().map(|(k, l)| (*k, l.text.clone())).collect();
        (d.map.unwrap().text, ways)
    };
    let east = |s: &str| ('E', s.to_string());
    let west = |s: &str| ('W', s.to_string());
    // The west edge's tile: east is Middle, west across the seam is East; nothing north or south.
    assert_eq!(named([100.0, 250.0], wrap), ("West".to_string(), vec![east("Middle"), west("East")]));
    assert_eq!(named([1400.0, 250.0], wrap), ("East".to_string(), vec![east("West"), west("Middle")]));
    // Unwrapped, the world's edges are blank.
    assert_eq!(named([100.0, 250.0], None), ("West".to_string(), vec![east("Middle")]));
    assert_eq!(named([1400.0, 250.0], None), ("East".to_string(), vec![west("Middle")]));
}


/// P234: a lone track, a disc one or a mod, names no map: its MapNames are empty, so the radar
/// draws no name under the arrow and none at the rim, wherever the rider is.
#[test]
fn a_lone_track_names_no_map_under_the_arrow() {
    let t0 = Instant::now();
    let tracker = Tracker::default();
    let g = gauges(Speedometer::Digital);
    let mut out = Vec::new();
    let lone = hud::MapNames::default();
    for own in [[0.0, 0.0], [-1.0e6, 3.0e6], [2500.0, -800.0]] {
        let (map, around) = lone.around(own);
        assert_eq!((map, around), (None, [None; 4]));
        let mut s = shown(&g, &[], &[], None);
        s.own = own;
        s.map = map;
        s.around = around;
        let d = ride_hud::sprites(&mut out, 0, [0.0, 0.0, 1920.0, 1080.0], &s, &tracker, t0);
        assert!(d.radar.is_some(), "the radar is still drawn");
        assert!(d.map.is_none(), "{own:?}: {:?} named under the arrow", d.map.map(|l| l.text));
        assert!(d.around.is_empty(), "{own:?}: rim names {:?}", d.around.iter().map(|(_, l)| l.text.clone()).collect::<Vec<_>>());
    }
}


/// P182: a wrecked ride's HUD speed is 0. The original's readout drops to 0 on the wreck and stays
/// there until the put-back (S109's run2.mp4, 29.6–33.6 s); the camera's target block follows the
/// tumbling wreck body at 30 ft/s, and the speedometer must not read it.
#[test]
fn a_wrecked_rides_hud_speed_is_0() {
    let mut bike = game_sim::wreck_bike::WreckBike::default();
    bike.body.velocity = ps2_float::Vf::new(0.0, 0.0, 30.0, 1.0);
    let crash = game_sim::ride::Crash {
        reason: game_sim::trick::Wreck::THROWN,
        hit: None,
        throw: Default::default(),
        clock: F::ZERO,
        holding: false,
        throwing: F::ZERO,
        bike,
        origin: ps2_float::Vf::new(0.0, 0.0, 0.0, 1.0),
        rider: ps2_float::Vf::new(0.0, 0.0, 0.0, 1.0),
        rider_vel: ps2_float::Vf::ZERO,
        landed: false,
        ground: F::ZERO,
        resting: false,
        facing: ps2_float::Vf::new(0.0, 0.0, 1.0, 0.0),
    };
    let me = chase::wrecked(&crash);
    assert!(me.speed.0 > 29.0, "the wreck target moves: {}", me.speed.0);
    let now = Instant::now();
    for speedometer in [Speedometer::Digital, Speedometer::Analog] {
        let g = gauges(speedometer);
        let mut shown = shown(&g, &[], &[], None);
        shown.speed = ride_hud::speed_shown(me.speed.0, true);
        let mut out = Vec::new();
        let d = ride_hud::sprites(&mut out, 0, [0.0, 0.0, 1920.0, 1080.0], &shown, &Tracker::default(), now);
        if speedometer == Speedometer::Digital {
            assert_eq!(d.speed.expect("the digital readout").text, "0");
        }
        assert_eq!(overlay::needle_degrees(shown.speed), overlay::needle_degrees(0.0));
    }
    // Riding, the readout is the ridden speed.
    assert_eq!(ride_hud::speed_shown(20.0, false), 20.0);
    assert_eq!(overlay::speed_text(ride_hud::speed_shown(20.0, false)), overlay::speed_text(20.0));
}

/// P243: a chain whose bank is waiting out the crash lockout is neither landed nor bailed yet — it
/// stays up as it was — and plays out bailed when a crash takes the bank, landed when it goes on.
#[test]
fn a_chain_waiting_out_the_crash_lockout_plays_out_as_the_crash_decides() {
    for crashed in [false, true] {
        let t0 = Instant::now();
        let mut t = combo_up(t0);
        let end = t0 + Duration::from_millis(800);
        let waiting = Score { pending: F(500.0), settling: F(0.5), lockout: true, ..card(&[], false, 0.0) };
        t.update(end, &waiting, name);
        let p = t.popup(end).expect("the pop-up is up while the bank waits");
        assert_eq!(p.outcome, None, "{crashed}: decided before the lockout was out");
        let after = end + Duration::from_millis(500);
        t.update(after, &Score { lockout: true, ..card(&[], false, if crashed { 0.0 } else { 500.0 }) }, name);
        let p = t.popup(after).expect("the pop-up plays out");
        assert_eq!(p.outcome, Some(!crashed), "{crashed}: the crash is not what the pop-up shows");
    }
}

/// P323: with the touch pad up the meters stand in the top right directly under the Show FPS line,
/// their right edge under its right and their top a hair under its bottom, clear of it, and up in its place, their top at its top,
/// when it is off; on the page's phones and an iPhone's inset frame alike. With no pad they are where
/// they were, fps or not.
#[test]
fn with_the_touch_pad_up_the_meters_sit_under_the_fps_line() {
    let t = Tracker::default();
    let now = Instant::now();
    for (w, h) in [(844.0, 390.0), (932.0, 430.0), (1180.0, 820.0), (734.0, 393.0)] {
        let pad = menu::touch_room::Room { window: (w, h), frame: (w, h) };
        let view = [0.0, 0.0, w, h];
        let line = ride_hud::fps_line((w, h), 1.0);
        for style in [Speedometer::Digital, Speedometer::Analog] {
            let at = format!("{w}x{h} {style:?}");
            let g = gauges(style);
            let mut sh = shown(&g, &[], &[], None);
            (sh.offer, sh.minimap) = (None, false);
            let mut tops = Vec::new();
            for fps in [true, false] {
                sh.fps = fps;
                let mut out = Vec::new();
                let d = ride_hud::sprites_clear_of(&mut out, 0, view, Some(pad), &sh, &t, now);
                let mut plain = Vec::new();
                ride_hud::sprites_clear_of(&mut plain, 0, view, Some(pad), &Shown { fps: !fps, ..sh.clone() }, &t, now);
                let moved: Vec<&Sprite> = out.iter().zip(&plain).filter(|(a, b)| a.corners != b.corners).map(|(a, _)| a).collect();
                let b = bounds(moved.iter().copied());
                assert!(b[0] > w / 2.0 && b[3] < h / 2.0, "{at} fps {fps}: the meters at {b:?} not top right");
                assert!((b[2] - line[2]).abs() < 0.03 * w, "{at} fps {fps}: the meters' right {} not under the fps line's {}", b[2], line[2]);
                if fps {
                    assert!(b[1] >= line[3] && b[1] - line[3] <= 0.02 * h, "{at}: the meters' top {} not just under the fps line's bottom {}", b[1], line[3]);
                } else {
                    assert!((b[1] - line[1]).abs() < 0.5, "{at}: the meters' top {} not at the fps line's top {}", b[1], line[1]);
                }
                assert!(d.meter.is_some(), "{at}");
                tops.push(b[1]);
            }
            assert!(tops[1] < tops[0], "{at}: the meters did not move up with the fps line off");
            // no pad: fps or not, as they always were
            let (mut on, mut off) = (Vec::new(), Vec::new());
            ride_hud::sprites_clear_of(&mut on, 0, view, None, &Shown { fps: true, ..sh.clone() }, &t, now);
            ride_hud::sprites_clear_of(&mut off, 0, view, None, &Shown { fps: false, ..sh.clone() }, &t, now);
            assert_eq!(format!("{on:?}"), format!("{off:?}"), "{at}: the fps line moved the desktop HUD");
        }
    }
}

/// P328: the race's flags. A lap counted on the view's card waves white as the last lap starts and
/// checkered as the laps are run, for 4 s each, as the original's race overlay does
/// (`racingoverlays.lyt`'s `WhiteFlag` / `CheckerFlag`, seen in PCSX2 on sx01); earlier laps wave
/// none, and the flag stands under the lap and place, drawn white or checkered.
#[test]
fn the_last_lap_waves_white_and_the_finish_checkered() {
    let t0 = Instant::now();
    let g = gauges(Speedometer::Digital);
    let race = |run: u32| ride_hud::RaceShown { lap: Some((run + 1).min(3)), laps: 3, place: Some(2), riders: 4, run, board: None, warning: None, off: None };
    let mut t = Tracker::default();
    t.note_race(t0, Some(&race(0)));
    assert_eq!(t.race_flag(t0), None, "no flag at the start");
    t.note_race(t0, Some(&race(1)));
    assert_eq!(t.race_flag(t0), None, "the first lap counted waves nothing of three");
    let white = t0 + Duration::from_secs(60);
    t.note_race(white, Some(&race(2)));
    let at = |s: f32| white + Duration::from_secs_f32(s);
    assert_eq!(t.race_flag(at(0.5)).map(|f| f.0), Some(ride_hud::RaceFlag::White));
    assert_eq!(t.race_flag(at(3.9)).map(|f| f.0), Some(ride_hud::RaceFlag::White));
    assert_eq!(t.race_flag(at(4.1)), None, "down after 4 s");
    t.note_race(at(5.0), Some(&race(2)));
    assert_eq!(t.race_flag(at(5.0)), None, "the same count waves it once");

    let draw = |t: &Tracker, run: u32, now: Instant| {
        let mut sh = shown(&g, &[], &[], None);
        sh.race = Some(race(run));
        let mut frame = Frame::new(1920, 1080, [90, 120, 160]);
        let d = ride_hud::draw(&mut frame, &sh, t, now);
        (frame, d)
    };
    let dark = |frame: &Frame, b: [f32; 4]| {
        (b[1] as usize..b[3] as usize)
            .flat_map(|y| (b[0] as usize..b[2] as usize).map(move |x| (x, y)))
            .filter(|&(x, y)| frame.color[3 * (y * 1920 + x)] < 40)
            .count()
    };
    let mut w = Tracker::default();
    w.note_race(white, Some(&race(2)));
    let (frame, d) = draw(&w, 2, at(0.3));
    let (f, b) = d.flag.expect("the white flag is drawn");
    assert_eq!(f, ride_hud::RaceFlag::White);
    let pill = d.race.iter().map(|l| l.rect[3]).fold(f32::MIN, f32::max);
    assert!(b[1] > pill, "under the lap and place: {b:?} vs {pill}");
    assert!(near((b[0] + b[2]) / 2.0, 960.0, 0.12 * 1920.0), "near the middle: {b:?}");
    assert!(count(&frame, b, [235, 235, 235, 255]) + count(&frame, b, [210, 210, 210, 255]) > 1000, "a white cloth");
    assert_eq!(dark(&frame, b), 0, "no black on the white flag");

    let mut c = Tracker::default();
    c.note_race(white, Some(&race(2)));
    c.note_race(at(30.0), Some(&race(3)));
    let (frame, d) = draw(&c, 3, at(30.3));
    let (f, b) = d.flag.expect("the checkered flag is drawn");
    assert_eq!(f, ride_hud::RaceFlag::Checkered);
    let dark = dark(&frame, b);
    let light = count(&frame, b, [235, 235, 235, 255]) + count(&frame, b, [210, 210, 210, 255]);
    assert!(dark > 500 && light > 500, "black and white squares: {dark} dark, {light} light");
    let (_, d) = draw(&c, 3, at(34.5));
    assert_eq!(d.flag, None, "the checkered flag goes after 4 s");

    t.note_race(at(6.0), None);
    t.note_race(at(7.0), Some(&race(0)));
    assert_eq!(t.race_flag(at(7.0)), None, "a new race starts with none up");
}

/// P375: the 30 second board. From the start's lights it grows in top centre over 0.25 s, turns a
/// quarter anticlockwise once its clock passes 0.75 s and shrinks away from 0.25 s past 1.5 s, as the
/// original's race overlay plays its `CountdownBoard` (frames read off PCSX2 on sx01); it is a grey
/// card with a dark `30` on it.
#[test]
fn the_thirty_second_board_grows_turns_and_goes() {
    let dt = 0.03333;
    let look = |up: f32| ride_hud::board_look(up);
    assert_eq!(look(dt), None, "the first tick shows it at nothing");
    let (s, a, turn) = look(3.0 * dt).unwrap();
    assert!(near(s, 4.0 * 0.03333, 1e-3) && near(a, s, 0.003) && turn == 0.0, "growing: {s} {a} {turn}");
    assert_eq!(look(0.5), Some((1.0, 1.0, 0.0)), "grown");
    let (s, _, turn) = look(27.0 * dt).unwrap();
    assert!(s == 1.0 && near(turn, 0.4 * std::f32::consts::FRAC_PI_2, 1e-3), "turning: {turn}");
    assert_eq!(look(1.5).map(|l| l.2), Some(std::f32::consts::FRAC_PI_2), "turned");
    assert_eq!(look(1.75).map(|l| l.0), Some(1.0), "held a while past 1.5 s");
    let (s, a, _) = look(57.0 * dt).unwrap();
    assert!(near(s, 1.0 - (10.0 * 0.03333 - 0.25) / 0.25, 1e-3) && near(a, s, 0.003), "going: {s}");
    assert_eq!(look(2.2), None, "gone");

    let g = gauges(Speedometer::Digital);
    let draw = |board: Option<f32>| {
        let mut sh = shown(&g, &[], &[], None);
        sh.race = Some(ride_hud::RaceShown { lap: Some(1), laps: 3, place: Some(2), riders: 4, run: 0, board, warning: None, off: None });
        let mut frame = Frame::new(1920, 1080, [90, 120, 160]);
        let d = ride_hud::draw(&mut frame, &sh, &Tracker::default(), Instant::now());
        (frame, d)
    };
    let (frame, d) = draw(Some(0.5));
    let (p, s, turn, b) = d.board.expect("the board is drawn");
    assert_eq!((s, turn), (1.0, 0.0));
    assert!(near(p[0], 960.0, 1.0) && near((b[0] + b[2]) / 2.0, 960.0, 0.01 * 1920.0), "top centre: {p:?} {b:?}");
    assert!(b[1] < 0.1 * 1080.0 && b[3] < 0.35 * 1080.0, "at the top: {b:?}");
    assert!(b[3] - b[1] > b[2] - b[0], "standing: {b:?}");
    let grey = count(&frame, b, [200, 200, 200, 255]) + count(&frame, b, [180, 180, 180, 255]);
    let dark = count(&frame, b, [52, 52, 52, 255]);
    assert!(grey > 5000 && dark > 3000, "a grey card with a dark 30: {grey} grey, {dark} dark");
    let (_, d) = draw(Some(1.5));
    let (_, _, turn, b) = d.board.unwrap();
    assert!(near(turn, 90.0, 1e-3) && b[2] - b[0] > b[3] - b[1], "lying on its side: {b:?}");
    assert_eq!(draw(Some(2.2)).1.board, None);
    assert_eq!(draw(None).1.board, None, "none outside the lights and the drop");
}

/// B86: the race's warning, as the original's `OffTrackWarning` line: "Off Track" while the view's
/// card has its off-track warning up (over a wrong-way one), "Wrong Way!" while only its wrong-way
/// warning is, nothing on a card with neither or out of the race; drawn orange, centred under the
/// lap and place.
#[test]
fn the_race_warning_says_off_track_or_wrong_way_in_orange_under_the_lap() {
    use game_sim::race::{LapCard, card_flags, race_card_flags};
    use ride_hud::RaceWarning;
    let card = |flags| LapCard { flags, ..LapCard::default() };
    let (off, wrong) = (race_card_flags::OFF_WARNING, race_card_flags::WRONG_WAY);
    assert_eq!(RaceWarning::of(&card(card_flags::PLAYER)), None);
    assert_eq!(RaceWarning::of(&card(card_flags::PLAYER | wrong)), Some(RaceWarning::WrongWay));
    assert_eq!(RaceWarning::of(&card(card_flags::PLAYER | off)), Some(RaceWarning::OffTrack));
    assert_eq!(RaceWarning::of(&card(card_flags::PLAYER | off | wrong)), Some(RaceWarning::OffTrack), "off the track wins");
    assert_eq!(RaceWarning::of(&card(card_flags::PLAYER | card_flags::OUT | wrong)), None, "a finished card");

    let g = gauges(Speedometer::Digital);
    let draw = |warning: Option<RaceWarning>| {
        let mut sh = shown(&g, &[], &[], None);
        sh.race = Some(ride_hud::RaceShown { lap: Some(1), laps: 3, place: Some(2), riders: 4, run: 0, board: None, warning, off: None });
        let mut frame = Frame::new(1920, 1080, [90, 120, 160]);
        let d = ride_hud::draw(&mut frame, &sh, &Tracker::default(), Instant::now());
        (frame, d)
    };
    assert_eq!(draw(None).1.warning, None);
    for (w, text) in [(RaceWarning::WrongWay, "Wrong Way!"), (RaceWarning::OffTrack, "Off Track")] {
        let (frame, d) = draw(Some(w));
        let (got, line) = d.warning.clone().expect("the warning is drawn");
        assert_eq!((got, line.text.as_str()), (w, text));
        let r = line.rect;
        let lap = d.race.iter().map(|l| l.rect[3]).fold(0.0, f32::max);
        let (l0, l1) = (d.race.first().unwrap().rect[0], d.race.last().unwrap().rect[2]);
        assert!(near((r[0] + r[2]) / 2.0, (l0 + l1) / 2.0, 0.02 * 1920.0), "centred under the lap and place ({l0}..{l1}): {r:?}");
        assert!(r[1] > lap && r[3] < 0.25 * 1080.0, "under the lap and place, near the top: {r:?} (lap ends {lap})");
        let orange = count(&frame, r, ride_hud::ORANGE);
        assert!(orange > 200, "{text} in orange: {orange} pixels");
    }
}

/// P403: off the track in a race the HUD counts 5 down to 1 under "Off Track", a second each, off
/// the card's off-track clock (none in practice, none on the track, none past 5 s), in grey, as the
/// original's `OffTrackCountdown`; and an orange arrow over the warning points along the card's
/// way back to the track, turned against where the view looks.
#[test]
fn off_the_track_the_hud_counts_down_and_points_back() {
    use game_sim::race::{RaceCard, card_flags, race_card_flags, race_kind};
    use ride_hud::{OffTrackShown, RaceWarning, off_count};
    use std::f32::consts::{FRAC_PI_2, PI};
    assert_eq!([0.0, 0.5, 1.0, 1.01, 2.5, 3.5, 4.5, 5.0, 5.01].map(off_count), [5, 5, 5, 4, 3, 2, 1, 1, 0].map(|n| (n > 0).then_some(n)));

    let card = |off: f32, on: i32, to: [f32; 2]| {
        let mut c = RaceCard::default();
        c.lap.flags = card_flags::PLAYER | race_card_flags::OFF_WARNING;
        c.lap.off_track = F(off);
        c.lap.on_track = on;
        c.to_track = ps2_float::Vf::new(to[0], 0.0, to[1], 0.0);
        c
    };
    let of = |c: &RaceCard, kind| OffTrackShown::of(c, kind, [0.0, 1.0]);
    let up = of(&card(1.5, 0, [1.0, 0.0]), race_kind::RACE).expect("shown with the warning");
    assert_eq!(up.count, Some(4));
    assert!(near(up.back.unwrap(), FRAC_PI_2, 1e-5), "+x is to the right of a view along +z: {up:?}");
    assert!(near(of(&card(1.5, 0, [-1.0, 0.0]), race_kind::RACE).unwrap().back.unwrap(), -FRAC_PI_2, 1e-5), "left");
    assert!(near(of(&card(1.5, 0, [0.0, -1.0]), race_kind::RACE).unwrap().back.unwrap().abs(), PI, 1e-5), "behind");
    assert!(near(OffTrackShown::of(&card(1.5, 0, [1.0, 0.0]), race_kind::RACE, [1.0, 0.0]).unwrap().back.unwrap(), 0.0, 1e-5), "ahead of a view along +x");
    assert_eq!(of(&card(1.5, 0, [1.0, 0.0]), race_kind::PRACTICE).unwrap().count, None, "no countdown in practice");
    assert_eq!(of(&card(1.5, 1, [1.0, 0.0]), race_kind::RACE).unwrap().count, None, "none back on the track");
    assert_eq!(of(&card(5.5, 0, [1.0, 0.0]), race_kind::RACE).unwrap().count, None, "none past 5 s");
    assert_eq!(of(&card(0.0, 0, [1.0, 0.0]), race_kind::RACE).unwrap().count, None, "none on the put-back's clock at 0");
    let mut wrong = card(1.5, 0, [1.0, 0.0]);
    wrong.lap.flags = card_flags::PLAYER | race_card_flags::WRONG_WAY;
    assert_eq!(of(&wrong, race_kind::RACE), None, "nothing with the wrong way warning");

    let g = gauges(Speedometer::Digital);
    let draw = |off: Option<OffTrackShown>| {
        let mut sh = shown(&g, &[], &[], None);
        sh.race = Some(ride_hud::RaceShown { lap: Some(1), laps: 3, place: Some(2), riders: 4, run: 0, board: None, warning: Some(RaceWarning::OffTrack), off });
        let mut frame = Frame::new(1920, 1080, [90, 120, 160]);
        let d = ride_hud::draw(&mut frame, &sh, &Tracker::default(), Instant::now());
        (frame, d)
    };
    let (frame, d) = draw(Some(OffTrackShown { count: Some(3), back: Some(0.0) }));
    let (_, warning) = d.warning.clone().unwrap();
    let lap = d.race.iter().map(|l| l.rect[3]).fold(0.0, f32::max);
    let n = d.off_count.clone().expect("the countdown is drawn");
    assert_eq!(n.text, "3");
    let r = n.rect;
    assert!(r[1] > warning.rect[3] - 0.01 * 1080.0, "under the warning: {r:?} vs {:?}", warning.rect);
    let mid = (warning.rect[0] + warning.rect[2]) / 2.0;
    assert!(near((r[0] + r[2]) / 2.0, mid, 0.02 * 1920.0), "centred under the warning ({mid}): {r:?}");
    assert!(count(&frame, r, ride_hud::GREY) > 100, "grey");
    let (turn, b) = d.arrow.expect("the arrow is drawn");
    assert_eq!(turn, 0.0);
    assert!(b[1] > lap && b[3] < warning.rect[1], "between the lap and the warning: {b:?} (lap ends {lap}, warning {:?})", warning.rect);
    assert!(b[3] - b[1] > b[2] - b[0], "pointing up the screen, ahead: {b:?}");
    assert!(count(&frame, b, ride_hud::ORANGE) > 300, "orange: {}", count(&frame, b, ride_hud::ORANGE));
    let (_, d) = draw(Some(OffTrackShown { count: None, back: Some(FRAC_PI_2) }));
    let (_, b) = d.arrow.unwrap();
    assert!(b[2] - b[0] > b[3] - b[1], "lying across, to the right: {b:?}");
    assert_eq!(d.off_count, None);
    assert_eq!(draw(None).1.arrow, None);
}

/// B167: the slow drawing notice is up over a ride's first seconds where the processor draws it,
/// inside the frame at any shape and HUD size, and gone after.
#[test]
fn the_slow_drawing_notice_shows_then_goes() {
    for (w, h) in [(640, 448), (1920, 1080), (1080, 1920)] {
        for scale in [0.5, 1.0, 1.5] {
            let black = Frame { width: w, height: h, color: vec![0; w * h * 3], depth: Vec::new() };
            let mut frame = Frame { width: w, height: h, color: vec![0; w * h * 3], depth: Vec::new() };
            let lines = ride_hud::notice_draw(&mut frame, scale, 1.0);
            let said: Vec<&str> = lines.iter().map(|l| l.text.as_str()).collect();
            assert_eq!(said, ride_hud::SLOW_DRAWING, "{w}x{h} at {scale}");
            assert!(frame.color != black.color, "{w}x{h} at {scale}: nothing drawn");
            for l in &lines {
                let [left, top, right, bottom] = l.rect;
                assert!(left >= 0.0 && top >= 0.0 && right <= w as f32 && bottom <= h as f32, "{w}x{h} at {scale}: {:?} out of the frame", l.rect);
            }
            let mut after = Frame { width: w, height: h, color: vec![0; w * h * 3], depth: Vec::new() };
            assert!(ride_hud::notice_draw(&mut after, scale, 12.0).is_empty() && after.color == black.color, "{w}x{h} at {scale}: still up");
        }
    }
}

/// B173: the notice's time runs from the first picture the player sees: a warm frame behind the
/// loading screen that takes longer than the whole notice leaves it all its 12 s.
#[test]
fn the_slow_drawing_notice_waits_for_the_first_picture() {
    let at = |s: f32| Duration::from_secs_f32(s);
    let up = |shown: f32| {
        let mut frame = Frame::new(1280, 800, [0, 0, 0]);
        !ride_hud::notice_draw(&mut frame, 1.0, shown).is_empty()
    };
    let begun = Instant::now();
    let mut clock = ride_hud::NoticeClock::default();
    // The first picture is laid out, then its warm frame takes 13 s, then it is shown.
    assert!(up(clock.shown(begun)));
    let first = begun + at(13.0);
    clock.seen(first);
    // A picture a second: up for 12 s from the first, then gone.
    for s in 1..20 {
        let now = first + at(s as f32);
        assert_eq!(up(clock.shown(now)), s < 12, "{s} s after the first picture");
        clock.seen(now);
    }
}

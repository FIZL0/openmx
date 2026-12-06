//! B88 — a race draws the original's race map, not free ride's radar: the track's picture at
//! `racingmap.lyt`'s 30,290 (128x128), each rider placed by `radarcoords.txt`'s box, the humans'
//! arrows turned to their heading (red, then blue) and the AI riders' green dots.
//!
//! The placement and the drawing need no disc (made-up pictures). The disc's own files are read
//! by the last test, which skips without it.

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

use game_render::{Disc, Frame, Texture};
use menu::Speedometer;
use overlay::Gauges;
use race_map::{Bounds, RaceMap};
use ride_hud::{Shown, Tracker};
use std::f32::consts::{FRAC_PI_2, PI};
use std::time::Instant;

/// nat11's box (Hillsboro), as `radarcoords.txt` has it: 1152 ft across, 9 ft a pixel.
const NAT11: Bounds = Bounds { left: 2304.0, top: 3456.0, right: 3456.0, bottom: 2304.0 };

fn near(a: f32, b: f32, by: f32) -> bool {
    (a - b).abs() <= by
}

#[test]
fn the_box_is_read_from_radarcoords() {
    let text = ";; nationals\n\n[nat01_map]\nradarLeft=2304\nradarTop=3456\nradarRight=3456\nradarBottom=2304\n\n[SX01_map]\nRadarLeft = -400\nradarTop=600\nradarRight=624\nradarBottom=-424\n";
    assert_eq!(Bounds::of(text, "nat01"), Some(Bounds { left: 2304.0, top: 3456.0, right: 3456.0, bottom: 2304.0 }));
    // Names and keys either case, spaces round the equals.
    let sx = Bounds::of(text, "sx01").expect("sx01");
    assert_eq!(sx, Bounds { left: -400.0, top: 600.0, right: 624.0, bottom: -424.0 });
    assert_eq!(sx.scale(), 8.0);
    // A track it does not list (a mod's) has none.
    assert_eq!(Bounds::of(text, "nat02"), None);
    assert_eq!(Bounds::of(text, "nat0"), None);
}

#[test]
fn riders_sit_on_the_picture_north_up() {
    let b = NAT11;
    assert_eq!(b.scale(), 9.0);
    // The box's corners are the picture's: its top-left is (left, top), north-west.
    assert_eq!(b.place([2304.0, 3456.0]), (30.0, 290.0));
    assert_eq!(b.place([3456.0, 2304.0]), (158.0, 418.0));
    assert_eq!(b.place([2880.0, 2880.0]), (94.0, 354.0));
    // East is right, north is up.
    let (mx, my) = b.place([2880.0, 2880.0]);
    assert!(b.place([2970.0, 2880.0]).0 > mx);
    assert!(b.place([2880.0, 2970.0]).1 < my);
    // Cut to a whole pixel, not rounded: 8.9 ft is still the picture's first pixel.
    assert_eq!(b.place([2304.0 + 8.9, 3456.0 - 17.9]), (30.0, 291.0));
    // Off the box, held to its edge.
    assert_eq!(b.place([0.0, 9000.0]), (30.0, 290.0));
    assert_eq!(b.place([9000.0, 0.0]), (158.0, 418.0));
}

#[test]
fn the_arrow_turns_clockwise_from_north() {
    assert!(near(race_map::turn([0.0, 1.0]), 0.0, 1e-6));
    assert!(near(race_map::turn([1.0, 0.0]), FRAC_PI_2, 1e-6));
    assert!(near(race_map::turn([0.0, -3.0]), PI, 1e-6));
    assert!(near(race_map::turn([-1.0, 0.0]), 3.0 * FRAC_PI_2, 1e-6));
    assert!(near(race_map::turn([-1.0, 1.0]), 7.0 * PI / 4.0, 1e-6));
    assert_eq!(race_map::turn([0.0, 0.0]), 0.0);
    // The arrow's top edge (its tip, as the picture points up) goes the way the rider faces on the
    // picture: east right, north up.
    for f in [[0.0, 1.0], [1.0, 0.0], [0.6, -0.8], [-0.3, 0.2]] {
        let q = race_map::quads(&NAT11, [(128.0, 128.0), (16.0, 16.0), (8.0, 8.0)], &[([2880.0, 2880.0], f)], &[]);
        let arrow = q.last().unwrap();
        let [a, b, _, _] = arrow.corners;
        let tip = ((a.0 + b.0) / 2.0 - arrow.at.0, (a.1 + b.1) / 2.0 - arrow.at.1);
        let len = (f[0] * f[0] + f[1] * f[1]).sqrt();
        assert!(near(tip.0, 8.0 * f[0] / len, 1e-3) && near(tip.1, -8.0 * f[1] / len, 1e-3), "{f:?}: {tip:?}");
    }
}

#[test]
fn the_map_then_the_ai_then_the_humans_first_on_top() {
    let humans = [([2304.0, 3456.0], [0.0, 1.0]), ([3456.0, 2304.0], [1.0, 0.0])];
    let ai = [[2880.0, 2880.0], [2970.0, 2880.0]];
    let q = race_map::quads(&NAT11, [(128.0, 128.0), (16.0, 16.0), (8.0, 8.0)], &humans, &ai);
    let kinds: Vec<(usize, [u8; 4])> = q.iter().map(|q| (q.image, q.tint)).collect();
    use race_map::{AI, FIRST, OTHER};
    assert_eq!(kinds, vec![(0, [255; 4]), (2, AI), (2, AI), (1, OTHER), (1, FIRST)]);
    assert_eq!(q[0].corners, [(30.0, 290.0), (158.0, 290.0), (158.0, 418.0), (30.0, 418.0)]);
    assert_eq!(q[0].src, [0.0, 0.0, 128.0, 128.0]);
    // Icons centred on their spot, at their sides.
    assert_eq!(q[1].at, (94.0, 354.0));
    assert_eq!(q[1].corners[0], (90.0, 350.0));
    assert_eq!(q[4].at, (30.0, 290.0));
    assert_eq!(q[4].corners[0], (22.0, 282.0));
}

/// A picture of one colour.
fn plain(w: usize, h: usize, c: [u8; 4]) -> Texture {
    Texture { width: w, height: h, rgba: c.repeat(w * h) }
}

/// A made-up race map on nat11's box: a grey picture, white icons.
fn made_up() -> RaceMap {
    RaceMap { bounds: NAT11, map: plain(128, 128, [128, 128, 128, 255]), player: plain(16, 16, [255; 4]), ai: plain(8, 8, [255; 4]) }
}

fn gauges() -> Gauges {
    Gauges { feet: 0.0, bike: true, preload: None, score: 0, modified: false, speedometer: Speedometer::Analog }
}

fn shown<'a>(g: &'a Gauges, race_map: Option<race_map::Shown<'a>>) -> Shown<'a> {
    Shown {
        speed: 0.0,
        gauges: g,
        own: [2880.0, 2880.0],
        forward: [0.0, 1.0],
        riders: &[],
        blips: &[],
        span: 384.0,
        tag: None,
        offer: None,
        challenge: None,
        markers: None,
        scale: 1.0,
        minimap: true,
        map: None,
        around: [None; 4],
        join: false,
        event: None,
        buttons: Default::default(),
        join_buttons: Default::default(),
        fps: false,
        race: Some(ride_hud::RaceShown { lap: Some(1), laps: 3, place: Some(1), riders: 3, run: 0, board: None, warning: None, off: None }),
        race_map,
    }
}

fn count(frame: &Frame, r: [f32; 4], colour: [u8; 3]) -> usize {
    let (x0, y0) = (r[0].max(0.0) as usize, r[1].max(0.0) as usize);
    let (x1, y1) = ((r[2] as usize).min(frame.width), (r[3] as usize).min(frame.height));
    (y0..y1)
        .flat_map(|y| (x0..x1).map(move |x| 3 * (y * frame.width + x)))
        .filter(|&i| (0..3).all(|k| frame.color[i + k].abs_diff(colour[k]) <= 12))
        .count()
}

/// The bug (B88): a race drew free ride's radar. With its map it draws the map in the radar's
/// corner, at the layout's place and the frame's scale, and no radar; a ride with no map (free
/// ride, or a race on a track with none) keeps the radar as it was.
#[test]
fn a_race_draws_its_map_in_place_of_the_radar() {
    let (g, art) = (gauges(), made_up());
    let (w, h) = (1920usize, 1080usize);
    let s = ride_hud::scale_of(w as f32, h as f32, 1.0);
    let humans = vec![([2880.0, 2880.0], [0.0, 1.0]), ([3060.0, 2700.0], [1.0, 0.0])];
    let ai = vec![[2700.0, 3060.0]];
    let map = race_map::Shown { map: &art, humans, ai };
    let (now, t) = (Instant::now(), Tracker::default());

    let mut frame = Frame::new(w, h, [0, 0, 0]);
    let d = ride_hud::draw(&mut frame, &shown(&g, Some(map)), &t, now);
    assert_eq!(d.radar, None, "the radar is not drawn under the race map");
    assert!(d.compass.is_empty());
    // From the bottom-left corner, as the radar is: 30 across, 448 − 290 up, 128 a side.
    let b = d.race_map.expect("the race map");
    let lh = overlay::LAYOUT.1;
    let want = [30.0 * s, h as f32 - (lh - 290.0) * s, 158.0 * s, h as f32 - (lh - 418.0) * s];
    for k in 0..4 {
        assert!(near(b[k], want[k], 0.01), "{b:?} != {want:?}");
    }
    let at = |l: (f32, f32)| [l.0 * s, h as f32 - (lh - l.1) * s];
    assert_eq!(
        d.race_dots,
        vec![(at((74.0, 334.0)), race_map::AI), (at((114.0, 374.0)), race_map::OTHER), (at((94.0, 354.0)), race_map::FIRST)],
    );
    // The software path reads the map's pictures after the HUD's own: the grey picture fills its
    // box, and each icon is drawn in its colour at its spot.
    let grey = count(&frame, [b[0] + 4.0, b[1] + 4.0, b[0] + 40.0, b[1] + 40.0], [128, 128, 128]);
    assert!(grey > 30 * 30, "{grey} grey pixels in the map's corner");
    for &(p, c) in &d.race_dots {
        let r = 2.0 * s;
        let n = count(&frame, [p[0] - r, p[1] - r, p[0] + r, p[1] + r], [c[0], c[1], c[2]]);
        assert!(n >= 9, "{n} pixels of {c:?} at {p:?}");
    }

    // Free ride, as it was: the radar and no map.
    let mut frame = Frame::new(w, h, [0, 0, 0]);
    let mut free = shown(&g, None);
    free.race = None;
    let d = ride_hud::draw(&mut frame, &free, &t, now);
    assert!(d.radar.is_some() && d.race_map.is_none() && d.race_dots.is_empty());
    // And with the minimap switched off, neither.
    let map = race_map::Shown { map: &art, humans: vec![], ai: vec![] };
    let mut off = shown(&g, Some(map));
    off.minimap = false;
    let mut out = Vec::new();
    let d = ride_hud::sprites(&mut out, 0, [0.0, 0.0, w as f32, h as f32], &off, &t, now);
    assert!(d.radar.is_none() && d.race_map.is_none());
}

/// The GPU path: the map's sprites count into the pictures after the ride HUD's two atlases, from
/// whatever base the HUD's are given.
#[test]
fn the_maps_pictures_follow_the_huds_atlases() {
    let (g, art) = (gauges(), made_up());
    let map = race_map::Shown { map: &art, humans: vec![([2880.0, 2880.0], [0.0, 1.0])], ai: vec![[2700.0, 3060.0]] };
    let mut out = Vec::new();
    let base = 7;
    ride_hud::sprites(&mut out, base, [0.0, 0.0, 1280.0, 720.0], &shown(&g, Some(map)), &Tracker::default(), Instant::now());
    let pictures: Vec<usize> = out.iter().filter_map(|s| s.image).filter(|&i| i >= base + 2).collect();
    assert_eq!(pictures, vec![base + 2, base + 4, base + 3], "the map, the AI dot, the arrow");
}

/// The disc's own files: every race the menu offers has its box and its picture in the single
/// race's UI archive, and Hillsboro's is the box above.
#[test]
fn every_race_track_has_a_map_on_the_disc() {
    let mut disc = match Disc::open_configured() {
        Ok(d) => d,
        Err(e) => {
            eprintln!("skipped, no disc: {e}");
            return;
        }
    };
    let tracks = menu::race::RACE_SUPERCROSS.iter().chain(menu::race::RACE_NATIONALS.iter());
    for (id, name) in tracks {
        let m = RaceMap::load(&mut disc, id).unwrap_or_else(|e| panic!("{id} ({name}): {e}"));
        assert_eq!(m.sizes(), [(128.0, 128.0), (16.0, 16.0), (8.0, 8.0)], "{id}");
        assert!(m.bounds.right > m.bounds.left && m.bounds.top > m.bounds.bottom, "{id}: {:?}", m.bounds);
        // The outline has see-through parts round it, and something drawn.
        let alphas: Vec<u8> = m.map.rgba.chunks(4).map(|p| p[3]).collect();
        assert!(alphas.iter().any(|&a| a < 16) && alphas.iter().any(|&a| a > 64), "{id}: a picture with no outline");
    }
    assert_eq!(RaceMap::load(&mut disc, "nat11").unwrap().bounds, NAT11);
    assert!(RaceMap::load(&mut disc, "free06").is_err(), "free ride's maps have no race map");
}

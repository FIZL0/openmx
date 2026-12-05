//! B88 — the original's race map: in a race, the track's outline in the bottom-left corner with a
//! dot for every rider, in place of free ride's turning radar.
//!
//! What the original does (SLUS-20767, `./kit fn 2a94c0`, `2ab080`, `2aad40`, `2aa320`, `2a9c20`):
//! - The single race's UI archive (`sglracui.res`) holds the art: `ui\tex\<track>_map` (a 128x128
//!   outline of the track) and the icons `map_icon_player` (16x16, an arrow) and `map_icon_ai`
//!   (8x8, a dot).
//! - `ui\radarCoords.txt`'s `[<track>_map]` section gives the world box the picture covers:
//!   `radarLeft`, `radarTop`, `radarRight`, `radarBottom`, in feet. The scale is
//!   `(radarRight − radarLeft) / 128` feet a pixel.
//! - `racingmap.lyt` puts the picture at 30,290 of the 640x448 layout, 128x128, from its top-left.
//! - A rider at world `x`, `z` sits at `30 + (x − radarLeft) / scale` across and
//!   `290 + (radarTop − z) / scale` down, each held to the picture and cut to a whole pixel. So
//!   north (+z) is up and east (+x) right, and the picture never turns.
//! - The humans are arrows turned to their heading, `acos(f.z)` of their flat forward, the other
//!   way round past `f.x < 0`; the first is red and the others blue. AI riders are green dots.

use game_render::{Disc, Texture};

/// The picture's top-left corner and its side, in layout pixels (`racingmap.lyt`'s Race Map).
pub const AT: (f32, f32) = (30.0, 290.0);
pub const SIZE: f32 = 128.0;
/// The icons' sides, layout pixels: the humans' arrow and the AI riders' dot.
pub const PLAYER_ICON: f32 = 16.0;
pub const AI_ICON: f32 = 8.0;
/// The icons' colours: the first human, every other human, and the AI riders.
pub const FIRST: [u8; 4] = [255, 0, 0, 255];
pub const OTHER: [u8; 4] = [0, 0, 255, 255];
pub const AI: [u8; 4] = [0, 255, 0, 255];

/// The world box a track's picture covers, in feet: `x` from `left` to `right`, `z` from `bottom`
/// up to `top`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bounds {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

impl Bounds {
    /// `track`'s box in `radarcoords.txt`'s text, if it has one.
    pub fn of(radar_coords: &str, track: &str) -> Option<Bounds> {
        let want = format!("{track}_map");
        let s = game_render::ini::parse(radar_coords).into_iter().find(|s| s.name.eq_ignore_ascii_case(&want))?;
        Some(Bounds { left: s.number("radarLeft")?, top: s.number("radarTop")?, right: s.number("radarRight")?, bottom: s.number("radarBottom")? })
    }

    /// Feet a pixel of the picture.
    pub fn scale(&self) -> f32 {
        (self.right - self.left) / SIZE
    }

    /// Where a rider at world `at` (`x`, `z`) sits, layout pixels: on the picture, a whole pixel.
    pub fn place(&self, at: [f32; 2]) -> (f32, f32) {
        let s = self.scale();
        let x = (AT.0 + (at[0] - self.left) / s).clamp(AT.0, AT.0 + SIZE);
        let y = (AT.1 + (self.top - at[1]) / s).clamp(AT.1, AT.1 + SIZE);
        (x.trunc(), y.trunc())
    }
}

/// A human's arrow's turn, radians clockwise from the picture's up, for a rider facing `forward`
/// (`x`, `z`): the original's `acos` of the flat forward's `z`, `2π` less it past `x < 0`.
pub fn turn(forward: [f32; 2]) -> f32 {
    let len = (forward[0] * forward[0] + forward[1] * forward[1]).sqrt();
    if len <= 0.0 {
        return 0.0;
    }
    let a = (forward[1] / len).clamp(-1.0, 1.0).acos();
    if forward[0] < 0.0 { std::f32::consts::TAU - a } else { a }
}

/// A track's race map off the disc: its box and its three pictures.
#[derive(Clone, Debug)]
pub struct RaceMap {
    pub bounds: Bounds,
    pub map: Texture,
    pub player: Texture,
    pub ai: Texture,
}

impl RaceMap {
    /// `track`'s (`nat11`, `sx01`) race map, from the single race's UI archive. A track the archive
    /// has no box or picture for (a mod's) has none.
    pub fn load(disc: &mut Disc, track: &str) -> Result<RaceMap, String> {
        let ui = disc.res("sglracui.res")?;
        let coords = game_render::ini::text(&ui.read_whole("ui\\radarcoords.txt")?);
        let bounds = Bounds::of(&coords, track).ok_or_else(|| format!("radarcoords.txt has no [{track}_map]"))?;
        if bounds.right <= bounds.left {
            return Err(format!("[{track}_map] has no width"));
        }
        let picture = |name: &str| -> Result<Texture, String> {
            let path = format!("ui\\tex\\{name}.pst");
            Texture::parse(&ui.read_whole(&path)?).map_err(|e| format!("{path}: {e}"))
        };
        Ok(RaceMap { bounds, map: picture(&format!("{track}_map"))?, player: picture("map_icon_player")?, ai: picture("map_icon_ai")? })
    }

    /// The pictures [`quads`]' `image` counts into: the map, the arrow, the dot.
    pub fn images(&self) -> [&Texture; 3] {
        [&self.map, &self.player, &self.ai]
    }

    /// Each picture's whole, as `quads` takes it.
    pub fn sizes(&self) -> [(f32, f32); 3] {
        self.images().map(|t| (t.width as f32, t.height as f32))
    }
}

/// What one view's race map shows: the map and where the riders are (`x`, `z`), the humans in seat
/// order with the way they face, and the AI riders.
#[derive(Clone, Debug)]
pub struct Shown<'a> {
    pub map: &'a RaceMap,
    pub humans: Vec<([f32; 2], [f32; 2])>,
    pub ai: Vec<[f32; 2]>,
}

/// One picture of the race map, in layout pixels: which of [`RaceMap::images`], its corners going
/// round from the picture's top-left, the texels it shows, its colour, and its middle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Quad {
    pub image: usize,
    pub corners: [(f32, f32); 4],
    pub src: [f32; 4],
    pub tint: [u8; 4],
    pub at: (f32, f32),
}

/// The race map's pictures in drawing order: the map, the AI riders' dots, then the humans'
/// arrows, the first last so it is on top. `sizes` are the pictures' ([`RaceMap::sizes`]).
pub fn quads(bounds: &Bounds, sizes: [(f32, f32); 3], humans: &[([f32; 2], [f32; 2])], ai: &[[f32; 2]]) -> Vec<Quad> {
    let whole = |k: usize| [0.0, 0.0, sizes[k].0, sizes[k].1];
    let square = |at: (f32, f32), side: f32, turn: f32| {
        let (s, c) = turn.sin_cos();
        let h = side / 2.0;
        // Turned clockwise on the screen, whose y runs down.
        [(-h, -h), (h, -h), (h, h), (-h, h)].map(|(x, y)| (at.0 + x * c - y * s, at.1 + x * s + y * c))
    };
    let (x0, y0) = AT;
    let mut out = vec![Quad {
        image: 0,
        corners: [(x0, y0), (x0 + SIZE, y0), (x0 + SIZE, y0 + SIZE), (x0, y0 + SIZE)],
        src: whole(0),
        tint: [255; 4],
        at: (x0 + SIZE / 2.0, y0 + SIZE / 2.0),
    }];
    for &a in ai {
        let at = bounds.place(a);
        out.push(Quad { image: 2, corners: square(at, AI_ICON, 0.0), src: whole(2), tint: AI, at });
    }
    for (k, &(a, f)) in humans.iter().enumerate().rev() {
        let at = bounds.place(a);
        let tint = if k == 0 { FIRST } else { OTHER };
        out.push(Quad { image: 1, corners: square(at, PLAYER_ICON, turn(f)), src: whole(1), tint, at });
    }
    out
}

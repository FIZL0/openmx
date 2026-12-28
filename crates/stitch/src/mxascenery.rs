//! What stands on an MXA track besides its ground (MD260): the ground's texture, the props, their
//! collision, and the stadium around it.
//!
//! The document says where things stand and what they are called; the shapes and pictures of MX vs.
//! ATV's own are not in the package. They come from what this machine has ([`Sources`]): the
//! `mxvatv_*` track mods for models, stadiums and `SXnn_d`, and an MX vs. ATV Unleashed PC folder for
//! the ground textures under `media/`. What is in neither is drawn as MXA draws without its game
//! folder (plain boxes) or as the collision shape, and named in [`Laid::missing`] so the importer can
//! make the mod again once it is there.
//!
//! The rules (which model a kind of prop is, how one is placed, where a stadium's middle is, which of
//! its models are trackside) are MXA's, read in TrackCore's `TrackWorld`, `CustomModels` and
//! `GameAssets`.

use crate::json::Json;
use crate::jsonw::{J, o, s};
use crate::mxafiles::{self as files, Corner, P3, Part, bounds, cross, sub, unit};
use game_render::disc::Res;
use game_render::pst::Texture;
use std::cell::OnceCell;
use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};

/// MXA cuts a prop's collision into pieces of this many triangles.
const PIECE_TRIANGLES: usize = 15000;

/// MXA's own bounds on a document's lists.
const MOST_PROPS: usize = 100_000;
const MOST_MODEL_BYTES: usize = 512 << 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Bale,
    Cone,
    Fence,
    Tree,
    /// One of MX vs. ATV's models, by name.
    Game,
    /// A model the document carries, by its id.
    Custom,
}

/// Something stood on the track.
#[derive(Clone, Debug, PartialEq)]
pub struct Prop {
    pub kind: Kind,
    pub model: String,
    pub x: f32,
    pub z: f32,
    /// Feet over the ground there.
    pub above: f32,
    /// Degrees: pitch, yaw, roll.
    pub turn: P3,
    pub scale: f32,
    pub hidden: bool,
    pub collidable: bool,
}

/// A piece of the props' collision, in the document's space.
#[derive(Clone, Debug, PartialEq)]
pub struct Solid {
    pub points: Vec<P3>,
    pub triangles: Vec<[u32; 3]>,
}

/// A model the document carries: base64 of a gzip of TrackCore's own layout ([`custom`]).
#[derive(Clone, Debug, PartialEq)]
pub struct Custom {
    pub id: String,
    pub name: String,
    pub data: String,
}

/// The parts of a document that are not its ground.
#[derive(Clone, Debug, PartialEq)]
pub struct Scenery {
    pub props: Vec<Prop>,
    pub solids: Vec<Solid>,
    pub models: Vec<Custom>,
    /// Feet one repeat of the ground texture covers.
    pub texture_scale: f32,
    /// Whether MX vs. ATV's own models are used, or plain boxes.
    pub game_assets: bool,
    /// How the stadium stands: its size, where it is moved to, whether its trackside models are
    /// there, which of its scene's models are not, and whether its light, fog and sky are used.
    pub venue_scale: f32,
    pub venue_offset: P3,
    pub venue_trackside: bool,
    pub venue_hidden: Vec<u32>,
    pub venue_lighting: bool,
}

impl Default for Scenery {
    fn default() -> Scenery {
        Scenery {
            props: Vec::new(),
            solids: Vec::new(),
            models: Vec::new(),
            texture_scale: 16.0,
            game_assets: true,
            venue_scale: 1.0,
            venue_offset: [0.0; 3],
            venue_trackside: true,
            venue_hidden: Vec::new(),
            venue_lighting: true,
        }
    }
}

fn number(d: &Json, k: &str, default: f32) -> Result<f32, String> {
    match d.get(k) {
        None | Some(Json::Null) => Ok(default),
        Some(v) => v.f64().map(|n| n as f32).filter(|n| n.is_finite()).ok_or_else(|| format!("track.json: {k} is not a number")),
    }
}

fn flag(d: &Json, k: &str, default: bool) -> Result<bool, String> {
    match d.get(k) {
        None | Some(Json::Null) => Ok(default),
        Some(Json::Bool(b)) => Ok(*b),
        Some(_) => Err(format!("track.json: {k} is not true or false")),
    }
}

fn text(d: &Json, k: &str) -> String {
    d.get(k).and_then(Json::str).unwrap_or_default().to_owned()
}

/// A model's name, which becomes a file's: MXA's own letters for one, and nothing that leaves its folder.
fn model_name(d: &Json, k: &str) -> Result<String, String> {
    let name = text(d, k);
    if name.len() > 64 || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') {
        return Err(format!("track.json: a model named {name:?}"));
    }
    Ok(name)
}

fn list<'a>(d: &'a Json, k: &str) -> Result<&'a [Json], String> {
    match d.get(k) {
        None | Some(Json::Null) => Ok(&[]),
        Some(v) => v.arr().ok_or_else(|| format!("track.json: {k} is not a list")),
    }
}

impl Scenery {
    /// The document's own, all but the solids (`collision.msc` has those).
    pub fn read(d: &Json) -> Result<Scenery, String> {
        let plain = Scenery::default();
        let props = list(d, "props")?;
        if props.len() > MOST_PROPS {
            return Err(format!("track.json: {} props", props.len()));
        }
        let props = props
            .iter()
            .map(|p| {
                let kind = match number(p, "kind", 0.0)? {
                    0.0 => Kind::Bale,
                    1.0 => Kind::Cone,
                    2.0 => Kind::Fence,
                    3.0 => Kind::Tree,
                    4.0 => Kind::Game,
                    5.0 => Kind::Custom,
                    k => return Err(format!("track.json: a prop of kind {k}, and 0 to 5 is read")),
                };
                let scale = number(p, "scale", 1.0)?;
                if !(0.001..=1000.0).contains(&scale) {
                    return Err(format!("track.json: a prop {scale} times its size"));
                }
                Ok(Prop {
                    kind,
                    model: model_name(p, "model")?,
                    x: number(p, "x", 0.0)?,
                    z: number(p, "z", 0.0)?,
                    above: number(p, "heightOffset", 0.0)?,
                    turn: [number(p, "pitch", 0.0)?, number(p, "yaw", 0.0)?, number(p, "roll", 0.0)?],
                    scale,
                    hidden: flag(p, "hidden", false)?,
                    collidable: flag(p, "collidable", false)?,
                })
            })
            .collect::<Result<Vec<_>, String>>()?;
        let offset = d.get("venueOffset").unwrap_or(&Json::Null);
        // 0 is how a document older than the field reads in the editor.
        let or = |v: f32, default: f32| if v == 0.0 { default } else { v };
        let texture_scale = or(number(d, "textureScale", 16.0)?, 16.0);
        let venue_scale = or(number(d, "venueScale", 1.0)?, 1.0);
        if !(0.1..=1000.0).contains(&texture_scale) || !(0.01..=100.0).contains(&venue_scale) {
            return Err(format!("track.json: a texture of {texture_scale} feet in a stadium {venue_scale} times its size"));
        }
        Ok(Scenery {
            props,
            solids: Vec::new(),
            models: list(d, "customModels")?
                .iter()
                .map(|m| Ok(Custom { id: model_name(m, "id")?, name: text(m, "name"), data: text(m, "data") }))
                .collect::<Result<_, String>>()?,
            texture_scale,
            game_assets: flag(d, "gameAssets", plain.game_assets)?,
            venue_scale,
            venue_offset: [number(offset, "x", 0.0)?, number(offset, "y", 0.0)?, number(offset, "z", 0.0)?],
            venue_trackside: flag(d, "venueTrackside", plain.venue_trackside)?,
            venue_hidden: list(d, "hiddenVenueEntries")?.iter().filter_map(|n| n.f64()).filter(|n| *n >= 0.0).map(|n| n as u32).collect(),
            venue_lighting: flag(d, "originalVenueLighting", plain.venue_lighting)?,
        })
    }

    /// The same as the document's JSON members, for [`crate::mxa::package`].
    pub fn members(&self) -> String {
        let n = |v: f32| J::N(f64::from(v));
        let b = |v: bool| if v { "true" } else { "false" };
        let props: Vec<String> = self
            .props
            .iter()
            .map(|p| {
                let head = o(vec![
                    ("kind", J::N(f64::from(p.kind as u8))),
                    ("model", s(&p.model)),
                    ("x", n(p.x)),
                    ("z", n(p.z)),
                    ("heightOffset", n(p.above)),
                    ("pitch", n(p.turn[0])),
                    ("yaw", n(p.turn[1])),
                    ("roll", n(p.turn[2])),
                    ("scale", n(p.scale)),
                ])
                .compact();
                format!(r#"{},"hidden":{},"collidable":{}}}"#, head.trim_end_matches('}'), b(p.hidden), b(p.collidable))
            })
            .collect();
        let models: Vec<String> =
            self.models.iter().map(|m| o(vec![("id", s(&m.id)), ("name", s(&m.name)), ("data", s(&m.data))]).compact()).collect();
        let v = self.venue_offset;
        format!(
            r#""props":[{}],"customModels":[{}],"textureScale":{},"gameAssets":{},"venueScale":{},"venueOffset":{},"venueTrackside":{},"hiddenVenueEntries":{:?},"originalVenueLighting":{}"#,
            props.join(","),
            models.join(","),
            n(self.texture_scale).compact(),
            b(self.game_assets),
            n(self.venue_scale).compact(),
            o(vec![("x", n(v[0])), ("y", n(v[1])), ("z", n(v[2]))]).compact(),
            b(self.venue_trackside),
            self.venue_hidden,
            b(self.venue_lighting),
        )
    }
}

// ---- where MX vs. ATV's files are ---------------------------------------------------------------

/// A folder's files by their lowercase names, the first of a name.
#[derive(Debug, Default)]
struct Folder {
    files: HashMap<String, PathBuf>,
}

impl Folder {
    fn of(dir: &Path) -> Folder {
        let mut out = Folder::default();
        let mut todo = vec![dir.to_owned()];
        while let Some(dir) = todo.pop() {
            let Ok(list) = std::fs::read_dir(&dir) else { continue };
            let mut paths: Vec<PathBuf> = list.flatten().map(|e| e.path()).collect();
            paths.sort();
            for p in paths {
                if p.is_dir() {
                    todo.push(p);
                } else if let Some(n) = p.file_name().and_then(|n| n.to_str()) {
                    out.files.entry(n.to_ascii_lowercase()).or_insert(p);
                }
            }
        }
        out
    }

    fn read(&self, name: &str) -> Option<Vec<u8>> {
        std::fs::read(self.files.get(&name.to_ascii_lowercase())?).ok()
    }
}

/// What this machine has of MX vs. ATV Unleashed.
#[derive(Debug, Default)]
pub struct Sources {
    /// The `mxvatv_*` track mods, by id, each listed when first asked.
    mods: Vec<(String, PathBuf, OnceCell<Folder>)>,
    /// PC game folders (`MXvsATV.exe` beside `data/` and `media/`).
    games: Vec<PathBuf>,
}

impl Sources {
    /// `mods/tracks/mxvatv_*`, and the game folders given.
    pub fn new(mods: &Path, games: Vec<PathBuf>) -> Sources {
        let mut found: Vec<(String, PathBuf, OnceCell<Folder>)> = std::fs::read_dir(mods.join("tracks"))
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|e| {
                let name = e.file_name().to_str()?.to_ascii_lowercase();
                (name.starts_with("mxvatv_") && e.path().join("mod.json").is_file()).then(|| (name, e.path(), OnceCell::new()))
            })
            .collect();
        found.sort_by(|a, b| a.0.cmp(&b.0));
        Sources { mods: found, games }
    }

    /// The PC game folders on this machine: `OPENMX_MXVATV_PC` where it is set, and Steam's.
    pub fn games() -> Vec<PathBuf> {
        let mut out: Vec<PathBuf> = std::env::var_os("OPENMX_MXVATV_PC").map(PathBuf::from).into_iter().collect();
        let home = std::env::var_os("HOME").map(PathBuf::from);
        let mut steams: Vec<PathBuf> = Vec::new();
        for at in [".local/share/Steam", ".steam/steam", ".var/app/com.valvesoftware.Steam/.local/share/Steam", "Library/Application Support/Steam"] {
            steams.extend(home.iter().map(|h| h.join(at)));
        }
        for var in ["ProgramFiles(x86)", "ProgramFiles"] {
            steams.extend(std::env::var_os(var).map(|p| PathBuf::from(p).join("Steam")));
        }
        for steam in steams {
            let mut libraries = vec![steam.clone()];
            if let Ok(vdf) = std::fs::read_to_string(steam.join("steamapps/libraryfolders.vdf")) {
                // `"path"		"D:\\SteamLibrary"`
                libraries.extend(vdf.lines().filter_map(|l| {
                    let mut words = l.split('"').skip(1).step_by(2);
                    (words.next()? == "path").then(|| words.next().map(|p| PathBuf::from(p.replace("\\\\", "\\"))))?
                }));
            }
            for l in libraries {
                let Ok(list) = std::fs::read_dir(l.join("steamapps/common")) else { continue };
                out.extend(list.flatten().map(|e| e.path()).filter(|p| p.join("MXvsATV.exe").is_file()));
            }
        }
        let mut seen = BTreeSet::new();
        out.retain(|p| p.is_dir() && seen.insert(p.canonicalize().unwrap_or_else(|_| p.clone())));
        out
    }

    /// One word for what is here, another when a mod or a game folder comes or goes.
    pub fn key(&self) -> String {
        let all: Vec<String> = self.mods.iter().map(|m| m.0.clone()).chain(self.games.iter().map(|g| g.display().to_string())).collect();
        crate::mxa::sha256_hex(all.join("\n").as_bytes())[..16].to_owned()
    }

    fn folder(&self, i: usize) -> &Folder {
        self.mods[i].2.get_or_init(|| Folder::of(&self.mods[i].1))
    }

    fn mod_named(&self, id: &str) -> Option<usize> {
        self.mods.iter().position(|m| m.0 == id)
    }

    /// The first mod with a file, `first` asked before the others.
    fn with(&self, name: &str, first: Option<usize>) -> Option<usize> {
        let name = name.to_ascii_lowercase();
        first.into_iter().chain(0..self.mods.len()).find(|&i| self.folder(i).files.contains_key(&name))
    }

    /// A file of a game folder by its path there, whatever the case of its names.
    fn game_file(&self, path: &str) -> Option<Vec<u8>> {
        self.games.iter().find_map(|g| {
            let mut at = g.clone();
            for part in path.split(['/', '\\']).filter(|p| !p.is_empty()) {
                if part == ".." {
                    return None;
                }
                at = std::fs::read_dir(&at).ok()?.flatten().find(|e| e.file_name().to_str().is_some_and(|n| n.eq_ignore_ascii_case(part)))?.path();
            }
            std::fs::read(at).ok()
        })
    }
}

// ---- laid out -----------------------------------------------------------------------------------

/// The ground a track's scenery stands on: MXA's own height query, and how the document's space
/// becomes the mod's (add `shift`).
pub struct Ground<'a> {
    pub height: &'a dyn Fn(f32, f32) -> f32,
    pub shift: P3,
    pub width: f32,
    pub depth: f32,
    /// The mod's terrain: its last samples' x and z, and its highest point.
    pub end: P3,
}

/// A scenery's files, and its part of the scene.
#[derive(Debug, Default)]
pub struct Laid {
    /// By path in the mod folder.
    pub files: Vec<(String, Vec<u8>)>,
    names: BTreeSet<String>,
    /// More of the scene's `[Environment]`, and the sections after it.
    pub environment: String,
    pub sections: String,
    models: Vec<String>,
    objects: Vec<String>,
    /// The `.toy`, where there is one.
    pub toy: Option<String>,
    /// What the document names and this machine does not have.
    pub missing: BTreeSet<String>,
    /// The ground's mean colour, and its repeats to 64 samples.
    pub colour: [u8; 3],
    pub tiling: i32,
}

/// A thing's place: the rows its x, y and z axes point along, and where its origin is.
#[derive(Clone, Copy)]
struct Place {
    turn: [P3; 3],
    at: P3,
}

/// Unity's `Quaternion.Euler`: about z, then x, then y, in its left-handed frame.
fn turned([pitch, yaw, roll]: P3) -> [P3; 3] {
    let ((sx, cx), (sy, cy), (sz, cz)) = (pitch.to_radians().sin_cos(), yaw.to_radians().sin_cos(), roll.to_radians().sin_cos());
    let apply = |[x, y, z]: P3| {
        let (x, y) = (x * cz - y * sz, x * sz + y * cz);
        let (y, z) = (y * cx - z * sx, y * sx + z * cx);
        [x * cy + z * sy, y, z * cy - x * sy]
    };
    [apply([1.0, 0.0, 0.0]), apply([0.0, 1.0, 0.0]), apply([0.0, 0.0, 1.0])]
}

const UPRIGHT: [P3; 3] = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

fn vector(v: P3) -> String {
    format!("{:.6},{:.6},{:.6}", v[0], v[1], v[2])
}

fn add(a: P3, b: P3) -> P3 {
    [0, 1, 2].map(|k| a[k] + b[k])
}

/// The texture a flat colour is drawn with.
fn flat(colour: P3) -> Texture {
    let c = colour.map(|c| (c.clamp(0.0, 1.0) * 255.0).round() as u8);
    Texture { width: 8, height: 8, rgba: [c[0], c[1], c[2], 255].repeat(64) }
}

/// A box's twelve triangles, facing out.
fn cuboid(middle: P3, size: P3) -> Vec<[Corner; 3]> {
    let mut out = Vec::with_capacity(12);
    for axis in 0..3 {
        for way in [-1f32, 1.0] {
            let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
            let corner = |a: f32, b: f32| {
                let mut at = middle;
                at[axis] += way * size[axis] / 2.0;
                at[u] += a * size[u] / 2.0;
                at[v] += b * size[v] / 2.0;
                let mut normal = [0.0; 3];
                normal[axis] = way;
                Corner { at, normal, uv: [(a + 1.0) / 2.0, (b + 1.0) / 2.0] }
            };
            let (a, b, c, d) = (corner(-1.0, -1.0), corner(way, -way), corner(1.0, 1.0), corner(-way, way));
            out.extend([[a, b, c], [a, c, d]]);
        }
    }
    out
}

impl Laid {
    fn put(&mut self, path: String, bytes: Vec<u8>) {
        if self.names.insert(path.clone()) {
            self.files.push((path, bytes));
        }
    }

    fn stand(&mut self, model: &str, p: Place) {
        self.models.push(format!(
            "SLT={model}\r\nPosition={}\r\nLookVector={}\r\nUpVector={}\r\n",
            vector(p.at),
            vector(p.turn[2]),
            vector(p.turn[1])
        ));
    }

    /// A shape of its own: its parts' pictures, its model.
    fn shape(&mut self, name: &str, parts: Vec<(Texture, Vec<[Corner; 3]>)>) {
        let parts: Vec<Part> = parts
            .into_iter()
            .enumerate()
            .filter(|(_, (_, corners))| !corners.is_empty())
            .map(|(k, (picture, corners))| {
                let material = format!("{name}_{k}");
                let cut = picture.rgba.iter().skip(3).step_by(4).any(|&a| a < 128);
                self.put(format!("tex/{material}.pst"), files::pst(&picture, 512));
                self.put(format!("tex/{material}.psm"), files::psm(&material, cut).into_bytes());
                Part { material, corners }
            })
            .collect();
        self.put(format!("geo/{name}.psg"), files::psg(name, &parts));
    }

    /// One of MX vs. ATV's models with the materials and textures it draws, copied from a mod that has
    /// it; its name here, and the box around it.
    fn game_model(&mut self, from: &Sources, first: Option<usize>, model: &str, scale: f32) -> Option<String> {
        let low = model.to_ascii_lowercase();
        let name = if scale == 1.0 { low.clone() } else { format!("{low}_x{:08x}", scale.to_bits()) };
        if self.names.contains(&format!("geo/{name}.psg")) {
            return Some(name);
        }
        let folder = from.folder(from.with(&format!("{low}.psg"), first)?);
        let bytes = folder.read(&format!("{low}.psg"))?;
        let materials = game_render::psg::Model::parse(&bytes).ok()?.materials;
        let bytes = if scale == 1.0 { bytes } else { files::scaled_psg(&bytes, scale).ok()? };
        self.put(format!("geo/{name}.psg"), bytes);
        for m in materials {
            let m = m.to_ascii_lowercase();
            let mut textures = vec![m.clone()];
            if let Some(psm) = folder.read(&format!("{m}.psm")) {
                let said = game_render::ini::text(&psm);
                for value in said.lines().filter_map(|l| l.split(';').next()?.split_once('=')).map(|(_, v)| v.trim().to_ascii_lowercase()) {
                    let base = value.rsplit(['\\', '/']).next().unwrap_or_default();
                    textures.push(base.rsplit_once('.').map_or(base, |b| b.0).to_owned());
                }
                self.put(format!("tex/{m}.psm"), psm);
            }
            for t in textures {
                for file in [format!("{t}.pst"), format!("{t}.atm")] {
                    if let Some(b) = folder.read(&file) {
                        self.put(format!("tex/{file}"), b);
                    }
                }
            }
        }
        Some(name)
    }

    /// The ground's texture: the one named, else the one MXA falls back to, else plain dirt.
    fn paint(&mut self, id: &str, named: &str, scale: f32, spacing: f32, from: &Sources) {
        let detail = |file: &str| {
            let stem = file.rsplit('/').next().and_then(|f| f.rsplit_once('.')).map_or("", |f| f.0);
            let map = stem.to_ascii_lowercase();
            let i = from.mod_named(&format!("mxvatv_{}", map.strip_suffix("_d")?))?;
            Texture::parse(&from.folder(i).read(&format!("{map}.pst"))?).ok()
        };
        let low = named.to_ascii_lowercase();
        let found = if low.is_empty() {
            None
        } else if low.ends_with(".dxt") {
            detail(&low)
        } else {
            from.game_file(named).and_then(|b| if low.ends_with(".png") { files::png(&b).ok() } else { files::tga(&b).ok() })
        };
        if found.is_none() && !low.is_empty() {
            self.missing.insert(named.to_owned());
        }
        const FALLBACK: &str = "Data/Env/SX01/SX01_d.dxt";
        let mut picture = found.or_else(|| detail(&FALLBACK.to_ascii_lowercase())).unwrap_or_else(|| {
            self.missing.insert(FALLBACK.to_owned());
            dirt()
        });
        // The map is the ground's whole colour here, not a grain pressed into a page's.
        picture.rgba.iter_mut().skip(3).step_by(4).for_each(|a| *a = 255);
        self.colour = files::mean(&picture);
        self.put(format!("{id}_d.pst"), files::pst(&picture, 256));
        // The map starts again at every 16 samples, so only fours of repeats to 64 meet there.
        self.tiling = (((64.0 * spacing / scale / 4.0).round() as i32) * 4).max(4);
    }

    fn solids(&mut self, id: &str, solids: &[Solid], g: &Ground) {
        for (k, piece) in solids.iter().enumerate() {
            let Some((lo, hi)) = bounds(piece.points.iter().copied()) else { continue };
            // About its own middle, where a float is finest.
            let middle = [0, 1, 2].map(|k| (lo[k] + hi[k]) / 2.0);
            let points: Vec<P3> = piece.points.iter().map(|&p| sub(p, middle)).collect();
            for (n, triangles) in piece.triangles.chunks(files::COL_TRIANGLES).enumerate() {
                let Some(col) = files::col(&points, triangles) else { continue };
                let name = format!("{id}_solid{}_{n}", k + 1);
                self.solid(&name, col, add(middle, g.shift));
            }
        }
    }

    /// Unseen walls round a stadium's track. A stadium has no map edge to throw a rider back, as its own
    /// walls stop them on MX vs. ATV's tracks; here those stand off the ground's end, past which a
    /// rider would fall for ever.
    fn walls(&mut self, id: &str, spacing: f32, g: &Ground) {
        const THICK: f32 = 40.0;
        let ([x, top, z], low) = (g.end, -50.0);
        let high = top + 300.0;
        // The last sample's row is the ground's own end: a step inside it on every side.
        let (x0, x1, z0, z1) = (spacing, x - spacing, spacing, z - spacing);
        let (middle, tall) = ((low + high) / 2.0, high - low);
        let sides = [
            ([x0 - THICK / 2.0, middle, z / 2.0], [THICK, tall, z + 2.0 * THICK]),
            ([x1 + THICK / 2.0, middle, z / 2.0], [THICK, tall, z + 2.0 * THICK]),
            ([x / 2.0, middle, z0 - THICK / 2.0], [x + 2.0 * THICK, tall, THICK]),
            ([x / 2.0, middle, z1 + THICK / 2.0], [x + 2.0 * THICK, tall, THICK]),
        ];
        for (k, (at, size)) in sides.into_iter().enumerate() {
            let points: Vec<P3> = cuboid([0.0; 3], size).iter().flatten().map(|c| c.at).collect();
            let triangles: Vec<[u32; 3]> = (0..12).map(|t| [3 * t, 3 * t + 1, 3 * t + 2]).collect();
            let name = format!("{id}_edge{}", k + 1);
            self.solid(&name, files::col(&points, &triangles).expect("a box"), at);
        }
    }

    fn solid(&mut self, name: &str, col: Vec<u8>, at: P3) {
        self.put(format!("col/{name}.col"), col);
        self.objects.push(format!(
            "COL={name}.col\r\nPosition={}\r\nLookVector=0.000000,0.000000,1.000000\r\nUpVector=0.000000,1.000000,0.000000\r\n",
            vector(at)
        ));
    }

    /// The props' looks, by [`Scenery::props`]' order.
    fn props(&mut self, id: &str, sc: &Scenery, g: &Ground, from: &Sources, first: Option<usize>) {
        // Each solid prop's pieces of the collision, in the order MXA writes them.
        let mut pieces = sc.solids.iter();
        let mut of: HashMap<usize, Vec<&Solid>> = HashMap::new();
        for (i, _) in sc.props.iter().enumerate().filter(|(_, p)| p.collidable && !p.hidden) {
            for piece in pieces.by_ref() {
                of.entry(i).or_default().push(piece);
                if piece.triangles.len() < PIECE_TRIANGLES {
                    break;
                }
            }
        }
        // A custom model's box, or why it has no look.
        let mut customs: HashMap<&str, Option<(P3, P3)>> = HashMap::new();
        for (i, p) in sc.props.iter().enumerate().filter(|(_, p)| !p.hidden) {
            let ground = [p.x, (g.height)(p.x, p.z), p.z];
            let turn = turned(p.turn);
            let on_pivot = |(lo, hi): (P3, P3), scale: f32| {
                let pivot = [(lo[0] + hi[0]) / 2.0 * scale, lo[1] * scale, (lo[2] + hi[2]) / 2.0 * scale];
                let off = [0, 1, 2].map(|k| (0..3).map(|a| turn[a][k] * pivot[a]).sum::<f32>());
                Place { turn, at: add(sub(add(ground, [0.0, p.above, 0.0]), off), g.shift) }
            };
            let simple = match p.kind {
                Kind::Bale => Some("singlebale01"),
                Kind::Cone => Some("cone"),
                Kind::Fence => Some("fence_bell_a"),
                Kind::Tree => Some("palm01"),
                Kind::Game | Kind::Custom => None,
            };
            let game = if p.kind == Kind::Game { Some(p.model.as_str()) } else { simple.filter(|_| sc.game_assets) };
            if let Some(model) = game {
                if let Some(name) = self.game_model(from, first, model, p.scale) {
                    let bytes = &self.files.iter().find(|f| f.0 == format!("geo/{name}.psg")).expect("just put").1;
                    let shape = game_render::psg::Model::parse(bytes).ok();
                    let corners = shape.iter().flat_map(|m| m.triangles(0)).flat_map(|t| t.v).map(|v| [v.pos.x, v.pos.y, v.pos.z]);
                    // The copy is at the prop's size already.
                    let b = bounds(corners).unwrap_or_default();
                    self.stand(&name, on_pivot(b, 1.0));
                    continue;
                }
                self.missing.insert(model.to_ascii_lowercase());
            }
            if p.kind == Kind::Custom {
                // By its place in the list: two ids of 32 digits are longer than a .psg's name for a material.
                let place = sc.models.iter().position(|m| m.id == p.model);
                let name = format!("mxamodel_{}", place.unwrap_or_default() + 1);
                let b = *customs.entry(&p.model).or_insert_with(|| {
                    let parts = custom(&sc.models[place?].data).ok()?;
                    let b = bounds(parts.iter().flat_map(|q| q.1.iter().flatten()).map(|c| c.at))?;
                    self.shape(&name, parts);
                    Some(b)
                });
                if let Some(b) = b {
                    let mut named = name.clone();
                    if p.scale != 1.0 {
                        named = format!("{name}_x{:08x}", p.scale.to_bits());
                        let plain = self.files.iter().find(|f| f.0 == format!("geo/{name}.psg")).expect("put with its box").1.clone();
                        self.put(format!("geo/{named}.psg"), files::scaled_psg(&plain, p.scale).expect("a whole .psg"));
                    }
                    self.stand(&named, on_pivot(b, p.scale));
                    continue;
                }
                self.missing.insert(format!("model {}", p.model));
            }
            let s = p.scale;
            let boxes: Vec<(&str, P3, P3, P3, [P3; 3])> = match p.kind {
                Kind::Bale => vec![("bale", [8.0, 3.0, 3.0], [0.77, 0.81, 0.74], [0.0, 1.5, 0.0], turn)],
                Kind::Cone => vec![("cone", [2.0, 3.0, 2.0], [1.0, 0.31, 0.09], [0.0, 1.5, 0.0], turn)],
                Kind::Fence => vec![("fence", [18.0, 6.0, 1.0], [0.34, 0.4, 0.43], [0.0, 3.0, 0.0], turn)],
                Kind::Tree => vec![
                    ("trunk", [1.6, 16.0, 1.6], [0.2, 0.12, 0.07], [0.0, 8.0, 0.0], UPRIGHT),
                    ("canopy", [11.0, 13.0, 11.0], [0.15, 0.26, 0.12], [0.0, 19.0, 0.0], turn),
                ],
                Kind::Game | Kind::Custom => vec![],
            };
            for (what, size, colour, up, turn) in boxes {
                let name = format!("mxabox_{what}_x{:08x}", s.to_bits());
                if !self.names.contains(&format!("geo/{name}.psg")) {
                    self.shape(&name, vec![(flat(colour), cuboid([0.0; 3], size.map(|c| c * s)))]);
                }
                self.stand(&name, Place { turn, at: add(add(ground, up.map(|c| c * s)), g.shift) });
            }
            // A solid with no look of its own is drawn as its collision: nothing unseen to hit.
            if matches!(p.kind, Kind::Game | Kind::Custom)
                && let Some(pieces) = of.get(&i)
            {
                let Some((lo, hi)) = bounds(pieces.iter().flat_map(|s| s.points.iter().copied())) else { continue };
                let middle = [0, 1, 2].map(|k| (lo[k] + hi[k]) / 2.0);
                let corners = pieces
                    .iter()
                    .flat_map(|s| s.triangles.iter().map(|t| t.map(|i| sub(s.points[i as usize], middle))))
                    .filter_map(|t| {
                        let normal = unit(cross(sub(t[1], t[0]), sub(t[2], t[0])))?;
                        Some(t.map(|at| Corner { at, normal, uv: [0.0; 2] }))
                    })
                    .collect();
                let name = format!("{id}_shape{}", i + 1);
                self.shape(&name, vec![(flat([0.5, 0.5, 0.48]), corners)]);
                self.stand(&name, Place { turn: UPRIGHT, at: add(middle, g.shift) });
            }
        }
    }

    /// The stadium the document names, from its mod; `false` when it is not here.
    fn venue(&mut self, venue: &str, sc: &Scenery, g: &Ground, from: &Sources) -> Result<bool, String> {
        let Some(i) = from.mod_named(&format!("mxvatv_{}", venue.to_ascii_lowercase())) else { return Ok(false) };
        let res = Res::folder(&from.mods[i].1)?;
        let scene = game_render::ini::text(&res.read_whole(&format!("{venue}.scn"))?);
        let sections = game_render::ini::parse(&scene);
        let named = |n: &str| sections.iter().find(|s| s.name.eq_ignore_ascii_case(n));
        let environment = named("Environment").ok_or_else(|| format!("{venue}.scn has no [Environment]"))?;
        let trn = crate::openmx::terrain_bytes(&res, environment.get("TerrainFile").unwrap_or_default().trim())?;
        let origin = middle(&trn)?;
        let scale = sc.venue_scale;
        // A point of the stadium's scene, in the mod's space.
        let moved = |p: P3| add([0, 1, 2].map(|k| (p[k] - origin[k]) * scale + sc.venue_offset[k]), g.shift);
        let place = |s: &game_render::ini::Section, k: &str| s.numbers(k).filter(|v| v.len() == 3).map(|v| [v[0], v[1], v[2]]);
        let hidden: BTreeSet<u32> = sc.venue_hidden.iter().copied().collect();
        const TRACKSIDE: [&str; 8] = ["bale", "tuff", "gate", "bridge", "palm", "mule", "holeshot", "finish"];
        let count = named("StaticModels").and_then(|s| s.number("NumberOfStaticModels")).unwrap_or(0.0) as u32;
        let by_name: HashMap<String, &game_render::ini::Section> = sections.iter().rev().map(|s| (s.name.to_ascii_lowercase(), s)).collect();
        for k in 0..count {
            let Some(model) = by_name.get(&format!("model{}", k + 1)) else { continue };
            let Some(slt) = model.get("SLT").map(|n| n.trim().to_ascii_lowercase()) else { continue };
            if hidden.contains(&k) || !sc.venue_trackside && TRACKSIDE.iter().any(|t| slt.contains(t)) {
                continue;
            }
            let (Some(at), Some(name)) = (place(model, "Position"), self.game_model(from, Some(i), &slt, scale)) else { continue };
            // Its other lines (which way it faces, how it turns to the camera) as they are.
            let mut lines = format!("SLT={name}\r\nPosition={}\r\n", vector(moved(at)));
            for (key, value) in &model.keys {
                if !key.eq_ignore_ascii_case("SLT") && !key.eq_ignore_ascii_case("Position") {
                    lines.push_str(&format!("{key}={value}\r\n"));
                }
            }
            self.models.push(lines);
        }
        if sc.venue_lighting {
            if let Some(cube) = environment.get("CubeFile").map(|c| c.trim().to_ascii_lowercase()) {
                let stem = cube.strip_suffix(".cub").unwrap_or(&cube).to_owned();
                for file in [format!("{stem}.ps2.cub"), format!("{stem}.cub")] {
                    if let Some(b) = from.folder(i).read(&file) {
                        self.put(format!("skies/{file}"), b);
                        self.environment.push_str(&format!("CubeFile={cube}\r\n"));
                        break;
                    }
                }
            }
            let lights = named("Lights").and_then(|s| s.number("NumberOfLights")).unwrap_or(0.0) as u32;
            for name in ["Fog".to_owned(), "Lights".to_owned()].into_iter().chain((1..=lights).map(|n| format!("Light{n}"))) {
                let Some(section) = named(&name) else { continue };
                self.sections.push_str(&format!("\r\n[{name}]\r\n"));
                for (key, value) in &section.keys {
                    let distance = ["MinimumFogDistance", "MaximumFogDistance"].iter().any(|k| key.eq_ignore_ascii_case(k));
                    let spot = ["Position", "TargetPosition"].iter().any(|k| key.eq_ignore_ascii_case(k));
                    let value = match (section.number(key), place(section, key)) {
                        (Some(far), _) if distance => format!("{:.2}", far * scale),
                        (_, Some(at)) if spot => vector(moved(at)),
                        _ => value.clone(),
                    };
                    self.sections.push_str(&format!("{key}={value}\r\n"));
                }
            }
        }
        // What of the stadium's own `.toy` is about its crowd and not about a place on its track.
        let mut toy = String::from("[InStadium]\r\nInStadium=TRUE\r\n");
        if let Ok(own) = res.read_whole(&format!("{venue}.toy")) {
            for section in game_render::ini::parse(&game_render::ini::text(&own)) {
                if ["Crowd", "CameraFlash"].iter().any(|n| section.name.eq_ignore_ascii_case(n)) {
                    toy.push_str(&format!("\r\n[{}]\r\n", section.name));
                    section.keys.iter().for_each(|(k, v)| toy.push_str(&format!("{k}={v}\r\n")));
                }
            }
        }
        self.toy = Some(toy);
        Ok(true)
    }

    /// The stands and lights MXA draws around a stadium track without MX vs. ATV's stadiums.
    fn stands(&mut self, g: &Ground) {
        let (dark, light): (P3, P3) = ([0.14, 0.19, 0.23], [0.29, 0.39, 0.43]);
        let (w, d) = (g.width, g.depth);
        let mut parts = Vec::new();
        for i in 0..5 {
            let (k, y, off) = (i as f32, 4.0 + 5.0 * i as f32, 20.0 + 10.0 * i as f32);
            let colour = [0, 1, 2].map(|c| dark[c] + (light[c] - dark[c]) * k / 6.0);
            let ends = [-1f32, 1.0].iter().flat_map(|s| cuboid([0.0, y, s * (d / 2.0 + off)], [w + 100.0, 5.0, 10.0])).collect();
            let sides = [-1f32, 1.0].iter().flat_map(|s| cuboid([s * (w / 2.0 + off), y, 0.0], [10.0, 5.0, d + 120.0])).collect();
            parts.extend([(flat(colour), ends), (flat(dark), sides)]);
        }
        let corners = || [-1f32, 1.0].into_iter().flat_map(|x| [-1f32, 1.0].map(|z| (x * (w / 2.0 + 35.0), z * (d / 2.0 + 35.0))));
        parts.push((flat([0.3, 0.35, 0.38]), corners().flat_map(|(x, z)| cuboid([x, 55.0, z], [2.0, 110.0, 2.0])).collect()));
        parts.push((flat([0.95, 0.91, 0.75]), corners().flat_map(|(x, z)| cuboid([x, 112.0, z], [22.0, 7.0, 4.0])).collect()));
        self.shape("mxabox_stands", parts);
        self.stand("mxabox_stands", Place { turn: UPRIGHT, at: g.shift });
        self.toy = Some("[InStadium]\r\nInStadium=TRUE\r\n".into());
    }

    /// The scene's sections after its `[Environment]`.
    pub fn scene(&self) -> String {
        let mut out = format!("{}{}", self.environment, self.sections);
        out.push_str(&format!("\r\n[StaticModels]\r\nNumberOfStaticModels={}\r\n", self.models.len()));
        for (k, m) in self.models.iter().enumerate() {
            out.push_str(&format!("\r\n[Model{}]\r\n{m}", k + 1));
        }
        out.push_str(&format!("\r\n[CollisionObjects]\r\nNumberOfCollisionObjects={}\r\n", self.objects.len()));
        for (k, m) in self.objects.iter().enumerate() {
            out.push_str(&format!("\r\n[Object{}]\r\n{m}", k + 1));
        }
        out
    }
}

/// Lay out a track's scenery: `id` the mod's, `spacing` the feet between its terrain's samples.
pub fn lay(t: &crate::mxa::Track, id: &str, spacing: f32, g: &Ground, from: &Sources) -> Result<Laid, String> {
    let sc = &t.scenery;
    let mut out = Laid::default();
    out.paint(id, &t.ground_texture, sc.texture_scale, spacing, from);
    out.solids(id, &sc.solids, g);
    let stadium = t.environment == "Stadium";
    let venue = from.mod_named(&format!("mxvatv_{}", t.venue.to_ascii_lowercase())).filter(|_| stadium);
    out.props(id, sc, g, from, venue);
    if stadium {
        out.walls(id, spacing, g);
        let real = sc.game_assets && !t.venue.is_empty();
        // A stadium mod that does not read (it fails before anything of it is laid) is as one not here.
        if !(real && out.venue(&t.venue, sc, g, from).unwrap_or(false)) {
            if real {
                out.missing.insert(format!("stadium {}", t.venue));
            }
            out.stands(g);
        }
    }
    Ok(out)
}

/// A stadium's middle on its own map: half its terrain each way, and its floor, the height most of
/// it has to a quarter foot.
fn middle(trn: &[u8]) -> Result<P3, String> {
    let view = trnwrite::openmx_view(trn)?;
    let terrain = game_sim::track::Terrain::parse(&view)?;
    let [w, d] = terrain.samples().ok_or("the stadium's terrain is empty")?;
    let scale = terrain.scale.to_f32();
    let mut count: HashMap<i32, u32> = HashMap::new();
    for (x, z) in (0..d).flat_map(|z| (0..w).map(move |x| (x, z))) {
        if let Some(q) = terrain.cell(x, z, 1) {
            *count.entry((q.height[0].to_f32() * scale * 4.0).round() as i32).or_default() += 1;
        }
    }
    let floor = count.into_iter().max_by_key(|&(h, n)| (n, std::cmp::Reverse(h))).map_or(0, |c| c.0);
    Ok([w as f32 * scale / 2.0, floor as f32 / 4.0, d as f32 * scale / 2.0])
}

/// Plain dirt, for a machine with none of MX vs. ATV's: brown, with a grain that meets at its edges.
fn dirt() -> Texture {
    const N: usize = 128;
    let hash = |x: usize, y: usize, k: usize| {
        let v = (x * 0x9e37 + y * 0x79b9 + k * 0x1f35).wrapping_mul(0x2545_f491) & 0xffff_ffff;
        ((v ^ v >> 15).wrapping_mul(0x85eb_ca6b) >> 8 & 0xff) as f32 / 255.0 - 0.5
    };
    // Grain at four sizes, each blended between its own points and wrapped at the picture's edge.
    let grain = |x: usize, y: usize| {
        [(4usize, 14.0f32), (8, 12.0), (32, 12.0), (128, 16.0)]
            .iter()
            .enumerate()
            .map(|(k, &(n, much))| {
                let step = N / n;
                let (fx, fy) = ((x % step) as f32 / step as f32, (y % step) as f32 / step as f32);
                let at = |dx: usize, dy: usize| hash((x / step + dx) % n, (y / step + dy) % n, k);
                let row = |dy: usize| at(0, dy) + (at(1, dy) - at(0, dy)) * fx;
                (row(0) + (row(1) - row(0)) * fy) * much
            })
            .sum::<f32>()
    };
    let rgba = (0..N * N)
        .flat_map(|i| {
            let g = grain(i % N, i / N);
            let c = [122.0, 96.0, 70.0].map(|c: f32| (c + g).clamp(0.0, 255.0) as u8);
            [c[0], c[1], c[2], 255]
        })
        .collect();
    Texture { width: N, height: N, rgba }
}

// ---- a document's own models --------------------------------------------------------------------

fn base64(text: &str) -> Result<Vec<u8>, String> {
    let mut out = Vec::with_capacity(text.len() / 4 * 3);
    let (mut held, mut bits) = (0u32, 0);
    for c in text.bytes() {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            b'=' | b'\r' | b'\n' => continue,
            _ => return Err("a model that is not base64".into()),
        };
        held = held << 6 | u32::from(v);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((held >> bits) as u8);
            held &= (1 << bits) - 1;
        }
    }
    Ok(out)
}

fn gunzip(b: &[u8]) -> Result<Vec<u8>, String> {
    let cut = "a damaged model";
    if b.len() < 18 || b[..3] != [0x1f, 0x8b, 8] {
        return Err(cut.into());
    }
    let (flags, mut at) = (b[3], 10);
    if flags & 4 != 0 {
        at += 2 + usize::from(u16::from_le_bytes([b[10], b[11]]));
    }
    for _ in 0..(flags >> 3 & 1) + (flags >> 4 & 1) {
        at += b.get(at..).and_then(|b| b.iter().position(|&c| c == 0)).ok_or(cut)? + 1;
    }
    at += usize::from(flags & 2);
    let data = b.get(at..b.len() - 8).ok_or(cut)?;
    let out = miniz_oxide::inflate::decompress_to_vec_with_limit(data, MOST_MODEL_BYTES).map_err(|_| cut)?;
    let crc = u32::from_le_bytes(b[b.len() - 8..b.len() - 4].try_into().expect("4 bytes"));
    if crate::mxa::crc32(&out) == crc { Ok(out) } else { Err(cut.into()) }
}

/// A model the document carries (`data`, [`Custom`]): each material's picture and triangles. A
/// material whose picture does not read (it is a PNG or a JPEG) is drawn in its colour alone.
pub fn custom(data: &str) -> Result<Vec<(Texture, Vec<[Corner; 3]>)>, String> {
    let b = gunzip(&base64(data)?)?;
    let mut at = 0usize;
    let mut take = |n: usize| -> Result<&[u8], String> {
        let out = at.checked_add(n).and_then(|end| b.get(at..end)).ok_or("a model cut short")?;
        at += n;
        Ok(out)
    };
    let int = |b: &[u8]| u32::from_le_bytes([b[0], b[1], b[2], b[3]]);
    let floats = |b: &[u8]| b.chunks_exact(4).map(|c| f32::from_bits(int(c))).collect::<Vec<f32>>();
    let second = match int(take(4)?) {
        827_152_461 => false,
        843_929_677 => true,
        _ => return Err("not a model of TrackCore's".into()),
    };
    let materials = int(take(4)?);
    if !(1..=256).contains(&materials) {
        return Err(format!("a model of {materials} materials"));
    }
    let mut out = Vec::new();
    for _ in 0..materials {
        for _ in 0..2 {
            let n = int(take(4)?) as usize;
            take(n)?;
        }
        let colour = floats(take(16)?);
        if second {
            take(13 * 4)?;
        }
        let n = int(take(4)?) as usize;
        let image = take(n)?;
        let mut picture = if n == 0 { None } else { files::picture(image).ok() }.unwrap_or_else(|| flat([1.0; 3]));
        for p in picture.rgba.chunks_exact_mut(4) {
            (0..3).for_each(|k| p[k] = (f32::from(p[k]) * colour[k].clamp(0.0, 1.0)).round() as u8);
        }
        let verts = int(take(4)?) as usize;
        if verts % 3 != 0 {
            return Err("a model whose triangles are cut".into());
        }
        let stride = if second { 48 } else { 32 };
        let mut corners = Vec::new();
        for v in take(verts.checked_mul(stride).ok_or("a model cut short")?)?.chunks_exact(stride) {
            let f = floats(v);
            if f.iter().any(|f| !f.is_finite()) {
                return Err("a model with a corner nowhere".into());
            }
            // Unity's pictures start at the bottom.
            let normal = unit([f[3], f[4], f[5]]).unwrap_or([0.0, 1.0, 0.0]);
            corners.push(Corner { at: [f[0], f[1], f[2]], normal, uv: [f[6], 1.0 - f[7]] });
        }
        out.push((picture, corners.chunks_exact(3).map(|t| [t[0], t[1], t[2]]).collect()));
    }
    if at != b.len() {
        return Err("a model with more after its end".into());
    }
    Ok(out)
}

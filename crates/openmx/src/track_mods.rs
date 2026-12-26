//! Track mods (MD2): a track loaded from a folder rather than off the disc.
//!
//! The layout is openmx-mods' standard (`standard/OPENMX-TRACK-STANDARD.md`, its T1): a `mods/`
//! folder beside `settings.txt`, and in it `tracks/<id>/`, each with a `mod.json` and the files of the
//! source's track `.res` as loose files at their member paths — the scene, the terrain it names, the
//! `.col` shapes it places, textures, sky. The folder is read through [`Res::folder`], so every loader
//! that reads a disc track's archive reads a mod's folder the same way.
//!
//! What this module does is find them and refuse the broken ones: [`scan`] lists every track mod
//! whose `mod.json` has every required field right, reading that file and nothing else (MD18: it runs
//! at every start, over every mod installed), and says in one log line why each other one is left
//! out. [`find`], as a ride asks for one, checks its folder has exactly one `.scn` too; the scene and
//! the terrain it names are the ride's own load to read, and one that does not read is the ride's
//! error ("Could not ride" in the front end). Nothing in here can panic on a mod's bytes.
//!
//! The one file either reads beyond that is an MXA Track Studio `.mxatrack` dropped in `tracks/`
//! (MD259): [`import_mxa`] makes it a track mod folder once, and then it is listed like any other.
//!
//! A mod is not the disc's track: it has no second archive, so its bike, physics and follow camera
//! are a disc freeride's ([`FREERIDE`]), and it rides as a freeride. With no `mods/` folder, or with
//! the setting off, nothing here is called, so the pick and every ride are the disc's alone.

use game_render::disc::Res;
use game_sim::track;
use std::path::{Path, PathBuf};

/// The folder beside `settings.txt` the mods are in.
pub const MODS_DIR: &str = "mods";
/// The version of the standard this loader reads; a mod.json asking for a later one is left out.
pub const STANDARD: u64 = 1;
/// The disc freeride whose second archive (the bike's animation set, its physics and the follow
/// camera) a mod rides with, since a mod has none of its own: the first freeride, the shell's
/// default track.
pub const FREERIDE: &str = "free06";

/// One track mod that reads, as the pick lists it.
#[derive(Clone, Debug, PartialEq)]
pub struct ModTrack {
    /// The folder's name and `mod.json`'s `id`, `mxvatv_mc01`: what the pick and `--track` say.
    pub id: String,
    /// What the pick shows.
    pub name: String,
    /// The mod's folder.
    pub dir: PathBuf,
    /// The scene's file stem (`MC01`), which the shell builds the track's other names from
    /// (`<stem>_shadow_01.pst`, `<stem>.toy`) as it does from a disc track's name.
    pub stem: String,
    /// `mod.json`'s `spawn`, as the text of its numbers: where a freeride starts when it is not the
    /// scene's own `DefaultStartPosition`.
    pub spawn: Option<([String; 3], [String; 3])>,
}

impl ModTrack {
    /// The folder, as an archive every loader reads.
    pub fn open(&self) -> Result<Res, String> {
        crate::files::folder(&self.dir)
    }

    /// Put `mod.json`'s spawn into the scene the simulation reads, converted as the scene converts
    /// its own `DefaultStartPosition` (the scene's reader parses it, so the conversion is its).
    pub fn place_spawn(&self, scene: &mut track::Scene) -> Result<(), String> {
        let Some((at, dir)) = &self.spawn else { return Ok(()) };
        let text = format!(
            "[SceneInfo]\r\nDefaultStartPosition={}\r\nDefaultStartDirection={}\r\n[Environment]\r\nTerrainFile=-\r\n",
            at.join(","),
            dir.join(",")
        );
        let read = track::Scene::parse(text.as_bytes()).map_err(|e| format!("mod.json spawn: {e}"))?;
        scene.start = read.start;
        scene.start_direction = read.start_direction;
        Ok(())
    }
}

/// What [`scan`] found: the mods whose `mod.json` reads, in folder-name order, and a line for each
/// one left out.
#[derive(Debug, Default)]
pub struct Scan {
    pub tracks: Vec<Listed>,
    pub log: Vec<String>,
}

/// One track mod as the pick lists it, out of its `mod.json` alone (MD18).
#[derive(Clone, Debug, PartialEq)]
pub struct Listed {
    /// [`ModTrack::id`].
    pub id: String,
    /// [`ModTrack::name`].
    pub name: String,
    /// [`ModTrack::dir`].
    pub dir: PathBuf,
}

/// Every track mod under `mods` (the `mods/` folder itself). No folder is no mods and no lines.
/// An MXA track dropped in `tracks/` is made a mod first ([`import_mxa`]).
pub fn scan(mods: &Path) -> Scan {
    let mut out = Scan::default();
    #[cfg(not(target_arch = "wasm32"))]
    out.log.extend(import_mxa(mods));
    let dir = mods.join("tracks");
    let Ok(list) = crate::files::list(&dir) else { return out };
    let mut folders: Vec<PathBuf> = list.into_iter().filter(|l| l.dir).map(|l| l.path).collect();
    folders.sort();
    for folder in folders {
        let label = folder.file_name().map_or_else(|| folder.display().to_string(), |n| n.to_string_lossy().into_owned());
        match listing(&folder) {
            Ok(Some(t)) => out.tracks.push(Listed { id: t.id, name: t.name, dir: t.dir }),
            Ok(None) => {}
            Err(why) => out.log.push(format!("mods: tracks/{label} left out: {why}")),
        }
    }
    out
}

/// MXA Track Studio's tracks (MD259): each `tracks/*.mxatrack` not made a mod yet is read
/// ([`stitch::mxa::open`]) and written as the track mod `tracks/mxa_<id>/` beside it, its ground the
/// package's collision heights. The mod's `mod.json` keeps the file's name, size and time, so a file
/// already made is not read again and one saved over is made again. So is one laid out by an older
/// openMX ([`stitch::mxa::LAYOUT`]), and one that names things of MX vs. ATV's that were not on this
/// machine, once a `mxvatv_*` track mod or a game folder has come or gone (MD260). Two files of one track: the
/// first made keeps the folder while its file is there. A line for each file made or left out.
#[cfg(not(target_arch = "wasm32"))]
pub fn import_mxa(mods: &Path) -> Vec<String> {
    use stitch::jsonw::{J, o, s};
    let dir = mods.join("tracks");
    let Ok(list) = std::fs::read_dir(&dir) else { return Vec::new() };
    let mut files: Vec<PathBuf> = list.flatten().map(|e| e.path()).collect();
    files.sort();
    let (files, folders): (Vec<PathBuf>, Vec<PathBuf>) = files.into_iter().partition(|p| p.is_file());
    if !files.iter().any(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("mxatrack"))) {
        return Vec::new();
    }
    let from = stitch::mxascenery::Sources::new(mods, stitch::mxascenery::Sources::games());
    let key = from.key();
    // The stamps of the MXA mods already made: (folder, file, bytes, modified), no size (so made
    // again) where today's layout or what is here now would make another mod of it.
    let stamp_of = |folder: &Path| -> Option<(String, f64, f64)> {
        let json = Json::parse(&std::fs::read_to_string(folder.join("mod.json")).ok()?).ok()?;
        let m = json.get("mxatrack")?;
        let whole = json.get("missing").and_then(Json::arr).is_some_and(<[Json]>::is_empty);
        let current = m.get("layout").and_then(Json::f64) == Some(f64::from(stitch::mxa::LAYOUT)) && (whole || m.get("sources").and_then(Json::str) == Some(&key));
        let bytes = if current { m.get("bytes")?.f64()? } else { -1.0 };
        Some((m.get("file")?.str()?.to_string(), bytes, m.get("modified")?.f64()?))
    };
    let mut made: Vec<(PathBuf, (String, f64, f64))> = folders
        .into_iter()
        .filter(|f| f.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with("mxa_")))
        .filter_map(|f| Some((f.clone(), stamp_of(&f)?)))
        .collect();
    let mut log = Vec::new();
    for path in files {
        let Some(name) = path.file_name().and_then(|n| n.to_str()).map(str::to_string) else { continue };
        if !name.to_ascii_lowercase().ends_with(".mxatrack") {
            continue;
        }
        let Ok(meta) = std::fs::metadata(&path) else { continue };
        let bytes = meta.len() as f64;
        let modified = meta.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0.0, |d| d.as_secs() as f64);
        if made.iter().any(|(_, st)| *st == (name.clone(), bytes, modified)) {
            continue;
        }
        let stamp = (name.clone(), bytes, modified);
        let made_from = |id: &str| made.iter().rev().find(|(f, _)| f.ends_with(id)).map(|(_, st)| st.0.clone());
        let result = std::fs::read(&path).map_err(|e| e.to_string()).and_then(|b| stitch::mxa::open(&b)).and_then(|t| {
            let id = stitch::mxa::mod_id(&t)?;
            match made_from(&id) {
                Some(other) if other != name && dir.join(&other).is_file() => Err(format!("the same mod id as {other}, made {id} already")),
                None if dir.join(&id).exists() => Err(format!("tracks/{id} is there and was not made from an .mxatrack")),
                _ => {
                    let json = o(vec![("file", s(name.clone())), ("bytes", J::N(bytes)), ("modified", J::N(modified)), ("layout", J::N(f64::from(stitch::mxa::LAYOUT))), ("sources", s(key.clone()))]);
                    Ok(stitch::mxa::write_mod(&t, &dir, json, &from)?)
                }
            }
        });
        log.push(match result {
            Ok(folder) => {
                let line = format!("mods: tracks/{name} made the track mod {}", folder.file_name().unwrap_or_default().to_string_lossy());
                made.push((folder, stamp));
                line
            }
            Err(why) => format!("mods: tracks/{name} left out: {why}"),
        });
    }
    log
}

/// One track mod by its id, checked as [`scan`] checks it, and its folder for its one scene.
pub fn find(mods: &Path, id: &str) -> Result<ModTrack, String> {
    let folder = mods.join("tracks").join(id);
    #[cfg(not(target_arch = "wasm32"))]
    let imported = if id.starts_with("mxa_") { import_mxa(mods) } else { Vec::new() };
    #[cfg(target_arch = "wasm32")]
    let imported: Vec<String> = Vec::new();
    if !valid_id(id) || !crate::files::is_dir(&folder) {
        let why: String = imported.iter().map(|l| format!("; {l}")).collect();
        return Err(format!("no track mod {id} in {}{why}", mods.join("tracks").display()));
    }
    check(&folder)?.ok_or_else(|| format!("{}: not a track mod", folder.display()))
}

/// Every music pack under `mods` (P122), `(id, name, songs)`, in id order: `music/<id>/mod.json` of
/// kind `music`, its id the folder's and its name not empty, and how many entries its `songs` list
/// has. Only listed for the Mods page to switch on and off; the songs are MD7's to play.
pub fn music_packs(mods: &Path) -> Vec<(String, String, usize)> {
    let Ok(list) = crate::files::list(mods.join("music")) else { return Vec::new() };
    let mut out: Vec<(String, String, usize)> = list
        .into_iter()
        .filter_map(|e| {
            let id = e.path.file_name()?.to_str()?.to_string();
            let text = crate::files::read_to_string(e.path.join("mod.json")).ok()?;
            let json = Json::parse(&text).ok()?;
            let string = |key: &str| json.get(key).and_then(Json::str);
            let name = string("name")?.trim();
            let songs = match json.get("songs") {
                Some(Json::Arr(songs)) => songs.len(),
                _ => 0,
            };
            (string("kind")? == "music" && string("id")? == id && valid_id(&id) && !name.is_empty()).then(|| (id.clone(), name.to_string(), songs))
        })
        .collect();
    out.sort();
    out
}

/// Each listed mod's source game (MD11), `(id, game)`: its `mod.json`'s `source.game`, for the
/// pick's filters. A mod whose file does not say is left out, and the pick files it by its pack.
pub fn source_games(mods: &Path, ids: &[String]) -> Vec<(String, String)> {
    ids.iter()
        .filter(|id| valid_id(id))
        .filter_map(|id| {
            let text = crate::files::read_to_string(mods.join("tracks").join(id).join("mod.json")).ok()?;
            let json = Json::parse(&text).ok()?;
            let game = json.get("source")?.get("game")?.str()?.trim();
            (!game.is_empty()).then(|| (id.clone(), game.to_string()))
        })
        .collect()
}

/// Each listed mod's category (MD66), `(id, category)`: its `mod.json`'s `category` (openmx-mods'
/// standard §1: the source game's own kind of event, `Freestyle`, `Supercross`, …), as
/// [`category_word`] keeps it. A mod whose file has none is left out, and the pick lists it under
/// Other.
pub fn categories(mods: &Path, ids: &[String]) -> Vec<(String, String)> {
    ids.iter()
        .filter(|id| valid_id(id))
        .filter_map(|id| {
            let text = crate::files::read_to_string(mods.join("tracks").join(id).join("mod.json")).ok()?;
            let json = Json::parse(&text).ok()?;
            Some((id.clone(), category_word(json.get("category")?.str()?)?))
        })
        .collect()
}

/// A `category` as the pick and the store show it (MD66): plain text, at most 24 characters, `None`
/// when that leaves nothing.
pub fn category_word(s: &str) -> Option<String> {
    let s: String = s.chars().filter(|c| !c.is_control()).take(24).collect::<String>().trim().to_string();
    (!s.is_empty()).then_some(s)
}

/// Whether `id` is spelled as a mod's id may be: `[a-z0-9_]`, 1 to 40 of them, `<prefix>_<map>`.
/// No disc track's name has the underscore, so a mod can never take one's place.
pub fn valid_id(id: &str) -> bool {
    (1..=40).contains(&id.len())
        && id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
        && id.trim_matches('_').contains('_')
}

/// `Ok(None)` for a mod that is not a track (a world or a music pack, or a kind this build does not
/// know), which the standard says to skip quietly; `Err` for a broken one. [`listing`]'s `mod.json`,
/// and the folder's listing for its one `.scn` (no file in it is read).
fn check(folder: &Path) -> Result<Option<ModTrack>, String> {
    let Some(mut t) = listing(folder)? else { return Ok(None) };
    let res = crate::files::folder(folder)?;
    let scenes: Vec<&str> = res
        .entries()
        .iter()
        .map(|e| e.name.as_str())
        .filter(|n| n.to_ascii_lowercase().ends_with(".scn"))
        .collect();
    let scn = match scenes.as_slice() {
        [one] => one.to_string(),
        [] => return Err("no .scn".into()),
        more => return Err(format!("{} .scn files, and a track has one", more.len())),
    };
    let stem = scn.rsplit('\\').next().unwrap_or(&scn);
    t.stem = stem[..stem.len() - 4].to_string();
    Ok(Some(t))
}

/// A track mod out of its `mod.json` alone (MD18), every field the standard requires checked; its
/// `stem` is left empty, since only the folder's listing says it.
fn listing(folder: &Path) -> Result<Option<ModTrack>, String> {
    let name = folder.file_name().and_then(|n| n.to_str()).ok_or("the folder's name is not UTF-8")?;
    let path = folder.join("mod.json");
    let text = crate::files::read(&path).map_err(|e| format!("mod.json: {e}"))?;
    let text = String::from_utf8(text).map_err(|_| "mod.json is not UTF-8".to_string())?;
    let json = Json::parse(&text).map_err(|e| format!("mod.json: {e}"))?;
    let field = |key: &str| json.get(key).ok_or_else(|| format!("mod.json has no {key}"));
    let string = |key: &str| field(key)?.str().ok_or_else(|| format!("mod.json: {key} is not a string"));

    let standard = field("standard")?.num().and_then(|n| n.parse::<u64>().ok()).ok_or("mod.json: standard is not a whole number")?;
    if standard > STANDARD {
        return Err(format!("standard {standard}, and this build reads {STANDARD}"));
    }
    if string("kind")? != "track" {
        return Ok(None);
    }
    let id = string("id")?;
    if id != name {
        return Err(format!("mod.json's id {id:?} is not the folder's name"));
    }
    if !valid_id(id) {
        return Err(format!("{id:?} is not an id: [a-z0-9_], 1 to 40 of them, <prefix>_<map>"));
    }
    let title = string("name")?.trim();
    if title.is_empty() {
        return Err("mod.json's name is empty".into());
    }
    field("source")?.get("game").and_then(Json::str).ok_or("mod.json: source has no game")?;
    let version = string("version")?;
    if version.split('.').count() != 3 || !version.split('.').all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit())) {
        return Err(format!("mod.json: version {version:?} is not major.minor.patch"));
    }
    string("author")?;
    string("permission")?;
    match field("todo")? {
        Json::Arr(items) if items.iter().all(|i| i.str().is_some()) => {}
        _ => return Err("mod.json: todo is not a list of strings".into()),
    }
    let spawn = match json.get("spawn") {
        None => None,
        Some(s) => {
            let three = |key: &str| -> Result<[String; 3], String> {
                match s.get(key) {
                    Some(Json::Arr(v)) if v.len() == 3 => {
                        let n: Vec<String> = v.iter().filter_map(|n| n.num().map(str::to_string)).collect();
                        n.try_into().map_err(|_| format!("mod.json: spawn {key} is not three numbers"))
                    }
                    _ => Err(format!("mod.json: spawn {key} is not three numbers")),
                }
            };
            s.get("from").and_then(Json::str).filter(|f| !f.is_empty()).ok_or("mod.json: spawn has no from")?;
            Some((three("position")?, three("direction")?))
        }
    };

    let t = ModTrack { id: id.to_string(), name: title.to_string(), dir: folder.to_path_buf(), stem: String::new(), spawn };
    // The spawn's numbers, through the scene's own conversion.
    t.place_spawn(&mut track::Scene::default())?;
    Ok(Some(t))
}

/// Where on the disk the terrain a scene names is, in a folder `res` was opened from
/// ([`Res::folder`]), looked up as [`terrain_bytes`] looks it up: for reading part of it (MD18).
pub fn terrain_path(res: &Res, folder: &Path, named: &str) -> Result<PathBuf, String> {
    let tagged = match named.rsplit_once('.') {
        Some((stem, ext)) => format!("{stem}.ps2.{ext}"),
        None => named.to_string(),
    };
    let e = res
        .find_suffix(named)
        .or_else(|| res.find_suffix(&tagged))
        .ok_or_else(|| format!("no file ending in {named} or {tagged}"))?;
    Ok(folder.join(e.path()))
}

/// The terrain a scene names, looked up as the shell looks up a disc track's: the name as written,
/// then with the platform tag (`MC01.trn` → `MC01.ps2.trn`).
pub fn terrain_bytes(res: &Res, named: &str) -> Result<Vec<u8>, String> {
    if let Ok(bytes) = res.read_suffix(named) {
        return Ok(bytes);
    }
    let tagged = match named.rsplit_once('.') {
        Some((stem, ext)) => format!("{stem}.ps2.{ext}"),
        None => return Err(format!("no file ending in {named}")),
    };
    res.read_suffix(&tagged).map_err(|_| format!("no file ending in {named} or {tagged}"))
}

/// **Whether a mod's track is a stadium** (P242), as its source game decides it: the track's `.toy`
/// has `[InStadium] InStadium=` true. MX vs. ATV Unleashed's toy loader reads the key (missing: false)
/// onto the loaded world, and the game arms the map edge on a player's bike only where it is false —
/// so in its FMX arenas and supercross stadiums a rider at the edge is never shot off, and no edge
/// sound plays. MX Unleashed's own tracks never come here: its bike builder goes off the event's
/// league ([`game_sim::off_map::armed`]), and the port rides those as free rides.
///
/// The value is the bool the original's reader reads (`TRUE`/`FALSE`, `ON`/`OFF`, `Y`/`N`, else a
/// number), through the port's copy of MX Unleashed's ([`game_sim::phy::Section::flag`]).
pub fn in_stadium(toy: &[u8]) -> bool {
    game_sim::phy::Ini::parse_bytes(toy).section("InStadium").flag("InStadium", false)
}

// ---- mod.json ------------------------------------------------------------------------------------

/// Just enough JSON for `mod.json` (P232: the stitcher's, `stitch::json`, so the world it builds
/// and the shell read one way).
pub use stitch::json::Json;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mod_json_reads_and_keeps_numbers_as_written() {
        let j = Json::parse(r#"{"a": [1, -2.50, 3e2], "b": "x\\yé", "c": {"d": null, "e": true}}"#).unwrap();
        assert_eq!(j.get("a"), Some(&Json::Arr(vec![Json::Num("1".into()), Json::Num("-2.50".into()), Json::Num("3e2".into())])));
        assert_eq!(j.get("b").and_then(Json::str), Some("x\\yé"));
        assert_eq!(j.get("c").and_then(|c| c.get("e")), Some(&Json::Bool(true)));
        for bad in ["", "{", "{\"a\" 1}", "[1,]", "\"open", "{} x", "[[[[", "01x", "nul"] {
            assert!(Json::parse(bad).is_err(), "{bad:?}");
        }
        assert!(Json::parse(&"[".repeat(1000)).is_err());
    }

    #[test]
    fn a_stadium_is_the_toys_in_stadium_key() {
        // As MX vs. ATV's FS01.toy and Nat01.toy write it, with CRLF.
        assert!(in_stadium(b"[Crowd]\r\nCrowdPresent=TRUE\r\n\r\n[InStadium]\r\nInStadium=TRUE\r\n"));
        assert!(!in_stadium(b"[InStadium]\r\nInStadium=FALSE\r\n"));
        for yes in ["true", "On", "y", "1", "  TRUE  "] {
            assert!(in_stadium(format!("[instadium]\ninstadium={yes}\n").as_bytes()), "{yes}");
        }
        for no in ["off", "N", "0", "x"] {
            assert!(!in_stadium(format!("[InStadium]\nInStadium={no}\n").as_bytes()), "{no}");
        }
        // No section, no key, or the key in another section: not a stadium.
        for none in ["", "[Crowd]\nInStadium=TRUE\n", "[InStadium]\nStadium=TRUE\n"].map(str::as_bytes) {
            assert!(!in_stadium(none), "{:?}", String::from_utf8_lossy(none));
        }
    }

    /// MD259: an `.mxatrack` in `tracks/` is made a listed track mod once; saved over, made again;
    /// a second file of the same track, or a broken one, left out with a line.
    #[test]
    fn an_mxatrack_in_tracks_is_made_a_mod_once() {
        let mods = std::env::temp_dir().join(format!("openmx-md259-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&mods);
        std::fs::create_dir_all(mods.join("tracks")).unwrap();
        let n = 65u32;
        let t = stitch::mxa::Track {
            id: "TestTrack-1".into(),
            title: "Test Track".into(),
            author: "".into(),
            environment: "Outdoor".into(),
            venue: "SX01".into(),
            ground_texture: "".into(),
            description: "".into(),
            location: "".into(),
            width: 512.0,
            depth: 512.0,
            resolution: n,
            rows: n,
            surface: 0,
            heights: (0..n * n).map(|i| (i % n) as f32 * 0.25).collect(),
            surfaces: None,
            spawn: [0.0, 4.0, 0.0],
            direction: [0.0, 0.0, 1.0],
            scenery: Default::default(),
        };
        std::fs::write(mods.join("tracks/one.mxatrack"), stitch::mxa::package(&t, "")).unwrap();
        let first = scan(&mods);
        assert_eq!(first.log, ["mods: tracks/one.mxatrack made the track mod mxa_testtrack1"]);
        assert_eq!(first.tracks.iter().map(|l| (l.id.as_str(), l.name.as_str())).collect::<Vec<_>>(), [("mxa_testtrack1", "Test Track")]);
        assert_eq!(find(&mods, "mxa_testtrack1").unwrap().stem, "mxa_testtrack1");
        // Made already: nothing read, no line.
        assert!(scan(&mods).log.is_empty());
        // Made again (MD260) when an older openMX laid it out, and when it names something of MX vs.
        // ATV's that was not here and a mod of its has come since.
        let again = ["mods: tracks/one.mxatrack made the track mod mxa_testtrack1"];
        let meta = mods.join("tracks/mxa_testtrack1/mod.json");
        let said = std::fs::read_to_string(&meta).unwrap();
        let old = said.replace(&format!("\"layout\": {}", stitch::mxa::LAYOUT), "\"layout\": 1");
        assert_ne!(old, said);
        std::fs::write(&meta, old).unwrap();
        assert_eq!(scan(&mods).log, again);
        assert!(scan(&mods).log.is_empty());
        std::fs::create_dir_all(mods.join("tracks/mxvatv_nat01")).unwrap();
        std::fs::write(mods.join("tracks/mxvatv_nat01/mod.json"), "{}").unwrap();
        let log = scan(&mods).log;
        assert!(log.iter().any(|l| l == again[0]), "{log:?}");
        std::fs::remove_dir_all(mods.join("tracks/mxvatv_nat01")).unwrap();
        assert_eq!(scan(&mods).log, again);
        std::fs::write(mods.join("tracks/two.mxatrack"), stitch::mxa::package(&t, "")).unwrap();
        std::fs::write(mods.join("tracks/broken.MXATRACK"), b"PK not really").unwrap();
        let log = scan(&mods).log;
        assert_eq!(log.len(), 2, "{log:?}");
        assert!(log[0].starts_with("mods: tracks/broken.MXATRACK left out: "), "{log:?}");
        assert_eq!(log[1], "mods: tracks/two.mxatrack left out: the same mod id as one.mxatrack, made mxa_testtrack1 already");
        // Saved over (another size), it is made again.
        let titled = stitch::mxa::Track { title: "Test Track Two".into(), ..t };
        std::fs::remove_file(mods.join("tracks/two.mxatrack")).unwrap();
        std::fs::write(mods.join("tracks/one.mxatrack"), stitch::mxa::package(&titled, "")).unwrap();
        let again = scan(&mods);
        assert!(again.log.contains(&"mods: tracks/one.mxatrack made the track mod mxa_testtrack1".to_string()), "{:?}", again.log);
        assert_eq!(again.tracks[0].name, "Test Track Two");
        // A folder of that id not made from an .mxatrack is not written over.
        let hand = stitch::mxa::Track { id: "hand_made".into(), ..titled };
        std::fs::create_dir_all(mods.join("tracks/mxa_handmade")).unwrap();
        std::fs::write(mods.join("tracks/hand.mxatrack"), stitch::mxa::package(&hand, "")).unwrap();
        let log = scan(&mods).log;
        assert!(log.contains(&"mods: tracks/hand.mxatrack left out: tracks/mxa_handmade is there and was not made from an .mxatrack".to_string()), "{log:?}");
        let _ = std::fs::remove_dir_all(&mods);
    }

    #[test]
    fn ids_are_lowercase_with_a_prefix() {
        for good in ["mxvatv_mc01", "elev_n33w115", "a_b"] {
            assert!(valid_id(good), "{good}");
        }
        for bad in ["free06", "", "_x", "x_", "MXVATV_MC01", "a-b_c", &"a_".repeat(21)] {
            assert!(!valid_id(bad), "{bad}");
        }
    }
}

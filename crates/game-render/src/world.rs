//! A track loaded into memory, and the camera that looks at it.
//!
//! The pieces come from three places on the disc and have to be matched up by name: a scene's
//! `SLT=bale_single_02` is `geom\bale_single_02.psg` in the track's archive, whose mesh names a
//! material `bales_01_03`, which is `tex\bales_01_03.psm`, which names the texture `bales_01_03.pst`.
//! [`Assets`] does that matching once per model and then holds everything flat, so drawing can borrow
//! it all at once.

use crate::disc::Res;
use crate::mat::{M4, V3, v3};
use crate::psg::{Model, Tri};
use crate::pst::Texture;
use crate::raster::{Batch, Frame, Mode, Shade};
use crate::scene::{Material, Preset, Scene, Shading, TextureLod};
use std::collections::HashMap;

/// A model with its triangles already expanded and its textures already resolved.
///
/// What [`Assets::take_in`] took in: the models by their new names, and the textures' places.
#[derive(Clone, Debug, Default)]
pub struct Taken {
    pub models: Vec<String>,
    pub textures: std::ops::Range<usize>,
}

/// Cloned for a split screen's second rider and on (V22): a skinned model's triangles are its
/// pose, so each rider on the screen needs a copy of its own to be posed into.
#[derive(Clone)]
pub struct Loaded {
    pub model: Model,
    /// The finest level of detail, in model space.
    pub tris: Vec<Tri>,
    /// One texture index per material of the model; `None` where the material has no texture or the
    /// archive does not hold it.
    pub textures: Vec<Option<usize>>,
    /// One surface per material of the model, in the same order: how it is lit and laid over the
    /// frame (V25).
    pub surfaces: Vec<Surface>,
    /// How far the model reaches from its own origin, for culling.
    pub radius: f32,
}

/// What a material's `.psm` says about drawing it, beyond which texture: the light, the alpha test
/// and the blend of its first shader pass.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Surface {
    pub shading: Shading,
    /// Texels under this alpha (0..=255) are not drawn.
    pub cutoff: u8,
    /// Texels under this alpha are drawn but leave the depth buffer alone (V54): the GS's alpha test
    /// failing into the colour buffer only. At or under `cutoff` it changes nothing.
    pub depth_cutoff: u8,
    /// Mixed over the frame by alpha; `additive` adds instead.
    pub blend: bool,
    pub additive: bool,
    pub depth_write: bool,
    /// The material's texture is clamped at its edges along u and along v, not repeated.
    pub clamp: [bool; 2],
    /// A cut-out whose texels are near enough all or nothing, as leaves are: where a renderer
    /// samples a smaller level of the texture, whose alpha the averaging has thinned, the level's
    /// alpha is raised to keep the share of the picture the texture covers (V56, `eco::cut_out`;
    /// on the GPU by the mips themselves since V58).
    pub keep_coverage: bool,
    /// The level of its texture the original reads at a depth (B101a): the GPU path's models read
    /// no sharper than it.
    pub lod: TextureLod,
    /// Shows the view it is seen in rather than a texture ([`crate::big_screen`], F126).
    pub big_screen: bool,
}

impl Default for Surface {
    /// A material with no `.psm`, or one that says nothing: lit by the sun, opaque, and with the
    /// hole-punching cut-out every texture had before materials were read.
    fn default() -> Surface {
        Surface {
            shading: Shading::Diffuse,
            cutoff: 32,
            depth_cutoff: 0,
            blend: false,
            additive: false,
            depth_write: true,
            clamp: [false; 2],
            keep_coverage: false,
            lod: TextureLod::default(),
            big_screen: false,
        }
    }
}

impl Surface {
    pub fn of(m: &Material) -> Surface {
        // `(A - B) * C + D` with A = B weighs nothing by the texel's alpha: the GS writes D alone, and
        // D = 0 is the texel itself, opaque. free07's burnt cabins (doors, windows, rubble) and its
        // car are blended that way, and drawn mixed by their alpha (92% of the door's is 0) they
        // were all but gone (V60).
        let blend = match m.blend {
            Some([a, b, 0]) if a == b => false,
            other => other.is_some(),
        };
        // `(Cs - 0) * As + Cd`: the source is added rather than mixed.
        let additive = matches!(m.blend, Some([0, 2, 1]));
        // The alpha a texel needs to pass, in the decoder's doubled units (256: none passes). What a
        // `.psm` leaves out is the original's default material's: the test on, greater than, against
        // 0 — so only an empty texel is a hole, and the boxcars' and the scraper's texels of alpha
        // 1 to 15 are as solid as the rest (V54). `alphaTestOnOff = 0` draws every texel.
        let pass = if m.alpha_test_off {
            0
        } else {
            let r = m.alpha_reference.unwrap_or(0.0).clamp(0.0, 255.0) as u16;
            match m.alpha_test_method.unwrap_or(6) {
                0 => 256,
                1 => 0,
                // Greater or equal: a GS alpha of 128 decodes to 255, not 256.
                5 => (2 * r).min(255),
                // Greater, and the other methods, which no material on the disc names.
                _ if r >= 128 => 256,
                _ => (2 * r + 2).min(255),
            }
        };
        // A texel that fails but still lands in colour is drawn whatever its alpha, and only the ones
        // that pass hide what is behind them.
        let (cutoff, depth_cutoff) = match m.fail_keeps_color {
            true => (0, pass),
            false => (pass, 0),
        };
        // The big screen's picture has no holes to test for.
        let (cutoff, depth_cutoff) = if m.big_screen { (0, 0) } else { (cutoff, depth_cutoff) };
        Surface {
            shading: m.shading(),
            cutoff: cutoff.min(255) as u8,
            // When the test can never pass no texel writes depth, and depth_write says so.
            depth_cutoff: if depth_cutoff > 255 { 0 } else { depth_cutoff as u8 },
            blend,
            additive,
            depth_write: !m.no_depth_write && depth_cutoff <= 255,
            clamp: m.clamp,
            keep_coverage: false,
            lod: m.lod,
            big_screen: m.big_screen,
        }
    }
}

/// The files a material's pixels may be in, in the order they are tried: its texture as a `.pst`,
/// then as an `.atm`, then the `.atm` its `TextureAnimation` names (`unique` meaning its own name).
pub fn texture_files(material: &str, m: &Material) -> Vec<String> {
    let mut files = Vec::new();
    if let Some(t) = &m.texture {
        files.push(format!("{t}.pst"));
        files.push(format!("{t}.atm"));
    }
    match m.animation.as_deref() {
        Some(a) if a.eq_ignore_ascii_case("unique") => files.push(format!("{material}.atm")),
        Some(a) => files.push(format!("{a}.atm")),
        None => {}
    }
    files
}

/// A texture file decoded by its kind: a `.pst` whole, an `.atm` by its first frame; replaced if the
/// shell has a replacement for it (V84, [`crate::replace`]).
pub fn decode_texture(file: &str, bytes: &[u8]) -> Option<Texture> {
    decode_disc_texture(file, bytes).map(|t| crate::replace::swap_file(t, bytes))
}

/// [`decode_texture`], and the disc texture's key while replacements are on
/// ([`crate::replace::swap_keyed`]).
pub fn decode_texture_keyed(file: &str, bytes: &[u8]) -> Option<(Texture, Option<String>)> {
    decode_disc_texture(file, bytes).map(crate::replace::swap_keyed)
}

/// [`decode_texture`] as the disc has it, never replaced: what `--dump-textures` writes and keys.
pub fn decode_disc_texture(file: &str, bytes: &[u8]) -> Option<Texture> {
    if file.to_ascii_lowercase().ends_with(".atm") {
        Texture::parse_animation(bytes).ok()
    } else {
        Texture::parse(bytes).ok()
    }
}

/// How one vertex is lit by its material's class: the light the rasteriser multiplies its texel by.
///
/// A diffuse material takes the scene's sun on its normal plus the ambient fill, times the vertex
/// colour the artists painted (0x80 meaning "unchanged"); a prelit one has its light baked into that
/// colour and ignores the sun; a constant-colour one is one colour all over.
pub fn vertex_light(shading: Shading, light: &Lighting, normal: V3, color: [u8; 4]) -> [f32; 3] {
    let mut lit = [0.0f32; 3];
    let lambert = (-normal.dot(light.sun)).max(0.0);
    for c in 0..3 {
        let paint = color[c] as f32 / 128.0;
        lit[c] = match shading {
            Shading::Diffuse => (light.ambient[c] + light.sun_color[c] * lambert) * paint,
            Shading::Prelit => paint,
            Shading::Constant(rgba) => rgba[c] / 128.0,
            Shading::Plant { ambient, diffuse, top } => {
                plant_light(light.ambient, ambient, diffuse, top, plant_lambert(light.sun, normal))[c] * paint
            }
        };
    }
    lit
}

/// How much an MX vs. ATV plant's normal faces the sun (B149): the original's strip light drops
/// the sun's height and makes its direction unit again, so a plant takes the sun by the way it
/// faces across the ground alone. 0 behind, and 0 under a sun straight overhead.
pub fn plant_lambert(sun: V3, normal: V3) -> f32 {
    let flat = v3(sun.x, 0.0, sun.z);
    if flat.len() < 1e-6 {
        return 0.0;
    }
    (-normal.dot(flat.norm())).max(0.0)
}

/// An MX vs. ATV plant's light before its vertex colour (B149, read in R93): the ambient light's
/// colour times the scene's `EcoAmbientScale`, plus the same colour times `EcoDiffuseScale` and
/// `lambert`, each colour clamped at `top`. The sun's own colour takes no part.
pub fn plant_light(ambient: [f32; 3], ambient_scale: [f32; 3], diffuse_scale: [f32; 3], top: f32, lambert: f32) -> [f32; 3] {
    std::array::from_fn(|c| {
        (ambient[c] * ambient_scale[c] + ambient[c] * diffuse_scale[c] * lambert).clamp(0.0, top)
    })
}

/// The most light an MX vs. ATV plant takes (B155): 2, the GS modulate's top (a vertex colour of
/// 255 of 128). T58's GS dump of the original at Glamis shows plant colours up to twice the
/// ambient (137,141,171 of 128), so there is no clamp at 1 (128), as R93 had read.
pub const PLANT_LIGHT_TOP: f32 = 2.0;

/// The most light an MX vs. ATV plant's picture takes (B179): 1. The original clamps its colours at
/// 128 as it works them out (0x00473620), and four GS dumps of Glamis show pictures at 128,128,128
/// on the side the sun is on, never over.
pub const PICTURE_LIGHT_TOP: f32 = 1.0;

/// The member `file` names, from the first archive that has it by its whole name, and failing that
/// from the first with a member merely ending in it; the first `map` archives are tried last
/// ([`Assets::own`]).
pub fn read_member(archives: &[Res], map: usize, file: &str) -> Option<Vec<u8>> {
    let (map, own) = archives.split_at(map.min(archives.len()));
    let order = || own.iter().chain(map);
    order()
        .find_map(|a| a.read_whole(file).ok())
        .or_else(|| order().find_map(|a| a.read_suffix(file).ok()))
}

/// [`read_member`] by the whole name alone, never a bare ending (B87).
pub fn read_member_whole(archives: &[Res], map: usize, file: &str) -> Option<Vec<u8>> {
    let (map, own) = archives.split_at(map.min(archives.len()));
    own.iter().chain(map).find_map(|a| a.read_whole(file).ok())
}

/// Every model, material and texture a scene needs, loaded from the archives it is spread across.
#[derive(Default)]
pub struct Assets {
    pub models: HashMap<String, Loaded>,
    pub textures: Vec<Texture>,
    by_name: HashMap<String, usize>,
    /// What to load instead of the material a mesh names, lower-cased: a bike's `.sub` repaints the
    /// chassis it shares with every other bike.
    renames: HashMap<String, String>,
    missing: Vec<String>,
    /// Textures made rather than read, by file name lower-cased: a rider's own name and number
    /// painted over `NameDefault.pst` (P86). Answers before the archives do.
    made: HashMap<String, Texture>,
    /// Each texture's disc key, by its index, where it was decoded with replacements on (V86): what
    /// [`Assets::replace_keyed`] swaps when a replacement changes mid-ride.
    keys: HashMap<usize, String>,
    /// While the ride's own models load ([`Assets::own`]), how many of the archives at the front are
    /// the map's: they are searched last, and their answers are not these. 0 the rest of the time.
    map: usize,
    /// While a pack's model loads under a key of its own ([`Assets::load_key`]), the key's pack part
    /// (`mxvatv_fliers:`): its materials and textures are remembered apart from the disc's of the
    /// same names. Empty the rest of the time.
    scope: String,
    /// The animated textures' frames (B87, [`crate::texture_anim`]), by the first frame's index: the
    /// rest follow it in `textures`. The software renderer draws the first alone.
    animations: HashMap<usize, crate::texture_anim::Animation>,
    /// A `.pst` texture's own smaller levels as the disc has them, by its index (B101a,
    /// [`Texture::parse_levels`]): what the GPU path's solid levels are made of
    /// ([`crate::gpu::Mips::of_levels`]); an animated texture's for each frame (B104). None for a
    /// replaced or made texture.
    levels: HashMap<usize, std::sync::Arc<Vec<Texture>>>,
    /// The larger side of the disc's picture, by index, for each texture decoded with replacements
    /// on (B104): a replacement's levels are counted from it, as the original counts them
    /// ([`Assets::upscaled`]).
    disc_sides: HashMap<usize, usize>,
    /// The software renderer's coverage-kept levels of the cut-outs it has drawn (B157,
    /// [`crate::soft_levels`]), made the first time each is drawn.
    soft_levels: std::sync::Mutex<SoftLevels>,
}

/// [`Assets`]' coverage-kept levels: each chain's place by its texture and test, and the chains.
#[derive(Default)]
struct SoftLevels {
    ids: HashMap<(usize, u8), usize>,
    chains: Vec<std::sync::Arc<Vec<Texture>>>,
}

/// The larger side of `t`, at least 1.
fn side_of(t: &Texture) -> usize {
    t.width.max(t.height).max(1)
}

/// The key a pack's model is loaded under ([`Assets::load_key`]): the pack's id, a colon, the
/// model's file name.
pub fn pack_key(pack: &str, name: &str) -> String {
    format!("{pack}:{name}")
}

/// A model key's pack part, colon and all (empty for the disc's), and its file name.
pub fn split_key(key: &str) -> (&str, &str) {
    match key.rfind(':') {
        Some(i) => key.split_at(i + 1),
        None => ("", key),
    }
}

impl Assets {
    /// Paint one material with another's texture from now on. Set these before loading the models
    /// that use them; a model already loaded keeps the textures it was given.
    pub fn rename_materials(&mut self, pairs: &[(String, String)]) {
        for (from, to) in pairs {
            self.renames
                .insert(from.to_ascii_lowercase(), to.to_string());
        }
    }

    /// Answer a texture file with `texture` from now on instead of reading it, or read it again with
    /// `None`. Like [`Assets::rename_materials`] it is for models loaded after it.
    pub fn make_texture(&mut self, file: &str, texture: Option<Texture>) {
        match texture {
            Some(t) => self.made.insert(file.to_ascii_lowercase(), t),
            None => self.made.remove(&file.to_ascii_lowercase()),
        };
    }

    /// Load the bike's and the rider's models from their own archives first (MD67), with `map` the
    /// number of archives at the front of the list that are the track's; `own(0)` ends it. A map's
    /// `tex\red_tire.psm` painted the bike's `tire` yellow on West Junction, and a map with a
    /// material or texture of the very name of one of the bike's no longer stands in for it either:
    /// the materials and textures loaded meanwhile are remembered apart from the map's props'.
    pub fn own(&mut self, map: usize) {
        self.map = map;
    }

    /// What a material or texture file is remembered by: the map's and the ride's own apart.
    fn answer_key(&self, name: &str) -> String {
        match self.map {
            0 => format!("{}{name}", self.scope),
            _ => format!("own:{}{name}", self.scope),
        }
    }

    /// Load a model by its key (P325): a plain name is [`Assets::load`]'s, and `pack:name`
    /// ([`pack_key`]) loads the file `name` kept under the whole key, its materials and textures
    /// apart from the disc's too. A pack's flier files carry the disc's very names (`biplane`,
    /// `kiowa2`, `propconeblur`, `Pitts_body01`), and keyed by name whichever loaded first was drawn
    /// for both.
    pub fn load_key(&mut self, archives: &[Res], key: &str) -> bool {
        let (scope, name) = split_key(key);
        if scope.is_empty() {
            return self.load(archives, name);
        }
        let was = std::mem::replace(&mut self.scope, scope.to_string());
        let loaded = self.load_as(archives, name, key);
        self.scope = was;
        loaded
    }

    /// Load one model by the name a scene uses for it, from the first archive that has it. Returns
    /// false if the model is not on the disc or does not parse; the caller draws what it got.
    pub fn load(&mut self, archives: &[Res], name: &str) -> bool {
        if self.models.contains_key(name) {
            return true;
        }
        let file = format!("{name}.psg");
        let Some(bytes) = read_member(archives, self.map, &file) else {
            self.missing.push(file);
            return false;
        };
        let model = match Model::parse(&bytes) {
            Ok(m) => m,
            Err(e) => {
                self.missing.push(format!("{file}: {e}"));
                return false;
            }
        };
        let tris = model.triangles(0);
        let (textures, surfaces) = model
            .materials
            .iter()
            .map(|m| self.texture_of(archives, m))
            .unzip();
        let radius = tris
            .iter()
            .flat_map(|t| t.v.iter())
            .map(|v| v.pos.len())
            .fold(0.0f32, f32::max);
        self.models.insert(
            name.to_string(),
            Loaded {
                model,
                tris,
                textures,
                surfaces,
                radius,
            },
        );
        true
    }

    /// Load a model the scene places, [`Assets::load`] but with the placement standing in for the
    /// model's root node: the original draws a scene prop's vertices with the prop's own matrix and
    /// nothing above it. The exporter left one instance's rotation in the root of many of these files
    /// (free09's and free10's telephone wires, free06's pylons, bridges, fences, a runway), so that
    /// root turned on top of the scene's look and up laid a wire's sag sideways and stood a pylon
    /// off the line its wires hang from (V41).
    ///
    /// The path cars a track's `.toy` drives are loaded this way too: the original's car makes the
    /// same model object, and free06's train_car_03/04/05 carry a half turn in the root (V46).
    pub fn load_placed(&mut self, archives: &[Res], name: &str) -> bool {
        let fresh = !self.models.contains_key(name);
        if !self.load(archives, name) {
            return false;
        }
        if let Some(loaded) = self.models.get_mut(name).filter(|_| fresh) {
            for node in loaded.model.nodes.iter_mut().filter(|n| n.parent.is_none()) {
                node.local = M4::IDENTITY;
            }
            loaded.tris = loaded.model.triangles(0);
        }
        true
    }

    /// Load the model file `name` and keep it as `key`: a bike's chassis, which the shell knows by
    /// one name whichever file the bike's set draws it from (V37).
    pub fn load_as(&mut self, archives: &[Res], name: &str, key: &str) -> bool {
        if name == key {
            return self.load(archives, name);
        }
        if self.models.contains_key(key) {
            return true;
        }
        let first = self.models.remove(name);
        let loaded = self.load(archives, name);
        if let Some(m) = self.models.remove(name) {
            self.models.insert(key.to_string(), m);
        }
        if let Some(f) = first {
            self.models.insert(name.to_string(), f);
        }
        loaded
    }

    /// Load `name` a second time as `own`, painted with `pairs` over the renames already set: another
    /// rider on the one shared body in gear of their own (P37). The materials' earlier answers are not
    /// reused for it, and the renames and answers the first load left are back afterwards.
    pub fn load_repainted(&mut self, archives: &[Res], name: &str, own: &str, pairs: &[(String, String)]) -> bool {
        let saved = (std::mem::take(&mut self.by_name), self.renames.clone());
        self.rename_materials(pairs);
        let first = self.models.remove(name);
        let loaded = self.load(archives, name);
        if let Some(m) = self.models.remove(name) {
            self.models.insert(own.to_string(), m);
        }
        if let Some(f) = first {
            self.models.insert(name.to_string(), f);
        }
        (self.by_name, self.renames) = saved;
        loaded
    }

    /// The texture a material paints with, loading it if this is the first mesh to ask, and how the
    /// material is drawn.
    fn texture_of(&mut self, archives: &[Res], material: &str) -> (Option<usize>, Surface) {
        let map = self.map;
        self.resolve_whole_first(
            &|file: &str| read_member_whole(archives, map, file),
            &|file: &str| read_member(archives, map, file),
            material,
        )
    }

    /// [`Assets::texture_of`] against any reader of archive members, so it can be tried on bytes
    /// made up for a test.
    pub fn resolve(
        &mut self,
        read: &dyn Fn(&str) -> Option<Vec<u8>>,
        material: &str,
    ) -> (Option<usize>, Surface) {
        self.resolve_whole_first(read, read, material)
    }

    /// [`Assets::resolve`], with every one of the material's texture files tried by its whole name
    /// (`whole`) before any by a bare ending (`read`, which may also match whole). B87: a stadium's
    /// `seats_red` has no `seats_red.pst`, only `seats_red.atm`, and `seats_red.pst` ended
    /// `amateur_seats_red.pst`, so every supercross crowd was painted as its sparse top rows: opaque
    /// red chairs with a few people, where the original draws the full crowd over see-through seats
    /// (likewise `seats_blue` and `seats_gray`, which `empty_seats_gray.pst` ends).
    pub fn resolve_whole_first(
        &mut self,
        whole: &dyn Fn(&str) -> Option<Vec<u8>>,
        read: &dyn Fn(&str) -> Option<Vec<u8>>,
        material: &str,
    ) -> (Option<usize>, Surface) {
        let asked = material;
        // MD144b: MX vs. ATV Untamed ships its materials compiled only (`Striker_Plastics.psm.bpb`).
        let psm_of = |name: &str| read(&format!("{name}.psm")).or_else(|| read(&format!("{name}.psm.bpb")));
        // A repaint whose material no archive has keeps the mesh's own (V37): 500_03.sub paints its
        // pipe `CR-250_Exhaust`, which its archive does not ship, and ships the pipe's own
        // `rm-250_rs_02_exhaust` material and texture that nothing else on the bike uses.
        let renamed = self
            .renames
            .get(&material.to_ascii_lowercase())
            .and_then(|to| psm_of(to).map(|psm| (to.clone(), psm)));
        let (material, psm) = match renamed {
            Some(found) => (found.0, Some(found.1)),
            None => (material.to_string(), psm_of(material)),
        };
        let material = material.as_str();
        let asked_key = self.answer_key(asked);
        let Some(psm) = psm else {
            return (self.by_name.get(&asked_key).copied(), Surface::default());
        };
        let m = Material::parse(&crate::ini::text_of(&psm));
        let surface = Surface::of(&m);
        // Its picture is the view's (F126), whatever file's name ends as its material's does.
        if surface.big_screen {
            return (None, surface);
        }
        if let Some(&i) = self.by_name.get(&asked_key) {
            return (Some(i), surface);
        }
        let files = texture_files(material, &m);
        for reader in [whole, read] {
            for file in &files {
                if let Some(&i) = self.by_name.get(&self.answer_key(file)) {
                    self.by_name.insert(asked_key, i);
                    return (Some(i), surface);
                }
                let made = self.made.get(&file.to_ascii_lowercase()).cloned();
                let bytes = if made.is_none() { reader(file) } else { None };
                let Some((texture, key)) = made.map(|t| (t, None)).or_else(|| bytes.as_deref().and_then(|b| decode_texture_keyed(file, b))) else {
                    continue;
                };
                let i = self.textures.len();
                // The disc's own smaller levels (B101a), where the picture is still the disc's: a
                // replacement's levels are made from it.
                // An `.atm`'s first frame is a whole `.pst` with levels of its own too (B104).
                let disc = key.as_ref().is_none_or(|k| *k == crate::replace::key(&texture));
                if let Some(bytes) = bytes.as_deref().filter(|_| disc) {
                    let pst = if file.to_ascii_lowercase().ends_with(".atm") { crate::texture_anim::frames(bytes).first().copied() } else { Some(bytes) };
                    let levels = pst.map(Texture::parse_levels).unwrap_or_default();
                    if !levels.is_empty() {
                        self.levels.insert(i, std::sync::Arc::new(levels));
                    }
                }
                if key.is_some() {
                    let side = if disc { Some(side_of(&texture)) } else { bytes.as_deref().and_then(|b| decode_disc_texture(file, b)).map(|t| side_of(&t)) };
                    if let Some(side) = side {
                        self.disc_sides.insert(i, side);
                    }
                }
                self.textures.push(texture);
                if let Some(key) = key {
                    self.keys.insert(i, key);
                }
                if let Some(bytes) = bytes.filter(|_| file.to_ascii_lowercase().ends_with(".atm")) {
                    self.take_frames(i, &bytes, &psm);
                }
                self.by_name.insert(self.answer_key(file), i);
                self.by_name.insert(asked_key, i);
                return (Some(i), surface);
            }
        }
        (None, surface)
    }

    /// An `.atm`'s frames after its first (texture `first`), pushed behind it, when its material has a
    /// `TextureFrame` animator (B87). All of them or none: a frame that does not decode leaves the
    /// texture still.
    fn take_frames(&mut self, first: usize, atm: &[u8], psm: &[u8]) {
        let Some(animator) = crate::texture_anim::Animator::of(&crate::ini::text_of(psm)) else { return };
        let Some(more) = crate::texture_anim::frames(atm).iter().skip(1).map(|f| Texture::parse(f).ok().map(|t| (t, *f))).collect::<Option<Vec<_>>>() else {
            return;
        };
        if more.is_empty() {
            return;
        }
        let mut frames = vec![first];
        for (texture, pst) in more {
            let side = side_of(&texture);
            let (texture, key) = crate::replace::swap_keyed(texture);
            if key.is_some() {
                self.disc_sides.insert(self.textures.len(), side);
            }
            let i = self.textures.len();
            // Each frame's own levels as the disc has them (B104), as the first frame's.
            if key.as_ref().is_none_or(|k| *k == crate::replace::key(&texture)) {
                let levels = Texture::parse_levels(pst);
                if !levels.is_empty() {
                    self.levels.insert(i, std::sync::Arc::new(levels));
                }
            }
            self.textures.push(texture);
            if let Some(key) = key {
                self.keys.insert(i, key);
            }
            frames.push(i);
        }
        self.animations.insert(first, crate::texture_anim::Animation { frames, animator });
    }

    /// Texture `first`'s frames and how they play, if it is animated (B87).
    pub fn animation(&self, first: usize) -> Option<&crate::texture_anim::Animation> {
        self.animations.get(&first)
    }

    /// What could not be found, for a report at the end of a draw.
    pub fn missing(&self) -> &[String] {
        &self.missing
    }

    /// Take in another set's models and textures (MD15: a world tile's, loaded from its own folder on
    /// a thread of its own), each model under `prefix` and its name, and its textures after these.
    /// The other set's material and texture answers are not kept: what it loaded is final.
    pub fn take_in(&mut self, other: Assets, prefix: &str) -> Taken {
        let first = self.textures.len();
        self.textures.extend(other.textures);
        self.keys.extend(other.keys.into_iter().map(|(i, k)| (i + first, k)));
        self.levels.extend(other.levels.into_iter().map(|(i, l)| (i + first, l)));
        self.disc_sides.extend(other.disc_sides.into_iter().map(|(i, s)| (i + first, s)));
        for (i, mut a) in other.animations {
            a.frames.iter_mut().for_each(|f| *f += first);
            self.animations.insert(i + first, a);
        }
        let mut names = Vec::with_capacity(other.models.len());
        for (name, mut loaded) in other.models {
            for t in loaded.textures.iter_mut().flatten() {
                *t += first;
            }
            let name = format!("{prefix}{name}");
            self.models.insert(name.clone(), loaded);
            names.push(name);
        }
        names.sort();
        Taken { models: names, textures: first..self.textures.len() }
    }

    /// Let go of what [`Assets::take_in`] took: its models, and its textures' pixels. The textures'
    /// places stay, empty, so every other index still means what it did.
    pub fn let_go(&mut self, taken: &Taken) {
        for name in &taken.models {
            self.models.remove(name);
        }
        for t in taken.textures.clone() {
            self.keys.remove(&t);
            self.animations.remove(&t);
            self.levels.remove(&t);
            self.disc_sides.remove(&t);
            self.forget_soft_levels();
            if let Some(t) = self.textures.get_mut(t) {
                *t = Texture { width: 0, height: 0, rgba: Vec::new() };
            }
        }
    }

    /// The disc key texture `i` was decoded under, if replacements were on when it was.
    pub fn key_of(&self, i: usize) -> Option<&str> {
        self.keys.get(&i).map(String::as_str)
    }

    /// Put `texture` in the place of every texture decoded under `key` (V86: a replacement changed
    /// while the ride runs); which ones, in order, for the GPU renderer to upload again
    /// ([`crate::gpu::Renderer::reload_textures`]). The software renderer reads them from here, so it
    /// draws the new one from the next frame. A picture that is not whole changes nothing.
    pub fn replace_keyed(&mut self, key: &str, texture: &Texture) -> Vec<usize> {
        if !crate::replace::whole(texture) {
            return Vec::new();
        }
        let mut at: Vec<usize> = self.keys.iter().filter(|(_, k)| *k == key).map(|(&i, _)| i).collect();
        at.sort_unstable();
        for &i in &at {
            self.textures[i] = texture.clone();
            self.levels.remove(&i);
        }
        if !at.is_empty() {
            self.forget_soft_levels();
        }
        at
    }

    /// Drop the software renderer's coverage-kept levels (B157): a texture they were made of changed.
    fn forget_soft_levels(&mut self) {
        *self.soft_levels.get_mut().unwrap_or_else(|e| e.into_inner()) = SoftLevels::default();
    }

    /// The coverage-kept levels of texture `t` tested at `cutoff` (B157), made the first time they
    /// are asked for: the chain's number, as [`texel_of`] reads it, and its smallest level's.
    fn soft_chain(&self, t: usize, cutoff: u8) -> (usize, usize) {
        let mut soft = self.soft_levels.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(&id) = soft.ids.get(&(t, cutoff)) {
            return (id, soft.chains[id].len() - 1);
        }
        let chain = crate::soft_levels::coverage_levels(&self.textures[t], cutoff);
        let (id, last) = (soft.chains.len(), chain.len() - 1);
        soft.chains.push(std::sync::Arc::new(chain));
        soft.ids.insert((t, cutoff), id);
        (id, last)
    }

    /// Texture `i`'s own smaller levels as the disc has them, if it has them (B101a).
    pub fn levels(&self, i: usize) -> Option<std::sync::Arc<Vec<Texture>>> {
        self.levels.get(&i).cloned()
    }

    /// How many times texture `i` halves down to the disc's size (B104): 0 for the disc's own
    /// picture, 2 for a replacement four times as large. The original picks its level from depth
    /// counted on the disc's size, so a replacement reads that many levels further down.
    pub fn upscaled(&self, i: usize) -> u32 {
        let (Some(&disc), Some(t)) = (self.disc_sides.get(&i), self.textures.get(i)) else { return 0 };
        let (mut side, mut up) = (side_of(t), 0);
        while side >= 2 * disc {
            (side, up) = (side / 2, up + 1);
        }
        up
    }
}

/// Where the frame is looked at from.
#[derive(Clone, Copy, Debug)]
pub struct Camera {
    pub eye: V3,
    pub at: V3,
    /// Vertical field of view, in radians.
    pub fov: f32,
    pub near: f32,
    pub far: f32,
    /// The up the frame is drawn with, which tilts the horizon by its roll about the line of sight
    /// (V137: the first-person camera's rolled up); `None` is the world's ([`view_up`]).
    pub up: Option<V3>,
}

impl Camera {
    /// The chase camera the game starts a race with: behind the rider, a little above, looking just
    /// ahead of them. The distances are in the disc's own unit, which is a foot — a bike's model is
    /// seven and a half of them long and a terrain quad is three.
    pub fn behind(pos: V3, dir: V3) -> Camera {
        let dir = dir.norm();
        Camera {
            eye: pos.sub(dir.scale(22.0)).add(v3(0.0, 8.0, 0.0)),
            at: pos.add(dir.scale(8.0)).add(v3(0.0, 3.5, 0.0)),
            fov: 1.0,
            near: 0.05,
            far: 4000.0,
            up: None,
        }
    }

    /// The camera the game itself follows a rider with, from a preset of the track's `cpresets.ini`.
    /// `AngleY` turns it around the bike (180 is straight behind), `AngleX` is measured away from
    /// straight up, and the field of view in the file is the horizontal one — `aspect` is the shape of
    /// the frame it will be drawn into, which is what turns it into the vertical one the projection
    /// wants. The original reads that term out of its viewport too, so a frame that is not 4:3 is not
    /// the disc's 4:3 picture stretched: it keeps the horizontal sweep and takes the vertical one from
    /// its own shape.
    pub fn chase(pos: V3, dir: V3, preset: &Preset, aspect: f32) -> Camera {
        let dir = dir.norm();
        let yaw = preset.angle_y.to_radians();
        // `dir` turned about the up axis, so yaw 180 points from the bike back towards the camera.
        let (sin, cos) = (yaw.sin(), yaw.cos());
        let away = v3(dir.x * cos + dir.z * sin, 0.0, dir.z * cos - dir.x * sin).norm();
        let up_from_x = (90.0 - preset.angle_x).to_radians();
        let eye = pos
            .add(away.scale(preset.distance * up_from_x.cos()))
            .add(v3(0.0, preset.distance * up_from_x.sin(), 0.0));
        Camera {
            eye,
            at: pos.add(dir.scale(preset.look_ahead)),
            fov: view_fov(preset.fov, aspect),
            near: 0.05,
            far: 4000.0,
            up: None,
        }
    }

    /// The camera's focal length in pixels, for a frame this many pixels tall: the distance at which
    /// something one pixel across subtends the same angle as the frame's own height does at 1.
    ///
    /// This is the term the original keeps beside its projection and the only camera term its level
    /// of detail test reads ([`Model::group_for`]) — which is why that test follows the window: the
    /// same model in the same place is drawn finer into a taller frame, and coarser through a wider
    /// field of view.
    pub fn focal(&self, height: usize) -> f32 {
        (height as f32 / 2.0) / (self.fov / 2.0).tan()
    }

    /// The up this view is drawn with: its own, or the world's turned by [`view_roll`].
    pub fn up(&self) -> V3 {
        self.up.unwrap_or_else(|| view_up(self.eye, self.at))
    }

    /// World to clip, for a frame of the given shape.
    pub fn view_projection(&self, width: usize, height: usize) -> M4 {
        let aspect = width as f32 / height as f32;
        M4::look_at(self.eye, self.at, self.up())
            .mul(M4::perspective(self.fov, aspect, self.near, self.far))
    }
}

/// The roll every view is drawn with, in radians, as `f32` bits: 0 but under the shell's photo mode
/// (P385), whose free camera tilts the horizon. One for the whole picture, as photo mode is only
/// offered with one view.
static VIEW_ROLL: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// Sets the roll every view is drawn with ([`view_up`]); 0 puts the world's up back.
pub fn set_view_roll(radians: f32) {
    VIEW_ROLL.store(radians.to_bits(), std::sync::atomic::Ordering::Relaxed);
}

/// The roll every view is drawn with, in radians.
pub fn view_roll() -> f32 {
    f32::from_bits(VIEW_ROLL.load(std::sync::atomic::Ordering::Relaxed))
}

/// The up a camera at `eye` looking at `at` is drawn with: the world's, turned about the line of
/// sight by [`view_roll`]. With no roll it is the world's up exactly, so every view is as it was.
pub fn view_up(eye: V3, at: V3) -> V3 {
    let roll = view_roll();
    let up = v3(0.0, 1.0, 0.0);
    if roll == 0.0 {
        return up;
    }
    let z = at.sub(eye).norm();
    let x = up.cross(z).norm();
    let y = z.cross(x);
    let (s, c) = roll.sin_cos();
    y.scale(c).add(x.scale(s))
}

/// The disc's field of view — horizontal, in degrees — as the vertical one in radians that [`Camera`]
/// and [`M4::perspective`] want, for a viewport of the given aspect.
///
/// This is the original's own conversion, and `aspect` is a term it reads out of its viewport rather
/// than a constant: the engine builds its projection from the horizontal angle alone, takes the half
/// width at the near plane as `near * tan(fov / 2)`, and divides *that* by the viewport's aspect for
/// the half height. So the angle in `cpresets.ini` is horizontal on every shape of window and the
/// vertical angle follows the window — which is also what that projection does to a split screen's
/// half-height viewport: the full horizontal sweep, and about half the vertical one.
///
/// At 4:3 it answers the 68.997 degrees down that the frame in the human's save state was drawn with
/// (V2), from the 85 across that `Preset1` asks for.
pub fn vertical_fov(horizontal_degrees: f32, aspect: f32) -> f32 {
    let horizontal = horizontal_degrees.to_radians();
    2.0 * (horizontal / 2.0).tan().atan2(aspect)
}

/// The narrowest view the original ever draws: the side-by-side split's half of a 4:3 television,
/// two wide and three tall once the PS2's pixels are put back square.
pub const NARROWEST_VIEW: f32 = 2.0 / 3.0;
/// The widest: the stacked split's strip of a 16:9 one, which its widescreen mode rides on the full
/// screen's own presets.
pub const WIDEST_VIEW: f32 = 32.0 / 9.0;

/// [`vertical_fov`] for a view of any shape (V24): the original's own rule over every shape it ever
/// drew, and the angle along the view's short side held at that range's edge beyond it.
///
/// The disc has a widescreen mode of its own (its 480p widescreen, 720p and 1080i video modes), and
/// that mode is the same rule as the television's: the viewport's shape term is its pixel shape times
/// the display's aspect, 16:9 instead of 4:3, and the projection keeps the preset's horizontal angle.
/// So a wider screen sees no further sideways and less up and down. Between a 2:3 view and a 32:9 one
/// that is exactly what is drawn here. Past them the original has nothing to say, and the port widens
/// rather than crops: a view wider than 32:9 keeps 32:9's vertical angle and grows sideways (Hor+), and
/// one narrower than 2:3 — a portrait window — keeps 2:3's vertical angle and narrows sideways, rather
/// than the vertical sweep opening towards a fish-eye.
pub fn view_fov(horizontal_degrees: f32, aspect: f32) -> f32 {
    vertical_fov(horizontal_degrees, aspect.clamp(NARROWEST_VIEW, WIDEST_VIEW))
}

/// How a scene's lights and fog are applied, pulled out of the `.scn` once.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lighting {
    pub sun: V3,
    pub sun_color: [f32; 3],
    pub ambient: [f32; 3],
    pub fog_color: [u8; 3],
    /// Where the original's fog starts and ends ([`Scene::fog_range`]), not the scene's minimum and
    /// maximum.
    pub fog_near: f32,
    pub fog_far: f32,
}

impl Lighting {
    pub fn of(scene: &Scene) -> Lighting {
        let (fog_near, fog_far) = scene.fog_range();
        Lighting {
            sun: scene.sun(),
            sun_color: scene.sun_color(),
            ambient: scene.ambient(),
            fog_color: scene.fog_color,
            fog_near,
            fog_far,
        }
    }

    /// Several lightings mixed by their shares (MD9: a world's maps' across a join): every colour and
    /// distance by share, the sun's direction too and then made unit again. `None` for no share.
    pub fn blend(parts: &[(Lighting, f32)]) -> Option<Lighting> {
        let total: f32 = parts.iter().map(|(_, w)| w.max(0.0)).sum();
        if parts.is_empty() || total <= 0.0 {
            return None;
        }
        let mix3 = |of: &dyn Fn(&Lighting) -> [f32; 3]| {
            parts.iter().fold([0.0f32; 3], |a, (l, w)| {
                let c = of(l);
                [0, 1, 2].map(|k| a[k] + c[k] * w.max(0.0) / total)
            })
        };
        let mix = |of: &dyn Fn(&Lighting) -> f32| parts.iter().map(|(l, w)| of(l) * w.max(0.0) / total).sum::<f32>();
        let sun = mix3(&|l| [l.sun.x, l.sun.y, l.sun.z]);
        let first = &parts.iter().max_by(|a, b| a.1.total_cmp(&b.1))?.0;
        let sun = match v3(sun[0], sun[1], sun[2]) {
            s if s.len() > 1e-6 => s.norm(),
            _ => first.sun,
        };
        Some(Lighting {
            sun,
            sun_color: mix3(&|l| l.sun_color),
            ambient: mix3(&|l| l.ambient),
            fog_color: mix3(&|l| l.fog_color.map(f32::from)).map(|c| c.round().clamp(0.0, 255.0) as u8),
            fog_near: mix(&|l| l.fog_near),
            fog_far: mix(&|l| l.fog_far),
        })
    }
}

/// How far the world is drawn (V32): the original's fog and far clip, or the whole map.
///
/// The original fogs every track over [`Scene::fog_range`] — on every scene but nat08 from
/// `1 - Haziness` of the way to 64 ft short of `MaximumFogDistance`, to `MaximumFogDistance` — and its
/// race viewport's far clip plane is that same end (the fog object hands its end to the viewport's
/// far setter; the human's freeride save state reads near 2.4, far 1000), so nothing past the fog's
/// end is drawn at all. `Full` draws the whole map from anywhere, with a light
/// haze past the original's fog end for depth that never hides more than [`HAZE_MAX`] of a colour
/// (on a map the original's fog already reaches across, that fog itself, B101).
/// `Far` is the original's fog and far clip with every distance [`FAR_FOG`] times as far: its look,
/// and a real end the cull can stop at, which a world many maps across needs. `Farther` is the same
/// [`FARTHER_FOG`] times as far (V95), between `Far` and the whole map. Only the picture changes: nothing here is read by the simulation.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Graphics {
    /// The original's look: its fog colour, fog start and end, and its far clip.
    Original,
    /// No draw distance: the whole map, everywhere, under a light haze; the original's own fog on
    /// a map that fits inside it (B101).
    #[default]
    Full,
    /// The original's fog and far clip, [`FAR_FOG`] times as far out.
    Far,
    /// The original's fog and far clip, [`FARTHER_FOG`] times as far out.
    Farther,
    /// The original's fog and far clip, this many times as far out (P276): the Fog slider's steps
    /// that have no name of their own. Made by [`Graphics::times`], which gives 1, [`FAR_FOG`] and
    /// [`FARTHER_FOG`] their names, so one distance is one value.
    Times(u8),
}

/// How many times further than the original's `Graphics::Far` starts its fog, ends it and clips.
pub const FAR_FOG: f32 = 4.0;

/// How many times further than the original's `Graphics::Farther` starts its fog, ends it and clips.
pub const FARTHER_FOG: f32 = 8.0;

/// How many times the original's the Fog slider's furthest fog is (P276), short of the whole map:
/// twice [`FARTHER_FOG`], a far clip of 16,000 ft on a 1,000 ft fog, inside the whole map's own
/// reach of twice a map's span, so the GPU's cull and streaming draw no more than they do for it.
pub const FOG_MOST: u8 = 16;

/// The most of the fog's colour `Graphics::Full`'s haze mixes into anything, however far.
pub const HAZE_MAX: f32 = 0.3;

/// How a view's fog is applied: the factor is `clamp((d - near) / (far - near), 0, max)` of the fog's
/// colour at `d` feet from the eye, and nothing past `reach` feet is drawn at all.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fog {
    pub near: f32,
    pub far: f32,
    pub max: f32,
    pub reach: f32,
}

impl Graphics {
    pub const ALL: [Graphics; 4] = [Graphics::Full, Graphics::Farther, Graphics::Far, Graphics::Original];

    /// The Fog slider's steps (P276), nearest first: the original's, then further out up to
    /// [`FOG_MOST`] times as far, then the whole map.
    pub const SLIDER: [Graphics; 9] = [
        Graphics::Original,
        Graphics::Times(2),
        Graphics::Times(3),
        Graphics::Far,
        Graphics::Times(6),
        Graphics::Farther,
        Graphics::Times(12),
        Graphics::Times(FOG_MOST),
        Graphics::Full,
    ];

    /// The original's fog `k` times as far out, by its name where it has one.
    pub const fn times(k: u8) -> Graphics {
        match k {
            0 | 1 => Graphics::Original,
            4 => Graphics::Far,
            8 => Graphics::Farther,
            k => Graphics::Times(k),
        }
    }

    /// How many times the original's its fog and far clip are, or `None` for the whole map's.
    pub fn multiple(self) -> Option<f32> {
        match self {
            Graphics::Original => Some(1.0),
            Graphics::Full => None,
            Graphics::Far => Some(FAR_FOG),
            Graphics::Farther => Some(FARTHER_FOG),
            Graphics::Times(k) => Some(f32::from(k.max(1))),
        }
    }

    /// `--graphics`' word, and the settings file's.
    pub fn word(self) -> &'static str {
        match self {
            Graphics::Original => "original",
            Graphics::Full => "full",
            Graphics::Far => "far",
            Graphics::Farther => "farther",
            Graphics::Times(2) => "x2",
            Graphics::Times(3) => "x3",
            Graphics::Times(6) => "x6",
            Graphics::Times(12) => "x12",
            Graphics::Times(16) => "x16",
            // Only the slider's steps are ever made; the nearest named one otherwise.
            Graphics::Times(k) if k < 8 => "far",
            Graphics::Times(_) => "farther",
        }
    }

    /// The word's, any of [`Graphics::ALL`]'s or the slider's.
    pub fn from_word(w: &str) -> Option<Graphics> {
        Graphics::ALL.into_iter().chain(Graphics::SLIDER).find(|g| g.word() == w)
    }

    /// The settings screen's name for it.
    pub fn label(self) -> &'static str {
        match self {
            Graphics::Original => "Original",
            Graphics::Full => "Whole map",
            Graphics::Far => "Far fog",
            Graphics::Farther => "Farther fog",
            Graphics::Times(_) => "Farther fog",
        }
    }

    /// The fog a view is drawn with, for a map whose farthest two points are `span` feet apart.
    ///
    /// `Original` is the disc's: the scene's fog, and the far clip at its end. `Full` reaches past the
    /// whole map and starts its haze where the original's fog ends, at its most `span` further on.
    /// On a map the original's fog already reaches across (`span` within its end: the supercross
    /// stadiums, about 1,090 ft across against a fog end of 2,000), its far clip hides nothing, and
    /// `Full` keeps that fog whole (B101): its haze is part of the stands' look, and without it
    /// sx24's crowd was a fifth darker and its seat edge brighter than the original's.
    /// `Far` is `Original` with its start, end and reach [`FAR_FOG`] times as far, `Farther` with them
    /// [`FARTHER_FOG`] times.
    pub fn fog(self, light: &Lighting, span: f32) -> Fog {
        match self.multiple() {
            Some(k) => Fog { near: k * light.fog_near, far: k * light.fog_far, max: 1.0, reach: k * light.fog_far },
            None if span > 0.0 && span <= light.fog_far => Fog {
                near: light.fog_near,
                far: light.fog_far,
                max: 1.0,
                reach: f32::INFINITY,
            },
            None => Fog {
                near: light.fog_far,
                far: light.fog_far + span.max(1.0),
                max: HAZE_MAX,
                reach: f32::INFINITY,
            },
        }
    }

    /// Where the projection's far plane goes: the original's far clip, or past anything on a map
    /// `span` feet across, seen from anywhere on it.
    pub fn far_clip(self, light: &Lighting, span: f32) -> f32 {
        match self.multiple() {
            Some(k) => k * light.fog_far,
            None => (2.0 * span).max(light.fog_far).max(10_000.0),
        }
    }
}

/// Draw one model, placed by `transform`, into `frame`.
///
/// Returns how many triangles it put through the rasteriser, which is the only progress report a batch
/// render gets.
pub fn draw_model(
    frame: &mut Frame,
    loaded: &Loaded,
    assets: &Assets,
    transform: M4,
    view_projection: M4,
    eye: V3,
    light: &Lighting,
) -> usize {
    let mut batch = Batch::new(frame.width, frame.height);
    let drawn = [false, true]
        .into_iter()
        .map(|late| queue_model(&mut batch, loaded, assets, transform, view_projection, eye, light, 1.0, late))
        .sum();
    frame.draw(&batch, &texel_of(assets), light.fog_color);
    drawn
}

/// [`draw_model`] dissolved to `cover` (0 to 1) by the pattern that brings the trees in (V55): the
/// software path's faint machine, a marker's ghost car (F103), where the GPU blends it see-through.
#[allow(clippy::too_many_arguments)]
pub fn draw_model_covered(
    frame: &mut Frame,
    loaded: &Loaded,
    assets: &Assets,
    transform: M4,
    view_projection: M4,
    eye: V3,
    light: &Lighting,
    cover: f32,
) -> usize {
    let mut batch = Batch::new(frame.width, frame.height);
    let drawn = [false, true]
        .into_iter()
        .map(|late| queue_model(&mut batch, loaded, assets, transform, view_projection, eye, light, cover, late))
        .sum();
    frame.draw(&batch, &texel_of(assets), light.fog_color);
    drawn
}

/// [`draw_model_covered`] laid over the frame see-through at `see` (B164), as the GPU draws an
/// actor below alpha 1: a fading MX vs. ATV plant model ([`soft_see`]).
#[allow(clippy::too_many_arguments)]
pub fn draw_model_seen(
    frame: &mut Frame,
    loaded: &Loaded,
    assets: &Assets,
    transform: M4,
    view_projection: M4,
    eye: V3,
    light: &Lighting,
    cover: f32,
    see: f32,
) -> usize {
    let mut batch = Batch::new(frame.width, frame.height);
    let drawn = [false, true]
        .into_iter()
        .map(|late| queue_model_seen(&mut batch, loaded, assets, transform, view_projection, eye, light, cover, see, late))
        .sum();
    frame.draw(&batch, &texel_of(assets), light.fog_color);
    drawn
}

/// A queued model triangle's texel: its tag is its texture's index in [`Assets::textures`] plus one,
/// and 0 is untextured, flat white. The tag's top two bits are its material's clamp along u and v
/// ([`tag_of`]). With [`KEEP`], the index is instead of a chain of coverage-kept levels
/// ([`Assets::soft_chain`]), and the level read is under [`LEVEL_SHIFT`].
fn texel_of(assets: &Assets) -> impl Fn(u32, f32, f32) -> [u8; 4] + Sync + '_ {
    let chains = assets.soft_levels.lock().unwrap_or_else(|e| e.into_inner()).chains.clone();
    move |tag, u, v| match tag & !(CLAMP_U | CLAMP_V) {
        0 => [255, 255, 255, 255],
        // Drawn with no picture of the view, the big screen is off.
        BIG_SCREEN => [0, 0, 0, 255],
        t if t & KEEP != 0 => {
            let chain = &chains[(t & INDEX) as usize - 1];
            let level = &chain[(((t >> LEVEL_SHIFT) & 15) as usize).min(chain.len() - 1)];
            let clamp = |c: f32, on: bool| if on { c.clamp(0.0, 0.999_999) } else { c };
            level.sample(clamp(u, tag & CLAMP_U != 0), clamp(v, tag & CLAMP_V != 0))
        }
        t if t & SMOOTH != 0 => smooth_texel(&assets.textures[(t & INDEX) as usize - 1], u, v, [tag & CLAMP_U != 0, tag & CLAMP_V != 0]),
        t => {
            // Just short of 1, which the wrap would take back round to the first texel.
            let clamp = |c: f32, on: bool| if on { c.clamp(0.0, 0.999_999) } else { c };
            assets.textures[t as usize - 1].sample(clamp(u, tag & CLAMP_U != 0), clamp(v, tag & CLAMP_V != 0))
        }
    }
}

/// `t` read bilinearly at `(u, v)` (B160, [`reads_smooth`]): wrapped as [`Texture::sample_smooth`],
/// or along a `clamp`ed side held at its edge texels, as the GPU's clamp, not mixed with the far edge.
fn smooth_texel(t: &Texture, u: f32, v: f32, clamp: [bool; 2]) -> [u8; 4] {
    if !clamp[0] && !clamp[1] {
        return t.sample_smooth(u, v);
    }
    if t.width == 0 || t.height == 0 {
        return [255, 0, 255, 255];
    }
    // Each side's two texels and the second's weight, its coordinate taken in texels.
    let side = |c: f32, n: usize, held: bool| {
        let x = c * n as f32 - 0.5;
        let x0 = x.floor();
        let f = x - x0;
        let at = |i: i64| if held { i.clamp(0, n as i64 - 1) as usize } else { i.rem_euclid(n as i64) as usize };
        (at(x0 as i64), at(x0 as i64 + 1), f)
    };
    let (xa, xb, fx) = side(u, t.width, clamp[0]);
    let (ya, yb, fy) = side(v, t.height, clamp[1]);
    let px = |x: usize, y: usize| &t.rgba[4 * (y * t.width + x)..][..4];
    let weights = [(1.0 - fx) * (1.0 - fy), fx * (1.0 - fy), (1.0 - fx) * fy, fx * fy];
    let corners = [px(xa, ya), px(xb, ya), px(xa, yb), px(xb, yb)];
    let mut out = [0u8; 4];
    for (k, o) in out.iter_mut().enumerate() {
        let mixed: f32 = corners.iter().zip(weights).map(|(c, w)| c[k] as f32 * w).sum();
        *o = (mixed + 0.5).min(255.0) as u8;
    }
    out
}

/// The tag bits that say a triangle's texture is clamped along u and along v.
const CLAMP_U: u32 = 1 << 31;
const CLAMP_V: u32 = 1 << 30;
/// The tag bit that says its index is of a chain of coverage-kept levels (B157), not a texture.
const KEEP: u32 = 1 << 28;
/// The tag bit that says its texture is read bilinearly at its full size (B160, [`reads_smooth`]).
const SMOOTH: u32 = 1 << 29;
/// Where in the tag the level of a [`KEEP`] chain is, four bits.
const LEVEL_SHIFT: u32 = 24;
/// The tag's index bits.
const INDEX: u32 = (1 << LEVEL_SHIFT) - 1;
/// The tag of a big screen's triangle ([`crate::big_screen`], F126), which has no texture's index.
const BIG_SCREEN: u32 = INDEX;

/// A [`KEEP`] tag for a triangle of a cut-out that keeps its coverage (`Surface::keep_coverage`,
/// B157): the level of `chain` its size on screen asks for, from its texture coordinates `uv`, its
/// clip-space corners `clip`, the frame's `size` in pixels and the texture's `texels` a side. A
/// triangle crossing the camera's plane reads the full size.
fn keep_tag(chain: (usize, usize), uv: [[f32; 2]; 3], clip: [[f32; 4]; 3], size: (usize, usize), texels: (usize, usize)) -> u32 {
    let level = if clip.iter().all(|c| c[3] > 0.0) {
        let p = clip.map(|c| [c[0] / c[3] * 0.5 * size.0 as f32, c[1] / c[3] * 0.5 * size.1 as f32]);
        let t = uv.map(|c| [c[0] * texels.0 as f32, c[1] * texels.1 as f32]);
        crate::soft_levels::level_of_corners(p, t, chain.1.min(15))
    } else {
        0
    };
    KEEP | (level as u32) << LEVEL_SHIFT | (chain.0 as u32 + 1)
}

/// The tag [`texel_of`] reads: the texture's index plus one (0 for none), with the clamp bits.
fn tag_of(texture: Option<usize>, surface: &Surface) -> u32 {
    if surface.big_screen {
        return BIG_SCREEN;
    }
    let Some(i) = texture else { return 0 };
    let mut tag = i as u32 + 1;
    if surface.clamp[0] {
        tag |= CLAMP_U;
    }
    if surface.clamp[1] {
        tag |= CLAMP_V;
    }
    if reads_smooth(surface) {
        tag |= SMOOTH;
    }
    tag
}

/// Whether the software renderer reads a surface's texture bilinearly at its full size, as the GPU
/// does (B160): a blended, tested cut-out whose `.psm` names no levels and that does not keep its
/// coverage — MX vs. ATV's plants under `--foliage original`. The GPU's `full_size_only` (B150) is
/// this rule. Their leaves' soft alpha, read at the nearest texel, broke a bush into single bright
/// dots and holes.
pub fn reads_smooth(s: &Surface) -> bool {
    let blended = s.blend && !s.additive && (s.cutoff > 0 || s.depth_cutoff > 0);
    !s.lod.reads_levels() && !s.keep_coverage && blended
}

/// A surface mixed over the frame that leaves depth alone (V107): it hides nothing, so it is queued
/// after every other triangle of the scene, or what is behind it and queued later is not seen through
/// it — the train's carriages behind the biplane's spinning prop.
fn late(s: &Surface) -> bool {
    s.blend && !s.depth_write
}

/// [`draw_model`]'s triangles, queued into `batch` rather than drawn, in the order it would have
/// drawn them (P47): those that are [`late`] or those that are not, by `late`.
#[allow(clippy::too_many_arguments)]
fn queue_model(
    batch: &mut Batch,
    loaded: &Loaded,
    assets: &Assets,
    transform: M4,
    view_projection: M4,
    eye: V3,
    light: &Lighting,
    cover: f32,
    late: bool,
) -> usize {
    queue_model_seen(batch, loaded, assets, transform, view_projection, eye, light, cover, 1.0, late)
}

/// [`queue_model`] laid over the frame at `see` ([`Mode::see`]): the GPU's see-through copy at
/// that alpha (B164), 1 for solid.
#[allow(clippy::too_many_arguments)]
fn queue_model_seen(
    batch: &mut Batch,
    loaded: &Loaded,
    assets: &Assets,
    transform: M4,
    view_projection: M4,
    eye: V3,
    light: &Lighting,
    cover: f32,
    see: f32,
    late: bool,
) -> usize {
    let mvp = transform.mul(view_projection);
    let mut drawn = 0;
    // Each material's coverage-kept levels (B157), looked up once a model.
    let mut chains: Vec<Option<(usize, usize)>> = vec![None; loaded.textures.len().max(1)];
    for tri in &loaded.tris {
        let texture = loaded
            .textures
            .get(tri.material)
            .copied()
            .flatten()
            .filter(|&i| i < assets.textures.len());
        let mut shade = [Shade {
            clip: [0.0; 4],
            uv: [0.0; 2],
            light: [1.0; 3],
            fog: 0.0,
        }; 3];
        let surface = loaded
            .surfaces
            .get(tri.material)
            .copied()
            .unwrap_or_default();
        if self::late(&surface) != late {
            continue;
        }
        let mut behind = 0;
        for (k, v) in tri.v.iter().enumerate() {
            let world = transform.point(v.pos);
            let normal = transform.dir(v.normal).norm();
            let lit = vertex_light(surface.shading, light, normal, v.color);
            let distance = world.sub(eye).len();
            let fog = ((distance - light.fog_near) / (light.fog_far - light.fog_near).max(1.0))
                .clamp(0.0, 1.0);
            let clip = mvp.clip(v.pos);
            if clip[3] <= 0.0 {
                behind += 1;
            }
            shade[k] = Shade {
                clip,
                uv: v.uv,
                light: lit,
                fog,
            };
        }
        if behind == 3 {
            continue;
        }
        let mode = Mode {
            cutoff: surface.cutoff,
            depth_cutoff: surface.depth_cutoff,
            blend: surface.blend,
            additive: surface.additive,
            depth_write: surface.depth_write,
            cover,
            see,
        };
        let mut tag = tag_of(texture, &surface);
        if let (true, Some(i)) = (surface.keep_coverage, texture) {
            let t = &assets.textures[i];
            if t.width > 0 && t.height > 0 {
                // In range: `texture` is `loaded.textures[tri.material]`.
                let slot = &mut chains[tri.material];
                let chain = *slot.get_or_insert_with(|| assets.soft_chain(i, surface.cutoff));
                let clamp = tag & (CLAMP_U | CLAMP_V);
                let (uv, clip) = (shade.map(|s| s.uv), shade.map(|s| s.clip));
                tag = keep_tag(chain, uv, clip, batch.size(), (t.width, t.height)) | clamp;
            }
        }
        batch.triangle(shade, tag, mode);
        drawn += 1;
    }
    drawn
}

/// The share of its pixels the software renderer draws of a grove's draw (F121): its pattern's
/// cover. A model MX vs. ATV fades out (B158) keeps it, and is laid see-through at its alpha
/// instead ([`soft_see`], B164), as the GPU draws it. 1 is every pixel.
pub fn soft_cover(d: &crate::eco::Draw) -> f32 {
    d.cover
}

/// The share a grove's draw is laid over the frame at by the software renderer ([`Mode::see`]):
/// a model MX vs. ATV fades out (B158) at its alpha, as the GPU's see-through copy (B164; F121
/// dissolved it by the trees' pattern, which broke its leaves into a dither). 1 is solid.
pub fn soft_see(d: &crate::eco::Draw) -> f32 {
    if d.part == crate::eco::Part::Model && d.alpha < 1.0 { d.alpha.max(0.0) } else { 1.0 }
}

/// Draw a whole scene: every prop the `.scn` places, then whatever extra models the caller wants
/// (the rider's bike, say) at their own transforms.
pub fn draw_scene(
    frame: &mut Frame,
    scene: &Scene,
    assets: &Assets,
    extra: &[(&str, M4)],
    camera: &Camera,
) -> usize {
    let view_projection = camera.view_projection(frame.width, frame.height);
    let light = Lighting::of(scene);
    // Every prop and every extra, in order: what is to be queued into the one batch.
    let mut jobs: Vec<(&Loaded, M4, f32)> = Vec::new();
    for placement in &scene.models {
        let Some(loaded) = assets.models.get(&placement.model) else {
            continue;
        };
        // Cheap cull: a prop whose bounding sphere is beyond the fog is not worth transforming.
        let distance = placement.pos.sub(camera.eye).len() - loaded.radius;
        if distance > light.fog_far {
            continue;
        }
        jobs.push((loaded, placement.transform(), 1.0));
    }
    for (name, transform) in extra {
        if let Some(loaded) = assets.models.get(*name) {
            jobs.push((loaded, *transform, 1.0));
        }
    }
    // The trees and bushes (V48). The batch has no see-through pass, so under the original's rule a
    // picture only comes in once it is solid; the smooth one dissolves them by a pattern (V55).
    // A model MX vs. ATV fades out (B158) is laid see-through at its alpha after everything else,
    // as the GPU draws its see-through copies (B164).
    let mut seen: Vec<(&Loaded, M4, f32, f32)> = Vec::new();
    if let Some(grove) = &scene.ecosystem {
        let mut drawn = Vec::new();
        let fov = crate::eco::horizontal_fov(camera, frame.width as f32 / frame.height.max(1) as f32);
        grove.draws(camera, fov, light.fog_far, &mut drawn);
        for d in drawn.iter().filter(|d| d.alpha >= 1.0 || d.part == crate::eco::Part::Model) {
            if let Some(loaded) = assets.models.get(d.model) {
                let see = soft_see(d);
                if see >= 1.0 {
                    jobs.push((loaded, d.at, soft_cover(d)));
                } else if see > 0.0 {
                    seen.push((loaded, d.at, soft_cover(d), see));
                }
            }
        }
    }
    // Queued on every core, a run of models each, and joined back in order: the same batch as one
    // core queueing them all, and in a four-way split the vertex work is most of the scene (P47).
    let queue = |batch: &mut Batch, jobs: &[(&Loaded, M4, f32)]| {
        jobs.iter()
            .map(|&(loaded, at, cover)| queue_model(batch, loaded, assets, at, view_projection, camera.eye, &light, cover, false))
            .sum::<usize>()
    };
    let mut batch = Batch::new(frame.width, frame.height);
    let threads = crate::raster::threads();
    let drawn = if threads == 1 || jobs.len() < 2 {
        queue(&mut batch, &jobs)
    } else {
        // Runs of about equal triangle counts, so one core does not get every rider.
        let total: usize = jobs.iter().map(|(l, _, _)| l.tris.len()).sum();
        let share = total.div_ceil(threads).max(1);
        let mut runs: Vec<&[(&Loaded, M4, f32)]> = Vec::new();
        let (mut from, mut held) = (0, 0);
        for (i, (l, _, _)) in jobs.iter().enumerate() {
            held += l.tris.len();
            if held >= share {
                runs.push(&jobs[from..=i]);
                (from, held) = (i + 1, 0);
            }
        }
        if from < jobs.len() {
            runs.push(&jobs[from..]);
        }
        let (width, height) = (frame.width, frame.height);
        let queued: Vec<(Batch, usize)> = std::thread::scope(|s| {
            let handles: Vec<_> = runs
                .iter()
                .map(|run| {
                    let queue = &queue;
                    s.spawn(move || {
                        let mut part = Batch::new(width, height);
                        let drawn = queue(&mut part, run);
                        (part, drawn)
                    })
                })
                .collect();
            handles.into_iter().map(|h| h.join().expect("a queueing thread panicked")).collect()
        });
        let mut drawn = 0;
        for (part, n) in queued {
            batch.append(part);
            drawn += n;
        }
        drawn
    };
    // The big screen (F126) shows the frame as it stands without it, and is drawn into it then.
    if jobs.iter().any(|(loaded, _, _)| loaded.surfaces.iter().any(|s| s.big_screen)) {
        let screens = batch.take(BIG_SCREEN);
        if !screens.is_empty() {
            frame.draw(&batch, &texel_of(assets), light.fog_color);
            batch = Batch::new(frame.width, frame.height);
            let picture = crate::big_screen::picture(frame);
            frame.draw(&screens, &|_, u, v| picture.sample_smooth(u, v), light.fog_color);
        }
    }
    // The see-through surfaces that write no depth, over everything else, in the scene's order.
    let drawn = drawn
        + jobs
            .iter()
            .filter(|(loaded, _, _)| loaded.surfaces.iter().any(late))
            .map(|&(loaded, at, cover)| queue_model(&mut batch, loaded, assets, at, view_projection, camera.eye, &light, cover, true))
            .sum::<usize>();
    // And the see-through copies last of all, each its solid triangles first.
    let drawn = drawn
        + seen
            .iter()
            .flat_map(|job| [(job, false), (job, true)])
            .map(|(&(loaded, at, cover, see), late)| queue_model_seen(&mut batch, loaded, assets, at, view_projection, camera.eye, &light, cover, see, late))
            .sum::<usize>();
    frame.draw(&batch, &texel_of(assets), light.fog_color);
    drawn
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::raster::Look;

    /// A 1x1 sixteen-colour `.pst` of one colour, alpha in the GS's units.
    fn one_texel(rgba: [u8; 4]) -> Vec<u8> {
        let mut d = vec![0u8; 92 + 1];
        d[0..4].copy_from_slice(&0x0002_0002u32.to_le_bytes());
        d[4..8].copy_from_slice(&crate::pst::FOUR_BIT.to_le_bytes());
        d[8..12].copy_from_slice(&rgba);
        for (at, v) in [(72, 1u32), (76, 1), (80, 1), (84, 1)] {
            d[at..at + 4].copy_from_slice(&v.to_le_bytes());
        }
        d
    }

    #[test]
    fn an_animated_material_that_came_out_untextured_now_resolves() {
        // `seats_red.psm`: its `TextureMap_1` names no `.pst` at all, only `tex\seats_red.atm`, a
        // header and two frames. Before V25 the stands' seats were drawn plain white.
        let psm = b"[ShaderPass_1]\nmicroProgramName = Vu1StripPrelit.vuo\nTextureMap_1 = seats_red\n\
                    alphaBlendingOnOff = 1\nalphaTestOnOff = 1\nalphaReferenceValue = 80\n\
                    TextureAnimation = unique\n";
        let mut atm = vec![];
        for v in [1u32, 2, 0] {
            atm.extend_from_slice(&v.to_le_bytes());
        }
        atm.extend(one_texel([200, 10, 20, 0x80]));
        atm.extend(one_texel([0, 0, 255, 0x80]));
        let read = |file: &str| match file {
            "seats_red.psm" => Some(psm.to_vec()),
            "seats_red.atm" => Some(atm.clone()),
            _ => None,
        };
        let mut assets = Assets::default();
        let (texture, surface) = assets.resolve(&read, "seats_red");
        let t = &assets.textures[texture.expect("the .atm's first frame")];
        assert_eq!(&t.rgba[0..4], &[200, 10, 20, 255]);
        assert_eq!(surface.shading, Shading::Prelit);
        // No method named: the original's default, greater than 80 (162 in the doubled alpha).
        assert_eq!((surface.cutoff, surface.depth_cutoff, surface.blend), (162, 0, true));
        // Asked again, the same texture comes back rather than a second copy.
        assert_eq!(assets.resolve(&read, "seats_red").0, texture);
        assert_eq!(assets.textures.len(), 1);
    }

    /// MD67: a track mod's textures never paint the bike's tyre. West Junction's `tex\red_tire.psm`
    /// merely ends in the bike's `tire.psm` and its archive is searched first, which painted the tyre
    /// yellow; and a map whose own material and texture are named `tire`, loaded for a prop before
    /// the bike, still leaves the bike its own while the prop keeps the map's.
    #[test]
    fn a_track_mods_tyre_texture_leaves_the_bikes_own() {
        let root = std::env::temp_dir().join(format!("openmx-md67-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let put = |path: &str, bytes: &[u8]| {
            let at = root.join(path);
            std::fs::create_dir_all(at.parent().unwrap()).unwrap();
            std::fs::write(at, bytes).unwrap();
        };
        let yellow = [220, 200, 20, 0x80];
        let black = [20, 20, 20, 0x80];
        put("loose/tex/red_tire.psm", b"[ShaderPass_1]\nTextureMap_1 = tex\\red_tire\n");
        put("loose/tex/red_tire.pst", &one_texel(yellow));
        put("named/tex/tire.psm", b"[ShaderPass_1]\nTextureMap_1 = tex\\tire\n");
        put("named/tex/tire.pst", &one_texel(yellow));
        put("bike/bike/tex/tire.psm", b"[ShaderPass_1]\nTextureMap_1 = bike\\tex\\tire\n");
        put("bike/bike/tex/tire.pst", &one_texel(black));
        let colour = |assets: &Assets, i: Option<usize>| assets.textures[i.expect("a texture")].rgba[0..3].to_vec();

        for map in ["loose", "named"] {
            let archives = [Res::folder(&root.join(map)).unwrap(), Res::folder(&root.join("bike")).unwrap()];
            let mut assets = Assets::default();
            // The map's own prop, where the map has a `tire` of its own.
            let prop = (map == "named").then(|| assets.texture_of(&archives, "tire").0);
            assets.own(1);
            let (tyre, _) = assets.texture_of(&archives, "tire");
            assets.own(0);
            assert_eq!(colour(&assets, tyre), black[..3], "{map}: the bike's tyre is its own");
            if let Some(prop) = prop {
                assert_eq!(colour(&assets, prop), yellow[..3], "{map}: the map's prop keeps the map's");
                assert_eq!(assets.texture_of(&archives, "tire").0, prop, "{map}: and is asked again as the map's");
            }
        }
        // A name that is only a member's ending is still found when nothing has it whole.
        let archives = [Res::folder(&root.join("loose")).unwrap()];
        let mut assets = Assets::default();
        let (only, _) = assets.texture_of(&archives, "tire");
        assert_eq!(colour(&assets, only), yellow[..3], "the bare ending is the last resort");
        let _ = std::fs::remove_dir_all(&root);
    }

    fn light() -> Lighting {
        Lighting {
            // Straight down, so a normal pointing up takes all of it.
            sun: v3(0.0, -1.0, 0.0),
            sun_color: [0.5, 0.5, 0.5],
            ambient: [0.25, 0.25, 0.25],
            fog_color: [0, 0, 0],
            fog_near: 1.0e6,
            fog_far: 2.0e6,
        }
    }

    #[test]
    fn a_lit_triangle_comes_out_the_colour_worked_by_hand() {
        // A grey texel of 200, on a face tilted 60 degrees from the sun: lambert is cos 60 = 0.5.
        // Diffuse: (0.25 + 0.5 * 0.5) * 64/128 = 0.25, and 200 * 0.25 = 50. Prelit ignores the sun
        // and takes the vertex colour alone: 200 * 64/128 = 100. Constant colour 32: 200 / 4 = 50.
        let normal = v3(0.0, 0.5, 3.0f32.sqrt() / 2.0);
        let color = [64, 64, 64, 128];
        let texel = |_: f32, _: f32| [200u8, 200, 200, 255];
        for (shading, want) in [
            (Shading::Diffuse, 50),
            (Shading::Prelit, 100),
            (Shading::Constant([32.0, 32.0, 32.0, 128.0]), 50),
        ] {
            let lit = vertex_light(shading, &light(), normal, color);
            let mut frame = Frame::new(4, 4, [0, 0, 0]);
            // One triangle over the whole frame, in clip space already.
            let at = |x: f32, y: f32| Shade {
                clip: [x, y, 0.5, 1.0],
                uv: [0.0, 0.0],
                light: lit,
                fog: 0.0,
            };
            frame.triangle_with(
                [at(-3.0, -3.0), at(9.0, -3.0), at(-3.0, 9.0)],
                &Look::cut_out(&texel),
                [0, 0, 0],
            );
            let px = &frame.color[(2 * 4 + 2) * 3..(2 * 4 + 2) * 3 + 3];
            assert_eq!(px, &[want; 3], "{shading:?}");
        }
    }

    /// B149: Glamis' (Nat03) plants under the original's light, at lambert 0, 0.5 and 1 (R93's
    /// table): the ambient's colour 137,141,170 for both terms, the sun's own colour 212,179,122
    /// taking no part. The sun is high, and a plant takes it by its horizontal direction alone, so
    /// a normal facing straight against that is at lambert 1. Diffuse, the way every port plant was
    /// lit before, gave 0.95,0.90,0.91 and 1.37,1.25,1.15 there. B155: no clamp at 1; T58's GS
    /// dump of the original shows plant vertex colours up to twice the ambient (137,141,171 of 128),
    /// so a plant at lambert 1 takes 1.07,1.10,1.34, clamped only at 2, the GS modulate's top.
    #[test]
    fn a_glamis_plant_takes_the_ambient_colour_twice() {
        let nat03 = Lighting {
            sun: v3(0.6, -0.8, 0.0),
            sun_color: [212.0 / 255.0, 179.0 / 255.0, 122.0 / 255.0],
            ambient: [137.0 / 255.0, 141.0 / 255.0, 170.0 / 255.0],
            ..light()
        };
        let plant = Shading::Plant { ambient: [1.0; 3], diffuse: [1.0; 3], top: PLANT_LIGHT_TOP };
        let paint = [128, 128, 128, 128];
        // Facing away across the ground, at 60 degrees, and against it.
        let (s, c) = (60f32.to_radians().sin(), 60f32.to_radians().cos());
        for (normal, want) in [
            (v3(1.0, 0.0, 0.0), [0.537, 0.553, 0.667]),
            (v3(-c, 0.0, s), [0.806, 0.829, 1.0]),
            (v3(-1.0, 0.0, 0.0), [1.075, 1.106, 1.333]),
        ] {
            let got = vertex_light(plant, &nat03, normal, paint);
            for k in 0..3 {
                assert!((got[k] - want[k]).abs() < 0.002, "normal {normal:?}: {got:?}, want {want:?}");
            }
        }
        // The vertex colour multiplies after the clamp: half paint halves the light.
        let half = vertex_light(plant, &nat03, v3(-1.0, 0.0, 0.0), [64, 64, 64, 128]);
        for k in 0..3 {
            assert!((half[k] - nat03.ambient[k]).abs() < 1e-5, "{half:?}");
        }
        // The clamp is at 2, the most the GS's modulate takes (255 of 128).
        let bright = Lighting { ambient: [0.8, 0.9, 1.2], ..nat03 };
        assert_eq!(vertex_light(plant, &bright, v3(-1.0, 0.0, 0.0), paint), [1.6, 1.8, 2.0]);
        // The scene's scales weigh each term.
        let scaled = Shading::Plant { ambient: [0.5; 3], diffuse: [0.0; 3], top: PLANT_LIGHT_TOP };
        let got = vertex_light(scaled, &nat03, v3(-1.0, 0.0, 0.0), paint);
        assert!((got[0] - 0.5 * 137.0 / 255.0).abs() < 1e-5, "{got:?}");
    }

    #[test]
    fn a_blended_texel_mixes_over_the_frame_by_its_alpha() {
        // Half alpha (the GS's 64, decoded 128): 200 over 100 is 100 + (200 - 100) * 128/255 = 150.
        let texel = |_: f32, _: f32| [200u8, 200, 200, 128];
        let mut frame = Frame::new(2, 2, [100, 100, 100]);
        let at = |x: f32, y: f32| Shade {
            clip: [x, y, 0.5, 1.0],
            uv: [0.0, 0.0],
            light: [1.0; 3],
            fog: 0.0,
        };
        let look = Look {
            paint: &texel,
            cutoff: 1,
            depth_cutoff: 0,
            blend: true,
            additive: false,
            depth_write: false,
            cover: 1.0,
        };
        frame.triangle_with([at(-3.0, -3.0), at(9.0, -3.0), at(-3.0, 9.0)], &look, [0, 0, 0]);
        assert_eq!(&frame.color[0..3], &[150, 150, 150]);
        assert_eq!(frame.depth[0], 0.0);
    }

    fn surface(pass: &str) -> Surface {
        Surface::of(&Material::parse(&format!("[ShaderPass_1]\nTextureMap_1 = t\n{pass}")))
    }

    /// What a `.psm` leaves out is the original's default material's: the alpha test on, "greater",
    /// against 0 (V54). Each case is a pass of a material on the disc, cut down; the alphas are the
    /// decoder's, twice the GS's.
    #[test]
    fn a_material_s_alpha_test_is_the_original_s_with_its_defaults() {
        let cut = |s: Surface| (s.cutoff, s.depth_cutoff, s.depth_write);
        // mm_boxcars: nothing said. A texel of the GS's alpha 1 (2) is drawn, 0 is a hole.
        assert_eq!(cut(surface("microProgramName = Vu1StripDiffuseBackFaceCull.vuo\n")), (2, 0, true));
        // mm_scraper: `alphaTestOnOff = 0`, every texel.
        assert_eq!(cut(surface("alphaTestOnOff = 0\nalphaBlendingOnOff = 0\n")).0, 0);
        // bushes: a reference and no switch is tested, greater than 120.
        assert_eq!(cut(surface("alphaBlendingOnOff = 1\nalphaReferenceValue = 120\n")), (242, 0, true));
        // bushesbillboard: on, greater than 16.
        assert_eq!(cut(surface("alphaTestOnOff = 1\nalphaReferenceValue = 16\n")), (34, 0, true));
        // nat13_billbrd_graf: greater or equal to 70; observation_ladder's 128 is the GS's opaque.
        assert_eq!(cut(surface("alphaTestMethod = 5\nalphaReferenceValue = 70\n")), (140, 0, true));
        assert_eq!(surface("alphaTestOnOff = 1\nalphaTestMethod = 5\nalphaReferenceValue = 128\n").cutoff, 255);
        // mm_caboose: greater or equal to 80, failing into colour only.
        let caboose = "alphaBlendingOnOff = 1\nalphaTestOnOff = 1\nalphaTestMethod = 5\n\
                       alphaReferenceValue = 80\nprocessingMethodWhenFailedInAlphaTest = 1\nzWriteDisabled = 0\n";
        assert_eq!(cut(surface(caboose)), (0, 160, true));
        // ttrack: "never", failing into colour only: drawn whole and never in depth.
        let ttrack = "alphaBlendingOnOff = 1\nalphaTestOnOff = 1\nalphaTestMethod = 0\n\
                      alphaReferenceValue = 0\nprocessingMethodWhenFailedInAlphaTest = 1\n";
        assert_eq!(cut(surface(ttrack)), (0, 0, false));
        // sunflare03: off, whatever the rest says.
        let flare = "alphaTestOnOff = 0\nalphaTestMethod = 6\nalphaReferenceValue = 0\n\
                     processingMethodWhenFailedInAlphaTest = 0\nalphaBlendingOnOff = 1\nzWriteDisabled = 1\n";
        assert_eq!(cut(surface(flare)), (0, 0, false));
    }

    /// A pass of two texture maps reads its first texture's test, blend and depth write from the
    /// `_1` keys and never the bare ones (V60): the plow's and the helmets' gloss-mask alpha is not
    /// cut, and a bare key there changes nothing.
    #[test]
    fn a_two_texture_pass_reads_its_first_texture_s_keys_suffixed() {
        let cut = |s: Surface| (s.cutoff, s.depth_cutoff, s.blend, s.depth_write);
        // nat07_plow_body, cut down: the base and its specular map.
        let plow = "totalTextureMaps = 2\nTextureMap_2 = water_tower_spec\nalphaBlendingOnOff_1 = 0\n\
                    alphaTestOnOff_1 = 0\nalphaBlendingOnOff_2 = 1\nzWriteDisabled_2 = 1\n";
        assert_eq!(cut(surface(plow)), (0, 0, false, true));
        // The bare keys belong to a one-texture pass only.
        let bare = "totalTextureMaps = 2\nalphaTestOnOff = 0\nalphaBlendingOnOff = 1\nzWriteDisabled = 1\n";
        assert_eq!(cut(surface(bare)), (2, 0, false, true));
        let suffixed = "totalTextureMaps = 2\nalphaTestOnOff_1 = 1\nalphaTestMethod_1 = 5\nalphaReferenceValue_1 = 80\n\
                        processingMethodWhenFailedInAlphaTest_1 = 1\nalphaBlendingOnOff_1 = 1\nzWriteDisabled_1 = 0\n";
        assert_eq!(cut(surface(suffixed)), (0, 160, true, true));
        // One texture map, or none said: the bare keys, as before.
        assert_eq!(cut(surface("totalTextureMaps = 1\nalphaTestOnOff = 0\nalphaTestOnOff_1 = 1\n")).0, 0);
    }

    /// `(A - B) * C + D` with A = B and D the source is the texel itself: opaque, whatever its
    /// alpha (V60, free07's cabin doors). The usual mix and the additive one stay blends.
    #[test]
    fn a_blend_whose_alpha_weighs_nothing_is_opaque() {
        let mode = |s: Surface| (s.blend, s.additive);
        let door = "ShaderRGBA = 94.0, 94.0, 94.0,20.0\nInputColorA = 2\nInputColorB = 2\nInputAlphaC = 0\n\
                    InputColorD = 0\nAlphaBlendingOnOff = 1\n";
        assert_eq!(mode(surface(door)), (false, false));
        assert_eq!(mode(surface("alphaBlendingOnOff = 1\n")), (true, false));
        assert_eq!(mode(surface("alphaBlendingOnOff = 1\ninputColorA = 0\ninputColorB = 2\n")), (true, true));
    }

    /// A texel that fails a colour-only test is drawn but leaves depth alone, and one that passes
    /// writes it: a later triangle further off shows through the first and is hidden by the second.
    #[test]
    fn a_texel_failing_into_colour_only_leaves_the_depth_buffer_alone() {
        // Depth is 1 / w: the first triangle at w 1, the second twice as far.
        let at = |x: f32, y: f32, w: f32| Shade { clip: [x * w, y * w, 0.5, w], uv: [0.0, 0.0], light: [1.0; 3], fog: 0.0 };
        for (alpha, hidden) in [(100u8, false), (200, true)] {
            let texel = move |_: f32, _: f32| [200u8, 0, 0, alpha];
            let far = |_: f32, _: f32| [0u8, 0, 200, 255];
            let mut frame = Frame::new(2, 2, [0, 0, 0]);
            let look = Look { paint: &texel, cutoff: 0, depth_cutoff: 160, blend: false, additive: false, depth_write: true, cover: 1.0 };
            frame.triangle_with([at(-3.0, -3.0, 1.0), at(9.0, -3.0, 1.0), at(-3.0, 9.0, 1.0)], &look, [0, 0, 0]);
            assert_eq!(&frame.color[0..3], &[200, 0, 0], "drawn either way");
            frame.triangle_with([at(-3.0, -3.0, 2.0), at(9.0, -3.0, 2.0), at(-3.0, 9.0, 2.0)], &Look::cut_out(&far), [0, 0, 0]);
            let want = if hidden { [200, 0, 0] } else { [0, 0, 200] };
            assert_eq!(&frame.color[0..3], &want, "alpha {alpha}");
        }
    }
}

//! `.scn` — a track's scene, and `.psm` — a material. Both are the text format in [`crate::ini`].
//!
//! A scene names where the race starts, which terrain to load, the fog, two lights, and then every
//! prop on the track: a supercross stadium is about fifteen hundred `[ModelN]` sections, each one a
//! model name and three vectors. That list is most of what a spectator sees — the stands, the banners,
//! the bales, the finish gantry — so it is the world the first draw puts the bike in.
//!
//! A material is shorter: the VU1 microprogram to run (`Vu1StripDiffuse.vuo` for nearly everything),
//! the texture, and the filter settings. Only the texture name is used here.
//!
//! A bike is a third one, `.sub`: the parts bolted onto the chassis model and the node each one hangs
//! from, plus the materials this particular bike paints the shared chassis with — a 250 SX is the CR
//! 250's geometry with its own plastics, engine and wheels, so without those renames half its
//! textures are not on the disc under the names its meshes ask for.
//!
//! A fourth, `cpresets.ini`, is the follow camera: eleven presets, of which the first is the one a
//! race starts on. It is loaded with the track rather than with the game, so a track could in
//! principle give itself a camera of its own.

use crate::ini;
use crate::mat::{M4, V3, v3};

/// One light from `[LightN]`. The disc's tracks carry two: an ambient fill and the sun.
#[derive(Clone, Copy, Debug)]
pub struct Light {
    pub directional: bool,
    pub color: [f32; 3],
    /// Where the sun is; with `target`, this gives the direction it shines in.
    pub position: V3,
    pub target: V3,
    /// The colour its shadows are laid in (`ShadowRGB`, 0..255) and their share
    /// (`ShadowIntensity`), where the scene gives them (V108, [`crate::shadow::Tint`]).
    pub shadow_rgb: Option<[f32; 3]>,
    pub shadow_intensity: Option<f32>,
}

/// What the original's fog object subtracts from the fog's end before `Haziness` scales it, in feet:
/// a constant its constructor and its split-screen reset both pass, not anything in the scene.
const FOG_START_OFFSET: f32 = 64.0;

/// Where the original's fog starts and ends, from a scene's `[Fog]` numbers.
///
/// The fog object ends the fog `Visibility` of the way from `MinimumFogDistance` to
/// `MaximumFogDistance`, and starts it `1 - Haziness` of the way from the eye to 64 ft short of that
/// end. The renderer is handed exactly this pair: nothing nearer than the start is fogged, the fog
/// grows linearly to fully opaque at the end, and the race view's far clip plane is the end too. So
/// with `Visibility` 1 (every scene but nat08) `MinimumFogDistance` plays no part at all: free09's
/// 10..1000 at `Haziness` 0.6 is fog from 374.4 to 1000.
///
/// A split screen outside supercross passes `0.61 x MaximumFogDistance` as `max`.
pub fn fog_range(min: f32, max: f32, visibility: f32, haziness: f32) -> (f32, f32) {
    // The object's clamp: anything not above 0 (NaN too) is 0, anything from 1 up is 1.
    let unit = |x: f32| if x > 0.0 { x.min(1.0) } else { 0.0 };
    let end = min + unit(visibility) * (max - min);
    let start = (1.0 - unit(haziness)) * (end - FOG_START_OFFSET);
    (start, end)
}

/// One prop: a model name and the transform the scene places it with.
#[derive(Clone, Debug)]
pub struct Placement {
    /// The model's name without a directory or extension, as the scene spells it.
    pub model: String,
    pub pos: V3,
    pub look: V3,
    pub up: V3,
}

/// The model a `SLT=` line names, as the original's text reader hands it on: that reader drops every
/// space, tab and line break outside brackets and quotes before it splits a line at `=`, so free06's
/// `Free06_Power Line_A` (its high-tension wires) and free09's `Large Egg` load `free06_powerline_a.psg`
/// and `largeegg.psg`. Kept with the spaces, both were names no file on the disc has, and neither drew.
pub fn slt_name(value: &str) -> String {
    value.chars().filter(|c| !matches!(c, ' ' | '\t' | '\r' | '\n')).collect()
}

impl Placement {
    /// Model space to world space.
    pub fn transform(&self) -> M4 {
        M4::placement(self.pos, self.look, self.up)
    }
}

/// A parsed `.scn`.
#[derive(Clone, Debug)]
pub struct Scene {
    pub name: String,
    /// Where the game puts the rider at the start, and which way it faces.
    pub start: V3,
    pub start_dir: V3,
    /// The terrain file this track draws its ground from.
    pub terrain: String,
    pub fog_color: [u8; 3],
    /// `[Fog]`'s `MinimumFogDistance` and `MaximumFogDistance` as the file has them. They are not
    /// where the fog starts and ends: [`Scene::fog_range`] is.
    pub fog_near: f32,
    pub fog_far: f32,
    /// `[Fog]`'s `Visibility` and `Haziness`, fractions the original clamps to 0..1.
    pub fog_visibility: f32,
    pub fog_haziness: f32,
    pub lights: Vec<Light>,
    pub models: Vec<Placement>,
    /// The models with `Type=TerrainScreenSpace` (V67): roads, ruts, runways and the light map's
    /// tiles, flat meshes the original paints into the ground rather than drawing as props
    /// ([`crate::ground_mesh`]). They are not in `models`.
    pub ground_meshes: Vec<Placement>,
    /// `[Environment]`'s `EcosystemFile`, the trees and bushes (`free09.esb`), and the distances it
    /// draws them by: `EcoDistance3D` is where a plant's model gives way, `EcoDistance2D` where its
    /// picture has taken over (V48). `ShrubberyDistLimit` is read for a shrubbery no scene has.
    pub ecosystem_file: Option<String>,
    pub eco_distance_2d: f32,
    pub eco_distance_3d: f32,
    pub shrubbery_limit: f32,
    /// `[Environment]`'s `EcoAmbientScale` and `EcoDiffuseScale`, which only MX vs. ATV's (and
    /// Untamed's) scenes name: their plants take [`Shading::Plant`] with these scales (B149). `None`
    /// where the scene names neither, and its plants are lit as any model.
    pub eco_scale: Option<[[f32; 3]; 2]>,
    /// The ecosystem itself once a shell has loaded it ([`crate::eco::Grove::load`]): both
    /// renderers draw it with the props.
    pub ecosystem: Option<crate::eco::Grove>,
}

impl Scene {
    pub fn parse(text: &str) -> Scene {
        let sections = ini::parse(text);
        let find = |name: &str| sections.iter().find(|s| s.name.eq_ignore_ascii_case(name));
        let vec_of = |s: Option<&ini::Section>, key: &str, fallback: V3| {
            s.and_then(|s| s.numbers(key))
                .filter(|n| n.len() >= 3)
                .map(|n| v3(n[0], n[1], n[2]))
                .unwrap_or(fallback)
        };
        let info = find("SceneInfo");
        let env = find("Environment");
        let fog = find("Fog");
        // The fog's numbers as the original reads them: its `strtod` and then its double-to-float
        // conversion, which truncates, so `Haziness=0.60` is the float just below 0.6.
        let fog_number = |key: &str| fog.and_then(|s| s.get(key)).map(|v| game_sim::phy::number(v).0);
        let env_number = |key: &str| env.and_then(|s| s.get(key)).map(|v| game_sim::phy::number(v).0);
        let rgb = fog
            .and_then(|s| s.numbers("ColorRGB"))
            .filter(|n| n.len() >= 3)
            .map(|n| [n[0] as u8, n[1] as u8, n[2] as u8])
            .unwrap_or([120, 130, 150]);

        let mut lights = Vec::new();
        let mut models = Vec::new();
        let mut ground_meshes = Vec::new();
        for s in &sections {
            let lower = s.name.to_ascii_lowercase();
            if lower.starts_with("light") && s.get("Type").is_some() {
                let color = s
                    .numbers("ColorRGB")
                    .filter(|n| n.len() >= 3)
                    .map(|n| [n[0] / 255.0, n[1] / 255.0, n[2] / 255.0])
                    .unwrap_or([1.0, 1.0, 1.0]);
                lights.push(Light {
                    directional: s
                        .get("Type")
                        .is_some_and(|t| t.eq_ignore_ascii_case("Directional")),
                    color,
                    position: vec_of(Some(s), "Position", v3(0.0, 1.0, 0.0)),
                    target: vec_of(Some(s), "TargetPosition", v3(0.0, 0.0, 0.0)),
                    shadow_rgb: s.numbers("ShadowRGB").filter(|n| n.len() >= 3).map(|n| [n[0], n[1], n[2]]),
                    shadow_intensity: s.numbers("ShadowIntensity").and_then(|n| n.first().copied()),
                });
            } else if lower.starts_with("model") {
                // MX vs. ATV's race props: a free ride, the only ride on its maps here, draws no
                // hidden activity model (MD13, `game_sim::track::ActivityModel`).
                if game_sim::track::ActivityModel::free_ride_hides(s.get("Type"), s.get("Hide")) {
                    continue;
                }
                if let Some(name) = s.get("SLT") {
                    let placed = Placement {
                        model: slt_name(name),
                        pos: vec_of(Some(s), "Position", v3(0.0, 0.0, 0.0)),
                        look: vec_of(Some(s), "LookVector", v3(0.0, 0.0, 1.0)),
                        up: vec_of(Some(s), "UpVector", v3(0.0, 1.0, 0.0)),
                    };
                    let flat = s.get("Type").is_some_and(|t| t.trim().eq_ignore_ascii_case("TerrainScreenSpace"));
                    if flat { ground_meshes.push(placed) } else { models.push(placed) }
                }
            }
        }

        Scene {
            name: info
                .and_then(|s| s.get("SceneName"))
                .unwrap_or("")
                .to_string(),
            start: vec_of(info, "DefaultStartPosition", v3(0.0, 0.0, 0.0)),
            start_dir: vec_of(info, "DefaultStartDirection", v3(0.0, 0.0, 1.0)),
            terrain: env
                .and_then(|s| s.get("TerrainFile"))
                .unwrap_or("")
                .to_string(),
            fog_color: rgb,
            fog_near: fog_number("MinimumFogDistance").unwrap_or(5.0),
            fog_far: fog_number("MaximumFogDistance").unwrap_or(2000.0),
            // The original's reader defaults these two to 1 and 0.5; every scene on the disc has both.
            fog_visibility: fog_number("Visibility").unwrap_or(1.0),
            fog_haziness: fog_number("Haziness").unwrap_or(0.5),
            lights,
            models,
            ground_meshes,
            ecosystem_file: env
                .and_then(|s| s.get("EcosystemFile"))
                .map(|v| v.trim())
                .filter(|v| !v.is_empty())
                .map(|v| v.to_string()),
            eco_distance_2d: env_number("EcoDistance2D").unwrap_or(crate::eco::DISTANCE_2D),
            eco_distance_3d: env_number("EcoDistance3D").unwrap_or(crate::eco::DISTANCE_3D),
            shrubbery_limit: env_number("ShrubberyDistLimit").unwrap_or(crate::eco::SHRUBBERY_LIMIT),
            eco_scale: {
                let scale = |key: &str| {
                    env.and_then(|s| s.numbers(key)).filter(|n| n.len() >= 3).map(|n| [n[0], n[1], n[2]])
                };
                match (scale("EcoAmbientScale"), scale("EcoDiffuseScale")) {
                    (None, None) => None,
                    (a, d) => Some([a.unwrap_or([1.0; 3]), d.unwrap_or([1.0; 3])]),
                }
            },
            ecosystem: None,
        }
    }

    /// Where the original's fog starts and ends, in feet from the eye: [`fog_range`] of this scene's
    /// `[Fog]`.
    pub fn fog_range(&self) -> (f32, f32) {
        fog_range(self.fog_near, self.fog_far, self.fog_visibility, self.fog_haziness)
    }

    /// How the sun's shadows are laid (V108): the first directional light's `ShadowRGB` and
    /// `ShadowIntensity`, or the game's own default.
    pub fn shadow_tint(&self) -> crate::shadow::Tint {
        match self.lights.iter().find(|l| l.directional) {
            Some(l) => crate::shadow::Tint::of(l.shadow_rgb, l.shadow_intensity),
            None => crate::shadow::Tint::default(),
        }
    }

    /// The direction the sun shines in, or a default from above and behind if the scene has no
    /// directional light.
    pub fn sun(&self) -> V3 {
        for l in &self.lights {
            if l.directional {
                return l.target.sub(l.position).norm();
            }
        }
        v3(0.3, -0.9, 0.3).norm()
    }

    /// The ambient colour, or a dim grey.
    pub fn ambient(&self) -> [f32; 3] {
        for l in &self.lights {
            if !l.directional {
                return l.color;
            }
        }
        [0.3, 0.3, 0.3]
    }

    /// The directional light's colour, or white.
    pub fn sun_color(&self) -> [f32; 3] {
        for l in &self.lights {
            if l.directional {
                return l.color;
            }
        }
        [1.0, 1.0, 1.0]
    }
}

/// A parsed `.psm`: what a mesh is painted with. Only the first shader pass is read; the passes
/// after it are specular maps and the like, drawn over the first.
#[derive(Clone, Debug, Default)]
pub struct Material {
    /// The `.pst` this material samples, without its extension.
    pub texture: Option<String>,
    /// The VU1 microprogram the original runs for it, which is what decides how it is lit.
    pub microprogram: Option<String>,
    /// `alphaTestOnOff`, and `alphaReferenceValue` in the GS's units (128 = opaque) where it has one.
    pub alpha_test: Option<Option<f32>>,
    /// `alphaTestOnOff = 0`: no test at all. A material that leaves the key out takes its game's
    /// default ([`MaterialGame::alpha_test`]): MX Unleashed's is tested, which
    /// [`crate::world::Surface::of`] says how; MX vs. ATV's is not (B153).
    pub alpha_test_off: bool,
    /// `alphaReferenceValue`, in the GS's units, whether or not `alphaTestOnOff` is there: free06's
    /// bushes give a reference and no switch, and are tested against it.
    pub alpha_reference: Option<f32>,
    /// `alphaTestMethod`, the GS's ATST: 0 never, 1 always, 5 greater or equal, 6 greater (the only
    /// ones a material on the disc names).
    pub alpha_test_method: Option<u8>,
    /// `processingMethodWhenFailedInAlphaTest` of 1 (the GS's FB_ONLY) or 3 (RGB_ONLY): a texel that
    /// fails the test still lands in the colour buffer, only the depth buffer skips it.
    pub fail_keeps_color: bool,
    /// `alphaBlendingOnOff`, with `inputColorA`, `inputColorB` and `inputColorD` of the GS's
    /// `(A - B) * C + D` (0 source, 1 frame, 2 zero); a missing one reads as the usual 0, 1, 1.
    pub blend: Option<[u8; 3]>,
    /// `zWriteDisabled`.
    pub no_depth_write: bool,
    /// `ShaderRGBA`, for the constant-colour microprograms, 128 meaning "unchanged".
    pub rgba: Option<[f32; 4]>,
    /// `TextureAnimation`: `unique` for the material's own `.atm`, or the name of another.
    pub animation: Option<String>,
    /// `wrapModeHorizontal` and `wrapModeVertical` of 1: the texture is clamped at its edges along
    /// that axis instead of repeated (the GS's CLAMP against its REPEAT, 0, which is also what a
    /// material that says nothing gets). Palm fronds, bark and the cut-out cowboys clamp.
    pub clamp: [bool; 2],
    /// How the original picks which level of the texture to read ([`TextureLod`]).
    pub lod: TextureLod,
}

/// How the GS picks the level of a material's texture it reads (B101a): `MipMap_1`, the levels it has
/// below the full size, and the level at a pixel, `log2(depth) * 2^L + K / 16` (`lodCalculationMethod
/// = 0`, the GS's LCM, `Q` being one over the depth in feet; 1 takes `K / 16` at every depth), kept
/// between 0 and the last level. `minFilter` 2 and 4 read the nearest level, 3 and 5 mix two; 0 and
/// 1 read no levels. `Default` is no levels at all.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct TextureLod {
    /// `MipMap_1`.
    pub levels: u8,
    /// `lodCalculationMethod = 1`: the level is `K / 16` wherever it is.
    pub fixed: bool,
    /// `L`.
    pub l: u8,
    /// `K`, in sixteenths of a level.
    pub k: i16,
    /// `minFilter` of 2 or 4: one level read, the nearest, rather than two mixed.
    pub nearest: bool,
}

impl TextureLod {
    /// Whether the original reads its texture's levels at all: levels, and a `minFilter` that reads
    /// them.
    pub fn reads_levels(&self) -> bool {
        self.levels > 0
    }

    /// The level the original reads `depth` feet from the eye along its view, `nearest` rounded.
    pub fn level(&self, depth: f32) -> f32 {
        if !self.reads_levels() {
            return 0.0;
        }
        let k = self.k as f32 / 16.0;
        let lod = match self.fixed {
            true => k,
            false => depth.max(1.0).log2() * (1u32 << self.l.min(3)) as f32 + k,
        };
        let lod = lod.clamp(0.0, self.levels as f32);
        if self.nearest { (lod + 0.5).floor().min(self.levels as f32) } else { lod }
    }
}

/// How a material's vertices are lit, by the family of microprogram it names.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shading {
    /// `Vu1StripDiffuse*`, and anything not recognised: the scene's sun and ambient on the normals,
    /// times the vertex colour.
    Diffuse,
    /// `Vu1StripPrelit*`: the vertex colours are the light, baked; the sun is not applied.
    Prelit,
    /// `Vu1StripConstantColor*`: one colour, `ShaderRGBA`, over the whole mesh.
    Constant([f32; 4]),
    /// An MX vs. ATV plant (B149): its light is the ambient's colour twice, once scaled by
    /// `ambient` and once by `diffuse` and the sun's horizontal lambert, each colour clamped at 1,
    /// times the vertex colour ([`crate::world::plant_light`]). The scales are the scene's
    /// `EcoAmbientScale` and `EcoDiffuseScale` ([`Scene::eco_scale`]).
    Plant { ambient: [f32; 3], diffuse: [f32; 3] },
}

/// Which game's default material a `.psm` starts from (B153): a key the file leaves out keeps that
/// default. The two differ in the alpha test alone: MX Unleashed's is on (V54), MX vs. ATV's is off
/// (R97: ATE 0 in the descriptor SLUS-21104 fills at `0x16c7f0`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MaterialGame {
    #[default]
    MxUnleashed,
    MxvAtv,
}

impl MaterialGame {
    /// Whether the default material tests alpha: what a `.psm` with no `alphaTestOnOff` gets.
    pub fn alpha_test(self) -> bool {
        self == MaterialGame::MxUnleashed
    }
}

impl Material {
    /// A `.psm` of MX Unleashed's ([`Material::parse_for`]).
    pub fn parse(text: &str) -> Material {
        Material::parse_for(text, MaterialGame::MxUnleashed)
    }

    /// A `.psm` of `game`'s: a missing `alphaTestOnOff` takes that game's default (B153).
    pub fn parse_for(text: &str, game: MaterialGame) -> Material {
        let sections = ini::parse(text);
        let pass = sections
            .iter()
            .find(|s| s.name.to_ascii_lowercase().starts_with("shaderpass"));
        let get = |k: &str| {
            pass.and_then(|s| s.get(k))
                .map(|v| v.trim())
                .filter(|v| !v.is_empty())
        };
        // A pass of two texture maps (the glossy bikes, helmets and machinery: a base and a specular
        // map over it) sets up the GS's two contexts, and the original reads each context's test,
        // blend, depth write and wrap from keys suffixed `_1` and `_2`, never the bare ones (V60). The
        // base's alpha is then its gloss mask and `alphaTestOnOff_1 = 0` keeps it from cutting
        // holes; read bare, the test fell to the default and the plow and the helmets were lace.
        let two = get("totalTextureMaps").and_then(|v| v.parse::<f32>().ok()) == Some(2.0);
        let context = |k: &str| match two {
            true => get(&format!("{k}_1")),
            false => get(k),
        };
        let flag = |k: &str| context(k).and_then(|v| v.parse::<f32>().ok()).map(|v| v != 0.0);
        let number = |k: &str| context(k).and_then(|v| v.parse::<f32>().ok());
        let input = |k: &str, usual: u8| number(k).map(|v| v as u8).unwrap_or(usual);
        Material {
            texture: get("TextureMap_1").map(|t| t.to_string()),
            microprogram: get("microProgramName").map(|t| t.to_string()),
            alpha_test: flag("alphaTestOnOff")
                .filter(|&on| on)
                .map(|_| number("alphaReferenceValue")),
            alpha_test_off: !flag("alphaTestOnOff").unwrap_or(game.alpha_test()),
            alpha_reference: number("alphaReferenceValue"),
            alpha_test_method: number("alphaTestMethod").map(|v| v as u8),
            fail_keeps_color: matches!(number("processingMethodWhenFailedInAlphaTest"), Some(v) if v == 1.0 || v == 3.0),
            blend: flag("alphaBlendingOnOff").filter(|&on| on).map(|_| {
                [input("inputColorA", 0), input("inputColorB", 1), input("inputColorD", 1)]
            }),
            no_depth_write: flag("zWriteDisabled") == Some(true),
            rgba: pass
                .and_then(|s| s.numbers("ShaderRGBA"))
                .filter(|v| v.len() >= 4)
                .map(|v| [v[0], v[1], v[2], v[3]]),
            animation: get("TextureAnimation").map(|t| t.to_string()),
            clamp: [number("wrapModeHorizontal") == Some(1.0), number("wrapModeVertical") == Some(1.0)],
            lod: {
                let plain = |k: &str| get(k).and_then(|v| v.parse::<f32>().ok());
                let filter = plain("minFilter").unwrap_or(0.0) as u8;
                TextureLod {
                    levels: match filter {
                        2..=5 => plain("MipMap_1").unwrap_or(0.0).clamp(0.0, 6.0) as u8,
                        _ => 0,
                    },
                    fixed: plain("lodCalculationMethod") == Some(1.0),
                    l: plain("L").unwrap_or(0.0).clamp(0.0, 3.0) as u8,
                    k: plain("K").unwrap_or(0.0).clamp(-2048.0, 2047.0) as i16,
                    nearest: matches!(filter, 2 | 4),
                }
            },
        }
    }

    /// How the vertices are lit, from the microprogram's name.
    pub fn shading(&self) -> Shading {
        let program = self.microprogram.as_deref().unwrap_or("").to_ascii_lowercase();
        if program.contains("constantcolor") {
            Shading::Constant(self.rgba.unwrap_or([128.0; 4]))
        } else if program.contains("prelit") && !program.contains("diffuse") {
            Shading::Prelit
        } else {
            Shading::Diffuse
        }
    }
}

/// One follow camera from `cpresets.ini`. The file carries eleven, plus a copy of each for every
/// split-screen layout (`Preset1h`, `Preset1v`, …); only the single-player ones are read here.
#[derive(Clone, Debug)]
pub struct Preset {
    pub name: String,
    /// Degrees around the bike, 180 being straight behind it.
    pub angle_y: f32,
    /// Degrees away from straight up, so 65 puts the camera 25 degrees above the rider.
    pub angle_x: f32,
    /// How far behind, and how far ahead of the bike the camera looks, in the disc's feet.
    pub distance: f32,
    pub look_ahead: f32,
    /// Horizontal field of view, in degrees.
    pub fov: f32,
}

impl Preset {
    /// Every `[PresetN]` in a `cpresets.ini`, in file order.
    pub fn parse(text: &str) -> Vec<Preset> {
        let mut out = Vec::new();
        for s in ini::parse(text) {
            // `Preset1` is the single-player camera; `Preset1h` and friends are the same camera for
            // a split screen, and a frame here is never split.
            let is_single = s
                .name
                .strip_prefix("Preset")
                .is_some_and(|rest| !rest.is_empty() && rest.chars().all(|c| c.is_ascii_digit()));
            if !is_single {
                continue;
            }
            out.push(Preset {
                name: s.get("Name").unwrap_or("").trim_matches('"').to_string(),
                angle_y: s.number("AngleY").unwrap_or(180.0),
                angle_x: s.number("AngleX").unwrap_or(65.0),
                distance: s.number("FollowingDistance").unwrap_or(13.0),
                look_ahead: s.number("LookAheadDistance").unwrap_or(20.0),
                fov: s.number("FOV").unwrap_or(85.0),
            });
        }
        out
    }

    /// Every follow camera of one screen layout in an MX vs. ATV Unleashed camera file
    /// (`Cam\FC_ATVDefault.pb`, `FC_ATV.ini`): sections `[<aspect>/<viewport>/<n>]`, so `view` is
    /// `4x3/1p`, `16x9/1p`, `4x3/2pv` and the like. The keys are `cpresets.ini`'s, with more beside
    /// them (`Min`/`MaxFollowingDistance`, `Min`/`MaxFOV`, the filters, `OffsetFromBodyPoint`) that
    /// nothing reads yet.
    pub fn parse_follow(text: &str, view: &str) -> Vec<Preset> {
        let mut out = Vec::new();
        for s in ini::parse(text) {
            let ours = s
                .name
                .rsplit_once('/')
                .is_some_and(|(v, n)| v.eq_ignore_ascii_case(view) && !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()));
            if !ours {
                continue;
            }
            out.push(Preset {
                name: s.get("Name").unwrap_or("").trim_matches('"').to_string(),
                angle_y: s.number("AngleY").unwrap_or(180.0),
                angle_x: s.number("AngleX").unwrap_or(65.0),
                distance: s.number("FollowingDistance").unwrap_or(13.0),
                look_ahead: s.number("LookAheadDistance").unwrap_or(20.0),
                fov: s.number("FOV").unwrap_or(85.0),
            });
        }
        out
    }
}

#[cfg(test)]
mod follow_tests {
    use super::Preset;

    /// MX vs. ATV's camera file names each preset `[<aspect>/<viewport>/<n>]` (MD37c).
    #[test]
    fn follow_presets_are_read_by_layout() {
        let text = "; comment\r\n[4x3/1p/1]\r\nName = \"Race Camera 1\"\r\nAngleX = 42.0\r\nFollowingDistance = 14.5\r\n\
                    FOV = 85.0\r\n\r\n[4x3/2pv/1]\r\nName = \"Split\"\r\n\r\n[16x9/1p/1]\r\nName = \"Wide\"\r\n\
                    [4x3/1p/2]\r\nName = \"Race Camera 2\"\r\n";
        let one: Vec<_> = Preset::parse_follow(text, "4x3/1p").into_iter().map(|p| (p.name, p.angle_x, p.distance)).collect();
        assert_eq!(one, [("Race Camera 1".to_string(), 42.0, 14.5), ("Race Camera 2".to_string(), 65.0, 13.0)]);
        assert_eq!(Preset::parse_follow(text, "16x9/1p")[0].name, "Wide");
        assert!(Preset::parse(text).is_empty());
    }
}

/// One part of a vehicle: a model, and the node of the chassis it is placed at.
#[derive(Clone, Debug)]
pub struct Part {
    pub model: String,
    /// The name of a node of the chassis model; `Bike` is the chassis's own root.
    pub placement: String,
}

/// A parsed `.sub`: how one bike is built out of the shared chassis and its own parts.
#[derive(Clone, Debug, Default)]
pub struct Vehicle {
    pub parts: Vec<Part>,
    /// `[Objects] MCF`: the animation set the chassis is posed from — `bike.mcf` on every `.sub` on
    /// this disc. The chassis model itself comes from that set's own `SLTFile`.
    pub mcf: String,
    /// `from` -> `to`, as `[Material Changes]` lists them.
    pub materials: Vec<(String, String)>,
}

impl Vehicle {
    pub fn parse(text: &str) -> Vehicle {
        let sections = ini::parse(text);
        let mut parts = Vec::new();
        let mut materials = Vec::new();
        let mut mcf = String::new();
        for section in &sections {
            let lower = section.name.to_ascii_lowercase();
            if lower.starts_with("subobject") {
                if let Some(model) = section.get("SLT") {
                    parts.push(Part {
                        model: slt_name(model),
                        placement: slt_name(section.get("Placement").unwrap_or("Bike")),
                    });
                }
            } else if lower == "objects" {
                mcf = slt_name(section.get("MCF").unwrap_or(""));
            } else if lower == "material changes" {
                // Here the keys are the names the meshes use and the values are what to load
                // instead, so the section is read as pairs rather than looked up by name. Read as
                // the original's text reader reads them, without their spaces: 125sx.sub repaints
                // its plastics with `125 SX_PlasticsAll`, which is `125sx_plasticsall.psm` to the
                // original and was no material at all here, so its seat, fenders and side panels
                // were drawn white (V37).
                for (from, to) in &section.keys {
                    materials.push((slt_name(from), slt_name(to)));
                }
            }
        }
        Vehicle { parts, mcf, materials }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCN: &str = "[SceneInfo]\nSceneName=Supercross01\nDefaultStartPosition=101.49,90.12,458.48\n\
         DefaultStartDirection=0.00,0.00,1.00\n\n[Environment]\nTerrainFile=SX01.ps2.trn\n\n\
         [Fog]\nColorRGB=114,117,123\nMinimumFogDistance=5.00\nMaximumFogDistance=2000.00\n\n\
         [Lights]\nNumberOfLights = 2\n\n[Light1]\nType=Ambient\nColorRGB=109,120,135\n\n\
         [Light2]\n;  The Sun\nType=Directional\nColorRGB=180,178,174\n\
         Position=-457.71,767.67,-368.00\nTargetPosition=384.0,384.0,90.0\n\n\
         [StaticModels]\nNumberOfStaticModels=2\n\n[Model1]\nSLT=bale_single_02\n\
         Position=627.03,94.29,651.93\nLookVector=-0.76,-0.40,-0.51\nUpVector=-0.51,0.86,0.09\n\n\
         [Model2]\nSLT=bale_single_08\nPosition=274.51,92.74,114.97\n";

    /// The stadium rails' material (B101a): two levels, the nearest one, `k = -113`, so level 0 out to
    /// about 190 ft, 1 to about 380 ft and 2 past it, where sx24's far stands are.
    #[test]
    fn a_materials_texture_level_is_the_gs_rule_on_its_depth() {
        let m = Material::parse(
            "[ShaderPass_1]\nmicroProgramName = Vu1StripPrelit.vuo\nTextureMap_1 = redstadiumrails\n\
             MipMap_1 = 2\nlodCalculationMethod = 0\nmagFilter = 1\nminFilter = 4\nk = -113\n",
        );
        assert_eq!(m.lod, TextureLod { levels: 2, fixed: false, l: 0, k: -113, nearest: true });
        assert_eq!(m.lod.level(100.0), 0.0);
        assert_eq!(m.lod.level(300.0), 1.0);
        assert_eq!(m.lod.level(400.0), 2.0);
        assert_eq!(m.lod.level(100_000.0), 2.0, "never past its last level");
        // Two levels mixed: the level itself, not rounded.
        let mixed = TextureLod { nearest: false, ..m.lod };
        assert!((mixed.level(300.0) - (300f32.log2() - 113.0 / 16.0)).abs() < 1e-5);
        // A fixed level is K / 16 at any depth; L doubles the depth's part.
        assert_eq!(TextureLod { fixed: true, k: 16, ..m.lod }.level(400.0), 1.0);
        assert_eq!(TextureLod { l: 1, k: -16 * 15, ..m.lod }.level(256.0), 1.0);
        // A filter that reads no levels (or none set) reads the picture alone.
        assert!(!Material::parse("[ShaderPass_1]\nMipMap_1 = 2\nminFilter = 1\nk = -113\n").lod.reads_levels());
        assert!(!Material::parse("[ShaderPass_1]\nminFilter = 4\n").lod.reads_levels());
    }

    #[test]
    fn a_scene_gives_a_start_a_sun_and_its_props() {
        let s = Scene::parse(SCN);
        assert_eq!(s.name, "Supercross01");
        assert_eq!(s.start, v3(101.49, 90.12, 458.48));
        assert_eq!(s.terrain, "SX01.ps2.trn");
        assert_eq!(s.fog_color, [114, 117, 123]);
        assert_eq!(s.lights.len(), 2);
        assert_eq!(s.models.len(), 2);
        assert_eq!(s.models[0].model, "bale_single_02");
        // The sun points from its position towards what it aims at, and so downwards.
        assert!(s.sun().y < 0.0, "{:?}", s.sun());
        // A prop with no vectors of its own still gets a usable transform.
        assert_eq!(s.models[1].transform().point(v3(0.0, 0.0, 0.0)), s.models[1].pos);
    }

    /// The roads, ruts and light-map tiles a freeride scene paints into its ground (V67) are not props.
    #[test]
    fn a_screen_space_model_is_not_a_prop() {
        let s = Scene::parse(
            "[Model1]\nSLT=Barn\n\
             [Model2]\nSLT=Free06_Road01\nPosition=3271.075439,0.000001,3379.181885\n;-- Extra params\nType=TerrainScreenSpace\n\
             [Model3]\nSLT=Free06_Shadow_01\nType=terrainscreenspace\n",
        );
        let props: Vec<&str> = s.models.iter().map(|m| m.model.as_str()).collect();
        let flat: Vec<&str> = s.ground_meshes.iter().map(|m| m.model.as_str()).collect();
        assert_eq!(props, ["Barn"]);
        assert_eq!(flat, ["Free06_Road01", "Free06_Shadow_01"]);
        assert_eq!(s.ground_meshes[0].pos, v3(3271.075439, 0.000001, 3379.181885));
    }

    /// MX vs. ATV's race props (MD13): a hidden gate and hill-climb flag are not drawn in a free ride,
    /// a start zone, a `Hide=False` gate and a plain prop are.
    #[test]
    fn a_free_ride_draws_no_hidden_race_prop() {
        let s = Scene::parse(
            "[Model1]\nSLT=Barn\n\
             [Model2]\nSLT=AirRace_Start\n;-- Extra params\nType=Waypoint\nActivity=\"Glamis Waypoint Race\"\n\
             AlphaFade=True\nHide=True\nHasCol=True\n\
             [Model3]\nSLT=HC_Flag\nType=ActivitySpecific\nActivity=\"Hill Climb\"\n\
             [Model4]\nSLT=StartZone_Race\nType=StartZone\nActivity=\"Free Ride\"\nHide=True\n\
             [Model5]\nSLT=Open Gate\nType=waypoint\nHide=FALSE\n",
        );
        let names: Vec<&str> = s.models.iter().map(|m| m.model.as_str()).collect();
        assert_eq!(names, ["Barn", "StartZone_Race", "OpenGate"]);
    }

    /// free09's `[Fog]` (10..1000, `Visibility` 1, `Haziness` 0.6) against what the save state of
    /// `recording2.p2m2` holds in its renderer's fog pair, bit for bit; and nat08, the one scene whose
    /// `Visibility` is under 1, where the minimum matters.
    #[test]
    fn the_fog_starts_where_the_haziness_puts_it() {
        let s = Scene::parse(
            "[Fog]\nColorRGB=150,151,139\nVisibility=1.00\nHaziness=0.60\n\
             MinimumFogDistance=10.00\nMaximumFogDistance=1000.00\n",
        );
        let (start, end) = s.fog_range();
        assert_eq!(s.fog_haziness.to_bits(), 0x3f19_9999, "0.6 truncated, as the original reads it");
        assert_eq!((start.to_bits(), end.to_bits()), (0x43bb_3334, 0x447a_0000), "{start} {end}");
        let (start, end) = fog_range(300.0, 450.0, 0.5, 0.8);
        assert_eq!(end, 375.0);
        assert!((start - 0.2 * (375.0 - 64.0)).abs() < 1e-3, "{start}");
        // Out-of-range fractions clamp, and missing ones take the reader's defaults.
        assert_eq!(fog_range(10.0, 1000.0, 2.0, -1.0), (936.0, 1000.0));
        assert_eq!(fog_range(10.0, 1000.0, f32::NAN, f32::NAN), (-54.0, 10.0));
        assert_eq!(Scene::parse(SCN).fog_range(), (0.5 * (2000.0 - 64.0), 2000.0));
    }

    #[test]
    fn a_material_names_its_texture() {
        let m = Material::parse(
            "[General]\nTotalShaderPasses = 1\n\n[ShaderPass_1]  ;---\n\
             microProgramName = Vu1StripDiffuse.vuo\nTextureMap_1 = bales_01_03\nMipMap_1 = 2\n",
        );
        assert_eq!(m.texture.as_deref(), Some("bales_01_03"));
        assert_eq!(m.microprogram.as_deref(), Some("Vu1StripDiffuse.vuo"));
        assert_eq!(m.shading(), Shading::Diffuse);
        assert_eq!((m.alpha_test, m.blend, m.no_depth_write), (None, None, false));
    }

    #[test]
    fn a_material_says_how_it_is_lit_and_laid_over_the_frame() {
        // `seats_red.psm` from a supercross stadium, cut down.
        let m = Material::parse(
            "[General]\n[ShaderPass_1]  ;---\nmicroProgramName = Vu1StripPrelit.vuo\n\
             TextureMap_1 = seats_red\nalphaBlendingOnOff = 1\nalphaTestOnOff = 1\n\
             alphaTestMethod = 5\nalphaReferenceValue = 80\n\
             processingMethodWhenFailedInAlphaTest = 1\nzWriteDisabled = 0\n\
             TextureAnimation = unique\n[ShaderPass_1_Animator_1]\nanimatedMapFramesPerSecond = 15\n",
        );
        assert_eq!(m.shading(), Shading::Prelit);
        assert_eq!(m.alpha_test, Some(Some(80.0)));
        assert!(m.fail_keeps_color);
        assert_eq!(m.blend, Some([0, 1, 1]));
        assert!(!m.no_depth_write);
        assert_eq!(m.animation.as_deref(), Some("unique"));
        // An empty value is no value: `alphaTestOnOff =` is not "on".
        let m = Material::parse(
            "[ShaderPass_1]\nmicroProgramName = Vu1StripConstantColor.vuo\nalphaTestOnOff =\n\
             ShaderRGBA = 64.0, 128.0, 128.0, 128.0\n",
        );
        assert_eq!(m.alpha_test, None);
        assert_eq!(m.shading(), Shading::Constant([64.0, 128.0, 128.0, 128.0]));
    }

    #[test]
    fn a_material_says_whether_its_texture_repeats_or_clamps() {
        // `palmfraunb.psm` clamps along v only; most materials say nothing and repeat both ways.
        let m = Material::parse(
            "[ShaderPass_1]\nTextureMap_1 = palmfraunb\nwrapModeHorizontal = 0\nwrapModeVertical = 1\n",
        );
        assert_eq!(m.clamp, [false, true]);
        assert_eq!(Material::parse("[ShaderPass_1]\nTextureMap_1 = x\n").clamp, [false; 2]);
    }

    /// 125sx.sub's own lines, cut down: its plastics are repainted `125 SX_PlasticsAll`, which the
    /// original's reader takes without the space (V37).
    #[test]
    fn a_bike_build_reads_its_names_without_spaces() {
        let v = Vehicle::parse(
            "[Objects]\nMCF = bike.mcf\n[Material Changes]\nCR-250_PlasticsAll=125SX_PlasticsAll\n\
             250SX_PlasticsAll=125 SX_PlasticsAll\n;Tire=Tire\n[SubObject7]\nSLT=Crossbar\n\
             ;SLT=Fatbar_Pad\nPlacement = Handlebars\n",
        );
        assert_eq!(v.mcf, "bike.mcf");
        assert_eq!(
            v.materials,
            [
                ("CR-250_PlasticsAll".to_string(), "125SX_PlasticsAll".to_string()),
                ("250SX_PlasticsAll".to_string(), "125SX_PlasticsAll".to_string()),
            ]
        );
        assert_eq!((v.parts[0].model.as_str(), v.parts[0].placement.as_str()), ("Crossbar", "Handlebars"));
    }

    #[test]
    fn the_follow_camera_presets_skip_the_split_screen_copies() {
        let p = Preset::parse(
            "[NumberOfPresets]\nNumberOfPresets = 11\n\n[Preset1]\nName = \"Race Cam 1\"\n\
             AngleY = 180.0\nAngleX = 65.0\nFollowingDistance = 13.0\nFOV = 85.0\n\
             LookAheadDistance = 20.0\n\n[Preset2]\nName = \"Race Cam 2\"\nFollowingDistance = 9.0\n\n\
             [Preset1h]\nName = \"Race Cam 1 split\"\nFollowingDistance = 7.0\n",
        );
        assert_eq!(p.len(), 2);
        assert_eq!(p[0].name, "Race Cam 1");
        assert_eq!(p[0].distance, 13.0);
        assert_eq!(p[0].fov, 85.0);
        // The second preset gives no angles, so it falls back to the first camera's.
        assert_eq!(p[1].distance, 9.0);
        assert_eq!(p[1].angle_x, 65.0);
    }
}

/// A world's sky and light by where the eye is (MD9): each map's own [`Lighting`], mixed across a
/// join by [`crate::terrain::Regions::shares`], and the sky of the map with the largest share. Inside
/// a map it is exactly that map's.
#[derive(Clone, Debug)]
pub struct Looks {
    pub regions: crate::terrain::Regions,
    /// Each map's light, in the regions' order.
    pub lights: Vec<crate::world::Lighting>,
}

impl Looks {
    /// The light at a world point, and which map's sky is behind it.
    pub fn at(&self, x: f32, z: f32) -> Option<(crate::world::Lighting, usize)> {
        let shares = self.regions.shares(x, z);
        let parts: Vec<_> = self.lights.iter().copied().zip(shares.iter().copied()).filter(|(_, w)| *w > 0.0).collect();
        let sky = (0..shares.len()).max_by(|&a, &b| shares[a].total_cmp(&shares[b]))?;
        Some((crate::world::Lighting::blend(&parts)?, sky))
    }

    /// The light at a world point under one sky for the whole world (V116): the sun and ambient still
    /// the map's below, as [`Looks::at`] mixes them, since each map's ground is baked by its own sun
    /// (a disc map's light map, a mod map's pages) and another sun darkens it and turns the shadows
    /// against it; the fog `whole`'s. With the map whose sun it is.
    pub fn sunlit_at(&self, x: f32, z: f32, whole: crate::world::Lighting) -> Option<(crate::world::Lighting, usize)> {
        let (lit, over) = self.at(x, z)?;
        Some((crate::world::Lighting { fog_color: whole.fog_color, fog_near: whole.fog_near, fog_far: whole.fog_far, ..lit }, over))
    }

    /// The two skies to crossfade between at a world point (MD26), and the second's share of the
    /// two: the maps with the largest shares, the lower-numbered first, so the pair holds still across
    /// a whole join and only the share moves. Inside a map it is that map twice, with no share.
    /// Where three maps meet the third's sky is left out.
    pub fn skies(&self, x: f32, z: f32) -> Option<([usize; 2], f32)> {
        let shares = self.regions.shares(x, z);
        let mut order: Vec<usize> = (0..shares.len()).collect();
        order.sort_by(|&a, &b| shares[b].total_cmp(&shares[a]));
        let first = *order.first()?;
        let second = order.get(1).copied().filter(|&i| shares[i] > 0.0).unwrap_or(first);
        let pair = [first.min(second), first.max(second)];
        let share = if pair[0] == pair[1] { 0.0 } else { shares[pair[1]] / (shares[pair[0]] + shares[pair[1]]) };
        Some((pair, share))
    }
}

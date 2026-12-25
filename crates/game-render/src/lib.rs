//! **The drawing side of the port: the disc's own models and textures, on screen.**
//!
//! `game-sim` is a pure function of (state, input) and is not allowed to touch a file or a pixel. This
//! crate is the other half: it opens the user's disc, pulls the track and the bike out of the archives,
//! turns the PS2's vertex streams into triangles and its palettes into colours, and rasterises them.
//! Nothing here has to be bit-exact — a render only has to look right — so it uses host `f32` freely.
//!
//! ```text
//! crates/game-render/src/
//!   disc.rs      ISO 9660 -> MX.PSR -> a `.res` member, read from the user's disc at runtime
//!   psg.rs       `.psg` geometry: nodes, materials, LOD groups, VIF streams -> triangle strips
//!   pst.rs       `.pst` textures: a 256-colour palette in the GS's order, plus its mip chain
//!   terrain.rs   `.trn` ground: a patched height field, its palette and its ground texture
//!   sky.rs       `.cub` skies: a cube of vertex-coloured strips around the camera
//!   splat.rs     the freeride ground's paint: masked layers, a detail map and a baked light map
//!   ground_tree.rs  a ground piece's chunks in a quadtree, culled and coarsened a branch at a time
//!   ground_mesh.rs  the roads, ruts and runways a freeride scene paints into that ground
//!   skin.rs      `.mot` motion clips: the channels, the quaternion blend, and the joints on a model
//!   anim.rs      the animation seam: the sim's driving on the disc's clips, bound to one skeleton
//!   biplane.rs   the biplane: its model, the prop cone its state calls for, the pilot, its emitters
//!   ini.rs       the plain-text format `.psm` and `.scn` share
//!   scene.rs     `.scn` scenes (start point, fog, lights, 1506 placed props) and `.psm` materials
//!   eco.rs       `.esb` ecosystems: a track's trees and bushes, as models near and pictures far
//!   toy.rs       `.toy` moving scenery: the cars that drive a clip's path, free06's train among them
//!   world.rs     a track in memory: models, materials and textures matched up by name, and drawn
//!   wrap.rs      a world that wraps round, drawn again one width off across each seam
//!   rider.rs     the rider: its `.sub`, the `.mcf` it names, its skeleton and how it bolts on
//!   chassis.rs   where the renderer put the bike, measured against where the solver put it
//!   big_screen.rs  a stadium's big screen: the player's own view, shrunk into its picture
//!   gpu.rs       the same world through wgpu: uploaded once, skinned and batched on the GPU
//!   raster.rs    a depth-buffered, perspective-correct, textured triangle rasteriser
//!   png.rs       a PNG writer, so a frame can be looked at
//!   replace.rs   replaced textures (V84): a decoded texture swapped for the shell's upscale of it
//!   texhash.rs   PCSX2's texture-replacement names for a `.pst` (V87), so a PCSX2 pack is drawn
//!   mat.rs       vectors and 4x4 transforms in the files' own convention
//!   bin/first-draw.rs   the whole chain: disc in, one frame of a track out
//! ```
//!
//! The format notes are in each module's own docs; they were recovered from the bytes on the disc, so
//! where a field is still unexplained the doc says so rather than inventing a name for it.

pub mod anim;
pub mod animated_toy;
pub mod big_screen;
pub mod biplane;
pub mod car;
pub mod chassis;
pub mod creature;
pub mod disc;
pub mod display_blend;
pub mod eco;
pub mod glow;
#[cfg(feature = "gpu")]
pub mod gpu;
pub mod ground_mesh;
pub mod ground_tree;
pub mod ini;
pub mod kiowa;
pub mod mat;
pub mod particle;
pub mod png;
pub mod psg;
pub mod quad;
pub mod pst;
pub mod raster;
pub mod replace;
pub mod rider;
pub mod scene;
pub mod shadow;
pub mod skin;
pub mod sky;
pub mod soft_levels;
pub mod splat;
pub mod sun_flare;
pub mod tally;
pub mod terrain;
pub mod texhash;
pub mod texture_anim;
pub mod toy;
pub mod vehicle;
pub mod world;
pub mod wrap;

pub use anim::{Rig, Set};
pub use disc::{Disc, Res};
pub use mat::{M4, V3, v3};
pub use psg::Model;
pub use pst::Texture;
pub use raster::Frame;
pub use rider::{Rider, Suit};
pub use scene::{Material, Scene};
// One skeleton, in `skin` where the clips are: `rider::Skeleton` is a re-export of it, so the name
// a rider's model is read into and the name a clip is bound against are the same type.
pub use skin::{Bone, Clip, Pose, Skeleton};
pub use terrain::{Terrain, draw_terrain};
pub use world::{Assets, Camera, draw_scene};

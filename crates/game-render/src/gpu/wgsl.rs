//! The shaders of the views, the meshes, the sky and the overlay.

use super::*;

/// What every shader of the 3D picture knows about its view.
pub(super) const VIEW_WGSL: &str = r#"
struct View {
  vp: mat4x4f,
  eye: vec4f,
  sun: vec4f,
  sun_color: vec4f,
  ambient: vec4f,
  fog_color: vec4f,
  fog: vec4f,
  forward: vec4f,
  right: vec4f,
  up: vec4f,
  origin: vec4f,
  sun_maps: vec4f,
  sun_tint: vec4f,
  sun_layer: array<vec4f, 8>,
  sun_m: array<mat4x4f, 8>,
  sun_world: vec4f,
  sun_world_m: mat4x4f,
}
@group(0) @binding(0) var<uniform> view: View;
@group(0) @binding(1) var palette: texture_2d<f32>;

// A point through a row-vector matrix (`M4::clip`): the matrix's rows are uploaded as its columns.
fn rows(m: mat4x4f, p: vec3f) -> vec4f {
  return p.x * m[0] + p.y * m[1] + p.z * m[2] + m[3];
}
// `vp` looks from the origin (MD15): a point is moved by the view's origin, the camera's eye, first.
fn to_clip(p: vec3f) -> vec4f {
  return rows(view.vp, p - view.origin.xyz);
}
fn fog_at(p: vec3f) -> f32 {
  return clamp((distance(p, view.eye.xyz) - view.fog.x) / max(view.fog.y - view.fog.x, 1.0), 0.0, view.fog.w);
}
"#;

pub(super) const MESH_WGSL: &str = r#"
struct View {
  vp: mat4x4f,
  eye: vec4f,
  sun: vec4f,
  sun_color: vec4f,
  ambient: vec4f,
  fog_color: vec4f,
  fog: vec4f,
  forward: vec4f,
  right: vec4f,
  up: vec4f,
  origin: vec4f,
  sun_maps: vec4f,
  sun_tint: vec4f,
  sun_layer: array<vec4f, 8>,
  sun_m: array<mat4x4f, 8>,
  sun_world: vec4f,
  sun_world_m: mat4x4f,
}
@group(0) @binding(0) var<uniform> view: View;
@group(0) @binding(1) var palette: texture_2d<f32>;

fn rows(m: mat4x4f, p: vec3f) -> vec4f {
  return p.x * m[0] + p.y * m[1] + p.z * m[2] + m[3];
}
fn dir(m: mat4x4f, d: vec3f) -> vec3f {
  return (d.x * m[0] + d.y * m[1] + d.z * m[2]).xyz;
}

struct Material {
  constant: vec4f,
  cutoff: f32,
  shading: u32,
  coverage: u32,
  below: f32,
  lod: vec4f,
  diffuse: vec4f,
}
@group(1) @binding(0) var<uniform> material: Material;
@group(1) @binding(1) var tex: texture_2d<f32>;
@group(1) @binding(2) var samp: sampler;

struct In {
  @location(0) pos: vec3f,
  @location(1) normal: vec3f,
  @location(2) uv: vec2f,
  @location(3) color: vec4f,
  @location(4) node: u32,
  @location(5) m0: vec4f,
  @location(6) m1: vec4f,
  @location(7) m2: vec4f,
  @location(8) m3: vec4f,
  @location(9) pal: vec2u,
  @location(10) cover: f32,
}
struct Out {
  @builtin(position) clip: vec4f,
  @location(0) uv: vec2f,
  @location(1) lit: vec3f,
  @location(2) fog: f32,
  @location(3) @interpolate(flat) cover: f32,
  // Where it is from the view's origin, and the share of its light the sun gives (V108).
  @location(4) at: vec3f,
  @location(5) sun: vec3f,
}

// `eco::covers`: whether a copy drawn at `cover` keeps this pixel of a 4x4 ordered dither; below 0
// the pattern's complement keeps `-cover` of them.
fn covers(at: vec2f, cover: f32) -> bool {
  var bayer = array<u32, 16>(0u, 8u, 2u, 10u, 12u, 4u, 14u, 6u, 3u, 11u, 1u, 9u, 15u, 7u, 13u, 5u);
  let p = vec2u(at) & vec2u(3u);
  let t = (f32(bayer[p.y * 4u + p.x]) + 0.5) / 16.0;
  return select((t >= 1.0 + cover), (t < cover), (cover >= 0.0));
}

// A node's matrix, four texels of the palette.
fn node_matrix(i: u32) -> mat4x4f {
  let x = i32(i % 256u) * 4;
  let y = i32(i / 256u);
  return mat4x4f(
    textureLoad(palette, vec2i(x, y), 0),
    textureLoad(palette, vec2i(x + 1, y), 0),
    textureLoad(palette, vec2i(x + 2, y), 0),
    textureLoad(palette, vec2i(x + 3, y), 0),
  );
}

@vertex fn vs(v: In) -> Out {
  // A vertex whose node the pose does not reach stays where it is, as `skin::skin` leaves it.
  let node = node_matrix(select(0u, v.pal.x + v.node, v.node < v.pal.y));
  let inst = mat4x4f(v.m0, v.m1, v.m2, v.m3);
  let world = rows(inst, rows(node, v.pos).xyz).xyz;
  let n = dir(inst, dir(node, v.normal));
  let l = length(n);
  let normal = select(n, n / l, l > 0.0);
  let paint = v.color.rgb * 255.0 / 128.0;
  var lit = (view.ambient.rgb + view.sun_color.rgb * max(-dot(normal, view.sun.xyz), 0.0)) * paint;
  var sun = view.sun_color.rgb * max(-dot(normal, view.sun.xyz), 0.0) * paint;
  if (material.shading == 1u) {
    lit = paint;
    sun = vec3f(0.0);
  } else if (material.shading == 2u) {
    lit = material.constant.rgb / 128.0;
    sun = vec3f(0.0);
  } else if (material.shading == 3u) {
    // An MX vs. ATV plant (B149, `world::plant_light`): the ambient's colour twice, scaled by the
    // scene's Eco scales, the second by the sun's horizontal lambert, clamped at the material's
    // top (2 for a model, B155; 1 for a picture, B179) before the paint. The sun's share our shadows take away is what the second term adds.
    let flat = vec3f(view.sun.x, 0.0, view.sun.z);
    let k = select(0.0, max(-dot(normal, normalize(flat)), 0.0), length(flat) > 1e-6);
    let top = vec3f(material.constant.a);
    let base = min(view.ambient.rgb * material.constant.rgb, top);
    lit = min(view.ambient.rgb * material.constant.rgb + view.ambient.rgb * material.diffuse.rgb * k, top) * paint;
    sun = lit - base * paint;
  }
  var o: Out;
  o.at = world;
  o.sun = sun;
  // The copy's place came already moved by the view's origin (MD15), as `vp` looks from it.
  o.clip = rows(view.vp, world);
  o.uv = v.uv;
  o.lit = lit;
  o.fog = clamp((distance(world, view.eye.xyz - view.origin.xyz) - view.fog.x) / max(view.fog.y - view.fog.x, 1.0), 0.0, view.fog.w);
  o.cover = v.cover;
  return o;
}

@fragment fn fs(i: Out) -> @location(0) vec4f {
  var t: vec4f;
  if ((material.coverage & 1u) == 1u) {
    // A cut-out that keeps its coverage (leaves) has it kept by its texture's mips (V58), and reads
    // one level a pixel, not a mix of two, which would fall under the cutoff between them. Which
    // of the two levels about the pixel's own it reads is dithered by how far it is between them
    // (V85), so a nearing bush's sharper level comes in over the octave, not on one frame. The
    // colour is the two levels' mixed where both are leaf.
    let size = vec2f(textureDimensions(tex, 0));
    let gx = dpdx(i.uv * size);
    let gy = dpdy(i.uv * size);
    let lod = max(0.5 * log2(max(max(dot(gx, gx), dot(gy, gy)), 1e-8)), 0.0);
    let lo = floor(lod);
    let f = lod - lo;
    let fine = textureSampleLevel(tex, samp, i.uv, lo) * 255.0;
    let coarse = textureSampleLevel(tex, samp, i.uv, lo + 1.0) * 255.0;
    let up = covers(i.clip.xy + vec2f(2.0, 1.0), f);
    let other = select(coarse, fine, up);
    t = select(fine, coarse, up);
    if (other.a >= material.cutoff) {
      t = vec4f(mix(fine.rgb, coarse.rgb, f), t.a);
    }
  } else if (material.lod.x > 0.0) {
    // B101a: no sharper than the level the original reads at this depth (`TextureLod::level`):
    // where the screen's own level is finer, its footprint grown to that level's, in one sample.
    let size = vec2f(textureDimensions(tex, 0));
    let gx = dpdx(i.uv);
    let gy = dpdy(i.uv);
    let screen = 0.5 * log2(max(max(dot(gx * size, gx * size), dot(gy * size, gy * size)), 1e-8));
    let flags = u32(material.lod.w);
    let ahead = max(dot(i.at - (view.eye.xyz - view.origin.xyz), normalize(view.forward.xyz)), 1.0);
    var level = select(log2(ahead) * material.lod.z + material.lod.y, material.lod.y, (flags & 2u) != 0u);
    // B137: a render taller than the original's 448 lines reads that many levels finer
    // (`levels_over_original`, `view.forward.w`), before the nearest level is picked.
    level = clamp(level - view.forward.w, 0.0, material.lod.x);
    if ((flags & 1u) != 0u) {
      level = min(floor(level + 0.5), material.lod.x);
    }
    // Counted on the uploaded top, where a phone's cap left the largest levels out, and a replaced
    // texture's (B104) is larger than the disc's.
    level = max(level - f32((flags >> 2u) & 15u) + f32((flags >> 6u) & 15u), 0.0);
    let grow = exp2(max(level - screen, 0.0));
    t = textureSampleGrad(tex, samp, i.uv, gx * grow, gy * grow) * 255.0;
  } else if ((u32(material.lod.w) & 1024u) != 0u) {
    t = full_size_read(i.uv) * 255.0;
  } else {
    t = textureSample(tex, samp, i.uv) * 255.0;
  }
  let a = t.a;
  if (a < material.cutoff || a >= material.below || (i.cover < 1.0 && !covers(i.clip.xy, i.cover))) {
    discard;
  }
  // Our shadows (V108) take the sun's share away, or a prelit model's light down to what the light
  // maps keep in their shadows; the original's fall on the ground alone.
  var lit = i.lit;
  if (view.sun_maps.x > 1.5 && material.shading != 2u) {
    let h = sun_hidden(i.at);
    if (material.shading == 1u) {
      lit = lit * mix(1.0, view.sun_tint.y, h);
    } else {
      lit = lit - i.sun * h;
    }
  }
  // B104: rounded down at each step, as the GS's whole-number modulate (`texel * colour >> 7`) and
  // fog drop the fraction; to the nearest, sx24's stands read 3-5 greys over the original.
  let out = clamp(floor(floor(t.rgb * lit) * (1.0 - i.fog) + view.fog_color.rgb * i.fog), vec3f(0.0), vec3f(255.0));
  // An additive material's colour, `Cs * As`, added over what is drawn by its blend (V127).
  if ((material.coverage & 2u) != 0u) {
    return vec4f(out / 255.0 * (t.a / 255.0), t.a / 255.0);
  }
  // Unblended, the alpha only says what a big screen's picture keeps (F127): all but the screen.
  if ((material.coverage & 12u) != 0u) {
    return vec4f(out / 255.0, select(1.0, 0.0, (material.coverage & 8u) != 0u));
  }
  return vec4f(out / 255.0, t.a / 255.0);
}

// Drawn into a shadow map (V108): depth only, from the texels that are drawn.
// B150 (`full_size_only`): a texture the original reads at its full size alone is read no smaller
// than the uploaded level that is the disc's full size (a phone's cap leaves the largest levels
// out, a replacement is larger), and sharper where the screen needs it.
fn full_size_read(uv: vec2f) -> vec4f {
  let whole = u32(material.lod.w);
  let top = max(f32((whole >> 6u) & 15u) - f32((whole >> 2u) & 15u), 0.0);
  let size = vec2f(textureDimensions(tex, 0));
  let gx = dpdx(uv * size);
  let gy = dpdy(uv * size);
  let screen = 0.5 * log2(max(max(dot(gx, gx), dot(gy, gy)), 1e-8));
  return textureSampleLevel(tex, samp, uv, clamp(screen, 0.0, top));
}

@fragment fn fs_shadow(i: Out) {
  var a = textureSample(tex, samp, i.uv).a * 255.0;
  if ((u32(material.lod.w) & 1024u) != 0u) {
    a = full_size_read(i.uv).a * 255.0;
  }
  if (a < material.cutoff || a >= material.below || (i.cover < 1.0 && !covers(i.clip.xy, i.cover))) {
    discard;
  }
}
"#;

/// The models' shader with the shadow maps' reading ([`shadows::SHADOW_WGSL`]).
pub(super) fn mesh_wgsl() -> String {
    format!("{MESH_WGSL}{}", shadows::shadow_wgsl())
}

/// The backdrop: the sky's faces looked up along each pixel's ray (`Sky::color`), or the fog's colour.
pub(super) const SKY_WGSL: &str = r#"
struct View {
  vp: mat4x4f,
  eye: vec4f,
  sun: vec4f,
  sun_color: vec4f,
  ambient: vec4f,
  fog_color: vec4f,
  fog: vec4f,
  forward: vec4f,
  right: vec4f,
  up: vec4f,
  origin: vec4f,
}
@group(0) @binding(0) var<uniform> view: View;
@group(1) @binding(0) var faces: texture_2d_array<f32>;
@group(1) @binding(1) var samp: sampler;
// The second sky, crossfaded in across a combined world's join (MD26), and how: its share, and
// whether the first and the second are there at all (the fog's colour where one is not).
@group(1) @binding(2) var others: texture_2d_array<f32>;
@group(1) @binding(3) var<uniform> blend: vec4f;

struct Out {
  @builtin(position) pos: vec4f,
  @location(0) ndc: vec2f,
}

@vertex fn vs(@builtin(vertex_index) i: u32) -> Out {
  let p = vec2f(f32((i & 1u) << 2u) - 1.0, f32((i & 2u) << 1u) - 1.0);
  var o: Out;
  o.pos = vec4f(p, 0.5, 1.0);
  o.ndc = p;
  return o;
}

@fragment fn fs(i: Out) -> @location(0) vec4f {
  let d = view.forward.xyz + view.right.xyz * i.ndc.x + view.up.xyz * i.ndc.y;
  let a = abs(d);
  var face = 0;
  var uv = vec2f(0.0);
  if (a.y >= a.x && a.y >= a.z) {
    if (d.y > 0.0) {
      face = 4;
      uv = vec2f(d.x, d.z) / a.y;
    } else {
      face = 5;
      uv = vec2f(d.x, -d.z) / a.y;
    }
  } else if (a.z >= a.x) {
    if (d.z > 0.0) {
      face = 0;
      uv = vec2f(d.x, -d.y) / a.z;
    } else {
      face = 2;
      uv = vec2f(-d.x, -d.y) / a.z;
    }
  } else if (d.x < 0.0) {
    face = 1;
    uv = vec2f(d.z, -d.y) / a.x;
  } else {
    face = 3;
    uv = vec2f(-d.z, -d.y) / a.x;
  }
  let fog = view.fog_color.rgb / 255.0;
  let first = select(fog, textureSampleLevel(faces, samp, (uv + 1.0) * 0.5, face, 0.0).rgb, blend.y > 0.5);
  let second = select(fog, textureSampleLevel(others, samp, (uv + 1.0) * 0.5, face, 0.0).rgb, blend.z > 0.5);
  return vec4f(mix(first, second, blend.x), 1.0);
}
"#;

/// Images laid over the target texel for texel: the overlay's multiply and add, and the blit.
pub(super) const PLACE_WGSL: &str = r#"
struct Place {
  origin: vec2f,
  scale: f32,
}
@group(0) @binding(0) var a: texture_2d<f32>;
@group(0) @binding(1) var b: texture_2d<f32>;
@group(0) @binding(2) var<uniform> place: Place;

@vertex fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
  return vec4f(f32((i & 1u) << 2u) - 1.0, f32((i & 2u) << 1u) - 1.0, 0.5, 1.0);
}

fn texel(t: texture_2d<f32>, pos: vec4f) -> vec4f {
  let size = vec2i(textureDimensions(t));
  let at = clamp(vec2i(floor((pos.xy - place.origin) / place.scale)), vec2i(0), size - 1);
  return textureLoad(t, at, 0);
}

@fragment fn fs_mul(@builtin(position) pos: vec4f) -> @location(0) vec4f {
  return vec4f(texel(a, pos).rgb, 1.0);
}
@fragment fn fs_add(@builtin(position) pos: vec4f) -> @location(0) vec4f {
  return vec4f(texel(b, pos).rgb, 0.0);
}
@fragment fn fs_blit(@builtin(position) pos: vec4f) -> @location(0) vec4f {
  return vec4f(texel(a, pos).rgb, 1.0);
}
"#;

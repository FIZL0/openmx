//! The ground's shaders and their pipeline.

use super::*;

/// The ground's shader, with the track's paint program written out pass by pass (`Splat::paint`).
pub(super) fn ground_wgsl(paint: Option<&Splat>, dirt: [f32; 3]) -> String {
    let mut s = String::from(VIEW_WGSL);
    s.push_str(
        "@group(1) @binding(0) var tiled: sampler;\n\
         @group(1) @binding(1) var clamped: sampler;\n\
         @group(1) @binding(2) var shadow: texture_2d<f32>;\n",
    );
    let layers = paint.map_or(0, |p| p.textures.len());
    for i in 0..layers {
        s.push_str(&format!("@group(1) @binding({}) var layer{i}: texture_2d<f32>;\n", 3 + i));
    }
    // The roads and ruts drawn into the paint after its passes (V67).
    // B117b: the ground's own detail pass near the eye, the binding after the layers.
    let near = paint.and_then(|p| p.near.as_ref());
    if near.is_some() {
        s.push_str(&format!("@group(1) @binding({}) var near_detail: texture_2d<f32>;\n", 3 + layers));
    }
    let meshed = paint.is_some_and(|p| p.meshes.is_some());
    if meshed {
        s.push_str(ground_mesh::WGSL_BINDINGS);
    }
    s.push_str(GROUND_VS_WGSL);
    s.push_str(&crate::splat::paint_depth_wgsl());
    s.push_str(
        "@fragment fn fs(i: Out) -> @location(0) vec4f {\n\
           let x = i.world.x;\n\
           let z = i.world.z;\n\
           let depth = log2(max(paint_depth(i.world), 1.0));\n\
           let paint_ft = paint_texel(max(paint_depth(i.world), 1.0));\n\
           var frame = vec4f(0.0);\n\
           var src = vec4f(0.0);\n\
           var t = vec4f(0.0);\n\
           var uv = vec2f(0.0);\n\
           var g = mat2x2f();\n",
    );
    let f = |v: f32| format!("{v:?}");
    if let Some(p) = paint {
        for (j, pass) in p.passes.iter().enumerate() {
            // B147: the curve table's turn, as the software path and the original take it (B123).
            let (sin, cos) = pass.turn;
            s.push_str(&format!(
                "  uv = vec2f((x * {c} + z * {sn}) * {su}, (z * {c} - x * {sn}) * {sv});\n",
                c = f(cos),
                sn = f(sin),
                su = f(pass.scale[0]),
                sv = f(pass.scale[1]),
            ));
            // V97: no sharper than the level the original's paint camera reads it at; V101: and
            // the paint target's texel on top, both added to the screen's footprint.
            match &pass.mip {
                Some(m) => s.push_str(&format!(
                    "  g = floor_grads(dpdx(uv), dpdy(uv), mip_width({size}, clamp(depth + {bias}, 0.0, {levels}), paint_ft, {scale}));\n",
                    size = f(p.textures[pass.texture].width.max(p.textures[pass.texture].height).max(1) as f32),
                    bias = f(m.bias),
                    levels = f(m.levels as f32),
                    scale = f(pass.scale[0].abs().max(pass.scale[1].abs())),
                )),
                None => s.push_str("  g = mat2x2f(dpdx(uv), dpdy(uv));\n"),
            }
            // B114: the layers hold the GS's own alpha (`splat::gs_texture`), and each read gives up
            // what the GS's filter drops on average (`Splat::filter_loss`).
            let loss = p.filter_loss(j);
            s.push_str(&format!(
                "  t = max(textureSampleGrad(layer{}, tiled, uv, g[0], g[1]) * 255.0 - vec4f({}, {}, {}, {}), vec4f(0.0));\n",
                pass.texture,
                f(loss[0]),
                f(loss[1]),
                f(loss[2]),
                f(loss[3])
            ));
            s.push_str(&format!(
                // B113: the GS drops the fraction after each modulate and blend (`splat::gs_round`).
                "  src = floor(vec4f(t.rgb * vec3f({}, {}, {}) / 128.0, min(t.a * {} / 128.0, 255.0)));\n",
                f(pass.rgba[0]),
                f(pass.rgba[1]),
                f(pass.rgba[2]),
                f(pass.rgba[3])
            ));
            match pass.blend {
                None => s.push_str("  frame = src;\n"),
                Some([a, b, c, d]) => {
                    let pick = |w: u8| match w {
                        0 => "src.rgb",
                        1 => "frame.rgb",
                        _ => "vec3f(0.0)",
                    };
                    let alpha = match c {
                        0 => "src.a".to_string(),
                        1 => "frame.a".to_string(),
                        _ => f(pass.fixed),
                    };
                    s.push_str(&format!(
                        "  frame = vec4f(floor(clamp(({} - {}) * {alpha} / 128.0 + {}, vec3f(0.0), vec3f(255.0))), src.a);\n",
                        pick(a),
                        pick(b),
                        pick(d)
                    ));
                }
            }
        }
    }
    if meshed {
        s.push_str(&ground_mesh::apply_wgsl());
    }
    // B114: the light map's texels are its strengths; less what the GS's floored filter loses.
    let (x0, x1, z0, z1, mapped, loss) = match paint.and_then(|p| p.shadow.as_ref()) {
        Some(sh) => (sh.x0, sh.x1, sh.z0, sh.z1, true, sh.filter_loss()),
        None => (0.0, 1.0, 0.0, 1.0, false, 0.0),
    };
    s.push_str(&format!(
        "  let u = (x - {x0}) / ({x1} - {x0});\n\
           let v = ({z1} - z) / ({z1} - {z0});\n\
           let baked = max(textureSample(shadow, clamped, vec2f(u, v)).r * 255.0 - {loss}, 0.0) / 128.0;\n\
           let inside = {mapped} && u >= 0.0 && u < 1.0 && v >= 0.0 && v < 1.0;\n\
           ground_baked = select(-1.0, baked, inside);\n",
        x0 = f(x0),
        x1 = f(x1),
        z0 = f(z0),
        z1 = f(z1),
        loss = f(loss),
    ));
    match paint {
        Some(_) => {
            s.push_str(
                "  let painted = floor(clamp(frame.rgb, vec3f(0.0), vec3f(255.0)));\n\
                   let shaded = select(painted, min(painted * baked, vec3f(255.0)), inside);\n\
                   let lit = select(i.sunlit, vec3f(1.0), inside);\n",
            );
            s.push_str(&near_detail_wgsl(near));
        }
        None => s.push_str(&format!(
            "  let texel = vec3f(255.0);\n\
               let lit = i.sunlit * vec3f({}, {}, {}) / 255.0;\n",
            f(dirt[0]),
            f(dirt[1]),
            f(dirt[2])
        )),
    }
    s.push_str(
        "  let out = clamp(texel * lit * (1.0 - i.fog) + view.fog_color.rgb * i.fog, vec3f(0.0), vec3f(255.0));\n\
           return vec4f(out / 255.0, 1.0);\n\
         }\n",
    );
    s
}

/// The paint's last step (B117b, [`crate::splat::NearDetail::over`]): `shaded`, the lit paint, made
/// `texel`. A leaf nearer the eye than the original's level-of-detail reach is times `TerrainColor`
/// with the detail map blended over it, `(Cs - Cd) * As + Cd`; a farther one is times
/// `DetailReplacementColor`. Each step drops its fraction as the GS does. Without a near detail the
/// paint is left as it is.
pub(super) fn near_detail_wgsl(near: Option<&crate::splat::NearDetail>) -> String {
    use crate::splat::{NEAR_DETAIL_LEAF, NEAR_DETAIL_REACH};
    let Some(n) = near else {
        return "  let texel = shaded;\n".to_string();
    };
    let f = |v: f32| format!("{v:?}");
    let v3 = |c: [f32; 3]| format!("vec3f({}, {}, {})", f(c[0]), f(c[1]), f(c[2]));
    format!(
        "  let leaf = floor(i.world.xz / {leaf}) * {leaf};\n\
           let nearest = clamp(view.eye.xz, leaf, leaf + vec2f({leaf}));\n\
           let detail_near = distance(vec3f(nearest.x, i.world.y, nearest.y), view.eye.xyz) < {reach};\n\
           let d = textureSample(near_detail, tiled, i.world.xz / {repeat}) * 255.0;\n\
           let base = floor(shaded * {near} / 128.0);\n\
           let detailed = clamp(floor((d.rgb - base) * d.a / 128.0) + base, vec3f(0.0), vec3f(255.0));\n\
           let texel = select(floor(shaded * {far} / 128.0), detailed, detail_near);\n",
        leaf = f(NEAR_DETAIL_LEAF),
        reach = f(NEAR_DETAIL_REACH),
        repeat = f(n.repeat),
        near = v3(n.near_colour),
        far = v3(n.far_colour),
    )
}

/// [`near_detail_wgsl`] for a disc map in a world (F115): `mixed`, the map's lit paint, its sharp
/// splat and baked page blended, made near or far by its leaf, in the map's own feet `q`, the eye
/// moved into them as the pixel is. The map is read from `splat_layers` at `layer`, with gradients,
/// as a map's block runs in non-uniform control flow. Nothing for a map with no near detail.
///
/// B140: it works on the paint under the light, `mixed` times the sun on the pixel (`ground_sun`),
/// clipped at 255 as alone's `shaded` is, and gives back that over the sun, which the world's ground
/// multiplies by last. Clipping `mixed` itself at 255 capped a disc map's shaded slopes at 255 times
/// the ambient light: a map's modulate page divides its light map by the sun, so in shade `mixed`
/// is some 3.5 times the lit paint, and free06's red there came out 108 in place of 135.
pub(super) fn world_near_detail_wgsl(near: Option<&crate::splat::NearDetail>, layer: u32) -> String {
    use crate::splat::{NEAR_DETAIL_LEAF, NEAR_DETAIL_REACH};
    let Some(n) = near else {
        return String::new();
    };
    let f = |v: f32| format!("{v:?}");
    let v3 = |c: [f32; 3]| format!("vec3f({}, {}, {})", f(c[0]), f(c[1]), f(c[2]));
    format!(
        "  {{
  let eye = view.eye.xz - (xz - q);
  let leaf = floor(q / {leaf}) * {leaf};
  let nearest = clamp(eye, leaf, leaf + vec2f({leaf}));
  let detail_near = distance(vec3f(nearest.x, ground_y, nearest.y), vec3f(eye.x, view.eye.y, eye.y)) < {reach};
  let d = textureSampleGrad(splat_layers, tiled, q / {repeat}, {layer}, gx / {repeat}, gy / {repeat}) * 255.0;
  let sun = max(ground_sun, vec3f(1e-3));
  let shaded = min(mixed * sun, vec3f(255.0));
  if detail_near {{
  let base = floor(shaded * {near} / 128.0);
  mixed = clamp(floor((d.rgb - base) * d.a / 128.0) + base, vec3f(0.0), vec3f(255.0)) / sun;
  }} else {{
  mixed = floor(shaded * {far} / 128.0) / sun;
  }}
  }}
",
        leaf = f(NEAR_DETAIL_LEAF),
        reach = f(NEAR_DETAIL_REACH),
        repeat = f(n.repeat),
        near = v3(n.near_colour),
        far = v3(n.far_colour),
    )
}

/// The ground's vertex shader, the same for every paint: the world position goes on to the paint,
/// and the sun on the stored normal and the fog are worked out per corner.
pub(super) const GROUND_VS_WGSL: &str = r#"struct Out { @builtin(position) clip: vec4f, @location(0) world: vec3f, @location(1) sunlit: vec3f, @location(2) fog: f32, @location(3) @interpolate(flat) fade: u32 }
@vertex fn vs(@location(0) pos: vec3f, @location(1) normal: vec3f, @builtin(instance_index) fade: u32) -> Out {
  var o: Out;
  o.clip = to_clip(pos);
  o.fade = fade;
  o.world = pos;
  let l = length(normal);
  let n = select(normal, normal / l, l > 0.0);
  o.sunlit = view.ambient.rgb + view.sun_color.rgb * max(-dot(n, view.sun.xyz), 0.0);
  o.fog = fog_at(pos);
  return o;
}
"#;

/// The feet over which a disc map's splat fades into its baked page at the end of the view's sharp
/// reach (F97), so the reach's edge is not a line that rides along with the camera.
pub const SHARP_FADE_FT: f32 = 40.0;

/// The view's sharp reach (`view.eye.w`) that runs every disc map's splat everywhere: as far as no
/// view sees.
pub const SHARP_EVERYWHERE: f32 = 1.0e9;

/// [`sharp_mix`] in WGSL: `sharp_mix_at(d)` against the view's sharp reach `view.eye.w`.
pub(super) fn sharp_mix_wgsl() -> String {
    format!("fn sharp_mix_at(d: f32) -> f32 {{ return clamp((view.eye.w - d) / {:?}, 0.0, 1.0); }}\n", SHARP_FADE_FT)
}

/// How much of a disc map's splat a pixel `d` feet from the eye shows over its baked page, under a
/// sharp reach of `reach` feet (F97): all of it up to [`SHARP_FADE_FT`] short of the reach, none
/// past it, and a fade between.
pub fn sharp_mix(d: f32, reach: f32) -> f32 {
    ((reach - d) / SHARP_FADE_FT).clamp(0.0, 1.0)
}

/// A ground pipeline: the shader's `vs` and its fragment program `fs` (V92: the whole ground's, a
/// fading piece's and the stand-in's).
pub(super) fn ground_pipeline(device: &wgpu::Device, module: &wgpu::ShaderModule, layout: &wgpu::PipelineLayout, format: wgpu::TextureFormat, fs: &str) -> wgpu::RenderPipeline {
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("ground"),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module,
            entry_point: Some("vs"),
            compilation_options: Default::default(),
            buffers: &[Some(wgpu::VertexBufferLayout {
                array_stride: std::mem::size_of::<GroundVertex>() as u64,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3],
            })],
        },
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: Some(depth_state(true, wgpu::CompareFunction::Greater)),
        multisample: Default::default(),
        fragment: Some(wgpu::FragmentState { module, entry_point: Some(fs), compilation_options: Default::default(), targets: &[Some(format.into())] }),
        multiview_mask: None,
        cache: None,
    })
}

/// A ground shader's fragment program as three (V92): `fs`, every pixel; `fs_fade`, the share of an
/// 8x8 screen pattern the draw's instance says ([`GpuGround::fade_instance`]); and `fs_stand_in`,
/// the world's stand-in, drawing the places of the pattern the piece whose rectangle the pixel is in
/// does not (V93: its cover texel lists the pieces whose rectangles overlap it). A piece fading in
/// draws the pattern's first `k` of 64 places and the stand-in the rest, so the two together cover
/// each pixel once, and a step of the fade changes a sixty-fourth of the piece's pixels. In a cell
/// shared with a piece drawn less, the stand-in draws the places of the piece's own behind
/// everything rather than not at all: where the stand-in beyond the piece's edge stands higher than
/// the piece, it closes the gap it would leave there, and it never shows in front of the piece.
pub(super) fn faded_ground(wgsl: String) -> String {
    let head = "@fragment fn fs(i: Out) -> @location(0) vec4f {";
    debug_assert!(wgsl.contains(head), "a ground shader without its fragment program");
    let mut s = wgsl.replacen(head, "fn shade(i: Out) -> vec4f {", 1);
    s.push_str(&shadows::shadow_wgsl());
    s.push_str(GROUND_SHADOWED_WGSL);
    s.push_str(&format!(
        "fn bayer(p: vec2u) -> u32 {{
  let x = p.x & 7u;
  let v = x ^ (p.y & 7u);
  return ((v & 1u) << 5u) | ((x & 1u) << 4u) | ((v & 2u) << 2u) | ((x & 2u) << 1u) | ((v & 4u) >> 1u) | ((x & 4u) >> 2u);
}}
@fragment fn fs(i: Out) -> @location(0) vec4f {{
  return shadowed(i, shade(i));
}}
@fragment fn fs_fade(i: Out) -> @location(0) vec4f {{
  let c = shadowed(i, shade(i));
  if bayer(vec2u(i.clip.xy)) >= i.fade {{
    discard;
  }}
  return c;
}}
@group(3) @binding(0) var cover: texture_2d<u32>;
@group(3) @binding(1) var<uniform> cover_grid: vec4f;
@group(3) @binding(2) var cover_lists: texture_2d<u32>;
@group(3) @binding(3) var cover_rects: texture_2d<f32>;
@group(3) @binding(4) var cover_shown: texture_2d<u32>;
fn cover_slot(n: u32) -> vec2i {{
  return vec2i(i32(n % {row}u), i32(n / {row}u));
}}
struct Behind {{ @location(0) color: vec4f, @builtin(frag_depth) depth: f32 }}
@fragment fn fs_stand_in(i: Out) -> Behind {{
  let size = vec2i(textureDimensions(cover));
  let at = clamp(vec2i(floor(i.world.xz * cover_grid.x + cover_grid.yz)), vec2i(0), size - vec2i(1));
  let pieces = textureLoad(cover, at, 0).r;
  // Inside a piece's rectangle, that piece's draw; inside none of the cell's, the least of theirs.
  var least = {steps}u;
  var inside = {steps}u;
  var found = false;
  for (var k = 0u; k < (pieces & 255u); k++) {{
    let slot = cover_slot(textureLoad(cover_lists, cover_slot((pieces >> 8u) + k), 0).r);
    let shown = textureLoad(cover_shown, slot, 0).r;
    least = min(least, shown);
    let r = textureLoad(cover_rects, slot, 0);
    if all(i.world.xz >= r.xy) && all(i.world.xz < r.zw) {{
      inside = min(inside, shown);
      found = true;
    }}
  }}
  if (pieces & 255u) == 0u {{
    least = 0u;
  }}
  var depth = i.clip.z;
  if bayer(vec2u(i.clip.xy)) < select(least, inside, found) {{
    // The piece draws this place. In a cell another piece there draws less of, the stand-in is
    // drawn behind everything instead, so it fills only what the piece's edge leaves open where the
    // stand-in beyond the edge stands higher than the piece.
    if !found || least >= inside {{
      discard;
    }}
    depth = i.clip.z * 0.001;
  }}
  return Behind(shadowed(i, shade(i)), depth);
}}
",
        row = COVER_ROW,
        steps = FADE_STEPS,
    ));
    s
}

/// The sun's shadows over the ground's colour `c` (V108). The original's lays its tint over it at
/// its share, as `(Cs - Cd) * As + Cd` does. Ours take the sun's share away: on a light map, down to
/// the level the map keeps in its own shadows (`ground_baked`, which the painted ground sets; under
/// the baked shadows nothing more), elsewhere down to the ambient light. Both under the fog.
pub(super) const GROUND_SHADOWED_WGSL: &str = r#"
var<private> ground_baked: f32 = -1.0;
fn shadowed(i: Out, c: vec4f) -> vec4f {
  if (view.sun_maps.x < 0.5) {
    return c;
  }
  let h = sun_hidden(i.world - view.origin.xyz);
  let fog = view.fog_color.rgb / 255.0;
  if (view.sun_maps.x < 1.5) {
    let s = view.sun_tint.rgb / 255.0 * (1.0 - i.fog) + fog * i.fog;
    return vec4f(mix(c.rgb, s, view.sun_tint.a * h), c.a);
  }
  var dim = view.ambient.rgb / max(i.sunlit, vec3f(1e-3));
  if (ground_baked >= 0.0) {
    dim = vec3f(view.sun_tint.x / max(ground_baked, 1e-3));
  }
  let k = mix(vec3f(1.0), min(dim, vec3f(1.0)), h);
  return vec4f(c.rgb * k + fog * i.fog * (1.0 - k), c.a);
}
"#;

/// The ground's shader for a mod track's terrain pages (MD4, [`Pages`]): the page each leaf takes
/// looked up per pixel, at the place on it the original's mapping gives, the detail map blended over
/// it, and the dirt colour where no page reaches. The page coordinates jump at every page's edge, so
/// the mip level comes from the world position, which does not.
///
/// With `unlit` ([`Renderer::pages_unlit`]: a supercross stadium) a page is drawn as it is, without
/// the scene's sun and ambient (B94): the original's sx24 dirt is its page texel times one, and
/// setting the live ambient to black in PCSX2 blackens the rider but leaves the dirt the same to the
/// level. Lit, sx24's dirt was 0.75 of the original's.
pub(super) fn ground_pages_wgsl(p: &Pages, dirt: [f32; 3], unlit: bool) -> String {
    let f = |v: f32| format!("{v:?}");
    let mut s = String::from(VIEW_WGSL);
    s.push_str(
        "@group(1) @binding(0) var tiled: sampler;\n\
         @group(1) @binding(1) var clamped: sampler;\n\
         @group(1) @binding(2) var shadow: texture_2d<f32>;\n\
         @group(1) @binding(3) var pages: texture_2d_array<f32>;\n\
         @group(1) @binding(4) var page_of: texture_2d<f32>;\n\
         @group(1) @binding(5) var detail: texture_2d<f32>;\n",
    );
    s.push_str(GROUND_VS_WGSL);
    s.push_str(&format!(
        "@fragment fn fs(i: Out) -> @location(0) vec4f {{
  let samples = i.world.xz / {spacing};
  let leaf = vec2i(floor(samples / 16.0));
  let leaves = vec2i({across}, {along});
  let on = all(leaf >= vec2i(0)) && all(leaf < leaves);
  let entry = i32(round(textureLoad(page_of, clamp(leaf, vec2i(0), leaves - vec2i(1)), 0).r * 255.0));
  let page = select(0, entry - 1, on && entry > 0);
  let local = (vec2f(leaf & vec2i(3)) * 16.0 + samples - vec2f(leaf) * 16.0) / 64.0;
  let along_page = samples * ({inner} / 64.0);
  let t = textureSampleGrad(pages, tiled, {border} + {inner} * local, page, dpdx(along_page), dpdy(along_page)).rgb * 255.0;
  // B124: the detail starts again at every leaf's edge ([`Pages::detail_at`]); its mip level comes
  // from the world position, which does not jump there.
  let along_detail = i.world.xz / {repeat};
  let in_leaf = (samples - vec2f(leaf) * 16.0) * {spacing} / {repeat};
  let d = textureSampleGrad(detail, tiled, in_leaf, dpdx(along_detail), dpdy(along_detail));
  let painted = t + (d.rgb * 255.0 - t) * (d.a * 255.0 * 0.5 / 128.0);
  let texel = select(vec3f(255.0), painted, on && entry > 0);
  let paged = on && entry > 0;
  let lit = select(select(i.sunlit * vec3f({r}, {g}, {b}) / 255.0, i.sunlit, paged), vec3f(1.0), {unlit} && paged);
  let out = clamp(texel * lit * (1.0 - i.fog) + view.fog_color.rgb * i.fog, vec3f(0.0), vec3f(255.0));
  return vec4f(out / 255.0, 1.0);
}}
",
        spacing = f(p.spacing),
        across = p.across.max(1),
        along = p.along.max(1),
        border = f(1.0 / 32.0),
        inner = f(15.0 / 16.0),
        repeat = f(p.detail_repeat),
        r = f(dirt[0]),
        g = f(dirt[1]),
        b = f(dirt[2]),
        unlit = unlit,
    ));
    s
}

/// The binding of a world's splat layers (MD35): the one after its last page array.
pub(super) fn splat_binding(w: &WorldPaint, packed: &[Option<Packed>]) -> u32 {
    5 + w.array_sizes(packed).len().max(1) as u32
}

/// A disc map's splat passes for a world's shader (MD35): [`ground_wgsl`]'s, read at `q`, the map's
/// own feet, from `splat_layers` from layer `first` on, with the mip gradients `gx` and `gy` turned
/// and scaled as the coordinates are, since a map's block runs in non-uniform control flow.
pub(super) fn splat_passes_wgsl(paint: &Splat, first: u32) -> String {
    let f = |v: f32| format!("{v:?}");
    let mut s = String::new();
    for (j, pass) in paint.passes.iter().enumerate() {
        // B147: the curve table's turn, as the software path and the original take it (B123).
        let (sin, cos) = pass.turn;
        let uv = |p: &str| {
            format!(
                "vec2f(({p}.x * {c} + {p}.y * {sn}) * {su}, ({p}.y * {c} - {p}.x * {sn}) * {sv})",
                c = f(cos),
                sn = f(sin),
                su = f(pass.scale[0]),
                sv = f(pass.scale[1]),
            )
        };
        // V97: no sharper than the level the original's paint camera reads it at; V101: and the
        // paint target's texel on top, both added to the screen's footprint.
        let soft = match &pass.mip {
            Some(m) => format!(
                "floor_grads({}, {}, mip_width({size}, clamp(paint_level + {bias}, 0.0, {levels}), paint_texel_ft, {scale}))",
                uv("gx"),
                uv("gy"),
                size = f(paint.textures[pass.texture].width.max(paint.textures[pass.texture].height).max(1) as f32),
                bias = f(m.bias),
                levels = f(m.levels as f32),
                scale = f(pass.scale[0].abs().max(pass.scale[1].abs())),
            ),
            None => format!("mat2x2f({}, {})", uv("gx"), uv("gy")),
        };
        s.push_str(&format!("  let soft{j} = {soft};\n"));
        // B114: the layers hold the GS's own alpha (`splat::gs_texture`), and each read gives up what
        // the GS's filter drops on average (`Splat::filter_loss`).
        let loss = paint.filter_loss(j);
        s.push_str(&format!(
            "  s = max(textureSampleGrad(splat_layers, tiled, {}, {}, soft{j}[0], soft{j}[1]) * 255.0 - vec4f({}, {}, {}, {}), vec4f(0.0));\n",
            uv("q"),
            first + pass.texture as u32,
            f(loss[0]),
            f(loss[1]),
            f(loss[2]),
            f(loss[3])
        ));
        s.push_str(&format!(
            // B113: the GS drops the fraction after each modulate and blend (`splat::gs_round`).
            "  src = floor(vec4f(s.rgb * vec3f({}, {}, {}) / 128.0, min(s.a * {} / 128.0, 255.0)));\n",
            f(pass.rgba[0]),
            f(pass.rgba[1]),
            f(pass.rgba[2]),
            f(pass.rgba[3])
        ));
        match pass.blend {
            None => s.push_str("  frame = src;\n"),
            Some([a, b, c, d]) => {
                let pick = |w: u8| match w {
                    0 => "src.rgb",
                    1 => "frame.rgb",
                    _ => "vec3f(0.0)",
                };
                let alpha = match c {
                    0 => "src.a".to_string(),
                    1 => "frame.a".to_string(),
                    _ => f(pass.fixed),
                };
                s.push_str(&format!(
                    "  frame = vec4f(floor(clamp(({} - {}) * {alpha} / 128.0 + {}, vec3f(0.0), vec3f(255.0))), src.a);\n",
                    pick(a),
                    pick(b),
                    pick(d)
                ));
            }
        }
    }
    s
}

/// The ground's shader for a world (MD9, [`WorldPaint`]): each map's pages over the cells it owns,
/// as [`ground_pages_wgsl`] draws one map's, and on a join every near map's read mirrored back
/// inside it and blended by [`crate::terrain::Regions::weights`]. Each map's numbers are written
/// into the shader, one block of code a map.
pub(super) fn ground_world_wgsl(w: &WorldPaint, packed: &[Option<Packed>]) -> String {
    ground_world_meshed_wgsl(w, packed, false)
}

/// [`ground_world_wgsl`], and with `meshed` each disc map's roads and ruts (V115, [`world_meshes`])
/// laid over its splat's passes per pixel, before what its baked pages do to them, as alone (V67).
pub(super) fn ground_world_meshed_wgsl(w: &WorldPaint, packed: &[Option<Packed>], meshed: bool) -> String {
    let f = |v: f32| format!("{v:?}");
    let mut s = String::from(VIEW_WGSL);
    s.push_str(
        "@group(1) @binding(0) var tiled: sampler;\n\
         @group(1) @binding(1) var clamped: sampler;\n\
         @group(1) @binding(2) var shadow: texture_2d<f32>;\n\
         @group(1) @binding(3) var pages: texture_2d_array<f32>;\n\
         @group(1) @binding(4) var page_of: texture_2d<f32>;\n\
         @group(1) @binding(5) var detail: texture_2d_array<f32>;\n",
    );
    // A page array a page size past the first (MD31), each map reading its own.
    for k in 1..w.array_sizes(packed).len() {
        s.push_str(&format!("@group(1) @binding({}) var pages{k}: texture_2d_array<f32>;\n", 5 + k));
    }
    let (_, splat_first) = world_splat_layers(w, packed);
    if splat_first.iter().any(Option::is_some) {
        s.push_str(&format!("@group(1) @binding({}) var splat_layers: texture_2d_array<f32>;\n", splat_binding(w, packed)));
    }
    // Every map's far pages (P283), read where a map's own are not held.
    let far_cols = far_atlas_cols(w);
    s.push_str(&format!(
        "@group(1) @binding({}) var far_pages: texture_2d<f32>;
fn far_paint(cell: i32, local: vec2f) -> vec3f {{
  let at = vec2f(f32(cell % {far_cols}), f32(cell / {far_cols})) * {page};
  let p = clamp(({border} + {inner} * local) * {page}, vec2f(0.5), vec2f({page} - 0.5));
  return textureSampleLevel(far_pages, clamped, (at + p) / {side}, 0.0).rgb * 255.0;
}}
",
        far_binding(w, packed),
        page = f(crate::terrain::FAR_PAGE as f32),
        side = f((far_cols as usize * crate::terrain::FAR_PAGE) as f32),
        border = f(1.0 / 32.0),
        inner = f(15.0 / 16.0),
    ));
    if meshed {
        s.push_str(ground_mesh::WGSL_BINDINGS);
    }
    s.push_str(GROUND_VS_WGSL);
    if meshed {
        s.push_str(&ground_mesh::over_wgsl());
    }
    s.push_str(&crate::splat::paint_depth_wgsl());
    s.push_str("// log2 of the pixel's depth from the original's paint camera, for the splat passes' mips (V97).\nvar<private> paint_level: f32;\n// One paint-target texel's width on the ground there, in feet (V101).\nvar<private> paint_texel_ft: f32;\n");
    s.push_str(&format!("// How much of a disc map's splat the pixel shows over its baked page (F97): 1 inside the view's sharp reach (`view.eye.w`), 0 past it.\nvar<private> sharp_mix: f32;\n{}", sharp_mix_wgsl()));
    s.push_str("// The pixel's height, for a disc map's near detail leaves (F115).\nvar<private> ground_y: f32;\n");
    s.push_str("// The sun on the pixel's normal, which the world's ground multiplies its paint by last: a disc map's near detail works on the paint under it, as alone (B140).\nvar<private> ground_sun: vec3f;\n");
    s.push_str(&format!(
        "fn inside(p: vec2f, r: vec4f) -> bool {{ return all(p >= r.xy) && all(p < r.zw); }}
fn near1(v: f32, lo: f32, hi: f32, period: f32) -> f32 {{
  if period <= 0.0 {{ return v; }}
  var best = v;
  var d = max(max(lo - v, v - hi), 0.0);
  for (var k = -1.0; k <= 1.0; k += 2.0) {{
    let moved = v + k * period;
    let e = max(max(lo - moved, moved - hi), 0.0);
    if e < d {{ best = moved; d = e; }}
  }}
  return best;
}}
fn near(p: vec2f, r: vec4f) -> vec2f {{ return vec2f(near1(p.x, r.x, r.z, {period_x}), near1(p.y, r.y, r.w, {period_z})); }}
fn reach(xz: vec2f, r: vec4f) -> f32 {{
  let p = near(xz, r);
  let d = max(length(max(max(r.xy - p, p - r.zw), vec2f(0.0))), 0.001);
  let w = max(1.0 / d - 1.0 / {reach}, 0.0);
  let f = {reach} / max(d, {reach});
  let f2 = f * f;
  let f4 = f2 * f2;
  return w * w + {far} * f4 * f4;
}}
fn mirror1(v: f32, lo: f32, hi: f32) -> f32 {{
  let span = max(hi - 0.001, lo) - lo;
  if span <= 0.0 {{ return lo; }}
  let t = (v - lo) - floor((v - lo) / (2.0 * span)) * (2.0 * span);
  return lo + select(t, 2.0 * span - t, t > span);
}}
fn mirror(xz: vec2f, r: vec4f) -> vec2f {{ let p = near(xz, r); return vec2f(mirror1(p.x, r.x, r.z), mirror1(p.y, r.y, r.w)); }}
",
        reach = f(crate::terrain::BLEND_REACH),
        far = f(crate::terrain::FAR_WEIGHT),
        period_x = f(w.regions.period[0]),
        period_z = f(w.regions.period[1]),
    ));
    let dirt = format!("vec3f({}, {}, {})", f(w.dirt[0]), f(w.dirt[1]), f(w.dirt[2]));
    let rect = |i: usize| {
        let r = w.regions.owned[i];
        format!("vec4f({}, {}, {}, {})", f(r[0]), f(r[1]), f(r[2]), f(r[3]))
    };
    // One map's colour at a world point read in its rectangle.
    for (i, t) in w.tiles.iter().enumerate() {
        let body = match (&t.pages, packed.get(i).copied().flatten()) {
            (Some(p), Some(at)) => {
                let detail = match (at.detail, &p.detail) {
                    (Some(layer), Some(_)) => format!(
                        "let d = textureSampleGrad(detail, tiled, (samples - vec2f(leaf) * 16.0) * {spacing} / {repeat}, {layer}, gx / {repeat}, gy / {repeat});
  let painted = t + (d.rgb * 255.0 - t) * (d.a * 255.0 * 0.5 / 128.0);",
                        repeat = f(p.detail_repeat),
                        spacing = f(p.spacing),
                    ),
                    _ => "let painted = t;".to_string(),
                };
                // A disc map's splat per pixel (MD35), times what its baked page does to the passes,
                // within the view's sharp reach (F97); past it the baked page (with its detail map,
                // as a map without the splat), and the two blended over the reach's last stretch.
                // Each side read only where it shows.
                let detail = match (t.sharp(), splat_first.get(i).copied().flatten()) {
                    (Some(sharp), Some(first)) => format!(
                        "var mixed = t;
  if sharp_mix < 1.0 {{
  {detail}
  mixed = painted;
  }}
  if sharp_mix > 0.0 {{
  let modulate = exp2((textureSampleGrad({array}, tiled, {border} + {inner} * local, page + {n}, gx * k, gy * k).rgb * 255.0 - {one}) / {steps});
  var frame = vec4f(0.0);
  var src = vec4f(0.0);
  var s = vec4f(0.0);
{passes}{meshes}  let sharp = floor(clamp(frame.rgb, vec3f(0.0), vec3f(255.0)));
  mixed = mix(mixed, sharp * modulate, sharp_mix);
  }}
{near}  let painted = mixed;",
                        detail = detail,
                        near = world_near_detail_wgsl(sharp.splat.near.as_ref(), first + sharp.splat.textures.len() as u32),
                        meshes = match meshed && sharp.splat.meshes.is_some() {
                            true => format!("  frame = mesh_over(q + vec2f({}, {}), gx, gy, frame);\n", f(t.at[0]), f(t.at[1])),
                            false => String::new(),
                        },
                        one = f(f32::from(crate::terrain::MODULATE_ONE)),
                        steps = f(crate::terrain::MODULATE_STEPS),
                        array = if at.array == 0 { "pages".to_string() } else { format!("pages{}", at.array) },
                        border = f(1.0 / 32.0),
                        inner = f(15.0 / 16.0),
                        n = p.pages.len(),
                        passes = splat_passes_wgsl(&sharp.splat, first),
                    ),
                    _ => detail,
                };
                format!(
                    "let q = mirror(xz, {rect}) - vec2f({ax}, {az});
  let samples = q / {spacing};
  let leaf = vec2i(floor(samples / 16.0));
  let leaves = vec2i({across}, {along});
  let on = all(leaf >= vec2i(0)) && all(leaf < leaves);
  let e = textureLoad(page_of, clamp(leaf, vec2i(0), leaves - vec2i(1)) + vec2i(0, {row}), 0);
  let entry = i32(round(e.r * 255.0)) + 256 * i32(round(e.g * 255.0));
  let page = select(0, entry - 1, on && entry > 0);
  let local = (vec2f(leaf & vec2i(3)) * 16.0 + samples - vec2f(leaf) * 16.0) / 64.0;
  let far = i32(round(e.b * 255.0)) + 256 * i32(round(e.a * 255.0));
  if on && entry == 0 && far > 0 {{ return far_paint(far - 1, local); }}
  let k = {inner} / (64.0 * {spacing});
  let t = textureSampleGrad({array}, tiled, {border} + {inner} * local, page, gx * k, gy * k).rgb * 255.0;
  {detail}
  return select({dirt}, painted, on && entry > 0);",
                    array = if at.array == 0 { "pages".to_string() } else { format!("pages{}", at.array) },
                    rect = rect(i),
                    ax = f(t.at[0]),
                    az = f(t.at[1]),
                    spacing = f(p.spacing),
                    across = p.across.max(1),
                    along = p.along.max(1),
                    row = at.row,
                    border = f(1.0 / 32.0),
                    inner = f(15.0 / 16.0),
                )
            }
            _ => format!("return {dirt};"),
        };
        s.push_str(&format!("fn tile{i}(xz: vec2f, gx: vec2f, gy: vec2f) -> vec3f {{\n  {body}\n}}\n"));
    }
    let n = w.tiles.len();
    s.push_str("@fragment fn fs(i: Out) -> @location(0) vec4f {\n  let xz = i.world.xz;\n  let gx = dpdx(xz);\n  let gy = dpdy(xz);\n  paint_level = log2(max(paint_depth(i.world), 1.0));\n  paint_texel_ft = paint_texel(max(paint_depth(i.world), 1.0));\n  sharp_mix = sharp_mix_at(distance(i.world, view.eye.xyz));\n  ground_y = i.world.y;\n  ground_sun = i.sunlit;\n  var owner = -1;\n");
    for i in (0..n).rev() {
        s.push_str(&format!("  if inside(xz, {}) {{ owner = {i}; }}\n", rect(i)));
    }
    s.push_str(&format!("  var texel = {dirt};\n  if owner >= 0 {{\n"));
    for i in 0..n {
        s.push_str(&format!("    if owner == {i} {{ texel = tile{i}(xz, gx, gy); }}\n"));
    }
    s.push_str("  } else {\n    var total = 0.0;\n");
    for i in 0..n {
        s.push_str(&format!("    let w{i} = reach(xz, {});\n    total += w{i};\n", rect(i)));
    }
    s.push_str("    var c = vec3f(0.0);\n");
    for i in 0..n {
        s.push_str(&format!("    if w{i} / total > {} {{ c += tile{i}(xz, gx, gy) * (w{i} / total); }}\n", f(1.0 / 512.0)));
    }
    s.push_str(
        "    texel = c;\n  }\n  let out = clamp(texel * i.sunlit * (1.0 - i.fog) + view.fog_color.rgb * i.fog, vec3f(0.0), vec3f(255.0));\n  return vec4f(out / 255.0, 1.0);\n}\n",
    );
    s
}

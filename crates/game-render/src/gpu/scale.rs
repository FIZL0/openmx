//! The render scale (V30): the views drawn into a texture a fraction of the frame's size and
//! stretched over it, filtered, before the overlay is laid on at full size. At 4K the 3D is most of
//! a frame's GPU time and the fill rate is what it buys back; the HUD and menus stay sharp.
//!
//! [`AutoScale`] picks the fraction from the frames' measured time, so a machine that holds its
//! refresh at full size keeps it, and one that does not trades pixels for frames.

use super::{DEPTH, depth_state, sampler_entry, texture_entry, uniform_entry};
use bytemuck::{Pod, Zeroable};
use std::time::Duration;

/// The smallest fraction a fixed scale goes to: the settings' 40%, the last rung of the Auto
/// preset's ladder on a weak phone, which gives up pixels rather than its shadows and fog
/// (`openmx`'s `video::cheaper`). Not a sixteenth: [`quantise`] clamps up to it.
pub const MIN_SCALE: f32 = 0.4;
/// The smallest [`AutoScale`] picks on its own: below half the picture is mush, so only a scale the
/// player (or the Auto preset's ladder) fixes goes lower.
pub const AUTO_MIN: f32 = 0.5;
/// The fractions are kept to sixteenths, so a scale that hovers does not remake its texture each
/// time it moves.
const STEP: f32 = 1.0 / 16.0;

/// The scale `x` would be, kept to [`MIN_SCALE`]..=1 in sixteenths (`None`/NaN read as 1).
pub fn quantise(x: f32) -> f32 {
    if !x.is_finite() {
        return 1.0;
    }
    ((x / STEP).round() * STEP).clamp(MIN_SCALE, 1.0)
}

/// The size of the texture a `size` frame's views are drawn into at `scale`.
pub fn scaled(size: (u32, u32), scale: f32) -> (u32, u32) {
    let s = |n: u32| ((n as f32 * scale).round() as u32).clamp(1, n.max(1));
    (s(size.0), s(size.1))
}

/// The render scale picked from the frames' time: down when the GPU's part of a frame overruns its
/// budget, up again when it has room to spare. The GPU's cost goes with the pixels, the square of the
/// scale, so one step down is sized to land under the budget, and a step up is taken, a sixteenth at
/// a time, only when the next sixteenth's pixels would still fit with room, so it does not bounce.
///
/// Judged on the GPU's own time where the adapter has timestamps ([`AutoScale::gpu`], V122). Without
/// them ([`AutoScale::frame`]) the draw's wall time stands in, which takes in the wait for the
/// surface: a frame whose CPU part ran past the budget says nothing about the GPU and is left out,
/// with the one after it, which takes up the queue's backlog. Under VSync that wait is mostly the
/// display's, so there it seldom finds the room to climb.
#[derive(Clone, Debug)]
pub struct AutoScale {
    pub scale: f32,
    /// The most it climbs back to: whole, or the Auto preset's scale (P399), which it steps down
    /// from while the GPU is over budget.
    top: f32,
    budget: Duration,
    sum: Duration,
    frames: u32,
    /// The last untimed frame's CPU part overran: the next is left out too.
    late: bool,
    /// The most it starts at, whenever it starts over ([`AutoScale::start_low`]).
    start: f32,
}

/// How many frames make one judgement.
const WINDOW: u32 = 30;
/// How full of the budget the next sixteenth up has to leave the GPU to be taken.
const CLIMB: f32 = 0.85;

impl AutoScale {
    /// A scale that aims to keep the GPU's part of a frame under `budget` (a refresh, say).
    pub fn new(budget: Duration) -> AutoScale {
        AutoScale { scale: 1.0, top: 1.0, budget, sum: Duration::ZERO, frames: 0, late: false, start: 1.0 }
    }

    /// Start at the smallest scale it picks, now and each time it starts over (B171): for an adapter
    /// that is the processor, whose first window at full size would take half a minute.
    pub fn start_low(&mut self) {
        self.start = AUTO_MIN;
        self.scale = self.scale.min(AUTO_MIN);
    }

    /// The scale it climbs back to, at most (P399): whole when the scale is Auto, the preset's when
    /// the Auto preset fixed one. A new top starts it over there.
    pub fn under(&mut self, top: f32) {
        let top = quantise(top);
        if top != self.top {
            // Running already: no higher than where it is, so a lower top on a hot GPU is no jump up.
            let scale = if self.top.is_nan() { top.min(self.start) } else { self.scale.min(top) };
            (self.top, self.scale, self.sum, self.frames, self.late) = (top, scale, Duration::ZERO, 0, false);
        }
    }

    /// The ladder is not running (a scale picked by hand): the next [`AutoScale::under`] starts it
    /// over from its top, not from where it stopped.
    pub fn stop(&mut self) {
        self.top = f32::NAN;
    }

    /// One frame's GPU time, timed on the GPU, and the scale it was drawn at (a frame or few back,
    /// so maybe not this one's); the scale to draw the next at.
    pub fn gpu(&mut self, spent: Duration, drawn_at: f32) -> f32 {
        // Read as this scale's pixels would have cost.
        let k = self.scale / drawn_at.max(MIN_SCALE);
        self.judge(spent.mul_f32(k * k))
    }

    /// One frame without GPU timestamps: its CPU part (the frame less the waits for the surface) and
    /// the draw's wall time (the draw and the wait for the surface); the scale to draw the next at.
    pub fn frame(&mut self, cpu: Duration, spent: Duration) -> f32 {
        let late = std::mem::replace(&mut self.late, cpu > self.budget);
        if late || self.late {
            return self.scale;
        }
        self.judge(spent)
    }

    fn judge(&mut self, spent: Duration) -> f32 {
        self.sum += spent;
        self.frames += 1;
        if self.frames < WINDOW {
            return self.scale;
        }
        let mean = self.sum.as_secs_f32() / self.frames as f32;
        let budget = self.budget.as_secs_f32();
        (self.sum, self.frames) = (Duration::ZERO, 0);
        if mean > budget {
            // To the scale whose pixels fit the budget, a little under.
            let to = self.scale * (budget / mean).sqrt() * 0.95;
            // Not under half, nor under a top already below it.
            self.scale = quantise(to.min(self.scale - STEP)).max(AUTO_MIN.min(self.top));
        } else if self.scale < self.top {
            let up = quantise(self.scale + STEP).min(self.top);
            if mean * (up / self.scale).powi(2) < budget * CLIMB {
                self.scale = up;
            }
        }
        self.scale
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Stretch {
    /// The frame's top left and size, in the target's pixels.
    origin: [f32; 2],
    size: [f32; 2],
    /// How far up and left, in the low texture's 0-1 coordinates, the second read of the display
    /// blend lies ([`Upscale::draw`]); 0 for none.
    blend: [f32; 2],
    /// The 16-bit frame (F114): PS2 pixels per target pixel across and down, whose 4x4 cells pick
    /// the dither entry ([`Upscale::draw`]); 0 for the port's own 8 bits.
    ps2: [f32; 2],
    /// The frame's own top left, in the target's pixels, where the PS2 pixels start (the picture
    /// can run past the frame into its bleed).
    ps2_origin: [f32; 2],
    _pad: [f32; 2],
}

/// The low texture and how to stretch it over the frame.
pub(super) struct Upscale {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    stretch: wgpu::Buffer,
    low: Option<Low>,
}

struct Low {
    size: (u32, u32),
    view: wgpu::TextureView,
    depth: wgpu::TextureView,
    bind: wgpu::BindGroup,
}

impl Upscale {
    pub(super) fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Upscale {
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("upscale"),
            entries: &[
                texture_entry(0, true, wgpu::TextureViewDimension::D2),
                sampler_entry(1),
                uniform_entry(2, wgpu::ShaderStages::FRAGMENT),
            ],
        });
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("upscale"),
            source: wgpu::ShaderSource::Wgsl(UPSCALE_WGSL.into()),
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("upscale"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("upscale"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: Some(depth_state(false, wgpu::CompareFunction::Always)),
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(format.into())],
            }),
            multiview_mask: None,
            cache: None,
        });
        let stretch = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("upscale"),
            size: std::mem::size_of::<Stretch>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Upscale { pipeline, layout, stretch, low: None }
    }

    /// The low texture of `size` and its depth, made when the size changes.
    pub(super) fn low(
        &mut self,
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        sampler: &wgpu::Sampler,
        size: (u32, u32),
    ) -> (wgpu::TextureView, wgpu::TextureView) {
        if self.low.as_ref().is_none_or(|l| l.size != size) {
            let texture = |label, format, usage| {
                device
                    .create_texture(&wgpu::TextureDescriptor {
                        label: Some(label),
                        size: wgpu::Extent3d { width: size.0, height: size.1, depth_or_array_layers: 1 },
                        mip_level_count: 1,
                        sample_count: 1,
                        dimension: wgpu::TextureDimension::D2,
                        format,
                        usage,
                        view_formats: &[],
                    })
                    .create_view(&Default::default())
            };
            let view = texture(
                "low",
                format,
                wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            );
            let depth = texture("low depth", DEPTH, wgpu::TextureUsages::RENDER_ATTACHMENT);
            let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("upscale"),
                layout: &self.layout,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&view) },
                    wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(sampler) },
                    wgpu::BindGroupEntry { binding: 2, resource: self.stretch.as_entire_binding() },
                ],
            });
            self.low = Some(Low { size, view, depth, bind });
        }
        let low = self.low.as_ref().expect("made above");
        (low.view.clone(), low.depth.clone())
    }

    /// Stretch the low texture over `frame` (x, y, width, height in the target's pixels).
    ///
    /// With `blend` (B93b), each pixel is half itself and half the picture that many of the
    /// target's pixels up and left, read filtered: the original's display, whose two read circuits
    /// both show the frame, the second one PS2 pixel down and right of the first.
    ///
    /// With `ps2` (F114, [`frame16_ps2`]), the copy is the original's 16-bit frame: each draw,
    /// the plain copy and then the blend over it, adds the GS's 4x4 ordered dither (the game's DIMX) of
    /// the PS2 pixel under it and cuts each channel to 5 bits, as the game's copy to the shown frame
    /// does (DTHE 1, PSMCT16S).
    pub(super) fn draw(
        &self,
        queue: &wgpu::Queue,
        pass: &mut wgpu::RenderPass,
        frame: [u32; 4],
        blend: Option<[f32; 2]>,
        ps2: Option<Frame16>,
    ) {
        let Some(low) = &self.low else { return };
        let size = [frame[2].max(1) as f32, frame[3].max(1) as f32];
        let ps2 = ps2.unwrap_or(Frame16 { per_pixel: [0.0; 2], origin: [0.0; 2] });
        let stretch = Stretch {
            origin: [frame[0] as f32, frame[1] as f32],
            size,
            blend: blend.map_or([0.0; 2], |[x, y]| [x / size[0], y / size[1]]),
            ps2: ps2.per_pixel,
            ps2_origin: ps2.origin,
            _pad: [0.0; 2],
        };
        queue.write_buffer(&self.stretch, 0, bytemuck::bytes_of(&stretch));
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &low.bind, &[]);
        pass.draw(0..3, 0..1);
    }
}

/// How far up and left, in the target's pixels, the display blend (B93b) reads its second picture
/// for a frame `fw` x `fh` drawn at render `scale`: one PS2 pixel (the frame over 640 x 448), as
/// the original's display, but never more than one rendered pixel (B137). Over the original's size
/// a whole PS2 pixel is a few rendered ones (2.5 x 1.6 at 1600 x 720), which doubled the picture
/// and left it soft; at the original's size and under it, the offset is the original's.
pub(super) fn display_blend_offset((fw, fh): (u32, u32), scale: f32) -> [f32; 2] {
    let rendered = 1.0 / scale.max(1e-3);
    [(fw as f32 / 640.0).min(rendered), (fh as f32 / 448.0).min(rendered)]
}

/// The GS's dither table the game copies its shown frame with (F114): DIMX 0x6071243571603524, read
/// from R87's GS dump of free09 (K89), the PS2's standard 4x4 table. Rows by the PS2 pixel's y mod
/// 4, columns by its x mod 4, in 8-bit levels. The shader's `dither` reads it from DIMX's two
/// words; this copy and [`to16`] are what the tests hold the shader to.
#[cfg(test)]
pub(super) const DITHER: [[i32; 4]; 4] = [[-4, 2, -3, 3], [0, -2, 1, -1], [-3, 3, -4, 2], [1, -1, 0, -2]];

/// The game's DIMX register, whose 3-bit signed entries [`DITHER`] spells out.
#[cfg(test)]
const DIMX: u64 = 0x6071_2435_7160_3524;

/// One channel of the original's 16-bit frame (F114): the 8-bit `level` with the dither entry `d`
/// added, clamped (COLCLAMP), cut to 5 bits and read back as 8 (the low three bits zero).
#[cfg(test)]
pub(super) fn to16(level: u8, d: i32) -> u8 {
    ((level as i32 + d).clamp(0, 255) & !7) as u8
}

/// Where the 16-bit frame's PS2 pixels lie on the target (F114), for [`Upscale::draw`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Frame16 {
    /// PS2 pixels per target pixel, across and down.
    per_pixel: [f32; 2],
    /// The first PS2 pixel's top left, in the target's pixels.
    origin: [f32; 2],
}

/// The 16-bit frame's [`Upscale::draw`] `ps2` for the target's `frame` (x, y, width, height): the
/// original's 640 x 448 frame stretched over it, from its top left.
pub(super) fn frame16_ps2([x, y, fw, fh]: [u32; 4]) -> Frame16 {
    Frame16 { per_pixel: [640.0 / fw.max(1) as f32, 448.0 / fh.max(1) as f32], origin: [x as f32, y as f32] }
}

/// A triangle over the target that reads the low texture, filtered, across the frame's rectangle.
/// With `ps2` set, the 16-bit frame (F114): its `to16` is the tests' `to16`, and its dither words
/// spell the tests' `DITHER` (DIMX's low word for rows 0 and 1, its high word for rows 2 and 3).
pub(super) const UPSCALE_WGSL: &str = r#"
struct Stretch {
  origin: vec2f,
  size: vec2f,
  blend: vec2f,
  ps2: vec2f,
  ps2_origin: vec2f,
  pad: vec2f,
}
@group(0) @binding(0) var low: texture_2d<f32>;
@group(0) @binding(1) var samp: sampler;
@group(0) @binding(2) var<uniform> stretch: Stretch;

@vertex fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
  return vec4f(f32((i & 1u) << 2u) - 1.0, f32((i & 2u) << 1u) - 1.0, 0.5, 1.0);
}

// The dither entry of PS2 pixel `p`, in 8-bit levels.
fn dither(p: vec2u) -> f32 {
  let x = p.x & 3u;
  let y = p.y & 3u;
  let word = select(0x71603524u, 0x60712435u, y >= 2u);
  let v = i32((word >> (16u * (y & 1u) + 4u * x)) & 7u);
  return f32(select(v, v - 8, v >= 4));
}

// 8-bit levels to the 16-bit frame's: dithered, clamped, cut to 5 bits.
fn to16(levels: vec3f, d: f32) -> vec3f {
  return floor(clamp(levels + d, vec3f(0.0), vec3f(255.0)) / 8.0) * 8.0;
}

@fragment fn fs(@builtin(position) pos: vec4f) -> @location(0) vec4f {
  let uv = (pos.xy - stretch.origin) / stretch.size;
  var c = textureSampleLevel(low, samp, uv, 0.0).rgb;
  let blend = any(stretch.blend != vec2f(0.0));
  if (any(stretch.ps2 != vec2f(0.0))) {
    // The original's two draws to its 16-bit frame, each dithered: the plain copy, then the
    // display blend over it, the GS's (Cs + Cd) / 2 rounded down.
    // From the frame's own top left; in the bleed past it, the cells go on (two's complement & 3).
    let d = dither(bitcast<vec2u>(vec2i(floor((pos.xy - stretch.ps2_origin) * stretch.ps2))));
    var l = to16(floor(c * 255.0 + 0.5), d);
    if (blend) {
      let s = floor(textureSampleLevel(low, samp, uv - stretch.blend, 0.0).rgb * 255.0 + 0.5);
      l = to16(floor((l + s) * 0.5), d);
    }
    return vec4f(l / 255.0, 1.0);
  }
  if (blend) {
    c = 0.5 * c + 0.5 * textureSampleLevel(low, samp, uv - stretch.blend, 0.0).rgb;
  }
  return vec4f(c, 1.0);
}
"#;

#[cfg(test)]
mod tests {
    use super::*;

    /// B137: the display blend's second picture is one PS2 pixel away at the original's size and
    /// under it, but no more than one rendered pixel over it, where a PS2 pixel is several.
    #[test]
    fn the_display_blend_reads_no_further_than_a_rendered_pixel() {
        assert_eq!(display_blend_offset((640, 448), 1.0), [1.0, 1.0], "the original's size");
        assert_eq!(display_blend_offset((320, 224), 1.0), [0.5, 0.5], "under it, the original's");
        assert_eq!(display_blend_offset((1600, 720), 1.0), [1.0, 1.0], "the user's 1600x720 was 2.5 x 1.6");
        assert_eq!(display_blend_offset((3840, 2160), 1.0), [1.0, 1.0]);
        // At half scale a rendered pixel is two of the target's.
        assert_eq!(display_blend_offset((1600, 720), 0.5), [2.0, 720.0 / 448.0]);
    }

    /// F114: the dither table is the game's DIMX, and a level in the 16-bit frame is dithered,
    /// clamped and cut to a multiple of 8.
    #[test]
    fn the_16_bit_frame_dithers_with_the_games_table_and_keeps_5_bits() {
        for (y, row) in DITHER.iter().enumerate() {
            for (x, &d) in row.iter().enumerate() {
                let v = (DIMX >> (16 * y + 4 * x) & 7) as i32;
                assert_eq!(d, if v & 4 != 0 { v - 8 } else { v }, "entry {x},{y}");
            }
        }
        // The shader's two words are DIMX's halves.
        assert!(UPSCALE_WGSL.contains("0x71603524u") && UPSCALE_WGSL.contains("0x60712435u"));
        assert_eq!((DIMX as u32, (DIMX >> 32) as u32), (0x7160_3524, 0x6071_2435));
        assert_eq!(to16(100, 0), 96);
        assert_eq!(to16(100, 3), 96);
        assert_eq!(to16(100, -4), 96);
        assert_eq!(to16(101, 3), 104);
        assert_eq!(to16(2, -4), 0, "clamped at black");
        assert_eq!(to16(255, 3), 248, "clamped at white, then cut");
        // The cut drops 3.5 levels on average and the table's entries average -0.5: about 4 in all.
        let loss: f64 = (0..=255u32)
            .flat_map(|l| DITHER.iter().flatten().map(move |&d| l as i32 - to16(l as u8, d) as i32))
            .map(f64::from)
            .sum::<f64>()
            / (256.0 * 16.0);
        assert!((3.5..4.5).contains(&loss), "mean loss {loss}");
        assert_eq!(frame16_ps2([0, 0, 640, 448]), Frame16 { per_pixel: [1.0, 1.0], origin: [0.0, 0.0] });
        assert_eq!(frame16_ps2([8, 4, 1280, 896]), Frame16 { per_pixel: [0.5, 0.5], origin: [8.0, 4.0] });
    }

    #[test]
    fn the_scale_keeps_to_sixteenths_between_half_and_whole() {
        assert_eq!(quantise(1.3), 1.0);
        assert_eq!(quantise(0.1), MIN_SCALE);
        // The settings' 40% is kept whole, not rounded to 6/16 under the floor.
        assert_eq!(quantise(0.4), 0.4);
        assert_eq!(quantise(0.74), 0.75);
        assert_eq!(quantise(f32::NAN), 1.0);
        assert_eq!(scaled((3840, 2160), 0.5), (1920, 1080));
        assert_eq!(scaled((3, 1), 0.5), (2, 1));
    }

    /// B171: on an adapter that is the processor, the scale is at its floor from the first frame, also
    /// once the ride has given it its top.
    #[test]
    fn the_auto_scale_starts_low_where_the_processor_draws() {
        let mut auto = AutoScale::new(Duration::from_micros(6_944));
        auto.start_low();
        assert_eq!(auto.scale, AUTO_MIN);
        auto.stop();
        auto.under(1.0);
        assert_eq!(auto.scale, AUTO_MIN);
    }

    #[test]
    fn the_auto_scale_drops_to_fit_the_budget_and_climbs_back() {
        let budget = Duration::from_micros(6_944);
        let mut auto = AutoScale::new(budget);
        // A GPU four times over the budget at full size: one judgement takes it to about half.
        for _ in 0..WINDOW {
            auto.gpu(budget * 4, 1.0);
        }
        assert_eq!(auto.scale, AUTO_MIN);
        // Just over: one step down at least, and never below the floor.
        let mut auto = AutoScale::new(budget);
        for _ in 0..WINDOW {
            auto.gpu(budget.mul_f32(1.1), 1.0);
        }
        assert!(auto.scale < 1.0 && auto.scale >= 0.875, "{}", auto.scale);
        // Plenty of room: back up a sixteenth a judgement until whole.
        let was = auto.scale;
        for _ in 0..WINDOW {
            auto.gpu(budget / 4, auto.scale);
        }
        assert_eq!(auto.scale, was + STEP);
        for _ in 0..WINDOW * 16 {
            auto.gpu(budget / 4, auto.scale);
        }
        assert_eq!(auto.scale, 1.0);
        // In between it stays put.
        let mut auto = AutoScale::new(budget);
        for _ in 0..WINDOW * 4 {
            auto.gpu(budget.mul_f32(0.7), 1.0);
        }
        assert_eq!(auto.scale, 1.0);
    }

    /// P399: the iPhone 15 Pro on world_ultra, the Auto preset's 75% fixed, throttled to a GPU of
    /// 32-35 ms a frame against a 60 Hz budget: the ladder steps down from 75%, and climbs back to
    /// it, never past, once the GPU cools.
    #[test]
    fn the_ladder_steps_down_from_the_presets_scale_and_back_to_it() {
        let budget = Duration::from_secs_f32(0.8 / 60.0);
        let mut auto = AutoScale::new(budget);
        auto.under(0.75);
        assert_eq!(auto.scale, 0.75);
        // At 75% the GPU takes 33 ms: its full-size cost is that over the pixels.
        let hot = Duration::from_millis(33).div_f32(0.75 * 0.75);
        for _ in 0..WINDOW * 4 {
            let at = auto.scale;
            auto.gpu(hot.mul_f32(at * at), at);
        }
        assert_eq!(auto.scale, AUTO_MIN);
        // Cool again, at a third of the budget at full size: back to 75% and no further.
        let cool = budget / 3;
        for _ in 0..WINDOW * 40 {
            let at = auto.scale;
            auto.gpu(cool.mul_f32(at * at), at);
        }
        assert_eq!(auto.scale, 0.75);
        // A top under half is its own floor.
        auto.under(0.4);
        for _ in 0..WINDOW * 4 {
            auto.gpu(hot, 0.4);
        }
        assert_eq!(auto.scale, 0.4);
        // Stopped and started again under the same top: from the top, not where it stopped.
        auto.stop();
        auto.under(0.4);
        assert_eq!(auto.scale, 0.4);
        auto.under(0.75);
        for _ in 0..WINDOW {
            auto.gpu(hot, 0.75);
        }
        assert_eq!(auto.scale, AUTO_MIN);
        auto.stop();
        auto.under(0.75);
        assert_eq!(auto.scale, 0.75);
        // A lower top while it runs on a hot GPU (the preset stepped down): no jump up to it.
        for _ in 0..WINDOW {
            auto.gpu(hot, 0.75);
        }
        assert_eq!(auto.scale, AUTO_MIN);
        auto.under(0.6);
        assert_eq!(auto.scale, AUTO_MIN);
        // Back to an Auto scale: from where it is, climbing to whole once cool.
        auto.under(1.0);
        assert_eq!(auto.scale, AUTO_MIN);
        for _ in 0..WINDOW * 40 {
            let at = auto.scale;
            auto.gpu(cool.mul_f32(at * at), at);
        }
        assert_eq!(auto.scale, 1.0);
    }

    /// V122: the Steam Deck's split screen at 90 Hz, where the CPU's simulation spikes made frames
    /// late while the GPU had room, and the scale fell to half and stayed there.
    #[test]
    fn late_cpu_frames_do_not_drop_the_scale_and_a_light_gpu_climbs_back() {
        let refresh = Duration::from_secs_f32(1.0 / 90.0);
        let budget = refresh.mul_f32(0.8);
        // Untimed: frames whose simulation took 17-60 ms, their draws' wall times as long (the
        // surface's queue backed up behind them), and between them frames at refresh.
        let mut auto = AutoScale::new(budget);
        for i in 0..WINDOW * 8 {
            let (cpu, spent) = match i % 3 {
                0 => (Duration::from_millis(17 + (i as u64 * 7) % 44), Duration::from_millis(20)),
                // The one after a late frame takes up its backlog.
                1 => (Duration::from_millis(3), Duration::from_millis(25)),
                _ => (Duration::from_millis(3), Duration::from_millis(6)),
            };
            auto.frame(cpu, spent);
        }
        assert_eq!(auto.scale, 1.0);
        // But a draw that overruns on a frame whose CPU part fit is the GPU's, and drops it.
        for _ in 0..WINDOW {
            auto.frame(Duration::from_millis(3), budget * 2);
        }
        assert!(auto.scale < 1.0);

        // Timed: the GPU's own time is all it hears, whatever the CPU did. Down at half after a
        // heavy stretch, a GPU whose views cost a third of the budget at full size, its time going
        // with the pixels and read back two frames late, at the display's refresh, climbs back.
        let mut auto = AutoScale::new(budget);
        for _ in 0..WINDOW {
            auto.gpu(budget * 4, 1.0);
        }
        assert_eq!(auto.scale, AUTO_MIN);
        let full = budget / 3;
        let mut drawn = [auto.scale; 3];
        for f in 0..WINDOW as usize * 40 {
            let at = drawn[f % 3];
            drawn[f % 3] = auto.gpu(full.mul_f32(at * at), at);
        }
        assert_eq!(auto.scale, 1.0);
        // A GPU nearer the budget climbs only so far as fits, and does not bounce there.
        let mut auto = AutoScale::new(budget);
        for _ in 0..WINDOW {
            auto.gpu(budget * 4, 1.0);
        }
        let full = budget.mul_f32(1.3);
        let mut seen = Vec::new();
        for _ in 0..WINDOW * 40 {
            let at = auto.scale;
            seen.push(auto.gpu(full.mul_f32(at * at), at));
        }
        let settled = auto.scale;
        assert!(settled > AUTO_MIN && settled < 1.0, "{settled}");
        assert!(full.mul_f32(settled * settled) <= budget, "{settled}");
        assert!(seen[seen.len() - WINDOW as usize * 10..].iter().all(|&s| s == settled), "{seen:?}");
    }
}

//! The big screen's picture on the GPU (F126, [`crate::big_screen`]): once the views are drawn, each
//! is shrunk into a small texture of its own, which the screen's material shows in that view the
//! next frame. Black before the first. The screen itself is a plain dark grey in it, near the
//! original's empty one (F127): its material writes alpha 0 and all else leaves 1, so the shrink can tell, and the
//! views' pass is not split to copy them before the screen. Nothing is made or drawn where no
//! material is a big screen.

use super::*;
use crate::big_screen::{SIZE, TAPS};

/// What a big screen is in its own picture, 0 to 1. The original shows the board behind the screen
/// there, about 29 of 255 on FS01 and 90 on SX01; this is between the two.
const EMPTY: f32 = 48.0 / 255.0;

/// A view's part of the texture the views are drawn into: its top left and size, 0 to 1.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Part {
    origin: [f32; 2],
    size: [f32; 2],
}

/// The pass that shrinks a view, each view's picture, and the bind groups that show them.
#[derive(Default)]
pub(super) struct BigScreens {
    shrink: Option<(wgpu::RenderPipeline, wgpu::BindGroupLayout)>,
    /// Each view's picture and its [`Part`].
    pictures: Vec<(wgpu::TextureView, wgpu::Buffer)>,
    /// This frame's bind group for each big screen's material in each view.
    binds: Vec<(usize, usize, wgpu::BindGroup)>,
}

impl BigScreens {
    /// Whether this frame has a big screen to show.
    pub(super) fn any(&self) -> bool {
        !self.binds.is_empty()
    }

    /// What `material` is drawn with in view `v`, if it is a big screen.
    pub(super) fn bind(&self, material: usize, v: usize) -> Option<&wgpu::BindGroup> {
        self.binds.iter().find(|(m, view, _)| (*m, *view) == (material, v)).map(|(_, _, bind)| bind)
    }
}

impl Renderer {
    /// Bind each big screen's material to each of `views` views' pictures, for the frame about to be
    /// drawn. Made again every frame, a handful at most, so a reloaded or dropped material and a
    /// changed filter need no word here.
    pub(super) fn show_big_screens(&mut self, views: usize) {
        self.big_screens.binds.clear();
        let screens: Vec<usize> = (0..self.materials.len()).filter(|&m| self.materials[m].surface.big_screen && self.materials[m].source.is_some()).collect();
        if screens.is_empty() {
            return;
        }
        while self.big_screens.pictures.len() < views {
            let picture = self.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("big screen"),
                size: wgpu::Extent3d { width: SIZE.0, height: SIZE.1, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: self.format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            });
            let part = self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("big screen"),
                size: std::mem::size_of::<Part>() as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            self.big_screens.pictures.push((picture.create_view(&Default::default()), part));
        }
        for m in screens {
            let Some(source) = &self.materials[m].source else { continue };
            for v in 0..views {
                let shown = MaterialSource { view: self.big_screens.pictures[v].0.clone(), solid: source.solid.clone(), rest: None, ..*source };
                let bind = self.material_bind(&shown, &shown.solid);
                self.big_screens.binds.push((m, v, bind));
            }
        }
    }

    /// Shrink each view, drawn at its `rects` place in `drawn` of `size` pixels, into its picture.
    pub(super) fn film_big_screens(&mut self, encoder: &mut wgpu::CommandEncoder, drawn: &wgpu::TextureView, size: (u32, u32), rects: &[[u32; 4]]) {
        let (pipeline, layout) = self.big_screens.shrink.get_or_insert_with(|| shrink_pipeline(&self.device, self.format));
        for (&[x, y, w, h], (picture, part)) in rects.iter().zip(&self.big_screens.pictures) {
            if w == 0 || h == 0 {
                continue;
            }
            let (width, height) = (size.0 as f32, size.1 as f32);
            let at = Part { origin: [x as f32 / width, y as f32 / height], size: [w as f32 / width, h as f32 / height] };
            self.queue.write_buffer(part, 0, bytemuck::bytes_of(&at));
            let bind = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("big screen"),
                layout,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(drawn) },
                    wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&self.clamp_sampler) },
                    wgpu::BindGroupEntry { binding: 2, resource: part.as_entire_binding() },
                ],
            });
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("big screen"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: picture,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, &bind, &[]);
            pass.draw(0..3, 0..1);
        }
    }
}

fn shrink_pipeline(device: &wgpu::Device, format: wgpu::TextureFormat) -> (wgpu::RenderPipeline, wgpu::BindGroupLayout) {
    let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("big screen"),
        entries: &[
            texture_entry(0, true, wgpu::TextureViewDimension::D2),
            sampler_entry(1),
            uniform_entry(2, wgpu::ShaderStages::FRAGMENT),
        ],
    });
    let source = format!("const SIZE = vec2f({}.0, {}.0);\nconst TAPS = {}u;\nconst EMPTY = vec3f({EMPTY:?});\n{SHRINK_WGSL}", SIZE.0, SIZE.1, TAPS);
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("big screen"), source: wgpu::ShaderSource::Wgsl(source.into()) });
    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("big screen"),
        bind_group_layouts: &[Some(&layout)],
        immediate_size: 0,
    });
    let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("big screen"),
        layout: Some(&pipeline_layout),
        vertex: wgpu::VertexState { module: &module, entry_point: Some("vs"), compilation_options: Default::default(), buffers: &[] },
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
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
    (pipeline, layout)
}

/// A triangle over the picture, each texel the mean of its reads across the view's part, [`EMPTY`]
/// where they are of a big screen (alpha 0).
const SHRINK_WGSL: &str = r#"
struct Part {
  origin: vec2f,
  size: vec2f,
}
@group(0) @binding(0) var views: texture_2d<f32>;
@group(0) @binding(1) var samp: sampler;
@group(0) @binding(2) var<uniform> part: Part;

@vertex fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
  return vec4f(f32((i & 1u) << 2u) - 1.0, f32((i & 2u) << 1u) - 1.0, 0.5, 1.0);
}

@fragment fn fs(@builtin(position) pos: vec4f) -> @location(0) vec4f {
  var sum = vec3f(0.0);
  for (var i = 0u; i < TAPS * TAPS; i++) {
    let read = (vec2f(f32(i % TAPS), f32(i / TAPS)) + 0.5) / f32(TAPS);
    let uv = (floor(pos.xy) + read) / SIZE;
    let c = textureSampleLevel(views, samp, part.origin + uv * part.size, 0.0);
    sum += mix(EMPTY, c.rgb, c.a);
  }
  return vec4f(sum / f32(TAPS * TAPS), 1.0);
}
"#;

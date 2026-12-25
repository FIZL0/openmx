//! Drawing a frame's views: the render pass, its uniforms, palettes and batches.

use super::*;

/// How few pixels across a prop may be before it is not drawn at all: less than one can show.
pub(super) const PROP_PIXELS: f32 = 0.5;

/// Node matrices a palette row holds (four texels each).
pub(super) const PALETTE_ROW: u32 = 256;
/// A view's uniforms, padded to the alignment a dynamic offset needs.
pub(super) const VIEW_STRIDE: u64 = 1024;

/// A vertex of a model as its `.psg` strip has it: in its node's space, and which node that is.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct MeshVertex {
    pub(super) pos: [f32; 3],
    pub(super) normal: [f32; 3],
    pub(super) uv: [f32; 2],
    pub(super) color: [u8; 4],
    pub(super) node: u32,
}

/// One drawn copy of a model: where it stands, where its palette starts and how long it is, and the
/// share of its pixels it draws ([`crate::eco::covers`]; 1 for all of them).
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct InstanceRaw {
    pub(super) m: [[f32; 4]; 4],
    pub(super) palette: [u32; 2],
    pub(super) cover: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct ViewUniform {
    pub(super) vp: [[f32; 4]; 4],
    pub(super) eye: [f32; 4],
    pub(super) sun: [f32; 4],
    pub(super) sun_color: [f32; 4],
    pub(super) ambient: [f32; 4],
    pub(super) fog_color: [f32; 4],
    /// near, far, whether there is a sky, the most fog anything gets ([`Fog`]).
    pub(super) fog: [f32; 4],
    /// The sky's ray: forward, and the view's right and up scaled by its half extents.
    pub(super) forward: [f32; 4],
    pub(super) right: [f32; 4],
    pub(super) up: [f32; 4],
    /// Where the view's coordinates start (MD15): the camera's eye. Everything is drawn relative to
    /// it, so a world 116,000 feet across does not jitter where it is drawn far from the origin.
    pub(super) origin: [f32; 4],
    /// The sun's shadows (V108, [`shadows`]): the mode (0 none, 1 the original's, 2 ours), how many
    /// maps the view reads and the first, and how far ours reach; the original's tint, or the light
    /// maps' levels for ours; and each map's filtering and matrix.
    pub(super) sun_maps: [f32; 4],
    pub(super) sun_tint: [f32; 4],
    pub(super) sun_layer: [[f32; 4]; shadows::MAPS],
    pub(super) sun_m: [[[f32; 4]; 4]; shadows::MAPS],
    /// The baked world map's ([`crate::shadow::Shadows::All`]): whether it is read, its bias
    /// and texel, and its matrix.
    pub(super) sun_world: [f32; 4],
    pub(super) sun_world_m: [[f32; 4]; 4],
}

/// A run of copies of one model at one level of detail, in one view.
#[derive(Clone, Copy)]
pub(super) struct Batch {
    pub(super) view: usize,
    pub(super) model: usize,
    pub(super) group: usize,
    /// The see-through alpha's bits, 0 for a solid batch.
    pub(super) ghost: u32,
    pub(super) first: u32,
    pub(super) count: u32,
}

/// A pass over `color` and `depth`, both cleared: black, and far.
pub(super) fn begin_pass<'e>(
    encoder: &'e mut wgpu::CommandEncoder,
    color: &wgpu::TextureView,
    depth: &wgpu::TextureView,
    label: &str,
    timestamps: Option<wgpu::RenderPassTimestampWrites<'_>>,
) -> wgpu::RenderPass<'e> {
    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some(label),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: color,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                store: wgpu::StoreOp::Store,
            },
        })],
        depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
            view: depth,
            depth_ops: Some(wgpu::Operations {
                load: wgpu::LoadOp::Clear(0.0),
                store: wgpu::StoreOp::Discard,
            }),
            stencil_ops: None,
        }),
        timestamp_writes: timestamps,
        occlusion_query_set: None,
        multiview_mask: None,
    })
}

/// A pass over `color` as it is and `depth` cleared ([`Renderer::render_over`]).
pub(super) fn begin_pass_over<'e>(
    encoder: &'e mut wgpu::CommandEncoder,
    color: &wgpu::TextureView,
    depth: &wgpu::TextureView,
    timestamps: Option<wgpu::RenderPassTimestampWrites<'_>>,
) -> wgpu::RenderPass<'e> {
    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("over"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: color,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Load,
                store: wgpu::StoreOp::Store,
            },
        })],
        depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
            view: depth,
            depth_ops: Some(wgpu::Operations {
                load: wgpu::LoadOp::Clear(0.0),
                store: wgpu::StoreOp::Discard,
            }),
            stencil_ops: None,
        }),
        timestamp_writes: timestamps,
        occlusion_query_set: None,
        multiview_mask: None,
    })
}

pub(super) fn palette_texture(device: &wgpu::Device, rows: u32) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("palette"),
        size: wgpu::Extent3d {
            width: PALETTE_ROW * 4,
            height: rows,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba32Float,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    })
}

pub(super) fn view_bind_group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    buffer: &wgpu::Buffer,
    palette: &wgpu::Texture,
    sun: &shadows::SunMaps,
) -> wgpu::BindGroup {
    let palette = palette.create_view(&Default::default());
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("view"),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                    buffer,
                    offset: 0,
                    size: wgpu::BufferSize::new(std::mem::size_of::<ViewUniform>() as u64),
                }),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::TextureView(&palette),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: wgpu::BindingResource::TextureView(&sun.array),
            },
            wgpu::BindGroupEntry {
                binding: 3,
                resource: wgpu::BindingResource::Sampler(&sun.sampler),
            },
            wgpu::BindGroupEntry {
                binding: 4,
                resource: wgpu::BindingResource::TextureView(&sun.world.view),
            },
        ],
    })
}

/// The rect a frame's picture fills in its target (P240): the frame, and past it as far as `bleed`
/// (left, top, right, bottom) reaches, kept inside the target.
pub(super) fn picture_rect(target: &Target, [l, t, r, b]: [u32; 4]) -> [u32; 4] {
    let [fx, fy, fw, fh] = target.frame;
    let (x0, y0) = (fx.saturating_sub(l), fy.saturating_sub(t));
    let (x1, y1) = ((fx + fw + r).min(target.size.0), (fy + fh + b).min(target.size.1));
    [x0.min(x1), y0.min(y1), x1.saturating_sub(x0), y1.saturating_sub(y0)]
}

/// A view's rect, in the frame's pixels, in the target's (P240): each of its edges on the frame's
/// edge moved out to [`picture_rect`]'s, so a full-screen view, or a split's outer edges, run on
/// into the bleed.
pub(super) fn view_rect(target: &Target, bleed: [u32; 4], [x, y, w, h]: [u32; 4]) -> [u32; 4] {
    let ([fx, fy, fw, fh], s) = (target.frame, target.scale.max(1));
    let [px, py, pw, ph] = picture_rect(target, bleed);
    let (mut x0, mut y0, mut x1, mut y1) = (fx + x * s, fy + y * s, fx + (x + w) * s, fy + (y + h) * s);
    if x == 0 {
        x0 = x0.min(px);
    }
    if y == 0 {
        y0 = y0.min(py);
    }
    if (x + w) * s >= fw {
        x1 = x1.max(px + pw);
    }
    if (y + h) * s >= fh {
        y1 = y1.max(py + ph);
    }
    [x0, y0, x1 - x0, y1 - y0]
}

impl Renderer {
    /// Wait for everything submitted so far to be drawn.
    pub fn finish(&self) {
        let _ = self.device.poll(wgpu::PollType::wait_indefinitely());
    }

    /// A texture to draw a frame into offscreen, and read back with [`Renderer::read`].
    pub fn offscreen(&self, width: u32, height: u32) -> wgpu::Texture {
        self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("offscreen"),
            size: wgpu::Extent3d {
                width: width.max(1),
                height: height.max(1),
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: self.format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        })
    }

    /// A texture's pixels as RGB rows, the way a [`crate::raster::Frame`] holds them.
    pub fn read(&self, texture: &wgpu::Texture) -> Vec<u8> {
        let (w, h) = (texture.width(), texture.height());
        let row = (w * 4).div_ceil(256) * 256;
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("read back"),
            size: (row * h) as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = self.device.create_command_encoder(&Default::default());
        encoder.copy_texture_to_buffer(
            texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(row),
                    rows_per_image: Some(h),
                },
            },
            wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
        );
        self.queue.submit([encoder.finish()]);
        let slice = buffer.slice(..);
        slice.map_async(wgpu::MapMode::Read, |_| {});
        let _ = self.device.poll(wgpu::PollType::wait_indefinitely());
        let Ok(data) = slice.get_mapped_range() else {
            return vec![0; (w * h * 3) as usize];
        };
        let bgr = matches!(texture.format(), wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Bgra8UnormSrgb);
        let mut out = Vec::with_capacity((w * h * 3) as usize);
        for y in 0..h as usize {
            let line = &data[y * row as usize..y * row as usize + w as usize * 4];
            for px in line.chunks_exact(4) {
                match bgr {
                    true => out.extend_from_slice(&[px[2], px[1], px[0]]),
                    false => out.extend_from_slice(&px[..3]),
                }
            }
        }
        out
    }

    pub(super) fn depth_for(&mut self, size: (u32, u32)) -> wgpu::TextureView {
        if let Some((view, at)) = &self.depth
            && *at == size
        {
            return view.clone();
        }
        let _watch = self.watched("the depth texture");
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("depth"),
            size: wgpu::Extent3d {
                width: size.0.max(1),
                height: size.1.max(1),
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: DEPTH,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        let view = texture.create_view(&Default::default());
        self.depth = Some((view.clone(), size));
        view
    }

    /// Write the palette: the bind poses that are new since the last frame, and this frame's poses
    /// after them. Answers where the poses start.
    pub(super) fn write_palette(&mut self, poses: &[Vec<M4>]) -> Vec<u32> {
        let statics_rows = (self.statics.len() as u32).div_ceil(PALETTE_ROW);
        let dynamic_start = statics_rows * PALETTE_ROW;
        self.dynamic.clear();
        let mut starts = Vec::with_capacity(poses.len());
        for pose in poses {
            starts.push(dynamic_start + self.dynamic.len() as u32);
            self.dynamic.extend(pose.iter().map(|m| flat(*m)));
        }
        let rows = statics_rows + (self.dynamic.len() as u32).div_ceil(PALETTE_ROW);
        if rows > self.palette_rows {
            self.palette_rows = rows.next_power_of_two().max(16);
            self.palette = palette_texture(&self.device, self.palette_rows);
            self.view_bind = view_bind_group(&self.device, &self.view_layout, &self.view_buffer, &self.palette, &self.sun);
            self.sun.rebind(&self.device, &self.view_buffer, &self.palette);
            self.statics_written = 0;
        }
        let write = |queue: &wgpu::Queue, palette: &wgpu::Texture, first: u32, m: &[[f32; 16]]| {
            // Whole rows at a time, the last padded.
            for (r, chunk) in m.chunks(PALETTE_ROW as usize).enumerate() {
                let mut row = [[0f32; 16]; PALETTE_ROW as usize];
                row[..chunk.len()].copy_from_slice(chunk);
                queue.write_texture(
                    wgpu::TexelCopyTextureInfo {
                        texture: palette,
                        mip_level: 0,
                        origin: wgpu::Origin3d {
                            x: 0,
                            y: first / PALETTE_ROW + r as u32,
                            z: 0,
                        },
                        aspect: wgpu::TextureAspect::All,
                    },
                    bytemuck::cast_slice(&row[..]),
                    wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(PALETTE_ROW * 4 * 16),
                        rows_per_image: Some(1),
                    },
                    wgpu::Extent3d {
                        width: PALETTE_ROW * 4,
                        height: 1,
                        depth_or_array_layers: 1,
                    },
                );
            }
        };
        if self.statics_written < self.statics.len() {
            // From the start of the row the first new one is in.
            let from = self.statics_written / PALETTE_ROW as usize * PALETTE_ROW as usize;
            write(&self.queue, &self.palette, from as u32, &self.statics[from..]);
            self.statics_written = self.statics.len();
        }
        if !self.dynamic.is_empty() {
            write(&self.queue, &self.palette, dynamic_start, &self.dynamic);
        }
        starts
    }

    /// Draw one frame into `target`: every view, then the overlay. The models the views name are
    /// uploaded from `assets` as they are first seen.
    /// [`Renderer::render`] of the views' actors alone, laid over what `target` already shows
    /// (P213: the Garage's bike and rider over the menu's backdrop): no backdrop, ground, props,
    /// plants, wrapped copies, particles or glows, and nothing cleared but the depth.
    pub fn render_over(&mut self, target: &Target, assets: &Assets, frame: &Scene3) -> Drawn {
        self.over = true;
        let drawn = self.render(target, assets, frame);
        self.over = false;
        drawn
    }

    pub fn render(&mut self, target: &Target, assets: &Assets, frame: &Scene3) -> Drawn {
        let views = frame.views;
        let over = self.over;
        // Each view, and after it each copy of a wrapped world it reaches (MD43), with the ground
        // view it picks its ground into: a pass a view is drawn in, with its own uniforms, props and
        // ground. A copy is the same world drawn from the view's camera moved back by its offset.
        let mut passes: Vec<(usize, Option<[i32; 2]>, usize)> = Vec::with_capacity(views.len());
        let mut copies_used = Vec::new();
        for (v, view) in views.iter().enumerate() {
            passes.push((v, None, v));
            if let Some(w) = self.wrap.filter(|_| !over) {
                let light = *self.view_light(v, frame.light);
                let reach = self.graphics.fog(&light, self.span).reach;
                for k in w.copies(view.camera.eye, reach) {
                    let next = self.copy_slots.len();
                    let slot = COPY_GROUND + *self.copy_slots.entry((v, k)).or_insert(next);
                    copies_used.push(slot);
                    passes.push((v, Some(k), slot));
                }
            }
        }
        // Resolve what the frame names before the palette is written, so a model seen for the first
        // time has its bind pose in this frame's palette: within the upload budget, when there is one
        // (P342), the actors first, then the props and plants, a texture at a time (B62).
        let resolve_at = Instant::now();
        let known = self.model_ids.len();
        let mut up = FrameUploads { at: resolve_at, budget: self.upload_budget, began: false, left: false };
        for view in views {
            for a in view.actors {
                self.model_within(assets, a.model, &mut up);
            }
        }
        for p in 0..self.props.len() {
            if self.props[p].model.is_none() {
                if up.spent() {
                    up.left = true;
                    break;
                }
                let name = std::mem::take(&mut self.props[p].name);
                if let Some(id) = self.model_within(assets, &name, &mut up) {
                    self.props[p].model = Some(id);
                }
                self.props[p].name = name;
            }
        }
        let names: Vec<String> = self
            .grove
            .iter()
            .chain(self.groves.iter().map(|(_, g)| g))
            .flat_map(|g| g.parts())
            .filter(|n| !self.model_ids.contains_key(*n))
            .cloned()
            .collect();
        for name in names {
            if up.spent() {
                up.left = true;
                break;
            }
            self.model_within(assets, &name, &mut up);
        }
        if !up.left {
            self.upload_budget = None;
            // Levels made for a model no longer drawn are let go, and the thread with them (B62).
            self.mips_off = MipsOff::default();
        }
        let (uploads, upload_time) = (self.model_ids.len() - known, resolve_at.elapsed());
        // The sun's shadow maps (V108), each with uniforms of its own after the passes': planned once
        // the frame's models are resolved, so an actor seen for the first time casts from its first
        // frame (the original's maps skipped it, unknown, for one).
        self.plan_sun_maps(views, &passes, frame.light, frame.poses);
        let slots = passes.len() + self.sun.count();
        // Everything a view needs to know before the pass: its uniforms, and its batches.
        if slots as u64 > self.view_capacity {
            self.view_capacity = slots as u64;
            self.view_buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("views"),
                size: VIEW_STRIDE * self.view_capacity,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            self.view_bind = view_bind_group(&self.device, &self.view_layout, &self.view_buffer, &self.palette, &self.sun);
            self.sun.rebind(&self.device, &self.view_buffer, &self.palette);
        }
        let pose_starts = self.write_palette(frame.poses);

        let mut uniforms = vec![0u8; (VIEW_STRIDE as usize) * passes.len()];
        let mut ground_counts = vec![0u32; passes.len()];
        let mut drawn = Drawn {
            triangles: vec![0; views.len()],
            draws: 0,
            ground_levels: Vec::new(),
            ground_visits: 0,
            ground_written: 0,
            props: 0,
            ground_time: std::time::Duration::ZERO,
            actors: views.iter().map(|v| vec![0; v.actors.len()]).collect(),
            uploads,
            upload_time,
            submit_time: std::time::Duration::ZERO,
            first_drawn: Vec::new(),
            parts: PartCounts::default(),
        };
        self.plant_models.clear();
        self.scratch.clear();
        let mut origins = Vec::with_capacity(passes.len());
        for (p, &(v, copy, slot)) in passes.iter().enumerate() {
            let view = &views[v];
            // Its own light and fog, a world's view over its own map (P142), or the frame's.
            let light = &{ *self.view_light(v, frame.light) };
            let (fog, far) = self.fog(light);
            let has_sky = match self.view_skies.get(v) {
                Some(Some(s)) => s.has[0] || s.has[1],
                _ => self.has_sky,
            };
            let [_, _, w, h] = view_rect(target, self.bleed(), view.rect);
            let moved = copy.zip(self.wrap).map(|(k, wrap)| wrap.moved(view.camera, k));
            let camera = moved.as_ref().unwrap_or(view.camera);
            let vp = view_projection(camera, w, h, far);
            let cull = Cull::of(camera, w, h, self.graphics, light, self.span);
            // The sky's ray, as `Sky::draw` makes it: the screen's right and up, whichever way the
            // cross products came out.
            let forward = camera.at.sub(camera.eye).norm();
            let mut right = forward.cross(camera.up()).norm();
            let probe = vp.clip(camera.eye.add(forward).add(right.scale(0.1)));
            if probe[0] / probe[3] < 0.0 {
                right = right.scale(-1.0);
            }
            let mut up = right.cross(forward).norm();
            let probe = vp.clip(camera.eye.add(forward).add(up.scale(0.1)));
            if probe[1] / probe[3] < 0.0 {
                up = up.scale(-1.0);
            }
            let half_h = (camera.fov / 2.0).tan();
            let half_w = half_h * w as f32 / h.max(1) as f32;
            // Drawn relative to the eye (MD15): the matrix looks from the origin, and every point
            // and copy is moved by the eye before it, so far from the map's origin nothing jitters.
            let from_origin = Camera { eye: v3(0.0, 0.0, 0.0), at: camera.at.sub(camera.eye), ..*camera };
            origins.push(camera.eye);
            let sun_fields = self.sun.fields(p, camera.eye);
            let u = ViewUniform {
                vp: reversed(view_projection(&from_origin, w, h, far)).0,
                // w: how far the disc maps' splat runs per pixel (F97), none under the parts switch.
                eye: [camera.eye.x, camera.eye.y, camera.eye.z, self.parts_off.splat_reach.map_or(self.sharp_reach, |r| self.sharp_reach.min(f32::from(r)))],
                sun: [light.sun.x, light.sun.y, light.sun.z, 0.0],
                sun_color: [light.sun_color[0], light.sun_color[1], light.sun_color[2], 0.0],
                ambient: [light.ambient[0], light.ambient[1], light.ambient[2], 0.0],
                fog_color: [light.fog_color[0] as f32, light.fog_color[1] as f32, light.fog_color[2] as f32, 0.0],
                fog: [fog.near, fog.far, if has_sky { 1.0 } else { 0.0 }, fog.max],
                // w: how many texture levels finer than the original's the render size needs (B137).
                forward: [forward.x, forward.y, forward.z, levels_over_original(target.frame[3] as f32 * scale::quantise(self.render_scale))],
                right: [right.x * half_w, right.y * half_w, right.z * half_w, 0.0],
                up: [up.x * half_h, up.y * half_h, up.z * half_h, 0.0],
                origin: [camera.eye.x, camera.eye.y, camera.eye.z, 0.0],
                sun_maps: sun_fields.maps,
                sun_tint: sun_fields.tint,
                sun_layer: sun_fields.layer,
                sun_m: sun_fields.m,
                sun_world: sun_fields.world,
                sun_world_m: sun_fields.world_m,
            };
            let at = p * VIEW_STRIDE as usize;
            uniforms[at..at + std::mem::size_of::<ViewUniform>()].copy_from_slice(bytemuck::bytes_of(&u));
            let focal = camera.focal(h as usize);
            // The props: culled against the frustum and the reach (the fog's end, as `draw_scene` culls
            // them, or the whole map), and each at the level of detail the disc's own test picks.
            let fade = self.prop_fade.filter(|_| self.graphics != Graphics::Original);
            // What casts into the view's maps (user 2026-10-30): the movers under On, and the props
            // and plants too under All. A knockable prop is a mover, struck or not (V132).
            use crate::shadow::Caster;
            let casting = [Caster::Prop, Caster::Mover, Caster::Plant].map(|c| self.sun.takes(p, c));
            let bias = self.lod_bias.max(1.0);
            for prop in self.props.iter().filter(|_| !over) {
                let Some(Some(m)) = prop.model else { continue };
                let model = &self.models[m];
                let centre = v3(prop.at.0[3][0], prop.at.0[3][1], prop.at.0[3][2]);
                // A prop out of sight still casts into the view (V108).
                if casting[usize::from(prop.moved)] {
                    let group = crate::psg::group_at(&model.group_distance, centre.sub(camera.eye).len() * bias, model.radius, focal);
                    let inst = InstanceRaw { m: prop.at.0, palette: [model.bind_palette, model.nodes], cover: 1.0 };
                    self.sun.cast(p, None, centre, model.radius, m, group, inst);
                }
                if !cull.sees(centre, model.radius) || !cull.big_enough(centre, model.radius, PROP_PIXELS * bias) {
                    continue;
                }
                let cover = faded_by(fade, centre.sub(camera.eye).len());
                if cover <= 0.0 {
                    continue;
                }
                drawn.props += 1;
                let group = crate::psg::group_at(&model.group_distance, centre.sub(camera.eye).len() * bias, model.radius, focal);
                let key = ((p as u64) << 48) | ((m as u64) << 16) | group.min(0xffff) as u64;
                self.scratch.push((
                    key,
                    0,
                    InstanceRaw {
                        m: prop.at.0,
                        palette: [model.bind_palette, model.nodes],
                        cover,
                    },
                ));
            }
            // The actors: few, and each at the level of detail this camera has earned. Not in a
            // copy: the shell puts each where its nearest copy is.
            for (i, a) in view.actors.iter().enumerate().filter(|_| copy.is_none()) {
                let Some(Some(m)) = self.model_ids.get(a.model).copied() else { continue };
                if !(a.alpha > 0.0) {
                    continue;
                }
                let ghost = if a.alpha < 1.0 { a.alpha.to_bits() } else { 0 };
                let model = &self.models[m];
                let group = match a.lod_from {
                    Some(at) => {
                        let away = at.sub(camera.eye).len() * bias;
                        let loaded = assets.models.get(a.model).map(|l| &l.model);
                        loaded.map_or(0, |l| l.group_for(away, model.radius, focal))
                    }
                    None => 0,
                };
                let palette = match a.pose.and_then(|p| pose_starts.get(p).map(|&s| (s, frame.poses[p].len()))) {
                    Some((start, len)) => [start, len as u32],
                    None => [model.bind_palette, model.nodes],
                };
                let key = ((p as u64) << 48) | ((m as u64) << 16) | group.min(0xffff) as u64;
                let pose = a.pose.and_then(|p| frame.poses.get(p)).map_or(&[][..], |p| p.as_slice());
                let (centre, radius) = actor_sphere(&a.at, pose, model.radius);
                // Out of this view, an actor is not drawn but still casts into it (P223, opentennis's
                // B345: the riders and machines behind the camera were drawn every frame).
                if cull.sees(centre, radius * ACTOR_CULL_GROWTH) {
                    self.scratch.push((key, ghost, InstanceRaw { m: a.at.0, palette, cover: 1.0 }));
                    // Every run of its group is drawn once, solid or see-through, as the passes below do.
                    drawn.actors[v][i] += model.group(group).iter().map(|r| (r.count / 3) as usize).sum::<usize>();
                }
                if ghost == 0 || a.casts {
                    self.sun.cast(p, Some(i), centre, radius, m, group, InstanceRaw { m: a.at.0, palette, cover: 1.0 });
                }
            }
            // The trees and bushes: each a model near, a picture far and both between (V48). Under
            // the original's rule the pictures come in see-through as the actors' ghosts are drawn;
            // under the smooth one (V55) model and picture each draw their share of a screen
            // pattern, so they batch with every other copy of their model and need no sorting.
            for grove in self.grove.iter().chain(self.groves.iter().map(|(_, g)| g)).filter(|_| !over) {
                let species = grove.ecosystem.species.len();
                let ids: Vec<Option<usize>> = grove.parts().map(|n| self.model_ids.get(n).copied().flatten()).collect();
                let mut plants = Vec::new();
                grove.draws(camera, crate::eco::horizontal_fov(camera, w as f32 / h.max(1) as f32), cull.reach, &mut plants);
                // T18: left out of the views, still casting below.
                if self.parts_off.plants {
                    plants.clear();
                }
                for d in &plants {
                    let Some(m) = ids[d.part_index(species)] else { continue };
                    self.plant_models.insert(m);
                    let model = &self.models[m];
                    // The model's reach from its origin, at the plant's largest scale.
                    let row = |r: usize| v3(d.at.0[r][0], d.at.0[r][1], d.at.0[r][2]);
                    let centre = row(3);
                    let radius = model.radius * row(0).len().max(row(1).len()).max(row(2).len());
                    if !cull.sees(centre, radius) || !cull.big_enough(centre, radius, PROP_PIXELS * bias) {
                        continue;
                    }
                    let share = faded_by(fade, centre.sub(camera.eye).len());
                    if share <= 0.0 {
                        continue;
                    }
                    let ghost = if d.alpha < 1.0 { d.alpha.to_bits() } else { 0 };
                    let key = ((p as u64) << 48) | ((m as u64) << 16);
                    let inst = InstanceRaw { m: d.at.0, palette: [model.bind_palette, model.nodes], cover: d.cover * share };
                    self.scratch.push((key, ghost, inst));
                }
                // Every plant near casts, seen or not, as its model ([`crate::eco::Grove::casters`]).
                if casting[2] {
                    plants.clear();
                    grove.casters(camera.eye, crate::shadow::CASCADES[1], &mut plants);
                    for d in &plants {
                        let Some(m) = ids[d.part_index(species)] else { continue };
                        let model = &self.models[m];
                        let row = |r: usize| v3(d.at.0[r][0], d.at.0[r][1], d.at.0[r][2]);
                        let radius = model.radius * row(0).len().max(row(1).len()).max(row(2).len());
                        let inst = InstanceRaw { m: d.at.0, palette: [model.bind_palette, model.nodes], cover: 1.0 };
                        self.sun.cast(p, None, row(3), radius, m, 0, inst);
                    }
                }
            }
            let ground_at = Instant::now();
            if let Some(g) = &mut self.ground {
                g.write_cover(&self.queue);
            }
            ground_counts[p] = if over { 0 } else { self.ground_for(slot, &cull, focal, &mut drawn) };
            drawn.ground_time += ground_at.elapsed();
        }
        // A copy no view reaches this frame lets go of its parts.
        if let Some(g) = &mut self.ground {
            for (s, gv) in g.views.iter_mut().enumerate().skip(COPY_GROUND) {
                if !copies_used.contains(&s) {
                    gv.parts.clear();
                }
            }
        }
        self.sun_map_uniforms(&mut uniforms, passes.len());
        self.upload_sun_casters();
        self.queue.write_buffer(&self.view_buffer, 0, &uniforms);

        // Gather the copies into batches, model by model, and upload them as one buffer.
        self.scratch.sort_unstable_by_key(|(k, g, _)| (*k, *g));
        self.batches.clear();
        self.flat.clear();
        for (i, (key, ghost, inst)) in self.scratch.iter().enumerate() {
            let (view, model, group) = ((key >> 48) as usize, ((key >> 16) & 0xffff_ffff) as usize, (key & 0xffff) as usize);
            let ghost = *ghost;
            match self.batches.last_mut() {
                Some(b) if b.view == view && b.model == model && b.group == group && b.ghost == ghost => b.count += 1,
                _ => self.batches.push(Batch {
                    view,
                    model,
                    group,
                    ghost,
                    first: i as u32,
                    count: 1,
                }),
            }
            let mut inst = *inst;
            let o = origins[view];
            inst.m[3][0] -= o.x;
            inst.m[3][1] -= o.y;
            inst.m[3][2] -= o.z;
            self.flat.push(inst);
        }
        if self.flat.len() as u64 > self.instance_capacity {
            self.instance_capacity = (self.flat.len() as u64).next_power_of_two();
            self.instances = self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("instances"),
                size: self.instance_capacity * std::mem::size_of::<InstanceRaw>() as u64,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
        }
        if !self.flat.is_empty() {
            self.uploads.write(&self.queue, &self.instances, bytemuck::cast_slice(&self.flat));
        }
        self.write_overlay(target, frame.overlay);

        let place = PlaceUniform {
            origin: [target.frame[0] as f32, target.frame[1] as f32],
            scale: target.scale.max(1) as f32,
            _pad: 0.0,
        };
        let bled = self.bled_sprites(target, frame.sprites);
        let sprites = self.sprites.prepare(&self.device, &self.queue, &mut self.uploads, place, target.size, bled.as_deref().unwrap_or(frame.sprites));
        let scale = scale::quantise(self.render_scale);
        let bleed = self.bleed();
        let picture = picture_rect(target, bleed);
        let [px, py, pw, ph] = picture;
        let drawn_at = if pw > 0 && ph > 0 && !over { scale } else { 1.0 };
        let timed = self.timer.as_mut().and_then(|t| t.begin(drawn_at));
        let mut scope = self.staged.then(|| self.watched("the sun maps"));
        let mut encoder = self.device.create_command_encoder(&Default::default());
        self.uploads.flush(&self.device, &self.queue, &mut encoder);
        drawn.draws += self.draw_sun_maps(&mut encoder, passes.len(), timed);
        // The roads and ruts under each view, drawn sharp again round any that has moved (V67, V89).
        self.stage(&mut encoder, &mut scope, "the ground meshes");
        if let Some(m) = self.ground.as_mut().and_then(|g| g.meshes.as_mut()) {
            let eyes: Vec<V3> = views.iter().map(|v| v.camera.eye).collect();
            m.follow(&self.device, &self.queue, &mut encoder, &eyes);
        }
        // The frame's timestamps go on its first and last passes (P346: Metal writes none from an
        // empty pass, so the iPhone timed no frame).
        let timestamps = timer::writes;
        // The big screens (F126) read the views back too, for the next frame's picture.
        if !over {
            self.show_big_screens(views.len());
        }
        if (scale < 1.0 || self.display_blend || self.frame16 || self.big_screens.any()) && pw > 0 && ph > 0 && !over {
            // The views into the low texture, each view's edges scaled and rounded so they still meet;
            // then the low texture stretched over the picture (the frame and its bleed), and the
            // overlay over that at full size. The display blend (B93b) goes this way at scale 1 too,
            // to read the views back as it lays them on.
            let size = scale::scaled((pw, ph), scale);
            self.stage(&mut encoder, &mut scope, "the views");
            let (low, low_depth) = self.upscale.low(&self.device, self.format, &self.clamp_sampler, size);
            let (kx, ky) = (size.0 as f32 / pw as f32, size.1 as f32 / ph as f32);
            let rect = |r: [u32; 4]| {
                let [x, y, w, h] = view_rect(target, bleed, r);
                let (x, y) = (x - px, y - py);
                let (x0, y0) = ((x as f32 * kx).round() as u32, (y as f32 * ky).round() as u32);
                let (x1, y1) = (((x + w) as f32 * kx).round() as u32, ((y + h) as f32 * ky).round() as u32);
                [x0, y0, x1.saturating_sub(x0), y1.saturating_sub(y0)]
            };
            {
                let mut pass = begin_pass(&mut encoder, &low, &low_depth, "views", timestamps(&self.timer, timed, true, false));
                self.draw_views(&mut pass, views, &passes, &ground_counts, rect, size, &mut drawn);
            }
            if self.big_screens.any() {
                self.stage(&mut encoder, &mut scope, "the big screens");
                let rects: Vec<[u32; 4]> = views.iter().map(|v| rect(v.rect)).collect();
                self.film_big_screens(&mut encoder, &low, size, &rects);
            }
            self.stage(&mut encoder, &mut scope, "the picture and overlay");
            let depth = self.depth_for(target.size);
            let mut pass = begin_pass(&mut encoder, target.view, &depth, "frame", timestamps(&self.timer, timed, false, true));
            pass.set_scissor_rect(px, py, pw, ph);
            let [_, _, fw, fh] = target.frame;
            let blend = self.display_blend.then(|| scale::display_blend_offset((fw, fh), scale));
            // The original's 16-bit frame (F114), each draw of the copy dithered and cut to 5 bits.
            let ps2 = self.frame16.then(|| scale::frame16_ps2(target.frame));
            self.upscale.draw(&self.queue, &mut pass, picture, blend, ps2);
            drawn.draws += 1;
            self.draw_overlay(&mut pass, target, frame, sprites, &mut drawn);
        } else {
            self.stage(&mut encoder, &mut scope, "the views and overlay");
            let depth = self.depth_for(target.size);
            let mut pass = match over {
                true => begin_pass_over(&mut encoder, target.view, &depth, timestamps(&self.timer, timed, true, true)),
                false => begin_pass(&mut encoder, target.view, &depth, "frame", timestamps(&self.timer, timed, true, true)),
            };
            let rect = |r: [u32; 4]| view_rect(target, bleed, r);
            self.draw_views(&mut pass, views, &passes, &ground_counts, rect, target.size, &mut drawn);
            self.draw_overlay(&mut pass, target, frame, sprites, &mut drawn);
        }
        let submit_at = Instant::now();
        self.queue.submit([encoder.finish()]);
        drawn.submit_time = submit_at.elapsed();
        // The paint arrays made again at resume, a few more layers next frame (F99): after the
        // submit, as the maps' leaves it writes would otherwise go ahead of this frame's draws.
        if ground_counts.iter().any(|&n| n > 0) {
            self.warm_ground_paint();
        }
        drop(scope);
        if let (Some(t), Some(k)) = (self.timer.as_mut(), timed) {
            t.submitted(&self.queue, k);
        }
        drawn
    }

    /// Whether [`Renderer::gpu_times`] has anything to say on this adapter (V122).
    pub fn timed(&self) -> bool {
        self.timer.is_some()
    }

    /// The GPU's time for the views and overlay of each [`Renderer::render`] it has finished since the
    /// last call, with the render scale each was drawn at: a frame or few behind, and empty where the
    /// adapter has no timestamps.
    pub fn gpu_times(&mut self) -> Vec<(std::time::Duration, f32)> {
        match self.timer.as_mut() {
            Some(t) => t.take(&self.device, &self.queue),
            None => Vec::new(),
        }
    }

    /// The sun maps' GPU time of each frame [`Renderer::gpu_times`] has read since the last call, timed
    /// apart from the views (F96); empty where the frames drew none, or the adapter has no timestamps.
    pub fn gpu_shadow_times(&mut self) -> Vec<std::time::Duration> {
        self.timer.as_mut().map(timer::Timer::shadows).unwrap_or_default()
    }

    /// The frames [`Renderer::gpu_times`] could not time since the last call, and why (P346: the
    /// iPhone timed one frame in hundreds).
    pub fn gpu_misses(&mut self) -> timer::Misses {
        self.timer.as_mut().map(timer::Timer::misses).unwrap_or_default()
    }

    /// Count pipeline `bit` drawn with, naming it in `drawn` the first time (P377): 0 to 11 the
    /// models' ([`PipelineKey::bit`]), then the particles' and the glows'.
    pub(super) fn note_drawn(&self, bit: u32, name: impl FnOnce() -> String, drawn: &mut Drawn) {
        let seen = self.drawn_kinds.fetch_or(1 << bit, std::sync::atomic::Ordering::Relaxed);
        if seen & 1 << bit == 0 {
            drawn.first_drawn.push(name());
        }
    }

    /// Every view into `pass`, each at `rect` of its frame rectangle, inside a target of `bounds`.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn draw_views(
        &self,
        pass: &mut wgpu::RenderPass,
        views: &[View],
        passes: &[(usize, Option<[i32; 2]>, usize)],
        ground_counts: &[u32],
        rect: impl Fn([u32; 4]) -> [u32; 4],
        bounds: (u32, u32),
        drawn: &mut Drawn,
    ) {
        let stride = std::mem::size_of::<InstanceRaw>() as u64;
        let mut b = 0;
        for (p, &(v, copy, slot)) in passes.iter().enumerate() {
            let view = &views[v];
            let [x, y, w, h] = rect(view.rect);
            // A copy of a wrapped world goes after its view's own pass, into the same depth, and
            // without a backdrop of its own.
            let end = (b..self.batches.len()).find(|&i| self.batches[i].view != p).unwrap_or(self.batches.len());
            let mine = &self.batches[b..end];
            b = end;
            if w == 0 || h == 0 || x + w > bounds.0 || y + h > bounds.1 {
                continue;
            }
            pass.set_viewport(x as f32, y as f32, w as f32, h as f32, 0.0, 1.0);
            pass.set_scissor_rect(x, y, w, h);
            let offset = [(p as u64 * VIEW_STRIDE) as u32];
            // The backdrop: the sky, or the fog's colour.
            if copy.is_none() && !self.over {
                pass.set_pipeline(&self.sky_pipeline);
                pass.set_bind_group(0, &self.view_bind, &offset);
                let sky = match self.view_skies.get(v) {
                    Some(Some(s)) => &s.bind,
                    _ => &self.sky_bind,
                };
                pass.set_bind_group(1, sky, &[]);
                pass.draw(0..3, 0..1);
                drawn.draws += 1;
            }
            // The ground: the chunks this view sees, each at its level, in a draw a piece and page.
            if let Some(ground) = &self.ground
                && let Some(gv) = ground.views.get(slot)
                && ground_counts[p] > 0
            {
                pass.set_pipeline(&ground.pipeline);
                pass.set_bind_group(0, &self.view_bind, &offset);
                pass.set_bind_group(1, &ground.bind, &[]);
                if let Some(m) = &ground.meshes {
                    pass.set_bind_group(2, m.bind(v), &[]);
                } else if let Some((_, empty)) = &ground.no_meshes {
                    pass.set_bind_group(2, empty, &[]);
                }
                // 0 the whole ground's pipeline, 1 a fading piece's, 2 the stand-in's (V92).
                let mut using = 0;
                // T18: a join's ground, the maps' own or the stand-in (F97), each counted and each
                // left out under its switch.
                let is_join = |piece: u32| piece != STAND_IN && self.first_join.is_some_and(|f| piece >= f);
                let off = self.parts_off;
                for (key, part) in gv.parts.iter().filter(|(_, p)| p.count > 0) {
                    let join = is_join(key.0);
                    let stand_in = key.0 == STAND_IN;
                    if (join && off.joins_ground) || (stand_in && off.stand_in) || (!join && !stand_in && off.maps_ground) {
                        continue;
                    }
                    // How much of its piece is shown, as the instance (V92). The stand-in's number
                    // is the last, so it is drawn after every piece, behind them.
                    let fade = ground.fade_instance(key.0);
                    let wants = match (&ground.cover, key.0 == STAND_IN) {
                        (Some(c), true) => {
                            if using != 2 {
                                pass.set_pipeline(&c.pipeline);
                                pass.set_bind_group(3, &c.bind, &[]);
                            }
                            2
                        }
                        _ => usize::from(fade != 0),
                    };
                    if wants != using && wants != 2 {
                        pass.set_pipeline(if wants == 1 { &ground.fading } else { &ground.pipeline });
                    }
                    using = wants;
                    pass.set_index_buffer(part.buffer.slice(..), wgpu::IndexFormat::Uint32);
                    for &(page, first, count) in &part.runs {
                        pass.set_vertex_buffer(0, ground.pages[page as usize].slice(..));
                        pass.draw_indexed(first..first + count, 0, fade..fade + 1);
                        drawn.draws += 1;
                        let part = match (join, stand_in) {
                            (true, _) => &mut drawn.parts.joins_ground,
                            (_, true) => &mut drawn.parts.stand_in,
                            _ => &mut drawn.parts.maps_ground,
                        };
                        part.add((count / 3) as usize);
                        drawn.triangles[v] += (count / 3) as usize;
                    }
                }
            }
            // The models: the opaque runs of every batch, then the translucent ones over them —
            // those that write depth first, then those that leave it alone (V107), which can hide
            // nothing and so must come after whatever is behind them: the prop's spinning disc.
            for (blended, writes) in [(false, true), (true, true), (true, false)] {
                let late = |r: &Range| r.blended == blended && (!blended || self.materials[r.material].pipeline.depth_write == writes);
                let mut current: Option<PipelineKey> = None;
                let mut bound: Option<usize> = None;
                for batch in mine.iter().filter(|b| b.ghost == 0) {
                    let model = &self.models[batch.model];
                    let ranges = model.group(batch.group);
                    if !ranges.iter().any(late) {
                        continue;
                    }
                    pass.set_vertex_buffer(0, model.vertices.slice(..));
                    // The batch's own copies, from the start of the buffer slice: WebGL2 has no
                    // first instance to draw from.
                    pass.set_vertex_buffer(1, self.instances.slice(batch.first as u64 * stride..(batch.first + batch.count) as u64 * stride));
                    for r in ranges.iter().filter(|r| late(r)) {
                        let material = &self.materials[r.material];
                        if current != Some(material.pipeline) {
                            pass.set_pipeline(&self.pipelines[&material.pipeline]);
                            pass.set_bind_group(0, &self.view_bind, &offset);
                            current = Some(material.pipeline);
                            self.note_drawn(material.pipeline.bit(), || material.pipeline.name(), drawn);
                        }
                        if bound != Some(r.material) {
                            pass.set_bind_group(1, self.big_screens.bind(r.material, v).unwrap_or(&material.bind), &[]);
                            bound = Some(r.material);
                        }
                        pass.draw(r.start..r.start + r.count, 0..batch.count);
                        drawn.draws += 1;
                        drawn.triangles[v] += (r.count / 3 * batch.count) as usize;
                        let plant = self.plant_models.contains(&batch.model);
                        if plant {
                            drawn.parts.plants.add((r.count / 3 * batch.count) as usize);
                        }
                        if let Some((rest, key)) = &material.rest {
                            self.note_drawn(key.bit(), || key.name(), drawn);
                            pass.set_pipeline(&self.pipelines[key]);
                            pass.set_bind_group(0, &self.view_bind, &offset);
                            pass.set_bind_group(1, rest, &[]);
                            (current, bound) = (Some(*key), None);
                            pass.draw(r.start..r.start + r.count, 0..batch.count);
                            drawn.draws += 1;
                            if plant {
                                drawn.parts.plants.add((r.count / 3 * batch.count) as usize);
                            }
                        }
                    }
                }
            }
            // The see-through copies last, over everything else in the view: every run of each,
            // its solid ones first, at its alpha as the blend constant.
            let mut current: Option<PipelineKey> = None;
            let mut bound: Option<usize> = None;
            for batch in mine.iter().filter(|b| b.ghost != 0) {
                let model = &self.models[batch.model];
                let alpha = f32::from_bits(batch.ghost) as f64;
                pass.set_blend_constant(wgpu::Color { r: alpha, g: alpha, b: alpha, a: alpha });
                pass.set_vertex_buffer(0, model.vertices.slice(..));
                pass.set_vertex_buffer(1, self.instances.slice(batch.first as u64 * stride..(batch.first + batch.count) as u64 * stride));
                for r in model.group(batch.group) {
                    let material = &self.materials[r.material];
                    let key = PipelineKey { ghost: true, ..material.pipeline };
                    if current != Some(key) {
                        pass.set_pipeline(&self.pipelines[&key]);
                        pass.set_bind_group(0, &self.view_bind, &offset);
                        current = Some(key);
                        self.note_drawn(key.bit(), || key.name(), drawn);
                    }
                    if bound != Some(r.material) {
                        pass.set_bind_group(1, self.big_screens.bind(r.material, v).unwrap_or(&material.bind), &[]);
                        bound = Some(r.material);
                    }
                    pass.draw(r.start..r.start + r.count, 0..batch.count);
                    drawn.draws += 1;
                    drawn.triangles[v] += (r.count / 3 * batch.count) as usize;
                    let plant = self.plant_models.contains(&batch.model);
                    if plant {
                        drawn.parts.plants.add((r.count / 3 * batch.count) as usize);
                    }
                    if let Some((rest, key)) = &material.rest {
                        let key = PipelineKey { ghost: true, ..*key };
                        self.note_drawn(key.bit(), || key.name(), drawn);
                        pass.set_pipeline(&self.pipelines[&key]);
                        pass.set_bind_group(0, &self.view_bind, &offset);
                        pass.set_bind_group(1, rest, &[]);
                        (current, bound) = (Some(key), None);
                        pass.draw(r.start..r.start + r.count, 0..batch.count);
                        drawn.draws += 1;
                        if plant {
                            drawn.parts.plants.add((r.count / 3 * batch.count) as usize);
                        }
                    }
                }
            }
            // The particles and the glows are the view's own, not a copy's.
            if copy.is_some() || self.over {
                continue;
            }
            // The particles, over the models (P58).
            if let Some(particles) = &self.particles
                && particles.draw(pass, &self.view_bind, &offset)
            {
                drawn.draws += 1;
                self.note_drawn(12, || "particles".to_string(), drawn);
            }
            // The start zones' and markers' glows, over the particles (V51).
            if let Some(glows) = &self.glows {
                let draws = glows.draw(pass, &self.view_bind, &offset, v);
                if draws > 0 {
                    self.note_drawn(13, || "glows".to_string(), drawn);
                }
                drawn.draws += draws;
            }
        }
    }
}

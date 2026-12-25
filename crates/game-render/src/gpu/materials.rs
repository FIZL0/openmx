//! Materials, their samplers and the mesh pipelines they are drawn with.

use super::*;

/// [`MaterialUniform::coverage`]'s bit for an additive material.
pub(super) const ADDITIVE: u32 = 2;
/// Its bit for a material that is not blended, whose texels' alpha is no part of the picture: it
/// writes 1, so that only a big screen ([`BIG_SCREEN`]) leaves less in the views' alpha.
pub(super) const SOLID: u32 = 4;
/// Its bit for a big screen's material, not blended either, which writes alpha 0: the next picture leaves it out (F127).
pub(super) const BIG_SCREEN: u32 = 8;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct MaterialUniform {
    pub(super) constant: [f32; 4],
    pub(super) cutoff: f32,
    pub(super) shading: u32,
    /// 1 for [`Surface::keep_coverage`]: the texture's levels keep the coverage (V58), and the
    /// shader reads two of them dithered (V85). Bit 2 for an additive material: the shader weighs
    /// its colour by the texel's alpha itself (V127), so that a see-through copy's blend constant
    /// weighs that again rather than in its place.
    pub(super) coverage: u32,
    /// Texels at or over this alpha are not drawn: the half of a material whose failing texels are
    /// drawn apart from its passing ones ([`GpuMaterial::rest`]).
    pub(super) below: f32,
    /// [`lod_uniform`]: the level of its texture the original reads at a depth, which the shader
    /// reads no sharper than (B101a).
    pub(super) lod: [f32; 4],
    /// A plant's ([`Shading::Plant`], shading 3): the scene's `EcoDiffuseScale` in `rgb`, its
    /// `EcoAmbientScale` going in `constant`'s (B149) and its clamp in `constant`'s alpha (B179).
    pub(super) diffuse: [f32; 4],
}

/// [`MaterialUniform::lod`] of a material's [`TextureLod`]: its levels (0: no floor), `K / 16`,
/// `2^L`, and bit 1 for the nearest level, bit 2 for the level fixed at `K / 16`. A cut-out that keeps
/// its coverage reads its own levels (V58, V85) and takes none.
/// `over` is how many of the texture's largest levels a phone's [`TEXTURE_CAP`] left out
/// ([`upload_model_mips`]): the shader counts the original's level from the full size.
/// `up` is how many times a replaced texture halves to the disc's size ([`Assets::upscaled`], B104):
/// bits 6-9, so the original's level, counted on the disc's size, reads that many levels down.
/// One read at its full size alone ([`full_size_only`], B150) takes [`FULL_SIZE`], `over` and `up`.
pub(super) fn lod_uniform(s: &Surface, over: u32, up: u32) -> [f32; 4] {
    let l = s.lod;
    if full_size_only(s) {
        return [0.0, 0.0, 0.0, (FULL_SIZE | over.min(15) << 2 | up.min(15) << 6) as f32];
    }
    if !l.reads_levels() || s.keep_coverage {
        return [0.0; 4];
    }
    let flags = l.nearest as u32 | (l.fixed as u32) << 1 | over.min(15) << 2 | up.min(15) << 6;
    [l.levels as f32, l.k as f32 / 16.0, (1u32 << l.l.min(3)) as f32, flags as f32]
}

/// How a material lays its pixels over the frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum Blend {
    Opaque,
    Alpha,
    Add,
}

/// What picks a pipeline for a material.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) struct PipelineKey {
    pub(super) blend: Blend,
    pub(super) depth_write: bool,
    /// Drawn see-through at the pass's blend constant, whatever its own blend ([`Actor::alpha`]).
    pub(super) ghost: bool,
}

impl PipelineKey {
    /// Its bit among the pipelines drawn with (P377): 12 kinds.
    pub(super) fn bit(self) -> u32 {
        self.blend as u32 * 4 + u32::from(self.depth_write) * 2 + u32::from(self.ghost)
    }

    /// As a log line names it: `alpha, no depth, ghost`.
    pub(super) fn name(self) -> String {
        let blend = match self.blend {
            Blend::Opaque => "opaque",
            Blend::Alpha => "alpha",
            Blend::Add => "additive",
        };
        format!("{blend}{}{}", if self.depth_write { "" } else { ", no depth" }, if self.ghost { ", ghost" } else { "" })
    }
}

/// What makes two materials one material on the GPU.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) struct MaterialKey {
    pub(super) texture: Option<usize>,
    pub(super) shading: (u8, [u32; 7]),
    pub(super) cutoff: u8,
    pub(super) depth_cutoff: u8,
    pub(super) pipeline: PipelineKey,
    /// Clamped at the texture's edges along u and v rather than repeated.
    pub(super) clamp: [bool; 2],
    pub(super) keep_coverage: bool,
    pub(super) lod: crate::scene::TextureLod,
    pub(super) big_screen: bool,
}

impl MaterialKey {
    pub(super) fn of(texture: Option<usize>, s: &Surface) -> MaterialKey {
        let shading = match s.shading {
            Shading::Diffuse => (0, [0; 7]),
            Shading::Prelit => (1, [0; 7]),
            Shading::Constant(c) => (2, [c[0], c[1], c[2], c[3], 0.0, 0.0, 0.0].map(f32::to_bits)),
            Shading::Plant { ambient: a, diffuse: d, top } => (3, [a[0], a[1], a[2], d[0], d[1], d[2], top].map(f32::to_bits)),
        };
        let blend = match (s.blend, s.additive) {
            (false, _) => Blend::Opaque,
            (true, false) => Blend::Alpha,
            (true, true) => Blend::Add,
        };
        MaterialKey {
            texture,
            shading,
            cutoff: s.cutoff,
            depth_cutoff: s.depth_cutoff,
            pipeline: PipelineKey {
                blend,
                depth_write: s.depth_write,
                ghost: false,
            },
            clamp: s.clamp,
            keep_coverage: s.keep_coverage,
            lod: s.lod,
            big_screen: s.big_screen,
        }
    }
}

pub(super) struct GpuMaterial {
    pub(super) bind: wgpu::BindGroup,
    pub(super) pipeline: PipelineKey,
    /// A material whose texels under [`Surface::depth_cutoff`] are drawn without writing depth
    /// (V54): those texels, drawn again after the rest with depth writes off. The draw before only
    /// draws the texels that pass.
    pub(super) rest: Option<(wgpu::BindGroup, PipelineKey)>,
    /// What its bind groups were made of, to make them again under another anisotropy (V83); `None`
    /// for a dropped material's blank.
    pub(super) source: Option<MaterialSource>,
    /// What it was made of, to make it again over a reloaded texture (V86).
    pub(super) surface: Surface,
}

/// A material's texture, its sampler and its uniforms ([`GpuMaterial::rest`]'s second, if any), and
/// the anisotropy its bind groups were made with.
pub(super) struct MaterialSource {
    pub(super) view: wgpu::TextureView,
    pub(super) sampler: SamplerKey,
    pub(super) solid: wgpu::Buffer,
    pub(super) rest: Option<wgpu::Buffer>,
    pub(super) anisotropy: u16,
}

/// A textured sampler (V83): clamped at the texture's edges along u and v rather than repeated, and
/// reading one mip level rather than a mix of two.
pub(super) type SamplerKey = ([bool; 2], bool);
/// The plain repeating, trilinear one: most materials' and the ground's.
pub(super) const REPEAT: SamplerKey = ([false; 2], false);
/// Clamped both ways and trilinear: the ground's roads' and ruts' targets (V91), read nearly edge-on
/// down a road as the ground is.
pub(super) const CLAMPED: SamplerKey = ([true; 2], false);

/// A textured sampler under `anisotropy` (V83). One reading a single mip level is never anisotropic:
/// wgpu filters anisotropically only with every filter linear.
pub(super) fn texture_sampler(device: &wgpu::Device, (clamp, nearest): SamplerKey, anisotropy: u16) -> wgpu::Sampler {
    let mode = |on: bool| if on { wgpu::AddressMode::ClampToEdge } else { wgpu::AddressMode::Repeat };
    device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("textured"),
        address_mode_u: mode(clamp[0]),
        address_mode_v: mode(clamp[1]),
        address_mode_w: wgpu::AddressMode::Repeat,
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        mipmap_filter: if nearest { wgpu::MipmapFilterMode::Nearest } else { wgpu::MipmapFilterMode::Linear },
        anisotropy_clamp: if nearest { 1 } else { anisotropy },
        ..Default::default()
    })
}

impl Renderer {
    /// A material bind group with no texture of its own, for a dropped material's place.
    pub(super) fn blank_material(&self) -> wgpu::BindGroup {
        let uniform = MaterialUniform { constant: [128.0; 4], cutoff: 0.0, shading: 0, coverage: 0, below: 256.0, lod: [0.0; 4], diffuse: [0.0; 4] };
        let buffer = self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("dropped material"),
            contents: bytemuck::bytes_of(&uniform),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("dropped material"),
            layout: &self.material_layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: buffer.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&self.white) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&self.sampler) },
            ],
        })
    }

    /// How far every model's and the ground's textures are filtered anisotropically from now on
    /// (V83's Texture Filtering): 1 is off, up to [`ANISOTROPY_MAX`], and no more than this device
    /// does. Every sampler is made again and every bind group holding one with it, so it takes the
    /// next frame; the same value again does nothing.
    pub fn set_anisotropy(&mut self, anisotropy: u16) {
        let anisotropy = anisotropy.clamp(1, self.anisotropy_most);
        if anisotropy == self.anisotropy {
            return;
        }
        self.anisotropy = anisotropy;
        let keys: Vec<SamplerKey> = self.samplers.keys().copied().collect();
        for key in keys {
            let sampler = texture_sampler(&self.device, key, anisotropy);
            self.samplers.insert(key, sampler);
        }
        for i in 0..self.materials.len() {
            let Some(source) = &self.materials[i].source else { continue };
            let bind = self.material_bind(source, &source.solid);
            let rest = source.rest.as_ref().map(|b| self.material_bind(source, b));
            let m = &mut self.materials[i];
            m.bind = bind;
            if let (Some(r), Some(b)) = (&mut m.rest, rest) {
                r.0 = b;
            }
            if let Some(s) = &mut m.source {
                s.anisotropy = anisotropy;
            }
        }
        self.rebind_frames();
        if let Some(g) = &self.ground {
            let views = g.paged.as_ref().map_or_else(|| g.textures.clone(), |p| p.warm_views(&g.textures));
            let bind = self.ground_bind(&g.layout, &g.shadow, &views);
            let g = self.ground.as_mut().expect("just read");
            g.bind = bind;
            g.anisotropy = anisotropy;
            if let Some(m) = &mut g.meshes {
                m.set_sampler(&self.device, &self.samplers[&CLAMPED], anisotropy);
            }
        }
    }

    /// The anisotropy the textured samplers filter with now ([`Renderer::set_anisotropy`]), and the
    /// most this device does.
    pub fn anisotropy(&self) -> (u16, u16) {
        (self.anisotropy, self.anisotropy_most)
    }

    /// The anisotropy each live material's bind groups and the ground's were last made with, the
    /// ground's after them if there is one and then each of its roads' near targets' (V91): what a
    /// test reads to see a change reach every one of them. A material reading one mip level is listed
    /// as 1, since its sampler can filter no other way.
    pub fn bound_anisotropy(&self) -> Vec<u16> {
        let materials = self.materials.iter().filter_map(|m| m.source.as_ref()).map(|s| if s.sampler.1 { 1 } else { s.anisotropy });
        let ground = self.ground.as_ref().map(|g| g.anisotropy);
        let meshes = self.ground.iter().filter_map(|g| g.meshes.as_ref()).flat_map(|m| m.bound_anisotropy());
        materials.chain(ground).chain(meshes).collect()
    }

    pub(super) fn material(&mut self, assets: &Assets, texture: Option<usize>, surface: &Surface) -> usize {
        let texture = texture.filter(|&t| t < assets.textures.len());
        let key = MaterialKey::of(texture, surface);
        if let Some(&id) = self.material_ids.get(&key) {
            return id;
        }
        let made = self.make_material(assets, texture, surface);
        self.materials.push(made);
        let id = self.materials.len() - 1;
        self.material_ids.insert(key, id);
        self.animate_material(assets, id, texture, surface);
        id
    }

    /// Upload textures `at` of the assets again, and their levels, and repaint every material that
    /// draws one (V86: [`Assets::replace_keyed`] put a changed replacement in their place mid-ride).
    /// A texture not uploaded yet is left to its first use, which reads the new one.
    pub fn reload_textures(&mut self, assets: &Assets, at: &[usize]) {
        if at.is_empty() {
            return;
        }
        self.textures.retain(|&(t, _), _| !at.contains(&t));
        // Levels the thread made, or is making, of the old ones are not uploaded (B62).
        if self.mips_off.asked.iter().any(|(t, _)| at.contains(t)) {
            self.mips_off = MipsOff::default();
        }
        let mut redo: Vec<(usize, usize)> =
            self.material_ids.iter().filter_map(|(k, &id)| k.texture.filter(|t| at.contains(t)).map(|t| (id, t))).collect();
        redo.sort_unstable();
        for (id, t) in redo {
            let surface = self.materials[id].surface;
            self.materials[id] = self.make_material(assets, Some(t), &surface);
            self.animate_material(assets, id, Some(t), &surface);
        }
        self.reload_frames(assets, at);
    }

    /// A material's bind groups and pipelines, its texture uploaded if it is not yet.
    pub(super) fn make_material(&mut self, assets: &Assets, texture: Option<usize>, surface: &Surface) -> GpuMaterial {
        let key = MaterialKey::of(texture, surface);
        let keep = mip_keep(surface);
        let over = texture.and_then(|t| assets.textures.get(t)).map_or(0, |t| {
            let cap = TEXTURE_CAP.load(std::sync::atomic::Ordering::Relaxed) as usize;
            let (mut side, mut over) = (t.width.max(t.height).max(1), 0);
            while cap > 0 && side > cap && side > 1 {
                (side, over) = (side / 2, over + 1);
            }
            over
        });
        let view = match texture {
            Some(t) => self
                .textures
                .entry((t, keep))
                .or_insert_with(|| upload_model_mips(&self.device, &self.queue, &Mips::of_assets(assets, t, keep)))
                .clone(),
            None => self.white.clone(),
        };
        let (constant, diffuse) = match surface.shading {
            Shading::Constant(c) => (c, [0.0; 4]),
            Shading::Plant { ambient: a, diffuse: d, top } => ([a[0], a[1], a[2], top], [d[0], d[1], d[2], 1.0]),
            _ => ([128.0; 4], [0.0; 4]),
        };
        let split = surface.depth_write && surface.depth_cutoff > surface.cutoff;
        // A kept coverage's texels pass or fail by the material's test as they are uploaded, and are
        // drawn from half of the filtered alpha (V80).
        let uniform = |cutoff: u8, below: f32| MaterialUniform {
            constant,
            cutoff: if keep > SOLID_MIPS { KEEP_EDGE as f32 } else { cutoff as f32 },
            shading: key.shading.0 as u32,
            coverage: key.keep_coverage as u32
                | match key.pipeline.blend {
                    Blend::Add => ADDITIVE,
                    Blend::Opaque if key.big_screen => BIG_SCREEN,
                    Blend::Opaque => SOLID,
                    Blend::Alpha => 0,
                },
            below,
            lod: lod_uniform(surface, over, texture.map_or(0, |t| assets.upscaled(t))),
            diffuse,
        };
        let buffer = |uniform: MaterialUniform| {
            self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("material"),
                contents: bytemuck::bytes_of(&uniform),
                usage: wgpu::BufferUsages::UNIFORM,
            })
        };
        let (solid, rest) = match split {
            true => (
                buffer(uniform(surface.depth_cutoff, 256.0)),
                Some(buffer(uniform(surface.cutoff, surface.depth_cutoff as f32))),
            ),
            false => (buffer(uniform(surface.cutoff, 256.0)), None),
        };
        // The few materials that clamp (palm fronds, bark, cut-outs) get a sampler of their own;
        // everything else shares the repeating one.
        // A cut-out that keeps its coverage (leaves, V58) reads one level a pixel, not a mix of two:
        // each level covers what the full size does, but two mixed (a fine level's thin twigs with
        // a coarse level's broad, fainter ones) fall under the cutoff between them. The shader picks
        // the level itself, dithered between the two about the pixel's own (V85).
        let sampler = (key.clamp, key.keep_coverage);
        let anisotropy = self.anisotropy;
        self.samplers.entry(sampler).or_insert_with(|| texture_sampler(&self.device, sampler, anisotropy));
        let source = MaterialSource { view, sampler, solid, rest, anisotropy };
        let rest = source.rest.as_ref().map(|b| (self.material_bind(&source, b), PipelineKey { depth_write: false, ..key.pipeline }));
        let bind = self.material_bind(&source, &source.solid);
        for pipeline in std::iter::once(key.pipeline).chain(rest.as_ref().map(|r| r.1)) {
            self.pipeline(pipeline);
            self.pipeline(PipelineKey { ghost: true, ..pipeline });
        }
        GpuMaterial {
            bind,
            pipeline: key.pipeline,
            rest,
            source: Some(source),
            surface: *surface,
        }
    }

    /// A material's bind group: its texture and sampler, and `buffer`'s uniforms.
    pub(super) fn material_bind(&self, source: &MaterialSource, buffer: &wgpu::Buffer) -> wgpu::BindGroup {
        self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("material"),
            layout: &self.material_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&source.view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&self.samplers[&source.sampler]),
                },
            ],
        })
    }

    pub(super) fn pipeline(&mut self, key: PipelineKey) {
        if self.pipelines.contains_key(&key) {
            return;
        }
        let _watch = self.watched("a mesh pipeline");
        // A ghost lays every material at the pass's blend constant: over what is behind it, or added
        // to it at that share for an additive one.
        let constant = |dst_factor| wgpu::BlendState {
            color: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::Constant,
                dst_factor,
                operation: wgpu::BlendOperation::Add,
            },
            alpha: wgpu::BlendComponent::OVER,
        };
        let blend = match key.blend {
            _ if key.ghost && key.blend == Blend::Add => Some(constant(wgpu::BlendFactor::One)),
            _ if key.ghost => Some(constant(wgpu::BlendFactor::OneMinusConstant)),
            Blend::Opaque => None,
            Blend::Alpha => Some(wgpu::BlendState::ALPHA_BLENDING),
            // The shader has weighed the colour by its alpha already ([`ADDITIVE`]).
            Blend::Add => Some(wgpu::BlendState {
                color: wgpu::BlendComponent {
                    src_factor: wgpu::BlendFactor::One,
                    dst_factor: wgpu::BlendFactor::One,
                    operation: wgpu::BlendOperation::Add,
                },
                alpha: wgpu::BlendComponent::OVER,
            }),
        };
        let pipeline = self.device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("mesh"),
            layout: Some(&self.mesh_layout),
            vertex: wgpu::VertexState {
                module: &self.mesh_module,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[
                    Some(wgpu::VertexBufferLayout {
                        array_stride: std::mem::size_of::<MeshVertex>() as u64,
                        step_mode: wgpu::VertexStepMode::Vertex,
                        attributes: &wgpu::vertex_attr_array![
                            0 => Float32x3, 1 => Float32x3, 2 => Float32x2, 3 => Unorm8x4, 4 => Uint32
                        ],
                    }),
                    Some(wgpu::VertexBufferLayout {
                        array_stride: std::mem::size_of::<InstanceRaw>() as u64,
                        step_mode: wgpu::VertexStepMode::Instance,
                        attributes: &wgpu::vertex_attr_array![
                            5 => Float32x4, 6 => Float32x4, 7 => Float32x4, 8 => Float32x4, 9 => Uint32x2, 10 => Float32
                        ],
                    }),
                ],
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: Some(depth_state(key.depth_write, wgpu::CompareFunction::Greater)),
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &self.mesh_module,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: self.format,
                    blend,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        self.pipelines.insert(key, pipeline);
    }

    /// Draw one triangle into a pixel of `target` with every model pipeline, the particles' and the
    /// glows' (P377), for a warm frame after [`Renderer::render`]: a ride's put-back ghost, first
    /// glow or first particle is then not that pipeline's first draw. Its picture is not kept.
    pub fn warm_pipelines(&mut self, target: &Target) {
        let triangle = 3 * std::mem::size_of::<MeshVertex>() as u64;
        let depth = self.depth_for(target.size);
        let (Some(model), Some(material)) = (self.models.iter().find(|m| m.vertices.size() >= triangle), self.materials.first()) else {
            return;
        };
        let mut keys: Vec<PipelineKey> = self.pipelines.keys().copied().collect();
        keys.sort_by_key(|k| k.bit());
        let mut encoder = self.device.create_command_encoder(&Default::default());
        {
            let mut pass = begin_pass(&mut encoder, target.view, &depth, "warm", None);
            pass.set_scissor_rect(0, 0, 1, 1);
            pass.set_blend_constant(wgpu::Color::WHITE);
            let offset = [0];
            for key in keys {
                pass.set_pipeline(&self.pipelines[&key]);
                pass.set_bind_group(0, &self.view_bind, &offset);
                pass.set_bind_group(1, &material.bind, &[]);
                pass.set_vertex_buffer(0, model.vertices.slice(..triangle));
                pass.set_vertex_buffer(1, self.instances.slice(..std::mem::size_of::<InstanceRaw>() as u64));
                pass.draw(0..3, 0..1);
                self.drawn_kinds.fetch_or(1 << key.bit(), std::sync::atomic::Ordering::Relaxed);
            }
            if let Some(particles) = &self.particles {
                particles.warm(&mut pass, &self.view_bind, &offset);
                self.drawn_kinds.fetch_or(1 << 12, std::sync::atomic::Ordering::Relaxed);
            }
            if let Some(glows) = &self.glows {
                glows.warm(&mut pass, &self.view_bind, &offset);
                self.drawn_kinds.fetch_or(1 << 13, std::sync::atomic::Ordering::Relaxed);
            }
        }
        self.queue.submit([encoder.finish()]);
    }
}

//! The skies: the frame's pair, each view's own, and the views' lights.

use super::*;

/// The sky's six faces as one array texture; a black one-texel cube where there is no sky.
pub(super) fn sky_faces(device: &wgpu::Device, queue: &wgpu::Queue, sky: Option<&Sky>) -> wgpu::TextureView {
    let (w, h) = sky
        .and_then(|s| s.faces.first())
        .map_or((1, 1), |f| (f.width.max(1) as u32, f.height.max(1) as u32));
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("sky"),
        size: wgpu::Extent3d {
            width: w,
            height: h,
            depth_or_array_layers: array_layers(6, w, h),
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    for face in 0..6u32 {
        // A face of another size is resampled to the first's, nearest; the disc's are all one size.
        let px: Vec<u8> = match sky.and_then(|s| s.faces.get(face as usize)) {
            Some(f) if f.width > 0 && f.height > 0 => (0..h as usize)
                .flat_map(|y| {
                    (0..w as usize).flat_map(move |x| {
                        let (sx, sy) = (x * f.width / w as usize, y * f.height / h as usize);
                        let at = (sy * f.width + sx) * 4;
                        [f.rgba[at], f.rgba[at + 1], f.rgba[at + 2], 255]
                    })
                })
                .collect(),
            _ => vec![0; (w * h * 4) as usize],
        };
        write_layer(queue, &texture, 0, face, (w, h), 4, &px);
    }
    texture.create_view(&wgpu::TextureViewDescriptor {
        dimension: Some(wgpu::TextureViewDimension::D2Array),
        ..Default::default()
    })
}

/// A view's own two skies (P142): which of [`Renderer::set_view_skies`]' numbers, whether each is a
/// sky, the second's share, and the bind group of both with the uniform saying it.
pub(super) struct ViewSky {
    pub(super) keys: [usize; 2],
    pub(super) has: [bool; 2],
    pub(super) share: f32,
    pub(super) mix: wgpu::Buffer,
    pub(super) bind: wgpu::BindGroup,
}

/// The two skies the backdrop crossfades between (MD26), and the uniform saying how far.
pub(super) fn sky_bind_group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    sampler: &wgpu::Sampler,
    faces: &[wgpu::TextureView; 2],
    mix: &wgpu::Buffer,
) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("sky"),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(&faces[0]),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::Sampler(sampler),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: wgpu::BindingResource::TextureView(&faces[1]),
            },
            wgpu::BindGroupEntry {
                binding: 3,
                resource: mix.as_entire_binding(),
            },
        ],
    })
}

impl Renderer {
    /// The sky behind every view, or none: the fog's colour instead.
    pub fn set_sky(&mut self, sky: Option<&Sky>) {
        let has = sky.is_some_and(|s| s.faces.len() >= 6);
        let view = sky_faces(&self.device, &self.queue, sky.filter(|_| has));
        self.put_skies([view.clone(), view], [has; 2]);
        self.set_sky_mix(0.0);
    }

    /// Two skies to crossfade between (MD26), a combined world's across a join: `a` shown alone until
    /// [`Renderer::set_sky_mix`] gives `b` a share. A missing one is the fog's colour, as with
    /// [`Renderer::set_sky`].
    pub fn set_skies(&mut self, a: Option<&Sky>, b: Option<&Sky>) {
        let has = [a, b].map(|s| s.is_some_and(|s| s.faces.len() >= 6));
        let views = [sky_faces(&self.device, &self.queue, a.filter(|_| has[0])), sky_faces(&self.device, &self.queue, b.filter(|_| has[1]))];
        self.put_skies(views, has);
    }

    /// How much of the second sky [`Renderer::set_skies`] gave shows, 0 (none) to 1 (all of it): a
    /// uniform's worth, cheap to set every frame.
    pub fn set_sky_mix(&mut self, share: f32) {
        self.sky_share = share.clamp(0.0, 1.0);
        let has = self.sky_has.map(|h| if h { 1.0f32 } else { 0.0 });
        self.queue.write_buffer(&self.sky_mix, 0, bytemuck::cast_slice(&[self.sky_share, has[0], has[1], 0.0]));
    }

    pub(super) fn put_skies(&mut self, views: [wgpu::TextureView; 2], has: [bool; 2]) {
        self.has_sky = has[0] || has[1];
        self.sky_has = has;
        self.sky_bind = sky_bind_group(&self.device, &self.sky_layout, &self.clamp_sampler, &views, &self.sky_mix);
        self.set_sky_mix(self.sky_share);
    }

    /// A view's own two skies to crossfade between (P142), as [`Renderer::set_skies`] gives every view
    /// theirs: each a number the caller keeps for it (a world's map) and the sky, which is uploaded
    /// the first time its number is seen and never again, so views moving between the same maps
    /// only re-bind. `None` puts the view back under the sky every view shares.
    pub fn set_view_skies(&mut self, view: usize, skies: Option<[(usize, Option<&Sky>); 2]>) {
        if self.view_skies.len() <= view {
            self.view_skies.resize_with(view + 1, || None);
        }
        let Some(pair) = skies else {
            self.view_skies[view] = None;
            return;
        };
        for (key, sky) in pair {
            if !self.sky_cubes.contains_key(&key) {
                let has = sky.is_some_and(|s| s.faces.len() >= 6);
                let cube = sky_faces(&self.device, &self.queue, sky.filter(|_| has));
                self.sky_cubes.insert(key, (cube, has));
            }
        }
        let keys = pair.map(|(k, _)| k);
        let cubes = keys.map(|k| self.sky_cubes[&k].clone());
        let (views, has) = ([cubes[0].0.clone(), cubes[1].0.clone()], [cubes[0].1, cubes[1].1]);
        let slot = self.view_skies[view].take();
        let (mix, share) = match slot {
            Some(s) if s.keys == keys => {
                self.view_skies[view] = Some(s);
                return;
            }
            Some(s) => (s.mix, s.share),
            None => {
                let mix = self.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("view sky mix"),
                    size: 16,
                    usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
                (mix, 0.0)
            }
        };
        let bind = sky_bind_group(&self.device, &self.sky_layout, &self.clamp_sampler, &views, &mix);
        self.view_skies[view] = Some(ViewSky { keys, has, share, mix, bind });
        self.set_view_sky_mix(view, share);
    }

    /// How much of the second of a view's own skies shows ([`Renderer::set_view_skies`]), 0 to 1, as
    /// [`Renderer::set_sky_mix`] for the shared pair. A view without its own pair is left alone.
    pub fn set_view_sky_mix(&mut self, view: usize, share: f32) {
        if let Some(Some(s)) = self.view_skies.get_mut(view) {
            s.share = share.clamp(0.0, 1.0);
            let has = s.has.map(|h| if h { 1.0f32 } else { 0.0 });
            self.queue.write_buffer(&s.mix, 0, bytemuck::cast_slice(&[s.share, has[0], has[1], 0.0]));
        }
    }

    /// How many skies the views' own pairs hold uploaded ([`Renderer::set_view_skies`]).
    pub fn view_sky_cubes(&self) -> usize {
        self.sky_cubes.len()
    }

    /// Each view's own light, in the views' order (P142): its sun, ambient and fog, and so where its
    /// far plane is. Views past the end, or all of them with none, take the frame's
    /// [`Scene3::light`].
    pub fn set_view_lights(&mut self, lights: &[Lighting]) {
        self.view_lights.clear();
        self.view_lights.extend_from_slice(lights);
    }

    /// The light view `v` was drawn with, given the frame's own.
    pub fn view_light<'a>(&'a self, v: usize, frame: &'a Lighting) -> &'a Lighting {
        self.view_lights.get(v).unwrap_or(frame)
    }
}

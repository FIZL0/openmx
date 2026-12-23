//! What is laid over the views: the overlay's patches, the sprites, layers and blits.

use super::*;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct PlaceUniform {
    /// Where the image's top left lands in the target, and how many target pixels one of its own is.
    pub(super) origin: [f32; 2],
    pub(super) scale: f32,
    pub(super) _pad: f32,
}

/// A piece of the overlay: over `rect` of the frame, each pixel becomes `under * mul / 255 + add`.
///
/// The HUD and the menus are drawn by the CPU, and everything they do to a pixel — fill it, darken
/// it, mix a colour over it by an alpha, add light to it — is a multiply and an add, so a layer of them
/// is two images: the layer drawn over black (`add`), and over white less over black (`mul`). RGB
/// rows, `rect`'s width across.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Patch {
    pub rect: [u32; 4],
    pub mul: Vec<u8>,
    pub add: Vec<u8>,
}

impl Patch {
    /// The patch a layer makes, from the layer drawn over a black frame and over a white one, both
    /// `width` by `height` and placed at `at` in the frame; `None` where it touched no pixel. Only the
    /// rectangle it touched is kept.
    pub fn of(black: &[u8], white: &[u8], width: usize, height: usize, at: (u32, u32)) -> Option<Patch> {
        // Untouched as a whole, folded rather than stopped at the first touched byte so that it runs
        // a vector at a time (V30): a 4K layer is fifty megabytes to look through.
        let blank = |b: &[u8], w: &[u8]| b.iter().fold(0, |a, &c| a | c) == 0 && w.iter().fold(255, |a, &c| a & c) == 255;
        let (mut x0, mut y0, mut x1, mut y1) = (usize::MAX, usize::MAX, 0, 0);
        for y in 0..height {
            let row = y * width * 3;
            let (b, w) = (&black[row..row + width * 3], &white[row..row + width * 3]);
            if blank(b, w) {
                continue;
            }
            let touched = |x: usize| b[x * 3..x * 3 + 3] != [0; 3] || w[x * 3..x * 3 + 3] != [255; 3];
            // Only what lies outside the columns found so far can widen them.
            let left = x0.min(width);
            if !blank(&b[..left * 3], &w[..left * 3])
                && let Some(f) = (0..left).find(|&x| touched(x))
            {
                x0 = f;
            }
            if !blank(&b[x1 * 3..], &w[x1 * 3..])
                && let Some(l) = (x1..width).rev().find(|&x| touched(x))
            {
                x1 = l + 1;
            }
            (y0, y1) = (y0.min(y), y + 1);
        }
        if x0 >= x1 {
            return None;
        }
        let (w, h) = (x1 - x0, y1 - y0);
        let mut mul = Vec::with_capacity(w * h * 3);
        let mut add = Vec::with_capacity(w * h * 3);
        for y in y0..y1 {
            let row = (y * width + x0) * 3;
            add.extend_from_slice(&black[row..row + w * 3]);
            mul.extend(white[row..row + w * 3].iter().zip(&black[row..row + w * 3]).map(|(&w, &b)| w.saturating_sub(b)));
        }
        Some(Patch {
            rect: [at.0 + x0 as u32, at.1 + y0 as u32, w as u32, h as u32],
            mul,
            add,
        })
    }
}

pub(super) struct Overlay {
    pub(super) size: (u32, u32),
    pub(super) mul: wgpu::Texture,
    pub(super) add: wgpu::Texture,
    pub(super) place: wgpu::Buffer,
    pub(super) bind: wgpu::BindGroup,
    /// What was written last frame, to be put back to "no overlay" first.
    pub(super) last: Vec<[u32; 4]>,
    /// The patches written last frame (V30): the same again — a pause standing still — is left in
    /// the textures rather than written over them, which at 4K was a quarter of a gigabyte a second.
    pub(super) kept: Vec<Patch>,
}

pub(super) struct Blit {
    pub(super) size: (u32, u32),
    pub(super) texture: wgpu::Texture,
    pub(super) place: wgpu::Buffer,
    pub(super) bind: wgpu::BindGroup,
    pub(super) rgba: Vec<u8>,
}

impl Renderer {
    /// The overlay's patches, then the sprites, over the whole frame: the sprites last, as the pause
    /// is one of them and goes over everything, a debug HUD's patch too.
    pub(super) fn draw_overlay(&self, pass: &mut wgpu::RenderPass, target: &Target, frame: &Scene3, sprites: bool, drawn: &mut Drawn) {
        let [x, y, w, h] = target.frame;
        pass.set_viewport(0.0, 0.0, target.size.0 as f32, target.size.1 as f32, 0.0, 1.0);
        pass.set_scissor_rect(x, y, w.min(target.size.0.saturating_sub(x)), h.min(target.size.1.saturating_sub(y)));
        if let Some(overlay) = &self.overlay
            && !frame.overlay.is_empty()
        {
            for pipeline in [&self.overlay_mul, &self.overlay_add] {
                pass.set_pipeline(pipeline);
                pass.set_bind_group(0, &overlay.bind, &[]);
                pass.draw(0..3, 0..1);
                drawn.draws += 1;
            }
        }
        if sprites {
            let [x, y, w, h] = picture_rect(target, self.bleed());
            pass.set_scissor_rect(x, y, w, h);
            drawn.draws += self.sprites.draw(pass);
        }
    }

    /// [`Renderer::bleed`], while it is drawing a frame of its own (not an actor laid over a menu).
    pub(super) fn bleed(&self) -> [u32; 4] {
        if self.over { [0; 4] } else { self.bleed }
    }

    /// `sprites` run on into [`Renderer::bleed`] ([`bleed_out`]); none when there is none.
    pub(super) fn bled_sprites(&self, target: &Target, sprites: &[Sprite]) -> Option<Vec<Sprite>> {
        let bleed = self.bleed();
        if bleed == [0; 4] || sprites.is_empty() {
            return None;
        }
        let s = target.scale.max(1) as f32;
        let frame = (target.frame[2] as f32 / s, target.frame[3] as f32 / s);
        Some(bleed_out(sprites, frame, bleed.map(|b| b as f32 / s)))
    }

    /// Sprites alone on `target`, black round and under them (V30): the front end's menus, which
    /// have no world under them.
    pub fn draw_sprites(&mut self, target: &Target, sprites: &[Sprite]) {
        let place = PlaceUniform {
            origin: [target.frame[0] as f32, target.frame[1] as f32],
            scale: target.scale.max(1) as f32,
            _pad: 0.0,
        };
        let bled = self.bled_sprites(target, sprites);
        let any = self.sprites.prepare(&self.device, &self.queue, &mut self.uploads, place, target.size, bled.as_deref().unwrap_or(sprites));
        let depth = self.depth_for(target.size);
        let mut encoder = self.device.create_command_encoder(&Default::default());
        self.uploads.flush(&self.device, &self.queue, &mut encoder);
        {
            let mut pass = begin_pass(&mut encoder, target.view, &depth, "sprites", None);
            let [x, y, w, h] = picture_rect(target, self.bleed());
            pass.set_scissor_rect(x, y, w, h);
            if any {
                self.sprites.draw(&mut pass);
            }
        }
        self.queue.submit([encoder.finish()]);
    }

    /// The pictures [`Sprite::image`] counts into, uploaded now and kept: the HUD's art.
    pub fn set_images(&mut self, images: &[&Texture]) {
        let _watch = self.watched("the sprites' images");
        self.sprites.set_images(&self.device, &self.queue, &self.clamp_sampler, images);
    }

    /// A [`Layer`] of sprites with its own `images`, for [`Renderer::draw_layer`].
    pub fn layer(&self, images: &[&Texture]) -> Layer {
        let _watch = self.watched("a sprite layer");
        let mut sprites = sprite::Sprites::new(&self.device, &self.queue, self.format, &self.clamp_sampler);
        sprites.set_images(&self.device, &self.queue, &self.clamp_sampler, images);
        Layer { sprites }
    }

    /// Draw `sprites` over what `target` already shows, as [`Renderer::draw_sprites`] does but
    /// without clearing it first (P200).
    pub fn draw_layer(&mut self, layer: &mut Layer, target: &Target, sprites: &[Sprite]) {
        let place = PlaceUniform {
            origin: [target.frame[0] as f32, target.frame[1] as f32],
            scale: target.scale.max(1) as f32,
            _pad: 0.0,
        };
        if !layer.sprites.prepare(&self.device, &self.queue, &mut self.uploads, place, target.size, sprites) {
            return;
        }
        let depth = self.depth_for(target.size);
        let mut encoder = self.device.create_command_encoder(&Default::default());
        self.uploads.flush(&self.device, &self.queue, &mut encoder);
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("layer"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target.view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &depth,
                    depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(0.0), store: wgpu::StoreOp::Discard }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            let [x, y, w, h] = target.frame;
            pass.set_scissor_rect(x, y, w.min(target.size.0.saturating_sub(x)), h.min(target.size.1.saturating_sub(y)));
            layer.sprites.draw(&mut pass);
        }
        self.queue.submit([encoder.finish()]);
    }

    /// Put this frame's overlay patches into the overlay textures, after putting last frame's back.
    pub(super) fn write_overlay(&mut self, target: &Target, patches: &[Patch]) {
        let size = (target.frame[2] / target.scale.max(1), target.frame[3] / target.scale.max(1));
        if patches.is_empty() && self.overlay.as_ref().is_none_or(|o| o.last.is_empty()) {
            return;
        }
        if self.overlay.as_ref().is_none_or(|o| o.size != size) {
            let texture = |label, fill: u8| {
                let t = self.device.create_texture(&wgpu::TextureDescriptor {
                    label: Some(label),
                    size: wgpu::Extent3d {
                        width: size.0.max(1),
                        height: size.1.max(1),
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: wgpu::TextureFormat::Rgba8Unorm,
                    usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                    view_formats: &[],
                });
                let px = vec![fill; (size.0.max(1) * size.1.max(1) * 4) as usize];
                write_layer(&self.queue, &t, 0, 0, (size.0.max(1), size.1.max(1)), 4, &px);
                t
            };
            let (mul, add) = (texture("overlay mul", 255), texture("overlay add", 0));
            let place = self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("overlay place"),
                size: std::mem::size_of::<PlaceUniform>() as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            let bind = self.place_bind(&mul, &add, &place);
            self.overlay = Some(Overlay {
                size,
                mul,
                add,
                place,
                bind,
                last: Vec::new(),
                kept: Vec::new(),
            });
        }
        let overlay = self.overlay.as_mut().expect("made above");
        let place = PlaceUniform {
            origin: [target.frame[0] as f32, target.frame[1] as f32],
            scale: target.scale.max(1) as f32,
            _pad: 0.0,
        };
        self.queue.write_buffer(&overlay.place, 0, bytemuck::bytes_of(&place));
        if overlay.kept.as_slice() == patches {
            return;
        }
        overlay.kept = patches.to_vec();
        let clip = |r: [u32; 4]| {
            let (x, y) = (r[0].min(size.0), r[1].min(size.1));
            [x, y, r[2].min(size.0 - x), r[3].min(size.1 - y)]
        };
        let put = |queue: &wgpu::Queue, t: &wgpu::Texture, r: [u32; 4], px: &[u8]| {
            queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: t,
                    mip_level: 0,
                    origin: wgpu::Origin3d { x: r[0], y: r[1], z: 0 },
                    aspect: wgpu::TextureAspect::All,
                },
                px,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(r[2] * 4),
                    rows_per_image: Some(r[3]),
                },
                wgpu::Extent3d {
                    width: r[2],
                    height: r[3],
                    depth_or_array_layers: 1,
                },
            );
        };
        for r in std::mem::take(&mut overlay.last) {
            let r = clip(r);
            if r[2] == 0 || r[3] == 0 {
                continue;
            }
            let n = (r[2] * r[3] * 4) as usize;
            put(&self.queue, &overlay.mul, r, &vec![255; n]);
            put(&self.queue, &overlay.add, r, &vec![0; n]);
        }
        for p in patches {
            let r = clip(p.rect);
            if r[2] == 0 || r[3] == 0 || p.mul.len() < (p.rect[2] * p.rect[3] * 3) as usize {
                continue;
            }
            let rgba = |px: &[u8]| -> Vec<u8> {
                let mut out = Vec::with_capacity((r[2] * r[3] * 4) as usize);
                for y in 0..r[3] as usize {
                    let row = &px[y * p.rect[2] as usize * 3..][..r[2] as usize * 3];
                    for c in row.chunks_exact(3) {
                        out.extend_from_slice(&[c[0], c[1], c[2], 255]);
                    }
                }
                out
            };
            put(&self.queue, &overlay.mul, r, &rgba(&p.mul));
            put(&self.queue, &overlay.add, r, &rgba(&p.add));
            overlay.last.push(r);
        }
    }

    pub(super) fn place_bind(&self, a: &wgpu::Texture, b: &wgpu::Texture, place: &wgpu::Buffer) -> wgpu::BindGroup {
        let (a, b) = (a.create_view(&Default::default()), b.create_view(&Default::default()));
        self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("place"),
            layout: &self.place_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&a),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&b),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: place.as_entire_binding(),
                },
            ],
        })
    }

    /// Put a frame the CPU drew (RGB rows, `width` by `height`) on `target`, at its frame rectangle
    /// and scale, black round it: the front end's menus, which are drawn in software.
    pub fn blit(&mut self, target: &Target, rgb: &[u8], width: u32, height: u32) {
        if self.blit.as_ref().is_none_or(|b| b.size != (width, height)) {
            let texture = self.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("blit"),
                size: wgpu::Extent3d {
                    width: width.max(1),
                    height: height.max(1),
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            });
            let place = self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("blit place"),
                size: std::mem::size_of::<PlaceUniform>() as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            let bind = self.place_bind(&texture, &texture, &place);
            self.blit = Some(Blit {
                size: (width, height),
                texture,
                place,
                bind,
                rgba: Vec::new(),
            });
        }
        let blit = self.blit.as_mut().expect("made above");
        blit.rgba.clear();
        for c in rgb.chunks_exact(3).take((width * height) as usize) {
            blit.rgba.extend_from_slice(&[c[0], c[1], c[2], 255]);
        }
        if blit.rgba.len() < (width * height * 4) as usize {
            return;
        }
        write_layer(&self.queue, &blit.texture, 0, 0, (width.max(1), height.max(1)), 4, &blit.rgba);
        self.blit_again(target);
    }

    /// Put the frame [`Renderer::blit`] last put on a target on `target` again, without sending it
    /// (V30): a menu standing still at 4K is 33 megabytes a frame less to convert and upload.
    pub fn blit_again(&mut self, target: &Target) {
        let Some(blit) = self.blit.as_ref() else { return };
        let place = PlaceUniform {
            origin: [target.frame[0] as f32, target.frame[1] as f32],
            scale: target.scale.max(1) as f32,
            _pad: 0.0,
        };
        self.queue.write_buffer(&blit.place, 0, bytemuck::bytes_of(&place));
        let mut encoder = self.device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("blit"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target.view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            let [x, y, w, h] = target.frame;
            pass.set_scissor_rect(x, y, w.min(target.size.0 - x.min(target.size.0)), h.min(target.size.1 - y.min(target.size.1)));
            pass.set_pipeline(&self.blit_pipeline);
            pass.set_bind_group(0, &blit.bind, &[]);
            pass.draw(0..3, 0..1);
        }
        self.queue.submit([encoder.finish()]);
    }
}

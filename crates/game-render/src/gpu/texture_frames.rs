//! Animated textures on the GPU (B87): a material whose texture has frames ([`Assets::animation`])
//! gets a material made for each frame, and [`Renderer::set_texture_clock`] puts the frame due into
//! the material's own place. The draws, and every model's ranges, keep the one material id.

use super::{GpuMaterial, PipelineKey, Renderer};
use crate::texture_anim::Animation;
use crate::world::{Assets, Surface};

/// One animated material: its id, a material for each frame, how they play and the frame shown.
pub(super) struct Animated {
    pub(super) id: usize,
    frames: Vec<(wgpu::BindGroup, Option<(wgpu::BindGroup, PipelineKey)>)>,
    /// The frames' own materials, kept to make their bind groups again under another anisotropy.
    sources: Vec<GpuMaterial>,
    animation: Animation,
    shown: usize,
}

impl Renderer {
    /// How many materials play frames now (B87a: for tests that a dropped one keeps none).
    pub fn animated_materials(&self) -> usize {
        self.animated.len()
    }

    /// Show each animated texture's frame due `seconds` into the ride.
    pub fn set_texture_clock(&mut self, seconds: f32) {
        for a in &mut self.animated {
            let frame = a.animation.animator.frame_at(seconds, a.frames.len());
            if frame == a.shown {
                continue;
            }
            let m = &mut self.materials[a.id];
            // A material let go is painted blank and stays so.
            if m.source.is_none() {
                continue;
            }
            let (bind, rest) = &a.frames[frame];
            m.bind = bind.clone();
            m.rest = rest.clone();
            a.shown = frame;
        }
    }

    /// Make material `id`'s frames if its texture is animated, replacing any it had.
    pub(super) fn animate_material(&mut self, assets: &Assets, id: usize, texture: Option<usize>, surface: &Surface) {
        self.animated.retain(|a| a.id != id);
        let Some(animation) = texture.and_then(|t| assets.animation(t)).cloned() else { return };
        if animation.frames.iter().any(|&t| t >= assets.textures.len()) {
            return;
        }
        let first = &self.materials[id];
        let mut frames = vec![(first.bind.clone(), first.rest.clone())];
        let mut sources = Vec::new();
        for &t in &animation.frames[1..] {
            let made = self.make_material(assets, Some(t), surface);
            frames.push((made.bind.clone(), made.rest.clone()));
            sources.push(made);
        }
        self.animated.push(Animated { id, frames, sources, animation, shown: 0 });
    }

    /// Make the frames again of every animated material that shows a texture in `at` (V86: a
    /// replacement changed mid-ride).
    pub(super) fn reload_frames(&mut self, assets: &Assets, at: &[usize]) {
        let redo: Vec<usize> = self.animated.iter().filter(|a| a.animation.frames.iter().any(|t| at.contains(t))).map(|a| a.id).collect();
        for id in redo {
            let (first, surface) = match self.animated.iter().find(|a| a.id == id) {
                Some(a) => (a.animation.frames[0], self.materials[id].surface),
                None => continue,
            };
            if !at.contains(&first) {
                self.materials[id] = self.make_material(assets, Some(first), &surface);
            }
            self.animate_material(assets, id, Some(first), &surface);
        }
    }

    /// The frames' bind groups made again from their sources, under the samplers as they are now.
    pub(super) fn rebind_frames(&mut self) {
        let mut animated = std::mem::take(&mut self.animated);
        for a in &mut animated {
            let first = &self.materials[a.id];
            a.frames[0] = (first.bind.clone(), first.rest.clone());
            for (k, m) in a.sources.iter().enumerate() {
                let Some(source) = &m.source else { continue };
                let bind = self.material_bind(source, &source.solid);
                let rest = match (&m.rest, &source.rest) {
                    (Some((_, key)), Some(b)) => Some((self.material_bind(source, b), *key)),
                    _ => m.rest.clone(),
                };
                a.frames[k + 1] = (bind, rest);
            }
            // The material's place holds frame 0 again, freshly made.
            a.shown = 0;
        }
        self.animated = animated;
    }
}

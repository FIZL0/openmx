//! The props and plants the renderer holds: the scene's, and each owner's.

use super::*;

/// A prop the scene places, as culling needs it.
pub(super) struct Prop {
    pub(super) name: String,
    pub(super) model: Option<Option<usize>>,
    pub(super) at: M4,
    /// Whose it is: [`SCENE`] for the scene's, or what [`Renderer::add_props`] was told (MD15).
    pub(super) owner: u32,
    /// Moved since it was placed (S131's knocked props), or able to be (V132's knockable ones,
    /// [`Renderer::loose_props`]): a mover's shadow, not the baked world map's
    /// ([`crate::shadow::Shadows::All`]).
    pub(super) moved: bool,
}

/// The owner of the scene's own props and grove ([`Renderer::set_scene`]).
pub(super) const SCENE: u32 = u32::MAX;

impl Renderer {
    /// The scene's props, drawn in every frame from now on.
    pub fn set_scene(&mut self, scene: &Scene) {
        self.props = scene
            .models
            .iter()
            .map(|p| Prop {
                name: p.model.clone(),
                model: None,
                at: p.transform(),
                owner: SCENE,
                moved: false,
            })
            .collect();
        self.grove = scene.ecosystem.clone();
        self.groves.clear();
        self.sun.world.generation += 1;
        self.sun.tint = scene.shadow_tint();
    }

    /// Draw the scene's prop `k` (its index in the models [`Renderer::set_scene`] was given) at `at`
    /// from now on: a knocked prop where its body is (S131).
    pub fn move_scene_prop(&mut self, k: usize, at: M4) {
        if let Some(p) = self.props.get_mut(k).filter(|p| p.owner == SCENE) {
            p.at = at;
            if !p.moved {
                p.moved = true;
                self.sun.world.generation += 1;
            }
        }
    }

    /// Let `owner`'s props `ks` (their indices in what [`Renderer::set_scene`] or
    /// [`Renderer::add_props`] was given) cast as movers from now on (V132): a knockable prop casts
    /// its shadow from the load, standing, as it does once struck, and is left out of the baked world
    /// map that it may leave.
    pub fn loose_props(&mut self, owner: u32, ks: &[usize]) {
        let mut changed = false;
        for (k, p) in self.props.iter_mut().filter(|p| p.owner == owner).enumerate() {
            if !p.moved && ks.contains(&k) {
                p.moved = true;
                changed = true;
            }
        }
        if changed {
            self.sun.world.generation += 1;
        }
    }

    /// The owner [`Renderer::set_scene`]'s props go under, for [`Renderer::loose_props`].
    pub const SCENE_PROPS: u32 = SCENE;

    /// Draw `owner`'s prop `k` (its index in the props [`Renderer::add_props`] was given) at `at` from
    /// now on: a world tile's knocked prop where its body is (MD153).
    pub fn move_owned_prop(&mut self, owner: u32, k: usize, at: M4) {
        if let Some(p) = self.props.iter_mut().filter(|p| p.owner == owner).nth(k) {
            p.at = at;
            if !p.moved {
                p.moved = true;
                self.sun.world.generation += 1;
            }
        }
    }

    /// More props drawn in every frame from now on, and a grove, as `owner`'s (MD15: a world tile's,
    /// already moved to where the tile is), until [`Renderer::drop_owner`] lets them go.
    pub fn add_props(&mut self, owner: u32, props: &[crate::scene::Placement], grove: Option<crate::eco::Grove>) {
        let lod = self.grove.as_ref().or(self.groves.first().map(|(_, g)| g)).map(|g| (g.lod, g.foliage));
        self.props.extend(props.iter().map(|p| Prop { name: p.model.clone(), model: None, at: p.transform(), owner, moved: false }));
        self.sun.world.generation += 1;
        if let Some(mut g) = grove {
            if let Some((lod, foliage)) = lod {
                (g.lod, g.foliage) = (lod, foliage);
            }
            self.groves.push((owner, g));
        }
    }

    /// Stop drawing what `owner` added, and let go of its models and textures on the GPU: the
    /// models named, and every material painted with one of the textures. Their places stay, empty,
    /// so every other index still means what it did; a model asked for again is uploaded again.
    pub fn drop_owner(&mut self, owner: u32, models: &[String], textures: std::ops::Range<usize>) {
        self.props.retain(|p| p.owner != owner);
        self.groves.retain(|(o, _)| *o != owner);
        self.sun.world.generation += 1;
        for name in models {
            if let Some(Some(id)) = self.model_ids.remove(name) {
                // Its place stays, so every later model keeps its index; its vertices go.
                let m = &mut self.models[id];
                m.vertices = self.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("dropped model"),
                    size: 4,
                    usage: wgpu::BufferUsages::VERTEX,
                    mapped_at_creation: false,
                });
                m.groups.clear();
            }
        }
        if textures.is_empty() {
            return;
        }
        let gone: Vec<(MaterialKey, usize)> = self
            .material_ids
            .iter()
            .filter(|(k, _)| k.texture.is_some_and(|t| textures.contains(&t)))
            .map(|(k, &id)| (*k, id))
            .collect();
        if !gone.is_empty() {
            // A bind group holds its texture; one painted plain white in its place lets it go.
            let blank = self.blank_material();
            for (key, id) in gone {
                self.animated.retain(|a| a.id != id);
                self.material_ids.remove(&key);
                self.materials[id].bind = blank.clone();
                self.materials[id].rest = None;
                self.materials[id].source = None;
            }
        }
        self.textures.retain(|&(t, _), _| !textures.contains(&t));
    }

    /// Where `owner`'s props are drawn now, in world feet: what a test reads to see a world tile's
    /// props stood at its offset (MD15).
    pub fn props_of(&self, owner: u32) -> Vec<crate::mat::V3> {
        self.props.iter().filter(|p| p.owner == owner).map(|p| p.at.point(crate::mat::V3 { x: 0.0, y: 0.0, z: 0.0 })).collect()
    }

    /// How the scene's plants change from model to picture from now on (P126's Plants switch).
    pub fn set_plant_lod(&mut self, lod: crate::eco::Lod) {
        if let Some(g) = &mut self.grove {
            g.lod = lod;
        }
        for (_, g) in &mut self.groves {
            g.lod = lod;
        }
    }

    /// How every grove's leaves are laid over what is behind them (V57), as [`Renderer::set_plant_lod`].
    pub fn set_plant_foliage(&mut self, foliage: crate::eco::Foliage) {
        if let Some(g) = &mut self.grove {
            g.foliage = foliage;
        }
        for (_, g) in &mut self.groves {
            g.foliage = foliage;
        }
    }

    /// Where props and plants fade out with distance from now on (V92): `[far, band]` in feet, or
    /// none. A streamed world's dressing comes in within its reach, so faded to nothing by its reach
    /// it comes in unseen.
    pub fn set_prop_fade(&mut self, fade: Option<[f32; 2]>) {
        self.prop_fade = fade;
    }
}

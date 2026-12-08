//! Models and their textures going up to the GPU.

use super::*;

/// A run of one model's vertices in one material.
#[derive(Clone, Copy, Debug)]
pub(super) struct Range {
    pub(super) material: usize,
    pub(super) start: u32,
    pub(super) count: u32,
    pub(super) blended: bool,
}

pub(super) struct GpuModel {
    pub(super) vertices: wgpu::Buffer,
    /// Per level of detail, its runs, the opaque ones first.
    pub(super) groups: Vec<Vec<Range>>,
    /// The distances its levels of detail switch at, as the file has them ([`Model::group_for`]).
    pub(super) group_distance: Vec<f32>,
    /// Where the bind pose's palette starts, and how many nodes it has.
    pub(super) bind_palette: u32,
    pub(super) nodes: u32,
    pub(super) radius: f32,
}

impl GpuModel {
    pub(super) fn group(&self, g: usize) -> &[Range] {
        match self.groups.get(g) {
            Some(r) => r,
            None => self.groups.last().map_or(&[], |r| r),
        }
    }
}

/// The most texels a texture's levels are made in a budgeted frame (B62); bigger ones, and every
/// one that keeps its coverage (a billboard's took 17 ms, MD28), are made on [`MipsOff`]'s thread.
/// Only those cut-outs going there left the iPhone's first frame back 2 ms over its budget, the
/// last plain texture begun under it a big one.
pub(super) const MIPS_IN_THE_FRAME: usize = 256 * 256;

/// The thread that makes a budgeted frame's slow textures' levels ([`Mips::of`]), started at the
/// first one asked for (B62), and what it was asked and has made.
#[derive(Default)]
pub(super) struct MipsOff {
    pub(super) worker: Option<(std::sync::mpsc::Sender<(usize, u8, Texture, Option<Arc<Vec<Texture>>>)>, std::sync::mpsc::Receiver<(usize, u8, Mips)>)>,
    pub(super) asked: HashSet<(usize, u8)>,
    pub(super) made: HashMap<(usize, u8), Mips>,
}

impl MipsOff {
    /// Texture `t` of the assets at cutoff `keep`, its levels made by the thread: `Some` once they
    /// are, `None` while it makes them, asking for them the first time. `Err` where no thread can
    /// be had (a browser), for the caller to make them itself.
    pub(super) fn take(&mut self, assets: &Assets, t: usize, keep: u8) -> Result<Option<Mips>, ()> {
        if let Some((_, made)) = &self.worker {
            while let Ok((t, keep, mips)) = made.try_recv() {
                self.made.insert((t, keep), mips);
            }
        }
        if let Some(mips) = self.made.remove(&(t, keep)) {
            self.asked.remove(&(t, keep));
            return Ok(Some(mips));
        }
        if self.asked.contains(&(t, keep)) {
            return Ok(None);
        }
        if cfg!(target_arch = "wasm32") {
            return Err(());
        }
        if self.worker.is_none() {
            let (ask, asked) = std::sync::mpsc::channel::<(usize, u8, Texture, Option<Arc<Vec<Texture>>>)>();
            let (give, made) = std::sync::mpsc::channel();
            // Ends once the renderer drops its end, or lets this thread go (a give-back, a new ride).
            let started = std::thread::Builder::new().name("mips".into()).spawn(move || {
                while let Ok((t, keep, texture, levels)) = asked.recv() {
                    if give.send((t, keep, Mips::of_levels(&texture, keep, levels.as_deref().map(Vec::as_slice)))).is_err() {
                        break;
                    }
                }
            });
            if started.is_err() {
                return Err(());
            }
            self.worker = Some((ask, made));
        }
        let (ask, _) = self.worker.as_ref().expect("started above");
        if ask.send((t, keep, assets.textures[t].clone(), assets.levels(t))).is_err() {
            self.worker = None;
            return Err(());
        }
        self.asked.insert((t, keep));
        Ok(None)
    }
}

/// What a frame under an upload budget has spent of it (P342, B62).
pub(super) struct FrameUploads {
    pub(super) at: Instant,
    pub(super) budget: Option<std::time::Duration>,
    /// Whether anything was uploaded yet: the first upload of a frame always goes, so every frame
    /// brings something back however slow one upload is.
    pub(super) began: bool,
    /// Whether something the frame draws was left for a later frame.
    pub(super) left: bool,
}

impl FrameUploads {
    pub(super) fn spent(&self) -> bool {
        self.began && self.budget.is_some_and(|b| self.at.elapsed() >= b)
    }
}

/// [`Renderer::upload_budget`]'s share of a frame (P342).
pub const LAZY_UPLOADS_A_FRAME: std::time::Duration = std::time::Duration::from_millis(4);

/// A model's strips as the GPU draws them: three vertices a triangle, by the same ADC rule as
/// [`Model::triangles`], gathered per level of detail and per material, opaque runs first.
pub(super) fn strips_of(model: &Model, material_of: &[usize], blended: impl Fn(usize) -> bool) -> (Vec<MeshVertex>, Vec<Vec<Range>>) {
    let groups = model.meshes.iter().map(|m| m.group + 1).max().unwrap_or(0).max(model.groups).max(1);
    let mut vertices = Vec::new();
    let mut out = Vec::with_capacity(groups);
    for g in 0..groups {
        let mut runs: Vec<(bool, usize, usize)> = model
            .meshes
            .iter()
            .enumerate()
            .filter(|(_, m)| m.group == g)
            .map(|(i, m)| {
                let material = material_of.get(m.material).copied().unwrap_or(0);
                (blended(material), material, i)
            })
            .collect();
        runs.sort();
        let mut ranges: Vec<Range> = Vec::new();
        for (blend, material, mesh) in runs {
            let start = vertices.len() as u32;
            for strip in &model.meshes[mesh].strips {
                for i in 2..strip.verts.len() {
                    if strip.verts[i].adc {
                        continue;
                    }
                    for v in &strip.verts[i - 2..=i] {
                        vertices.push(MeshVertex {
                            pos: [v.pos.x, v.pos.y, v.pos.z],
                            normal: [v.normal.x, v.normal.y, v.normal.z],
                            uv: v.uv,
                            color: v.color,
                            node: v.node.min(u32::MAX as usize) as u32,
                        });
                    }
                }
            }
            let count = vertices.len() as u32 - start;
            match ranges.last_mut() {
                Some(r) if r.material == material && r.start + r.count == start => r.count += count,
                _ if count > 0 => ranges.push(Range {
                    material,
                    start,
                    count,
                    blended: blend,
                }),
                _ => {}
            }
        }
        out.push(ranges);
    }
    (vertices, out)
}

impl Renderer {
    /// How many models, materials and textures are on the GPU.
    pub fn uploaded(&self) -> (usize, usize, usize) {
        (self.models.len(), self.materials.len(), self.textures.len())
    }

    /// Wait till the thread making slow textures' levels off the frame (B62) has made every one
    /// asked of it so far, so the next frame finds them made. For tests (T26): a frame does not
    /// wait for that thread, so counting frames till all is back races it.
    pub fn wait_for_levels_made_off_the_frame(&mut self) {
        let off = &mut self.mips_off;
        let Some((_, made)) = &off.worker else { return };
        while off.asked.iter().any(|k| !off.made.contains_key(k)) {
            match made.recv() {
                Ok((t, keep, mips)) => {
                    off.made.insert((t, keep), mips);
                }
                Err(_) => break,
            }
        }
    }

    /// Each model texture on the GPU, by its index in the assets: its top level's size and how many
    /// levels it has (B78: a texture whose levels were made off the frame arrives with them all).
    pub fn texture_levels(&self) -> Vec<(usize, (u32, u32), u32)> {
        let mut all: Vec<_> = self
            .textures
            .iter()
            .map(|(&(t, _), v)| {
                let tex = v.texture();
                (t, (tex.width(), tex.height()), tex.mip_level_count())
            })
            .collect();
        all.sort_unstable();
        all
    }

    /// Upload every model the assets hold now, rather than as the views first see them.
    pub fn upload_all(&mut self, assets: &Assets) {
        let mut names: Vec<&String> = assets.models.keys().collect();
        names.sort();
        for name in names {
            self.model(assets, name);
        }
    }

    /// [`Renderer::upload_all`] a slice at a time: `names` of `assets`' models, which uploaded in
    /// [`Renderer::upload_all`]'s order (sorted) number the same as it does.
    pub fn upload_models(&mut self, assets: &Assets, names: &[&String]) {
        for name in names {
            self.model(assets, name);
        }
    }

    /// The textures `names`' models would upload with levels that keep their coverage — the slow
    /// ones to make — and at what cutoff, for [`Mips::of`] on another thread (MD28).
    pub fn mips_wanted(&self, assets: &Assets, names: &[String]) -> Vec<(usize, u8)> {
        let mut out = Vec::new();
        for loaded in names.iter().filter(|n| !self.model_ids.contains_key(*n)).filter_map(|n| assets.models.get(n)) {
            for m in 0..loaded.model.materials.len().max(1) {
                let texture = loaded.textures.get(m).copied().flatten().filter(|&t| t < assets.textures.len());
                let surface = loaded.surfaces.get(m).copied().unwrap_or_default();
                let keep = mip_keep(&surface);
                if let Some(t) = texture
                    && keep > SOLID_MIPS
                    && !self.textures.contains_key(&(t, keep))
                    && !out.contains(&(t, keep))
                {
                    out.push((t, keep));
                }
            }
        }
        out
    }

    /// Texture `texture` of the assets at cutoff `keep`, its levels made already ([`Mips::of`]).
    pub fn put_mips(&mut self, texture: usize, keep: u8, mips: &Mips) {
        if !self.textures.contains_key(&(texture, keep)) {
            let view = upload_model_mips(&self.device, &self.queue, mips);
            self.textures.insert((texture, keep), view);
        }
    }

    /// A model's index on the GPU, uploading it the first time it is asked for.
    pub(super) fn model(&mut self, assets: &Assets, name: &str) -> Option<usize> {
        if let Some(&id) = self.model_ids.get(name) {
            return id;
        }
        let id = assets.models.get(name).map(|loaded| {
            let model = &loaded.model;
            let materials: Vec<usize> = (0..model.materials.len().max(1))
                .map(|m| {
                    let texture = loaded.textures.get(m).copied().flatten();
                    let surface = loaded.surfaces.get(m).copied().unwrap_or_default();
                    self.material(assets, texture, &surface)
                })
                .collect();
            let (vertices, groups) = strips_of(model, &materials, |m| self.materials[m].pipeline.blend != Blend::Opaque);
            let buffer = self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some(name),
                contents: bytemuck::cast_slice(if vertices.is_empty() { &[0u8; 4] } else { bytemuck::cast_slice(&vertices) }),
                usage: wgpu::BufferUsages::VERTEX,
            });
            // The bind pose: each node's place in the model, as `Model::triangles` puts its vertices.
            let bind_palette = self.statics.len() as u32;
            self.statics.extend((0..model.nodes.len()).map(|i| flat(model.world(i))));
            self.models.push(GpuModel {
                vertices: buffer,
                groups,
                group_distance: model.group_distance.clone(),
                bind_palette,
                nodes: model.nodes.len() as u32,
                radius: loaded.radius,
            });
            self.models.len() - 1
        });
        self.model_ids.insert(name.to_string(), id);
        id
    }

    /// [`Renderer::model`] within a frame's upload budget (B62): its textures one at a time, the
    /// budget looked at before each and before the model itself, and the levels of one that keeps
    /// its coverage or is over [`MIPS_IN_THE_FRAME`] texels made on [`MipsOff`]'s thread. `None`
    /// when the model waits for a later frame.
    pub(super) fn model_within(&mut self, assets: &Assets, name: &str, up: &mut FrameUploads) -> Option<Option<usize>> {
        if let Some(&id) = self.model_ids.get(name) {
            return Some(id);
        }
        let Some(loaded) = assets.models.get(name).filter(|_| up.budget.is_some()) else {
            up.began = true;
            return Some(self.model(assets, name));
        };
        let mut waits = false;
        for m in 0..loaded.model.materials.len().max(1) {
            let Some(t) = loaded.textures.get(m).copied().flatten().filter(|&t| t < assets.textures.len()) else { continue };
            let keep = mip_keep(&loaded.surfaces.get(m).copied().unwrap_or_default());
            if self.textures.contains_key(&(t, keep)) {
                continue;
            }
            let texture = &assets.textures[t];
            let slow = keep > SOLID_MIPS || texture.width * texture.height > MIPS_IN_THE_FRAME;
            // Asking the thread copies the texture: not once the budget is spent.
            if slow && up.spent() && !self.mips_off.asked.contains(&(t, keep)) {
                up.left = true;
                return None;
            }
            let mips = match slow.then(|| self.mips_off.take(assets, t, keep)) {
                Some(Ok(Some(mips))) => Some(mips),
                Some(Ok(None)) => {
                    waits = true;
                    continue;
                }
                Some(Err(())) | None => None,
            };
            if up.spent() {
                if let Some(mips) = mips {
                    self.mips_off.asked.insert((t, keep));
                    self.mips_off.made.insert((t, keep), mips);
                }
                up.left = true;
                return None;
            }
            up.began = true;
            let mips = mips.unwrap_or_else(|| Mips::of_assets(assets, t, keep));
            self.textures.insert((t, keep), upload_model_mips(&self.device, &self.queue, &mips));
        }
        if waits || up.spent() {
            up.left = true;
            return None;
        }
        up.began = true;
        Some(self.model(assets, name))
    }
}

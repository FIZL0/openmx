//! Giving GPU memory back (an app sent away) and taking it again.

use super::*;

impl Renderer {
    /// Forget every model, material and texture uploaded so far: a new ride's assets are not the last
    /// one's, though their names may be.
    pub fn forget_assets(&mut self) {
        self.models.clear();
        self.model_ids.clear();
        self.materials.clear();
        self.material_ids.clear();
        // The last ride's animated materials too (B120), as with a give-back.
        self.animated.clear();
        self.textures.clear();
        self.statics.truncate(1);
        self.statics_written = 0;
        self.props.clear();
        self.grove = None;
        self.groves.clear();
        self.sun.world.generation += 1;
        // The next ride's first frame uploads all it draws, whatever a give-back left (P342).
        self.upload_budget = None;
        // Levels asked of the thread were the old ride's textures' (B62).
        self.mips_off = MipsOff::default();
        self.view_skies.clear();
        self.sky_cubes.clear();
        self.view_lights.clear();
    }

    /// Give the GPU back every model, material and texture uploaded so far, and the depth target,
    /// while keeping what the views draw (P298a: the iPhone app in the background). Unlike
    /// [`Renderer::forget_assets`], the scene's and the owners' props and groves, the skies, the
    /// ground and its paint stay. Each model is uploaded again from the same assets the first time a
    /// frame asks for it, so the next frame draws the same picture. Returns how many models,
    /// materials and textures were let go.
    pub fn give_back_models(&mut self) -> (usize, usize, usize) {
        let let_go = self.uploaded();
        self.models.clear();
        self.model_ids.clear();
        self.materials.clear();
        self.material_ids.clear();
        // Animated materials go with the rest (B120): their ids name materials no longer held. Each
        // is animated again when its material is made again.
        self.animated.clear();
        self.textures.clear();
        self.statics.truncate(1);
        self.statics_written = 0;
        for p in &mut self.props {
            p.model = None;
        }
        self.depth = None;
        self.sun.world.generation += 1;
        self.upload_budget = Some(LAZY_UPLOADS_A_FRAME);
        // Levels made but not uploaded are let go too, and the thread with them (B62).
        self.mips_off = MipsOff::default();
        // Freed once the device has seen that no submission still holds them; no GPU work is made.
        let _ = self.device.poll(wgpu::PollType::Poll);
        let_go
    }

    /// Set the upload budget a [`Renderer::give_back_models`] left (T30): a test's zero stands for
    /// a machine where every upload outlasts [`LAZY_UPLOADS_A_FRAME`], without waiting on the clock.
    /// No change once the frames have brought everything back.
    #[doc(hidden)]
    pub fn set_upload_budget(&mut self, budget: std::time::Duration) {
        if self.upload_budget.is_some() {
            self.upload_budget = Some(budget);
        }
    }

    /// Give the GPU back a streamed world's ground but its stand-in (P307: the iPhone app in the
    /// background, after [`Renderer::give_back_models`]): every other piece's chunks, the vertex pages
    /// past the last the stand-in's are on, and the paint's page arrays, each map back on its far
    /// pages. No GPU work is made. The pieces come back as they are added again, and the arrays with
    /// [`Renderer::take_back_ground_paint`], which must come before the next map's pages are written.
    /// Returns how many pieces and chunks were let go, and the bytes of pages and arrays.
    pub fn give_back_ground(&mut self) -> (usize, usize, u64) {
        let Some(mut g) = self.ground.take() else { return (0, 0, 0) };
        let mut pieces: Vec<u32> = g.hashes.keys().copied().filter(|&p| p != STAND_IN).collect();
        pieces.sort_unstable();
        let chunks = g.chunks.iter().filter(|c| c.piece != STAND_IN).count();
        for &piece in &pieces {
            g.forget(piece);
            g.hashes.remove(&piece);
            g.fades.remove(&piece);
            g.changed(piece);
        }
        g.regrid();
        // The pages after the last one in use: all but the last are full ones, so the rest still are.
        let stride = u64::from((g.cells + 1) * (g.cells + 1)) * std::mem::size_of::<GroundVertex>() as u64;
        let keep = g.chunks.iter().map(|c| c.page as usize + 1).max().unwrap_or(1);
        let mut bytes: u64 = g.pages.iter().skip(keep).map(wgpu::Buffer::size).sum();
        if keep < g.pages.len() {
            g.pages.truncate(keep);
            g.capacity = (keep as u32 - 1) * g.per_page + (g.pages[keep - 1].size() / stride) as u32;
            let capacity = g.capacity;
            g.free.retain(|&place| place < capacity);
        }
        // The page arrays, each for one of a layer: a world's paint views start with its first array,
        // then the leaves and the details, then the arrays after the first.
        if let Some(p) = &mut g.paged {
            p.warm.clear();
            for tile in 0..p.tiles.len() {
                if p.give_back(tile) {
                    p.write_leaves(&self.queue, tile);
                }
            }
            for k in 0..p.arrays.len() {
                let (texture, (pw, ph), mips) = &p.arrays[k];
                let (pw, ph, mips) = (*pw, *ph, *mips);
                if texture.depth_or_array_layers() == 1 {
                    continue;
                }
                bytes += (0..mips).map(|l| u64::from((pw >> l).max(1)) * u64::from((ph >> l).max(1)) * 4).sum::<u64>()
                    * u64::from(texture.depth_or_array_layers());
                let (texture, view) = paged_array(&self.device, (pw, ph), 1, mips);
                p.arrays[k].0 = texture;
                g.textures[if k == 0 { 0 } else { 2 + k }] = view;
            }
            g.bind = self.ground_bind(&g.layout, &g.shadow, &g.textures);
        }
        self.ground = Some(g);
        let _ = self.device.poll(wgpu::PollType::Poll);
        (pieces.len(), chunks, bytes)
    }

    /// The paint's page arrays [`Renderer::give_back_ground`] let go, made again at their own size
    /// (P307), empty, every map still on its far pages. False if none was let go.
    /// The ground's draws take them [`WARM_LAYERS`] a frame (F99, [`Renderer::ground_paint_warming`]).
    pub fn take_back_ground_paint(&mut self) -> bool {
        let Some(mut g) = self.ground.take() else { return false };
        let mut made = false;
        if let Some(p) = &mut g.paged {
            let mut warm = vec![u32::MAX; p.arrays.len()];
            for k in 0..p.arrays.len() {
                let ((pw, ph), mips) = (p.arrays[k].1, p.arrays[k].2);
                let layers = array_layers(p.capacity[k].max(1), pw, ph);
                if p.arrays[k].0.depth_or_array_layers() == layers {
                    continue;
                }
                let (texture, view) = paged_array(&self.device, (pw, ph), layers, mips);
                p.arrays[k].0 = texture;
                g.textures[if k == 0 { 0 } else { 2 + k }] = view;
                warm[k] = 0;
                made = true;
            }
            if made {
                p.warm = warm;
                p.warm_step(&self.queue, WARM_LAYERS);
                g.bind = self.ground_bind(&g.layout, &g.shadow, &p.warm_views(&g.textures));
            }
        }
        self.ground = Some(g);
        made
    }
}

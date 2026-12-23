//! Making the renderer: the device, its layouts and the pipelines made at the start.

use super::*;

pub(super) fn uniform_entry(binding: u32, visibility: wgpu::ShaderStages) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    }
}

pub(super) fn texture_entry(binding: u32, filterable: bool, dimension: wgpu::TextureViewDimension) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT | wgpu::ShaderStages::VERTEX,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable },
            view_dimension: dimension,
            multisampled: false,
        },
        count: None,
    }
}

pub(super) fn sampler_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
        count: None,
    }
}

impl Renderer {
    /// A renderer with no window, drawing offscreen in [`OFFSCREEN`]: for the tests and `--headless`.
    /// Fails with the reason where there is no adapter to draw with.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn headless() -> Result<Renderer, String> {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            force_fallback_adapter: false,
            compatible_surface: None,
            ..Default::default()
        }))
        .map_err(|e| format!("no GPU adapter: {e}"))?;
        Renderer::new(&adapter, OFFSCREEN)
    }

    /// A renderer on `adapter`, drawing into textures of `format`: [`Renderer::request`], waited for.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn new(adapter: &wgpu::Adapter, format: wgpu::TextureFormat) -> Result<Renderer, String> {
        pollster::block_on(Renderer::request(adapter, format))
    }

    /// A renderer on `adapter`, drawing into textures of `format`, once the device is granted. The
    /// one wait in making a renderer; a browser cannot block on it, so it is a future its page drives
    /// (P48), where the desktop waits on it in [`Renderer::new`].
    pub async fn request(adapter: &wgpu::Adapter, format: wgpu::TextureFormat) -> Result<Renderer, String> {
        let renderer = Renderer::request_watched(adapter, format, None).await?;
        if adapter.get_info().backend == wgpu::Backend::Vulkan {
            renderer.warm_buffer_copies();
        }
        Ok(renderer)
    }

    /// Every shape of buffer copy and buffer clear the driver keeps a pipeline of its own for, made
    /// once into scratch buffers that are then dropped (B146). AMD's RADV (Mesa 26) copies and
    /// clears buffers with compute shaders it builds the first time a shape is used, a shape being
    /// the bytes a thread moves (by size), where the destination starts within 16 and within 256
    /// bytes, and the bytes the last thread moves. With Mesa's cache warm, each first use reads its
    /// shader from `~/.cache/radv_builtin_shaders`; cold, it compiles one. The ground's index writes
    /// and the views' writes met new shapes a few frames into a ride, so that read came after the
    /// first frame. Only for Vulkan: other drivers copy without shaders of their own here.
    pub fn warm_buffer_copies(&self) {
        let shapes = buffer_copy_shapes();
        let size = shapes.iter().map(|&(at, n)| at + n).max().unwrap_or(4);
        let scratch = |label| {
            self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size,
                usage: wgpu::BufferUsages::COPY_SRC | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        let (from, to) = (scratch("warm copies from"), scratch("warm copies to"));
        let mut encoder = self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("warm buffer copies") });
        encoder.clear_buffer(&from, 0, None);
        for &(at, n) in &shapes {
            encoder.clear_buffer(&to, at, Some(n));
            encoder.copy_buffer_to_buffer(&from, 0, &to, at, n);
        }
        self.queue.submit([encoder.finish()]);
    }
}

/// The (destination offset, size) pairs [`Renderer::warm_buffer_copies`] copies and clears: every
/// offset a copy may start at within 256 bytes (wgpu's are multiples of 4), with sizes in each band
/// a driver picks a thread's share by (one thread, up to 2 KiB, up to 64 KiB, over it), each at
/// every remainder of 16.
fn buffer_copy_shapes() -> Vec<(u64, u64)> {
    const BANDS: [u64; 4] = [4, 1024, 4096, 65552];
    let mut shapes = Vec::new();
    for at in (0..256).step_by(4) {
        for band in BANDS {
            for extra in [0, 4, 8, 12] {
                shapes.push((at, band + extra));
            }
        }
    }
    shapes
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each destination remainder within 256 bytes meets each size remainder within 16, in each
    /// size band: the pipeline a copy uses is picked by those.
    #[test]
    fn the_warm_copies_cover_every_offset_and_size_remainder() {
        let shapes = buffer_copy_shapes();
        for at in (0..256).step_by(4) {
            for band in [4, 1024, 4096, 65552] {
                for extra in [0, 4, 8, 12] {
                    assert!(shapes.contains(&(at, band + extra)), "no copy of {} bytes at {at}", band + extra);
                }
            }
        }
        assert!(shapes.iter().all(|&(at, n)| at % 4 == 0 && n % 4 == 0), "wgpu copies whole 4-byte words");
    }

    /// B167: an adapter that is the processor is told by its type or its name; a graphics card is not.
    #[test]
    fn a_processor_adapter_is_told_from_a_graphics_card() {
        use wgpu::DeviceType::{Cpu, DiscreteGpu, IntegratedGpu, Other};
        for (kind, name) in [(Cpu, "Microsoft Basic Render Driver"), (Other, "Microsoft Basic Render Driver"), (Cpu, "llvmpipe (LLVM 21.1.8, 256 bits)"), (Other, "Google SwiftShader")] {
            assert!(super::super::draws_on_cpu(kind, name), "{name}");
        }
        for (kind, name) in [(DiscreteGpu, "NVIDIA GeForce GTX 1050"), (IntegratedGpu, "Intel(R) UHD Graphics 620"), (IntegratedGpu, "AMD Radeon(TM) Graphics"), (Other, "Apple M1")] {
            assert!(!super::super::draws_on_cpu(kind, name), "{name}");
        }
    }

    /// The warm copies are valid wgpu: a renderer made with them comes back, and its device has no
    /// error to report. Skips with no adapter.
    #[test]
    fn a_renderer_warms_its_buffer_copies_without_an_error() {
        let Ok(r) = Renderer::headless() else { return };
        let watch = r.device.push_error_scope(wgpu::ErrorFilter::Validation);
        r.warm_buffer_copies();
        let error = pollster::block_on(watch.pop());
        assert!(error.is_none(), "{error:?}");
    }
}

//! The buffers written again each frame, sent the way the adapter takes them fastest (B171a).
//!
//! On Windows' Basic Render Driver, what a PC with no working graphics driver draws with, copying upload
//! memory into a buffer was measured at about 7 MB a second (as if read uncached, a few bytes at a time), so the
//! ground's indices alone cost a riding frame a quarter of a second, on one thread, outside the times
//! [`super::timer`] reads. A copy to a texture of 16-byte texels is far faster. So there the bytes go
//! into a texture of the widest texel and are copied from that into the buffer, about sixteen times as
//! fast. Every other adapter is sent them by [`wgpu::Queue::write_buffer`], as ever.

/// A texel's bytes (`Rgba32Uint`, the widest there is).
const TEXEL: usize = 16;
/// The texture's width in texels, and so a row's bytes.
const WIDTH: u32 = 256;
const ROW: usize = WIDTH as usize * TEXEL;
/// The most rows gathered at once: what every adapter allows (WebGL2's own limit). What does not fit
/// is written directly.
const MOST_ROWS: usize = 2048;
/// Fewer bytes than this are written directly: two copies' own cost is more than theirs.
const LEAST: usize = 512;

/// One buffer's new bytes, waiting for [`Uploads::flush`].
struct Waiting {
    buffer: wgpu::Buffer,
    /// The first of its rows, and its texels.
    row: u32,
    texels: u32,
}

/// The way buffers are written each frame ([the module](self)).
pub(super) struct Uploads {
    /// Whether they go through a texture: only where that is the faster way.
    through_texture: bool,
    texture: Option<wgpu::Texture>,
    waiting: Vec<Waiting>,
    bytes: Vec<u8>,
}

impl Uploads {
    pub(super) fn new(through_texture: bool) -> Uploads {
        Uploads { through_texture, texture: None, waiting: Vec::new(), bytes: Vec::new() }
    }

    /// Whether this adapter is the one that reads a buffer copy slowly.
    pub(super) fn slow_copies(on_cpu: bool, backend: wgpu::Backend) -> bool {
        on_cpu && backend == wgpu::Backend::Dx12
    }

    /// `bytes` as the start of `buffer`: there for what is drawn after the next [`Uploads::flush`].
    /// Up to a texel of what follows them may be zeroed.
    pub(super) fn write(&mut self, queue: &wgpu::Queue, buffer: &wgpu::Buffer, bytes: &[u8]) {
        // An earlier write still waiting would land on top of this one.
        self.waiting.retain(|w| w.buffer != *buffer);
        let row = self.bytes.len() / ROW;
        let texels = bytes.len().div_ceil(TEXEL);
        let fits = (texels * TEXEL) as u64 <= buffer.size() && row + bytes.len().div_ceil(ROW) <= MOST_ROWS;
        if !self.through_texture || bytes.len() < LEAST || !fits {
            queue.write_buffer(buffer, 0, bytes);
            return;
        }
        self.bytes.extend_from_slice(bytes);
        self.bytes.resize(self.bytes.len().next_multiple_of(ROW), 0);
        self.waiting.push(Waiting { buffer: buffer.clone(), row: row as u32, texels: texels as u32 });
    }

    /// Copy what waits into its buffers, first in `encoder`: call it before the passes that draw them.
    pub(super) fn flush(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, encoder: &mut wgpu::CommandEncoder) {
        if !self.waiting.is_empty() {
            let rows = (self.bytes.len() / ROW) as u32;
            if self.texture.as_ref().is_none_or(|t| t.height() < rows) {
                self.texture = Some(device.create_texture(&wgpu::TextureDescriptor {
                    label: Some("uploads"),
                    size: wgpu::Extent3d { width: WIDTH, height: rows.next_power_of_two(), depth_or_array_layers: 1 },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: wgpu::TextureFormat::Rgba32Uint,
                    usage: wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::COPY_SRC,
                    view_formats: &[],
                }));
            }
            let texture = self.texture.as_ref().expect("made above");
            let layout = |offset: u64| wgpu::TexelCopyBufferLayout { offset, bytes_per_row: Some(ROW as u32), rows_per_image: None };
            let size = |width: u32, height: u32| wgpu::Extent3d { width, height, depth_or_array_layers: 1 };
            queue.write_texture(texture.as_image_copy(), &self.bytes, layout(0), size(WIDTH, rows));
            for w in &self.waiting {
                // Its whole rows, then what is left of its last.
                let (whole, rest) = (w.texels / WIDTH, w.texels % WIDTH);
                for (first, width, height) in [(0, WIDTH, whole), (whole, rest, 1)] {
                    if width == 0 || height == 0 {
                        continue;
                    }
                    let from = wgpu::TexelCopyTextureInfo { origin: wgpu::Origin3d { x: 0, y: w.row + first, z: 0 }, ..texture.as_image_copy() };
                    let to = wgpu::TexelCopyBufferInfo { buffer: &w.buffer, layout: layout(u64::from(first) * ROW as u64) };
                    encoder.copy_texture_to_buffer(from, to, size(width, height));
                }
            }
            self.waiting.clear();
        }
        self.bytes.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_windows_own_processor_driver_goes_through_a_texture() {
        assert!(Uploads::slow_copies(true, wgpu::Backend::Dx12));
        assert!(!Uploads::slow_copies(true, wgpu::Backend::Vulkan));
        assert!(!Uploads::slow_copies(false, wgpu::Backend::Dx12));
    }

    /// Each size arrives whole, by either way: under and over the least, a part of a row, rows and a
    /// part, and one too big to gather; and a buffer written twice before a flush keeps the second.
    #[test]
    fn the_bytes_arrive_either_way() {
        let Ok(gpu) = crate::gpu::Renderer::headless() else {
            eprintln!("no GPU: skipped");
            return;
        };
        let (device, queue) = (&gpu.device, &gpu.queue);
        let sizes = [12usize, 508, 512, 1000, ROW, ROW + 4, 5 * ROW + 1236, (MOST_ROWS + 1) * ROW];
        let bytes = |n: usize, seed: usize| (0..n).map(|i| ((i * 31 + i / 251 + seed) % 256) as u8).collect::<Vec<u8>>();
        for through_texture in [false, true] {
            let mut uploads = Uploads::new(through_texture);
            let usage = wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::COPY_SRC;
            let buffers: Vec<_> = sizes
                .iter()
                .map(|&n| device.create_buffer(&wgpu::BufferDescriptor { label: None, size: n as u64, usage, mapped_at_creation: false }))
                .collect();
            // Two frames, so the texture is used again.
            for frame in 0..2 {
                for (k, (b, &n)) in buffers.iter().zip(&sizes).enumerate() {
                    uploads.write(queue, b, &bytes(n, 7));
                    uploads.write(queue, b, &bytes(n, k + frame * 100));
                }
                let mut encoder = device.create_command_encoder(&Default::default());
                uploads.flush(device, queue, &mut encoder);
                let reads: Vec<_> = buffers
                    .iter()
                    .map(|b| {
                        let usage = wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ;
                        let read = device.create_buffer(&wgpu::BufferDescriptor { label: None, size: b.size(), usage, mapped_at_creation: false });
                        encoder.copy_buffer_to_buffer(b, 0, &read, 0, b.size());
                        read
                    })
                    .collect();
                queue.submit([encoder.finish()]);
                for (k, (read, &n)) in reads.iter().zip(&sizes).enumerate() {
                    read.slice(..).map_async(wgpu::MapMode::Read, |_| {});
                    device.poll(wgpu::PollType::wait_indefinitely()).expect("the copies finish");
                    let got = read.slice(..).get_mapped_range().expect("mapped");
                    assert!(got[..] == bytes(n, k + frame * 100)[..], "{n} bytes, through a texture {through_texture}, frame {frame}");
                }
            }
        }
    }
}

//! The big screen above a stadium's stands (F126): the live picture MX vs. ATV's `Screen.psm` shows.
//!
//! Its texture is no file but `RenderTarget`, a 256 x 128 picture that the material it depends on,
//! `JumboTronSetup.psm`, copies from the frame. So no camera of its own films it: the screen shows
//! the player's own view, squeezed into 2:1, without the HUD, and the mesh repeats it side by side
//! (matched on six shots of the original: journal 2026-12-25-T103-big-screen-camera).
//!
//! Both renderers keep the original's size and shrink a view the same way, [`TAPS`] x [`TAPS`]
//! reads a texel. The GPU ([`crate::gpu`]) shows the view as it was a frame ago, as each is copied
//! once drawn, with the screen itself a plain grey in it; the software renderer copies the frame
//! before it draws the screen itself.

use crate::pst::Texture;
use crate::raster::Frame;

/// The picture's size in texels, `JumboTronSetup.psm`'s.
pub const SIZE: (u32, u32) = (256, 128);

/// The reads across and down that each texel of the picture averages, so a large frame shrinks
/// without shimmer.
pub const TAPS: u32 = 4;

/// Whether a material samples the big screen's picture: its `TextureMap_1` and `dependentMaterial_1`.
/// The sun's flares and the shadows name a `RenderTarget` too, each with another material's set-up.
pub fn shows(texture: Option<&str>, depends_on: Option<&str>) -> bool {
    let setup = depends_on.and_then(|d| d.rsplit(['\\', '/']).next());
    texture.is_some_and(|t| t.eq_ignore_ascii_case("RenderTarget")) && setup.is_some_and(|s| s.eq_ignore_ascii_case("JumboTronSetup"))
}

/// The big screen's picture of `frame` as it stands.
pub fn picture(frame: &Frame) -> Texture {
    let (width, height) = (SIZE.0 as usize, SIZE.1 as usize);
    let taps = TAPS as usize;
    // The frame's pixel under read `i` of the `n` along a side `of` pixels long.
    let at = |i: usize, n: usize, of: usize| (2 * i + 1) * of / (2 * n);
    let mut rgba = Vec::with_capacity(width * height * 4);
    for y in 0..height {
        for x in 0..width {
            let mut sum = [0u32; 3];
            for ty in 0..taps {
                let row = at(y * taps + ty, height * taps, frame.height) * frame.width;
                for tx in 0..taps {
                    let i = 3 * (row + at(x * taps + tx, width * taps, frame.width));
                    for (s, &c) in sum.iter_mut().zip(&frame.color[i..i + 3]) {
                        *s += c as u32;
                    }
                }
            }
            let n = TAPS * TAPS;
            rgba.extend(sum.map(|s| ((s + n / 2) / n) as u8));
            rgba.push(255);
        }
    }
    Texture { width, height, rgba }
}

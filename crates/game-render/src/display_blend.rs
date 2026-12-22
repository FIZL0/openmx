//! The original's display blend (B93b) on the software renderer's picture (B162). The PS2 shows its
//! frame through both read circuits at half weight each, the second one PS2 pixel down and right of
//! the first, so a pixel on screen is half its own and half the one up and left of it. The GPU lays
//! it on as it stretches the views over the frame (`gpu::scale`'s `display_blend_offset` and
//! `UPSCALE_WGSL`); here the same mix is made in place over a drawn [`Frame`], read bilinearly with
//! the edges clamped, as the GPU's sampler reads it.
//!
//! Without it the software picture kept every single-pixel leaf of MX vs. ATV's bushes under the
//! original foliage as a bright dot on the ground, where the GPU's, through the blend, are filled.

use crate::raster::Frame;

/// How far up and left, in the frame's pixels, the second picture is read for a frame `fw` x `fh`
/// drawn at its full size: one PS2 pixel (the frame over 640 x 448), never more than one drawn pixel
/// (B137), as the GPU's `display_blend_offset` at render scale 1.
pub fn offset((fw, fh): (usize, usize)) -> [f32; 2] {
    [(fw as f32 / 640.0).min(1.0), (fh as f32 / 448.0).min(1.0)]
}

/// Lay the display blend over `frame`: each pixel half itself and half the picture `offset` pixels
/// up and left of it, read bilinearly from the picture as drawn (not the blended one), clamped to its
/// edges, rounded to the nearest level as the GPU's 8-bit target stores it.
pub fn lay(frame: &mut Frame, offset: [f32; 2]) {
    if frame.width == 0 || frame.height == 0 || (offset[0] == 0.0 && offset[1] == 0.0) {
        return;
    }
    let drawn = Frame { width: frame.width, height: frame.height, color: frame.color.clone(), depth: Vec::new() };
    lay_over(frame, offset, &drawn, (0, 0));
}

/// [`lay`] over one view of a split frame (B165), the view at `at` in `whole`: `whole` holds the
/// picture as drawn (not blended) of this view and of every view up and left of it, so a pixel on
/// the view's top row or left column reads its neighbour across the seam, as the GPU, blending the
/// whole picture at once, reads it. Only the frame's own edges are clamped.
pub fn lay_over(view: &mut Frame, offset: [f32; 2], whole: &Frame, at: (usize, usize)) {
    let (w, h) = (view.width, view.height);
    let (ww, wh) = (whole.width, whole.height);
    if w == 0 || h == 0 || ww == 0 || wh == 0 || (offset[0] == 0.0 && offset[1] == 0.0) {
        return;
    }
    // A pixel's centre is at +0.5, so the sample `offset` up and left of it lands at `x - offset`
    // in texel indices of the whole picture; its two columns and rows, clamped to the whole
    // picture's edges, and the weights between them.
    let taps = |n: usize, from: usize, of: usize, by: f32| -> Vec<(usize, usize, f32)> {
        (0..n)
            .map(|i| {
                let s = (from + i) as f32 - by;
                let lo = s.floor();
                let t = s - lo;
                let clamp = |k: f32| (k.max(0.0) as usize).min(of - 1);
                (clamp(lo), clamp(lo + 1.0), t)
            })
            .collect()
    };
    let (xs, ys) = (taps(w, at.0, ww, offset[0]), taps(h, at.1, wh, offset[1]));
    let drawn = &whole.color;
    for (y, &(y0, y1, ty)) in ys.iter().enumerate() {
        for (x, &(x0, x1, tx)) in xs.iter().enumerate() {
            for k in 0..3 {
                let at = |xx: usize, yy: usize| drawn[(yy * ww + xx) * 3 + k] as f32;
                let top = at(x0, y0) + (at(x1, y0) - at(x0, y0)) * tx;
                let bottom = at(x0, y1) + (at(x1, y1) - at(x0, y1)) * tx;
                let other = top + (bottom - top) * ty;
                let own = view.color[(y * w + x) * 3 + k] as f32;
                view.color[(y * w + x) * 3 + k] = (0.5 * own + 0.5 * other + 0.5).floor().clamp(0.0, 255.0) as u8;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(w: usize, h: usize) -> Frame {
        Frame { width: w, height: h, color: vec![0; w * h * 3], depth: vec![0.0; w * h] }
    }

    /// One PS2 pixel at the original's size, a drawn pixel over it, as the GPU's offset.
    #[test]
    fn the_offset_is_one_ps2_pixel_and_never_more_than_one_drawn() {
        assert_eq!(offset((640, 448)), [1.0, 1.0]);
        assert_eq!(offset((320, 224)), [0.5, 0.5]);
        assert_eq!(offset((640, 480)), [1.0, 1.0]);
        assert_eq!(offset((1600, 720)), [1.0, 1.0]);
    }

    /// A lone white pixel is spread half into the pixel down and right of it, as the original's
    /// display shows a single bright leaf.
    #[test]
    fn a_lone_pixel_is_half_itself_and_half_down_and_right() {
        let mut f = frame(4, 4);
        f.color[5 * 3..5 * 3 + 3].copy_from_slice(&[200, 200, 200]); // (1, 1)
        lay(&mut f, [1.0, 1.0]);
        let px = |x: usize, y: usize| f.color[(y * 4 + x) * 3];
        assert_eq!((px(1, 1), px(2, 2), px(2, 1), px(0, 0)), (100, 100, 0, 0));
    }

    /// B165: a frame split in quarters, each view laid over as it is drawn (left to right, then down)
    /// with the picture so far beside it, comes out as the whole frame laid at once, the GPU's way:
    /// the seams' rows and columns read across them, not clamped to their own view.
    #[test]
    fn views_laid_one_by_one_match_the_whole_frame_laid_at_once() {
        let (w, h) = (9, 7);
        let mut whole = frame(w, h);
        for (i, c) in whole.color.iter_mut().enumerate() {
            *c = (i * 37 % 251) as u8;
        }
        let mut want = Frame { width: w, height: h, color: whole.color.clone(), depth: Vec::new() };
        let offset = [0.75, 1.0];
        lay(&mut want, offset);
        let rects = [(0, 0, 4, 3), (4, 0, 5, 3), (0, 3, 4, 4), (4, 3, 5, 4)];
        let mut drawn = frame(w, h);
        let mut got = frame(w, h);
        for &(x, y, vw, vh) in &rects {
            let mut view = frame(vw, vh);
            for row in 0..vh {
                for col in 0..vw {
                    let (from, to) = (((y + row) * w + x + col) * 3, (row * vw + col) * 3);
                    view.color[to..to + 3].copy_from_slice(&whole.color[from..from + 3]);
                    drawn.color[from..from + 3].copy_from_slice(&whole.color[from..from + 3]);
                }
            }
            lay_over(&mut view, offset, &drawn, (x, y));
            for row in 0..vh {
                for col in 0..vw {
                    let (to, from) = (((y + row) * w + x + col) * 3, (row * vw + col) * 3);
                    got.color[to..to + 3].copy_from_slice(&view.color[from..from + 3]);
                }
            }
        }
        assert_eq!(got.color, want.color);
    }

    /// A flat picture is left as it is, the edges clamped rather than read as black.
    #[test]
    fn a_flat_picture_is_unchanged_to_its_edges() {
        let mut f = frame(5, 3);
        f.color.iter_mut().for_each(|c| *c = 77);
        lay(&mut f, offset((640, 480)));
        assert!(f.color.iter().all(|&c| c == 77));
    }
}

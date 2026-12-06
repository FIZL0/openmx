//! Animated textures (B87): a material whose texture is an `.atm` of several frames and whose `.psm`
//! has a `TextureFrame` animator shows its frames in turn, as the original does: a stadium's crowd
//! (`seats_red`, six frames at 15 a second, back and forth) and the flags.
//!
//! The animator is the material's `[ShaderPass_1_Animator_1]` section:
//!
//! ```text
//! Algorithm                    = TextureFrame
//! animatedMapFramesPerSecond   = 15
//! animatedMapReverseLoopOnEnd  = 1
//! animatedMapLoopOnEndToFrame  = 0
//! ```
//!
//! Reverse loop on end plays the frames up and back down again (0 1 2 3 4 5 4 3 2 1 0 …); without it
//! the last frame is followed by the loop-to frame. The program also reads `animatedMapInitialFrame`
//! and `animatedMapLooping`, which no crowd material on the disc names: the first frame is the
//! initial one, and a material that says `animatedMapLooping = 0` stops on its last.

/// How a material's frames are played, from its `.psm`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Animator {
    pub fps: f32,
    pub reverse: bool,
    pub loop_to: usize,
    pub initial: usize,
    pub looping: bool,
}

impl Animator {
    /// The `TextureFrame` animator a material's text names, if any (with a speed over 0).
    pub fn of(psm: &str) -> Option<Animator> {
        let mut algorithm = None;
        let mut a = Animator { fps: 0.0, reverse: false, loop_to: 0, initial: 0, looping: true };
        let fresh = a;
        let found = |algorithm: &Option<String>, a: &Animator| algorithm.as_deref() == Some("textureframe") && a.fps > 0.0;
        for line in psm.lines() {
            let line = line.split(';').next().unwrap_or("");
            // Each `[...]` section is its own animator: the first TextureFrame one wins.
            if line.trim_start().starts_with('[') {
                if found(&algorithm, &a) {
                    break;
                }
                (algorithm, a) = (None, fresh);
                continue;
            }
            let Some((key, value)) = line.split_once('=') else { continue };
            let (key, value) = (key.trim(), value.trim());
            let number = || value.parse::<f32>().ok();
            match key.to_ascii_lowercase().as_str() {
                "algorithm" => algorithm = Some(value.to_ascii_lowercase()),
                "animatedmapframespersecond" => a.fps = number().unwrap_or(0.0),
                "animatedmapreverselooponend" => a.reverse = number().is_some_and(|v| v != 0.0),
                "animatedmaplooponendtoframe" => a.loop_to = number().unwrap_or(0.0).max(0.0) as usize,
                "animatedmapinitialframe" => a.initial = number().unwrap_or(0.0).max(0.0) as usize,
                "animatedmaplooping" => a.looping = number().is_none_or(|v| v != 0.0),
                _ => {}
            }
        }
        found(&algorithm, &a).then_some(a)
    }

    /// The frame, of `count`, shown `seconds` after the animation began.
    pub fn frame_at(&self, seconds: f32, count: usize) -> usize {
        if count <= 1 {
            return 0;
        }
        let last = count - 1;
        let start = self.initial.min(last);
        let steps = (seconds.max(0.0) * self.fps).floor() as usize;
        if self.reverse {
            // Up from the first frame to the last and back: a round of 2 * last steps.
            let at = (start + steps) % (2 * last);
            return if at <= last { at } else { 2 * last - at };
        }
        let at = start + steps;
        if at <= last {
            return at;
        }
        if !self.looping {
            return last;
        }
        let from = self.loop_to.min(last);
        from + (at - last - 1) % (count - from)
    }
}

/// A texture's frames, as [`crate::world::Assets`] holds them: their texture numbers in order, the
/// first being the one the material is resolved to, and how they are played.
#[derive(Clone, Debug, PartialEq)]
pub struct Animation {
    pub frames: Vec<usize>,
    pub animator: Animator,
}

impl Animation {
    /// The texture shown `seconds` in.
    pub fn texture_at(&self, seconds: f32) -> usize {
        self.frames[self.animator.frame_at(seconds, self.frames.len())]
    }
}

/// Every frame of an `.atm` (see [`crate::pst::Texture::parse_animation`]), each decoded on its own.
pub fn frames(atm: &[u8]) -> Vec<&[u8]> {
    if atm.len() < 12 || u32::from_le_bytes([atm[0], atm[1], atm[2], atm[3]]) != 1 {
        return Vec::new();
    }
    let count = u32::from_le_bytes([atm[4], atm[5], atm[6], atm[7]]) as usize;
    if count == 0 || (atm.len() - 12) % count != 0 {
        return Vec::new();
    }
    let size = (atm.len() - 12) / count;
    (0..count).map(|k| &atm[12 + k * size..12 + (k + 1) * size]).collect()
}

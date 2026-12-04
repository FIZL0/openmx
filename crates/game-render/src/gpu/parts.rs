//! The views pass in parts (T18): debug switches that leave one part out, to time it by the drop in
//! the GPU's time a frame (Metal writes timestamps only between passes, so one pass cannot be cut
//! by a timestamp between its draws), and each part's draws and triangles a frame.
//!
//! A ride turns the switches through [`PartsCycle`], each part off for a while in turn, when its
//! working folder holds [`CYCLE_FILE`]: on the iPhone that is the app's Documents folder, which
//! takes files over USB, where no command line or environment reaches.

/// The parts of the views pass that can be left out.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PartsOff {
    /// The trees and bushes (V48), models and pictures alike. They still cast into the sun maps,
    /// which are timed apart (F96).
    pub plants: bool,
    /// The world's maps' own ground, painted from their pages, and the far stand-in with it (V92).
    pub maps_ground: bool,
    /// The ground of the joins between the maps (the world's pieces after its tiles).
    pub joins_ground: bool,
}

/// What one part of the views pass drew in a frame, over every view.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PartCount {
    pub draws: usize,
    pub triangles: usize,
}

impl PartCount {
    pub fn add(&mut self, triangles: usize) {
        self.draws += 1;
        self.triangles += triangles;
    }
}

/// Each part's draws and triangles in a frame ([`super::Drawn::parts`]); a part left out counts none.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PartCounts {
    pub plants: PartCount,
    pub maps_ground: PartCount,
    pub joins_ground: PartCount,
}

impl PartCounts {
    /// `self` and `other` added, for a second's sums.
    pub fn plus(self, other: PartCounts) -> PartCounts {
        let add = |a: PartCount, b: PartCount| PartCount { draws: a.draws + b.draws, triangles: a.triangles + b.triangles };
        PartCounts {
            plants: add(self.plants, other.plants),
            maps_ground: add(self.maps_ground, other.maps_ground),
            joins_ground: add(self.joins_ground, other.joins_ground),
        }
    }

    /// `parts plants 120 draws 310k tris, maps' ground 900 draws 450k tris, joins' ground 60 draws
    /// 20k tris`: the sums of `frames` frames, a frame each.
    pub fn line(&self, frames: u32) -> String {
        let n = frames.max(1) as usize;
        let one = |c: PartCount| format!("{} draws {}k tris", c.draws / n, (c.triangles / n + 500) / 1000);
        format!("parts plants {}, maps' ground {}, joins' ground {}", one(self.plants), one(self.maps_ground), one(self.joins_ground))
    }
}

/// The file whose presence in the ride's working folder turns the parts through [`PartsCycle`]. It
/// may hold how long each step lasts, in seconds; 60 if it says nothing.
pub const CYCLE_FILE: &str = "views-off.txt";

/// Each part off in turn, after a step with none off: every step `secs` seconds long, round and
/// round for as long as the ride lasts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PartsCycle {
    pub secs: u32,
}

/// The cycle's steps, in order, with what the line a second calls each.
const STEPS: [(&str, PartsOff); 4] = [
    ("none", PartsOff { plants: false, maps_ground: false, joins_ground: false }),
    ("plants", PartsOff { plants: true, maps_ground: false, joins_ground: false }),
    ("maps' ground", PartsOff { plants: false, maps_ground: true, joins_ground: false }),
    ("joins' ground", PartsOff { plants: false, maps_ground: false, joins_ground: true }),
];

impl PartsCycle {
    /// The cycle a [`CYCLE_FILE`] holding `text` asks for: its first number the step's seconds.
    pub fn from_text(text: &str) -> PartsCycle {
        let secs = text.split_whitespace().find_map(|w| w.parse::<u32>().ok()).filter(|&s| s > 0).unwrap_or(60);
        PartsCycle { secs }
    }

    /// The cycle [`CYCLE_FILE`] in the working folder asks for, if it is there; the browser has no
    /// working folder, so none.
    pub fn from_folder() -> Option<PartsCycle> {
        #[cfg(not(target_arch = "wasm32"))]
        return std::fs::read_to_string(CYCLE_FILE).ok().map(|t| PartsCycle::from_text(&t));
        #[cfg(target_arch = "wasm32")]
        None
    }

    /// What is off `secs` seconds into the ride, and its name.
    pub fn at(&self, secs: f32) -> (&'static str, PartsOff) {
        let step = (secs.max(0.0) / self.secs as f32) as usize % STEPS.len();
        STEPS[step]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cycle_turns_each_part_off_alone_in_turn() {
        let c = PartsCycle::from_text("30\n");
        assert_eq!(c.secs, 30);
        let names: Vec<&str> = [0.0, 29.9, 30.0, 61.0, 95.0, 120.0].iter().map(|&s| c.at(s).0).collect();
        assert_eq!(names, ["none", "none", "plants", "maps' ground", "joins' ground", "none"]);
        assert_eq!(c.at(31.0).1, PartsOff { plants: true, ..PartsOff::default() });
        assert_eq!(c.at(0.0).1, PartsOff::default());
    }

    #[test]
    fn an_empty_or_unreadable_file_steps_a_minute() {
        assert_eq!(PartsCycle::from_text("").secs, 60);
        assert_eq!(PartsCycle::from_text("off 0").secs, 60);
        assert_eq!(PartsCycle::from_text("steps of 45 s").secs, 45);
    }

    #[test]
    fn the_line_says_each_part_a_frame() {
        let mut a = PartCounts::default();
        a.plants.add(1500);
        a.plants.add(500);
        a.maps_ground.add(10_000);
        let two = a.plus(a);
        assert_eq!(two.line(2), "parts plants 2 draws 2k tris, maps' ground 1 draws 10k tris, joins' ground 0 draws 0k tris");
    }
}

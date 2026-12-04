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
    /// The world's maps' own ground, painted from their pages.
    pub maps_ground: bool,
    /// The ground of the joins between the maps (the world's pieces after its tiles).
    pub joins_ground: bool,
    /// The far stand-in (V92), timed apart from the maps' ground (F97).
    pub stand_in: bool,
    /// The disc maps' splat per pixel (MD35) left out past this many feet from the eye, their
    /// ground drawn from their baked pages alone there, as past [`super::Renderer::sharp_reach`]
    /// (F97): `Some(0)` everywhere. `None` leaves the renderer's own reach.
    pub splat_reach: Option<u16>,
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
    pub stand_in: PartCount,
}

impl PartCounts {
    /// `self` and `other` added, for a second's sums.
    pub fn plus(self, other: PartCounts) -> PartCounts {
        let add = |a: PartCount, b: PartCount| PartCount { draws: a.draws + b.draws, triangles: a.triangles + b.triangles };
        PartCounts {
            plants: add(self.plants, other.plants),
            maps_ground: add(self.maps_ground, other.maps_ground),
            joins_ground: add(self.joins_ground, other.joins_ground),
            stand_in: add(self.stand_in, other.stand_in),
        }
    }

    /// `parts plants 120 draws 310k tris, maps' ground 900 draws 450k tris, joins' ground 60 draws
    /// 20k tris, stand-in 1 draws 2k tris`: the sums of `frames` frames, a frame each.
    pub fn line(&self, frames: u32) -> String {
        let n = frames.max(1) as usize;
        let one = |c: PartCount| format!("{} draws {}k tris", c.draws / n, (c.triangles / n + 500) / 1000);
        format!(
            "parts plants {}, maps' ground {}, joins' ground {}, stand-in {}",
            one(self.plants),
            one(self.maps_ground),
            one(self.joins_ground),
            one(self.stand_in)
        )
    }
}

/// The file whose presence in the ride's working folder turns the parts through [`PartsCycle`]. It
/// may hold how long each step lasts, in seconds (60 if it says nothing), and which parts to turn
/// off, by their words in [`STEPS`] (every part if it names none).
pub const CYCLE_FILE: &str = "views-off.txt";

/// Each chosen part off in turn, after a step with none off: every step `secs` seconds long, round
/// and round for as long as the ride lasts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PartsCycle {
    pub secs: u32,
    /// The [`STEPS`] in the cycle, a bit each; "none" always.
    steps: u32,
    /// The feet the "near" step keeps the splat within: `reach=N` in the file, [`NEAR_REACH`] if
    /// it says nothing.
    pub near: u16,
}

/// The "near" step's reach when [`CYCLE_FILE`] gives none, in feet.
pub const NEAR_REACH: u16 = 60;

/// The cycle's steps, in order: the word a [`CYCLE_FILE`] chooses each by, what the line a second
/// calls it, and what it leaves out. The "near" step's reach is [`PartsCycle::near`].
const STEPS: [(&str, &str, PartsOff); 7] = [
    ("none", "none", PartsOff { plants: false, maps_ground: false, joins_ground: false, stand_in: false, splat_reach: None }),
    ("plants", "plants", PartsOff { plants: true, maps_ground: false, joins_ground: false, stand_in: false, splat_reach: None }),
    ("maps", "maps' ground", PartsOff { plants: false, maps_ground: true, joins_ground: false, stand_in: false, splat_reach: None }),
    ("joins", "joins' ground", PartsOff { plants: false, maps_ground: false, joins_ground: true, stand_in: false, splat_reach: None }),
    ("stand-in", "stand-in", PartsOff { plants: false, maps_ground: false, joins_ground: false, stand_in: true, splat_reach: None }),
    ("splat", "maps' splat", PartsOff { plants: false, maps_ground: false, joins_ground: false, stand_in: false, splat_reach: Some(0) }),
    ("near", "maps' far splat", PartsOff { plants: false, maps_ground: false, joins_ground: false, stand_in: false, splat_reach: Some(NEAR_REACH) }),
];

impl PartsCycle {
    /// The cycle a [`CYCLE_FILE`] holding `text` asks for: its first number the step's seconds, and
    /// the parts its words name (every part if none), and `reach=N` the "near" step's feet.
    pub fn from_text(text: &str) -> PartsCycle {
        let secs = text.split_whitespace().find_map(|w| w.parse::<u32>().ok()).filter(|&s| s > 0).unwrap_or(60);
        let named = STEPS.iter().enumerate().skip(1).filter(|(_, s)| text.split_whitespace().any(|w| w == s.0)).fold(0u32, |b, (i, _)| b | 1 << i);
        let steps = if named == 0 { (1u32 << STEPS.len()) - 1 } else { named | 1 };
        let near = text.split_whitespace().find_map(|w| w.strip_prefix("reach=")?.parse::<u16>().ok()).unwrap_or(NEAR_REACH);
        PartsCycle { secs, steps, near }
    }

    /// The cycle [`CYCLE_FILE`] in the working folder asks for, if it is there; the browser has no
    /// working folder, so none.
    pub fn from_folder() -> Option<PartsCycle> {
        #[cfg(not(target_arch = "wasm32"))]
        return std::fs::read_to_string(CYCLE_FILE).ok().map(|t| PartsCycle::from_text(&t));
        #[cfg(target_arch = "wasm32")]
        None
    }

    fn chosen(&self) -> impl Iterator<Item = &'static (&'static str, &'static str, PartsOff)> + '_ {
        STEPS.iter().enumerate().filter(|(i, _)| self.steps & 1 << i != 0).map(|(_, s)| s)
    }

    /// The steps' names, in order: `none, plants, maps' ground`.
    pub fn names(&self) -> String {
        self.chosen().map(|s| s.1).collect::<Vec<_>>().join(", ")
    }

    /// What is off `secs` seconds into the ride, and its name.
    pub fn at(&self, secs: f32) -> (&'static str, PartsOff) {
        let n = self.chosen().count().max(1);
        let step = (secs.max(0.0) / self.secs as f32) as usize % n;
        let s = self.chosen().nth(step).unwrap_or(&STEPS[0]);
        let off = match s.0 {
            "near" => PartsOff { splat_reach: Some(self.near), ..s.2 },
            _ => s.2,
        };
        (s.1, off)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cycle_turns_each_part_off_alone_in_turn() {
        let c = PartsCycle::from_text("30\n");
        assert_eq!(c.secs, 30);
        let names: Vec<&str> = [0.0, 29.9, 30.0, 61.0, 95.0, 120.0, 150.0, 180.0, 210.0].iter().map(|&s| c.at(s).0).collect();
        assert_eq!(names, ["none", "none", "plants", "maps' ground", "joins' ground", "stand-in", "maps' splat", "maps' far splat", "none"]);
        assert_eq!(c.at(31.0).1, PartsOff { plants: true, ..PartsOff::default() });
        assert_eq!(c.at(0.0).1, PartsOff::default());
    }

    #[test]
    fn the_file_chooses_the_parts_by_their_words() {
        let c = PartsCycle::from_text("20 splat stand-in maps near reach=90\n");
        assert_eq!((c.secs, c.near), (20, 90));
        assert_eq!(c.names(), "none, maps' ground, stand-in, maps' splat, maps' far splat");
        let names: Vec<&str> = [0.0, 20.0, 40.0, 60.0, 80.0, 100.0].iter().map(|&s| c.at(s).0).collect();
        assert_eq!(names, ["none", "maps' ground", "stand-in", "maps' splat", "maps' far splat", "none"]);
        assert_eq!(c.at(61.0).1, PartsOff { splat_reach: Some(0), ..PartsOff::default() });
        assert_eq!(c.at(81.0).1, PartsOff { splat_reach: Some(90), ..PartsOff::default() });
        assert_eq!(c.at(41.0).1, PartsOff { stand_in: true, ..PartsOff::default() });
        assert_eq!(PartsCycle::from_text("near").near, NEAR_REACH);
    }

    #[test]
    fn an_empty_or_unreadable_file_steps_a_minute() {
        assert_eq!(PartsCycle::from_text("").secs, 60);
        assert_eq!(PartsCycle::from_text("off 0").secs, 60);
        assert_eq!(PartsCycle::from_text("steps of 45 s").secs, 45);
        assert_eq!(PartsCycle::from_text("").names(), "none, plants, maps' ground, joins' ground, stand-in, maps' splat, maps' far splat");
    }

    #[test]
    fn the_line_says_each_part_a_frame() {
        let mut a = PartCounts::default();
        a.plants.add(1500);
        a.plants.add(500);
        a.maps_ground.add(10_000);
        a.stand_in.add(2_000);
        let two = a.plus(a);
        assert_eq!(two.line(2), "parts plants 2 draws 2k tris, maps' ground 1 draws 10k tris, joins' ground 0 draws 0k tris, stand-in 1 draws 2k tris");
    }
}

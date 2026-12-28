//! V127: a supercross stadium's camera flashes as the shell draws them. The race activity's loader,
//! on a track whose name holds `sx`, takes every `cameraflash` model out of the scene (sx01's 1200 in
//! its stands) and hides them; [`CameraFlashes`] then lights a batch of them at a time, a handful all
//! race long and a burst at each podium finish, and the lit ones are drawn here as actors, each at its
//! fade. A finish's burst is handed to [`Supercross::race_over`] ([`Stadium::card_finishes`]).
//!
//! The object itself is the race's (S321): handed to the first seat's [`Race`] as it is made
//! ([`Stadium::hand_to`]), the simulation ticks it at the end of the race's tick and its picks draw on
//! the race's generator, as the original's draw on the one `rand()` everything shares. The stadium
//! keeps where each flash stands and the track's levels, and draws what the race's object shows.

use game_render::gpu::Actor;
use game_render::ini;
use game_render::mat::M4;
use game_render::scene::{Placement, Scene};
use game_sim::camera_flash::{self, CameraFlashes};
use game_sim::race::{FlashLevels, HallOfFame, LapCard, PodiumFlashes, Race, RaceOver, ResultEvent, ResultSeat, Supercross};
use game_sim::rng::Rng;
use game_sim::score::Score;
use ps2_float::F;

/// The track's flash words off its `.toy`'s first `[CameraFlash]` (sx01 has two; the original keeps
/// the first's): the burst's shortest length (`BurstDuration`), a player's win (`PlayerWinBurstPercent`)
/// and anyone else on the podium (`AIFinishBurstPercent`), and the floor (`ConstantFlashPercent`), each
/// read as the original's track reader does (`strtod`, then truncated to a float: `0.3` is 0x3e999999).
/// A missing word is 0.
pub fn levels(toy: &str) -> (FlashLevels, F) {
    let sections = ini::parse(toy);
    let s = sections.iter().find(|s| s.name.eq_ignore_ascii_case("CameraFlash"));
    let word = |key: &str| s.and_then(|s| s.get(key)).map(game_sim::phy::number).unwrap_or(F::ZERO);
    let levels = FlashLevels { shortest: word("BurstDuration"), player_win: word("PlayerWinBurstPercent"), podium: word("AIFinishBurstPercent") };
    (levels, word("ConstantFlashPercent"))
}

/// Whether the race activity makes the flash object on this track: its name holds `sx`.
pub fn has_flashes(track: &str) -> bool {
    track.contains("sx")
}

/// The stadium's flashes: the object until the race takes it, the models it lights in its numbering
/// and the track's levels.
pub struct Stadium {
    /// The flash object, until [`Stadium::hand_to`] gives it to the race that ticks it.
    pub flashes: Option<CameraFlashes>,
    placed: Vec<Placement>,
    pub levels: FlashLevels,
}

impl Stadium {
    /// The `cameraflash` models taken out of `scene` (so the props drawn from it never show them),
    /// in its order, and the object over them; `None`, and the scene left alone, off an sx track or
    /// with none.
    pub fn take(scene: &mut Scene, track: &str, toy: &str) -> Option<Stadium> {
        if !has_flashes(track) {
            return None;
        }
        let (placed, kept): (Vec<Placement>, Vec<Placement>) = std::mem::take(&mut scene.models).into_iter().partition(|p| p.model.eq_ignore_ascii_case(camera_flash::MODEL));
        scene.models = kept;
        let (levels, floor) = levels(toy);
        let flashes = CameraFlashes::new(placed.len() as u32, floor)?;
        Some(Stadium { flashes: Some(flashes), placed, levels })
    }

    /// How many flashes the stadium has.
    pub fn len(&self) -> usize {
        self.placed.len()
    }

    /// The flash object goes to `race`, whose tick ticks it from now on (S321).
    pub fn hand_to(&mut self, race: &mut Race) {
        race.flashes = self.flashes.take().map(Box::new);
    }

    /// `flashes`' lit flashes' models where the scene placed them, and their fades.
    pub fn shown<'a>(&'a self, flashes: &'a CameraFlashes) -> impl Iterator<Item = (&'a str, M4, f32)> + 'a {
        flashes.shown().filter_map(|(k, fade)| self.placed.get(k as usize).map(|p| (p.model.as_str(), p.transform(), fade.0)))
    }

    /// [`Stadium::shown`] as actors, see-through by their fade (one at 0 is not drawn).
    pub fn actors<'a>(&'a self, flashes: &'a CameraFlashes) -> impl Iterator<Item = Actor<'a>> + 'a {
        self.shown(flashes).map(|(model, at, alpha)| Actor { model, at, pose: None, lod_from: None, alpha, casts: false })
    }

    /// P313: a card of the race's lap line has finished, and [`Supercross::race_over`] hears it
    /// (`finish`): the flashes burst toward its finish (`burst`, the race's flashes'), and what it
    /// answers (the fireworks, a player's win and Hall of Fame entries: P354) is the caller's.
    pub fn card_finishes(&self, finish: &Finish, burst: &mut PodiumFlashes) -> RaceOver {
        finish.heard(Some(burst), &self.levels)
    }
}

/// B148: whether a scene model is one of MX vs. ATV's numbered camera flashes (`CameraFlash01` to
/// `CameraFlash03`): the name, any case, then digits. Unleashed's own (`cameraflash`, the whole name)
/// is not one: [`Stadium::take`] has those.
pub fn is_numbered_flash(model: &str) -> bool {
    let name = model.to_ascii_lowercase();
    name.strip_prefix(camera_flash::MODEL).is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

/// T107: whether every player's card among these card flags is done. MX vs. ATV ends its race there:
/// a tick later it marks the riders still out as finished, and their finishes burst nothing (six SX04
/// races in PCSX2, one of them won). False with no player's card.
pub fn players_done(mut cards: impl Iterator<Item = u64>) -> bool {
    use game_sim::race::card_flags::{OUT, PLAYER, TIMED_OUT};
    let mut any = false;
    cards.all(|c| {
        any |= c & PLAYER != 0;
        c & PLAYER == 0 || c & (OUT | TIMED_OUT) != 0
    }) && any
}

/// F119a: an MX vs. ATV scene's models as its scene loader loads them. The loader counts each model
/// whose name holds `cameraflash` (any case), in scene order, on a counter it zeroes as it starts a
/// scene, and loads one only when the count is a multiple of 4 (the 4th, the 8th …); the rest never
/// exist. Other models all load. On SX04 that leaves 1,163 of its 4,652 numbered flashes: groups of
/// 498, 311 and 354, which at its floor light 1, 0 and 0 a batch (read in PCSX2, F119a's journal).
fn loaded_models(models: Vec<Placement>) -> Vec<Placement> {
    let mut seen = 0;
    models
        .into_iter()
        .filter(|p| {
            if !p.model.to_ascii_lowercase().contains(camera_flash::MODEL) {
                return true;
            }
            seen += 1;
            seen % 4 == 0
        })
        .collect()
}

/// F119: MX vs. ATV's `[CameraFlash]` words off a track's `.toy` (its first such section), read as
/// its toy loader reads them, each with the loader's own default where the word is missing: the
/// burst's shortest length (`BurstDuration`, 2), a player's race win (`PlayerWinBurstPercent`, 0.4)
/// and landed stunt (`PlayerStuntBurstPercent`, 0.4), an AI rider's podium finish
/// (`AIFinishBurstPercent`, 0.3) and stunt (`AIStuntWinBurstPercent`, 0.3), and the floor
/// (`ConstantFlashPercent`, 0.1).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GroupLevels {
    pub shortest: F,
    pub player_win: F,
    pub player_stunt: F,
    pub ai_finish: F,
    pub ai_stunt: F,
    pub floor: F,
}

impl GroupLevels {
    pub fn read(toy: &str) -> GroupLevels {
        let sections = ini::parse(toy);
        let s = sections.iter().find(|s| s.name.eq_ignore_ascii_case("CameraFlash"));
        let word = |key: &str, bits: u32| s.and_then(|s| s.get(key)).map_or(F(f32::from_bits(bits)), game_sim::phy::number);
        GroupLevels {
            shortest: word("BurstDuration", 0x4000_0000),
            player_win: word("PlayerWinBurstPercent", 0x3ecc_cccd),
            player_stunt: word("PlayerStuntBurstPercent", 0x3ecc_cccd),
            ai_finish: word("AIFinishBurstPercent", 0x3e99_999a),
            ai_stunt: word("AIStuntWinBurstPercent", 0x3e99_999a),
            floor: word("ConstantFlashPercent", 0x3dcc_cccd),
        }
    }
}

/// F119: an MX vs. ATV stadium's camera flashes as its race and free ride activities light them.
///
/// The activity's file (`Env\SX04\SX04.aty`, and `FreeRide.aty` beside it) has `[CameraFlashGroups]
/// NumFlashGroups = 3`. For each group `k` from 1 the activity makes one flash object (the same
/// object as Unleashed's, [`CameraFlashes`]: its tick, batches of 0.18 s and burst are word for word
/// the same) over every scene model named `cameraflash%02d` (`CameraFlash01` …), hides them, and ticks
/// it as a child of the activity, in a race and in a free ride alike. Each group rests at the track's
/// floor and lights its own batches from its own pool. A racer's finish in the top three bursts every
/// group (a player's win to `PlayerWinBurstPercent`, anyone else to `AIFinishBurstPercent`), and so
/// does a scored stunt (a player's to `PlayerStuntBurstPercent`, an AI rider's to
/// `AIStuntWinBurstPercent`).
///
/// The mods made from the disc do not carry the `.aty`: the groups are counted off the scene's
/// highest flash number instead. On the disc every track with numbered flashes has `NumFlashGroups =
/// 3` and flashes numbered 01 to 03 (F119's journal), so the two agree. F119a: the original's scene
/// loader loads only every fourth flash ([`loaded_models`]), so the pools are a quarter of the
/// scene's and SX04 stands 1 flash lit at a time at its floor. The original's picks draw on
/// its own `rand()`, seeded from the clock; the port keeps a generator of its own here, outside the
/// simulation.
pub struct FlashGroups {
    groups: Vec<(Option<CameraFlashes>, Vec<Placement>)>,
    pub levels: GroupLevels,
    rng: Rng,
}

impl FlashGroups {
    /// Every numbered flash taken out of `scene`, and the groups over them that `toy`'s levels light;
    /// `None` where the scene has none. B148: none may stay in what the scene draws. Each is one big
    /// white glow added over the stands (SX04 places 4,652 of them), and the original shows none
    /// standing there (T51's SX04 shots): drawn all at once they whitened its crowd.
    pub fn take(scene: &mut Scene, toy: &str) -> Option<FlashGroups> {
        let number = |p: &Placement| p.model[camera_flash::MODEL.len()..].parse::<u32>().unwrap_or(0);
        // The groups are the original's `NumFlashGroups`, which no thinning changes.
        let count = scene.models.iter().filter(|p| is_numbered_flash(&p.model)).map(number).max()?;
        scene.models = loaded_models(std::mem::take(&mut scene.models));
        let (taken, kept): (Vec<Placement>, Vec<Placement>) = std::mem::take(&mut scene.models).into_iter().partition(|p| is_numbered_flash(&p.model));
        scene.models = kept;
        let levels = GroupLevels::read(toy);
        let groups = (1..=count)
            .map(|k| {
                let name = format!("{}{k:02}", camera_flash::MODEL);
                let placed: Vec<Placement> = taken.iter().filter(|p| p.model.eq_ignore_ascii_case(&name)).cloned().collect();
                (CameraFlashes::new(placed.len() as u32, levels.floor), placed)
            })
            .collect();
        Some(FlashGroups { groups, levels, rng: Rng::new() })
    }

    /// How many groups, and how many flashes in all.
    pub fn groups(&self) -> usize {
        self.groups.len()
    }

    pub fn len(&self) -> usize {
        self.groups.iter().map(|g| g.1.len()).sum()
    }

    /// Each group's object (`None` for a group no model matched: the original's object then has an
    /// empty pool and never lights anything).
    pub fn objects(&self) -> impl Iterator<Item = Option<&CameraFlashes>> + '_ {
        self.groups.iter().map(|g| g.0.as_ref())
    }

    /// One tick of `dt` seconds of every group, in their order, on the groups' generator.
    pub fn tick(&mut self, dt: F) {
        for f in self.groups.iter_mut().filter_map(|g| g.0.as_mut()) {
            f.tick(dt, &mut self.rng);
        }
    }

    /// Every group's brightness sent toward `to` over a burst at least the track's shortest long: the
    /// original's burst (as Unleashed's podium burst).
    pub fn burst(&mut self, to: F) {
        for f in self.groups.iter_mut().filter_map(|g| g.0.as_mut()) {
            let b = &mut f.burst;
            b.length = F(ps2_float::fpu::max(self.levels.shortest.0, b.length.0));
            b.half = F(ps2_float::fpu::mul(0.5, b.length.0));
            b.rate = F(ps2_float::fpu::div(ps2_float::fpu::sub(to.0, b.from.0), b.half.0));
        }
    }

    /// A racer finished in `place`: a top-three finish bursts the groups, to the player's win level
    /// for a player in first, else to the AI finish level.
    pub fn finish(&mut self, place: u32, player: bool) {
        if place > 3 {
            return;
        }
        self.burst(if player && place == 1 { self.levels.player_win } else { self.levels.ai_finish });
    }

    /// A racer's stunt scored: a player's bursts to the player's stunt level, an AI rider's to the AI
    /// stunt level.
    pub fn stunt(&mut self, player: bool) {
        self.burst(if player { self.levels.player_stunt } else { self.levels.ai_stunt });
    }

    /// The lit flashes' models where the scene placed them, and their fades.
    pub fn shown(&self) -> impl Iterator<Item = (&str, M4, f32)> + '_ {
        self.groups.iter().filter_map(|(f, placed)| f.as_ref().map(|f| (f, placed))).flat_map(|(f, placed)| {
            f.shown().filter_map(move |(k, fade)| placed.get(k as usize).map(|p| (p.model.as_str(), p.transform(), fade.0)))
        })
    }

    /// [`FlashGroups::shown`] as actors, see-through by their fade.
    pub fn actors(&self) -> impl Iterator<Item = Actor<'_>> + '_ {
        self.shown().map(|(model, at, alpha)| Actor { model, at, pose: None, lod_from: None, alpha, casts: false })
    }
}

/// T107: tells a stunt scored off the riders' score cards. MX vs. ATV bursts its groups as a stunt's
/// node is put on the card, so when the stunt starts, landed or not, and for every rider's card.
#[derive(Default)]
pub struct StuntWatch {
    /// Each card as the last look left it: its node count, its combo clock, whether a backflip had
    /// come round and not scored yet, and its points (banked or waiting to be).
    seen: Vec<(usize, F, bool, f32)>,
}

impl StuntWatch {
    /// Whether card `k` scored a stunt since the last look: more nodes in the combo, or a node in a
    /// combo opened since (its clock is behind the last one's). Unleashed's own scoring puts a backflip
    /// that came round under a running trick on the card as the wheels touch and banks the combo in the
    /// same tick, so no node is left to see: that one is told by the points.
    pub fn scored(&mut self, k: usize, card: &Score) -> bool {
        if self.seen.len() <= k {
            self.seen.resize(k + 1, (0, F::ZERO, false, 0.0));
        }
        let now = (card.nodes.len(), card.combo_time, card.flip == 3, card.total.0 + card.pending.0);
        let was = std::mem::replace(&mut self.seen[k], now);
        now.0 > was.0 || (now.0 > 0 && now.1 < was.1) || (now.0 == 0 && was.2 && !now.2 && now.3 > was.3)
    }
}

/// P354: a card's finish as [`Supercross::race_over`] hears it: the card, its seat if a player's,
/// the event, its track in the league's list (−1 for none) and the profile's Hall of Fame.
pub struct Finish<'a> {
    pub card: LapCard,
    pub seat: Option<ResultSeat>,
    pub event: ResultEvent,
    pub track: i32,
    pub fame: &'a HallOfFame,
}

impl<'a> Finish<'a> {
    /// An AI rider's card (or a player's off any Hall of Fame track) in a single race of `laps` laps:
    /// no seat, so no win and no records.
    pub fn single(card: &LapCard, laps: u8, fame: &'a HallOfFame) -> Self {
        let event = ResultEvent { activity: 2, laps, ..ResultEvent::default() };
        Finish { card: card.clone(), seat: None, event, track: -1, fame }
    }

    /// The first seat's human card in a single race of `laps` laps on `track` of `league`, bike class
    /// `class`: a player's card, keeping records, on a seat with a profile.
    pub fn player(card: &LapCard, seat: i32, league: i32, track: i32, class: i32, laps: u8, fame: &'a HallOfFame) -> Self {
        let event = ResultEvent { league, activity: 2, class, laps, ..ResultEvent::default() };
        let seat = Some(ResultSeat { seat, keeps_records: true, profile: true });
        let card = LapCard { flags: card.flags | game_sim::race::card_flags::PLAYER, ..card.clone() };
        Finish { card, seat, event, track, fame }
    }

    /// What [`Supercross::race_over`] answers, setting `burst` going where there is one.
    pub fn heard(&self, burst: Option<&mut PodiumFlashes>, levels: &FlashLevels) -> RaceOver {
        Supercross::new().race_over(&self.card, self.seat, &self.event, self.track, self.fame, burst, levels)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use game_sim::race::card_flags;

    const SX01: &str = "[CameraFlash]\nConstantFlashPercent=0.01\nBurstDuration=2.0\nPlayerWinBurstPercent=0.3\nPlayerStuntBurstPercent=0.4\n\
        AIFinishBurstPercent=0.3\nAIStuntWinBurstPercent0.3\n\n[CameraFlash]\nConstantFlashPercent=0.025\nBurstDuration=2.0\n";

    /// sx01's first `[CameraFlash]` as the original's track words hold it (S13d's capture: +0x538 2.0,
    /// +0x53c and +0x544 0x3e999999, +0x54c 0x3c23d70a).
    #[test]
    fn the_first_camera_flash_section_gives_the_levels() {
        let (l, floor) = levels(SX01);
        let bits = [l.shortest, l.player_win, l.podium, floor].map(|x| x.0.to_bits());
        assert_eq!(bits, [0x4000_0000, 0x3e99_9999, 0x3e99_9999, 0x3c23_d70a]);
    }

    /// B148: MX vs. ATV's numbered flashes leave the drawn scene on any track; Unleashed's whole-name
    /// `cameraflash` and other names that merely start with it stay. F119a: in an MX vs. ATV scene
    /// only every fourth model whose name holds `cameraflash` loads (the 4th, 8th and 12th here),
    /// numbered or not; the rest are dropped.
    #[test]
    fn numbered_camera_flashes_are_hidden() {
        let text = "[Model1]\nSLT=CameraFlash03\n[Model2]\nSLT=cameraflash\n[Model3]\nSLT=CameraFlash03\n\
                    [Model4]\nSLT=CameraFlash01\n[Model5]\nSLT=CameraFlash01\n\
                    [Model6]\nSLT=Crowd01_SX04\n[Model7]\nSLT=cameraflashpole\n\
                    [Model8]\nSLT=CameraFlash01\n[Model9]\nSLT=CameraFlash03\n[Model10]\nSLT=CameraFlash01\n\
                    [Model11]\nSLT=CameraFlash01\n[Model12]\nSLT=CAMERAFLASH01\n[Model13]\nSLT=cameraflash\n";
        let mut scene = Scene::parse(text);
        let groups = FlashGroups::take(&mut scene, "").unwrap();
        assert_eq!((groups.len(), groups.groups()), (2, 3));
        let loaded: Vec<&str> = groups.groups.iter().flat_map(|g| g.1.iter().map(|p| p.model.as_str())).collect();
        assert_eq!(loaded, ["CameraFlash01", "CameraFlash03"]);
        let left: Vec<&str> = scene.models.iter().map(|p| p.model.as_str()).collect();
        assert_eq!(left, ["Crowd01_SX04", "cameraflash"]);
        // F119: a group no model matched has no object, as the original's lights nothing.
        let sizes: Vec<bool> = groups.objects().map(|o| o.is_some()).collect();
        assert_eq!(sizes, [true, false, true]);
        assert!(FlashGroups::take(&mut scene, "").is_none());
    }

    /// SX04's `[CameraFlash]` words, and the loader's defaults for words a `.toy` leaves out.
    const SX04: &str = "[CameraFlash]\nConstantFlashPercent=0.0025\nBurstDuration=2.0\nPlayerWinBurstPercent=0.06\n\
        PlayerStuntBurstPercent=0.085\nAIFinishBurstPercent=0.04\nAIStuntWinBurstPercent=0.03\n";

    #[test]
    fn mxvatv_flash_levels_read_with_the_loaders_defaults() {
        let l = GroupLevels::read(SX04);
        let got = [l.floor, l.shortest, l.player_win, l.player_stunt, l.ai_finish, l.ai_stunt].map(|x| x.0);
        // `0.085` truncated to a float, as the reader's `strtod` and conversion leave it.
        assert_eq!(got, [0.0025, 2.0, 0.06, 0.084_999_99, 0.04, 0.03]);
        let d = GroupLevels::read("[CameraFlash]\nBurstDuration=3.0\n");
        let bits = [d.floor, d.shortest, d.player_win, d.player_stunt, d.ai_finish, d.ai_stunt].map(|x| x.0.to_bits());
        assert_eq!(bits, [0x3dcc_cccd, 0x4040_0000, 0x3ecc_cccd, 0x3ecc_cccd, 0x3e99_999a, 0x3e99_999a]);
    }

    /// F119: SX04's three groups (1992, 1244 and 1416 flashes in its scene; F119a: 498, 311 and 354
    /// loaded, as PCSX2 shows the original's pools) at its floor light 1, 0 and 0 flashes a batch, a
    /// batch every 0.18 s, so 1 stands lit at a time, as in the original; a player's race win sends
    /// them up toward 6% and back down over two seconds; each group lights only its own flashes.
    #[test]
    fn sx04s_groups_light_at_its_floor_and_burst_at_a_win() {
        let mut text = String::new();
        for (k, n) in [(1, 1992), (2, 1244), (3, 1416)] {
            for i in 0..n {
                text += &format!("[Model{k}_{i}]\nSLT=CameraFlash{k:02}\nPosition={i},0,{k}\n");
            }
        }
        let mut scene = Scene::parse(&text);
        let mut g = FlashGroups::take(&mut scene, SX04).unwrap();
        assert_eq!((g.groups(), g.len(), scene.models.len()), (3, 1163, 0));
        let pools: Vec<usize> = g.groups.iter().map(|p| p.1.len()).collect();
        assert_eq!(pools, [498, 311, 354]);
        let dt = F(1.0 / 30.0);
        let lit = |g: &FlashGroups| g.objects().map(|o| o.map_or(0, |f| f.lit_count())).collect::<Vec<_>>();
        g.tick(dt);
        assert_eq!(lit(&g), [1, 0, 0]);
        // Each group's lit flashes stand where its own models do.
        for (k, f) in g.objects().enumerate() {
            let placed = &g.groups[k].1;
            assert!(f.unwrap().shown().all(|(i, _)| placed[i as usize].model == format!("CameraFlash{:02}", k + 1)));
        }
        assert_eq!(g.shown().count(), 1);
        // A batch stays up 0.18 s, so at 30 ticks a second a new one is lit every sixth tick.
        let head = |g: &FlashGroups| g.objects().next().unwrap().unwrap().head();
        let mut batches = 0;
        for _ in 0..60 {
            let was = head(&g);
            g.tick(dt);
            batches += usize::from(head(&g) != was);
            assert_eq!(lit(&g), [1, 0, 0]);
        }
        assert_eq!(batches, 10);
        // A player's win: up toward 6% for a second, the first group lighting near 6% of its pool at
        // the top.
        g.finish(1, true);
        let mut top = 0;
        for _ in 0..30 {
            g.tick(dt);
            top = top.max(lit(&g)[0]);
        }
        assert!((20..=32).contains(&top), "{top}");
        for _ in 0..60 {
            g.tick(dt);
        }
        assert_eq!(lit(&g), [1, 0, 0]);
        // Fourth place bursts nothing.
        let before = g.objects().next().unwrap().unwrap().burst;
        g.finish(4, false);
        assert_eq!(g.objects().next().unwrap().unwrap().burst, before);
    }

    /// T107: with Unleashed's scoring, a backflip round under a held trick scores and banks in the tick
    /// the wheels touch: told once, and a plain landing after it is not.
    #[test]
    fn a_backflip_scored_on_landing_is_told() {
        use game_sim::score::Sense;
        let dt = F(1.0 / 30.0);
        let down = Sense { front: true, rear: true, up_y: F(1.0), ..Sense::default() };
        for lockout in [false, true] {
            let (mut w, mut card) = (StuntWatch::default(), Score { lockout, ..Score::default() });
            card.start(5, &Sense { airborne: true, ..Sense::default() });
            assert!(w.scored(0, &card));
            card.flip = 3;
            assert!(!w.scored(0, &card));
            card.frame(dt, &down);
            assert!(card.nodes.is_empty());
            assert!(w.scored(0, &card));
            card.frame(dt, &down);
            assert!(!w.scored(0, &card));
        }
    }

    /// T107: MX vs. ATV's race is over once its players are home, whoever else is still out.
    #[test]
    fn rivals_home_after_the_players_burst_nothing() {
        use game_sim::race::card_flags::{OUT, PLAYER, TIMED_OUT};
        assert!(!players_done([OUT, PLAYER, 0].into_iter()));
        assert!(players_done([0, PLAYER | OUT, 0].into_iter()));
        assert!(!players_done([PLAYER | OUT, PLAYER].into_iter()));
        assert!(!players_done([OUT, 0].into_iter()));
        assert!(players_done([PLAYER | TIMED_OUT, 0].into_iter()));
    }

    /// T107: the bursts as SX04 races in PCSX2 showed them: from the floor, an AI rider's stunt sets
    /// the rate 0.0275 and tops out near 0.03, an AI finish 0.0375, a player's stunt 0.0825. The
    /// player's win (0.0575, tops out near 0.06) is the test above's.
    #[test]
    fn sx04s_bursts_rise_at_the_originals_rates() {
        let text: String = (0..1992).map(|i| format!("[Model{i}]\nSLT=CameraFlash01\nPosition={i},0,0\n")).collect();
        for (burst, rate, peak) in [(0, 0.0275, 0.03), (1, 0.0375, 0.04), (2, 0.0825, 0.085)] {
            let mut g = FlashGroups::take(&mut Scene::parse(&text), SX04).unwrap();
            g.tick(F(1.0 / 30.0));
            match burst {
                0 => g.stunt(false),
                1 => g.finish(2, false),
                _ => g.stunt(true),
            }
            assert!((g.objects().next().unwrap().unwrap().burst.rate.0 - rate).abs() < 1e-5);
            let mut top = 0f32;
            for _ in 0..60 {
                g.tick(F(1.0 / 30.0));
                top = top.max(g.objects().next().unwrap().unwrap().burst.from.0);
            }
            assert!((peak..peak + 0.004).contains(&top), "{top} for {peak}");
        }
    }

    /// T107: a stunt is told once, as it starts, and again for each one after it in a combo or in
    /// the next combo; a bank tells nothing.
    #[test]
    fn a_stunt_is_told_as_it_starts() {
        use game_sim::score::{ATV_TRICK, Atv};
        let (mut w, mut card, mut atv) = (StuntWatch::default(), Score::default(), Atv::default());
        let dt = F(1.0 / 30.0);
        assert!(!w.scored(2, &card));
        card.atv_start(&atv, 3, ATV_TRICK, false);
        card.atv_grow(dt);
        assert!(w.scored(2, &card));
        card.atv_grow(dt);
        assert!(!w.scored(2, &card));
        card.atv_start(&atv, 4, ATV_TRICK, false);
        card.atv_grow(dt);
        assert!(w.scored(2, &card));
        card.atv_bank(&mut atv);
        assert!(!w.scored(2, &card));
        card.atv_start(&atv, 3, ATV_TRICK, false);
        card.atv_grow(dt);
        assert!(w.scored(2, &card));
        // Banked and started again between two looks.
        card.atv_grow(dt);
        w.scored(2, &card);
        card.atv_bank(&mut atv);
        card.atv_start(&atv, 3, ATV_TRICK, false);
        card.atv_grow(dt);
        assert!(w.scored(2, &card));
        // Another rider's card is its own.
        assert!(!w.scored(0, &Score::default()));
    }

    /// Only an sx track's flashes come out of its scene, and a player's win sends them up.
    #[test]
    fn an_sx_scene_gives_up_its_flashes() {
        let text = "[Model1]\nSLT=Barn\n[Model2]\nSLT=cameraflash\nPosition=1,2,3\n[Model3]\nSLT=cameraflash\n";
        let mut free = Scene::parse(text);
        assert!(Stadium::take(&mut free, "free06", SX01).is_none());
        assert_eq!(free.models.len(), 3);
        let mut sx = Scene::parse(text);
        let mut s = Stadium::take(&mut sx, "sx01", SX01).unwrap();
        assert_eq!((s.len(), sx.models.len()), (2, 1));
        let mut race = Race::new(game_sim::race::Gate::new(), &[], F(3.0), game_sim::rng::Rng::new());
        s.hand_to(&mut race);
        assert!(s.flashes.is_none());
        let flashes = race.flashes.as_deref_mut().unwrap();
        let card = LapCard { place: 1, flags: card_flags::PLAYER | card_flags::TAKING_PART | card_flags::OUT, ..LapCard::default() };
        let none = HallOfFame::default();
        let over = s.card_finishes(&Finish::single(&card, 3, &none), &mut flashes.burst);
        assert!(over.fireworks);
        assert_eq!((flashes.burst.length.0, flashes.burst.half.0), (2.0, 1.0));
        for _ in 0..30 {
            race.tick(F(1.0 / 30.0), &[]);
        }
        let flashes = race.flashes.as_deref().unwrap();
        assert!(flashes.brightness().0 > 0.25);
        assert_eq!(s.shown(flashes).count(), flashes.lit_count());
    }

    /// P354: the human's finish through the stadium counts the win and the Hall of Fame records its
    /// times beat in the profile's tables; the same card as an AI rider's counts neither.
    #[test]
    fn a_players_finish_keeps_its_win_and_records() {
        use game_sim::race::{FameEntry, fame_table};
        let mut sx = Scene::parse("[Model1]\nSLT=cameraflash\n");
        let s = Stadium::take(&mut sx, "sx01", SX01).unwrap();
        let mut fame = HallOfFame::new();
        for table in [fame_table::SX_BEST_LAP, fame_table::SX_3_LAPS] {
            let at = HallOfFame::offset(table, 2, 1).unwrap() / 4;
            fame.words[at..at + 5].fill(100f32.to_bits());
        }
        let card = LapCard { place: 1, best_lap: F(30.0), race_time: F(90.5), ..LapCard::default() };
        let mut burst = PodiumFlashes::default();
        let over = s.card_finishes(&Finish::player(&card, 0, 0, 2, 1, 3, &fame), &mut burst);
        assert_eq!(over.win, Some(0));
        let entry = |table| FameEntry { seat: 0, track: 2, table };
        assert_eq!(over.fame, vec![entry(fame_table::SX_BEST_LAP), entry(fame_table::SX_3_LAPS)]);
        assert!(over.fireworks && burst.length.0 == 2.0);
        let over = s.card_finishes(&Finish::single(&card, 3, &fame), &mut PodiumFlashes::default());
        assert_eq!((over.win, over.fame.len(), over.fireworks), (None, 0, true));
    }
}

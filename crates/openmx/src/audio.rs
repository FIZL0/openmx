//! Sound (P42): the original's own engine notes, wrecks, crowd, world emitters and music,
//! read off the user's disc and mixed by the shell.
//!
//! # Where the sound is on the disc
//!
//! All of it is one member of `MX.PSR`, `Aud\audio.res`, which is not the deflate archive every
//! other `.res` is. Its front is three words (`3`, the directory's place less 8, `0x100`), then at that
//! place the count of records and a word nothing here reads, then one record per file:
//! `[u32 name length][name][u32 offset][u32 size]`, the name with no terminator
//! (`Aud\Engine\250A\idle02.VAG`). (P42 read `[offset][size][length][name]`, giving every name the
//! file before it; P49 matched the pairing to the original's own sample lengths.) The files follow the directory, each at a multiple of `0x2000`, the offsets counted from
//! the first such multiple after the directory.
//!
//! Two kinds of file, both Sony's 4-bit ADPCM ([`decode_block`]: 16 bytes in, 28 samples out):
//!
//! - **`.VAG`**, one mono sound: a `0x30`-byte header (its `VAGp` magic zeroed in the loops) with
//!   the big-endian data size at `0x0c` and the rate at `0x10`, nearly always 22050.
//! - **`.vig`**, a stereo stream (the music, the start-line ditties): a `0x800`-byte header with the
//!   per-channel size at `0x0c` and the rate at `0x10` (44100), then the two channels interleaved one
//!   16-byte block at a time.
//!
//! What plays which file is text: the `.aud` files in the bike, rider, machine and track archives
//! (`[Section]` lists of `SoundN = Engine\250A\low07`, paths under `Aud\`, the extension optional and
//! the case anything), and `aud\music\music.pb` in `appstart.res` for the songs' titles and artists.
//!
//! # What plays it
//!
//! A [`Mixer`] of voices — a clip, a pitch, a gain, a place in the world and the distances it fades
//! over — and [`Music`], heard by one or more listeners (split screen hears every local rider in one
//! output), rendered to 48 kHz stereo. [`Output`] hands that to the desktop's own player (`pw-cat`,
//! `pacat` or `aplay`, whichever is there) through a pipe, so the shell keeps its no-outside-crates
//! rule; with none there the shell runs silent and says so. Tests render the same mixer headless.
//!
//! Every sound here is presentation: nothing in this file reads or writes the simulation's generator
//! or its clock. The original's engine note *does* draw the game's generator when it picks a sample
//! (`research/oracle.txt`, `engine_sound_*`); the Sim runs that machine on the game's generator
//! (`game_sim::engine_note`, S328b), and this file runs the same machine with its own [`Dice`].

use game_render::disc::Disc;
use game_render::ini::{self, Section};
use ps2_float::F;
use std::collections::HashMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, TryRecvError};
use std::sync::{Arc, Mutex};

/// The rate everything is mixed at.
pub const RATE: u32 = 48_000;

/// The sound archive's name in `MX.PSR`.
pub const BANK: &str = "Aud\\audio.res";

// --- PS ADPCM -------------------------------------------------------------------------------------

/// The SPU's five prediction filters, in sixty-fourths.
const FILTER: [(i32, i32); 5] = [(0, 0), (60, 0), (115, -52), (98, -55), (122, -60)];

/// **One ADPCM block**: byte 0 is the filter (high nibble) and shift (low nibble), byte 1 the flags,
/// bytes 2..16 twenty-eight 4-bit samples low nibble first. `prev` is the channel's last two outputs,
/// carried from block to block. (opentennis' `hst-data/src/snd.rs` `decode`, as it stands.)
pub fn decode_block(b: &[u8], prev: &mut [i32; 2]) -> [i16; 28] {
    let shift = (b[0] & 15) as u32 + 16;
    let (f1, f2) = FILTER.get((b[0] >> 4) as usize).copied().unwrap_or((0, 0));
    std::array::from_fn(|i| {
        let n = (b[2 + i / 2] >> (i % 2 * 4) & 15) as i32;
        let pcm = ((n << 28 >> shift) + ((f1 * prev[0] + f2 * prev[1] + 32) >> 6)).clamp(-0x8000, 0x7fff);
        *prev = [pcm, prev[0]];
        pcm as i16
    })
}

/// A mono ADPCM body, block by block, up to and including the first block flagged as the end.
pub fn decode_mono(data: &[u8]) -> Vec<i16> {
    let mut prev = [0; 2];
    let mut out = Vec::with_capacity(data.len() / 16 * 28);
    for b in data.chunks_exact(16) {
        out.extend_from_slice(&decode_block(b, &mut prev));
        if b[1] & 1 != 0 {
            break;
        }
    }
    out
}

/// A stereo body, the channels interleaved one block each: left, right, left, right. The samples come
/// out interleaved as well. It ends with the pair whose block is flagged as the end, as a mono body
/// does: every stereo `.vig` on the disc, and every song in MX vs. ATV Unleashed's pack, has one
/// filler pair after it (filter 0, shift 7, every nibble 7: a constant 224) that is not sound.
pub fn decode_stereo(data: &[u8]) -> Vec<i16> {
    let mut prev = [[0; 2]; 2];
    let mut out = Vec::with_capacity(data.len() / 16 * 28);
    for pair in data.chunks_exact(32) {
        let l = decode_block(&pair[..16], &mut prev[0]);
        let r = decode_block(&pair[16..], &mut prev[1]);
        for i in 0..28 {
            out.push(l[i]);
            out.push(r[i]);
        }
        if ends_stereo(pair) {
            break;
        }
    }
    out
}

/// Whether a stereo pair carries the end flag, on either channel's block.
fn ends_stereo(pair: &[u8]) -> bool {
    (pair[1] | pair[17]) & 1 != 0
}

fn be32(b: &[u8], at: usize) -> u32 {
    u32::from_be_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]])
}

fn le32(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?))
}

// --- clips ----------------------------------------------------------------------------------------

/// A decoded sound: 16-bit samples at their own rate, one or two channels interleaved.
#[derive(Clone, Debug, Default)]
pub struct Clip {
    pub rate: u32,
    pub channels: u8,
    pub pcm: Vec<i16>,
}

impl Clip {
    /// Frames (a sample per channel).
    pub fn frames(&self) -> usize {
        self.pcm.len() / self.channels.max(1) as usize
    }

    pub fn seconds(&self) -> f32 {
        self.frames() as f32 / self.rate.max(1) as f32
    }

    /// A `.VAG` file: the `0x30`-byte header, then mono ADPCM.
    pub fn vag(bytes: &[u8]) -> Result<Clip, String> {
        if bytes.len() < 0x40 {
            return Err(format!("a {}-byte VAG", bytes.len()));
        }
        let size = (be32(bytes, 0x0c) as usize).min(bytes.len() - 0x30);
        let rate = match be32(bytes, 0x10) {
            r @ 4000..=96000 => r,
            _ => 22050,
        };
        Ok(Clip { rate, channels: 1, pcm: decode_mono(&bytes[0x30..0x30 + size]) })
    }

    /// A `.vig` file: the `0x800`-byte header and stereo ADPCM, or a VAG under that name, told apart by
    /// which header's size fits the file (P42 took `Crowd\cheer.vig` for one; it was the archive's
    /// file before it, P49, and every `.vig` on the disc is stereo).
    pub fn vig(bytes: &[u8]) -> Result<Clip, String> {
        if bytes.len() < 0x40 {
            return Err(format!("a {}-byte vig", bytes.len()));
        }
        let size = be32(bytes, 0x0c) as usize;
        // A stream's size runs one block pair past its file (every `.vig` on this disc), so only a
        // file too short for a 0x800 header and one channel is a VAG.
        if bytes.len() < 0x800 + size && 0x30 + size <= bytes.len() {
            return Clip::vag(bytes);
        }
        let rate = match be32(bytes, 0x10) {
            r @ 4000..=96000 => r,
            _ => 44100,
        };
        let end = (0x800 + 2 * size).min(bytes.len());
        Ok(Clip { rate, channels: 2, pcm: decode_stereo(bytes.get(0x800..end).unwrap_or(&[])) })
    }

    /// Either kind, by the name's extension.
    pub fn read(name: &str, bytes: &[u8]) -> Result<Clip, String> {
        if name.to_ascii_lowercase().ends_with(".vig") { Clip::vig(bytes) } else { Clip::vag(bytes) }
    }
}

// --- the sound archive ------------------------------------------------------------------------------

/// One file in `Aud\audio.res`: where its bytes start in the member and how many there are.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BankEntry {
    pub name: String,
    pub at: u64,
    pub size: u64,
}

/// `Aud\audio.res`'s directory.
#[derive(Clone, Debug, Default)]
pub struct Bank {
    pub entries: Vec<BankEntry>,
}

/// How a name is compared: one slash style, one case, no `Aud\` in front.
fn fold(name: &str) -> String {
    let n = name.trim().replace('/', "\\").to_ascii_lowercase();
    n.strip_prefix("aud\\").map(str::to_string).unwrap_or(n)
}

fn without_extension(name: &str) -> &str {
    match name.rfind('.') {
        Some(dot) if !name[dot..].contains('\\') => &name[..dot],
        _ => name,
    }
}

impl Bank {
    /// The directory out of the member's first bytes (the directory ends before `0x6000` on this disc;
    /// 64 KiB is plenty).
    pub fn parse(front: &[u8]) -> Result<Bank, String> {
        let dir = le32(front, 4).ok_or("a sound archive with no header")? as usize + 8;
        // The count, a word nothing here reads, then each record: the name's length, the name, then
        // its offset and size. P49: P42 read the offset and size in front of the name as its own,
        // which gave every name the file before it; the original's own sample lengths (`decel01` is
        // 2.219 s in its RAM, the 28000 bytes after `Decel01.vag`'s name) are the pairing here.
        let count = le32(front, dir).ok_or("the sound archive's directory is past its front")? as usize;
        let mut at = dir + 8;
        let mut raw = Vec::with_capacity(count);
        for _ in 0..count {
            let len = le32(front, at).ok_or("the sound archive's directory runs off its front")? as usize;
            let name = front.get(at + 4..at + 4 + len).ok_or("a name past the front")?;
            at += 4 + len;
            let (off, size) = match (le32(front, at), le32(front, at + 4)) {
                (Some(o), Some(s)) => (o, s),
                _ => return Err("the sound archive's directory runs off its front".to_string()),
            };
            raw.push((off as u64, size as u64, ini::text(name)));
            at += 8;
        }
        // The data starts at the first 0x2000 boundary after the directory.
        let base = (at as u64).div_ceil(0x2000) * 0x2000;
        let entries = raw
            .into_iter()
            .map(|(off, size, name)| BankEntry { name, at: base + off, size })
            .collect();
        Ok(Bank { entries })
    }

    /// A file by the name an `.aud` gives it: under `Aud\` or not, any case, with or without its
    /// extension.
    pub fn find(&self, name: &str) -> Option<&BankEntry> {
        let want = fold(name);
        let bare = without_extension(&want).to_string();
        let exact = self.entries.iter().find(|e| fold(&e.name) == want);
        exact.or_else(|| self.entries.iter().find(|e| without_extension(&fold(&e.name)) == bare))
    }
}

/// The disc's sounds, read on demand and kept once read.
pub struct Library {
    disc: Disc,
    pub bank: Bank,
    cache: HashMap<String, Option<Arc<Clip>>>,
}

impl Library {
    pub fn open(mut disc: Disc) -> Result<Library, String> {
        let front = disc.member_part(BANK, 0, 64 << 10)?;
        let bank = Bank::parse(&front)?;
        Ok(Library { disc, bank, cache: HashMap::new() })
    }

    /// One sound by its `.aud` name, or `None` (said once) when the disc has no such file.
    pub fn clip(&mut self, name: &str) -> Option<Arc<Clip>> {
        let key = fold(name);
        if let Some(c) = self.cache.get(&key) {
            return c.clone();
        }
        let got = match self.bank.find(name).cloned() {
            None => Err(format!("no sound {name}")),
            Some(e) => self
                .disc
                .member_part(BANK, e.at, e.size as usize)
                .and_then(|b| Clip::read(&e.name, &b)),
        };
        let got = match got {
            Ok(c) => Some(Arc::new(c)),
            Err(e) => {
                println!("sound: {e}");
                None
            }
        };
        self.cache.insert(key, got.clone());
        got
    }

    /// How many sounds are decoded and kept, and their samples' bytes (P298a).
    pub fn held(&self) -> (usize, usize) {
        self.cache.values().flatten().fold((0, 0), |(n, b), c| (n + 1, b + c.pcm.len() * 2))
    }

    /// A member of another `.res` (an `.aud` or `music.pb`) as text.
    pub fn text(&mut self, res: &str, member: &str) -> Option<String> {
        let r = self.disc.res(res).ok()?;
        r.read(member).ok().map(|b| ini::text(&b))
    }
}

// --- .aud lists -------------------------------------------------------------------------------------

/// One `.aud` section's sounds: `NumSounds`, then `SoundN` with an optional `SoundNLooping`, the
/// section's own `Looping` the default.
#[derive(Clone, Debug, Default)]
pub struct List {
    pub sounds: Vec<(Arc<Clip>, bool)>,
}

impl List {
    pub fn read(section: Option<&Section>, lib: &mut impl FnMut(&str) -> Option<Arc<Clip>>) -> List {
        let Some(s) = section else { return List::default() };
        let looping = s.get("Looping").is_some_and(truthy);
        let count = s.number("NumSounds").map_or(16, |n| n as usize);
        let mut sounds = Vec::new();
        for i in 1..=count {
            let Some(name) = s.get(&format!("Sound{i}")) else { continue };
            let lp = s.get(&format!("Sound{i}Looping")).map_or(looping, truthy);
            if let Some(c) = lib(name) {
                sounds.push((c, lp));
            }
        }
        List { sounds }
    }

    pub fn is_empty(&self) -> bool {
        self.sounds.is_empty()
    }

    /// The no-repeat pick the original's lists use, on this file's own dice.
    pub fn pick(&self, dice: &mut Dice, last: &mut i32) -> Option<(Arc<Clip>, bool)> {
        let n = self.sounds.len() as i32;
        if n == 0 {
            return None;
        }
        let mut i = if n < 2 { 0 } else { dice.below(n as u32) as i32 };
        if n >= 2 && i == *last {
            i = (i + 1) % n;
        }
        *last = i;
        self.sounds.get(i as usize).cloned()
    }

    /// The sound at `i`, picked by someone else (the simulation's emitters, P202), if the list has one.
    pub fn get(&self, i: i32) -> Option<(Arc<Clip>, bool)> {
        usize::try_from(i).ok().and_then(|i| self.sounds.get(i)).cloned()
    }
}

fn truthy(v: &str) -> bool {
    matches!(v.trim().to_ascii_lowercase().as_str(), "t" | "true" | "1" | "y" | "yes")
}

fn section<'a>(sections: &'a [Section], name: &str) -> Option<&'a Section> {
    sections.iter().find(|s| s.name.eq_ignore_ascii_case(name))
}

/// The host's own generator, for every choice the sound makes. Never the simulation's.
#[derive(Clone, Debug)]
pub struct Dice(u64);

impl Dice {
    pub fn new(seed: u64) -> Dice {
        Dice(seed | 1)
    }

    fn next(&mut self) -> u64 {
        // xorshift64*
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_f491_4f6c_dd1d)
    }

    pub fn below(&mut self, n: u32) -> u32 {
        ((self.next() >> 32) * n as u64 >> 32) as u32
    }

    pub fn unit(&mut self) -> f32 {
        (self.next() >> 40) as f32 / (1u64 << 24) as f32
    }
}

// --- the mixer --------------------------------------------------------------------------------------

/// A voice's handle.
pub type VoiceId = u64;

/// How a sound is to be played.
#[derive(Clone, Copy, Debug)]
pub struct Play {
    pub gain: f32,
    pub pitch: f32,
    pub looping: bool,
    /// Where in the world, and the distances it is at full volume within and silent beyond; `None`
    /// is heard the same by everyone (the crowd's bed, a thunderclap).
    pub at: Option<[f32; 3]>,
    pub near: f32,
    pub far: f32,
    /// Which of the volume sliders it is under.
    pub bus: Bus,
}

impl Default for Play {
    fn default() -> Play {
        Play { gain: 1.0, pitch: 1.0, looping: false, at: None, near: 30.0, far: 150.0, bus: Bus::Effects }
    }
}

/// The sliders a sound can be under besides the music's: the original's Game Audio Options page has
/// Sound FX, Crowd and Engine (P56), and Menu FX, the menus' clicks (P65).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Bus {
    #[default]
    Effects,
    Engine,
    Crowd,
    Menu,
}

struct Voice {
    id: VoiceId,
    clip: Arc<Clip>,
    play: Play,
    /// In the clip's frames.
    pos: f64,
    /// What follows this clip without a gap, and where in this one it takes over (its end if `None`).
    then: Option<(Arc<Clip>, bool, Option<f64>)>,
    /// How many clips this voice has moved on to: the engine reads it to know its chain moved.
    segment: u32,
    /// The gains actually applied, eased toward the target so a change does not click.
    applied: [f32; 2],
    stopping: bool,
    /// Held where it is and silent (the engine's free rev under the limiter's loop).
    paused: bool,
    /// Held where it is and silent because its seat's pause is open (P172): a second hold over
    /// [`Voice::paused`], so a seat paused at the limiter comes back with its free rev still held.
    held: bool,
}

/// One ear: a camera's position and its right-hand direction.
#[derive(Clone, Copy, Debug, Default)]
pub struct Listener {
    pub at: [f32; 3],
    pub right: [f32; 3],
}

/// Every voice and the music, mixed for every listener into one stereo stream.
pub struct Mixer {
    voices: Vec<Voice>,
    next: VoiceId,
    pub listeners: Vec<Listener>,
    pub music: Music,
    /// `0..=1`, the settings' sliders (P56): the music's — the disc's songs and any source but the
    /// folder — the user's own folder's (the original's "User Soundtracks"), and each [`Bus`]'s.
    pub music_volume: f32,
    pub folder_volume: f32,
    pub effects_volume: f32,
    pub engine_volume: f32,
    pub crowd_volume: f32,
    pub menu_volume: f32,
    /// The shootoff's fade (P85): while a rider is near the map's edge, what the music's volume is
    /// scaled by, after it is cut to whole percent as the original's settings keep it.
    pub music_edge: Option<f32>,
    /// Samples rendered since the start.
    pub rendered: u64,
    /// The front end's own music (P65), the original's `UI\UI_001` pair: one stereo loop, under the
    /// music slider, playing while [`Mixer::front_end`] is on in place of the songs.
    pub menu_music: Option<Arc<Clip>>,
    /// Another app's music is playing (P296, iOS's secondary-audio hint): the songs and the menu's
    /// loop are silent, and the engine, effects, crowd and menu clicks are not.
    pub other_audio: bool,
    /// The player took the music back from the other app (P339): its music plays under the hint
    /// until the hint ends, and [`Mixer::take_over_asked`] has the session stop the other app's.
    took_over: bool,
    /// [`Mixer::hear_other_audio`] held the music for the hint (P339), not the player: it lets it go
    /// when the hint ends.
    held_for_other: bool,
    /// A take-over the platform has not acted on yet.
    take_over: bool,
    /// The front end is up: the menu's loop plays and the songs hold where they are, silent even
    /// before the loop has loaded. Off, the ride's songs play. A change fades over [`MENU_FADE`].
    pub front_end: bool,
    /// Where the fade is: 0 the songs alone, 1 the menu's loop alone.
    menu_fade: f32,
    /// The menu loop's place, in its frames.
    menu_pos: f64,
}

/// How long the menu's loop and the ride's songs take to fade one into the other (the port's; the
/// original stops one and starts the other).
pub const MENU_FADE: f32 = 1.0;

/// Where the menu's loop goes back to at its end: its second ADPCM block, which carries the SPU's
/// loop-start flag (the first is the usual silent one).
const MENU_LOOP_FROM: f64 = 28.0;

impl Mixer {
    pub fn new(music: Music) -> Mixer {
        Mixer {
            voices: Vec::new(),
            next: 1,
            listeners: vec![Listener::default()],
            music,
            music_volume: 0.8,
            folder_volume: 0.8,
            effects_volume: 0.8,
            engine_volume: 0.8,
            crowd_volume: 0.8,
            menu_volume: 0.8,
            music_edge: None,
            rendered: 0,
            menu_music: None,
            other_audio: false,
            took_over: false,
            held_for_other: false,
            take_over: false,
            front_end: false,
            menu_fade: 0.0,
            menu_pos: 0.0,
        }
    }

    pub fn play(&mut self, clip: Arc<Clip>, play: Play) -> VoiceId {
        let id = self.next;
        self.next += 1;
        self.voices.push(Voice {
            id,
            clip,
            play,
            pos: 0.0,
            then: None,
            segment: 0,
            applied: [-1.0; 2],
            stopping: false,
            paused: false,
            held: false,
        });
        id
    }

    /// Queue the clip that follows `id`'s, butted on with no gap, at `after` seconds into the playing
    /// clip or at its end.
    pub fn chain(&mut self, id: VoiceId, clip: Arc<Clip>, looping: bool, after: Option<f32>) {
        if let Some(v) = self.voices.iter_mut().find(|v| v.id == id) {
            let at = after.map(|s| s as f64 * v.clip.rate as f64);
            v.then = Some((clip, looping, at));
        }
    }

    /// `(segment, seconds into it, a follower queued)` for a voice still playing.
    pub fn progress(&self, id: VoiceId) -> Option<(u32, f32, bool)> {
        let v = self.voices.iter().find(|v| v.id == id && !v.stopping)?;
        Some((v.segment, (v.pos / v.clip.rate.max(1) as f64) as f32, v.then.is_some()))
    }

    /// The clip a voice is playing now.
    pub fn clip_of(&self, id: VoiceId) -> Option<Arc<Clip>> {
        self.voices.iter().find(|v| v.id == id && !v.stopping).map(|v| v.clip.clone())
    }

    /// The gain a playing voice was last set to.
    pub fn gain_of(&self, id: VoiceId) -> Option<f32> {
        self.voices.iter().find(|v| v.id == id && !v.stopping).map(|v| v.play.gain)
    }

    /// The pitch a playing voice was last set to (V114).
    pub fn pitch_of(&self, id: VoiceId) -> Option<f32> {
        self.voices.iter().find(|v| v.id == id && !v.stopping).map(|v| v.play.pitch)
    }

    pub fn playing(&self, id: VoiceId) -> bool {
        self.progress(id).is_some()
    }

    /// Move a voice, and change its gain and pitch.
    pub fn set(&mut self, id: VoiceId, gain: f32, pitch: f32, at: Option<[f32; 3]>) {
        if let Some(v) = self.voices.iter_mut().find(|v| v.id == id) {
            v.play.gain = gain;
            v.play.pitch = pitch;
            if at.is_some() {
                v.play.at = at;
            }
        }
    }

    /// Hold a voice where it is, silent, or let it go on.
    pub fn pause(&mut self, id: VoiceId, on: bool) {
        if let Some(v) = self.voices.iter_mut().find(|v| v.id == id) {
            v.paused = on;
        }
    }

    /// Hold a voice where it is, silent, for its seat's pause (P172), or let it go on from there.
    /// Apart from [`Mixer::pause`], which the engine note keeps for itself.
    pub fn hold(&mut self, id: VoiceId, on: bool) {
        if let Some(v) = self.voices.iter_mut().find(|v| v.id == id) {
            v.held = on;
        }
    }

    /// Whether a voice is held for its seat's pause.
    pub fn held(&self, id: VoiceId) -> bool {
        self.voices.iter().any(|v| v.id == id && v.held)
    }

    /// The listener nearest a place.
    pub fn nearest(&self, at: [f32; 3]) -> Option<[f32; 3]> {
        let d = |l: &Listener| (0..3).map(|i| (l.at[i] - at[i]).powi(2)).sum::<f32>();
        self.listeners.iter().min_by(|a, b| d(a).total_cmp(&d(b))).map(|l| l.at)
    }

    /// Someone is nearer a place than `far`: a positional sound beyond it is not started.
    pub fn within(&self, at: [f32; 3], far: f32) -> bool {
        self.nearest(at).is_none_or(|l| (0..3).map(|i| (l[i] - at[i]).powi(2)).sum::<f32>() < far * far)
    }

    /// Fade a voice out over a few milliseconds and drop it.
    pub fn stop(&mut self, id: VoiceId) {
        if let Some(v) = self.voices.iter_mut().find(|v| v.id == id) {
            v.stopping = true;
        }
    }

    pub fn stop_all(&mut self) {
        for v in &mut self.voices {
            v.stopping = true;
        }
    }

    pub fn voices(&self) -> usize {
        self.voices.len()
    }

    /// After a mix that panicked twice in a row (B89): every voice stopped, the song skipped and the
    /// menu's loop from its start, so whatever tripped the mix is gone and the next buffer sounds.
    pub fn start_over(&mut self) {
        self.voices.clear();
        self.music.next();
        self.menu_pos = 0.0;
    }

    /// Every voice's clip and gain, in the order they were started.
    pub fn clips(&self) -> Vec<(Arc<Clip>, f32)> {
        self.voices.iter().map(|v| (v.clip.clone(), v.play.gain)).collect()
    }

    /// A voice's left and right gains for the listeners as they stand: the nearest listener's distance
    /// and side, and no side at all when more than one is listening (split screen has no one left or
    /// right).
    fn gains(&self, p: &Play) -> [f32; 2] {
        let g = p.gain * self.bus_volume(p.bus);
        let Some(at) = p.at else { return [g, g] };
        let mut best = (f32::MAX, 0.0);
        for l in &self.listeners {
            let d = [at[0] - l.at[0], at[1] - l.at[1], at[2] - l.at[2]];
            let dist = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
            if dist < best.0 {
                let side = (d[0] * l.right[0] + d[1] * l.right[1] + d[2] * l.right[2]) / dist.max(1e-3);
                best = (dist, side);
            }
        }
        let fade = falloff(best.0, p.near, p.far);
        let pan = if self.listeners.len() == 1 { best.1 * 0.6 } else { 0.0 };
        [g * fade * (1.0 - pan).min(1.0), g * fade * (1.0 + pan).min(1.0)]
    }

    /// A bus's slider.
    pub fn bus_volume(&self, bus: Bus) -> f32 {
        match bus {
            Bus::Effects => self.effects_volume,
            Bus::Engine => self.engine_volume,
            Bus::Crowd => self.crowd_volume,
            Bus::Menu => self.menu_volume,
        }
    }

    /// The gain the song playing is mixed at: the folder's slider for the user's own files, the
    /// music's for the rest — the original's split, where the songs past the disc's thirteen take the
    /// ripped music's volume and the rest the music's.
    pub fn music_gain(&self) -> f32 {
        if self.music_silenced() {
            return 0.0;
        }
        let base = match self.music.now() {
            // A music pack's songs are other games' (MD7), the User Soundtracks' as well.
            Some(id) if id.starts_with(FOLDER) || id.starts_with(MOD) => self.folder_volume,
            _ => self.music_volume,
        };
        match self.music_edge {
            Some(f) => ((((base * 100.0).round() as i32) as f32 * f) as i32).max(0) as f32 / 100.0,
            None => base,
        }
    }

    /// Whether the songs and the menu's loop are silent for another app's music (P296): under the
    /// hint, until the player takes the music back (P339).
    pub fn music_silenced(&self) -> bool {
        self.other_audio && !self.took_over
    }

    /// The platform's secondary-audio hint, heard each buffer (P339). Another app's music starting
    /// holds ours, so the player and Settings show it paused rather than playing in silence; the
    /// player letting it go on under the hint takes the music back ([`Mixer::take_over_asked`]); the
    /// hint ending lets go a hold it made, and the next hint holds it again.
    pub fn hear_other_audio(&mut self, on: bool) {
        if on && !self.other_audio && !self.took_over && !self.music.held() {
            self.music.hold(true);
            self.held_for_other = true;
        }
        if on && self.other_audio && !self.took_over && !self.music.held() {
            self.took_over = true;
            self.take_over = true;
            self.held_for_other = false;
        }
        if !on {
            if self.held_for_other && self.music.held() {
                self.music.hold(false);
            }
            self.held_for_other = false;
            self.took_over = false;
        }
        self.other_audio = on;
    }

    /// Whether the player took the music back since this was last asked (P339): the platform then
    /// has its session stop the other app's music.
    pub fn take_over_asked(&mut self) -> bool {
        std::mem::take(&mut self.take_over)
    }

    /// The fade between the songs and the menu's loop (P65): 0 the songs alone, 1 the loop alone.
    pub fn menu_fade(&self) -> f32 {
        self.menu_fade
    }

    /// The songs, at `gain`, and the menu's loop, faded one into the other as [`Mixer::front_end`]
    /// asks. A song under a full fade holds where it is, for the next ride.
    fn mix_menu_music(&mut self, acc: &mut [f32], gain: f32) {
        let frames = acc.len() / 2;
        let want = if self.front_end { 1.0 } else { 0.0 };
        let from = self.menu_fade;
        let step = frames as f32 / (MENU_FADE * RATE as f32);
        let to = if want > from { (from + step).min(want) } else { (from - step).max(want) };
        self.menu_fade = to;
        let at = |f: usize| from + (to - from) * f as f32 / frames.max(1) as f32;
        if from <= 0.0 && to <= 0.0 {
            // The ride's songs alone, as before the menu had music.
            self.music.mix(acc, gain);
            self.menu_pos = 0.0;
            return;
        }
        if from >= 1.0 && to >= 1.0 {
            self.music.mix(acc, 0.0);
        } else {
            let mut songs = vec![0f32; acc.len()];
            self.music.mix(&mut songs, gain);
            for f in 0..frames {
                let g = 1.0 - at(f);
                acc[f * 2] += songs[f * 2] * g;
                acc[f * 2 + 1] += songs[f * 2 + 1] * g;
            }
        }
        let Some(clip) = self.menu_music.clone() else { return };
        let n = clip.frames();
        if n < 2 {
            return;
        }
        let ch = clip.channels.max(1) as usize;
        let step = clip.rate as f64 / RATE as f64;
        let back = if (MENU_LOOP_FROM as usize) < n - 1 { MENU_LOOP_FROM } else { 0.0 };
        // B89: a shorter loop put in under a place in the last one starts from its own start
        if self.menu_pos >= n as f64 {
            self.menu_pos = 0.0;
        }
        for f in 0..frames {
            let g = if self.music_silenced() { 0.0 } else { self.music_volume } * at(f);
            let i = self.menu_pos as usize;
            let t = (self.menu_pos - i as f64) as f32;
            let j = if i + 1 < n { i + 1 } else { back as usize };
            for c in 0..2 {
                let src = c.min(ch - 1);
                let a = clip.pcm[i * ch + src] as f32;
                let b = clip.pcm[j * ch + src] as f32;
                acc[f * 2 + c] += (a + (b - a) * t) * g;
            }
            self.menu_pos += step;
            // B89: a while, not an if: a loop shorter than a step would else read past its end
            while self.menu_pos >= n as f64 {
                self.menu_pos -= n as f64 - back;
            }
        }
    }

    /// Mix `out.len() / 2` stereo frames.
    pub fn render(&mut self, out: &mut [i16]) {
        let frames = out.len() / 2;
        let mut acc = vec![0f32; frames * 2];
        // The song can change inside the mix; it is mixed at the gain of the one playing as it starts.
        self.music.tend();
        let gain = self.music_gain();
        self.mix_menu_music(&mut acc, gain);
        // About 5 ms to reach a new gain: no clicks, and a stop is gone well inside a frame.
        let ease = 1.0 - (-1.0 / (0.005 * RATE as f32)).exp();
        let targets: Vec<[f32; 2]> = self
            .voices
            .iter()
            .map(|v| if v.stopping { [0.0; 2] } else { self.gains(&v.play) })
            .collect();
        for (v, target) in self.voices.iter_mut().zip(targets) {
            if (v.paused || v.held) && !v.stopping {
                continue;
            }
            if v.applied[0] < 0.0 {
                v.applied = target;
            }
            for f in 0..frames {
                let n = v.clip.frames();
                let end = match &v.then {
                    Some((_, _, Some(at))) => at.min(n as f64),
                    _ => n as f64,
                };
                if v.pos >= end - 1.0 || n < 2 {
                    if let Some((clip, looping, _)) = v.then.take() {
                        v.clip = clip;
                        v.play.looping = looping;
                        v.pos = 0.0;
                        v.segment += 1;
                    } else if v.play.looping && n >= 2 {
                        v.pos -= (n - 1) as f64;
                    }
                    if v.clip.frames() < 2 || v.pos >= v.clip.frames() as f64 - 1.0 {
                        v.stopping = true;
                        v.applied = [0.0; 2];
                        break;
                    }
                }
                let ch = v.clip.channels.max(1) as usize;
                let step = v.clip.rate as f64 / RATE as f64 * v.play.pitch.max(0.01) as f64;
                let i = v.pos as usize;
                let t = (v.pos - i as f64) as f32;
                for c in 0..2 {
                    let src = c.min(ch - 1);
                    let a = v.clip.pcm[i * ch + src] as f32;
                    let b = v.clip.pcm[(i + 1) * ch + src] as f32;
                    v.applied[c] += (target[c] - v.applied[c]) * ease;
                    acc[f * 2 + c] += (a + (b - a) * t) * v.applied[c];
                }
                v.pos += step;
            }
        }
        self.voices.retain(|v| !(v.stopping && v.applied[0] < 1e-3 && v.applied[1] < 1e-3));
        for (o, a) in out.iter_mut().zip(acc) {
            *o = a.clamp(-32768.0, 32767.0) as i16;
        }
        self.rendered += frames as u64;
    }
}

/// Full volume within `near`, silent beyond `far`, and a straight line between (the `.aud`s give the
/// two distances; the curve between them is this port's).
pub fn falloff(dist: f32, near: f32, far: f32) -> f32 {
    if dist <= near {
        1.0
    } else if dist >= far || far <= near {
        0.0
    } else {
        1.0 - (dist - near) / (far - near)
    }
}

// --- music ------------------------------------------------------------------------------------------

/// A song as a source lists it. `id` is `source:name`, which is what the settings keep.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Track {
    pub id: String,
    pub title: String,
    pub artist: String,
}

impl Track {
    /// What the menu shows.
    pub fn label(&self) -> String {
        if self.artist.is_empty() { self.title.clone() } else { format!("{} - {}", self.title, self.artist) }
    }
}

/// A song, playing: stereo frames at its own rate.
pub trait Stream: Send {
    fn rate(&self) -> u32;
    /// Up to `out.len() / 2` frames into `out`, interleaved; 0 at the end.
    fn read(&mut self, out: &mut [i16]) -> usize;
}

/// **Somewhere songs come from.** The disc's tracks first, the user's own folder second; another
/// source is one more of these handed to [`Music::new`].
pub trait MusicSource: Send + Sync {
    /// The prefix its tracks' ids carry.
    fn name(&self) -> &str;
    fn tracks(&self) -> Vec<Track>;
    /// Start a song by its id. May read a disc or a file, so the player calls it off the mixer.
    fn open(&self, id: &str) -> Result<Box<dyn Stream>, String>;
    /// The game a song is from (MD7), which the song lists show beside its title once more than one
    /// game's songs are there. None for the user's own files.
    fn game(&self, _id: &str) -> Option<String> {
        None
    }
}

/// The game the disc's songs are from (MD7), as a music pack's `source.game` names its own.
pub const DISC_GAME: &str = "MX Unleashed";

/// The prefix of a music pack's songs' ids (MD7): `mod:<pack id>/<file stem>`, openmx-mods' standard §4.
pub const MOD: &str = "mod:";

/// The music pack a song's id is from (MD7), or none for the disc's and the folder's songs.
pub fn pack_of_song(id: &str) -> Option<&str> {
    id.strip_prefix(MOD)?.split('/').next()
}

/// What the music folder's songs are listed as among the games (P317): they are no game's.
pub const FOLDER_GAME: &str = "Music Folder";

/// **One game the songs come from** (P317), as Settings, Audio's Songs From lists it: the disc, a
/// music pack, or the music folder, with how many songs it has. Read off the sources, so a new pack
/// is one more of these on its own.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Game {
    /// A music pack's id, or for the others their source's name (`disc`, `folder`).
    pub key: String,
    /// Whether it is a music pack, which the mods folder's switch and `mods_off` turn off.
    pub pack: bool,
    /// As players know it: the pack's `source.game`, the disc's [`DISC_GAME`], or [`FOLDER_GAME`].
    pub name: String,
    pub songs: usize,
}

/// Where a song's game is listed (P317): the disc's first, then the music packs', then the rest.
fn game_rank(id: &str) -> u8 {
    match id.split(':').next() {
        Some("disc") => 0,
        _ if pack_of_song(id).is_some() => 1,
        _ => 2,
    }
}

/// A whole song in memory, decoded block by block as it plays.
pub struct Adpcm {
    data: Vec<u8>,
    at: usize,
    rate: u32,
    prev: [[i32; 2]; 2],
    held: Vec<i16>,
    held_at: usize,
}

impl Adpcm {
    /// A `.vig` file's bytes.
    pub fn vig(bytes: Vec<u8>) -> Adpcm {
        let size = if bytes.len() >= 0x40 { be32(&bytes, 0x0c) as usize } else { 0 };
        let rate = if bytes.len() >= 0x40 { be32(&bytes, 0x10) } else { 44100 };
        let end = (0x800 + 2 * size).min(bytes.len());
        let data = bytes.get(0x800..end).unwrap_or(&[]).to_vec();
        Adpcm { data, at: 0, rate: if (4000..=96000).contains(&rate) { rate } else { 44100 }, prev: [[0; 2]; 2], held: Vec::new(), held_at: 0 }
    }
}

impl Stream for Adpcm {
    fn rate(&self) -> u32 {
        self.rate
    }

    fn read(&mut self, out: &mut [i16]) -> usize {
        let mut n = 0;
        while n * 2 + 1 < out.len() {
            if self.held_at >= self.held.len() {
                let Some(pair) = self.data.get(self.at..self.at + 32) else { break };
                // past the end-flagged pair is filler, not song (decode_stereo)
                self.at = if ends_stereo(pair) { self.data.len() } else { self.at + 32 };
                self.held.clear();
                self.held_at = 0;
                let l = decode_block(&pair[..16], &mut self.prev[0]);
                let r = decode_block(&pair[16..], &mut self.prev[1]);
                for i in 0..28 {
                    self.held.push(l[i]);
                    self.held.push(r[i]);
                }
            }
            out[n * 2] = self.held[self.held_at];
            out[n * 2 + 1] = self.held[self.held_at + 1];
            self.held_at += 2;
            n += 1;
        }
        n
    }
}

/// A decoded clip as a stream: a WAV off the user's folder.
pub struct Pcm {
    clip: Clip,
    at: usize,
}

impl Stream for Pcm {
    fn rate(&self) -> u32 {
        self.clip.rate
    }

    fn read(&mut self, out: &mut [i16]) -> usize {
        let ch = self.clip.channels.max(1) as usize;
        let mut n = 0;
        while n * 2 + 1 < out.len() && self.at < self.clip.frames() {
            let l = self.clip.pcm[self.at * ch];
            let r = self.clip.pcm[self.at * ch + (ch - 1).min(1)];
            out[n * 2] = l;
            out[n * 2 + 1] = r;
            self.at += 1;
            n += 1;
        }
        n
    }
}

/// **The disc's songs**: `music.pb`'s list, each song's `.vig` read out of the sound archive when it
/// starts. A file too short to be a song is left off (P42 found College Kids one; it was the archive's
/// file before it, P49).
pub struct DiscMusic {
    image: PathBuf,
    bank: Bank,
    songs: Vec<(Track, BankEntry)>,
}

/// Shorter than this is not a song.
const SHORTEST_SONG: u64 = 64 << 10;

impl DiscMusic {
    /// The list off an opened disc; `image` is where the disc is, opened again for each song so the
    /// source can live on another thread.
    pub fn read(disc: &mut Disc, image: PathBuf) -> Result<DiscMusic, String> {
        let pb = disc.res("appstart.res")?.read("aud\\music\\music.pb")?;
        let bank = Bank::parse(&disc.member_part(BANK, 0, 64 << 10)?)?;
        let songs = DiscMusic::list(&ini::text(&pb), &bank);
        Ok(DiscMusic { image, bank, songs })
    }

    /// `music.pb`: `[Artists] ArtistN="…"`, then `[Song N]` sections of `Filename`, `Title` and an
    /// artist number. Songs whose file is missing or too short to be a song are left off.
    pub fn list(pb: &str, bank: &Bank) -> Vec<(Track, BankEntry)> {
        let sections = ini::parse(pb);
        let unquote = |s: &str| s.trim().trim_matches('"').to_string();
        let artists = section(&sections, "Artists");
        let mut out = Vec::new();
        for s in sections.iter().filter(|s| s.name.to_ascii_lowercase().starts_with("song ")) {
            let Some(file) = s.get("Filename") else { continue };
            let Some(e) = bank.find(&format!("{file}.vig")) else { continue };
            if e.size < SHORTEST_SONG {
                continue;
            }
            let stem = file.rsplit('\\').next().unwrap_or(file).to_ascii_lowercase();
            let artist = s
                .get("Artist")
                .and_then(|n| artists?.get(&format!("Artist{}", n.trim())))
                .map(unquote)
                .unwrap_or_default();
            let title = s.get("Title").map(unquote).unwrap_or_else(|| stem.clone());
            out.push((Track { id: format!("disc:{stem}"), title, artist }, e.clone()));
        }
        out
    }
}

impl MusicSource for DiscMusic {
    fn name(&self) -> &str {
        "disc"
    }

    fn tracks(&self) -> Vec<Track> {
        self.songs.iter().map(|(t, _)| t.clone()).collect()
    }

    fn open(&self, id: &str) -> Result<Box<dyn Stream>, String> {
        let (_, e) = self.songs.iter().find(|(t, _)| t.id == id).ok_or_else(|| format!("no song {id}"))?;
        let _ = &self.bank;
        let mut disc = Disc::open(&self.image)?;
        let bytes = disc.member_part(BANK, e.at, e.size as usize)?;
        Ok(Box::new(Adpcm::vig(bytes)))
    }

    fn game(&self, _id: &str) -> Option<String> {
        Some(DISC_GAME.to_string())
    }
}

/// **The user's own songs**: every 16-bit PCM `.wav` in one folder, by file name.
pub struct FolderMusic {
    dir: PathBuf,
    files: Vec<(Track, PathBuf)>,
}

impl FolderMusic {
    pub fn scan(dir: &Path) -> FolderMusic {
        let mut files = Vec::new();
        if let Ok(read) = std::fs::read_dir(dir) {
            for e in read.flatten() {
                let path = e.path();
                let is_wav = path.extension().is_some_and(|x| x.eq_ignore_ascii_case("wav"));
                if !is_wav {
                    continue;
                }
                let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                let title = path.file_stem().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                files.push((Track { id: format!("folder:{name}"), title, artist: String::new() }, path));
            }
        }
        files.sort_by(|a, b| a.0.id.cmp(&b.0.id));
        FolderMusic { dir: dir.to_path_buf(), files }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }
}

impl MusicSource for FolderMusic {
    fn name(&self) -> &str {
        "folder"
    }

    fn tracks(&self) -> Vec<Track> {
        self.files.iter().map(|(t, _)| t.clone()).collect()
    }

    fn open(&self, id: &str) -> Result<Box<dyn Stream>, String> {
        let (_, path) = self.files.iter().find(|(t, _)| t.id == id).ok_or_else(|| format!("no song {id}"))?;
        let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let clip = wav(&bytes).ok_or_else(|| format!("{}: not a 16-bit PCM WAV", path.display()))?;
        Ok(Box::new(Pcm { clip, at: 0 }))
    }
}

/// A RIFF WAV's 16-bit PCM (opentennis' `hst-base/src/audio.rs` `pcm_frames`, which this widens to
/// keep the rate and the channel count).
pub fn wav(b: &[u8]) -> Option<Clip> {
    if b.len() < 12 || &b[..4] != b"RIFF" || &b[8..12] != b"WAVE" {
        return None;
    }
    let (mut at, mut fmt) = (12, None);
    while at + 8 <= b.len() {
        let len = le32(b, at + 4)? as usize;
        let body = b.get(at + 8..(at + 8 + len).min(b.len()))?;
        match &b[at..at + 4] {
            b"fmt " if body.len() >= 16 => {
                let format = u16::from_le_bytes([body[0], body[1]]);
                let channels = u16::from_le_bytes([body[2], body[3]]);
                let rate = le32(body, 4)?;
                let bits = u16::from_le_bytes([body[14], body[15]]);
                if format != 1 || bits != 16 || !(1..=2).contains(&channels) {
                    return None;
                }
                fmt = Some((channels as u8, rate));
            }
            b"data" => {
                let (channels, rate) = fmt?;
                let pcm = body.chunks_exact(2).map(|s| i16::from_le_bytes([s[0], s[1]])).collect();
                return Some(Clip { rate, channels, pcm });
            }
            _ => {}
        }
        at += 8 + len + (len & 1);
    }
    None
}

/// The folder source's ids' prefix.
const FOLDER: &str = "folder:";

/// What the settings ask the music to do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Pick {
    Off,
    Shuffle,
    /// Every song in the sources' order, from the one after the last (P56): the original's play
    /// list, which runs through `music.pb`'s songs in turn.
    Order,
    /// One song, over and over.
    Track(String),
}

impl Pick {
    /// The settings' word: `off`, `shuffle`, or a track's id.
    pub fn parse(word: &str) -> Pick {
        match word.trim() {
            "off" => Pick::Off,
            "" | "shuffle" => Pick::Shuffle,
            "order" => Pick::Order,
            id => Pick::Track(id.to_string()),
        }
    }

    pub fn word(&self) -> String {
        match self {
            Pick::Off => "off".to_string(),
            Pick::Shuffle => "shuffle".to_string(),
            Pick::Order => "order".to_string(),
            Pick::Track(id) => id.clone(),
        }
    }
}

/// How many songs back the pause's back control can go (P174).
pub const HISTORY: usize = 20;

/// **The music player**: every source's songs, the pick, and the song playing, resampled to the mix.
pub struct Music {
    sources: Vec<Arc<dyn MusicSource>>,
    pick: Pick,
    dice: Dice,
    last: Option<String>,
    /// A song asked for by name (P56's pause), which plays next whatever the pick would choose.
    asked: Option<String>,
    /// The songs started, the newest (the one playing) last, at most [`HISTORY`] (P174): what the
    /// pause's back control goes back through.
    played: Vec<String>,
    /// The song [`Music::asked`] holds is one gone back to, which is not played again on top.
    going_back: bool,
    /// The pause's player has the music held (P174): the song stays where it is, silent.
    held: bool,
    /// The music packs whose songs are left out (MD7): the Mods page's packs switched off, or every
    /// pack with the mods folder off. `None` is every pack. A song of one already playing plays on.
    packs_off: Option<Vec<String>>,
    /// The other sources whose songs are left out (P317), by name: Songs From's disc or folder off.
    sources_off: Vec<String>,
    playing: Option<(String, Box<dyn Stream>)>,
    opening: Option<(String, Receiver<Result<Box<dyn Stream>, String>>)>,
    /// Open songs on the mixer's own thread (tests) rather than a helper's.
    pub wait: bool,
    /// The song's frames around the read head, and where between them it is.
    buf: Vec<i16>,
    buf_frames: usize,
    pos: f64,
}

impl Music {
    pub fn new(sources: Vec<Arc<dyn MusicSource>>, seed: u64) -> Music {
        Music {
            sources,
            pick: Pick::Off,
            dice: Dice::new(seed),
            last: None,
            asked: None,
            played: Vec::new(),
            going_back: false,
            held: false,
            packs_off: Some(Vec::new()),
            sources_off: Vec::new(),
            playing: None,
            opening: None,
            wait: false,
            buf: Vec::new(),
            buf_frames: 0,
            pos: 0.0,
        }
    }

    /// Every song every source has, but the games switched off (MD7, P317): the disc's first, then
    /// the music packs', then the folder's, each source's in its order.
    pub fn tracks(&self) -> Vec<Track> {
        self.every_track().into_iter().filter(|t| self.pack_on(&t.id)).collect()
    }

    /// Every song every source has, switched off or not, in [`Music::tracks`]' order.
    fn every_track(&self) -> Vec<Track> {
        let mut all: Vec<Track> = self.sources.iter().flat_map(|s| s.tracks()).collect();
        all.sort_by_key(|t| game_rank(&t.id));
        all
    }

    /// Whether a song's game plays (MD7, P317): its pack's switch, or its source's.
    fn pack_on(&self, id: &str) -> bool {
        match (pack_of_song(id), &self.packs_off) {
            (None, _) => !self.sources_off.iter().any(|o| id.split(':').next() == Some(o.as_str())),
            (Some(_), None) => false,
            (Some(p), Some(off)) => !off.iter().any(|o| o == p),
        }
    }

    /// Which of the other sources play (P317): all but `off`'s, by name (`disc`, `folder`). Whether
    /// that changed the songs listed.
    pub fn set_sources_off(&mut self, off: &[String]) -> bool {
        if off == self.sources_off.as_slice() {
            return false;
        }
        let before = self.tracks();
        self.sources_off = off.to_vec();
        before != self.tracks()
    }

    /// Every game the sources have songs from (P317), switched off or not, in [`Music::tracks`]'
    /// order: each pack by its game's name, the songs of one counted.
    pub fn games(&self) -> Vec<Game> {
        let mut out: Vec<Game> = Vec::new();
        for t in self.every_track() {
            let (key, pack) = match pack_of_song(&t.id) {
                Some(p) => (p.to_string(), true),
                None => (t.id.split(':').next().unwrap_or_default().to_string(), false),
            };
            match out.iter_mut().find(|g| g.key == key && g.pack == pack) {
                Some(g) => g.songs += 1,
                None => {
                    let name = match self.game(&t.id) {
                        Some(name) => name,
                        None if pack => key.clone(),
                        None => FOLDER_GAME.to_string(),
                    };
                    out.push(Game { key, pack, name, songs: 1 });
                }
            }
        }
        out
    }

    /// Which music packs play (MD7): with `folder` off none, else all but `off`'s (pack ids; other
    /// words in it are passed over). Whether that changed the songs listed.
    pub fn set_packs(&mut self, folder: bool, off: &[String]) -> bool {
        let want = folder.then(|| off.to_vec());
        if want == self.packs_off {
            return false;
        }
        let before = self.tracks();
        self.packs_off = want;
        before != self.tracks()
    }

    /// Put `source` in place of the one of its name, or after the rest (MD7: the mods folder read
    /// again after the store installed a pack). The song playing plays on.
    pub fn set_source(&mut self, source: Arc<dyn MusicSource>) {
        match self.sources.iter_mut().find(|s| s.name() == source.name()) {
            Some(s) => *s = source,
            None => self.sources.push(source),
        }
    }

    /// The game a song is from (MD7), as its source says.
    pub fn game(&self, id: &str) -> Option<String> {
        self.source(id)?.game(id)
    }

    /// The songs as the lists show them, `(id, label)` (MD7): with more than one game's songs among
    /// them, each label says its game; with the disc's alone, the labels are the titles as before.
    pub fn labels(&self) -> Vec<(String, String)> {
        let tracks = self.tracks();
        let games: Vec<Option<String>> = tracks.iter().map(|t| self.game(&t.id)).collect();
        let mut named: Vec<&String> = games.iter().flatten().collect();
        named.sort();
        named.dedup();
        let many = named.len() > 1;
        tracks
            .iter()
            .zip(games.iter())
            .map(|(t, g)| match (many, g) {
                (true, Some(g)) => (t.id.clone(), format!("{} ({g})", t.label())),
                _ => (t.id.clone(), t.label()),
            })
            .collect()
    }

    pub fn sources(&self) -> Vec<String> {
        self.sources.iter().map(|s| s.name().to_string()).collect()
    }

    pub fn pick(&self) -> &Pick {
        &self.pick
    }

    /// The song playing (or being opened), by id.
    pub fn now(&self) -> Option<&str> {
        self.playing
            .as_ref()
            .map(|(id, _)| id.as_str())
            .or(self.opening.as_ref().map(|(id, _)| id.as_str()))
    }

    /// Change what plays. The same pick again changes nothing; a different one stops the song.
    pub fn set_pick(&mut self, pick: Pick) {
        if pick == self.pick {
            return;
        }
        let keep = matches!((&pick, self.now()), (Pick::Shuffle | Pick::Order, Some(_)) if self.pick != Pick::Off);
        self.pick = pick;
        if !keep {
            self.playing = None;
            self.opening = None;
        }
    }

    /// Skip to the next song.
    pub fn next(&mut self) {
        self.playing = None;
        self.opening = None;
    }

    /// Back to the song before the one playing (P174), and on from it as the pick says; with none
    /// before it, the one playing from its start. Whether there was a song to go to.
    pub fn back(&mut self) -> bool {
        if self.played.len() >= 2 {
            self.played.pop();
        }
        let Some(id) = self.played.last().cloned() else { return false };
        self.asked = Some(id);
        self.going_back = true;
        self.next();
        true
    }

    /// The songs started, oldest first, the one playing last (P174).
    #[allow(dead_code)]
    pub fn played(&self) -> &[String] {
        &self.played
    }

    /// Hold the music where it is, or let it go on (P174's pause/play).
    pub fn hold(&mut self, on: bool) {
        self.held = on;
    }

    pub fn held(&self) -> bool {
        self.held
    }

    /// Play `id` now, and then go on as the pick says (P56): under Shuffle or In Order the song after
    /// it is the pick's, and under Off nothing follows it.
    pub fn play_now(&mut self, id: &str) {
        self.asked = Some(id.to_string());
        self.next();
    }

    fn choose(&mut self) -> Option<String> {
        if let Some(id) = self.asked.take() {
            return Some(id);
        }
        match &self.pick {
            Pick::Off => None,
            // A song of a game switched off is not repeated (P317).
            Pick::Track(id) => self.pack_on(id).then(|| id.clone()),
            Pick::Order => {
                let all = self.tracks();
                let after = self.last.as_deref().and_then(|l| all.iter().position(|t| t.id == l));
                let i = after.map_or(0, |i| (i + 1) % all.len().max(1));
                all.get(i).map(|t| t.id.clone())
            }
            Pick::Shuffle => {
                let all = self.tracks();
                if all.is_empty() {
                    return None;
                }
                let mut i = self.dice.below(all.len() as u32) as usize;
                if all.len() > 1 && self.last.as_deref() == Some(all[i].id.as_str()) {
                    i = (i + 1) % all.len();
                }
                Some(all[i].id.clone())
            }
        }
    }

    fn source(&self, id: &str) -> Option<Arc<dyn MusicSource>> {
        let prefix = id.split(':').next()?;
        self.sources.iter().find(|s| s.name() == prefix).cloned()
    }

    /// Start the next song if none is playing, and take one that has finished opening.
    pub fn tend(&mut self) {
        if let Some((id, rx)) = self.opening.take() {
            match rx.try_recv() {
                Ok(Ok(stream)) => {
                    // The page's console hears each song start (it has no stdout to say it fails on):
                    // what `tests/web.rs` reads for the page's music.
                    #[cfg(target_arch = "wasm32")]
                    crate::web_host::say(&format!("music: playing {id}"));
                    // and the desktop's stdout, which games' songs a ride plays (P317)
                    #[cfg(not(target_arch = "wasm32"))]
                    println!("music: playing {id}");
                    self.playing = Some((id, stream));
                    self.buf_frames = 0;
                    self.pos = 0.0;
                }
                Ok(Err(e)) => {
                    println!("music: {e}");
                    // The page's console too: the browser has no stdout, and a song that will not open is
                    // otherwise only silence there.
                    #[cfg(target_arch = "wasm32")]
                    crate::web_host::say(&format!("music: {e}"));
                    // A song that will not open is not asked for again until the pick changes.
                    if matches!(self.pick, Pick::Track(_)) {
                        self.pick = Pick::Off;
                    }
                }
                Err(TryRecvError::Empty) => self.opening = Some((id, rx)),
                Err(TryRecvError::Disconnected) => {}
            }
            return;
        }
        if self.playing.is_some() {
            return;
        }
        let Some(id) = self.choose() else { return };
        let Some(source) = self.source(&id) else {
            println!("music: no source for {id}");
            self.pick = Pick::Off;
            return;
        };
        self.last = Some(id.clone());
        if !std::mem::take(&mut self.going_back) {
            self.played.push(id.clone());
            if self.played.len() > HISTORY {
                self.played.remove(0);
            }
        }
        let (tx, rx) = std::sync::mpsc::channel();
        let want = id.clone();
        if self.wait {
            let _ = tx.send(source.open(&want));
        } else {
            crate::thread::spawn(move || {
                let _ = tx.send(source.open(&want));
            });
        }
        self.opening = Some((id, rx));
        if self.wait {
            self.tend();
        }
    }

    /// Add the music into a mix of `acc.len() / 2` frames.
    pub fn mix(&mut self, acc: &mut [f32], volume: f32) {
        self.tend();
        if volume <= 0.0 || self.held {
            return;
        }
        let Some((_, stream)) = self.playing.as_mut() else { return };
        let step = stream.rate() as f64 / RATE as f64;
        let mut ended = false;
        for f in 0..acc.len() / 2 {
            // Keep two frames ahead of the read head.
            while self.pos as usize + 1 >= self.buf_frames {
                let keep = if self.buf_frames > 0 { 1 } else { 0 };
                if keep == 1 {
                    let last = [self.buf[(self.buf_frames - 1) * 2], self.buf[(self.buf_frames - 1) * 2 + 1]];
                    self.pos -= (self.buf_frames - 1) as f64;
                    self.buf.clear();
                    self.buf.extend_from_slice(&last);
                } else {
                    self.buf.clear();
                }
                let mut more = [0i16; 2048];
                let n = stream.read(&mut more);
                if n == 0 {
                    ended = true;
                    break;
                }
                self.buf.extend_from_slice(&more[..n * 2]);
                self.buf_frames = keep + n;
            }
            if ended {
                break;
            }
            let i = self.pos as usize;
            let t = (self.pos - i as f64) as f32;
            for c in 0..2 {
                let a = self.buf[i * 2 + c] as f32;
                let b = self.buf[(i + 1) * 2 + c] as f32;
                acc[f * 2 + c] += (a + (b - a) * t) * volume;
            }
            self.pos += step;
        }
        if ended {
            // The next song (or the same one again) starts on the next mix, or now when it opens here.
            self.playing = None;
            self.buf_frames = 0;
            self.pos = 0.0;
            self.tend();
        }
    }
}

// --- the bike's engine ------------------------------------------------------------------------------

// The machine itself is the Sim's (S328b): the original's note draws the game's generator, so the
// Sim runs it on the race's; the shell's mixer runs the same machine here on its own dice.
pub use game_sim::engine_note::{jitter, pick, Bed, Brain, Draw, Hands, Note, Sample, Sounds};

/// One bike's `vehicle_*.aud`.
#[derive(Clone, Debug, Default)]
pub struct BikeSounds {
    pub idle: List,
    pub low: List,
    pub high: List,
    pub power: List,
    pub sputter: List,
    pub decel: List,
    pub clutch: List,
    pub panic: List,
    /// `[Wreck]`, the clank (P144): read by the same loader as a machine's `[<prefix>Wreck]`, with no
    /// prefix.
    pub wreck: MachineWreck,
    /// `LowTorqueSpeed` in feet a second (the file's mph, ×1.46666 as the loader does).
    pub low_torque_speed: f32,
    pub airborne_to_decel: f32,
    pub rev_midpoint: f32,
    /// `OverlapTime`: how long before a sample's end the next one starts under it.
    pub overlap: f32,
    /// `PitchVariance`: the most a sample's pitch is moved either way, in the sound chip's pitch units
    /// (4096 is a sample played at 48 kHz).
    pub pitch_variance: i32,
    /// `DopplerFactor`.
    pub doppler: f32,
    pub near: f32,
    pub far: f32,
}

impl BikeSounds {
    pub fn read(text: &str, lib: &mut impl FnMut(&str) -> Option<Arc<Clip>>) -> BikeSounds {
        let s = ini::parse(text);
        let params = section(&s, "Params");
        // S363: as the game's reader reads a float, truncated to the f32 below (the Sim decides by these).
        let p = |k: &str, d: f32| params.and_then(|p| p.get(k)).map_or(d, |t| game_sim::phy::number(t).0);
        BikeSounds {
            idle: List::read(section(&s, "Idle"), lib),
            low: List::read(section(&s, "LowAccel"), lib),
            high: List::read(section(&s, "HighAccel"), lib),
            power: List::read(section(&s, "Power"), lib),
            sputter: List::read(section(&s, "Sputter"), lib),
            decel: List::read(section(&s, "Decel"), lib),
            clutch: List::read(section(&s, "Clutch"), lib),
            panic: List::read(section(&s, "Panic"), lib),
            wreck: MachineWreck::read(text, "", lib),
            low_torque_speed: (F(p("LowTorqueSpeed", 25.0)) * F(1.46666)).0,
            airborne_to_decel: p("AirborneTimeToDecel", 0.3),
            rev_midpoint: p("RevMidpoint", 0.311),
            overlap: p("OverlapTime", 0.008),
            pitch_variance: p("PitchVariance", 0.0) as i32,
            doppler: p("DopplerFactor", 0.25),
            near: p("MinAttenuationDistance", 20.0),
            far: p("MaxAttenuationDistance", 100.0),
        }
    }

    /// The list a sample is from. `Note::Rev` is `[Panic]`, whose first sample is the free rev and
    /// whose second is the limiter's loop.
    pub fn list(&self, n: Note) -> &List {
        match n {
            Note::Idle => &self.idle,
            Note::LowAccel => &self.low,
            Note::HighAccel => &self.high,
            Note::Power => &self.power,
            Note::Sputter => &self.sputter,
            Note::Decel => &self.decel,
            Note::Clutch => &self.clutch,
            Note::Rev | Note::Panic | Note::Unwind | Note::Off => &self.panic,
        }
    }

    pub fn clip(&self, s: Sample) -> Option<&(Arc<Clip>, bool)> {
        self.list(s.list).sounds.get(s.index)
    }

    /// A sample's own looping flag, and its length in seconds (0 for one the disc lacks).
    pub fn looping(&self, s: Sample) -> bool {
        self.clip(s).is_some_and(|c| c.1)
    }

    pub fn seconds(&self, s: Sample) -> f32 {
        self.clip(s).map_or(0.0, |c| c.0.seconds())
    }
}

impl BikeSounds {
    /// **What the Sim's engine notes decide by** (S363): each list's samples' lengths and looping
    /// flags, the `[Params]` and the hearing distance, as numbers ([`game_sim::engine_note::NoteSounds`]).
    pub fn note_sounds(&self) -> game_sim::engine_note::NoteSounds {
        const LISTS: [Note; 8] = [Note::Idle, Note::LowAccel, Note::HighAccel, Note::Power, Note::Sputter, Note::Decel, Note::Clutch, Note::Rev];
        let lists = LISTS.map(|list| {
            (0..self.count(list)).map(|index| Sample { list, index }).map(|s| (self.seconds(s), self.looping(s))).collect()
        });
        game_sim::engine_note::NoteSounds {
            lists,
            low_torque_speed: self.low_torque_speed,
            airborne_to_decel: self.airborne_to_decel,
            rev_midpoint: self.rev_midpoint,
            overlap: self.overlap,
            pitch_variance: self.pitch_variance,
            far: self.far,
        }
    }
}

impl Sounds for BikeSounds {
    fn count(&self, list: Note) -> usize {
        self.list(list).sounds.len()
    }

    fn looping(&self, s: Sample) -> bool {
        BikeSounds::looping(self, s)
    }

    fn seconds(&self, s: Sample) -> f32 {
        BikeSounds::seconds(self, s)
    }

    fn low_torque_speed(&self) -> f32 {
        self.low_torque_speed
    }

    fn airborne_to_decel(&self) -> f32 {
        self.airborne_to_decel
    }

    fn rev_midpoint(&self) -> f32 {
        self.rev_midpoint
    }

    fn overlap(&self) -> f32 {
        self.overlap
    }

    fn pitch_variance(&self) -> i32 {
        self.pitch_variance
    }
}

impl Draw for Dice {
    fn rand(&mut self) -> i32 {
        (self.next() >> 33) as i32
    }
}

/// **The Doppler shift** as the original's 3-D sound makes it: the speed the bike closes on the ear
/// along the line between them (level components only), in mph truncated, over 1125 (the speed of
/// sound in feet a second, against a speed in mph: the original's own mix of units), times
/// `DopplerFactor`. Only a closing bike is raised; a shift under 0.01, and so every receding bike, is
/// none.
pub fn doppler(factor: f32, at: [f32; 3], vel: [f32; 3], ear: [f32; 3], ear_vel: [f32; 3]) -> f32 {
    let d = [ear[0] - at[0], ear[1] - at[1], ear[2] - at[2]];
    let len = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
    if len < 1e-3 {
        return 1.0;
    }
    let closing = ((vel[0] - ear_vel[0]) * d[0] + (vel[2] - ear_vel[2]) * d[2]) / len;
    let shift = factor * (((closing * 0.68182) as i32) as f32 / 1125.0);
    if shift < 0.01 { 1.0 } else { 1.0 + shift }
}

/// A sample this engine started, while it may still sound.
struct Sounding {
    s: Sample,
    voice: VoiceId,
    /// Its pitch variance, as a rate.
    detune: f32,
}

/// The engine's level in the mix: every engine sample is played at the one volume, then the distance.
const ENGINE_GAIN: f32 = 0.7;

/// The mixer as the engine note's [`Bed`].
struct Bench<'a> {
    mixer: &'a mut Mixer,
    sounds: &'a BikeSounds,
    voices: &'a mut Vec<Sounding>,
    limiter: &'a mut Option<VoiceId>,
    at: [f32; 3],
    pitch: f32,
}

impl Bench<'_> {
    fn start(&mut self, s: Sample) -> Option<VoiceId> {
        let (clip, looping) = self.sounds.clip(s).cloned()?;
        if !self.mixer.within(self.at, self.sounds.far) {
            return None;
        }
        let play = Play {
            gain: ENGINE_GAIN,
            pitch: self.pitch,
            looping,
            at: Some(self.at),
            near: self.sounds.near,
            far: self.sounds.far,
            bus: Bus::Engine,
        };
        Some(self.mixer.play(clip, play))
    }
}

impl Bed for Bench<'_> {
    fn playing(&self, s: Sample) -> bool {
        self.voices.iter().any(|v| v.s == s && self.mixer.playing(v.voice))
    }

    fn position(&self, s: Sample) -> f32 {
        let v = self.voices.iter().rev().find(|v| v.s == s);
        v.and_then(|v| self.mixer.progress(v.voice)).map_or(-1.0, |p| p.1)
    }

    fn stop(&mut self, s: Sample) {
        for v in self.voices.iter().filter(|v| v.s == s) {
            self.mixer.stop(v.voice);
        }
    }

    fn play(&mut self, s: Sample) -> bool {
        // A sample is one voice: starting it again starts it over.
        self.stop(s);
        let Some(voice) = self.start(s) else { return false };
        self.voices.push(Sounding { s, voice, detune: 1.0 });
        true
    }

    fn detune(&mut self, s: Sample, by: i32) {
        let rate = self.sounds.clip(s).map_or(22_050, |c| c.0.rate);
        if let Some(v) = self.voices.iter_mut().rev().find(|v| v.s == s) {
            let own = rate as f32 * 4096.0 / 48_000.0;
            v.detune = ((own + by as f32) / own).max(0.0);
        }
    }

    fn hold(&mut self, on: bool) {
        for v in self.voices.iter().filter(|v| v.s == Sample::REV) {
            self.mixer.pause(v.voice, on);
        }
        if let Some(v) = self.limiter.take() {
            self.mixer.stop(v);
        }
        if on {
            *self.limiter = self.start(Sample::PANIC);
        }
    }
}

/// **One bike's engine note**: the original's machine ([`Brain`]) on this file's own dice, each sample
/// it starts a voice of its own that plays out under the next one unless it is cut.
pub struct Engine {
    pub brain: Brain,
    dice: Dice,
    voices: Vec<Sounding>,
    limiter: Option<VoiceId>,
    /// The nearest ear last frame, for its speed.
    ear: Option<[f32; 3]>,
    /// The Sim's voices last frame, while it follows the Sim's note (S363): each sample and how far in.
    followed: Vec<(Sample, f32)>,
}

impl Engine {
    pub fn new(seed: u64) -> Engine {
        Engine { brain: Brain::new(), dice: Dice::new(seed), voices: Vec::new(), limiter: None, ear: None, followed: Vec::new() }
    }

    pub fn note(&self) -> Note {
        self.brain.note
    }

    /// The Doppler shift at the nearest ear, whose speed is measured from last frame.
    fn ear_pitch(&mut self, h: &Hands, dt: f32, mixer: &Mixer, sounds: &BikeSounds) -> f32 {
        let ear = mixer.nearest(h.at);
        let ear_vel = match (ear, self.ear) {
            (Some(e), Some(was)) if dt > 0.0 => [(e[0] - was[0]) / dt, (e[1] - was[1]) / dt, (e[2] - was[2]) / dt],
            _ => [0.0; 3],
        };
        self.ear = ear;
        ear.map_or(1.0, |e| doppler(sounds.doppler, h.at, h.vel, e, ear_vel))
    }

    /// One frame: the machine, then every voice moved to the bike and shifted for its speed.
    pub fn update(&mut self, h: &Hands, dt: f32, mixer: &mut Mixer, sounds: &BikeSounds) {
        self.followed.clear();
        let pitch = self.ear_pitch(h, dt, mixer, sounds);
        let mut bench = Bench {
            mixer,
            sounds,
            voices: &mut self.voices,
            limiter: &mut self.limiter,
            at: h.at,
            pitch,
        };
        // The idle the loader queues is started by the emitter when it is not sounding.
        if self.brain.current == Sample::IDLE && self.brain.note == Note::Idle && !bench.playing(Sample::IDLE) {
            bench.play(Sample::IDLE);
        }
        self.brain.frame(h, dt, sounds, &mut bench, &mut self.dice);
        for v in &self.voices {
            mixer.set(v.voice, ENGINE_GAIN, v.detune * pitch, Some(h.at));
        }
        if let Some(v) = self.limiter {
            mixer.set(v, ENGINE_GAIN, pitch, Some(h.at));
        }
        self.voices.retain(|v| mixer.playing(v.voice));
    }

    /// **One frame of the Sim's note** (S363): `note` is the bike's engine note as the Sim ran it — its
    /// picks and pitch draws on the game's generator — and the mixer plays its voices: each sample the
    /// Sim started since last frame (new, or its clock gone back) starts with the variance the Sim drew,
    /// one the Sim no longer sounds stops, the limiter's hold pauses the rev and plays `[Panic]`'s loop.
    /// The machine takes the Sim's state, so [`Engine::update`] goes on from it on this file's dice.
    pub fn follow(&mut self, note: &game_sim::engine_note::RiderNote, h: &Hands, dt: f32, mixer: &mut Mixer, sounds: &BikeSounds) {
        let pitch = self.ear_pitch(h, dt, mixer, sounds);
        let sim = &note.voices.voices;
        for v in self.voices.iter().filter(|v| !sim.iter().any(|w| w.s == v.s)) {
            mixer.stop(v.voice);
        }
        self.voices.retain(|v| sim.iter().any(|w| w.s == v.s));
        let mut bench = Bench { mixer, sounds, voices: &mut self.voices, limiter: &mut self.limiter, at: h.at, pitch };
        for w in sim {
            let seen = self.followed.iter().find(|f| f.0 == w.s).map(|f| f.1);
            let started = match seen {
                Some(at) => w.at.0 < at,
                None => !bench.voices.iter().any(|v| v.s == w.s),
            };
            if started && bench.play(w.s) {
                bench.detune(w.s, w.detune);
            }
            for v in bench.voices.iter().filter(|v| v.s == w.s) {
                bench.mixer.pause(v.voice, w.paused);
            }
        }
        let held = sim.iter().any(|w| w.s == Sample::REV && w.paused);
        if held != bench.limiter.is_some() {
            bench.hold(held);
        }
        self.followed = sim.iter().map(|w| (w.s, w.at.0)).collect();
        self.brain = note.brain.clone();
        for v in &self.voices {
            mixer.set(v.voice, ENGINE_GAIN, v.detune * pitch, Some(h.at));
        }
        if let Some(v) = self.limiter {
            mixer.set(v, ENGINE_GAIN, pitch, Some(h.at));
        }
        self.voices.retain(|v| mixer.playing(v.voice));
    }

    /// Quiet the engine (the rider left the bike for the plane); it comes back at the idle.
    pub fn silence(&mut self, mixer: &mut Mixer) {
        for v in self.voices.drain(..) {
            mixer.stop(v.voice);
        }
        if let Some(v) = self.limiter.take() {
            mixer.stop(v);
        }
        self.brain = Brain::new();
        self.followed.clear();
    }

    /// Every voice the engine has going: its samples and the limiter's loop.
    pub fn voices(&self) -> impl Iterator<Item = VoiceId> + '_ {
        self.voices.iter().map(|v| v.voice).chain(self.limiter)
    }

    /// The voice of the note's own sample, while it sounds.
    pub fn voice(&self) -> Option<VoiceId> {
        self.voices.iter().rev().find(|v| v.s == self.brain.current).map(|v| v.voice)
    }
}

// --- the plane's engine -----------------------------------------------------------------------------

/// One of `carengine.aud`'s loops: a sample, and its volume (percent) and rate offset (Hz from the
/// file's `OriginalSampleRatePS2`) keyed on the engine's revolutions.
#[derive(Clone, Debug)]
pub struct Loop {
    pub clip: Arc<Clip>,
    pub keys: Vec<(f32, f32, f32)>,
}

/// A keyed-loop engine (`carengine.aud`'s `[biplane]`).
#[derive(Clone, Debug, Default)]
pub struct LoopEngine {
    pub loops: Vec<Loop>,
    pub max_rpm: f32,
    pub base_rate: f32,
    pub near: f32,
    pub far: f32,
}

impl LoopEngine {
    pub fn read(text: &str, profile: &str, lib: &mut impl FnMut(&str) -> Option<Arc<Clip>>) -> LoopEngine {
        let s = ini::parse(text);
        let Some(p) = section(&s, profile) else { return LoopEngine::default() };
        let count = p.number("NumberOfEngineLoops").unwrap_or(0.0) as usize;
        let mut loops = Vec::new();
        for i in 1..=count {
            let Some(l) = section(&s, &format!("{profile}Loop{i}")) else { continue };
            let Some(clip) = l.get("Filename").and_then(&mut *lib) else { continue };
            let n = l.number("NumberOfKeys").unwrap_or(0.0) as usize;
            let keys = (1..=n)
                .filter_map(|k| {
                    Some((
                        l.number(&format!("key{k}RPM"))?,
                        l.number(&format!("key{k}Vol"))?,
                        l.number(&format!("key{k}Rate"))?,
                    ))
                })
                .collect();
            loops.push(Loop { clip, keys });
        }
        LoopEngine {
            loops,
            max_rpm: p.number("MaxRPM").unwrap_or(5000.0),
            base_rate: p.number("OriginalSampleRatePS2").unwrap_or(22050.0),
            near: p.number("AttenuationMinDistance").unwrap_or(80.0),
            far: p.number("AttenuationMaxDistance").unwrap_or(700.0),
        }
    }

    /// One loop's `(volume 0..1, pitch)` at `rpm`, interpolated between its keys; silent outside them.
    pub fn at(&self, l: &Loop, rpm: f32) -> (f32, f32) {
        let k = &l.keys;
        if k.is_empty() || rpm < k[0].0 || rpm > k[k.len() - 1].0 {
            return (0.0, 1.0);
        }
        let i = k.iter().rposition(|key| key.0 <= rpm).unwrap_or(0).min(k.len().saturating_sub(2));
        let (a, b) = (k[i], k[(i + 1).min(k.len() - 1)]);
        let t = if b.0 > a.0 { (rpm - a.0) / (b.0 - a.0) } else { 0.0 };
        let vol = (a.1 + (b.1 - a.1) * t) / 100.0;
        let rate = a.2 + (b.2 - a.2) * t;
        (vol, ((self.base_rate + rate) / self.base_rate).max(0.05))
    }
}

/// The plane's engine playing: one voice per loop.
#[derive(Default)]
pub struct PlaneNote {
    voices: Vec<VoiceId>,
}

impl PlaneNote {
    /// `note` is the flight's engine note, `0..1` of its range.
    pub fn update(&mut self, mixer: &mut Mixer, e: &LoopEngine, note: f32, at: [f32; 3]) {
        if self.voices.is_empty() {
            for l in &e.loops {
                let play = Play { gain: 0.0, looping: true, at: Some(at), near: e.near, far: e.far, bus: Bus::Engine, ..Play::default() };
                self.voices.push(mixer.play(l.clip.clone(), play));
            }
        }
        let rpm = note.clamp(0.0, 1.0) * e.max_rpm;
        for (v, l) in self.voices.iter().zip(&e.loops) {
            let (vol, pitch) = e.at(l, rpm);
            mixer.set(*v, vol * 0.6, pitch, Some(at));
        }
    }

    pub fn silence(&mut self, mixer: &mut Mixer) {
        for v in self.voices.drain(..) {
            mixer.stop(v);
        }
    }
}

// --- the cars' engine (S247) ------------------------------------------------------------------------

/// The cars' `carengine.aud` profiles: each car machine's directory name.
pub const CAR_PROFILES: [&str; 3] = ["buggy", "baja", "monstertruck"];

/// One of a car's `carengine.aud` loops as the original's keyed-loop voice holds it: the sample, and
/// its keys `(rpm, volume percent, rate)` read as integers, each rate turned to the sound chip's pitch
/// word as it is read: `(OriginalSampleRatePS2 + rate) × 4096 / 48000`, truncated (4096 plays at
/// 48 kHz).
#[derive(Clone, Debug)]
pub struct CarLoop {
    pub clip: Arc<Clip>,
    pub keys: Vec<(i32, i32, i32)>,
}

/// **A car's engine voice**, `carengine.aud`'s `[buggy]`, `[baja]` or `[monstertruck]` (the machine's
/// directory name, any case) and its `<name>Loop1..n`, as the original's keyed-loop voice reads them.
/// The defaults are the reader's own: `ThrottleThreshold` 0.9, `OffThrottleVolume` 1, both ramp times
/// 0, `DopplerFactor` 0.25, `OriginalSampleRatePS2` 44100, `MinRPM` and `MaxRPM` 0.
#[derive(Clone, Debug, Default)]
pub struct CarEngine {
    pub name: String,
    pub loops: Vec<CarLoop>,
    pub min_rpm: i32,
    pub max_rpm: i32,
    /// `AttenuationMinDistance`, `AttenuationMaxDistance`, feet.
    pub near: f32,
    pub far: f32,
    /// `ThrottleThreshold`: the throttle at and over which the voice is on the gas.
    pub threshold: f32,
    /// `1 − OffThrottleVolume`: how much of the volume the gas's ramps move.
    pub off_cut: f32,
    /// `OnThrottleVolumeRampTime`, `OffThrottleVolumeRampTime`, seconds.
    pub on_ramp: f32,
    pub off_ramp: f32,
    pub doppler: f32,
}

impl CarEngine {
    pub fn read(text: &str, name: &str, lib: &mut impl FnMut(&str) -> Option<Arc<Clip>>) -> CarEngine {
        let s = ini::parse(text);
        let Some(p) = section(&s, name) else { return CarEngine::default() };
        let int = |sec: &Section, key: &str| sec.number(key).unwrap_or(0.0) as i32;
        let base = p.number("OriginalSampleRatePS2").map_or(44100, |r| r as i32);
        let mut loops = Vec::new();
        for i in 1..=int(p, "NumberOfEngineLoops") {
            let Some(l) = section(&s, &format!("{name}Loop{i}")) else { continue };
            let Some(clip) = l.get("Filename").and_then(&mut *lib) else { continue };
            let keys = (1..=int(l, "NumberOfKeys"))
                .map(|k| {
                    let rate = (base + int(l, &format!("Key{k}Rate"))) as i64 * 4096 / 48000;
                    (int(l, &format!("Key{k}RPM")), int(l, &format!("Key{k}Vol")), rate as i32)
                })
                .collect();
            loops.push(CarLoop { clip, keys });
        }
        CarEngine {
            name: name.to_string(),
            loops,
            min_rpm: int(p, "MinRPM"),
            max_rpm: int(p, "MaxRPM"),
            near: p.number("AttenuationMinDistance").unwrap_or(80.0),
            far: p.number("AttenuationMaxDistance").unwrap_or(700.0),
            threshold: p.number("ThrottleThreshold").unwrap_or(0.9),
            off_cut: 1.0 - p.number("OffThrottleVolume").unwrap_or(1.0),
            on_ramp: p.number("OnThrottleVolumeRampTime").unwrap_or(0.0),
            off_ramp: p.number("OffThrottleVolumeRampTime").unwrap_or(0.0),
            doppler: p.number("DopplerFactor").unwrap_or(0.25),
        }
    }

    /// The revs the loops are keyed on: the drivetrain's sound pitch (`pitch`, in revs) over the
    /// engine's top revs (`top`, its torque table's last), times `MaxRPM`, held to `MinRPM..MaxRPM`.
    pub fn revs(&self, pitch: f32, top: f32) -> f32 {
        let (lo, hi) = (self.min_rpm as f32, self.max_rpm as f32);
        let r = hi * (pitch / top);
        let r = if lo < r { r } else { lo };
        if r < hi { r } else { hi }
    }

    /// One loop's `(volume percent, pitch word)` at `rpm`, its volume scaled by `gain`: silent below
    /// its first key or over its last; a key's own on a key; otherwise between the last key under the
    /// revs and the first over them, the steps truncated as the original's integers are.
    pub fn key(l: &CarLoop, rpm: f32, gain: f32) -> (i32, Option<i32>) {
        let k = &l.keys;
        let (Some(first), Some(last)) = (k.first(), k.last()) else { return (0, None) };
        if rpm < first.0 as f32 || (last.0 as f32) < rpm {
            return (0, None);
        }
        if let Some(on) = k.iter().find(|key| key.0 as f32 == rpm) {
            return (((on.1 as f32) * gain) as i32, Some(on.2));
        }
        let lo = k[..k.len().saturating_sub(1)].iter().rev().find(|key| (key.0 as f32) < rpm).unwrap_or(first);
        let hi = k[1..].iter().find(|key| rpm < key.0 as f32).unwrap_or(last);
        let t = (rpm - lo.0 as f32) / (hi.0 - lo.0) as f32;
        let vol = (lo.1 + (t * (hi.1 - lo.1) as f32) as i32) as f32 * gain;
        (vol as i32, Some(lo.2 + (t * (hi.2 - lo.2) as f32) as i32))
    }
}

/// The gas's hold on a car's engine volume, the voice's own state: whether it was on the gas at the
/// last frame, and what is left of the ramp it started then.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CarGas {
    pub on: bool,
    pub left: f32,
}

impl CarGas {
    /// One frame on `throttle` (the car's gas after its rate limit, the engine's throttle): the gain
    /// the loops play at this frame, and the ramp run down by `dt` after.
    ///
    /// On the gas (`throttle ≥ ThrottleThreshold`) the gain is `1 − cut × left / on_ramp`, the ramp
    /// restarted at `OnThrottleVolumeRampTime` on the frame the gas comes on; off it, `1 − cut + cut ×
    /// left / on_ramp`, restarted at `OffThrottleVolumeRampTime` on the frame it goes off. Both divide
    /// by the *on* ramp, as the original's do. A zero on ramp (none on the disc) reads as no ramp left.
    pub fn frame(&mut self, e: &CarEngine, throttle: f32, dt: f32) -> f32 {
        let on = e.threshold <= throttle;
        if on && !self.on {
            self.left = e.on_ramp;
        } else if !on && self.on {
            self.left = e.off_ramp;
        }
        let share = if e.on_ramp > 0.0 { self.left / e.on_ramp } else { 0.0 };
        let gain = if on { 1.0 - e.off_cut * share } else { (1.0 - e.off_cut) + e.off_cut * share };
        self.on = on;
        if 0.0 < self.left {
            self.left = (self.left - dt).max(0.0);
        }
        gain
    }
}

/// What a driven car's engine voice reads in a tick, after the tick (S247).
#[derive(Clone, Copy, Debug, Default)]
pub struct CarFrame {
    /// The machine's directory name, its `carengine.aud` profile: `buggy`, `baja`, `monstertruck`.
    pub profile: &'static str,
    /// The drivetrain's sound pitch, in revs (`game_sim::car::Drivetrain::pitch`).
    pub pitch: f32,
    /// The engine's top revs, its torque table's last (`Drivetrain::redline`).
    pub top: f32,
    /// The gas after its rate limit (`game_sim::car::Controls::throttle`): the voice's load.
    pub throttle: f32,
    pub at: [f32; 3],
    pub vel: [f32; 3],
}

/// A driven car's engine playing: one looped voice per loop, started the first frame and stopped by
/// [`CarNote::silence`] (the switch off the car).
#[derive(Default)]
pub struct CarNote {
    voices: Vec<VoiceId>,
    gas: CarGas,
    ear: Option<[f32; 3]>,
    /// The revs the loops were last keyed on.
    pub revs: f32,
}

impl CarNote {
    pub fn update(&mut self, mixer: &mut Mixer, e: &CarEngine, f: &CarFrame, dt: f32) {
        if self.voices.is_empty() {
            for l in &e.loops {
                let play = Play { gain: 0.0, looping: true, at: Some(f.at), near: e.near, far: e.far, bus: Bus::Engine, ..Play::default() };
                self.voices.push(mixer.play(l.clip.clone(), play));
            }
        }
        let ear = mixer.nearest(f.at);
        let ear_vel = match (ear, self.ear) {
            (Some(n), Some(was)) if dt > 0.0 => [(n[0] - was[0]) / dt, (n[1] - was[1]) / dt, (n[2] - was[2]) / dt],
            _ => [0.0; 3],
        };
        self.ear = ear;
        let shift = ear.map_or(1.0, |n| doppler(e.doppler, f.at, f.vel, n, ear_vel));
        let gain = self.gas.frame(e, f.throttle, dt);
        self.revs = e.revs(f.pitch, f.top);
        for (v, l) in self.voices.iter().zip(&e.loops) {
            let (vol, word) = CarEngine::key(l, self.revs, gain);
            // The pitch word's rate against the sample's own: the word plays at `word × 48000 / 4096` Hz.
            // A silenced loop keeps the pitch it had, as the original sets only its volume.
            let pitch = match word {
                Some(w) => (w as f32 * 48000.0 / 4096.0 / l.clip.rate.max(1) as f32).max(0.05),
                None => mixer.pitch_of(*v).unwrap_or(1.0) / shift,
            };
            mixer.set(*v, ENGINE_GAIN * vol.max(0) as f32 / 100.0, pitch * shift, Some(f.at));
        }
    }

    pub fn silence(&mut self, mixer: &mut Mixer) {
        for v in self.voices.drain(..) {
            mixer.stop(v);
        }
        self.gas = CarGas::default();
        self.ear = None;
    }

    pub fn voices(&self) -> &[VoiceId] {
        &self.voices
    }
}

// --- the helicopter's engine (V114) -----------------------------------------------------------------

/// **The Kiowa's engine**, `otherengine.aud`'s `[Helicopter]`: one looped sample (`EngineLoop`), not
/// keyed like the plane's. The helicopter's sound setup reads the section with the keys' own defaults
/// and starts the loop at once, placed on the body and following it; its rate is read off the
/// controller's filtered collective every frame ([`HeliEngine::rate`]). Its volume does not move.
#[derive(Clone, Debug, Default)]
pub struct HeliEngine {
    pub clip: Option<Arc<Clip>>,
    /// `PitchVariance` (an integer, 0): how many hertz the rate moves either way of the sample's own.
    pub variance: i32,
    /// `MinSoundDistance` (100) and `MaxSoundDistance` (300), feet.
    pub near: f32,
    pub far: f32,
    /// `DopplerFactor` (0.25).
    pub doppler: f32,
}

impl HeliEngine {
    pub fn read(text: &str, lib: &mut impl FnMut(&str) -> Option<Arc<Clip>>) -> HeliEngine {
        let s = ini::parse(text);
        let Some(p) = section(&s, "Helicopter") else { return HeliEngine::default() };
        HeliEngine {
            clip: p.get("EngineLoop").and_then(&mut *lib),
            variance: p.number("PitchVariance").unwrap_or(0.0) as i32,
            near: p.number("MinSoundDistance").unwrap_or(100.0),
            far: p.number("MaxSoundDistance").unwrap_or(300.0),
            doppler: p.number("DopplerFactor").unwrap_or(0.25),
        }
    }

    /// The loop's rate in hertz at the filtered collective `c` (0 descending, ½ holding, 1 climbing),
    /// as the original's ranged loop sets it each frame: its input less the range's low end (0), over
    /// its high end (1), doubled, `f = 2c`, and the rate `own − variance + (variance × f)`, the product truncated to a whole hertz.
    /// Holding, the sample plays at its own rate; climbing, `variance` above it; descending, below.
    pub fn rate(own: u32, variance: i32, c: f32) -> i32 {
        let f = c * 2.0;
        (variance as f32 * f) as i32 + (own as i32 - variance)
    }

    /// [`HeliEngine::rate`] as the mixer's pitch, against the sample's own rate.
    pub fn pitch(&self, c: f32) -> f32 {
        let Some(clip) = &self.clip else { return 1.0 };
        let own = clip.rate.max(1);
        (HeliEngine::rate(own, self.variance, c) as f32 / own as f32).max(0.05)
    }
}

/// The Kiowa's engine playing: its one voice, started the first frame and stopped by
/// [`HeliNote::silence`].
#[derive(Default)]
pub struct HeliNote {
    voice: Option<VoiceId>,
    ear: Option<[f32; 3]>,
}

impl HeliNote {
    /// One frame: `c` is the controller's filtered collective (`game_sim::kiowa::Commands::filtered`),
    /// `at` and `vel` the body's place and velocity, for the distance and the Doppler shift.
    pub fn update(&mut self, mixer: &mut Mixer, e: &HeliEngine, c: f32, at: [f32; 3], vel: [f32; 3], dt: f32) {
        let Some(clip) = &e.clip else { return };
        let ear = mixer.nearest(at);
        let ear_vel = match (ear, self.ear) {
            (Some(n), Some(was)) if dt > 0.0 => [(n[0] - was[0]) / dt, (n[1] - was[1]) / dt, (n[2] - was[2]) / dt],
            _ => [0.0; 3],
        };
        self.ear = ear;
        let shift = ear.map_or(1.0, |n| doppler(e.doppler, at, vel, n, ear_vel));
        let voice = *self.voice.get_or_insert_with(|| {
            let play = Play { gain: 0.0, looping: true, at: Some(at), near: e.near, far: e.far, bus: Bus::Engine, ..Play::default() };
            mixer.play(clip.clone(), play)
        });
        mixer.set(voice, ENGINE_GAIN, e.pitch(c) * shift, Some(at));
    }

    pub fn silence(&mut self, mixer: &mut Mixer) {
        if let Some(v) = self.voice.take() {
            mixer.stop(v);
        }
        self.ear = None;
    }

    pub fn voice(&self) -> Option<VoiceId> {
        self.voice
    }
}

/// What the Kiowa's sounds read in a tick, after the tick (V114): the controller's filtered
/// collective, where the body is and how fast it goes, and what its wreck clank reads.
#[derive(Clone, Copy, Debug, Default)]
pub struct HeliFrame {
    /// `game_sim::kiowa::Commands::filtered`: 1 climbing, ½ holding, 0 descending.
    pub collective: f32,
    pub at: [f32; 3],
    pub vel: [f32; 3],
    /// The wreck word, the collision record's touching flag and the body's shock peak. The wreck
    /// stops the loop and the put-back starts it again, as the plane's (the helicopter's wreck calls
    /// the loop's stop slot, its unwreck the start slot).
    pub crash: PlaneCrash,
}

impl HeliFrame {
    /// The flown helicopter's, off its flight and its ride after the tick.
    pub fn of(k: &game_sim::kiowa::Kiowa, r: &game_sim::kiowa::Ride, touching: bool) -> HeliFrame {
        let (p, v, peak) = (r.body.position, r.body.velocity, r.body.shock_peak);
        HeliFrame {
            collective: k.commands.filtered.0,
            at: [p.x(), p.y(), p.z()],
            vel: [v.x(), v.y(), v.z()],
            crash: PlaneCrash { wrecked: r.crash.reason != 0, touching, impulse: length([peak.x(), peak.y(), peak.z()]) },
        }
    }
}

/// What MX vs. ATV's quad's sounds read in a tick, after the tick (MD162). Its engine note is the
/// bike's class in the original too (the same lists, states and decision), wired to the quad's own
/// words: any wheel down, the gas lever after its cut (not the rate-limited throttle MX Unleashed's
/// bike gives it), the body's speed and the clutch lever as pressed, with its throttle lock
/// ([`Hands::throttle_locked`]). Nothing reads the engine's rpm. Its `[Wreck]` clank is the plane's
/// emitter on the quad's words.
#[derive(Clone, Copy, Debug, Default)]
pub struct AtvFrame {
    pub hands: Hands,
    /// The wreck word, the collision record's touching flag and the length of the peak-rates vector
    /// the contacts leave.
    pub crash: PlaneCrash,
}

impl AtvFrame {
    /// The ridden quad's, off its ride after the tick. While it is down the hands are off the levers
    /// ([`Hands::wrecked`]).
    pub fn of<R>(r: &game_sim::quad::Ride<R>) -> AtvFrame {
        let (p, v, a) = (r.body.position, r.body.velocity, r.q.attitude);
        let down = r.wrecked.as_ref().is_some_and(|w| w.reason != 0);
        let hands = Hands {
            grounded: r.q.on_ground,
            gas: r.q.gas.0,
            clutch: r.bike.clutch.0,
            speed: r.q.speed_len.0,
            at: [p.x(), p.y(), p.z()],
            vel: [v.x(), v.y(), v.z()],
        };
        let touching = r.recorded.as_ref().is_some_and(|x| x.record.touching);
        AtvFrame {
            hands: hands.throttle_locked(r.bike.held.lock.throttle).wrecked(down),
            crash: PlaneCrash { wrecked: down, touching, impulse: length([a.x(), a.y(), a.z()]) },
        }
    }
}

// --- the rider, the world, and no landing ------------------------------------------------------

/// `rider.aud`: the voice's two wreck lists.
#[derive(Clone, Debug, Default)]
pub struct RiderSounds {
    pub fall: List,
    pub impact: List,
    pub near: f32,
    pub far: f32,
    /// `[Params]`' `MinImpulse`: how fast the thrown body must be going for a touch to cry out
    /// ([`RiderVoice`], P180).
    pub min_impulse: f32,
}

impl RiderSounds {
    pub fn read(text: &str, lib: &mut impl FnMut(&str) -> Option<Arc<Clip>>) -> RiderSounds {
        let s = ini::parse(text);
        let params = section(&s, "Params");
        RiderSounds {
            fall: List::read(section(&s, "Fall"), lib),
            impact: List::read(section(&s, "IMPACT"), lib),
            near: params.and_then(|p| p.number("MinDistance")).unwrap_or(30.0),
            far: params.and_then(|p| p.number("MaxDistance")).unwrap_or(150.0),
            min_impulse: params.and_then(|p| p.number("MinImpulse")).unwrap_or(12.8),
        }
    }
}

/// What the rider's voice reads of the thrown body in a tick, after the tick (P180).
#[derive(Clone, Copy, Debug, Default)]
pub struct RiderBody {
    /// Wrecked, for any reason but the shootoff's 13.
    pub down: bool,
    /// Something of the body is on the ground.
    pub touching: bool,
    /// How fast the body is going.
    pub speed: f32,
    /// Where the body is.
    pub at: [f32; 3],
}

impl RiderBody {
    /// The thrown body after the tick: the ragdoll's own sensors when the ride runs one, else the one
    /// point the wreck has for the rider — the same two the body's settle test reads.
    pub fn of(rider: &game_sim::rider::Rider) -> RiderBody {
        let reason = rider.state.wreck.map_or(0, |w| w.0 as i32);
        let (touching, vel) = match (rider.ragdoll.as_ref(), rider.crash.as_ref()) {
            (Some(doll), _) => (doll.sensed.touching, doll.sensed.vel),
            (None, Some(down)) => (down.landed, down.rider_vel),
            (None, None) => return RiderBody::default(),
        };
        let at = game_sim::rider::Rider::main_bone(&rider.ride, None, rider.ragdoll.as_ref(), rider.crash.as_ref());
        RiderBody {
            down: reason != 0 && reason != 13,
            touching,
            speed: length([vel.x(), vel.y(), vel.z()]),
            at: [at.x(), at.y(), at.z()],
        }
    }
}

/// **What an online seat's rider said** (P184), read off the ride as it is drawn rather than off the
/// rider's own frames, which online run inside the session — some of them twice, when a late pad
/// rolls the ride back. A wreck entry is the rider's wreck reason going from none to some between
/// two drawn frames, and a landed trick the bike coming down between them, off the ground with a
/// trick asked for before and on it after, with no wreck. A tick rolled back and run again to the
/// same wreck draws the wreck both times, and is heard once; one that runs out differently takes
/// the wreck back, and the wreck it does have is heard when it comes. Presentation only: it reads
/// the ride and writes nothing of it.
///
/// A put-back (P206) is the wreck reason going from some to none, or the bike's ghost clock going up
/// (every put-back of the bike starts it whole, the chord's on a rider still riding too); the
/// plane's, its crash reason going to none or its body come back to its spawn from away. A trick
/// started is one coming into progress — the rider's own start, a queued trick that follows on
/// running is not — or, as the rider tells it, a front flip come round.
#[derive(Clone, Debug, Default)]
pub struct Said {
    /// Each room seat's rider at the last drawn frame. `None` until the seat is first drawn, which
    /// says nothing. By room seat, not shell seat, so a join or a leave that moves the shell's seats
    /// round moves nobody's memory onto another rider.
    was: Vec<Option<Seen>>,
}

/// What [`Said`] keeps of a seat's ride at a drawn frame.
#[derive(Clone, Copy, Debug)]
struct Seen {
    wrecked: bool,
    airborne: bool,
    /// The trick in flight.
    flight: game_sim::trick::Trick,
    /// The bike's ghost clock.
    ghost: F,
    /// A trick is running, and the pack's front-flip watch.
    tricking: bool,
    front_watch: u8,
    /// The plane's crash reason, and how far its body is from its spawn, feet: `None` with no plane.
    plane: Option<(u32, f32)>,
}

/// A plane's body within this of its spawn, having been beyond [`PLANE_AWAY`] at the last drawn
/// frame, was put back (P206): the chord's put-back of a plane on the ground and unwrecked changes
/// nothing else a drawn frame can see. The chord stands it at rest in its bay, on the wheels; a plane
/// come that close to the bay any other way taxied there.
const PLANE_BACK: f32 = 3.0;
const PLANE_AWAY: f32 = 10.0;

impl Said {
    /// What room seat `d`'s rider did since the last drawn frame: its wreck entry, its landed and
    /// started trick, and its put-back, bike's or plane's (`plane`, the seat's [`game_sim::Sim::plane`]);
    /// the rest of the frame left at none.
    pub fn of(&mut self, d: usize, rider: &game_sim::rider::Rider, plane: Option<&game_sim::flight::Flight>) -> game_sim::rider::Frame {
        let (airborne, flight) = rider.in_flight();
        let now = Seen {
            wrecked: rider.state.wreck.is_some(),
            airborne,
            flight,
            ghost: rider.ghost.clock,
            tricking: rider.tricks.in_progress,
            front_watch: rider.ride.tricks.as_ref().map_or(0, |t| t.front_watch),
            plane: plane.map(|f| {
                let (at, spawn) = (f.body.position, f.spawn.0);
                let d = [at.x() - spawn.x(), at.y() - spawn.y(), at.z() - spawn.z()];
                (f.crash.reason, (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt())
            }),
        };
        if self.was.len() <= d {
            self.was.resize(d + 1, None);
        }
        let mut said = game_sim::rider::Frame::default();
        if let Some(was) = self.was[d].replace(now) {
            if !was.wrecked {
                said.wreck = rider.state.wreck;
            }
            if said.wreck.is_none() && !now.wrecked && was.airborne && !airborne && was.flight != game_sim::trick::Trick::NONE {
                said.landed = Some(was.flight);
            }
            said.respawned = (was.wrecked && !now.wrecked)
                || was.ghost < now.ghost
                || matches!((was.plane, now.plane), (Some((crashed, away)), Some((reason, near)))
                    if (crashed != 0 && reason == 0) || (away > PLANE_AWAY && near < PLANE_BACK));
            if now.tricking && !was.tricking {
                said.started = Some(rider.tricks.current);
            } else if was.front_watch != 3 && now.front_watch == 3 {
                said.started = Some(game_sim::trick::Trick::FRONTFLIP);
            }
        }
        said
    }
}

/// **The rider's voice** (P180), the original's rider emitter: the wreck's own cry is played through
/// it at the entry ([`Sound::frame`]), and every tick after, while the body is down, touching and
/// faster than `MinImpulse` with nothing of its own still playing, it cries out again — a no-repeat
/// pick of `[IMPACT]` at full level, on the body and following it. So a fall off the back is its
/// short `[Fall]` grunt as the rider leaves the bike and then a scream as they hit the ground, which
/// is what S109's recorded fall has (the grunt at the entry, the scream about 0.1 s after the body's
/// touching flag); a body still sliding fast cries again once the scream is over.
///
/// `[IMPACT]` is streamed like the bike's clank, so "over" keeps [`WRECK_TAIL`] past the clip's end.
///
/// The speed held against `MinImpulse` is the larger of this tick's and the last: the speed the body
/// came down at. The port's bodies can lose it on the very tick they touch — the one point a ride with
/// no ragdoll has for the rider stops dead on it — where the original's body reads it the tick after.
#[derive(Debug, Default)]
pub struct RiderVoice {
    voice: Option<VoiceId>,
    tail: f32,
    /// The body's speed the tick before.
    was: f32,
}

impl RiderVoice {
    /// Whether the voice is still busy, `dt` on; a voice still playing follows the body to `at`.
    fn busy(&mut self, m: &mut Mixer, at: [f32; 3], dt: f32) -> bool {
        let playing = self.voice.filter(|&id| m.playing(id));
        if let Some(id) = playing {
            let gain = m.gain_of(id).unwrap_or(0.0);
            m.set(id, gain, 1.0, Some(at));
        } else if self.voice.is_some() {
            self.tail = WRECK_TAIL;
        } else {
            self.tail = (self.tail - dt).max(0.0);
        }
        self.voice = playing;
        playing.is_some() || self.tail > 0.0
    }

    /// The voice's sound now: the voice playing, if one is.
    pub fn voice(&self) -> Option<VoiceId> {
        self.voice
    }

    /// Every voice was stopped.
    pub fn hushed(&mut self) {
        *self = RiderVoice::default();
    }
}

// No landing sound (P66). The original's motocross bike makes four sound emitters — the engine note,
// the bike's `[Wreck]` clank (which plays only while the bike is wrecked), the race events and the
// surface the wheels roll on — and none of them is played by a landing: a landing is heard only as
// the engine note coming back from its airborne decel. `machine.aud`'s `[<machine>Suspension]` tiers
// (`suspen00..03`, `trkbtm_*`) are the buggy's, the baja's and the monster truck's, loaded and played
// only by those machines' classes; P42 played the buggy's on the bike. research/oracle.txt
// `machine_suspension_*` has the machines' rule for when they are ported.

/// A track's `.aud` and the race's `event.aud`: the world's fixed emitters, its random ones, and the
/// crowd where the track has one.
#[derive(Clone, Debug, Default)]
pub struct WorldSounds {
    pub fixed: Vec<(Arc<Clip>, [f32; 3], bool, f32, f32)>,
    /// `(clip, cycle in frames, percent)`.
    pub random: Vec<(Arc<Clip>, f32, f32)>,
    pub crowd: bool,
    pub crowd_bed: List,
    pub cheer: List,
    pub oh: List,
    /// `event.aud`'s `[CrowdPlayerCheer]` and `[CrowdBoo]` (C36), read as the others with the crowd.
    pub player_cheer: List,
    pub boo: List,
}

impl WorldSounds {
    pub fn read(track: &str, event: &str, lib: &mut impl FnMut(&str) -> Option<Arc<Clip>>) -> WorldSounds {
        let t = ini::parse(track);
        let e = ini::parse(event);
        let sounds = section(&t, "Sounds");
        let count = |k: &str| sounds.and_then(|s| s.number(k)).unwrap_or(0.0) as usize;
        let mut fixed = Vec::new();
        for i in 1..=count("NumSoultreeSounds") {
            let Some(s) = section(&t, &format!("SoultreeSound{i}")) else { continue };
            let (Some(name), Some(p)) = (s.get("SoundResourceFile"), s.numbers("Position")) else { continue };
            if p.len() < 3 {
                continue;
            }
            let Some(clip) = lib(name) else { continue };
            let looping = s.get("Looping").is_some_and(truthy);
            let near = s.number("MinDistance").unwrap_or(20.0);
            let far = s.number("MaxDistance").unwrap_or(100.0);
            fixed.push((clip, [p[0], p[1], p[2]], looping, near, far));
        }
        let mut random = Vec::new();
        for i in 1..=count("NumAmbientSounds") {
            let Some(s) = section(&t, &format!("AmbientSound{i}")) else { continue };
            let Some(clip) = s.get("SoundResourceFile").and_then(&mut *lib) else { continue };
            random.push((clip, s.number("CycleTime").unwrap_or(300.0), s.number("RandomTriggerPercent").unwrap_or(0.0)));
        }
        let crowd = sounds.and_then(|s| s.get("CrowdPresent")).is_some_and(truthy);
        let (crowd_bed, cheer, oh) = if crowd {
            (
                List::read(section(&e, "CrowdAmbient"), lib),
                List::read(section(&e, "CrowdCheer"), lib),
                List::read(section(&e, "CrowdOh"), lib),
            )
        } else {
            Default::default()
        };
        let (player_cheer, boo) = if crowd {
            (List::read(section(&e, "CrowdPlayerCheer"), lib), List::read(section(&e, "CrowdBoo"), lib))
        } else {
            Default::default()
        };
        WorldSounds { fixed, random, crowd, crowd_bed, cheer, oh, player_cheer, boo }
    }
}

// --- the path cars' loops (V74) ---------------------------------------------------------------------

/// **A toy's sound** (V74): a loop a path car carries, out of the track's `.toy`.
///
/// A `[CarN]` names its sounds (`NumberOfSounds`, `Sound1..n`: `game_render::toy::Car::sounds`). The
/// original's path-car reader makes one sound object per name and hands it the car's model to ride
/// on. That object's reader formats `ToySound_<name>` and, where the `.toy` has the section and the
/// section a `SoundResourceFile`, reads `Looping`, `OneShot`, `ResetWhenInaudible`, `Force2D`,
/// `Stereo`, `OneShotDistance` (20), `RandomTriggerPercent` (100), `CycleTime`, `MinDistance` and
/// `MaxDistance` (0 where missing), `Priority` (10), `IsStream`, `StartEnabled` (on),
/// `AttachToObject` (`body`) and `RolloffFactor` (1); a name with no section is no sound. Its class
/// is the plain world sound's but for that reader: nothing of it follows the car's speed, so the
/// loop plays at its own pitch, only its place moving with the car.
///
/// On the disc every one is an enabled loop with both distances: free06's train (the engine's
/// `trainengine`, the cars behind it `trainloop1..3`), and the `semi` and `car` loops of the trucks of
/// free06, free07, free09, free10 and free11. `[ToySound_Shovel2]` (free06) is named by no car:
/// its shovels are commented out of the file, and it never plays.
#[derive(Clone, Debug)]
pub struct ToySound {
    pub clip: Arc<Clip>,
    pub looping: bool,
    /// `StartEnabled`: off, the sound is made and never started (nothing on the disc turns one off).
    pub enabled: bool,
    pub near: f32,
    pub far: f32,
}

impl ToySound {
    /// `[ToySound_<name>]` of a parsed `.toy`, or `None` where the section or its file is missing.
    pub fn read(toy: &[Section], name: &str, lib: &mut impl FnMut(&str) -> Option<Arc<Clip>>) -> Option<ToySound> {
        let s = section(toy, &format!("ToySound_{name}"))?;
        let clip = lib(s.get("SoundResourceFile")?.trim())?;
        Some(ToySound {
            clip,
            looping: s.get("Looping").is_some_and(truthy),
            enabled: s.get("StartEnabled").is_none_or(truthy),
            near: s.number("MinDistance").unwrap_or(0.0),
            far: s.number("MaxDistance").unwrap_or(0.0),
        })
    }

    /// Every car's sounds, `names[k]` being car `k`'s `Sound1..n`: what [`Sound::toys_at`] plays.
    pub fn cars(toy: &str, names: &[Vec<String>], lib: &mut impl FnMut(&str) -> Option<Arc<Clip>>) -> Vec<Vec<ToySound>> {
        let toy = ini::parse(toy);
        names.iter().map(|car| car.iter().filter_map(|n| ToySound::read(&toy, n, lib)).collect()).collect()
    }
}

// --- the shootoff (P85) -----------------------------------------------------------------------------

/// The wreck reason of the cannonball, the throw back off the map's edge (S59).
pub const CANNONBALL: i32 = 13;
/// How near an edge the shootoff's warning starts, feet: the music begins to fade and the rumble to
/// rise here, and both are at their ends at the throw's own 150-ft margin, [`EDGE_RAMP`] further in.
pub const EDGE_WARNING: f32 = 350.0;
pub const EDGE_RAMP: f32 = 200.0;

/// The map-edge query the shootoff's sound asks: `None` while `at` is [`EDGE_WARNING`] or more inside
/// every edge of a `width` × `depth` map, else the distance to the nearest edge (negative past it).
/// An axis the world wraps on (`wrap` `[x, z]`, MD29) has seams there and no edge, as the throw has
/// it (`off_map::outside_wrapped`): it is left out, and a world wrapped on both has no edge at all.
pub fn edge_distance(width: f32, depth: f32, wrap: [bool; 2], at: [f32; 3]) -> Option<f32> {
    let m = EDGE_WARNING;
    let near = |v: f32, extent: f32| !(m <= v && v <= extent - m);
    let (near_x, near_z) = (!wrap[0] && near(at[0], width), !wrap[1] && near(at[2], depth));
    if !near_x && !near_z {
        return None;
    }
    let x = if wrap[0] { f32::INFINITY } else { at[0].min(width - at[0]) };
    let z = if wrap[1] { f32::INFINITY } else { at[2].min(depth - at[2]) };
    Some(x.min(z))
}

/// Feet a step of [`hole_distance`]'s search.
pub const HOLE_STEP: f32 = 5.0;

/// The same query of a world's holes (MD8), the throw's second half: `off(m)` is
/// `World::off_world` of the chassis at margin `m`, which asks the point and the four `m` feet from
/// it along the axes. `None` while no margin up to [`EDGE_WARNING`] reaches a hole, else the least
/// that does, searched every [`HOLE_STEP`] feet out from the point: so the music is out and the
/// rumble full at the throw's own margin, as at the outer edge.
pub fn hole_distance(mut off: impl FnMut(f32) -> bool) -> Option<f32> {
    let steps = (EDGE_WARNING / HOLE_STEP) as i32;
    (0..steps).map(|k| k as f32 * HOLE_STEP).find(|&m| off(m))
}

/// **The shootoff's whole query** of a world (P231), what each seat's sound asks of its chassis'
/// centre of gravity: [`edge_distance`] of the world's `area` with the world's wrap, and
/// [`hole_distance`] of its holes, the nearer of the two. The throw asks the same two
/// (`off_map::outside_wrapped`, `off_map::off_world`), so the fade ends where it throws.
pub fn world_edge(area: game_sim::biplane::Area, land: &dyn game_sim::world::World, at: ps2_float::Vf) -> Option<f32> {
    let outer = edge_distance(area.width.0, area.depth.0, land.wrap(), [at.x(), at.y(), at.z()]);
    let hole = hole_distance(|m| land.off_world(at, F(m)));
    match (outer, hole) {
        (Some(a), Some(b)) => Some(a.min(b)),
        (a, b) => a.or(b),
    }
}

/// The rumble's volume, `0..=100`, at `d` feet from the edge: 25 at the warning's start, 100 at the
/// margin.
pub fn rumble_volume(d: f32) -> i32 {
    (((EDGE_WARNING - d) / EDGE_RAMP * 75.0) as i32 + 25).clamp(0, 100)
}

/// What the music is scaled by at `d` feet from the edge: 1 at the warning's start, 0 at the margin.
pub fn music_scale(d: f32) -> f32 {
    1.0 - (EDGE_WARNING - d) / EDGE_RAMP
}

/// `event.aud`'s `[Cannonball]`: the boom of the throw (`Cannon`) and the rumble that rises as the
/// edge comes near (`Rumble`). Neither is placed in the world: everyone hears them alike.
#[derive(Clone, Debug, Default)]
pub struct Shootoff {
    pub cannon: Option<(Arc<Clip>, bool)>,
    pub rumble: Option<(Arc<Clip>, bool)>,
}

impl Shootoff {
    pub fn read(event: &str, lib: &mut impl FnMut(&str) -> Option<Arc<Clip>>) -> Shootoff {
        let e = ini::parse(event);
        let Some(s) = section(&e, "Cannonball") else { return Shootoff::default() };
        let mut one = |key: &str| {
            let clip = s.get(key).map(str::trim).and_then(&mut *lib)?;
            Some((clip, s.get(&format!("{key}Looping")).is_some_and(truthy)))
        };
        Shootoff { cannon: one("Cannon"), rumble: one("Rumble") }
    }
}

/// What one rider's shootoff sound reads in a tick.
#[derive(Clone, Copy, Debug, Default)]
pub struct EdgeFrame {
    /// The map edge is armed on this bike (the throw's own gate, S73).
    pub armed: bool,
    /// The ride's wreck reason after the tick, 0 riding.
    pub reason: i32,
    /// [`edge_distance`] of the chassis' centre of gravity after the tick.
    pub edge: Option<f32>,
}

/// **One rider's shootoff sound**, the original's sound child of the player's bike. It runs among
/// the bike's children, after the physics and before the ride's state machine, so it reads the
/// position of this tick and the reason the last one left: the boom comes the tick after the throw,
/// and the music the tick after the put-back.
///
/// - The cannonball newly seen: the rumble stops and the boom plays.
/// - Riding, just back from a cannonball: the music is the settings' own again.
/// - Riding near an edge: the rumble plays at [`rumble_volume`] and the music is scaled by
///   [`music_scale`], cut to the settings' whole percent first. Riding away from it: the rumble
///   stops, and the music is left as the last tick near the edge put it.
///
/// The music is the whole mix's, so in a split every rider's sound writes it in seat order.
#[derive(Debug, Default)]
pub struct EdgeSound {
    /// The reason the last tick left, which this one reads.
    pending: i32,
    /// The reason the last tick read.
    seen: i32,
    rumble: Option<VoiceId>,
    cannon: Option<VoiceId>,
}

impl EdgeSound {
    pub fn tick(&mut self, m: &mut Mixer, sounds: &Shootoff, f: &EdgeFrame) {
        let reason = std::mem::replace(&mut self.pending, f.reason);
        if f.armed {
            if reason == CANNONBALL && self.seen != CANNONBALL {
                self.stop_rumble(m);
                if let Some((clip, looping)) = &sounds.cannon {
                    self.cannon = Some(m.play(clip.clone(), Play { looping: *looping, ..Play::default() }));
                }
                // The original pauses the music's stream here too, and it is going again the next
                // tick: the song plays on, at the volume the last tick near the edge left (0).
            } else if reason == 0 {
                if self.seen == CANNONBALL {
                    m.music_edge = None;
                }
                match f.edge {
                    None => self.stop_rumble(m),
                    Some(d) => {
                        let gain = rumble_volume(d) as f32 / 100.0;
                        match self.rumble.filter(|&id| m.playing(id)) {
                            Some(id) => m.set(id, gain, 1.0, None),
                            None => {
                                if let Some((clip, looping)) = &sounds.rumble {
                                    let play = Play { gain, looping: *looping, ..Play::default() };
                                    self.rumble = Some(m.play(clip.clone(), play));
                                }
                            }
                        }
                        m.music_edge = Some(music_scale(d));
                    }
                }
            }
        }
        self.seen = reason;
    }

    fn stop_rumble(&mut self, m: &mut Mixer) {
        if let Some(id) = self.rumble.take() {
            m.stop(id);
        }
    }

    /// The rumble's voice while it plays.
    pub fn rumble(&self) -> Option<VoiceId> {
        self.rumble
    }

    /// The last boom's voice.
    pub fn cannon(&self) -> Option<VoiceId> {
        self.cannon
    }

    fn voices(&self) -> impl Iterator<Item = VoiceId> {
        self.rumble.into_iter().chain(self.cannon)
    }

    /// Every voice was stopped: nothing of this rider's plays, and the reasons seen are kept.
    pub fn hushed(&mut self) {
        self.rumble = None;
        self.cannon = None;
    }
}

// --- the plane's crash (P164) -----------------------------------------------------------------------

/// A machine's `[<prefix>Wreck]` in `machine.aud` (the plane's is `[biplaneWreck]`, `Vehicle\mchn_wreck1`
/// to `5`): the list, the distances it fades over, and the impulses its level runs between.
#[derive(Clone, Debug, Default)]
pub struct MachineWreck {
    pub list: List,
    pub near: f32,
    pub far: f32,
    pub min_impulse: f32,
    pub max_impulse: f32,
}

impl MachineWreck {
    /// The loader's defaults where a key is missing: distances 1 and 10⁹, impulses 0 and 1.
    pub fn read(machine: &str, prefix: &str, lib: &mut impl FnMut(&str) -> Option<Arc<Clip>>) -> MachineWreck {
        let s = ini::parse(machine);
        let Some(w) = section(&s, &format!("{prefix}Wreck")) else { return MachineWreck::default() };
        let n = |k: &str, d: f32| w.number(k).unwrap_or(d);
        MachineWreck {
            list: List::read(Some(w), lib),
            near: n("MinDistance", 1.0),
            far: n("MaxDistance", 1.0e9),
            min_impulse: n("MinImpulse", 0.0),
            max_impulse: n("MaxImpulse", 1.0),
        }
    }
}

/// What the plane's wreck emitter reads in a tick, after the tick.
#[derive(Clone, Copy, Debug, Default)]
pub struct PlaneCrash {
    /// The wreck word is set (crashed, or thrown back off the map's edge).
    pub wrecked: bool,
    /// The collision object's record touched something this tick.
    pub touching: bool,
    /// The length of the body's shock peak: the largest velocity change the contacts gave it this
    /// tick, per axis.
    pub impulse: f32,
}

impl PlaneCrash {
    /// The plane's, off its flight after the tick: the wreck word (either reason), the collision
    /// record's touched flag and the body's shock peak.
    pub fn of(f: &game_sim::flight::Flight) -> PlaneCrash {
        let p = f.body.shock_peak;
        PlaneCrash { wrecked: f.crash.reason != 0, touching: f.record.touching, impulse: length([p.x(), p.y(), p.z()]) }
    }
}

/// The flight's engine note, `0..1` of its range: what the engine sound reads. The wreck zeroes it
/// and stops the sound, and it stands at zero until the engine steps again after the unwreck (P187).
pub fn plane_note(f: &game_sim::flight::Flight) -> f32 {
    f.engine.note.0 / f.engine.max_rpm.0.max(1.0)
}

/// What the bike's wreck emitter reads in a tick, after the tick (P144). Its words are the bike's:
/// the wreck reason's copy, the riding collision record's touched flag and the bike's impulse
/// (`+0x550`). While the rider is down, the riding record is the wreck body's and the impulse is the
/// wreck body's shock peak, the two equal on every row of P144's capture over S109's fall.
#[derive(Clone, Copy, Debug, Default)]
pub struct BikeCrash {
    /// Down, and the clank's gate: wrecked, the record touched, the wreck body's shock peak.
    pub crash: PlaneCrash,
    /// The riding bike's impulse this tick: the bottom-out closing speed its ground step took up,
    /// the largest over the substeps. What the wreck entry's own call reads.
    pub entry_impulse: f32,
    /// Where the bike is: the wreck body while down.
    pub at: [f32; 3],
}

impl BikeCrash {
    pub fn of(rider: &game_sim::rider::Rider) -> BikeCrash {
        let g = rider.ride.mv.g_peak;
        let p = rider.ride.position();
        let mut out = BikeCrash { entry_impulse: length([g.x(), g.y(), g.z()]), at: [p.x(), p.y(), p.z()], ..BikeCrash::default() };
        if let (Some(_), Some(down)) = (rider.state.wreck, rider.crash.as_ref()) {
            let (b, peak) = (&down.bike, down.bike.body.shock_peak);
            out.crash = PlaneCrash { wrecked: true, touching: b.record.touching, impulse: length([peak.x(), peak.y(), peak.z()]) };
            out.at = [b.body.position.x(), b.body.position.y(), b.body.position.z()];
        }
        out
    }
}

/// **The simulation's two wreck emitters after a tick** (P202): the rider's voice
/// ([`game_sim::rider::Rider::wreck_sounds`]) and the clocks of it and of the bike's clank
/// ([`game_sim::rider::Rider::wreck_clocks`]). The sim picks which `[Fall]`, `[IMPACT]` and `[Wreck]`
/// clip each wreck plays, on the game's own generator and its own busy clocks (S173); the shell plays
/// those picks rather than rolling its own, so the clip heard is the original's.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WreckEmitters {
    pub sounds: game_sim::wreck_sound::Emitter,
    pub clocks: game_sim::wreck_sound::Clocks,
    /// The rider runs a body actor (a ragdoll kit), whose entry and frames are what pick the voice.
    /// Without one the sim picks no voice, and the shell's own dice do.
    pub voices: bool,
}

/// What the sim's emitters picked between two frames: the voice's list and index, the clank's index.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WreckPicks {
    pub voice: Option<(game_sim::wreck_sound::Which, i32)>,
    pub clank: Option<i32>,
}

impl WreckEmitters {
    pub fn of(rider: &game_sim::rider::Rider) -> WreckEmitters {
        WreckEmitters { sounds: rider.wreck_sounds, clocks: rider.wreck_clocks, voices: rider.ragdoll_kit.is_some() }
    }

    /// The picks made since `was`. A pick sets its emitter's clock to the clip's length and the
    /// 0.4 s tail, and an emitter picks only once its clock has run out, so a pick is a clock that
    /// rose: without one a tick (or the few between two drawn frames, online) only runs a clock
    /// down, and with one the clock ends past the tail less those few ticks, above where it stood.
    /// The index is the list's last pick; the voice's list is the one whose last
    /// moved — `[Fall]` when it did, else `[IMPACT]`. A `[Fall]` of one sound never moves its last
    /// after the first pick, and reads as `[IMPACT]`; the retail lists are five long.
    pub fn picked(&self, was: &WreckEmitters) -> WreckPicks {
        let (now, then) = (&self.clocks, &was.clocks);
        let voice = (now.voice > then.voice).then(|| {
            use game_sim::wreck_sound::Which;
            let fall = self.sounds.fall.last;
            if fall != was.sounds.fall.last && fall >= 0 { (Which::Fall, fall) } else { (Which::Crash, self.sounds.crash.last) }
        });
        let clank = (now.clank > then.clank).then_some(now.clank_last);
        WreckPicks { voice, clank }
    }
}

/// A vector's length as the emitter takes it: `sqrt(z² + y² + x²)`, in that order.
pub fn length(v: [f32; 3]) -> f32 {
    (v[2] * v[2] + v[1] * v[1] + v[0] * v[0]).sqrt()
}

/// The clank's level, `0..=100`, at `impulse`: its share of `MaxImpulse`, cut to a whole percent.
pub fn wreck_level(impulse: f32, max_impulse: f32) -> i32 {
    ((impulse / max_impulse * 100.0) as i32).clamp(0, 100)
}

/// **One plane's wreck clank**, the original's wreck emitter (the bike's `[Wreck]` one, P144) on the
/// plane's wreck word, its collision record and its body's shock peak. Each tick, after the
/// simulation: wrecked, touching, nothing of its own still playing, and the impulse at least
/// `MinImpulse` — a no-repeat pick of the list at [`wreck_level`], placed on the plane and following it.
/// So the crash's own contact starts one on the wreck tick, the tumble's later hits more once each
/// has ended, and a landing, never wrecked, none.
///
/// "Ended" is the streamed voice's state on the sound chip, which trails the clip: a 0.89 s clank still
/// read as playing 1.23 s after it started and was over by 1.67 s, so the emitter stays busy
/// [`WRECK_TAIL`] past the clip's end.
#[derive(Debug, Default)]
pub struct WreckClank {
    voice: Option<VoiceId>,
    last: Option<i32>,
    /// Seconds of the tail left.
    tail: f32,
}

/// How long the emitter still reads busy after its clank ended. The capture bounds it to more than
/// 0.34 s and at most 0.78 s after its 0.89 s clip; the pick here is not the original's, and a tail
/// that fits the longest clip (1.18 s) in that window too is at most 0.43 s.
pub const WRECK_TAIL: f32 = 0.4;

impl WreckClank {
    /// One tick, `dt` long. The voice started, if one was.
    pub fn tick(&mut self, m: &mut Mixer, w: &MachineWreck, f: &PlaneCrash, at: [f32; 3], dt: f32, dice: &mut Dice) -> Option<VoiceId> {
        let busy = self.busy(m, at, dt);
        if !(f.wrecked && f.touching) || busy || f.impulse < w.min_impulse {
            return None;
        }
        self.play(m, w, f.impulse, at, dice)
    }

    /// The tick of the player's wreck entry (P144), in place of [`WreckClank::tick`]: the entry's own
    /// call, which asks for nothing but the emitter idle and `impulse` at least `MinImpulse`, and
    /// plays the same pick at the same level. A fall off the back, with no impulse, is silent.
    pub fn entry(&mut self, m: &mut Mixer, w: &MachineWreck, impulse: f32, at: [f32; 3], dt: f32, dice: &mut Dice) -> Option<VoiceId> {
        let busy = self.busy(m, at, dt);
        if busy || impulse < w.min_impulse {
            return None;
        }
        self.play(m, w, impulse, at, dice)
    }

    /// The tick of a clank the simulation picked (P202), in place of [`WreckClank::tick`] and
    /// [`WreckClank::entry`]: the voice that plays follows `at`, and the pick `i`, if there was one,
    /// plays at [`wreck_level`] of `impulse` whether or not the shell's own voice still sounds, since
    /// the simulation's clock is the one that gates it.
    pub fn picked(&mut self, m: &mut Mixer, w: &MachineWreck, i: Option<i32>, impulse: f32, at: [f32; 3], dt: f32) -> Option<VoiceId> {
        self.busy(m, at, dt);
        let i = i?;
        self.last = Some(i);
        let (clip, looping) = w.list.get(i)?;
        let gain = wreck_level(impulse, w.max_impulse) as f32 / 100.0;
        let id = m.play(clip, Play { gain, looping, at: Some(at), near: w.near, far: w.far, ..Play::default() });
        self.voice = Some(id);
        Some(id)
    }

    /// Whether anything of the emitter's own still sounds, its tail counted: the voice that plays
    /// follows `at`, and one that ended starts the tail.
    fn busy(&mut self, m: &mut Mixer, at: [f32; 3], dt: f32) -> bool {
        let playing = self.voice.filter(|&id| m.playing(id));
        if let Some(id) = playing {
            let gain = m.gain_of(id).unwrap_or(0.0);
            m.set(id, gain, 1.0, Some(at));
        } else if self.voice.is_some() {
            self.tail = WRECK_TAIL;
        } else {
            self.tail = (self.tail - dt).max(0.0);
        }
        self.voice = playing;
        playing.is_some() || self.tail > 0.0
    }

    /// A no-repeat pick of the list at [`wreck_level`] of `impulse`, placed at `at`.
    fn play(&mut self, m: &mut Mixer, w: &MachineWreck, impulse: f32, at: [f32; 3], dice: &mut Dice) -> Option<VoiceId> {
        let mut last = self.last.unwrap_or(-1);
        let (clip, looping) = w.list.pick(dice, &mut last)?;
        self.last = Some(last);
        let gain = wreck_level(impulse, w.max_impulse) as f32 / 100.0;
        let id = m.play(clip, Play { gain, looping, at: Some(at), near: w.near, far: w.far, ..Play::default() });
        self.voice = Some(id);
        Some(id)
    }

    /// The clank's voice while it plays.
    pub fn voice(&self) -> Option<VoiceId> {
        self.voice
    }

    /// Every voice was stopped.
    pub fn hushed(&mut self) {
        self.voice = None;
        self.tail = 0.0;
    }
}

// --- the plane's wheels (P146) ----------------------------------------------------------------------

/// The `.aud` speeds are miles an hour; the loader keeps them in feet a second.
pub const MPH: f32 = 1.46666;

/// A machine's wheel touchdown in `machine.aud`: `[<prefix>TireParams]`, which must be there for the
/// rest to load, gives the distances, and `[<prefix>TireTouchdown]` the list (the plane's is one,
/// `Impact\plane_tire`), the speeds its level runs between and the levels at each end. The plane's:
/// 30 ft to 150 ft, level 40 at 60 mph and under, 100 at 150 mph and over.
#[derive(Clone, Debug, Default)]
pub struct MachineTouchdown {
    pub list: List,
    pub near: f32,
    pub far: f32,
    /// `MinLevelVelocity` and `MaxLevelVelocity`, in ft/s.
    pub slow: f32,
    pub fast: f32,
    /// `MinLevelAttenuation`, and `MaxLevelAttenuation` less it.
    pub level: i32,
    pub range: i32,
}

impl MachineTouchdown {
    /// The loader's defaults where a key is missing: distances 0 and 1, speeds and levels 0. No
    /// `[<prefix>TireParams]`, no touchdown.
    pub fn read(machine: &str, prefix: &str, lib: &mut impl FnMut(&str) -> Option<Arc<Clip>>) -> MachineTouchdown {
        let s = ini::parse(machine);
        let Some(p) = section(&s, &format!("{prefix}TireParams")) else { return MachineTouchdown::default() };
        let mut t = MachineTouchdown { near: p.number("MinDistance").unwrap_or(0.0), far: p.number("MaxDistance").unwrap_or(1.0), ..Default::default() };
        if let Some(d) = section(&s, &format!("{prefix}TireTouchdown")) {
            let n = |k: &str| d.number(k).unwrap_or(0.0);
            // On the EE's FPU, which chops: an IEEE multiply lands one bit high on both.
            t.slow = (F(n("MinLevelVelocity")) * F(MPH)).to_f32();
            t.fast = (F(n("MaxLevelVelocity")) * F(MPH)).to_f32();
            t.level = n("MinLevelAttenuation") as i32;
            t.range = n("MaxLevelAttenuation") as i32 - t.level;
            t.list = List::read(Some(d), lib);
        }
        t
    }

    /// The level, `0..=100` on the disc's numbers, of a touchdown at `speed` (the body velocity's
    /// length): the speed held between the two, its share of the way across, cut to a whole level.
    pub fn level_at(&self, speed: f32) -> i32 {
        let s = if self.slow < speed { speed } else { self.slow };
        let s = if s < self.fast { s } else { self.fast };
        (self.level as f32 + (s - self.slow) / (self.fast - self.slow) * self.range as f32) as i32
    }
}

/// **One plane's wheels touching down**, the original's machine emitter on the plane's grounded flag:
/// on the tick no wheel was down at the last measure and one is now — a landing, a bounce, the crash's
/// own tick when a wheel is in it, the put-back onto the spawn — the list's pick plays at
/// [`MachineTouchdown::level_at`] the body's speed, placed on the plane and following it. Nothing
/// holds it off: a touchdown while the last one still sounds starts it over, as the original's one
/// sound object does.
#[derive(Debug, Default)]
pub struct TireTouchdown {
    voice: Option<VoiceId>,
    last: Option<i32>,
}

impl TireTouchdown {
    /// One tick: `speed` is the body's on a touchdown tick, `None` on any other. The voice started,
    /// if one was.
    pub fn tick(&mut self, m: &mut Mixer, t: &MachineTouchdown, speed: Option<f32>, at: [f32; 3], dice: &mut Dice) -> Option<VoiceId> {
        self.voice = self.voice.filter(|&id| m.playing(id));
        if let Some(id) = self.voice {
            let gain = m.gain_of(id).unwrap_or(0.0);
            m.set(id, gain, 1.0, Some(at));
        }
        let speed = speed?;
        let mut last = self.last.unwrap_or(-1);
        let (clip, looping) = t.list.pick(dice, &mut last)?;
        self.last = Some(last);
        if let Some(id) = self.voice.take() {
            m.stop(id);
        }
        let gain = t.level_at(speed) as f32 / 100.0;
        let id = m.play(clip, Play { gain, looping, at: Some(at), near: t.near, far: t.far, ..Play::default() });
        self.voice = Some(id);
        Some(id)
    }

    /// The touchdown's voice while it plays.
    pub fn voice(&self) -> Option<VoiceId> {
        self.voice
    }

    /// Every voice was stopped.
    pub fn hushed(&mut self) {
        self.voice = None;
    }
}

// --- the wheels' drive-on loop (P145) ----------------------------------------------------------------

/// One material of a track's `Col\template.cmt`: what a wheel rolling on a prop of it plays. The
/// whole numbers are the loader's whole numbers (a missing one is 0); `FreqSlope` is its one float.
#[derive(Clone, Debug, Default)]
pub struct DriveOnMaterial {
    /// The material's `ID`, the low byte of a collision mesh's surface word.
    pub id: u8,
    /// `DriveOnSoundFile`.
    pub clip: Option<Arc<Clip>>,
    pub sample_speed: i32,
    pub min_volume: i32,
    pub min_speed: i32,
    pub max_speed: i32,
    pub resonant_speed: i32,
    pub freq_slope: f32,
    /// `DriveOnMinDistance` / `DriveOnMaxDistance`: full volume within the one, not started (and
    /// stopped) beyond the other — so a material whose `MaxDistance` is 0 is never heard.
    pub near: f32,
    pub far: f32,
}

/// A track's drive-on materials, from its `Col\template.cmt` (the same file in every track archive on
/// the disc: 22 materials, every one `Impact\drv_drt1.vag`, six of them heard).
#[derive(Clone, Debug, Default)]
pub struct DriveOnTable {
    pub materials: Vec<DriveOnMaterial>,
}

impl DriveOnTable {
    /// Every section with an `ID` but `[Settings]`.
    pub fn read(text: &str, lib: &mut impl FnMut(&str) -> Option<Arc<Clip>>) -> DriveOnTable {
        let int = |s: &Section, k: &str| s.get(k).and_then(|v| v.trim().parse::<i32>().ok()).unwrap_or(0);
        let materials = ini::parse(text)
            .iter()
            .filter(|s| !s.name.eq_ignore_ascii_case("Settings"))
            .filter_map(|s| {
                let id = u8::try_from(s.get("ID")?.trim().parse::<i32>().ok()?).ok()?;
                Some(DriveOnMaterial {
                    id,
                    clip: s.get("DriveOnSoundFile").and_then(|n| lib(n)),
                    sample_speed: int(s, "DriveOnSampleSpeed"),
                    min_volume: int(s, "DriveOnMinVolume"),
                    min_speed: int(s, "DriveOnMinSpeed"),
                    max_speed: int(s, "DriveOnMaxSpeed"),
                    resonant_speed: int(s, "DriveOnResonantFreqSpeed"),
                    freq_slope: s.number("DriveOnFreqSlope").unwrap_or(0.0),
                    near: int(s, "DriveOnMinDistance") as f32,
                    far: int(s, "DriveOnMaxDistance") as f32,
                })
            })
            .collect();
        DriveOnTable { materials }
    }

    pub fn get(&self, id: u8) -> Option<&DriveOnMaterial> {
        self.materials.iter().find(|m| m.id == id)
    }
}

/// A sound's own pitch in the original's units, 4096 a sample played at 48 kHz, as its bank holds it.
pub fn own_pitch(clip: &Clip) -> i32 {
    (clip.rate as u64 * 4096 / RATE as u64) as i32
}

/// **The drive-on speed**: the velocity's length in miles an hour, cut to a whole one.
pub fn drive_on_mph(vel: [f32; 3]) -> i32 {
    let v = vel.map(F);
    (F(0.68182) * F::dot(v, v).sqrt()).to_i32()
}

/// **The pitch slope**, pitch units a mile an hour: `FreqSlope` of the sound's own pitch per
/// `SampleSpeed`, rounded. The emitter keeps it until the sound is stopped.
pub fn drive_on_slope(m: &DriveOnMaterial, own: i32) -> i32 {
    (F(0.5) + F(m.freq_slope) * (F::from(own) / F::from(m.sample_speed))).to_i32()
}

/// **The pitch** at `mph`: the sound's own at `SampleSpeed`, `slope` a mile an hour off it, less a
/// draw of `0..=slope`.
pub fn drive_on_pitch(m: &DriveOnMaterial, own: i32, slope: i32, mph: i32, d: &mut impl Draw) -> i32 {
    let draw = (F::from(slope + 1) * (F(1.0 / 2_147_483_648.0) * F::from(d.rand()))).to_i32();
    let off = (mph - m.sample_speed).wrapping_mul(slope) - draw;
    (F::from(own) + F::from(off)).to_i32()
}

/// **The level** at `mph`, `0..=100`: up a line from `MinVolume` at `MinSpeed` to 100 at
/// `ResonantFreqSpeed`, then down one to `MinVolume` at `MaxSpeed` — each line's slope a whole-number
/// quotient, as the original divides.
pub fn drive_on_level(m: &DriveOnMaterial, mph: i32) -> i32 {
    let rise = 100 - m.min_volume;
    let v = if mph <= m.resonant_speed {
        rise.checked_div(m.resonant_speed - m.min_speed).unwrap_or(0) * (mph - m.min_speed) + m.min_volume
    } else {
        (-rise).checked_div(m.max_speed - m.resonant_speed).unwrap_or(0) * (mph - m.max_speed) + m.min_volume
    };
    v.clamp(0, 100)
}

/// What the drive-on loop reads of a seat after its tick.
#[derive(Clone, Copy, Debug, Default)]
pub struct DriveOnFrame {
    /// The material under the rear wheel ([`game_sim::ride::Ride::rear_material`]): 0 on the ground.
    pub material: u8,
    /// Where the rear wheel touches.
    pub at: [f32; 3],
    /// The body's velocity, feet a second.
    pub vel: [f32; 3],
}

/// **One wheel's drive-on loop**, the original's drive-on emitter as the bike makes it: one wheel,
/// the rear, its material that of the prop it last touched this tick. Each tick: a still bike or no
/// material stops it; a new material starts its loop where it touches, if someone is near enough to
/// hear; the same one moves it and sets its pitch and level by speed, and stops it, for good, past
/// its `MaxDistance` — it is not started again until the wheel leaves the prop or the bike stops.
#[derive(Clone, Debug)]
pub struct DriveOn {
    /// The material sounding (or meant to be), 0 for none.
    cur: u8,
    voice: Option<VoiceId>,
    /// The pitch slope, worked out on the first pitch after a stop.
    slope: Option<i32>,
    /// The pitch last set: a worked-out one outside `0..0x4000` is not taken, and the sound keeps
    /// what it had (its own, before any).
    pitch: Option<i32>,
    /// The host's draws for the pitch's wobble, the loop's own.
    dice: Dice,
}

impl DriveOn {
    pub fn new(seed: u64) -> DriveOn {
        DriveOn { cur: 0, voice: None, slope: None, pitch: None, dice: Dice::new(seed) }
    }

    pub fn voice(&self) -> Option<VoiceId> {
        self.voice
    }

    /// The material it is on, 0 for none.
    pub fn material(&self) -> u8 {
        self.cur
    }

    pub fn tick(&mut self, m: &mut Mixer, table: &DriveOnTable, f: &DriveOnFrame) {
        // One wheel takes the whole level, while the body moves at all.
        let v = f.vel.map(F);
        if F::dot(v, v).sqrt() == F::ZERO || f.material == 0 {
            self.stop(m);
            return;
        }
        let share = 100;
        let sounding = self.voice.is_some_and(|id| m.playing(id));
        if f.material == self.cur || !sounding {
            if self.cur != 0 {
                // The material it is meant to be on keeps the loop even when the wheel has moved to
                // another one and the loop has gone quiet.
                return self.update(m, table, f, share);
            }
        } else {
            self.stop(m);
        }
        let Some(mat) = table.get(f.material) else { return };
        let Some(clip) = mat.clip.clone() else { return };
        self.cur = f.material;
        let (pitch, level) = self.work_out(mat, &clip, f.vel);
        let gain = (level * share / 100) as f32 / 100.0;
        if m.within(f.at, mat.far) {
            let play = Play {
                gain,
                pitch: pitch as f32 / own_pitch(&clip).max(1) as f32,
                looping: true,
                at: Some(f.at),
                near: mat.near,
                far: mat.far,
                ..Play::default()
            };
            self.voice = Some(m.play(clip, play));
        }
    }

    fn update(&mut self, m: &mut Mixer, table: &DriveOnTable, f: &DriveOnFrame, share: i32) {
        let Some(mat) = table.get(self.cur) else { return };
        let Some(clip) = mat.clip.clone() else { return };
        let (pitch, level) = self.work_out(mat, &clip, f.vel);
        let Some(id) = self.voice else { return };
        let gain = (level * share / 100) as f32 / 100.0;
        m.set(id, gain, pitch as f32 / own_pitch(&clip).max(1) as f32, Some(f.at));
        if !m.within(f.at, mat.far) {
            m.stop(id);
        }
    }

    /// The pitch (in pitch units) and level the loop is set to at the body's speed.
    fn work_out(&mut self, mat: &DriveOnMaterial, clip: &Clip, vel: [f32; 3]) -> (i32, i32) {
        let mph = drive_on_mph(vel);
        let own = own_pitch(clip);
        let slope = *self.slope.get_or_insert_with(|| drive_on_slope(mat, own));
        let pitch = drive_on_pitch(mat, own, slope, mph, &mut self.dice);
        if (pitch as u32) < 0x4000 {
            self.pitch = Some(pitch);
        }
        (self.pitch.unwrap_or(own), drive_on_level(mat, mph))
    }

    /// Stop the loop and forget the material and the slope.
    pub fn stop(&mut self, m: &mut Mixer) {
        if let Some(id) = self.voice.take() {
            m.stop(id);
        }
        self.slope = None;
        self.cur = 0;
    }

    /// The ride is over and the mixer stopped everything.
    pub fn hushed(&mut self) {
        self.voice = None;
        self.slope = None;
        self.cur = 0;
    }
}

// --- the material table's collision sounds (F27) -----------------------------------------------------

/// One material's collision sound, out of a track's `Col\template.cmt`.
#[derive(Clone, Debug, Default)]
pub struct HitMaterial {
    pub id: u8,
    /// `CollisionSoundFile`.
    pub clip: Option<Arc<Clip>>,
    /// `CollisionMinDistance` / `CollisionMaxDistance`.
    pub near: f32,
    pub far: f32,
    /// `CollisionMinImpulse` (0 when left out) and `CollisionMaxImpulse` (1).
    pub min_impulse: f32,
    pub max_impulse: f32,
}

/// A track's collision materials and its `[Settings]` `SolidFoliageID`. The original's loader keeps
/// only the IDs the track's meshes use; every one is read here, as a material no mesh has is never
/// struck.
#[derive(Clone, Debug, Default)]
pub struct HitTable {
    pub materials: Vec<HitMaterial>,
    pub foliage: u8,
    /// The materials as [`game_sim::material_hit::play`] reads them, in the same order.
    pub rule: Vec<game_sim::material_hit::Material>,
}

impl HitTable {
    pub fn read(text: &str, lib: &mut impl FnMut(&str) -> Option<Arc<Clip>>) -> HitTable {
        let sections = ini::parse(text);
        let settings = sections.iter().find(|s| s.name.eq_ignore_ascii_case("Settings"));
        let foliage = settings
            .and_then(|s| s.get("SolidFoliageID"))
            .and_then(|v| u8::try_from(v.trim().parse::<i32>().ok()?).ok())
            .unwrap_or(0);
        let materials: Vec<HitMaterial> = sections
            .iter()
            .filter(|s| !s.name.eq_ignore_ascii_case("Settings"))
            .filter_map(|s| {
                let id = u8::try_from(s.get("ID")?.trim().parse::<i32>().ok()?).ok()?;
                Some(HitMaterial {
                    id,
                    clip: s.get("CollisionSoundFile").and_then(|n| lib(n)),
                    near: s.number("CollisionMinDistance").unwrap_or(0.0),
                    far: s.number("CollisionMaxDistance").unwrap_or(0.0),
                    min_impulse: s.number("CollisionMinImpulse").unwrap_or(0.0),
                    max_impulse: s.number("CollisionMaxImpulse").unwrap_or(1.0),
                })
            })
            .collect();
        let rule = materials
            .iter()
            .map(|m| game_sim::material_hit::Material {
                id: m.id,
                min_impulse: F(m.min_impulse),
                max_impulse: F(m.max_impulse),
            })
            .collect();
        HitTable { materials, foliage, rule }
    }

    /// **Plays a frame's hits** ([`game_sim::material_hit::play`]'s sounds): each a new voice at its
    /// level, where its owner is, heard between the material's distances. A hit does not stop the
    /// last one of its material, so they sound over each other; a strike is one hit, as its impulse
    /// is the frame's own ([`game_sim::material_hit`], B27).
    pub fn sound(&self, m: &mut Mixer, hits: &[game_sim::material_hit::Sound]) {
        for h in hits {
            let Some(mat) = self.materials.get(h.material) else { continue };
            let Some(clip) = mat.clip.clone() else { continue };
            let at = [h.at.x(), h.at.y(), h.at.z()];
            let play = Play { gain: h.level as f32 / 100.0, at: Some(at), near: mat.near, far: mat.far, ..Play::default() };
            m.play(clip, play);
        }
    }
}

/// C36: what the crowd plays on a race place change ([`crowd_call`], [`Sound::crowd`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CrowdCall {
    /// An AI rider gained a place: the Cheer, panned at its bike.
    Cheer([f32; 3]),
    /// A local human gained a place: the PlayerCheer stream, unplaced.
    PlayerCheer,
    /// A human lost a place to an AI rider who is now first: the Boo, unplaced.
    Boo,
}

/// C36: the crowd's answer to the ranking's place change `n` (oracle `bike_place_change_crowd`,
/// which `race_ranking` calls), `card` naming the cards as `n` does. On a gain, once the gainer's
/// race clock has run 5 s: the PlayerCheer for a player's card, else the Cheer where its card saw its
/// rider. On a loss: the Boo when the loser is a player's card, the passer is not, and the passer is
/// in first place.
pub fn crowd_call<'a>(n: &game_sim::race::FinishNotice, card: impl Fn(usize) -> Option<&'a game_sim::race::LapCard>) -> Option<CrowdCall> {
    use game_sim::race::{FinishNotice, card_flags::PLAYER};
    match *n {
        FinishNotice::PlaceGained { card: k, .. } => {
            let c = card(k)?;
            if !(c.race_time.0 >= 5.0) {
                None
            } else if c.flags & PLAYER != 0 {
                Some(CrowdCall::PlayerCheer)
            } else {
                let at = c.seen.now;
                Some(CrowdCall::Cheer([at.x(), at.y(), at.z()]))
            }
        }
        FinishNotice::PlaceLost { card: k, ahead: Some(by) } => {
            let (c, b) = (card(k)?, card(by)?);
            (c.flags & PLAYER != 0 && b.flags & PLAYER == 0 && b.place == 1).then_some(CrowdCall::Boo)
        }
        _ => None,
    }
}

// --- the shell's sound ------------------------------------------------------------------------------

/// What one seat hands the sound each frame.
#[derive(Clone, Debug, Default)]
pub struct SeatFrame {
    pub hands: Hands,
    /// The rider came off, for this reason.
    pub wreck: Option<i32>,
    /// A trick was landed. No sound reads it: the original's crowd never cheers for a trick (C23).
    pub landed_trick: bool,
    /// In the plane, and its engine note `0..1`, where it is.
    pub plane: Option<(f32, [f32; 3])>,
    /// What the plane's wreck clank reads (P164), while in the plane.
    pub crash: PlaneCrash,
    /// In the Kiowa (V114): what its engine loop and its wreck clank read.
    pub heli: Option<HeliFrame>,
    /// In a car (S247): what its engine voice reads.
    pub car: Option<CarFrame>,
    /// On MX vs. ATV's quad (MD136): what its engine note reads, the quad's own levers, ground and
    /// speed, as the bike's [`SeatFrame::hands`] are the bike's, and its wreck clank (MD162).
    pub atv: Option<AtvFrame>,
    /// What the bike's wreck clank reads (P144).
    pub bike: BikeCrash,
    /// The plane's wheels touched down this tick (P146): the body's speed then.
    pub touchdown: Option<f32>,
    /// What the shootoff's sound reads (P85).
    pub edge: EdgeFrame,
    /// What the rider's voice reads of the thrown body (P180).
    pub body: RiderBody,
    /// The sim's wreck emitters after the tick (P202), whose picks the voice and the clank play.
    /// `None` (a frame made up without a rider) leaves both to pick on the shell's own dice and gates.
    pub emitters: Option<WreckEmitters>,
    /// What the wheels' drive-on loop reads (P145).
    pub drive_on: DriveOnFrame,
    /// This seat's own pause is open (P172): everything of its own holds where it is, silent, and
    /// goes on from there when it closes, while the other seats play on.
    pub paused: bool,
    /// S363: the bike's engine note as the Sim runs it, in a race whose Sim holds the notes: the
    /// engine plays its picks ([`Engine::follow`]). `None` — no notes, or the wreck's own hands —
    /// leaves the engine to pick on the shell's own dice.
    pub note: Option<game_sim::engine_note::RiderNote>,
}

/// One rider's sounds: the bike they ride, and what plays for them.
pub struct SeatSound {
    pub bike: Arc<BikeSounds>,
    pub engine: Engine,
    plane: PlaneNote,
    /// The Kiowa's engine loop (V114).
    heli: HeliNote,
    /// A driven car's engine voice (S247).
    pub car: CarNote,
    /// MX vs. ATV's quad's engine note (MD136), a machine of its own beside the bike's.
    pub atv_engine: Engine,
    /// The quad's own `vehicle.aud` off its pack (MD136), else the bike's [`SeatSound::bike`].
    own_atv: Option<Arc<BikeSounds>>,
    pub clank: WreckClank,
    /// The bike's `[Wreck]` clank (P144), an emitter of its own.
    pub bike_clank: WreckClank,
    /// The plane's wheels (P146).
    pub tires: TireTouchdown,
    /// The rider's own voice (P180).
    pub voice: RiderVoice,
    /// The rear wheel's loop on a prop (P145).
    pub drive_on: DriveOn,
    last: [i32; 4],
    dice: Dice,
    pub edge: EdgeSound,
    /// The one-shots this rider started (their wreck's voice and clank), held with the rest by a
    /// pause.
    shots: Vec<VoiceId>,
    /// Whether this seat's voices are held for its pause.
    held: bool,
    /// The sim's wreck emitters at the last frame (P202), which this one's picks are read against.
    emitters: Option<WreckEmitters>,
    /// This rider's fliers' own sounds where they fly off a pack that has them (MD108), else the
    /// disc's ([`Sound::plane`], [`Sound::heli`] and theirs).
    own: OwnFliers,
}

/// A plane's sounds off a flier pack (MD108): its keyed loops (`carengine.aud`'s `[biplane]`), its
/// wreck clank and its wheels (`machine.aud`'s `[biplaneWreck]`, `[biplaneTireTouchdown]`), each
/// read by the reader the disc's are.
pub struct PlaneVoices {
    pub engine: LoopEngine,
    pub wreck: MachineWreck,
    pub touchdown: MachineTouchdown,
}

/// A helicopter's sounds off a flier pack (MD108): its one loop (`otherengine.aud`'s `[Helicopter]`)
/// and its wreck clank (`machine.aud`'s `[helicopterWreck]`).
pub struct HeliVoices {
    pub engine: HeliEngine,
    pub wreck: MachineWreck,
}

/// One rider's fliers' own sounds (MD108): `None` for a kind that sounds as the disc's.
#[derive(Clone, Default)]
pub struct OwnFliers {
    pub plane: Option<Arc<PlaneVoices>>,
    pub heli: Option<Arc<HeliVoices>>,
}

impl SeatSound {
    pub fn new(bike: Arc<BikeSounds>, seed: u64) -> SeatSound {
        SeatSound {
            bike,
            engine: Engine::new(seed),
            plane: PlaneNote::default(),
            heli: HeliNote::default(),
            car: CarNote::default(),
            atv_engine: Engine::new(seed.wrapping_mul(17).wrapping_add(3)),
            own_atv: None,
            clank: WreckClank::default(),
            bike_clank: WreckClank::default(),
            tires: TireTouchdown::default(),
            voice: RiderVoice::default(),
            drive_on: DriveOn::new(seed.wrapping_mul(131).wrapping_add(45)),
            last: [-1; 4],
            dice: Dice::new(seed.wrapping_mul(31).wrapping_add(7)),
            edge: EdgeSound::default(),
            shots: Vec::new(),
            held: false,
            emitters: None,
            own: OwnFliers::default(),
        }
    }

    /// Every voice of this rider's sounding now: the engine note's, the plane's, the shootoff's and
    /// the one-shots'.
    pub fn voices(&self) -> Vec<VoiceId> {
        let mut out: Vec<VoiceId> = self.engine.voices().collect();
        out.extend(&self.plane.voices);
        out.extend(self.heli.voice());
        out.extend(self.car.voices());
        out.extend(self.atv_engine.voices());
        out.extend(self.tires.voice());
        out.extend(self.edge.voices());
        out.extend(self.drive_on.voice());
        out.extend(&self.shots);
        out
    }

    /// Hold them all where they are for the seat's pause (P172), or let them go on from there.
    fn hold(&mut self, m: &mut Mixer, on: bool) {
        self.shots.retain(|&v| m.playing(v));
        for v in self.voices() {
            m.hold(v, on);
        }
        self.held = on;
    }
}

/// **Everything the shell plays**: the sounds read off the disc for this ride, a [`SeatSound`] per
/// local rider, and the mixer they go into.
pub struct Sound {
    pub mixer: Arc<Mutex<Mixer>>,
    pub seats: Vec<SeatSound>,
    pub rider: RiderSounds,
    pub world: WorldSounds,
    pub plane: LoopEngine,
    /// `otherengine.aud`'s `[Helicopter]` (V114).
    pub heli: HeliEngine,
    /// `machine.aud`'s `[helicopterWreck]` (V114).
    pub heli_wreck: MachineWreck,
    /// `carengine.aud`'s cars (S247), by profile ([`CarEngine::name`]).
    pub cars: Vec<CarEngine>,
    /// `machine.aud`'s `[biplaneWreck]` (P164).
    pub plane_wreck: MachineWreck,
    /// `machine.aud`'s `[biplaneTireTouchdown]` (P146).
    pub plane_touchdown: MachineTouchdown,
    pub shootoff: Shootoff,
    /// The track's `Col\template.cmt` (P145).
    pub drive_on: DriveOnTable,
    /// The track's `Col\template.cmt` collision sounds (F27a), [`Sound::hits`] plays them.
    pub hits: HitTable,
    /// The path cars' loops (V74), by car: [`Sound::set_toys`] reads them, [`Sound::toys_at`] plays them.
    pub toys: Vec<Vec<ToySound>>,
    started: bool,
    world_voices: Vec<VoiceId>,
    /// `(car, voice)` for every toy loop sounding, once [`Sound::toys_at`] has started them.
    toy_voices: Vec<(usize, VoiceId)>,
    toys_started: bool,
    dice: Dice,
    last: [i32; 3],
    /// C36: the crowd's last Cheer, PlayerCheer and Boo, and each list's no-repeat pick.
    crowd_voices: [Option<VoiceId>; 3],
    crowd_last: [i32; 3],
}

impl Sound {
    pub fn new(mixer: Arc<Mutex<Mixer>>) -> Sound {
        Sound {
            mixer,
            seats: Vec::new(),
            rider: RiderSounds::default(),
            world: WorldSounds::default(),
            plane: LoopEngine::default(),
            heli: HeliEngine::default(),
            heli_wreck: MachineWreck::default(),
            cars: Vec::new(),
            plane_wreck: MachineWreck::default(),
            plane_touchdown: MachineTouchdown::default(),
            shootoff: Shootoff::default(),
            drive_on: DriveOnTable::default(),
            hits: HitTable::default(),
            toys: Vec::new(),
            started: false,
            world_voices: Vec::new(),
            toy_voices: Vec::new(),
            toys_started: false,
            dice: Dice::new(0x5eed),
            last: [-1; 3],
            crowd_voices: [None; 3],
            crowd_last: [-1; 3],
        }
    }

    /// Rider `seat`'s fliers' own sounds (MD108), from here on: its plane's and helicopter's loops are
    /// stopped, so the next tick up starts them off the new lists.
    pub fn set_own_fliers(&mut self, seat: usize, own: OwnFliers) {
        let Some(s) = self.seats.get_mut(seat) else { return };
        if let Ok(mut m) = self.mixer.lock() {
            s.plane.silence(&mut m);
            s.heli.silence(&mut m);
        }
        s.own = own;
    }

    /// Rider `seat`'s quad's own engine sounds (MD136), from here on: its note is stopped, so the next
    /// tick on the quad starts it at the idle off the new lists.
    pub fn set_own_atv(&mut self, seat: usize, own: Option<Arc<BikeSounds>>) {
        let Some(s) = self.seats.get_mut(seat) else { return };
        if let Ok(mut m) = self.mixer.lock() {
            s.atv_engine.silence(&mut m);
        }
        s.own_atv = own;
    }

    /// **A tick's collision sounds** (F27a): the material table's update over the frame's queue
    /// ([`game_sim::material_hit::play`], which empties it), each sound played over the last.
    pub fn hits(&mut self, queue: &mut Vec<game_sim::material_hit::Hit>) {
        let sounds = game_sim::material_hit::play(queue, &self.hits.rule, self.hits.foliage);
        if sounds.is_empty() {
            return;
        }
        let Ok(mut m) = self.mixer.lock() else { return };
        self.hits.sound(&mut m, &sounds);
    }

    /// Set the listeners: one per local view.
    pub fn listen(&mut self, ears: &[Listener]) {
        if let Ok(mut m) = self.mixer.lock() {
            m.listeners = ears.to_vec();
        }
    }

    /// One tick of every seat, `dt` long: the ride's own, which is the original's 30 Hz frame (P52).
    pub fn frame(&mut self, frames: &[SeatFrame], dt: f32) {
        let Ok(mut m) = self.mixer.lock() else { return };
        let m = &mut *m;
        if !self.started {
            self.started = true;
            for (clip, at, looping, near, far) in &self.world.fixed {
                let play = Play { looping: *looping, at: Some(*at), near: *near, far: *far, ..Play::default() };
                self.world_voices.push(m.play(clip.clone(), play));
            }
            if let Some((clip, _)) = self.world.crowd_bed.pick(&mut self.dice, &mut self.last[0]) {
                self.world_voices.push(m.play(clip, Play { gain: 0.5, looping: true, bus: Bus::Crowd, ..Play::default() }));
            }
        }
        for (clip, cycle, percent) in &self.world.random {
            // `CycleTime` read as frames: a roll of `RandomTriggerPercent` every that many.
            if self.dice.unit() * cycle.max(1.0) < 1.0 && self.dice.unit() * 100.0 < *percent {
                m.play(clip.clone(), Play::default());
            }
        }
        for (s, f) in self.seats.iter_mut().zip(frames) {
            let h = &f.hands;
            // A seat's own pause (P172): its sounds hold where they are, and nothing of it moves on —
            // not the note's machine, not the shootoff's reasons, not the landing — until it closes.
            if f.paused {
                s.hold(m, true);
                continue;
            }
            if s.held {
                s.hold(m, false);
            }
            // The sim's picks since the last frame (P202); the first frame with emitters only reads them.
            let picks = f.emitters.map(|now| {
                let picks = s.emitters.map(|was| now.picked(&was)).unwrap_or_default();
                s.emitters = Some(now);
                picks
            });
            // A car (S247): its keyed loops on the drivetrain's sound pitch and the gas, and nothing else
            // of the seat's.
            if let Some(car) = &f.car {
                s.engine.silence(m);
                s.edge.stop_rumble(m);
                s.drive_on.stop(m);
                s.plane.silence(m);
                s.heli.silence(m);
                match self.cars.iter().find(|e| e.name.eq_ignore_ascii_case(car.profile)) {
                    Some(e) => s.car.update(m, e, car, dt),
                    None => s.car.silence(m),
                }
                continue;
            }
            s.car.silence(m);
            // MX vs. ATV's quad (MD136): its `vehicle.aud`, which is the bike's kind of file, on the
            // bike's engine note fed the quad's own hands (MD162: as the original wires them), and its
            // wreck clank.
            if let Some(q) = &f.atv {
                s.engine.silence(m);
                s.edge.stop_rumble(m);
                s.drive_on.stop(m);
                s.plane.silence(m);
                s.heli.silence(m);
                let sounds = s.own_atv.clone().unwrap_or_else(|| s.bike.clone());
                s.atv_engine.update(&q.hands, dt, m, &sounds);
                // Its `[Wreck]` (MD162): the plane's emitter, on the quad's pack's list and ranges.
                s.clank.tick(m, &sounds.wreck, &q.crash, q.hands.at, dt, &mut s.dice);
                continue;
            }
            s.atv_engine.silence(m);
            // The Kiowa (V114): its one loop on the filtered collective, stopped while wrecked, and
            // its wreck clank on the plane's emitter with the helicopter's list. It has no touchdown.
            if let Some(heli) = &f.heli {
                s.engine.silence(m);
                s.edge.stop_rumble(m);
                s.drive_on.stop(m);
                s.plane.silence(m);
                let own = s.own.heli.clone();
                let (engine, wreck) = own.as_deref().map_or((&self.heli, &self.heli_wreck), |o| (&o.engine, &o.wreck));
                if heli.crash.wrecked {
                    s.heli.silence(m);
                } else {
                    s.heli.update(m, engine, heli.collective, heli.at, heli.vel, dt);
                }
                s.clank.tick(m, wreck, &heli.crash, heli.at, dt, &mut s.dice);
                continue;
            }
            s.heli.silence(m);
            if let Some((note, at)) = f.plane {
                s.engine.silence(m);
                s.edge.stop_rumble(m);
                s.drive_on.stop(m);
                // The wreck stops the engine sound and the unwreck (the respawn, or the L1+R1 reset)
                // starts it again (P187): silent from the wreck tick, back at the note the flight
                // gives it — idle, on the reset's closed throttle — on the first tick after.
                let own = s.own.plane.clone();
                let (engine, wreck, touchdown) = own.as_deref().map_or((&self.plane, &self.plane_wreck, &self.plane_touchdown), |o| (&o.engine, &o.wreck, &o.touchdown));
                if f.crash.wrecked {
                    s.plane.silence(m);
                } else {
                    s.plane.update(m, engine, note, at);
                }
                s.clank.tick(m, wreck, &f.crash, at, dt, &mut s.dice);
                s.tires.tick(m, touchdown, f.touchdown, at, &mut s.dice);
                continue;
            }
            s.edge.tick(m, &self.shootoff, &f.edge);
            s.plane.silence(m);
            match &f.note {
                Some(note) => s.engine.follow(note, h, dt, m, &s.bike),
                None => s.engine.update(h, dt, m, &s.bike),
            }
            s.drive_on.tick(m, &self.drive_on, &f.drive_on);
            let near = Play { at: Some(h.at), near: self.rider.near, far: self.rider.far, ..Play::default() };
            let busy = s.voice.busy(m, f.body.at, dt);
            // The sim's picks (P202), each emitter's where the sim has one: the voice only when the
            // rider runs a body actor, which is what picks it. The voice's at the entry where the bike
            // is and after it on the thrown body; the clank's at the entry's impulse and after it at the
            // wreck body's.
            let sim_voice = picks.filter(|_| f.emitters.is_some_and(|e| e.voices)).map(|p| p.voice);
            let sim_clank = picks.map(|p| p.clank);
            if let Some(Some((which, i))) = sim_voice {
                let list = match which {
                    game_sim::wreck_sound::Which::Fall => &self.rider.fall,
                    game_sim::wreck_sound::Which::Crash => &self.rider.impact,
                };
                if let Some((clip, _)) = list.get(i) {
                    let play = if f.wreck.is_some() { near } else { Play { at: Some(f.body.at), ..near } };
                    let id = m.play(clip, play);
                    s.voice.voice = Some(id);
                    s.shots.push(id);
                }
            }
            if let Some(i) = sim_clank {
                let impulse = if f.wreck.is_some() { f.bike.entry_impulse } else { f.bike.crash.impulse };
                if let Some(id) = s.bike_clank.picked(m, &s.bike.wreck, i, impulse, f.bike.at, dt) {
                    s.shots.push(id);
                }
            }
            if let Some(reason) = f.wreck {
                // The rider's voice by the wreck reason, as `game_sim::wreck_sound` sorts them: a fall
                // off the front or back is `[Fall]`, the rest `[IMPACT]`.
                let list = match reason {
                    1..=7 | 12 => Some((&self.rider.impact, 0)),
                    8..=11 | 14 => Some((&self.rider.fall, 1)),
                    _ => None,
                };
                if let (Some((list, k)), None) = (list, sim_voice) {
                    if let Some((clip, _)) = list.pick(&mut s.dice, &mut s.last[k]) {
                        let id = m.play(clip, near);
                        s.voice.voice = Some(id);
                        s.shots.push(id);
                    }
                }
                // The bike's clank, by the entry's own call (P144): only at `MinImpulse` and over.
                if sim_clank.is_none() {
                    if let Some(id) = s.bike_clank.entry(m, &s.bike.wreck, f.bike.entry_impulse, f.bike.at, dt, &mut s.dice) {
                        s.shots.push(id);
                    }
                }
            }
            // The bike's clank on the wreck body's hits (P144), every tick but the entry's: the
            // reason's copy it gates on is set a tick after the reason.
            if f.wreck.is_none() && sim_clank.is_none() {
                if let Some(id) = s.bike_clank.tick(m, &s.bike.wreck, &f.bike.crash, f.bike.at, dt, &mut s.dice) {
                    s.shots.push(id);
                }
            }
            // The rider's voice on the thrown body's touches (P180): `[IMPACT]`'s no-repeat pick, the
            // same one the entry's `[IMPACT]` reasons draw from.
            let b = &f.body;
            let speed = b.speed.max(s.voice.was);
            s.voice.was = if b.down { b.speed } else { 0.0 };
            if f.wreck.is_none() && sim_voice.is_none() && !busy && b.down && b.touching && self.rider.min_impulse < speed {
                if let Some((clip, _)) = self.rider.impact.pick(&mut s.dice, &mut s.last[0]) {
                    let id = m.play(clip, Play { at: Some(b.at), ..near });
                    s.voice.voice = Some(id);
                    s.shots.push(id);
                }
            }
            if f.wreck.is_some() {
                s.shots.retain(|&v| m.playing(v));
                if let Some((clip, _)) = self.world.oh.pick(&mut self.dice, &mut self.last[1]) {
                    m.play(clip, Play { gain: 0.6, bus: Bus::Crowd, ..Play::default() });
                }
            }
            // No cheer on a landed trick (C23): the original's crowd cheers only on a race place gained.
        }
    }

    /// **The crowd's place-change call** (C36, oracle `crowd_play`): on a track with a crowd, the
    /// call's list picked and played, but only once that kind's last sound has stopped.
    pub fn crowd(&mut self, call: CrowdCall) {
        if !self.world.crowd {
            return;
        }
        let Ok(mut m) = self.mixer.lock() else { return };
        let (k, list, at) = match call {
            CrowdCall::Cheer(at) => (0, &self.world.cheer, Some(at)),
            CrowdCall::PlayerCheer => (1, &self.world.player_cheer, None),
            CrowdCall::Boo => (2, &self.world.boo, None),
        };
        if self.crowd_voices[k].is_some_and(|v| m.playing(v)) {
            return;
        }
        let Some((clip, _)) = list.pick(&mut self.dice, &mut self.crowd_last[k]) else { return };
        // The original pans the Cheer by its angle and does not fade it with distance.
        let play = Play { at, near: f32::MAX, far: f32::MAX, bus: Bus::Crowd, ..Play::default() };
        self.crowd_voices[k] = Some(m.play(clip, play));
    }

    /// The path cars' loops (V74) where the cars are this tick, `at[k]` car `k`'s place in the order
    /// [`Sound::toys`] has them. The first call after the load (or after [`Sound::quiet`]) starts
    /// every enabled one, as the original's are started when the track loads; each later call moves
    /// them with their cars. A car missing from `at` keeps its loops where they were.
    pub fn toys_at(&mut self, at: &[[f32; 3]]) {
        let Ok(mut m) = self.mixer.lock() else { return };
        if !self.toys_started {
            self.toys_started = true;
            for (k, sounds) in self.toys.iter().enumerate() {
                let Some(&p) = at.get(k) else { continue };
                for t in sounds.iter().filter(|t| t.enabled) {
                    let play = Play { looping: t.looping, at: Some(p), near: t.near, far: t.far, ..Play::default() };
                    self.toy_voices.push((k, m.play(t.clip.clone(), play)));
                }
            }
            return;
        }
        for &(k, id) in &self.toy_voices {
            if let Some(&p) = at.get(k) {
                m.set(id, 1.0, 1.0, Some(p));
            }
        }
    }

    /// A player joined the running ride (P76): a seat of sounds on the first player's bike.
    pub fn seat_joined(&mut self) {
        let Some(bike) = self.seats.first().map(|s| s.bike.clone()) else { return };
        let n = self.seats.len() as u64;
        self.seats.push(SeatSound::new(bike, 0x9e37_79b9 ^ n));
    }

    /// Player `i` left the running ride (P76): their engine stops, and the seats after move up.
    pub fn seat_left(&mut self, i: usize) {
        if i >= self.seats.len() {
            return;
        }
        let mut s = self.seats.remove(i);
        if let Ok(mut m) = self.mixer.lock() {
            s.engine.silence(&mut m);
            s.plane.silence(&mut m);
            s.heli.silence(&mut m);
            s.car.silence(&mut m);
            for id in s.clank.voice().into_iter().chain(s.bike_clank.voice()) {
                m.stop(id);
            }
            if let Some(id) = s.tires.voice() {
                m.stop(id);
            }
            if let Some(id) = s.voice.voice() {
                m.stop(id);
            }
            s.drive_on.stop(&mut m);
        }
    }

    /// The ride is over: stop every effect, keep the music.
    pub fn quiet(&mut self) {
        if let Ok(mut m) = self.mixer.lock() {
            m.stop_all();
        }
        self.started = false;
        self.world_voices.clear();
        self.crowd_voices = [None; 3];
        self.toys_started = false;
        self.toy_voices.clear();
        for s in &mut self.seats {
            s.engine = Engine::new(s.dice.below(u32::MAX) as u64);
            s.plane = PlaneNote::default();
            s.heli = HeliNote::default();
            s.car = CarNote::default();
            s.shots.clear();
            s.held = false;
            s.clank.hushed();
            s.bike_clank.hushed();
            s.tires.hushed();
            s.voice.hushed();
            s.drive_on.hushed();
            // A pause in a cannonball must not boom again on the way out: the rider's reasons stay.
            s.edge.hushed();
        }
    }
}

impl Drop for Sound {
    /// The mixer outlives the ride (the menus' music plays on): leave it at the settings' own volume.
    /// A pause keeps the fade, as the original's does.
    fn drop(&mut self) {
        if let Ok(mut m) = self.mixer.lock() {
            m.music_edge = None;
        }
    }
}

/// Read a ride's sounds off the disc: the bikes' `.aud`s by archive, the rider, the machines, the
/// track and the race events.
pub struct Reading<'a> {
    pub lib: &'a mut Library,
}

impl Reading<'_> {
    fn text(&mut self, res: &str, member: &str) -> String {
        self.lib.text(res, member).unwrap_or_else(|| {
            println!("sound: no {member} in {res}");
            String::new()
        })
    }

    /// A bike's sounds out of its archive (`bikes\…\race250p.res` holds `aud\vehicle_250a.aud`).
    pub fn bike(&mut self, res: &str) -> BikeSounds {
        let Some(member) = self.lib.disc.res(res).ok().and_then(|r| {
            r.entries()
                .iter()
                .find(|e| {
                    let n = e.name.to_ascii_lowercase();
                    n.contains("vehicle_") && n.ends_with(".aud")
                })
                .map(|e| e.name.clone())
        }) else {
            println!("sound: no vehicle_*.aud in {res}");
            return BikeSounds::default();
        };
        let text = self.text(res, &member);
        let lib = &mut *self.lib;
        BikeSounds::read(&text, &mut |n| lib.clip(n))
    }

    /// **The wreck emitters' lengths for the simulation** (S173): the rider's `[Fall]` and `[IMPACT]`
    /// clips and the bike's `[Wreck]` ones, each list's in order, with the two `MinImpulse`s. The
    /// sim's emitters pick only while idle, and how long a pick keeps them busy is its clip's length,
    /// so every machine of a ride reads these whether its sound is on or not.
    pub fn wreck_kit(&mut self, bike: &str, rider: Option<&str>) -> game_sim::wreck_sound::Kit {
        let lengths = |l: &List| l.sounds.iter().map(|(c, _)| F(c.seconds())).collect::<Vec<_>>();
        let mut kit = game_sim::wreck_sound::Kit::default();
        if let Some(res) = rider {
            let r = self.rider(res);
            (kit.fall, kit.crash, kit.voice_min) = (lengths(&r.fall), lengths(&r.impact), F(r.min_impulse));
        }
        let member = self.lib.disc.res(bike).ok().and_then(|r| {
            r.entries()
                .iter()
                .find(|e| {
                    let n = e.name.to_ascii_lowercase();
                    n.contains("vehicle_") && n.ends_with(".aud")
                })
                .map(|e| e.name.clone())
        });
        if let Some(member) = member {
            let text = self.text(bike, &member);
            let lib = &mut *self.lib;
            let w = MachineWreck::read(&text, "", &mut |n| lib.clip(n));
            (kit.clank, kit.clank_min) = (lengths(&w.list), F(w.min_impulse));
        }
        kit
    }

    pub fn rider(&mut self, res: &str) -> RiderSounds {
        let text = self.text(res, "aud\\rider.aud");
        let lib = &mut *self.lib;
        RiderSounds::read(&text, &mut |n| lib.clip(n))
    }

    /// `res` is the machines' archive (`machine.res`).
    pub fn machines(&mut self, res: &str) -> LoopEngine {
        let cars = self.text(res, "aud\\carengine.aud");
        let lib = &mut *self.lib;
        LoopEngine::read(&cars, "biplane", &mut |n| lib.clip(n))
    }

    /// The cars' engine voices (S247): `carengine.aud`'s `[buggy]`, `[baja]` and `[monstertruck]`.
    pub fn cars(&mut self, res: &str) -> Vec<CarEngine> {
        let text = self.text(res, "aud\\carengine.aud");
        let lib = &mut *self.lib;
        CAR_PROFILES.iter().map(|n| CarEngine::read(&text, n, &mut |c| lib.clip(c))).collect()
    }

    /// The plane's wreck clank (P164): `machine.aud`'s `[biplaneWreck]` in the machines' archive.
    /// A track's drive-on materials, out of its archive's `Col\template.cmt` (P145).
    pub fn drive_on(&mut self, track_res: &str) -> DriveOnTable {
        let text = self.text(track_res, "col\\template.cmt");
        let lib = &mut *self.lib;
        DriveOnTable::read(&text, &mut |n| lib.clip(n))
    }

    /// A track's collision sounds, out of the same `Col\template.cmt` (F27).
    pub fn hits(&mut self, track_res: &str) -> HitTable {
        let text = self.text(track_res, "col\\template.cmt");
        let lib = &mut *self.lib;
        HitTable::read(&text, &mut |n| lib.clip(n))
    }

    /// The Kiowa's engine (V114): `otherengine.aud`'s `[Helicopter]` in the machines' archive.
    pub fn helicopter(&mut self, res: &str) -> HeliEngine {
        let text = self.text(res, "aud\\otherengine.aud");
        let lib = &mut *self.lib;
        HeliEngine::read(&text, &mut |n| lib.clip(n))
    }

    /// The Kiowa's wreck clank (V114): `machine.aud`'s `[helicopterWreck]`, the plane's emitter on the
    /// helicopter's own list. `machine.aud` has no `[helicopterTire…]`, so it has no touchdown.
    pub fn helicopter_wreck(&mut self, res: &str) -> MachineWreck {
        let text = self.text(res, "aud\\machine.aud");
        let lib = &mut *self.lib;
        MachineWreck::read(&text, "helicopter", &mut |n| lib.clip(n))
    }

    pub fn plane_wreck(&mut self, res: &str) -> MachineWreck {
        let text = self.text(res, "aud\\machine.aud");
        let lib = &mut *self.lib;
        MachineWreck::read(&text, "biplane", &mut |n| lib.clip(n))
    }

    /// The plane's wheels (P146): `machine.aud`'s `[biplaneTireParams]` and `[biplaneTireTouchdown]`.
    pub fn plane_touchdown(&mut self, res: &str) -> MachineTouchdown {
        let text = self.text(res, "aud\\machine.aud");
        let lib = &mut *self.lib;
        MachineTouchdown::read(&text, "biplane", &mut |n| lib.clip(n))
    }

    /// `track` is the track's name (`free10`): its `.aud` is in `tracks\free10.res`, the race's events
    /// in `tracks\free10_2.res`.
    pub fn world(&mut self, track_res: &str, events_res: &str, track: &str) -> WorldSounds {
        let t = self.text(track_res, &format!("tracks\\{track}\\{track}.aud"));
        let e = self.text(events_res, "aud\\event.aud");
        let lib = &mut *self.lib;
        WorldSounds::read(&t, &e, &mut |n| lib.clip(n))
    }

    /// A track's own `.aud` alone, its emitters without the race events' (P71's other maps).
    pub fn track_only(&mut self, track_res: &str, track: &str) -> WorldSounds {
        let t = self.text(track_res, &format!("tracks\\{track}\\{track}.aud"));
        let lib = &mut *self.lib;
        WorldSounds::read(&t, "", &mut |n| lib.clip(n))
    }

    /// The path cars' loops (V74): `names[k]` is car `k`'s `Sound1..n`, looked up in the track's own
    /// `.toy` beside its `.aud`.
    pub fn toys(&mut self, track_res: &str, track: &str, names: &[Vec<String>]) -> Vec<Vec<ToySound>> {
        if names.iter().all(|n| n.is_empty()) {
            return vec![Vec::new(); names.len()];
        }
        let t = self.text(track_res, &format!("tracks\\{track}\\{track}.toy"));
        let lib = &mut *self.lib;
        ToySound::cars(&t, names, &mut |n| lib.clip(n))
    }

    /// The shootoff's boom and rumble, out of the race events' `aud\event.aud`.
    pub fn shootoff(&mut self, events_res: &str) -> Shootoff {
        let e = self.text(events_res, "aud\\event.aud");
        let lib = &mut *self.lib;
        Shootoff::read(&e, &mut |n| lib.clip(n))
    }
}

// --- the device ---------------------------------------------------------------------------------------

/// The desktop's own players, tried in order; each takes raw 48 kHz 16-bit stereo on its stdin.
const PLAYERS: [(&str, &[&str]); 3] = [
    ("pw-cat", &["--playback", "--latency", "20ms", "--raw", "--format", "s16", "--rate", "48000", "--channels", "2", "-"]),
    ("pacat", &["--latency-msec=20", "--raw", "--format=s16le", "--rate=48000", "--channels=2"]),
    ("aplay", &["-q", "--buffer-time=40000", "-f", "S16_LE", "-r", "48000", "-c", "2", "-t", "raw"]),
];

/// How far ahead of the wall clock the mix is written: the pipe and the player's own buffer hold
/// this much, which is the effects' latency.
const LEAD: f64 = 0.06;

/// **The sound going out**: a thread that renders the mixer as the wall clock goes and writes it to a
/// player's stdin. Dropping it stops both.
pub struct Output {
    stop: Arc<std::sync::atomic::AtomicBool>,
    thread: Option<std::thread::JoinHandle<()>>,
    pub player: String,
}

impl Output {
    #[cfg_attr(any(target_arch = "wasm32", target_os = "ios", target_os = "android", target_os = "macos", windows), allow(unreachable_code))]
    pub fn start(mixer: Arc<Mutex<Mixer>>) -> Result<Output, String> {
        // The iPhone (P200): no players to pipe to; an AudioQueue pulls the mix as it plays, kept
        // by a thread that waits for the stop, so dropping this stops it as on the desktop. P296:
        // the music is silent while another app's plays, and the thread starts a new queue each
        // time the audio session asks (an interruption over, the app back), so sound always returns.
        #[cfg(target_os = "ios")]
        {
            let fill = |mixer: Arc<Mutex<Mixer>>| -> Box<dyn FnMut(&mut [i16]) + Send> {
                Box::new(move |out: &mut [i16]| match mixer.lock() {
                    Ok(mut m) => {
                        m.hear_other_audio(openmx_ios::other_audio());
                        m.render(out)
                    }
                    Err(_) => out.fill(0),
                })
            };
            let mut done = openmx_ios::audio_restarts();
            let mut sound = Some(openmx_ios::Sound::start(RATE, fill(mixer.clone()))?);
            let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
            let quit = stop.clone();
            let thread = std::thread::spawn(move || {
                // a failed start is tried again a second on, not every wake
                let mut wait = 0u32;
                while !quit.load(std::sync::atomic::Ordering::Relaxed) {
                    std::thread::park_timeout(std::time::Duration::from_millis(50));
                    wait = wait.saturating_sub(1);
                    // P339: the player let the music go on under another app's: the session stops
                    // that app's, and the output starts again after it
                    if mixer.lock().is_ok_and(|mut m| m.take_over_asked()) {
                        println!("audio: {}", openmx_ios::take_over_audio());
                    }
                    let want = openmx_ios::audio_restarts();
                    if (want == done && sound.is_some()) || wait > 0 {
                        continue;
                    }
                    drop(sound.take());
                    let active = openmx_ios::activate_audio();
                    match openmx_ios::Sound::start(RATE, fill(mixer.clone())) {
                        Ok(s) => {
                            sound = Some(s);
                            done = want;
                            println!("sound: the AudioQueue started again ({want}, session {})", if active { "active" } else { "not active" });
                        }
                        Err(e) => {
                            wait = 20;
                            println!("sound: starting again: {e}");
                        }
                    }
                }
                drop(sound);
            });
            return Ok(Output { stop, thread: Some(thread), player: "an AudioQueue".into() });
        }
        // Windows (P192), Linux, Android (P308, AAudio) and the Mac (P351, CoreAudio): cpal pulls the mix as the device plays it, as the iPhone's
        // AudioQueue does. Linux used to pipe to a player paced by the wall clock, which piled up
        // in the pipe (up to ~340 ms) whenever the sound card's clock ran slower; the players stay
        // as the fallback when cpal can't open a device. The stream is opened and kept on the
        // thread, which a stream need not be able to leave.
        #[cfg(any(windows, target_os = "linux", target_os = "android", target_os = "macos"))]
        {
            let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
            let quit = stop.clone();
            let (said, opened) = std::sync::mpsc::channel();
            let m = mixer.clone();
            let thread = std::thread::spawn(move || {
                let fill = || -> Box<dyn FnMut(&mut [i16]) + Send> {
                    let mut feed = feed(m.clone());
                    Box::new(move |out: &mut [i16]| {
                        // P311: silent, and the mix not moved on, from the moment the app went away
                        // till the stream stands still, or if it would not
                        #[cfg(target_os = "android")]
                        if openmx_android::away::paused() {
                            return out.fill(0);
                        }
                        feed(out)
                    })
                };
                // B152: on Linux an open that waits for ever is given up on, not waited for
                let open = || {
                    #[cfg(target_os = "linux")]
                    return DeviceSound::start_within(RATE, fill(), OPEN_LIMIT);
                    #[cfg(not(target_os = "linux"))]
                    DeviceSound::start(RATE, fill())
                };
                // the stream lives as long as this thread holds it (`.err()` on it would drop it at once)
                let mut kept = match open() {
                    Ok(s) => KeptOpen::new(s),
                    Err(why) => return drop(said.send(Some(why))),
                };
                let _ = said.send(None);
                // P311: the Android app away, the stream stands still (the music where it was) rather
                // than playing on behind the home screen like a music player's.
                #[allow(unused_mut)]
                let mut still = false;
                while !quit.load(std::sync::atomic::Ordering::Relaxed) {
                    std::thread::park_timeout(std::time::Duration::from_millis(50));
                    #[cfg(target_os = "android")]
                    if openmx_android::away::paused() != still {
                        still = !still;
                        if let Some(s) = &kept.sound {
                            s.stand_still(still);
                        }
                    }
                    // B89: a stream that failed or stalled is opened again
                    if kept.tend(still, open) && still {
                        #[cfg(target_os = "android")]
                        if let Some(s) = &kept.sound {
                            s.stand_still(true);
                        }
                    }
                }
            });
            match opened.recv().map_err(|e| e.to_string())? {
                None => return Ok(Output { stop, thread: Some(thread), player: "cpal".into() }),
                #[cfg(any(windows, target_os = "android", target_os = "macos"))]
                Some(why) => return Err(why),
                #[cfg(not(any(windows, target_os = "android", target_os = "macos")))]
                Some(why) => {
                    let _ = thread.join();
                    println!("sound: cpal: {why}; piping to a player instead");
                }
            }
        }
        // The browser (P196): no players and no thread; the page's WebAudio, kept fed a frame at a
        // time ([`crate::web_host::next_frame`]) for as long as the mixer lives.
        #[cfg(target_arch = "wasm32")]
        {
            crate::web_host::sound_from(Arc::downgrade(&mixer));
            let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
            return Ok(Output { stop, thread: None, player: "the page's WebAudio".into() });
        }
        let mut child = None;
        for (name, args) in PLAYERS {
            let spawned = std::process::Command::new(name)
                .args(args)
                .stdin(std::process::Stdio::piped())
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .spawn();
            if let Ok(c) = spawned {
                child = Some((name.to_string(), c));
                break;
            }
        }
        let (player, mut child) = child.ok_or("no pw-cat, pacat or aplay to play sound through")?;
        let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let quit = stop.clone();
        let mut pipe = child.stdin.take().ok_or("the player has no stdin")?;
        let thread = std::thread::spawn(move || {
            let mut feed = feed(mixer);
            let t0 = std::time::Instant::now();
            let mut written: u64 = 0;
            let mut buf = vec![0i16; 1024 * 2];
            let mut bytes = Vec::with_capacity(buf.len() * 2);
            while !quit.load(std::sync::atomic::Ordering::Relaxed) {
                let due = ((t0.elapsed().as_secs_f64() + LEAD) * RATE as f64) as u64;
                // Fell far behind (a stall): skip ahead rather than play the backlog.
                if due > written + RATE as u64 / 2 {
                    written = due - (LEAD * RATE as f64) as u64;
                }
                while written < due {
                    let n = ((due - written) as usize).min(1024);
                    let out = &mut buf[..n * 2];
                    // B89: a poisoned mixer mixes on, as the device stream's does
                    feed(out);
                    bytes.clear();
                    for s in out.iter() {
                        bytes.extend_from_slice(&s.to_le_bytes());
                    }
                    if pipe.write_all(&bytes).is_err() {
                        return;
                    }
                    written += n as u64;
                }
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            drop(pipe);
            let _ = child.kill();
            let _ = child.wait();
        });
        Ok(Output { stop, thread: Some(thread), player })
    }
}

/// The sound out of the default device, cpal pulling the mix as it plays (WASAPI on Windows, ALSA
/// (PipeWire's) on Linux). The device's own mix format is taken (float, its rate, its channels), so
/// the mix is rendered at `rate` stereo and resampled to it. A small fixed buffer keeps the
/// effects' latency low; a device that won't take it gets its default.
#[cfg(any(windows, target_os = "linux", target_os = "android", target_os = "macos"))]
pub struct DeviceSound(
    #[cfg_attr(not(target_os = "android"), allow(dead_code))] cpal::Stream,
    /// B89: the stream said it failed (a device gone, PipeWire restarted, a suspend), or stopped
    /// pulling the mix: [`KeptOpen`] opens a new one.
    Arc<StreamHealth>,
);

/// B89: what a device stream tells the thread keeping it of how it goes: an error it said, and the
/// buffers it has pulled, which stop moving when the device stops pulling without a word.
#[derive(Default)]
pub struct StreamHealth {
    failed: std::sync::atomic::AtomicBool,
    pulled: std::sync::atomic::AtomicU64,
}

/// B89: a device's stream as [`KeptOpen`] keeps it.
pub trait Opened {
    /// The stream said it failed, or has stopped for good.
    fn broken(&self) -> bool;
    /// Buffers pulled so far: one that stops moving while the stream should play is a stall.
    fn pulled(&self) -> u64;
    /// Close it. A broken cpal ALSA stream can spin in its write loop and never let its drop
    /// return, so the desktop's is closed on a thread of its own.
    fn close(self)
    where
        Self: Sized,
    {
    }
}

/// How long a stream may pull nothing before it is taken for dead (B89), in the keeping thread's
/// 50 ms wakes; and how long a failed open waits before the next.
const STALL_WAKES: u32 = 40;
const REOPEN_WAKES: u32 = 20;

/// **The device stream, kept open** (B89): a stream that fails (it said so, or pulled nothing for
/// two seconds) is closed and a new one opened, and an open that fails is tried again a second on,
/// so the sound comes back after a device change, a PipeWire restart or a suspend rather than
/// staying out till the shell restarts.
pub struct KeptOpen<S: Opened> {
    pub sound: Option<S>,
    wait: u32,
    last_pulled: u64,
    /// What the stream had pulled when it opened.
    opened_at: u64,
    still_for: u32,
    said: bool,
}

impl<S: Opened> KeptOpen<S> {
    pub fn new(sound: S) -> KeptOpen<S> {
        let at = sound.pulled();
        KeptOpen { last_pulled: at, opened_at: at, sound: Some(sound), wait: 0, still_for: 0, said: false }
    }

    /// Each wake of the keeping thread: `standing_still` while the stream is paused on purpose (no
    /// stall then). Whether a new stream was opened.
    pub fn tend(&mut self, standing_still: bool, open: impl FnOnce() -> Result<S, String>) -> bool {
        if let Some(s) = &self.sound {
            let pulled = s.pulled();
            self.still_for = if pulled != self.last_pulled || standing_still { 0 } else { self.still_for + 1 };
            self.last_pulled = pulled;
            // a stream that never pulled since it opened is a device not pulling yet (a paused
            // sink), not a cut stream: it is left alone, not opened again every two seconds
            let stalled = self.still_for >= STALL_WAKES && pulled != self.opened_at;
            if !s.broken() && !stalled {
                return false;
            }
            println!("sound: the device stream {}; opening it again", if stalled { "stopped pulling the mix" } else { "failed" });
            if let Some(s) = self.sound.take() {
                s.close();
            }
        }
        self.wait = self.wait.saturating_sub(1);
        if self.wait > 0 {
            return false;
        }
        match open() {
            Ok(s) => {
                println!("sound: the device stream is open again");
                self.last_pulled = s.pulled();
                self.opened_at = self.last_pulled;
                self.still_for = 0;
                self.sound = Some(s);
                self.said = false;
                true
            }
            Err(e) => {
                self.wait = REOPEN_WAKES;
                if !std::mem::replace(&mut self.said, true) {
                    println!("sound: opening the device again: {e}; trying every second");
                }
                false
            }
        }
    }
}

impl<S: Opened> Drop for KeptOpen<S> {
    fn drop(&mut self) {
        if let Some(s) = self.sound.take() {
            s.close();
        }
    }
}

/// **The mix as a device pulls it** (B89): the mixer rendered into each buffer asked for. A mixer
/// poisoned by a panic elsewhere (a shell call holding it) is taken back and mixes on, and a mix
/// that panics here gives one buffer of silence instead of killing the device's thread; a second
/// panic in a row starts the mix over (the voices stopped, the next song), which is what was
/// tripping it.
pub fn feed(mixer: Arc<Mutex<Mixer>>) -> impl FnMut(&mut [i16]) + Send {
    let mut panics = 0u32;
    move |out: &mut [i16]| {
        let mut m = lock_mixer(&mixer);
        if panics >= 2 {
            m.start_over();
        }
        match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| m.render(out))) {
            Ok(()) => panics = 0,
            Err(_) => {
                out.fill(0);
                panics = panics.saturating_add(1);
                if panics.is_power_of_two() {
                    println!("sound: the mix panicked ({panics} in a row); {}", if panics >= 2 { "starting it over" } else { "mixing on" });
                }
            }
        }
    }
}

/// The mixer, locked; one poisoned by a panic while another thread held it is taken back as it
/// stands (B89), said once, rather than left silent for ever.
pub fn lock_mixer(mixer: &Mutex<Mixer>) -> std::sync::MutexGuard<'_, Mixer> {
    mixer.lock().unwrap_or_else(|p| {
        println!("sound: a panic left the mixer poisoned; mixing on");
        mixer.clear_poison();
        p.into_inner()
    })
}

#[cfg(any(windows, target_os = "linux", target_os = "android", target_os = "macos"))]
impl DeviceSound {
    /// Frames per period asked for: ~11 ms at 48 kHz (ALSA keeps two periods).
    // ponytail: fixed 512; make it a setting if a device crackles at this size
    const PERIOD: u32 = 512;

    pub fn start(rate: u32, fill: Box<dyn FnMut(&mut [i16]) + Send>) -> Result<DeviceSound, String> {
        use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
        let device = cpal::default_host().default_output_device().ok_or("no sound device")?;
        let config = device.default_output_config().map_err(|e| e.to_string())?;
        if config.sample_format() != cpal::SampleFormat::F32 {
            return Err(format!("the sound device mixes in {}, not float", config.sample_format()));
        }
        let mut config = config.config();
        let channels = config.channels as usize;
        let fill = Arc::new(Mutex::new(fill));
        let health = Arc::new(StreamHealth::default());
        let build = |config: &cpal::StreamConfig| {
            let mut resample = Resample::new(rate, config.sample_rate.0);
            let fill = fill.clone();
            let (pulls, fails) = (health.clone(), health.clone());
            device.build_output_stream(
                config,
                move |out: &mut [f32], _| {
                    pulls.pulled.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    // B89: a panic in here would end cpal's thread and the sound with it
                    let mut fill = fill.lock().unwrap_or_else(|p| p.into_inner());
                    let ok = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                        for frame in out.chunks_mut(channels) {
                            let [l, r] = resample.next(&mut *fill);
                            frame[0] = l;
                            if channels > 1 {
                                frame[1] = r;
                            }
                            frame.iter_mut().skip(2).for_each(|s| *s = 0.0);
                        }
                    }));
                    if ok.is_err() {
                        out.fill(0.0);
                    }
                },
                // B89: said once (cpal's ALSA says a cut-off stream's error thousands of times a
                // second), and the stream opened again by the thread keeping it
                move |e| {
                    if !fails.failed.swap(true, std::sync::atomic::Ordering::Relaxed) {
                        eprintln!("sound: {e}");
                    }
                },
                None,
            )
        };
        config.buffer_size = cpal::BufferSize::Fixed(Self::PERIOD);
        let stream = build(&config)
            .or_else(|_| {
                config.buffer_size = cpal::BufferSize::Default;
                build(&config)
            })
            .map_err(|e| e.to_string())?;
        stream.play().map_err(|e| e.to_string())?;
        Ok(DeviceSound(stream, health))
    }

    /// Take the stream for failed, as an error from the device does (B89's tests).
    #[allow(dead_code)]
    pub fn fail(&self) {
        self.1.failed.store(true, std::sync::atomic::Ordering::Relaxed);
    }

    /// B152: [`DeviceSound::start`], given up after `limit` ([`open_within`]).
    #[cfg(target_os = "linux")]
    pub fn start_within(rate: u32, fill: Box<dyn FnMut(&mut [i16]) + Send>, limit: std::time::Duration) -> Result<DeviceSound, String> {
        open_within(move || DeviceSound::start(rate, fill), limit)
    }
}

/// B152: a device stream's open on a thread of its own, given up after `limit`. Under load
/// PipeWire's ALSA plugin can wait for ever inside the open (in `snd_pcm_prepare`), which held the
/// thread keeping the sound, and so the drop of [`Output`] joining it, for good. An open given up
/// on is left behind, and its stream closed should it ever open; while [`LEFT_BEHIND_MAX`] are
/// still waiting no new one starts, so a device stuck for good holds that many threads, not one
/// more each retry.
pub fn open_within<S: Opened + Send + 'static>(
    open: impl FnOnce() -> Result<S, String> + Send + 'static,
    limit: std::time::Duration,
) -> Result<S, String> {
    use std::sync::atomic::Ordering::SeqCst;
    if LEFT_BEHIND.load(SeqCst) >= LEFT_BEHIND_MAX {
        return Err(format!("{LEFT_BEHIND_MAX} opens of the device are still waiting"));
    }
    // (given up, what the open gave)
    type Slot<S> = (bool, Option<Result<S, String>>);
    let slot: Arc<(Mutex<Slot<S>>, std::sync::Condvar)> = Arc::new((Mutex::new((false, None)), std::sync::Condvar::new()));
    let theirs = slot.clone();
    std::thread::Builder::new()
        .name("sound-open".into())
        .spawn(move || {
            let opened = open();
            let (lock, said) = &*theirs;
            let mut s = lock.lock().unwrap_or_else(|p| p.into_inner());
            if s.0 {
                LEFT_BEHIND.fetch_sub(1, std::sync::atomic::Ordering::SeqCst);
                if let Ok(late) = opened {
                    late.close();
                }
            } else {
                s.1 = Some(opened);
                said.notify_one();
            }
        })
        .map_err(|e| e.to_string())?;
    let (lock, said) = &*slot;
    let s = lock.lock().unwrap_or_else(|p| p.into_inner());
    let (mut s, _) = said.wait_timeout_while(s, limit, |s| s.1.is_none()).unwrap_or_else(|p| p.into_inner());
    s.1.take().unwrap_or_else(|| {
        s.0 = true;
        LEFT_BEHIND.fetch_add(1, SeqCst);
        Err(format!("the device did not open within {} s", limit.as_secs_f32()))
    })
}

/// B152: opens given up on by [`open_within`] and still waiting, and how many may be.
static LEFT_BEHIND: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
pub const LEFT_BEHIND_MAX: usize = 2;

/// B152: how long the thread keeping the sound waits for a device stream to open before it gives
/// that open up and tries again.
#[cfg(target_os = "linux")]
pub const OPEN_LIMIT: std::time::Duration = std::time::Duration::from_secs(5);

#[cfg(any(windows, target_os = "linux", target_os = "android", target_os = "macos"))]
impl Opened for DeviceSound {
    fn broken(&self) -> bool {
        self.1.failed.load(std::sync::atomic::Ordering::Relaxed)
    }

    fn pulled(&self) -> u64 {
        self.1.pulled.load(std::sync::atomic::Ordering::Relaxed)
    }

    #[cfg(target_os = "linux")]
    fn close(self) {
        // cpal's ALSA stream joins its thread on drop, which a write loop spinning on an error
        // need not let go of; this thread is left behind then, not the one keeping the sound
        let _ = std::thread::Builder::new().name("sound-close".into()).spawn(move || drop(self));
    }
}

#[cfg(any(windows, target_os = "linux", target_os = "android", target_os = "macos"))]
impl DeviceSound {
    /// Stop pulling the mix (`still`), the device silent and the mix where it was, or start again
    /// (P311: the Android app away and back).
    #[cfg(target_os = "android")]
    pub fn stand_still(&self, still: bool) {
        use cpal::traits::StreamTrait;
        let r = if still { self.0.pause().map_err(|e| e.to_string()) } else { self.0.play().map_err(|e| e.to_string()) };
        match r {
            Ok(()) => println!("sound: {}", if still { "stands still, the app away" } else { "on again" }),
            Err(e) => println!("sound: could not {} the stream: {e}", if still { "pause" } else { "restart" }),
        }
    }
}

impl Drop for Output {
    fn drop(&mut self) {
        self.stop.store(true, std::sync::atomic::Ordering::Relaxed);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

/// The user's own music folder: `music/` beside the settings.
pub fn folder(settings_dir: &Path) -> PathBuf {
    settings_dir.join("music")
}

/// Every music source this shell has: the disc's (when there is a disc), then the folder's.
pub fn sources(disc: Option<(&mut Disc, PathBuf)>, settings_dir: &Path) -> Vec<Arc<dyn MusicSource>> {
    let mut out: Vec<Arc<dyn MusicSource>> = Vec::new();
    if let Some((disc, image)) = disc {
        match DiscMusic::read(disc, image) {
            Ok(m) => out.push(Arc::new(m)),
            Err(e) => println!("music: the disc's songs: {e}"),
        }
    }
    out.push(Arc::new(FolderMusic::scan(&folder(settings_dir))));
    out
}

/// A slider's value (`0..=100`) as a gain: the original's, which hands the sound system `value / 100`.
pub fn volume(value: u8) -> f32 {
    value.min(100) as f32 / 100.0
}

/// Every slider of the original's Game Audio Options page (P56), `0..=100` each.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Levels {
    pub music: u8,
    /// The user's own folder: the original's "User Soundtracks" (its ripped music).
    pub folder: u8,
    pub effects: u8,
    pub crowd: u8,
    pub engine: u8,
    pub menu: u8,
}

/// **The shell's sound**, which outlives a ride under the front end: the mixer with the music in it,
/// and the player it goes out through, if there is one (none when `out` is false — a headless run, or
/// `--no-sound` — and then nothing is rendered at all).
pub struct Speakers {
    pub mixer: Arc<Mutex<Mixer>>,
    _out: Option<Output>,
    /// The menus' clicks (P65), once read off the disc.
    menu: Option<MenuSounds>,
}

impl Speakers {
    pub fn start(music: Music, out: bool) -> Speakers {
        let mixer = Arc::new(Mutex::new(Mixer::new(music)));
        let out = match out {
            false => None,
            true => match Output::start(mixer.clone()) {
                Ok(o) => {
                    println!("sound: through {}", o.player);
                    Some(o)
                }
                Err(e) => {
                    println!("sound: {e} — the shell is silent");
                    None
                }
            },
        };
        Speakers { mixer, _out: out, menu: None }
    }

    /// The front end's sounds off the disc (P65): its loop into the mixer, its clicks kept here.
    pub fn menu_sounds(&mut self, sounds: MenuSounds) {
        if let Ok(mut m) = self.mixer.lock() {
            m.menu_music = sounds.music.clone();
        }
        self.menu = Some(sounds);
    }

    /// Whether the front end is up (P65): the menu's loop in place of the ride's songs. Going into a
    /// ride starts a new song rather than the one held under the menus.
    pub fn front_end(&self, on: bool) {
        if let Ok(mut m) = self.mixer.lock()
            && m.front_end != on
        {
            m.front_end = on;
            if !on {
                m.music.next();
            }
        }
    }

    /// Start on the front end, the songs silent from the first sample: the shell opens on its menus,
    /// so no song plays before their loop.
    pub fn open_on_front_end(&self) {
        if let Ok(mut m) = self.mixer.lock() {
            m.front_end = true;
            m.menu_fade = 1.0;
        }
    }

    /// One of the menus' clicks, when anything renders the mix.
    pub fn click(&self, click: Click) {
        let (Some(menu), Some(mixer)) = (&self.menu, self.live()) else { return };
        if let Ok(mut m) = mixer.lock() {
            menu.play(&mut m, click);
        }
    }

    /// The mixer, if anything renders it: a voice started in one nobody renders never ends.
    pub fn live(&self) -> Option<Arc<Mutex<Mixer>>> {
        self._out.as_ref().map(|_| self.mixer.clone())
    }

    /// The settings' music pick (`off`, `shuffle`, `order` or a track's id) and the sliders.
    pub fn apply(&self, pick: &str, levels: Levels) {
        let Ok(mut m) = self.mixer.lock() else { return };
        let want = Pick::parse(pick);
        if *m.music.pick() != want {
            m.music.set_pick(want);
        }
        m.music_volume = volume(levels.music);
        m.folder_volume = volume(levels.folder);
        m.effects_volume = volume(levels.effects);
        m.crowd_volume = volume(levels.crowd);
        m.engine_volume = volume(levels.engine);
        m.menu_volume = volume(levels.menu);
    }

    /// The mixer whether or not anything renders it, for a test to listen to.
    #[allow(dead_code)]
    pub fn mixer(&self) -> &Arc<Mutex<Mixer>> {
        &self.mixer
    }

    /// Play a song now (the pause's song row, P56), the music held or not (P174).
    pub fn play_now(&self, id: &str) {
        if let Ok(mut m) = self.mixer.lock() {
            m.music.hold(false);
            m.music.play_now(id);
        }
    }

    /// On to the next song (the pause's Skip Song), playing if it was held (P174).
    pub fn skip(&self) {
        if let Ok(mut m) = self.mixer.lock() {
            m.music.hold(false);
            m.music.next();
        }
    }

    /// Back to the song before (P174's pause player), playing if it was held.
    pub fn back(&self) {
        if let Ok(mut m) = self.mixer.lock() {
            m.music.hold(false);
            m.music.back();
        }
    }

    /// Hold the music where it is, or let it play on (P174's pause player).
    pub fn hold(&self, on: bool) {
        if let Ok(mut m) = self.mixer.lock() {
            m.music.hold(on);
        }
    }

    /// Whether the music is held.
    pub fn held(&self) -> bool {
        self.mixer.lock().is_ok_and(|m| m.music.held())
    }

    /// The song playing, by id.
    pub fn now(&self) -> Option<String> {
        self.mixer.lock().ok()?.music.now().map(str::to_string)
    }

    /// Every track the sources have, as the settings' choices: `(id, label)`, each with its game
    /// once there is more than one (MD7).
    pub fn choices(&self) -> Vec<(String, String)> {
        match self.mixer.lock() {
            Ok(m) => m.music.labels(),
            Err(_) => Vec::new(),
        }
    }

    /// Which music packs play (MD7, [`Music::set_packs`]) and which other sources (P317,
    /// [`Music::set_sources_off`]); whether the songs listed changed.
    pub fn music_packs(&self, folder: bool, off: &[String], sources_off: &[String]) -> bool {
        self.mixer.lock().is_ok_and(|mut m| {
            let packs = m.music.set_packs(folder, off);
            m.music.set_sources_off(sources_off) || packs
        })
    }

    /// Every game the songs come from (P317, [`Music::games`]).
    pub fn games(&self) -> Vec<Game> {
        self.mixer.lock().map(|m| m.music.games()).unwrap_or_default()
    }

    /// A music source read again (MD7, [`Music::set_source`]).
    pub fn set_source(&self, source: Arc<dyn MusicSource>) {
        if let Ok(mut m) = self.mixer.lock() {
            m.music.set_source(source);
        }
    }
}

impl Sound {
    /// A ride's sounds off the disc: one bike `.aud` for each seat's bike archive (`bikes`), the
    /// rider's voice, the machines, and the track's emitters with the race events'.
    pub fn read(
        mixer: Arc<Mutex<Mixer>>,
        disc: Disc,
        bikes: &[String],
        rider: Option<&str>,
        machines: &str,
        track_res: &str,
        events_res: Option<&str>,
        track: &str,
    ) -> Result<Sound, String> {
        let mut lib = Library::open(disc)?;
        let mut read = Reading { lib: &mut lib };
        let mut sound = Sound::new(mixer);
        let mut by_archive: Vec<(String, Arc<BikeSounds>)> = Vec::new();
        for (i, res) in bikes.iter().enumerate() {
            let bike = match by_archive.iter().find(|(r, _)| r == res) {
                Some((_, b)) => b.clone(),
                None => {
                    let b = Arc::new(read.bike(res));
                    by_archive.push((res.clone(), b.clone()));
                    b
                }
            };
            sound.seats.push(SeatSound::new(bike, 0x9e37_79b9 ^ i as u64));
        }
        if let Some(rider) = rider {
            sound.rider = read.rider(rider);
        }
        sound.plane = read.machines(machines);
        sound.plane_wreck = read.plane_wreck(machines);
        sound.heli = read.helicopter(machines);
        sound.heli_wreck = read.helicopter_wreck(machines);
        sound.cars = read.cars(machines);
        sound.plane_touchdown = read.plane_touchdown(machines);
        sound.world = read.world(track_res, events_res.unwrap_or(track_res), track);
        sound.shootoff = read.shootoff(events_res.unwrap_or(track_res));
        sound.drive_on = read.drive_on(track_res);
        sound.hits = read.hits(track_res);
        let (clips, bytes) = lib.held();
        println!("sound: {clips} clips decoded, {:.1} MB", bytes as f64 / (1 << 20) as f64);
        Ok(sound)
    }
}

/// [`Reading::wreck_kit`] off the disc: what each sim rider's wreck emitters are loaded with (S173).
pub fn wreck_kit(disc: Disc, bike: &str, rider: Option<&str>) -> Result<game_sim::wreck_sound::Kit, String> {
    let mut lib = Library::open(disc)?;
    Ok(Reading { lib: &mut lib }.wreck_kit(bike, rider))
}

/// [`BikeSounds::note_sounds`] off the disc for the bike archive `bike`: what a race's engine notes
/// in the Sim are loaded with, whether the sound is on or not (S363).
pub fn note_sounds(disc: Disc, bike: &str) -> Result<game_sim::engine_note::NoteSounds, String> {
    let mut lib = Library::open(disc)?;
    Ok(Reading { lib: &mut lib }.bike(bike).note_sounds())
}

/// One map of a world of disc tracks (P71), as its sound emitters are read: its archive
/// (`tracks\\free07.res`), its name (`free07`), its offset in the world, and the world rectangle it
/// owns, `[x0, z0, x1, z1]`.
pub struct MapSounds {
    pub res: String,
    pub track: String,
    pub at: [f32; 2],
    pub owned: [f32; 4],
}

impl Sound {
    /// The path cars' loops (V74), read off the disc for the track's cars: `names[k]` is car `k`'s
    /// `Sound1..n` (`game_render::toy::Car::sounds`), in the order the ride drives them.
    pub fn set_toys(&mut self, disc: Disc, track_res: &str, track: &str, names: &[Vec<String>]) -> Result<(), String> {
        let mut lib = Library::open(disc)?;
        let mut read = Reading { lib: &mut lib };
        self.toys = read.toys(track_res, track, names);
        let n: usize = self.toys.iter().map(Vec::len).sum();
        if n > 0 {
            println!("sound: {n} toy loops on {} cars", self.toys.iter().filter(|t| !t.is_empty()).count());
        }
        Ok(())
    }

    /// A world of disc tracks' fixed emitters (P71): every map's own `.aud` ones, each moved by its
    /// map's offset, and those standing on ground the map no longer owns left out. They take the
    /// place of the home map's, which is among `maps`. The random ones and the crowd stay the home
    /// map's: they are not placed, and every map's at once would sound each one five times as often.
    pub fn set_map_emitters(&mut self, disc: Disc, maps: &[MapSounds]) -> Result<(), String> {
        let mut lib = Library::open(disc)?;
        let mut read = Reading { lib: &mut lib };
        let mut fixed = Vec::new();
        let mut each = Vec::new();
        for m in maps {
            let w = read.track_only(&m.res, &m.track);
            let had = fixed.len();
            let [x0, z0, x1, z1] = m.owned;
            fixed.extend(w.fixed.into_iter().map(|(clip, p, looping, near, far)| (clip, [p[0] + m.at[0], p[1], p[2] + m.at[1]], looping, near, far)).filter(
                |(_, p, ..)| p[0] >= x0 && p[0] < x1 && p[2] >= z0 && p[2] < z1,
            ));
            each.push(format!("{} {}", m.track, fixed.len() - had));
        }
        println!("sound: {} fixed emitters on {} maps ({})", fixed.len(), maps.len(), each.join(", "));
        self.world.fixed = fixed;
        Ok(())
    }
}

// --- the front end's sounds (P65) -------------------------------------------------------------------

/// The menus' clicks, in the order `aud\ui\ui.aud`'s `[UIResponseEmitter]` lists them (`Sound1` to
/// `Sound5`), which is the number the original's menus play them by: a row moved up or down, a
/// sideways step (a choice, a slider, a tab), a confirm, a back, and a press refused (a slider at its
/// end, a row with nothing to choose).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Click {
    UpDown = 1,
    LeftRight = 2,
    Accept = 3,
    Cancel = 4,
    Locked = 5,
}

/// The `.res` and member the menus' `.aud` is in (the ride UI archives carry the same file).
pub const UI_RES: &str = "UI\\ui.res";
pub const UI_AUD: &str = "aud\\ui\\ui.aud";

/// The front end's music: two mono halves under `Aud\UI\`, the name the original's menu manager
/// asks for with `l` and `r` after it.
pub const MENU_MUSIC: &str = "UI\\UI_001";

/// **The front end's sounds**: its music loop and its clicks.
#[derive(Clone, Debug, Default)]
pub struct MenuSounds {
    pub music: Option<Arc<Clip>>,
    /// [`Click`]'s sounds, `Sound1` first.
    pub clicks: Vec<Option<Arc<Clip>>>,
}

impl MenuSounds {
    /// Off the sound archive: `ui.aud`'s `[UIResponseEmitter]` (`text`) and the music's two halves.
    pub fn read(text: &str, lib: &mut impl FnMut(&str) -> Option<Arc<Clip>>) -> MenuSounds {
        let sections = ini::parse(text);
        let clicks = match section(&sections, "UIResponseEmitter") {
            Some(s) => (1..=Click::Locked as usize).map(|i| s.get(&format!("Sound{i}")).and_then(|n| lib(n))).collect(),
            None => Vec::new(),
        };
        let music = match (lib(&format!("{MENU_MUSIC}l")), lib(&format!("{MENU_MUSIC}r"))) {
            (Some(l), Some(r)) => Some(Arc::new(stereo(&l, &r))),
            (Some(one), None) | (None, Some(one)) => Some(one),
            (None, None) => None,
        };
        MenuSounds { music, clicks }
    }

    /// Off the disc.
    pub fn load(disc: Disc) -> Result<MenuSounds, String> {
        let mut lib = Library::open(disc)?;
        let text = lib.text(UI_RES, UI_AUD).ok_or_else(|| format!("no {UI_AUD} in {UI_RES}"))?;
        Ok(MenuSounds::read(&text, &mut |n| lib.clip(n)))
    }

    /// The click's sound.
    pub fn clip(&self, click: Click) -> Option<&Arc<Clip>> {
        self.clicks.get(click as usize - 1)?.as_ref()
    }

    /// Start a click under the Menu FX slider, heard the same by everyone.
    pub fn play(&self, mixer: &mut Mixer, click: Click) -> Option<VoiceId> {
        let clip = self.clip(click)?.clone();
        Some(mixer.play(clip, Play { bus: Bus::Menu, ..Play::default() }))
    }
}

/// Two mono clips as one stereo one, at the left's rate, the shorter padded with silence.
pub fn stereo(l: &Clip, r: &Clip) -> Clip {
    let n = l.frames().max(r.frames());
    let at = |c: &Clip, i: usize| c.pcm.get(i * c.channels.max(1) as usize).copied().unwrap_or(0);
    let mut pcm = Vec::with_capacity(n * 2);
    for i in 0..n {
        pcm.push(at(l, i));
        pcm.push(at(r, i));
    }
    Clip { rate: l.rate, channels: 2, pcm }
}

/// The mix at one rate read out at another, by straight lines between its frames (the cpal sound, P192).
#[cfg(any(windows, target_os = "linux", target_os = "android", target_os = "macos", test))]
pub struct Resample {
    /// The mix's frames per device frame.
    step: f64,
    /// How far past `prev` the next device frame is, in mix frames.
    at: f64,
    prev: [f32; 2],
    next: [f32; 2],
    buf: Vec<i16>,
    used: usize,
}

#[cfg(any(windows, target_os = "linux", target_os = "android", target_os = "macos", test))]
impl Resample {
    pub fn new(from: u32, to: u32) -> Resample {
        Resample { step: from as f64 / to as f64, at: 1.0, prev: [0.0; 2], next: [0.0; 2], buf: vec![0; 512 * 2], used: 512 }
    }

    /// The next device frame, rendering the mix with `fill` as it runs out.
    pub fn next(&mut self, fill: &mut dyn FnMut(&mut [i16])) -> [f32; 2] {
        while self.at >= 1.0 {
            if self.used == self.buf.len() / 2 {
                fill(&mut self.buf);
                self.used = 0;
            }
            self.prev = self.next;
            let f = &self.buf[self.used * 2..self.used * 2 + 2];
            self.next = [f[0] as f32 / 32768.0, f[1] as f32 / 32768.0];
            self.used += 1;
            self.at -= 1.0;
        }
        let t = self.at as f32;
        self.at += self.step;
        [0, 1].map(|c| self.prev[c] + (self.next[c] - self.prev[c]) * t)
    }
}

#[cfg(test)]
mod tests {
    use super::{Clip, HeliEngine};
    use std::sync::Arc;

    /// The Kiowa's loop (V114): holding plays the sample at its own rate, climbing `PitchVariance`
    /// hertz above it and descending as far below, truncated to whole hertz between.
    #[test]
    fn the_helicopter_loop_rides_the_filtered_collective() {
        assert_eq!(HeliEngine::rate(22050, 400, 0.5), 22050);
        assert_eq!(HeliEngine::rate(22050, 400, 1.0), 22450);
        assert_eq!(HeliEngine::rate(22050, 400, 0.0), 21650);
        // 400 × 2 × 0.3337 is 266.96, truncated to 266.
        assert_eq!(HeliEngine::rate(22050, 400, 0.3337), 21650 + 266);
        assert_eq!(HeliEngine::rate(22050, 0, 1.0), 22050);
    }

    /// `[Helicopter]` as `otherengine.aud` writes it, and the keys' own defaults where it does not.
    #[test]
    fn the_helicopter_section_reads_with_its_defaults() {
        let clip = Arc::new(Clip { rate: 20000, channels: 1, pcm: vec![0; 4] });
        let mut asked = Vec::new();
        let mut lib = |n: &str| {
            asked.push(n.to_string());
            Some(clip.clone())
        };
        let text = "[Helicopter]\nEngineLoop=Engine\\Helicopter\\Engine\nPitchVariance=400\nMaxSoundDistance=700\n\
                    MinSoundDistance=100\nDopplerFactor=1.3\nAttenuationCurve=Under\nRolloffFactor=2\n";
        let e = HeliEngine::read(text, &mut lib);
        assert_eq!((e.variance, e.near, e.far, e.doppler), (400, 100.0, 700.0, 1.3));
        assert_eq!(e.pitch(1.0), 20400.0 / 20000.0);
        assert_eq!(e.pitch(0.5), 1.0);
        let bare = HeliEngine::read("[Helicopter]\nEngineLoop=x\n", &mut lib);
        assert_eq!((bare.variance, bare.near, bare.far, bare.doppler), (0, 100.0, 300.0, 0.25));
        assert!(HeliEngine::read("[biplane]\n", &mut lib).clip.is_none());
        assert_eq!(asked, ["Engine\\Helicopter\\Engine", "x"]);
    }

    /// 48 kHz read out at 48 kHz is the mix a frame late; at 96 kHz every frame twice, halfway between.
    #[test]
    fn the_resample_reads_the_mix_out() {
        let ramp = || {
            let mut n = 0i16;
            move |out: &mut [i16]| {
                for f in out.chunks_mut(2) {
                    n += 1;
                    f.fill(n);
                }
            }
        };
        let mut same = super::Resample::new(48000, 48000);
        let mut fill = ramp();
        let got: Vec<f32> = (0..4).map(|_| same.next(&mut fill)[0] * 32768.0).collect();
        assert_eq!(got, [0.0, 1.0, 2.0, 3.0]);
        let mut double = super::Resample::new(48000, 96000);
        let mut fill = ramp();
        let got: Vec<f32> = (0..4).map(|_| double.next(&mut fill)[1] * 32768.0).collect();
        assert_eq!(got, [0.0, 0.5, 1.0, 1.5]);
    }
}

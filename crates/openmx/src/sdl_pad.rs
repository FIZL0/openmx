//! The desktop's pads through SDL3's gamepad API (B85), as opentennis reads them since its B788: Windows, macOS and
//! Linux alike, in place of gilrs (`win.rs`, gone) and of the kernel's `/dev/input/js*` read straight.
//!
//! SDL follows Steam's rules by itself (`crates/openmx-sdl`): started from Steam it skips the physical pads Steam
//! lists in `SDL_GAMECONTROLLER_IGNORE_DEVICES` and reads Steam's virtual pad, which carries the player's Steam
//! layout; started any other way it skips Steam's virtual pads and reads the pads themselves, the 2026 Steam
//! Controller's puck too (whose only kernel pad is a Steam virtual one, so the js reader gave it no seat from a
//! terminal). Each physical controller is one pad, so one seat, either way.
//!
//! Each SDL pad is put out as a js device, `sdl/<id>`, the way `web_host.rs` and `phone` put theirs out, so the pad
//! layer above (seats, bindings, the menus' presses and their timing) reads it as it reads a `/dev/input/js*` node:
//! buttons in an Xbox pad's js order, axes the two sticks, the triggers and the d-pad as a hat. SDL's buttons are by
//! position, as the js map makes a PlayStation or Switch pad's ([`super::JsMap`]), so a pad's layout is unchanged.
//! The js reader stays for the stand-in folders the tests and scripts drive (`OPENMX_PAD_ROOT`) and for `--pad`'s
//! named node, on Linux.
//!
//! Where the pads come from is a [`Hub`], one per thread (the shell reads every pad from one): SDL's, or a test's
//! script ([`script`]) that never starts SDL.

use std::cell::RefCell;
use std::collections::{BTreeMap, VecDeque};
use std::path::{Path, PathBuf};

use openmx_sdl::{Axis, Button, Event, Info, State};

use super::{DeviceInfo, EVENT_AXIS, EVENT_BUTTON, EVENT_BYTES, EVENT_INIT};

/// The device paths SDL's pads go by in the pad layer: `sdl/<instance id>`.
const PREFIX: &str = "sdl/";

/// The most events a pad holds unread: a few seconds of a stick's jitter. Past it the oldest go; the state they
/// led to is still each axis' last event.
const QUEUE_MAX: usize = 4096;

/// One pad SDL has (or a script made).
struct HubPad {
    info: Info,
    state: State,
    /// Events not read yet, as js events. Only once a node is open on it: a pad skipped (a virtual one) or not
    /// scanned yet keeps nothing, and the node's first read is its whole state ([`Node::open`]).
    queue: VecDeque<[u8; EVENT_BYTES]>,
    attached: bool,
    /// SDL said it went: its node reads to the end of what is queued, then the end of the file.
    gone: bool,
}

/// Every pad, by SDL's instance id.
#[derive(Default)]
struct Hub {
    /// A test's: SDL is never started, the pads are the script's.
    scripted: bool,
    started: bool,
    pads: BTreeMap<u32, HubPad>,
    /// The scripted clock, in milliseconds.
    now: u32,
}

thread_local! {
    // Leaked, as win.rs' gilrs was: nothing to drop at the thread's end that SDL wants dropped.
    static HUB: &'static RefCell<Hub> = Box::leak(Box::new(RefCell::new(Hub::default())));
}

fn with<T>(f: impl FnOnce(&mut Hub) -> T) -> T {
    HUB.with(|h| f(&mut h.borrow_mut()))
}

impl Hub {
    /// SDL's events since the last pump, into the pads (starting SDL the first time). A script's hub has none.
    fn pump(&mut self) {
        if self.scripted {
            return;
        }
        if !self.started {
            self.started = true;
            match openmx_sdl::start() {
                Ok(line) => println!("pads: {line}"),
                Err(e) => eprintln!("pads: SDL didn't start ({e}): no pads"),
            }
        }
        for e in openmx_sdl::poll() {
            self.apply(e, &|id| Some((openmx_sdl::info(id)?, openmx_sdl::state(id)?)));
        }
    }

    fn now(&self) -> u32 {
        if self.scripted { self.now } else { openmx_sdl::now_ms() }
    }

    /// One SDL event into the pads; `open` says what an added pad is and how it is held now.
    fn apply(&mut self, e: Event, open: &dyn Fn(u32) -> Option<(Info, State)>) {
        match e {
            Event::Added { id } => {
                if let Some((info, state)) = open(id) {
                    self.pads.insert(id, HubPad { info, state, queue: VecDeque::new(), attached: false, gone: false });
                }
            }
            Event::Removed { id } => {
                let attached = self.pads.get(&id).is_some_and(|p| p.attached);
                match attached {
                    true => self.pads.get_mut(&id).expect("there").gone = true,
                    false => drop(self.pads.remove(&id)),
                }
            }
            Event::Button { id, button, down, ms } => {
                let Some(pad) = self.pads.get_mut(&id) else { return };
                let was = pad.state;
                let at = Button::ALL.iter().position(|b| *b == button).expect("every button is listed");
                pad.state.buttons[at] = down;
                pad.changed(&was, ms);
            }
            Event::Axis { id, axis, value, ms } => {
                let Some(pad) = self.pads.get_mut(&id) else { return };
                let was = pad.state;
                let at = Axis::ALL.iter().position(|a| *a == axis).expect("every axis is listed");
                pad.state.axes[at] = value;
                pad.changed(&was, ms);
            }
        }
    }
}

impl HubPad {
    /// Queue the js events between two states, stamped `ms`, if a node reads this pad.
    fn changed(&mut self, was: &State, ms: u32) {
        if !self.attached {
            return;
        }
        for e in js_events(Some(was), &self.state, ms) {
            if self.queue.len() >= QUEUE_MAX {
                self.queue.pop_front();
            }
            self.queue.push_back(e);
        }
    }
}

/// The js button number of each of SDL's buttons: an Xbox pad's (xpad's) order, which the pad layer's
/// slots are ([`super::PAD_BUTTONS`]); the d-pad is the hat axes instead.
fn js_button(b: Button) -> Option<u8> {
    Some(match b {
        Button::South => 0,
        Button::East => 1,
        Button::West => 2,
        Button::North => 3,
        Button::LeftShoulder => 4,
        Button::RightShoulder => 5,
        Button::Back => 6,
        Button::Start => 7,
        Button::Guide => 8,
        Button::LeftStick => 9,
        Button::RightStick => 10,
        Button::DpadUp | Button::DpadDown | Button::DpadLeft | Button::DpadRight => return None,
    })
}

/// A state's eight js axes: the left stick, L2, the right stick, R2, the hat. Sticks ±32767 (down and right
/// positive, as SDL and the kernel both have them), triggers -32767 at rest to 32767 pulled, as js trigger axes are.
fn js_axes(s: &State) -> [i16; 8] {
    let stick = |v: i16| v.max(-32767);
    let trigger = |v: i16| (i32::from(v.max(0)) * 2 - 32767) as i16;
    let held = |b: Button| s.buttons[Button::ALL.iter().position(|x| *x == b).expect("listed")];
    let hat = |low: Button, high: Button| (i16::from(held(high)) - i16::from(held(low))) * 32767;
    let [lx, ly, rx, ry, l2, r2] = s.axes;
    [
        stick(lx),
        stick(ly),
        trigger(l2),
        stick(rx),
        stick(ry),
        trigger(r2),
        hat(Button::DpadLeft, Button::DpadRight),
        hat(Button::DpadUp, Button::DpadDown),
    ]
}

/// The js events from state `was` to `now`, stamped `ms`; with no `was`, every button and axis as the initial state
/// a js device opens with.
fn js_events(was: Option<&State>, now: &State, ms: u32) -> Vec<[u8; EVENT_BYTES]> {
    let init = was.is_none();
    let event = |kind: u8, number: u8, value: i16| {
        let mut e = [0u8; EVENT_BYTES];
        e[..4].copy_from_slice(&ms.to_le_bytes());
        e[4..6].copy_from_slice(&value.to_le_bytes());
        e[6] = kind | if init { EVENT_INIT } else { 0 };
        e[7] = number;
        e
    };
    let mut out = Vec::new();
    for (i, b) in Button::ALL.iter().enumerate() {
        let Some(n) = js_button(*b) else { continue };
        if was.is_none_or(|w| w.buttons[i] != now.buttons[i]) {
            out.push(event(EVENT_BUTTON, n, i16::from(now.buttons[i])));
        }
    }
    let (before, after) = (was.map(js_axes), js_axes(now));
    for (n, v) in after.iter().enumerate() {
        if before.is_none_or(|b| b[n] != *v) {
            out.push(event(EVENT_AXIS, n as u8, *v));
        }
    }
    out
}

/// The SDL instance id a device path names, if it is one of SDL's.
pub fn id_of(path: &Path) -> Option<u32> {
    path.to_str()?.strip_prefix(PREFIX)?.parse().ok()
}

/// Every pad SDL has now, as the pad layer's devices (`sdl/<id>`), SDL's events read first.
pub fn pads() -> Vec<(u32, PathBuf)> {
    with(|h| {
        h.pump();
        h.pads.iter().filter(|(_, p)| !p.gone).map(|(id, _)| (*id, format!("{PREFIX}{id}").into())).collect()
    })
}

/// What pad `id` is, for the pad layer: its name and ids, its serial to know it again by, and on Linux whether
/// it is somebody's program's pad ([`super::DeviceInfo::virtual_device`]).
pub fn info(id: u32) -> DeviceInfo {
    let Some(info) = with(|h| h.pads.get(&id).map(|p| p.info.clone())) else { return DeviceInfo::default() };
    DeviceInfo {
        virtual_device: virtual_node(&info.path),
        name: info.name,
        vendor: info.vendor,
        product: info.product,
        uniq: info.serial,
        ..DeviceInfo::default()
    }
}

/// Whether SDL reads this pad through a node a program made, not hardware (P46: the kit's virtual pad for another
/// slot's emulator, sat idle, took seats): its sysfs entry is under `/devices/virtual/input/`, where uinput puts what
/// it makes. Steam's own virtual pad is not counted: SDL reads it only under Steam Input, where it is the pad to
/// read, and it wears the ids of the pad it stands in for, so it is known by the ids its kernel node has (Valve's).
/// A Bluetooth LE pad under BlueZ's uhid is under `/devices/virtual/misc/`, and is hardware.
#[cfg(target_os = "linux")]
fn virtual_node(path: &str) -> bool {
    let sys = |class: &str, node: &str| Path::new("/sys/class").join(class).join(node);
    let entry = if let Some(node) = path.strip_prefix("/dev/input/") {
        sys("input", node)
    } else if let Some(node) = path.strip_prefix("/dev/") {
        sys("hidraw", node)
    } else {
        return false;
    };
    let made = std::fs::canonicalize(&entry).is_ok_and(|p| p.to_string_lossy().contains("/devices/virtual/input/"));
    let valve = std::fs::read_to_string(entry.join("device/id/vendor")).is_ok_and(|v| v.trim() == "28de");
    made && !valve
}

#[cfg(not(target_os = "linux"))]
fn virtual_node(_: &str) -> bool {
    false
}

/// Turns pad `id`'s strong motor at `magnitude` for `millis` (P183); whether it took. A script's pads have none.
pub fn rumble(id: u32, magnitude: u16, millis: u16) -> bool {
    let scripted = with(|h| h.scripted);
    !scripted && openmx_sdl::rumble(id, magnitude, 0, u32::from(millis))
}

/// A pad device as it is read: one of SDL's, or (Linux) a js node itself.
pub enum Node {
    Sdl(u32),
    #[cfg(target_os = "linux")]
    File(std::fs::File),
}

impl Node {
    /// Opens a device path: `sdl/<id>` is SDL's pad, its whole state queued as a js device's opening events; on
    /// Linux any other path is a js node, opened without blocking.
    pub fn open(path: &Path) -> std::io::Result<Node> {
        if let Some(id) = id_of(path) {
            return with(|h| {
                let now = h.now();
                let pad = h.pads.get_mut(&id).filter(|p| !p.gone).ok_or_else(|| std::io::Error::other("no such pad"))?;
                pad.attached = true;
                pad.queue = js_events(None, &pad.state, now).into();
                Ok(Node::Sdl(id))
            });
        }
        #[cfg(target_os = "linux")]
        {
            use std::os::unix::fs::OpenOptionsExt;
            let file = std::fs::OpenOptions::new().read(true).custom_flags(super::O_NONBLOCK).open(path)?;
            Ok(Node::File(file))
        }
        #[cfg(not(target_os = "linux"))]
        Err(std::io::Error::other("not a pad"))
    }
}

impl std::io::Read for Node {
    /// One js event; nothing waiting is `WouldBlock`, a pad gone (once its queue is read) the end of the file.
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let id = match self {
            Node::Sdl(id) => *id,
            #[cfg(target_os = "linux")]
            Node::File(f) => return f.read(buf),
        };
        with(|h| {
            if h.pads.get(&id).is_some_and(|p| p.queue.is_empty() && !p.gone) {
                h.pump();
            }
            let Some(pad) = h.pads.get_mut(&id) else { return Ok(0) };
            match pad.queue.pop_front() {
                Some(e) => {
                    let n = e.len().min(buf.len());
                    buf[..n].copy_from_slice(&e[..n]);
                    Ok(n)
                }
                None if pad.gone => {
                    h.pads.remove(&id);
                    Ok(0)
                }
                None => Err(std::io::ErrorKind::WouldBlock.into()),
            }
        })
    }
}

impl Drop for Node {
    /// A node let go of its pad: it queues nothing more until a node opens it again.
    #[cfg_attr(not(target_os = "linux"), allow(irrefutable_let_patterns))]
    fn drop(&mut self) {
        if let Node::Sdl(id) = self {
            with(|h| {
                if let Some(p) = h.pads.get_mut(id) {
                    p.attached = false;
                    p.queue.clear();
                }
            });
        }
    }
}

/// A test's pads in place of SDL's, on this thread: every call runs `events` through the hub as SDL's would, an
/// added pad being what `open` says. `ms` sets the scripted clock first.
#[cfg(test)]
pub fn script(ms: u32, events: Vec<Event>, open: &dyn Fn(u32) -> Option<(Info, State)>) {
    with(|h| {
        h.scripted = true;
        h.now = ms;
        for e in events {
            h.apply(e, open);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;

    fn read_all(node: &mut Node) -> Vec<(u8, u8, i16, bool)> {
        let mut out = Vec::new();
        let mut e = [0u8; EVENT_BYTES];
        while let Ok(EVENT_BYTES) = node.read(&mut e) {
            out.push((e[6] & !EVENT_INIT, e[7], i16::from_le_bytes([e[4], e[5]]), e[6] & EVENT_INIT != 0));
        }
        out
    }

    fn pad(name: &str) -> Option<(Info, State)> {
        Some((Info { name: name.into(), vendor: 0x045e, product: 0x028e, ..Info::default() }, State::default()))
    }

    /// B85: an SDL pad opens as a js device would, its whole state first (triggers at rest, the hat centred), then
    /// its presses in an Xbox pad's js numbers, the triggers as js trigger axes and the d-pad as the hat; gone, its
    /// node reads what was queued and then the end of the file.
    #[test]
    fn an_sdl_pad_reads_as_a_js_device() {
        script(5, vec![Event::Added { id: 7 }], &|_| pad("Xbox 360 Controller"));
        let mut node = Node::open(Path::new("sdl/7")).unwrap();
        let opening = read_all(&mut node);
        assert_eq!(opening.len(), 11 + 8, "every button and axis");
        assert!(opening.iter().all(|e| e.3));
        assert!(opening.contains(&(EVENT_AXIS, 2, -32767, true)) && opening.contains(&(EVENT_AXIS, 5, -32767, true)), "triggers at rest");
        assert!(opening.contains(&(EVENT_AXIS, 6, 0, true)) && opening.contains(&(EVENT_AXIS, 7, 0, true)), "hat centred");
        let b = |button, down| Event::Button { id: 7, button, down, ms: 9 };
        let a = |axis, value| Event::Axis { id: 7, axis, value, ms: 9 };
        script(9, vec![b(Button::West, true), b(Button::Start, true), a(Axis::RightTrigger, 32767), a(Axis::LeftY, -32768), b(Button::DpadLeft, true), b(Button::DpadUp, true)], &|_| None);
        assert_eq!(
            read_all(&mut node),
            [
                (EVENT_BUTTON, 2, 1, false),
                (EVENT_BUTTON, 7, 1, false),
                (EVENT_AXIS, 5, 32767, false),
                (EVENT_AXIS, 1, -32767, false),
                (EVENT_AXIS, 6, -32767, false),
                (EVENT_AXIS, 7, -32767, false),
            ]
        );
        let mut e = [0u8; EVENT_BYTES];
        assert_eq!(node.read(&mut e).unwrap_err().kind(), std::io::ErrorKind::WouldBlock);
        script(10, vec![b(Button::West, false), Event::Removed { id: 7 }], &|_| None);
        assert_eq!(read_all(&mut node), [(EVENT_BUTTON, 2, 0, false)]);
        assert_eq!(node.read(&mut e).unwrap(), 0, "gone");
        assert!(Node::open(Path::new("sdl/7")).is_err());
    }

    /// A pad nobody reads queues nothing: a skipped pad's presses do not pile up.
    #[test]
    fn a_pad_not_read_keeps_nothing() {
        script(1, vec![Event::Added { id: 3 }], &|_| pad("Microsoft X-Box 360 pad"));
        let press = Event::Button { id: 3, button: Button::South, down: true, ms: 2 };
        script(2, vec![press; 10], &|_| None);
        assert!(with(|h| h.pads[&3].queue.is_empty()));
        // opened later, it reads South held in its opening state
        let mut node = Node::open(Path::new("sdl/3")).unwrap();
        assert!(read_all(&mut node).contains(&(EVENT_BUTTON, 0, 1, true)));
    }

    #[test]
    fn sdl_paths_name_their_ids() {
        assert_eq!(id_of(Path::new("sdl/12")), Some(12));
        assert_eq!(id_of(Path::new("/dev/input/js0")), None);
    }
}

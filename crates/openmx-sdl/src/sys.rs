//! The SDL calls themselves. SDL is started once ([`start`]) and then asked from the thread that started it: the
//! shell's pad layer, which reads every pad from one thread (macOS wants SDL's joysticks pumped where they started).

use std::collections::HashMap;
use std::ffi::CStr;
use std::sync::{Mutex, OnceLock};

use sdl3_sys::everything as sdl;

use crate::{Axis, Button, Event, Info, State};

/// An open pad's handle. SDL's, used only while [`OPEN`] is held.
struct Handle(*mut sdl::SDL_Gamepad);
// SAFETY: the pointer is only handed back to SDL, from under the lock, never dereferenced here
unsafe impl Send for Handle {}

/// The pads opened, by instance id.
static OPEN: Mutex<Option<HashMap<u32, Handle>>> = Mutex::new(None);

/// Starts SDL's gamepad half, once: the line to log (its version, and what Steam passed it), or why it would not
/// start. Later calls answer as the first did.
pub fn start() -> Result<String, String> {
    static STARTED: OnceLock<Result<String, String>> = OnceLock::new();
    STARTED
        .get_or_init(|| {
            let set = |k: *const std::ffi::c_char, v: &CStr| {
                // SAFETY: both are NUL-terminated strings, which SDL copies
                unsafe { sdl::SDL_SetHint(k, v.as_ptr()) };
            };
            // The window is not SDL's: pads are read whatever has focus, and Ctrl+C stays the shell's.
            set(sdl::SDL_HINT_JOYSTICK_ALLOW_BACKGROUND_EVENTS, c"1");
            set(sdl::SDL_HINT_NO_SIGNAL_HANDLERS, c"1");
            set(sdl::SDL_HINT_APP_NAME, c"openMX");
            // SAFETY: called once (the OnceLock), before any other SDL call
            if !unsafe { sdl::SDL_Init(sdl::SDL_INIT_GAMEPAD) } {
                return Err(error());
            }
            *OPEN.lock().unwrap_or_else(|e| e.into_inner()) = Some(HashMap::new());
            let v = sdl::SDL_GetVersion();
            let env = |k: &str| std::env::var(k).unwrap_or_else(|_| "-".into());
            Ok(format!(
                "SDL {}.{}.{} gamepads (SDL_GAMECONTROLLER_IGNORE_DEVICES={} SDL_GAMECONTROLLER_ALLOW_STEAM_VIRTUAL_GAMEPAD={})",
                v / 1_000_000,
                v / 1000 % 1000,
                v % 1000,
                env("SDL_GAMECONTROLLER_IGNORE_DEVICES"),
                env("SDL_GAMECONTROLLER_ALLOW_STEAM_VIRTUAL_GAMEPAD"),
            ))
        })
        .clone()
}

/// Whether [`start`] got SDL going.
fn up() -> bool {
    OPEN.lock().unwrap_or_else(|e| e.into_inner()).is_some()
}

/// SDL's last error.
fn error() -> String {
    // SAFETY: SDL_GetError returns a NUL-terminated string (empty when there is none)
    unsafe { CStr::from_ptr(sdl::SDL_GetError()) }.to_string_lossy().into_owned()
}

/// A string SDL owns, copied; null is empty.
fn text(p: *const std::ffi::c_char) -> String {
    if p.is_null() {
        return String::new();
    }
    // SAFETY: a non-null string SDL handed back is NUL-terminated and lives at least until the next call about it
    unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned()
}

fn button(b: u8) -> Option<Button> {
    use Button::*;
    Some(match sdl::SDL_GamepadButton(b as i32) {
        sdl::SDL_GAMEPAD_BUTTON_SOUTH => South,
        sdl::SDL_GAMEPAD_BUTTON_EAST => East,
        sdl::SDL_GAMEPAD_BUTTON_WEST => West,
        sdl::SDL_GAMEPAD_BUTTON_NORTH => North,
        sdl::SDL_GAMEPAD_BUTTON_BACK => Back,
        sdl::SDL_GAMEPAD_BUTTON_GUIDE => Guide,
        sdl::SDL_GAMEPAD_BUTTON_START => Start,
        sdl::SDL_GAMEPAD_BUTTON_LEFT_STICK => LeftStick,
        sdl::SDL_GAMEPAD_BUTTON_RIGHT_STICK => RightStick,
        sdl::SDL_GAMEPAD_BUTTON_LEFT_SHOULDER => LeftShoulder,
        sdl::SDL_GAMEPAD_BUTTON_RIGHT_SHOULDER => RightShoulder,
        sdl::SDL_GAMEPAD_BUTTON_DPAD_UP => DpadUp,
        sdl::SDL_GAMEPAD_BUTTON_DPAD_DOWN => DpadDown,
        sdl::SDL_GAMEPAD_BUTTON_DPAD_LEFT => DpadLeft,
        sdl::SDL_GAMEPAD_BUTTON_DPAD_RIGHT => DpadRight,
        // the extras (share, back paddles, the touchpad's click) are no button the shell reads
        _ => return None,
    })
}

fn sdl_button(b: Button) -> sdl::SDL_GamepadButton {
    use Button::*;
    match b {
        South => sdl::SDL_GAMEPAD_BUTTON_SOUTH,
        East => sdl::SDL_GAMEPAD_BUTTON_EAST,
        West => sdl::SDL_GAMEPAD_BUTTON_WEST,
        North => sdl::SDL_GAMEPAD_BUTTON_NORTH,
        Back => sdl::SDL_GAMEPAD_BUTTON_BACK,
        Guide => sdl::SDL_GAMEPAD_BUTTON_GUIDE,
        Start => sdl::SDL_GAMEPAD_BUTTON_START,
        LeftStick => sdl::SDL_GAMEPAD_BUTTON_LEFT_STICK,
        RightStick => sdl::SDL_GAMEPAD_BUTTON_RIGHT_STICK,
        LeftShoulder => sdl::SDL_GAMEPAD_BUTTON_LEFT_SHOULDER,
        RightShoulder => sdl::SDL_GAMEPAD_BUTTON_RIGHT_SHOULDER,
        DpadUp => sdl::SDL_GAMEPAD_BUTTON_DPAD_UP,
        DpadDown => sdl::SDL_GAMEPAD_BUTTON_DPAD_DOWN,
        DpadLeft => sdl::SDL_GAMEPAD_BUTTON_DPAD_LEFT,
        DpadRight => sdl::SDL_GAMEPAD_BUTTON_DPAD_RIGHT,
    }
}

fn axis(a: u8) -> Option<Axis> {
    Some(match sdl::SDL_GamepadAxis(a as i32) {
        sdl::SDL_GAMEPAD_AXIS_LEFTX => Axis::LeftX,
        sdl::SDL_GAMEPAD_AXIS_LEFTY => Axis::LeftY,
        sdl::SDL_GAMEPAD_AXIS_RIGHTX => Axis::RightX,
        sdl::SDL_GAMEPAD_AXIS_RIGHTY => Axis::RightY,
        sdl::SDL_GAMEPAD_AXIS_LEFT_TRIGGER => Axis::LeftTrigger,
        sdl::SDL_GAMEPAD_AXIS_RIGHT_TRIGGER => Axis::RightTrigger,
        _ => return None,
    })
}

fn sdl_axis(a: Axis) -> sdl::SDL_GamepadAxis {
    match a {
        Axis::LeftX => sdl::SDL_GAMEPAD_AXIS_LEFTX,
        Axis::LeftY => sdl::SDL_GAMEPAD_AXIS_LEFTY,
        Axis::RightX => sdl::SDL_GAMEPAD_AXIS_RIGHTX,
        Axis::RightY => sdl::SDL_GAMEPAD_AXIS_RIGHTY,
        Axis::LeftTrigger => sdl::SDL_GAMEPAD_AXIS_LEFT_TRIGGER,
        Axis::RightTrigger => sdl::SDL_GAMEPAD_AXIS_RIGHT_TRIGGER,
    }
}

/// An event's nanosecond stamp on SDL's clock, in milliseconds (wrapping, as the kernel's js stamps do).
fn ms(ns: u64) -> u32 {
    (ns / 1_000_000) as u32
}

/// Every pad event since the last call (pumping SDL first: hot-plug, HID reads). An added pad is opened here, a
/// removed one closed. Nothing before [`start`] (or when it failed).
pub fn poll() -> Vec<Event> {
    let mut out = Vec::new();
    if !up() {
        return out;
    }
    // SAFETY: SDL_Event is plain data; SDL_PollEvent fills it, and its `type` says which union member is valid
    unsafe {
        let mut e: sdl::SDL_Event = std::mem::zeroed();
        while sdl::SDL_PollEvent(&mut e) {
            match sdl::SDL_EventType(e.r#type) {
                sdl::SDL_EVENT_GAMEPAD_ADDED => {
                    let id = e.gdevice.which.0;
                    let handle = sdl::SDL_OpenGamepad(e.gdevice.which);
                    if handle.is_null() {
                        eprintln!("pads: SDL couldn't open pad {id}: {}", error());
                        continue;
                    }
                    let mut open = OPEN.lock().unwrap_or_else(|e| e.into_inner());
                    if let Some(old) = open.get_or_insert_with(HashMap::new).insert(id, Handle(handle)) {
                        sdl::SDL_CloseGamepad(old.0);
                    }
                    out.push(Event::Added { id });
                }
                sdl::SDL_EVENT_GAMEPAD_REMOVED => {
                    let id = e.gdevice.which.0;
                    let gone = OPEN.lock().unwrap_or_else(|e| e.into_inner()).as_mut().and_then(|o| o.remove(&id));
                    if let Some(h) = gone {
                        sdl::SDL_CloseGamepad(h.0);
                    }
                    out.push(Event::Removed { id });
                }
                sdl::SDL_EVENT_GAMEPAD_BUTTON_DOWN | sdl::SDL_EVENT_GAMEPAD_BUTTON_UP => {
                    let b = e.gbutton;
                    if let Some(button) = button(b.button) {
                        out.push(Event::Button { id: b.which.0, button, down: b.down, ms: ms(b.timestamp) });
                    }
                }
                sdl::SDL_EVENT_GAMEPAD_AXIS_MOTION => {
                    let a = e.gaxis;
                    if let Some(axis) = axis(a.axis) {
                        out.push(Event::Axis { id: a.which.0, axis, value: a.value, ms: ms(a.timestamp) });
                    }
                }
                _ => {}
            }
        }
    }
    out
}

/// What SDL says pad `id` is; `None` for a pad not open.
pub fn info(id: u32) -> Option<Info> {
    let open = OPEN.lock().unwrap_or_else(|e| e.into_inner());
    let handle = open.as_ref()?.get(&id)?;
    let jid = sdl::SDL_JoystickID(id);
    // SAFETY: an open pad's handle and id; the strings are SDL's and copied at once
    unsafe {
        Some(Info {
            name: text(sdl::SDL_GetGamepadNameForID(jid)),
            vendor: sdl::SDL_GetGamepadVendorForID(jid),
            product: sdl::SDL_GetGamepadProductForID(jid),
            path: text(sdl::SDL_GetGamepadPathForID(jid)),
            serial: text(sdl::SDL_GetGamepadSerial(handle.0)),
        })
    }
}

/// Pad `id`'s whole state now (SDL's, as of the last [`poll`]); `None` for a pad not open.
pub fn state(id: u32) -> Option<State> {
    let open = OPEN.lock().unwrap_or_else(|e| e.into_inner());
    let h = open.as_ref()?.get(&id)?.0;
    // SAFETY: an open pad's handle
    unsafe {
        Some(State {
            buttons: Button::ALL.map(|b| sdl::SDL_GetGamepadButton(h, sdl_button(b))),
            axes: Axis::ALL.map(|a| sdl::SDL_GetGamepadAxis(h, sdl_axis(a))),
        })
    }
}

/// SDL's clock now, in milliseconds since [`start`]: the clock [`Event`]'s `ms` is on.
pub fn now_ms() -> u32 {
    if !up() {
        return 0;
    }
    // SAFETY: no arguments; SDL is up
    unsafe { sdl::SDL_GetTicks() as u32 }
}

/// Turns pad `id`'s motors (0..65535 each) for `millis`; whether SDL took it (a pad with no motors does not).
pub fn rumble(id: u32, strong: u16, weak: u16, millis: u32) -> bool {
    let open = OPEN.lock().unwrap_or_else(|e| e.into_inner());
    let Some(h) = open.as_ref().and_then(|o| o.get(&id)) else { return false };
    // SAFETY: an open pad's handle
    unsafe { sdl::SDL_RumbleGamepad(h.0, strong, weak, millis) }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The live check on whatever machine runs it: SDL starts, and every pad it lists says what it is.
    /// `cargo test -p openmx-sdl -- --ignored --nocapture`.
    #[test]
    #[ignore = "starts SDL on this machine's pads"]
    fn sdl_starts_and_lists_this_machines_pads() {
        println!("{}", start().expect("SDL starts"));
        for _ in 0..20 {
            for e in poll() {
                match e {
                    Event::Added { id } => println!("added {id}: {:?}", info(id)),
                    other => println!("{other:?}"),
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
    }
}

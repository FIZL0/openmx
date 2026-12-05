//! The desktop's pads through SDL3's gamepad API (B85), as opentennis's `hst-base/src/sdl_pad.rs` (its B788) reads
//! them: every SDL call is here, behind safe functions, so `crates/openmx` goes on forbidding unsafe code.
//!
//! SDL knows far more pads than the kernel's js interface or gilrs did (its mapping database), reads Valve, Xbox,
//! PlayStation and Switch controllers directly over HID (the 2026 Steam Controller too, with Steam closed), and keeps
//! Steam's rules by itself: started from Steam, it skips the physical pads Steam lists in
//! `SDL_GAMECONTROLLER_IGNORE_DEVICES` and reads Steam's virtual pads (named after the pads they stand in for);
//! otherwise it skips Steam's virtual pads, which only mirror pads it already reads. So each physical controller
//! is one pad either way.
//!
//! The buttons are by position (South is ✕ or A, whatever the pad prints on it), the sticks' Y axes point down as
//! SDL has them, and the triggers rest at 0. The shell (`crates/openmx/src/sdl_pad.rs`) turns these into its
//! own pad events. Only the plain names below are built off the desktop.

/// A gamepad button, by position: what SDL's standard gamepad calls it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Button {
    South,
    East,
    West,
    North,
    Back,
    Guide,
    Start,
    LeftStick,
    RightStick,
    LeftShoulder,
    RightShoulder,
    DpadUp,
    DpadDown,
    DpadLeft,
    DpadRight,
}

impl Button {
    /// Every button the shell reads, in this order.
    pub const ALL: [Button; 15] = [
        Button::South,
        Button::East,
        Button::West,
        Button::North,
        Button::Back,
        Button::Guide,
        Button::Start,
        Button::LeftStick,
        Button::RightStick,
        Button::LeftShoulder,
        Button::RightShoulder,
        Button::DpadUp,
        Button::DpadDown,
        Button::DpadLeft,
        Button::DpadRight,
    ];
}

/// A gamepad axis: the sticks (-32768..32767, down and right positive) and the triggers (0..32767).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Axis {
    LeftX,
    LeftY,
    RightX,
    RightY,
    LeftTrigger,
    RightTrigger,
}

impl Axis {
    pub const ALL: [Axis; 6] = [Axis::LeftX, Axis::LeftY, Axis::RightX, Axis::RightY, Axis::LeftTrigger, Axis::RightTrigger];
}

/// What happened to the pads since the last [`poll`], each pad by SDL's instance id. `ms` is SDL's clock (since
/// [`start`]), the time the event was made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    Added { id: u32 },
    Removed { id: u32 },
    Button { id: u32, button: Button, down: bool, ms: u32 },
    Axis { id: u32, axis: Axis, value: i16, ms: u32 },
}

/// What SDL says a pad is.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Info {
    pub name: String,
    /// The USB (or Bluetooth) ids; for Steam's virtual pad, those of the pad it stands in for.
    pub vendor: u16,
    pub product: u16,
    /// Where SDL reads it: a `/dev/input/event*` or `/dev/hidraw*` node on Linux, a HID path elsewhere.
    pub path: String,
    /// The pad's own serial, where it has one (a Bluetooth pad's address, most often).
    pub serial: String,
}

/// A pad's whole state now: [`Button::ALL`]'s and [`Axis::ALL`]'s.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct State {
    pub buttons: [bool; 15],
    pub axes: [i16; 6],
}

#[cfg(not(any(target_os = "ios", target_os = "android", target_arch = "wasm32")))]
mod sys;
#[cfg(not(any(target_os = "ios", target_os = "android", target_arch = "wasm32")))]
pub use sys::*;

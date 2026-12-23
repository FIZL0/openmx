//! winit's keys by the numbers the shell knows them by (B170).
//!
//! The shell numbers its keys as X on Linux does ([`crate::window::key`]: the evdev code and 8), and so
//! do the bindings in `controls.txt`. winit's own scancodes are each platform's: on Windows the arrows
//! and the rest of the extended keys are 0xE0xx, on a Mac nearly every key has another number. So the
//! window's keys go by winit's names, which are the same everywhere.

use winit::keyboard::{KeyCode, PhysicalKey};

/// The X keycode of a key of winit's; `None` for one the shell has no number for.
pub fn x_keycode(key: PhysicalKey) -> Option<u8> {
    let PhysicalKey::Code(code) = key else { return None };
    Some(match code {
        KeyCode::Escape => 9,
        KeyCode::Digit1 => 10,
        KeyCode::Digit2 => 11,
        KeyCode::Digit3 => 12,
        KeyCode::Digit4 => 13,
        KeyCode::Digit5 => 14,
        KeyCode::Digit6 => 15,
        KeyCode::Digit7 => 16,
        KeyCode::Digit8 => 17,
        KeyCode::Digit9 => 18,
        KeyCode::Digit0 => 19,
        KeyCode::Minus => 20,
        KeyCode::Equal => 21,
        KeyCode::Backspace => 22,
        KeyCode::Tab => 23,
        KeyCode::KeyQ => 24,
        KeyCode::KeyW => 25,
        KeyCode::KeyE => 26,
        KeyCode::KeyR => 27,
        KeyCode::KeyT => 28,
        KeyCode::KeyY => 29,
        KeyCode::KeyU => 30,
        KeyCode::KeyI => 31,
        KeyCode::KeyO => 32,
        KeyCode::KeyP => 33,
        KeyCode::BracketLeft => 34,
        KeyCode::BracketRight => 35,
        KeyCode::Enter => 36,
        KeyCode::ControlLeft => 37,
        KeyCode::KeyA => 38,
        KeyCode::KeyS => 39,
        KeyCode::KeyD => 40,
        KeyCode::KeyF => 41,
        KeyCode::KeyG => 42,
        KeyCode::KeyH => 43,
        KeyCode::KeyJ => 44,
        KeyCode::KeyK => 45,
        KeyCode::KeyL => 46,
        KeyCode::Semicolon => 47,
        KeyCode::Quote => 48,
        KeyCode::Backquote => 49,
        KeyCode::ShiftLeft => 50,
        KeyCode::Backslash => 51,
        KeyCode::KeyZ => 52,
        KeyCode::KeyX => 53,
        KeyCode::KeyC => 54,
        KeyCode::KeyV => 55,
        KeyCode::KeyB => 56,
        KeyCode::KeyN => 57,
        KeyCode::KeyM => 58,
        KeyCode::Comma => 59,
        KeyCode::Period => 60,
        KeyCode::Slash => 61,
        KeyCode::ShiftRight => 62,
        KeyCode::NumpadMultiply => 63,
        KeyCode::AltLeft => 64,
        KeyCode::Space => 65,
        KeyCode::CapsLock => 66,
        KeyCode::F1 => 67,
        KeyCode::F2 => 68,
        KeyCode::F3 => 69,
        KeyCode::F4 => 70,
        KeyCode::F5 => 71,
        KeyCode::F6 => 72,
        KeyCode::F7 => 73,
        KeyCode::F8 => 74,
        KeyCode::F9 => 75,
        KeyCode::F10 => 76,
        KeyCode::NumLock => 77,
        KeyCode::ScrollLock => 78,
        KeyCode::Numpad7 => 79,
        KeyCode::Numpad8 => 80,
        KeyCode::Numpad9 => 81,
        KeyCode::NumpadSubtract => 82,
        KeyCode::Numpad4 => 83,
        KeyCode::Numpad5 => 84,
        KeyCode::Numpad6 => 85,
        KeyCode::NumpadAdd => 86,
        KeyCode::Numpad1 => 87,
        KeyCode::Numpad2 => 88,
        KeyCode::Numpad3 => 89,
        KeyCode::Numpad0 => 90,
        KeyCode::NumpadDecimal => 91,
        KeyCode::IntlBackslash => 94,
        KeyCode::F11 => 95,
        KeyCode::F12 => 96,
        KeyCode::NumpadEnter => 104,
        KeyCode::ControlRight => 105,
        KeyCode::NumpadDivide => 106,
        KeyCode::PrintScreen => 107,
        KeyCode::AltRight => 108,
        KeyCode::Home => 110,
        KeyCode::ArrowUp => 111,
        KeyCode::PageUp => 112,
        KeyCode::ArrowLeft => 113,
        KeyCode::ArrowRight => 114,
        KeyCode::End => 115,
        KeyCode::ArrowDown => 116,
        KeyCode::PageDown => 117,
        KeyCode::Insert => 118,
        KeyCode::Delete => 119,
        KeyCode::Pause => 127,
        KeyCode::SuperLeft => 133,
        KeyCode::SuperRight => 134,
        KeyCode::ContextMenu => 135,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::window::key;

    /// B170: the keys Windows gives extended scancodes, and right Shift, by the shell's own names.
    #[test]
    fn arrows_and_right_shift_are_the_shells_keys_from_winits_names() {
        for (code, want) in [
            (KeyCode::ArrowUp, key::UP),
            (KeyCode::ArrowDown, key::DOWN),
            (KeyCode::ArrowLeft, key::LEFT),
            (KeyCode::ArrowRight, key::RIGHT),
            (KeyCode::ShiftRight, key::SHIFT_RIGHT),
            (KeyCode::ShiftLeft, key::SHIFT_LEFT),
            (KeyCode::Escape, key::ESCAPE),
            (KeyCode::Enter, key::RETURN),
            (KeyCode::Space, key::SPACE),
            (KeyCode::Tab, key::TAB),
            (KeyCode::KeyK, key::K),
            (KeyCode::Semicolon, key::SEMICOLON),
            (KeyCode::Digit0, key::N0),
            (KeyCode::F3, key::F3),
        ] {
            assert_eq!(x_keycode(PhysicalKey::Code(code)), Some(want), "{code:?}");
        }
    }

    /// The Linux window's numbers have not moved: every number an evdev key had is the one it has.
    #[cfg(target_os = "linux")]
    #[test]
    fn every_number_is_the_linux_scancode_and_eight() {
        use winit::platform::scancode::PhysicalKeyExtScancode;
        // up to Delete, the last key a binding names; the gaps are Japanese and Korean keys
        for scancode in 1..=111u32 {
            let key = PhysicalKey::from_scancode(scancode);
            match x_keycode(key) {
                Some(code) => assert_eq!(code as u32, scancode + 8, "{key:?}"),
                None => assert!(matches!(scancode, 84 | 85 | 89..=95 | 101), "{key:?} ({scancode}) has no number"),
            }
        }
    }
}

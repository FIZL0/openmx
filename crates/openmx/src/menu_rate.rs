//! F84: a phone's menus at a low frame rate, to save battery. The title, the menus, the store and a
//! still pause draw at [`RESTING_FPS`] while nothing is happening, and at the asked rate (the
//! screen's top, 120 Hz on the iPhone 15 Pro) the frame a touch, a press or an animation (the
//! Garage's turning stand, a download's bar) is seen, until [`REST`] has passed without one. A ride
//! keeps the asked rate whatever, and the desktop is never touched.
//!
//! The low rate is a frame limit: on the iPhone the screen is then asked to run at it
//! (P248, `ios_gpu.rs`'s `GpuWindow::screen_rate`); on Android, whose window cannot be asked, the
//! loop's own floor holds the pictures to it.

use std::time::Duration;

use crate::clock::Instant;
use crate::menu::FrameLimit;

/// The pictures a second of a menu at rest: it divides 120 and 60, so the iPhone's screen runs at it.
pub const RESTING_FPS: u16 = 30;

/// How long after the last touch, press or animation a menu goes back to [`RESTING_FPS`].
pub const REST: Duration = Duration::from_millis(1500);

/// What the frame shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scene {
    /// A menu, or a ride stood still under its pause: `busy` when the frame saw input or something
    /// moving.
    Menu { busy: bool },
    /// A ride: always the asked rate.
    Ride,
}

/// Chooses each frame's limit (F84).
#[derive(Debug)]
pub struct MenuRate {
    /// Whether this is a phone's app: elsewhere the asked limit is kept as it is.
    phone: bool,
    /// When the menu was last busy; None before the first frame.
    busy_at: Option<Instant>,
    /// Whether the last frame was at rest, to say the change once.
    resting: bool,
}

impl MenuRate {
    pub fn new(phone: bool) -> MenuRate {
        MenuRate { phone, busy_at: None, resting: false }
    }

    /// The shell's own: on the iPhone and Android apps.
    pub fn here() -> MenuRate {
        MenuRate::new(cfg!(any(target_os = "ios", target_os = "android")))
    }

    /// The frame limit for a frame at `now` showing `scene`, from the `asked` one (the Frame Limit
    /// setting or `--fps-limit`). A menu's first frame, and its first after a ride, count as busy.
    pub fn limit(&mut self, now: Instant, scene: Scene, asked: FrameLimit) -> FrameLimit {
        let rest = match scene {
            _ if !self.phone => false,
            Scene::Ride => {
                // the menu after it starts busy, as the first one does
                self.busy_at = None;
                false
            }
            Scene::Menu { busy } => {
                if busy || self.busy_at.is_none() {
                    self.busy_at = Some(now);
                }
                self.busy_at.is_some_and(|at| now.saturating_duration_since(at) >= REST)
            }
        };
        if rest != self.resting {
            self.resting = rest;
            match rest {
                true => println!("menu rate: at rest, {RESTING_FPS} fps"),
                false => println!("menu rate: up to the asked rate ({})", asked.word()),
            }
        }
        match rest {
            true => resting(asked),
            false => asked,
        }
    }
}

/// The limit of a menu at rest: [`RESTING_FPS`], or the asked limit where it is already lower.
pub fn resting(asked: FrameLimit) -> FrameLimit {
    match asked {
        FrameLimit::Fps(n) if n <= RESTING_FPS => asked,
        _ => FrameLimit::Fps(RESTING_FPS),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ASKED: FrameLimit = FrameLimit::Off;
    const LOW: FrameLimit = FrameLimit::Fps(RESTING_FPS);

    fn idle() -> Scene {
        Scene::Menu { busy: false }
    }

    #[test]
    fn a_phone_menu_at_rest_drops_to_the_low_rate() {
        let t0 = Instant::now();
        let mut rate = MenuRate::new(true);
        // The first frame is up, and stays up through the rest.
        assert_eq!(rate.limit(t0, idle(), ASKED), ASKED);
        assert_eq!(rate.limit(t0 + REST / 2, idle(), ASKED), ASKED);
        assert_eq!(rate.limit(t0 + REST, idle(), ASKED), LOW);
        assert_eq!(rate.limit(t0 + REST * 10, idle(), ASKED), LOW);
    }

    #[test]
    fn input_or_an_animation_steps_up_at_once_and_drops_after_a_rest() {
        let t0 = Instant::now();
        let mut rate = MenuRate::new(true);
        rate.limit(t0, idle(), ASKED);
        let t1 = t0 + REST * 2;
        assert_eq!(rate.limit(t1, idle(), ASKED), LOW);
        // A tap: the same frame's limit is up, so the next picture is not held.
        assert_eq!(rate.limit(t1, Scene::Menu { busy: true }, ASKED), ASKED);
        assert_eq!(rate.limit(t1 + REST / 2, idle(), ASKED), ASKED);
        assert_eq!(rate.limit(t1 + REST, idle(), ASKED), LOW);
        // A turning stand is busy every frame: up all the while.
        for i in 0..100 {
            let t = t1 + REST * 2 + Duration::from_millis(33 * i);
            assert_eq!(rate.limit(t, Scene::Menu { busy: true }, ASKED), ASKED);
        }
    }

    #[test]
    fn a_ride_is_always_the_asked_rate() {
        let t0 = Instant::now();
        let mut rate = MenuRate::new(true);
        for asked in [FrameLimit::Off, FrameLimit::Refresh, FrameLimit::Fps(60), FrameLimit::Fps(120)] {
            for i in 0..5 {
                assert_eq!(rate.limit(t0 + REST * i, Scene::Ride, asked), asked);
            }
        }
        // Back in the menus after a ride, the rest starts again.
        let t1 = t0 + REST * 10;
        assert_eq!(rate.limit(t1, idle(), ASKED), ASKED);
        assert_eq!(rate.limit(t1 + REST, idle(), ASKED), LOW);
    }

    #[test]
    fn the_desktop_is_untouched() {
        let t0 = Instant::now();
        let mut rate = MenuRate::new(false);
        for asked in [FrameLimit::Off, FrameLimit::Refresh, FrameLimit::Fps(144)] {
            for i in 0..5 {
                assert_eq!(rate.limit(t0 + REST * i, idle(), asked), asked);
                assert_eq!(rate.limit(t0 + REST * i, Scene::Ride, asked), asked);
            }
        }
    }

    #[test]
    fn a_lower_asked_limit_is_kept_at_rest() {
        assert_eq!(resting(FrameLimit::Off), LOW);
        assert_eq!(resting(FrameLimit::Refresh), LOW);
        assert_eq!(resting(FrameLimit::Fps(60)), LOW);
        assert_eq!(resting(FrameLimit::Fps(30)), FrameLimit::Fps(30));
        assert_eq!(resting(FrameLimit::Fps(20)), FrameLimit::Fps(20));
    }
}

//! The shell's window, whichever renderer is behind it (P44): the GPU's winit window by default, or
//! the X11 window the software rasteriser presents into (`--renderer software`).
//!
//! Both are the same thing to the loop — a size, a scale, the screen's size, keys by X keycode, a
//! close and a resize — so the loop holds a [`Screen`] and asks [`Screen::gpu`] only where it draws.

use crate::gpuwin::GpuWindow;
#[cfg(not(target_arch = "wasm32"))]
use crate::window::Window;
// The page's canvas in the X window's place (P196).
#[cfg(target_arch = "wasm32")]
use crate::web_host::Canvas as Window;

/// Which renderer draws the picture.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Backend {
    /// wgpu: everything uploaded once, skinned and batched on the GPU (`game_render::gpu`).
    #[default]
    Gpu,
    /// The rasteriser on one CPU thread, presented through X11: the fallback.
    Software,
}

impl Backend {
    pub fn parse(s: &str) -> Result<Backend, String> {
        match s {
            "gpu" => Ok(Backend::Gpu),
            "software" | "cpu" => Ok(Backend::Software),
            _ => Err(format!("--renderer: {s}? gpu or software")),
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Backend::Gpu => "gpu",
            Backend::Software => "software",
        }
    }
}

enum Inner {
    X(Window),
    Gpu(Box<GpuWindow>),
}

/// A window on the screen.
pub struct Screen {
    /// The window's size in pixels, as of the last [`Screen::poll`].
    pub width: usize,
    pub height: usize,
    /// How many window pixels one frame pixel becomes.
    pub scale: usize,
    pub screen: (usize, usize),
    inner: Inner,
    /// Whether the cursor is drawn over the window, as last asked (P167).
    cursor: bool,
    /// The GPU was asked for and could not be had.
    fell_back: bool,
}

impl Screen {
    /// Open a window for `backend`. A GPU that cannot be had falls back to the software window, and
    /// says so.
    pub fn open(
        backend: Backend,
        display: &str,
        size: Option<(usize, usize)>,
        scale: usize,
        title: &str,
    ) -> Result<Screen, String> {
        let mut fell_back = false;
        let inner = match backend {
            // VSync on until the loop says otherwise (P90): the settings' default.
            Backend::Gpu => match GpuWindow::open(size, scale, title, true) {
                Ok(w) => Inner::Gpu(Box::new(w)),
                Err(e) => {
                    println!("renderer: no GPU window ({e}); drawing in software");
                    fell_back = true;
                    Inner::X(Window::open(display, size, scale, title)?)
                }
            },
            Backend::Software => Inner::X(Window::open(display, size, scale, title)?),
        };
        let mut s = Screen {
            width: 0,
            height: 0,
            scale,
            screen: (0, 0),
            inner,
            cursor: true,
            fell_back,
        };
        s.sync();
        Ok(s)
    }

    fn sync(&mut self) {
        (self.width, self.height, self.scale, self.screen) = match &self.inner {
            Inner::X(w) => (w.width, w.height, w.scale, w.screen),
            Inner::Gpu(w) => (w.width, w.height, w.scale, w.screen),
        };
    }

    pub fn poll(&mut self) {
        match &mut self.inner {
            Inner::X(w) => w.poll(),
            Inner::Gpu(w) => w.poll(),
        }
        self.sync();
    }

    pub fn closed(&self) -> bool {
        match &self.inner {
            Inner::X(w) => w.closed(),
            Inner::Gpu(w) => w.closed(),
        }
    }

    pub fn held(&self, code: u8) -> bool {
        match &self.inner {
            Inner::X(w) => w.held(code),
            Inner::Gpu(w) => w.held(code),
        }
    }

    /// The keys that went down and up in the last poll and when, on [`crate::window::shell_us`]'s
    /// clock (P165): the server's stamps on X, the pump's on the GPU window.
    pub fn key_moments(&self) -> &[crate::window::KeyMoment] {
        match &self.inner {
            Inner::X(w) => w.key_moments(),
            Inner::Gpu(w) => w.key_moments(),
        }
    }

    /// Down now, or pressed since the last poll though let go again (P53): a key's state for a
    /// frame, so a tap inside one slow frame is still a press.
    pub fn pressed(&self, code: u8) -> bool {
        self.held(code)
            || match &self.inner {
                Inner::X(w) => w.tapped(code),
                Inner::Gpu(w) => w.tapped(code),
            }
    }

    /// Where the mouse's left button went down in the last poll, in window pixels (P174).
    pub fn clicks(&self) -> &[(i32, i32)] {
        match &self.inner {
            Inner::X(w) => w.clicks(),
            Inner::Gpu(w) => w.clicks(),
        }
    }

    /// The left button's downs and ups and the pointer's moves while it is held, in the last poll,
    /// in window pixels and in order (P214).
    pub fn mouse(&self) -> &[crate::window::MouseEvent] {
        match &self.inner {
            Inner::X(w) => w.mouse(),
            Inner::Gpu(w) => w.mouse(),
        }
    }

    pub fn resized(&mut self) -> bool {
        let r = match &mut self.inner {
            Inner::X(w) => w.resized(),
            Inner::Gpu(w) => w.resized(),
        };
        self.sync();
        r
    }

    /// Show a frame the CPU drew.
    pub fn present(&mut self, rgb: &[u8], width: usize, height: usize) -> Result<(), String> {
        let out = match &mut self.inner {
            Inner::X(w) => w.present(rgb, width, height),
            Inner::Gpu(w) => w.present(rgb, width, height),
        };
        self.sync();
        out
    }

    /// Show `rgb` again, unchanged since the last [`Screen::present`] (V30): the GPU window puts up
    /// the copy it already has; the X one has none, and sends it.
    pub fn present_again(&mut self, rgb: &[u8], width: usize, height: usize) -> Result<(), String> {
        let out = match &mut self.inner {
            Inner::X(w) => w.present(rgb, width, height),
            Inner::Gpu(w) => w.present_again(width, height),
        };
        self.sync();
        out
    }

    /// Present waiting for the display, or not (P90). The X11 window has no such wait: there the
    /// loop paces VSync itself ([`crate::pace::frame_floor`]).
    pub fn set_vsync(&mut self, vsync: bool) {
        if let Inner::Gpu(w) = &mut self.inner {
            w.set_vsync(vsync);
        }
    }

    /// Whether a present waits for the display's refresh.
    pub fn waits(&self) -> bool {
        match &self.inner {
            Inner::X(_) => false,
            Inner::Gpu(w) => w.waits(),
        }
    }

    /// The phone's screen asked to run at the frame limit (P248, `ios_gpu.rs`), which
    /// [`Screen::refresh`] then says; the Android phone's (F98, `android_gpu.rs`) as a hint.
    #[cfg(any(target_os = "ios", target_os = "android"))]
    pub fn screen_rate(&mut self, limit: crate::menu::FrameLimit, vsync: bool) {
        if let Inner::Gpu(w) = &mut self.inner {
            w.screen_rate(limit, vsync);
        }
    }

    /// The display's refresh in hertz, where the window can tell.
    pub fn refresh(&self) -> Option<f32> {
        match &self.inner {
            Inner::X(_) => None,
            #[cfg(not(any(target_os = "ios", target_os = "android", target_arch = "wasm32")))]
            Inner::Gpu(w) => w.refresh_now(),
            #[cfg(any(target_os = "ios", target_os = "android", target_arch = "wasm32"))]
            Inner::Gpu(w) => w.refresh,
        }
    }

    /// Whether the window has the keyboard's focus.
    pub fn focused(&self) -> bool {
        match &self.inner {
            Inner::X(w) => w.focused(),
            Inner::Gpu(w) => w.focused(),
        }
    }

    /// Draw the mouse cursor over the window or hide it (P167, [`crate::cursor::shown`]). Asked every
    /// frame; the window is told only when it changes.
    pub fn show_cursor(&mut self, shown: bool) {
        if shown == self.cursor {
            return;
        }
        self.cursor = shown;
        match &mut self.inner {
            Inner::X(w) => w.show_cursor(shown),
            Inner::Gpu(w) => w.show_cursor(shown),
        }
    }

    /// Whether the processor draws a picture the GPU was asked for (B167): no GPU to be had, or only
    /// an adapter that is no graphics card. The ride tells the player, whose game is slow for it.
    /// On a computer alone, whose driver its owner can update: a phone's or a browser's is not theirs to.
    pub fn on_cpu(&self) -> bool {
        cfg!(not(any(target_arch = "wasm32", target_os = "ios", target_os = "android"))) && (self.fell_back || matches!(&self.inner, Inner::Gpu(w) if w.renderer.on_cpu))
    }

    /// The GPU window, where the GPU draws.
    pub fn gpu(&mut self) -> Option<&mut GpuWindow> {
        match &mut self.inner {
            Inner::X(_) => None,
            Inner::Gpu(w) => Some(w),
        }
    }
}

/// The cursor is the desktop's again when the shell lets the window go (P167).
impl Drop for Screen {
    fn drop(&mut self) {
        self.show_cursor(true);
    }
}

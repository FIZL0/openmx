//! The iPhone's window (P200): `gpuwin.rs`'s [`GpuWindow`] for winit's UIKit window, with the same
//! face to the shell — a size, a scale, a close, a resize, clicks — and Metal under wgpu.
//!
//! UIKit runs its own loop on the main thread and never gives it back, so the loop cannot be pumped
//! as the desktop's is: [`run_on_main`] runs it, and the shell runs on a thread of its own. The two
//! meet in one shared state: the main thread puts the window's size, its safe area, its touches and
//! its closing there as they come, and each [`GpuWindow::poll`] takes them. The surface is made on
//! the main thread once (Metal's layer is added to the view there, and a second would be a second
//! layer) and lent to whichever [`GpuWindow`] is open.
//!
//! Edge to edge (P240, after opentennis's B608/B623): the window's `width` and `height` are the room
//! left inside the island's or notch's safe inset — not the home indicator's, which the HUD and the
//! menus may sit over ([`crate::aspect::kept_insets`]) — and the shell's frame is laid out in it,
//! centred: the HUD's and the menus' text and buttons stay there. The picture runs on past it to the
//! window's edges ([`crate::aspect::phone_frame`], [`Renderer::bleed`]): the views under the island,
//! and the menus' walls, bars, dimmers and fades. Stretch keeps nothing clear. The home indicator
//! fades out while the game is played, and a swipe from an edge takes a second to reach the system.
//! The touch pad ([`crate::ios::TOUCH`]) is drawn over the whole window, laid out from the same edges.
//!
//! The view controller is held the way [`openmx_ios::Holder`] says (M144, B694, F83): landscape, either
//! side with the device, and with the camera on the left while rotation lock is on, from the first
//! frame of a launch after one that ended with the lock held (the `rotation-lock` marker).

use crate::aspect::{kept_insets, phone_frame, stretched};
use crate::hud::{NEEDS_TAP_TEXT, NeedsTap};
use crate::ios::TOUCH;
use crate::touch_pad::{Phase, Touch};
use game_render::gpu::{Layer, Renderer, Target, wgpu};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};
use winit::application::ApplicationHandler;
use winit::event::{TouchPhase, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::platform::ios::{ScreenEdge, WindowAttributesExtIOS};
use winit::window::{Window, WindowId};

/// What the main thread hands the shell's.
struct Shared {
    window: Option<Arc<Window>>,
    instance: Option<wgpu::Instance>,
    /// The surface, while no [`GpuWindow`] has it.
    surface: Option<wgpu::Surface<'static>>,
    /// The window's size and its safe insets (left, top, right, bottom), in pixels.
    size: (u32, u32),
    safe: [u32; 4],
    resized: bool,
    closed: bool,
    /// In front: not sent away to the home screen.
    focused: bool,
    /// How many times the app has been sent away since it opened ([`times_away`]).
    away: u32,
    /// The menus' clicks, in window pixels.
    clicks: Vec<(i32, i32)>,
    /// The Tricks page's drags (P319), in window pixels.
    mouse: Vec<crate::window::MouseEvent>,
    /// A finger came down since the last poll (P233's "Tap screen to resume controller").
    touched: bool,
    /// The rate the shell wants the screen at (P248, [`GpuWindow::screen_rate`]); None, its top.
    rate: Option<f32>,
}

static SHARED: Mutex<Shared> = Mutex::new(Shared {
    window: None,
    instance: None,
    surface: None,
    size: (1, 1),
    safe: [0; 4],
    resized: false,
    closed: false,
    focused: true,
    away: 0,
    clicks: Vec::new(),
    mouse: Vec::new(),
    touched: false,
    rate: None,
});

fn shared() -> MutexGuard<'static, Shared> {
    SHARED.lock().unwrap_or_else(|e| e.into_inner())
}

impl Shared {
    /// In front or sent away, and counted when sent away.
    fn set_focused(&mut self, focused: bool) {
        if self.focused && !focused {
            self.away += 1;
        }
        self.focused = focused;
    }
}

/// The app is in front (MD97): not in the app switcher or behind the home screen. Metal refuses the
/// GPU work of an app in the background, so the shell's uploads wait for this.
pub fn in_front() -> bool {
    shared().focused
}

/// How many times the app has been sent away since it opened (MD97): what went up to the GPU while
/// this changed may not have, and is put up again.
pub fn times_away() -> u32 {
    shared().away
}

/// How often the main thread looks at the safe area and which way up the phone is.
const LOOK: Duration = Duration::from_millis(100);

/// The longest one [`GpuWindow::draw`] rests while the app is away (P302): the loops still poll,
/// answer going away and run what ticks are owed ten times a second, and DidBecomeActive ends the
/// rest at once.
const AWAY_REST: Duration = Duration::from_millis(100);

/// The main thread's side.
struct Host {
    game: Option<Box<dyn FnOnce() + Send>>,
    holder: openmx_ios::Holder,
    started: Instant,
    next_look: Instant,
    /// The rate the screen was last asked for.
    rate: Option<f32>,
    /// Whether the window was landscape at the last look: a turn re-asks UIKit for the deferred
    /// edges (P305, as opentennis 6815b2ce).
    landscape: Option<bool>,
    /// What the view controller last reported for them, logged when it changes.
    gestures: Option<openmx_ios::Gestures>,
}

impl Host {
    /// The safe area, the touch pad's layout and the orientation hold, brought up to date.
    fn look(&mut self) {
        let Some(window) = shared().window.clone() else { return };
        let safe = openmx_ios::safe_area(&window);
        let mut s = shared();
        if safe != s.safe {
            s.safe = safe;
            s.resized = true;
        }
        let (size, safe, rate) = (s.size, kept_insets(s.safe, stretched()), s.rate);
        drop(s);
        if rate != self.rate {
            self.rate = rate;
            println!("ios: the screen at {}", rate.map_or("its top rate".into(), |fps| format!("{fps} fps")));
            openmx_ios::set_frame_rate(rate);
        }
        TOUCH
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .layout((size.0 as f32, size.1 as f32), safe.map(|v| v as f32));
        // Until the view controller is the window's root it reports nothing, so this asks again each
        // look until it does, then after each turn.
        if self.landscape != Some(size.0 > size.1) || self.gestures.is_none() {
            self.landscape = Some(size.0 > size.1);
            let gestures = openmx_ios::defer_gestures(&window);
            if let Some(g) = gestures.filter(|&g| Some(g) != self.gestures) {
                println!("ios: {g}");
            }
            self.gestures = gestures;
        }
        let (device, gravity) = openmx_ios::device_turn();
        let now = self.started.elapsed().as_secs_f32();
        if let Some(hold) = self.holder.step(now, device, gravity) {
            println!("ios: holding {hold:?}");
            // The next launch starts as this one ends (opentennis 013ae90e).
            let mark = openmx_ios::rotation_lock_mark();
            let _ = if hold == openmx_ios::Hold::Locked { std::fs::write(mark, "") } else { std::fs::remove_file(mark) };
            openmx_ios::hold(&window, hold);
        }
    }
}

impl ApplicationHandler for Host {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        let mut s = shared();
        s.set_focused(true);
        if s.window.is_none() {
            // A swipe from an edge is the game's first, the system's only when made again (P240,
            // opentennis's B623). The home indicator stays (dimmed): with it auto-hidden, iOS let
            // the first swipe up leave mid-ride in 0.10.3 (P305), as it ignores the bottom edge's
            // deferral while the indicator is hidden.
            let attributes = Window::default_attributes()
                .with_title("openMX")
                .with_prefers_home_indicator_hidden(false)
                .with_preferred_screen_edges_deferring_system_gestures(ScreenEdge::ALL);
            match event_loop.create_window(attributes) {
                Ok(w) => {
                    let w = Arc::new(w);
                    let size = w.inner_size();
                    s.size = (size.width.max(1), size.height.max(1));
                    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_with_display_handle_from_env(
                        Box::new(event_loop.owned_display_handle()),
                    ));
                    match instance.create_surface(w.clone()) {
                        Ok(surface) => s.surface = Some(surface),
                        Err(e) => println!("ios: no surface: {e}"),
                    }
                    s.instance = Some(instance);
                    s.window = Some(w);
                }
                Err(e) => println!("ios: no window: {e}"),
            }
        }
        drop(s);
        self.look();
        if let Some(game) = self.game.take() {
            // The shell's loop wants the desktop's main-thread stack, not a spawned thread's 512 KB.
            if let Err(e) = std::thread::Builder::new().name("shell".into()).stack_size(64 << 20).spawn(game) {
                println!("ios: no thread for the shell: {e}");
            }
        }
    }

    fn suspended(&mut self, _: &ActiveEventLoop) {
        shared().set_focused(false);
        TOUCH.lock().unwrap_or_else(|e| e.into_inner()).reset();
    }

    fn window_event(&mut self, _: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested | WindowEvent::Destroyed => shared().closed = true,
            WindowEvent::Resized(size) => {
                let mut s = shared();
                let size = (size.width.max(1), size.height.max(1));
                if size != s.size {
                    s.size = size;
                    s.resized = true;
                }
                drop(s);
                self.look();
            }
            WindowEvent::Focused(focused) => shared().set_focused(focused),
            WindowEvent::Touch(t) => {
                if t.phase == TouchPhase::Started {
                    shared().touched = true;
                }
                let phase = match t.phase {
                    TouchPhase::Started => Phase::Down,
                    TouchPhase::Moved => Phase::Move,
                    TouchPhase::Ended => Phase::Up,
                    TouchPhase::Cancelled => Phase::Cancel,
                };
                let touch = Touch { id: t.id, phase, at: (t.location.x as f32, t.location.y as f32) };
                let mut clicks = Vec::new();
                let now = self.started.elapsed().as_secs_f32();
                let drags = {
                    let mut pad = TOUCH.lock().unwrap_or_else(|e| e.into_inner());
                    pad.touch(touch, now, &mut clicks);
                    pad.take_drags()
                };
                if !clicks.is_empty() || !drags.is_empty() {
                    let mut s = shared();
                    s.clicks.extend(clicks);
                    s.mouse.extend(drags);
                }
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        let now = Instant::now();
        if now >= self.next_look {
            self.next_look = now + LOOK;
            self.look();
        }
        event_loop.set_control_flow(ControlFlow::WaitUntil(self.next_look));
    }
}

/// Run UIKit on this, the main thread, and `game` — the shell — on a thread of its own once the
/// window is up. Never returns: the app ends when `game` exits the process, or iOS ends it.
pub fn run_on_main(game: impl FnOnce() + Send + 'static) {
    let events = match EventLoop::new() {
        Ok(e) => e,
        Err(e) => {
            println!("ios: no event loop: {e}");
            std::process::exit(1);
        }
    };
    let now = Instant::now();
    let was_locked = std::fs::exists(openmx_ios::rotation_lock_mark()).unwrap_or(false);
    let holder = openmx_ios::Holder::remembering(was_locked);
    let mut host = Host { game: Some(Box::new(game)), holder, started: now, next_look: now, rate: None, landscape: None, gestures: None };
    if let Err(e) = events.run_app(&mut host) {
        println!("ios: the event loop ended: {e}");
    }
}

/// A window and the GPU drawing into it.
pub struct GpuWindow {
    surface: Option<wgpu::Surface<'static>>,
    config: wgpu::SurfaceConfiguration,
    pub renderer: Renderer,
    /// The room inside the kept insets ([`kept_insets`]), in pixels.
    pub width: usize,
    pub height: usize,
    /// How many window pixels one frame pixel becomes.
    pub scale: usize,
    pub screen: (usize, usize),
    /// How long the last [`GpuWindow::draw`] waited on the surface.
    pub waited: Duration,
    /// How long the last [`GpuWindow::draw`] rested while the app was away (P397), up to
    /// [`AWAY_REST`]: the frame's away stage, not its present.
    pub rested: Duration,
    /// The display's refresh in hertz, where it says: the rate the screen was asked for
    /// ([`GpuWindow::screen_rate`]) where the present keeps it, else its top (B73).
    pub refresh: Option<f32>,
    /// The screen's top rate.
    top: Option<f32>,
    modes: Vec<wgpu::PresentMode>,
    /// The whole window's size and the insets kept clear of ([`kept_insets`]), as of the last poll.
    size: (u32, u32),
    safe: [u32; 4],
    /// Stretch's, as of the last poll: the insets go with it.
    stretch: bool,
    resized: bool,
    closed: bool,
    focused: bool,
    clicks: Vec<(i32, i32)>,
    mouse: Vec<crate::window::MouseEvent>,
    /// The touch pad's sprites and their type, made at its first drawing.
    layer: Option<Layer>,
    /// "Tap screen to resume controller" is up (P233).
    needs_tap: NeedsTap,
    /// Since when the frame loop has rested while the app is away (P302), for the log.
    resting: Option<Instant>,
}

/// As `gpuwin.rs`'s.
/// How many of the device's uncaptured errors [`log_gpu_error`] writes before it stops: the same
/// error comes back every frame, and the log is for reading.
const GPU_ERRORS_LOGGED: usize = 8;

/// The device's uncaptured errors into the log (P212), as `web_gpu.rs` keeps them for the page.
fn log_gpu_error(e: wgpu::Error) {
    static SEEN: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    match SEEN.fetch_add(1, std::sync::atomic::Ordering::Relaxed) {
        n if n < GPU_ERRORS_LOGGED => println!("gpu error: {e}"),
        GPU_ERRORS_LOGGED => println!("gpu error: more than {GPU_ERRORS_LOGGED}; the rest are not logged"),
        _ => {}
    }
}

fn present_mode(vsync: bool, modes: &[wgpu::PresentMode]) -> wgpu::PresentMode {
    let off = [wgpu::PresentMode::Mailbox, wgpu::PresentMode::Immediate];
    match vsync {
        true => wgpu::PresentMode::Fifo,
        false => off.into_iter().find(|m| modes.contains(m)).unwrap_or(wgpu::PresentMode::Fifo),
    }
}

impl GpuWindow {
    /// The app's window — always the whole screen, whatever `size` asks — and a device to draw into
    /// it. Waits for the main thread to have made it.
    pub fn open(_size: Option<(usize, usize)>, scale: usize, _title: &str, vsync: bool) -> Result<GpuWindow, String> {
        let t0 = Instant::now();
        let (window, instance, surface) = loop {
            let mut s = shared();
            if let (Some(w), Some(i)) = (&s.window, &s.instance)
                && s.surface.is_some()
            {
                let (w, i) = (w.clone(), i.clone());
                break (w, i, s.surface.take().expect("checked"));
            }
            drop(s);
            if t0.elapsed() > Duration::from_secs(10) {
                return Err("the window never opened".into());
            }
            std::thread::sleep(Duration::from_millis(10));
        };
        let refresh = window
            .current_monitor()
            .and_then(|m| m.refresh_rate_millihertz())
            .map(|mhz| mhz as f32 / 1000.0)
            .filter(|hz| *hz >= 30.0);
        let size = shared().size;
        let screen = window.current_monitor().map_or((size.0 as usize, size.1 as usize), |m| {
            (m.size().width as usize, m.size().height as usize)
        });
        let built = (|| {
            let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                compatible_surface: Some(&surface),
                ..Default::default()
            }))
            .map_err(|e| format!("no GPU adapter for the window: {e}"))?;
            let caps = surface.get_capabilities(&adapter);
            let plain = [wgpu::TextureFormat::Bgra8Unorm, wgpu::TextureFormat::Rgba8Unorm];
            let format = plain
                .into_iter()
                .find(|f| caps.formats.contains(f))
                .or_else(|| caps.formats.iter().copied().find(|f| !f.is_srgb()))
                .or_else(|| caps.formats.first().copied())
                .ok_or("the surface takes no format")?;
            let renderer = Renderer::new(&adapter, format)?;
            // A validation or pipeline error Metal raises lands here rather than in a panic (P212):
            // without this, a model wgpu refuses to draw is only missing from the picture.
            renderer.device.on_uncaptured_error(Arc::new(log_gpu_error));
            Ok::<_, String>((caps, format, renderer))
        })();
        let (caps, format, renderer) = match built {
            Ok(b) => b,
            Err(e) => {
                shared().surface = Some(surface);
                return Err(e);
            }
        };
        let present_mode = present_mode(vsync, &caps.present_modes);
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            width: size.0,
            height: size.1,
            present_mode,
            // Three drawables, not the desktop's two (P238): with one always on screen, two left the
            // CPU waiting on the GPU and the GPU on the display, and a ~20 ms frame took every other
            // refresh — a dead 30 fps on a 120 Hz iPhone whatever the frame limit.
            desired_maximum_frame_latency: 2,
            alpha_mode: caps.alpha_modes.first().copied().unwrap_or(wgpu::CompositeAlphaMode::Auto),
            view_formats: vec![],
            color_space: wgpu::SurfaceColorSpace::Auto,
        };
        surface.configure(&renderer.device, &config);
        println!("gpu: {} into a {format:?} surface, {present_mode:?}", renderer.adapter);
        let mut w = GpuWindow {
            surface: Some(surface),
            config,
            renderer,
            width: 1,
            height: 1,
            scale,
            screen,
            waited: Duration::ZERO,
            rested: Duration::ZERO,
            refresh,
            top: refresh,
            modes: caps.present_modes,
            size,
            safe: [0; 4],
            stretch: stretched(),
            resized: false,
            closed: false,
            focused: true,
            clicks: Vec::new(),
            mouse: Vec::new(),
            layer: None,
            needs_tap: NeedsTap::default(),
            resting: None,
        };
        w.poll();
        w.resized = false;
        Ok(w)
    }

    fn surface(&self) -> &wgpu::Surface<'static> {
        self.surface.as_ref().expect("the surface is lent until the window drops")
    }

    pub fn set_vsync(&mut self, vsync: bool) {
        let mode = present_mode(vsync, &self.modes);
        if mode != self.config.present_mode {
            self.config.present_mode = mode;
            self.surface().configure(&self.renderer.device, &self.config);
            println!("gpu: presenting {mode:?}");
        }
    }

    pub fn waits(&self) -> bool {
        self.config.present_mode == wgpu::PresentMode::Fifo
    }

    /// The screen asked to run at the frame limit where that divides its top rate (P248,
    /// [`crate::pace::screen_rate`]), and [`GpuWindow::refresh`] the rate it then runs at where the
    /// present keeps it (a ride's 60): the limit is then the present's to keep, not the loop's. The
    /// menus' resting 30 is only a hint iOS passes over (B73), so there `refresh` stays the top and
    /// the loop's floor keeps the 30 ([`crate::pace::paced_refresh`]). Only a present that waits
    /// for the refresh is paced by it; VSync off leaves the screen at its top.
    pub fn screen_rate(&mut self, limit: crate::menu::FrameLimit, vsync: bool) {
        let rate = self
            .top
            .and_then(|top| crate::pace::screen_rate(top, limit.fps(top)))
            .filter(|_| vsync && self.waits());
        self.refresh = crate::pace::paced_refresh(self.top, rate);
        shared().rate = rate;
    }

    /// Take in what the main thread has put by.
    pub fn poll(&mut self) {
        let stretch = stretched();
        let mut s = shared();
        self.size = s.size;
        self.safe = kept_insets(s.safe, stretch);
        self.resized |= std::mem::take(&mut s.resized) || stretch != self.stretch;
        self.stretch = stretch;
        self.closed = s.closed;
        self.focused = s.focused;
        let [l, t, ..] = self.safe;
        self.clicks = s.clicks.drain(..).map(|(x, y)| (x - l as i32, y - t as i32)).collect();
        self.mouse = s.mouse.drain(..).map(|(what, x, y)| (what, x - l as i32, y - t as i32)).collect();
        let touched = std::mem::take(&mut s.touched);
        drop(s);
        let was = self.needs_tap.up;
        self.needs_tap.frame(touched, crate::ios::take_live(), openmx_ios::focus_notice());
        if self.needs_tap.up != was {
            println!("controller needs a tap: {}", self.needs_tap.up);
        }
        let [l, t, r, b] = self.safe;
        self.width = self.size.0.saturating_sub(l + r).max(1) as usize;
        self.height = self.size.1.saturating_sub(t + b).max(1) as usize;
        // The touch pad up or not, for the ride HUD to stand clear of it as the page's does (P304,
        // P208): it is laid out from the kept insets' edges, the room the frame is centred in.
        let shown = TOUCH.lock().unwrap_or_else(|e| e.into_inner()).shown;
        crate::menu::touch_room::set(shown.then_some((self.width, self.height)));
    }

    pub fn closed(&self) -> bool {
        self.closed
    }

    pub fn focused(&self) -> bool {
        self.focused
    }

    /// The menus' taps since the last poll, in pixels of the room inside the kept insets.
    pub fn clicks(&self) -> &[(i32, i32)] {
        &self.clicks
    }

    /// A finger's drag off the pad's buttons since the last poll (P319, the Tricks page's orbit),
    /// in pixels of the room inside the kept insets.
    pub fn mouse(&self) -> &[crate::window::MouseEvent] {
        &self.mouse
    }

    /// A phone has no cursor.
    pub fn show_cursor(&self, _shown: bool) {}

    /// No keyboard is read on the phone.
    pub fn held(&self, _code: u8) -> bool {
        false
    }

    pub fn key_moments(&self) -> &[crate::window::KeyMoment] {
        &[]
    }

    pub fn tapped(&self, _code: u8) -> bool {
        false
    }

    pub fn resized(&mut self) -> bool {
        std::mem::take(&mut self.resized)
    }

    /// Draw one frame of `width` by `height` frame pixels, centred in the room inside the kept insets
    /// at its scale and running on past it to the window's edges ([`phone_frame`]), then the touch
    /// pad over it, and show it. `None` while the app is in the background, or the
    /// display slow to hand a frame back.
    pub fn draw<T>(
        &mut self,
        width: usize,
        height: usize,
        draw: impl FnOnce(&mut Renderer, &Target) -> T,
    ) -> Result<Option<T>, String> {
        self.waited = Duration::ZERO;
        if self.rest() || !self.focused {
            return Ok(None);
        }
        let size = self.size;
        if (self.config.width, self.config.height) != size {
            (self.config.width, self.config.height) = size;
            self.surface().configure(&self.renderer.device, &self.config);
        }
        let acquire = Instant::now();
        let texture = match self.surface().get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(t) | wgpu::CurrentSurfaceTexture::Suboptimal(t) => t,
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                self.surface().configure(&self.renderer.device, &self.config);
                match self.surface().get_current_texture() {
                    wgpu::CurrentSurfaceTexture::Success(t) | wgpu::CurrentSurfaceTexture::Suboptimal(t) => t,
                    other => return Err(format!("the surface gave no frame: {other:?}")),
                }
            }
            wgpu::CurrentSurfaceTexture::Timeout | wgpu::CurrentSurfaceTexture::Occluded => return Ok(None),
            other => return Err(format!("the surface gave no frame: {other:?}")),
        };
        self.waited = acquire.elapsed();
        let view = texture.texture.create_view(&Default::default());
        let (frame, bleed) = phone_frame(size, self.safe, (width, height), self.scale);
        let target = Target { view: &view, size, frame, scale: self.scale as u32 };
        self.renderer.bleed = bleed;
        let out = draw(&mut self.renderer, &target);
        self.renderer.bleed = [0; 4];
        let mut sprites = {
            let touch = TOUCH.lock().unwrap_or_else(|e| e.into_inner());
            touch.sprites(0)
        };
        if self.needs_tap.up {
            needs_tap_sprites(&mut sprites, size, frame);
        }
        if !sprites.is_empty() {
            let layer = self.layer.get_or_insert_with(|| self.renderer.layer(&[&crate::menu::ink::ink().atlas]));
            let whole = Target { view: &view, size, frame: [0, 0, size.0, size.1], scale: 1 };
            self.renderer.draw_layer(layer, &whole, &sprites);
        }
        let present = Instant::now();
        self.renderer.queue.present(texture);
        self.waited += present.elapsed();
        Ok(Some(out))
    }

    /// Whether the app is away (P302): inactive (WillResignActive: the app switcher, Control Center)
    /// or in the background, iOS hands the surface no drawable and nothing paces the loop, which drew
    /// nothing at 3700-13556 fps in the user's 0.10.3 logs. Away, wait for it to come back, at most
    /// [`AWAY_REST`], and draw nothing.
    fn rest(&mut self) -> bool {
        self.rested = openmx_ios::rest_while_away(AWAY_REST);
        // Back while it rested: this frame is drawn.
        if openmx_ios::is_away() {
            if self.resting.is_none() {
                println!("ios: away, the frame loop rests");
            }
            self.resting.get_or_insert_with(Instant::now);
            return true;
        }
        if let Some(since) = self.resting.take() {
            println!("ios: back, the frame loop rested {:.1} s", since.elapsed().as_secs_f32());
        }
        false
    }

    pub fn present(&mut self, rgb: &[u8], width: usize, height: usize) -> Result<(), String> {
        self.draw(width, height, |r, target| r.blit(target, rgb, width as u32, height as u32))
            .map(|_| ())
    }

    pub fn present_again(&mut self, width: usize, height: usize) -> Result<(), String> {
        self.draw(width, height, |r, target| r.blit_again(target)).map(|_| ())
    }
}

/// "Tap screen to resume controller" (P233): the menus' popup dimmer over the whole window, notch
/// and home-bar strips too, and their heavy slanted chalk type with its shadow centred in the HUD's
/// `frame` (x, y, width, height), clear of the island (P240).
fn needs_tap_sprites(out: &mut Vec<game_render::gpu::Sprite>, (w, h): (u32, u32), frame: [u32; 4]) {
    use crate::menu::ink as art;
    art::fill(out, [0.0, 0.0, w as f32, h as f32], [0, 0, 0, 150]);
    let [fx, fy, fw, fh] = frame.map(|v| v as f32);
    let ink = art::ink();
    let size = fw.min(fh) * 0.06;
    let across = ink.measure(art::Weight::Heavy, NEEDS_TAP_TEXT, size);
    let (x, y) = (fx + (fw - across) / 2.0, fy + fh / 2.0 + size * (ink.ascent - ink.descent.abs()) / 2.0);
    let drop = size * 0.06;
    ink.text(out, 0, art::Weight::Heavy, NEEDS_TAP_TEXT, x + drop, y + drop, size, art::SLANT, [0, 0, 0, 150]);
    ink.text(out, 0, art::Weight::Heavy, NEEDS_TAP_TEXT, x, y, size, art::SLANT, [0xf5, 0xf0, 0xe8, 255]);
}

impl Drop for GpuWindow {
    /// The surface goes back for the next window.
    fn drop(&mut self) {
        if let Some(surface) = self.surface.take() {
            shared().surface = Some(surface);
        }
    }
}

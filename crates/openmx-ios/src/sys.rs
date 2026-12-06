//! The calls themselves: Objective-C messages through `objc_msgSend` cast to each message's own
//! signature (arm64 has one entry for every return type, structs of four doubles included), and the
//! C frameworks' functions declared as their headers do.

use std::ffi::{CStr, c_void};
use std::os::fd::AsRawFd;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

type Id = *mut c_void;

#[link(name = "Foundation", kind = "framework")]
#[link(name = "UIKit", kind = "framework")]
#[link(name = "GameController", kind = "framework")]
#[link(name = "CoreMotion", kind = "framework")]
#[link(name = "AudioToolbox", kind = "framework")]
#[link(name = "CoreHaptics", kind = "framework")]
#[link(name = "QuartzCore", kind = "framework")]
unsafe extern "C" {
    fn objc_msgSend();
    fn objc_getClass(name: *const std::ffi::c_char) -> Id;
    fn sel_registerName(name: *const std::ffi::c_char) -> Id;
    fn objc_autoreleasePoolPush() -> *mut c_void;
    fn objc_autoreleasePoolPop(pool: *mut c_void);
    fn NSSetUncaughtExceptionHandler(handler: extern "C" fn(Id));
    fn pthread_main_np() -> i32;
}

fn sel(name: &CStr) -> Id {
    // SAFETY: registering a selector name is always allowed
    unsafe { sel_registerName(name.as_ptr()) }
}

fn class(name: &CStr) -> Id {
    // SAFETY: a lookup; nil when the class is not there
    unsafe { objc_getClass(name.as_ptr()) }
}

/// `[o name]` for an object-returning message; nil in, nil out.
fn get(o: Id, name: &CStr) -> Id {
    if o.is_null() {
        return o;
    }
    // SAFETY: objc_msgSend cast to `id (id, SEL)`, the signature of every getter it is used for
    unsafe {
        let f: extern "C" fn(Id, Id) -> Id = std::mem::transmute(objc_msgSend as *const ());
        f(o, sel(name))
    }
}

/// `[o name]` for an `NSInteger` / `NSUInteger` getter; 0 for nil.
fn int(o: Id, name: &CStr) -> isize {
    if o.is_null() {
        return 0;
    }
    // SAFETY: objc_msgSend cast to `NSInteger (id, SEL)`
    unsafe {
        let f: extern "C" fn(Id, Id) -> isize = std::mem::transmute(objc_msgSend as *const ());
        f(o, sel(name))
    }
}

/// A `GCControllerButtonInput` / `GCControllerAxisInput`'s `value` (a `float`); 0 for nil.
fn float(o: Id, name: &CStr) -> f32 {
    if o.is_null() {
        return 0.0;
    }
    // SAFETY: objc_msgSend cast to `float (id, SEL)`
    unsafe {
        let f: extern "C" fn(Id, Id) -> f32 = std::mem::transmute(objc_msgSend as *const ());
        f(o, sel(name))
    }
}

/// `[o name]` for a `BOOL` getter; false for nil.
fn flag(o: Id, name: &CStr) -> bool {
    if o.is_null() {
        return false;
    }
    // SAFETY: objc_msgSend cast to `BOOL (id, SEL)`
    unsafe {
        let f: extern "C" fn(Id, Id) -> bool = std::mem::transmute(objc_msgSend as *const ());
        f(o, sel(name))
    }
}

/// An `NSString`'s text; empty for nil.
fn text(s: Id) -> String {
    let utf8 = get(s, c"UTF8String") as *const std::ffi::c_char;
    if utf8.is_null() {
        return String::new();
    }
    // SAFETY: UTF8String is a NUL-terminated string that lives as long as the autorelease pool
    unsafe { CStr::from_ptr(utf8) }.to_string_lossy().into_owned()
}

/// Run `f` inside an autorelease pool, as any thread but the main one must for messages that hand
/// back autoreleased objects.
fn pool<T>(f: impl FnOnce() -> T) -> T {
    // SAFETY: push and pop pair up around `f`
    let p = unsafe { objc_autoreleasePoolPush() };
    let out = f();
    unsafe { objc_autoreleasePoolPop(p) };
    out
}

fn main_thread() -> bool {
    // SAFETY: a plain query
    unsafe { pthread_main_np() != 0 }
}

// ---- files and the log ---------------------------------------------------------------------------

/// The app's Documents folder: what the Files app shows as On My iPhone → openMX
/// (UIFileSharingEnabled + LSSupportsOpeningDocumentsInPlace in Info.plist). The disc image,
/// settings.txt, controls.txt and mods/ go in it.
pub fn documents() -> PathBuf {
    std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("/")).join("Documents")
}

/// The marker that rotation lock was held when the app last ran (opentennis 013ae90e): there while
/// [`crate::Hold::Locked`] is held, so the next launch starts on that side ([`crate::Holder::remembering`]).
pub fn rotation_lock_mark() -> PathBuf {
    documents().join("rotation-lock")
}

/// stdout and stderr into `path`, fresh each launch (opentennis M105): the shell's own lines,
/// panics, and the crash reports below. iOS shows nothing else without a Mac, and writing a file
/// also makes iOS list the app's folder in Files, which it only does once there is one in it.
///
/// The launch before's log is kept beside it as [`crate::previous_log`] (P212): a player who saw something
/// wrong and opened the app again to fetch the log would otherwise find only the new launch's.
pub fn log_to(path: &std::path::Path) {
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    crate::keep_previous_log(path);
    if let Ok(f) = std::fs::File::create(path) {
        // SAFETY: dup2 of an open file over fds 1 and 2; `f` closes its own fd after
        unsafe {
            libc::dup2(f.as_raw_fd(), 1);
            libc::dup2(f.as_raw_fd(), 2);
        }
    }
    // A close with no line and no crash report says nothing: these say which kind of end it was.
    // SAFETY: the handlers are `extern "C"` functions that live for the process; on_signal makes
    // only async-signal-safe calls
    unsafe {
        libc::atexit(on_exit);
        for sig in [libc::SIGABRT, libc::SIGSEGV, libc::SIGBUS, libc::SIGILL, libc::SIGTRAP, libc::SIGFPE] {
            libc::signal(sig, on_signal as *const () as libc::sighandler_t);
        }
        NSSetUncaughtExceptionHandler(on_exception);
    }
}

extern "C" fn on_exit() {
    eprintln!("exit() called");
}

extern "C" fn on_signal(sig: libc::c_int) {
    let msg: &[u8] = match sig {
        libc::SIGABRT => b"fatal signal: SIGABRT (abort)\n",
        libc::SIGSEGV => b"fatal signal: SIGSEGV (bad memory access)\n",
        libc::SIGBUS => b"fatal signal: SIGBUS (bad memory access)\n",
        libc::SIGILL => b"fatal signal: SIGILL\n",
        libc::SIGTRAP => b"fatal signal: SIGTRAP\n",
        _ => b"fatal signal: SIGFPE\n",
    };
    // SAFETY: write, signal and raise are async-signal-safe; `msg` is a static byte string
    unsafe {
        libc::write(2, msg.as_ptr().cast(), msg.len());
        libc::signal(sig, libc::SIG_DFL);
        libc::raise(sig);
    }
}

/// UIKit's failures are Objective-C exceptions: their name and reason, before the abort.
extern "C" fn on_exception(e: Id) {
    eprintln!("Objective-C exception {}: {}", text(get(e, c"name")), text(get(e, c"reason")));
}

// ---- focus (P233) ---------------------------------------------------------------------------------

/// A focus notice not yet taken by [`focus_notice`]: the controllers connected then, plus one (0: none).
static NOTICE: AtomicUsize = AtomicUsize::new(0);

/// A block literal as clang lays one out: a global one, which nothing copies or frees.
#[repr(C)]
struct Block {
    isa: *const c_void,
    flags: i32,
    reserved: i32,
    invoke: extern "C" fn(*const Block, Id),
    descriptor: *const BlockDescriptor,
}

#[repr(C)]
struct BlockDescriptor {
    reserved: usize,
    size: usize,
}

/// `BLOCK_IS_GLOBAL`.
const BLOCK_IS_GLOBAL: i32 = 1 << 28;

unsafe extern "C" {
    static _NSConcreteGlobalBlock: c_void;
}

/// The screenshot notice, the only one that raises "Tap screen to resume controller": the user's
/// iPhone run (2026-10-30) showed a trip out of the app and back leaves the controllers working.
const SCREENSHOT: &str = "UIApplicationUserDidTakeScreenshotNotification";

/// The focus block's body, on the main queue: every notice into the log, and a screenshot's kept
/// with the controllers in for [`focus_notice`]. WillResignActive and DidBecomeActive only log.
extern "C" fn on_focus(_: *const Block, note: Id) {
    pool(|| {
        let pads = int(get(class(c"GCController"), c"controllers"), c"count").max(0) as usize;
        let name = text(get(note, c"name"));
        eprintln!("iOS {name} ({pads} controllers)");
        if name.starts_with("NSProcessInfo") {
            eprintln!("iOS {}", power());
        }
        if name == SCREENSHOT {
            NOTICE.fetch_max(pads + 1, Ordering::Relaxed);
        }
    });
}

/// As opentennis's `watch_focus`: a screenshot can leave the controllers silent until a touch (the
/// shell's "Tap screen to resume controller"). Observes UIApplicationUserDidTakeScreenshotNotification,
/// WillResignActive and DidBecomeActive on the main queue, for the life of the process; only the
/// screenshot one reaches [`focus_notice`], the other two are logged. Low Power Mode and thermal
/// changes are logged with [`power`] too (P238), and controllers connecting and going (P297). Call
/// once.
pub fn watch_focus() {
    let descriptor = Box::leak(Box::new(BlockDescriptor { reserved: 0, size: std::mem::size_of::<Block>() }));
    let block: &'static Block = Box::leak(Box::new(Block {
        // only the address of the runtime's global block class
        isa: &raw const _NSConcreteGlobalBlock,
        flags: BLOCK_IS_GLOBAL,
        reserved: 0,
        invoke: on_focus,
        descriptor,
    }));
    pool(|| {
        let center = get(class(c"NSNotificationCenter"), c"defaultCenter");
        let main = get(class(c"NSOperationQueue"), c"mainQueue");
        for name in [
            c"UIApplicationUserDidTakeScreenshotNotification",
            c"UIApplicationWillResignActiveNotification",
            c"UIApplicationDidBecomeActiveNotification",
            c"NSProcessInfoPowerStateDidChangeNotification",
            c"NSProcessInfoThermalStateDidChangeNotification",
            // P297: iOS drops and lists again the controllers around a trip out of the app; the
            // pad layer reads `controllers` afresh every frame ([`pads`]), so these are only logged.
            c"GCControllerDidConnectNotification",
            c"GCControllerDidDisconnectNotification",
        ] {
            // SAFETY: objc_msgSend cast to `id (id, SEL, const char *)` and to
            // `id (id, SEL, NSString *, id, NSOperationQueue *, block)`, as NSString and
            // NSNotificationCenter declare them; the block lives for the process
            let observer = unsafe {
                let string: extern "C" fn(Id, Id, *const std::ffi::c_char) -> Id = std::mem::transmute(objc_msgSend as *const ());
                let ns = string(class(c"NSString"), sel(c"stringWithUTF8String:"), name.as_ptr());
                let add: extern "C" fn(Id, Id, Id, Id, Id, *const Block) -> Id = std::mem::transmute(objc_msgSend as *const ());
                add(center, sel(c"addObserverForName:object:queue:usingBlock:"), ns, std::ptr::null_mut(), main, block)
            };
            retain(observer);
        }
    });
}

/// The screenshot notice since the last call, if one came: how many controllers were connected then.
/// Any thread.
pub fn focus_notice() -> Option<usize> {
    NOTICE.swap(0, Ordering::Relaxed).checked_sub(1)
}

// ---- away and back (P298) -------------------------------------------------------------------------

/// How many times the app has gone away (WillResignActive or DidEnterBackground), and how many of
/// those the shell has answered with [`answered_away`]: the shell's thread pauses the ride on each one.
static AWAY: AtomicUsize = AtomicUsize::new(0);
static ANSWERED: AtomicUsize = AtomicUsize::new(0);
/// How many times the app has entered the background (DidEnterBackground), not just gone inactive:
/// counted before the going away it asks the shell to answer, so the answer sees it (P298a).
static BACKGROUNDS: AtomicUsize = AtomicUsize::new(0);
/// Away from WillResignActive or DidEnterBackground to DidBecomeActive: the shell's loops rest (P302).
static REST: crate::Rest = crate::Rest::new();

/// How long DidEnterBackground waits on the main thread for the shell to answer (the ride paused, its
/// models given back), of the five seconds or so iOS gives the app before it is suspended.
const SAVE_WAIT: std::time::Duration = std::time::Duration::from_secs(2);

/// The lifecycle block's body, on the main queue: going away counts one for the shell to answer, and
/// entering the background waits for that answer, so the ride is paused and its memory given back
/// before iOS suspends the app; a memory warning is logged with the memory then (opentennis's B538:
/// the last sign before iOS closes the app for memory).
extern "C" fn on_lifecycle(_: *const Block, note: Id) {
    pool(|| {
        let name = text(get(note, c"name"));
        match name.as_str() {
            "UIApplicationWillResignActiveNotification" => {
                REST.go();
                AWAY.fetch_add(1, Ordering::Relaxed);
            }
            "UIApplicationDidEnterBackgroundNotification" => {
                BACKGROUNDS.fetch_add(1, Ordering::Relaxed);
                REST.go();
                let asked = AWAY.fetch_add(1, Ordering::Relaxed) + 1;
                let start = std::time::Instant::now();
                while ANSWERED.load(Ordering::Relaxed) < asked && start.elapsed() < SAVE_WAIT {
                    std::thread::sleep(std::time::Duration::from_millis(5));
                }
                let answered = ANSWERED.load(Ordering::Relaxed) >= asked;
                eprintln!(
                    "iOS {name}: {} after {} ms, {}",
                    if answered { "answered" } else { "the shell did not answer" },
                    start.elapsed().as_millis(),
                    memory()
                );
            }
            "UIApplicationWillEnterForegroundNotification" => eprintln!("iOS {name}, {}", memory()),
            "UIApplicationDidBecomeActiveNotification" => REST.come_back(),
            _ => eprintln!("iOS memory warning: {}", memory()),
        }
    });
}

/// Watch the app go to the background and come back, and iOS's memory warnings (P298), for the
/// life of the process. Call once.
pub fn watch_lifecycle() {
    let descriptor = Box::leak(Box::new(BlockDescriptor { reserved: 0, size: std::mem::size_of::<Block>() }));
    let block: &'static Block = Box::leak(Box::new(Block {
        // only the address of the runtime's global block class
        isa: &raw const _NSConcreteGlobalBlock,
        flags: BLOCK_IS_GLOBAL,
        reserved: 0,
        invoke: on_lifecycle,
        descriptor,
    }));
    pool(|| {
        let center = get(class(c"NSNotificationCenter"), c"defaultCenter");
        let main = get(class(c"NSOperationQueue"), c"mainQueue");
        for name in [
            c"UIApplicationWillResignActiveNotification",
            c"UIApplicationDidEnterBackgroundNotification",
            c"UIApplicationWillEnterForegroundNotification",
            c"UIApplicationDidBecomeActiveNotification",
            c"UIApplicationDidReceiveMemoryWarningNotification",
        ] {
            // SAFETY: as in `watch_focus`: objc_msgSend cast to NSString's and NSNotificationCenter's
            // signatures; the block lives for the process
            let observer = unsafe {
                let string: extern "C" fn(Id, Id, *const std::ffi::c_char) -> Id = std::mem::transmute(objc_msgSend as *const ());
                let ns = string(class(c"NSString"), sel(c"stringWithUTF8String:"), name.as_ptr());
                let add: extern "C" fn(Id, Id, Id, Id, Id, *const Block) -> Id = std::mem::transmute(objc_msgSend as *const ());
                add(center, sel(c"addObserverForName:object:queue:usingBlock:"), ns, std::ptr::null_mut(), main, block)
            };
            retain(observer);
        }
    });
}

/// The app has gone away since the shell last answered: the count to hand [`answered_away`] once
/// the ride is paused. Any thread.
pub fn away() -> Option<usize> {
    let asked = AWAY.load(Ordering::Relaxed);
    (asked > ANSWERED.load(Ordering::Relaxed)).then_some(asked)
}

/// The shell has done what going away asks, up to [`away`]'s count `asked`.
pub fn answered_away(asked: usize) {
    ANSWERED.fetch_max(asked, Ordering::Relaxed);
}

/// How many times the app has entered the background since it opened (P298a): one more than the
/// shell last saw means the app is on its way to being suspended, where its memory is jetsam's
/// first pick. Any thread.
pub fn backgrounds() -> usize {
    BACKGROUNDS.load(Ordering::Relaxed)
}

/// While the app is away, wait for it to come back, `most` at the longest (P302): inactive, iOS gives
/// the shell no drawable and nothing else paces its loop. How long it waited. Any thread but the main
/// one, which brings the wake.
pub fn rest_while_away(most: std::time::Duration) -> std::time::Duration {
    REST.rest(most)
}

/// Whether the app is away now: inactive or in the background, not yet active again (P302).
pub fn is_away() -> bool {
    REST.is_away()
}

/// Low Power Mode and the thermal state, for the log (P238): either can hold the picture down.
pub fn power() -> String {
    pool(|| {
        let info = get(class(c"NSProcessInfo"), c"processInfo");
        let thermal = match int(info, c"thermalState") {
            0 => "nominal",
            1 => "fair",
            2 => "serious",
            3 => "critical",
            _ => "unknown",
        };
        format!("low power mode {}, thermal state {thermal}", if flag(info, c"isLowPowerModeEnabled") { "on" } else { "off" })
    })
}

/// QuartzCore's `CAFrameRateRange`.
#[repr(C)]
struct FrameRates {
    minimum: f32,
    maximum: f32,
    preferred: f32,
}

#[link(name = "Foundation", kind = "framework")]
unsafe extern "C" {
    static NSRunLoopCommonModes: Id;
}

/// Ask the screen for its top rate (P238): a ProMotion iPhone otherwise picks its own refresh for a
/// Metal layer, and held the ride at a dead 30 fps. A CADisplayLink on the main run loop, for the
/// life of the process, with `preferredFrameRateRange` up to `maximumFramesPerSecond`, is how iOS
/// is told; it calls `[NSObject self]`, which does nothing. A frame limit that divides the top rate
/// asks for itself instead ([`set_frame_rate`]).
/// The screen's top rate, for the log. Call once, on the main thread.
pub fn ask_frame_rate() -> f32 {
    pool(|| {
        let most = int(get(class(c"UIScreen"), c"mainScreen"), c"maximumFramesPerSecond").max(60) as f32;
        let target = get(get(class(c"NSObject"), c"alloc"), c"init");
        // SAFETY: objc_msgSend cast to `id (id, SEL, id, SEL)`, `void (id, SEL, CAFrameRateRange)` and
        // `void (id, SEL, NSRunLoop *, NSRunLoopMode)`, as CADisplayLink declares them (iOS 15+);
        // the link is retained for the process and retains its target
        unsafe {
            let make: extern "C" fn(Id, Id, Id, Id) -> Id = std::mem::transmute(objc_msgSend as *const ());
            let link = make(class(c"CADisplayLink"), sel(c"displayLinkWithTarget:selector:"), target, sel(c"self"));
            if link.is_null() {
                return most;
            }
            let range: extern "C" fn(Id, Id, FrameRates) = std::mem::transmute(objc_msgSend as *const ());
            range(link, sel(c"setPreferredFrameRateRange:"), FrameRates { minimum: most.min(60.0), maximum: most, preferred: most });
            let add: extern "C" fn(Id, Id, Id, Id) = std::mem::transmute(objc_msgSend as *const ());
            add(link, sel(c"addToRunLoop:forMode:"), get(class(c"NSRunLoop"), c"mainRunLoop"), NSRunLoopCommonModes);
            retain(link);
            LINK.store(link as usize, Ordering::Relaxed);
            TOP.store(most as usize, Ordering::Relaxed);
        }
        most
    })
}

/// [`ask_frame_rate`]'s display link, retained for the process, and the screen's top rate.
static LINK: AtomicUsize = AtomicUsize::new(0);
static TOP: AtomicUsize = AtomicUsize::new(0);

/// Ask the screen for `fps` exactly (P248): a frame limit of 60 on a 120 Hz iPhone, kept by a sleep,
/// put its pictures on every one, two or three refreshes and juddered at a flat 60 a second; with the
/// screen itself at 60, each present waits one refresh. None asks for the top rate again. Main
/// thread only, after [`ask_frame_rate`].
pub fn set_frame_rate(fps: Option<f32>) {
    let link = LINK.load(Ordering::Relaxed) as Id;
    if link.is_null() || !main_thread() {
        return;
    }
    let most = TOP.load(Ordering::Relaxed) as f32;
    let rates = match fps {
        Some(fps) => FrameRates { minimum: fps, maximum: fps, preferred: fps },
        None => FrameRates { minimum: most.min(60.0), maximum: most, preferred: most },
    };
    // SAFETY: objc_msgSend cast to `void (id, SEL, CAFrameRateRange)`, as CADisplayLink declares it;
    // the link is retained for the process
    unsafe {
        let range: extern "C" fn(Id, Id, FrameRates) = std::mem::transmute(objc_msgSend as *const ());
        range(link, sel(c"setPreferredFrameRateRange:"), rates);
    }
}

unsafe extern "C" {
    static mach_task_self_: u32;
    fn task_info(task: u32, flavor: i32, info: *mut i32, count: *mut u32) -> i32;
    fn os_proc_available_memory() -> usize;
}

/// The memory iOS counts against the app, in bytes (P301): its phys footprint now, the most it has
/// been (the kernel's ledger, 0 on a kernel too old to keep one), and what is left before iOS
/// closes the app. None when the kernel will not say.
#[derive(Clone, Copy, Debug)]
pub struct Footprint {
    pub now: u64,
    pub peak: u64,
    pub left: u64,
}

/// [`Footprint`] as it is now.
pub fn footprint() -> Option<Footprint> {
    // task_vm_info_data_t as u64s: phys_footprint is the 19th, ledger_phys_footprint_peak the 22nd
    let mut info = [0u64; 48];
    let mut count = (std::mem::size_of_val(&info) / 4) as u32;
    const TASK_VM_INFO: i32 = 22;
    // SAFETY: `info` holds `count` natural_t's; the kernel writes at most that many and says how many
    let ok = unsafe { task_info(mach_task_self_, TASK_VM_INFO, info.as_mut_ptr().cast(), &mut count) } == 0;
    // SAFETY: a plain query (iOS 13+)
    let left = unsafe { os_proc_available_memory() } as u64;
    // `count` natural_t's written: the peak is there only from the struct's third revision on
    let peak = if count as usize >= 22 * 2 { info[21] } else { 0 };
    ok.then(|| Footprint { now: info[18], peak: peak.max(info[18]), left })
}

#[link(name = "Metal", kind = "framework")]
unsafe extern "C" {
    fn MTLCreateSystemDefaultDevice() -> Id;
}

/// The bytes Metal holds for the app's buffers and textures (P301): the system device's
/// `currentAllocatedSize`, the device wgpu draws with, so the GPU's share of [`Footprint`]. None
/// without a device.
pub fn gpu_bytes() -> Option<u64> {
    static DEVICE: AtomicUsize = AtomicUsize::new(0);
    let mut device = DEVICE.load(Ordering::Relaxed) as Id;
    if device.is_null() {
        // SAFETY: a plain call; the device it returns is retained, and kept for the process
        device = unsafe { MTLCreateSystemDefaultDevice() };
        DEVICE.store(device as usize, Ordering::Relaxed);
    }
    (!device.is_null()).then(|| int(device, c"currentAllocatedSize") as u64)
}

/// The memory iOS counts against the app (its phys footprint) and what is left before iOS closes
/// it (opentennis B538), for the log.
pub fn memory() -> String {
    let f = footprint();
    // SAFETY: a plain query (iOS 13+)
    let left = f.map_or_else(|| unsafe { os_proc_available_memory() } as u64, |f| f.left);
    format!("memory {} MB, {} MB left before iOS closes the app", f.map_or(0, |f| f.now >> 20), left >> 20)
}

/// The device's model identifier (`iPhone16,1`), which the Auto video preset picks by (P223,
/// opentennis's P53).
pub fn model() -> Option<String> {
    let mut buf = [0u8; 64];
    let mut len = buf.len();
    // SAFETY: `buf` holds `len` bytes; sysctlbyname writes at most that and sets `len`
    let r = unsafe { libc::sysctlbyname(c"hw.machine".as_ptr(), buf.as_mut_ptr().cast(), &mut len, std::ptr::null_mut(), 0) };
    (r == 0).then(|| String::from_utf8_lossy(&buf[..len.min(buf.len())]).trim_end_matches('\0').to_string())
}

/// The device's memory in MB, 0 when it will not say.
pub fn memory_mb() -> u32 {
    let mut v = 0u64;
    let mut len = std::mem::size_of::<u64>();
    // SAFETY: as `model`, into a u64
    let r = unsafe { libc::sysctlbyname(c"hw.memsize".as_ptr(), (&mut v as *mut u64).cast(), &mut len, std::ptr::null_mut(), 0) };
    if r == 0 { (v >> 20) as u32 } else { 0 }
}

// ---- the window ----------------------------------------------------------------------------------

/// UIKit's `UIEdgeInsets`.
#[repr(C)]
#[derive(Clone, Copy)]
struct Insets {
    top: f64,
    left: f64,
    bottom: f64,
    right: f64,
}

fn view_of(window: &winit::window::Window) -> Option<(Id, Option<Id>)> {
    use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
    match window.window_handle().ok()?.as_raw() {
        RawWindowHandle::UiKit(h) => Some((h.ui_view.as_ptr(), h.ui_view_controller.map(|v| v.as_ptr()))),
        _ => None,
    }
}

/// The window's safe area, in its pixels: the left, top, right and bottom insets the notch or
/// Dynamic Island and the home indicator take. Main thread only (UIKit); zeros elsewhere.
pub fn safe_area(window: &winit::window::Window) -> [u32; 4] {
    let Some((view, _)) = view_of(window).filter(|_| main_thread()) else {
        return [0; 4];
    };
    // SAFETY: on the main thread; `view` is the window's live UIView; safeAreaInsets returns
    // UIEdgeInsets (four doubles, returned in registers on arm64) by value
    let i = unsafe {
        let f: extern "C" fn(Id, Id) -> Insets = std::mem::transmute(objc_msgSend as *const ());
        f(view, sel(c"safeAreaInsets"))
    };
    let scale = window.scale_factor();
    [i.left, i.top, i.right, i.bottom].map(|v| (v * scale).ceil().max(0.0) as u32)
}

/// Hold the window to `hold` (M144, B694): its view controller's orientations, and on iOS 16 and
/// later the call that makes UIKit turn to them now. Main thread only.
pub fn hold(window: &winit::window::Window, hold: crate::Hold) {
    use winit::platform::ios::{ValidOrientations, WindowExtIOS};
    window.set_valid_orientations(match hold {
        crate::Hold::Landscape => ValidOrientations::Landscape,
        crate::Hold::Locked => ValidOrientations::LandscapeRight,
    });
    if let Some((_, Some(vc))) = view_of(window).filter(|_| main_thread()) {
        let update = sel(c"setNeedsUpdateOfSupportedInterfaceOrientations");
        // SAFETY: on the main thread; the view controller lives as long as the window;
        // respondsToSelector: guards iOS 15, which lacks the call
        unsafe {
            let responds: extern "C" fn(Id, Id, Id) -> bool = std::mem::transmute(objc_msgSend as *const ());
            if responds(vc, sel(c"respondsToSelector:"), update) {
                let f: extern "C" fn(Id, Id) = std::mem::transmute(objc_msgSend as *const ());
                f(vc, update);
            }
        }
    }
}

/// Asks UIKit to read the window's deferred edges and home indicator again
/// (`setNeedsUpdateOf…`, as opentennis 6815b2ce after a turn), then says what the view controller
/// it reads them from reports: the window's root, or the child that one hands the question to.
/// Main thread only; `None` elsewhere or before the view is in a window.
pub fn defer_gestures(window: &winit::window::Window) -> Option<crate::Gestures> {
    let (view, Some(vc)) = view_of(window).filter(|_| main_thread())? else { return None };
    let root = get(get(view, c"window"), c"rootViewController");
    if root.is_null() {
        return None;
    }
    // SAFETY: on the main thread; `vc` and `root` are live view controllers; objc_msgSend cast to
    // each message's signature (no-argument void, BOOL and NSUInteger getters, respondsToSelector:)
    unsafe {
        let responds: extern "C" fn(Id, Id, Id) -> bool = std::mem::transmute(objc_msgSend as *const ());
        let void: extern "C" fn(Id, Id) = std::mem::transmute(objc_msgSend as *const ());
        for name in [c"setNeedsUpdateOfScreenEdgesDeferringSystemGestures", c"setNeedsUpdateOfHomeIndicatorAutoHidden"] {
            if responds(root, sel(c"respondsToSelector:"), sel(name)) {
                void(root, sel(name));
            }
        }
        let child = get(root, c"childViewControllerForScreenEdgesDeferringSystemGestures");
        let asked = if child.is_null() { root } else { child };
        let flag: extern "C" fn(Id, Id) -> bool = std::mem::transmute(objc_msgSend as *const ());
        Some(crate::Gestures {
            deferred: int(asked, c"preferredScreenEdgesDeferringSystemGestures") as usize,
            indicator_hidden: flag(asked, sel(c"prefersHomeIndicatorAutoHidden")),
            ours: asked == vc,
        })
    }
}

/// CoreMotion's `CMAcceleration`, in g along the device's axes (x right, y up the screen held upright).
#[repr(C)]
#[derive(Clone, Copy)]
struct Acceleration {
    x: f64,
    y: f64,
    _z: f64,
}

/// The motion manager, made on first use and kept for the process.
static MOTION: AtomicUsize = AtomicUsize::new(0);

/// What [`crate::Holder::step`] reads: UIDevice's orientation, and whether the accelerometer has the
/// phone sideways (`None` while it lies flat). Main thread only.
pub fn device_turn() -> (isize, Option<bool>) {
    if !main_thread() {
        return (0, None);
    }
    let device = get(class(c"UIDevice"), c"currentDevice");
    if MOTION.load(Ordering::Relaxed) == 0 {
        get(device, c"beginGeneratingDeviceOrientationNotifications");
        let m = get(get(class(c"CMMotionManager"), c"alloc"), c"init");
        get(m, c"startAccelerometerUpdates");
        MOTION.store(m as usize, Ordering::Relaxed);
    }
    let data = get(MOTION.load(Ordering::Relaxed) as Id, c"accelerometerData");
    let gravity = (!data.is_null())
        .then(|| {
            // SAFETY: objc_msgSend cast to `CMAcceleration (id, SEL)`, three doubles in registers
            unsafe {
                let f: extern "C" fn(Id, Id) -> Acceleration = std::mem::transmute(objc_msgSend as *const ());
                f(data, sel(c"acceleration"))
            }
        })
        .filter(|a| a.x.abs().max(a.y.abs()) > 0.5)
        .map(|a| a.x.abs() > a.y.abs());
    (int(device, c"orientation"), gravity)
}

// ---- pads ----------------------------------------------------------------------------------------

/// The extended gamepad's buttons, in the Gamepad API's standard mapping (the order the shell's web
/// pads come in, `web_host.rs`): A B X Y (Apple's bottom, right, left, top), the shoulders, the
/// triggers, options (select), menu (start), the stick clicks, the d-pad, home.
const BUTTONS: [&[&CStr]; 17] = [
    &[c"buttonA"],
    &[c"buttonB"],
    &[c"buttonX"],
    &[c"buttonY"],
    &[c"leftShoulder"],
    &[c"rightShoulder"],
    &[c"leftTrigger"],
    &[c"rightTrigger"],
    &[c"buttonOptions"],
    &[c"buttonMenu"],
    &[c"leftThumbstickButton"],
    &[c"rightThumbstickButton"],
    &[c"dpad", c"up"],
    &[c"dpad", c"down"],
    &[c"dpad", c"left"],
    &[c"dpad", c"right"],
    &[c"buttonHome"],
];
/// The sticks, standard mapping: left x, left y, right x, right y, y down.
const AXES: [&[&CStr]; 4] = [
    &[c"leftThumbstick", c"xAxis"],
    &[c"leftThumbstick", c"yAxis"],
    &[c"rightThumbstick", c"xAxis"],
    &[c"rightThumbstick", c"yAxis"],
];

/// One controller as it is now, in the Gamepad API's standard mapping.
#[derive(Clone, Debug)]
pub struct PadState {
    /// The controller object's address: the same for as long as it stays connected. A pad iOS lists
    /// again after a trip out of the app can be a new object, so a new address (P297).
    pub id: usize,
    pub name: String,
    pub buttons: [f32; 17],
    pub axes: [f32; 4],
}

/// Every connected GameController with an extended gamepad (any MFi, Xbox, PlayStation or Switch
/// pad). Any thread.
pub fn pads() -> Vec<PadState> {
    if class(c"GCController").is_null() {
        return Vec::new();
    }
    pool(|| {
        let list = get(class(c"GCController"), c"controllers");
        let n = int(list, c"count").max(0) as usize;
        let mut out = Vec::with_capacity(n);
        for i in 0..n {
            // SAFETY: objc_msgSend cast to `id (id, SEL, NSUInteger)`, `i` below the array's count
            let ctrl = unsafe {
                let f: extern "C" fn(Id, Id, usize) -> Id = std::mem::transmute(objc_msgSend as *const ());
                f(list, sel(c"objectAtIndex:"), i)
            };
            let pad = get(ctrl, c"extendedGamepad");
            if pad.is_null() {
                continue;
            }
            let element = |path: &[&CStr]| path.iter().fold(pad, |o, name| get(o, name));
            let mut state = PadState { id: ctrl as usize, name: text(get(ctrl, c"vendorName")), buttons: [0.0; 17], axes: [0.0; 4] };
            for (b, path) in state.buttons.iter_mut().zip(BUTTONS) {
                *b = float(element(path), c"value");
            }
            for (a, path) in state.axes.iter_mut().zip(AXES) {
                *a = float(element(path), c"value");
            }
            // GameController's y is up; the standard mapping's is down.
            state.axes[1] = -state.axes[1];
            state.axes[3] = -state.axes[3];
            if state.name.is_empty() {
                state.name = "Controller".into();
            }
            out.push(state);
        }
        out
    })
}

// ---- rumble -------------------------------------------------------------------------------------

unsafe extern "C" {
    static GCHapticsLocalityDefault: Id;
    static CHHapticEventTypeHapticContinuous: Id;
    static CHHapticEventParameterIDHapticIntensity: Id;
    fn AudioServicesPlaySystemSound(sound: u32);
}

/// AudioToolbox's `kSystemSoundID_Vibrate`: the phone's one buzz, for a phone CoreHaptics cannot drive.
const SYSTEM_SOUND_VIBRATE: u32 = 4095;

/// What a rumble shakes (P183 on the phone): a controller's own haptics, by its [`PadState::id`], or
/// the phone's (the touch pad's seat, which has no controller to shake).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Haptics {
    Controller(usize),
    Phone,
}

/// One ask: a continuous haptic event at `intensity` (0..=1) for `seconds`.
struct Ask {
    to: Haptics,
    intensity: f32,
    seconds: f64,
}

static ASKS: std::sync::OnceLock<std::sync::Mutex<std::sync::mpsc::Sender<Ask>>> = std::sync::OnceLock::new();

/// Rumble `to` at `intensity` (0..=1) for `seconds`. Any thread, and never waits: the ask goes to a
/// thread of its own, which makes, starts and keeps one CHHapticEngine per controller and one for
/// the phone — an engine's start can take a while, and a frame must not wait for it. A controller
/// with no haptics (or gone) shakes nothing; a phone CoreHaptics cannot drive buzzes the system's
/// vibrate, which has no level and no length.
pub fn rumble(to: Haptics, intensity: f32, seconds: f32) {
    if seconds <= 0.0 || intensity <= 0.0 {
        return;
    }
    let asks = ASKS.get_or_init(|| {
        let (tx, rx) = std::sync::mpsc::channel::<Ask>();
        let _ = std::thread::Builder::new().name("haptics".into()).spawn(move || {
            let mut engines = Engines::default();
            for ask in rx {
                pool(|| engines.play(ask));
            }
        });
        std::sync::Mutex::new(tx)
    });
    let ask = Ask { to, intensity: intensity.min(1.0), seconds: seconds as f64 };
    let _ = asks.lock().unwrap_or_else(|e| e.into_inner()).send(ask);
}

/// `[o retain]` / `[o release]`, nil-safe.
fn retain(o: Id) -> Id {
    get(o, c"retain")
}

fn release(o: Id) {
    get(o, c"release");
}

/// A BOOL message whose one argument is an `NSError **` (`startAndReturnError:`): nil for the
/// error, which nothing reads.
fn ok(o: Id, name: &CStr) -> bool {
    if o.is_null() {
        return false;
    }
    // SAFETY: objc_msgSend cast to `BOOL (id, SEL, NSError **)`
    unsafe {
        let f: extern "C" fn(Id, Id, *mut Id) -> bool = std::mem::transmute(objc_msgSend as *const ());
        f(o, sel(name), std::ptr::null_mut())
    }
}

/// `[list objectAtIndex:i]` for each of an NSArray's objects.
fn objects(list: Id) -> Vec<Id> {
    let n = int(list, c"count").max(0) as usize;
    (0..n)
        .map(|i| {
            // SAFETY: objc_msgSend cast to `id (id, SEL, NSUInteger)`, `i` below the array's count
            unsafe {
                let f: extern "C" fn(Id, Id, usize) -> Id = std::mem::transmute(objc_msgSend as *const ());
                f(list, sel(c"objectAtIndex:"), i)
            }
        })
        .collect()
}

/// One CHHapticEngine and the player it last started, both retained.
struct Engine {
    engine: Id,
    player: Id,
}

impl Engine {
    /// Start the engine — again: one stopped or reset (the app sent to the background, the haptic
    /// server restarted; its `stoppedHandler` / `resetHandler` would say so) plays nothing until it is
    /// started, and a start of a running one costs little — then one continuous event on it, at
    /// CHHapticTimeImmediate. The last ask's player is stopped first, so a new ask starts the count
    /// again as the original's does. Whether it played.
    fn play(&mut self, intensity: f32, seconds: f64) -> bool {
        if !ok(self.engine, c"startAndReturnError:") {
            return false;
        }
        // SAFETY: objc_msgSend cast to each message's signature as CoreHaptics' headers have it (the
        // parameter's value a float, the times NSTimeIntervals); each alloc'd object is released once
        // the next holds it, the arrays are autoreleased into the caller's pool, and the player is
        // kept until the next ask
        unsafe {
            let at: extern "C" fn(Id, Id, f64, *mut Id) -> bool = std::mem::transmute(objc_msgSend as *const ());
            if !self.player.is_null() {
                at(self.player, sel(c"stopAtTime:error:"), 0.0, std::ptr::null_mut());
                release(self.player);
                self.player = std::ptr::null_mut();
            }
            let array: extern "C" fn(Id, Id, Id) -> Id = std::mem::transmute(objc_msgSend as *const ());
            let new_param: extern "C" fn(Id, Id, Id, f32) -> Id = std::mem::transmute(objc_msgSend as *const ());
            let param = new_param(
                get(class(c"CHHapticEventParameter"), c"alloc"),
                sel(c"initWithParameterID:value:"),
                CHHapticEventParameterIDHapticIntensity,
                intensity,
            );
            let new_event: extern "C" fn(Id, Id, Id, Id, f64, f64) -> Id = std::mem::transmute(objc_msgSend as *const ());
            let event = new_event(
                get(class(c"CHHapticEvent"), c"alloc"),
                sel(c"initWithEventType:parameters:relativeTime:duration:"),
                CHHapticEventTypeHapticContinuous,
                array(class(c"NSArray"), sel(c"arrayWithObject:"), param),
                0.0,
                seconds,
            );
            release(param);
            let new_pattern: extern "C" fn(Id, Id, Id, Id, *mut Id) -> Id = std::mem::transmute(objc_msgSend as *const ());
            let pattern = new_pattern(
                get(class(c"CHHapticPattern"), c"alloc"),
                sel(c"initWithEvents:parameters:error:"),
                array(class(c"NSArray"), sel(c"arrayWithObject:"), event),
                get(class(c"NSArray"), c"array"),
                std::ptr::null_mut(),
            );
            release(event);
            if pattern.is_null() {
                return false;
            }
            let create: extern "C" fn(Id, Id, Id, *mut Id) -> Id = std::mem::transmute(objc_msgSend as *const ());
            self.player = retain(create(self.engine, sel(c"createPlayerWithPattern:error:"), pattern, std::ptr::null_mut()));
            release(pattern);
            !self.player.is_null() && at(self.player, sel(c"startAtTime:error:"), 0.0, std::ptr::null_mut())
        }
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        release(self.player);
        release(self.engine);
    }
}

/// The haptics thread's engines: the controllers' by id, and the phone's, which the phone may not
/// have (asked once).
#[derive(Default)]
struct Engines {
    controllers: Vec<(usize, Engine)>,
    phone: Option<Engine>,
    phone_cannot: bool,
}

impl Engines {
    /// One ask, on the engine kept for it; an engine that will not start or play is made again and
    /// tried once more, the next ask's restart for one the system stopped.
    fn play(&mut self, ask: Ask) {
        match ask.to {
            Haptics::Controller(id) => {
                // The controller object itself while it is connected; the engines of those that
                // are not are let go.
                let connected = objects(get(class(c"GCController"), c"controllers"));
                self.controllers.retain(|(c, _)| connected.iter().any(|o| *o as usize == *c));
                let Some(ctrl) = connected.into_iter().find(|o| *o as usize == id) else { return };
                for again in [false, true] {
                    if again {
                        self.controllers.retain(|(c, _)| *c != id);
                    }
                    if !self.controllers.iter().any(|(c, _)| *c == id) {
                        // GCDeviceHaptics (iOS 14): nil for a controller with no motors.
                        let haptics = get(ctrl, c"haptics");
                        if haptics.is_null() {
                            return;
                        }
                        // SAFETY: objc_msgSend cast to `id (id, SEL, GCHapticsLocality)`, the locality
                        // GameController's NSString constant; the engine comes back autoreleased
                        let engine = unsafe {
                            let f: extern "C" fn(Id, Id, Id) -> Id = std::mem::transmute(objc_msgSend as *const ());
                            f(haptics, sel(c"createEngineWithLocality:"), GCHapticsLocalityDefault)
                        };
                        if engine.is_null() {
                            return;
                        }
                        self.controllers.push((id, Engine { engine: retain(engine), player: std::ptr::null_mut() }));
                    }
                    let engine = &mut self.controllers.iter_mut().find(|(c, _)| *c == id).expect("kept").1;
                    if engine.play(ask.intensity, ask.seconds) {
                        return;
                    }
                }
            }
            Haptics::Phone => {
                for again in [false, true] {
                    if again {
                        self.phone = None;
                    }
                    if self.phone.is_none() && !self.phone_cannot {
                        self.phone = phone_engine();
                        self.phone_cannot = self.phone.is_none();
                    }
                    let Some(engine) = &mut self.phone else { break };
                    if engine.play(ask.intensity, ask.seconds) {
                        return;
                    }
                }
                // SAFETY: a plain C call, with AudioToolbox's vibrate id
                unsafe { AudioServicesPlaySystemSound(SYSTEM_SOUND_VIBRATE) };
            }
        }
    }
}

/// The phone's own CHHapticEngine, if its hardware has haptics (`capabilitiesForHardware`), playing
/// haptics only so it leaves the app's sound (its AudioQueue) be.
fn phone_engine() -> Option<Engine> {
    let caps = get(class(c"CHHapticEngine"), c"capabilitiesForHardware");
    if caps.is_null() {
        return None;
    }
    // SAFETY: objc_msgSend cast to `BOOL (id, SEL)`, then `id (id, SEL, NSError **)` for the
    // alloc/init (an engine already ours), then `void (id, SEL, BOOL)`
    unsafe {
        let supports: extern "C" fn(Id, Id) -> bool = std::mem::transmute(objc_msgSend as *const ());
        if !supports(caps, sel(c"supportsHaptics")) {
            return None;
        }
        let init: extern "C" fn(Id, Id, *mut Id) -> Id = std::mem::transmute(objc_msgSend as *const ());
        let engine = init(get(class(c"CHHapticEngine"), c"alloc"), sel(c"initAndReturnError:"), std::ptr::null_mut());
        if engine.is_null() {
            return None;
        }
        let set: extern "C" fn(Id, Id, bool) = std::mem::transmute(objc_msgSend as *const ());
        set(engine, sel(c"setPlaysHapticsOnly:"), true);
        Some(Engine { engine, player: std::ptr::null_mut() })
    }
}

// ---- sound ---------------------------------------------------------------------------------------

#[repr(C)]
struct StreamFormat {
    sample_rate: f64,
    format_id: u32,
    format_flags: u32,
    bytes_per_packet: u32,
    frames_per_packet: u32,
    bytes_per_frame: u32,
    channels_per_frame: u32,
    bits_per_channel: u32,
    reserved: u32,
}

#[repr(C)]
struct QueueBuffer {
    capacity: u32,
    data: *mut c_void,
    size: u32,
    user: *mut c_void,
    packet_capacity: u32,
    packets: *mut c_void,
    packet_count: u32,
}

type Queue = *mut c_void;
type Callback = extern "C" fn(*mut c_void, Queue, *mut QueueBuffer);

unsafe extern "C" {
    fn AudioQueueNewOutput(format: *const StreamFormat, callback: Callback, user: *mut c_void, run_loop: *mut c_void, mode: *const c_void, flags: u32, out: *mut Queue) -> i32;
    fn AudioQueueAllocateBuffer(queue: Queue, bytes: u32, out: *mut *mut QueueBuffer) -> i32;
    fn AudioQueueEnqueueBuffer(queue: Queue, buffer: *mut QueueBuffer, packets: u32, descriptions: *const c_void) -> i32;
    fn AudioQueueStart(queue: Queue, at: *const c_void) -> i32;
    fn AudioQueueDispose(queue: Queue, immediate: u8) -> i32;
}

/// What fills a buffer: interleaved stereo 16-bit samples, as many as the slice holds.
type Fill = Box<dyn FnMut(&mut [i16]) + Send>;

/// A buffer's frames: 1024 at 48 kHz is 21 ms, three of them queued.
const FRAMES: u32 = 1024;
const BUFFERS: usize = 3;

/// The sound going out: an AudioQueue on CoreAudio's own thread, asking `fill` for each buffer as the
/// last one plays. Dropping it stops the queue at once.
pub struct Sound {
    queue: Queue,
    fill: *mut Fill,
}

// SAFETY: the queue is CoreAudio's, callable from any thread; `fill` is only touched by the queue's
// own thread until the drop has disposed of the queue
unsafe impl Send for Sound {}

extern "C" fn refill(user: *mut c_void, queue: Queue, buffer: *mut QueueBuffer) {
    // SAFETY: `user` is the `Fill` `Sound::start` boxed, alive until the queue is disposed; `buffer`
    // is one of the queue's, `capacity` bytes of i16 samples
    unsafe {
        let fill = &mut *(user as *mut Fill);
        let b = &mut *buffer;
        let samples = std::slice::from_raw_parts_mut(b.data as *mut i16, b.capacity as usize / 2);
        fill(samples);
        b.size = b.capacity;
        AudioQueueEnqueueBuffer(queue, buffer, 0, std::ptr::null());
    }
}

impl Sound {
    /// Start playing `rate` Hz stereo out of `fill`.
    pub fn start(rate: u32, fill: Fill) -> Result<Sound, String> {
        let format = StreamFormat {
            sample_rate: rate as f64,
            format_id: u32::from_be_bytes(*b"lpcm"),
            // signed integer, packed
            format_flags: 4 | 8,
            bytes_per_packet: 4,
            frames_per_packet: 1,
            bytes_per_frame: 4,
            channels_per_frame: 2,
            bits_per_channel: 16,
            reserved: 0,
        };
        let fill = Box::into_raw(Box::new(fill));
        let mut queue: Queue = std::ptr::null_mut();
        // SAFETY: the format and out-pointer are ours; a null run loop is CoreAudio's own thread
        let status = unsafe { AudioQueueNewOutput(&format, refill, fill.cast(), std::ptr::null_mut(), std::ptr::null(), 0, &mut queue) };
        if status != 0 {
            // SAFETY: the box was never handed to a queue
            drop(unsafe { Box::from_raw(fill) });
            return Err(format!("no AudioQueue (OSStatus {status})"));
        }
        let sound = Sound { queue, fill };
        for _ in 0..BUFFERS {
            let mut buffer = std::ptr::null_mut();
            // SAFETY: the queue is live; each buffer is primed (filled and queued) before the start
            unsafe {
                if AudioQueueAllocateBuffer(queue, FRAMES * 4, &mut buffer) != 0 {
                    return Err("the AudioQueue gave no buffer".into());
                }
                refill(fill.cast(), queue, buffer);
            }
        }
        // SAFETY: the queue is live and primed
        let status = unsafe { AudioQueueStart(queue, std::ptr::null()) };
        if status != 0 {
            return Err(format!("the AudioQueue did not start (OSStatus {status})"));
        }
        Ok(sound)
    }
}

impl Drop for Sound {
    fn drop(&mut self) {
        // SAFETY: an immediate dispose stops the callbacks before it returns, so `fill` is ours again
        unsafe {
            AudioQueueDispose(self.queue, 1);
            drop(Box::from_raw(self.fill));
        }
    }
}

unsafe extern "C" {
    static _dispatch_main_q: c_void;
    fn dispatch_async_f(queue: *const c_void, ctx: *mut c_void, work: extern "C" fn(*mut c_void));
}

/// Opens `url` in Safari, or the app its scheme names (`UIApplication.openURL`, on the main queue: an
/// iPhone has no `xdg-open`), as opentennis's `open_url` (B501). Any thread.
pub fn open_url(url: &str) -> Result<(), String> {
    let url = std::ffi::CString::new(url).map_err(|e| e.to_string())?;
    let ctx = Box::into_raw(Box::new(url)).cast();
    // SAFETY: the main queue lives for the process; `open_on_main` takes the box back
    unsafe { dispatch_async_f(&raw const _dispatch_main_q, ctx, open_on_main) };
    Ok(())
}

extern "C" fn open_on_main(ctx: *mut c_void) {
    // SAFETY: `ctx` is the `Box<CString>` `open_url` leaked; objc_msgSend cast to the signatures
    // NSString, NSURL and UIApplication declare
    let url = unsafe { Box::from_raw(ctx.cast::<std::ffi::CString>()) };
    pool(|| unsafe {
        let with: extern "C" fn(Id, Id, *const std::ffi::c_char) -> Id = std::mem::transmute(objc_msgSend as *const ());
        let with_id: extern "C" fn(Id, Id, Id) -> Id = std::mem::transmute(objc_msgSend as *const ());
        let open: extern "C" fn(Id, Id, Id, Id, Id) = std::mem::transmute(objc_msgSend as *const ());
        let s = with(class(c"NSString"), sel(c"stringWithUTF8String:"), url.as_ptr());
        let u = with_id(class(c"NSURL"), sel(c"URLWithString:"), s);
        if u.is_null() {
            return eprintln!("opening {url:?}: not a URL");
        }
        let app = get(class(c"UIApplication"), c"sharedApplication");
        let options = get(class(c"NSDictionary"), c"dictionary");
        open(app, sel(c"openURL:options:completionHandler:"), u, options, std::ptr::null_mut());
    });
}

/// Auto-lock off while `on`, back to the player's setting after (F83,
/// `UIApplication.isIdleTimerDisabled`, on the main queue in the order asked). Any thread.
pub fn keep_awake(on: bool) {
    let ctx = usize::from(on) as *mut c_void;
    // SAFETY: the main queue lives for the process; `ctx` is the flag itself, never read through
    unsafe { dispatch_async_f(&raw const _dispatch_main_q, ctx, keep_awake_on_main) };
}

extern "C" fn keep_awake_on_main(on: *mut c_void) {
    // SAFETY: on the main thread; objc_msgSend cast to `setIdleTimerDisabled:`'s signature
    pool(|| unsafe {
        let set: extern "C" fn(Id, Id, bool) = std::mem::transmute(objc_msgSend as *const ());
        set(get(class(c"UIApplication"), c"sharedApplication"), sel(c"setIdleTimerDisabled:"), !on.is_null());
    });
}

/// The on-screen pad's tick (F108a), as opentennis's `haptic`: a light `UIImpactFeedbackGenerator`
/// impact, full for a press, half for the stick reaching its edge (`edge`). On the main queue. Any
/// thread.
pub fn haptic(edge: bool) {
    let ctx = usize::from(edge) as *mut c_void;
    // SAFETY: the main queue lives for the process; `ctx` is the flag itself, never read through
    unsafe { dispatch_async_f(&raw const _dispatch_main_q, ctx, haptic_on_main) };
}

extern "C" fn haptic_on_main(edge: *mut c_void) {
    use std::sync::atomic::AtomicPtr;
    // one generator, made on first use and kept (main thread only)
    static GENERATOR: AtomicPtr<c_void> = AtomicPtr::new(std::ptr::null_mut());
    // SAFETY: on the main thread; objc_msgSend cast to `initWithStyle:`'s and
    // `impactOccurredWithIntensity:`'s signatures; the generator kept retained for the process
    pool(|| unsafe {
        let with_style: extern "C" fn(Id, Id, isize) -> Id = std::mem::transmute(objc_msgSend as *const ());
        let impact: extern "C" fn(Id, Id, f64) = std::mem::transmute(objc_msgSend as *const ());
        let mut g = GENERATOR.load(Ordering::Relaxed);
        if g.is_null() {
            let generator = class(c"UIImpactFeedbackGenerator");
            if generator.is_null() {
                return;
            }
            // UIImpactFeedbackStyleLight
            g = with_style(get(generator, c"alloc"), sel(c"initWithStyle:"), 0);
            GENERATOR.store(g, Ordering::Relaxed);
        }
        if !g.is_null() {
            impact(g, sel(c"impactOccurredWithIntensity:"), if edge.is_null() { 1.0 } else { 0.5 });
        }
    });
}

// ---- the audio session (P296) ---------------------------------------------------------------------

#[link(name = "AVFAudio", kind = "framework")]
unsafe extern "C" {
    static AVAudioSessionCategoryPlayback: Id;
    static AVAudioSessionInterruptionNotification: Id;
    static AVAudioSessionInterruptionTypeKey: Id;
    static AVAudioSessionMediaServicesWereResetNotification: Id;
    static AVAudioSessionSilenceSecondaryAudioHintNotification: Id;
    static AVAudioSessionSilenceSecondaryAudioHintTypeKey: Id;
}

/// The session as its notices leave it: [`other_audio`] and [`audio_restarts`] read it.
static SESSION: std::sync::Mutex<crate::session::Session> = std::sync::Mutex::new(crate::session::Session::START);

fn hear(event: crate::session::Event) {
    SESSION.lock().unwrap_or_else(|e| e.into_inner()).on(event);
}

fn audio_session() -> Id {
    get(class(c"AVAudioSession"), c"sharedInstance")
}

/// `secondaryAudioShouldBeSilencedHint`: another app (one that does not mix) is playing. Only its
/// `false` is taken (P376): it read `true` with nothing playing.
fn other_audio_hint() -> bool {
    let s = audio_session();
    let hint = flag(s, c"secondaryAudioShouldBeSilencedHint");
    // for the log: whether `isOtherAudioPlaying` agrees, to tell on the phone which read is wrong
    eprintln!("audio: read hint {hint}, other audio playing {}", flag(s, c"isOtherAudioPlaying"));
    hint
}

/// Playback, mixing with others ([`crate::session`]), and the category and options read back, for
/// the log: what the session holds now.
fn set_category() -> String {
    set_category_with(crate::session::OPTIONS)
}

/// Playback with `options`, and the category and options read back, for the log.
fn set_category_with(options: usize) -> String {
    pool(|| {
        let s = audio_session();
        // SAFETY: objc_msgSend cast to `BOOL (id, SEL, NSString *, NSUInteger, NSError **)`, as
        // AVAudioSession declares `setCategory:withOptions:error:`; the category is AVFAudio's constant
        let ok = unsafe {
            let set: extern "C" fn(Id, Id, Id, usize, *mut Id) -> bool = std::mem::transmute(objc_msgSend as *const ());
            set(s, sel(c"setCategory:withOptions:error:"), AVAudioSessionCategoryPlayback, options, std::ptr::null_mut())
        };
        let category = text(get(s, c"category"));
        let got = int(s, c"categoryOptions") as usize;
        let held = category == crate::session::CATEGORY && got == options;
        format!(
            "{}{category} with options {got:#x}{}",
            if ok { "" } else { "setting the category failed; " },
            if held { "" } else { " (not the Playback, MixWithOthers asked for)" }
        )
    })
}

/// `setActive:YES`, and the secondary-audio hint read again: it is not sent to an app that was not
/// active when it changed.
pub fn activate_audio() -> bool {
    let ok = pool(|| {
        // SAFETY: objc_msgSend cast to `BOOL (id, SEL, BOOL, NSError **)`, AVAudioSession's `setActive:error:`
        unsafe {
            let set: extern "C" fn(Id, Id, bool, *mut Id) -> bool = std::mem::transmute(objc_msgSend as *const ());
            set(audio_session(), sel(c"setActive:error:"), true, std::ptr::null_mut())
        }
    });
    hear(crate::session::Event::HintRead(pool(other_audio_hint)));
    ok
}

/// The player took the music back from another app (P339): the session made active without mixing,
/// which interrupts the other app and so stops its music, then mixing again, so apps that start
/// sound later play beside ours. Its line for the log. Not on the audio render thread.
pub fn take_over_audio() -> String {
    let alone = set_category_with(crate::session::TAKE_OVER_OPTIONS);
    let active = activate_audio();
    let back = set_category();
    hear(crate::session::Event::TookOver);
    format!("took the music back: {alone}, {}; then {back}", if active { "active" } else { "not made active" })
}

/// Another app's music is playing: the game's music is to be silent, the rest of its sound not. Any thread.
pub fn other_audio() -> bool {
    SESSION.lock().unwrap_or_else(|e| e.into_inner()).other_audio
}

/// How many times the sound's output is to have been started again (an interruption over, the app
/// back): the output starts a new one, after [`activate_audio`], each time this moves. Any thread.
pub fn audio_restarts() -> usize {
    SESSION.lock().unwrap_or_else(|e| e.into_inner()).restarts
}

/// A notice's `userInfo[key]` as an `NSUInteger`; `None` when it is not there.
fn info_number(note: Id, key: Id) -> Option<usize> {
    let info = get(note, c"userInfo");
    if info.is_null() {
        return None;
    }
    // SAFETY: objc_msgSend cast to `id (id, SEL, id)`, NSDictionary's `objectForKey:`
    let n = unsafe {
        let at: extern "C" fn(Id, Id, Id) -> Id = std::mem::transmute(objc_msgSend as *const ());
        at(info, sel(c"objectForKey:"), key)
    };
    (!n.is_null()).then(|| int(n, c"unsignedIntegerValue") as usize)
}

/// The audio block's body, on the main queue: each notice into [`SESSION`], and into the log.
extern "C" fn on_audio(_: *const Block, note: Id) {
    use crate::session::Event;
    pool(|| {
        let name = text(get(note, c"name"));
        // SAFETY: AVFAudio's constants, NSStrings for the life of the process
        let (interruption, reset, hint, interruption_key, hint_key) = unsafe {
            (
                text(AVAudioSessionInterruptionNotification),
                text(AVAudioSessionMediaServicesWereResetNotification),
                text(AVAudioSessionSilenceSecondaryAudioHintNotification),
                AVAudioSessionInterruptionTypeKey,
                AVAudioSessionSilenceSecondaryAudioHintTypeKey,
            )
        };
        let event = if name == interruption {
            // AVAudioSessionInterruptionTypeBegan is 1, Ended 0
            match info_number(note, interruption_key) {
                Some(1) => Event::InterruptionBegan,
                _ => Event::InterruptionEnded,
            }
        } else if name == hint {
            // AVAudioSessionSilenceSecondaryAudioHintTypeBegin is 1, End 0
            Event::OtherAudio(info_number(note, hint_key) == Some(1))
        } else if name == reset {
            // every audio object is new: the category is set again before the output restarts
            eprintln!("audio: {}", set_category());
            Event::ServicesReset
        } else if name == "UIApplicationDidEnterBackgroundNotification" {
            Event::Background
        } else {
            hear(Event::HintRead(other_audio_hint()));
            Event::Active
        };
        hear(event);
        let s = *SESSION.lock().unwrap_or_else(|e| e.into_inner());
        eprintln!("audio: {name} ({event:?}): other audio {}, restart {}", s.other_audio, s.restarts);
    });
}

/// The audio session at launch (P296): Playback, so the game sounds with the ring/silent switch on,
/// mixing with others, so another app's music plays along rather than interrupting ours (iOS's
/// default, SoloAmbient, let it stop our session, and nothing started it again). Watches the
/// interruptions, the secondary-audio hint, a media-services reset and the app going away and
/// coming back, for the life of the process. Before the sound starts; call once. Returns the log's line.
pub fn start_audio_session() -> String {
    let line = set_category();
    let active = activate_audio();
    let descriptor = Box::leak(Box::new(BlockDescriptor { reserved: 0, size: std::mem::size_of::<Block>() }));
    let block: &'static Block = Box::leak(Box::new(Block {
        // only the address of the runtime's global block class
        isa: &raw const _NSConcreteGlobalBlock,
        flags: BLOCK_IS_GLOBAL,
        reserved: 0,
        invoke: on_audio,
        descriptor,
    }));
    pool(|| {
        let center = get(class(c"NSNotificationCenter"), c"defaultCenter");
        let main = get(class(c"NSOperationQueue"), c"mainQueue");
        let string = |name: &CStr| {
            // SAFETY: objc_msgSend cast to `id (id, SEL, const char *)`, NSString's `stringWithUTF8String:`
            unsafe {
                let f: extern "C" fn(Id, Id, *const std::ffi::c_char) -> Id = std::mem::transmute(objc_msgSend as *const ());
                f(class(c"NSString"), sel(c"stringWithUTF8String:"), name.as_ptr())
            }
        };
        // SAFETY: AVFAudio's constants, NSStrings for the life of the process
        let names = unsafe {
            [
                AVAudioSessionInterruptionNotification,
                AVAudioSessionSilenceSecondaryAudioHintNotification,
                AVAudioSessionMediaServicesWereResetNotification,
                string(c"UIApplicationDidEnterBackgroundNotification"),
                string(c"UIApplicationDidBecomeActiveNotification"),
            ]
        };
        for ns in names {
            // SAFETY: as in `watch_focus`: NSNotificationCenter's `addObserverForName:object:queue:usingBlock:`;
            // the block lives for the process
            let observer = unsafe {
                let add: extern "C" fn(Id, Id, Id, Id, Id, *const Block) -> Id = std::mem::transmute(objc_msgSend as *const ());
                add(center, sel(c"addObserverForName:object:queue:usingBlock:"), ns, std::ptr::null_mut(), main, block)
            };
            retain(observer);
        }
    });
    format!("{line}, {}, other audio {}", if active { "active" } else { "not made active" }, other_audio())
}

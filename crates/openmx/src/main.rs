//! **openmx** — the playable shell: a window, a real pad, and the freeride area to ride it in.
//!
//! ```sh
//! cargo run --release -p openmx                    # the front end: pick a track and ride it
//! cargo run --release -p openmx -- --track free06  # straight onto a track, no menu
//! cargo run --release -p openmx -- --ride --seconds 60   # ride for a minute and quit
//! cargo run --release -p openmx -- --pad /dev/input/js1 --size 512x384 --scale 2
//! cargo run --release -p openmx -- --record context/tapes/spin.tape   # write the pad down
//! cargo run --release -p openmx -- --play context/tapes/spin.tape     # and ride it back
//! ```
//!
//! No emulator, no fixture. Everything it shows is read at runtime from the user's own disc — the ISO
//! named in `kit.toml`, the track's `.res`, its scene, its terrain, the models the scene places and
//! their textures, and the menus' art — and nothing is written anywhere except the one frame `--shot`
//! asks for, which goes under `context/` and is not committed, and the front end's two settings
//! files beside the disc.
//!
//! # The front end
//!
//! With no flag that picks a ride (`--track`, `--play`, `--record`, `--moment`, `--vehicle`, `--phy`, `--set`, `--garage`,
//! any `--trace`, `--players`, `--headless`, `--frames`, or `--ride`) the shell opens on its main menu ([`menu`], P36): Free Ride and its
//! track pick, the Garage (P37: every seat's bike, set and rider), Settings with the rider's name on an on-screen keyboard, the overlay, wrecks and each
//! seat's controls (P81), and Quit. Start or Escape in a ride opens the pause — Resume, Restart, Settings,
//! Main Menu, Quit — in place of the plain freeze Start is without the front end. `--menu` asks for
//! the front end whatever else is given, and `--screen NAME` opens it on one screen, or on one of
//! Settings' or the Garage's tabs by its name (`display`, `gear`; P123), which is how a
//! `--shot` of each is taken. The settings are kept in `settings.txt` and `controls.txt` beside the
//! disc; a flag given on the command line wins over the file for the session.
//!
//! The main menu has a press-start splash before it (P46): whichever device presses Cross or Start
//! (Enter or Space on the keyboard) is Player 1, the one device that drives the menus — with the
//! keyboard, which always may — and the first seat; an idle or virtual pad moves nothing. Circle or
//! Escape there asks to quit, Back on the main menu goes back to it, and so does 1P's pad being
//! pulled out.
//!
//! # What is the port and what is the shell
//!
//! The shell is the thin part. Each piece of the frame below is a proved port, and this file only wires
//! them together in the order the game's own loop uses:
//!
//! * **The pad** is I1 and I2: the host's joystick and keyboard are folded into a DualShock 2 report
//!   ([`pad`]), and the report is read by [`game_sim::input::Manager`] — the game's own poll, dead zone
//!   and press/release edges.
//! * **The frame** is S1: [`game_sim::tick::Engine`] is handed the Timer 0 a PS2 holding 30 fps reads
//!   ([`pace`], P52), and it hands the simulation the same thirty-frame averaged, 30 fps clamped `dt`
//!   the original does. The ticks run 30 a second on the wall clock whatever the picture's rate: a
//!   slow picture runs several before it is drawn, a fast one draws several between two, blended
//!   between them on the drawing side only.
//! * **The place** is D6: the spawn, the start direction and the terrain come out of `free06`'s own
//!   `.scn` and `.ps2.trn`, through the ported scene reader and the ported height-and-surface query.
//! * **The ride** is P2: [`game_sim::ride::Ride`] is the bike, stepped by the ported ground step with
//!   the suspension, the tires, the rigid body, the air state and the collision sweep behind it, on the
//!   parameters the bike's own `.phy` carries. The ground it asks about and the props it runs into are
//!   [`game_sim::world::Place`] — D6's terrain query and S4's sweep over the scene's own collision
//!   placements. Nothing in this file moves the bike.
//! * **The rider** is P3: [`game_sim::rider::Rider`] puts S11's trick machine, S10's airborne wreck
//!   test and S5's ride state machine on top of that bike, in the order the original's ridden actor
//!   runs them. The 24 stunts a gesture can name are the disc's own, read out of `appstart.res`'s
//!   `stunts.ini` by the ported table reader, and the limits a landing is judged against come off the
//!   same `.phy` as the ride. Nothing in this file decides a trick or a wreck either.
//! * **The picture** is V1: the scene's props, the bike and the parts its `.sub` bolts on, lit and
//!   fogged by the scene's own values, through the port's rasteriser, with the follow camera S7 ported
//!   reading the track's own `cpresets.ini`.
//! * **The body on the bike** is V4, V5, V7 and V8: the rider's own archive, the clips it carries,
//!   and the skeleton they pose — driven by the one animation driver the simulation already runs
//!   inside the rider's frame ([`game_sim::rider::Rider::animation`]), so the stunt the bike is
//!   doing and the stunt the body is doing are the same selection. The body is skinned every frame
//!   and drawn at the bike's transform; the clips put it on the bike themselves.
//!
//! What is **not** a port, and is marked as such where it happens: the bilinear blend inside a terrain
//! cell ([`ground`]), the host-float arithmetic of the camera-to-rasteriser hand-off, and this file's
//! own choice of which pad control means what.
//!
//! # The controls
//!
//! Cross is the throttle and Square the brake (switches on the bike, as the original's are: any press
//! is the whole lever, P77), L2 is the
//! clutch and R2 the front brake on its own, and the left stick steers and leans. The right stick
//! turns the camera round the rider, the original's look-around, and with L3 held moves it in and out
//! (P114); clicking it (R3) puts the camera back where its preset has it, which is the port's own —
//! the original binds R3 to nothing it reads. Reverse is the original's: gas and brake together below
//! 5 ft/s, under either layout (`game_sim::ride::Controls::reverse_rule`, P72); at speed the two
//! together are the brake, and the rider backing up plays the reverse pair.
//!
//! A **trick** is a gesture: hold one, two or three of Circle, Triangle and R1 — which is what names
//! one of the six groups — and push the d-pad in one of four directions, which names one of the 24
//! stunts the rider carries. The d-pad still preloads, and a gesture only counts in the air. Hold the
//! buttons past the stunt's hold time and the rider holds the pose; let go and it runs to its end.
//! Land with one still running and the rider comes off.
//!
//! **L1 and R1 together** put the bike back — on the start line while riding, where the wreck came to
//! rest while down — on the press of whichever goes down second. That chord is the original's own (P20),
//! read off its binding table, and R1 is the third trick button there as well as here.
//! It is how a rider who is stuck gets going again. A wreck no longer needs it: the bike tumbles, the rider comes off it and
//! the ride comes back up on its own, on the wreck's own two files (S26). Start freezes and
//! unfreezes the ride, L1 cycles the track's own camera presets the way the original's next-camera routine
//! does (`--camera` picks the one to start on, by name), and Escape
//! or closing the window quits. The same controls are on the keyboard for a machine with no pad:
//! X/Space, Z, the arrow keys, C/V/D for the three trick buttons, A+D for the reset, Return.
//!
//! **Those are the original's controls**, and since P40 they are a setting: the default is a new
//! layout with R2 the gas and L2 the brake, each on its trigger's travel, Select the camera, and Cross
//! and Square kept free for later, L1 the clutch as in the original's, and the L1+R1 reset pressed
//! together so a clutch held into a trick on R1 is not one (P67). Each seat picks one (`--controls
//! new|original`, or one per seat, and the front end's Controls screen). The new one is a remap of the pad's report in [`pad`]
//! ([`pad::Scheme::ride`]) before the engine's pad port sees it, so the simulation still reads the
//! original's controls, a tape holds what it read, and under the original's every replay is as it was.
//!
//! **The bike's throttle is a switch** (P77): the original's bike takes any strength of its gas, brake
//! and clutch commands as 1.0, and its limiter walks the lever up at the bike's rate, so under either
//! layout a part-pressed Cross or R2 is the whole throttle. **The biplane's throttle is a pressure**,
//! because the game reads Cross from its pressure byte there: part throttle is a fraction of that
//! byte. What has to be arranged is a host that can *ask* for a fraction (P9, [`pad`]) — almost no pad
//! sold since the DualShock 2 reports a face button as anything but a bit. So: `--pad-pressure` says
//! which joystick axes a device publishes its buttons' own pressures on, where it publishes them;
//! `--throttle r2` rides gas on a trigger instead, which is travel every pad has, giving up that
//! trigger's own control for the session; and the keyboard's throttle key ramps open over a third of
//! a second rather than stepping, so a stab is part throttle on a machine with no pad at all.
//!
//! Over each view is the ride HUD ([`ride_hud`], P121): the original's pieces at the original's
//! places — score, trick pop-up, speedometer, radar with every other rider on it — redrawn as vector
//! shapes and our own type, sharp at any size, many of them laid out by [`overlay`]'s (V26) reading
//! of the disc. The original's own HUD and the debug HUD are gone (P170): `--overlay original`,
//! `--overlay debug` and `--hud` are refused. `--overlay none`, or the front end's setting, draws
//! none. The speed is its digital readout unless
//! `--speedometer analog` or the Settings' Speedometer row asks for its dial (V42). `--minimap off` or the
//! Settings' Minimap row drops its radar, and `--hud-scale` or the HUD scale row sizes every part of
//! the HUD about its own corner (V52).
//!
//! **M** swaps between the bike and the track's biplane, as does the pause's "Switch To Machine" for
//! the player who opened it, and `--vehicle biplane` or the ride setup's machine pick starts in the
//! plane ([`vehicle`], P19, P41) — online too, every seat in its own bay at tick 0 on every machine
//! (N18). The switch is the port's own (P102): the machine taken is spawned
//! where the player is — a plane landed on its wheels where the bike was, a bike upright on the
//! ground under the plane — and the machine left goes, not drawn and not stepped; a plane nobody has
//! taken stands parked in its bay. The plane has its own camera file. A tape writes the switch down
//! at its tick (`switch <frame> <machine>`) and rides it there again. With the plane up it flies (P31): its own simulation steps every frame on the seat's
//! pad, the model is drawn at its body's pose with the prop at the engine's angle, the plane's camera
//! follows it, and the overlay shows its throttle and airspeed. It flies over the terrain's
//! heightfield alone — the props are not in its world, because the original's contact search is not
//! ported — so it wrecks only off the map's edge, never on a hard landing or a tree.
//!
//! # Tapes
//!
//! `--record FILE` writes down the pad of every frame the simulation ran — the reports as the pad
//! library left them and the `dt` that frame was handed — and `--play FILE` rides one back instead of
//! reading the pad at all, at the tape's own frame lengths, and quits when it runs out. The file is
//! I3's [`game_sim::replay::PadTape`], so a tape of this shell, a tape read off a capture of the
//! original ([`game_sim::replay::PadTape::from_capture`]) and a tape of a human's PCSX2 recording
//! ([`game_sim::replay::PadTape::from_p2m2`]) are the same kind of file and all three ride here —
//! `--play` reads a `.p2m2` as the tape it is, so `--play a.p2m2 --phase second --record a.tape`
//! turns a human's minute on the original into a tape of this port's own kind by riding it.
//!
//! What it buys: a control complaint stops being a story. "It spins out after ten seconds" becomes a
//! file somebody else can ride, and a physics change can be tried against the same input twice. A
//! played session is a function of its tape — the pad and the frame length both come off it, and
//! nothing else in the frame reaches the simulation — so `--play t --record t2` writes `t2` identical
//! to `t`, and that is the check that the two halves agree.
//!
//! A tape holds values read out of the game, so it is game data: write it under `context/`, which is
//! git-ignored, and never into the repository.
//!
//! Which host button is which is this file's and [`game_sim::ride::Controls::from_pad`]'s own choice
//! and not the disc's — the original's binding table is in its front end and is not ported. What *is*
//! the disc's is the order of the three trick buttons, because that order is what numbers the six
//! groups and so which stunt a gesture names.

// The Android app's one exception (P308): `android.rs`'s `android_main`, the symbol the
// NativeActivity looks up by name, which `#[unsafe(no_mangle)]` makes. Every JNI call is in
// `openmx-android`. And everywhere else (P312) `dev_env`'s removing of the developers' variables,
// which edition 2024 marks unsafe.
#![deny(unsafe_code)]

// `println!` and `eprintln!` with the home folder shortened (B168): ahead of the modules, which all print with them.
#[macro_use]
pub(crate) mod home_path;

// The shell's modules, crate-visible: the browser's build (P196, `web.rs`) mounts this file as a module of
// its own and takes them up to its root, where their `crate::` paths look for them.
macro_rules! modules {
    ($($(#[$m:meta])* mod $name:ident;)*) => { $($(#[$m])* pub(crate) mod $name;)* };
}
modules! {
mod audio;
mod aspect;
mod chase;
// The clock, the threads and the shell's files, which the browser has its own of (P196).
mod clock;
mod files;
mod thread;
// The fixed update on a thread of its own (N23a).
mod sim_thread;
// Whether the mouse cursor is drawn over the window (P167).
mod cursor;
// The riders' names and numbers on their jerseys and plates (P86).
mod dress;
// The browser's GPU window is the page's canvas (P48).
#[cfg_attr(target_arch = "wasm32", path = "web_gpu.rs")]
#[cfg_attr(target_os = "ios", path = "ios_gpu.rs")]
#[cfg_attr(target_os = "android", path = "android_gpu.rs")]
mod gpuwin;
// winit's keys by the shell's numbers, on every desktop (B170).
#[cfg(not(any(target_arch = "wasm32", target_os = "ios", target_os = "android")))]
mod key_codes;
// The iPhone app (P200).
#[cfg(target_os = "ios")]
mod ios;
// The Android app (P308).
#[cfg(target_os = "android")]
mod android;
// The Mac app's log when it is opened from the Finder (P351).
#[cfg(target_os = "macos")]
mod mac_log;
// The Windows build's, with the log file's turn and its first line, which the Mac app takes too (F125).
#[cfg(any(windows, target_os = "macos", all(test, not(target_arch = "wasm32"))))]
mod win_log;
mod ground;
mod hud;
// What the CPU still draws over the GPU's picture (P44), as patches.
mod loading;
mod lobby;
mod lobby_ride;
// The join screen (P38's rules), which the front end's local game seats its players through (P43).
mod join;
mod menu;
// The mod store (P198): Browse and Install from the public dataset.
mod modstore;
mod moment;
mod net;
mod online;
mod online_fliers;
mod online_quads;
mod peer_looks;
mod garage_view;
// The original's own HUD (V26) is drawn by none of the shell since P170, which took it off the
// menu; its drawing stays, held by tests/overlay.rs, beside the layouts and readings the ride HUD
// takes from it.
#[allow(dead_code)]
mod overlay;
mod pace;
mod pad;
// A desktop build a player can start (P190): the disc from the command line, kit.toml, the path
// remembered or a picker, and the per-user data folder.
#[cfg(not(target_arch = "wasm32"))]
mod player;
// The menu's own disc browser (P220), for a player's start with no dialog program and no terminal.
#[cfg(not(target_arch = "wasm32"))]
// Android picks its disc with the system's picker (`android.rs`).
#[cfg_attr(target_os = "android", allow(dead_code))]
mod disc_browser;
mod particles;
mod plane_draw;
mod kiowa_draw;
mod car_draw;
mod quad_draw;
mod mxvatv_car_draw;
mod perf;
mod portal;
mod ride_hud;
mod race_map;
mod race_start;
mod camera_flashes;
// N8: the one-seat online ride against the offline one, tick for tick.
#[cfg(test)]
mod same_ride;
// P298: the app going away (iOS's background) and coming back.
mod away;
// The desktop updater (P191): a newer release found, downloaded, checked and swapped in.
#[cfg(not(target_arch = "wasm32"))]
mod update;
// F83: the phone's auto-lock off while anything downloads.
mod keep_awake;
// B84: started by Steam on Wayland, the window opens on XWayland so Steam applies its controller layout.
#[cfg(target_os = "linux")]
mod steam_window;
// F84: a phone's menus at a low frame rate while nothing moves.
mod menu_rate;
mod saved_markers;
// P349: a free ride's progression kept per track, which opens its start zones.
mod track_progress;
// MD10: `--shot-pose`, the first view's camera held where the accuracy harness asks.
mod shot_pose;
mod split;
mod disc_worlds;
mod stages;
mod tire_tracks;
mod weather;
mod textures;
mod track_mods;
mod track_previews;
mod trick_packs;
mod trick_view;
mod machine_packs;
mod mod_kinds;
mod music_packs;
mod worlds;
mod world_dress;
// B140: free06 as a world's map against free06 alone, drawn on the GPU.
#[cfg(test)]
mod world_disc_paint_tests;
mod paint_stream;
mod phy_editor;
mod photo;
// The garage (P37). Its screen hangs off the front end (P36), which is not in this tree yet; until it
// is, the `.phy` lookup is the only part of it the shell calls.
#[allow(dead_code)]
mod roster;
mod screen;
mod touch_pad;
mod vehicle;
mod flier_refit;
mod window;
}
// The phone's pads and touch pad, for the pad layer: the iPhone's or the Android phone's.
#[cfg(target_os = "ios")]
use ios as phone;
#[cfg(target_os = "android")]
use android as phone;

use std::sync::Arc;
use std::time::Duration;

use clock::Instant;

use game_render::biplane::{self, Biplane};
use game_render::kiowa::{Kiowa, Rotor};
use game_render::chassis::{grips as chassis_grips, placed as chassis_at, wrecked as chassis_wrecked};
use game_render::disc::{Disc, Res};
use game_render::mat::{M4, V3, v3};
use game_render::raster::Frame;
use game_render::rider::{Body, Sex, Skeleton, anchors_of};
use game_render::scene::Vehicle;
use game_render::vehicle::{Chassis, Drive, params as vehicle_params};
use game_render::gpu::{Actor, Renderer, Scene3, Target, View, wgpu};
use game_render::world::{Assets, Camera, Graphics, Lighting, draw_scene};
use game_render::{ini, png, scene as view};
use game_sim::biplane::Area;
use game_sim::camera::{Preset, Race, Ridden, Switches};
use game_sim::flight::Flight;
use game_sim::input::{Control, PADS, Report};
use game_sim::markers::{self, Spot};
use game_sim::phy::{self, Phy};
use game_sim::replay::{Head, PadTape, Recorder, TickPhase};
use game_sim::ride::{self, Controls};
use game_sim::rider::{self, Rider};
use game_sim::rng::Rng;
use game_sim::state::Phase;
use game_sim::tick::{Engine, Game, Outcome};
use game_sim::trick::{Set, Stunts};
use game_sim::tiles::Land;
use game_sim::world::Place;
use game_sim::{Input, Sim, track, world as sim_world};
use ps2_float::{F, Vf};

use ground::Ground;
use menu::{Act, Art, Dev, Menu, Reader, Readers};
use stages::Stages;
use moment::{Moment, Shot};
use pad::{Bindings, Device, Pads, PlaneScheme, SEATS, Scheme, SeatInput, Seats, Throttle, Wiring};

// `controls.txt` holds a layout for every seat the pad layer has.
const _: () = assert!(menu::SEATS == SEATS);
use perf::Stage;
use split::{Layout, Split};
use vehicle::{Garage, Kind, Lot, Machine, Plane};
use screen::{Backend, Screen};
use window::key;
use aspect::{Aspect, Display};

/// The game's own frame rate. The simulation is not fixed to it — it is handed the wall clock's own
/// delta — but this is the rate the loop aims at, and the rate the original's video mode flips at.
const FRAME: Duration = Duration::from_nanos(1_000_000_000 / 60);
/// The PS2's own frame, which `--size 640x448` asks for and which a drawing with no window to fit
/// (`--moment`) is made at.
const PS2_FRAME: (usize, usize) = (640, 448);

/// How long a world's piece takes to fade in over its stand-in when it streams in mid-ride, and out
/// when it is let go (V92), in seconds.
const GROUND_FADE: f32 = 1.0;

/// How far before a world's dressing reach its props and plants fade out to nothing (V92), in feet.
const PROP_FADE_BAND: f32 = 1500.0;

/// The near clip plane the frame is drawn with, in feet, and the number the follow camera is handed
/// as its distance floor, because the original's call site hands its camera the near plane of the
/// viewport it is drawing into — one field, read by the projection and by the camera alike.
///
/// This is the disc's own number: the engine's viewport constructor puts a foot there and the race's
/// viewport setup overwrites it with 2.4 for all three of its layouts, full screen and both splits.
/// So the shell hands the camera 2.4 and draws with 2.4, which is what the original does.
///
/// It is also the one number in the picture that the camera class the disc actually creates reads
/// differently from the one this port has: that class multiplies it by four and a half before the
/// `max`, putting its follow distance on a floor of 10.8 feet, where the ported frame's floor is the
/// preset's own minimum. The frame it uses is a different function altogether; S23's journal entry
/// says what else differs and S24 is the task for porting it.
const NEAR_CLIP: f32 = 2.4;

/// The camera preset a session starts on. The original's own, in a freeride: the human's freeride
/// save state has the follow camera on preset 0 of 11, whose record is named `Race Cam 1` — the
/// race's camera and not `Freestyle Cam` (P14). L1 walks on from it.
const START_CAMERA: &str = "Race Cam 1";

/// The camera preset a session in the biplane starts on: the first record of
/// `AppStart\BiplaneCPresets.ini`, which is the plane's own camera file (R8). Which of the five the
/// original is on in the air was not read off a save state; the first is the one a camera object
/// applies to itself when it is built, which is how the bike's `Race Cam 1` was found (P14).
const PLANE_CAMERA: &str = "Flight Cam 1";
/// The plane's camera file. The game names it `AppStart\BiplaneCPresets.ini`, but the disc ships it
/// in each freeride track's second archive (`free06_2.res`'s `appstart\biplanecpresets.ini`), not in
/// `appstart.res`.
const PLANE_PRESETS: &str = "biplanecpresets.ini";
/// The helicopter's camera preset a flight starts on (P216): the first of
/// [`game_render::kiowa::PRESETS`]'s four, as [`PLANE_CAMERA`] is the plane's first.
const HELI_CAMERA: &str = "Aero Cam 1";
/// The preset a car's own camera starts on (S246), in each of the three cars' files.
const CAR_CAMERA: &str = "Race Cam 1";

/// The archive a ride on a track without the plane's own camera presets and particle list reads them
/// from (P113): a freeride track's second archive carries both. The particle sheet stays the track's.
const PLANE_KIT_ARCHIVE: &str = "free06_2.res";
/// The archive the vehicle loader reads the machines' own files out of, `biplane.phy` among them.
const MACHINE_ARCHIVE: &str = "machine.res";

/// The race camera's reverse threshold: the constant its setup hands the base camera's initialiser.
const REVERSE_SPEED: f32 = 5.0;

/// The speed the camera's look-ahead is measured against, as the original's camera holds it during a
/// freeride: 80 mph in feet a second. Nothing in the camera's own code was found writing it (P14).
const SPEED_REFERENCE: f32 = 117.332_8;

/// How far apart the local players stand on the start line, in feet: the port's own (V22), a bike's
/// length or so, so that nobody starts inside anybody else.
const SEAT_SPACING: f32 = 6.0;

/// The chassis model every bike is built on, which is the name the parts in a `.sub` hang off.
const CHASSIS: &str = "bike";
/// What the vehicle's own clip loader puts in front of a name: the actor's word, which its
/// `stunt_name` does *not* bake in the way the rider's does
/// (`game_sim::vehicle_anim::Library::stunt_name`). This is what turns the stunt table's `nacnac`
/// into `bike_nacnac` and the machine's `air_Mid` into the `.mcf`'s `bike_air_Mid`.
const BIKE_PREFIX: &str = "bike_";

/// Where the rider's stunt table lives: one member of the app's own archive, the same two names the
/// trick task's proofs read it by.
const STUNT_ARCHIVE: &str = "appstart.res";
const STUNT_TABLE: &str = "stunts.ini";

#[cfg_attr(target_os = "ios", allow(unreachable_code))]
// On Android the shell is a library the activity loads, and `android_main` its entry.
#[cfg_attr(target_os = "android", allow(dead_code))]
fn main() {
    // B84: before dev_env, which drops a player's build's OPENMX_ variables (OPENMX_WAYLAND among them)
    #[cfg(target_os = "linux")]
    steam_window::x11_for_steam_input();
    dev_env();
    launched();
    // P351: openmx-log.txt beside settings.txt when nobody reads the output, as on the phones (`mac_log.rs`)
    #[cfg(target_os = "macos")]
    mac_log::unwatched_to(&player::data_dir());
    // F125: and on Windows (`win_log.rs`)
    #[cfg(windows)]
    win_log::unwatched_to(&player::data_dir());
    // The iPhone runs UIKit on this thread and the shell on another (P200).
    #[cfg(target_os = "ios")]
    return ios::main();
    // `cargo run -p openmx` without `--release` is the dev profile, opt-level 1: several times
    // slower a frame, which is not what the shell costs (P47).
    if cfg!(debug_assertions) {
        eprintln!("openmx: a debug build, slow to draw; `cargo run --release -p openmx` is the one to ride");
    }
    // The loop is a future (P196) so the browser can step it a frame at a time; here it is waited
    // on whole, boxed for its size.
    if let Err(e) = pollster::block_on(Box::pin(run())) {
        eprintln!("openmx: {e}");
        std::process::exit(1);
    }
}

/// Everything the frame needs that is not the renderer's: the ride, the pad and the port's own input
/// manager, once for each local player.
///
/// This is what [`Game`] is implemented on, so the only thing that happens inside a simulation pass is
/// what the game would do in one — reading the pads and moving the world.
struct World<P> {
    /// What the ride asks about the world: the ported terrain query and the scene's collision
    /// placements, swept by S4's own sweep. The *drawn* ground is the loop's own [`Ground`], which
    /// reads the same file for triangles instead. Every player rides the one world. (Any world: the
    /// shell's is that `Place`, N8's test rides a flat floor.)
    place: P,
    /// The local players, the first of them the one a one-player session has always had (V22).
    seats: Vec<Seat>,
    /// `--record`: the tape this session is being written to, one frame per simulation pass. It is
    /// the first player's pad: a tape holds the two ports a PS2 has, and the first is that player's.
    tape: Option<Recorder>,
    /// `--play`: the frame length the tape says this pass is, which replaces the one the engine
    /// measured. The recorded session simulated with the tape's own `dt`, so a playback that used the
    /// wall clock would reproduce the buttons and not the ride.
    played_dt: Option<F>,
    /// The order the original's node lists the riders' bikes in (S514, `game_sim::node_order`): the
    /// seats', then the first seat's race AI riders', which their searches go in. Split screen's seats
    /// are a Sim each, so the order across them is kept here; every pass follows it.
    bike_order: game_sim::node_order::NodeOrder,
}

/// One local player's half of a simulation pass: their pad, their ride and their machine.
///
/// Cloned for the picture drawn while a tick runs on the sim thread (N23a).
#[derive(Clone)]
struct Seat {
    /// This frame's reports, written by the app layer before the step the way the original's device
    /// manager fills its buffers before the frame reads them. The player's own pad is the first.
    reports: [Report; PADS],
    /// Everything a frame of the simulation reads and writes that is not the world: the port's input
    /// manager, the bike's `.phy`, the tables the step reads, and the rider on the bike. This is the
    /// same value `game_sim::replay::verify` drives, so a tape of this shell and a replay fixture
    /// are a frame of the same thing (P5).
    sim: Sim,
    /// Which machine has the controller, and the track's biplane beside the bike (P19). With the bike
    /// up a pass is `sim.step` and nothing else; with the plane up the bike is not stepped.
    garage: Garage,
    /// Whether the ride is moving. Start toggles it: the original's pause is a whole front-end page
    /// and this shell has no pages, so freezing the ride is the shell's own stand-in for it.
    riding: bool,
    /// Whether Start freezes the ride here. Under the front end it opens the pause instead, which
    /// the loop reads off the menu, so the pass leaves it alone.
    start_freezes: bool,
    /// Whether this player's pad was pulled out and their seat waits for it (P35). A waiting player
    /// is paused — not polled, not stepped — while every other player rides on; nothing else in the
    /// world waits on them.
    waiting: bool,
    /// Whether this player has their own pause open (P84), offline off the front end's menu and online
    /// off the tick's pads: frozen where they are, drawn see-through ([`vehicle::PAUSED_ALPHA`]) and
    /// passed through, while every other player rides on.
    paused: bool,
    /// What the rider did this frame, kept so the loop can print it after the pass.
    said: rider::Frame,
    /// Whether the plane was upside down when this frame's report was made, which turns the
    /// biplane's stick round under the screen's biplane controls (P50, `pad::PlaneScheme::fly`).
    inverted: bool,
    /// The hands this pass was stepped with, kept for the body's own animation frame — which runs
    /// after the pass, off the same controls and the same `dt` (V18).
    hands: Controls,
    /// Whether this pass's marker Up put the bike somewhere else (P112), which the camera rides out
    /// of at the bike's speed rather than flying in from where it was.
    teleported: bool,
    /// How many times the spawn's Down has cleared this player's markers (P135), for the bar to say
    /// Cleared after however many passes a frame runs.
    clears: u32,
    /// The player's Markers switch (P129): on, the d-pad is the session markers' and the left stick
    /// alone rides (`Controls::stick_alone`); off, the d-pad fires no marker and rides as the
    /// original's (`Controls::through` as it is), on the bike and in the plane.
    markers: bool,
    /// The player's Preload Axis (P367): the pad axis a bike on Untamed's handling reads as its
    /// analogue preload (`vehicle::with_preload`), `None` for none, as Untamed ships it.
    preload: Option<game_sim::input::Axis>,
    /// The reset chord's two halves must go down together (P67, `Controls::chord_together`): the
    /// new layout's, where L1 is a clutch held through a launch and R1 on it is a trick, not the
    /// put-back. Under the original's, the original's chord.
    together: bool,
    /// The black over this player's view while their wreck's page is up (S85).
    shade: PageShade,
}

/// The viewport's fade to black and back over a wreck's page (S85, [`game_sim::wreck_page::Shade`]):
/// the original's fader as the picture sees it, stepped after each pass with the front end's
/// millisecond clock — the passes' own `dt`s summed, each pass the whole milliseconds the clock moved,
/// 33, 33 and 34 at 30 Hz.
#[derive(Clone, Copy, Default)]
struct PageShade {
    shade: game_sim::wreck_page::Shade,
    seconds: f64,
}

impl PageShade {
    fn step(&mut self, page: &game_sim::wreck_page::Page, dt: F) {
        let before = (self.seconds * 1000.0).floor();
        self.seconds += f64::from(dt.0);
        self.shade.step(page, ((self.seconds * 1000.0).floor() - before) as i32);
    }

    /// The black's alpha over the view: 0 with no page.
    fn alpha(&self) -> u8 {
        self.shade.alpha()
    }
}

/// The page's black over a software view (S85): every pixel toward black by `alpha`.
fn shade_view(frame: &mut Frame, alpha: u8) {
    if alpha == 0 {
        return;
    }
    let keep = 255 - u32::from(alpha);
    for c in frame.color.iter_mut() {
        *c = ((u32::from(*c) * keep + 127) / 255) as u8;
    }
}

#[cfg(test)]
mod page_shade {
    use super::{Frame, PageShade, shade_view};
    use game_sim::wreck_page::Page;
    use ps2_float::F;

    /// The shell's millisecond clock at the 30 Hz pass (S85): 33, 33 and 34, the original's whole
    /// milliseconds, so a page fades 84, 168, black, then 171, 87 and clear.
    #[test]
    fn a_page_fades_by_the_passes_milliseconds() {
        let (mut page, mut shade) = (Page::default(), PageShade::default());
        let dt = F(1.0 / 30.0);
        page.raise();
        let drawn: Vec<u8> = (0..7)
            .map(|_| {
                page.update();
                shade.step(&page, dt);
                shade.alpha()
            })
            .collect();
        assert_eq!(drawn, [84, 168, 255, 171, 87, 0, 0]);
    }

    /// The black over a software view: none at 0, all at 255, and halfway between.
    #[test]
    fn the_black_darkens_the_view() {
        let mut frame = Frame::new(2, 1, [0; 3]);
        frame.color.copy_from_slice(&[200, 100, 0, 255, 255, 255]);
        shade_view(&mut frame, 0);
        assert_eq!(frame.color, [200, 100, 0, 255, 255, 255]);
        shade_view(&mut frame, 128);
        assert_eq!(frame.color, [100, 50, 0, 127, 127, 127]);
        shade_view(&mut frame, 255);
        assert_eq!(frame.color, [0; 6]);
    }
}

impl Seat {
    /// One player's pass: the pad, then the bike, then the d-pad's markers (P88) — `me` is this
    /// seat and `spots` where every seat's rider was before the pass. `among` is the other seats as
    /// this one meets them (N22): its contacts, the riders it can joust and the bikes its plane can
    /// strike. `parked` is split screen's shared copy of the parked cars (F72), car `k` named
    /// `spots.len() + k`, which a downed rider's wreck bike meets ahead of the bike's frame (F75).
    fn pass(
        &mut self,
        dt: F,
        place: &mut dyn sim_world::World,
        me: usize,
        spots: &[Spot],
        among: vehicle::Among<'_>,
        parked: Option<&mut [game_sim::car::Parked]>,
    ) {
        let Some(controls) = self.pass_front(dt) else { return };
        let mut did = None;
        // As a Sim's own step has it (S486, `Sim::wreck_meets_parked`), on the bike only: with
        // another machine up the rider's frame does not run.
        let mut parked = parked.filter(|_| self.riding && self.garage.up == Kind::Bike);
        if let Some(cars) = parked.as_deref_mut() {
            game_sim::parked_wreck::wreck_meets_cars(&mut self.sim.rider, cars, spots.len(), dt, place);
            // F75c: and its thrown rider's bones meet them in the frame (F73, `Sim::lend_parked`),
            // the cars a bone struck woken after it (`Sim::parked_back`, which holding none leaves
            // the lent list here).
            game_sim::parked_wreck::lend_cars(&mut self.sim.rider, cars, spots.len(), &*place);
        }
        if self.riding {
            let closed = |sim: &Sim| sim.race.as_ref().is_some_and(|r| r.gate.flags & game_sim::race::flags::CLOSED != 0);
            let was_closed = closed(&self.sim);
            (self.said, did) = self.garage.pass_among(&mut self.sim, dt, &controls, me, spots, place, self.markers, among);
            if let Some(cars) = parked.as_deref_mut() {
                game_sim::parked_wreck::cars_back(&mut self.sim.rider, cars);
            }
            // P327: the race's start gate dropped on this pass.
            if was_closed && !closed(&self.sim) {
                let at = self.sim.rider.ride.transform().0[3];
                println!("race: gate dropped at tick {}, rider at {:.2},{:.2},{:.2}", self.sim.ticks, at.x(), at.y(), at.z());
                // P313a: and where the AI riders were held behind it.
                for i in 1..self.sim.players().min(self.sim.ai.as_ref().map_or(0, |l| l.pilots.len() + 1)) {
                    let at = self.sim.rider_of(i).ride.transform().0[3];
                    println!("race: AI rider {} at {:.2},{:.2},{:.2} at the drop", i + 1, at.x(), at.y(), at.z());
                }
            }
        }
        self.pass_back(dt, me, controls, did);
    }

    /// [`Seat::pass`] up to the machine's step: the pad polled and the hands off it, `None` while
    /// the seat waits for its pad (and then the pass is over).
    fn pass_front(&mut self, dt: F) -> Option<Controls> {
        // Nobody's hands on the bars: the pad is not polled either, so the input manager's timers
        // and held buttons are where the pull left them, and the ride goes on from there when the
        // pad comes back.
        if self.waiting {
            self.said = rider::Frame::default();
            self.teleported = false;
            return None;
        }
        // The game's poll, with the frame's dt: this is what turns report bytes into held controls,
        // press and release edges, and stick axes with the game's own dead zone — and then the
        // rider's hands off it, because which button means what lives in the ride and not here.
        // The d-pad is the markers' and not the ride's (P93): the stick alone steers. With the
        // player's markers off (P129) it is the original's, every meaning it has there.
        let mut controls = vehicle::hands(self.sim.poll(dt, &self.reports), self.markers);
        controls = vehicle::with_preload(controls, &self.sim, self.preload);
        if self.together {
            controls = controls.chord_together(self.sim.input.pad(0), self.sim.table());
        }
        self.garage.set_dpad(!self.markers);

        if self.start_freezes && self.sim.input.pad(0).pressed(Control::Start) {
            self.riding = !self.riding;
        }

        self.said = rider::Frame::default();
        self.teleported = false;
        Some(controls)
    }

    /// [`Seat::pass`] after the machine's step: what its markers did, then the page's fader.
    fn pass_back(&mut self, dt: F, me: usize, controls: Controls, did: Option<markers::Did>) {
        if let Some(did) = did {
            self.teleported = matches!(did, markers::Did::Teleported(_));
            self.clears += u32::from(did == markers::Did::Cleared);
            println!("marker: {}", marker_line(did));
        }
        // The page's fader, after the bike's update as the original's (S85).
        let was = self.shade.alpha();
        self.shade.step(&self.sim.rider.page, dt);
        if self.shade.alpha() != was {
            println!("page: seat {me} alpha {}", self.shade.alpha());
        }
        self.hands = controls;
    }
}

/// How see-through a placed marker's bike is drawn for its owner (P88): faint, a fifth of solid.
const MARKER_ALPHA: f32 = 0.2;

/// The level of detail every rider's body is drawn at: the finest of its five, whatever the
/// camera's distance. The original picks by distance, but a rider is a player's own, and thrown off
/// the edge (S59) the camera falls far enough behind to draw the coarsest.
const RIDER_GROUP: usize = 0;

/// A view's markers' slot display while it is up (P88): the selection, which slots hold a marker,
/// the label, the other players in the ride by seat (P94), how far a Down or Up hold is (P106),
/// whether the spawn has a start to ride to (P132), and whether its Down has just cleared (P135).
type MarkerShown = (markers::Pick, Vec<bool>, String, Vec<usize>, u32, bool, bool);

/// A marker's tick (P88) as the console says it.
fn marker_line(did: markers::Did) -> String {
    use markers::{Did, Pick};
    let what = |p: Pick| match p {
        Pick::Spawn => "the spawn".to_string(),
        Pick::Slot(s) => format!("slot {}", s + 1),
        Pick::Player(p) => format!("P{}", p + 1),
        Pick::More => "the +".to_string(),
    };
    match did {
        Did::Stepped(p) => what(p),
        Did::Placed(s) => format!("placed in slot {}", s + 1),
        Did::Teleported(p) => format!("to {}", what(p)),
        Did::Refused(p) => format!("nothing on {}", what(p)),
        Did::Cleared => "cleared every marker".to_string(),
    }
}

/// The switch (P19, P102) for one player, from the M key, the pause's "Switch To Machine" (P41) or
/// a tape: `to` is spawned where the player is ([`Garage::switch`]) over `place`, the machine left
/// goes, and the machine taken gets its own camera, which starts where it is rather than lagging in
/// from wherever it was last. The machine now up, or `None` (and no switch) where it cannot be had.
fn switch_machine(seat: &mut Seat, rig: &mut Rig, to: Kind, place: &mut dyn sim_world::World) -> Option<Kind> {
    // The car left, as it is left (S149e).
    if let Some(said) = seat.garage.car_up().and_then(vehicle::CarRide::report) {
        println!("{said}");
    }
    // And the helicopter (P216).
    if let Some(said) = seat.garage.heli_up().and_then(vehicle::KiowaRide::report) {
        println!("{said}");
    }
    // And the quad (MD37d).
    if let Some(said) = seat.garage.atv_up().and_then(vehicle::AtvRide::report) {
        println!("{said}");
    }
    // And MX vs. ATV's car (MD39c).
    if let Some(said) = seat.garage.mxvatv_car_up().and_then(vehicle::MxvatvCarRide::report) {
        println!("{said}");
    }
    match seat.garage.switch(to, &mut seat.sim, place) {
        Ok(up) => {
            took(rig, up);
            Some(up)
        }
        Err(e) => {
            println!("vehicle: {e}");
            None
        }
    }
}

/// The fliers rebuilt mid-ride (P315g), where the pause's flier picker (or a tape) changed a seat's
/// pick: each seat's flier (one a seat since P315h, [`vehicle::flier_slot`]) and kind whose skin
/// differs between `was` and `now` is read again off its pack or the disc's machines' archive `res`
/// ([`flier_refit`]) — the plane's files into `files`, which every flight of it is built off from
/// here ([`flight_for`]'s), its stock file and its model's lift; the helicopter into the lot — and
/// every seat flying it not up on it gets a fresh one, the modifiers on, its bay and wrecks kept. Its
/// model is loaded into `assets` and drawn from here. The flier and kind of each rebuilt, and the
/// models loaded, which the GPU is to have.
#[allow(clippy::too_many_arguments)]
fn refit_fliers(
    seats: &mut [Seat],
    was: &[vehicle::Fliers],
    now: &[vehicle::Fliers],
    res: Option<&Res>,
    lot: &mut Lot,
    mods: &game_sim::modifiers::Mods,
    files: &std::sync::Mutex<Vec<flier_refit::PlaneFiles>>,
    flight_for: &dyn Fn(usize) -> Option<Flight>,
    stock_plane: &mut [Option<phy::Plane>],
    plane_drawn: &mut Vec<Biplane>,
    kiowa_drawn: &mut Vec<Kiowa>,
    assets: &mut Assets,
) -> (Vec<(usize, Machine)>, Vec<String>) {
    let (mut changed, mut models) = (Vec::new(), Vec::new());
    fn put<T>(v: &mut Vec<T>, l: usize, x: T) {
        if l < v.len() {
            v[l] = x;
        } else if l == v.len() {
            v.push(x);
        }
    }
    for (l, (was, fl)) in was.iter().zip(now).enumerate() {
        let mine = |i: &usize| vehicle::flier_slot(*i, now.len()) == l;
        if flier_refit::signature(was, Machine::Biplane) != flier_refit::signature(fl, Machine::Biplane) {
            let pack = fl.plane.as_ref();
            let read = flier_refit::PlaneFiles::read(res, pack);
            let mxvatv = read.mxvatv;
            if let Some(stock) = stock_plane.get_mut(l) {
                *stock = read.stock();
            }
            if let Some(slot) = files.lock().unwrap_or_else(|e| e.into_inner()).get_mut(l) {
                *slot = read;
            }
            put(&mut lot.lift, l, flier_refit::plane_lift(res, pack));
            for (i, seat) in seats.iter_mut().enumerate().filter(|(i, _)| mine(i)) {
                let Some(plane) = seat.garage.plane.as_mut().filter(|_| seat.garage.up != Kind::Biplane) else { continue };
                let flown = plane.flight.as_ref().is_some_and(|f| f.attitude.flown);
                plane.flight = flight_for(i).map(|mut f| {
                    f.attitude.flown = flown;
                    f
                });
                if let (Some(Some(file)), Some(f)) = (stock_plane.get(l), plane.flight.as_mut()) {
                    mods.replane(i, file, f);
                }
                if plane.lift.is_some() {
                    plane.lift = lot.lift.get(l).copied().flatten();
                }
            }
            // Drawn as the load draws it: the pack's skin seated on its model's pelvis box (P316),
            // or the disc's in the livery picked.
            let drawn = match (pack.filter(|_| mxvatv.is_some()), res) {
                (Some(f), _) => Biplane::load_model(assets, std::slice::from_ref(&f.files), &flier_refit::model_key(f)).map(|d| {
                    match f.phy_bytes().map(|b| biplane::mxvatv_seat(phy::Plane::read_mxvatv_bytes(&b, f.model_one()).plane.pelvis_box.position)) {
                        Some(seat) => d.with_seat(seat),
                        None => d,
                    }
                }),
                (None, Some(res)) => Biplane::load(assets, std::slice::from_ref(res), fl.original_of(Machine::Biplane)),
                (None, None) => None,
            };
            if let Some(d) = drawn {
                models.extend(d.models());
                put(plane_drawn, l, d);
            }
            changed.push((l, Machine::Biplane));
        }
        if flier_refit::signature(was, Machine::Helicopter) != flier_refit::signature(fl, Machine::Helicopter) {
            let pack = fl.kiowa.as_ref().filter(|f| f.phy_bytes().is_some());
            if let Some(heli) = res.and_then(|res| flier_refit::kiowa_ride(res, pack)) {
                put(&mut lot.kiowa, l, heli);
                for (i, seat) in seats.iter_mut().enumerate().filter(|(i, _)| mine(i)) {
                    let Some(old) = seat.garage.heli.as_ref().filter(|_| seat.garage.up != Kind::Kiowa) else { continue };
                    let Some(mut heli) = lot.kiowa_of(l).cloned() else { continue };
                    (heli.flier, heli.bay, heli.taken_at, heli.wrecks) = (old.flier, old.bay, old.taken_at, old.wrecks);
                    seat.garage.heli = Some(heli);
                    seat.garage.modify(lot, mods, i);
                }
            }
            // Drawn in the pack's skin where it flies off the pack, else the disc's livery (V113).
            let pack = fl.kiowa.as_ref().filter(|_| lot.kiowa_of(l).is_some_and(|k| k.mxvatv.is_some()));
            let name = match pack {
                Some(f) => flier_refit::model_key(f),
                None => game_render::kiowa::MODELS[fl.original_of(Machine::Helicopter)].to_string(),
            };
            let from = pack.map(|f| &f.files).or(res);
            if let Some(d) = from.and_then(|r| Kiowa::load_model(assets, std::slice::from_ref(r), &name)).and_then(|_| Kiowa::found_model(assets, &name)) {
                put(&mut lot.mxvatv_kiowa, l, name);
                models.extend(d.models());
                put(kiowa_drawn, l, d);
                // The software path's posed copies are the old skin's.
                for p in (0..seats.len()).filter(|i| mine(i)) {
                    assets.models.remove(&format!("kiowa@seat{p}"));
                }
            }
            changed.push((l, Machine::Helicopter));
        }
    }
    (changed, models)
}

/// Each seat's fliers' own sounds (MD108), handed to every seat flying them (one a seat since P315h,
/// [`vehicle::flier_slot`]), for the fliers in `liveries` (all of them at the load, the ones a pick
/// rebuilt mid-ride): each kind flown off a pack whose sounds read sounds as the pack's
/// ([`own_flier_sounds`]), the rest as the disc's.
fn set_own_flier_sounds(sound: &mut audio::Sound, fliers: &[vehicle::Fliers], liveries: &[usize]) {
    let seats = sound.seats.len();
    for &l in liveries {
        let Some(fl) = fliers.get(l) else { continue };
        let mine = |i: &usize| vehicle::flier_slot(*i, fliers.len()) == l;
        if !(0..seats).any(|i| mine(&i)) {
            continue;
        }
        let who = if seats > 1 { format!("P{} ", l + 1) } else { String::new() };
        let own = own_flier_sounds(fl, &who);
        for seat in (0..seats).filter(mine) {
            sound.set_own_fliers(seat, own.clone());
        }
    }
}

/// A seat's fliers' own sounds (MD108): each kind flown off a flier pack, its pack's `mod.json` read
/// again out of its folder and its sounds through the readers the disc's go through
/// ([`machine_packs::Pack::flier_sounds`]: the plane's keyed loops, wreck clank and wheels, the
/// helicopter's loop and wreck clank). A pack that reads no engine for the kind leaves it the disc's.
/// Says what each read, after `who`.
fn own_flier_sounds(fliers: &vehicle::Fliers, who: &str) -> audio::OwnFliers {
    let mut own = audio::OwnFliers::default();
    for m in [Machine::Biplane, Machine::Helicopter] {
        let Some(f) = fliers.pack(m).filter(|f| f.phy_bytes().is_some()) else { continue };
        let word = m.pack_word().unwrap_or_default();
        let pack = match machine_packs::read(&f.folder) {
            Ok(Some(p)) => p,
            Ok(None) => continue,
            Err(e) => {
                println!("{word}: {who}{}'s sounds: {e}; MX Unleashed's", f.id);
                continue;
            }
        };
        let Some(flier) = pack.fliers.iter().find(|k| k.machine == word) else { continue };
        let (sounds, why) = match pack.flier_sounds(flier) {
            Ok(read) => read,
            Err(e) => {
                println!("{word}: {who}{}'s sounds: {e}; MX Unleashed's", f.id);
                continue;
            }
        };
        for w in &why {
            println!("{word}: {who}{}'s sounds: {w} not read", f.id);
        }
        let (wreck, touchdown) = (sounds.wreck.list.sounds.len(), sounds.touchdown.list.sounds.len());
        match m {
            Machine::Helicopter if sounds.rotor.clip.is_some() => {
                println!("{word}: {who}{}'s sounds, its rotor loop and {wreck} wreck", f.id);
                own.heli = Some(std::sync::Arc::new(audio::HeliVoices { engine: sounds.rotor, wreck: sounds.wreck }));
            }
            Machine::Biplane if !sounds.loops.loops.is_empty() => {
                println!("{word}: {who}{}'s sounds, {} engine loops, {wreck} wreck, {touchdown} touchdown", f.id, sounds.loops.loops.len());
                own.plane = Some(std::sync::Arc::new(audio::PlaneVoices { engine: sounds.loops, wreck: sounds.wreck, touchdown: sounds.touchdown }));
            }
            _ => println!("{word}: {who}{} reads no engine sounds of its own; MX Unleashed's", f.id),
        }
    }
    own
}

/// Seat `seat`'s flier picks set to `fliers` (P315g), from the pause's flier picker or a tape: the
/// ride's fliers before and after ([`fliers_for`]), or `None` where nothing changes. A `--fliers`
/// over every seat's picks is let go of, each livery's picks pinned to what it flew under it first.
fn repick_fliers(args: &mut Args, seat: usize, fliers: &[roster::FlierPick]) -> Option<(Vec<vehicle::Fliers>, Vec<vehicle::Fliers>)> {
    let was = fliers_for(args, false);
    fn picks(args: &mut Args, seat: usize) -> Option<&mut Vec<roster::FlierPick>> {
        match seat.checked_sub(1) {
            None => Some(&mut args.flier_picks),
            Some(i) => args.others.get_mut(i).map(|p| &mut p.fliers),
        }
    }
    if args.fliers.is_some() {
        args.fliers = None;
        for (l, f) in was.iter().enumerate() {
            let pinned: Vec<roster::FlierPick> = [Machine::Biplane, Machine::Helicopter].into_iter().filter_map(|m| flier_flown(f, m)).collect();
            if let Some(p) = picks(args, l) {
                *p = pinned;
            }
        }
    }
    let p = picks(args, seat)?;
    for f in fliers {
        p.retain(|k| k.machine != f.machine);
        p.push(f.clone());
    }
    let now = fliers_for(args, false);
    let same = |m| was.iter().zip(&now).all(|(a, b)| flier_refit::signature(a, m) == flier_refit::signature(b, m));
    (!same(Machine::Biplane) || !same(Machine::Helicopter)).then_some((was, now))
}

/// The pick of kind `m` a livery's `fliers` fly (P315g): its pack's skin, or MX Unleashed's livery.
fn flier_flown(fliers: &vehicle::Fliers, m: Machine) -> Option<roster::FlierPick> {
    let word = m.pack_word()?;
    let (pack, skin) = match flier_refit::signature(fliers, m) {
        (Some(own), _) => own,
        (None, n) => (roster::ORIGINAL_PACK.to_string(), roster::original_fliers().into_iter().filter(|f| f.machine == word).nth(n)?.skin),
    };
    Some(roster::FlierPick { machine: word.to_string(), pack, skin })
}

/// The ride line for a livery's flier of kind `m` (P315g): the skin by the name its pack gives it,
/// which skin, and whose — what the pause's picker showed.
fn flier_said(args: &Args, fliers: &vehicle::Fliers, m: Machine) -> String {
    let Some(f) = flier_flown(fliers, m) else { return String::new() };
    let offer = match mods_dir(args) {
        Some(dir) => flier_offers(&machine_packs::find(&dir).0),
        None => roster::original_fliers(),
    };
    let named = offer.iter().find(|o| o.machine == f.machine && o.pack == f.pack && o.skin == f.skin);
    let name = named.map_or(f.skin.as_str(), |o| o.name.as_str());
    let whose = named.map_or(f.pack.as_str(), |o| if o.pack == roster::ORIGINAL_PACK { o.game.as_str() } else { o.pack.as_str() });
    format!("{name} ({}) from {whose}", f.skin)
}

/// The tape's word for a switch onto `up` (P315g): a flier's names the pack and skin it flew,
/// `biplane@mxvatv_fliers/biplane3`, so its playback flies the same; any other machine's is its name,
/// as is a flier's in MX Unleashed's first livery, which a ride with no picks flies.
fn switch_word(up: Kind, fliers: &vehicle::Fliers) -> String {
    let flown = flier_machine(up).filter(|&m| flier_refit::signature(fliers, m) != (None, 0)).and_then(|m| flier_flown(fliers, m));
    match flown {
        Some(f) => format!("{}@{}/{}", up.name(), f.pack, f.skin),
        None => up.name().to_string(),
    }
}

/// The flier kind `up` is, if it is one.
fn flier_machine(up: Kind) -> Option<Machine> {
    match up {
        Kind::Biplane => Some(Machine::Biplane),
        Kind::Kiowa => Some(Machine::Helicopter),
        _ => None,
    }
}

/// An `--online-script` word's player (N27): `p2=monster` is this machine's second player's
/// (1, `monster`), a bare word its first's.
fn script_player(word: &str) -> (usize, &str) {
    match word.strip_prefix('p').and_then(|w| w.split_once('=')) {
        Some((n, w)) if n.parse::<usize>().is_ok_and(|n| n >= 1) => (n.parse::<usize>().expect("checked") - 1, w),
        _ => (0, word),
    }
}

/// A tape's switch word read back ([`switch_word`]): the machine and, for a flier, the pick it flew.
fn parse_switch_word(word: &str) -> Result<(Kind, Option<roster::FlierPick>), String> {
    let (machine, skin) = match word.split_once('@') {
        Some((m, s)) => (m, Some(s)),
        None => (word, None),
    };
    let to = Kind::parse(machine)?;
    let pick = match (skin, to) {
        (None, _) => None,
        (Some(s), Kind::Biplane | Kind::Kiowa) => {
            let (pack, skin) = s.split_once('/').ok_or_else(|| format!("{word}: no pack/skin after the @"))?;
            let kind = if to == Kind::Biplane { "biplane" } else { "kiowa" };
            Some(roster::FlierPick { machine: kind.to_string(), pack: pack.to_string(), skin: skin.to_string() })
        }
        (Some(_), _) => return Err(format!("{word}: only a flier names a skin")),
    };
    Ok((to, pick))
}

/// The machine the original's switch pop-up offers this seat (P103), among the bays shown: only to a
/// rider on the bike, the one machine the port parks nothing of, and only a machine this seat's
/// garage has (its own copy is what the switch spawns on it).
fn seat_offer(seat: &Seat, bays: &[vehicle::Bay]) -> Option<Machine> {
    if !seat.riding || seat.garage.up != Kind::Bike {
        return None;
    }
    let rider = &seat.sim.rider;
    let speed = rider.ride.chassis.speed.0;
    vehicle::offer(bays, seat.garage.up, rider.ride.position(), speed, rider.crash.is_some())
        .filter(|m| m.kind().is_some_and(|k| seat.garage.machines().contains(&k)))
}

/// A player's machine `up` just taken, offline or online (N17): its camera starts where it is, and
/// the HUD and the console say so.
fn took(rig: &mut Rig, up: Kind) {
    let cam = &mut rig.follow_mut(up).cam;
    cam.snap = true;
    let name = (!cam.presets.is_empty()).then(|| cam.preset().name.clone());
    if let Some(name) = name {
        rig.ride_hud.note_camera(Instant::now(), &name);
    }
    println!("vehicle: {}", up.name());
}

/// What an online peer's rig is dressed from mid-ride (N16): the ride's disc, models and wardrobe,
/// and what the first player's rig was built on — a seat the session takes on after the ride
/// loaded, or one a player of another look sits in now.
struct PeerDress<'a> {
    disc: &'a mut Disc,
    assets: &'a mut Assets,
    /// Opened here the first time a peer wears a look, if no rider of the ride's load did.
    kit: &'a mut Option<dress::Kit>,
    /// The first player's rider archive: without one the ride draws no bodies.
    rider_member: Option<&'a str>,
    /// The first player's rider and bike model, and the bike's archive, `.sub` and archives.
    own: &'a roster::Pick,
    bike_member: &'a str,
    vehicle: &'a Vehicle,
    archives: &'a [Res],
    stunts: &'a [game_sim::trick::Stunt],
    pack: Option<(&'a game_render::anim::PackClips, &'a [game_sim::trick::Stunt])>,
    motion: game_sim::motion::Params,
    /// The first player's body model, which a peer's own gear is a repaint of.
    body_model: Option<&'a str>,
    gpu_on: bool,
    cameras: &'a (game_sim::camera::Follow, Option<game_sim::camera::Follow>),
    /// The cars' own cameras as the ride loaded them (S246), each kind's on its presets file: a peer
    /// seat a player on this machine sits in (N20) is looked through, in a car too (S268).
    car_cameras: &'a [(Kind, Race)],
}

/// An online peer's rig in `pick`'s look (N16), as the ride's load dresses a split screen's other
/// players: its rider's archive and its gear repainted in its look, its name and number on the
/// jersey and the plates, its bike model's `.sub` — every model under names of its own (`@peer<n>`),
/// which the GPU is handed after. Posed and drawn, with no view: its cameras are never looked through.
fn dress_peer(p: &mut PeerDress, n: usize, pick: &roster::Pick) -> Result<(Rig, Vec<String>), String> {
    // An online peer rides a race with no AI rider out: those race only on a track ridden alone.
    dress_tagged(p, &format!("@peer{n}"), pick, None, false)
}

/// [`dress_peer`] under model names ending `tag`, its name and number drawn in the fonts of `fonts_of`
/// (a gear set and bike) where that is not the pick's own (P374: a race's AI rider's), its body on
/// the AI set's clip names when `ai_out` (V136, [`Body::load_in`]).
fn dress_tagged(p: &mut PeerDress, tag: &str, pick: &roster::Pick, fonts_of: Option<(&str, &str)>, ai_out: bool) -> Result<(Rig, Vec<String>), String> {
    let mut made = Vec::new();
    let theirs = member_ending(p.disc, &format!("{}.res", pick.rider)).ok();
    let body = match (p.rider_member, &theirs) {
        (None, _) => None,
        (Some(_), Some(member)) => Body::load_in(vec![p.disc.res(member)?], &pick.rider, Sex::Male, "", p.stunts, p.motion, ai_out).ok(),
        (Some(member), None) => Body::load_in(vec![p.disc.res(member)?], &p.own.rider, Sex::Male, "", p.stunts, p.motion, ai_out).ok(),
    };
    let body = body.map(|mut b| {
        if let Some((clips, stunts)) = p.pack {
            b.add_pack(clips, stunts);
        }
        b
    });
    if p.kit.is_none() && pick.look != roster::Look::default() {
        *p.kit = Some(dress::Kit::open(p.disc));
    }
    // Its own name and number, on whatever of its bike and body is loaded below.
    if let Some(k) = p.kit.as_mut() {
        let (rider, bike) = fonts_of.unwrap_or((&pick.rider, &pick.bike));
        p.assets.make_texture(dress::NAME_TEXTURE, k.texture(p.disc, rider, &pick.look, bike));
    }
    // Its own bike model's `.sub` when it is not the first player's.
    let own_bike = match pick.bike != p.own.bike {
        true => match member_ending(p.disc, &format!("{}.res", pick.bike)) {
            Ok(member) => {
                let res = [p.disc.res(&member)?];
                match res[0].read_suffix(&format!("{}.sub", pick.bike)) {
                    Ok(bytes) => Some((member, Vehicle::parse(&ini::text(&bytes)), res)),
                    Err(e) => {
                        println!("online: peer bike: {e}");
                        None
                    }
                }
            }
            Err(e) => {
                println!("online: peer bike: {e}; the first player's");
                None
            }
        },
        false => None,
    };
    let (member, vehicle) = match &own_bike {
        Some((member, v, _)) => (member.as_str(), v),
        None => (p.bike_member, p.vehicle),
    };
    let chassis = match vehicle.mcf.is_empty() {
        true => None,
        false => Chassis::load(vec![p.disc.res(member)?], &vehicle.mcf, BIKE_PREFIX, p.stunts, vehicle_params()).ok(),
    };
    let mut chassis = chassis.map(|mut c| {
        if let Some((clips, stunts)) = p.pack {
            c.add_pack(clips, stunts);
        }
        c
    });
    let (bike_model, parts) = match &own_bike {
        Some((_, v, res)) => {
            let own = format!("{CHASSIS}{tag}");
            let file = game_render::vehicle::chassis_model(res, v);
            let drawn = p.assets.load_repainted(res, &file, &own, &v.materials);
            let parts = v
                .parts
                .iter()
                .map(|part| {
                    let name = format!("{}{tag}", part.model);
                    p.assets.load_repainted(res, &part.model, &name, &v.materials);
                    made.push(name.clone());
                    game_render::scene::Part { model: name, placement: part.placement.clone() }
                })
                .collect();
            (if drawn { own } else { CHASSIS.to_string() }, parts)
        }
        None => {
            // On the GPU a pose is node matrices, so the shared chassis draws for every bike; in
            // software a pose is the model's triangles, so the peer's is a copy.
            let model = match (p.gpu_on, p.assets.models.get(CHASSIS).cloned()) {
                (false, Some(loaded)) => {
                    let own = format!("{CHASSIS}{tag}");
                    p.assets.models.insert(own.clone(), loaded);
                    own
                }
                _ => CHASSIS.to_string(),
            };
            // Its own plates when the wardrobe is open: the parts again under its own names.
            let parts = match p.kit.is_some() {
                true => p
                    .vehicle
                    .parts
                    .iter()
                    .map(|part| {
                        let name = format!("{}{tag}", part.model);
                        p.assets.own(1);
                        p.assets.load_repainted(p.archives, &part.model, &name, &p.vehicle.materials);
                        p.assets.own(0);
                        made.push(name.clone());
                        game_render::scene::Part { model: name, placement: part.placement.clone() }
                    })
                    .collect(),
                false => p.vehicle.parts.clone(),
            };
            (model, parts)
        }
    };
    made.push(bike_model.clone());
    // Its body again under its own name, in its own gear's renames and its look's paint.
    let body_model = match (p.body_model, &body) {
        (Some(name), Some(b)) => {
            let own = format!("{name}{tag}");
            let mut res = vec![p.disc.res(theirs.as_deref().or(p.rider_member).expect("a body was loaded"))?];
            let pairs = match p.kit.as_ref() {
                Some(k) => {
                    if let Some(custom) = &k.custom {
                        res.push(p.disc.res(custom)?);
                    }
                    k.repaint(&b.rider.suit, &pick.look)
                }
                None => b.rider.suit.materials.clone(),
            };
            match p.assets.load_repainted(&res, name, &own, &pairs) {
                true => {
                    made.push(own.clone());
                    Some(own)
                }
                false => Some(name.to_string()),
            }
        }
        (name, _) => name.map(str::to_string),
    };
    if let Some(c) = &mut chassis {
        c.stop_fork_in(&p.assets.models, &bike_model, &parts);
    }
    let rig = Rig {
        body,
        chassis,
        camera: Race { cam: p.cameras.0.clone() },
        plane_camera: p.cameras.1.as_ref().map(|c| Race { cam: c.clone() }),
        // Online rides no helicopter (P216); its cars have their own cameras (S268).
        heli_camera: None,
        flier_cameras: Default::default(),
        car_cameras: p.car_cameras.iter().map(|(k, c)| (*k, Race { cam: c.cam.clone() })).collect(),
        untamed_cameras: Vec::new(),
        wreck_camera: chase::WreckCamera::new(false),
        framing: (chase::Framing::ORIGINAL, chase::Framing::ORIGINAL),
        camera_presets: Default::default(),
        camera_started: false,
        fov_ease: Default::default(),
        look_back: Default::default(),
        thrill: Default::default(),
        first_person: Default::default(),
        odometer: overlay::Odometer::default(),
        preload_meter: overlay::PreloadMeter::default(),
        pilot_lean: vehicle::PilotLean::default(),
        ride_hud: ride_hud::Tracker::default(),
        bike_model,
        body_model,
        parts,
        modified: false,
    };
    Ok((rig, made))
}

/// Park the lot's machines for `players` (P87): a copy of each per player, every staying copy where it
/// was, and the cars stood on the ground under their bays.
fn park_lot(lot: &mut vehicle::Lot, place: &mut impl sim_world::World, players: usize) {
    lot.resize(players, &mut |at: Vf| sim_world::World::ground(place, Vf::new(at.x(), 1.0e4, at.z(), 1.0)).0.y());
    lot.stand_cars(&mut |from: Vf| sim_world::World::ground(place, from));
}

/// What the original's HUD shows of a player's own ride (V26, V28): their odometer, which machine is
/// up, how hard a preload is shoving the bike, and the score — the rider's banked total (S79, P68).
fn gauges(seat: &Seat, rig: &Rig, speedometer: menu::Speedometer) -> overlay::Gauges {
    overlay::Gauges {
        feet: rig.odometer.feet,
        bike: seat.garage.up == Kind::Bike,
        preload: rig.preload_meter.shown(),
        score: seat.sim.rider.score.total.0.max(0.0) as u32,
        modified: rig.modified,
        speedometer,
    }
}

/// P350: the grid's lanes a race's AI riders take, card order: every card's after the `seats` local
/// seats', who take the first.
fn race_ai_lanes(grid: &[(Vf, Vf)], seats: usize) -> &[(Vf, Vf)] {
    grid.get(seats..).unwrap_or(&[])
}

/// V136: whether a race of `racers` with `seats` riders on this track has AI riders out, said before
/// its grid is laid (the bodies load first): its lanes past the seats', which the AI riders take
/// offline or online alone ([`race_ai_lanes`]). Every body of such a session takes the AI set's clip
/// names ([`Body::load_in`]). The caller also asks whether the track lays a grid at all.
fn race_puts_ai_out(racers: Option<u32>, seats: usize, online: bool) -> bool {
    racers.is_some_and(|r| (!online || seats == 1) && (r as usize).min(game_sim::race::LANES) > seats)
}

#[cfg(test)]
mod race_ai_out {
    use super::race_puts_ai_out;

    /// A race of more racers than seats has AI riders out, offline or online alone; a free ride, a
    /// race the seats fill, and an online race of two seats have none.
    #[test]
    fn a_race_with_lanes_past_the_seats_puts_ai_riders_out() {
        assert!(race_puts_ai_out(Some(4), 1, false));
        assert!(race_puts_ai_out(Some(4), 2, false));
        assert!(race_puts_ai_out(Some(4), 1, true));
        assert!(!race_puts_ai_out(None, 1, false));
        assert!(!race_puts_ai_out(Some(1), 1, false));
        assert!(!race_puts_ai_out(Some(2), 2, false));
        assert!(!race_puts_ai_out(Some(4), 2, true));
        assert!(!race_puts_ai_out(Some(20), 8, false), "eight lanes, all seats");
    }
}

/// P350: the race player seat `seat` rides as, the race's Sim being the first seat's with `players`
/// riders (its human, then its AI riders): the other seats' humans come after them, in seat order.
fn race_player(seat: usize, players: usize) -> usize {
    if seat == 0 { 0 } else { players + seat - 1 }
}

/// What every view's ride HUD (P121) is drawn from besides its own seat: every rider's camera
/// target, the original's HUD's per-view lists (tags, radar icons, switch offers), the radar's span,
/// the speedometer style, the lineup's names and the stunt table that names the tricks.
struct RideHud<'a> {
    ridden: &'a [Ridden],
    art: &'a overlay::Art,
    span: f32,
    /// The maps the radar names (MD42).
    maps: &'a hud::MapNames,
    /// A world that wraps (MD43): the radar marks everything at its copy nearest the rider, and
    /// names the maps across a seam.
    wrap: Option<game_render::wrap::Wrap>,
    speedometer: menu::Speedometer,
    names: &'a [Option<String>],
    table: &'a Stunts,
    simulated: bool,
    /// Whether this view carries the join cue (P171).
    join: bool,
    /// Each view's buttons, and the join cue's (P281).
    buttons: &'a [menu::pads::Buttons],
    join_buttons: &'a menu::pads::Buttons,
    /// Whether the Show FPS line is up (P323).
    fps: bool,
    /// The race on, its laps and riders (P327).
    race: Option<&'a menu::RaceSetup>,
    /// P350: the race's laps, which the first seat's Sim counts for every seat, and how many players
    /// that Sim holds ([`race_player`]).
    race_laps: Option<(&'a game_sim::race::Laps, usize)>,
    /// B88: the race's map, where its track has one, and where its AI riders are (`x`, `z`).
    race_map: Option<&'a race_map::RaceMap>,
    race_ai: &'a [[f32; 2]],
    /// P403: the way each view's camera looks along the ground (`x`, `z`), which the arrow back to
    /// the track turns against.
    looks: &'a [[f32; 2]],
}

impl RideHud<'_> {
    /// View `v`'s HUD, its seat `seat`: the odometer and the tracker a frame on, then `draw` given
    /// what it shows. `marker` is the markers' slot display while it is up.
    fn with(&self, seat: &Seat, rig: &mut Rig, v: usize, marker: Option<&MarkerShown>, draw: impl FnOnce(&ride_hud::Shown, &ride_hud::Tracker, Instant)) {
        let now = Instant::now();
        let me = &self.ridden[v];
        let b = me.target.body_point;
        if seat.riding && self.simulated {
            rig.odometer.step([b.x(), b.y(), b.z()]);
        }
        track_score(seat, rig, self.table, now);
        // A split is digital, as the original's code forces it with two riders or more.
        let speedometer = if self.ridden.len() > 1 { menu::Speedometer::Digital } else { self.speedometer };
        let gauges = gauges(seat, rig, speedometer);
        let riders: Vec<ride_hud::Dot> = self
            .ridden
            .iter()
            .enumerate()
            .filter(|(i, _)| *i != v)
            .map(|(_, r)| ride_hud::Dot { at: hud::radar_near(self.wrap, [b.x(), b.z()], [r.target.body_point.x(), r.target.body_point.z()]), ai: false })
            .collect();
        let markers = marker.map(|(pick, filled, _, others, holding, home, cleared)| ride_hud::Panel {
            pick: *pick,
            filled: filled.clone(),
            home: *home,
            cleared: *cleared,
            others: others.iter().map(|&s| (s, self.names.get(s).cloned().flatten())).collect(),
            holding: *holding,
            machine: seat.garage.up.name().to_string(),
        });
        let (map, around) = self.maps.around_in([b.x(), b.z()], self.wrap);
        let blips = self.art.radar.get(v).map_or(&[][..], Vec::as_slice);
        let near_blips: Vec<overlay::Blip> = match self.wrap {
            Some(_) => blips.iter().map(|&k| overlay::Blip { at: hud::radar_near(self.wrap, [b.x(), b.z()], k.at), ..k }).collect(),
            None => Vec::new(),
        };
        let shown = ride_hud::Shown {
            speed: ride_hud::speed_shown(me.speed.0, seat.garage.up == Kind::Bike && seat.sim.rider.crash.is_some()),
            gauges: &gauges,
            own: [b.x(), b.z()],
            forward: [me.target.forward.x(), me.target.forward.z()],
            riders: &riders,
            blips: if self.wrap.is_some() { &near_blips } else { blips },
            span: self.span,
            tag: self.art.tags.get(v).map(overlay::Tag::text).filter(|t| !t.is_empty()),
            offer: self.art.offers.get(v).copied().flatten(),
            challenge: stunt_challenge(&seat.sim),
            markers,
            scale: self.art.scale,
            minimap: self.art.minimap,
            map,
            around,
            join: self.join,
            event: ride_hud::EventShown::of(&seat.sim.event, 0, &seat.sim.rider.score),
            buttons: self.buttons.get(v).cloned().unwrap_or_default(),
            join_buttons: self.join_buttons.clone(),
            fps: self.fps,
            // Laps and places are the race's lap line's (P313): dashes till it counts them.
            race: self.race.map(|r| {
                let card = self.race_laps.and_then(|(l, players)| l.card(race_player(v, players)));
                let (lap, place) = card.map_or((None, None), |c| race_start::shown(c, r.laps));
                let run = card.map_or(0, |c| c.laps.max(0) as u32);
                let warning = card.and_then(ride_hud::RaceWarning::of);
                let look = self.looks.get(v).copied().unwrap_or([me.target.forward.x(), me.target.forward.z()]);
                let off = self.race_laps.and_then(|(l, players)| {
                    let p = race_player(v, players);
                    let e = l.cards.iter().find(|e| e.player == p)?;
                    ride_hud::OffTrackShown::of(&e.card, l.rules.lap.kind, look)
                });
                ride_hud::RaceShown { lap, laps: r.laps, place, riders: r.riders, run, board: seat.sim.race.as_deref().and_then(race_start::board_up), warning, off }
            }),
            // Every human in seat order, the way each faces, and the AI riders (B88).
            race_map: self.race.and(self.race_map).map(|map| race_map::Shown {
                map,
                humans: self
                    .ridden
                    .iter()
                    .map(|r| ([r.target.body_point.x(), r.target.body_point.z()], [r.target.forward.x(), r.target.forward.z()]))
                    .collect(),
                ai: self.race_ai.to_vec(),
            }),
        };
        rig.ride_hud.note_event(now, shown.event.as_ref());
        rig.ride_hud.note_race(now, shown.race.as_ref());
        draw(&shown, &rig.ride_hud, now);
    }
}

/// The freestyle event's start prompt (P155): up while the seat's rider is asked to start it — on
/// the bike, slow, in a stunt zone, no event on — with the hold so far.
fn stunt_challenge(sim: &Sim) -> Option<ride_hud::Challenge> {
    let e = &sim.event;
    e.asks(&sim.event_rider(0)).then(|| ride_hud::Challenge {
        activity: overlay::Activity::Stunt,
        name: "Stunt Competition".into(),
        goal: format!("Score over {} in 2 minutes", ride_hud::grouped(e.target as f32)),
        hold: e.held(0).0,
    })
}

/// The view the join cue (P171) is drawn in: the one in the frame's top right corner, which is the
/// whole frame alone, the top view stacked and the right one side by side.
fn cue_view(rects: &[split::Rect], width: usize) -> usize {
    rects.iter().position(|r| r.y == 0 && r.x + r.w == width).unwrap_or(0)
}

/// The 1 s line's word on seat 0's rider (P212a): of the frames its bike drew in, how many drew no
/// rider over it — all of them is "no rider drawn", some of them says how many, none says nothing.
/// `frames` is (frames the bike drew in, those of them the rider drew none in).
fn rider_left_out(frames: (u32, u32)) -> String {
    match frames {
        (_, 0) => String::new(),
        (bike, none) if none >= bike => " (no rider drawn)".into(),
        (bike, none) => format!(" (no rider drawn in {none} of {bike} frames)"),
    }
}

#[cfg(test)]
mod rider_left_out_line {
    use super::rider_left_out;

    #[test]
    fn the_line_says_when_the_rider_was_not_drawn() {
        assert_eq!(rider_left_out((0, 0)), "");
        assert_eq!(rider_left_out((60, 0)), "");
        assert_eq!(rider_left_out((60, 60)), " (no rider drawn)");
        assert_eq!(rider_left_out((60, 3)), " (no rider drawn in 3 of 60 frames)");
    }
}

/// The track's `hit.dat` — free ride's events: its activities' start zones, the stunt zones and the
/// AI riders' seeker databases — as text, through `read`, for a ride that is not a Race (P338). A
/// Race loads none of them, as the original's does not: no challenge markers, no radar zones, no
/// event prompt.
fn free_ride_hit_dat(racing: bool, read: impl FnOnce() -> Option<Vec<u8>>) -> Option<String> {
    (!racing).then(read).flatten().map(|b| String::from_utf8_lossy(&b).into_owned())
}

#[cfg(test)]
mod free_ride_hit_dat_reads {
    use super::free_ride_hit_dat;

    #[test]
    fn a_race_loads_no_hit_events() {
        let file = || Some(b"[ASZ 0]\nType = HitStunt\n".to_vec());
        assert_eq!(free_ride_hit_dat(true, file), None);
        assert_eq!(free_ride_hit_dat(false, file).as_deref(), Some("[ASZ 0]\nType = HitStunt\n"));
        assert_eq!(free_ride_hit_dat(false, || None), None);
        // Nothing for a race's zones, its event or its seeker world to build from.
        let none = super::free_ride_hit_dat(true, file).unwrap_or_default();
        assert!(super::portal::spots(&none).is_empty());
        assert!(super::overlay::zones(&none).is_empty());
        assert!(super::portal::stunt_event(&[], &none).zones.is_empty());
    }
}

/// The view's HUD tracker a frame on from its seat's score card (P121, P68): each view follows its
/// own rider's, so a split or an online ride shows every player their own tricks.
fn track_score(seat: &Seat, rig: &mut Rig, table: &Stunts, now: Instant) {
    // A trick pack's extras (MD16) are named by the rider's set, as the ride log names them.
    let set = &seat.sim.rider.set;
    rig.ride_hud.update(now, &seat.sim.rider.score, |id| {
        let t = game_sim::trick::Trick(id);
        match t.extra().and_then(|_| set.stunt(t)) {
            Some(stunt) => stunt.display_name.clone(),
            None => table.display_name(0, t).to_string(),
        }
    });
}

/// What the speedometer reads off a seat's rider for the preload meter (V53): nothing on the
/// plane, where the original shows no meter.
fn preload_sense(seat: &Seat) -> overlay::PreloadSense {
    match seat.garage.up {
        Kind::Bike => overlay::PreloadSense::of(
            &seat.sim.rider.ride.air,
            seat.sim.phy.air.max_preload.0,
            seat.sim.rider.state.wreck.is_some(),
        ),
        _ => overlay::PreloadSense::default(),
    }
}

/// What view `v`'s radar marks besides the riders (P92): the activities' start zones as the original
/// shows them to a player who has started none (`zones`, [`overlay::shown_zones`]), every plane
/// standing with nobody in it — every bay shown (P103), `bays` — every bike whose rider is in the
/// plane — the view's own too, as the original marks its own player's — and the view's own player's
/// session markers (P88), each slot its own colour and number, the selected one ringed (P94). `pick`
/// is the markers' selection, as the slot display takes it, or `None` for a view that shows no markers.
fn radar_blips(seats: &[Seat], bays: &[vehicle::Bay], v: usize, zones: &[overlay::Zone], pick: Option<markers::Pick>) -> Vec<overlay::Blip> {
    use overlay::{Blip, Icon};
    let ground = |at: Vf| [at.x(), at.z()];
    let view = &seats[v];
    // In the original's order, each over the one before: the machines, the bikes, the zones.
    let mut out = Vec::new();
    // A plane left, and a bike left, are nowhere (P102): the machines standing are the bays'.
    for bay in bays {
        out.push(Blip { icon: Icon::Machine(bay.machine, bay.livery), at: ground(bay.spawn.at) });
    }
    let zones = overlay::shown_zones(zones, view.garage.up != Kind::Bike);
    out.extend(zones.into_iter().map(|z| Blip { icon: Icon::Activity(z.activity), at: z.at }));
    if let Some(pick) = pick {
        out.extend(overlay::marker_blips(&view.sim.markers, pick));
    }
    out
}

/// The ground's height under `x`, `z` for a portal's disc (V51), from the ride's own terrain query
/// looking down from `y`; `None` off the terrain, where the query answers its no-ground depth.
fn portal_ground(place: &mut dyn sim_world::World, x: f32, y: f32, z: f32) -> Option<f32> {
    let (on, _) = place.ground(Vf::new(x, y, z, 1.0));
    (on.y() > -1.0e5).then(|| on.y())
}

/// What view `v` sees of the portals (V51): the start zones the original shows its player (not the
/// machine race's while they are in a machine, [`portal::shown`]) and the player's own markers'.
fn portal_glows(art: &portal::Art, zones: &[portal::Portal], marked: &[Option<portal::Portal>], in_machine: bool, camera: &Camera, seconds: f32) -> Vec<game_render::glow::Glow> {
    let (eye, at) = (camera.eye, camera.at);
    let forward = [at.x - eye.x, at.y - eye.y, at.z - eye.z];
    let race = |p: &&portal::Portal| in_machine && p.kind == portal::Kind::Zone(overlay::Activity::Race);
    let shown = zones.iter().filter(|p| !race(p)).chain(marked.iter().flatten());
    shown.flat_map(|p| p.glows(art, [eye.x, eye.y, eye.z], forward, seconds)).collect()
}

/// One local player's half of the picture (V22): the body and bike posed for them, the cameras that
/// follow them, their overlay, and the models their pose is skinned into — the first player's are the
/// ones the archives loaded, every other player's a copy under a name of its own.
struct Rig {
    body: Option<Body>,
    chassis: Option<Chassis>,
    camera: Race,
    plane_camera: Option<Race>,
    /// The helicopter's own camera (P216), on `HeloCPresets.ini`, while this player has one. It
    /// shares the plane's framing, field-of-view ease and look-back slots.
    heli_camera: Option<Race>,
    /// The seat's plane's and helicopter's own follow-camera files where each flies off a flier pack
    /// that has one (MD108, `Cam\FC_BiplaneDefault.pb`): what their cameras' presets are read from in
    /// place of the disc's ([`own_flier_cameras`]).
    flier_cameras: [Option<Vec<u8>>; 2],
    /// The cars' own cameras (S246), one a car kind this player can drive, each on its kind's presets
    /// file ([`chase::car_presets`]). They share the bike's framing, field-of-view ease and look-back
    /// slots; a car without one is followed by the bike's.
    car_cameras: Vec<(Kind, Race)>,
    /// MX vs. ATV Untamed's follow cameras, one a machine kind whose pack's camera file is in
    /// Untamed's slow/fast layout: the quad's `Cam\FC_ATVDefault.pb` (MD251), an Untamed car's
    /// `Cam\FC_<kind>Default.pb` (MD257). Each draws its machine's view; the machine's entry in
    /// `car_cameras` still holds the preset, the look-back and the stick ([`chase::untamed_follow`]);
    /// the framing reaches it in [`frame_cars`] (MD256).
    untamed_cameras: Vec<(Kind, chase::UntamedCamera)>,
    /// The camera the screen switches to while this player's rider is down (V31).
    wreck_camera: chase::WreckCamera,
    /// How this player's two follow cameras' presets are framed now (P82), the bike's and the
    /// plane's: the original's as they were read, until the frame lays the player's own over them.
    framing: (chase::Framing, chase::Framing),
    /// The seat's own camera presets laid over the two follow cameras' now (P163): the disc presets'
    /// own numbers, the player's own presets, and what the camera button cycles: none until a front
    /// end's Camera page has some.
    camera_presets: (Vec<menu::cameras::Own>, menu::cameras::Cycle),
    /// Whether the two cameras were put on the presets the seat was last left on (P163).
    camera_started: bool,
    /// The two follow cameras' fields of view easing over a framing change (P119), the bike's and the
    /// plane's.
    fov_ease: (chase::FovEase, chase::FovEase),
    /// The look-back button on the two follow cameras (P78), the bike's and the plane's.
    look_back: (chase::LookBack, chase::LookBack),
    /// The other-camera button and the thrill camera it brings up over the bike's follow camera (P157).
    thrill: chase::OtherCamera,
    /// The first-person camera out of `fppreset.ini` (P384), which the camera button walks onto after
    /// the bike's presets.
    first_person: chase::FirstPersonCamera,
    /// The distance this player's odometer shows (V26).
    odometer: overlay::Odometer,
    /// This player's preload meter, a tick at a time (V53).
    preload_meter: overlay::PreloadMeter,
    /// This player's pilot's lean in the plane, a tick at a time (V78).
    pilot_lean: vehicle::PilotLean,
    /// This player's ride HUD over time (P121): the trick pop-up, the score's flash, the camera toast.
    ride_hud: ride_hud::Tracker,
    bike_model: String,
    body_model: Option<String>,
    /// What bolts onto this player's chassis, each part under the model name it is drawn from: the
    /// first player's `.sub`, or the garage pick's own bike's (P37).
    parts: Vec<game_render::scene::Part>,
    /// A game modifier reaches this player's ride (P55): the overlay says it is modified.
    modified: bool,
}

impl Rig {
    /// The camera the machine `up` is followed by: the plane's own, if this player has one, or the
    /// bike's.
    fn follow(&self, up: Kind) -> &Race {
        match (up, &self.plane_camera, &self.heli_camera, self.car_cameras.iter().find(|(k, _)| *k == up)) {
            (Kind::Biplane, Some(cam), _, _) | (Kind::Kiowa, _, Some(cam), _) | (_, _, _, Some((_, cam))) => cam,
            _ => &self.camera,
        }
    }

    fn follow_mut(&mut self, up: Kind) -> &mut Race {
        match (up, &mut self.plane_camera, &mut self.heli_camera, self.car_cameras.iter_mut().find(|(k, _)| *k == up)) {
            (Kind::Biplane, Some(cam), _, _) | (Kind::Kiowa, _, Some(cam), _) | (_, _, _, Some((_, cam))) => cam,
            _ => &mut self.camera,
        }
    }
}

/// One of a one-player race's AI riders as the picture has it (V128): player `player` of the first
/// seat's Sim (P313a), its body and bike posed as a seat's [`Rig`] poses its own — the body's machine
/// and the chassis' off the rider the Sim steps — and drawn in models of its own (P374), or the first
/// seat's bike, parts and rider models, which on the GPU are shared and posed by node matrices of
/// their own.
struct AiRig {
    player: usize,
    body: Option<Body>,
    chassis: Option<Chassis>,
    /// P374: the bike, parts and body models it is drawn in — its own gear and bike, as the original's
    /// load draws them, else the first seat's.
    bike_model: String,
    parts: Vec<game_render::scene::Part>,
    body_model: Option<String>,
}

/// What the picture shows of one seat at a tick (P52), kept from the tick before the last so a drawn
/// frame can blend it into the last.
#[derive(Clone)]
struct Shown {
    /// Where the bike is: where the wreck body has taken it while the rider is down (S53), and
    /// where the ride has it otherwise.
    bike: M4,
    /// The chassis' node pose, empty before the chassis' first frame.
    chassis: Vec<M4>,
    /// The body's pose as the GPU draws it — thrown by the ragdoll's bones while the rider is down,
    /// on the bike otherwise — or none: not posed yet, no body, or the software path, which skins at
    /// the draw.
    body: Option<Vec<M4>>,
    /// Whether `body` is the ragdoll's, thrown off the bike, which is blended where it is in the world
    /// rather than where it is on the bike (P120, [`pace::Blend::thrown`]).
    thrown: bool,
}

impl Shown {
    fn of(seat: &Seat, rig: &Rig, assets: &Assets, ragdolled: Option<&game_render::rider::Ragdolled>, poses: bool) -> Shown {
        Shown::of_rider(&seat.sim.rider, rig.body.as_ref(), rig.chassis.as_ref(), assets, ragdolled, poses)
    }

    /// [`Shown::of`] for any rider, with the body and chassis posed for it: a seat's, or an AI
    /// rider's (V128).
    fn of_rider(
        rider: &game_sim::rider::Rider,
        body: Option<&Body>,
        chassis: Option<&Chassis>,
        assets: &Assets,
        ragdolled: Option<&game_render::rider::Ragdolled>,
        poses: bool,
    ) -> Shown {
        let rig_chassis = chassis;
        let bike = match &rider.crash {
            Some(crash) => chassis_wrecked(crash),
            None => chassis_at(&rider.ride),
        };
        if !poses {
            return Shown { bike, chassis: Vec::new(), body: None, thrown: false };
        }
        let chassis = rig_chassis.map_or(Vec::new(), |c| c.world.clone());
        let down = match (rider.drawn_ragdoll(), &rider.ragdoll_kit, ragdolled) {
            (Some(doll), Some(kit), Some(rigged)) => Some((doll.nodes(kit), rigged)),
            _ => None,
        };
        let riding = riding_bones_of(rider, ragdolled).filter(|_| down.is_none());
        let body = match (body, down.as_ref().or(riding.as_ref())) {
            (Some(body), Some((bones, rigged))) => Some(body.ragdoll_palette(rigged, bones, bike)),
            (Some(body), None) if body.posed => {
                let grips = match rig_chassis {
                    Some(chassis) => chassis_grips(chassis),
                    None => match assets.models.get(CHASSIS) {
                        Some(loaded) => anchors_of(&Skeleton::of(&loaded.model), &[]),
                        None => Default::default(),
                    },
                };
                Some(body.palette(Some(&grips)))
            }
            _ => None,
        };
        let thrown = body.is_some() && down.is_some();
        Shown { bike, chassis, body, thrown }
    }

    /// From this, the tick before the last, to `now`, the last, when the seat's [`pace::Cut`] says
    /// the two are no jump apart. A rider thrown at both is blended in the world, off the bike that
    /// tumbles beside them; one on the bike, on the bike.
    fn blend(&self, now: &Shown, by: &pace::Blend) -> Shown {
        let bike = by.slide(self.bike, now.bike);
        Shown {
            bike,
            chassis: by.pose(&self.chassis, &now.chassis),
            body: match (&self.body, &now.body) {
                (Some(was), Some(is)) if self.thrown && now.thrown => Some(by.thrown(was, self.bike, is, now.bike, bike)),
                (Some(was), Some(is)) => Some(by.pose(was, is)),
                (_, is) => is.clone(),
            },
            thrown: now.thrown,
        }
    }
}

/// **A body lent to its rider's step** (B43, [`rider::Poser`]): posed (Body::ride, its riding
/// skeleton) inside the rider's tick, before the riding ragdoll's step, with the controls the bike
/// rode. `posed` says the step reached it, and the shell then leaves that pose as the tick's.
///
/// The bike's chassis goes with it (S474a): posed after the body, off this tick's motion frame, so
/// the riding step is held to this tick's drawn root and grips ([`ride_holds_of`]), as the original's
/// request root is posed at the crossup of the tick it is filled on, and not to the last tick's.
struct LentBody {
    body: Body,
    doll: game_render::rider::Ragdolled,
    chassis: Option<Chassis>,
    posed: bool,
}

impl rider::Poser for LentBody {
    fn pose(&mut self, rider: &mut Rider, c: &Controls, dt: F) {
        self.body.ride(dt, rider, c, rider::Gate::default());
        if rider.ragdoll_kit.is_some() {
            rider.skeleton = Some(Arc::new(self.body.ragdoll_posed(&self.doll)));
        }
        if let Some(chassis) = &mut self.chassis {
            ride_chassis_under(chassis, &mut self.body, rider, dt);
            if rider.ragdoll_kit.is_some() {
                rider.holds = ride_holds_of(Some(chassis)).map(Arc::new);
            }
        }
        self.posed = true;
    }

    fn into_any(self: Box<Self>) -> Box<dyn std::any::Any> {
        self
    }
}

/// Lend `body` and `chassis` to `rider`'s next step (B43, S474a), when the rider has a riding ragdoll
/// to pose for. Answers whether they were lent.
fn lend_body(body: &mut Option<Body>, chassis: &mut Option<Chassis>, original_wheels: bool, rider: &mut Rider, ragdolled: Option<&game_render::rider::Ragdolled>) -> bool {
    // With the riding ragdoll off there is no riding step to pose for.
    let (Some(doll), true, Some(_)) = (ragdolled, rider.ragdoll_kit.is_some() && riding_ragdoll_on(), body.as_ref()) else { return false };
    let body = body.take().expect("a body to lend");
    let chassis = chassis.take().map(|mut c| {
        c.original_wheels = original_wheels;
        c
    });
    rider.poser.0 = Some(Box::new(LentBody { body, doll: doll.clone(), chassis, posed: false }));
    true
}

/// [`lend_body`] for a tick on the sim thread (P382): the body and chassis go with their rider, and a
/// copy of each as the last tick left it stays behind for the pictures drawn meanwhile, which
/// [`take_body`] puts the lent ones back over when the tick lands.
fn lend_body_kept(body: &mut Option<Body>, chassis: &mut Option<Chassis>, original_wheels: bool, rider: &mut Rider, ragdolled: Option<&game_render::rider::Ragdolled>) -> bool {
    // Copied only where it will be lent: a ride without the riding ragdoll lends nothing.
    let lends = ragdolled.is_some() && rider.ragdoll_kit.is_some();
    let kept = lends.then(|| body.clone()).flatten();
    let kept_chassis = lends.then(|| chassis.clone()).flatten();
    let lent = lend_body(body, chassis, original_wheels, rider, ragdolled);
    if lent {
        *body = kept;
        *chassis = kept_chassis;
    }
    lent
}

/// [`lend_body`]'s body and chassis back from `rider` after its step: whether the step posed them.
fn take_body(body: &mut Option<Body>, chassis: &mut Option<Chassis>, rider: &mut Rider) -> bool {
    let lent = rider.poser.0.take().expect("the lent body is still on its rider");
    let lent = lent.into_any().downcast::<LentBody>().expect("only the shell lends a body");
    *body = Some(lent.body);
    if lent.chassis.is_some() {
        *chassis = lent.chassis;
    }
    lent.posed
}

/// One frame of a ridden bike under its body (V9, S253a), as the shell poses it after the body: in
/// the trick the body's machine chose (V64), at the rider's two axes (P29), off the rider's motion
/// driver; then whether the drawn hands stay on the bars (MD41).
fn ride_chassis_under(chassis: &mut Chassis, body: &mut Body, rider: &Rider, dt: F) {
    let want = chassis.want_under(&rider.ride, &rider.tricks, rider.body.veh.want);
    let request = chassis.riding_under(rider, want);
    chassis.ride(dt, want, &request, rider, Drive::of(&rider.ride));
    body.bare = chassis.bare_under(&rider.body.veh);
}

/// One frame of the race's AI riders' bodies and bikes (V128): each [`AiRig`]'s body machine and
/// chassis run off its player's rider in `sim`, as the shell's frame runs a seat's (Body::ride,
/// Chassis::ride), with the controls its brain's levers stand at now. The riding ragdoll's
/// skeleton, holds and drawn nodes are handed back the same way. A rig whose body was posed inside
/// its rider's step (B43, `posed`, in rig order) is not posed again.
fn ai_ride(rigs: &mut [AiRig], sim: &mut Sim, dt: F, ragdolled: Option<&game_render::rider::Ragdolled>, original_wheels: bool, posed: &[bool]) {
    for (k, rig) in rigs.iter_mut().enumerate() {
        let i = rig.player;
        if i == 0 || i >= sim.players() {
            continue;
        }
        let hands = pilot_hands(sim, i).unwrap_or_default();
        let rider = &mut sim.others[i - 1].rider;
        if let Some(body) = &mut rig.body {
            if !posed.get(k).copied().unwrap_or(false) {
                body.ride(dt, rider, &hands, rider::Gate::default());
                if let (Some(doll), true) = (ragdolled, rider.ragdoll_kit.is_some()) {
                    rider.skeleton = Some(Arc::new(body.ragdoll_posed(doll)));
                }
            }
            body.drawn = riding_bones_of(rider, ragdolled).map(|(bones, rigged)| body.ragdoll_palette(rigged, &bones, chassis_at(&rider.ride)));
        }
        // Posed inside its rider's step with the body (S474a): the tick's pose, left as it is.
        if let Some(chassis) = rig.chassis.as_mut().filter(|_| !posed.get(k).copied().unwrap_or(false)) {
            let ride = &rider.ride;
            let want = match rig.body {
                Some(_) => chassis.want_under(ride, &rider.tricks, rider.body.veh.want),
                None => chassis.want_with_pack(ride, &rider.tricks),
            };
            let request = chassis.riding_under(rider, want);
            chassis.original_wheels = original_wheels;
            chassis.ride(dt, want, &request, rider, Drive::of(ride));
            if let Some(body) = &mut rig.body {
                body.bare = chassis.bare_under(&rider.body.veh);
            }
        }
        if rider.ragdoll_kit.is_some() {
            rider.holds = ride_holds_of(rig.chassis.as_ref()).map(Arc::new);
        }
    }
}

/// The controls player `i`'s brain hands its bike now, when a brain rides it (V133): an AI rider's,
/// or the first player's under `--race-bot`. Its body machine reads them as a seat's reads the pad.
fn pilot_hands(sim: &Sim, i: usize) -> Option<Controls> {
    let pilot = sim.ai.as_deref()?.pilots.iter().find(|(p, _)| *p == i).map(|(_, p)| p)?;
    Some(game_sim::ai::ride_controls(&pilot.levers, pilot.racer.habits.clutch))
}

/// What the picture shows of each of the race's AI riders now (V128), in [`AiRig`] order: [`Shown`]
/// off its rider in the first seat's Sim, `sim`.
fn ai_shown(rigs: &[AiRig], sim: &Sim, assets: &Assets, ragdolled: Option<&game_render::rider::Ragdolled>) -> Vec<Shown> {
    rigs.iter()
        .filter(|r| r.player < sim.players())
        .map(|r| Shown::of_rider(sim.rider_of(r.player), r.body.as_ref(), r.chassis.as_ref(), assets, ragdolled, true))
        .collect()
}

/// An AI rider's bike, its parts and its body as actors (V128), as a seat's are drawn: in its own
/// models (P374), posed by the AI rider's own `shown` node matrices, pushed onto `poses`.
fn ai_actors<'a>(ai: &'a AiRig, shown: Shown, alpha: f32, assets: &Assets, poses: &mut Vec<Vec<M4>>) -> Vec<Actor<'a>> {
    let mut actors = Vec::new();
    let bike_at = shown.bike;
    let pose = (!shown.chassis.is_empty()).then(|| {
        poses.push(shown.chassis.clone());
        poses.len() - 1
    });
    actors.push(Actor { model: ai.bike_model.as_str(), at: bike_at, pose, lod_from: None, alpha, casts: true });
    let node_now = |name: &str| -> Option<M4> {
        let blended = ai.chassis.as_ref().and_then(|c| c.stance.set.skeleton.find(name));
        blended.and_then(|j| shown.chassis.get(j).copied()).or_else(|| {
            let model = &assets.models.get(&ai.bike_model)?.model;
            let i = model.nodes.iter().position(|n| n.name.eq_ignore_ascii_case(name))?;
            Some(model.world(i))
        })
    };
    for part in &ai.parts {
        let at = node_now(&part.placement).map_or(bike_at, |node| node.mul(bike_at));
        actors.push(Actor { model: part.model.as_str(), at, pose: None, lod_from: None, alpha, casts: true });
    }
    if let (Some(pose), Some(model)) = (shown.body, &ai.body_model) {
        poses.push(pose);
        actors.push(Actor { model: model.as_str(), at: bike_at, pose: Some(poses.len() - 1), lod_from: None, alpha, casts: true });
    }
    actors
}

/// **What the drawn bike hands the riding ragdoll** (S109, S110): the chassis' "Bike" node (below the
/// chassis node) and its grips and pegs as they are drawn this frame, in the chassis' model frame. The
/// rider's next frame steps its riding ragdoll held to them ([`game_sim::rider::Rider::holds`]), which is
/// what a wreck is thrown from. `None` before the chassis has a frame or without all four holds.
fn ride_holds(rig: &Rig) -> Option<game_sim::ragdoll_riding::Holds> {
    ride_holds_of(rig.chassis.as_ref())
}

/// [`ride_holds`] off any chassis: a seat's, or an AI rider's (V128).
fn ride_holds_of(chassis: Option<&Chassis>) -> Option<game_sim::ragdoll_riding::Holds> {
    let chassis = chassis?;
    let [Some(foot_l), Some(foot_r), Some(hand_l), Some(hand_r)] = chassis_grips(chassis) else { return None };
    let point = |a: V3| Vf::new(a.x, a.y, a.z, 1.0);
    let root = chassis.nodes.root.and_then(|i| chassis.world.get(i));
    let root = root.map_or(game_sim::math::Mat4::IDENTITY, |r| game_sim::math::Mat4(r.0.map(Vf)));
    Some(game_sim::ragdoll_riding::Holds { root, hands: [point(hand_l), point(hand_r)], feet: [point(foot_l), point(foot_r)] })
}

/// Whether the riding rider is drawn from the riding ragdoll, as the original's is (S90): **on by
/// default** since the user lifted the 10-24 ruling on 2026-11-02 ("make sure we match or close to
/// match the original springyness"). `OPENMX_RIDING_RAGDOLL=0` draws the clip pose as it was written
/// instead (V63). It was off from 2026-10-23 ("our guy is super floppy") while the put-back entry was wrong;
/// S201 matched the entry, and game-sim's `riding_spring` tests hold the body's give and settle to the
/// original's over S74's and S201's put-backs, plain riding and landings.
fn riding_ragdoll_on() -> bool {
    riding_ragdoll_asked(std::env::var_os("OPENMX_RIDING_RAGDOLL").as_deref())
}

/// [`riding_ragdoll_on`] on the variable's value: only an explicit `0` turns the riding ragdoll off.
fn riding_ragdoll_asked(var: Option<&std::ffi::OsStr>) -> bool {
    var.is_none_or(|v| v != "0")
}

#[cfg(test)]
mod riding_ragdoll_default {
    use super::riding_ragdoll_asked;
    use std::ffi::OsStr;

    /// The user's call (2026-11-02): the riding rider is the riding ragdoll, as the original's is,
    /// unless `OPENMX_RIDING_RAGDOLL=0` asks for the clip pose.
    #[test]
    fn riding_ragdoll_is_on_by_default() {
        assert!(riding_ragdoll_asked(None), "the riding ragdoll is not drawn with no variable set");
        for on in ["", "1", "true", "yes", "on"] {
            assert!(riding_ragdoll_asked(Some(OsStr::new(on))), "OPENMX_RIDING_RAGDOLL={on} draws the clip");
        }
        assert!(!riding_ragdoll_asked(Some(OsStr::new("0"))));
    }
}

/// The riding ragdoll's nodes to draw the body from, once it has been placed (S109).
fn riding_bones<'a>(
    seat: &Seat,
    ragdolled: Option<&'a game_render::rider::Ragdolled>,
) -> Option<(Vec<game_sim::math::Mat4>, &'a game_render::rider::Ragdolled)> {
    riding_bones_of(&seat.sim.rider, ragdolled)
}

/// [`riding_bones`] for any rider: a seat's, or an AI rider's (V128).
fn riding_bones_of<'a>(
    rider: &game_sim::rider::Rider,
    ragdolled: Option<&'a game_render::rider::Ragdolled>,
) -> Option<(Vec<game_sim::math::Mat4>, &'a game_render::rider::Ragdolled)> {
    match (&rider.riding, &rider.ragdoll_kit, ragdolled) {
        (Some(r), Some(kit), Some(rigged)) if riding_ragdoll_on() && r.placed() && rider.drawn_ragdoll().is_none() => {
            Some((r.nodes(kit), rigged))
        }
        _ => None,
    }
}

/// `--trace-picture`'s line for a drawn frame (P120): the first player's bike, the middle of their
/// rider's nodes and their camera as drawn, and the bike's and the rider's spots at the two ticks the
/// frame is blended between, which a test reads to prove the picture never steps back.
#[allow(clippy::too_many_arguments)]
fn trace_picture(
    seats: &[Seat],
    rigs: &[Rig],
    assets: &Assets,
    ragdolled: Option<&game_render::rider::Ragdolled>,
    before: &[Shown],
    cameras: &[Camera],
    cut: &[bool],
    blend: &pace::Blend,
    tick: u64,
    before_planes: &[Option<M4>],
    before_helis: &[Option<(M4, Rotor)>],
) {
    let (Some(seat), Some(rig), Some(camera)) = (seats.first(), rigs.first(), cameras.first()) else { return };
    let now = Shown::of(seat, rig, assets, ragdolled, true);
    let was = before.first().unwrap_or(&now);
    let cut = cut.first().copied().unwrap_or(true);
    let shown = if cut { now.clone() } else { was.blend(&now, blend) };
    let spot = |m: &M4| format!("{:.3} {:.3} {:.3}", m.0[3][0], m.0[3][1], m.0[3][2]);
    let p3 = |v: V3| format!("{:.3} {:.3} {:.3}", v.x, v.y, v.z);
    // The middle of the rider's nodes, in the world.
    let body = |s: &Shown| {
        let nodes = s.body.as_ref().filter(|b| !b.is_empty())?;
        let sum = nodes.iter().map(|m| m.mul(s.bike)).fold(V3 { x: 0.0, y: 0.0, z: 0.0 }, |a, m| {
            a.add(V3 { x: m.0[3][0], y: m.0[3][1], z: m.0[3][2] })
        });
        Some(sum.scale(1.0 / nodes.len() as f32))
    };
    let rider = match (body(was), body(&now), body(&shown)) {
        (Some(a), Some(b), Some(d)) => format!("rider from {} to {} drawn {}", p3(a), p3(b), p3(d)),
        _ => "rider none".to_string(),
    };
    println!(
        "picture: tick {tick} blend {:.4} cut {} down {} bike from {} to {} drawn {} eye {} at {} {rider}",
        blend.0,
        cut as u8,
        seat.sim.rider.crash.is_some() as u8,
        spot(&was.bike),
        spot(&now.bike),
        spot(&shown.bike),
        p3(camera.eye),
        p3(camera.at),
    );
    // And the rider's drawn nodes on the bike, each its spot in the bike's frame (P270): what a test
    // reads a put-back's pose by, whatever the bike turned through.
    if let Some(nodes) = shown.body.as_ref().filter(|b| !b.is_empty()) {
        let at: Vec<String> = nodes.iter().map(|m| format!("{:.3} {:.3} {:.3}", m.0[3][0], m.0[3][1], m.0[3][2])).collect();
        println!("picture pose: tick {tick} cut {} nodes {} {}", cut as u8, nodes.len(), at.join(" "));
    }
    // And whether each seat's rider is drawn from the riding ragdoll's nodes (S109, P133 online), in
    // seat order.
    let riding: Vec<String> = seats.iter().map(|s| u8::from(riding_bones(s, ragdolled).is_some()).to_string()).collect();
    println!("picture riding: tick {tick} {}", riding.join(" "));
    // And the plane while it is flown, as its draw takes it: from the tick before to this one, and
    // slid between them unless the seat cuts.
    if let Some(plane) = seat.garage.plane_flown() {
        let now = plane_at(plane);
        let was = before_planes.first().copied().flatten();
        let drawn = was.filter(|_| !cut).map_or(now, |b| blend.slide(b, now));
        println!(
            "picture plane: tick {tick} blend {:.4} cut {} from {} to {} drawn {} eye {} at {}",
            blend.0,
            cut as u8,
            was.as_ref().map_or_else(|| "none".to_string(), spot),
            spot(&now),
            spot(&drawn),
            p3(camera.eye),
            p3(camera.at),
        );
    }
    // And the helicopter's the same (P216b).
    if let Some(heli) = seat.garage.heli_up()
        && let Some(now) = heli_at(heli)
    {
        let was = before_helis.first().copied().flatten();
        let drawn = heli_drawn(heli, was.filter(|_| !cut), blend).map_or(now, |(m, _)| m);
        println!(
            "picture heli: tick {tick} blend {:.4} cut {} from {} to {} drawn {} eye {} at {}",
            blend.0,
            cut as u8,
            was.as_ref().map_or_else(|| "none".to_string(), |(m, _)| spot(m)),
            spot(&now),
            spot(&drawn),
            p3(camera.eye),
            p3(camera.at),
        );
    }
}

/// The spots a seat's [`pace::Cut`] measures a tick's move by: where its machine is — the plane
/// while it is flown, the bike (or its wreck) otherwise — and where its camera is and looks.
fn cut_spots(seat: &Seat, bike: M4, camera: Option<&Camera>) -> [V3; 3] {
    let heli = seat.garage.heli_up().and_then(heli_at);
    let machine = match (seat.garage.plane_flown(), heli) {
        (Some(plane), _) => vector(plane.at),
        (None, Some(m)) => V3 { x: m.0[3][0], y: m.0[3][1], z: m.0[3][2] },
        (None, None) => V3 { x: bike.0[3][0], y: bike.0[3][1], z: bike.0[3][2] },
    };
    match camera {
        Some(c) => [machine, c.eye, c.at],
        None => [machine; 3],
    }
}

/// How far `plane` jumped over the last tick, if it moved further than it flies (P125): its spot
/// `before` the tick (where it was drawn, [`plane_at`]) against where it is ([`pace::jump`]), its
/// speed over the tick's `dt` the move it was making. What a marker's put-back or an Up onto another
/// player does, offline, on a tape and online alike.
fn plane_jumped(before: Option<M4>, plane: &Plane, dt: F) -> Option<V3> {
    let b = before?;
    pace::jump(V3 { x: b.0[3][0], y: b.0[3][1], z: b.0[3][2] }, vector(plane.at), plane.speed().0 * dt.0)
}

/// The whole widths a bike moved over a frame on a world that wraps (MD29), `[x, 0, z]` in feet:
/// a seam's move, which a frame's own riding never comes near (half the world). `None` with none.
fn seam_moved((wrap, side): ([bool; 2], [f32; 2]), was: Option<M4>, now: Vf) -> Option<[f32; 3]> {
    let was = was?;
    let lap = |axis: usize, d: f32| if wrap[axis] && d.abs() > side[axis] / 2.0 { (d / side[axis]).round() * side[axis] } else { 0.0 };
    let by = [lap(0, now.x() - was.0[3][0]), 0.0, lap(1, now.z() - was.0[3][2])];
    (by != [0.0; 3]).then_some(by)
}

/// The whole widths a seat's machine moved over a seam this tick (MD29, MD44): the plane's while it
/// is flown, from its spot `plane` before the tick, else the bike's from `bike` ([`seam_moved`]). The
/// helicopter's, flown, is the plane's: `plane` is then its spot before the tick (P216b). A driven
/// car's is its own, from its spot `car` before the tick (MD120).
fn seat_seam(seams: ([bool; 2], [f32; 2]), seat: &Seat, bike: Option<M4>, plane: Option<M4>, car: Option<M4>) -> Option<[f32; 3]> {
    let driven = seat.garage.car_up().and_then(|c| c.driven.as_ref());
    match (seat.garage.plane_flown(), seat.garage.heli_up().and_then(|h| h.matrix()), driven) {
        (Some(p), _, _) => seam_moved(seams, plane, p.at),
        (None, Some(m), _) => seam_moved(seams, plane, m.0[3]),
        (None, None, Some(m)) => seam_moved(seams, car, m.matrix.0[3]),
        (None, None, None) => seam_moved(seams, bike, seat.sim.bike_pos()),
    }
}

/// What the picture slides from, moved `by` a seam the seat's machine crossed this tick: the
/// machine's spot before the tick — the plane's when `flying`, the bike's otherwise, so a parked one
/// stays put — the camera before it, and the spots the seat's cut is measured from. The tick is
/// then drawn slid from just short of the seam to just past it, as any other tick, and does not cut
/// (P120): before, a crossing cut the seat's picture, so its frames between the two ticks all showed
/// the later one — the plane (or bike) stepped two frames' way and stood a frame.
fn seam_carry(by: [f32; 3], flying: bool, before: Option<&mut Shown>, plane: Option<&mut Option<M4>>, camera: Option<&mut Camera>, cut: Option<&mut pace::Cut>) {
    let d = V3 { x: by[0], y: by[1], z: by[2] };
    let carried = |m: &mut M4| {
        m.0[3][0] += by[0];
        m.0[3][2] += by[2];
    };
    match (flying, plane, before) {
        (true, Some(Some(p)), _) => carried(p),
        (false, _, Some(b)) => carried(&mut b.bike),
        _ => {}
    }
    if let Some(c) = camera {
        c.eye = c.eye.add(d);
        c.at = c.at.add(d);
    }
    if let Some(c) = cut {
        c.carry(d);
    }
}

/// A world that wraps (MD29) as its draw takes it (MD43): which axes, and its sides.
fn drawn_wrap(t: &game_sim::tiles::Tiled) -> Option<game_render::wrap::Wrap> {
    game_render::wrap::Wrap::of(t.wraps(), t.extent().map(|v| v.0))
}

/// P312 (opentennis's B492): a player's build (`ship`: tools/build.sh, tools/ios-ipa.sh) ignores the
/// developers' `OPENMX_*` variables (fixtures, pad roots, update servers, faked updates, button
/// styles…): dropped before anything reads them, so a stray one on a player's machine changes nothing.
/// Kept: `docs/`'s texture reload, as the Android app keeps it (`android.rs`, P308). The page has no
/// environment, and the Android app drops its own in `android_main`.
#[cfg(not(any(target_arch = "wasm32", target_os = "android")))]
fn dev_env() {
    const KEEP: [&str; 1] = ["OPENMX_TEXTURE_RELOAD"];
    if !cfg!(feature = "ship") {
        return;
    }
    let names: Vec<String> = std::env::vars_os()
        .filter_map(|(k, _)| k.into_string().ok())
        .filter(|k| k.starts_with("OPENMX_") && !KEEP.contains(&k.as_str()))
        .collect();
    for k in &names {
        // SAFETY: the first thing `main` does, before the shell starts a thread.
        #[allow(unsafe_code)]
        unsafe {
            std::env::remove_var(k)
        };
    }
    if !names.is_empty() {
        eprintln!("openmx: a player's build, ignoring {}", names.join(" "));
    }
}

#[cfg(any(target_arch = "wasm32", target_os = "android"))]
fn dev_env() {}

/// When the shell started (P283): the first call's moment, which `main` makes.
fn launched() -> Instant {
    static AT: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
    *AT.get_or_init(Instant::now)
}

/// The most memory the shell has held so far and holds now (P283), as Linux counts it
/// (`/proc/self/status`'s VmHWM and VmRSS): what a Steam Deck's log shows of a world's load. On an
/// iPhone (P301) it is the footprint iOS closes the app by, which counts the GPU's memory too, and
/// what is left of it.
fn peak_memory() -> String {
    #[cfg(target_os = "ios")]
    if let Some(f) = openmx_ios::footprint() {
        let gpu = openmx_ios::gpu_bytes().map(|b| format!(" ({} MB of it the GPU's)", b >> 20)).unwrap_or_default();
        return format!("peak {} MB, now {} MB{gpu}, {} MB left before iOS closes the app", f.peak >> 20, f.now >> 20, f.left >> 20);
    }
    let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    let kb = |key: &str| status.lines().find_map(|l| l.strip_prefix(key)?.trim().strip_suffix("kB")?.trim().parse::<u64>().ok());
    match (kb("VmHWM:"), kb("VmRSS:")) {
        (Some(peak), Some(now)) => format!("peak {} MB, now {} MB", peak / 1024, now / 1024),
        _ => "not known here".to_string(),
    }
}

/// The memory held now, for the line a second (P301): an iPhone's footprint, what is left before iOS
/// closes the app, and the GPU's share. None elsewhere: Linux's figure is a file read, and a ride
/// reads nothing after its first frame (`one_fps`).
fn memory_now() -> Option<String> {
    #[cfg(target_os = "ios")]
    {
        let gpu = openmx_ios::gpu_bytes().map(|b| format!(", GPU {} MB", b >> 20)).unwrap_or_default();
        openmx_ios::footprint().map(|f| format!("{} MB ({} MB left{gpu})", f.now >> 20, f.left >> 20))
    }
    #[cfg(not(target_os = "ios"))]
    None
}

/// The points a world's pieces are streamed in around (MD17), with each point's copies one width
/// off on each wrapped axis (MD43): a piece near a rider's copy is a piece drawn across the seam.
fn wrapped_near(wrap: Option<game_render::wrap::Wrap>, near: &[[f32; 2]]) -> Vec<[f32; 2]> {
    let Some(w) = wrap else { return near.to_vec() };
    let laps = |a: usize| if w.on[a] { -1..=1 } else { 0..=0 };
    let mut out = near.to_vec();
    for &[x, z] in near {
        for kz in laps(1) {
            for kx in laps(0) {
                if [kx, kz] != [0, 0] {
                    out.push([x - kx as f32 * w.side[0], z - kz as f32 * w.side[1]]);
                }
            }
        }
    }
    out
}

/// `at` moved to its copy nearest `eye` on a wrapped world (MD43), as the sim takes a rival
/// ([`game_sim::nearest_copy`]): another rider, a plane or a prop is drawn where it is nearest the
/// view, across a seam when that is nearer. Unchanged on a world that does not wrap.
fn nearest_drawn(wrap: Option<game_render::wrap::Wrap>, eye: V3, at: M4) -> M4 {
    let Some(w) = wrap else { return at };
    let near = w.nearest(eye, v3(at.0[3][0], at.0[3][1], at.0[3][2]));
    let mut m = at;
    (m.0[3][0], m.0[3][2]) = (near.x, near.z);
    m
}

/// Where the plane is drawn: at its body's pose, nose and up off the plane's own measure.
fn plane_at(plane: &Plane) -> M4 {
    M4::placement(vector(plane.at), vector(plane.facing), vector(plane.up))
}

/// Where the flown helicopter is drawn (P216, P216b): at its measure's matrix, which is where the
/// original draws it. `None` while it is not out.
fn heli_at(heli: &vehicle::KiowaRide) -> Option<M4> {
    let m = heli.matrix()?;
    let row = |r: Vf, w: f32| [r.x(), r.y(), r.z(), w];
    Some(M4([row(m.0[0], 0.0), row(m.0[1], 0.0), row(m.0[2], 0.0), row(m.0[3], 1.0)]))
}

/// The flown helicopter's rotor as a tick leaves it ([`vehicle::KiowaRide::rotor`]).
fn heli_rotor(heli: &vehicle::KiowaRide) -> Rotor {
    let (angle, blades, wrecked) = heli.rotor();
    Rotor { angle, blades, wrecked }
}

/// The helicopter a frame draws for a seat flying one (P216b), as the plane is drawn: slid from
/// where the tick before left it (`before`, `None` on a cut) to where this one does, its rotor turned
/// on between the two ([`Rotor::between`]).
fn heli_drawn(heli: &vehicle::KiowaRide, before: Option<(M4, Rotor)>, blend: &pace::Blend) -> Option<(M4, Rotor)> {
    let (now, rotor) = (heli_at(heli)?, heli_rotor(heli));
    Some(match before {
        Some((b, was)) => (blend.slide(b, now), Rotor::between(&was, &rotor, blend.0)),
        None => (now, rotor),
    })
}

/// How far the flown helicopter jumped over the last tick, as [`plane_jumped`] (P216b): a put-back
/// or a marker's Up, which takes its camera with it.
fn heli_jumped(before: Option<M4>, heli: &vehicle::KiowaRide, dt: F) -> Option<V3> {
    let (b, now) = (before?, heli_at(heli)?);
    let speed = heli.flown.as_ref()?.ride.measure.speed;
    pace::jump(V3 { x: b.0[3][0], y: b.0[3][1], z: b.0[3][2] }, V3 { x: now.0[3][0], y: now.0[3][1], z: now.0[3][2] }, speed.0 * dt.0)
}

/// A flying seat's pilot as a frame draws them (V39): the rider's own body, its root in the plane's
/// seat ([`Biplane::pilot`]) and its nodes posed by the plane's clips ([`biplane::pilot_palette`]).
struct Pilot {
    /// The plane where this frame draws it, between the last two ticks as the plane is.
    plane: M4,
    /// The body's root in the world.
    at: M4,
    /// The body's node matrices in its own space, held on to the plane's seat.
    palette: Vec<M4>,
}

/// Every seat's [`Pilot`], `None` for a seat that is not flying, has no body, or whose rider's
/// archive has no plane clips. Both renderers draw from it, so the GPU's pilot and the software
/// path's are the same body in the same seat.
fn pilots(seats: &[Seat], rigs: &mut [Rig], plane_drawn: &[Biplane], before: &[Option<M4>], cut: &[bool], blend: &pace::Blend) -> Vec<Option<Pilot>> {
    seats
        .iter()
        .zip(rigs.iter_mut())
        .enumerate()
        .map(|(p, (seat, rig))| {
            let plane = seat.garage.plane_flown()?;
            let drawn = vehicle::own_flier(plane_drawn, plane.flier)?;
            let body = rig.body.as_mut()?;
            let was = before.get(p).copied().flatten().filter(|_| !cut.get(p).copied().unwrap_or(true));
            let at = was.map_or(plane_at(plane), |b| blend.slide(b, plane_at(plane)));
            let palette = biplane::pilot_palette(body, &drawn.anchors, rig.pilot_lean.weights())?;
            Some(Pilot { plane: at, at: drawn.pilot(at), palette })
        })
        .collect()
}

/// Every seat's helicopter [`Pilot`] (P216b), as [`pilots`] the plane's: the rider's own body posed
/// by the plane's clips (which the original loads for the helicopter's pilot too), its root at
/// [`game_render::kiowa::PILOT_SEAT`] (an MX vs. ATV one's at its model's pelvis box, P316). Unlike the plane's, its limbs are not held: the original's
/// helicopter hands its pilot no limb targets, and the clips are played as they are (P216b1).
/// `None` for a seat not flying one.
fn heli_pilots(seats: &[Seat], rigs: &mut [Rig], before: &[Option<(M4, Rotor)>], cut: &[bool], blend: &pace::Blend) -> Vec<Option<Pilot>> {
    seats
        .iter()
        .zip(rigs.iter_mut())
        .enumerate()
        .map(|(p, (seat, rig))| {
            let heli = seat.garage.heli_up()?;
            let was = before.get(p).copied().flatten().filter(|_| !cut.get(p).copied().unwrap_or(true));
            let (at, _) = heli_drawn(heli, was, blend)?;
            // MX vs. ATV's sits on its model's pelvis box, as SLUS-21104 seats it (P316).
            let pelvis = match heli.mxvatv {
                Some(_) => biplane::mxvatv_seat(heli.phy.pelvis_box_position),
                None => game_render::kiowa::PILOT_SEAT,
            };
            let body = rig.body.as_mut()?;
            let palette = biplane::pilot_palette(body, &[None; 4], rig.pilot_lean.weights())?;
            let mut root = M4::IDENTITY;
            root.0[3] = [pelvis.x, pelvis.y, pelvis.z, 1.0];
            Some(Pilot { plane: at, at: root.mul(at), palette })
        })
        .collect()
}

/// Where a seat's driven car is drawn this frame (S245): its matrix, slid from the tick before's
/// (`before`) as the helicopter is.
fn car_drawn(car: &vehicle::CarRide, before: Option<M4>, blend: &pace::Blend) -> Option<M4> {
    let now = car_draw::placed(car.driven.as_ref()?);
    Some(before.map_or(now, |b| blend.slide(b, now)))
}

/// The cars the original parks in play where the first seat's Sim holds them (F72, every seat's
/// alike in split screen): each one's machine, its state and its matrix, slid from the tick before's
/// (`before`, in the same order) as a driven car is, unless `cut`.
fn parked_drawn<'s>(seat: &'s Seat, before: &[M4], cut: bool, blend: &pace::Blend) -> Vec<(vehicle::Machine, &'s game_sim::car::Parked, M4)> {
    let machines = seat.garage.in_play.handed();
    if machines.len() != seat.sim.parked_cars.len() {
        return Vec::new();
    }
    let slide = !cut && before.len() == machines.len();
    (machines.into_iter().zip(&seat.sim.parked_cars).enumerate())
        .map(|(k, (m, p))| {
            let now = car_draw::placed(&p.machine);
            (m, p, if slide { blend.slide(before[k], now) } else { now })
        })
        .collect()
}

/// Every seat's car driver (S245), as [`heli_pilots`] the helicopter's: the rider's own body posed
/// by the car's steer clip at the lean its steer eases (S265, [`game_render::car::driver_palette`];
/// the plane's clips, held to the model's seat nodes, where the rider's archive lacks it), its root
/// in the car's seat ([`game_render::car::seat`], B52) and the clip played there unheld, as the
/// original plays it. `None` for a seat not driving one.
fn car_drivers(seats: &[Seat], rigs: &mut [Rig], assets: &Assets, before: &[Option<M4>], cut: &[bool], blend: &pace::Blend) -> Vec<Option<Pilot>> {
    seats
        .iter()
        .zip(rigs.iter_mut())
        .enumerate()
        .map(|(p, (seat, rig))| {
            let car = seat.garage.car_up()?;
            let drawn = game_render::car::Car::found(assets, car_draw::model_name(car.machine, car.livery))?;
            let was = before.get(p).copied().flatten().filter(|_| !cut.get(p).copied().unwrap_or(true));
            let at = car_drawn(car, was, blend)?;
            let loaded = &assets.models.get(&drawn.model)?.model;
            let body = rig.body.as_mut()?;
            let clip = game_render::car::steer_clip(car_draw::model_name(car.machine, car.livery));
            let (phase, _) = rig.pilot_lean.weights();
            let (pelvis, palette) = match game_render::car::driver_palette(body, &[None; 4], clip, phase) {
                Some(p) if car.machine == vehicle::Machine::Monster => (game_render::car::origin_seat(&car.car), p),
                Some(p) => (game_render::car::seat(&car.car), p),
                None => {
                    // The plane's clips are made about the pilot's own root: sat between the seat
                    // nodes as the plane's pilot sits between its own, and held to them.
                    let limbs = game_render::car::SEAT.map(|n| game_render::car::node_at(loaded, n));
                    let [a, b, c, d] = limbs;
                    let middle = a?.add(b?).add(c?).add(d?).scale(0.25);
                    let pelvis = middle.add(game_render::car::SEAT_FROM_LIMBS);
                    let anchors = limbs.map(|v| v.map(|v| v.sub(pelvis)));
                    (pelvis, biplane::pilot_palette(body, &anchors, rig.pilot_lean.weights())?)
                }
            };
            let mut root = M4::IDENTITY;
            root.0[3] = [pelvis.x, pelvis.y, pelvis.z, 1.0];
            Some(Pilot { plane: at, at: root.mul(at), palette })
        })
        .collect()
}

/// Whether a track is MX vs. ATV's (MD249): import-mxvatv's ids are `mxvatv_<map>`, the map's
/// SLUS-21104 terrain file brought over as it is. Untamed's (`untamed_…`) are another game's.
fn mxvatv_map(track: &str) -> bool {
    track.strip_prefix("mxvatv_").is_some_and(|map| !map.is_empty())
}

#[cfg(test)]
mod mxvatv_map_tests {
    #[test]
    fn only_import_mxvatvs_tracks_are_mxvatv_maps() {
        assert!(super::mxvatv_map("mxvatv_nat13"));
        assert!(!super::mxvatv_map("untamed_sm_hs"));
        assert!(!super::mxvatv_map("free06"));
        assert!(!super::mxvatv_map("mxvatv_"));
    }
}

/// Where a seat's MX vs. ATV car is drawn this frame (MD157): its scene node, slid from the tick
/// before's (`before`) as the car is.
fn mxvatv_car_drawn(car: &vehicle::MxvatvCarRide, before: Option<M4>, blend: &pace::Blend) -> Option<M4> {
    let now = mxvatv_car_draw::placed(car)?;
    Some(before.map_or(now, |b| blend.slide(b, now)))
}

/// SLUS-21104's own steer clip for the picked MX vs. ATV car's driver, off its pack (F102,
/// [`mxvatv_car_draw::steer`]), and a line saying which. `None` for an older pack without it.
fn mxvatv_car_steer(args: &Args, car: &vehicle::MxvatvCarRide) -> Option<game_render::skin::Clip> {
    let packs = machine_packs::find(&mods_dir(args)?).0;
    match mxvatv_car_draw::steer(&packs, car) {
        Ok(clip) => {
            println!("mxvatv car: the driver plays {} off {}", game_render::car::mxvatv_own_steer(car.machine), car.pack);
            Some(clip)
        }
        Err(e) => {
            println!("mxvatv car: no steer clip of its own ({e}); the driver plays MX Unleashed's or the held pose");
            None
        }
    }
}

/// Every seat's MX vs. ATV car driver (MD175), as [`car_drivers`] MX Unleashed's car's: the rider's
/// own body posed by SLUS-21104's own steer clip off the car pack (`steer`, F102; else MX
/// Unleashed's, [`game_render::car::mxvatv_steer_clip`]) played unheld with its root at the pack
/// `.phy`'s pelvis box ([`game_render::car::origin_seat`]), as SLUS-21104 plays it (B72); the golf
/// cart ([`game_render::car::mxvatv_steer_unheld`]) and a car without a clip by the plane's clips,
/// the root in the seat ([`mxvatv_car_draw::seat`]) and the limbs held to the model's seat nodes.
/// `None` for a seat without the car out. The golf cart's driver, once its riding body is placed
/// (`golf`, F110), is drawn off that body's nodes instead.
#[allow(clippy::too_many_arguments)]
fn mxvatv_car_drivers(
    seats: &[Seat],
    rigs: &mut [Rig],
    assets: &Assets,
    drawn: Option<&game_render::car::Car>,
    steer: Option<&game_render::skin::Clip>,
    golf: Option<&MxvatvGolf>,
    ragdolled: Option<&game_render::rider::Ragdolled>,
    before: &[Option<M4>],
    cut: &[bool],
    blend: &pace::Blend,
) -> Vec<Option<Pilot>> {
    seats
        .iter()
        .zip(rigs.iter_mut())
        .enumerate()
        .map(|(p, (seat, rig))| {
            let car = seat.garage.mxvatv_car_up()?;
            let was = before.get(p).copied().flatten().filter(|_| !cut.get(p).copied().unwrap_or(true));
            let at = mxvatv_car_drawn(car, was, blend)?;
            let loaded = &assets.models.get(&drawn?.model)?.model;
            let body = rig.body.as_mut()?;
            // B72, F102: all but the golf cart at their pelvis box, the steer clip unheld.
            let clip = match steer {
                _ if !game_render::car::mxvatv_steer_unheld(car.machine) => None,
                Some(own) => Some(game_render::car::bind_mxvatv_steer(body, car.machine, own)),
                None => game_render::car::mxvatv_steer_clip(car.machine).map(str::to_owned),
            };
            let (phase, _) = rig.pilot_lean.weights();
            // F110: the golf cart's driver off SLUS-21104's riding body, its nodes in the world, the
            // palette in the space of the cart as this tick left it, drawn at the slid cart.
            if let Some(palette) = golf.and_then(|g| g.palette(p, body, ragdolled?, phase, mxvatv_car_draw::placed(car)?)) {
                return Some(Pilot { plane: at, at, palette });
            }
            let (pelvis, palette) = match clip.and_then(|clip| game_render::car::driver_palette(body, &[None; 4], &clip, phase)) {
                Some(p) => (game_render::car::origin_seat(&car.load.file.car), p),
                None => {
                    let pelvis = mxvatv_car_draw::seat(loaded)?;
                    let anchors = mxvatv_car_draw::seat_nodes(loaded)?.map(|v| Some(v.sub(pelvis)));
                    (pelvis, biplane::pilot_palette(body, &anchors, rig.pilot_lean.weights())?)
                }
            };
            let mut root = M4::IDENTITY;
            root.0[3] = [pelvis.x, pelvis.y, pelvis.z, 1.0];
            Some(Pilot { plane: at, at: root.mul(at), palette })
        })
        .collect()
}

/// **The MX vs. ATV golf cart's driver as SLUS-21104 holds it** (F110): the riding body
/// ([`game_render::car::GolfDriver`], F104b) one per seat, stepped each tick off the live cart's
/// request ([`game_render::car::golf_request`]) in the cart `.phy`'s five boxes, its spring pulling to
/// `Golf_steer` at the driver's phase. On the shell's side, as the pilot's lean is: it reads the cart
/// and writes nothing back, and the MX vs. ATV cars ride offline only, so nothing of it is rewound.
struct MxvatvGolf {
    kit: game_sim::ragdoll_ride::Kit,
    clip: game_render::skin::Clip,
    boxes: [(Vf, Vf); 5],
    /// The cart model's `Dummy_Hand_*`/`Dummy_Foot_*` nodes, in its space.
    holds: [Vf; 4],
    /// Each seat's driver, from the first tick it is in the cart; dropped as it gets out.
    drivers: Vec<Option<game_render::car::GolfDriver>>,
}

/// The MX vs. ATV golf cart's riding driver (F110) for `car`, and a line saying what it rides on:
/// its kit off SLUS-21104's `Rider\Anim\mrider.phy` where the car pack carries one, else MX
/// Unleashed's (`archives`), over the riding skeleton (`ragdolled`) with the centres of mass
/// F104b read off SLUS-21104's golf image ([`game_render::car::mxvatv_rider_rig`]); its five boxes off the pack's `.phy`, its holds off the drawn model. `None`, with the line,
/// for any other car or with a piece missing: the driver keeps the plane's held clips.
fn mxvatv_golf(
    args: &Args,
    car: &vehicle::MxvatvCarRide,
    assets: &Assets,
    drawn: Option<&game_render::car::Car>,
    steer: Option<&game_render::skin::Clip>,
    archives: &[Res],
    ragdolled: Option<&game_render::rider::Ragdolled>,
) -> Option<MxvatvGolf> {
    if car.machine != game_sim::car::MxvatvMachine::GolfCart {
        return None;
    }
    let lacks = |what: &str| {
        println!("mxvatv golf cart: no {what}; the driver keeps the held clips");
        None
    };
    let Some(clip) = steer else { return lacks("Golf_steer clip") };
    let Some(doll) = ragdolled else { return lacks("riding skeleton") };
    let Some(holds) = drawn.and_then(|d| assets.models.get(&d.model)).and_then(|m| game_render::car::golf_holds(&m.model)) else {
        return lacks("Dummy_Hand_*/Dummy_Foot_* nodes on the model");
    };
    let packs = machine_packs::find(&mods_dir(args)?).0;
    let pack = packs.iter().find(|p| p.id == car.pack)?;
    let row = pack.cars.iter().find(|c| vehicle::mxvatv_machine(&c.car) == Some(car.machine))?;
    let Some(boxes) = pack.files.read(&row.phy.replace('/', "\\")).ok().as_deref().and_then(game_render::car::golf_boxes) else {
        return lacks("five [Animation] boxes in the cart's .phy");
    };
    let (rider_file, whose) = match pack.files.read_suffix("Rider\\Anim\\mrider.phy") {
        Ok(b) => (b, format!("SLUS-21104's mrider.phy off {}", pack.id)),
        Err(_) => match archives.iter().find_map(|a| a.read_suffix("mrider.phy").ok()) {
            Some(b) => (b, "MX Unleashed's mrider.phy (the pack has no Rider\\Anim\\mrider.phy)".to_string()),
            None => return lacks("mrider.phy"),
        },
    };
    let kit = game_sim::ragdoll_ride::Kit::new(&rider_file, game_render::car::mxvatv_rider_rig(doll.rig.clone()));
    println!("mxvatv golf cart: the driver is the riding body in five boxes, on {whose}");
    Some(MxvatvGolf { kit, clip: clip.clone(), boxes, holds, drivers: Vec::new() })
}

impl MxvatvGolf {
    /// **One tick of every seat's golf cart driver** (F110), after the cart's step and the pilot's
    /// lean: the request off the cart as this tick left it (its scene node, its body's velocity and
    /// rates, the phase off its steer), the skeleton `Golf_steer` posed at the lean's phase. The
    /// body meets the five boxes, not the ground (a floor far below, as F104b's settle has it). A
    /// seat out of the cart has its driver dropped, so the next ride starts it afresh.
    fn step(&mut self, seats: &[Seat], rigs: &mut [Rig], ragdolled: Option<&game_render::rider::Ragdolled>, dt: F) {
        self.drivers.resize_with(seats.len(), || None);
        for (p, ((seat, rig), slot)) in seats.iter().zip(rigs.iter_mut()).zip(self.drivers.iter_mut()).enumerate() {
            let car = seat.garage.mxvatv_car_up().filter(|c| c.machine == game_sim::car::MxvatvMachine::GolfCart);
            let (Some(car), Some(doll), Some(body)) = (car, ragdolled, rig.body.as_mut()) else {
                *slot = None;
                continue;
            };
            let (Some(ride), Some(frame)) = (car.ridden.as_ref(), car.matrix()) else {
                *slot = None;
                continue;
            };
            if frame.0[3].w() == 0.0 {
                continue;
            }
            // One phase for the request's pitch and the pose: the lean's, the phase the driver is
            // drawn at (car +0x8d0, which SLUS-21104's request reads).
            let (phase, _) = rig.pilot_lean.weights();
            let cart = game_render::car::GolfCart { frame, velocity: ride.body.velocity, rates: ride.body.rates, phase: F(phase) };
            let r = game_render::car::golf_request(&cart, &self.holds);
            let name = game_render::car::bind_mxvatv_steer(body, car.machine, &self.clip);
            let Some(posed) = game_render::car::golf_driver_posed(body, doll, &name, phase) else { continue };
            let mut floor = game_sim::world::Flat { y: F(-1.0e4), ..Default::default() };
            let driver = slot.get_or_insert_with(|| game_render::car::GolfDriver::new(&self.kit));
            let was = driver.riding.placed();
            driver.step(&self.kit, &posed, &r, &self.boxes, dt, &mut floor);
            if !was && driver.riding.placed() {
                println!("mxvatv golf cart: P{}'s driver is placed in the cart, drawn off the riding body", p + 1);
            }
        }
    }

    /// Seat `p`'s driver's node matrices off its placed riding body, in the space of `at` (the
    /// cart's scene node as this tick left it). `None` before the body is placed.
    fn palette(&self, p: usize, body: &mut Body, doll: &game_render::rider::Ragdolled, phase: f32, at: M4) -> Option<Vec<M4>> {
        let driver = self.drivers.get(p)?.as_ref().filter(|d| d.riding.placed())?;
        let name = game_render::car::bind_mxvatv_steer(body, game_sim::car::MxvatvMachine::GolfCart, &self.clip);
        game_render::car::golf_driver_palette(body, doll, &name, phase, &driver.riding.nodes(&self.kit), at)
    }
}

/// Where a seat's quad is drawn this frame (MD138): its matrix, slid from the tick before's
/// (`before`) as the car is.
fn quad_drawn(atv: &vehicle::AtvRide, before: Option<M4>, blend: &pace::Blend) -> Option<M4> {
    let now = quad_draw::placed(atv)?;
    Some(before.map_or(now, |b| blend.slide(b, now)))
}

/// Every seat's rider on the quad (MD138): the rider's own body posed by the pack's ATV motion set
/// and held to the posed chassis' pegs and grips ([`quad_draw::rider`]), its root at the quad's
/// origin, the clips being in the quad's space. `None` for a seat not on it.
fn quad_riders(seats: &[Seat], rigs: &mut [Rig], assets: &Assets, looks: &[(String, quad_draw::Look)], before: &[Option<M4>], cut: &[bool], blend: &pace::Blend) -> Vec<Option<Pilot>> {
    seats
        .iter()
        .zip(rigs.iter_mut())
        .enumerate()
        .map(|(p, (seat, rig))| {
            let atv = seat.garage.atv_up()?;
            let look = quad_look_of(looks, atv)?;
            let was = before.get(p).copied().flatten().filter(|_| !cut.get(p).copied().unwrap_or(true));
            let at = quad_drawn(atv, was, blend)?;
            let palette = quad_draw::rider(look, rig.body.as_mut()?, atv, assets)?;
            Some(Pilot { plane: at, at, palette })
        })
        .collect()
}

/// `--trace-picture`'s line for a pilot drawn this frame (V39): the renderer, the model, and where
/// the body's root and the middle of what was drawn of it sit in the plane's own space — the
/// software path's skinned triangles, the GPU's posed nodes, which its vertex shader skins with.
fn trace_pilot(p: usize, renderer: &str, model: &str, pilot: &Pilot, drawn: &[V3]) {
    let o = V3 { x: pilot.plane.0[3][0], y: pilot.plane.0[3][1], z: pilot.plane.0[3][2] };
    let axis = |i: usize| V3 { x: pilot.plane.0[i][0], y: pilot.plane.0[i][1], z: pilot.plane.0[i][2] };
    // The plane's placement has no scale, so its rows are its own axes and the inverse is a dot each.
    let local = |w: V3| {
        let d = w.sub(o);
        format!("{:.3} {:.3} {:.3}", d.dot(axis(0)), d.dot(axis(1)), d.dot(axis(2)))
    };
    let root = V3 { x: pilot.at.0[3][0], y: pilot.at.0[3][1], z: pilot.at.0[3][2] };
    let n = drawn.len().max(1) as f32;
    let middle = drawn.iter().fold(V3 { x: 0.0, y: 0.0, z: 0.0 }, |a, &v| a.add(v)).scale(1.0 / n);
    println!("pilot: seat {p} {renderer} {model} root {} middle {} of {}", local(root), local(middle), drawn.len());
}

// C48: the rest of this module lives in `main/*.rs`, each file one area, pulled in here as text (so
// private items and fields stay as they were): world_pass (World's pass), args and parse_args,
// frame_timing, front (the front end), ride (the ride's setup and frame loop), ride_support,
// machine_loading, flier_handling, mods_front (mods, store, physics), fx_loaders, and the tests.
include!("main/world_pass.rs");

include!("main/split_contact_tests.rs");

include!("main/parked_car_props_tests.rs");

include!("main/args.rs");

include!("main/frame_timing.rs");

/// This build's online id (P189, `build.rs`): its version and commit, so two builds refuse each other's lobbies.
const BUILD_ID: &str = env!("OPENMX_BUILD_ID");

pub(crate) async fn run() -> Result<(), String> {
    // before any lobby: the desktop's, the iPhone's and the browser's front ends all come through here
    openmx_net::handshake::set_build(BUILD_ID);
    let argv: Vec<String> = argv();
    if argv.first().is_some_and(|a| a == "--dump-textures") {
        return dump_textures(&argv[1..]);
    }
    if argv.first().is_some_and(|a| a == "--machine-packs") {
        return machine_packs_report(&argv[1..]);
    }
    // P199: the store maintainer's card, index and uploads, on a thread of its own (its own runtime)
    #[cfg(not(target_arch = "wasm32"))]
    if argv.first().is_some_and(|a| a == "--mod-store-admin") {
        let rest = argv[1..].to_vec();
        return std::thread::spawn(move || modstore::up::admin(&rest)).join().map_err(|_| "the store admin stopped".to_string())?;
    }
    let Some(args) = parse_args()? else {
        return Ok(());
    };
    // P223: a phone's textures no wider than 512 (opentennis's B547), before any is loaded.
    let cap = menu::video::texture_cap(&menu::video::Device::here());
    game_render::gpu::TEXTURE_CAP.store(cap, std::sync::atomic::Ordering::Relaxed);
    if cap > 0 {
        println!("textures: {cap} px at most (a phone's)");
    }
    // the disc and where the settings are (P190), once the command line is known to be one
    #[cfg(not(target_arch = "wasm32"))]
    {
        let start = player::start(&mut std::env::args().skip(1).collect())?;
        // P191: the main menu's updater, and an update's leftover (Windows' .old) gone. iOS has no
        // binary to swap: its newer release offers Download, the release page.
        update::cleanup();
        let _ = menu::UPDATER.set(update::updater());
        if args.where_only {
            let disc = Disc::configured_path()?;
            let dir = menu::store_dir(Some(&disc));
            std::println!("disc: {} (from {})", disc.display(), start.from.word());
            match &start.data {
                Some(data) => std::println!("data: {}", data.display()),
                None => std::println!("data: none, a dev checkout's kit.toml"),
            }
            std::println!("settings: {}", dir.join(menu::SETTINGS_FILE).display());
            std::println!("rider: {}", menu::load(&dir).0.name);
            return Ok(());
        }
    }
    if args.menu || !args.ride_flag {
        return front_end(args).await;
    }
    let mut args = args;
    if args.garage {
        let mut disc = Disc::open_configured()?;
        let catalogue = roster::Catalogue::read(&mut disc)?;
        let dir = menu::store_dir(Disc::configured_path().ok().as_deref());
        println!("garage: picks from {}", dir.join(roster::GARAGE_FILE).display());
        let menu = Menu::new(Default::default(), Default::default()).with_garage(catalogue, roster::Picks::load(&dir));
        if let Some(picks) = menu.ride_picks(args.players) {
            apply_picks(&mut args, &picks);
        }
    }
    // `--lobby` (N27): the lobby's ride, met with no front end, on the room's track and wrecks as
    // the front end's lobby hands one to the ride.
    if let Some(ask) = &args.lobby {
        if args.online.is_some() || args.menu {
            return Err("--lobby rides the lobby's ride: drop --online and --menu".into());
        }
        let mut pick = openmx_net::Pick::new(&args.rider, &args.set.unwrap_or(roster::Set::FREERIDE).word());
        pick.preset = args.wiring.presets[0] as u8;
        let name = Some(roster::clean_rider_name(&args.look.name)).filter(|n| !n.is_empty()).unwrap_or_else(|| "Rider".into());
        let start = lobby_ride::meet(ask, &args.track, &name, pick)?;
        println!("lobby: start {} on {} as {}", start.room.taken(), start.room.track, start.me);
        args.track = start.room.track.clone();
        args.wrecks = start.room.wrecks;
        args.air_wrecks = start.room.air_wrecks;
        args.backwards_bail = start.room.backwards_bail;
        // The disc's tricks, handling and fliers, which the room (no trick or handling pack) holds
        // every seat to, and no quad or MX vs. ATV car the pick did not name.
        args.tricks = Some(menu::Tricks::Original);
        args.handling = Some(game_sim::handling::Handling::Original);
        args.fliers = Some(false);
        (args.atv, args.mxvatv_car) = (String::new(), String::new());
        args.lobby_start = Some(start);
    }
    ride(args, None).await.map(|_| ())
}

include!("main/front.rs");

include!("main/ride.rs");

include!("main/ride_support.rs");

include!("main/machine_loading.rs");

include!("main/flier_handling.rs");

include!("main/mods_front.rs");

include!("main/fx_loaders.rs");

include!("main/parse_args.rs");

include!("main/misc_tests.rs");

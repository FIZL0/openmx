/// What the shell was asked to do.
#[derive(Clone)]
struct Args {
    track: String,
    bike: String,
    /// Which rider archive to put on the bike, or `none` to ride an empty bike. Nothing on the disc
    /// names a rider — the choice is a menu's, and this shell has no menus.
    rider: String,
    /// How many times the pause menu's Restart has loaded this ride again (S500): the parked cars
    /// are put back once more each time ([`vehicle::InPlay::settled_after`]).
    restarts: usize,
    /// The parked cars' put-back stores the ride before a Restart ended with (S501): what the
    /// Restart puts them back from ([`vehicle::InPlay::settled_from`]), a driven car's recorded
    /// safe spot among them. Empty on a ride's first load.
    stores: Vec<(vehicle::Kind, game_sim::car::Store)>,
    /// The frame's size, from `--size`: the PS2-native 640x448 path and the tests. `None` draws at
    /// the window's own pixels — a window the size of the screen, and a frame that follows it.
    size: Option<(usize, usize)>,
    scale: usize,
    /// Quit after this long, which is how the acceptance run is made to end by itself.
    seconds: Option<f32>,
    pad: Option<String>,
    display: String,
    /// Write the first frame here and keep riding — how an unattended run proves what it drew.
    shot: Option<std::path::PathBuf>,
    /// Which frame `--shot` writes. The first frame of a ride is the one frame where nothing has
    /// happened yet — the bike is on the start line, every number is zero and the rider is still in
    /// its bind pose (V8) — so a shot meant to show the ride, or the overlay with anything in it,
    /// has to be taken a little later.
    shot_frame: u32,
    /// `--photo-at` (P385): the frame photo mode takes a picture on, as its Cross would, for a run
    /// nobody is pressing anything in (`--menu --screen photo`).
    photo_at: Option<u32>,
    /// `--shot-pose` (MD10): the first view drawn from this pose, not the ride camera, all the run.
    shot_pose: Option<shot_pose::Pose>,
    /// `--shot-pose` given again (P142): the second view's pose, then the third's, and so on.
    more_poses: Vec<shot_pose::Pose>,
    /// `--overview` (P166): a still of the map for the track pick — no machine or rider drawn, and
    /// the first view from [`track_previews::overview`]'s framing unless `--shot-pose` says one.
    overview: bool,
    /// `--overlay hud|none` (V26, P121, P170): which overlay a ride draws, the ride HUD by default.
    /// Unset, the front end's setting decides.
    overlay: Option<menu::Overlay>,
    /// `--speedometer digital|analog` (V42): how the original's HUD shows the speed. Unset, the
    /// front end's setting decides, and without one the digital readout.
    speedometer: Option<menu::Speedometer>,
    /// `--minimap on|off` (V52): whether the original's HUD draws its radar. Unset, the front end's
    /// setting decides, and without one it does.
    minimap: Option<bool>,
    /// `--show-fps on|off` (2026-10-29): whether a ride draws its frame rate in the top right, the
    /// Settings' Show FPS. Unset, the front end's setting decides, and without one it does not.
    show_fps: Option<bool>,
    /// `--colour16 on|off` (F114): whether the GPU's picture is the original's dithered 16-bit
    /// frame, the Settings' 16-Bit Colour. Unset, the front end's setting decides, and without one
    /// it is not.
    colour16: Option<bool>,
    /// `--auto-photos wrecks,tricks,results|off` (P390): the moments a ride takes a picture of on
    /// its own, the Display tab's Auto Photos. Unset, the front end's setting decides, and without
    /// one none.
    auto_photos: Option<menu::AutoPhotos>,
    /// `--world-sky global|per-map` (MD9): a combined world's sky and light, one for all of it or the
    /// map under the camera's. Unset, the front end's setting decides, and without one global.
    world_sky: Option<menu::WorldSky>,
    /// `--hud-scale 50..150` (V52): the HUD's size in percent of the original's, in the Settings
    /// row's steps of ten. Unset, the front end's setting decides, and without one 100.
    hud_scale: Option<u8>,
    /// `--camera NAME`: which of the track's camera presets to start on, by the name its
    /// `cpresets.ini` gives it. The default is the one the original itself is on in a freeride (P14).
    camera: String,
    /// Whether `--camera` was given, which wins over the preset a seat was last left on (P163).
    camera_asked: bool,
    /// `--camera-view original|default|FOV,DIST,HEIGHT,PDIST,PHEIGHT` (P82): every player's camera
    /// framing, over the front end's Camera page. Unset, the page's, and without a front end the
    /// shipped default.
    camera_view: Option<menu::CameraView>,
    /// `--fp-adjust BOB,UP,FORWARD,FOV` (P384): the first-person camera's trim, MXA's onboard adjust
    /// as an idea ([`chase::FpAdjust`]). Unset, the Camera page's First Person sliders (P389), or
    /// without a front end the disc's camera untouched.
    fp_adjust: Option<chase::FpAdjust>,
    /// `--trace-camera` (P119): one line a frame for each view of what its follow camera did — the
    /// preset, the distance, the pitch, the field of view, the eye and the look-at — for finding a
    /// camera that swings.
    trace_camera: bool,
    /// Draw one frame posed from a moment of the original (V2) instead of riding: the moment file
    /// and the path to write that frame to.
    moment: Option<(std::path::PathBuf, std::path::PathBuf)>,
    /// Whether the session wrecks at all ([`game_sim::state::Sense::wrecks_enabled`]), which is the
    /// original's own per-session flag. On by default, because that is what a freestyle session is.
    ///
    /// `--no-wrecks` was once the only way to ride for a minute, because the ported ride's g loads
    /// oscillate up past the bike's own `SideWreckSpeedLimit` within a few seconds of the start line
    /// and a wreck stayed down for good (P3's journal entry). Since S26 a wreck gets up by itself —
    /// the bike tumbles on `wreckbike.phy`, the rider is thrown and rolls on the rider file's
    /// `[Wrecks]`, and the ride is put back where the wreck came to rest — so the flag is now what
    /// it says it is: a way to ride without being judged, not a way to ride at all. The g loads are
    /// still a task of their own.
    wrecks: bool,
    /// Whether the bike's attitude in the air can throw the rider off
    /// ([`game_sim::state::Sense::air_wrecks`], P138): the Settings screen's Air Wrecks row, which
    /// `--no-air-wrecks` turns off. On by default, the original's.
    air_wrecks: bool,
    /// Whether a landing with the bike facing back against its way throws the rider off
    /// ([`game_sim::state::Sense::backwards_bail`], S161): the Settings screen's Backwards Landings
    /// Bail row, which `--backwards-bail` turns on. Off by default, the original's.
    backwards_bail: bool,
    /// Whether every knockable prop is put back where it was placed when a rider poofs or goes
    /// through the lap line ([`game_sim::prop_set::PropSet::put_back_with_rider`], S475): the port's
    /// own, which `--props-put-back` turns on. Off by default, the original's.
    props_put_back: bool,
    /// MX vs. ATV's quad (MD37d), an addition: `--atv NAME`, the handling file (`atv_Race250P`; MD144's
    /// `atv_Race250P@untamed_atv` names the pack too) the installed quad pack rides it on, which the
    /// pause's switch row then offers; under the front end the Garage's Quad row. Empty, the default, for none: the ride is the original's.
    atv: String,
    /// MX vs. ATV's cars (MD39c), an addition: `--mxvatv-car NAME`, the car (`buggy`, `monstertruck`,
    /// `baja`, `golfcart`, `sandrail`) the installed car pack rides on MX vs. ATV's step, which the
    /// pause's switch row then offers; under the front end settings.txt's `mxvatv_car`. Empty, the
    /// default, for none: the ride is the original's.
    mxvatv_car: String,
    /// Whether a wreck rumbles the rider's pad (P183, [`pad::WreckRumble`]): `--no-vibration` turns
    /// it off, and under the front end the Controls tab's Vibration row does, live.
    vibration: bool,
    /// `--modifiers TEXT` (P55): the game modifiers the ride loads with, as `settings.txt` spells
    /// them (`gravity=50 bike_speed.1=200`). The original game's by default; under the front end the
    /// Settings screen's unless this asked for others. A `--play` tape rides with its own, and a
    /// lobby's ride with its host's.
    modifiers: game_sim::modifiers::Mods,
    /// `--trace N`: ride N frames with nobody touching the pad and print one line per frame of what
    /// the solver is doing, then quit without opening a window. S22's measuring stick for the ride's
    /// g loads — the one thing the shell could show about them before was that it had wrecked.
    trace: Option<u32>,
    /// `--trace-dt S`: the frame length `--trace` steps at, when it should not be the original's own
    /// 30 fps clamp — the one knob that tells a solver ringing at the frame rate from one ringing
    /// however small the step is.
    trace_dt: Option<f32>,
    /// `--trace-brake`: hold both brakes through the trace, which is the brief's own case — a bike
    /// standing still on the start line rather than one free-rolling down the first slope.
    trace_brake: bool,
    /// `--trace-gas`: pin the throttle through the trace, which is P8's own case — full throttle
    /// from a standstill on the start line.
    trace_gas: bool,
    /// `--trace-stick X`: hold the left stick over at `x` (-1..1) through the trace — P15's turn at a
    /// held speed and a held stick.
    trace_stick: Option<f32>,
    /// `--trace-feel`: one short line a frame instead of the solver's columns — speed, velocity,
    /// position, heading, how upright, on the ground, wrecked — in the columns P15 measured the
    /// original's captures by, so both rides go through one script.
    trace_feel: bool,
    /// `--seams`: on a world, walk every seam between its pieces (and the wrap's) a foot a step and
    /// say what the ride's ground has on either side of each (MD47).
    seams: bool,
    /// `--trace-air`: `--trace-feel`'s rides, but the line is the chassis' attitude — yaw, pitch and
    /// roll off the transform in degrees, the body's own angular velocity, which wheels touch, the
    /// crossup and the stick the bike is holding. P29's measuring stick for a bike that twists in the
    /// air: one line a frame from the run-up, over the lip, to the landing.
    trace_air: bool,
    /// `--phy NAME`: ride the bike archive's member ending in `NAME` (`pro125a.phy`) instead of the
    /// freeride's own `Bike\Race125P.phy`.
    phy: Option<String>,
    /// `--trace-at X,Z,DEG`: put the bike on the ground at `x, z` facing `DEG` instead of on the start
    /// line.
    trace_at: Option<(f32, f32, f32)>,
    /// `--fly-at X,Z,DEG,FT` (V96): the first seat's plane put in the air `FT` feet over the ground
    /// at `X,Z`, heading `DEG`, already flying — a high flight to measure without the climb.
    fly_at: Option<[f32; 4]>,
    /// `--world-ground all`: build a world's whole ground before the first frame instead of the
    /// pieces in reach of the start (MD17).
    world_ground_all: bool,
    /// `--world-reach LOAD,DROP`: how near a world's pieces are loaded and how far they are let go,
    /// in feet, instead of the desktop's ([`game_sim::tiles::Reach::DESKTOP`]).
    world_reach: Option<game_sim::tiles::Reach>,
    /// `--world-fine LOAD,DROP|off`: how near a world's GPU ground is built at full detail, the rest
    /// in reach coarse (P286), instead of [`worlds::FINE_REACH`]; `off` builds it all at full detail.
    world_fine: Option<game_sim::tiles::Reach>,
    /// `--world-chunks N`: the most ground chunks a frame of a world ride hands the GPU instead of
    /// [`worlds::CHUNKS_A_FRAME`] (MD28).
    world_chunks: Option<usize>,
    /// `--world-stand-in on|off`: draw a world's whole ground at its coarsest where its pieces are
    /// not loaded, and fade each piece in over it (V92). On by default.
    world_stand_in: bool,
    /// `--warm on|off`: draw the ride's first picture once offscreen, and cut a world's near shapes,
    /// before the ride's clock starts (P150), so its first frame is not the slowest. On by default.
    warm: bool,
    /// `--world-sweep X0,Z0,X1,Z1`: a world's ground streams about a point that goes from `x0, z0` to
    /// `x1, z1` in world feet over the ride's `--frames` instead of about the riders (MD23), so a
    /// short ride can be seen to load and let go a whole map's ground; the riders and the
    /// simulation's tiles are as they would be without it.
    world_sweep: Option<[f32; 4]>,
    /// `--trace-switch N`: under `--trace-feel`, ride the first N frames on the throttle alone and only
    /// then take the controls the other flags ask for — a full brake from top speed, or a turn at speed.
    trace_switch: Option<u32>,
    /// `--online-script F:WORD,...`: online, from the session's tick `F` on (K29: the tick, as
    /// `--frames` counts online, not the shell's frame, which waits on a peer), its first player picks
    /// the machine `WORD` names (bike, biplane, buggy, monster, baja) as the M key or the pause's
    /// switch would, or a flier pack's plane (`biplane@mxvatv_fliers/biplane3`, P318) where the ride
    /// offers it, or holds Cross down (`gas`) or lets it go (`lift`) — a played tape's switch and
    /// throttle for a ride that rides no tape (S249's two-shell test).
    online_script: Vec<(u32, String)>,
    /// `--trace-stick-y F:Y,F:Y,...`: under `--trace-feel`, the left stick's y from frame `F` on
    /// (positive pulled back), each entry until the next — P30's pump and flip off a jump, ridden
    /// on the shell's own frame. The line then carries the gesture's columns too.
    trace_stick_y: Vec<(u32, f32)>,
    /// `--record FILE`: write every simulated frame's pad to a tape, and the tape to this file when
    /// the session ends. A tape holds values read out of the game, so the file belongs under
    /// `context/`.
    record: Option<std::path::PathBuf>,
    /// `--play FILE`: ride this tape instead of the pad, and quit when it runs out. A `.p2m2` is a
    /// human's PCSX2 recording of the original and is read as the tape it is.
    play: Option<std::path::PathBuf>,
    /// `--phase first|second`: which of a tick's two video fields the game's pad read landed on, for
    /// a `.p2m2`. The file cannot say, and it is a fact about the recording rather than about the
    /// game, so there is nothing better than asking.
    phase: TickPhase,
    /// `--throttle` and `--pad-pressure`: how the host's pad is wired to the throttle (P9). Both are
    /// facts about the device in somebody's hands — whether its face buttons travel, and which axis
    /// a driver publishes each button's pressure on — so neither can be guessed from here.
    wiring: Wiring,
    /// `--pads k,0,1,-,…`: what drives each seat (P35) — the keyboard, a pad by the order it was
    /// found, or nobody — or `None` for pads in join order with the keyboard beside 1P's.
    pads: Option<[Option<pad::Seat>; SEATS]>,
    /// `--bindings FILE` (or `--controls FILE`): the rebindable buttons, `context/controls.txt` when
    /// not said.
    controls: Option<std::path::PathBuf>,
    /// Whether `--controls new|original` was given, so the front end's `controls.txt` does not
    /// override it.
    scheme_flag: bool,
    /// Whether `--biplane-controls new|original` was given (P50), for the same reason.
    plane_flag: bool,
    /// Whether `--preset N` was given (P79), for the same reason.
    preset_flag: bool,
    /// `--vehicle bike|biplane`: which machine the session starts on (P19). The bike by default,
    /// and a default session is the shell exactly as it was before there was a choice.
    vehicle: Kind,
    /// `--players N`: how many local players share the screen, one view each (V22). One by default,
    /// and one is the shell exactly as it was before there was a split.
    players: usize,
    /// `--split h|v`: which of the original's two layouts two players get.
    split: Split,
    /// `--aspect auto|4:3|16:9|16:10|21:9|stretch`: the frame at the window's own shape, or the
    /// largest one of the fixed shape inside it with bars round it (P176); 4:3 is the shell as it
    /// was before V24.
    aspect: Aspect,
    /// Whether `--aspect` was given: if so it wins over the settings' Picture Shape (P126).
    aspect_asked: bool,
    /// `--plants smooth|original` (P126): how the plants change from model to picture, V55's smooth
    /// way or the original's; the front end's setting when not given.
    plants: Option<game_render::eco::Lod>,
    /// `--foliage cutout|original` (V57): the plants' leaves cut out (V56) or the original's
    /// blended ones; the front end's setting when not given.
    foliage: Option<game_render::eco::Foliage>,
    /// `--textures upscaled|original` (V84): the world's textures from texture packs,
    /// `mods/texture-replacements/` and mods' own upscales, or the disc's alone; the front end's
    /// Upscaled Textures setting when not given.
    textures: Option<bool>,
    /// `--texture-filtering off|2|4|8|16` (V83): how far the GPU filters textures anisotropically;
    /// the front end's setting when not given, 16x without one.
    filtering: Option<menu::Filtering>,
    /// `--shadows off|on|all` (V108, user 2026-10-30): what casts the sun's shadows, the movers or
    /// the whole world too; V108's `better` and `original` still taken, each setting the quality it
    /// meant too. The front end's setting when not given, On without one.
    shadows: Option<game_render::shadow::Shadows>,
    /// `--shadow-quality original|low|high` (user 2026-10-30): the original's patch under each
    /// racer, or our maps at Low or High; the front end's setting when not given, High without one.
    shadow_quality: Option<game_render::shadow::ShadowQuality>,
    /// `--wheels original` (V59): the bike's wheels drawn turning at the original's own angle and
    /// never blurred, rather than held under the wagon-wheel alias and blurred when they spin fast.
    original_wheels: bool,
    /// `--headless`: no window and no host pad — every seat rides an idle pad, or the first rides
    /// `--play`'s tape — and the frame is drawn all the same, for `--shot` and for the tests.
    headless: bool,
    /// `--frames N`: quit after N frames, which unlike `--seconds` is the same run on any machine;
    /// `--online`, after the session's Nth tick, however long the peers took to load (K10).
    frames: Option<u32>,
    /// `--steady-clock`: the ride's clock moves on by each picture's floor (`--draw-fps`', a headless
    /// ride's 60 a second) and not with the wall's, so an offline ride is the same ride on a busy
    /// machine as on an idle one (`pace::Clock`). For the tests; online peers keep the wall's.
    steady_clock: bool,
    /// `--sim-thread auto|on|off` (N23a): whether a tick may run on a thread of its own while the
    /// picture before it is drawn. Auto when a window's split screen overruns its pictures' time.
    sim_thread: sim_thread::Mode,
    /// `--run-ahead on|off` (F24): whether a tick run on the sim thread is held back until the next
    /// is due, the pictures meanwhile blending the two ticks before it, which is smooth at one tick
    /// more of input latency; off, the picture drawn beside it holds the last tick's end.
    run_ahead: bool,
    /// `--draw-fps N`: draw at most N pictures a second. Unset, a window draws as fast as its
    /// display takes them and a headless ride draws 60. The ride's ticks are 30 a second either way
    /// (P52).
    draw_fps: Option<f32>,
    /// `--vsync on|off` (P90): whether the picture waits for the display; the settings' when not given.
    vsync: Option<bool>,
    /// `--fps-limit off|N|refresh` (P90): the most pictures a second; the settings' when not given.
    fps_limit: Option<menu::FrameLimit>,
    /// `--menu`: the front end, whatever else is asked.
    menu: bool,
    /// P327: the ride is a race — `--race`, `--laps N`, `--racers N`, or the menu's Race. Its track
    /// is [`Args::track`]'s; the ride starts on the start grid behind the closed gate.
    race: Option<menu::RaceSetup>,
    /// `--race-bot` (P313): a race's first human rides on an AI brain, so a headless race laps to
    /// its end with nobody at the pad. The port's own, for the tests; off, the race is the original's.
    race_bot: bool,
    /// `--race-seed N` (P381): the race generator's seed, which lays out the grid and dresses the AI
    /// riders. The port's own, for the tests; without it a race is seeded as [`race_seed`] says.
    race_seed: Option<u32>,
    /// Whether a flag picked a ride, which skips the front end unless `--menu` says otherwise.
    ride_flag: bool,
    /// `--screen`: the front end's screen to open on.
    screen: Option<menu::Screen>,
    /// `--screen`'s tab of Settings or the Garage, when its word names one (P123).
    screen_tab: Option<usize>,
    /// `--open-list`: the dropdown of the row `--screen` opens on, open (P277's shot).
    open_list: bool,
    /// `--menu-row TEXT`: the page `--screen` opens on, its cursor on the first row whose label starts
    /// so (P317's shot of a row further down).
    menu_row: Option<String>,
    /// Which wiring flags were given, so the front end's `controls.txt` fills in only the others.
    wiring_flags: (bool, bool),
    /// `--online NAME@HOST:PORT`, `--peer NAME@HOST:PORT` (each other machine) and `--seats
    /// NAME,NAME,-,...`: ride online (N2, [`net`]) as `NAME`, from that address, with these seats.
    online: Option<String>,
    peers: Vec<String>,
    seats: Option<String>,
    /// `--lobby host|host:SEATS|join:CODE` (N27): with no front end, meet in a LAN lobby room and
    /// ride its ride, as the front end's lobby would start it; and that ride once started.
    lobby: Option<lobby_ride::Ask>,
    lobby_start: Option<lobby_ride::Started>,
    /// `--set WORD` (`race250a`) or the garage's pick (P37): which of the bike archive's sixteen
    /// `.phy` names the first player rides, the freeride's `Race125P` when neither says.
    set: Option<roster::Set>,
    /// The garage's picks for the second player on, each ridden on its own bike's `.phy` and in its
    /// own rider's gear. A player past the end rides the first player's.
    others: Vec<roster::Pick>,
    /// The garage's look for the first player (P86): what they wear over the gear set `rider` names,
    /// and their name and number.
    look: roster::Look,
    /// `--garage`: ride `garage.txt`'s picks without the front end, every seat its own.
    garage: bool,
    /// `--fps`: a line a second with the frame rate, the slow frames and each stage's time ([`perf`]).
    fps: bool,
    /// `--renderer gpu|software`: what draws the picture (P44); the GPU unless asked.
    renderer: Backend,
    /// `--graphics original|far|farther|full` (V32): the original's fog and far clip, the same four times as
    /// far, eight times as far (V95), or the whole map with a haze, and the Fog slider's other steps
    /// (`x2`, `x3`, `x6`, `x12`, `x16`, P276); the front end's setting when not given. Only the GPU
    /// draws any but `original`.
    graphics: Option<Graphics>,
    /// `--render-scale auto|F`: the fraction of the frame the GPU draws the 3D at (V30); `None` is
    /// auto, picked from the frames' time in a window and whole offscreen.
    render_scale: Option<f32>,
    /// Whether `--render-scale` was given, `auto` included (V34): if so it wins over the settings'.
    render_scale_asked: bool,

    /// `--detail full|reduced` (P223): the models' level of detail; the front end's Model Detail row
    /// when not given.
    detail: Option<menu::video::Detail>,
    /// Whether any graphics row's flag was given (P223): no Auto preset stepping them then.
    video_asked: bool,
    /// The `mods/` folder a track not on the disc is looked for in (MD2), or `None` to read none.
    /// Unless `mods_asked`, the settings' Mods row says, and the folder is beside `settings.txt`.
    mods: Option<std::path::PathBuf>,
    /// Whether `--mods DIR|off` was given, or the front end set [`Args::mods`] from its settings.
    mods_asked: bool,
    /// `--mod-store URL` (P198): the mod store's address in place of Hugging Face's, a test's own.
    mod_store: Option<String>,
    /// `--tricks original|mxvatv` (MD16): whose tricks the ride has. Unset, the front end's Tricks
    /// row says, and a ride outside it has the original's. `--online` is always the original's; a
    /// ride from the lobby is its room's ([`Args::room_tricks`]).
    tricks: Option<menu::Tricks>,
    /// `--tricks ID[,ID…]` (MD77): which trick packs MX vs. ATV's tricks stack, by id; unset or empty,
    /// the front end's rows say, and a ride outside it has the first pack in the folder alone.
    trick_packs: Option<Vec<String>>,
    /// `--handling-pack ID` (MD77): the pack MX vs. ATV's handling reads; unset or empty, each seat's
    /// Garage pick names it (P315d), else the first trick pack on, else the first in the folder.
    handling_pack: Option<String>,
    /// `--handling original|mxvatv|untamed` (MD40, MD93): how every seat's bike handles. Unset, each
    /// seat's Garage pick says ([`Args::handling_picks`], P315d), and a seat with none has the original's. `--online` is always the original's; a ride
    /// from the lobby is its room's ([`Args::room_handling`], N21).
    handling: Option<game_sim::handling::Handling>,
    /// `--brake-gyro on|off` and `--gas-gyro on|off` (P226): MX vs. ATV's two gyro options, read on its
    /// handling (and Untamed's) alone. Unset, the front end's Brake Gyro and Gas Gyro rows say, and a
    /// ride outside it has the game's default, brake on and gas off. A lobby's ride keeps the default,
    /// as its handshake holds no seat's gyros.
    brake_gyro: Option<bool>,
    gas_gyro: Option<bool>,
    /// `--fliers original|mxvatv` (MD80e): MX Unleashed's biplane and Kiowa, or the first machine
    /// pack's with fliers. Unset, the first player's Garage picks say ([`Args::flier_picks`], P315),
    /// and a ride with none has MX Unleashed's. `--online` always has MX Unleashed's.
    fliers: Option<bool>,
    /// `--flier-skin 1..` (MD80e): with `--fliers mxvatv`, which of that pack's skins of each kind the
    /// fliers wear, in its manifest's order. Unset, the first.
    flier_skin: Option<usize>,
    /// The first player's flier picks (P315), the Garage's Fliers tab: each kind's pack and skin.
    flier_picks: Vec<roster::FlierPick>,
    /// The first player's handling picks (P315d), the Garage's Bike tab: each machine's handling and
    /// pack. `--handling` is over every seat's.
    handling_picks: Vec<roster::HandlingPick>,
    /// The pack whose `mx_*.phy` a lobby's ride rides on MX vs. ATV's handling (N21): this machine's
    /// mods folder and the pack's id, as the room names it and the handshake held every seat to.
    /// `None` outside the lobby and on the original's handling.
    room_handling: Option<(std::path::PathBuf, String)>,
    /// The mods folder a lobby's ride reads this machine's flier packs from (P318,
    /// [`online_local_fliers`]), which the ride's own `mods` is not on a disc track: `None` outside
    /// the lobby (where [`mods_dir`] says it) and with the folder off.
    room_machines: Option<std::path::PathBuf>,
    /// The trick pack a lobby's ride rides (MD19): this machine's mods folder and the pack's id, as
    /// the room names it and the handshake held every seat to. `None` outside the lobby.
    room_tricks: Option<(std::path::PathBuf, String)>,
    /// `--markers on|off` (P129), one word a seat (`on,off`), the last for every seat past it: each
    /// player's Markers switch. Unset, the front end's Markers rows say, and a ride outside it has
    /// them on.
    markers: Option<[bool; menu::SEATS_MAX]>,
    /// `--where` (P190): say which disc and which settings the shell would start with, and stop.
    where_only: bool,
    /// The pad seat each player reads, the front end's local game's (P43): player i rides seat
    /// `pad_of[i]`'s controller. Empty is seat i for player i, which is every ride outside one.
    pad_of: Vec<usize>,
    /// `--no-sound`: no sound and no music (P42). A headless ride has none either.
    sound: bool,
    /// `--timings`: a line a second of what each stage of the frame cost (P47, [`stages`]), and
    /// one over the whole session at the end.
    timings: bool,
    /// `--trace-picture`: a line a drawn frame of where the first player's bike, rider and camera
    /// were drawn, and the blend between the ticks they were drawn at (P120).
    trace_picture: bool,
    /// `--trace-hash`: a line a tick of every seat's state hash (N23a), which a ride with the sim
    /// thread and one without hold against each other.
    trace_hash: bool,
}

impl Args {
    /// Player `i`'s Markers switch (P129): `--markers`' where given, else the front end's Markers
    /// row for the seat, else on.
    fn markers_of(&self, i: usize, front: Option<&Front>) -> bool {
        let i = i.min(menu::SEATS_MAX - 1);
        self.markers.map(|m| m[i]).or_else(|| front.map(|f| f.menu.settings.markers[i])).unwrap_or(true)
    }

    /// The least time a picture takes (P52): `--draw-fps`', a headless ride's 60 a second, or none.
    fn draw_frame(&self) -> Option<Duration> {
        match self.draw_fps {
            Some(fps) => Some(Duration::from_secs_f32(1.0 / fps)),
            None if self.headless => Some(FRAME),
            None => None,
        }
    }

    /// VSync and the frame limit (P90): `--vsync` and `--fps-limit` where given, else `settings`'.
    /// Whether a graphics row was given on the command line (P223), before the front end fills the
    /// ride's from its settings: the Auto preset then leaves the rows be.
    fn video_flags(&self) -> bool {
        self.graphics.is_some()
            || self.plants.is_some()
            || self.filtering.is_some()
            || self.shadows.is_some()
            || self.shadow_quality.is_some()
            || self.detail.is_some()
            || self.render_scale_asked
            || self.fps_limit.is_some()
    }

    fn pacing(&self, settings: &menu::Settings) -> (bool, menu::FrameLimit) {
        (self.vsync.unwrap_or(settings.vsync), self.fps_limit.unwrap_or(settings.frame_limit))
    }

    /// The pad seat player `i` reads.
    fn pad_seat(&self, i: usize) -> usize {
        self.pad_of.get(i).copied().unwrap_or(i)
    }
}

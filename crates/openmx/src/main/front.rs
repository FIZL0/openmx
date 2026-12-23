/// The window, the pad and the menu, which outlive a ride under the front end.
struct Shell {
    /// Always open under the front end; an `Option` because a ride without one may be headless.
    window: Option<Screen>,
    seats: Option<Seats>,
    front: Front,
}

/// The rate the pause's readers are read at: the ride's ticks, which step it ([`pace::TICK`]).
const RIDE_HZ: u32 = 30;

/// The front end's own half of [`Shell`].
struct Front {
    menu: Menu,
    /// The pause's reader, of 1P's seat and the keyboard with it when a pad is 1P (P46, P109), read
    /// at the ride's ticks.
    reader: Reader,
    /// The other seats' readers, for the garage's columns (P37).
    seat_readers: Vec<Reader>,
    /// The menus' readers, a device each, so the splash can tell who pressed (P46).
    readers: Readers,
    art: Art,
    /// Where the settings files are.
    dir: std::path::PathBuf,
    /// The wiring the command line asked for, which the file's fills in around.
    args_wiring: Wiring,
    wiring_flags: (bool, bool),
    scheme_flag: bool,
    plane_flag: bool,
    preset_flag: bool,
    /// Online play's network (N3), started when the online screens first ask for it.
    network: lobby::Network,
    /// The sound and the music (P42), which play on across the menus and the rides.
    sound: audio::Speakers,
    /// `--mods` was given (MD7): the music packs are its folder's whatever the Mods row says.
    mods_asked: bool,
    /// The parked cars' stores the ride left when its pause menu's Restart was picked (S501,
    /// [`Args::stores`]).
    stores: Vec<(vehicle::Kind, game_sim::car::Store)>,
}

impl Front {
    /// The pad's wiring: the command line's where it was given, `controls.txt`'s otherwise.
    fn wiring(&self) -> Wiring {
        let mut w = self.args_wiring.clone();
        if !self.wiring_flags.0 {
            w.throttle = match self.menu.controls.throttle {
                menu::Gas::Cross => Throttle::Cross,
                menu::Gas::R2 => Throttle::Trigger(Control::R2),
            };
        }
        if !self.wiring_flags.1 {
            match Wiring::parse_pressures(&self.menu.controls.pressure) {
                Ok(map) => w.pressure = map,
                Err(e) => println!("{}: pressure: {e}", menu::CONTROLS_FILE),
            }
        }
        w.nintendo_positions = self.menu.controls.nintendo_positions;
        w.keys = if self.menu.controls.home_row_keys { pad::Keys::HomeRow } else { pad::Keys::Modern };
        if !self.scheme_flag {
            for (scheme, layout) in w.schemes.iter_mut().zip(self.menu.controls.layouts) {
                *scheme = match layout {
                    menu::Layout::New => Scheme::New,
                    menu::Layout::Original => Scheme::Original,
                };
            }
        }
        if !self.preset_flag {
            w.presets = self.menu.controls.presets;
        }
        if !self.plane_flag {
            for (plane, layout) in w.planes.iter_mut().zip(self.menu.controls.planes) {
                *plane = match layout {
                    menu::Layout::New => PlaneScheme::New,
                    menu::Layout::Original => PlaneScheme::Original,
                };
            }
        }
        w
    }

    /// The settings' music pick and volumes, into the sound (P42), and what the pause's song rows
    /// asked of the music (P56).
    fn hear(&mut self) {
        let s = &self.menu.settings;
        self.sound.apply(&s.music, levels(s));
        // The music packs the Mods page has on (MD7), and the song lists again when that changed them.
        if self.sound.music_packs(s.mods || self.mods_asked, &s.mods_off, &s.music_off) {
            say_music_games(&self.sound, s.mods || self.mods_asked, &s.mods_off, &s.music_off);
            self.menu.music_choices = self.sound.choices();
            self.menu.music_games = music_games(&self.sound);
        }
        for tune in self.menu.take_tunes() {
            match tune {
                menu::Tune::Play(id) => self.sound.play_now(&id),
                menu::Tune::Skip => self.sound.skip(),
                menu::Tune::Back => self.sound.back(),
                menu::Tune::Hold(on) => self.sound.hold(on),
            }
        }
    }

    /// The front end's music in place of the ride's songs while `front_end` is up, and the clicks
    /// the menu's presses made this frame (P65).
    fn cue(&mut self, front_end: bool) {
        self.sound.front_end(front_end);
        for cue in self.menu.take_cues() {
            self.sound.click(match cue {
                menu::Cue::Move => audio::Click::UpDown,
                menu::Cue::Side => audio::Click::LeftRight,
                menu::Cue::Accept => audio::Click::Accept,
                menu::Cue::Back => audio::Click::Cancel,
                menu::Cue::Refused => audio::Click::Locked,
            });
        }
    }

    /// Write the settings whether or not the menu changed them (P311): the app going away, which a
    /// phone may end in the background without a word. A change not yet taken stays marked, for the
    /// frame that applies it.
    fn save_now(&mut self) {
        match menu::save(&self.dir, &self.menu.settings, &self.menu.controls) {
            Ok(()) => println!("settings: saved in {} (away)", self.dir.display()),
            Err(e) => println!("settings: {e}"),
        }
    }

    /// Write the settings when the menu changed them, saying so if it could not.
    fn save(&mut self) {
        // And the riders' race records (P330), when a race's win counted in them.
        if self.menu.take_records_changed()
            && let Err(e) = self.menu.race.records.save(&self.dir)
        {
            println!("records: {e}");
        }
        // And the Hall of Fame (P334), when a name went in.
        if self.menu.take_fame_changed()
            && let Err(e) = self.menu.race.fame.save(&self.dir)
        {
            println!("fame: {e}");
        }
        if self.menu.take_changed() {
            match menu::save(&self.dir, &self.menu.settings, &self.menu.controls) {
                Ok(()) => println!("settings: saved in {}", self.dir.display()),
                Err(e) => {
                    println!("settings: {e}");
                    self.menu.note = Some(format!("Could not save the settings: {e}"));
                }
            }
        }
    }
}

/// The seats (P35): every pad plugged in (or only `pad`), the keyboard as one of them, and the
/// buttons as `controls.txt` binds them. The file is the player's and not game data, but it sits
/// beside the disc's other per-machine files under `context/` unless it is put somewhere else. It is
/// not the front end's `controls.txt` beside the disc, which holds the throttle's wiring.
fn open_seats(args: &Args, pad: Option<&str>, wiring: Wiring) -> Seats {
    let controls = args.controls.clone().unwrap_or_else(|| "context/controls.txt".into());
    let bindings = match controls.parent().is_none_or(|dir| dir.as_os_str().is_empty() || dir.is_dir()) {
        true => {
            let (bindings, said) = Bindings::load(&controls);
            for line in said {
                println!("controls: {line}");
            }
            bindings
        }
        false => Bindings::default(),
    };
    Seats::open(pad, args.pads, wiring, bindings)
}

/// A GPU drawing offscreen, for `--headless`; the browser has none to offer yet (P48).
fn headless_gpu() -> Result<Renderer, String> {
    #[cfg(not(target_arch = "wasm32"))]
    return Renderer::headless();
    #[cfg(target_arch = "wasm32")]
    return Err("the browser draws in software for now (P48)".into());
}

/// The sound (P42): the music sources — the disc's songs, then the user's own folder beside the
/// settings, then the music packs in the mods folder (MD7) — and the player it all goes out through,
/// set as `settings` says. Silent with
/// `--no-sound` or `--headless`, and where the desktop has no player.
/// `front_end` when the menus come first: no song until a ride.
fn start_sound(args: &Args, disc: &mut Disc, dir: &std::path::Path, settings: &menu::Settings, front_end: bool) -> audio::Speakers {
    let image = Disc::configured_path().ok();
    let mut sources = audio::sources(image.map(|path| (disc, path)), dir);
    // The packs are read whatever the Mods row says, and only play while it is on.
    sources.push(std::sync::Arc::new(read_music_packs(mods_folder(args, dir, true).as_deref())));
    // Which song a shuffle starts on is the host's business and nothing of the game's: the clock.
    let seed = clock::SystemTime::now().duration_since(clock::UNIX_EPOCH).map_or(1, |d| d.as_nanos() as u64);
    let music = audio::Music::new(sources, seed);
    println!(
        "music: {} songs from {}; your own .wav files go in {}",
        music.tracks().len(),
        music.sources().join(" and "),
        audio::folder(dir).display()
    );
    let speakers = audio::Speakers::start(music, args.sound && !args.headless);
    if front_end {
        speakers.open_on_front_end();
    }
    speakers.apply(&settings.music, levels(settings));
    speakers.music_packs(settings.mods || args.mods_asked, &settings.mods_off, &settings.music_off);
    say_music_games(&speakers, settings.mods || args.mods_asked, &settings.mods_off, &settings.music_off);
    speakers
}

/// Every game the songs come from (P317), for Settings, Audio's Songs From.
fn music_games(sound: &audio::Speakers) -> Vec<menu::MusicGame> {
    sound.games().into_iter().map(|g| menu::MusicGame { key: g.key, pack: g.pack, name: g.name, songs: g.songs }).collect()
}

/// One line for the games whose songs play (P317), as Songs From has them: or that the music is off
/// for every game being off.
fn say_music_games(sound: &audio::Speakers, folder: bool, mods_off: &[String], music_off: &[String]) {
    let games = sound.games();
    let on: Vec<String> = games
        .iter()
        .filter(|g| match g.pack {
            true => folder && !mods_off.contains(&g.key),
            false => !music_off.contains(&g.key),
        })
        .map(|g| format!("{} ({})", g.name, g.songs))
        .collect();
    match (games.is_empty(), on.is_empty()) {
        (true, _) => {}
        (false, true) => println!("music: off, every game under Songs From is off"),
        (false, false) => println!("music: songs from {}", on.join(", ")),
    }
}

/// The music packs in `mods` (MD7), saying how many songs and what was left out.
fn read_music_packs(mods: Option<&std::path::Path>) -> music_packs::PackMusic {
    let (packs, log) = music_packs::PackMusic::read(mods);
    for line in log {
        println!("{line}");
    }
    if packs.len() > 0 {
        println!("music: {} songs from music packs", packs.len());
    }
    packs
}

/// The settings' sliders as the sound takes them (P56).
fn levels(s: &menu::Settings) -> audio::Levels {
    audio::Levels {
        music: s.music_volume,
        folder: s.folder_volume,
        effects: s.effects_volume,
        crowd: s.crowd_volume,
        engine: s.engine_volume,
        menu: s.menu_volume,
    }
}

/// How a ride under the front end ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Leave {
    Quit,
    Menu,
    Restart,
    /// The load was cancelled (P127): back to the track pick.
    Pick,
}

/// **The parked cars' stores a Restart puts them back from** (S501): each car's as the seats hold
/// it ([`vehicle::InPlay::stores`]). Split screen's seats each drive their own copy and the
/// original has one world: a car's store is the first seat's that recorded into it this ride, else
/// the first seat's (all the same then).
fn restart_stores(seats: &[Seat]) -> Vec<(vehicle::Kind, game_sim::car::Store)> {
    let held: Vec<_> = seats.iter().map(|s| s.garage.in_play.stores()).collect();
    let Some(first) = held.first() else { return Vec::new() };
    (first.iter().enumerate())
        .map(|(k, &(kind, store, _))| {
            let recorded = held.iter().find_map(|h| h.get(k).filter(|(_, _, on)| *on).map(|(_, s, _)| *s));
            (kind, recorded.unwrap_or(store))
        })
        .collect()
}

/// The front end (P36): the menus until one of them starts a ride, the ride, and back.
async fn front_end(args: Args) -> Result<(), String> {
    let mut disc = Disc::open_configured()?;
    let art = Art::load(&mut disc)?;
    let catalogue = match roster::Catalogue::read(&mut disc) {
        Ok(c) => c,
        Err(e) => {
            println!("garage: {e}");
            roster::Catalogue::default()
        }
    };
    let dir = menu::store_dir(Disc::configured_path().ok().as_deref());
    let (settings, controls) = menu::load(&dir);
    println!("front end: settings in {}", dir.display());
    let mut sound = start_sound(&args, &mut disc, &dir, &settings, true);
    let camera_names = camera_names(&mut disc);
    let heli_camera_names = heli_camera_names(&mut disc);
    let car_camera_names = car_camera_names(&mut disc);
    // The rider's own 24 (MD77), which the Ride tab's trick pack rows count each pack's extras past.
    let rider_stunts = front_rider_stunts(&mut disc);
    let fame_riders = fame_riders(&mut disc);
    let shop = shop_list(&mut disc);
    drop(disc);
    // The front end's music and clicks (P65), when anything plays them.
    if sound.live().is_some() {
        match Disc::open_configured().and_then(audio::MenuSounds::load) {
            Ok(m) => sound.menu_sounds(m),
            Err(e) => println!("sound: the menus' sounds: {e}"),
        }
    }
    let picks = roster::Picks::load(&dir);
    println!(
        "garage: {} bikes, {} riders; seat 1 rides {} on {} as {}",
        catalogue.bikes.len(),
        catalogue.riders.len(),
        picks.0[0].bike,
        picks.0[0].set.word(),
        picks.0[0].rider
    );
    let pad = args.pad.clone().or_else(|| controls.pad.clone());
    let network = lobby::Network::new(&dir);
    let mut front = Front {
        menu: Menu::new(settings, controls).with_garage(catalogue, picks).with_looks(roster::Presets::load(&dir)),
        reader: Reader::at(RIDE_HZ),
        seat_readers: (0..roster::SEATS).map(|_| Reader::new()).collect(),
        readers: Readers::new(),
        art,
        dir,
        args_wiring: args.wiring.clone(),
        wiring_flags: args.wiring_flags,
        scheme_flag: args.scheme_flag,
        plane_flag: args.plane_flag,
        preset_flag: args.preset_flag,
        network,
        sound,
        mods_asked: args.mods_asked,
        stores: Vec::new(),
    };
    front.menu.music_choices = front.sound.choices();
    front.menu.music_games = music_games(&front.sound);
    front.menu.camera_names = camera_names;
    front.menu.heli_camera_names = heli_camera_names;
    front.menu.car_camera_names = car_camera_names;
    // The riders' race records (P330), which a race's win counts in.
    front.menu.race.records = menu::results::Records::load(&front.dir);
    // P369: the unlock shop's list, the disc's store.dat.
    front.menu.race.shop = shop;
    // The Hall of Fame (P334): `fame.txt`, or the tables the original makes at boot when there is none.
    front.menu.race.fame = load_fame(&front.dir, &fame_riders);
    // The track mods (MD2), after the disc's tracks in the pick; read again when the Mods row turns.
    let mut mods_on = front.menu.settings.mods;
    // Every mod kind through the one reader Reload uses too (B51).
    let folders = mod_kinds::Folders::of(&args, &front.dir, mods_on);
    let listed = mod_kinds::read(&mut front.menu, &folders, &rider_stunts);
    // And each one's picture on its card (P70), the stills that are missing taken off this thread.
    let mut stills = mod_pictures(&mut front.art, folders.listed.as_deref(), &listed);
    // The mod store (P198): into the mods folder beside the settings, or `--mods DIR`'s; none under
    // `--mods off`.
    let mut store = StoreFront::new(&args, &front.dir);
    front.menu.store.off = store.is_none();
    // Online, this machine's player rides the freeride's bike set unless the lobby changes it, as
    // the rider the command line names.
    front.menu.lobby.bikes = lobby::bikes();
    front.menu.lobby.pick = openmx_net::Pick::new(&args.rider, &roster::Set::FREERIDE.word());
    // In the first seat's look from the garage (P86), which the seat list shows the others.
    front.menu.lobby.pick.look = front.menu.picks.0[0].look.text();
    // And on the bike model this machine draws its own as, which every other machine draws (N16).
    front.menu.lobby.pick.model = args.bike.clone();
    front.menu.lobby.lan = front.network.online().relay == openmx_net::Relay::Off;
    let window = Screen::open(args.renderer, &args.display, args.size, args.scale, "openmx")?;
    if window.on_cpu() {
        menu::video::without_card(&mut front.menu.settings);
    }
    let seats = open_seats(&args, pad.as_deref(), front.wiring());
    // The Controls screen lists the keyboard under each layout (P54), as the bindings file has it.
    // And the original's on each of its controller presets (P79), in `menu::keyboard_at`'s order.
    // The new layout's on both its keyboards (P207), modern then the home row.
    front.menu.keyboard = std::array::from_fn(|i| match i {
        0 => seats.keyboard_layout_keys(pad::Keys::Modern),
        1 => seats.keyboard_layout_keys(pad::Keys::HomeRow),
        p => seats.keyboard_layout_on(Scheme::Original, p - 2),
    });
    match seats.name(0) {
        Some(name) => println!("pad: {name}"),
        None => println!("pad: none found — the menus are on the keyboard (arrows, Space, Return, Escape)"),
    }
    // The ride setup lists a machine for each player who will ride (P41): a Free Ride's are
    // `--players`, a local game's its join screen's (P43).
    front.menu.riders = args.players;
    front.menu.free_riders = args.players;
    // The splash first (P46), unless `--screen` asks for a screen.
    match args.screen {
        Some(screen) => match args.screen_tab {
            Some(tab) => front.menu.open_tab(screen, tab),
            None => front.menu.open(screen),
        },
        None => front.menu.splash(),
    }
    if let Some(label) = &args.menu_row {
        front.menu.point_at_row(label);
    }
    if args.open_list {
        front.menu.open_list();
    }
    // `--screen store` (P198's browser check) opens the store without Browse's ask for its listing.
    if front.menu.screen() == Some(menu::Screen::Store) {
        front.menu.ask_store_listing();
    }
    // P293's shots: `OPENMX_TRANSFERS` puts made-up downloads and uploads, or the reload, over it.
    front.menu.transfers_sample();
    let mut shell = Shell { window: Some(window), seats: Some(seats), front };

    let frame_size = |window: &Screen| match args.size {
        Some(size) => size,
        None => args.aspect.frame((window.width, window.height), window.scale),
    };
    let (width, height) = frame_size(shell.window.as_ref().expect("the front end has a window"));
    let mut frame = Frame::new(width, height, [0, 0, 0]);
    // A pause asked for by `--screen` is over a ride, so it starts one on the last track; so are its
    // Tricks page (P259), its Garage (P341) and its photo mode (P385).
    let mut act = match shell.front.menu.screen() {
        Some(menu::Screen::Pause | menu::Screen::Tricks | menu::Screen::PauseGarage | menu::Screen::Photo) => Act::Ride(shell.front.menu.settings.track.clone()),
        _ => Act::Stay,
    };
    let mut shot = args.shot.clone();
    // P390: Auto Photos' picture of a race's results screen, asked for as the race is left.
    let mut results_photo = false;
    let started = Instant::now();
    let mut shown = 0u32;
    // The menu last drawn and the frame size it was drawn at, while it is still on the screen.
    let mut shown_look: Option<(menu::Menu, usize, usize)> = None;
    // The menu as GPU sprites, and whether the window's renderer has the menu's pictures.
    let (mut menu_sprites, mut menu_images) = (Vec::new(), false);
    // The Garage's bike and rider (P213), dressed in the pick it shows.
    let mut garage = garage_view::Stage::default();
    // The Garage tiles' pictures (P341), baked one at a time off a stage of their own: the one
    // under way, and how many are in since the GPU last took the menu's pictures.
    let mut baker = garage_view::Stage::default();
    let (mut baking, mut baked): (Option<(String, garage_view::Picture)>, usize) = (None, 0);
    // What the menu's frames cost before their sleep, for `--timings` (P47).
    let mut busy = Duration::ZERO;
    let mut limiter = pace::Limiter::default();
    let mut escape = false;
    // 1P's saved markers on the lobby's track, for this machine's pick (P99).
    let mut pick_markers = saved_markers::PickMarkers::default();
    // the handling mod 1P's lobby pick rides (P387a), and what it was read off
    let mut picked_mod = (String::new(), None);
    // F84: on a phone the menus rest at a low rate, up at once on a touch, a press or an animation.
    let mut menu_rate = menu_rate::MenuRate::here();
    loop {
        // Whether this frame saw a touch, a click or a press (F84).
        let mut menu_input = false;
        // The picture before this one is the page's until its next frame (P196).
        pace::shown().await;
        // F108b: the page's touch pad buzzes with the Vibration row (sent when it changes).
        #[cfg(target_arch = "wasm32")]
        crate::web_host::touch_buzz(args.vibration && shell.front.menu.settings.vibration);
        if matches!(act, Act::Ride(_) | Act::Online) {
            pick_markers.stale();
        }
        if let Act::Ride(track) = &act {
            shell.front.reader.reset();
            let mut picked = false;
            let mut restarts = 0;
            loop {
                let mut a = args.clone();
                a.track = track.clone();
                a.restarts = restarts;
                let stores = std::mem::take(&mut shell.front.stores);
                a.stores = if restarts == 0 { Vec::new() } else { stores };
                // A results picture not taken yet is the race's that is gone (P390).
                results_photo = false;
                // P327: the menu's Race, or none for its Free Ride.
                a.race = shell.front.menu.racing().cloned();
                if !args.mods_asked {
                    a.mods_asked = true;
                    a.mods = shell.front.menu.settings.mods.then(|| shell.front.dir.join(track_mods::MODS_DIR));
                }
                let overlay = args.overlay.unwrap_or(shell.front.menu.settings.overlay);
                a.overlay = Some(overlay);
                a.speedometer = Some(args.speedometer.unwrap_or(shell.front.menu.settings.speedometer));
                a.minimap = Some(args.minimap.unwrap_or(shell.front.menu.settings.minimap));
                a.show_fps = Some(args.show_fps.unwrap_or(shell.front.menu.settings.show_fps));
                a.colour16 = Some(args.colour16.unwrap_or(shell.front.menu.settings.colour16));
                a.auto_photos = Some(args.auto_photos.unwrap_or(shell.front.menu.settings.auto_photos));
                a.world_sky = Some(args.world_sky.unwrap_or(shell.front.menu.settings.world_sky));
                a.hud_scale = Some(args.hud_scale.unwrap_or(shell.front.menu.settings.hud_scale));
                a.tricks = Some(args.tricks.unwrap_or(shell.front.menu.settings.tricks));
                a.trick_packs = Some(args.trick_packs.clone().unwrap_or_else(|| shell.front.menu.settings.trick_packs.clone()));
                a.brake_gyro = Some(args.brake_gyro.unwrap_or(shell.front.menu.settings.gyro.brake));
                a.gas_gyro = Some(args.gas_gyro.unwrap_or(shell.front.menu.settings.gyro.gas));
                a.graphics = Some(args.graphics.unwrap_or(shell.front.menu.settings.graphics));
                // The Original tab's own two (P126).
                a.plants = Some(args.plants.unwrap_or(shell.front.menu.settings.plants));
                a.foliage = Some(args.foliage.unwrap_or(shell.front.menu.settings.foliage));
                a.textures = Some(args.textures.unwrap_or(shell.front.menu.settings.textures));
                a.filtering = Some(args.filtering.unwrap_or(shell.front.menu.settings.filtering));
                a.shadows = Some(args.shadows.unwrap_or(shell.front.menu.settings.shadows));
                a.shadow_quality = Some(args.shadow_quality.unwrap_or(shell.front.menu.settings.shadow_quality));
                a.detail = Some(args.detail.unwrap_or(shell.front.menu.settings.detail));
                if !args.aspect_asked {
                    a.aspect = aspect_of(shell.front.menu.settings.picture);
                }
                if !args.render_scale_asked {
                    a.render_scale = shell.front.menu.settings.render_scale.fraction();
                }
                a.wrecks = args.wrecks && shell.front.menu.settings.wrecks;
                a.air_wrecks = args.air_wrecks && shell.front.menu.settings.air_wrecks;
                a.backwards_bail = args.backwards_bail || shell.front.menu.settings.backwards_bail;
                a.props_put_back = args.props_put_back || shell.front.menu.settings.props_put_back;
                if args.atv.is_empty() {
                    a.atv = shell.front.menu.settings.atv.clone();
                }
                if args.mxvatv_car.is_empty() {
                    a.mxvatv_car = shell.front.menu.settings.mxvatv_car.clone();
                }
                if args.modifiers.is_original() {
                    a.modifiers = shell.front.menu.settings.modifiers;
                }
                a.wiring = shell.front.wiring();
                // The shot is the menu's unless it is of the pause, which is drawn over the ride.
                a.shot = shot.take_if(|_| matches!(shell.front.menu.screen(), Some(menu::Screen::Pause | menu::Screen::Tricks | menu::Screen::PauseGarage | menu::Screen::Photo)));
                a.seconds = args.seconds.map(|s| (s - started.elapsed().as_secs_f32()).max(0.0));
                // A local game (P43): one player a seat its join screen has in play, each on that seat's
                // controller, drawn in the split layout it picked.
                if let Some(party) = shell.front.menu.party() {
                    a.players = party.players();
                    a.split = party.split;
                    a.pad_of = party.devices.clone();
                    println!(
                        "local game: {} players on pad seats {:?}, {}",
                        a.players,
                        party.devices.iter().map(|d| d + 1).collect::<Vec<_>>(),
                        party.layout().name()
                    );
                }
                // What every seat picked in the garage is what the ride loads (P37).
                if let Some(picks) = shell.front.menu.ride_picks(a.players) {
                    apply_picks(&mut a, &picks);
                }
                shell.front.note_clear();
                // No still of a mod's map is shot beside the ride, loading or running (P282).
                let ride_on = track_previews::Ride::on();
                let left = ride(a, Some(&mut shell)).await;
                drop(ride_on);
                shell.front.menu.loading = None;
                match left {
                    Ok(Leave::Restart) => {
                        restarts += 1;
                        continue;
                    }
                    Ok(Leave::Menu) => break,
                    // A cancelled load is back on the pick (P127), which it has put on the screen.
                    Ok(Leave::Pick) => {
                        picked = true;
                        break;
                    }
                    Ok(Leave::Quit) => return Ok(()),
                    Err(e) => {
                        println!("ride: {e}");
                        // A WebGPU validation error leaves the shell, and the page starts again on
                        // WebGL2 (P336): the next ride on WebGPU would only break the same way.
                        #[cfg(target_arch = "wasm32")]
                        if let Some(at) = e.find(gpuwin::RIDE) {
                            return Err(e[at..].to_string());
                        }
                        shell.front.menu.note = Some(format!("Could not ride {track}: {e}"));
                        shell.front.menu.race_dropped();
                        break;
                    }
                }
            }
            if !std::mem::take(&mut picked) {
                shell.front.menu.main();
                // A race left is its results on the way back (P327).
                if shell.front.menu.race_left() {
                    println!("race: results");
                    results_photo = args.auto_photos.unwrap_or(shell.front.menu.settings.auto_photos).results;
                }
            }
            shell.front.reader.reset();
            shell.front.readers.reset();
            shell.front.seat_readers.iter_mut().for_each(Reader::reset);
            // The keyboard took the ride over from 1P's pulled-out pad: it is 1P now.
            if let Some(seats) = &shell.seats
                && seats.first() == Some(&Device::Keys)
                && matches!(shell.front.menu.p1(), Some(Dev::Pad(_)))
            {
                shell.front.menu.set_p1(Dev::Keys);
                shell.front.menu.p1_name = dev_name(seats, &Dev::Keys);
            }
        }
        // The lobby's ride (N3): on its track and its wrecks, over the lobby's connection, and back to
        // the lobby after.
        if act == Act::Online {
            shell.front.reader.reset();
            if let Some((room, _)) = shell.front.menu.lobby.start.clone() {
                let mut a = args.clone();
                a.track = room.track.clone();
                // A track mod (MD6) from this machine's mods folder, whose files the handshake held
                // every seat to; a disc track's ride reads nothing from the folder.
                let mods = shell.front.menu.settings.mods.then(|| shell.front.dir.join(track_mods::MODS_DIR));
                (a.mods_asked, a.mods) = (true, mods.filter(|d| track_mods::find(d, &room.track).is_ok()));
                // And the room's tricks (MD19): the host's trick pack, which the handshake held every
                // seat to the same files of, read from this machine's mods folder.
                a.tricks = Some(if room.tricks.is_empty() { menu::Tricks::Original } else { menu::Tricks::MxVsAtv });
                a.room_tricks = (!room.tricks.is_empty()).then(|| (shell.front.dir.join(track_mods::MODS_DIR), room.tricks.clone()));
                // The room's handling (N21), which the handshake held every seat to, read from this
                // machine's mods folder.
                a.handling = Some(if room.handling.is_empty() { game_sim::handling::Handling::Original } else { game_sim::handling::Handling::MxVsAtv });
                a.room_handling = (!room.handling.is_empty()).then(|| (shell.front.dir.join(track_mods::MODS_DIR), room.handling.clone()));
                // MX Unleashed's fliers at the start (MD80e); a seat's pick mid-ride flies a flier
                // pack's off this machine's mods folder where every seat holds it (P318).
                a.fliers = Some(false);
                a.room_machines = shell.front.menu.settings.mods.then(|| shell.front.dir.join(track_mods::MODS_DIR));
                let overlay = args.overlay.unwrap_or(shell.front.menu.settings.overlay);
                a.overlay = Some(overlay);
                a.speedometer = Some(args.speedometer.unwrap_or(shell.front.menu.settings.speedometer));
                a.minimap = Some(args.minimap.unwrap_or(shell.front.menu.settings.minimap));
                a.show_fps = Some(args.show_fps.unwrap_or(shell.front.menu.settings.show_fps));
                a.colour16 = Some(args.colour16.unwrap_or(shell.front.menu.settings.colour16));
                a.auto_photos = Some(args.auto_photos.unwrap_or(shell.front.menu.settings.auto_photos));
                a.world_sky = Some(args.world_sky.unwrap_or(shell.front.menu.settings.world_sky));
                a.hud_scale = Some(args.hud_scale.unwrap_or(shell.front.menu.settings.hud_scale));
                a.graphics = Some(args.graphics.unwrap_or(shell.front.menu.settings.graphics));
                // The Original tab's own two (P126).
                a.plants = Some(args.plants.unwrap_or(shell.front.menu.settings.plants));
                a.foliage = Some(args.foliage.unwrap_or(shell.front.menu.settings.foliage));
                a.textures = Some(args.textures.unwrap_or(shell.front.menu.settings.textures));
                a.filtering = Some(args.filtering.unwrap_or(shell.front.menu.settings.filtering));
                a.shadows = Some(args.shadows.unwrap_or(shell.front.menu.settings.shadows));
                a.shadow_quality = Some(args.shadow_quality.unwrap_or(shell.front.menu.settings.shadow_quality));
                a.detail = Some(args.detail.unwrap_or(shell.front.menu.settings.detail));
                if !args.aspect_asked {
                    a.aspect = aspect_of(shell.front.menu.settings.picture);
                }
                if !args.render_scale_asked {
                    a.render_scale = shell.front.menu.settings.render_scale.fraction();
                }
                a.wrecks = room.wrecks;
                a.air_wrecks = room.air_wrecks;
                a.backwards_bail = room.backwards_bail;
                // This machine's quad (MD152), its pick's stem: the room's picks build every seat's.
                a.atv = shell.front.menu.lobby.pick.quad.rsplit('/').next().unwrap_or("").to_string();
                // And the cars (MD39c).
                a.mxvatv_car = String::new();
                // This machine's rider in the first seat's look (P86), as the room was told.
                a.look = shell.front.menu.picks.0[0].look.clone();
                a.wiring = shell.front.wiring();
                a.shot = None;
                a.seconds = args.seconds.map(|s| (s - started.elapsed().as_secs_f32()).max(0.0));
                shell.front.note_clear();
                // No still of a mod's map is shot beside the ride, loading or running (P282).
                let ride_on = track_previews::Ride::on();
                let left = ride(a, Some(&mut shell)).await;
                drop(ride_on);
                shell.front.menu.loading = None;
                match left {
                    Ok(Leave::Quit) => return Ok(()),
                    // A cancelled load leaves the lobby's ride for this machine (P127).
                    Ok(Leave::Pick) => shell.front.network.abandon(&mut shell.front.menu),
                    Ok(_) => {}
                    Err(e) => {
                        println!("ride: {e}");
                        shell.front.network.abandon(&mut shell.front.menu);
                        // As a ride from the menu (P336): the page starts again on WebGL2.
                        #[cfg(target_arch = "wasm32")]
                        if let Some(at) = e.find(gpuwin::RIDE) {
                            return Err(e[at..].to_string());
                        }
                        shell.front.menu.note = Some(format!("Could not ride {}: {e}", room.track));
                    }
                }
            }
            shell.front.menu.back_from_online();
            shell.front.reader.reset();
            shell.front.readers.reset();
        }

        let top = Instant::now();
        let window = shell.window.as_mut().expect("the front end has a window");
        window.poll();
        if window.closed() {
            break;
        }
        // F108a: the touch pad's ticks follow the Vibration row as it stands now
        crate::touch_pad::VIBRATION.store(args.vibration && shell.front.menu.settings.vibration, std::sync::atomic::Ordering::Relaxed);
        // P298: gone away, what the menu draws with that is built again when it is next drawn is given
        // back: the Garage's models and the menu's pictures on the GPU.
        if let Some(asked) = away::away() {
            if let Some(w) = window.gpu() {
                w.renderer.forget_assets();
                (shown_look, menu_images) = (None, false);
                garage.uploaded = false;
            }
            shell.front.save_now();
            away::answered(asked);
            println!("away: on {:?}", shell.front.menu.screen());
        }
        window.show_cursor(cursor::shown(cursor::Showing::Front, window.focused()));
        if window.resized() {
            let (width, height) = frame_size(window);
            if (width, height) != (frame.width, frame.height) {
                frame = Frame::new(width, height, [0, 0, 0]);
            }
        }
        // The menus are 1P's and the keyboard's (P46): every device read on its own, so the splash
        // can tell who pressed, and past it only those two move anything.
        let seats = shell.seats.as_mut().expect("the front end has seats");
        // A key's state for the frame is down or tapped since the last one, and a pad's report holds
        // its presses since the last frame too, which come back beside it (P53): a press and release
        // inside one slow frame — 5 fps at 4K — is still a press. Each comes with its moments, which
        // time its presses and holds by when they were made rather than by this frame (P165).
        seats.keys_at(window.key_moments());
        // A pad pressed while the keyboard or the touch pad is 1P takes 1P over (P210), on the
        // screens no pad presses its own way into a seat on.
        seats.set_take_over(shell.front.menu.takes_over());
        let first = seats.first().cloned();
        let devices = seats.devices(&|code| window.pressed(code));
        let now = crate::window::shell_us();
        for line in seats.said() {
            println!("{line}");
        }
        took_over(seats, &mut shell.front.menu, first);
        let plugged: Vec<String> = devices
            .iter()
            .filter_map(|(d, _, _)| match d {
                Device::Pad(id) => Some(id.clone()),
                Device::Keys => None,
            })
            .collect();
        // The touch pad handed 1P to a controller, or took it back (P212, PadSlots::hand_over): the
        // menus follow, rather than lose 1P and bring the splash back. The phones' and, since P321,
        // the page's touch pad, which a pad connecting mid-ride takes 1P from.
        #[cfg(any(target_os = "ios", target_os = "android", target_arch = "wasm32"))]
        if let (Some(Dev::Pad(was)), Some(Device::Pad(to))) = (shell.front.menu.p1().cloned(), seats.first().cloned())
            && was != to
            && (cfg!(not(target_arch = "wasm32")) || pad::is_touch(&was) || pad::is_touch(&to))
        {
            let dev = Dev::Pad(to);
            let name = dev_name(seats, &dev);
            println!("1P: {name} — handed over from the touch pad, or back to it");
            shell.front.menu.p1_name = name;
            shell.front.menu.set_p1(dev);
        }
        if shell.front.menu.lost(&plugged) {
            println!("1P: the pad is gone — the splash is back for a new Player 1");
            shell.front.menu.note = Some("Player 1's controller was unplugged".to_string());
            seats.set_first(None);
        }
        // The splash says who it hears and who it skips (P53), so a wrong 1P shows.
        shell.front.menu.heard = devices
            .iter()
            .map(|(d, _, _)| match d {
                Device::Keys => dev_name(seats, &Dev::Keys),
                Device::Pad(id) => dev_name(seats, &Dev::Pad(id.clone())),
            })
            .collect();
        shell.front.menu.skipped = seats.skipped().to_vec();
        let reports = timed_reports(seats, devices);
        // Past the splash 1P's pad and the keyboard drive the menu as one (P109): a push both see
        // is one press.
        let menu = &shell.front.menu;
        // The Controllers screen hears every device on its own (P210).
        let hosted = |d: &Dev| !matches!(menu.screen(), Some(menu::Screen::Splash | menu::Screen::Assign)) && menu.hosts(d);
        let mut presses = shell.front.readers.read_at(&reports, &hosted, now);
        // Escape is the keyboard's Back, on its edge: on the main menu the splash, on the splash
        // the Quit popup.
        let esc = window.pressed(key::ESCAPE);
        if esc
            && !escape
            && let Some((_, p)) = presses.iter_mut().find(|(d, _)| *d == Dev::Keys)
        {
            p.back = true;
        }
        escape = esc;
        // The garage hears every seat: a column for each up to the last one somebody sits in, each
        // walked by the device in that seat (P37) — read from P46's devices, a frame being one or the
        // other of `Seats::devices` and `Seats::frame`.
        let seat_dev = |i: usize| match &seats.slots.held[i] {
            Some(id) => Some(Dev::Pad(id.clone())),
            None if seats.slots.keys() == Some(i) => Some(Dev::Keys),
            None => None,
        };
        let seated = (0..roster::SEATS).rposition(|i| seat_dev(i).is_some() || seats.slots.waiting(i));
        shell.front.menu.seated = seated.map_or(1, |i| i + 1);
        shell.front.menu.keys_seat = (0..roster::SEATS).find(|&i| seats.on_keys(i));
        shell.front.menu.key_caps = seats.key_caps();
        // The join screen's controllers (P43) are the pad seats: which are in, and what each is.
        let present: Vec<usize> = (0..roster::SEATS).filter(|&i| seat_dev(i).is_some()).collect();
        shell.front.menu.present(&present);
        shell.front.menu.devices = (0..roster::SEATS)
            .map(|i| match seats.name(i) {
                Some(name) => name.to_string(),
                None if seats.slots.keys() == Some(i) => "Keyboard".to_string(),
                None => format!("Pad {}", i + 1),
            })
            .collect();
        give_controllers(seats, &mut shell.front.menu);
        shell.front.menu.elapse_to(now);
        for (i, reader) in shell.front.seat_readers.iter_mut().enumerate().skip(1) {
            let (report, taps, moments) = seat_dev(i)
                .and_then(|d| reports.iter().find(|(r, _, _, _)| *r == d))
                .map_or((Report::idle(), 0, None), |(_, r, taps, m)| (*r, *taps, m.as_deref()));
            let p = reader.read_timed(&[(report, taps, moments)], now);
            menu_input |= p != menu::Press::default();
            shell.front.menu.step_seat(i, p);
            while let Some(p) = reader.more() {
                menu_input = true;
                shell.front.menu.step_seat(i, p);
            }
        }
        menu_input |= presses.iter().any(|(_, p)| *p != menu::Press::default());
        menu_input |= !window.clicks().is_empty() || !window.mouse().is_empty();
        // A card dragged on the Controllers screen (P214), drawn over the whole frame here.
        let (fw, fh) = (frame.width, frame.height);
        drag_cards(&mut shell.front.menu, window.mouse(), (window.width, window.height, window.scale), (fw, fh), [0, 0, fw, fh]);
        // A click or a tap on an option page (P277): its rows, and the Fliers tab's stage arrows (P315a).
        for &at in window.clicks() {
            if let Some(p) = cursor::to_frame(at, (window.width, window.height), (fw, fh), window.scale) {
                shell.front.menu.click(p, (fw, fh));
            }
        }
        let before = shell.front.menu.p1().cloned();
        shell.front.menu.music_now = shell.front.sound.now();
        // P339: held by the sound too (another app's music on the iPhone), so Settings says so
        shell.front.menu.music_held = shell.front.sound.held();
        act = shell.front.menu.step_devices(&presses);
        shell.front.cue(true);
        // Every press the frame held, a step each (P165): a slow frame's second tap, or the repeats
        // a hold made inside it.
        while act == Act::Stay
            && let Some(more) = shell.front.readers.more()
        {
            menu_input = true;
            act = shell.front.menu.step_devices(&more);
            shell.front.cue(true);
        }
        take_controllers(seats, &mut shell.front.menu);
        let after = shell.front.menu.p1().cloned();
        if after != before {
            match &after {
                Some(dev) => {
                    let name = dev_name(seats, dev);
                    println!("1P: {name} — the menus and the first seat are its");
                    #[cfg(target_arch = "wasm32")]
                    crate::web_host::say(&format!("pads: 1P: {name} — the menus and the first seat are its"));
                    shell.front.menu.p1_name = name;
                    shell.front.menu.note = None;
                    let first = Some(match dev {
                        Dev::Keys => Device::Keys,
                        Dev::Pad(id) => Device::Pad(id.clone()),
                    });
                    // The Controllers screen already put it on 1P (P210): its seats stand.
                    if seats.first() != first.as_ref() {
                        seats.set_first(first);
                    }
                }
                None => seats.set_first(None),
            }
        }
        // A seat saved its look (P86): `riders.txt`, beside the settings.
        if shell.front.menu.take_looks_changed() {
            match shell.front.menu.looks.save(&shell.front.dir) {
                Ok(()) => println!("garage: looks saved in {}", shell.front.dir.join(roster::PRESETS_FILE).display()),
                Err(e) => {
                    println!("garage: {e}");
                    shell.front.menu.note = Some(format!("Could not save the look: {e}"));
                }
            }
        }
        if shell.front.menu.take_picks_changed() {
            match shell.front.menu.picks.save(&shell.front.dir) {
                Ok(()) => println!("garage: saved in {}", shell.front.dir.display()),
                Err(e) => {
                    println!("garage: {e}");
                    shell.front.menu.note = Some(format!("Could not save the garage: {e}"));
                }
            }
        }
        // The store's asks and what it did; a removal reads the mods folder again, and so does a
        // batch of installs once it is in and the player says Reload (P293).
        let (rescan, art) = store.as_mut().map_or((false, false), |s| s.frame(&mut shell.front.menu, &mut shell.front.art));
        if art {
            (shown_look, menu_images) = (None, false);
        }
        if shell.front.menu.settings.mods != mods_on || rescan {
            mods_on = shell.front.menu.settings.mods;
            // B51: every kind again, through start-up's own reader: the tracks and worlds, music
            // packs, trick packs (MD77), and the machine packs' fliers and machines
            let folders = mod_kinds::Folders::of(&args, &shell.front.dir, mods_on);
            let listed = mod_kinds::reload(&mut shell.front.menu, &folders, &rider_stunts);
            stills = mod_pictures(&mut shell.front.art, folders.listed.as_deref(), &listed);
            // And their songs (MD7): a pack the store installed plays at once.
            if rescan {
                shell.front.sound.set_source(std::sync::Arc::new(read_music_packs(mods_folder(&args, &shell.front.dir, true).as_deref())));
                shell.front.menu.music_choices = shell.front.sound.choices();
                shell.front.menu.music_games = music_games(&shell.front.sound);
            }
            (shown_look, menu_images) = (None, false);
        }
        // A still the job took is the card's picture from the next frame on.
        while let Some((id, got)) = stills.as_ref().and_then(|h| h.try_recv().ok()) {
            match got {
                Ok(picture) => {
                    println!("mods: took a still of {id} over the map");
                    shell.front.art.set_mod_picture(&id, picture);
                    (shown_look, menu_images) = (None, false);
                }
                Err(why) => println!("mods: no still of {id}: {why}"),
            }
        }
        if shell.front.menu.changed() {
            seats.set_wiring(shell.front.wiring());
            shell.front.hear();
            shell.front.save();
        }
        // 1P's saved markers on the room's track into this machine's lobby pick (P99), so every
        // machine starts the ride with them; the preset's line below sends a changed pick.
        let profile = saved_markers::profile(&roster::clean_rider_name(&shell.front.menu.picks.0[0].look.name), 0);
        // and a ride this machine drops in on brings them with its handshake (P105)
        shell.front.network.disc.bring_markers(&shell.front.dir, &profile);
        if let Some(track) = shell.front.menu.lobby.room.as_ref().map(|r| r.track.clone()) {
            let bike = shell.front.menu.lobby.pick.bike.clone();
            let text = pick_markers.of(&shell.front.dir, &track, &profile, &bike).to_string();
            shell.front.menu.lobby.set_markers(text);
        }
        // 1P's start machine into it too (N18), which every machine starts the seat on: the bike
        // (P177), or the plane under `--vehicle biplane`.
        let machine = args.vehicle.name();
        shell.front.menu.lobby.set_machine(machine);
        // And the flier pack's plane 1P's Garage picked (P318a), which they start in where the
        // room offers its pack; else the ride's own.
        let word = Machine::Biplane.pack_word().unwrap_or_default();
        let flier = shell.front.menu.picks.0[0].flier(word).map(|f| (f.pack.clone(), f.skin.clone()));
        shell.front.menu.lobby.set_flier(flier.as_ref().map(|(p, s)| (p.as_str(), s.as_str())));
        // And the quad 1P's Garage picked (MD37e), which the handshake holds every seat to.
        let quad = shell.front.menu.quad_pick();
        shell.front.menu.lobby.set_quad(quad.as_ref().map(|(p, s)| (p.as_str(), s.as_str())));
        // And the saved handling mod 1P's physics editor is on (P387a), which the handshake holds
        // every seat to and every machine builds 1P's seat from.
        let set = shell.front.menu.lobby.pick.bike.clone();
        let handling_mod = physics_pick(&shell.front.menu, &set, shell.front.network.disc.mods(), &mut picked_mod);
        shell.front.menu.lobby.set_handling_mod(handling_mod.as_deref());
        // 1P's own modifiers into it too, and the host's room every seat's (P134).
        shell.front.menu.lobby_mods();
        // 1P's controller preset into this machine's lobby pick (N13), for every machine's ride.
        shell.front.menu.lobby.preset(seats.preset(args.pad_seat(0)));
        if shell.front.network.pump(&mut shell.front.menu) == Act::Online {
            act = Act::Online;
        }
        if act == Act::Quit {
            break;
        }
        if matches!(act, Act::Ride(_) | Act::Online) {
            (shown_look, menu_images) = (None, false);
            // the ride's models take the GPU's place of the garage's
            garage.uploaded = false;
            continue;
        }
        // On the GPU the menu is sprites over its pictures, uploaded once (V30); the CPU draws it
        // for the X window, and for a shot.
        // Auto Photos' results picture (P390), asked for as the race is left, on the first frame the
        // results screen is up (a frame between, a fade or a load, keeps it waiting).
        let results_now = results_photo && shell.front.menu.screen() == Some(menu::Screen::Results);
        let shooting = shot.is_some() && shown >= args.shot_frame || results_now;
        // The Garage's pick, dressed again when it changes, and how far round its stand is (P213).
        let stage = garage_view::rect(&shell.front.menu, (frame.width, frame.height));
        match (garage_view::shown_flier(&shell.front.menu), garage_view::shown_pick(&shell.front.menu)) {
            // The Fliers tab turns the seat's flier (P315a), its skins either side made ahead.
            (Some(flier), _) => {
                garage.dress_flier(flier);
                garage.ahead_fliers(&shell.front.menu.garage_flier_neighbours());
                if shot.is_some() {
                    garage.settle();
                }
            }
            (None, Some(pick)) => {
                // Off the menu's thread (P258): the stage shows the last pick it has until this one
                // is dressed, and dresses the row's neighbours ahead.
                garage.dress(&pick);
                garage.ahead(&shell.front.menu.garage_neighbours());
                if shot.is_some() {
                    garage.settle();
                }
            }
            (None, None) => garage.leave(),
        }
        if baking.is_none() && (baked > 0 || shell.front.menu.tick % 30 == 0) {
            baking = shell.front.menu.tile_pictures().into_iter().find(|(k, _)| !shell.front.art.has_icon(k));
            if baking.is_none() && baked > 0 {
                // the last one in: the GPU takes them, the stage lets its dresses go
                (shown_look, menu_images, baked) = (None, false, 0);
                baker.leave();
            }
        }
        if let Some((key, picture)) = &baking
            && let Some(texture) = baker.bake(picture, 320, 200)
        {
            shell.front.art.set_icon(key, texture);
            (baking, baked) = (None, baked + 1);
            if baked >= 8 {
                (shown_look, menu_images, baked) = (None, false, 1);
            }
        }
        // A shot stands it where the stand starts, so two shots of two picks compare.
        let turn = garage_view::Stage::turn(if shot.is_some() { 0 } else { shell.front.menu.tick });
        if let Some(w) = window.gpu().filter(|_| !shooting) {
            if !menu_images {
                w.renderer.set_images(&shell.front.art.images());
                menu_images = true;
            }
            menu_sprites.clear();
            shell.front.art.sprites(&shell.front.menu, (frame.width, frame.height), 0, &mut menu_sprites);
            w.draw(frame.width, frame.height, |r, t| {
                r.draw_sprites(t, &menu_sprites);
                if let Some([x, y, sw, sh]) = stage {
                    garage.draw_gpu(r, t, [x as u32, y as u32, sw as u32, sh as u32], turn);
                }
            })?;
            shown_look = None;
        } else {
            // Drawn again only when it looks different (V30): at 4K a menu is most of a tenth of a
            // second to draw and send. The Garage's stand turns under it every frame. The GPU's path
            // never compares, so it never makes the copy (P254).
            let look = (shell.front.menu.look(), frame.width, frame.height);
            let fresh = shown_look.as_ref() != Some(&look);
            if fresh {
                frame.color.fill(0);
                shell.front.art.draw(&shell.front.menu, &mut frame);
                shown_look = Some(look);
            }
            let turned = stage.is_some_and(|rect| garage.draw_soft(&mut frame, rect, turn, fresh));
            if fresh || turned {
                window.present(&frame.color, frame.width, frame.height)?;
            } else {
                window.present_again(&frame.color, frame.width, frame.height)?;
            }
        }
        if let Some(path) = shot.take_if(|_| shown >= args.shot_frame) {
            if let Some(dir) = path.parent() {
                std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
            }
            png::write_rgb(&path, frame.width, frame.height, &frame.color)?;
            println!("wrote {}", path.display());
            // A menu's shot is the run's whole point (K62): no `--frames` counts the menu's frames,
            // so it would otherwise run on to `--seconds`.
            break;
        }
        // The results picture (P390), written as photo mode's are; a failed write is said, not fatal.
        if results_now {
            results_photo = false;
            let said = photo::save(&shell.front.dir.join("photos"), frame.width, frame.height, &frame.color);
            println!("auto photo: results — {said} ({}x{})", frame.width, frame.height);
            shell.front.menu.note = Some(said);
        }
        shown += 1;
        busy += top.elapsed();
        if let Some(limit) = args.seconds {
            if started.elapsed().as_secs_f32() >= limit {
                break;
            }
        }
        let window = shell.window.as_mut().expect("the front end has a window");
        // F84: busy on input, the Garage's turning stand, or a download's moving bar.
        let moving = menu_input || stage.is_some() || keep_awake::AWAKE.on();
        let (vsync, asked) = args.pacing(&shell.front.menu.settings);
        let limit = menu_rate.limit(Instant::now(), menu_rate::Scene::Menu { busy: moving }, asked);
        let floor = picture_floor(window, (vsync, limit));
        limiter.wait(args.draw_frame().or(menu_floor(window, floor)));
    }
    if args.timings {
        let ms = busy.as_secs_f64() * 1000.0 / shown.max(1) as f64;
        println!("front end: {shown} frames, {ms:.2} ms a frame before the pace");
    }
    Ok(())
}

/// What the splash calls a device: the keyboard, or a pad by its name without its node.
/// A take-over in this frame's read of the devices (P210): 1P's device changed from `first` without
/// the menus, so they are the new one's too.
fn took_over(seats: &Seats, menu: &mut Menu, first: Option<Device<String>>) {
    let now = seats.first().cloned();
    if now == first || first.is_none() {
        return;
    }
    let Some(dev) = now.map(|d| match d {
        Device::Keys => Dev::Keys,
        Device::Pad(id) => Dev::Pad(id),
    }) else {
        return;
    };
    if menu.p1() != Some(&dev) && menu.p1().is_some() {
        menu.p1_name = dev_name(seats, &dev);
        menu.set_p1(dev);
    }
}

/// The Controllers screen's view of the seats and of every device plugged in (P210), the keyboard
/// first.
fn give_controllers(seats: &Seats, menu: &mut Menu) {
    let assigned: Vec<Option<Dev>> = seats
        .assigned()
        .into_iter()
        .map(|d| {
            d.map(|d| match d {
                Device::Keys => Dev::Keys,
                Device::Pad(id) => Dev::Pad(id),
            })
        })
        .collect();
    let mut present = vec![(Dev::Keys, "Keyboard".to_string())];
    for id in seats.plugged() {
        let dev = Dev::Pad(id);
        present.push((dev.clone(), dev_name(seats, &dev)));
    }
    menu.controllers(&assigned, &present);
}

/// The mouse dragging the Controllers screen's cards (P214): `events` in window pixels, into `view`
/// (x, y, width, height), the part of the `frame` the screen is drawn in.
fn drag_cards(menu: &mut Menu, events: &[window::MouseEvent], window: (usize, usize, usize), frame: (usize, usize), view: [usize; 4]) {
    for &(what, x, y) in events {
        let what = match what {
            window::Mouse::Down => menu::Mouse::Down,
            window::Mouse::Move => menu::Mouse::Move,
            window::Mouse::Up => menu::Mouse::Up,
        };
        let [fx, fy] = cursor::onto_frame((x, y), (window.0, window.1), frame, window.2);
        menu.mouse(what, [fx - view[0] as f32, fy - view[1] as f32], (view[2], view[3]));
    }
}

/// The seats the Controllers screen moved, handed to the pads (P210).
fn take_controllers(seats: &mut Seats, menu: &mut Menu) {
    let Some(moved) = menu.take_assigned() else { return };
    let mut to: [Option<Device<String>>; pad::SEATS] = Default::default();
    for (i, d) in moved.into_iter().enumerate().take(pad::SEATS) {
        to[i] = d.map(|d| match d {
            Dev::Keys => Device::Keys,
            Dev::Pad(id) => Device::Pad(id),
        });
    }
    let said: Vec<String> = to
        .iter()
        .enumerate()
        .filter_map(|(i, d)| {
            let d = d.as_ref()?;
            let dev = match d {
                Device::Keys => Dev::Keys,
                Device::Pad(id) => Dev::Pad(id.clone()),
            };
            Some(format!("{}P {}", i + 1, dev_name(seats, &dev)))
        })
        .collect();
    println!("controllers: {}", if said.is_empty() { "no seats".to_string() } else { said.join(", ") });
    seats.assign(&to);
}

fn dev_name(seats: &Seats, dev: &Dev) -> String {
    match dev {
        Dev::Keys => "Keyboard".to_string(),
        Dev::Pad(id) => {
            let name = seats.device_name(id).unwrap_or(id);
            name.split(" (/").next().unwrap_or(name).to_string()
        }
    }
}

impl Front {
    /// A note on the ticker lasts until the next ride.
    fn note_clear(&mut self) {
        self.menu.note = None;
    }
}

/// One ride: the old shell, start to finish. Under the front end `shell` is its window, pad and
/// menu, and the ride ends when the pause says so; without one it opens its own and runs until
/// Escape, the window closing, `--seconds` or the tape's end.
/// The settings' Picture Shape (P126) as the shell draws it.
fn aspect_of(picture: menu::Picture) -> Aspect {
    match picture {
        menu::Picture::Fill => Aspect::Fill,
        menu::Picture::Television => Aspect::Television,
        menu::Picture::Wide => Aspect::Wide,
        menu::Picture::Monitor => Aspect::Monitor,
        menu::Picture::Cinema => Aspect::Cinema,
        menu::Picture::Stretch => Aspect::Stretch,
    }
}

/// Models a slice uploads between two loading frames (P127).
const UPLOAD_SLICE: usize = 16;

/// The loading screen's own state across a ride's load (P127): its frame, its pace, and what it drew.
#[derive(Default)]
struct LoadScreen {
    frame: Option<Frame>,
    /// Whether the window's renderer has the menu's pictures.
    images: bool,
    sprites: Vec<game_render::gpu::Sprite>,
    /// The software frame's menu, while it is still what the window shows.
    shown: Option<Menu>,
    limiter: pace::Limiter,
    /// Escape held at the last frame, for its edge.
    escape: bool,
    frames: u32,
    since: Option<Instant>,
}

/// What a loading frame heard.
#[derive(Debug, PartialEq)]
enum Wait {
    On,
    /// Circle or Escape: back to the pick.
    Cancel,
    /// The window was closed.
    Quit,
}

/// The ride's build `build` on a thread of its own (P127), the loading screen drawn until it ends:
/// what it built, or what to leave for if the window was closed or the load cancelled, which stops
/// the thread before this returns. While the stopped build winds down the window draws the pick it
/// went back to and hears its close (P260): a load is never a frozen window, cancelled or not.
fn load_in_front<'env, T: Send + 'env>(
    shell: &mut Shell,
    args: &Args,
    progress: &loading::Progress,
    screen: &mut LoadScreen,
    build: impl FnOnce() -> Result<Result<T, Leave>, String> + Send + 'env,
) -> Result<Result<T, Leave>, String> {
    let Shell { window, seats, front } = shell;
    let mut stopped: Option<Instant> = None;
    // Never called in the browser, whose load runs before the loading screen would draw (`thread`).
    let wait = |stopping: Option<&mut Leave>| match stopping {
        None => pollster::block_on(load_tick(window, seats, Some(&mut *front), args, progress, screen)),
        Some(leave) => {
            stopped.get_or_insert_with(Instant::now);
            match leave {
                // A closed window has nothing to draw: its events are still pumped.
                Leave::Quit => {
                    if let Some(w) = window.as_mut() {
                        w.poll();
                    }
                    std::thread::sleep(Duration::from_millis(5));
                }
                _ => {
                    if pollster::block_on(loading_frame(window, seats, front, args, progress, screen))? == Wait::Quit {
                        println!("loading: closed while the cancelled load ended");
                        *leave = Leave::Quit;
                    }
                }
            }
            Ok(None)
        }
    };
    match loading::on_worker_winding(progress, build, wait)? {
        Ok(built) => Ok(built),
        Err(leave) => {
            let took = stopped.map_or(0.0, |at| at.elapsed().as_secs_f32());
            println!("loading: stopped in {took:.2} s, the load's thread is gone ({} running)", loading::workers());
            Ok(Err(leave))
        }
    }
}


/// A world tile's slow textures' levels, made on a thread of their own (MD28).
type Levels = std::sync::mpsc::Receiver<Vec<(usize, u8, game_render::gpu::Mips)>>;

/// A tile dressed mid-ride whose models are still going up: its dressing index, the models left, and
/// its slow textures' levels being made.
type Unshown = (usize, Vec<String>, Option<Levels>);

/// What putting up dressed tile `d`'s models takes (MD28): their slow textures' levels started on a
/// thread of their own, and every model left to go up, a few a frame.
fn dress_uploads(r: &Renderer, assets: &Assets, d: &world_dress::Dressed) -> Unshown {
    let work: Vec<_> = r.mips_wanted(assets, &d.taken.models).into_iter().map(|(t, keep)| (t, keep, assets.textures[t].clone())).collect();
    let (send, levels) = std::sync::mpsc::channel();
    thread::spawn(move || {
        let _ = send.send(work.into_iter().map(|(t, keep, tex)| (t, keep, game_render::gpu::Mips::of(&tex, keep))).collect());
    });
    (d.index, d.taken.models.iter().rev().cloned().collect(), Some(levels))
}

/// One loading frame where the front end has one, between two steps of a ride's load (P127): what
/// to leave the ride for, if anything. A cancel puts the pick back.
/// Wait while the app is away from the front (MD97: on the iPhone, the app switcher mid-load left
/// ground out for good, the GPU work made in the background refused): `what` says which upload waits.
fn wait_in_front(what: &str) {
    if gpuwin::in_front() {
        return;
    }
    let at = Instant::now();
    while !gpuwin::in_front() {
        std::thread::sleep(Duration::from_millis(50));
    }
    println!("loading: {what} waited {:.1} s for the app to be in front again", at.elapsed().as_secs_f32());
}

async fn load_tick(
    window: &mut Option<Screen>,
    seats: &mut Option<Seats>,
    front: Option<&mut Front>,
    args: &Args,
    progress: &loading::Progress,
    screen: &mut LoadScreen,
) -> Result<Option<Leave>, String> {
    let Some(front) = front else { return Ok(None) };
    if front.menu.loading.is_none() {
        front.menu.start_loading(&args.track);
    }
    match loading_frame(window, seats, front, args, progress, screen).await? {
        Wait::On => Ok(None),
        Wait::Cancel => {
            front.menu.back_to_pick();
            println!("loading: cancelled at {}, back on {:?}", progress.line(), front.menu.screen());
            Ok(Some(Leave::Pick))
        }
        Wait::Quit => {
            println!("loading: the window was closed at {}", progress.line());
            Ok(Some(Leave::Quit))
        }
    }
}

/// The menus' devices as [`Readers::read_at`] reads them (P165): each by its name for the menus,
/// with its moments since the last frame.
fn timed_reports(seats: &Seats, devices: Vec<(Device<String>, Report, u16)>) -> Vec<(Dev, Report, u16, Option<Vec<menu::Moment>>)> {
    devices
        .into_iter()
        .map(|(d, r, taps)| {
            let moments = seats.moments(&d);
            match d {
                Device::Keys => (Dev::Keys, r, taps, moments),
                Device::Pad(id) => (Dev::Pad(id), r, taps, moments),
            }
        })
        .collect()
}

/// The loading screen, drawn once, and the window's events and the menus' devices read: the
/// front end's frame (`front_end`'s loop) with the load's bar for its menu.
async fn loading_frame(
    window: &mut Option<Screen>,
    seats: &mut Option<Seats>,
    front: &mut Front,
    args: &Args,
    progress: &loading::Progress,
    screen: &mut LoadScreen,
) -> Result<Wait, String> {
    let Some(window) = window.as_mut() else { return Ok(Wait::On) };
    screen.since.get_or_insert_with(Instant::now);
    window.poll();
    if window.closed() {
        return Ok(Wait::Quit);
    }
    // P298: away while a ride loads: nothing to pause yet.
    if let Some(asked) = away::away() {
        front.save_now();
        away::answered(asked);
    }
    window.show_cursor(cursor::shown(cursor::Showing::Front, window.focused()));
    let (width, height) = match args.size {
        Some(size) => size,
        None => args.aspect.frame((window.width, window.height), window.scale),
    };
    if screen.frame.as_ref().is_none_or(|f| (f.width, f.height) != (width, height)) {
        screen.frame = Some(Frame::new(width, height, [0, 0, 0]));
        screen.shown = None;
    }
    // Back is Circle on the pads that drive the menus, or Escape on its edge.
    let esc = window.pressed(key::ESCAPE);
    let mut back = esc && !screen.escape;
    screen.escape = esc;
    if let Some(seats) = seats.as_mut() {
        seats.keys_at(window.key_moments());
        let devices = seats.devices(&|code| window.pressed(code));
        let now = crate::window::shell_us();
        let reports = timed_reports(seats, devices);
        let menu = &front.menu;
        let presses = front.readers.read_at(&reports, &|d: &Dev| menu.hosts(d), now);
        back |= presses.iter().any(|(_, p)| p.back);
        while let Some(more) = front.readers.more() {
            back |= more.iter().any(|(_, p)| p.back);
        }
    }
    back |= loading::hook_fires(loading::CANCEL, screen.frames, progress);
    if loading::hook_fires(loading::CLOSE, screen.frames, progress) {
        println!("loading: closed at {} ({})", progress.line(), loading::CLOSE);
        return Ok(Wait::Quit);
    }
    if let Some(l) = &mut front.menu.loading {
        l.done = progress.done();
        l.stage = progress.line();
    }
    front.menu.elapse_to(crate::window::shell_us());
    let ticks = front.menu.take_ticks();
    front.menu.tick = front.menu.tick.wrapping_add(ticks);
    let frame = screen.frame.as_mut().expect("made above");
    if let Some(w) = window.gpu() {
        if !screen.images {
            w.renderer.set_images(&front.art.images());
            screen.images = true;
        }
        screen.sprites.clear();
        front.art.sprites(&front.menu, (frame.width, frame.height), 0, &mut screen.sprites);
        let sprites = &screen.sprites;
        w.draw(frame.width, frame.height, |r, t| r.draw_sprites(t, sprites))?;
    } else {
        let look = front.menu.look();
        if screen.shown.as_ref() != Some(&look) {
            frame.color.fill(0);
            front.art.draw(&front.menu, frame);
            window.present(&frame.color, frame.width, frame.height)?;
            screen.shown = Some(look);
        } else {
            window.present_again(&frame.color, frame.width, frame.height)?;
        }
    }
    screen.frames += 1;
    let floor = picture_floor(window, args.pacing(&front.menu.settings));
    screen.limiter.wait(args.draw_frame().or(menu_floor(window, floor)).or(Some(Duration::from_millis(16))));
    pace::shown().await;
    Ok(if back { Wait::Cancel } else { Wait::On })
}

/// Which of world tile `tile`'s dressed props are knockable bodies (V132), by their place among
/// `props`: found by name and place, as the ride finds a struck one's.
fn world_loose(world_props: &[Option<(usize, String, game_render::mat::V3, game_sim::contact::Node)>], tile: usize, props: &[view::Placement]) -> Vec<usize> {
    world_props
        .iter()
        .flatten()
        .filter(|(t, ..)| *t == tile)
        .filter_map(|(_, name, pos, _)| props.iter().position(|p| p.model.eq_ignore_ascii_case(name) && p.pos.sub(*pos).len() < 0.01))
        .collect()
}

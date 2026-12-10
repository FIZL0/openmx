/// The command line. `Ok(None)` means `--help` was asked for and the shell should not start.
fn parse_args() -> Result<Option<Args>, String> {
    let mut args = Args {
        // The freeride area D6 read and proved: no gates, no laps, nobody else on the track.
        track: "free06".to_string(),
        bike: "125sx".to_string(),
        // The stock gear. Every other rider archive on the disc is a repaint of the same body.
        rider: "thq1".to_string(),
        restarts: 0,
        stores: Vec::new(),
        size: None,
        scale: 1,
        seconds: None,
        pad: None,
        shot: None,
        shot_frame: 0,
        photo_at: None,
        shot_pose: None,
        more_poses: Vec::new(),
        overview: false,
        overlay: None,
        speedometer: None,
        minimap: None,
        show_fps: None,
        colour16: None,
        auto_photos: None,
        world_sky: None,
        hud_scale: None,
        camera: START_CAMERA.to_string(),
        camera_asked: false,
        camera_view: None,
        fp_adjust: None,
        trace_camera: false,
        moment: None,
        wrecks: true,
        air_wrecks: true,
        backwards_bail: false,
        props_put_back: false,
        atv: String::new(),
        mxvatv_car: String::new(),
        vibration: true,
        modifiers: game_sim::modifiers::Mods::original(),
        trace: None,
        trace_dt: None,
        trace_brake: false,
        trace_gas: false,
        trace_stick: None,
        trace_feel: false,
        seams: false,
        trace_air: false,
        phy: None,
        trace_at: None,
        fly_at: None,
        world_ground_all: false,
        world_reach: None,
        world_fine: Some(worlds::FINE_REACH),
        world_chunks: None,
        world_stand_in: true,
        warm: true,
        world_sweep: None,
        trace_switch: None,
        online_script: Vec::new(),
        trace_stick_y: Vec::new(),
        record: None,
        play: None,
        phase: TickPhase::default(),
        wiring: Wiring::default(),
        pads: None,
        controls: None,
        scheme_flag: false,
        plane_flag: false,
        preset_flag: false,
        vehicle: Kind::Bike,
        players: 1,
        split: Split::default(),
        aspect: Aspect::default(),
        aspect_asked: false,
        plants: None,
        foliage: None,
        textures: None,
        filtering: None,
        shadows: None,
        shadow_quality: None,
        original_wheels: false,
        headless: false,
        frames: None,
        steady_clock: false,
        sim_thread: sim_thread::Mode::Auto,
        run_ahead: true,
        draw_fps: None,
        vsync: None,
        fps_limit: None,
        online: None,
        peers: Vec::new(),
        seats: None,
        lobby: None,
        lobby_start: None,
        set: None,
        others: Vec::new(),
        look: roster::Look::default(),
        garage: false,
        pad_of: Vec::new(),
        sound: true,
        timings: false,
        trace_picture: false,
        trace_hash: false,
        display: std::env::var("DISPLAY").unwrap_or_else(|_| ":0".to_string()),
        menu: false,
        race: None,
        race_bot: false,
        race_seed: None,
        ride_flag: false,
        screen: None,
        screen_tab: None,
        open_list: false,
        menu_row: None,
        wiring_flags: (false, false),
        fps: false,
        renderer: Backend::default(),
        graphics: None,
        render_scale: None,
        render_scale_asked: false,
        detail: None,
        video_asked: false,
        mods: None,
        mods_asked: false,
        mod_store: None,
        tricks: None,
        handling: None,
        fliers: None,
        flier_skin: None,
        flier_picks: Vec::new(),
        handling_picks: Vec::new(),
        room_handling: None,
        room_machines: None,
        room_tricks: None,
        trick_packs: None,
        handling_pack: None,
        brake_gyro: None,
        gas_gyro: None,
        markers: None,
        where_only: false,
    };
    // A phone's world is held nearer (P301); `--world-reach` and `--world-fine` still say otherwise.
    if let Some((reach, fine)) = menu::video::world_reach(&menu::video::Device::here()) {
        args.world_reach = Some(reach);
        args.world_fine = Some(fine);
    }
    // And its ground held lean on the GPU (P301a); `--world-lean` does it anywhere.
    if menu::video::world_lean(&menu::video::Device::here()) {
        game_render::gpu::WORLD_LEAN.store(true, std::sync::atomic::Ordering::Relaxed);
    }
    let mut argv = argv().into_iter();
    while let Some(a) = argv.next() {
        let mut next = |what: &str| argv.next().ok_or(format!("{a} wants {what}"));
        // The flags that pick a ride, which is what the shell did before it had a front end.
        if matches!(
            a.as_str(),
            "--track" | "--play" | "--record" | "--moment" | "--vehicle" | "--phy" | "--ride" | "--headless"
                | "--players" | "--frames" | "--online" | "--set" | "--garage" | "--race" | "--laps" | "--racers"
        ) || a.starts_with("--trace")
        {
            args.ride_flag = true;
        }
        match a.as_str() {
            "--ride" => {}
            "--menu" => args.menu = true,
            // P327: a race on `--track` (its own track is set when the ride starts), laps and riders.
            "--race" => _ = args.race.get_or_insert_with(menu::RaceSetup::default),
            "--laps" | "--racers" => {
                let n: u32 = next("a number")?.parse().map_err(|e| format!("{a}: {e}"))?;
                let r = args.race.get_or_insert_with(menu::RaceSetup::default);
                if a == "--laps" {
                    r.laps = n.clamp(1, menu::race::MOST_LAPS);
                } else {
                    r.riders = n.clamp(1, menu::race::MOST_RIDERS);
                }
            }
            // S496: a race on Supercross01 (a later `--track` moves it) with this many AI riders, their
            // ground controller and the start gate's crossing test run by the lift (game-lift) in place
            // of the ports.
            "--ai" => {
                let n: u32 = next("a number of AI riders")?.parse().map_err(|e| format!("{a}: {e}"))?;
                args.race.get_or_insert_with(menu::RaceSetup::default).riders = (n + 1).clamp(1, menu::race::MOST_RIDERS);
                args.track = "sx01".to_string();
                args.ride_flag = true;
                _ = game_sim::ai::LIFTED.set(game_lift::bridge::controls);
                _ = game_sim::race::LIFTED.set(game_lift::bridge::crossed);
            }
            "--race-bot" => args.race_bot = true,
            "--race-seed" => {
                let n = next("a number")?;
                let seed = match n.strip_prefix("0x") {
                    Some(hex) => u32::from_str_radix(hex, 16),
                    None => n.parse(),
                };
                args.race_seed = Some(seed.map_err(|e| format!("{a}: {e}"))?);
            }
            "--open-list" => args.open_list = true,
            "--menu-row" => args.menu_row = Some(next("a row's label")?),
            "--where" => args.where_only = true,
            // P191: the updater asks nothing this run (a flag the browser's build takes and ignores)
            "--no-update-check" => {
                #[cfg(not(target_arch = "wasm32"))]
                update::NO_CHECK.store(true, std::sync::atomic::Ordering::Relaxed);
            }
            "--screen" => {
                let w = next("a screen: main, tracks, garage, settings, controls, keyboard or pause, or a tab")?;
                match (menu::Screen::from_word(&w), menu::Screen::tab_from_word(&w)) {
                    (Some(screen), _) => args.screen = Some(screen),
                    (None, Some((screen, tab))) => (args.screen, args.screen_tab) = (Some(screen), Some(tab)),
                    (None, None) => {
                        return Err(format!(
                            "--screen: main, tracks, garage, settings, controls, keyboard or pause, or a tab \
                             (ride, display, graphics, audio, camera, original, rider, bike, gear), not {w}"
                        ));
                    }
                }
                args.menu = true;
            }
            "--track" => args.track = disc_worlds::id_of(&next("a track name, like free06")?).to_string(),
            "--mods" => {
                let v = next("a mods folder, or off")?;
                args.mods_asked = true;
                args.mods = (v != "off").then(|| std::path::PathBuf::from(v));
            }
            "--mod-store" => args.mod_store = Some(next("the mod store's address, like http://127.0.0.1:8000")?),
            "--bike" => args.bike = next("a bike name, like 125sx")?,
            "--rider" => args.rider = next("a rider name, like thq1, or none")?,
            "--pad" => args.pad = Some(next("a device, like /dev/input/js0")?),
            "--pads" => {
                args.pads = Some(
                    pad::Seat::parse_list(&next("seats, like k,0,1")?)
                        .map_err(|why| format!("--pads: {why}"))?,
                );
            }
            // A layout (P40), or as before P40 the bindings file, which `--bindings` also names.
            "--controls" => {
                let v = next("new, original, one per seat (new,original), or a bindings file")?;
                match Scheme::parse_list(&v) {
                    Ok(schemes) => {
                        args.scheme_flag = true;
                        args.wiring.schemes = schemes;
                    }
                    Err(_) if v.split(',').all(|w| Scheme::from_word(w).is_some()) => {
                        return Err(format!("--controls: {v}: at most {SEATS} seats"));
                    }
                    Err(_) => args.controls = Some(v.into()),
                }
            }
            // How the biplane's stick reads (P50, P69), per seat like --controls.
            "--biplane-controls" => {
                let v = next("new, screen, original, or one per seat (new,original)")?;
                args.wiring.planes = PlaneScheme::parse_list(&v).map_err(|why| format!("--biplane-controls: {why}"))?;
                args.plane_flag = true;
            }
            // The original's controller preset under its layout (P79), per seat like --controls.
            "--preset" => {
                let v = next("a controller preset from 0 to 3, or one per seat (0,2)")?;
                args.wiring.presets = Scheme::parse_presets(&v).map_err(|why| format!("--preset: {why}"))?;
                args.preset_flag = true;
            }
            "--bindings" => args.controls = Some(next("a bindings file")?.into()),
            "--shot" => args.shot = Some(next("a path for the first frame")?.into()),
            "--shot-frame" => {
                args.shot_frame = next("which frame to write")?
                    .parse()
                    .map_err(|_| "--shot-frame: not a frame number")?;
            }
            "--photo-at" => {
                args.photo_at = Some(next("which frame photo mode takes a picture on")?.parse().map_err(|_| "--photo-at: not a frame number")?);
            }
            "--overview" => args.overview = true,
            "--shot-pose" => {
                let pose = shot_pose::Pose::parse(&next("x,y,z,yaw,pitch,fov")?)?;
                match args.shot_pose {
                    None => args.shot_pose = Some(pose),
                    Some(_) => args.more_poses.push(pose),
                }
            }
            "--hud" => return Err("--hud: the debug HUD is gone (P170); the ride HUD is the default, --overlay none hides it".into()),
            "--overlay" => {
                let word = next("hud or none")?;
                if menu::Overlay::GONE.contains(&word.as_str()) {
                    return Err(format!("--overlay: {word:?} is gone (P170): there is the HUD, hud, or none"));
                }
                let overlay = menu::Overlay::from_word(&word).ok_or_else(|| format!("--overlay: {word:?} is not hud or none"))?;
                args.overlay = Some(overlay);
            }
            "--markers" => {
                let v = next("on, off, or one per seat (on,off)")?;
                args.markers = Some(menu::markers_seats(&v).ok_or_else(|| format!("--markers: {v:?} is not on or off, one per seat"))?);
            }
            "--handling" => {
                let word = next("original or mxvatv")?;
                let h = game_sim::handling::Handling::from_word(&word).ok_or_else(|| format!("--handling: {word:?} is not original, mxvatv or untamed"))?;
                args.handling = Some(h);
            }
            "--tricks" => {
                // MD77: original, mxvatv (the first pack in the folder), or the packs to stack by id
                let word = next("original, mxvatv, or trick pack ids")?;
                args.tricks = Some(menu::Tricks::from_word(&word).unwrap_or(menu::Tricks::MxVsAtv));
                args.trick_packs = Some(match menu::Tricks::from_word(&word) {
                    Some(_) => Vec::new(),
                    None => trick_packs::ids_of_room(&word),
                });
            }
            "--handling-pack" => args.handling_pack = Some(next("a trick pack id")?),
            "--fliers" => {
                let word = next("original or mxvatv")?;
                args.fliers = Some(match word.as_str() {
                    "original" => false,
                    "mxvatv" => true,
                    _ => return Err(format!("--fliers: {word:?} is not original or mxvatv")),
                });
            }
            "--flier-skin" => {
                let word = next("a skin, 1 or more")?;
                let n = word.parse::<usize>().ok().filter(|n| *n >= 1).ok_or_else(|| format!("--flier-skin: {word:?} is not a skin number, 1 or more"))?;
                args.flier_skin = Some(n - 1);
            }
            "--speedometer" => {
                let word = next("digital or analog")?;
                let style = menu::Speedometer::from_word(&word)
                    .ok_or_else(|| format!("--speedometer: {word:?} is not digital or analog"))?;
                args.speedometer = Some(style);
            }
            "--world-sky" => {
                let word = next("global or per-map")?;
                args.world_sky = Some(menu::WorldSky::from_word(&word).ok_or_else(|| format!("--world-sky: {word:?} is not global or per-map"))?);
            }
            flag @ ("--brake-gyro" | "--gas-gyro") => {
                let on = match next("on or off")?.as_str() {
                    "on" => true,
                    "off" => false,
                    word => return Err(format!("{flag}: {word:?} is not on or off")),
                };
                match flag {
                    "--brake-gyro" => args.brake_gyro = Some(on),
                    _ => args.gas_gyro = Some(on),
                }
            }
            "--minimap" => {
                args.minimap = Some(match next("on or off")?.as_str() {
                    "on" => true,
                    "off" => false,
                    word => return Err(format!("--minimap: {word:?} is not on or off")),
                });
            }
            "--show-fps" => {
                args.show_fps = Some(match next("on or off")?.as_str() {
                    "on" => true,
                    "off" => false,
                    word => return Err(format!("--show-fps: {word:?} is not on or off")),
                });
            }
            "--colour16" => {
                args.colour16 = Some(match next("on or off")?.as_str() {
                    "on" => true,
                    "off" => false,
                    word => return Err(format!("--colour16: {word:?} is not on or off")),
                });
            }
            "--auto-photos" => {
                let word = next("wrecks, tricks and results, comma-separated, or off")?;
                args.auto_photos = Some(menu::AutoPhotos::from_word(&word).ok_or_else(|| format!("--auto-photos: {word:?} is not a list of wrecks, tricks and results, or off"))?);
            }
            "--hud-scale" => {
                let word = next("a HUD scale from 50 to 150 in tens")?;
                let n = menu::hud_scale_word(&word).ok_or_else(|| format!("--hud-scale: {word:?} is not 50 to 150 in steps of 10"))?;
                args.hud_scale = Some(n);
            }
            "--fps" => args.fps = true,
            "--graphics" => {
                let word = next("original, far, farther or full")?;
                let graphics = Graphics::from_word(&word)
                    .ok_or_else(|| format!("--graphics: {word:?} is not original, x2, x3, far, x6, farther, x12, x16 or full"))?;
                args.graphics = Some(graphics);
            }
            "--renderer" => args.renderer = Backend::parse(&next("gpu or software")?)?,
            "--render-scale" => {
                let v = next("auto, or a fraction of the frame like 0.75")?;
                args.render_scale_asked = true;
                args.render_scale = match v.as_str() {
                    "auto" => None,
                    _ => Some(
                        v.parse::<f32>()
                            .ok()
                            .filter(|f| (game_render::gpu::MIN_SCALE..=1.0).contains(f))
                            .ok_or_else(|| format!("--render-scale: auto, or a fraction from {} to 1, not {v:?}", game_render::gpu::MIN_SCALE))?,
                    ),
                };
            }
            "--camera" => {
                args.camera = next("a camera preset's name, like \"Freestyle Cam\"")?;
                args.camera_asked = true;
            }
            "--camera-view" => {
                let v = next("original, default, or five numbers: fov,distance,height,plane distance,plane height")?;
                args.camera_view = Some(match v.as_str() {
                    "original" => menu::CameraView::ORIGINAL,
                    "default" => menu::CameraView::DEFAULT,
                    _ => menu::CameraView::parse(&v.replace(',', " "))
                        .ok_or_else(|| format!("--camera-view: original, default or five numbers like 4,115,110,120,115, not {v:?}"))?,
                });
            }
            "--fp-adjust" => {
                let v = next("four numbers: bob,up,forward,fov")?;
                args.fp_adjust = Some(chase::FpAdjust::parse(&v).ok_or_else(|| format!("--fp-adjust: four numbers like 1,0,0.5,5, not {v:?}"))?);
            }
            "--moment" => {
                let file: std::path::PathBuf = next("a moment file")?.into();
                let out: std::path::PathBuf = next("a path for the frame")?.into();
                args.moment = Some((file, out));
            }
            "--display" => args.display = next("a display, like :0")?,
            "--no-wrecks" => args.wrecks = false,
            "--no-air-wrecks" => args.air_wrecks = false,
            "--backwards-bail" => args.backwards_bail = true,
            "--props-put-back" => args.props_put_back = true,
            "--atv" => args.atv = next("a quad's handling file, like atv_Race250P (atv_Race250P@untamed_atv for a pack's)")?,
            "--mxvatv-car" => args.mxvatv_car = next("an MX vs. ATV car: buggy, monstertruck, baja, golfcart or sandrail")?,
            "--no-vibration" => args.vibration = false,
            "--modifiers" => {
                args.modifiers =
                    game_sim::modifiers::Mods::parse(&next("modifiers, like gravity=50")?).map_err(|e| format!("--modifiers: {e}"))?
            }
            "--record" => args.record = Some(next("a path for the tape")?.into()),
            "--play" => args.play = Some(next("a tape to ride")?.into()),
            "--phase" => {
                args.phase = match next("first or second")?.as_str() {
                    "first" => TickPhase::First,
                    "second" => TickPhase::Second,
                    other => return Err(format!("--phase: first or second, not {other}")),
                }
            }
            "--throttle" => {
                args.wiring_flags.0 = true;
                // L2 is no throttle since P81 (user, 2026-10-22): it is the new layout's brake.
                args.wiring.throttle = match next("cross or r2")?.as_str() {
                    "cross" => Throttle::Cross,
                    "r2" => Throttle::Trigger(Control::R2),
                    other => return Err(format!("--throttle: cross or r2, not {other}")),
                }
            }
            "--pad-pressure" => {
                args.wiring_flags.1 = true;
                args.wiring.pressure =
                    Wiring::parse_pressures(&next("an axis map, like ds2@8, or none")?)
                        .map_err(|why| format!("--pad-pressure: {why}"))?;
            }
            "--trace-brake" => args.trace_brake = true,
            "--trace-gas" => args.trace_gas = true,
            "--trace-feel" => args.trace_feel = true,
            "--seams" => args.seams = true,
            "--trace-camera" => args.trace_camera = true,
            "--trace-air" => args.trace_air = true,
            "--online-script" => {
                let bad = || "--online-script: FRAME:WORD,... (a machine, biplane@pack/skin, gas, lift, dress or sit, or pN=WORD)".to_string();
                for pair in next("frame:word pairs")?.split(',') {
                    let (f, word) = pair.split_once(':').ok_or_else(bad)?;
                    let word = word.trim();
                    let (k, picked) = script_player(word);
                    let ok = match k {
                        0 => ["gas", "lift", "dress", "sit"].contains(&picked) || parse_switch_word(picked).is_ok(),
                        _ => ["gas", "lift"].contains(&picked) || parse_switch_word(picked).is_ok_and(|(_, pick)| pick.is_none()),
                    };
                    if !ok {
                        return Err(bad());
                    }
                    args.online_script.push((f.trim().parse().map_err(|_| bad())?, word.to_string()));
                }
                args.online_script.sort_by_key(|&(f, _)| f);
            }
            "--trace-switch" => {
                args.trace_switch = Some(
                    next("a frame to switch at")?
                        .parse()
                        .map_err(|_| "--trace-switch: not a number of frames")?,
                );
            }
            "--trace-stick-y" => {
                let bad = || "--trace-stick-y: FRAME:Y,FRAME:Y,...".to_string();
                for pair in next("frame:y pairs")?.split(',') {
                    let (f, y) = pair.split_once(':').ok_or_else(bad)?;
                    let at = f.trim().parse().map_err(|_| bad())?;
                    args.trace_stick_y.push((at, y.trim().parse().map_err(|_| bad())?));
                }
            }
            "--trace-at" => {
                let v: Vec<f32> = next("x,z,degrees")?
                    .split(',')
                    .map(|w| w.trim().parse())
                    .collect::<Result<_, _>>()
                    .map_err(|_| "--trace-at: x,z,degrees")?;
                let [x, z, deg] = v[..] else { return Err("--trace-at: x,z,degrees".into()) };
                args.trace_at = Some((x, z, deg));
            }
            "--fly-at" => {
                let v: Vec<f32> = next("x,z,degrees,feet")?
                    .split(',')
                    .map(|w| w.trim().parse())
                    .collect::<Result<_, _>>()
                    .map_err(|_| "--fly-at: x,z,degrees,feet")?;
                let [x, z, deg, ft] = v[..] else { return Err("--fly-at: x,z,degrees,feet".into()) };
                args.fly_at = Some([x, z, deg, ft]);
            }
            "--vehicle" => args.vehicle = Kind::parse(&next("a vehicle, bike or biplane")?)?,
            "--players" => {
                let n = next("a number of players, 1 to 8")?;
                args.players = n.parse().map_err(|_| format!("--players: {n:?} is not a number"))?;
                Layout::for_players(args.players, args.split)?;
            }
            "--split" => args.split = Split::parse(&next("h or v")?)?,
            "--aspect" => (args.aspect, args.aspect_asked) = (Aspect::parse(&next("auto, 4:3, 16:9, 16:10, 21:9 or stretch")?)?, true),
            "--wheels" => match next("blurred or original")?.as_str() {
                "original" => args.original_wheels = true,
                "blurred" => args.original_wheels = false,
                word => return Err(format!("--wheels: {word:?} is not blurred or original")),
            },
            "--plants" => {
                let word = next("smooth or original")?;
                args.plants = Some(game_render::eco::Lod::from_word(&word).ok_or_else(|| format!("--plants: {word:?} is not smooth or original"))?);
            }
            "--textures" => {
                args.textures = match next("upscaled or original")?.as_str() {
                    "upscaled" => Some(true),
                    "original" => Some(false),
                    word => return Err(format!("--textures: {word:?} is not upscaled or original")),
                };
            }
            "--foliage" => {
                let word = next("cutout or original")?;
                args.foliage = Some(game_render::eco::Foliage::from_word(&word).ok_or_else(|| format!("--foliage: {word:?} is not cutout or original"))?);
            }
            "--texture-filtering" => {
                let word = next("off, 2, 4, 8 or 16")?;
                args.filtering = Some(menu::Filtering::from_word(&word).ok_or_else(|| format!("--texture-filtering: {word:?} is not off, 2, 4, 8 or 16"))?);
            }

            "--detail" => {
                let word = next("full or reduced")?;
                args.detail = Some(menu::video::Detail::from_word(&word).ok_or_else(|| format!("--detail: {word:?} is not full or reduced"))?);
            }
            // P223: every row a preset sets, as the Graphics tab's Preset row sets them; a row's own
            // flag given after it wins.
            "--video-preset" => {
                let word = next("high, medium, low, deck or phone")?;
                let p = menu::video::Preset::ALL
                    .into_iter()
                    .find(|p| p.label().split_whitespace().last().is_some_and(|w| w.eq_ignore_ascii_case(&word)))
                    .ok_or_else(|| format!("--video-preset: {word:?} is not high, medium, low, deck or phone"))?;
                let l = p.look();
                args.graphics = Some(l.draw);
                args.filtering = Some(l.filtering);
                args.shadows = Some(l.shadows);
                args.shadow_quality = Some(l.shadow_quality);
                args.detail = Some(l.detail);
                (args.render_scale, args.render_scale_asked) = (l.scale.fraction(), true);
                args.fps_limit = Some(l.limit);
            }
            "--shadows" => {
                let word = next("off, on or all")?;
                let (shadows, quality) = game_render::shadow::Shadows::from_old_word(&word).ok_or_else(|| format!("--shadows: {word:?} is not off, on or all"))?;
                args.shadows = Some(shadows);
                args.shadow_quality = quality.or(args.shadow_quality);
            }
            "--shadow-quality" => {
                let word = next("original, low or high")?;
                args.shadow_quality = Some(game_render::shadow::ShadowQuality::from_word(&word).ok_or_else(|| format!("--shadow-quality: {word:?} is not original, low or high"))?);
            }
            "--headless" => args.headless = true,
            "--no-sound" => args.sound = false,
            "--timings" => args.timings = true,
            "--world-ground" => {
                args.world_ground_all = match next("all or near")?.as_str() {
                    "all" => true,
                    "near" => false,
                    w => return Err(format!("--world-ground: all or near, not {w}")),
                }
            }
            "--world-stand-in" => {
                args.world_stand_in = match next("on or off")?.as_str() {
                    "on" => true,
                    "off" => false,
                    w => return Err(format!("--world-stand-in: on or off, not {w}")),
                }
            }
            "--warm" => {
                args.warm = match next("on or off")?.as_str() {
                    "on" => true,
                    "off" => false,
                    w => return Err(format!("--warm: on or off, not {w}")),
                }
            }
            "--world-chunks" => {
                args.world_chunks = Some(next("chunks")?.parse().ok().filter(|&n| n > 0).ok_or("--world-chunks: a count over 0")?);
            }
            "--world-sweep" => {
                let v: Vec<f32> = next("x0,z0,x1,z1")?
                    .split(',')
                    .map(|w| w.trim().parse())
                    .collect::<Result<_, _>>()
                    .map_err(|_| "--world-sweep: x0,z0,x1,z1 in world feet")?;
                let [x0, z0, x1, z1] = v[..] else { return Err("--world-sweep: x0,z0,x1,z1 in world feet".into()) };
                args.world_sweep = Some([x0, z0, x1, z1]);
            }
            "--world-reach" => {
                let v: Vec<f32> =
                    next("load,drop")?.split(',').map(|w| w.trim().parse()).collect::<Result<_, _>>().map_err(|_| "--world-reach: load,drop in feet")?;
                let [load, drop] = v[..] else { return Err("--world-reach: load,drop in feet".into()) };
                if !(load > 0.0 && drop >= load) {
                    return Err("--world-reach: 0 < load <= drop".into());
                }
                args.world_reach = Some(game_sim::tiles::Reach { load: F(load), drop: F(drop) });
            }
            "--world-lean" => game_render::gpu::WORLD_LEAN.store(true, std::sync::atomic::Ordering::Relaxed),
            "--world-fine" => {
                let w = next("load,drop or off")?;
                args.world_fine = if w == "off" {
                    None
                } else {
                    let v: Vec<f32> = w.split(',').map(|w| w.trim().parse()).collect::<Result<_, _>>().map_err(|_| "--world-fine: load,drop in feet, or off")?;
                    let [load, drop] = v[..] else { return Err("--world-fine: load,drop in feet, or off".into()) };
                    if !(load > 0.0 && drop >= load) {
                        return Err("--world-fine: 0 < load <= drop".into());
                    }
                    Some(game_sim::tiles::Reach { load: F(load), drop: F(drop) })
                };
            }
            "--trace-picture" => args.trace_picture = true,
            "--trace-hash" => args.trace_hash = true,
            "--frames" => {
                args.frames = Some(
                    next("a number of frames")?.parse().map_err(|_| "--frames: not a number of frames")?,
                )
            }
            "--steady-clock" => args.steady_clock = true,
            "--sim-thread" => {
                args.sim_thread = sim_thread::Mode::parse(&next("auto, on or off")?).ok_or("--sim-thread: auto, on or off")?
            }
            "--run-ahead" => {
                args.run_ahead = match next("on or off")?.as_str() {
                    "on" => true,
                    "off" => false,
                    w => return Err(format!("--run-ahead: on or off, not {w}")),
                }
            }
            "--draw-fps" => {
                let fps: f32 = next("pictures a second")?.parse().map_err(|_| "--draw-fps: not a number")?;
                if !(fps > 0.0) {
                    return Err("--draw-fps: more than none a second".into());
                }
                args.draw_fps = Some(fps);
            }
            "--vsync" => {
                args.vsync = Some(match next("on or off")?.as_str() {
                    "on" => true,
                    "off" => false,
                    w => return Err(format!("--vsync: on or off, not {w:?}")),
                })
            }
            "--fps-limit" => {
                let w = next("off, a number of pictures a second, or refresh")?;
                args.fps_limit = Some(
                    menu::FrameLimit::from_word(&w).ok_or_else(|| format!("--fps-limit: off, 1 to 1000, or refresh, not {w:?}"))?,
                );
            }
            "--online" => args.online = Some(next("this machine, like host@0.0.0.0:7000")?),
            "--peer" => args.peers.push(next("another machine, like g@192.168.1.20:7000")?),
            "--seats" => args.seats = Some(next("who sits where, like host,g,g")?),
            "--lobby" => {
                args.lobby = Some(lobby_ride::Ask::parse(&next("host, host:SEATS or join:CODE")?)?);
                args.ride_flag = true;
            }
            "--phy" => args.phy = Some(next("a .phy on the disc, like race125p.phy")?),
            "--set" => {
                let w = next("one of the bike sets, like race250p")?;
                // The player rides P: an A word (the AI riders' files) rides its P twin (Set::ridden).
                args.set = Some(roster::Set::from_player_word(&w).ok_or(format!("--set: like race125p or pro500p, not {w}"))?);
            }
            "--garage" => args.garage = true,
            "--trace-stick" => {
                args.trace_stick = Some(
                    next("a stick position, -1 to 1")?
                        .parse()
                        .map_err(|_| "--trace-stick: not a number")?,
                );
            }
            "--trace-dt" => {
                args.trace_dt = Some(
                    next("a frame length in seconds")?
                        .parse()
                        .map_err(|_| "--trace-dt: not a number of seconds")?,
                );
            }
            "--trace" => {
                args.trace = Some(
                    next("how many frames to trace")?
                        .parse()
                        .map_err(|_| "--trace: not a number of frames")?,
                )
            }
            "--seconds" => {
                args.seconds = Some(
                    next("how long to ride")?
                        .parse()
                        .map_err(|_| "--seconds: not a number of seconds")?,
                )
            }
            "--scale" => {
                args.scale = next("how many window pixels to a frame pixel")?
                    .parse()
                    .map_err(|_| "--scale: not a whole number")?;
                if args.scale == 0 {
                    return Err("--scale: a pixel is at least one pixel".into());
                }
            }
            "--size" => {
                let v = next("WIDTHxHEIGHT")?;
                let (w, h) = v.split_once('x').ok_or("--size wants WIDTHxHEIGHT")?;
                let w: usize = w.parse().map_err(|_| "--size: not a width")?;
                let h: usize = h.parse().map_err(|_| "--size: not a height")?;
                if w == 0 || h == 0 {
                    return Err("--size: a window has to have some pixels in it".into());
                }
                args.size = Some((w, h));
            }
            "--version" | "-V" => {
                println!("{}", menu::VERSION_LINE);
                return Ok(None);
            }
            "--help" | "-h" => {
                println!(
                    "openmx [DISC.iso] [--where] [--no-update-check] [--version]\n\
                     \x20      (the disc: this, else kit.toml's above the working directory, else the one\n\
                     \x20      remembered in the data folder, else a picker asks; --where says which, and\n\
                     \x20      where settings.txt, controls.txt and mods/ are; --no-update-check: the main\n\
                     \x20      menu doesn't ask GitHub for a newer build this run)\n\
                     openmx [--menu [--screen main|tracks|settings|controls|keyboard|pause|TAB [--menu-row TEXT] [--open-list]]]\n\
                            [--ride] [--track free06] [--bike 125sx] [--rider thq1] [--size 640x448]\n\
                            [--scale 1]\n\
                            [--pad /dev/input/js0] [--display :0] [--seconds N] [--shot PATH]\n\
                            [--moment FILE OUT.png] [--no-wrecks] [--no-air-wrecks] [--backwards-bail] [--props-put-back] [--atv NAME] [--no-vibration] [--overlay hud|none] [--speedometer digital|analog] [--tricks original|mxvatv|ID,ID…] [--handling original|mxvatv|untamed] [--handling-pack ID] [--fliers original|mxvatv] [--flier-skin N] [--brake-gyro on|off] [--gas-gyro on|off] [--markers on|off] [--camera NAME]\n\
                            [--minimap on|off] [--show-fps on|off] [--colour16 on|off] [--auto-photos wrecks,tricks,results|off] [--hud-scale 50..150] [--world-sky global|per-map]\n\
                            [--camera-view original|default|FOV,DIST,HEIGHT,PDIST,PHEIGHT] [--fp-adjust BOB,UP,FORWARD,FOV]\n\
                            [--modifiers 'gravity=50 bike_speed.2=200']\n\
                            [--shot-frame N] [--shot-pose x,y,z,yaw,pitch,fov]... [--photo-at N] [--overview] [--vehicle bike|biplane]\n\
                            [--players 1..8] [--split h|v] [--headless] [--frames N] [--timings]\n\
                            [--world-ground all|near] [--world-reach LOAD,DROP] [--world-fine LOAD,DROP|off] [--world-lean] [--world-chunks N]\n\
                            [--world-sweep X0,Z0,X1,Z1] [--world-stand-in on|off] [--warm on|off]\n\
                            [--draw-fps N] [--steady-clock] [--sim-thread auto|on|off] [--run-ahead on|off] [--vsync on|off] [--fps-limit off|N|refresh]\n\
                            [--record TAPE] [--play TAPE|RECORDING.p2m2 [--phase second]]\n\
                            [--throttle cross|r2] [--pad-pressure ds2@8|AXIS:CONTROL,...]\n\
                            [--pads k,0,1,-] [--controls new|original|new,original,...]\n\
                            [--biplane-controls new|screen|original|new,original,...]\n\
                            [--preset 0..3|0,2,...]\n\
                            [--bindings FILE] [--renderer gpu|software] [--graphics original|x2|x3|far|x6|farther|x12|x16|full] [--fps]\n\
                            [--render-scale auto|0.5..1]\n\
                            [--video-preset high|medium|low|deck|phone] [--shadows off|on|all]\n\
                            [--shadow-quality original|low|high] [--detail full|reduced]\n\
                            [--no-sound] [--mods DIR|off] [--mod-store URL]\n\
                     \n\
                     Opens the front end, or with --track (or --ride, --play, --record, --trace...)\n\
                     rides the freeride area from the disc named in kit.toml straight away.\n\
                     The front end keeps settings.txt and controls.txt beside the disc.\n\
                     R2 throttle, L2 brake, each on its trigger's travel, Select changes camera;\n\
                     Cross and Square are kept free. --controls original (or the front end's\n\
                     Controls screen, per seat) rides the original's instead: Cross throttle,\n\
                     Square brake, R2 front brake, L2 clutch, L1 changes camera. Either way the\n\
                     left stick steers\n\
                     and leans, the d-pad preloads, the right stick turns the camera (L3 held\n\
                     zooms), R3 puts it back, the gas and the brake held together under 5 ft/s\n\
                     back the bike up, Start freezes, Escape quits. --camera starts on a camera preset by its\n\
                     name in the track's cpresets.ini (\"Race Cam 1\" unless asked).\n\
                     --camera-view frames every player's cameras (the Camera page's, P82):\n\
                     original is the disc's numbers exactly; five numbers are degrees added to\n\
                     the field of view and the bike's and the biplane's distance and height in\n\
                     percent of the original's. Unset, the settings' or the shipped default.\n\
                     A trick is a gesture: hold Circle, Triangle and/or R1 and push the d-pad.\n\
                     L1 and R1 together put the bike back (the original's own chord).\n\
                     The biplane's stick is the plane's own: down pulls the nose toward its\n\
                     belly and left rolls it left, at every bank and upside down too.\n\
                     --biplane-controls original (or the Controls screen) flies the original's,\n\
                     whose stick stops pitching the plane on its side; --biplane-controls screen\n\
                     swaps the stick's up and down, Up and Down, and L1 and R1 upside down, so\n\
                     they move the plane the same way on the screen.\n\
                     --preset 1..3 (or the Controls screen, under Original) rides the original\n\
                     layout on one of the original's other controller presets; 0 is the shipped one.\n\
                     On the keyboard, under the new layout: W gas, S brake, A/D steer (J/L too),\n\
                     I/K lean, Shift or Q clutch (L1), F G E the three tricks (Circle, Triangle,\n\
                     R1), Space and V Cross and Square (MX vs. ATV's tricks 4 and 5), R reset,\n\
                     C or Tab the camera, B and Z R3 and L3, 7890 the right stick, arrows the\n\
                     d-pad, Enter Start, Escape the pause; keys = home-row in controls.txt (or\n\
                     the Controls screen) brings back the home row's J gas, K brake, WASD and\n\
                     YUIO the sticks, H Square, L Circle, G Cross, ; Triangle. Under the original's (--controls original): X throttle, Z brake,\n\
                     arrows steer, IJKL the right stick, C/V/D trick, A+D reset.\n\
                     The throttle is a pressure and not a switch (the game reads Cross from its\n\
                     pressure byte): a key ramps it, --throttle r2 rides it on a trigger instead,\n\
                     giving up that trigger's own control, and --pad-pressure says which joystick\n\
                     axes a pad reports its buttons' own pressures on.\n\
                     Up to eight seats: every pad plugged in takes the next one, the keyboard\n\
                     beside 1P's, or --pads says each seat's (k the keyboard, a number the pad\n\
                     in the order found, - nobody). A pad pulled out pauses its player until it\n\
                     is plugged back in; Start on the keyboard rides on without it. The buttons\n\
                     are rebindable in --bindings (context/controls.txt, written on first run).\n\
                     --vehicle biplane starts in the biplane, on any map: in the track's parked\n\
                     one where its machine.txt parks one, by the start line otherwise; M switches between the bike and the plane, spawning the\n\
                     one taken where you are and putting the other away. The plane flies over the terrain\n\
                     alone: Cross opens the throttle and Square closes it.\n\
                     --players N splits the screen between N local players (up to 8), each on\n\
                     a pad of their own with a camera and an overlay of their own: two one above\n\
                     the other (--split h) or side by side (--split v, the default), the\n\
                     original's two layouts, and three to eight in quarters or eighths. The first\n\
                     player has the keyboard, the plane and the tape. --headless draws with no\n\
                     window and no pad, and --frames N quits after N frames. --timings prints\n\
                     what each stage of a frame cost, a line a second, and --trace-picture\n\
                     where each drawn frame put the first player's bike, rider and camera.\n\
                     --trace-hash prints every seat's state hash after each tick.\n\
                     The ride runs 30 ticks a second, as the original does, however fast it is\n\
                     drawn: a window draws as fast as its display takes pictures, a headless\n\
                     ride 60 a second, and --draw-fps N at most N. --steady-clock times the ride\n\
                     by its pictures alone, each one exactly its floor, so a busy machine rides\n\
                     the same ride as an idle one (offline; for the tests). --sim-thread on\n\
                     runs each tick on a thread of its own while the picture before it is drawn\n\
                     (offline), the same ride; auto does when a window's\n\
                     split screen cannot fit a tick and a picture in a picture's time.\n\
                     --run-ahead off draws the last tick held while the next runs there, and\n\
                     not the two before it blended, a tick sooner but at half the motion's rate.\n\
                     The window opens at the screen's size and the frame fills it, re-made when\n\
                     the window is resized, wider or taller as the original's own 16:9 mode\n\
                     would draw it; --aspect 4:3, 16:9, 16:10 or 21:9 draws the largest frame of\n\
                     that shape inside it instead, with bars, the HUD, menus and split screens\n\
                     too (auto and stretch fill the window). --size draws a fixed frame (640x448 is the PS2's), and --scale\n\
                     draws each frame pixel N times across and down. --render-scale draws the\n\
                     3D at a fraction of the frame and stretches it over, the HUD and menus\n\
                     still sharp; auto, the default, lowers it while the GPU misses the\n\
                     display's refresh and raises it again when there is room. Without it,\n\
                     the front end's Settings row (Auto, 100%, 75%, 50%) says.\n\
                     --video-preset sets every graphics row as the Graphics tab's Preset row\n\
                     does; --shadows on casts the movers' shadows alone, all the props' and\n\
                     trees' too (baked once), and --shadow-quality original draws the game's\n\
                     patch under each rider, low and high our maps; --detail reduced swaps\n\
                     models to their coarser levels nearer.\n\
                     Any graphics flag keeps the Auto preset from stepping the rows down.\n\
                     --vsync off draws without waiting for the display (it may tear), and\n\
                     --fps-limit draws at most N pictures a second, or the display's refresh;\n\
                     a limit under the refresh holds with VSync on too. Without them the\n\
                     Settings rows say (VSync On, Frame limit Off). The ride's 30 Hz ticks are\n\
                     the same at any of them; --draw-fps, a test's fixed rate, wins over both.\n\
                     --no-wrecks turns the session's wrecks off (a wreck otherwise throws the\n\
                     rider, tumbles the bike and puts you back on it); --no-air-wrecks keeps\n\
                     the rider on whatever the bike's attitude in the air (a landing is still\n\
                     judged); --backwards-bail throws the rider off a landing\n\
                     with the bike facing back against its way, which the original rides\n\
                     out (off by default); --props-put-back puts every knocked prop\n\
                     back on its spot when you poof or go through the lap line, which\n\
                     the original does not (off by default, offline only); --atv atv_Race250P offers MX vs. ATV's\n\
                     quad on that handling file in the pause's switch row, off its\n\
                     installed machine pack (offline only; none by default);\n\
                     --mxvatv-car buggy (or monstertruck, baja, golfcart, sandrail) offers\n\
                     that MX vs. ATV car, on its own .phy and MX vs. ATV's step, in the\n\
                     pause's switch row, off its installed machine pack (offline only;\n\
                     none by default);\n\
                     --no-vibration keeps the pad still\n\
                     when its rider wrecks; --modifiers sets the\n\
                     game modifiers, percentages of what the ride loads (a tape keeps its own);\n\
                     --moment draws one frame posed\n\
                     from a moment of the original and quits; --trace N rides N frames with\n\
                     nobody on the pad and prints the solver's own numbers, and --trace-brake\n\
                     or --trace-gas hold the brakes or the throttle while it does, --trace-stick X\n\
                     holds the stick over and --trace-feel prints a short line a frame instead;\n\
                     --trace-air prints the chassis' attitude and its rates instead;\n\
                     --trace-switch N rides the throttle alone for N frames first;\n\
                     --online-script F:WORD,... online, picks a machine (bike, biplane, buggy,\n\
                     monster, baja, or biplane@pack/skin) at session tick F, or holds Cross\n\
                     (gas) or lets it go (lift), or dresses this machine's seat again as a\n\
                     peer's (dress), or sits a second local player in a lobby's ride (sit);\n\
                     pN=WORD picks or holds for this machine's Nth player (p2=monster);\n\
                     --trace-stick-y F:Y,... sets the stick's y from frame F on, each until\n\
                     the next, and adds the backflip's columns to --trace-feel's line;\n\
                     --trace-camera prints each view's camera a frame (preset, distance, pitch,\n\
                     field of view, eye and look-at) beside a ride;\n\
                     --fly-at X,Z,DEG,FT starts the plane flying FT feet over the ground there;\n\
                     --trace-at X,Z,DEG starts the bike there instead of the start line, and\n\
                     --phy NAME rides the bike archive's NAME (pro125a.phy) instead of Race125P.phy,\n\
                     --set WORD the bike's own file of that set (race250p, pro500p) on its class,\n\
                     and --garage rides every seat on what the front end's garage picked for it.\n\
                     --record writes every simulated frame's pad to a tape (under context/,\n\
                     it is game data); --play rides one instead of the pad, at the tape's own\n\
                     frame lengths, and quits when it runs out. A human's PCSX2 recording\n\
                     of the original (.p2m2) is a tape too and rides the same; --phase says\n\
                     which of a tick's two video fields that recording's game read.\n\
                     \n\
                     Sound plays through pw-cat, pacat or aplay, whichever is found: every\n\
                     rider's engine, wrecks and landings, the track's own sounds, and music —\n\
                     the disc's songs, then any .wav in the music folder beside the settings,\n\
                     then the music packs in mods/music/<id>/ (Settings, Audio: Songs From),\n\
                     picked in Settings. --no-sound turns it off; a headless ride has none.\n\
                     \n\
                     Track mods: a --track not on the disc is looked for in mods/tracks/<id>/\n\
                     beside the settings (openmx-mods' standard), or in --mods DIR; --mods off,\n\
                     or Settings' Mods Off, reads nothing there. A mod rides as a freeride.\n\
                     Mods' Browse the Store installs from the openmx-mods store on Hugging\n\
                     Face (P198), or from --mod-store URL's.\n\
                     \n\
                     Textures (V84): --dump-textures [OUT] [--from DIR] writes every disc\n\
                     texture (or a mod folder's) as <name>-<key>.png to mods/textures-src/;\n\
                     key-named PNGs in mods/texture-replacements/, texture packs and mods'\n\
                     textures/upscaled/ are drawn in their place. --textures original draws\n\
                     the disc's alone (Settings' Upscaled Textures).\n\
                     \n\
                     Online: --online NAME@HOST:PORT --peer NAME@HOST:PORT ... --seats NAME,NAME,-\n\
                     rides with the other machines over UDP, one bike a seat (up to eight; the\n\
                     first named is the host). This machine's pad rides its first seat, and its\n\
                     other seats stand idle until there are more local pads. Online there is no\n\
                     freeze, no swap and no tape; a desync is written under context/net.\n\
                     --lobby host[:SEATS] hosts a LAN lobby room on --track and starts its ride\n\
                     once every seat is taken and ready (it says `lobby: code CODE`); --lobby\n\
                     join:CODE joins that room: the lobby's ride with no front end."
                );
                return Ok(None);
            }
            other => return Err(format!("unknown argument {other}")),
        }
    }
    args.video_asked = args.video_flags();
    if args.world_sweep.is_some() && args.frames.is_none() {
        return Err("--world-sweep goes over the ride's --frames: give --frames too".into());
    }
    Ok(Some(args))
}

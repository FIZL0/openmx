fn terrain_bytes(res: &Res, named: &str) -> Result<Vec<u8>, String> {
    if let Ok(bytes) = res.read_suffix(named) {
        return Ok(bytes);
    }
    let tagged = match named.rsplit_once('.') {
        Some((stem, ext)) => format!("{stem}.ps2.{ext}"),
        None => return Err(format!("the archive has no member ending in {named}")),
    };
    res.read_suffix(&tagged)
        .map_err(|_| format!("the archive has no member ending in {named} or {tagged}"))
}

/// The `mods/` folder a ride may look for a track in (MD2): `--mods`' or the front end's, else beside
/// `settings.txt` when its Mods row is on. `None` reads nothing.
/// Where MX Unleashed's worlds keep their built joins (P232): under `--mods DIR`, else the mods folder
/// beside the settings — with mods off too, as the joins are the disc's, not a mod.
fn disc_worlds_cache(args: &Args) -> std::path::PathBuf {
    match (&args.mods, args.mods_asked) {
        (Some(dir), true) => dir.clone(),
        _ => menu::store_dir(Disc::configured_path().ok().as_deref()).join(track_mods::MODS_DIR),
    }
}

fn mods_dir(args: &Args) -> Option<std::path::PathBuf> {
    if args.mods_asked {
        return args.mods.clone();
    }
    let dir = menu::store_dir(Disc::configured_path().ok().as_deref());
    menu::load(&dir).0.mods.then(|| dir.join(track_mods::MODS_DIR))
}

/// The world's replaced textures for the next ride (V84, `textures.rs`): `--textures`, else the
/// front end's or settings.txt's Upscaled Textures; over the mods folder beside the settings, or
/// `--mods DIR` (`--mods off` reads none), in settings.txt's texture pack order. The line says what
/// was found. With `OPENMX_TEXTURE_RELOAD=1` (V86) the folders are kept watched while the ride runs.
fn install_textures(args: &Args) -> Option<textures::Reload> {
    let dir = menu::store_dir(Disc::configured_path().ok().as_deref());
    let settings = menu::load(&dir).0;
    let on = args.textures.unwrap_or(settings.textures);
    let mods = if args.mods_asked { args.mods.clone() } else { Some(dir.join(track_mods::MODS_DIR)) };
    let (line, reload) = textures::install_live(mods.as_deref(), on, &settings.texture_packs, &settings.texture_packs_off, textures::reload_asked());
    println!("{line}");
    if reload.is_some() {
        println!("textures: OPENMX_TEXTURE_RELOAD: changed files are drawn while riding");
    }
    reload
}

/// `openmx --machine-packs [MODS]` (MD37c): every machine pack in `MODS/machines/` (the mods folder
/// beside the settings by default) read through openmx's readers, a report each. Loading one is all
/// it does; nothing rides a machine pack yet.
fn machine_packs_report(rest: &[String]) -> Result<(), String> {
    let mods = match rest {
        [] => menu::store_dir(Disc::configured_path().ok().as_deref()).join(track_mods::MODS_DIR),
        [dir] => std::path::PathBuf::from(dir),
        _ => return Err("--machine-packs wants at most a mods folder".into()),
    };
    let (packs, why) = machine_packs::find(&mods);
    for pack in &packs {
        for line in pack.report() {
            println!("{line}");
        }
    }
    for w in &why {
        println!("machine packs: {w}");
    }
    if packs.is_empty() {
        println!("machine packs: none in {} (openmx-mods' tools/import-atv makes one)", mods.join(machine_packs::MACHINES_DIR).display());
    }
    Ok(())
}

/// `openmx --dump-textures [OUT] [--from DIR]` (V84): every disc texture, or with `--from` every one a
/// mod's folder carries, written at its native size as `<path>-<key>.png` under OUT
/// (`mods/textures-src/` beside the settings by default): the sources to edit or upscale into
/// `mods/texture-replacements/`, a texture pack, or a mod's `textures/upscaled/`.
fn dump_textures(rest: &[String]) -> Result<(), String> {
    let (mut out, mut from) = (None, None);
    let mut it = rest.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--from" => from = Some(std::path::PathBuf::from(it.next().ok_or("--from wants a mod's folder")?)),
            a if !a.starts_with("--") && out.is_none() => out = Some(std::path::PathBuf::from(a)),
            other => return Err(format!("--dump-textures: unknown argument {other}")),
        }
    }
    let out = match out {
        Some(o) => o,
        None => menu::store_dir(Disc::configured_path().ok().as_deref()).join(track_mods::MODS_DIR).join(textures::SOURCES),
    };
    let n = match &from {
        Some(dir) => textures::dump_folder(dir, &out)?,
        None => textures::dump_disc(&mut Disc::open_configured()?, &out)?,
    };
    println!("textures: {n} written to {}", out.display());
    Ok(())
}

/// The trick packs a ride stacks over the original's tricks (MD16, MD77): only with `--tricks` or
/// the Tricks row's Trick Packs, never on `--online`, and only those of [`Args::trick_packs`] the
/// mods folder has (none named: its first), in the folder's order; the line says which, or why
/// none. A lobby's ride rides its room's list (MD19) or none at all: without it this machine would
/// ride other tricks than every other seat, which the handshake should have refused.
fn ride_trick_packs(args: &Args) -> Result<Vec<trick_packs::Pack>, String> {
    if let Some((dir, word)) = &args.room_tricks {
        let packs = trick_packs::on(dir, &trick_packs::ids_of_room(word)).map_err(|e| format!("the room's tricks: {e}"))?;
        println!("tricks: MX vs. ATV's, from the room's {word}");
        return Ok(packs);
    }
    if args.tricks != Some(menu::Tricks::MxVsAtv) {
        return Ok(Vec::new());
    }
    if args.online.is_some() {
        println!("tricks: the original's on --online, which has no handshake to check every seat's pack");
        return Ok(Vec::new());
    }
    let Some(dir) = mods_dir(args) else {
        println!("tricks: the mods folder is off, so the original's");
        return Ok(Vec::new());
    };
    let (installed, why) = trick_packs::listed(&dir);
    for line in why {
        println!("tricks: {line}");
    }
    let named = args.trick_packs.clone().unwrap_or_default();
    let packs: Vec<trick_packs::Pack> = match named.is_empty() {
        true => installed.into_iter().take(1).collect(),
        false => installed.into_iter().filter(|p| named.contains(&p.id)).collect(),
    };
    if let Some(id) = named.iter().find(|id| !packs.iter().any(|p| p.id == **id)) {
        println!("tricks: no trick pack {id} in {}", dir.join(trick_packs::TRICKS_DIR).display());
    }
    match packs.is_empty() {
        true => println!("tricks: no trick pack on in {}; the original's", dir.join(trick_packs::TRICKS_DIR).display()),
        false => println!("tricks: MX vs. ATV's, from {}", packs.iter().map(|p| p.id.as_str()).collect::<Vec<_>>().join(" then ")),
    }
    Ok(packs)
}

/// The trick pack whose `mx_*.phy` the bikes ride on MX vs. ATV's handling (MD40): only with
/// `--handling mxvatv` or the Handling row's MX vs. ATV, never on `--online`, and only when the mods
/// folder has one; the line says why not. [`Args::handling_pack`] when the folder has it (MD77),
/// else the first of the ride's trick packs, else the folder's first. A lobby's ride rides its
/// room's pack (N21) or the original's handling.
///
/// P315d: seat `seat`'s handling is its own Garage pick ([`seat_handling`]), `--handling` over every
/// seat's.
fn ride_handling_pack(args: &Args, tricks: &[trick_packs::Pack], seat: usize) -> Result<Option<trick_packs::Pack>, String> {
    if let Some((dir, id)) = &args.room_handling {
        let pack = trick_packs::by_id(dir, id).map_err(|e| format!("the room's handling: {e}"))?;
        println!("handling: MX vs. ATV's, from the room's {}", pack.id);
        return Ok(Some(pack));
    }
    let (handling, named) = seat_handling(args, seat);
    if handling == game_sim::handling::Handling::Original {
        return Ok(None);
    }
    if args.online.is_some() {
        println!("handling: the original's on --online, which has no handshake to hold every seat to it");
        return Ok(None);
    }
    let Some(dir) = mods_dir(args) else {
        println!("handling: the mods folder is off, so the original's");
        return Ok(None);
    };
    let found = match (named.is_empty(), tricks.first()) {
        (false, _) => trick_packs::by_id(&dir, &named).or_else(|e| {
            println!("handling: {e}");
            match tricks.first() {
                Some(pack) => trick_packs::by_id(&dir, &pack.id),
                None => trick_packs::find(&dir),
            }
        }),
        (true, Some(pack)) => trick_packs::by_id(&dir, &pack.id),
        (true, None) => trick_packs::find(&dir),
    };
    match found {
        Ok(pack) => Ok(Some(pack)),
        Err(e) => {
            println!("handling: {e}; the original's");
            Ok(None)
        }
    }
}

/// The fliers on offer (P315): MX Unleashed's own, then every installed machine pack's skins, each
/// as its `mod.json` lists it — its game, kind, model and the name and words it gives — and greyed
/// with why where openmx cannot fly the kind or the pack lacks its files. Nothing here names a pack.
fn flier_offers(packs: &[machine_packs::Pack]) -> Vec<roster::Flier> {
    let mut out = roster::original_fliers();
    for pack in packs {
        let mut place: Vec<(String, usize)> = Vec::new();
        // A bike pack's skins are the Bike rows' (P315c, [`machine_offers`]).
        for k in pack.skins.iter().filter(|k| k.machine != roster::BIKE_KIND) {
            let n = match place.iter_mut().find(|(m, _)| *m == k.machine) {
                Some((_, n)) => {
                    *n += 1;
                    *n
                }
                None => {
                    place.push((k.machine.clone(), 1));
                    1
                }
            };
            let flown = roster::FLIER_KINDS.iter().any(|(m, _)| *m == k.machine);
            let phy = pack.fliers.iter().any(|f| f.machine == k.machine && !f.phy.is_empty());
            let why = match (flown, phy) {
                (false, _) => Some(format!("openmx cannot fly a {} yet", k.machine)),
                (true, false) => Some(format!("The pack has no {} .phy", k.machine)),
                (true, true) => None,
            };
            out.push(roster::Flier {
                pack: pack.id.clone(),
                game: pack.game.clone(),
                machine: k.machine.clone(),
                skin: k.skin.clone(),
                name: if k.name.is_empty() { format!("{} {n}", roster::flier_label(&k.machine)) } else { k.name.clone() },
                model: k.model,
                about: if k.about.is_empty() { roster::model_about(k.model).to_string() } else { k.about.clone() },
                why,
                // The garage's own `_ui` model where the pack has it (P315a), else the ride's.
                preview: [&k.ui, &k.psg].into_iter().find(|f| !f.is_empty() && files::is_file(pack.folder.join(f))).map(|f| (pack.folder.clone(), f.clone())),
            });
        }
    }
    out
}

/// This machine's packs and the plane skins of its flier packs for an online ride (P318): every
/// installed pack as the handshake says it ([`lobby::installed_packs`]), and each flyable plane skin
/// of a machine pack, in [`flier_offers`]' order, read as the offline ride reads a pick's
/// ([`flier_refit::PlaneFiles`]) off the disc's machines' archive `res` — preloaded, so a switch to
/// one mid-ride reads nothing. `like` is a plane of this ride's, whose area each takes. Each with
/// its pack's files, which its model is drawn off. None with the mods folder off.
fn online_local_fliers(args: &Args, res: Option<&Res>, like: Option<&Flight>) -> (Vec<openmx_net::Pack>, Vec<(online::LocalFlier, vehicle::PackFlier)>) {
    let (Some(dir), Some(like)) = (args.room_machines.clone().or_else(|| mods_dir(args)), like) else { return (Vec::new(), Vec::new()) };
    let packs = lobby::installed_packs(&dir, &mut Default::default());
    let (machine, why) = machine_packs::find(&dir);
    for w in why {
        println!("fliers: {w}");
    }
    let word = Machine::Biplane.pack_word().unwrap_or_default();
    let mut local = Vec::new();
    for o in flier_offers(&machine).iter().filter(|o| o.pack != roster::ORIGINAL_PACK && o.machine == word && o.why.is_none()) {
        let Some(pack) = machine.iter().find(|p| p.id == o.pack) else { continue };
        let (Some(skin), Some(flier)) = (pack.skins.iter().find(|k| k.machine == word && k.skin == o.skin), pack.fliers.iter().find(|k| k.machine == word)) else { continue };
        let Ok(files) = files::folder(&pack.folder) else { continue };
        let pf = vehicle::PackFlier {
            id: pack.id.clone(),
            files,
            phy: flier.phy.clone(),
            skin: skin.skin.clone(),
            second: skin.skin.clone(),
            model_number: skin.model,
            psg: skin.psg.clone(),
            hull: skin.hull.clone(),
            rays: skin.rays.clone(),
            cameras: flier.cameras.clone(),
            particles: flier.particles.clone(),
            folder: pack.folder.clone(),
        };
        let read = flier_refit::PlaneFiles::read(res, Some(&pf));
        let Some(stock) = read.stock() else { continue };
        let mut plane = Flight { mxvatv: read.mxvatv.is_some(), ..Flight::new(&stock) };
        if let Some(rays) = read.rays {
            plane = plane.with_rays(rays);
        }
        plane.area = like.area;
        let skin = online_fliers::Skin { pack: o.pack.clone(), skin: o.skin.clone(), name: o.name.clone() };
        local.push((online::LocalFlier { skin, stock, like: plane }, pf));
    }
    (packs, local)
}

/// The pause's flier rows in an online ride (P318): this machine's (`local`, [`flier_offers`]'),
/// each pack's plane greyed with the ride's why where `offer` greys it or has it not; the
/// helicopters greyed, since online flies none (P216); and a row for each pack of the ride's that
/// this machine lacks, greyed with who lacks it. MX Unleashed's stay as they are: the ride's own.
fn online_flier_rows(local: &[roster::Flier], offer: &[online_fliers::Offered]) -> Vec<roster::Flier> {
    let word = Machine::Biplane.pack_word().unwrap_or_default();
    let mut out: Vec<roster::Flier> = local
        .iter()
        .map(|f| {
            let why = match (f.pack == roster::ORIGINAL_PACK, f.machine == word) {
                (true, true) => f.why.clone(),
                (_, false) => Some("Online flies no helicopter".to_string()),
                (false, true) => match offer.iter().find(|o| o.pack == f.pack && o.skin == f.skin) {
                    Some(o) if o.open() => f.why.clone(),
                    Some(o) => Some(o.why.clone()),
                    None => Some("Not every machine in the ride holds this pack".to_string()),
                },
            };
            roster::Flier { why, ..f.clone() }
        })
        .collect();
    for o in offer.iter().filter(|o| o.skin.is_empty()) {
        out.push(roster::Flier {
            pack: o.pack.clone(),
            game: o.name.clone(),
            machine: word.to_string(),
            skin: String::new(),
            name: o.name.clone(),
            model: 1,
            about: String::new(),
            why: Some(o.why.clone()),
            preview: None,
        });
    }
    out
}

/// Why the online ride's offer has not `pick` open (P318): who lacks its pack, or that no seat holds it.
fn online_flier_why(offer: &[online_fliers::Offered], pick: &roster::FlierPick) -> String {
    match offer.iter().find(|o| o.pack == pick.pack && (o.skin == pick.skin || o.skin.is_empty())) {
        Some(o) if !o.open() => o.why.clone(),
        Some(_) => format!("{} has no skin {}", pick.pack, pick.skin),
        None => format!("{} is not one of the ride's flier packs", pick.pack),
    }
}

/// The machines besides the fliers the Garage's machine picker offers (P315c), off the installed
/// machine packs' manifests as the fliers are: every bike skin, by its `class`, listed beside the
/// disc's bikes and greyed, since openmx rides only the disc's bikes; each handling file a quad pack
/// lists (MD37d), ridden; and once, by its name, each other pack of skin-less builds of a kind
/// openmx cannot ride, greyed with why.
fn machine_offers(packs: &[machine_packs::Pack]) -> Vec<roster::PackMachine> {
    let mut out = Vec::new();
    for pack in packs {
        for k in pack.skins.iter().filter(|k| k.machine == roster::BIKE_KIND) {
            out.push(roster::PackMachine {
                pack: pack.id.clone(),
                game: pack.game.clone(),
                machine: k.machine.clone(),
                class: k.class.clone(),
                skin: k.skin.clone(),
                name: if k.name.is_empty() { k.skin.clone() } else { k.name.clone() },
                why: Some("openmx rides only MX Unleashed's own bikes yet".into()),
            });
        }
        // The quads (MD37d): one a handling file, ridden. An Untamed pack's (MD144) is offered by its
        // `STEM@PACK` pick, as `--atv` takes it, so the Quad row tells it from Unleashed's of that name.
        if pack.machine == roster::ATV_KIND && !pack.phy.is_empty() {
            for phy in &pack.phy {
                let (skin, name) = match pack.untamed() {
                    true => (format!("{}@{}", vehicle::atv_stem(phy), pack.id), format!("{} (Untamed)", vehicle::atv_label(phy))),
                    false => (vehicle::atv_stem(phy).to_string(), vehicle::atv_label(phy)),
                };
                out.push(roster::PackMachine {
                    pack: pack.id.clone(),
                    game: pack.game.clone(),
                    machine: pack.machine.clone(),
                    class: String::new(),
                    skin,
                    name,
                    why: None,
                });
            }
            continue;
        }
        // The cars (MD39c): each of MX vs. ATV Unleashed's five, the Garage's Car tile's (MD158), as
        // a bare `mxvatv_car` word rides it, off the first pack listing it on Unleashed's step. An
        // Untamed car (MD161) is picked by `CAR@PACK` alone, so not here.
        if !pack.cars.is_empty() {
            for c in pack.cars.iter().filter(|c| !c.untamed()) {
                let Some(m) = vehicle::mxvatv_machine(&c.car) else { continue };
                if out.iter().any(|o: &roster::PackMachine| o.machine == roster::MXVATV_CAR_KIND && o.skin.eq_ignore_ascii_case(&c.car)) {
                    continue;
                }
                out.push(roster::PackMachine {
                    pack: pack.id.clone(),
                    game: pack.game.clone(),
                    machine: roster::MXVATV_CAR_KIND.into(),
                    class: String::new(),
                    skin: c.car.clone(),
                    name: vehicle::mxvatv_car_label(m).into(),
                    why: None,
                });
            }
            continue;
        }
        if pack.skins.is_empty() && pack.machine != "fliers" {
            out.push(roster::PackMachine {
                pack: pack.id.clone(),
                game: pack.game.clone(),
                machine: pack.machine.clone(),
                class: String::new(),
                skin: String::new(),
                name: pack.name.clone(),
                why: Some(format!("openmx cannot ride a {} yet", roster::machine_label(&pack.machine).to_lowercase())),
            });
        }
    }
    out
}

/// The quad the ride offers (MD37d): `--atv`'s handling file (the Garage's Quad row's under the front
/// end) off the installed quad pack. None with none picked, online, or with no pack or file to read,
/// a line saying why.
fn ride_atv(args: &Args) -> Option<vehicle::AtvRide> {
    if args.atv.is_empty() {
        return None;
    }
    let Some(dir) = args.room_machines.clone().or_else(|| mods_dir(args)) else {
        println!("atv: {} picked, but the mods folder is off", args.atv);
        return None;
    };
    let packs = machine_packs::find(&dir).0;
    // `STEM@PACK` (MD144) picks the pack too, as an Untamed quad pack's; a bare stem is off the first
    // quad pack on MX vs. ATV Unleashed's step, else the first quad pack.
    let (want, from) = args.atv.split_once('@').map_or((args.atv.as_str(), None), |(q, p)| (q, Some(p)));
    let quads = |p: &&machine_packs::Pack| p.machine == roster::ATV_KIND && !p.phy.is_empty();
    let pack = match from {
        Some(id) => packs.iter().filter(quads).find(|p| p.id == id),
        None => packs.iter().filter(quads).find(|p| !p.untamed()).or_else(|| packs.iter().find(quads)),
    };
    let Some(pack) = pack else {
        println!("atv: {} picked, but {} has no quad pack{}", args.atv, dir.join(machine_packs::MACHINES_DIR).display(), from.map_or(String::new(), |id| format!(" {id}")));
        return None;
    };
    let Some(phy) = pack.phy.iter().find(|p| vehicle::atv_stem(p).eq_ignore_ascii_case(want)) else {
        println!("atv: {} lists no {want}.phy", pack.id);
        return None;
    };
    match vehicle::AtvRide::read(&pack.id, phy, &mut |n| pack.files.read(&n.replace('/', "\\")).ok()) {
        Ok(atv) => {
            let atv = if pack.untamed() { atv.on_untamed_step() } else { atv };
            let step = if atv.untamed { ", on MX vs. ATV Untamed's step" } else { "" };
            println!("atv: {} ({}) off {}{step} (switch from the pause)", vehicle::atv_label(phy), vehicle::atv_stem(phy), pack.id);
            Some(atv)
        }
        Err(e) => {
            println!("atv: {e}");
            None
        }
    }
}

/// MD152: a quad's online pick, `pack/stem`, as the lobby's [`openmx_net::Pick::quad`] says it.
fn quad_key(atv: &vehicle::AtvRide) -> String {
    format!("{}/{}", atv.pack, vehicle::atv_stem(&atv.phy))
}

/// MD174: this machine's quad card, its pick (`atv`'s [`quad_key`], empty for none) and every quad
/// pack in its mods folder with its files' hash, as the lobby hashes a pack: what a `--peer` sends,
/// so every machine refuses a pick some machine lacks the files of.
fn quad_card(args: &Args, atv: Option<&vehicle::AtvRide>) -> online_quads::Card {
    let dir = args.room_machines.clone().or_else(|| mods_dir(args));
    let packs = dir.map(|d| machine_packs::find(&d).0).unwrap_or_default();
    let held = packs
        .iter()
        .filter(|p| p.machine == roster::ATV_KIND)
        .filter_map(|p| match lobby::folder_hash(&p.folder) {
            Ok(h) => Some((p.id.clone(), h)),
            Err(e) => {
                println!("online: quad pack {} does not hash: {e}", p.id);
                None
            }
        })
        .collect();
    online_quads::Card { pick: atv.map_or(String::new(), quad_key), held }
}

/// MD152: what reads a seat's quad pick (`pack/stem`) off its pack in this machine's mods folder,
/// as [`ride_atv`] reads this machine's own.
fn quad_reader(args: &Args) -> Box<dyn FnMut(&str) -> Result<vehicle::AtvRide, String>> {
    let dir = args.room_machines.clone().or_else(|| mods_dir(args));
    let mut packs: Option<Vec<machine_packs::Pack>> = None;
    Box::new(move |key: &str| {
        let (id, stem) = key.rsplit_once('/').ok_or_else(|| format!("{key} names no pack"))?;
        let dir = dir.as_ref().ok_or("the mods folder is off")?;
        let packs = packs.get_or_insert_with(|| machine_packs::find(dir).0);
        let pack = packs.iter().find(|p| p.id == id && p.machine == roster::ATV_KIND).ok_or_else(|| format!("no quad pack {id} here"))?;
        let phy = pack.phy.iter().find(|p| vehicle::atv_stem(p).eq_ignore_ascii_case(stem)).ok_or_else(|| format!("{id} lists no {stem}.phy"))?;
        let atv = vehicle::AtvRide::read(&pack.id, phy, &mut |n| pack.files.read(&n.replace('/', "\\")).ok())?;
        Ok(if pack.untamed() { atv.on_untamed_step() } else { atv })
    })
}

/// The quad's own camera, engine and particles (MD136), off the pack it rides off.
struct AtvOwn {
    pack: machine_packs::Pack,
    /// The camera file its follow camera reads ([`chase::atv_presets`]'s pick) and its name.
    camera: Option<(Vec<u8>, &'static str)>,
    /// The camera file's presets for MX vs. ATV Untamed's follow camera (MD251), where it is in
    /// Untamed's slow/fast layout; empty for SLUS-21104's.
    untamed: Vec<game_sim::camera::UntamedPreset>,
    /// Its `vehicle.aud`, where the pack reads any engine sounds.
    sounds: Option<Arc<audio::BikeSounds>>,
}

/// The quad's pack read again for its own files (MD136): its camera file, `Cam\FC_ATVDefault.pb`
/// (or `Cam\FC_ATV.ini` where that has none), and its engine's `.aud` through the bike's reader
/// ([`machine_packs::Pack::engine_sounds`]). Says what each read. `None`, a line saying why, where
/// the pack cannot be read again.
fn atv_own(args: &Args, atv: &vehicle::AtvRide) -> Option<AtvOwn> {
    let dir = mods_dir(args)?;
    let Some(pack) = machine_packs::find(&dir).0.into_iter().find(|p| p.id == atv.pack) else {
        println!("atv: {} is gone; the bike's camera, no engine and no particles", atv.pack);
        return None;
    };
    let file = |name: &str| pack.ini_bytes(name).ok();
    let (pb, ini) = (file(chase::mod_presets(chase::ModMachine::Atv)), file(chase::ATV_CAMERA_INI));
    // Untamed's slow/fast file is followed as SLUS-21701 follows the quad (MD251).
    let untamed = chase::untamed_presets(pb.as_deref());
    let (presets, from) = match untamed.is_empty() {
        true => chase::atv_presets(pb.as_deref(), ini.as_deref(), game_sim::camera::Aspect::Standard, game_sim::camera::Viewport::Full),
        false => (Vec::new(), chase::mod_presets(chase::ModMachine::Atv)),
    };
    let camera = match from {
        "" => {
            println!("atv: {} has no camera presets of its own; the bike's camera follows it", pack.id);
            None
        }
        f if f == chase::ATV_CAMERA_INI => ini.map(|b| (b, f)),
        f => pb.map(|b| (b, f)),
    };
    if !untamed.is_empty() {
        let names: Vec<&str> = untamed.iter().map(|p| p.name.as_str()).collect();
        println!("atv: {}'s camera, {} presets in {from}, MX vs. ATV Untamed's slow/fast follow camera: {}", pack.id, untamed.len(), names.join(", "));
    } else if camera.is_some() {
        let names: Vec<&str> = presets.iter().map(|p| p.name.as_str()).collect();
        println!("atv: {}'s camera, {} presets in {from}: {}", pack.id, presets.len(), names.join(", "));
    }
    let sounds = match pack.engine_sounds() {
        Ok((s, why)) => {
            for w in &why {
                println!("atv: {}'s engine: {w} not read", pack.id);
            }
            let n = [&s.idle, &s.low, &s.high, &s.power, &s.sputter, &s.decel, &s.clutch, &s.panic].iter().map(|l| l.sounds.len()).sum::<usize>();
            match n {
                0 => {
                    println!("atv: {} reads no engine sounds of its own; the bike's", pack.id);
                    None
                }
                _ => {
                    println!("atv: {}'s engine, {n} sounds in {}, {} wreck", pack.id, pack.engine_file(), s.wreck.list.sounds.len());
                    Some(Arc::new(s))
                }
            }
        }
        Err(e) => {
            println!("atv: {}'s engine: {e}; the bike's", pack.id);
            None
        }
    };
    Some(AtvOwn { pack, camera, untamed, sounds })
}

/// The quad's particles (MD136): its pack's list (`Part/atvparticles.dat`) and each `.emt` it names
/// out of the pack, on the track's particle sheet as the fliers' own lists ride it (MD108). The zone
/// table is the pack's (`Part/atvparticlezones.dat`), not the track's as the fliers keep: the disc's
/// names no descriptor, and the quad's list names `WaterRoost` and `Dust2`, which only its own turns
/// off off the water; the track's where the pack has none. Says what it runs and what it skips: the
/// tire tracks, which are not particles, and the entries on nodes neither the quad's chassis model
/// nor its build's part models have ([`atv_part_hang`], MD252).
fn load_atv_fx(archives: &[Res], track: &str, own: &AtvOwn, model: &game_sim::quad::Model, phy: &str) -> Result<(particles::PlaneFx, Vec<(String, AtvHang)>, game_render::pst::Texture), String> {
    let pack = &own.pack;
    let name = pack.particle_list();
    if name.is_empty() {
        return Err(format!("{} names no particle list", pack.id));
    }
    let list = pack.ini_bytes(name)?;
    let track_read = |n: &str| archives.iter().find_map(|a| a.read_suffix(&format!("\\{n}")).ok());
    let zones = Some(pack.particle_zones()).filter(|z| !z.is_empty()).and_then(|z| pack.ini_bytes(z).ok());
    println!("atv: particles: zones off {}", if zones.is_some() { pack.particle_zones() } else { particles::ZONES });
    let read = |n: &str| match n.eq_ignore_ascii_case(particles::ZONES) {
        true => zones.clone().or_else(|| track_read(n)),
        false => pack.ini_suffix(&format!("\\{n}")).ok().or_else(|| track_read(n)),
    };
    let sheet = read(&particles::sheet(track)).ok_or(format!("no {}", particles::sheet(track)))?;
    let texture = read(&particles::sheet_texture(track)).ok_or(format!("no {}", particles::sheet_texture(track)))?;
    let texture = game_render::pst::Texture::parse(&texture)?;
    let atlas = particles::Atlas::parse(&ini::text(&sheet), texture.width, texture.height);
    let fx = particles::PlaneFx::new(&biplane::emitters(&ini::text(&list)), atlas, read);
    let mut nodes: Vec<(String, AtvHang)> = Vec::new();
    for e in &fx.entries {
        let Some(node) = e.node.as_deref() else { continue };
        if nodes.iter().any(|(n, _)| n.eq_ignore_ascii_case(node)) {
            continue;
        }
        match model.nodes.iter().position(|n| n.name.eq_ignore_ascii_case(node)) {
            Some(i) => nodes.push((node.to_string(), AtvHang::Chassis(i))),
            None => match atv_part_hang(pack, phy, model, node) {
                Some((part, hang)) => {
                    println!("atv: particles: {} rides {node}, on the build's part {part}", e.name);
                    nodes.push((node.to_string(), hang));
                }
                None => println!("atv: particles: {} rides {node}, which neither the chassis model nor a part has", e.name),
            },
        }
    }
    let (laid, skipped): (Vec<_>, Vec<_>) = fx.skipped.iter().partition(|(_, why)| why.eq_ignore_ascii_case("TireTrack"));
    let names = |l: &[&(String, String)]| l.iter().map(|(n, w)| format!("{n} ({w})")).collect::<Vec<_>>().join(", ");
    println!("atv: particles: {} entries off {}'s {name}; {} tire tracks not laid; {} not run: {}", fx.entries.len(), pack.id, laid.len(), skipped.len(), names(&skipped));
    Ok((fx, nodes, texture))
}

/// Where one of the quad's emitters hangs: a node of its chassis model (by its place in it), or
/// (MD252) a node of one of its build's part models, the part hung on its placement node of the
/// chassis, or under the quad's scene node with the chassis for a placement the chassis lacks
/// (`bike`, every part's on the disc's quads), as the shell draws the parts.
#[derive(Clone)]
enum AtvHang {
    Chassis(usize),
    Part { at: Option<usize>, model: game_sim::quad::Model, node: usize },
}

/// MD252: the first of the build's parts (the one the quad of `phy` is drawn as, [`quad_draw::build`])
/// whose model has `node`, by the part's model name, and where the emitter on it hangs. Untamed's
/// KTM 250 hangs its exhaust smoke on `250_Exhaust_Particle01`, which only its exhaust part has.
fn atv_part_hang(pack: &machine_packs::Pack, phy: &str, chassis: &game_sim::quad::Model, node: &str) -> Option<(String, AtvHang)> {
    let build = quad_draw::build(pack, phy)?;
    pack.vehicle(build).ok()?.parts.into_iter().find_map(|part| {
        let bytes = pack.files.read_suffix(&format!("{}.psg", part.model)).ok()?;
        let model = game_sim::quad::Model::parse(&bytes).ok()?;
        let i = model.nodes.iter().position(|n| n.name.eq_ignore_ascii_case(node))?;
        let at = chassis.nodes.iter().position(|n| n.name.eq_ignore_ascii_case(&part.placement));
        Some((part.model, AtvHang::Part { at, model, node: i }))
    })
}

/// What the quad's particles read off it this frame (MD136): its emitters' nodes where its chassis
/// model (or a part model on it, MD252) hangs under its scene node, the throttle after its rate limit, its speed, the clutch lever,
/// its wreck, the body's velocity, and its four wheels (front left, front right, rear left, rear
/// right, as `AttachedToTire`'s 0 to 3 count them): ground and object contact, compression, the
/// surface record and the tire's spin and side force. Its collision object's contacts are not fed.
fn atv_fx_frame(atv: &vehicle::AtvRide, nodes: &[(String, AtvHang)]) -> particles::PlaneFrame {
    let Some(r) = atv.quad() else { return particles::PlaneFrame::default() };
    let root = game_sim::math::Mat4(r.bike.parts.scene.nodes[0].world);
    let worlds = atv.model.worlds(&root);
    let row = |r: Vf, w: f32| [r.x(), r.y(), r.z(), w];
    let placed = nodes
        .iter()
        .filter_map(|(name, hang)| {
            let m = match hang {
                AtvHang::Chassis(i) => *worlds.get(*i)?,
                AtvHang::Part { at, model, node } => *model.worlds(&at.and_then(|p| worlds.get(p).copied()).unwrap_or(root)).get(*node)?,
            }
            .0;
            Some((name.clone(), M4([row(m[0], 0.0), row(m[1], 0.0), row(m[2], 0.0), row(m[3], 1.0)])))
        })
        .collect();
    let tire = |i: usize| {
        let (w, s) = (&r.bike.wheels[i], &r.bike.spins[i]);
        particles::TireFrame {
            ground: w.ray_hit != 0,
            object: w.swept_contact != 0,
            compression: w.compression.0,
            zone: r.bike.more[i].record,
            spinning: s.slip.spinning,
            side: s.side_per_load.0,
        }
    };
    particles::PlaneFrame {
        nodes: placed,
        throttle: r.q.gas_limited.0,
        airspeed: r.q.speed_len.0,
        clutch: r.q.clutch_in.0,
        wrecked: r.down(),
        vel: vector(r.body.velocity),
        tires: (0..4).map(tire).collect(),
        ..Default::default()
    }
}

/// The MX vs. ATV car's emitter list (MD176), by its kind, as SLUS-21104's vehicle loader picks it
/// (`research/oracle.txt` MD176): one list for a person and the AI alike, the buggy's for any kind it
/// does not name.
fn mxvatv_car_list(machine: game_sim::car::MxvatvMachine) -> &'static str {
    use game_sim::car::MxvatvMachine as M;
    match machine {
        M::MonsterTruck => "monsterparticles.dat",
        M::Baja => "bajaparticles.dat",
        M::GolfCart => "golfparticles.dat",
        M::Sandrail => "SRparticles.dat",
        M::Buggy => "buggyparticles.dat",
    }
}

/// The MX vs. ATV car's particles (MD176): its list ([`mxvatv_car_list`]) and each `.emt` it names
/// out of its pack, on the track's particle sheet as the quad's ride it (MD136), zoned by
/// `mxparticlezones.dat`, which the loader hands every machine but the quad: the pack's own copy,
/// else the track's. Each entry's node where the car's chassis model (`model`, its key in
/// `assets`) holds it. Says what it runs and what it skips: the tire tracks, which are not
/// particles, and the entries on nodes the chassis lacks.
fn load_mxvatv_car_fx(
    archives: &[Res],
    track: &str,
    args: &Args,
    car: &vehicle::MxvatvCarRide,
    drawn: Option<&game_render::car::Car>,
    assets: &Assets,
) -> Result<(particles::PlaneFx, Vec<(String, M4)>, game_render::pst::Texture), String> {
    let dir = mods_dir(args).ok_or("the mods folder is off")?;
    let pack = machine_packs::find(&dir).0.into_iter().find(|p| p.id == car.pack).ok_or_else(|| format!("{} is gone", car.pack))?;
    let name = mxvatv_car_list(car.machine);
    let own = |n: &str| pack.files.read_suffix(&format!("\\{n}")).ok();
    let list = own(name).ok_or_else(|| format!("{} has no {name}", pack.id))?;
    let track_read = |n: &str| archives.iter().find_map(|a| a.read_suffix(&format!("\\{n}")).ok());
    let zones = own(particles::ZONES);
    println!("mxvatv car: particles: zones off {}", if zones.is_some() { format!("{}'s {}", pack.id, particles::ZONES) } else { particles::ZONES.to_string() });
    let read = |n: &str| match n.eq_ignore_ascii_case(particles::ZONES) {
        true => zones.clone().or_else(|| track_read(n)),
        false => own(n).or_else(|| track_read(n)),
    };
    let sheet = read(&particles::sheet(track)).ok_or(format!("no {}", particles::sheet(track)))?;
    let texture = read(&particles::sheet_texture(track)).ok_or(format!("no {}", particles::sheet_texture(track)))?;
    let texture = game_render::pst::Texture::parse(&texture)?;
    let atlas = particles::Atlas::parse(&ini::text(&sheet), texture.width, texture.height);
    let fx = particles::PlaneFx::new(&biplane::emitters(&ini::text(&list)), atlas, read);
    let model = drawn.and_then(|d| assets.models.get(&d.model)).map(|l| &l.model);
    let mut binds: Vec<(String, M4)> = Vec::new();
    for e in &fx.entries {
        let Some(node) = e.node.as_deref() else { continue };
        match model.and_then(|m| m.nodes.iter().position(|n| n.name.eq_ignore_ascii_case(node)).map(|i| m.world(i))) {
            Some(m) if !binds.iter().any(|(n, _)| n.eq_ignore_ascii_case(node)) => binds.push((node.to_string(), m)),
            Some(_) => {}
            None => println!("mxvatv car: particles: {} rides {node}, which the chassis model does not have", e.name),
        }
    }
    let (laid, skipped): (Vec<_>, Vec<_>) = fx.skipped.iter().partition(|(_, why)| why.eq_ignore_ascii_case("TireTrack"));
    let names = |l: &[&(String, String)]| l.iter().map(|(n, w)| format!("{n} ({w})")).collect::<Vec<_>>().join(", ");
    println!("mxvatv car: particles: {} entries off {}'s {name}; {} tire tracks not laid; {} not run: {}", fx.entries.len(), pack.id, laid.len(), skipped.len(), names(&skipped));
    Ok((fx, binds, texture))
}

/// What the MX vs. ATV car's particles read off it this frame (MD176), as MX Unleashed's car's do
/// ([`particles::PlaneFrame::car`], S248), off the ported step's words: `binds` where the car is
/// drawn, the gas after its rate limit, the clutch the engine reads, the body's speed, its wreck as
/// the quad's is fed, the body's velocity, and its four tires (front left, front right, rear left,
/// rear right): the probe's solid ground and the sort's contact, the compression, the surface
/// byte, slipping and the side ratio. Its collision record's contacts are not fed.
fn mxvatv_car_fx_frame(car: &vehicle::MxvatvCarRide, binds: &[(String, M4)]) -> particles::PlaneFrame {
    let (Some(r), Some(at)) = (car.ridden.as_deref(), mxvatv_car_draw::placed(car)) else { return particles::PlaneFrame::default() };
    let tire = |k: usize| {
        let (t, s) = (&r.car.tires[k], &r.state.tires[k]);
        particles::TireFrame { ground: t.solid, object: t.sorted, compression: s.compression.0, zone: t.surface, spinning: s.slipping, side: s.side_ratio.0 }
    };
    particles::PlaneFrame {
        nodes: binds.iter().map(|(n, b)| (n.clone(), b.mul(at))).collect(),
        throttle: r.state.gas.0,
        airspeed: r.car.speed.0,
        clutch: r.state.engaged_clutch.0,
        wrecked: r.down(),
        vel: vector(r.body.velocity),
        tires: (0..4).map(tire).collect(),
        ..Default::default()
    }
}

/// What the quad's sounds hear (MD136, MD162): its engine note's hands and its wreck clank, off
/// the quad's own words as MX vs. ATV wires them.
fn atv_hands(atv: &vehicle::AtvRide) -> Option<audio::AtvFrame> {
    atv.quad().map(audio::AtvFrame::of)
}

/// The MX vs. ATV car's own follow-camera file (MD82d): its kind's `Cam\FC_<kind>Default.pb`
/// ([`chase::mod_presets`], the file SLUS-21104 picks by the car's class) off the car's pack, and its
/// name. `None`, a line saying so, where the pack is gone or lacks the file or it holds no presets
/// for the full screen: the bike's camera follows the car then. An Untamed car's file is compiled
/// (`.pb.bpb`) and in the quad's slow/fast layout (MD257): its bytes are the text, which
/// [`chase::untamed_presets`] reads for MX vs. ATV Untamed's follow camera.
fn mxvatv_car_camera(args: &Args, car: &vehicle::MxvatvCarRide) -> Option<(Vec<u8>, &'static str)> {
    let file = chase::mod_presets(chase::mxvatv_car_machine(car.machine));
    let pack = machine_packs::find(&mods_dir(args)?).0.into_iter().find(|p| p.id == car.pack);
    let bytes = pack.as_ref().and_then(|p| p.ini_bytes(file).ok());
    let untamed = chase::untamed_presets(bytes.as_deref());
    if !untamed.is_empty() {
        let names: Vec<&str> = untamed.iter().map(|p| p.name.as_str()).collect();
        println!("mxvatv car: {}'s camera, {} presets in {file}, MX vs. ATV Untamed's slow/fast follow camera: {}", car.pack, untamed.len(), names.join(", "));
        return bytes.map(|b| (b, file));
    }
    let presets = bytes.as_deref().map(|b| chase::flier_presets(b, game_sim::camera::Aspect::Standard, game_sim::camera::Viewport::Full)).unwrap_or_default();
    if presets.is_empty() {
        println!("mxvatv car: {} has no {file} with presets; the bike's camera follows it", car.pack);
        return None;
    }
    let names: Vec<&str> = presets.iter().map(|p| p.name.as_str()).collect();
    println!("mxvatv car: {}'s camera, {} presets in {file}: {}", car.pack, presets.len(), names.join(", "));
    bytes.map(|b| (b, file))
}

/// The MX vs. ATV car's own engine (MD157): its profile in its pack's `carengine.aud`
/// ([`machine_packs::Pack::car_engine`]), kept under [`vehicle::mxvatv_car_voice`]'s name. `None`, a
/// line saying so, where the pack is gone or reads no loop for it: the car is silent then.
fn mxvatv_car_engine(args: &Args, car: &vehicle::MxvatvCarRide) -> Option<audio::CarEngine> {
    let pack = machine_packs::find(&mods_dir(args)?).0.into_iter().find(|p| p.id == car.pack)?;
    let profile = vehicle::mxvatv_car_profile(car.machine);
    if pack.engine_file().is_empty() {
        println!("mxvatv car: {} names no engine file; the car is silent", pack.id);
        return None;
    }
    match pack.car_engine(profile) {
        Ok((mut e, why)) => {
            for w in &why {
                println!("mxvatv car: {}'s engine: {w} not read", pack.id);
            }
            if e.loops.is_empty() {
                println!("mxvatv car: {} reads no [{profile}] loops in {}; the car is silent", pack.id, pack.engine_file());
                return None;
            }
            println!("mxvatv car: {}'s engine, [{profile}]'s {} loops in {}, {}..{} rpm", pack.id, e.loops.len(), pack.engine_file(), e.min_rpm, e.max_rpm);
            e.name = vehicle::mxvatv_car_voice(car.machine).to_string();
            Some(e)
        }
        Err(e) => {
            println!("mxvatv car: {}'s engine: {e}; the car is silent", pack.id);
            None
        }
    }
}

/// The MX vs. ATV car the ride offers (MD39c): `--mxvatv-car`'s car (settings.txt's `mxvatv_car`
/// under the front end) off the installed car pack. None with none picked, online, or with no pack
/// or car to read, a line saying why.
fn ride_mxvatv_car(args: &Args) -> Option<vehicle::MxvatvCarRide> {
    let want = &args.mxvatv_car;
    if want.is_empty() {
        return None;
    }
    if args.online.is_some() {
        println!("mxvatv car: {want} picked, but the cars are offline only");
        return None;
    }
    let Some(dir) = mods_dir(args) else {
        println!("mxvatv car: {want} picked, but the mods folder is off");
        return None;
    };
    let packs = machine_packs::find(&dir).0;
    // `CAR@PACK` (MD161) picks the pack too, as an Untamed car pack's; a bare car is off the first
    // pack listing it on MX vs. ATV Unleashed's step, else the first car pack.
    let (want, from) = want.split_once('@').map_or((want.as_str(), None), |(c, p)| (c, Some(p)));
    let has = |p: &&machine_packs::Pack, untamed: bool| p.cars.iter().any(|c| c.car.eq_ignore_ascii_case(want) && c.untamed() == untamed);
    let pack = match from {
        Some(id) => packs.iter().find(|p| p.id == id && !p.cars.is_empty()),
        None => packs.iter().find(|p| has(p, false)).or_else(|| packs.iter().find(|p| !p.cars.is_empty())),
    };
    let Some(pack) = pack else {
        println!("mxvatv car: {want} picked, but {} has no car pack{}", dir.join(machine_packs::MACHINES_DIR).display(), from.map_or(String::new(), |id| format!(" {id}")));
        return None;
    };
    let Some(c) = pack.cars.iter().find(|c| c.car.eq_ignore_ascii_case(want)) else {
        println!("mxvatv car: {} lists no {want}", pack.id);
        return None;
    };
    let read = |n: &str| pack.files.read(&n.replace('/', "\\")).ok();
    match vehicle::MxvatvCarRide::read(&pack.id, &c.car, &c.phy, &c.psg, &mut |n| read(n)).and_then(|car| car.with_record(&c.col, &mut |n| read(n))) {
        Ok(car) => {
            let car = if c.untamed() { car.on_untamed_step() } else { car };
            let step = if car.untamed() { ", on MX vs. ATV Untamed's step" } else { "" };
            println!("mxvatv car: {} ({}) off {}{step} (switch from the pause)", car.label(), c.car, pack.id);
            Some(car)
        }
        Err(e) => {
            println!("mxvatv car: {e}");
            None
        }
    }
}

/// What the picked MX vs. ATV car is drawn with (MD157): its pack's chassis model loaded into
/// `assets` ([`mxvatv_car_draw::load`]), and a line saying which.
fn mxvatv_car_look(args: &Args, assets: &mut Assets, car: &vehicle::MxvatvCarRide) -> Option<game_render::car::Car> {
    let packs = machine_packs::find(&mods_dir(args)?).0;
    match mxvatv_car_draw::load(assets, &packs, car) {
        Ok((drawn, psg)) => {
            let loaded = assets.models.get(&drawn.model);
            let tris = loaded.map_or(0, |l| l.tris.len());
            let textured = loaded.map_or(0, |l| l.textures.iter().filter(|t| t.is_some()).count());
            let slots = loaded.map_or(0, |l| l.textures.len());
            println!("mxvatv car: drawn as {psg} off {} ({tris} triangles, {textured} of {slots} materials textured)", car.pack);
            Some(drawn)
        }
        Err(e) => {
            println!("mxvatv car: undrawn: {e}");
            None
        }
    }
}

/// What the picked quad is drawn with (MD138): its pack's build loaded into `assets`
/// ([`quad_draw::load`]), and a line saying which.
fn atv_look(args: &Args, assets: &mut Assets, atv: &vehicle::AtvRide) -> Option<quad_draw::Look> {
    let packs = machine_packs::find(&mods_dir(args)?).0;
    match quad_draw::load(assets, &packs, atv) {
        Ok(look) => {
            println!("atv: drawn as {} ({} parts, {} rider clips, {} quad clips)", look.sub, look.parts.len(), look.clips.len(), look.machine_clips.len());
            Some(look)
        }
        Err(e) => {
            println!("atv: undrawn: {e}");
            None
        }
    }
}

/// MD171: the look of another seat's quad online, its pick's pack read where [`quad_reader`] read
/// its handling (the room's files, else the mods folder), loaded into `assets` as [`atv_look`] does
/// this machine's own.
fn seat_quad_look(args: &Args, assets: &mut Assets, atv: &vehicle::AtvRide) -> Option<quad_draw::Look> {
    let packs = machine_packs::find(&args.room_machines.clone().or_else(|| mods_dir(args))?).0;
    match quad_draw::load(assets, &packs, atv) {
        Ok(look) => {
            println!("atv: {} drawn as {} ({} parts, {} rider clips, {} quad clips)", quad_key(atv), look.sub, look.parts.len(), look.clips.len(), look.machine_clips.len());
            Some(look)
        }
        Err(e) => {
            println!("atv: {} undrawn: {e}", quad_key(atv));
            None
        }
    }
}

/// MD171: the look a quad is drawn in, its pick's among `looks` (by [`quad_key`]).
fn quad_look_of<'a>(looks: &'a [(String, quad_draw::Look)], atv: &vehicle::AtvRide) -> Option<&'a quad_draw::Look> {
    let key = quad_key(atv);
    looks.iter().find(|(k, _)| *k == key).map(|(_, l)| l)
}

/// The most ticks one drawn frame catches a quad's clips up by (MD171): past it, a stall's.
const LANE_CLIP_CATCH_UP: u64 = 8;

/// MD171: an online seat's quad clips ticked off its lane, as offline's step ticks them
/// ([`vehicle::AtvRide::step`]): `ran` ticks of `dt` since the frame before, the last on the shown
/// tick's calls, the ones before it on none (the frame shows only the last tick's). Made on the
/// look's stunts when the quad first shows; none with no stunt table.
fn tick_lane_clips(atv: &mut vehicle::AtvRide, ran: u64, dt: F) {
    let vehicle::AtvRide { ridden, stunts, .. } = atv;
    let Some(q) = ridden.as_deref_mut() else { return };
    if stunts.is_empty() || ran == 0 {
        return;
    }
    let clips = q.clips.get_or_insert_with(|| game_render::quad::Driver::new(stunts.clone()));
    let ride = &q.ride;
    for _ in 1..ran.min(LANE_CLIP_CATCH_UP) {
        let held = ride.bike.air.flip_active || ride.bike.spin_active;
        let pb = ride.tailed.as_ref().map(|t| t.put_back.clone()).unwrap_or_default();
        clips.tick_on(&[], &ride.q, ride.down(), held, pb, dt.0);
    }
    clips.tick(ride, dt.0);
}

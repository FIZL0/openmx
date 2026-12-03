/// The machines besides the fliers the Garage offers (P315c): [`machine_offers`] off the mods
/// folder, none with the folder off (the disc's bikes are always there).
fn machine_offer_rows(args: &Args, dir: &std::path::Path) -> Vec<roster::PackMachine> {
    let Some(folder) = mods_folder(args, dir, true) else { return Vec::new() };
    machine_offers(&machine_packs::find(&folder).0)
}

#[cfg(test)]
mod machine_offers_test {
    //! P315c: the machine picker's bikes and other kinds come off the manifests, as the fliers do.
    use super::{flier_offers, machine_offers, machine_packs, roster};

    #[test]
    fn a_bike_packs_skins_and_a_quad_pack_are_offered_off_their_manifests() {
        let mods = std::env::temp_dir().join(format!("openmx-p315c-mods-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&mods);
        let pack = mods.join(machine_packs::MACHINES_DIR).join("test_bikes");
        std::fs::create_dir_all(&pack).unwrap();
        std::fs::write(
            pack.join("mod.json"),
            r#"{"kind": "machine", "id": "test_bikes", "name": "Test bikes", "machine": "bike", "source": {"game": "Test Game"},
                "skins": [{"machine": "bike", "class": 250, "skin": "yz250_test", "name": "Test 250"},
                          {"machine": "bike", "class": "450", "skin": "crf450_test"}]}"#,
        )
        .unwrap();
        let quads = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../mods/machines/mxvatv_atv");
        let mut packs = machine_packs::find(&mods).0;
        packs.extend(machine_packs::read(&quads).ok().flatten());
        let offer = machine_offers(&packs);
        let seen: Vec<(&str, &str, &str, &str, bool)> =
            offer.iter().map(|m| (m.pack.as_str(), m.machine.as_str(), m.class.as_str(), m.name.as_str(), m.why.is_some())).collect();
        let mut want = vec![("test_bikes", "bike", "250", "Test 250", true), ("test_bikes", "bike", "450", "crf450_test", true)];
        let labels: Vec<String> = packs.get(1).map_or_else(Vec::new, |q| q.phy.iter().map(|p| super::vehicle::atv_label(p)).collect());
        if packs.len() == 2 {
            // MD37d: the quads by their handling files, ridden
            assert_eq!(labels.len(), 8);
            want.extend(labels.iter().map(|l| ("mxvatv_atv", "atv", "", l.as_str(), false)));
        } else {
            println!("no MX vs. ATV quads pack at {}: the test pack alone", quads.display());
        }
        assert_eq!(seen, want);
        assert_eq!(offer[0].game, "Test Game");
        if let Some(q) = offer.get(2) {
            assert_eq!((q.skin.as_str(), q.name.as_str()), ("atv_Pro250A", "Pro 250 A"));
        }
        // and a bike pack's skins are not fliers
        assert!(flier_offers(&packs).iter().all(|f| f.pack == roster::ORIGINAL_PACK));
        std::fs::remove_dir_all(&mods).ok();
    }

    /// MD158: a car pack offers MX vs. ATV Unleashed's cars to the Garage's Car tile, once each by
    /// their words; an Untamed car, or one openmx does not know, is not offered.
    #[test]
    fn a_car_packs_unleashed_cars_are_offered() {
        let mods = std::env::temp_dir().join(format!("openmx-md158-mods-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&mods);
        let write = |id: &str, cars: &str| {
            let pack = mods.join(machine_packs::MACHINES_DIR).join(id);
            std::fs::create_dir_all(&pack).unwrap();
            let json = format!(r#"{{"kind": "machine", "id": "{id}", "machine": "mxvatv_car", "source": {{"game": "MX vs. ATV Unleashed"}}, "cars": [{cars}]}}"#);
            std::fs::write(pack.join("mod.json"), json).unwrap();
        };
        let car = |w: &str, step: &str| format!(r#"{{"car": "{w}", "phy": "Veh/{w}.phy", "psg": "Veh/{w}.psg", "col": ""{step}}}"#);
        write("a_cars", &[car("buggy", ""), car("sandrail", ""), car("Truck", ""), car("baja", r#", "step": "untamed""#)].join(","));
        write("b_cars", &[car("Buggy", ""), car("golfcart", "")].join(","));
        let offer = machine_offers(&machine_packs::find(&mods).0);
        std::fs::remove_dir_all(&mods).ok();
        let seen: Vec<(&str, &str, &str, &str, bool)> =
            offer.iter().map(|m| (m.pack.as_str(), m.machine.as_str(), m.skin.as_str(), m.name.as_str(), m.why.is_some())).collect();
        assert_eq!(
            seen,
            [
                ("a_cars", "mxvatv_car", "buggy", "Buggy", false),
                ("a_cars", "mxvatv_car", "sandrail", "Sandrail", false),
                ("b_cars", "mxvatv_car", "golfcart", "Golf Cart", false),
            ]
        );
    }
}

/// The fliers the Garage offers (P315): [`flier_offers`] off the mods folder, MX Unleashed's alone
/// with the folder off.
fn flier_offer_rows(args: &Args, dir: &std::path::Path) -> Vec<roster::Flier> {
    let Some(folder) = mods_folder(args, dir, true) else { return roster::original_fliers() };
    let (packs, why) = machine_packs::find(&folder);
    for w in why {
        println!("fliers: {w}");
    }
    flier_offers(&packs)
}

/// The flier picks seat `seat` rides (P315b): the first player's garage's, or the other seat's
/// ([`Args::others`]); a seat with none of its own rides the first player's, as its bike does.
fn seat_flier_picks(args: &Args, seat: usize) -> roster::Pick {
    let fliers = match seat.checked_sub(1).and_then(|i| args.others.get(i)) {
        Some(p) => p.fliers.clone(),
        None => args.flier_picks.clone(),
    };
    roster::Pick { fliers, ..roster::Pick::default() }
}

/// The ride's fliers (MD80e, P315, P315b), one a seat (P315h, [`vehicle::flier_slot`]; the first two
/// whatever the count, as the disc's two liveries are): each kind that seat's
/// garage picked ([`seat_flier_picks`]; `--fliers`/`--flier-skin` over every seat's), off its machine
/// pack in the mods folder, every file the pack's manifest names; MX Unleashed's where the pick is
/// theirs or its pack is gone, and always at an online ride's start (a pick mid-ride flies a pack's
/// plane where every seat's machine holds the pack, P318, `online_fliers`). Two seats on the same skin are told apart ([`vehicle::tell_apart`]). A ride on MX
/// Unleashed's first skins says nothing.
fn ride_fliers(args: &Args) -> Vec<vehicle::Fliers> {
    fliers_for(args, true)
}

/// How many of the `built` per-seat fliers a ride draws and says (P315h): one a seat in it.
fn flier_seats(args: &Args, built: usize) -> usize {
    args.players.clamp(1, built.max(1))
}

/// [`ride_fliers`], saying what it read only where `say` is (P315g: the pause's switch reads them
/// again, and says what it changed itself).
fn fliers_for(args: &Args, say: bool) -> Vec<vehicle::Fliers> {
    macro_rules! say {
        ($($t:tt)*) => {
            if say {
                println!($($t)*);
            }
        };
    }
    let seats = args.players.max(vehicle::LIVERIES);
    let mut out: Vec<vehicle::Fliers> = (0..seats).map(|_| vehicle::Fliers::default()).collect();
    if args.fliers == Some(false) {
        vehicle::tell_apart(&mut out);
        return out;
    }
    let mut picks: Vec<roster::Pick> = (0..seats).map(|i| seat_flier_picks(args, i)).collect();
    let asked = args.fliers == Some(true);
    let original = |pick: &roster::Pick, word: &str| roster::original_fliers().iter().filter(|f| f.machine == word).position(|f| pick.flier(word).is_some_and(|p| p.skin == f.skin)).unwrap_or(0);
    if !asked && picks.iter().all(|p| p.fliers.iter().all(|f| f.pack == roster::ORIGINAL_PACK)) {
        // MX Unleashed's, in the liveries picked: nothing to read.
        for (seat, pick) in out.iter_mut().zip(&picks) {
            for (i, m) in [Machine::Biplane, Machine::Helicopter].into_iter().enumerate() {
                seat.original[i] = original(pick, m.pack_word().unwrap_or_default());
            }
        }
        vehicle::tell_apart(&mut out);
        return out;
    }
    if args.online.is_some() || args.room_handling.is_some() || args.room_tricks.is_some() {
        say!("fliers: MX Unleashed's at the start online; a pick mid-ride flies a pack's every machine holds (P318)");
        vehicle::tell_apart(&mut out);
        return out;
    }
    let Some(dir) = mods_dir(args) else {
        say!("fliers: the mods folder is off, so MX Unleashed's");
        vehicle::tell_apart(&mut out);
        return out;
    };
    let (packs, why) = machine_packs::find(&dir);
    for w in &why {
        say!("fliers: {w}");
    }
    let offer = flier_offers(&packs);
    // `--fliers mxvatv`: the first pack with fliers, its `--flier-skin`th skin of each kind, for
    // every seat.
    if asked {
        let n = args.flier_skin.unwrap_or(0);
        let Some(pack) = offer.iter().find(|f| f.pack != roster::ORIGINAL_PACK && f.why.is_none()).map(|f| f.pack.clone()) else {
            say!("fliers: no fliers pack in {}; MX Unleashed's", dir.join(machine_packs::MACHINES_DIR).display());
            vehicle::tell_apart(&mut out);
            return out;
        };
        for kind in roster::flier_kinds(&offer) {
            let skins: Vec<&roster::Flier> = offer.iter().filter(|f| f.pack == pack && f.machine == kind && f.why.is_none()).collect();
            if let Some(f) = skins.get(n.min(skins.len().saturating_sub(1))) {
                for pick in &mut picks {
                    pick.set_flier(f);
                }
            }
        }
    }
    for (s, (seat, picks)) in out.iter_mut().zip(&picks).enumerate() {
        for (i, m) in [Machine::Biplane, Machine::Helicopter].into_iter().enumerate() {
            let word = m.pack_word().unwrap_or_default();
            let want = picks.flier(word);
            let Some(f) = roster::flier_of(&offer, picks, word) else { continue };
            if want.is_some_and(|w| w.pack != f.pack || w.skin != f.skin) {
                let w = want.unwrap();
                say!("fliers: P{} {} {} from {} is not installed or cannot fly; {} from {}", s + 1, word, w.skin, w.pack, f.skin, f.pack);
            }
            if f.pack == roster::ORIGINAL_PACK {
                seat.original[i] = roster::original_fliers().iter().filter(|o| o.machine == word).position(|o| o.skin == f.skin).unwrap_or(0);
                continue;
            }
            let Some(pack) = packs.iter().find(|p| p.id == f.pack) else { continue };
            let (Some(skin), Some(flier)) = (pack.skins.iter().find(|k| k.machine == word && k.skin == f.skin), pack.fliers.iter().find(|k| k.machine == word)) else { continue };
            let second = pack.skins.iter().find(|k| k.machine == word && k.model == skin.model && k.skin != skin.skin).unwrap_or(skin);
            // Both kinds may be one pack's, and both seats: each opens its folder of its own.
            let files = match files::folder(&pack.folder) {
                Ok(files) => files,
                Err(e) => {
                    say!("fliers: {}: {e}; MX Unleashed's {word}", pack.folder.display());
                    continue;
                }
            };
            say!("fliers: P{} {word} {} ({}), from {}, model {}", s + 1, f.name, skin.skin, pack.id, skin.model);
            let flier = vehicle::PackFlier {
                id: pack.id.clone(),
                files,
                phy: flier.phy.clone(),
                skin: skin.skin.clone(),
                second: second.skin.clone(),
                model_number: skin.model,
                psg: skin.psg.clone(),
                hull: skin.hull.clone(),
                rays: skin.rays.clone(),
                cameras: flier.cameras.clone(),
                particles: flier.particles.clone(),
                folder: pack.folder.clone(),
            };
            match m {
                Machine::Biplane => seat.plane = Some(flier),
                _ => seat.kiowa = Some(flier),
            }
        }
    }
    vehicle::tell_apart(&mut out);
    out
}

/// Untamed's handling (MD93): a bike read for MX vs. ATV's rides Untamed's reworked steps with
/// The handling seat `seat` rides (P315d) and the trick pack it names (empty: the first trick pack
/// on): `--handling` and `--handling-pack` for every seat, else the seat's Garage pick for the bike
/// (the first player's [`Args::handling_picks`], another's in [`Args::others`]; a seat with no pick
/// of its own rides the first's, as its bike does), else the original's.
fn seat_handling(args: &Args, seat: usize) -> (game_sim::handling::Handling, String) {
    if let Some(h) = args.handling {
        return (h, args.handling_pack.clone().unwrap_or_default());
    }
    let picks = match seat.checked_sub(1).and_then(|i| args.others.get(i)) {
        Some(p) => &p.handling,
        None => &args.handling_picks,
    };
    match picks.iter().find(|h| h.machine == roster::BIKE) {
        Some(h) => (h.handling, args.handling_pack.clone().filter(|p| !p.is_empty()).unwrap_or_else(|| h.pack.clone())),
        None => (game_sim::handling::Handling::Original, String::new()),
    }
}

/// `--handling untamed` or the seat's Garage pick of Untamed (P315d), saying so after `who`. Online
/// it stays MX vs. ATV's, as a room names only its pack.
fn untamed_handling(args: &Args, seat: usize, phy: &mut Phy, who: &str) {
    if args.room_handling.is_none() && seat_handling(args, seat).0 == game_sim::handling::Handling::Untamed && phy.handling == game_sim::handling::Handling::MxVsAtv {
        phy.handling = game_sim::handling::Handling::Untamed;
        println!("{who}handling: on Untamed's steps");
    }
}

/// MX vs. ATV's Brake Gyro and Gas Gyro options (P226) on a bike read for its handling: `--brake-gyro`
/// and `--gas-gyro`, each unset the game's default. A lobby's ride keeps the default on every seat.
fn gyro_options(args: &Args, phy: &mut Phy) {
    if phy.handling == game_sim::handling::Handling::Original || args.room_handling.is_some() {
        return;
    }
    let d = game_sim::handling::Gyro::default();
    phy.gyro = game_sim::handling::Gyro { brake: args.brake_gyro.unwrap_or(d.brake), gas: args.gas_gyro.unwrap_or(d.gas) };
    if phy.gyro != d {
        println!("handling: brake gyro {}, gas gyro {}", on_off_word(phy.gyro.brake), on_off_word(phy.gyro.gas));
    }
}

/// A seat's handling as its line says it (P315d): the original's, or MX vs. ATV's or Untamed's from
/// the trick pack whose bike files it reads.
fn handling_words(handling: game_sim::handling::Handling, from: Option<&str>) -> String {
    use game_sim::handling::Handling;
    let from = from.map_or(String::new(), |id| format!(" from {id}"));
    match handling {
        Handling::Original => "the original's".into(),
        Handling::MxVsAtv => format!("MX vs. ATV's{from}"),
        Handling::Untamed => format!("Untamed's{from}"),
    }
}

/// `on` or `off`, as a line says a switch.
fn on_off_word(on: bool) -> &'static str {
    if on { "on" } else { "off" }
}

/// A bike read for MX vs. ATV's handling (MD40) from `pack`'s file for `member`, saying so after
/// `who`; `None`, with the reason said, rides the disc's file.
fn handling_phy(pack: Option<&trick_packs::Pack>, member: &str, curve: &game_sim::camera::CurveTable, who: &str) -> Option<Phy> {
    match pack?.handling(member, curve) {
        Ok((phy, line)) => {
            println!("{who}{line}");
            Some(phy)
        }
        Err(line) => {
            println!("{who}{line}");
            None
        }
    }
}

/// A lobby seat's bike on the room's handling (N21): `pack`'s file for the bike set `set`
/// (`race125p`), read as on every machine; `None`, with the reason said, rides the disc's file.
fn room_handling_phy(pack: Option<&trick_packs::Pack>, set: &str, curve: &game_sim::camera::CurveTable) -> Option<Phy> {
    // A person's seat, so the P file the ride loads (`Set::ridden`), as `lay_room_tricks` reads it.
    let set = roster::Set::from_player_word(set)?;
    handling_phy(pack, &set.file(), curve, &format!("{}: ", set.word()))
}

/// Lay a lobby ride's trick packs (MD19, MD77) over a seat's bike file, read for the bike set `set`
/// (`race125p`) as the handshake hashed it: what every machine lays over that seat.
fn lay_room_tricks(packs: &[trick_packs::Pack], phy: &mut Phy, set: &str) {
    // A person's seat, so the P file the ride loads (`Set::ridden`), whatever the word's tuning.
    if let (false, Some(set)) = (packs.is_empty(), roster::Set::from_player_word(set)) {
        println!("{set}: {}", trick_packs::lay(packs, phy, &set.file()), set = set.word());
    }
}

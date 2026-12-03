/// The track mods a front end lists (MD2), saying why each one left out was: `--mods`' folder if it
/// was given (`off` is none), else the one beside the settings in `dir` while the Mods row is `on`.
/// With none, nothing is read.
fn mod_tracks(args: &Args, dir: &std::path::Path, on: bool) -> Vec<(String, String)> {
    let Some(folder) = mods_folder(args, dir, on) else { return Vec::new() };
    let scan = track_mods::scan(&folder);
    for line in &scan.log {
        mods_line(line.clone());
    }
    let worlds = worlds::listed(&folder);
    if !scan.tracks.is_empty() || !worlds.is_empty() {
        mods_line(format!("mods: {} tracks, {} worlds", scan.tracks.len(), worlds.len()));
    }
    scan.tracks.into_iter().map(|t| (t.id, t.name)).chain(worlds).collect()
}

/// A `mods:` line: standard output on the desktop; in the browser, whose standard output goes
/// nowhere, the page's console (P217: the installed track listed, and ridden, in headless chromium).
fn mods_line(line: String) {
    #[cfg(not(target_arch = "wasm32"))]
    println!("{line}");
    #[cfg(target_arch = "wasm32")]
    crate::host_say(&line);
}

/// The music packs in the same folder as [`mod_tracks`]' (P122), for the Mods page.
fn music_packs(args: &Args, dir: &std::path::Path, on: bool) -> Vec<(String, String, usize)> {
    let Some(folder) = mods_folder(args, dir, on) else { return Vec::new() };
    let packs = track_mods::music_packs(&folder);
    if !packs.is_empty() {
        println!("mods: {} music packs", packs.len());
    }
    packs
}

/// The trick packs in the mods folder (MD77), for the Ride tab's rows: listed while the Mods row is
/// off too, as the rows grey; with the extras each could add past `stunts`, the rider's own 24.
fn trick_pack_rows(args: &Args, dir: &std::path::Path, stunts: &Set) -> Vec<menu::TrickPack> {
    let Some(folder) = mods_folder(args, dir, true) else { return Vec::new() };
    let (packs, why) = trick_packs::listed(&folder);
    for line in why {
        println!("tricks: {line}");
    }
    packs.iter().map(|p| menu::TrickPack { id: p.id.clone(), name: p.name.clone(), extras: p.extra_names(stunts), phy: p.handles() }).collect()
}

/// The first rider's 24 stunts off the disc, as a ride reads them, for the front end's count of
/// each trick pack's extras (MD77); none when the disc's table cannot be read, which counts every
/// row of a pack.
fn front_rider_stunts(disc: &mut Disc) -> Set {
    let read = member_ending(disc, STUNT_ARCHIVE)
        .and_then(|name| disc.res(&name))
        .and_then(|res| res.read_suffix(STUNT_TABLE).map_err(|e| format!("{STUNT_ARCHIVE}: {e}")))
        .and_then(|bytes| Stunts::parse(&bytes));
    match read {
        Ok(table) => Set::new(table.selection(0)),
        Err(e) => {
            println!("tricks: the rider's stunts: {e}");
            Set::default()
        }
    }
}

/// A mod kind as the store's pages name it: its tab's name, but World for a world (P241).
fn store_kind(kind: modstore::Kind) -> &'static str {
    match kind {
        modstore::Kind::World => "World",
        k => k.tab().map_or("Mod", |t| menu::STORE_TABS[t]),
    }
}

/// The mod store as the front end runs it (P198): `modstore.rs`'s store, its last listing, and the
/// previews asked for, by the zip's sha256.
struct StoreFront {
    store: modstore::Store,
    listing: Vec<modstore::Entry>,
    asked: std::collections::HashSet<String>,
    /// P199: the signed-in account's mods on the store (My Mods), and the player's own mods (Upload).
    mine: Vec<modstore::Entry>,
    locals: Vec<modstore::up::Local>,
}

impl StoreFront {
    /// The store, at `--mod-store`'s address if given (a test's own), installing into the mods
    /// folder whether or not it is read; none under `--mods off`.
    fn new(args: &Args, dir: &std::path::Path) -> Option<StoreFront> {
        let mods = mods_folder(args, dir, true)?;
        let base = args.mod_store.clone().unwrap_or_else(|| modstore::HF.to_string());
        Some(StoreFront { store: modstore::Store::new(&base, dir, &mods), listing: Vec::new(), asked: Default::default(), mine: Vec::new(), locals: Vec::new() })
    }

    fn entry(&self, key: &str) -> Option<&modstore::Entry> {
        self.listing.iter().find(|e| e.key() == key)
    }

    /// The menu's cards from the listing, against what is installed; an install's bar kept.
    fn cards(&self, menu: &mut menu::Menu) {
        let (stamps, own) = (self.store.stamps(), self.store.own_ids());
        menu.store.web = cfg!(target_arch = "wasm32");
        let old = std::mem::take(&mut menu.store.cards);
        menu.store.cards = self
            .listing
            .iter()
            .filter_map(|e| {
                let got = match modstore::Store::have(e, &stamps, &own) {
                    modstore::Have::No => menu::Got::No,
                    modstore::Have::Installed => menu::Got::Installed,
                    modstore::Have::Update => menu::Got::Update,
                    modstore::Have::Own => menu::Got::Own,
                };
                let progress = old.iter().find(|c| c.key == e.key()).and_then(|c| c.progress.clone());
                Some(menu::Card {
                    key: e.key(),
                    tab: e.meta.kind.tab()?,
                    name: e.meta.name.clone(),
                    author: e.meta.author.clone(),
                    source: e.meta.source.clone(),
                    category: e.meta.category_word(),
                    size: e.meta.size,
                    world: e.meta.kind == modstore::Kind::World,
                    verified: e.verified,
                    got,
                    picture: format!("store:{}", e.meta.sha256),
                    progress,
                })
            })
            .collect();
    }

    /// P199: the Upload page's mods from the mods folder (an upload's state kept), and the account.
    fn locals(&mut self, menu: &mut menu::Menu) {
        self.locals = self.store.locals();
        menu.store.account = self.store.signed_in();
        menu.store.web = cfg!(target_arch = "wasm32");
        let old = std::mem::take(&mut menu.store.locals);
        menu.store.locals = self
            .locals
            .iter()
            .map(|l| menu::Upload {
                id: l.id.clone(),
                name: l.name.clone(),
                kind: store_kind(l.kind).to_string(),
                status: old.iter().find(|o| o.id == l.id).and_then(|o| o.status.clone()),
            })
            .collect();
    }

    /// P199: My Mods from the account's mods on the store.
    fn posted(&self, menu: &mut menu::Menu) {
        menu.store.mine = self
            .mine
            .iter()
            .map(|e| menu::Posted {
                key: e.key(),
                name: e.meta.name.clone(),
                kind: store_kind(e.meta.kind).to_string(),
                size: e.meta.size,
                verified: e.verified,
                pr: modstore::up::pr_of(&e.rev),
                busy: false,
            })
            .collect();
    }

    /// P230: Pack Order's texture packs from the mods folder, in settings.txt's order and switches.
    fn packs(&self, menu: &mut menu::Menu) {
        let s = &menu.settings;
        let listed = textures::listed(self.store.mods(), &s.texture_packs, &s.texture_packs_off);
        menu.store.packs = listed.into_iter().map(|l| menu::PackRow { folder: l.folder, name: l.name, textures: l.textures, on: l.on }).collect();
    }

    /// P199's asks: the sign-in, uploads, My Mods and take-downs; P230's Pack Order.
    fn upload_ask(&mut self, ask: menu::StoreAsk, menu: &mut menu::Menu) {
        match ask {
            menu::StoreAsk::Packs => self.packs(menu),
            menu::StoreAsk::Locals => self.locals(menu),
            menu::StoreAsk::Tokens => {
                if let Err(why) = modstore::open(modstore::up::TOKENS) {
                    menu.store.note = Some(format!("Make a write token at huggingface.co/settings/tokens: {why}"));
                }
            }
            menu::StoreAsk::Paste => match modstore::up::clipboard() {
                Ok(text) => self.store.sign_in(&text),
                Err(why) => {
                    menu.store.signing = false;
                    menu.store.note = Some(why);
                }
            },
            menu::StoreAsk::SignOut => {
                self.store.sign_out();
                self.mine.clear();
                println!("mod store: signed out");
            }
            menu::StoreAsk::Upload(ids) => {
                let go: Vec<_> = self.locals.iter().filter(|l| ids.contains(&l.id)).cloned().collect();
                println!("mod store: uploading {}", ids.join(", "));
                self.store.upload(go);
            }
            menu::StoreAsk::Mine => self.store.mine(),
            menu::StoreAsk::TakeDown(key) => {
                if let Some(e) = self.mine.iter().find(|e| e.key() == key) {
                    println!("mod store: taking down {key} ({})", e.rev);
                    self.store.take_down(e, &self.mine);
                }
            }
            _ => {}
        }
    }

    /// One frame: the menu's asks to the store, the store's events to the menu and its previews to
    /// the art. Whether the mods folder changed, and whether the art did.
    fn frame(&mut self, menu: &mut menu::Menu, art: &mut Art) -> (bool, bool) {
        let (mut rescan, mut drawn) = (false, false);
        for ask in menu.take_store_asks() {
            match ask {
                menu::StoreAsk::List { fresh } => self.store.list(fresh),
                menu::StoreAsk::Reload => rescan = true,
                menu::StoreAsk::Install(key) => {
                    if let Some(e) = self.entry(&key) {
                        println!("mod store: installing {key} ({}, {} bytes)", e.rev, e.meta.size);
                        self.store.install(e);
                    }
                }
                menu::StoreAsk::Remove(key) => {
                    if let Some(e) = self.entry(&key) {
                        self.store.remove(&key, e.meta.kind, &e.meta.id);
                    }
                }
                menu::StoreAsk::Report(key) => {
                    if let Some(e) = self.entry(&key) {
                        let url = modstore::report_url(e);
                        println!("mod store: report {key}: {url}");
                        if let Err(why) = modstore::open(&url) {
                            menu.store.note = Some(format!("Report it at huggingface.co/datasets/{}: {why}", modstore::REPO));
                        }
                    }
                }
                ask => self.upload_ask(ask, menu),
            }
        }
        let name = |s: &StoreFront, key: &str| s.entry(key).map_or(key.to_string(), |e| e.meta.name.clone());
        for ev in self.store.take() {
            match ev {
                modstore::Event::Listing(Ok(l)) => {
                    self.listing = l;
                    menu.store.listed = menu::Listed::Shown;
                    self.cards(menu);
                }
                modstore::Event::Listing(Err(why)) => menu.store.listed = menu::Listed::Failed(why),
                modstore::Event::Note(n) => menu.store.note = Some(n),
                modstore::Event::Progress(key, share, line) => {
                    if let Some(c) = menu.store.cards.iter_mut().find(|c| c.key == key) {
                        c.progress = Some((share, line));
                    }
                }
                modstore::Event::Installed(ref key, ref got) | modstore::Event::Removed(ref key, ref got) => {
                    let (key, got) = (key.clone(), got.clone());
                    let what = name(self, &key);
                    let removed = matches!(ev, modstore::Event::Removed(..));
                    if removed {
                        if let Some(c) = menu.store.cards.iter_mut().find(|c| c.key == key) {
                            c.progress = None;
                        }
                    } else {
                        // P293: the batch's last one in asks to reload, which reads the folder
                        menu.store_installed(&key, got.is_ok());
                    }
                    let done = if removed { "Removed" } else { "Installed" };
                    menu.store.note = Some(match &got {
                        Ok(_) => format!("{done} {what}"),
                        Err(why) => format!("{what}: {why}"),
                    });
                    println!("mod store: {key}: {got:?}");
                    rescan |= removed && got.is_ok();
                    self.cards(menu);
                }
                modstore::Event::Preview(sha, Some(p)) => {
                    art.set_mod_picture(&format!("store:{sha}"), game_render::pst::Texture { width: p.width, height: p.height, rgba: p.rgba });
                    drawn = true;
                }
                modstore::Event::Preview(_, None) => {}
                modstore::Event::Signed(got) => {
                    menu.store.signing = false;
                    println!("mod store: sign-in: {}", got.as_ref().map_or_else(|e| e.as_str(), |n| n.as_str()));
                    menu.store.note = Some(match &got {
                        Ok(name) => format!("Signed in as {name}"),
                        Err(why) => why.clone(),
                    });
                    if got.is_ok() {
                        self.locals(menu);
                    }
                }
                modstore::Event::Upload(id, up) => {
                    use modstore::up::Up;
                    let phase = match &up {
                        Up::Waiting | Up::Working(_) => menu::Phase::Busy,
                        Up::Done(_) | Up::Skipped(_) => menu::Phase::Done,
                        Up::Failed(_) => menu::Phase::Failed,
                    };
                    if up.over() {
                        println!("mod store: upload {id}: {}", up.line());
                        menu.store.note = Some(up.line().to_string());
                    }
                    if let Some(l) = menu.store.locals.iter_mut().find(|l| l.id == id) {
                        l.status = Some((phase, up.line().to_string()));
                    }
                }
                modstore::Event::Mine(Ok(l)) => {
                    self.mine = l;
                    menu.store.mine_listed = menu::Listed::Shown;
                    self.posted(menu);
                }
                modstore::Event::Mine(Err(why)) => menu.store.mine_listed = menu::Listed::Failed(why),
                modstore::Event::TakenDown(key, got) => {
                    println!("mod store: take-down {key}: {got:?}");
                    if got.is_ok() {
                        // the store's own copy may linger in a PR the index read: My Mods reads again
                        self.mine.retain(|e| e.key() != key);
                        self.posted(menu);
                    } else if let Some(m) = menu.store.mine.iter_mut().find(|m| m.key == key) {
                        m.busy = false;
                    }
                    menu.store.note = Some(got.unwrap_or_else(|why| format!("Not taken down: {why}")));
                }
            }
        }
        // The lit tab's previews, each zip's once (B259: an update's new zip is a new picture).
        if menu.screen() == Some(menu::Screen::Store) {
            for i in menu.store.shown() {
                let key = menu.store.cards[i].key.clone();
                if let Some(e) = self.listing.iter().find(|e| e.key() == key)
                    && self.asked.insert(e.meta.sha256.clone())
                {
                    self.store.preview(e);
                }
            }
        }
        (rescan, drawn)
    }
}

/// The listed mod tracks' source games (MD11), which the pick's filters are by.
fn mod_games(args: &Args, dir: &std::path::Path, on: bool, listed: &[(String, String)]) -> Vec<(String, String)> {
    let Some(folder) = mods_folder(args, dir, on) else { return Vec::new() };
    let ids: Vec<String> = listed.iter().map(|(id, _)| id.clone()).collect();
    track_mods::source_games(&folder, &ids)
}

/// The listed mod tracks' categories (MD66), which the pick's second filter is by.
fn mod_categories(args: &Args, dir: &std::path::Path, on: bool, listed: &[(String, String)]) -> Vec<(String, String)> {
    let Some(folder) = mods_folder(args, dir, on) else { return Vec::new() };
    let ids: Vec<String> = listed.iter().map(|(id, _)| id.clone()).collect();
    track_mods::categories(&folder, &ids)
}

/// The mods folder a front end reads, as [`mod_tracks`] says: `--mods`' if it was given, else the
/// one beside the settings in `dir` while the Mods row is `on`.
fn mods_folder(args: &Args, dir: &std::path::Path, on: bool) -> Option<std::path::PathBuf> {
    match (args.mods_asked, on) {
        (true, _) => args.mods.clone(),
        (false, true) => Some(dir.join(track_mods::MODS_DIR)),
        (false, false) => None,
    }
}

/// The listed mod tracks' pictures into the menu's art (P70): each mod's own or the still taken
/// before, and the job that takes the stills still missing, one headless ride's first frame each.
fn mod_pictures(
    art: &mut Art,
    folder: Option<&std::path::Path>,
    listed: &[(String, String)],
) -> Option<std::sync::mpsc::Receiver<(String, Result<game_render::pst::Texture, String>)>> {
    let folder = folder?;
    let ids: Vec<String> = listed.iter().map(|(id, _)| id.clone()).collect();
    let mut log = Vec::new();
    let (have, take) = track_previews::gather(folder, &ids, &mut log);
    for line in log {
        mods_line(line);
    }
    if !have.is_empty() {
        mods_line(format!("mods: pictures of {}", have.iter().map(|(id, _)| id.as_str()).collect::<Vec<_>>().join(", ")));
    }
    for (id, picture) in have {
        art.set_mod_picture(&id, picture);
    }
    if take.is_empty() {
        return None;
    }
    let exe = std::env::current_exe().map_err(|e| println!("mods: no stills of the spawns: {e}")).ok()?;
    println!("mods: taking a still of {} from the spawn", take.join(", "));
    Some(track_previews::still_job(exe, folder.to_path_buf(), take))
}

/// A tape to ride, from the file it is in.
///
/// Two kinds, because a tape of the port and a tape of the original are the same kind of file and the
/// shell should ride either:
///
/// - a `.tape` (anything that is not a `.p2m2`) — the form [`PadTape::to_text`] writes, which is what
///   `--record` leaves behind and what a tape read off a `./kit record` capture of the original is
///   written as;
/// - a `.p2m2` — a human's PCSX2 input recording of the original, read by the ported reader (I4).
///   Which of a tick's two video fields the game actually read is the one thing that file cannot say,
///   so `--phase` says it; `second` is the measured answer for the recording the project has, and
///   that is a fact about that recording rather than about the game.
///
/// Which means `--play a.p2m2 --phase second --record a.tape` converts one into the other, by riding
/// it: the tape written is the pad the port was handed, frame for frame.
/// Why a ride cannot take a change of modifiers from its pause (P98), or `None` when it can. A played
/// tape rides the modifiers it was made on and changes them where it did. Online (`Some(host)`) every
/// machine's ride has to change at the same tick: the host's change goes to all of them with a
/// restart of the session, and they take it there (P100). `Some((host, own_rows))`: a guest changes
/// its own seat's the same way on a ride from the lobby, where each seat has its own (P134), and
/// cannot on one opened to online, which rides the host's for every seat.
fn mods_lock(playing: bool, online: Option<(bool, bool)>) -> Option<String> {
    match (playing, online) {
        (true, _) => Some("A played tape rides its own modifiers: they change where it changed them".into()),
        (_, Some((false, false))) => Some("Online only the host changes the modifiers: every rider takes them at the same moment".into()),
        _ => None,
    }
}

/// Why a ride cannot take a change of Air Wrecks from its pause (P138), or `None` when it can. A
/// played tape switches it where it was switched; online the room's switch, agreed by every machine at
/// the handshake, holds for the ride.
fn air_lock(playing: bool, online: bool) -> Option<String> {
    match (playing, online) {
        (true, _) => Some("A played tape switches Air Wrecks where it was switched".into()),
        (_, true) => Some("Online the room's Air Wrecks holds for the ride".into()),
        _ => None,
    }
}

/// Whether a ride on `ride` (its track mod, `None` on a disc track) can open to online (F6): a disc
/// track can, and a track mod can when the lobby's mods folder `mods` (the settings' Mods row's, which
/// the handshake hashes, `lobby::DiscFiles::track`) finds `track` in the folder the ride was built
/// from, so a joiner's ride is held to the same files and finds them as the lobby's ride does. A world
/// mod (MD8, `world_mod`) cannot: the handshake hashes its home tile's folder only.
fn opens_on_mod(ride: Option<&track_mods::ModTrack>, world_mod: bool, mods: Option<&std::path::Path>, track: &str) -> bool {
    match ride {
        None => true,
        Some(_) if world_mod => false,
        Some(t) => mods.and_then(|d| track_mods::find(d, track).ok()).is_some_and(|found| found.dir == t.dir),
    }
}

/// **The ride takes another set of modifiers, from where it is** (P98): every seat's bike built again
/// from its stock file `stock[i]` on `to` ([`Mods::rebike`](game_sim::modifiers::Mods::rebike)), its
/// biplane retuned off its livery's stock `plane` (P315b) the same way, its cars and helicopter put on `to` off `lot`'s
/// stock files ([`Garage::modify`], P272), and the HUD's mark said again. `was` is the set
/// the ride had. Nothing is moved, stopped or put back. Each plane camera's eye takes `fog`, the
/// scene's ceiling for it, or none if the seat's plane has no ceiling (P136).
fn remodify(
    seats: &mut [Seat],
    rigs: &mut [Rig],
    stock: &[Phy],
    plane: &[Option<phy::Plane>],
    lot: &Lot,
    was: &game_sim::modifiers::Mods,
    to: &game_sim::modifiers::Mods,
    fog: F,
) {
    for (i, seat) in seats.iter_mut().enumerate() {
        if let Some(file) = stock.get(i) {
            to.resim(was, i, file, &mut seat.sim);
        }
        seat.garage.modify(lot, to, i);
        if let (Some(Some(file)), Some(flight)) = (vehicle::own_flier(plane, i), seat.garage.plane.as_mut().and_then(|p| p.flight.as_mut())) {
            to.replane(i, file, flight);
        }
    }
    for (i, rig) in rigs.iter_mut().enumerate() {
        rig.modified = !to.seat_is_original(i);
        if let Some(cam) = &mut rig.plane_camera {
            cam.cam.ceiling = to.plane_eye_ceiling(i, fog);
        }
        if let Some(cam) = &mut rig.heli_camera {
            cam.cam.ceiling = to.plane_eye_ceiling(i, fog);
        }
    }
}

/// The physics editor's knobs from the last ride on the same bike (P387), on this one as it starts:
/// the page keeps them across rides, and with the switch on and nothing holding the bike, the ride
/// rides them from its first tick.
fn physics_carried(
    menu: &mut menu::Menu,
    desk: &mut phy_editor::Editor,
    held: Option<&str>,
    live: &mut bool,
    stock: &mut [Phy],
    seats: &mut [Seat],
    mods: &game_sim::modifiers::Mods,
    curve: &game_sim::camera::CurveTable,
) {
    let p = &menu.physics;
    if p.bike != desk.file_name() || p.knobs.len() != phy_editor::COUNT {
        return;
    }
    for (e, k) in desk.edits.0.iter_mut().zip(&p.knobs) {
        *e = k.pct;
    }
    if menu.settings.physics_editor && held.is_none() && !desk.edits.is_stock() && !stock.is_empty() && !seats.is_empty() {
        stock[0] = desk.phy(curve);
        mods.resim(mods, 0, &stock[0], &mut seats[0].sim);
        *live = true;
        println!("physics editor: {} knobs changed on {}, from the last ride", desk.edits.changed(), desk.file_name());
    }
}

/// The handling mod 1P rides into a lobby (P387a), by id: with the physics editor on, the saved one
/// in `mods` whose knobs the page is on, where the page's bike is the lobby pick's bike set `set`'s
/// file; none otherwise, and the seat rides the disc's file. `kept` holds what it was read off and
/// the answer, so the mods folder is listed again only when one of those changes.
fn physics_pick(menu: &menu::Menu, set: &str, mods: Option<std::path::PathBuf>, kept: &mut (String, Option<String>)) -> Option<String> {
    let p = &menu.physics;
    let file = roster::Set::from_player_word(set).map(|s| phy_editor::file_leaf(&s.file()));
    let on = menu.settings.physics_editor && file.as_deref() == Some(p.bike.as_str()) && p.knobs.len() == phy_editor::COUNT;
    let pcts: Vec<u16> = p.knobs.iter().map(|k| k.pct).collect();
    let look = format!("{on} {mods:?} {} {pcts:?} {:?}", p.bike, p.saved);
    if kept.0 != look {
        let mut edits = phy_editor::Edits::default();
        edits.0.iter_mut().zip(&pcts).for_each(|(e, p)| *e = *p);
        let id = mods.filter(|_| on).and_then(|dir| phy_editor::matching(&dir, &p.bike, &edits)).map(|s| s.id);
        *kept = (look, id);
    }
    kept.1.clone()
}

/// A lobby seat's bike on the handling mod its pick carries (P387a), off this machine's own disc
/// file `bytes` for the seat's bike set, as every machine builds it; `None` rides the file as it is.
fn room_mod_phy(disc: &lobby::DiscFiles, pick: &openmx_net::Pick, bytes: &[u8], curve: &game_sim::camera::CurveTable) -> Result<Option<Phy>, String> {
    let Some(set) = roster::Set::from_player_word(&pick.bike) else { return Ok(None) };
    let phy = phy_editor::seat_phy(disc.mods().as_deref(), &pick.packs, &set.file(), bytes, curve).map_err(|e| format!("{}: {e}", set.word()))?;
    if let Some(id) = phy.as_ref().and(phy_editor::picked(&pick.packs)) {
        println!("{}: the handling mod {id}", set.word());
    }
    Ok(phy)
}

/// A lobby seat's bike on the room's handling (N21), `phy`, though its pick carries a handling mod
/// (P387a): the mod edits the disc's file, which the room's handling is not, so the room's wins on
/// every machine, and the line says the mod is left off.
fn room_handling_over_mod(pick: &openmx_net::Pick, phy: Phy) -> Phy {
    if let Some(id) = phy_editor::picked(&pick.packs) {
        println!("{}: the room's handling, not the handling mod {id}, which edits the disc's file", pick.bike);
    }
    phy
}

/// A frame of the physics editor (P387): what its page asked done — a knob turned or put back, the
/// knobs saved as a handling mod or a saved one's taken — and on a change player 1's bike built again
/// from the knobs and the ride retuned to it where it is ([`game_sim::modifiers::Mods::resim`], as a
/// change of modifiers in the pause is), under the ride's modifiers: the next tick rides it. The page
/// is filled again after. With the switch off nothing is asked and the bike is the file's.
#[allow(clippy::too_many_arguments)]
fn physics_frame(
    menu: &mut menu::Menu,
    desk: &mut phy_editor::Editor,
    held: Option<&str>,
    fill: &mut bool,
    // whether player 1 rides the edits now
    live: &mut bool,
    stock: &mut [Phy],
    seats: &mut [Seat],
    mods: &game_sim::modifiers::Mods,
    curve: &game_sim::camera::CurveTable,
    args: &Args,
) {
    use menu::physics::Ask;
    let on = menu.settings.physics_editor;
    let mut turned = false;
    for ask in menu.take_physics() {
        if held.is_some() || !on {
            break;
        }
        match ask {
            Ask::Turn(i, up) if i < phy_editor::COUNT => {
                let was = desk.edits.0[i];
                desk.edits.step(i, up);
                turned |= desk.edits.0[i] != was;
            }
            Ask::Stock(i) if i < phy_editor::COUNT => {
                turned |= desk.edits.0[i] != phy_editor::STOCK;
                desk.edits.0[i] = phy_editor::STOCK;
            }
            Ask::Turn(..) | Ask::Stock(_) => {}
            Ask::Reset => {
                turned |= !desk.edits.is_stock();
                desk.edits = phy_editor::Edits::default();
            }
            Ask::Save(name) => {
                menu.physics.said = Some(match mods_dir(args) {
                    Some(dir) => match desk.save(&dir, &name) {
                        Ok(folder) => {
                            println!("physics editor: saved {} as {}", desk.file_name(), folder.display());
                            format!("Saved as {name}, handling/{} in the mods folder.", phy_editor::mod_id(&name))
                        }
                        Err(e) => format!("Not saved: {e}"),
                    },
                    None => "Not saved: the mods folder is off (Settings' Mods).".into(),
                });
                *fill = true;
            }
            Ask::Load(at) => {
                let saved = mods_dir(args).map(|dir| phy_editor::listed(&dir, &desk.file_name())).unwrap_or_default();
                if let Some(s) = saved.get(at) {
                    let was = desk.edits.clone();
                    desk.take(s);
                    turned |= desk.edits != was;
                    menu.physics.said = Some(format!("Loaded {}, handling/{} in the mods folder.", s.name, s.id));
                }
            }
        }
    }
    // The switch turned off mid-ride puts the file's own bike back, and on again the edits: with it
    // off the ride is the disc's file, as the editor never was.
    let wanted = on && held.is_none() && !desk.edits.is_stock();
    if (turned || wanted != *live) && !stock.is_empty() && !seats.is_empty() {
        let mut file = desk.clone();
        if !wanted {
            file.edits = phy_editor::Edits::default();
        }
        stock[0] = file.phy(curve);
        mods.resim(mods, 0, &stock[0], &mut seats[0].sim);
        println!("physics editor: {} knobs changed on {}", if wanted { desk.edits.changed() } else { 0 }, desk.file_name());
        *live = wanted;
        *fill = true;
    }
    if std::mem::take(fill) {
        let p = &mut menu.physics;
        p.bike = desk.file_name();
        p.held = held.map(str::to_string);
        p.knobs = phy_editor::knobs()
            .enumerate()
            .map(|(i, k)| menu::physics::Shown { group: k.group, label: k.label, about: k.about, pct: desk.edits.0[i], value: desk.has(i).then(|| desk.value(i)).flatten() })
            .collect();
        p.saved = mods_dir(args).map(|dir| phy_editor::listed(&dir, &p.bike).into_iter().map(|s| s.name).collect()).unwrap_or_default();
    }
}

/// The game modifiers a ride loads with (P55): a lobby ride's are its host's, sent in the room
/// before the start; a `--play` tape's are the ones it was recorded on, so it replays as it rode;
/// otherwise `--modifiers`' or the Settings screen's.
fn ride_modifiers(args: &Args, room: Option<&openmx_net::room::Room>) -> Result<game_sim::modifiers::Mods, String> {
    use game_sim::modifiers::Mods;
    if let Some(room) = room {
        return Mods::parse(&room.modifiers).map_err(|e| format!("the host's modifiers: {e}"));
    }
    if let Some(path) = &args.play {
        let tape = read_tape(path, args.phase)?;
        if !args.modifiers.is_original() && args.modifiers != tape.modifiers {
            println!("modifiers: the tape's own, not --modifiers'");
        }
        return Ok(tape.modifiers);
    }
    Ok(args.modifiers)
}

/// P381: the seed a race's generator starts on, which lays out its grid and dresses its AI riders.
/// The original seeds it off the wall clock, so every race is drawn afresh, and so does a race here,
/// unless it has to be the same ride somewhere else: `--race-seed`'s, a played tape's (the one it
/// recorded, 0 on a tape from before P381, when every race was), an online room's (the host's seed,
/// which every machine has), or 0 on a `--online` ride (whose machines share no seed).
fn race_seed(args: &Args, room: Option<&openmx_net::Room>) -> u32 {
    if let Some(seed) = args.race_seed {
        return seed;
    }
    if let Some(path) = &args.play {
        return read_tape(path, args.phase).ok().and_then(|t| t.race_seed).unwrap_or(0);
    }
    if let Some(room) = room {
        return room.seed;
    }
    if args.online.is_some() {
        return 0;
    }
    let t = clock::SystemTime::now().duration_since(clock::UNIX_EPOCH).unwrap_or_default();
    (t.as_secs() as u32).wrapping_mul(0x9e37_79b9) ^ t.subsec_nanos()
}

fn read_tape(path: &std::path::Path, phase: TickPhase) -> Result<PadTape, String> {
    let named = |e: std::io::Error| format!("{}: {e}", path.display());
    if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("p2m2")) {
        let bytes = std::fs::read(path).map_err(named)?;
        return PadTape::from_p2m2(&bytes, phase).map_err(|e| format!("{}: {e}", path.display()));
    }
    let text = std::fs::read_to_string(path).map_err(named)?;
    PadTape::parse(&text).map_err(|e| format!("{}: {e}", path.display()))
}

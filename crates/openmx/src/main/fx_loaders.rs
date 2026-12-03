/// The member of `MX.PSR` whose name ends that way — archives are named after the track or bike they
/// hold, in a directory this code does not need to know.
/// The track's archive with its `<stem>.toy` swapped for its split-screen twin's, `<stem>_ss.toy`
/// out of `<stem>_ss.res` (V105). A track with no twin on the disc (the supercross and national
/// tracks) is handed back as it was.
fn split_screen_toy(disc: &mut Disc, track: Res, stem: &str) -> Result<Res, String> {
    let Ok(member) = member_ending(disc, &format!("{stem}_ss.res")) else { return Ok(track) };
    let twin = disc.res(&member)?.read_suffix(&format!("{stem}_ss.toy"))?;
    let own = track.find_suffix(&format!("{stem}.toy")).map(|e| e.name.clone()).ok_or(format!("{stem} has no {stem}.toy"))?;
    println!("split screen: {own} read from {member}");
    track.with_member(&own, twin)
}

#[cfg(test)]
mod split_screen_toy {
    //! V105: two views read the `_ss` twin's `.toy`, and a track without a twin keeps its own.
    use super::{Disc, member_ending, split_screen_toy};
    use game_render::animated_toy::Animated;

    #[test]
    fn two_views_read_the_twins_toy() {
        let Ok(mut disc) = Disc::open_configured() else {
            eprintln!("skipped: no disc configured");
            return;
        };
        let open = |disc: &mut Disc, stem: &str| {
            let track = disc.res(&member_ending(disc, &format!("{stem}.res")).unwrap()).unwrap();
            let second = disc.res(&member_ending(disc, &format!("{stem}_2.res")).unwrap()).unwrap();
            (track, second)
        };
        // free09: AnimateWhenNotVisible False on its five windmills, True on free09_ss's.
        for split in [false, true] {
            let (track, second) = open(&mut disc, "free09");
            let track = if split { split_screen_toy(&mut disc, track, "free09").unwrap() } else { track };
            let animated = Animated::load(&mut vec![track, second], "free09");
            let unseen: Vec<bool> = animated.sim.specs.iter().map(|s| s.unseen).collect();
            assert_eq!(unseen, [split; 5], "free09's windmills, split {split}");
        }
        // free11: its first three cars' TimeScale, 0.3 alone and 0.5, 0.5, 0.2 in split screen, each
        // the float at or just below the text, as the reader truncates.
        for (split, want) in [(false, [0.29999998, 0.29999998, 0.29999998]), (true, [0.5, 0.5, 0.19999999])] {
            let (track, _) = open(&mut disc, "free11");
            let track = if split { split_screen_toy(&mut disc, track, "free11").unwrap() } else { track };
            let text = game_render::ini::text(&track.read_suffix("free11.toy").unwrap());
            let scales: Vec<f32> = game_render::toy::cars(&text).iter().take(3).map(|c| c.time_scale).collect();
            assert_eq!(scales, want, "free11's cars, split {split}");
        }
        // sx01 has no twin on the disc: its own file, unchanged.
        let (track, _) = open(&mut disc, "sx01");
        let own = track.read_suffix("sx01.toy").unwrap();
        assert_eq!(split_screen_toy(&mut disc, track, "sx01").unwrap().read_suffix("sx01.toy").unwrap(), own);
    }
}

fn member_ending(disc: &Disc, suffix: &str) -> Result<String, String> {
    let want = suffix.to_ascii_lowercase();
    // The shortest match, because the menus keep their own copy of a bike one directory deeper and
    // that copy holds the spinning showroom model rather than the one a race uses.
    disc.entries()
        .iter()
        .filter(|e| e.name.to_ascii_lowercase().ends_with(&want))
        .min_by_key(|e| e.name.len())
        .map(|e| e.name.clone())
        .ok_or_else(|| format!("MX.PSR has no member ending in {suffix}"))
}

/// The biplane (V21), loaded for a moment of it: the model, its two prop cones and their textures
/// from `machine.res`, which is the one archive that has the textures. Says which emitters the plane
/// would attach — the list is in the track's second archive — and that none are drawn.
fn load_biplane(
    disc: &mut Disc,
    archives: &[Res],
    assets: &mut Assets,
    livery: usize,
) -> Result<Biplane, String> {
    let machine = [disc.res(&member_ending(disc, biplane::ARCHIVE)?)?];
    let plane = Biplane::load(assets, &machine, livery)
        .ok_or("biplane: no archive has the plane's model")?;
    let seat = plane.anchors.iter().filter(|a| a.is_some()).count();
    println!(
        "biplane: {} with {} prop, {seat} of 4 seat anchors",
        plane.model,
        if plane.prop.is_some() { "a" } else { "no" }
    );
    let list = archives.iter().find_map(|a| a.read_suffix(biplane::PARTICLES).ok());
    match list {
        Some(bytes) => {
            for e in biplane::emitters(&ini::text(&bytes)) {
                let on = e.node.as_deref().unwrap_or("its collision model");
                println!("  emitter {} ({}) on {on}: not in a moment, the ride emits it (P58)", e.emitter, e.name);
            }
        }
        None => println!("  no {} in these archives", biplane::PARTICLES),
    }
    Ok(plane)
}

/// The plane's particles (P58): the emitter list out of the track's archives and each `.emt` it names
/// beside it, the track's particle sheet (`particle\<track>particles.prt` and its texture), and where
/// each entry's node is on the plane. Says what it found, and what it skips. A plane off a flier pack
/// with a list of its own (MD108, `pack`) throws the pack's ([`pack_fx_read`]).
fn load_plane_fx(
    archives: &[Res],
    kit: Option<&Res>,
    track: &str,
    drawn: &Biplane,
    assets: &Assets,
    pack: Option<&vehicle::PackFlier>,
) -> Result<(particles::PlaneFx, Vec<(String, M4)>, game_render::pst::Texture), String> {
    // The track's own archives first, then the plane's kit's where the track has none of its files (P113).
    let track_read = |name: &str| archives.iter().chain(kit).find_map(|a| a.read_suffix(&format!("\\{name}")).ok());
    let (read, list) = pack_fx_read(pack, track_read, biplane::PARTICLES, "biplane");
    let list = list.ok_or(format!("no {}", biplane::PARTICLES))?;
    let sheet = read(&particles::sheet(track)).ok_or(format!("no {}", particles::sheet(track)))?;
    let texture = read(&particles::sheet_texture(track)).ok_or(format!("no {}", particles::sheet_texture(track)))?;
    let texture = game_render::pst::Texture::parse(&texture)?;
    let atlas = particles::Atlas::parse(&ini::text(&sheet), texture.width, texture.height);
    let fx = particles::PlaneFx::new(&biplane::emitters(&ini::text(&list)), atlas, read);
    let mut binds: Vec<(String, M4)> = Vec::new();
    for e in &fx.entries {
        match e.node.as_deref() {
            Some(name) => match drawn.node(assets, name) {
                Some(m) if !binds.iter().any(|(n, _)| n.eq_ignore_ascii_case(name)) => binds.push((name.to_string(), m)),
                Some(_) => {}
                None => println!("biplane: particles: {} rides {name}, which the model does not have", e.name),
            },
            None => {}
        }
        println!("biplane: particles: {} ({:?}) from {:?}", e.name, e.kind, e.emt.group);
    }
    for (name, why) in &fx.skipped {
        println!("biplane: particles: {name} ({why}) not ported");
    }
    Ok((fx, binds, texture))
}

/// A flier's particle files (MD108): where it flies off a pack whose manifest names a list of its own
/// (`fliers.<kind>.particles`), that list and each `.emt` it names out of the pack, else out of
/// `track` (`track` reads `\<name>` off the track's archives). The zone table and the particle sheet
/// stay the track's: the zones are the surfaces of the world ridden, MX Unleashed's, and the sheet is
/// the track's own. `stock` is the disc's list's name, `word` the kind for the line it says. The
/// reader, and the list's bytes.
fn pack_fx_read<'a>(
    pack: Option<&'a vehicle::PackFlier>,
    track: impl Fn(&str) -> Option<Vec<u8>> + 'a,
    stock: &str,
    word: &str,
) -> (impl Fn(&str) -> Option<Vec<u8>> + 'a, Option<Vec<u8>>) {
    let pack = pack.filter(|f| !f.particles.is_empty());
    let own_list = pack.and_then(|f| f.read(&f.particles).map(|b| (f, b)));
    match (&own_list, pack) {
        (Some((f, _)), _) => println!("{word}: particles: {}'s own {}", f.id, f.particles),
        (None, Some(f)) => println!("{word}: particles: {} lacks its {}; the track's {stock}", f.id, f.particles),
        (None, None) => {}
    }
    let own = own_list.as_ref().map(|(f, _)| *f);
    let list = match own_list {
        Some((_, b)) => Some(b),
        None => track(stock),
    };
    let read = move |name: &str| {
        let from_pack = own.filter(|_| !name.eq_ignore_ascii_case(particles::ZONES)).and_then(|f| f.files.read_suffix(&format!("\\{name}")).ok());
        from_pack.or_else(|| track(name))
    };
    (read, list)
}

/// What the plane's particles read off it this frame (P58): its emitters' nodes where the plane is,
/// its throttle, airspeed and wreck, and its collision object's contacts (P63, S48's search: the
/// wreck's dust and chunks). Its three
/// tires as the tire dust reads them (P60): the ground under the bottom of the tire, the held
/// contact (only ever cleared, so never an object), the strut's compression and the surface under it.
fn plane_fx_frame(plane: &Plane, binds: &[(String, M4)]) -> particles::PlaneFrame {
    let at = plane_at(plane);
    let (throttle, airspeed) = plane.gauges().map_or((0.0, 0.0), |(t, a)| (t.0, a.0));
    let mut frame = particles::PlaneFrame {
        nodes: binds.iter().map(|(n, m)| (n.clone(), m.mul(at))).collect(),
        throttle,
        airspeed,
        wrecked: plane.prop_angle().is_none(),
        vel: vector(plane.vel),
        tires: plane.flight.as_ref().map_or_else(Vec::new, |f| {
            f.tires
                .iter()
                .map(|t| particles::TireFrame { ground: t.below, object: t.held, compression: t.compression.0, zone: t.surface, ..Default::default() })
                .collect()
        }),
        ..Default::default()
    };
    // Its collision object's contacts (P63), which the wreck's dust and chunks come off.
    if let Some(f) = &plane.flight {
        frame.touch(&f.record, f.collider.relative);
    }
    frame
}

/// The Kiowa's particles (V114): `helicopterparticles.dat` out of the track's archives (a `_ss`
/// track's own copy, or the freeride one in its second archive) and each `.emt` it names, the
/// track's particle sheet, and where each entry's node is on the helicopter's model. Says what it
/// found, and what it skips.
fn load_heli_fx(
    archives: &[Res],
    track: &str,
    drawn: &Kiowa,
    assets: &Assets,
    pack: Option<&vehicle::PackFlier>,
) -> Result<(particles::PlaneFx, Vec<(String, M4)>, game_render::pst::Texture), String> {
    let track_read = |name: &str| archives.iter().find_map(|a| a.read_suffix(&format!("\\{name}")).ok());
    let (read, list) = pack_fx_read(pack, track_read, particles::KIOWA_PARTICLES, "kiowa");
    let list = list.ok_or(format!("no {}", particles::KIOWA_PARTICLES))?;
    let sheet = read(&particles::sheet(track)).ok_or(format!("no {}", particles::sheet(track)))?;
    let texture = read(&particles::sheet_texture(track)).ok_or(format!("no {}", particles::sheet_texture(track)))?;
    let texture = game_render::pst::Texture::parse(&texture)?;
    let atlas = particles::Atlas::parse(&ini::text(&sheet), texture.width, texture.height);
    let fx = particles::PlaneFx::new(&biplane::emitters(&ini::text(&list)), atlas, read);
    let model = assets.models.get(&drawn.model).map(|l| &l.model);
    let mut binds: Vec<(String, M4)> = Vec::new();
    for e in &fx.entries {
        if let Some(name) = e.node.as_deref() {
            let at = model.and_then(|m| m.nodes.iter().position(|n| n.name.eq_ignore_ascii_case(name)).map(|i| m.world(i)));
            match at {
                Some(m) if !binds.iter().any(|(n, _)| n.eq_ignore_ascii_case(name)) => binds.push((name.to_string(), m)),
                Some(_) => {}
                None => println!("kiowa: particles: {} rides {name}, which the model does not have", e.name),
            }
        }
        println!("kiowa: particles: {} ({:?}) from {:?}", e.name, e.kind, e.emt.group);
    }
    for (name, why) in &fx.skipped {
        println!("kiowa: particles: {name} ({why}) not ported");
    }
    Ok((fx, binds, texture))
}

/// A car's particles (S248): its list ([`particles::car_list`]) out of the track's archives (a
/// freeride track's second one) and each `.emt` it names, the track's particle sheet, and where each
/// entry's node is on the car's model (`drawn`), all on its root. Says what it found, and what it
/// skips: the tire tracks, which are not particles.
fn load_car_fx(
    archives: &[Res],
    track: &str,
    machine: Machine,
    drawn: Option<&game_render::car::Car>,
    assets: &Assets,
) -> Result<(particles::PlaneFx, Vec<(String, M4)>, game_render::pst::Texture), String> {
    let read = |name: &str| archives.iter().find_map(|a| a.read_suffix(&format!("\\{name}")).ok());
    let name = particles::car_list(machine.dir()).ok_or("no list for it")?;
    let list = read(name).ok_or(format!("no {name}"))?;
    let sheet = read(&particles::sheet(track)).ok_or(format!("no {}", particles::sheet(track)))?;
    let texture = read(&particles::sheet_texture(track)).ok_or(format!("no {}", particles::sheet_texture(track)))?;
    let texture = game_render::pst::Texture::parse(&texture)?;
    let atlas = particles::Atlas::parse(&ini::text(&sheet), texture.width, texture.height);
    let fx = particles::PlaneFx::new(&biplane::emitters(&ini::text(&list)), atlas, read);
    let model = drawn.and_then(|d| assets.models.get(&d.model)).map(|l| &l.model);
    let dir = machine.dir();
    let mut binds: Vec<(String, M4)> = Vec::new();
    for e in &fx.entries {
        if let Some(name) = e.node.as_deref() {
            let at = model.and_then(|m| m.nodes.iter().position(|n| n.name.eq_ignore_ascii_case(name)).map(|i| m.world(i)));
            match at {
                Some(m) if !binds.iter().any(|(n, _)| n.eq_ignore_ascii_case(name)) => binds.push((name.to_string(), m)),
                Some(_) => {}
                None => println!("car: {dir}: particles: {} rides {name}, which the model does not have", e.name),
            }
        }
    }
    // The `TireTrack` entries are not emitters: the tire tracks lay them (S269).
    let (laid, skipped): (Vec<_>, Vec<_>) = fx.skipped.iter().partition(|(_, why)| why.eq_ignore_ascii_case("TireTrack"));
    let names = |l: &[&(String, String)]| l.iter().map(|(n, _)| n.as_str()).collect::<Vec<_>>().join(", ");
    println!(
        "car: {dir}: particles: {} entries off {name}; {} laid by the tire tracks ({}); {} not run ({})",
        fx.entries.len(),
        laid.len(),
        names(&laid),
        skipped.len(),
        names(&skipped)
    );
    Ok((fx, binds, texture))
}

/// What the Kiowa's particles read off it this frame (V114): its nodes where the measure's matrix
/// puts the model, the wreck, the body's velocity, and the body's contacts. The shell's ground
/// stand-in for its collision record ([`vehicle::KiowaRide::skids`]) touches at one point, under the
/// skids; the thrown blades are not bodies here, so their models (1 to 4) touch nothing.
fn heli_fx_frame(heli: &vehicle::KiowaRide, binds: &[(String, M4)]) -> particles::PlaneFrame {
    let Some(m) = heli.matrix() else { return particles::PlaneFrame::default() };
    let Some(h) = heli.flown.as_ref() else { return particles::PlaneFrame::default() };
    let row = |r: Vf, w: f32| [r.x(), r.y(), r.z(), w];
    let at = M4([row(m.0[0], 0.0), row(m.0[1], 0.0), row(m.0[2], 0.0), row(m.0[3], 1.0)]);
    let vel = vector(h.ride.body.velocity);
    particles::PlaneFrame {
        nodes: binds.iter().map(|(n, b)| (n.clone(), b.mul(at))).collect(),
        wrecked: h.ride.crash.reason != 0,
        vel,
        airspeed: h.ride.measure.speed.0,
        ground_contacts: heli.skids().filter(|_| h.touching()).map(|p| vec![vector(p)]).unwrap_or_default(),
        contact_vel: Some(vel),
        ..Default::default()
    }
}

/// The ground under a point for the plane's particles (P60): its height and its surface, from the
/// ride's own terrain query. `None` off the terrain, where the query answers its no-ground depth.
fn plane_fx_ground(place: &mut impl sim_world::World, at: V3) -> Option<(f32, u8)> {
    let p = Vf::new(at.x, at.y, at.z, 1.0);
    let (on, _) = place.ground(p);
    (on.y() > -1.0e5).then(|| (on.y(), place.surface(on)))
}

/// The bike's particles (P74): the track's emitter list (`tracks\<track>\mxparticles.dat`) and each
/// `.emt` it names, out of the track's archives, and the track's particle sheet. Every seat is a
/// player's, so every seat rides the player's list and not `mxaiparticles.dat`. Says what it found.
fn load_bike_fx(archives: &[Res], track: &str) -> Result<(particles::PlaneFx, game_render::pst::Texture), String> {
    let read = |name: &str| archives.iter().find_map(|a| a.read_suffix(&format!("\\{name}")).ok());
    let list = read(particles::BIKE_PARTICLES).ok_or(format!("no {}", particles::BIKE_PARTICLES))?;
    let sheet = read(&particles::sheet(track)).ok_or(format!("no {}", particles::sheet(track)))?;
    let texture = read(&particles::sheet_texture(track)).ok_or(format!("no {}", particles::sheet_texture(track)))?;
    let texture = game_render::pst::Texture::parse(&texture)?;
    let atlas = particles::Atlas::parse(&ini::text(&sheet), texture.width, texture.height);
    let fx = particles::PlaneFx::new(&biplane::emitters(&ini::text(&list)), atlas, read);
    for e in &fx.entries {
        println!("bike: particles: {} ({:?}) from {:?}", e.name, e.kind, e.emt.group);
    }
    for (name, why) in &fx.skipped {
        // The `TireTrack` entries are not emitters: `tire_tracks.rs` lays them (V40, P151).
        let how = if why.eq_ignore_ascii_case("TireTrack") { "laid by the tire tracks" } else { "not ported" };
        println!("bike: particles: {name} ({why}) {how}");
    }
    Ok((fx, texture))
}

/// How the rain's streaks are tinted (V73): matched by eye against the original's nat01.
const RAIN_TINT: [f32; 4] = [1.0, 1.0, 1.0, 1.0];

/// The track's weather box (V73), its triggers and its material's texture, out of the track's
/// archives. Says what it found; `None` for a track with none.
fn load_rain(archives: &[Res], track: &str) -> Option<(weather::Rain, game_render::pst::Texture)> {
    let read = |name: &str| archives.iter().find_map(|a| a.read_suffix(&format!("\\{name}")).ok());
    let toy = ini::text(&read(&format!("{track}.toy"))?);
    let weather = weather::boxes(&toy).into_iter().find(|b| b.rain)?;
    let texture = match read(&format!("{}.pst", weather.material)).map(|t| game_render::pst::Texture::parse(&t)) {
        Some(Ok(t)) => t,
        Some(Err(why)) => {
            println!("track: no rain: {}.pst: {why}", weather.material);
            return None;
        }
        None => {
            println!("track: no rain: no {}.pst", weather.material);
            return None;
        }
    };
    let rain = weather::Rain::new(weather, weather::triggers(&toy));
    println!("track: rain: {} ({} packets, density {})", rain.weather.name, rain.packets.len(), rain.density);
    for (t, actions, ..) in &rain.triggers {
        println!("track: rain: trigger {} ({} actions, {}%)", t.name, actions.len(), t.percent);
    }
    Some((rain, texture))
}

/// The track's own emitters (V45): the `.toy`'s list, each `.emt` it names, and the track's sheet,
/// out of the track's archives. Says what it runs and what it leaves out.
fn load_track_fx(archives: &[Res], track: &str) -> Result<(particles::TrackFx, game_render::pst::Texture), String> {
    let read = |name: &str| archives.iter().find_map(|a| a.read_suffix(&format!("\\{name}")).ok());
    let toy = read(&format!("{track}.toy")).ok_or(format!("no {track}.toy"))?;
    let list = game_render::toy::emitters(&ini::text(&toy));
    if list.is_empty() {
        return Err(format!("{track}.toy has none"));
    }
    let sheet = read(&particles::sheet(track)).ok_or(format!("no {}", particles::sheet(track)))?;
    let texture = read(&particles::sheet_texture(track)).ok_or(format!("no {}", particles::sheet_texture(track)))?;
    let texture = game_render::pst::Texture::parse(&texture)?;
    let atlas = particles::Atlas::parse(&ini::text(&sheet), texture.width, texture.height);
    let fx = particles::TrackFx::new(&list, atlas, read).with_triggers(game_render::toy::particle_triggers(&ini::text(&toy)));
    for t in &fx.triggers {
        println!("track: particles: trigger {} ({} actions, {}%)", t.trigger.name, t.trigger.actions.len(), t.trigger.percent);
    }
    for e in &fx.fx.entries {
        println!("track: particles: {} ({}) from {:?}", e.name, e.node.as_deref().unwrap_or(""), e.emt.group);
    }
    for (name, why) in &fx.skipped {
        println!("track: particles: {name} ({why}) not run");
    }
    Ok((fx, texture))
}

/// What of a rider strikes a creature trigger (V75), and the track's fx and rain triggers (V103):
/// the bike's body rays at its chassis, as the original's collision pass meets the trigger's box (a
/// probe, struck down its tree and exit-tested by its root box since V104); a bike with no
/// collision files is its rider's position.
fn creature_rays(r: &game_sim::rider::Rider) -> game_render::creature::Actor<'_> {
    let Some(col) = r.bike_col.as_deref() else {
        let p = r.ride.position();
        return game_render::creature::Actor::Rays(game_render::creature::Rays::at(V3 { x: p.x(), y: p.y(), z: p.z() }));
    };
    game_render::creature::Actor::Probe(col.probe(r.ride.transform().0))
}

/// A track toy's node in the world (V71): the animated toy named `toy`'s joint named `node` at its
/// clip's last tick, on its place. `None` where the toy or the node is not there.
fn toy_node(animated: &game_render::animated_toy::Animated, sim: &game_sim::toys::Toys, toy: &str, node: &str) -> Option<M4> {
    use game_render::animated_toy::{palette, place};
    if sim.specs.len() != animated.names.len() {
        return None;
    }
    let k = animated.names.iter().position(|n| n.eq_ignore_ascii_case(toy))?;
    let j = animated.bones[k].iter().position(|b| b.eq_ignore_ascii_case(node))?;
    Some(palette(sim, k, 1.0).get(j)?.mul(place(sim, k)))
}

/// The track's sun flares (V72), each with its picture, out of the track's archives. Says what it
/// draws and what it cannot.
fn load_sun_flares(archives: &[Res], track: &str) -> Vec<(game_render::sun_flare::SunFlare, game_render::pst::Texture)> {
    let read = |name: &str| archives.iter().find_map(|a| a.read_suffix(&format!("\\{name}")).ok());
    let Some(toy) = read(&format!("{track}.toy")) else {
        println!("track: no sun flares: no {track}.toy");
        return Vec::new();
    };
    let flares = game_render::sun_flare::flares(&ini::text(&toy));
    if flares.is_empty() {
        println!("track: no sun flares");
    }
    flares
        .into_iter()
        .filter_map(|flare| {
            let name = format!("{}.pst", flare.texture.to_ascii_lowercase());
            match read(&name).map(|d| game_render::pst::Texture::parse(&d)) {
                Some(Ok(picture)) => {
                    println!("track: sun flare: {} ({} px at {})", flare.texture, flare.screen_size, flare.alpha);
                    Some((flare, picture))
                }
                _ => {
                    println!("track: sun flare: {} has no picture, not drawn", flare.texture);
                    None
                }
            }
        })
        .collect()
}

/// What the bike's particles read off one rider this frame (P74), as the original's manager reads
/// the bike's snapshot: each entry's node where it is — the chassis' (the tires' particle nodes) or
/// a part's (the exhaust pipe's), on the bike's place — the throttle, the clutch and the chassis'
/// speed, the wreck, the two tires (front, rear: `AttachedToTire`'s 0 and 1) with their ground and
/// object contacts, surface, spin and side force; while down, the wreck body's contacts and their
/// relative velocity; and the
/// rider's collision spheres, the ragdoll's while down and the riding body's while up (P152), each with
/// the surface its own ground query last wrote (P186).
fn bike_fx_frame(fx: &particles::PlaneFx, rider: &Rider, rig: &Rig, assets: &Assets) -> particles::PlaneFrame {
    let ride = &rider.ride;
    let bike_at = match &rider.crash {
        Some(crash) => chassis_wrecked(crash),
        None => chassis_at(ride),
    };
    let chassis_node = |name: &str| -> Option<M4> {
        rig.chassis.as_ref().and_then(|c| c.node(name)).or_else(|| {
            let model = &assets.models.get(CHASSIS)?.model;
            let i = model.nodes.iter().position(|n| n.name.eq_ignore_ascii_case(name))?;
            Some(model.world(i))
        })
    };
    let mut nodes: Vec<(String, M4)> = Vec::new();
    for name in fx.entries.iter().filter_map(|e| e.node.as_deref()) {
        if nodes.iter().any(|(n, _)| n.eq_ignore_ascii_case(name)) {
            continue;
        }
        let part_node = || {
            rig.parts.iter().find_map(|part| {
                let model = &assets.models.get(part.model.as_str())?.model;
                let i = model.nodes.iter().position(|n| n.name.eq_ignore_ascii_case(name))?;
                Some(model.world(i).mul(chassis_node(&part.placement).unwrap_or(M4::IDENTITY)))
            })
        };
        if let Some(m) = chassis_node(name).or_else(part_node) {
            nodes.push((name.to_string(), m.mul(bike_at)));
        }
    }
    let tire = |w: &game_sim::ride::Wheel| particles::TireFrame {
        ground: w.w.ray_hit != 0,
        object: w.w.swept_contact != 0,
        zone: w.surface,
        spinning: w.slip.spinning,
        side: w.side_per_load.0,
        ..Default::default()
    };
    let mut frame = particles::PlaneFrame {
        nodes,
        throttle: ride.held.gas.0,
        airspeed: ride.chassis.speed.0,
        clutch: ride.mv.clutch_in.0,
        wrecked: rider.crash.is_some(),
        vel: vector(ride.chassis.vel),
        tires: vec![tire(&ride.front), tire(&ride.rear)],
        ..Default::default()
    };
    // While down, the wreck bike's collision object's contacts, which its `CollisionModel` entries'
    // points spread along the object's relative velocity at its last resolved contact (P156), as the
    // plane's do (P63); the body's velocity stays the frame's for everything else.
    if let Some(crash) = &rider.crash {
        frame.vel = vector(crash.bike.body.velocity);
        frame.touch(&crash.bike.record, crash.bike.collider.relative);
    }
    // The rider's bone collisions, in the kit's order (the entries' mask bits): the wreck's ragdoll
    // while down, and while up the riding body's (P152), whose feet (collisions 0 and 1) raise Foot
    // Dust when they touch the ground. The riding body runs only where the shell hands it the grips.
    match (&rider.ragdoll, rider.riding.as_deref(), &rider.ragdoll_kit) {
        (Some(down), _, Some(kit)) => frame.constraints = constraint_frames(&down.contacts, &down.ragdoll, kit),
        (None, Some(riding), Some(kit)) => frame.constraints = constraint_frames(&riding.actor.contacts, &riding.actor.ragdoll, kit),
        _ => {}
    }
    frame
}

/// The rider's bone collisions as the ParticleCollisionConstraint entries read them (P74, P152): each
/// one's ground and scene flags (the manager sets the two on their own, so a sphere on both is an
/// object contact too, which every rider entry's Disable turns off), the point it was pushed from,
/// its bone's velocity, and the surface byte its own ground query last wrote (P186), which the
/// The contacts each of a racer's collision entries drew at in the Sim's dust (S420a), as
/// [`particles::PlaneFrame::sim_hits`] reads them: a bone collision entry's from the Sim's balls
/// ([`game_sim::dust::FEED_BONES`]' order) to the shell's spheres (the ragdoll kit's, which
/// [`constraint_frames`] keeps) by bone; a collision model's as they are, by the object's contacts.
fn sim_contact_hits(fx: &particles::PlaneFx, dust: &game_sim::dust::RiderDust, rider: &Rider) -> Vec<u32> {
    let spheres = rider.ragdoll_kit.as_ref().map_or(&[][..], |k| &k.spheres[..]);
    fx.entries
        .iter()
        .zip(&dust.hits)
        .map(|(e, &hits)| match e.kind {
            particles::Kind::Constraint { .. } => spheres
                .iter()
                .take(32)
                .enumerate()
                .filter(|(_, s)| game_sim::dust::FEED_BONES.iter().position(|&b| b == s.bone).is_some_and(|k| hits >> k & 1 != 0))
                .fold(0, |m, (i, _)| m | 1 << i),
            _ => hits,
        })
        .collect()
}

/// The rider's bone collisions as the ParticleCollisionConstraint entries read them (P74, P152): each
/// one's ground and scene flags (the manager sets the two on their own, so a sphere on both is an
/// object contact too, which every rider entry's Disable turns off), the point it was pushed from,
/// its bone's velocity, and the surface byte its own ground query last wrote (P186), which the
/// original's entries read as the sphere's zone.
fn constraint_frames(
    contacts: &[game_sim::ragdoll_contact::Contact],
    ragdoll: &game_sim::ragdoll::Ragdoll,
    kit: &game_sim::ragdoll_ride::Kit,
) -> Vec<particles::ConstraintFrame> {
    contacts
        .iter()
        .zip(&kit.spheres)
        .map(|(c, sphere)| {
            particles::ConstraintFrame {
                ground: c.ground,
                object: c.scene,
                at: vector(c.point),
                vel: ragdoll.bones.get(sphere.bone).map_or(V3::default(), |b| vector(b.body.velocity)),
                zone: c.surface,
            }
        })
        .collect()
}

/// The bike's tire tracks off the archives (V40): the `TireTrack` entries of the track's
/// `mxparticles.dat`, their zones, and their material's texture. Says what it found.
fn load_tire_tracks(archives: &[Res]) -> Option<(Vec<tire_tracks::Params>, game_render::pst::Texture)> {
    let read = |name: &str| archives.iter().find_map(|a| a.read_suffix(&format!("\\{name}")).ok());
    let Some(list) = read(tire_tracks::LIST) else {
        println!("tire tracks: no {}", tire_tracks::LIST);
        return None;
    };
    let zones = read(tire_tracks::ZONES).map(|z| ini::text(&z));
    let list = tire_tracks::list(&ini::text(&list), zones.as_deref());
    let material = list.first()?.material.clone();
    // The tread sits at the archive's root (`bike\tex\`), so its name is its whole path.
    let name = format!("bike\\tex\\{material}.pst");
    let texture = match archives.iter().find_map(|a| a.read_suffix(&name).ok()).map(|b| game_render::pst::Texture::parse(&b).map(|t| game_render::replace::swap_file(t, &b))) {
        Some(Ok(t)) => t,
        _ => {
            println!("tire tracks: no {name}");
            return None;
        }
    };
    for p in &list {
        println!("tire tracks: {} on tire {}, {} strips, {}", p.name, p.tire, p.strips, p.material);
    }
    Some((list, texture))
}

/// A seat's bike as its tracks read it after the tick (V40): each wheel where its suspension meets
/// the ground, that ground's normal, its two contacts, its compression, its spin and its surface; the
/// chassis' speed and the wreck.
fn tire_bike(seat: &Seat) -> tire_tracks::Bike {
    let r = &seat.sim.rider;
    let tire = |w: &ride::Wheel| tire_tracks::Tire {
        at: vector(w.w.load_point),
        normal: vector(w.w.contact_normal),
        ground: w.w.ray_hit != 0,
        object: w.w.swept_contact != 0,
        compression: w.w.compression.0,
        spinning: w.slip.spinning,
        zone: w.surface,
    };
    tire_tracks::Bike { tires: vec![tire(&r.ride.front), tire(&r.ride.rear)], speed: r.ride.chassis.speed.0, wrecking: r.crash.is_some() }
}

/// A tick of every seat's tracks whose bike rode it: on its bike, not frozen, paused or waiting. A seat
/// that joined gets its own strips; one in a machine keeps the marks it left.
/// A seat whose Sim lays its own rows (a race's, V135) has them laid instead, its first player's into
/// its strips and its other players' (the AI riders) into `bots`'.
fn step_tire_marks(marks: &mut Vec<tire_tracks::Tracks>, bots: &mut Vec<tire_tracks::Tracks>, list: &[tire_tracks::Params], seats: &[Seat]) {
    while marks.len() < seats.len() {
        marks.push(tire_tracks::Tracks::new(list, marks.len() as u32 + 1));
    }
    let mut bot = 0;
    for (seat, m) in seats.iter().zip(marks.iter_mut()) {
        if let Some(sim) = seat.sim.tracks.as_deref() {
            let tick = seat.sim.ticks;
            for (i, rider) in sim.riders.iter().enumerate() {
                if i == 0 {
                    m.lay_sim(rider, tick);
                    continue;
                }
                if bots.len() <= bot {
                    bots.push(tire_tracks::Tracks::new(list, 0));
                }
                bots[bot].lay_sim(rider, tick);
                bot += 1;
            }
        } else if seat.riding && !seat.paused && !seat.waiting && seat.garage.up == Kind::Bike {
            m.step(&tire_bike(seat));
        }
    }
}

/// The cars' tire tracks off the archives (S269): the `TireTrack` entries of each car's list
/// ([`particles::car_list`]), four a car, one an `AttachedToTire` of 0 to 3, with `mxparticlezones.dat`'s
/// zones. They are the bike's `ttrack`, drawn with its tread. Says what it found.
fn load_car_tire_tracks(archives: &[Res], cars: &[vehicle::CarRide]) -> Vec<(Machine, Vec<tire_tracks::Params>)> {
    let read = |name: &str| archives.iter().find_map(|a| a.read_suffix(&format!("\\{name}")).ok());
    let zones = read(tire_tracks::ZONES).map(|z| ini::text(&z));
    let mut out: Vec<(Machine, Vec<tire_tracks::Params>)> = Vec::new();
    for car in cars {
        if out.iter().any(|(m, _)| *m == car.machine) {
            continue;
        }
        let Some(list) = particles::car_list(car.machine.dir()).and_then(|name| read(name)) else { continue };
        let list = tire_tracks::list(&ini::text(&list), zones.as_deref());
        let tires: Vec<String> = list.iter().map(|p| p.tire.to_string()).collect();
        println!("car: {}: tire tracks: {} on tires {}", car.machine.dir(), list.len(), tires.join(", "));
        out.push((car.machine, list));
    }
    out
}

/// A tick of the tracks of the car each seat drives (S269), as [`step_tire_marks`] steps the bike's:
/// riding, not paused or waiting. A seat's other cars' marks stay where they were left.
fn step_car_tire_marks(marks: &mut Vec<Vec<tire_tracks::Tracks>>, lists: &[(Machine, Vec<tire_tracks::Params>)], seats: &[Seat]) {
    while marks.len() < seats.len() {
        // Seeded past the bikes' (a seat's number), so no car's noise is a bike's.
        let p = marks.len() as u32;
        marks.push(lists.iter().enumerate().map(|(k, (_, list))| tire_tracks::Tracks::new(list, 0x100 + p * 8 + k as u32)).collect());
    }
    for (seat, m) in seats.iter().zip(marks.iter_mut()) {
        if !seat.riding || seat.paused || seat.waiting {
            continue;
        }
        let Some(car) = seat.garage.car_up() else { continue };
        let Some(driven) = car.driven.as_ref() else { continue };
        if let Some(k) = lists.iter().position(|(machine, _)| *machine == car.machine) {
            m[k].step(&tire_tracks::Bike::car(driven));
        }
    }
}

/// Every seat's tracks as one glow, cut from glow texture `texture`.
fn tire_mark_glow(marks: &[tire_tracks::Tracks], texture: usize) -> game_render::glow::Glow {
    let mut all = game_render::glow::Glow { texture, additive: false, tris: Vec::new() };
    for m in marks {
        all.tris.extend(m.glows(texture).tris);
    }
    all
}

/// The plane's particles as the GPU draws them.
fn plane_sprites(fx: &particles::PlaneFx, by: f32) -> Vec<game_render::gpu::Particle> {
    fx.drawn_at(by)
        .iter()
        .map(|d| game_render::gpu::Particle { at: [d.at.x, d.at.y, d.at.z], size: d.size, uv: d.uv, alpha: d.alpha, _pad: [0.0; 3] })
        .collect()
}

/// How far between its last two ticks seat `p`'s particles are drawn (P162): the picture's blend, as
/// its bike is, and the last tick where the seat's picture cuts this frame.
fn fx_blend(blend: f32, cut: &[bool], p: usize) -> f32 {
    if cut.get(p).copied().unwrap_or(true) { 1.0 } else { blend }
}

/// The plane's particles as the software path draws them (P62).
fn plane_particles(fx: &particles::PlaneFx, by: f32) -> Vec<game_render::particle::Particle> {
    fx.drawn_at(by)
        .iter()
        .map(|d| game_render::particle::Particle { at: [d.at.x, d.at.y, d.at.z], size: d.size, uv: d.uv, alpha: d.alpha })
        .collect()
}

/// This frame's particles into `r`, the sheet first if it has not been uploaded yet.
fn set_plane_sprites(r: &mut Renderer, sheet: &mut Option<game_render::pst::Texture>, sprites: &[game_render::gpu::Particle]) {
    if let Some(sheet) = sheet.take() {
        r.set_sprite_sheet(&sheet);
    }
    r.set_sprites(sprites);
}

/// This frame's portals into `r` (V51), their pictures first if they have not been uploaded yet.
fn set_glows(r: &mut Renderer, textures: &mut Option<Vec<game_render::pst::Texture>>, glows: &[Vec<game_render::glow::Glow>]) {
    if let Some(textures) = textures.take() {
        r.set_glow_textures(&textures);
    }
    r.set_glows(glows);
}

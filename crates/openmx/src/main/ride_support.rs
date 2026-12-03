/// Where a view hears from (P42): its camera, with its right the way the picture's is.
fn listener(c: &Camera) -> audio::Listener {
    let forward = c.at.sub(c.eye).norm();
    let right = v3(0.0, 1.0, 0.0).cross(forward).norm();
    audio::Listener { at: [c.eye.x, c.eye.y, c.eye.z], right: [right.x, right.y, right.z] }
}

/// What one seat's frame sounds like (P42): the hands and the engine on the bike, the rider's fall
/// and landing, or the plane's engine note when the plane is up.
/// **The seats as the material table's queue reads them** (F27a): with more than one seat, each is a
/// one-player ride and bike `g` is seat `g`'s; with one, bike `g` is its ride's player `g`. The props
/// are the first seat's, which every seat shares (S197c).
struct HeardRide<'a> {
    seats: &'a [Seat],
}

impl HeardRide<'_> {
    fn rider(&self, g: usize) -> Option<&game_sim::rider::Rider> {
        match self.seats {
            [one] => (g < one.sim.players()).then(|| one.sim.rider_of(g)),
            seats => seats.get(g).map(|s| &s.sim.rider),
        }
    }

    fn flight(&self, s: usize) -> Option<&game_sim::flight::Flight> {
        let seat = self.seats.get(s).filter(|seat| seat.garage.up == Kind::Biplane)?;
        seat.garage.plane.as_ref()?.flight.as_ref()
    }

    /// What every listened probe heard this tick, in the node's order: the bikes', the planes', the
    /// props'.
    fn heard(&self) -> Vec<(game_sim::material_hit::Owner, game_sim::material_hit::Struck)> {
        use game_sim::material_hit::Owner;
        let mut out = Vec::new();
        let bikes = match self.seats {
            [one] if one.riding && one.garage.up == Kind::Bike => one.sim.players(),
            [_] => 0,
            seats => seats.len(),
        };
        for g in 0..bikes {
            if self.seats.len() > 1 && !(self.seats[g].riding && self.seats[g].garage.up == Kind::Bike) {
                continue;
            }
            let Some(r) = self.rider(g) else { continue };
            out.extend(r.ride.heard.0.iter().map(|&s| (Owner::Bike(g), s)));
        }
        for s in 0..self.seats.len() {
            if let Some(f) = self.flight(s).filter(|_| self.seats[s].riding) {
                out.extend(f.heard.0.iter().map(|&h| (Owner::Plane(s), h)));
            }
        }
        if let Some(seat) = self.seats.first() {
            for (c, col) in seat.sim.traffic.props.collections.iter().enumerate() {
                out.extend(col.heard.0.iter().map(|&(k, h)| (Owner::Prop { collection: c, object: k }, h)));
            }
        }
        out
    }

    fn prop_material(&self, c: usize, k: usize) -> u8 {
        let shapes = self.seats.first().map(|s| s.sim.traffic.props.shapes.clone());
        shapes.as_ref().and_then(|s| s.get(c)?.get(k)?.as_ref().map(game_sim::material_hit::material_of)).unwrap_or(0)
    }
}

impl game_sim::material_hit::Ride for HeardRide<'_> {
    fn owner(&self, o: game_sim::material_hit::Owner) -> Option<(u8, Vf, Vf)> {
        use game_sim::material_hit::{BIKE, Owner};
        match o {
            Owner::Bike(g) => {
                // The chassis' impact accumulator, not its velocity (B27): the table's speed.
                let r = &self.rider(g)?.ride;
                Some((BIKE, r.impact.0, r.position()))
            }
            Owner::Plane(s) => {
                let f = self.flight(s)?;
                let material = f.hull.as_deref().map_or(0, game_sim::material_hit::material_of);
                Some((material, f.body.shock_peak, f.body.position))
            }
            Owner::Prop { collection, object } => {
                let col = self.seats.first()?.sim.traffic.props.collections.get(collection)?;
                let body = &col.bones.get(object)?.body;
                Some((self.prop_material(collection, object), body.shock_peak, body.position))
            }
        }
    }

    fn struck(&self, s: game_sim::material_hit::Struck) -> (u8, bool) {
        use game_sim::material_hit::{BIKE, Struck};
        match s {
            Struck::Bike(_) => (BIKE, false),
            Struck::Plane(j) => (self.flight(j).and_then(|f| f.hull.as_deref()).map_or(0, game_sim::material_hit::material_of), false),
            Struck::Prop { collection, object } => (self.prop_material(collection, object), false),
            Struck::Mesh { material, foliage, .. } => (material, foliage),
        }
    }
}

fn seat_sound(seat: &Seat, area: Option<game_sim::biplane::Area>, land: &dyn sim_world::World) -> audio::SeatFrame {
    let r = &seat.sim.rider.ride;
    // The shootoff's (P85): the edge asked of the chassis' centre, as the throw asks it — none on a
    // wrapped axis, whose edge is a seam (P231), and a world's holes as well as its rectangle (MD8).
    let c = r.chassis.cofg_world;
    let armed = area.is_some() && seat.sim.rider.edge_armed;
    let edge = area.filter(|_| armed).and_then(|a| audio::world_edge(a, land, c));
    let edge = audio::EdgeFrame { armed, reason: seat.sim.rider.state.wreck.map_or(0, |w| w.0 as i32), edge };
    let p = r.position();
    let v = r.chassis.vel;
    let plane = match (seat.garage.up, &seat.garage.plane) {
        (Kind::Biplane, Some(plane)) => {
            let note = plane.flight.as_ref().map_or(0.0, audio::plane_note);
            Some((note, [plane.at.x(), plane.at.y(), plane.at.z()]))
        }
        _ => None,
    };
    // The plane's wreck clank (P164): its wreck word, its collision record and its body's shock peak.
    let crash = match (seat.garage.up, seat.garage.plane.as_ref().and_then(|p| p.flight.as_ref())) {
        (Kind::Biplane, Some(f)) => audio::PlaneCrash::of(f),
        _ => audio::PlaneCrash::default(),
    };
    // The plane's wheels (P146): the measure's grounded flag rising, and the body's speed then.
    let touchdown = match (seat.garage.up, seat.garage.plane.as_ref().and_then(|p| p.flight.as_ref())) {
        (Kind::Biplane, Some(f)) if f.measure.grounded && !f.measure.was_grounded => {
            let v = f.body.velocity;
            Some(audio::length([v.x(), v.y(), v.z()]))
        }
        _ => None,
    };
    audio::SeatFrame {
        hands: audio::Hands {
            grounded: r.air.on_ground,
            gas: r.held.gas.0,
            // The lever (`+0x644`), not the clutch the engine is driven through: that one is in
            // whenever the bike stands, and the note would rev at every standstill.
            clutch: seat.hands.clutch.0,
            speed: r.chassis.speed.0,
            at: [p.x(), p.y(), p.z()],
            vel: [v.x(), v.y(), v.z()],
        }
        .wrecked(seat.sim.rider.state.wreck.is_some()),
        wreck: seat.said.wreck.map(|w| w.0 as i32),
        landed_trick: seat.said.landed.is_some(),
        plane,
        crash,
        // The Kiowa's loop and clank (V114), while it is up and out.
        heli: seat.garage.heli_up().and_then(|k| k.flown.as_ref()).map(|h| audio::HeliFrame::of(&h.kiowa, &h.ride, h.touching())),
        // A driven car's engine voice (S247): its sound pitch, its top revs and the gas.
        // MX vs. ATV's car's too (MD157), on its pack's profile.
        car: seat.garage.car_up().and_then(vehicle::CarRide::engine_sound).or_else(|| seat.garage.mxvatv_car_up().and_then(vehicle::MxvatvCarRide::engine_sound)).map(|e| audio::CarFrame {
            profile: e.profile,
            pitch: e.pitch,
            top: e.top,
            throttle: e.throttle,
            at: e.at,
            vel: e.vel,
        }),
        bike: audio::BikeCrash::of(&seat.sim.rider),
        // The quad's engine note (MD136), while it is up and out.
        atv: seat.garage.atv_up().and_then(atv_hands),
        touchdown,
        edge,
        body: audio::RiderBody::of(&seat.sim.rider),
        // The sim's wreck emitters (P202): the voice and the clank play the clips it picked.
        emitters: Some(audio::WreckEmitters::of(&seat.sim.rider)),
        // S363: a race's engine note as the Sim picks it; a wreck's hands stay the shell's own.
        note: seat.sim.notes.as_deref().and_then(|n| n.riders.first()).filter(|_| seat.sim.rider.state.wreck.is_none()).cloned(),
        // The rear wheel on a prop (P145): its material, where it touches, and the body's velocity.
        drive_on: audio::DriveOnFrame {
            material: r.rear_material,
            at: [r.rear.w.contact_point.x(), r.rear.w.contact_point.y(), r.rear.w.contact_point.z()],
            vel: [v.x(), v.y(), v.z()],
        },
        // Not riding — their own pause, a pad pulled out, Start's freeze — their sounds hold where
        // they are while the others ride on (P172).
        paused: !seat.riding,
    }
}

/// An offline tick taken whole to the sim thread (N23a): the loop's world and engine, moved there and
/// back, and the engine step the loop would have run on them, run there instead.
struct Ticking<P> {
    world: World<P>,
    engine: Engine,
    now: game_sim::tick::Timer0,
    input: Input,
    step: Option<game_sim::tick::Step>,
    /// What the step took, for the gauge.
    took: Duration,
    /// Run ahead (F24): held, once it has run, until the next tick is due, the pictures meanwhile
    /// blending the two before it; else landed at the pass after the one picture drawn beside it.
    ahead: bool,
    /// Which seats' and AI rigs' bodies went with the world, lent to their riders' steps (P382), to
    /// be taken back when it lands.
    lent: Vec<bool>,
    lent_ai: Vec<bool>,
}

/// The picture's before-copies of the tick before the loop's own (F24), for a picture a tick
/// further behind while a tick run ahead is held on the sim thread.
#[derive(Default)]
struct Behind {
    before: Vec<Shown>,
    ai: Vec<Shown>,
    cameras: Vec<Camera>,
    planes: Vec<Option<M4>>,
    helis: Vec<Option<(M4, Rotor)>>,
    cars: Vec<Option<M4>>,
    parked: Vec<M4>,
    quads: Vec<Option<M4>>,
    mxvatv_cars: Vec<Option<M4>>,
    surfaces: Vec<Option<game_sim::biplane_anim::Surfaces>>,
    cuts: Vec<pace::Cut>,
    traffic: f64,
    path_cars: Vec<game_sim::math::Mat4>,
    props: Vec<game_sim::contact::Node>,
}

impl<P: sim_world::World> Ticking<P> {
    fn run(&mut self) {
        let at = Instant::now();
        self.step = Some(self.engine.step(self.now, self.input, &mut self.world));
        self.took = at.elapsed();
    }
}

/// The engine's own record of the pad for this frame.
///
/// The fixed update stores it and hands it to the simulation; this shell reads the full report through
/// the port's input manager instead, so what goes in here is the summary the engine's own type holds.
fn engine_input(report: &Report) -> Input {
    let axis = |i: usize| (report.axis(i) as i16 - 0x7f).clamp(-128, 127) as i8;
    Input {
        buttons: report.buttons(),
        // The left stick, which is axes 2 and 3 of the report.
        stick: (axis(2), axis(3)),
    }
}

/// Back to the clear colour and an empty depth buffer, which is what [`Frame::new`] does for a frame
/// that is only drawn once.
fn clear(frame: &mut Frame, color: [u8; 3]) {
    for pixel in frame.color.chunks_exact_mut(3) {
        pixel.copy_from_slice(&color);
    }
    frame.depth.fill(0.0);
}

/// A point the simulation read, as the renderer's own vector. The port keeps positions in
/// [`ps2_float::F`] because the simulation's arithmetic has to be the game's; a camera and a triangle
/// do not, and this is the one place the two meet.
fn point(p: [F; 3]) -> V3 {
    v3(p[0].0, p[1].0, p[2].0)
}

/// A quadword the simulation holds, as the renderer's own vector: the other half of [`point`], for a
/// position or an axis the ride has already computed.
/// The renderer that draws the ride (P44): the offscreen one with no window, the window's otherwise.
fn renderer_of<'a>(
    offscreen: &'a mut Option<(Renderer, Option<wgpu::Texture>)>,
    window: &'a mut Option<Screen>,
) -> Option<&'a mut Renderer> {
    match offscreen {
        Some((r, _)) => Some(r),
        None => window.as_mut().and_then(|w| w.gpu()).map(|w| &mut w.renderer),
    }
}

/// The whole of a `width` by `height` offscreen texture as a frame's target.
fn offscreen_target(view: &wgpu::TextureView, width: u32, height: u32) -> Target<'_> {
    Target { view, size: (width, height), frame: [0, 0, width, height], scale: 1 }
}

fn vector(v: Vf) -> V3 {
    v3(v.x(), v.y(), v.z())
}

/// A camera file's presets as a view in `layout` reads them on `display`: the layout's own copy of
/// each record (`Preset1h`, `Preset1v`, `Preset1q`, or at 16:9 `Preset1w`, `Preset1x`, `Preset1z` —
/// [`aspect::preset_suffix`]), or the full screen's where the file has no such copy. The full screen
/// on the television reads exactly what it always has.
fn layout_presets(bytes: &[u8], layout: Layout, display: Display, file: &str) -> Vec<Preset> {
    let suffix = aspect::preset_suffix(layout, display);
    let own = Preset::read_bytes(bytes, suffix);
    if suffix.is_empty() {
        return own;
    }
    // A record the file does not have reads as a preset with no name and no distance, which is what
    // a missing copy looks like.
    let has = own.iter().filter(|p| !p.name.is_empty()).count();
    let on = format!("{} on a {} display", layout.name(), display.name());
    if has == 0 {
        println!("camera: {file} has no Preset1{suffix} copies for {on}; riding the full screen's");
        return Preset::read_bytes(bytes, "");
    }
    println!("camera: {file}'s Preset{{n}}{suffix} copies, {has} of {}, for {on}", own.len());
    own
}

/// A flier pack's own camera file's presets for `layout` on `display` (MD108): [`chase::flier_presets`]
/// at the display's shape, 16:9 for a wide one and 4:3 for the television, and the layout's viewport.
fn flier_layout_presets(bytes: &[u8], layout: Layout, display: Display) -> Vec<Preset> {
    use game_sim::camera::{Aspect as Shape, Viewport};
    let shape = match display {
        Display::Wide => Shape::Wide,
        Display::Television => Shape::Standard,
    };
    let viewport = match layout {
        Layout::Full => Viewport::Full,
        Layout::Stacked => Viewport::SplitH,
        Layout::SideBySide => Viewport::SplitV,
        Layout::Quarters | Layout::Eighths => Viewport::Quad,
    };
    chase::flier_presets(bytes, shape, viewport)
}

/// The seat's own presets for its plane (`kind` 0) or helicopter (1) where it flies off a flier pack
/// with a camera file of its own (MD108, [`Rig::flier_cameras`]); `None` for the disc's.
fn rig_flier_presets(rig: &Rig, kind: usize, layout: Layout, display: Display) -> Option<Vec<Preset>> {
    rig.flier_cameras[kind].as_deref().map(|b| flier_layout_presets(b, layout, display)).filter(|p| !p.is_empty())
}

/// Each seat's fliers' own follow cameras (MD108): a seat whose plane or helicopter flies off a pack
/// whose manifest names a camera file of its own (`fliers.<kind>.cameras`) follows it on that file's
/// presets ([`flier_layout_presets`]), starting on its first, as SLUS-21104's camera starts; a kind
/// that goes back to the disc's goes back onto `plane`'s or `heli`'s, on [`PLANE_CAMERA`] or
/// [`HELI_CAMERA`]. Only the seats whose file changed are reframed, each with its own laid over the
/// presets as [`frame_rig`] lays them. Says which.
#[allow(clippy::too_many_arguments)]
fn own_flier_cameras(rigs: &mut [Rig], fliers: &[vehicle::Fliers], layout: Layout, display: Display, bike: Option<&[u8]>, plane: Option<&[u8]>, heli: Option<&[u8]>) {
    let many = rigs.len() > 1;
    for (i, rig) in rigs.iter_mut().enumerate() {
        let Some(fl) = vehicle::own_flier(fliers, i) else { continue };
        let who = if many { format!("P{} ", i + 1) } else { String::new() };
        for (k, m) in [Machine::Biplane, Machine::Helicopter].into_iter().enumerate() {
            let own = fl.pack(m).filter(|f| f.phy_bytes().is_some()).and_then(|f| f.camera_bytes().map(|b| (f, b)));
            let bytes = own.as_ref().map(|(_, b)| b.clone());
            if bytes == rig.flier_cameras[k] {
                continue;
            }
            let word = m.pack_word().unwrap_or_default();
            let presets = match &own {
                Some((f, b)) => {
                    let p = flier_layout_presets(b, layout, display);
                    println!("{word}: {who}{}'s camera, {} presets in {}", f.id, p.len(), f.cameras);
                    p
                }
                None => {
                    println!("{word}: {who}MX Unleashed's camera");
                    let (bytes, file) = if k == 0 { (plane, PLANE_PRESETS) } else { (heli, game_render::kiowa::PRESETS) };
                    bytes.map(|b| layout_presets(b, layout, display, file)).unwrap_or_default()
                }
            };
            rig.flier_cameras[k] = bytes;
            if presets.is_empty() {
                continue;
            }
            if k == 0 {
                let bike = bike.map(|b| layout_presets(b, layout, display, "cpresets.ini")).unwrap_or_default();
                let framing = rig.framing;
                frame_rig(rig, &bike, &presets, framing);
            } else {
                frame_heli(rig, &presets);
            }
            let cam = if k == 0 { rig.plane_camera.as_mut() } else { rig.heli_camera.as_mut() };
            if let Some(cam) = cam {
                let start = match &own {
                    Some(_) => Some(0),
                    None => Preset::find(&cam.cam.presets, if k == 0 { PLANE_CAMERA } else { HELI_CAMERA }),
                };
                if let Some(at) = start {
                    (cam.cam.preset, cam.cam.previous) = (at, at);
                    cam.cam.set_preset(at);
                }
                println!("{word}: {who}its camera starts on {}", cam.cam.preset().name);
            }
        }
    }
}

/// The disc's camera presets the camera button cycles through (P163), the bike's and the plane's, by
/// name, for the Camera page's Preset row: free06's files, whose names every track's shares (the
/// freerides' and the races' read alike). Empty where they cannot be read.
/// P369: the unlock shop's list: `appstart.res`'s `ui\\store.dat`, empty (and said) when it
/// cannot be read.
fn shop_list(disc: &mut Disc) -> menu::results::Shop {
    match disc.res("appstart.res").and_then(|app| app.read_suffix(menu::results::SHOP_FILE)) {
        Ok(b) => menu::results::Shop::parse(&game_render::ini::text(&b)),
        Err(e) => {
            println!("shop: no store list ({e}), so the unlock shop has nothing for sale");
            menu::results::Shop::default()
        }
    }
}

/// P334: the riders the Hall of Fame names the entries it makes after: the disc's
/// `rider\riders.dat`, in its order.
fn fame_riders(disc: &mut Disc) -> Vec<String> {
    let text = disc.res("appstart.res").and_then(|app| app.read_suffix("rider\\riders.dat")).map(|b| game_render::ini::text(&b));
    match text {
        Ok(t) => menu::fame::riders_of(&t),
        Err(e) => {
            println!("fame: no riders list ({e}), so the Hall of Fame's made entries go unnamed");
            Vec::new()
        }
    }
}

/// P334: the Hall of Fame out of `dir`'s `fame.txt`, or — with none — made as the original makes it
/// at boot (its tracks, nationals and arenas as the tables hold them, `rand` as the game starts it,
/// seeded from the clock at the first name) and saved.
fn load_fame(dir: &std::path::Path, riders: &[String]) -> menu::fame::FameBook {
    use menu::fame::{ARENAS, Dice, FameBook, NAT_TRACKS, SX_TRACKS, clock_now};
    if let Some(book) = FameBook::load(dir) {
        return book;
    }
    let mut dice = Dice::new(game_sim::rng::Rng::new());
    let book = FameBook::generate(SX_TRACKS, NAT_TRACKS, ARENAS, riders, &mut dice, &mut clock_now);
    match book.save(dir) {
        Ok(()) => println!("fame: made the Hall of Fame (seed {}) in {}", dice.seeded, dir.display()),
        Err(e) => println!("fame: {e}"),
    }
    book
}

fn camera_names(disc: &mut Disc) -> [Vec<String>; 2] {
    let Some(kit) = member_ending(disc, PLANE_KIT_ARCHIVE).ok().and_then(|name| disc.res(&name).ok()) else {
        println!("camera: no {PLANE_KIT_ARCHIVE}, so no presets to list on the Camera page");
        return Default::default();
    };
    let names = |file: &str| -> Vec<String> {
        let presets = kit.read_suffix(file).map(|b| Preset::read_bytes(&b, "")).unwrap_or_default();
        presets.into_iter().filter(|p| p.cycle_thru_this_preset).map(|p| p.name).collect()
    };
    let out = [names("cpresets.ini"), names(PLANE_PRESETS)];
    println!("camera: the Camera page lists {:?} and {:?}", out[0], out[1]);
    out
}

/// The helicopter's presets the camera button cycles through (P216b), by name, for the Camera page:
/// free06's `HeloCPresets.ini`, as [`camera_names`] reads the bike's and the plane's. Empty where it
/// cannot be read.
fn heli_camera_names(disc: &mut Disc) -> Vec<String> {
    let Some(kit) = member_ending(disc, PLANE_KIT_ARCHIVE).ok().and_then(|name| disc.res(&name).ok()) else { return Vec::new() };
    let presets = kit.read_suffix(game_render::kiowa::PRESETS).map(|b| Preset::read_bytes(&b, "")).unwrap_or_default();
    let out: Vec<String> = presets.into_iter().filter(|p| p.cycle_thru_this_preset).map(|p| p.name).collect();
    println!("camera: the Camera page lists the helicopter's {out:?}");
    out
}

/// Each car's presets the camera button cycles through (P264), by name, for the Camera page: free06's
/// copy of the car's own file ([`chase::car_presets`]), as [`heli_camera_names`] reads the
/// helicopter's. A car whose file cannot be read is left out.
fn car_camera_names(disc: &mut Disc) -> Vec<(menu::Machine, Vec<String>)> {
    let Some(kit) = member_ending(disc, PLANE_KIT_ARCHIVE).ok().and_then(|name| disc.res(&name).ok()) else { return Vec::new() };
    let mut out = Vec::new();
    for car in [menu::Machine::Buggy, menu::Machine::Monster, menu::Machine::Baja] {
        let Some(kind) = vehicle::Machine::ALL.into_iter().find(|m| m.kind().is_some_and(|k| k.name() == car.word())).and_then(vehicle::Machine::car_physics) else { continue };
        let presets = kit.read_suffix(chase::car_presets(kind)).map(|b| Preset::read_bytes(&b, "")).unwrap_or_default();
        let names: Vec<String> = presets.into_iter().filter(|p| p.cycle_thru_this_preset).map(|p| p.name).collect();
        if !names.is_empty() {
            out.push((car, names));
        }
    }
    println!("camera: the Camera page lists the cars' {out:?}");
    out
}

/// Every player's cameras onto `display`'s copy of their presets (V24): the file read again for it,
/// and the preset each camera is on re-set from the new copy — the original's own reload when a
/// camera's split changes, which keeps the preset and clears the player's nudges.
fn set_display(rigs: &mut [Rig], layout: Layout, display: Display, bike: Option<&[u8]>, plane: Option<&[u8]>) {
    let bike = bike.map(|b| layout_presets(b, layout, display, "cpresets.ini")).unwrap_or_default();
    let plane = plane.map(|b| layout_presets(b, layout, display, PLANE_PRESETS)).unwrap_or_default();
    for rig in rigs {
        let framing = rig.framing;
        let own = rig_flier_presets(rig, 0, layout, display);
        frame_rig(rig, &bike, own.as_deref().unwrap_or(&plane), framing);
    }
}

/// A player's cameras onto the original's presets `bike` and `plane` as `framing` frames them (P82):
/// the same reload as [`set_display`]'s, which keeps the preset each camera is on and clears the
/// player's nudges, and eases the field of view over ([`chase::reframe`], P119). At
/// [`chase::Framing::ORIGINAL`] the presets are the file's, untouched.
fn frame_rig(rig: &mut Rig, bike: &[Preset], plane: &[Preset], framing: (chase::Framing, chase::Framing)) {
    // With the seat's own presets over them (P163): a disc preset's own numbers, and the player's
    // own presets after the disc's unless the camera button is on the disc's alone.
    let (own, cycle) = (&rig.camera_presets.0, rig.camera_presets.1);
    let laid = |m: menu::Machine| -> Vec<chase::Own> {
        menu::cameras::laid(own, cycle, m)
            .map(|o| chase::Own { base: &o.base, name: &o.name, framing: own_framing(&o.look) })
            .collect()
    };
    let mine_only = cycle == menu::cameras::Cycle::Mine;
    chase::reframe(&mut rig.camera, &chase::seat_presets(bike, framing.0, &laid(menu::Machine::Bike), mine_only), &mut rig.fov_ease.0);
    if let Some(cam) = &mut rig.plane_camera {
        chase::reframe(cam, &chase::seat_presets(plane, framing.1, &laid(menu::Machine::Biplane), mine_only), &mut rig.fov_ease.1);
    }
    rig.framing = framing;
}

/// [`frame_rig`] for the helicopter's camera (P216b): `heli` its presets for the seat's display,
/// with the seat's own on the helicopter laid over them, framed by the Camera page's one set as the
/// bike's camera is ([`menu::cameras::Look::of`]), easing over on the flying cameras' slot as its
/// follow does.
fn frame_heli(rig: &mut Rig, heli: &[Preset]) {
    let Some(cam) = &mut rig.heli_camera else { return };
    let (own, cycle) = (&rig.camera_presets.0, rig.camera_presets.1);
    let laid: Vec<chase::Own> = menu::cameras::laid(own, cycle, menu::Machine::Helicopter)
        .map(|o| chase::Own { base: &o.base, name: &o.name, framing: own_framing(&o.look) })
        .collect();
    let mine_only = cycle == menu::cameras::Cycle::Mine;
    chase::reframe(cam, &chase::seat_presets(heli, rig.framing.0, &laid, mine_only), &mut rig.fov_ease.1);
}

/// A car kind's presets file (S246), [`chase::car_presets`] by the shell's kind.
fn car_presets_file(kind: Kind) -> &'static str {
    kind.car().and_then(Machine::car_physics).map_or("", chase::car_presets)
}

/// The cars' presets (S246) for `display`, each kind's off its file's bytes.
fn cars_for_display(layout: Layout, display: Display, cars: &[(Kind, Vec<u8>)]) -> Vec<(Kind, Vec<Preset>)> {
    cars.iter().map(|(kind, bytes)| (*kind, kind_presets(*kind, bytes, layout, display, car_presets_file(*kind)))).collect()
}

/// A ground camera's presets off its file's bytes (MD136): the cars' MX-format files by
/// [`layout_presets`], the quad's MX vs. ATV `.pb`/`.ini` by [`flier_layout_presets`].
fn kind_presets(kind: Kind, bytes: &[u8], layout: Layout, display: Display, file: &str) -> Vec<Preset> {
    // An Untamed slow/fast file (MD251, an Untamed car's MD257): stand-ins for the shell's preset
    // cycle, look-back and framing, in the file's order; the Untamed camera draws the view.
    let untamed = match kind {
        Kind::Atv | Kind::MxvatvCar => chase::untamed_presets(Some(bytes)),
        _ => Vec::new(),
    };
    if !untamed.is_empty() {
        return untamed.iter().map(game_sim::camera::UntamedPreset::stand_in).collect();
    }
    match kind {
        Kind::Atv | Kind::MxvatvCar => flier_layout_presets(bytes, layout, display),
        _ => layout_presets(bytes, layout, display, file),
    }
}

/// [`frame_rig`] for the cars' cameras (S246): each onto `cars`' presets for its kind, with the seat's
/// own on that car laid over them (P264), framed by the Camera page's one set as the bike's camera is,
/// easing over on the bike's slot as its follow does.
fn frame_cars(rig: &mut Rig, cars: &[(Kind, Vec<Preset>)]) {
    let (own, cycle) = (&rig.camera_presets.0, rig.camera_presets.1);
    let mine_only = cycle == menu::cameras::Cycle::Mine;
    for (kind, cam) in &mut rig.car_cameras {
        let Some((_, presets)) = cars.iter().find(|(k, _)| k == kind) else { continue };
        let car = menu::Machine::from_word(kind.name()).unwrap_or_default();
        let laid: Vec<chase::Own> = menu::cameras::laid(own, cycle, car)
            .map(|o| chase::Own { base: &o.base, name: &o.name, framing: own_framing(&o.look) })
            .collect();
        chase::reframe(cam, &chase::seat_presets(presets, rig.framing.0, &laid, mine_only), &mut rig.fov_ease.0);
        // The Untamed quad or car camera (MD256, MD257) on the same framing over its own slow/fast
        // presets, on the preset the stand-ins' camera is now on; its ease replaces the stand-ins',
        // which never run.
        if let Some((_, u)) = rig.untamed_cameras.iter_mut().find(|(k, _)| k == kind) {
            let framed = chase::untamed_seat_presets(&u.disc, rig.framing.0, &laid, mine_only);
            chase::untamed_reframe(&mut u.follow, framed, cam.cam.preset, &mut rig.fov_ease.0);
        }
    }
}

/// Every player's car cameras onto `display`'s copy of their presets, as [`set_heli_display`] puts
/// the helicopter's (S246).
fn set_car_display(rigs: &mut [Rig], layout: Layout, display: Display, cars: &[(Kind, Vec<u8>)]) {
    let cars = cars_for_display(layout, display, cars);
    for rig in rigs {
        frame_cars(rig, &cars);
    }
}

/// Every player's helicopter camera onto `display`'s copy of its presets, as [`set_display`] puts
/// the bike's and the plane's (P216b).
fn set_heli_display(rigs: &mut [Rig], layout: Layout, display: Display, heli: Option<&[u8]>) {
    let heli = heli.map(|b| layout_presets(b, layout, display, game_render::kiowa::PRESETS)).unwrap_or_default();
    for rig in rigs {
        let own = rig_flier_presets(rig, 1, layout, display);
        frame_heli(rig, own.as_deref().unwrap_or(&heli));
    }
}

/// A player's Camera page (P82) as the shell frames their bike's camera and their plane's with it.
fn framings(v: menu::CameraView) -> (chase::Framing, chase::Framing) {
    let f = |(fov, distance, height): (f32, f32, f32)| chase::Framing::of(fov, distance, height);
    (f(v.bike()), f(v.plane()))
}

/// A preset of a seat's own (P163) as the shell frames it: its sliders, the angle and lags (P388)
/// with them.
fn own_framing(look: &menu::cameras::Look) -> chase::Framing {
    let ((fov, distance, height), (angle, look_lag, pos_lag)) = (look.framing(), look.tune());
    chase::Framing { fov, distance, height, angle, look_lag, pos_lag }
}

/// The ground's height under `at` for parking the lot: a world's tiles' ([`game_sim::tiles::Tiled`],
/// MD24), whose home tile is not in its own feet, or else the one track's.
fn lot_ground(tiled: Option<&mut game_sim::tiles::Tiled>, track: &mut sim_world::Ground, at: Vf) -> f32 {
    let from = Vf::new(at.x(), 1.0e4, at.z(), 1.0);
    match tiled {
        Some(t) => sim_world::World::ground(t, from).0.y(),
        None => sim_world::World::ground(track, from).0.y(),
    }
}

/// The ground under `from` and its normal there, as [`lot_ground`] finds it, asked from `from` itself.
fn lot_ground_normal(tiled: Option<&mut game_sim::tiles::Tiled>, track: &mut sim_world::Ground, from: Vf) -> (Vf, Vf) {
    match tiled {
        Some(t) => sim_world::World::ground(t, from),
        None => sim_world::World::ground(track, from),
    }
}

/// The terrain file a scene asks for. Most scenes name it `SX02.trn`, but what the archive holds is
/// `sx02.ps2.trn`: the loader tags the file with the platform it was built for, and a few scenes
/// already spell the tag out.
/// The ground under a path car (V41), as the ride's own query answers it: the point on the surface
/// and the surface's normal. Off the terrain the point stays where it is, standing straight up. `p`
/// is in the track's own feet, which sit `by` from the world's (a world's home tile, MD8).
/// A path car's picture between two ticks' poses (S81): each row slid `by` of the way, which on a
/// tick's few feet and fraction of a degree is the turn's own blend to the eye.
fn car_between(before: &game_sim::math::Mat4, now: &game_sim::math::Mat4, by: f32) -> M4 {
    let by = by.clamp(0.0, 1.0);
    M4(std::array::from_fn(|r| std::array::from_fn(|c| {
        let (a, b) = (before.0[r].0[c], now.0[r].0[c]);
        a + (b - a) * by
    })))
}

fn car_ground(world: &mut dyn sim_world::World, p: V3, by: [f32; 2]) -> (V3, V3) {
    let (on, normal) = world.ground(Vf::new(p.x + by[0], p.y, p.z + by[1], 1.0));
    if on.y() < -1.0e5 {
        return (p, v3(0.0, 1.0, 0.0));
    }
    (v3(p.x, on.y(), p.z), v3(normal.x(), normal.y(), normal.z()))
}

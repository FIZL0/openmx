/// T21: R53's own image (`states/r53/r53-348.ram`) ridden in split screen, P1 flying the plane in
/// seat 0 and P2's wreck bike in seat 1, beside the same ride in a lone Sim, as game-sim's
/// `tests/c16_fly.rs` rides it (`r53_ride`). Its helpers are private to game-sim's test crate, so
/// those this ride needs are copied here, cut to what it reads.
mod r53 {
    use super::{Report, World};
    use game_render::disc::Disc;
    use game_sim::biplane::Area;
    use game_sim::bike_col::{self, BikeCol};
    use game_sim::camera::CurveTable;
    use game_sim::eco::{Trees, Wooded};
    use game_sim::flight::Flight;
    use game_sim::flight_search::{self, Rays};
    use game_sim::noise::SmoothNoise;
    use game_sim::phy::{self, Phy, Plane};
    use game_sim::rider::{Rider, Tables};
    use game_sim::tick::Game;
    use game_sim::track::{self, Scene, Terrain};
    use game_sim::world::{Ground, Place, Props};
    use game_sim::{Input, Sim};
    use ps2_float::{F, Vf};
    use ps2_oracle::{Ee, Kit, addr, skip};
    use std::path::PathBuf;
    use std::sync::Arc;

    /// The image's frame: tick `FROM` writes row `FROM + 1` (row 349 is a late read).
    const FROM: u32 = 348;
    /// The last tick P2's bones are put on the original's (c16_fly.rs's `R53_HELD`): its end is row 385.
    const HELD: u32 = 384;
    /// The plane flown by P1, the truck, P1's rider and P2's, and P2's rider body actor, in R53's boot.
    const PLANE: u32 = 0x0060_4740;
    const TRUCK: u32 = 0x0133_9fd0;
    const P1: u32 = 0x0147_70e0;
    const P2: u32 = 0x0091_1c90;
    const P2_BODY: u32 = 0x0160_0870;
    /// The original's node update and the node holding the plane, the truck and the wreck bike.
    const NODE_UPDATE: u32 = 0x0026_f800;
    const NODE: u32 = 0x007a_7fd0;

    fn ctx(rel: &str) -> Option<PathBuf> {
        let kit = Kit::load().map_err(|why| skip(&why)).ok()?;
        let local = kit.root.join("context").join(rel);
        let path = if local.exists() { local } else { kit.ctx(rel) };
        if !path.exists() {
            skip(&format!("{} is not there (R53: research/r53/index.md)", path.display()));
            return None;
        }
        Some(path)
    }

    fn image() -> Option<Ee> {
        let path = ctx(&format!("states/r53/r53-{FROM}.ram"))?;
        let mut ee = Ee::from_ram(&path).unwrap_or_else(|e| panic!("{e}"));
        ee.set(28, u64::from(addr("boot_gp").unwrap()));
        assert_eq!(ee.u32_at(addr("frame_counter").unwrap()), FROM, "r53-{FROM}.ram is not frame {FROM}");
        Some(ee)
    }

    /// The capture's frame times, by row.
    fn frame_times() -> Option<(u64, Vec<f32>)> {
        let path = ctx("capture/r53/wreck-truck.csv")?;
        let file = std::io::BufReader::new(std::fs::File::open(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display())));
        let cap = game_sim::replay::two_p::read(file, |c: &str| c == "dt").unwrap_or_else(|e| panic!("{}: {e:?}", path.display()));
        let k = cap.columns.iter().position(|c| c == "dt").expect("the capture's dt");
        let dts = cap.rows.iter().map(|r| r[k].parse::<f64>().expect("a frame time") as f32).collect();
        Some((cap.frames[0], dts))
    }

    fn quad(ee: &Ee, a: u32) -> Vf {
        Vf::new(ee.f32_at(a), ee.f32_at(a + 4), ee.f32_at(a + 8), ee.f32_at(a + 12))
    }

    /// The split free09's archives, read by suffix.
    fn track_read(disc: &mut Disc) -> impl Fn(&str) -> Result<Vec<u8>, String> + use<> {
        let parts = ["Tracks\\free09_ss.res", "Tracks\\free09_ss_2.res"].map(|n| disc.res(n).unwrap_or_else(|e| panic!("{n}: {e}")));
        move |want: &str| parts.iter().find_map(|r| r.read_suffix(want).ok()).ok_or_else(|| format!("no archive of this track has {want}"))
    }

    /// `Race500P.phy` and the bike's collision files, as c16_fly.rs's `bike`.
    fn bike(disc: &mut Disc, tables: &Tables) -> (Phy, BikeCol) {
        let read = track_read(disc);
        let col = BikeCol::load(&read(&bike_col::rays_file(bike_col::MODEL)).unwrap(), &read(&bike_col::shape_file(bike_col::MODEL)).unwrap())
            .expect("the bike's collision files");
        let bikes: Vec<String> = (disc.entries().iter().map(|e| e.name.clone()))
            .filter(|n| {
                let n = n.to_ascii_lowercase();
                n.starts_with("bike\\") && n.ends_with(".res")
            })
            .collect();
        let phy = bikes.iter().find_map(|b| disc.res(b).ok()?.read_suffix("race500p.phy").ok()).expect("race500p.phy in a bike archive");
        (Phy::read_bytes(&phy, &tables.ride.curve), col)
    }

    fn archives(disc: &Disc) -> Vec<String> {
        disc.entries().iter().map(|e| e.name.clone()).filter(|n| n.to_ascii_lowercase().ends_with(".res")).collect()
    }

    /// The bikes' collision box the plane's search strikes.
    fn bike_box(disc: &mut Disc) -> Option<track::Mesh> {
        let read = track_read(disc);
        let bytes = read(flight_search::BIKE_COLLISION).ok().or_else(|| archives(disc).iter().find_map(|n| disc.res(n).ok()?.read_suffix(flight_search::BIKE_COLLISION).ok()))?;
        track::Mesh::parse(&bytes).ok()
    }

    /// The wreck bike's hull mesh (`wreckbikef.col`).
    fn wreck_hull(disc: &mut Disc) -> Option<track::Mesh> {
        let bytes = archives(disc).iter().find_map(|n| disc.res(n).ok()?.read_suffix("wreckbikef.col").ok())?;
        game_sim::ragdoll_scene::Bike::parse(&bytes).map(|b| b.mesh)
    }

    /// The wreck bike's part and the rider's wreck set.
    fn wreck_files(disc: &mut Disc) -> Option<(phy::Part, phy::Wrecks)> {
        let names = archives(disc);
        let rider = names.iter().filter(|n| n.to_ascii_lowercase().ends_with("thq1.res")).min_by_key(|n| n.len())?.clone();
        let rider_file = disc.res(&rider).ok()?.read_suffix("mrider.phy").ok()?;
        let wreck_bike = names.iter().find_map(|n| disc.res(n).ok().and_then(|r| r.read_suffix("wreckbike.phy").ok()))?;
        Some((phy::Part::read_bytes(&wreck_bike, "PhysicsPart1"), phy::Wrecks::read_bytes(&rider_file)))
    }

    /// The ragdoll's kit as the shell builds it (c16_fly/r53_doll.rs's `kit`).
    fn doll_kit(disc: &mut Disc) -> Option<game_sim::ragdoll_ride::Kit> {
        let names = archives(disc);
        let rider_name = names.iter().filter(|n| n.to_ascii_lowercase().ends_with("thq1.res")).min_by_key(|n| n.len())?.clone();
        let res = disc.res(&rider_name).ok()?;
        let rider_file = res.read_suffix("mrider.phy").ok()?;
        let mut body = game_render::rider::Body::load(vec![disc.res(&rider_name).ok()?], "thq1", game_render::rider::Sex::Male, "", &[], game_sim::motion::Params::default())
            .expect("the rider's body loads");
        let model = game_render::psg::Model::parse(&res.read_suffix(&format!("{}.psg", body.geometry())).ok()?).expect("the model parses");
        let doll = body.ragdoll_rig(&model, &rider_file).expect("every part names a node");
        let mut kit = game_sim::ragdoll_ride::Kit::new(&rider_file, doll.rig);
        let col = names.iter().find_map(|n| disc.res(n).ok().and_then(|r| r.read_suffix("wreckbikef.col").ok()));
        kit.bike = col.as_deref().and_then(game_sim::ragdoll_ride::bike_sphere);
        kit.bike_mesh = col.as_deref().and_then(game_sim::ragdoll_scene::Bike::parse).map(Arc::new);
        Some(kit)
    }

    /// Every bone of `doll` put on the original's (c16_fly/r53_doll.rs's `put`).
    fn put_bones(ee: &Ee, a: u32, doll: &mut game_sim::ragdoll_ride::Down) {
        let f = |at: u32| F(ee.f32_at(at));
        let bits = |at: u32| Vf::from_bits([0, 4, 8, 12].map(|k| ee.u32_at(at + k)));
        let parts = ee.u32_at(a + 0x2f4);
        for (i, bone) in doll.ragdoll.bones.iter_mut().enumerate() {
            let b = ee.u32_at(parts + 0xb0 * i as u32 + 0xa4);
            read_body(ee, b, &mut bone.body);
            bone.mass = f(b + 0x0c);
            bone.inertia = bits(b + 0x110);
            bone.reference = bits(b + 0x160);
        }
    }

    /// The split free09's files, read once, for a world each ride ([`Free09::world`]).
    struct Free09 {
        scene: Scene,
        trn: Vec<u8>,
        esb: Vec<u8>,
        read: Box<dyn Fn(&str) -> Result<Vec<u8>, String>>,
        area: Area,
    }

    impl Free09 {
        fn load(disc: &mut Disc) -> Free09 {
            let read = track_read(disc);
            let scene = Scene::parse(&read(".scn").unwrap()).expect("parse the scene");
            let leaf = scene.terrain_file.to_ascii_lowercase().replace(".trn", ".ps2.trn");
            let trn = read(leaf.rsplit('\\').next().unwrap()).unwrap();
            let t = &scene.terrain;
            let area = Area::new(F(t.width as f32), F(t.breadth as f32), t.width_scale, t.breadth_scale);
            let esb = read(".esb").unwrap();
            Free09 { scene, trn, esb, read: Box::new(read), area }
        }

        fn terrain(&self) -> Terrain<'_> {
            Terrain::parse(&self.trn).expect("parse the terrain")
        }

        /// The world as the shell reads it: terrain, props out of both archives, the trunks.
        fn world<'a>(&self, terrain: &'a Terrain<'a>) -> Wooded<Place<'a>> {
            let ground = Ground::new(terrain, &self.scene.terrain);
            let (props, _) = Props::load(&self.scene, |w: &str| (self.read)(w));
            let (trees, missed) = Trees::on_ground(&self.esb, &ground, &CurveTable::build()).expect("the ecosystem");
            assert!(missed.is_empty(), "free09_ss's trunks the port lacks: {missed:?}");
            Wooded { world: Place { ground, props }, trees }
        }
    }

    /// The original's rigid body at `b` read into `body` (c16_fly.rs's `read_body`).
    fn read_body(ee: &Ee, b: u32, body: &mut game_sim::biplane::Body) {
        body.enabled = ee.u32_at(b) != 0;
        body.inv_mass = F(ee.f32_at(b + 0x10));
        for (v, o) in [
            (&mut body.damping, 0x20),
            (&mut body.last_position, 0x50),
            (&mut body.position, 0x60),
            (&mut body.velocity, 0x70),
            (&mut body.last_force, 0x80),
            (&mut body.force, 0x90),
            (&mut body.accel, 0xa0),
            (&mut body.shock_peak, 0xb0),
            (&mut body.shock, 0xc0),
            (&mut body.step, 0xf0),
            (&mut body.inv_inertia, 0x120),
            (&mut body.ang_damping, 0x130),
            (&mut body.last_quat, 0x150),
            (&mut body.quat, 0x170),
            (&mut body.cofg, 0x180),
            (&mut body.moment, 0x190),
            (&mut body.last_moment, 0x1a0),
            (&mut body.rates, 0x1b0),
            (&mut body.ang_accel, 0x1c0),
            (&mut body.twist_peak, 0x1d0),
            (&mut body.twist, 0x1e0),
        ] {
            *v = quad(ee, b + o);
        }
    }

    /// The plane record at `p` off the image (c16_fly.rs's `seeded_plane_at`).
    #[allow(clippy::too_many_arguments)]
    fn seeded_plane_at(ee: &Ee, p: u32, plane: &Plane, rays: &Rays, hull: &track::Mesh, bike: Option<&track::Mesh>, area: Area, tables: &Tables) -> Flight {
        const BODY: u32 = 0x160;
        const ENGINE: u32 = 0x400;
        const TIRES: [u32; 3] = [0x408, 0x40c, 0x410];
        const FLOWN: u32 = 0x334;
        const PITCH_INTEGRAL: u32 = 0x584;
        const CRASH: u32 = 0x3b0;
        const CRASH_DOWN: u32 = 0x3b4;
        const CRASH_TIME: u32 = 0x3bc;
        const SPAWN: u32 = 0xe10;
        let word = |at: u32| F(ee.f32_at(at));
        let mut f = Flight::new(plane).with_rays(rays.clone()).with_hull(hull.clone());
        if let Some(mesh) = bike {
            f = f.with_bike(mesh.clone());
        }
        f.area = Some(area);
        read_body(ee, ee.u32_at(p + BODY), &mut f.body);
        for (tire, at) in f.tires.iter_mut().zip(TIRES) {
            let t = ee.u32_at(p + at);
            let flag = |o: u32| ee.u32_at(t + o) != 0;
            (tire.below, tire.held, tire.touching) = (flag(0x80), flag(0x84), flag(0x88));
            (tire.compression, tire.last_compression, tire.spring_force) = (word(t + 0x8c), word(t + 0x90), word(t + 0x94));
            (tire.angle, tire.spin) = (word(t + 0x120), word(t + 0x124));
            for (v, o) in [
                (&mut tire.offset, 0x50),
                (&mut tire.bottom, 0xa0),
                (&mut tire.ground, 0xc0),
                (&mut tire.normal, 0xd0),
                (&mut tire.contact, 0xe0),
                (&mut tire.hub, 0xf0),
                (&mut tire.low, 0x100),
                (&mut tire.contact_velocity, 0x110),
                (&mut tire.last_normal, 0x140),
                (&mut tire.slip, 0x170),
                (&mut tire.friction, 0x180),
            ] {
                *v = quad(ee, t + o);
            }
            tire.frame = [0x190, 0x1a0, 0x1b0].map(|o| quad(ee, t + o));
        }
        let e = ee.u32_at(p + ENGINE);
        let en = &mut f.engine;
        (en.power, en.rpm, en.thrust) = (word(e + 0x5c), word(e + 0x60), word(e + 0x6c));
        (en.prop_angle, en.note, en.clock) = (word(e + 0x48), word(e + 0x70), word(e + 0x74));
        f.attitude.flown = ee.u32_at(p + FLOWN) != 0;
        let pw = |o: u32| word(p + o);
        let pad = &mut f.pad;
        (pad.forward, pad.back, pad.elevator, pad.aileron, pad.rudder) = (pw(0x338), pw(0x33c), pw(0x340), pw(0x344), pw(0x348));
        let s = &mut f.surfaces;
        (s.throttle, s.brake, s.elevator, s.elevator_command) = (pw(0x34c), pw(0x350), pw(0x354), pw(0x358));
        (s.aileron, s.rudder, s.steer, s.pitch_integral) = (pw(0x35c), pw(0x360), pw(0x364), pw(PITCH_INTEGRAL));
        f.crash.reason = ee.u32_at(p + CRASH);
        f.crash.landed = ee.u32_at(p + CRASH_DOWN) != 0;
        f.crash.clock = pw(CRASH_TIME);
        if f.crash.reason != 0 {
            let y = F(phy::G) * (-f.wrecks.wreck_gravity * f.mass);
            f.gravity = Vf::new(0.0, y.0, 0.0, 1.0);
        }
        f.spawn = (quad(ee, p + SPAWN), quad(ee, p + SPAWN + 0x10));
        f.spawn_up = quad(ee, p + SPAWN + 0x20);
        let table = |name: &str| addr(name).unwrap_or_else(|why| panic!("{name}: {why}"));
        let (perm, g1) = (table("smooth_noise_perm"), table("smooth_noise_g1"));
        assert_eq!(ee.u32_at(table("smooth_noise_unbuilt")), 0, "the noise tables are not built in the image");
        f.noise = Some(SmoothNoise::from_tables(
            &std::array::from_fn(|k| ee.u32_at(perm + 4 * k as u32)),
            &std::array::from_fn(|k| F(ee.f32_at(g1 + 4 * k as u32))),
        ));
        f.rng = game_sim::rng::Rng::from_state(ee.read(table("rand_state"), 8) as u64);
        f.remeasure(&tables.ride.acos);
        f.aero.true_speed = f.tires.iter().any(|t| t.touching) || f.record.touching;
        f
    }

    /// The rider record `r` standing (c16_fly.rs's `standing_at`): only the chassis.
    fn standing_at(ee: &Ee, r: u32, phy: &Phy, col: &Arc<BikeCol>) -> Rider {
        let c = ee.u32_at(r + 0x7a4);
        let mounts = (quad(ee, ee.u32_at(r + 0x7b0) + 0xa0), quad(ee, ee.u32_at(r + 0x7b4) + 0xa0));
        let mut rider = Rider::new(phy, mounts, quad(ee, c + 0x60), Vf::new(0.0, 0.0, 1.0, 0.0), game_sim::trick::Set::default());
        rider.no_start_line();
        rider.carries_bike_col(Arc::clone(col));
        let node = ee.u32_at(c + 0x254);
        let ride = &mut rider.ride;
        ride.chassis.cofg_world = quad(ee, c + 0x60);
        ride.chassis.cofg = quad(ee, c + 0x190);
        ride.chassis.quat = quad(ee, c + 0x1a0);
        ride.node = [quad(ee, node + 0x80), quad(ee, node + 0x90), quad(ee, node + 0xa0)];
        ride.origin = quad(ee, node + 0xb0);
        rider
    }

    /// The rider record `rider` down as the image has it (c16_fly.rs's `wrecked_p2`), the wreck
    /// clock the image's, one frame in with the hands on the bars (as `r53_ride` sets it).
    fn wrecked(ee: &Ee, rider: u32, reason: u32, r: &mut Rider) {
        use game_sim::ride::Crash;
        let part = ee.u32_at(rider + 0x7a8);
        let (b, c) = (ee.u32_at(part + 0x110), ee.u32_at(part + 0x120));
        let w = r.wreckage.as_ref().expect("the rider's wreck files");
        let wreck = game_sim::trick::Wreck(reason as u8);
        let mut crash = Crash::begin(&r.ride, wreck, &w.part, w.inertia, &w.wrecks, None);
        let bike = &mut crash.bike;
        read_body(ee, b, &mut bike.body);
        bike.collider.cofg_world = quad(ee, c + 0xa0);
        bike.collider.normal_speed = F(ee.f32_at(c + 0x1d8));
        bike.collider.relative = quad(ee, c + 0x1e0);
        let rec = &mut bike.record;
        let flag = |o: u32| ee.u32_at(c + o) != 0;
        (rec.touching, rec.touching_other, rec.on_ground, rec.on_object) = (flag(0x40), flag(0x44), flag(0x48), flag(0x4c));
        (rec.swept_from, rec.swept_to) = (quad(ee, c + 0xd0), quad(ee, c + 0xe0));
        let n = ee.u32_at(c + 0xf8);
        rec.node = game_sim::contact::Node { rows: [0, 1, 2].map(|k| quad(ee, n + 0x80 + 16 * k)), origin: quad(ee, n + 0xb0) };
        crash.origin = crash.bike.origin();
        crash.clock = F(ee.f32_at(rider + 0x794));
        crash.holding = crash.clock < crash.throw.hand_hold_time;
        crash.landed = false;
        r.state.wreck = Some(wreck);
        r.crash = Some(crash);
    }

    /// The truck record `t` off the image into the settled one (c16_fly.rs's `seat_truck`).
    fn seat_truck(ee: &Ee, t: u32, parked: &mut game_sim::car::Parked) {
        let word = |at: u32| F(ee.f32_at(at));
        let flag = |at: u32| ee.u32_at(at) != 0;
        let m = &mut parked.machine;
        let b = ee.u32_at(t + 0x160);
        let body = &mut m.body;
        body.enabled = flag(b);
        body.inv_inertia = quad(ee, b + 0x120);
        parked.collision.collider.inv_inertia = quad(ee, ee.u32_at(t + 0x170) + 0x80);
        for (v, o) in [
            (&mut body.last_position, 0x50),
            (&mut body.position, 0x60),
            (&mut body.velocity, 0x70),
            (&mut body.last_force, 0x80),
            (&mut body.force, 0x90),
            (&mut body.accel, 0xa0),
            (&mut body.shock_peak, 0xb0),
            (&mut body.shock, 0xc0),
            (&mut body.step, 0xf0),
            (&mut body.last_quat, 0x150),
            (&mut body.quat, 0x170),
            (&mut body.moment, 0x190),
            (&mut body.last_moment, 0x1a0),
            (&mut body.rates, 0x1b0),
            (&mut body.ang_accel, 0x1c0),
            (&mut body.twist_peak, 0x1d0),
            (&mut body.twist, 0x1e0),
        ] {
            *v = quad(ee, b + o);
        }
        for (k, w) in m.wheels.iter_mut().enumerate() {
            let at = ee.u32_at(t + 0x548 + 4 * k as u32);
            w.mount = quad(ee, at + 0x80);
            let s = &mut w.s;
            (s.grounded, s.low_speed_grip, s.slipping, s.sliding, s.locked) = (flag(at + 0xc0), flag(at + 0x1e0), flag(at + 0x1e4), flag(at + 0x1e8), flag(at + 0x1ec));
            s.handoff = flag(at + 0xc8).then(|| word(at + 0xcc));
            (s.compression, s.last_compression, s.load) = (word(at + 0xdc), word(at + 0xe0), word(at + 0xe4));
            (s.angle, s.spin, s.torque, s.last_torque) = (word(at + 0x1a0), word(at + 0x1a4), word(at + 0x1f0), word(at + 0x1f4));
            (s.slip_ratio, s.slip_angle, s.slip_tan) = (word(at + 0x20c), word(at + 0x210), word(at + 0x214));
            (s.steer, s.side_ratio, s.camber) = (word(at + 0x260), word(at + 0x2b0), word(at + 0x9bc));
            for (v, o) in [(&mut s.contact, 0x140), (&mut s.velocity, 0x220), (&mut s.last_velocity, 0x230), (&mut s.force, 0x240), (&mut s.last_force, 0x250)] {
                *v = quad(ee, at + o);
            }
            (w.solid, w.sorted, w.terrain_held, w.lone_front) = (flag(at + 0xb4), flag(at + 0xb8), flag(at + 0xbc), flag(at + 0xc4));
            w.probes = ee.u32_at(at + 0xd8) as i32;
            for (v, o) in [
                (&mut w.lever, 0xf0),
                (&mut w.ground_point, 0x110),
                (&mut w.ground_normal, 0x120),
                (&mut w.car_normal, 0x130),
                (&mut w.upper, 0x150),
                (&mut w.lower, 0x160),
                (&mut w.point_velocity, 0x170),
                (&mut w.body_velocity, 0x180),
                (&mut w.local_velocity, 0x190),
                (&mut w.probe_normal, 0x1d0),
            ] {
                *v = quad(ee, at + o);
            }
            w.frame = game_sim::math::Mat4([0, 16, 32, 48].map(|i| quad(ee, at + 0x270 + i)));
        }
        let c = |o: u32| t + o;
        m.last_cofg = quad(ee, c(0x250));
        m.ground_velocity = quad(ee, c(0x2a0));
        (m.latched, m.latch) = (flag(c(0x2bc)), flag(c(0x2c0)));
        (m.grounded, m.was_grounded) = (flag(c(0x530)), flag(c(0x534)));
        (m.ground_speed, m.alpha, m.side_slip) = (word(c(0x55c)), word(c(0x560)), word(c(0x564)));
        (m.world_rates, m.velocity, m.forward, m.up, m.euler) = (quad(ee, c(0x570)), quad(ee, c(0x580)), quad(ee, c(0x590)), quad(ee, c(0x5a0)), quad(ee, c(0x5b0)));
        m.matrix = game_sim::math::Mat4([0, 16, 32, 48].map(|i| quad(ee, c(0x5c0 + i))));
        (m.launch.timer, m.launch.start) = (word(c(0x42c)), word(c(0x430)));
        let e = ee.u32_at(c(0x544));
        let d = &mut m.drivetrain;
        d.launch_boost = word(e + 0x6c);
        d.gear = ee.u32_at(e + 0xcc) as i32;
        (d.ratio, d.inv_ratio, d.wheel_rpm) = (word(e + 0xe4), word(e + 0xe8), word(e + 0xec));
        (d.converter_torque, d.multiplication, d.output_torque) = (word(e + 0xf4), word(e + 0xf8), word(e + 0xfc));
        (d.cursor_index, d.cursor_frac) = (ee.u32_at(e + 0x104), word(e + 0x108));
        (d.engine_torque, d.braking_torque) = (word(e + 0x110), word(e + 0x114));
        d.drive_torque = [0x118, 0x11c, 0x120, 0x124].map(|o| word(e + o));
        (d.rpm, d.slip_rpm) = (word(e + 0x128), word(e + 0x12c));
    }

    /// What a ride keeps of a tick: the truck awake and its place, and whether P2 is still down.
    #[derive(Clone, Copy, Debug, PartialEq)]
    struct Tick {
        awake: bool,
        truck: [u32; 3],
        down: bool,
    }

    fn tick_of(sim: &Sim, p2: &Rider) -> Tick {
        let c = &sim.parked_cars[0];
        let at = c.machine.body.position;
        Tick { awake: c.awake(), truck: [0, 1, 2].map(|k| at.0[k].to_bits()), down: p2.crash.is_some() }
    }

    /// **R53 in split screen** (T21): R53's own image ridden as c16_fly.rs's `r53_ride` rides it in a
    /// lone Sim (P1 in the plane seeded off the image on idle pads, its rider standing at its bike;
    /// P2 down with reason 4 and its ragdoll, the bones put on the original's before each tick to
    /// row 385; free09's truck parked at its map spot and put as the image holds it; the capture's
    /// frame times over the split free09), and beside it the same in split screen: seat 0 flies the
    /// plane, seat 1 is P2 down. The two rides' truck is awake on the same rows 350..=385, the lone
    /// Sim's on the rows c16_fly.rs's R53 tests hold it to (woken on 358 as the original's, asleep
    /// 364..=373, woken again on 374), and it sits at the same place bit for bit on each.
    #[test]
    fn split_screen_rides_r53s_image_with_the_truck_awake_on_a_lone_sims_ticks() {
        let Some(mut orig) = image() else { return };
        let Some((first, dts)) = frame_times() else { return };
        let Ok(mut disc) = Disc::open_configured() else {
            skip("no disc configured");
            return;
        };
        let dt = |t: u32| F(dts[(u64::from(t + 1) - first) as usize]);
        let ee = image().unwrap();
        let machines = {
            let name = disc.entries().iter().find(|e| e.name.eq_ignore_ascii_case("machine.res")).expect("machine.res").name.clone();
            disc.res(&name).expect("machine.res")
        };
        let plane = Plane::read_bytes(&machines.read_suffix(phy::BIPLANE_PHY).expect("biplane.phy"));
        let rays = Rays::of(&track::Rays::parse(&machines.read_suffix(flight_search::BIPLANE_RAYS).expect("biplanem.col")).expect("its rays"));
        let hull = track::Mesh::parse(&machines.read_suffix(game_sim::flight::HULL).expect("biplanef.col")).expect("its hull");
        use game_sim::car::{Car, Kind as CarKind, Parked};
        let kind = CarKind::MonsterTruck;
        let car = Arc::new(Car::read_bytes(&machines.read_suffix(kind.phy()).expect("the truck's .phy"), kind));
        // B106: the model the shell builds a split-screen truck off, monstertruck_ss, as R53's is (R69).
        let model = crate::vehicle::CarRide::for_players(crate::vehicle::Machine::Monster, 0, 2, None, &mut |n| machines.read_suffix(n).ok()).expect("the truck").model;
        let truck_rays = track::Rays::parse(&machines.read_suffix(kind.rays()).expect("the truck's rays")).expect("its rays");
        let truck_hull = Arc::new(track::Mesh::parse(&machines.read_suffix(kind.hull()).expect("the truck's hull")).expect("its hull"));
        let tables = Arc::new(Tables::build());
        let (phy, col) = bike(&mut disc, &tables);
        let col = Arc::new(col);
        let mesh = bike_box(&mut disc);
        let wreck_mesh = wreck_hull(&mut disc);
        let (part, wrecks) = wreck_files(&mut disc).expect("the rider's wreck files on the disc");
        let kit = Arc::new(doll_kit(&mut disc).expect("the ragdoll's kit on the disc"));
        let free09 = Free09::load(&mut disc);
        assert_eq!(ee.u32_at(P2 + 0x748), 4, "P2's wreck reason in the image");
        let p2 = || {
            let mut r = standing_at(&ee, P2, &phy, &col);
            r.carries_wreck(part.clone(), wrecks.clone(), game_sim::ride::WRECK_INERTIA);
            wrecked(&ee, P2, 4, &mut r);
            r.carries_ragdoll(Arc::clone(&kit));
            r
        };
        let flight = || {
            let f = seeded_plane_at(&ee, PLANE, &plane, &rays, &hull, mesh.as_ref(), free09.area, &tables);
            match wreck_mesh.clone() {
                Some(w) => f.with_wreck_hull(w),
                None => f,
            }
        };
        let truck = |world: &mut Wooded<Place<'_>>| {
            let t = &tables.ride;
            let mut p = Parked::settled(Arc::clone(&car), &model, Rays::of(&truck_rays), Arc::clone(&truck_hull), world, Vf::new(4688.0, 135.0, 3838.0, 1.0), Vf::new(0.0, 0.0, -1.0, 0.0), &t.acos, &t.curve);
            assert!(!p.awake(), "the truck settled and asleep");
            seat_truck(&ee, TRUCK, &mut p);
            p
        };
        // P2's bones entered on the wreck, as `r53_ride` enters them.
        let enter = |r: &mut Rider, world: &mut Wooded<Place<'_>>| {
            let crash = r.crash.as_ref().unwrap();
            let (kit, wrecks) = (r.ragdoll_kit.clone().unwrap(), r.wreckage.as_ref().unwrap().wrecks.clone());
            let doll = game_sim::ragdoll_ride::Down::enter(&kit, &r.ride.transform(), crash, crash.throw, 4, &wrecks, &mut game_sim::rng::Rng::default(), world);
            r.ragdoll = Some(doll);
        };
        let pads = [Report::idle(), Report::missing()];

        // The lone Sim, as `r53_ride`: P1 flies, P2 is its other player.
        let terrain = free09.terrain();
        let mut lone_world = free09.world(&terrain);
        let mut sim = Sim::with_rider(0x5272, Arc::clone(&tables), phy.clone(), standing_at(&ee, P1, &phy, &col));
        sim.add_player(phy.clone(), p2());
        sim.plane = Some(flight());
        let parked = truck(&mut lone_world);
        sim.park_cars(vec![parked]);
        enter(&mut sim.others[0].rider, &mut lone_world);
        sim.poll(dt(FROM), &pads);

        // Split screen: seat 0 flies the plane (its garage takes the flight, as online's follows a
        // seat's, N17), seat 1 is P2 down; both seats hold the one truck (F72).
        let split_world = free09.world(&terrain);
        let seats = vec![Sim::with_rider(0x5272, Arc::clone(&tables), phy.clone(), standing_at(&ee, P1, &phy, &col)), Sim::with_rider(0x5272, Arc::clone(&tables), phy.clone(), p2())];
        let mut world = World { place: split_world, seats: seats.into_iter().map(super::seat).collect(), tape: None, played_dt: None, bike_order: Default::default() };
        world.seats[0].sim.plane = Some(flight());
        let s0 = &mut world.seats[0];
        s0.garage.follow(&s0.sim);
        world.seats[0].sim.plane = None;
        let parked = truck(&mut world.place);
        for s in &mut world.seats {
            s.sim.park_cars(vec![parked.clone()]);
        }
        enter(&mut world.seats[1].sim.rider, &mut world.place);
        for s in &mut world.seats {
            let reports = s.reports;
            s.sim.poll(dt(FROM), &reports);
        }

        let (mut lone, mut split) = (Vec::new(), Vec::new());
        for t in FROM..=HELD {
            if t > FROM {
                orig.call(NODE_UPDATE, &[u64::from(NODE)], &[dt(t - 1).0], 2_000_000_000);
            }
            put_bones(&orig, P2_BODY, sim.others[0].rider.ragdoll.as_mut().expect("the lone Sim's P2's bones"));
            put_bones(&orig, P2_BODY, world.seats[1].sim.rider.ragdoll.as_mut().expect("seat 1's bones"));
            let controls = sim.poll(dt(t), &pads);
            sim.step(dt(t), &controls, &mut lone_world);
            world.simulate(dt(t), Input::default(), &mut Default::default());
            assert!(sim.plane.is_some(), "tick {t}: the lone Sim's P1 flies on");
            assert!(world.seats[0].garage.flight_flown().is_some(), "tick {t}: seat 0 flies on");
            let s = &world.seats[1].sim;
            assert_eq!(world.seats[0].sim.parked_cars.first().map(|p| p.machine.body.position), s.parked_cars.first().map(|p| p.machine.body.position), "tick {t}: the seats hold one truck");
            lone.push(tick_of(&sim, &sim.others[0].rider));
            split.push(tick_of(s, &s.rider));
        }
        // Tick `t` ends on row `t + 1`.
        let row = |k: usize| FROM + 1 + k as u32;
        let woken = |ticks: &[Tick]| (ticks.iter().enumerate()).filter(|(_, t)| t.awake).map(|(k, _)| row(k)).collect::<Vec<_>>();
        println!("truck awake on rows {:?} in a lone Sim, {:?} in split screen", woken(&lone), woken(&split));
        assert!(lone.iter().chain(&split).all(|t| t.down), "P2 stays down to row 385");
        let at = |f: u32| lone[(f - FROM - 1) as usize];
        assert!((350..358).all(|f| !at(f).awake) && at(358).awake, "the lone Sim's truck wakes on row 358 (awake on rows {:?})", woken(&lone));
        assert!((364..374).all(|f| !at(f).awake) && at(374).awake, "the lone Sim's truck sleeps 364..=373 and wakes on 374 (awake on rows {:?})", woken(&lone));
        for (k, (l, s)) in lone.iter().zip(&split).enumerate() {
            assert_eq!(s.awake, l.awake, "row {}: the truck awake in split screen {}, in a lone Sim {}", row(k), s.awake, l.awake);
            assert_eq!(s.truck, l.truck, "row {}: the truck at {:?} in split screen, {:?} in a lone Sim", row(k), s.truck.map(f32::from_bits), l.truck.map(f32::from_bits));
        }
    }

    /// B106: in split screen the shell builds a car's physics off its `_ss` model, as the original
    /// builds R53's truck (R69): the monster truck's own and in-play copies take
    /// `monstertruck_ss`'s bounds, and a one-player ride keeps `monstertruck`'s. The plane's and
    /// the helicopter's `_ss` models stand them at the same height (their models' bounds' centre,
    /// all their physics reads off a model), so the fliers need no split-screen pick.
    #[test]
    fn split_screen_monster_truck_is_built_off_monstertruck_ss() {
        use crate::vehicle::{CarRide, InPlay, Machine, Spawn};
        assert_eq!(Machine::Monster.physics_model(0, 2), "monstertruck_ss");
        assert_eq!(Machine::Monster.physics_model(1, 2), "monstertruck2_ss");
        assert_eq!(Machine::Monster.physics_model(0, 1), "monstertruck");
        assert_eq!(Machine::Monster.physics_model(1, 1), "monstertruck2");
        let Ok(mut disc) = Disc::open_configured() else {
            skip("no disc configured");
            return;
        };
        let name = disc.entries().iter().find(|e| e.name.eq_ignore_ascii_case("machine.res")).expect("machine.res").name.clone();
        let machines = disc.res(&name).expect("machine.res");
        let read = &mut |n: &str| machines.read_suffix(n).ok();
        let model = |n: &str, read: &mut dyn FnMut(&str) -> Option<Vec<u8>>| game_sim::car::CarModel::read(&read(n).expect(n)).expect(n);
        let plain = model("monstertruck\\anim\\monstertruck.psg", read);
        let ss = model("monstertruck\\anim\\monstertruck_ss.psg", read);
        assert_ne!(plain.bounds, ss.bounds, "the two models' bounds differ");
        let built = |players: usize, read: &mut dyn FnMut(&str) -> Option<Vec<u8>>| CarRide::for_players(Machine::Monster, 0, players, None, read).expect("the truck").model;
        assert_eq!(built(2, read), ss, "a split-screen truck is built off monstertruck_ss");
        assert_eq!(built(3, read), ss, "so is one on a ride of three");
        assert_eq!(built(1, read), plain, "a one-player truck is built off monstertruck");
        assert_eq!(CarRide::new(Machine::Monster, 0, None, read).expect("the truck").model, plain, "CarRide::new is one player's");
        let kit = |players: usize, read: &mut dyn FnMut(&str) -> Option<Vec<u8>>| {
            crate::vehicle::car_kit_for(players, read).into_iter().find(|c| c.machine == Machine::Monster && c.livery == 0).expect("the kit's truck").model
        };
        assert_eq!(kit(2, read), ss, "the split-screen garage's truck");
        assert_eq!(kit(1, read), plain, "the one-player garage's truck");
        // The truck the original parks in play (free09's), settled on a flat floor.
        let tables = game_sim::ride::Tables::build();
        let spots = [(0, Machine::Monster, Spawn { at: Vf::new(0.0, 0.0, 0.0, 1.0), facing: Vf::new(0.0, 0.0, 1.0, 0.0) })];
        let in_play = |players: usize, read: &mut dyn FnMut(&str) -> Option<Vec<u8>>| {
            let mut floor = game_sim::world::Flat { y: F(0.0), ..Default::default() };
            let mut parked = InPlay::settled_for(players, &spots, &vec![false; players], read, &mut floor, &tables, 0, &[]);
            let mut sim = Sim::new(0xb106);
            parked.hand_to(&mut sim, &vec![crate::vehicle::Kind::Bike; players]);
            sim.parked_cars.first().map(|p| p.model.bounds)
        };
        assert_eq!(in_play(2, read), Some(ss.bounds), "the split-screen in-play truck");
        assert_eq!(in_play(1, read), Some(plain.bounds), "the one-player in-play truck");
        // The fliers: every one of their `_ss` models stands them as their own does.
        for (a, b) in [
            ("biplane\\anim\\biplane.psg", "biplane\\anim\\biplane_ss.psg"),
            ("biplane\\anim\\biplane2.psg", "biplane\\anim\\biplane2_ss.psg"),
            ("helicopter\\anim\\kiowa.psg", "helicopter\\anim\\kiowa_ss.psg"),
            ("helicopter\\anim\\kiowa2.psg", "helicopter\\anim\\kiowa2_ss.psg"),
        ] {
            let lift = |n: &str, read: &mut dyn FnMut(&str) -> Option<Vec<u8>>| game_sim::flight::spawn_lift(&read(n).expect(n)).expect(n);
            assert_eq!(lift(a, read), lift(b, read), "{a} and {b} stand the flier at the same height");
        }
    }
}

//! A world's tiles dressed (MD15): every tile's props, ecosystem and path cars, each read from the
//! tile's own folder and moved by the tile's offset, loaded and let go by distance as the riders go.
//!
//! The ground streams the same way ([`crate::worlds::GroundStream`]); this is what stands on it.
//! A tile within [`Reach::load`] of a rider is built on a thread of its own, nearest first: its
//! scene's props (the world's `drop`ped sections left out), its ecosystem stood on its own terrain,
//! both less what stands outside the tile's keep (V125), and the models of the cars its `.toy` drives, all into an [`Assets`] of its own. The shell takes
//! that in under the tile's name ([`Assets::take_in`]), so two tiles' `Model1` are two models, and
//! lets it go again ([`Assets::let_go`]) once the tile is past [`Reach::drop`] of every rider.
//!
//! Every tile is dressed this way, the home tile too: in a world nothing is the home tile's alone
//! but its light and sky.

use crate::ground;
use crate::worlds::{self, WorldMod, WorldPiece};
use game_render::eco::{Grove, Lod};
use game_render::scene::{self as view, Placement};
use game_render::toy::{self, Traffic};
use game_render::world::{Assets, Taken};
use game_render::ini;
use game_sim::tiles::{Reach, Tile, Tiled};
use std::collections::HashMap;
use game_sim::track;
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Condvar, Mutex};

/// One tile's dressing as its builder made it: everything in world feet, every model name the
/// tile's own ([`prefix`]).
pub struct Built {
    pub index: usize,
    pub assets: Assets,
    pub props: Vec<Placement>,
    pub grove: Option<Grove>,
    /// The cars' models, by their names in the tile's own folder.
    pub cars: usize,
    /// Its `.toy`'s cars and their wheels, read here off the ride's thread (P342: free06's 23 cars
    /// took the iPhone's ride a 160 ms frame to read), or `None` when a car presamples the ground,
    /// which [`take`] stands it on.
    pub traffic: Option<(Traffic, Vec<Option<toy::Wheels>>)>,
    /// What did not come out, for the log.
    pub notes: Vec<String>,
}

/// A tile's dressing as the ride holds it.
pub struct Dressed {
    pub index: usize,
    pub prefix: String,
    /// Its props, moved and named for the ride's [`Assets`].
    pub props: Vec<Placement>,
    pub grove: Option<Grove>,
    /// Its `.toy`'s cars, driving in the tile's own feet ([`Dressed::shift`] places them).
    pub traffic: Traffic,
    /// The tile's offset, `x` and `z`.
    pub shift: [f32; 2],
    /// What the ride's assets took in for it.
    pub taken: Taken,
    /// Each car's last pose, in world feet, for [`Dressed::cars_near`].
    pub posed: Vec<Option<game_render::mat::M4>>,
    /// Each car's wheels (V82), `None` for a car with none, for [`Dressed::wheel_poses`].
    pub wheels: Vec<Option<toy::Wheels>>,
    /// Each car's ground on its clock's grid, kept from picture to picture (V96, MD45, [`toy::Path::pose_kept`]).
    pub grounds: Vec<toy::Kept>,
}

/// How near a camera a world's car is posed every picture (MD28). A car is posed by replaying
/// [`toy::WARM`] scene steps, which were a ground query each, so 29 cars on a world were 1,400 queries
/// and 3 to 13 ms a picture (MD45 keeps the ground on the clock's grid, three or four queries a
/// car a picture); past it, a car posed every [`CARS_FAR_EVERY`]th picture moves under two pixels
/// between poses at 1080p.
pub const CARS_NEAR: f32 = 1500.0;

/// How often a car past [`CARS_NEAR`] is posed: every this many pictures, the cars staggered — 15 a
/// second at 60, beside the original's 30 scene steps a second.
pub const CARS_FAR_EVERY: u64 = 4;

impl Dressed {
    /// Every car's model, by its name in the ride's assets, and where it is in the world, `elapsed`
    /// seconds of the scene's clock in, on `ground` asked in world feet, as [`toy::Traffic::placed`]
    /// poses them; but each car past [`CARS_NEAR`] of every `eyes` (world `x`, `z`) keeps its last
    /// pose but on every [`CARS_FAR_EVERY`]th `picture`. A pose is a function of the clock alone,
    /// so a car posed late is where it would have been: nothing here is the simulation's.
    ///
    /// A car `woken` answers for is drawn where it says instead, every picture: the shell answers
    /// for every car with the simulation's pose ([`sim_pose`], B79: its collision's, a woken
    /// `HasPhysics` car's body's too, MD153a), so the clip's own pose is left for a tile whose cars
    /// the simulation does not hold, and the first picture before a tick.
    pub fn cars_near(
        &mut self,
        elapsed: f64,
        eyes: &[[f32; 2]],
        picture: u64,
        ground: &mut dyn FnMut(game_render::mat::V3, [f32; 2]) -> (game_render::mat::V3, game_render::mat::V3),
        woken: &dyn Fn(usize) -> Option<game_render::mat::M4>,
    ) -> Vec<(String, game_render::mat::M4)> {
        let shift = self.shift;
        self.posed.resize(self.traffic.cars.len(), None);
        self.grounds.resize_with(self.traffic.cars.len(), Default::default);
        let mut out = Vec::with_capacity(self.traffic.cars.len());
        for (i, (((car, path), posed), kept)) in self.traffic.cars.iter().zip(&mut self.posed).zip(&mut self.grounds).enumerate() {
            let near = |m: &game_render::mat::M4| {
                let at = [m.0[3][0], m.0[3][2]];
                eyes.iter().any(|e| (at[0] - e[0]).hypot(at[1] - e[1]) < CARS_NEAR)
            };
            let due = match posed {
                Some(m) => near(m) || (picture + i as u64) % CARS_FAR_EVERY == 0,
                None => true,
            };
            if let Some(m) = woken(i) {
                *posed = Some(m);
            } else if due {
                let at = toy::clock(elapsed, car.time_scale, path.last());
                let mut m = path.pose_kept(car, at, toy::SCENE_STEP * car.time_scale, &mut |p| ground(p, shift), kept).transform;
                m.0[3][0] += shift[0];
                m.0[3][2] += shift[1];
                *posed = Some(m);
            }
            if let Some(m) = posed {
                out.push((format!("{}{}", self.prefix, car.stem()), *m));
            }
        }
        out
    }

    /// Every car's palette with its wheels turned `elapsed` seconds in (V82), one for each of
    /// [`Dressed::cars_near`]'s cars and in its order: `None` for a car with no wheels, and for one
    /// past [`CARS_NEAR`] of every `eyes`, which is drawn as its file has it. Each with its wheels, for
    /// the software path's [`toy::Wheels::reskin`].
    pub fn wheel_poses(&self, elapsed: f64, eyes: &[[f32; 2]], assets: &Assets) -> Vec<Option<(Vec<game_render::mat::M4>, toy::Wheels)>> {
        self.traffic
            .cars
            .iter()
            .zip(&self.posed)
            .enumerate()
            .map(|(i, ((car, path), posed))| {
                let m = (*posed)?;
                let wheels = self.wheels.get(i)?.as_ref()?;
                let near = eyes.iter().any(|e| (m.0[3][0] - e[0]).hypot(m.0[3][2] - e[1]) < CARS_NEAR);
                let model = &assets.models.get(&format!("{}{}", self.prefix, car.stem()))?.model;
                near.then(|| (wheels.palette_at(model, car, path, elapsed), wheels.clone()))
            })
            .collect()
    }
}

/// The name a tile's models are taken in under: `<tile>::<model>`.
pub fn prefix(tile: &Tile) -> String {
    format!("{}::", tile.name)
}

/// Build tile `index`'s dressing from its folder.
pub fn build(piece: &WorldPiece, index: usize, lod: Lod) -> Result<Built, String> {
    let Some(scene) = &piece.scene else { return Err("a join has nothing on it".into()) };
    let archives = piece.archives()?;
    // The scene as the world's find read it (MD18), else off the folder.
    let bytes = match &piece.scene_bytes {
        Some(kept) => kept.to_vec(),
        None => worlds::scene_of(&archives[0])?.2,
    };
    let text = worlds::without_sections(&ini::text(&bytes), &piece.dropped);
    let mut look = view::Scene::parse(&text);
    let mut assets = Assets::default();
    let mut notes = Vec::new();
    let mut names: Vec<String> = look.models.iter().map(|p| p.model.clone()).collect();
    names.sort();
    names.dedup();
    let missing = names.iter().filter(|n| !assets.load_placed(&archives, n)).count();
    if missing > 0 {
        notes.push(format!("{missing} of {} models missing", names.len()));
    }
    // Its trees and bushes, stood on its own terrain in its own feet, as the tile ridden alone has them.
    let terrain = crate::track_mods::terrain_bytes(&archives[0], &scene.terrain_file);
    let grove = match terrain.as_deref().map_err(|e| e.clone()).and_then(track::Terrain::parse) {
        Ok(terrain) => match Grove::load(&archives, &look, &scene.terrain, &terrain, &mut assets) {
            Ok(g) => g,
            Err(e) => {
                notes.push(format!("ecosystem: {e}"));
                None
            }
        },
        Err(e) => {
            notes.push(format!("ecosystem: {e}"));
            None
        }
    };
    // The cars its `.toy` drives: their models, and their clips too unless one is stood on the
    // ground, which is the ride's and waits for its thread.
    let mut cars = 0;
    if let Ok(toy_text) = archives[0].read_suffix(&format!("{}.toy", piece.stem)) {
        for car in toy::cars(&ini::text(&toy_text)).iter() {
            cars += assets.load_placed(&archives, car.stem()) as usize;
        }
    }
    let mut grounded = false;
    let traffic = Traffic::load(&archives, &piece.stem, &mut |p| {
        grounded = true;
        (p, game_render::mat::v3(0.0, 1.0, 0.0))
    });
    let traffic = (!grounded).then(|| {
        let wheels = wheels_of(&traffic, &assets, "");
        (traffic, wheels)
    });
    // What stands outside the tile's keep stands over ground the world gives a join or a neighbour
    // (MD27): on a national cut to its track, most of its trees, which floated over the join's blend
    // (V125). The tile's own props and plants are left out there, as its collision shapes are.
    let cut = worlds::cut_look(&mut look, &piece.tile);
    let kept = worlds::keep_feet(piece.tile.keep, piece.tile.spacing);
    let mut grove = grove;
    let cut_plants = grove.as_mut().map_or(0, |g| g.retain(|p| worlds::inside(kept, p.pos.x, p.pos.z)));
    if cut + cut_plants > 0 {
        notes.push(format!("{cut} models and {cut_plants} plants outside its keep left out"));
    }
    let [dx, dz] = piece.tile.at.map(|a| a.0);
    let prefix = prefix(&piece.tile);
    let props: Vec<Placement> = std::mem::take(&mut look.models)
        .into_iter()
        .filter(|p| assets.models.contains_key(&p.model))
        .map(|mut p| {
            p.pos.x += dx;
            p.pos.z += dz;
            p.model = format!("{prefix}{}", p.model);
            p
        })
        .collect();
    let grove = grove.map(|mut g| {
        for plant in &mut g.ecosystem.plants {
            plant.pos.x += dx;
            plant.pos.z += dz;
        }
        for name in g.models.iter_mut().chain(&mut g.billboards).chain(&mut g.matched).chain(&mut g.cut) {
            *name = format!("{prefix}{name}");
        }
        g.lod = lod;
        g
    });
    Ok(Built { index, assets, props, grove, cars, traffic, notes })
}

#[derive(Clone, Copy, PartialEq)]
enum Held {
    Out,
    Asked,
    In,
}

/// What a [`DressStream`] asks of the ride: a tile to take in, or one to let go.
pub enum Change {
    Add(Built),
    Drop(usize),
}

/// The world's tiles dressed by distance, as [`crate::worlds::GroundStream`] streams the ground.
pub struct DressStream {
    tiles: Vec<Tile>,
    reach: Reach,
    held: Vec<Held>,
    work: Arc<(Mutex<(Vec<usize>, bool)>, Condvar)>,
    built: Receiver<(usize, Result<Built, String>)>,
    log: Vec<String>,
    /// B161: the browser's dresser, which has no thread to run on: the tiles, their detail and where
    /// a dressed tile goes. Each update dresses the nearest tile asked ([`DressStream::update`]).
    #[cfg(target_arch = "wasm32")]
    here: (Vec<WorldPiece>, Lod, std::sync::mpsc::Sender<(usize, Result<Built, String>)>),
}

impl DressStream {
    /// The stream, and the tiles it dressed before the ride: those within `reach.load` of `near`,
    /// built on every core.
    pub fn start(w: &WorldMod, reach: Reach, near: &[[f32; 2]], lod: Lod) -> (DressStream, Vec<Built>) {
        let pieces: Vec<WorldPiece> = w.pieces[..w.tile_count].to_vec();
        let tiles: Vec<Tile> = pieces.iter().map(|p| p.tile.clone()).collect();
        let first: Vec<usize> = (0..tiles.len()).filter(|&i| worlds::nearest(&tiles[i], near) <= reach.load.0).collect();
        let threads = crate::thread::available_parallelism().map_or(4, |n| n.get()).min(first.len()).max(1);
        let mut ready: Vec<(usize, Result<Built, String>)> = crate::thread::scope(|scope| {
            let jobs: Vec<_> = (0..threads)
                .map(|t| {
                    let (first, pieces) = (&first, &pieces);
                    scope.spawn(move || first.iter().skip(t).step_by(threads).map(|&i| (i, build(&pieces[i], i, lod))).collect::<Vec<_>>())
                })
                .collect();
            jobs.into_iter().flat_map(|j| j.join().expect("a tile's dresser")).collect()
        });
        ready.sort_by_key(|(i, _)| *i);
        let work = Arc::new((Mutex::new((Vec::new(), false)), Condvar::new()));
        let (send, built) = channel();
        #[cfg(not(target_arch = "wasm32"))]
        let theirs = work.clone();
        #[cfg(not(target_arch = "wasm32"))]
        std::thread::spawn(move || {
            loop {
                let next = {
                    let (lock, wake) = &*theirs;
                    let mut todo = lock.lock().expect("the dressing's work");
                    while todo.0.is_empty() && !todo.1 {
                        todo = wake.wait(todo).expect("the dressing's work");
                    }
                    if todo.1 {
                        return;
                    }
                    todo.0.pop().expect("work")
                };
                if send.send((next, build(&pieces[next], next, lod))).is_err() {
                    return;
                }
            }
        });
        let mut stream = DressStream {
            held: vec![Held::Out; tiles.len()],
            tiles,
            reach,
            work,
            built,
            log: Vec::new(),
            #[cfg(target_arch = "wasm32")]
            here: (pieces, lod, send),
        };
        let out = ready.into_iter().filter_map(|(i, r)| stream.arrived(i, r)).collect();
        (stream, out)
    }

    fn arrived(&mut self, i: usize, built: Result<Built, String>) -> Option<Built> {
        let name = &self.tiles[i].name;
        self.held[i] = Held::In;
        match built {
            Ok(b) => {
                let plants = b.grove.as_ref().map_or(0, |g| g.ecosystem.plants.len());
                let notes = if b.notes.is_empty() { String::new() } else { format!(" ({})", b.notes.join("; ")) };
                self.log.push(format!(
                    "world props: {name} built, {} props, {plants} plants, {} car models{notes}",
                    b.props.len(),
                    b.cars
                ));
                Some(b)
            }
            Err(e) => {
                self.log.push(format!("world props: {name} not drawn: {e}"));
                None
            }
        }
    }

    /// Ask for the tiles within reach of `near` nearest first, take what the builder finished, and
    /// let go of the tiles past reach. Nothing waits: a tile's props come in a frame or two late
    /// rather than the ride stopping for them.
    pub fn update(&mut self, near: &[[f32; 2]]) -> Vec<Change> {
        let gaps: Vec<f32> = self.tiles.iter().map(|t| worlds::nearest(t, near)).collect();
        let mut out = Vec::new();
        {
            let (lock, wake) = &*self.work;
            let mut todo = lock.lock().expect("the dressing's work");
            for &i in &todo.0 {
                self.held[i] = Held::Out;
            }
            let mut want: Vec<usize> = (0..self.tiles.len()).filter(|&i| self.held[i] == Held::Out && gaps[i] <= self.reach.load.0).collect();
            want.sort_by(|a, b| gaps[*b].total_cmp(&gaps[*a]));
            for &i in &want {
                self.held[i] = Held::Asked;
            }
            todo.0 = want;
            // B161: the page dresses the nearest tile asked, here, as the desktop's dresser would.
            #[cfg(target_arch = "wasm32")]
            if let Some(i) = todo.0.pop() {
                let _ = self.here.2.send((i, build(&self.here.0[i], i, self.here.1)));
            }
            wake.notify_one();
        }
        while let Ok((i, r)) = self.built.try_recv() {
            if gaps[i] > self.reach.drop.0 {
                self.held[i] = Held::Out;
            } else if let Some(b) = self.arrived(i, r) {
                out.push(Change::Add(b));
            }
        }
        for i in 0..self.tiles.len() {
            if self.held[i] == Held::In && gaps[i] > self.reach.drop.0 {
                self.held[i] = Held::Out;
                self.log.push(format!("world props: {} dropped", self.tiles[i].name));
                out.push(Change::Drop(i));
            }
        }
        out
    }

    /// The lines building and dropping wrote since the last call.
    pub fn take_log(&mut self) -> Vec<String> {
        std::mem::take(&mut self.log)
    }
}

impl Drop for DressStream {
    fn drop(&mut self) {
        let (lock, wake) = &*self.work;
        if let Ok(mut todo) = lock.lock() {
            todo.1 = true;
            wake.notify_one();
        }
    }
}

/// Take a built tile into the ride: its models and textures into `assets` under its name, and its
/// cars onto their clips, stood on `ground` (asked in world feet).
pub fn take(
    b: Built,
    w: &WorldMod,
    assets: &mut Assets,
    ground: &mut dyn FnMut(game_render::mat::V3, [f32; 2]) -> (game_render::mat::V3, game_render::mat::V3),
) -> Dressed {
    let piece = &w.pieces[b.index];
    let prefix = prefix(&piece.tile);
    let shift = piece.tile.at.map(|a| a.0);
    let taken = assets.take_in(b.assets, &prefix);
    let (traffic, wheels) = b.traffic.unwrap_or_else(|| {
        let traffic = match piece.archives() {
            Ok(archives) => Traffic::load(&archives, &piece.stem, &mut |p| ground(p, shift)),
            Err(_) => Traffic::default(),
        };
        let wheels = wheels_of(&traffic, assets, &prefix);
        (traffic, wheels)
    });
    Dressed { index: b.index, prefix, props: b.props, grove: b.grove, traffic, shift, taken, posed: Vec::new(), wheels, grounds: Vec::new() }
}

/// A world's moving things for the simulation (MD153): every tile's path cars and their physics
/// objects, its animated toys and its knockable props, each read from the tile's own folder and
/// moved by the tile's offset, one tile after another in the world's order.
pub struct Moving {
    pub traffic: game_sim::traffic::Traffic,
    /// The toys, each model `prefix`ed + `toy:` in the ride's assets, which hold it for the ride.
    pub animated: game_render::animated_toy::Animated,
    /// Every tile's scene models, moved, one tile after another: what the props' bodies number
    /// ([`game_sim::prop_set::PropSet::models`]).
    pub models: Vec<track::Placement>,
    /// What each tile said, for the log.
    pub notes: Vec<String>,
    /// Where each tile's cars begin in [`Moving::traffic`], and how many, by the tile's index
    /// (MD153a): `None` for a tile with nothing on it. [`Dressed::cars_near`]'s car `k` of tile `i` is
    /// the simulation's car `first + k`, when the counts agree.
    pub car_firsts: Vec<Option<(usize, usize)>>,
}

/// Read a world's [`Moving`] things: every tile, whatever is near, so two seats that load the
/// world hold the same ones (the props' edge and the woken cars' put-back are the world's `edge`).
/// The toys' models go into `assets` for the ride.
pub fn moving(w: &WorldMod, edge: game_sim::prop_world::Edge, bike_frame: Option<Arc<track::Mesh>>, assets: &mut Assets) -> Moving {
    use game_render::animated_toy::Animated;
    use ps2_float::F;
    let mut out = Moving {
        traffic: game_sim::traffic::Traffic::default(),
        animated: Animated::default(),
        models: Vec::new(),
        notes: Vec::new(),
        car_firsts: vec![None; w.tile_count],
    };
    let area = game_sim::biplane::Area { width: edge.max[0], depth: edge.max[1] };
    for (index, piece) in w.pieces[..w.tile_count].iter().enumerate() {
        let Some(scene) = &piece.scene else { continue };
        let mut archives = match piece.archives() {
            Ok(a) => a,
            Err(e) => {
                out.notes.push(format!("{}: {e}", piece.stem));
                continue;
            }
        };
        let by = piece.tile.at.map(|a| a.0);
        let prefix = prefix(&piece.tile);
        // The cars: no ground for the picture's path, which the simulation's cars find for themselves.
        let drawn = Traffic::load(&archives, &piece.stem, &mut |p| (p, game_render::mat::v3(0.0, 1.0, 0.0)));
        let cars = drawn.sim_moved(&archives, by).with_physics(drawn.physics(&archives, Some(edge)));
        let toys = Animated::load(&mut archives, &piece.stem);
        let toy_prefix = format!("{prefix}toy:");
        for model in &toys.models {
            assets.load_as(&archives, model, &format!("{toy_prefix}{model}"));
        }
        // The knockable props over the tile's scene models, as the tile alone has them, moved.
        let read = |name: &str| archives.iter().find_map(|a| a.read_suffix(name).ok());
        let mut props = game_sim::prop_set::PropSet::default();
        let first = out.models.len();
        if let Some(toy) = read(&format!("{}.toy", piece.stem)) {
            // A model outside the tile's keep stands on a neighbour's ground or a join's, and is left
            // out of the picture there ([`build`]): it is made no body, its name matching no entry.
            let kept = worlds::keep_feet(piece.tile.keep, piece.tile.spacing);
            let models: Vec<track::Placement> = scene
                .models
                .iter()
                .map(|m| {
                    let mut m = m.clone();
                    if !worlds::inside(kept, m.position[0].0, m.position[2].0) {
                        m.file = String::new();
                    }
                    m.position[0] = m.position[0] + F(by[0]);
                    m.position[2] = m.position[2] + F(by[1]);
                    m
                })
                .collect();
            let mut pco = |p: &str| archives.iter().find_map(|a| a.read(p).ok()).or_else(|| read(p.rsplit('\\').next().unwrap_or(p)));
            let (set, said) = game_sim::prop_set::PropSet::load(
                &game_sim::phy::Ini::parse_bytes(&toy),
                &format!("Tracks\\{}\\", piece.stem),
                &models,
                &mut pco,
                &mut |p| read(p),
                Some(area),
            );
            out.notes.extend(said.into_iter().map(|why| format!("{}: {why}", piece.stem)));
            props = set;
            out.models.extend(models);
        }
        if !cars.cars.is_empty() || !toys.models.is_empty() || !props.is_empty() {
            out.notes.push(format!(
                "{}: {} cars, {} toys, {} prop collections",
                piece.stem,
                cars.cars.len(),
                toys.models.len(),
                props.collections.len()
            ));
        }
        out.car_firsts[index] = Some((out.traffic.cars.len(), cars.cars.len()));
        out.traffic.join(cars);
        out.animated.join(toys, by, &toy_prefix);
        out.traffic.props.join(props, first);
    }
    out.traffic.props.bike_frame = bike_frame;
    out
}

/// **How far tile `d`'s drawn path cars stand from their collision** (B79), in feet: the most any
/// corner of a box 12 ft wide and 90 ft long round each car's origin (free09's trailers' collision
/// reaches 44 ft back) lies from where the simulation's `traffic` stood the car's mesh, slid `by` of
/// the way from its pose on the tick before (`before`) as the picture is. 0 when every car is drawn
/// from the simulation ([`sim_pose`]); cars it cannot answer for are left out.
pub fn drawn_off(d: &Dressed, traffic: &game_sim::traffic::Traffic, before: &[game_sim::math::Mat4], firsts: &[Option<(usize, usize)>], by: f32) -> f32 {
    let count = d.traffic.cars.len();
    let corner = |m: &game_render::mat::M4, x: f32, z: f32| std::array::from_fn::<f32, 3, _>(|c| x * m.0[0][c] + z * m.0[2][c] + m.0[3][c]);
    let mut off = 0.0f32;
    for (k, posed) in d.posed.iter().enumerate().take(count) {
        let (Some(drawn), Some(solid)) = (posed, sim_pose(traffic, before, firsts, d.index, count, k, by)) else { continue };
        for (x, z) in [(-6.0, -45.0), (6.0, -45.0), (-6.0, 45.0), (6.0, 45.0)] {
            let (a, b) = (corner(drawn, x, z), corner(&solid, x, z));
            off = off.max(((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt());
        }
    }
    off
}

/// **Where a world's path car is drawn** (B79): car `k` of tile `index`'s [`Dressed::cars_near`] at
/// the pose the simulation gave it, its collision's, slid `by` of the way from its pose on the tick
/// before (`before`, by car) as a track's cars are (S81) — a `HasPhysics` car woken (MD153a, where
/// its body is) or one on its path alike. The picture's
/// own pose of a car on its clip ([`toy::Path::pose_kept`] on the scene's `f64` clock) drifted from
/// the simulation's (its `f32` clock, its own ground) by up to 2 ft on free09's trucks, so the rider
/// met a trailer's collision where none was drawn. `None` when the tile's count of cars is not the
/// simulation's (`firsts`, [`Moving::car_firsts`]), so a car is never drawn at another's body; the
/// picture then poses it itself. The simulation's cars drive in world feet already.
pub fn sim_pose(
    traffic: &game_sim::traffic::Traffic,
    before: &[game_sim::math::Mat4],
    firsts: &[Option<(usize, usize)>],
    index: usize,
    cars: usize,
    k: usize,
    by: f32,
) -> Option<game_render::mat::M4> {
    let (first, count) = (*firsts.get(index)?)?;
    if count != cars || k >= count {
        return None;
    }
    let g = first + k;
    // A car not stepped yet stands at the origin as the scene's load left it ([`game_sim::traffic::Car::new`]): the
    // picture poses it itself until the first tick, and slides from nowhere after it.
    let unstepped = |m: &game_sim::math::Mat4| *m == game_sim::math::Mat4::IDENTITY;
    let now = Some(&traffic.cars.get(g)?.pose).filter(|m| !unstepped(m))?;
    let was = before.get(g).filter(|m| !unstepped(m)).unwrap_or(now);
    let by = by.clamp(0.0, 1.0);
    Some(game_render::mat::M4(std::array::from_fn(|r| {
        std::array::from_fn(|c| {
            let (a, b) = (was.0[r].0[c], now.0[r].0[c]);
            a + (b - a) * by
        })
    })))
}

/// The tile a world point in feet stands on, inside its keep: [`Dressed::index`].
pub fn tile_at(w: &WorldMod, x: f32, z: f32) -> Option<usize> {
    w.pieces[..w.tile_count].iter().position(|p| {
        let [dx, dz] = p.tile.at.map(|a| a.0);
        worlds::inside(worlds::keep_feet(p.tile.keep, p.tile.spacing), x - dx, z - dz)
    })
}

/// The wheels of each of `traffic`'s cars, its model `prefix`ed in `assets`.
fn wheels_of(traffic: &Traffic, assets: &Assets, prefix: &str) -> Vec<Option<toy::Wheels>> {
    traffic.cars.iter().map(|(car, path)| toy::Wheels::new(&assets.models.get(&format!("{prefix}{}", car.stem()))?.model, car, path)).collect()
}

/// A world's ground as the software renderer draws it (MD15): every piece within [`ground::REACH`]
/// of `around`, each cell by the piece that owns it as the ride's ground does ([`Tiled::owner`]),
/// painted by the world's paint (MD9) or dirt. On a world that wraps (MD43) the same again one width
/// off across each seam the fog reaches, drawn from the camera moved back by the copy's offset. A
/// piece's terrain is read once and kept in `files` while it is near. The triangles drawn.
#[allow(clippy::too_many_arguments)]
pub fn draw_ground(
    frame: &mut game_render::raster::Frame,
    camera: &game_render::world::Camera,
    light: &game_render::world::Lighting,
    around: game_render::mat::V3,
    w: &WorldMod,
    tiled: &Tiled,
    files: &mut HashMap<usize, Vec<u8>>,
    paint: Option<&game_render::terrain::WorldPaint>,
    wrap: Option<game_render::wrap::Wrap>,
) -> usize {
    // The world itself, then each copy: the camera it is drawn from, and where round it — the copy
    // of `around` nearest that camera, which riding is `around` less the copy's offset, and for a
    // posed camera far from the rider (`--shot-pose`) still the near side's pieces it looks at.
    let mut views = vec![(*camera, around)];
    if let Some(wr) = wrap {
        views.extend(wr.copies(camera.eye, light.fog_far).into_iter().map(|k| {
            let moved = wr.moved(camera, k);
            (moved, wr.nearest(moved.eye, around))
        }));
    }
    let heres: Vec<[f32; 2]> = views.iter().map(|(_, a)| [a.x, a.z]).collect();
    files.retain(|i, _| worlds::nearest(&w.pieces[*i].tile, &heres) <= 4.0 * ground::REACH);
    let mut batch = game_render::raster::Batch::new(frame.width, frame.height);
    let mut drawn = 0;
    for (camera, around) in &views {
        let here = [[around.x, around.z]];
        let near: Vec<usize> = (0..w.pieces.len()).filter(|&i| worlds::nearest(&w.pieces[i].tile, &here) <= ground::REACH).collect();
        for &i in &near {
            if !files.contains_key(&i) {
                match w.piece_terrain(i) {
                    Ok(bytes) => files.insert(i, bytes),
                    Err(_) => continue,
                };
            }
            let Some(terrain) = files.get(&i).and_then(|b| track::Terrain::parse(b).ok()) else { continue };
            let tile = &w.pieces[i].tile;
            let mut g = ground::Ground::new(terrain, &tile.layout);
            [g.samples_x, g.samples_z] = tile.samples();
            let at = tile.at.map(|a| a.0);
            let spacing = g.spacing;
            let owns = |sx: u32, sz: u32| worlds::owns_cell(tiled, i, at, spacing, sx, sz);
            drawn += g.queue_piece(&mut batch, camera, (frame.width, frame.height), light, *around, g.radius(), at, &owns);
        }
    }
    let dirt = ground::DIRT;
    // B156: a disc map's splat per pixel over its modulate pages, as the GPU (MD35), each layer as
    // soft as the original's paint camera reads it there (V97), as a map ridden alone in software.
    let (eye, forward) = (camera.eye, camera.at.sub(camera.eye).norm());
    let depth = |x: f32, z: f32| game_render::splat::paint_depth(eye, forward, game_render::mat::v3(x, eye.y, z));
    match paint {
        Some(p) => ground::draw_world(frame, &batch, light, &|x, z| p.paint_sharp(x, z, depth(x, z))),
        None => ground::draw_world(frame, &batch, light, &|_, _| dirt),
    }
    drawn
}

/// How many pixels a side a baked page is ([`bake_splat`]): 64 samples to 128 pixels, four and a
/// half feet a pixel on a disc map.
pub const BAKED_PAGE: usize = 128;

/// A disc map's ground paint as terrain pages (MD15), so a world paints it as it paints a mod map's
/// own (MD9): its splat ([`Splat::paint`]) under its baked light map where it has one, both read in
/// the map's own feet, a page per four by four leaves as [`Pages::page_at`] reads them. Where the
/// light map reaches, the light is in the paint, so the paint is divided by the sun on the stored
/// normal that the world's ground multiplies it by again; where it does not, the paint goes in bare.
/// `None` for a terrain with no leaves.
pub fn bake_splat(
    splat: &game_render::splat::Splat,
    terrain: &track::Terrain,
    spacing: f32,
    leaves: (u32, u32),
    light: &game_render::world::Lighting,
) -> Option<game_render::terrain::Pages> {
    bake_splat_sharp(splat, terrain, spacing, leaves, light).map(|(pages, _)| pages)
}

/// [`bake_splat`], and for each page what it does to the splat's paint, its roads and ruts laid in
/// ([`game_render::splat::Splat::paint`]) — the light, per channel and not clipped at 255; the GPU
/// draws the roads per pixel itself (V115) — as [`game_render::terrain::modulation_byte`]s, for the GPU to draw the passes
/// per pixel and multiply them by it ([`game_render::terrain::SharpSplat`], MD35).
pub fn bake_splat_sharp(
    splat: &game_render::splat::Splat,
    terrain: &track::Terrain,
    spacing: f32,
    (across, along): (u32, u32),
    light: &game_render::world::Lighting,
) -> Option<(game_render::terrain::Pages, Vec<game_render::pst::Texture>)> {
    use game_render::pst::Texture;
    const LEAF: u32 = 16;
    const PAGE_LEAVES: u32 = 4;
    const PAGE_SAMPLES: u32 = LEAF * PAGE_LEAVES;
    // `Pages::page_at`'s border and inner share of a page.
    const BORDER: f32 = 1.0 / 32.0;
    const INNER: f32 = 15.0 / 16.0;
    let has_leaf = |lx: u32, lz: u32| terrain.cell(lx * LEAF + LEAF / 2, lz * LEAF + LEAF / 2, 1).is_some();
    let (bx_n, bz_n) = (across.div_ceil(PAGE_LEAVES), along.div_ceil(PAGE_LEAVES));
    let mut page_of = vec![None; (across * along) as usize];
    let mut blocks = Vec::new();
    for bz in 0..bz_n {
        for bx in 0..bx_n {
            let leaves: Vec<(u32, u32)> = (0..PAGE_LEAVES * PAGE_LEAVES)
                .map(|k| (bx * PAGE_LEAVES + k % PAGE_LEAVES, bz * PAGE_LEAVES + k / PAGE_LEAVES))
                .filter(|&(lx, lz)| lx < across && lz < along && has_leaf(lx, lz))
                .collect();
            if leaves.is_empty() {
                continue;
            }
            let page = u16::try_from(blocks.len()).ok()?;
            for (lx, lz) in leaves {
                page_of[(lz * across + lx) as usize] = Some(page);
            }
            blocks.push((bx, bz));
        }
    }
    if blocks.is_empty() {
        return None;
    }
    let bake = |&(bx, bz): &(u32, u32)| -> (Texture, Texture) {
        let n = BAKED_PAGE;
        let (sx0, sz0) = (bx * PAGE_SAMPLES, bz * PAGE_SAMPLES);
        // The sun on each sample's stored normal, a row of the page's samples and one more.
        let side = (PAGE_SAMPLES + 1) as usize;
        let sunlit: Vec<[f32; 3]> = (0..side * side)
            .map(|k| {
                let (sx, sz) = (sx0 + (k % side) as u32, sz0 + (k / side) as u32);
                let q = terrain.cell(sx, sz, 1).or_else(|| terrain.cell(sx.saturating_sub(1), sz.saturating_sub(1), 1));
                let lambert = q.map_or(1.0, |q| {
                    let n = q.normal[0];
                    let normal = game_render::mat::v3(n[0].0, n[1].0, n[2].0).norm();
                    (-normal.dot(light.sun)).max(0.0)
                });
                [0, 1, 2].map(|c| (light.ambient[c] + light.sun_color[c] * lambert).max(0.2))
            })
            .collect();
        let mut rgba = Vec::with_capacity(n * n * 4);
        let mut modulate = Vec::with_capacity(n * n * 4);
        for py in 0..n {
            for px in 0..n {
                let on = |p: usize| ((((p as f32 + 0.5) / n as f32) - BORDER) / INNER * PAGE_SAMPLES as f32).clamp(0.0, PAGE_SAMPLES as f32);
                let (lx, lz) = (on(px), on(py));
                let (x, z) = ((sx0 as f32 + lx) * spacing, (sz0 as f32 + lz) * spacing);
                // V97: as soft as the original's nearest paint; a page cannot know the camera.
                let c = splat.paint_at(x, z, game_render::splat::PAINT_NEAREST);
                let lit: [f32; 3] = match splat.light(x, z) {
                    Some(l) => {
                        // B140: the sun between the samples, as the GPU's ground mixes it between
                        // its corners and multiplies the modulation by it; the nearest sample's
                        // left a sample-wide step of light and dark along shaded slopes.
                        let (ix, iz) = ((lx as usize).min(side - 2), (lz as usize).min(side - 2));
                        let (fx, fz) = (lx - ix as f32, lz - iz as f32);
                        let at = |dx: usize, dz: usize| sunlit[(iz + dz) * side + ix + dx];
                        let s = [0, 1, 2].map(|k| {
                            let near = at(0, 0)[k] + (at(1, 0)[k] - at(0, 0)[k]) * fx;
                            let far = at(0, 1)[k] + (at(1, 1)[k] - at(0, 1)[k]) * fx;
                            near + (far - near) * fz
                        });
                        [0, 1, 2].map(|k| c[k] as f32 * l / s[k])
                    }
                    None => c.map(f32::from),
                };
                // The roads and ruts too (V115): the GPU lays a world's disc maps' meshes over the
                // passes per pixel, so what is left for the page to do is the light alone.
                let p = c;
                let m = [0, 1, 2].map(|k| game_render::terrain::modulation_byte(match p[k] {
                    0 if lit[k] < 0.5 => 1.0,
                    p => lit[k] / f32::from(p.max(1)),
                }));
                modulate.extend_from_slice(&[m[0], m[1], m[2], 255]);
                let c = lit.map(|v| v.clamp(0.0, 255.0) as u8);
                rgba.extend_from_slice(&[c[0], c[1], c[2], 255]);
            }
        }
        (Texture { width: n, height: n, rgba }, Texture { width: n, height: n, rgba: modulate })
    };
    let (pages, modulate) = blocks.iter().map(bake).unzip();
    Some((game_render::terrain::Pages { pages, across, along, page_of, spacing, detail: None, detail_repeat: spacing * 8.0 }, modulate))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ps2_float::F;
    use game_sim::tiles::generate;
    use std::path::{Path, PathBuf};
    use std::time::{Duration, Instant};

    const SPACING: f32 = 9.0;

    fn write(root: &Path, rel: &str, bytes: impl AsRef<[u8]>) {
        let path = root.join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, bytes).unwrap();
    }

    /// MD35: a disc map's sharp bake. With no roads and no light map the baked page is the passes,
    /// so every modulate byte is one exactly; with a light map lifting a bright layer past 255 the
    /// baked page clips (a tint, where one channel is past and another is not) and the modulation
    /// keeps the whole factor.
    #[test]
    fn a_sharp_bake_modulates_by_one_without_roads_or_light_and_does_not_clip_the_light() {
        use game_render::splat::{Pass, Shadow, Splat};
        use game_render::pst::Texture;
        let bytes = generate::terrain_painted("md35", (4, 4), SPACING, |_, _| 40.0, |_, _| 1, None);
        let terrain = track::Terrain::parse(&bytes).expect("the generated terrain reads");
        let layer = Texture { width: 2, height: 2, rgba: [250, 200, 60, 255].repeat(4) };
        let pass = Pass { texture: 0, scale: [0.125; 2], angle: 0.0, rgba: [128.0; 4], blend: None, fixed: 0.0, turn: (0.0, 1.0), reads: (true, false), mip: None };
        let mut splat = Splat { textures: vec![layer], passes: vec![pass], shadow: None, meshes: None, near: None };
        let light = game_render::world::Lighting::of(&game_render::scene::Scene::parse(""));
        let (pages, modulate) = bake_splat_sharp(&splat, &terrain, SPACING, (4, 4), &light).expect("it bakes");
        assert_eq!(modulate.len(), pages.pages.len());
        let one = game_render::terrain::MODULATE_ONE;
        assert!(modulate.iter().all(|m| m.rgba.chunks_exact(4).all(|p| p == [one, one, one, 255])), "unlit and roadless, the modulation is one");
        // A light map of 255 is twice as bright as painted (128 is one).
        let lit = Texture { width: 2, height: 2, rgba: [255, 255, 255, 255].repeat(4) };
        splat.shadow = Some(Shadow { tiles: vec![lit], across: 1, x0: -1.0, x1: 1000.0, z0: -1.0, z1: 1000.0 });
        let (pages, modulate) = bake_splat_sharp(&splat, &terrain, SPACING, (4, 4), &light).expect("it bakes");
        let (p, m) = (&pages.pages[0].rgba[..4], &modulate[0].rgba[..4]);
        let sun = [0, 1, 2].map(|c| (light.ambient[c] + light.sun_color[c] * (-game_render::mat::v3(0.0, 1.0, 0.0).dot(light.sun)).max(0.0)).max(0.2));
        for k in 0..3 {
            let want = [250.0, 200.0, 60.0][k] * (255.0 / 128.0) / sun[k];
            let got = [250.0, 200.0, 60.0][k] * 2f32.powf((f32::from(m[k]) - f32::from(one)) / game_render::terrain::MODULATE_STEPS);
            assert!((got - want).abs() / want < 0.02, "channel {k}: the modulation gives {got}, the light {want}");
            assert_eq!(p[k], want.min(255.0) as u8, "channel {k}: the baked page, clipped");
        }
    }

    /// B156: a world's software paint of a disc map runs its splat per pixel times its modulate
    /// pages, as the GPU does (MD35), so a layer repeating every 2 feet shows; the baked pages, 4.5
    /// feet a pixel, cannot hold it. Unlit and roadless, the modulation is one, so the world's sharp
    /// paint is the splat's own paint, read in the map's feet wherever the map sits in the world.
    #[test]
    fn a_worlds_software_paint_runs_a_disc_maps_splat_per_pixel() {
        use game_render::pst::Texture;
        use game_render::splat::{Pass, Splat};
        use game_render::terrain::{PaintTile, Regions, SharpSplat, WorldPaint};
        let bytes = generate::terrain_painted("b156", (4, 4), SPACING, |_, _| 40.0, |_, _| 1, None);
        let terrain = track::Terrain::parse(&bytes).expect("the generated terrain reads");
        // Black and white texels a foot across: a checker that repeats every 2 feet.
        let (b, w) = ([0u8, 0, 0, 255], [255u8, 255, 255, 255]);
        let layer = Texture { width: 2, height: 2, rgba: [b, w, w, b].concat() };
        let pass = Pass { texture: 0, scale: [0.5; 2], angle: 0.0, rgba: [128.0; 4], blend: None, fixed: 0.0, turn: (0.0, 1.0), reads: (true, false), mip: None };
        let splat = Splat { textures: vec![layer], passes: vec![pass], shadow: None, meshes: None, near: None };
        let light = game_render::world::Lighting::of(&game_render::scene::Scene::parse(""));
        let (pages, modulate) = bake_splat_sharp(&splat, &terrain, SPACING, (4, 4), &light).expect("it bakes");
        let at = [1000.0, -300.0];
        let side = 63.0 * SPACING;
        let splat = std::sync::Arc::new(splat);
        let paint = WorldPaint {
            regions: Regions { owned: vec![[at[0], at[1], at[0] + side, at[1] + side]], period: [0.0; 2] },
            tiles: vec![PaintTile { at, pages: Some(pages), sharp: Some(SharpSplat { splat: splat.clone(), modulate }) }],
            dirt: [0.0; 3],
            far: Default::default(),
        };
        let (mut sharp_off, mut baked_off) = (0.0f32, 0.0f32);
        for k in 0..400 {
            let (lx, lz) = (40.0 + k as f32 * 0.37, 100.0 + k as f32 * 0.23);
            let want = splat.paint_at(lx, lz, 0.0).map(f32::from);
            let sharp = paint.paint_sharp(at[0] + lx, at[1] + lz, 0.0);
            let baked = paint.paint(at[0] + lx, at[1] + lz);
            for c in 0..3 {
                sharp_off = sharp_off.max((sharp[c] - want[c]).abs());
                baked_off = baked_off.max((baked[c] - want[c]).abs());
            }
        }
        assert!(sharp_off <= 1.0, "the sharp paint is the splat's, off by {sharp_off}");
        assert!(baked_off > 60.0, "the baked pages lose the 2-foot checker: off by only {baked_off}");
    }

    /// **world_mxu's plants stand on its ground** (V125): every tile's trees and bushes and props
    /// are those of its map inside the tile's keep, and none outside it, where the ground is a
    /// join's blend or a neighbour's: before, 90 % of a national's plants stood there, most of them
    /// over 2 feet off the join's ground and many far more. Each plant kept stands as far off the
    /// world's ground as off its own map's, where the original places it ridden alone
    /// (`game-render`'s ecosystem tests), so the ground under it is its map's. Needs the disc and
    /// builds the world's joins (20 s).
    #[test]
    fn world_mxu_plants_stand_on_the_ground_their_map_keeps() {
        let Ok(mut disc) = game_render::disc::Disc::open_configured() else {
            println!("SKIPPED: no disc");
            return;
        };
        let mods = std::env::temp_dir().join(format!("openmx-v125-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&mods);
        std::fs::create_dir_all(&mods).unwrap();
        let w = crate::disc_worlds::world(&mut disc, &mods, "world_mxu", &mut |_| {}).expect("world_mxu builds");
        let tiled = w.tiled(Reach::DESKTOP).unwrap();
        let (mut tiles, mut plants, mut left_out, mut off) = (0, 0, 0, 0);
        for (i, piece) in w.pieces[..w.tile_count].iter().enumerate() {
            let b = build(piece, i, Lod::Smooth).unwrap();
            let Some(g) = &b.grove else { continue };
            let kept = worlds::keep_feet(piece.tile.keep, piece.tile.spacing);
            let at = piece.tile.at.map(|a| a.0);
            // The map's own plants and its terrain, as a ride on it alone has them.
            let archives = piece.archives().unwrap();
            let scene = piece.scene.as_ref().unwrap();
            let look = view::Scene::parse(&ini::text(piece.scene_bytes.as_deref().unwrap()));
            let terrain_file = crate::track_mods::terrain_bytes(&archives[0], &scene.terrain_file).unwrap();
            let terrain = track::Terrain::parse(&terrain_file).unwrap();
            let alone = Grove::load(&archives, &look, &scene.terrain, &terrain, &mut Assets::default()).unwrap().unwrap();
            let inside: Vec<_> = alone.ecosystem.plants.iter().filter(|p| worlds::inside(kept, p.pos.x, p.pos.z)).collect();
            assert_eq!(g.ecosystem.plants.len(), inside.len(), "{}: its map's plants inside its keep", piece.stem);
            for (p, own) in g.ecosystem.plants.iter().zip(&inside) {
                assert_eq!([p.pos.x - at[0], p.pos.y, p.pos.z - at[1]], [own.pos.x, own.pos.y, own.pos.z], "{}", piece.stem);
                let ground = tiled.at(F(p.pos.x), F(p.pos.z)).unwrap_or_else(|| panic!("{}: no ground under a plant", piece.stem)).y.0;
                let own_ground = game_sim::world::Ground::new(&terrain, &scene.terrain).at(F(own.pos.x), F(own.pos.z)).unwrap().y.0;
                let own_off = own.pos.y - own_ground;
                assert!((p.pos.y - ground - own_off).abs() < 1e-3, "{}: a plant {} ft off the world's ground, {own_off} off its map's", piece.stem, p.pos.y - ground);
                off += ((p.pos.y - ground).abs() > 2.0) as usize;
            }
            for m in &b.props {
                assert!(worlds::inside(kept, m.pos.x - at[0], m.pos.z - at[1]), "{}: a prop outside its keep", piece.stem);
            }
            tiles += 1;
            plants += inside.len();
            left_out += alone.ecosystem.plants.len() - inside.len();
        }
        let _ = std::fs::remove_dir_all(&mods);
        println!("world_mxu: {tiles} tiles with plants, {plants} kept, {left_out} outside the keeps left out, {off} kept over 2 ft off");
        assert!(tiles >= 26 && left_out > 0, "{tiles} tiles, {left_out} left out");
    }

    /// A world of three tiles in a row along `x`, 720 feet apart, 64 samples (567 feet) a side,
    /// each a track mod of its own with a scene and a terrain and nothing standing on it.
    fn row_world(test: &str) -> PathBuf {
        let mods = std::env::temp_dir().join(format!("openmx-md15-{}-{test}", std::process::id())).join("mods");
        let _ = std::fs::remove_dir_all(&mods);
        let world = mods.join("tracks").join("md15_row");
        let mut tiles = Vec::new();
        for col in 0..3u32 {
            let (name, at) = (format!("t{col}"), 720 * col);
            let stem = name.to_uppercase();
            let dir = world.join("tiles").join(&name);
            write(&dir, "mod.json", format!(r#"{{"standard": 1, "kind": "track", "id": "md15_{name}", "name": "MD15 {name}", "source": {{"game": "Real elevation"}}, "version": "1.0.0", "author": "test", "permission": "public-domain", "todo": []}}"#));
            let scene = [
                "[SceneInfo]".to_string(),
                format!("SceneName=MD15 {name}"),
                "DefaultStartPosition=200.00,40.00,200.00".into(),
                "DefaultStartDirection=1.00,0.00,0.00".into(),
                "[Environment]".into(),
                format!("TerrainFile={stem}.trn"),
                "TerrainWidth=4".into(),
                "TerrainBreadth=4".into(),
                format!("TerrainWidthScale={SPACING:.2}"),
                format!("TerrainBreadthScale={SPACING:.2}"),
                "TerrainBorderWidth=0.00".into(),
                "MinDivisionSize=96.00".into(),
                String::new(),
            ]
            .join("\r\n");
            write(&dir, &format!("Env/{stem}/{stem}.scn"), scene);
            let ox = f64::from(at);
            let terrain = generate::terrain(&name, (4, 4), SPACING, |x, z| 40.0 + 1.5 * ((ox + f64::from(x) * 9.0) / 140.0).sin() * (f64::from(z) * 9.0 / 90.0).cos(), |_, _| 1);
            write(&dir, &format!("Env/{stem}/{stem}.ps2.trn"), terrain);
            tiles.push(format!(r#"{{"tile": "{name}", "at": [{at}.0, 0.0], "keep": [0, 0, 63, 63]}}"#));
        }
        write(
            &world,
            "mod.json",
            format!(
                r#"{{"standard": 1, "kind": "world", "id": "md15_row", "name": "MD15 row", "source": {{"game": "Combined", "games": ["Real elevation"]}}, "version": "1.0.0", "author": "test", "permission": "public-domain", "tiles": [{}], "joins": [], "drop": [], "sky": "t0", "spawn": {{"tile": "t0"}}, "todo": []}}"#,
                tiles.join(", ")
            ),
        );
        mods
    }

    /// Update until `done` says the changes so far are enough, or ten seconds pass.
    fn until<C>(mut update: impl FnMut() -> Vec<C>, done: impl Fn(&[C]) -> bool) -> Vec<C> {
        let start = Instant::now();
        let mut all = Vec::new();
        while !done(&all) && start.elapsed() < Duration::from_secs(10) {
            all.extend(update());
            std::thread::sleep(Duration::from_millis(5));
        }
        all
    }

    #[test]
    fn a_far_tile_is_dropped_and_built_again_when_the_rider_comes_back() {
        let mods = row_world("back");
        let w = worlds::find(&mods, "md15_row").unwrap();
        let reach = Reach { load: F(200.0), drop: F(300.0) };
        let (home, far) = ([[200.0f32, 200.0]], [[1600.0f32, 200.0]]);

        // The ground: t0 is built before the ride, let go out at the far end, and built again, the
        // same chunks, back at the start.
        let (mut ground, first) = worlds::GroundStream::start(&w, 16, reach, &home, false);
        let t0: Vec<_> = first.iter().filter(|(i, _)| *i == 0).map(|(_, made)| made.chunks.iter().map(|c| (c.at, c.vertices.len())).collect::<Vec<_>>()).collect();
        assert_eq!(first.iter().map(|(i, _)| *i).collect::<Vec<_>>(), vec![0], "only t0 is in reach of its start");
        let away = until(|| ground.update(&far), |c| c.iter().any(|c| matches!(c, worlds::Change::Drop(0))));
        assert!(away.iter().any(|c| matches!(c, worlds::Change::Drop(0))), "t0 was not dropped at the far end");
        let back = until(|| ground.update(&home), |c| c.iter().any(|c| matches!(c, worlds::Change::Add(0, _))));
        let again: Vec<_> = back.iter().filter_map(|c| match c {
            worlds::Change::Add(0, made) => Some(made.chunks.iter().map(|c| (c.at, c.vertices.len())).collect::<Vec<_>>()),
            _ => None,
        }).collect();
        assert_eq!(again, t0, "t0's ground built again, as it was built first");
        let log = ground.take_log().join("\n");
        assert!(log.contains("t0 dropped") && log.matches("t0 built").count() >= 2, "{log}");

        // Its dressing the same way, with nothing waiting for it.
        let (mut dress, first) = DressStream::start(&w, reach, &home, Lod::default());
        assert_eq!(first.iter().map(|b| b.index).collect::<Vec<_>>(), vec![0]);
        let away = until(|| dress.update(&far), |c| c.iter().any(|c| matches!(c, Change::Drop(0))) && c.iter().any(|c| matches!(c, Change::Add(b) if b.index == 2)));
        assert!(away.iter().any(|c| matches!(c, Change::Drop(0))), "t0's dressing was not dropped at the far end");
        assert!(away.iter().any(|c| matches!(c, Change::Add(b) if b.index == 2)), "t2, under the rider, was not dressed");
        let back = until(|| dress.update(&home), |c| c.iter().any(|c| matches!(c, Change::Add(b) if b.index == 0)));
        assert!(back.iter().any(|c| matches!(c, Change::Add(b) if b.index == 0)), "t0's dressing was not built again");
        assert!(back.iter().any(|c| matches!(c, Change::Drop(2))), "t2 was not dropped back at the start");
        let log = dress.take_log().join("\n");
        assert!(log.contains("world props: t0 dropped") && log.matches("world props: t0 built").count() == 2, "{log}");
        let _ = std::fs::remove_dir_all(mods.parent().unwrap());
    }

    /// MD45: a world's cars ask the ground three or four times a car a picture once their first picture has
    /// filled the grid, not [`toy::WARM`] + 1 times, and stand where [`toy::Traffic::placed`] — which
    /// replays every warm-up frame on the ground — stands them. A truck and a three-car train on a
    /// loop of bends over faceted hills (a flat normal a triangle, as a world's ground has), drawn at
    /// 60 pictures a second for 20 s, a lap of the train's clock wrapping in it.
    #[test]
    fn world_cars_ask_the_ground_a_few_times_a_picture_and_stand_where_they_did() {
        use game_render::mat::{V3, v3};
        let toy = "[Cars]\r\nNumberOfCars=4\r\n\
            [Car1]\r\nFileName=truck.psg\r\nMOTFileName=a.mot\r\nTimeScale=0.95\r\nHeadingFilter=0.5\r\nNormalFilter=0.2\r\n\
            [Car2]\r\nFileName=engine.psg\r\nMOTFileName=b.mot\r\nTimeScale=1.0\r\n\
            [Car3]\r\nFileName=coach.psg\r\nMOTFileName=b.mot\r\nLagDistance=45\r\n\
            [Car4]\r\nFileName=coach.psg\r\nMOTFileName=b.mot\r\nLagDistance=90\r\n";
        let cars = toy::cars(toy);
        assert_eq!(cars.len(), 4);
        // Loops of bends: a wobbling circle, the last key back on the first.
        let ring = |radius: f32, keys: usize, period: f32, y: f32| {
            let points = (0..=keys)
                .map(|k| {
                    let a = k as f32 / keys as f32 * std::f32::consts::TAU;
                    let r = radius + 40.0 * (3.0 * a).sin();
                    (period * k as f32 / keys as f32, v3(500.0 + r * a.cos(), y, 400.0 + r * a.sin()))
                })
                .collect();
            toy::Path::new(points).unwrap()
        };
        let (truck, train) = (ring(220.0, 18, 40.0, 60.0), ring(320.0, 30, 15.0, -6.0));
        let paths = [truck, train.clone(), train.clone(), train];
        let traffic = Traffic { cars: cars.into_iter().zip(paths).collect(), skipped: Vec::new() };

        // Faceted hills on a 9 ft grid, each cell two triangles with a normal of their own.
        let height = |x: f32, z: f32| 40.0 + 6.0 * (x / 70.0).sin() * (z / 55.0).cos() + 2.0 * (z / 23.0).sin();
        let faceted = |p: V3| {
            let (cx, cz) = ((p.x / 9.0).floor(), (p.z / 9.0).floor());
            let (fx, fz) = (p.x / 9.0 - cx, p.z / 9.0 - cz);
            let h = |i: f32, j: f32| height((cx + i) * 9.0, (cz + j) * 9.0);
            let (dx, dz, y) = if fx + fz < 1.0 {
                let (dx, dz) = (h(1.0, 0.0) - h(0.0, 0.0), h(0.0, 1.0) - h(0.0, 0.0));
                (dx, dz, h(0.0, 0.0) + dx * fx + dz * fz)
            } else {
                let (dx, dz) = (h(1.0, 1.0) - h(0.0, 1.0), h(1.0, 1.0) - h(1.0, 0.0));
                (dx, dz, h(1.0, 1.0) - dx * (1.0 - fx) - dz * (1.0 - fz))
            };
            (v3(p.x, y, p.z), v3(-dx / 9.0, 1.0, -dz / 9.0).norm())
        };

        let shift = [1200.0f32, -300.0];
        let mut d = Dressed {
            index: 0,
            prefix: "t0::".into(),
            props: Vec::new(),
            grove: None,
            traffic,
            shift,
            taken: Taken::default(),
            posed: Vec::new(),
            wheels: Vec::new(),
            grounds: Vec::new(),
        };
        let eyes = [[1700.0f32, 100.0]];
        let pictures = 1200u64;
        let (mut asked, mut first, mut most) = (0usize, 0usize, 0usize);
        let (mut off, mut turned) = (0.0f32, 0.0f32);
        for picture in 0..pictures {
            let elapsed = picture as f64 / 60.0;
            let mut n = 0usize;
            let posed = d.cars_near(elapsed, &eyes, picture, &mut |p, by| {
                n += 1;
                let (on, normal) = faceted(v3(p.x + by[0], p.y, p.z + by[1]));
                (v3(p.x, on.y, p.z), normal)
            }, &|_| None);
            if picture == 0 {
                first = n;
            } else {
                asked += n;
                most = most.max(n);
            }
            let today = d.traffic.placed(elapsed, &mut |p| {
                let (on, normal) = faceted(v3(p.x + shift[0], p.y, p.z + shift[1]));
                (v3(p.x, on.y, p.z), normal)
            });
            assert_eq!(posed.len(), today.len());
            for ((name, m), (stem, t)) in posed.iter().zip(&today) {
                assert_eq!(name, &format!("t0::{stem}"));
                let at = |m: &game_render::mat::M4, r: usize| v3(m.0[r][0], m.0[r][1], m.0[r][2]);
                let t_at = v3(t.0[3][0] + shift[0], t.0[3][1], t.0[3][2] + shift[1]);
                off = off.max(at(m, 3).sub(t_at).len());
                // A corner 15 ft out on each axis moves by the axis' turn times 15.
                for r in 0..3 {
                    turned = turned.max(at(m, r).sub(at(t, r)).len() * 15.0);
                }
            }
        }
        let per = asked as f32 / ((pictures - 1) * 4) as f32;
        println!("MD45: first picture {first} queries, then {per:.2} a car a picture (most {most} in one picture for 4 cars); car off by {off} ft, a 15 ft corner by {turned} ft");
        assert_eq!(first, 4 * (toy::WARM + 2), "the first picture fills each car's grid and asks at its clock");
        // KEPT_ASKED a picture and a grid step every other; a lap's wrap starts the train's three grids over once.
        assert!(per < 3.7, "{per} ground queries a car a picture");
        assert!(off < 0.01, "a car {off} ft from where Traffic::placed stands it");
        assert!(turned < 0.01, "a car's corner {turned} ft from Traffic::placed's");
    }
}

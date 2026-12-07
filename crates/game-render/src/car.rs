//! The cars, drawn (S245): the monster truck, the baja and the dune buggy, each in its livery, its
//! four tires turned by their spin and their steer and carried by their suspension, and the seat its
//! driver sits in.
//!
//! **Where it lives.** All in `machine.res`, beside the car's `.phy`: the models
//! `monstertruck\anim\monstertruck.psg`, `baja\anim\baja.psg`, `buggy\anim\buggy.psg`, each with a
//! `2` livery (and the `_ss` split-screen pair, which the port does not need), and their textures.
//!
//! **Two rigs.** The original poses the cars with two measure steps, one for the truck and one the
//! baja and the buggy share, writing node matrices off the tires' state every frame (the tire's
//! compression, spin angle and steer angle, and the `.phy`'s `MaxCompression` and `MaxTireScale`).
//! [`pose`] tells them apart by the truck's root-level hubs.
//!
//! * **The truck** ([`HUBS`]): each hub, a child of the root, is put at its bind place lifted by its
//!   tire's compression and turned about y by its steer (the rears' by the steer times
//!   `RearTireSteerScale`, which the caller gives); each tire under it spins about x and is
//!   stretched in y toward `MaxTireScale` as it is compressed. Each lower strut is lifted with its
//!   hub. The two axles are lifted by their pair's mean compression and rolled about z by the
//!   pair's difference across the hubs' spread; each drive line looks from its axle node to itself,
//!   and each swingarm from itself to its swingarm node, which rides the lower strut.
//! * **The baja and the buggy** ([`ARMS`]): each front tire hangs under a wheel hub under the upper
//!   arm. The hub is turned about y by the steer, the tire spun about x; the upper arm swings about
//!   z by 1.25 × compression ÷ (the front right hub's distance from its upper arm) radians, up on
//!   each side. The lower arm is turned to meet the hub's bottom node, and the hub then turned so
//!   that node meets the lower arm's end. The rear tires hang under one swing arm, which is aimed at the higher
//!   of the two rear tires' compressions; they spin about x and are stretched as the truck's. Every
//!   strut is a pair of nodes, each aimed at the other.
//!
//! The baja and the buggy are posed as the original writes them ([`buggy`], S264), and so is the
//! truck ([`truck`], S343): every turn set afresh, each aim a frame built from an up vector and the
//! target, matched node for node against the original's own matrices in a driven buggy's and a
//! parked truck's image (`tests/car.rs`). The rig of a model without those nodes (MD157's cars) is
//! still the port's own form: the node turned, about its own axis where the original turns about
//! one, by the turn that takes the target from where it was in the bind pose to where it is now, so
//! such a car at rest is drawn exactly as the model is.
//!
//! **The driver** (B52). The driver's root sits at the `.phy`'s `CofG` plus its `[Animation]`
//! `PelvisBoxPosition` ([`seat`]), as the helicopter's and the plane's pilots do
//! (`crate::kiowa::PILOT_SEAT`), and the car's steer clip is played there unheld
//! ([`driver_palette`] with no anchors): the clips are made in the car's own space, so the hands
//! meet the wheel without a hold. Proved bone for bone on the driven buggy's and baja's images
//! (`openmx/tests/car_driver_seat.rs`). The monster truck's request hands the body the model's
//! origin as its base instead (B71), so its root is the pelvis box alone ([`origin_seat`]).

use crate::disc::Res;
use crate::mat::{M4, V3, v3};
use crate::psg::Model;
use crate::vehicle::about;
use crate::world::Assets;

/// The archive the cars' models and textures are in.
pub const ARCHIVE: &str = "machine.res";

/// The four tire nodes, front left, front right, rear left, rear right: the car's own wheel order.
pub const TIRES: [&str; 4] = ["FrontLeftTire", "FrontRightTire", "RearLeft_Tire", "RearRight_Tire"];

/// The truck's four hubs, in [`TIRES`]' order, each a child of the root and the parent of its tire.
pub const HUBS: [&str; 4] = ["FrontLeftHub", "FrontRightHub", "RearLeftHub", "RearRightHub"];

/// The baja's and the buggy's front arms, left then right: upper arm, lower arm, wheel hub, the
/// hub's bottom node (the lower arm's target).
pub const ARMS: [[&str; 4]; 2] = [
    ["FrontLeft_UpperARM", "FrontLeft_LowerARM", "FrontLeftWheelHub", "FrontLeftBottomHubNODE"],
    ["FrontRight_UpperARM", "FrontRight_LowerARM", "FrontRightWheelHub", "FrontRightBottomHubNODE"],
];

/// The baja's and the buggy's other two front marks, left then right: the lower arm's bottom
/// swingarm node and the upper arm's top one. With the hub's bottom node they set the lower arm's
/// and the hub's angles.
pub const SWINGARM_NODES: [[&str; 2]; 2] =
    [["FrontLeftBottomSwingarmNODE", "FrontLeftTopSwingarmNODE"], ["FrontRightBottomSwingarmNODE", "FrontRightTopSwingarmNODE"]];

/// The node the baja's and the buggy's rear tires hang under.
pub const SWING_ARM: &str = "SwingArm";

/// MX vs. ATV's golf cart's front hubs, left then right (MD157): each under its upper A-arm and the
/// parent of its tire. The rest of its rig is the buggy's ([`ARMS`]' nodes it lacks are passed by).
pub const CART_HUBS: [&str; 2] = ["LeftHub", "RightHub"];

/// How far the original swings an upper arm for a foot of compression, over its length.
const ARM_SWING: f32 = 1.25;

/// The model's four seat nodes: the two feet, then the two hands, as the plane's and the
/// helicopter's. MX Unleashed's car driver is not held to them ([`seat`]); MX vs. ATV's is.
pub const SEAT: [&str; 4] = ["Dummy_Foot_L_pos", "Dummy_Foot_R_pos", "Dummy_Hand_L_pos", "Dummy_Hand_R_pos"];

/// Where a pilot's root sits from the middle of the four [`SEAT`] nodes, in the machine's space: the
/// plane's measured seat (`crate::biplane::PILOT_SEAT`, 0, 3.5, -3) less the middle of its four.
/// MX vs. ATV's cars seat their driver by it; MX Unleashed's are seated by their `.phy` ([`seat`]).
pub const SEAT_FROM_LIMBS: V3 = v3(0.061, -0.168, -1.176);

/// One tire as the pose reads it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tire {
    /// The spin angle, radians, about the tire's x.
    pub spin: f32,
    /// The steer angle, radians, about y.
    pub steer: f32,
    /// How far the suspension is compressed, feet.
    pub compression: f32,
    /// The tire's stretch in y ([`squash`]).
    pub scale: f32,
}

impl Tire {
    /// A tire at rest: unturned, unsprung, unstretched.
    pub const REST: Tire = Tire { spin: 0.0, steer: 0.0, compression: 0.0, scale: 1.0 };
}

/// A tire's stretch in y at `compression` of `max_compression`: one at rest, `max_scale`
/// (`MaxTireScale`) fully compressed, in a straight line between, and never past either.
pub fn squash(compression: f32, max_compression: f32, max_scale: f32) -> f32 {
    if max_compression <= 0.0 {
        return 1.0;
    }
    let s = 1.0 + compression / max_compression * (max_scale - 1.0);
    s.clamp(max_scale.min(1.0), max_scale.max(1.0))
}

/// A loaded car model: the name it is kept under in [`Assets`].
#[derive(Clone, Debug, PartialEq)]
pub struct Car {
    pub model: String,
}

impl Car {
    /// The key a car model `name` (`monstertruck`, `baja2`, …) is kept under: its own, so a path car
    /// of the same name is not taken for it.
    pub fn key(name: &str) -> String {
        format!("car:{name}")
    }

    /// Load the car model `name` into `assets`, from the first of `archives` to hold it. `None` if
    /// it is not there.
    pub fn load(assets: &mut Assets, archives: &[Res], name: &str) -> Option<Car> {
        let key = Car::key(name);
        assets.load_as(archives, name, &key).then_some(Car { model: key })
    }

    /// The car model `name` as [`Car::load`] left it in `assets`.
    pub fn found(assets: &Assets, name: &str) -> Option<Car> {
        let key = Car::key(name);
        assets.models.contains_key(&key).then_some(Car { model: key })
    }

    /// The model's nodes posed by `tires` ([`pose`]); empty if the model is not in `assets`.
    pub fn pose(&self, assets: &Assets, tires: &[Tire; 4]) -> Vec<M4> {
        assets.models.get(&self.model).map_or(Vec::new(), |l| pose(&l.model, tires))
    }

}

/// Where the driver's root sits in the car's space (B52): the `.phy`'s `CofG` plus its
/// `[Animation]` `PelvisBoxPosition`. The original's driver request hands the body the car's centre
/// of mass as its base and the pelvis box as its offset, and the model's origin is the centre of
/// mass less `CofG`, as the helicopter's (`crate::kiowa::PILOT_SEAT`). The buggy's is (0, -0.25,
/// -0.5), under the model's floor: the steer clips carry the body up into the seat.
pub fn seat(phy: &game_sim::car::Car) -> V3 {
    let (c, p) = (phy.mass_properties.cofg, phy.animation.pelvis_box_position);
    v3(c.x() + p.x(), c.y() + p.y(), c.z() + p.z())
}

/// Where the driver's root sits in the car's space for a car whose driver request hands the body
/// the model's origin as its base (B72): the `.phy`'s `[Animation]` `PelvisBoxPosition` alone, no
/// `CofG`. SLUS-21104's car request (car +0x830 the box, +0x8d0 the phase, +0x8e0 the base, the root
/// node's world position) does, and the steer clip is played there unheld. So does MX Unleashed's
/// monster truck (B71): its request (0x003e02a0) takes the base from car +0xfe0, which the truck's
/// measure (0x003e1710) sets to the body's centre of mass less its turned offset, the root node's
/// world position, and the offset from car +0x1010, the pelvis box (0.25, 4.25, 0.5).
pub fn origin_seat(phy: &game_sim::car::Car) -> V3 {
    let p = phy.animation.pelvis_box_position;
    v3(p.x(), p.y(), p.z())
}

/// The steer clip an MX vs. ATV car's driver plays out of MX Unleashed's rider archive (B72), at
/// [`origin_seat`], for a car pack without SLUS-21104's own ([`mxvatv_own_steer`], F102):
/// [`BAJA_STEER`] for the monster truck and the baja (SLUS-21104's driver bones are the clip's to
/// 0.05 ft), [`BUGGY_STEER`] for the buggy (SLUS-21104's own `buggy_steer` is up to 0.5 ft from MX
/// Unleashed's). `None` for the golf cart and the sandrail, whose clips (`Golf_steer`,
/// `SandRail_steer`) MX Unleashed's archive lacks.
pub fn mxvatv_steer_clip(machine: game_sim::car::MxvatvMachine) -> Option<&'static str> {
    use game_sim::car::MxvatvMachine::*;
    match machine {
        MonsterTruck | Baja => Some(BAJA_STEER),
        Buggy => Some(BUGGY_STEER),
        GolfCart | Sandrail => None,
    }
}

/// Whether an MX vs. ATV car's driver plays its steer clip unheld at [`origin_seat`] (F102): the
/// buggy, the monster truck, the baja and the sandrail, whose drivers' bones in SLUS-21104's images
/// are [`mxvatv_own_steer`] there to 0.005 ft. Not the golf cart: SLUS-21104 holds its driver's
/// hands and feet to the cart's `Dummy_Hand_*` and `Dummy_Foot_*` nodes and sits its pelvis at the
/// bottom of the pelvis box. F104b traced that rule: SLUS-21104 settles the riding body there
/// ([`GolfDriver`], proved to 0.006 ft on one cart at rest, wheel centred); the game drives the cart's driver with it (F110), and keeps the held path only when a piece of that body is missing.
pub fn mxvatv_steer_unheld(machine: game_sim::car::MxvatvMachine) -> bool {
    machine != game_sim::car::MxvatvMachine::GolfCart
}

/// The phase an MX vs. ATV car's driver request asks for (F101): `0.5 * (1 + steer)`, the steer
/// after its rate limit (car `+0x11d0`, `atv_car::State::steer_input`), written each tick to the
/// request's phase (car `+0x8d0`) by every car's request (SLUS-21104 0x004c5370 for the buggy, the
/// baja and the sandrail, 0x004d6d80 for the truck, 0x004cf7f0 for the golf cart), as MX
/// Unleashed's car does. In the PS2's float (`ps2_float::F`), whose add rounds otherwise than the
/// host's.
pub fn mxvatv_driver_phase(steer: ps2_float::F) -> ps2_float::F {
    ps2_float::F(0.5) * (ps2_float::F::ONE + steer)
}

/// SLUS-21104's own steer clip for an MX vs. ATV car's driver (F102), as its ELF names them:
/// `buggy_steer` for the buggy, `baja_steer` for the monster truck and the baja, `Golf_steer` for
/// the golf cart, `SandRail_steer` for the sandrail. Each is loose on the disc's PSR as
/// `Rider\Anim\<clip>.mot` ([`mxvatv_steer_member`]), and import-atv's car pack carries the four.
pub fn mxvatv_own_steer(machine: game_sim::car::MxvatvMachine) -> &'static str {
    use game_sim::car::MxvatvMachine::*;
    match machine {
        Buggy => "buggy_steer",
        MonsterTruck | Baja => "baja_steer",
        GolfCart => "Golf_steer",
        Sandrail => "SandRail_steer",
    }
}

/// The car pack's member holding [`mxvatv_own_steer`]: `Rider\Anim\<clip>.mot`, the path it has on
/// SLUS-21104's PSR.
pub fn mxvatv_steer_member(machine: game_sim::car::MxvatvMachine) -> String {
    format!("Rider\\Anim\\{}.mot", mxvatv_own_steer(machine))
}

/// Bind SLUS-21104's steer clip for `machine` (`clip`, read off the car pack) into the rider's own
/// set, and the name to play it by ([`driver_palette`]): `mxvatv:<clip>`, so MX Unleashed's own
/// `buggy_steer` and `baja_steer`, which differ from SLUS-21104's, are not taken for it.
pub fn bind_mxvatv_steer(body: &mut crate::rider::Body, machine: game_sim::car::MxvatvMachine, clip: &crate::skin::Clip) -> String {
    let name = format!("mxvatv:{}", mxvatv_own_steer(machine));
    crate::quad::bind(&mut body.rig.set, &name, clip);
    name
}

/// The buggy's driver's clip (S265): the rider build hands a kind 3 machine's record `buggy_steer`
/// alone (rider_machine_clips, the second name empty).
pub const BUGGY_STEER: &str = "buggy_steer";
/// The monster truck's and the baja's (kinds 4 and 5): `baja_steer` alone.
pub const BAJA_STEER: &str = "baja_steer";

/// The steer clip the driver of the car drawn by `model_name` plays: [`BUGGY_STEER`] for the buggy's
/// two liveries, [`BAJA_STEER`] for the truck's and the baja's.
pub fn steer_clip(model_name: &str) -> &'static str {
    if model_name.to_ascii_lowercase().starts_with("buggy") { BUGGY_STEER } else { BAJA_STEER }
}

/// The driver's node matrices (S265), as [`crate::biplane::pilot_palette`] the pilot's: the body
/// posed by the car's one steer clip (`clip`, [`steer_clip`]) sampled at `phase` of its length — the
/// selection's single-clip arm, the mix axis unread — held on to the seat's `anchors` at full
/// strength with both feet on, and the body's own pose put back. `phase` is the
/// body's phase axis, which the car's driver request eases towards `0.5 * (1 + steer)`, so a
/// centred wheel sits half-way through the clip. `None` if the rider's archive lacks the clip.
///
/// No steering wheel is turned: only the buggy's model has one (`steeringWheel`), and the original
/// looks it up nowhere (the name is not in the program), so it stays at its bind.
pub fn driver_palette(body: &mut crate::rider::Body, anchors: &crate::rider::Anchors, clip: &str, phase: f32) -> Option<Vec<M4>> {
    use game_sim::motion::Animations;
    let set = &mut body.rig.set;
    set.load(clip);
    let id = set.id(clip)?;
    let pose = set.pose.clone();
    {
        let set = &mut body.rig.set;
        let b = &set.clips[id.0 as usize];
        b.clip.pose(phase.clamp(0.0, 1.0) * b.clip.duration(), &b.joints, &mut set.pose);
    }
    let palette = body.seated_palette(anchors).0;
    body.rig.set.pose = pose;
    Some(palette)
}

/// Where a node of the model sits in the model's own space, by name.
pub fn node_at(model: &Model, name: &str) -> Option<V3> {
    let i = find(model, name)?;
    Some(model.world(i).point(v3(0.0, 0.0, 0.0)))
}

pub(crate) fn find(model: &Model, name: &str) -> Option<usize> {
    model.nodes.iter().position(|n| n.name.eq_ignore_ascii_case(name))
}

/// Every node's matrix in the model's space, `local` composed down the tree.
pub(crate) fn compose(model: &Model, local: &[M4]) -> Vec<M4> {
    (0..model.nodes.len())
        .map(|node| {
            let (mut m, mut at, mut guard) = (M4::IDENTITY, Some(node), 0);
            while let Some(i) = at.filter(|&i| i < local.len() && guard <= local.len()) {
                m = m.mul(local[i]);
                at = model.nodes[i].parent;
                guard += 1;
            }
            m
        })
        .collect()
}

pub(crate) fn origin(m: M4) -> V3 {
    v3(m.0[3][0], m.0[3][1], m.0[3][2])
}

/// A point of the model's space in the frame `m` places, as the frame's own (its rows may be
/// scaled).
pub(crate) fn into(m: M4, p: V3) -> V3 {
    let d = p.sub(origin(m));
    let row = |i: usize| v3(m.0[i][0], m.0[i][1], m.0[i][2]);
    let along = |i: usize| {
        let r = row(i);
        let l = r.dot(r);
        if l > 1e-12 { d.dot(r) / l } else { 0.0 }
    };
    v3(along(0), along(1), along(2))
}

/// Turn a node about its own `axis` by `angle`, its place kept.
pub(crate) fn turn(local: &mut M4, axis: V3, angle: f32) {
    *local = about(axis, angle).mul(*local);
}

/// The turn that takes the direction `from` to `to`, about `axis` only where one is given (both
/// flattened across it), or the shortest. Nothing for a direction too short to read.
fn turn_between(from: V3, to: V3, axis: Option<V3>) -> Option<M4> {
    let flat = |v: V3| match axis {
        Some(a) => v.sub(a.scale(v.dot(a))),
        None => v,
    };
    let (a, b) = (flat(from), flat(to));
    if a.len() < 1e-6 || b.len() < 1e-6 {
        return None;
    }
    let (a, b) = (a.norm(), b.norm());
    let cross = a.cross(b);
    let angle = cross.len().atan2(a.dot(b));
    if angle.abs() < 1e-7 {
        return None;
    }
    let about_axis = match axis {
        Some(ax) => ax.scale(cross.dot(ax).signum()),
        None => cross.norm(),
    };
    Some(about(about_axis, angle))
}

/// Aim node `i` at `target` as it was aimed at `bind_target` in the bind pose: turned in its own
/// frame (about its own `axis` only, where given) by what takes the one to the other. `now` is every
/// node's matrix as posed so far and `bind` the model's own.
pub(crate) fn aim(local: &mut [M4], i: usize, now: &[M4], bind: &[M4], target: V3, bind_target: V3, axis: Option<V3>) {
    let was = into(bind[i], bind_target);
    let is = into(now[i], target);
    if let Some(r) = turn_between(was, is, axis) {
        local[i] = r.mul(local[i]);
    }
}

/// The tire's matrix spun about its own x and stretched in its parent's y about its own middle.
pub(crate) fn spin_and_stretch(local: &mut M4, tire: &Tire, stretch: bool) {
    turn(local, v3(1.0, 0.0, 0.0), tire.spin);
    if stretch && (tire.scale - 1.0).abs() > 1e-6 {
        let keep = local.0[3];
        let mut s = M4::IDENTITY;
        s.0[1][1] = tire.scale;
        *local = local.mul(s);
        local.0[3] = keep;
    }
}

/// The car's model posed by its four tires (in [`TIRES`]' order), in the model's own space and node
/// order: what the GPU skins the car with and the software path skins a copy into. A node the model
/// does not have is left as it is.
pub fn pose(model: &Model, tires: &[Tire; 4]) -> Vec<M4> {
    let mut local: Vec<M4> = model.nodes.iter().map(|n| n.local).collect();
    let bind = compose(model, &local);
    if find(model, HUBS[0]).is_some() {
        if !truck(model, &mut local, &bind, tires) {
            truck_aims(model, &mut local, &bind, tires);
        }
    } else {
        if !buggy(model, &mut local, &bind, tires) {
            arms(model, &mut local, &bind, tires);
        }
        cart(model, &mut local, tires);
    }
    compose(model, &local)
}

/// The golf cart's front (MD157, the port's own rig, by eye): each hub lifted by its compression and
/// steered, its tire spun. Nothing on a model without [`CART_HUBS`].
fn cart(model: &Model, local: &mut [M4], tires: &[Tire; 4]) {
    for (side, hub) in CART_HUBS.iter().enumerate() {
        let Some(h) = find(model, hub) else { continue };
        lift(&mut local[h], tires[side].compression);
        turn(&mut local[h], v3(0.0, 1.0, 0.0), tires[side].steer);
        if let Some(t) = find(model, TIRES[side]) {
            spin_and_stretch(&mut local[t], &tires[side], false);
        }
    }
}

pub(crate) fn lift(local: &mut M4, by: f32) {
    local.0[3][1] += by;
}

/// The truck's two axles, front then rear: the axle, the node its drive line looks from, and the
/// drive line, which hangs under the axle.
pub const AXLES: [[&str; 3]; 2] = [["FrontAxle", "FrontAxleNode", "FrontDriveLine"], ["RearAxle", "RearAxleNode", "RearDriveLine"]];

/// The truck's corners, in [`TIRES`]' order, as its strut and swingarm nodes are named.
const CORNERS: [&str; 4] = ["FrontLeft", "FrontRight", "RearLeft", "RearRight"];

/// Whether `model` carries every node of the truck's rig as the original poses it ([`truck`]): the
/// four [`HUBS`] and [`TIRES`], each corner's lower strut and its two swingarms and their nodes, and
/// the [`AXLES`]. A model without them is posed by the port's own aims.
pub fn has_truck_rig(model: &Model) -> bool {
    let corners = CORNERS.iter().flat_map(|c| {
        [format!("{c}LowerStrut"), format!("{c}UpperSwingarm"), format!("{c}LowerSwingarm"), format!("{c}UpperSwingarmNode"), format!("{c}LowerSwingarmNode")]
    });
    let names: Vec<String> = HUBS.iter().chain(TIRES.iter()).chain(AXLES.iter().flatten()).map(|s| s.to_string()).chain(corners).collect();
    names.iter().all(|n| find(model, n).is_some())
}

/// The frame that looks along `dir` with its y as near `up` as it goes, as the original builds it:
/// rows [up' × dir, up', dir], up' = dir × (up × dir), both made unit.
fn look(dir: V3, up: V3, at: [f32; 4]) -> M4 {
    let along = dir.norm();
    let square = dir.cross(up.cross(dir)).norm();
    of_rows(square.cross(along), square, along, at)
}

/// A frame of the model's space taken into node `i`'s parent's, as its local: the parent's turn
/// undone (a rigid one, so turned back), the node's place kept.
fn into_parent(model: &Model, local: &mut [M4], now: &[M4], i: usize, frame: M4) {
    let p = model.nodes[i].parent.map_or(M4::IDENTITY, |p| now[p]);
    let back = M4(std::array::from_fn(|r| if r == 3 { [0.0, 0.0, 0.0, 1.0] } else { [p.0[0][r], p.0[1][r], p.0[2][r], 0.0] }));
    let keep = local[i].0[3];
    local[i] = frame.mul(back);
    local[i].0[3] = keep;
}

/// The truck's rig as the original writes it (S343), every turn set afresh:
///
/// * Each hub is put at its bind place lifted by its tire's compression and set about y by its
///   steer; each tire is set about x by its spin and stretched in y by its scale; each lower strut
///   is put at its bind place lifted by its tire's compression.
/// * Each axle is put at its bind place lifted by its pair's mean compression and set about z by
///   the angle whose cosine is w ÷ √(w² + d²), w the front hubs' spread across and d the right
///   tire's compression less the left's, signed as d.
/// * Each drive line, and then each swingarm, takes the frame that looks from a fixed place to the
///   node it reaches for, y as near up as it goes: the drive line from its axle node's bind place
///   to its own place, the swingarm from its own bind place to its swingarm node, which rides the
///   lower strut. Its place is kept.
///
/// False, and nothing written, for a model without the rig's nodes ([`has_truck_rig`]).
fn truck(model: &Model, local: &mut [M4], bind: &[M4], tires: &[Tire; 4]) -> bool {
    if !has_truck_rig(model) {
        return false;
    }
    let at = |name: &str| find(model, name).expect("checked by has_truck_rig");
    let (x, y, z) = (v3(1.0, 0.0, 0.0), v3(0.0, 1.0, 0.0), v3(0.0, 0.0, 1.0));
    for (k, tire) in tires.iter().enumerate() {
        let hub = at(HUBS[k]);
        local[hub].0[3][1] = origin(bind[hub]).y + tire.compression;
        set(&mut local[hub], y, tire.steer);
        let t = at(TIRES[k]);
        set(&mut local[t], x, tire.spin);
        let keep = local[t].0[3];
        let mut s = M4::IDENTITY;
        s.0[1][1] = tire.scale;
        local[t] = local[t].mul(s);
        local[t].0[3] = keep;
    }
    for (k, tire) in tires.iter().enumerate() {
        let strut = at(&format!("{}LowerStrut", CORNERS[k]));
        local[strut].0[3][1] = origin(bind[strut]).y + tire.compression;
    }
    let spread = origin(bind[at(HUBS[1])]).x - origin(bind[at(HUBS[0])]).x;
    for (a, pair) in [(0, [0, 1]), (1, [2, 3])] {
        let axle = at(AXLES[a][0]);
        let (left, right) = (tires[pair[0]].compression, tires[pair[1]].compression);
        local[axle].0[3][1] = origin(bind[axle]).y + (left + right) * 0.5;
        let d = right - left;
        let angle = (spread / (spread * spread + d * d).sqrt()).clamp(-1.0, 1.0).acos();
        set(&mut local[axle], z, if d < 0.0 { -angle } else { angle });
    }
    let now = compose(model, local);
    for [_, from, line] in AXLES.map(|a| a.map(at)) {
        let frame = look(origin(now[line]).sub(origin(bind[from])), y, [0.0, 0.0, 0.0, 1.0]);
        into_parent(model, local, &now, line, frame);
    }
    for level in ["Upper", "Lower"] {
        for corner in CORNERS {
            let arm = at(&format!("{corner}{level}Swingarm"));
            let node = at(&format!("{corner}{level}SwingarmNode"));
            let frame = look(origin(now[node]).sub(origin(bind[arm])), y, [0.0, 0.0, 0.0, 1.0]);
            into_parent(model, local, &now, arm, frame);
        }
    }
    true
}

/// The truck's rig in the port's own form, for a model without every node of the original's
/// ([`has_truck_rig`]): hubs and lower struts lifted, axles lifted and rolled, then the drive lines
/// and swingarms aimed.
fn truck_aims(model: &Model, local: &mut [M4], bind: &[M4], tires: &[Tire; 4]) {
    let at = |name: &str| find(model, name);
    for (k, tire) in tires.iter().enumerate() {
        if let Some(h) = at(HUBS[k]) {
            lift(&mut local[h], tire.compression);
            turn(&mut local[h], v3(0.0, 1.0, 0.0), tire.steer);
        }
        if let Some(t) = at(TIRES[k]) {
            spin_and_stretch(&mut local[t], tire, true);
        }
        let side = ["FrontLeft", "FrontRight", "RearLeft", "RearRight"][k];
        if let Some(s) = at(&format!("{side}LowerStrut")) {
            lift(&mut local[s], tire.compression);
        }
    }
    let now = compose(model, local);
    for (axle, pair) in [("FrontAxle", [0, 1]), ("RearAxle", [2, 3])] {
        let (Some(a), Some(right)) = (at(axle), at(HUBS[pair[1]])) else { continue };
        let mean = (tires[pair[0]].compression + tires[pair[1]].compression) / 2.0;
        lift(&mut local[a], mean);
        // Lifted, the axle meets the right hub where its own compression put it.
        let mut lifted = now.to_vec();
        lifted[a].0[3][1] += mean;
        aim(local, a, &lifted, bind, origin(now[right]), origin(bind[right]), Some(v3(0.0, 0.0, 1.0)));
    }
    let now = compose(model, local);
    let mut aims: Vec<(String, String)> = vec![("FrontDriveLine".into(), "FrontAxleNode".into()), ("RearDriveLine".into(), "RearAxleNode".into())];
    for side in ["FrontLeft", "FrontRight", "RearLeft", "RearRight"] {
        for level in ["Upper", "Lower"] {
            let arm = format!("{side}{level}Swingarm");
            aims.push((arm.clone(), format!("{arm}Node")));
        }
    }
    for (node, target) in aims {
        if let (Some(i), Some(t)) = (at(&node), at(&target)) {
            aim(local, i, &now, bind, origin(now[t]), origin(bind[t]), None);
        }
    }
}

/// Whether `model` carries every node of the baja's and the buggy's rig as the original poses it
/// ([`buggy`]): the arms, hubs and marks of [`ARMS`] and [`SWINGARM_NODES`], the [`SWING_ARM`] and
/// the four [`TIRES`]. A model without them (MD157's cars) is posed by the port's own aims.
pub fn has_buggy_rig(model: &Model) -> bool {
    ARMS.iter().flatten().chain(SWINGARM_NODES.iter().flatten()).chain(TIRES.iter()).chain([&SWING_ARM]).all(|n| find(model, n).is_some())
}

/// Replace a node's turn with `angle` about `axis`, its place kept.
fn set(local: &mut M4, axis: V3, angle: f32) {
    let keep = local.0[3];
    *local = about(axis, angle);
    local.0[3] = keep;
}

/// A matrix of the three rows and the place `at`.
fn of_rows(x: V3, y: V3, z: V3, at: [f32; 4]) -> M4 {
    M4([[x.x, x.y, x.z, 0.0], [y.x, y.y, y.z, 0.0], [z.x, z.y, z.z, 0.0], at])
}

/// The angle whose sine is `s`, `s` held to ±1.
fn asin(s: f32) -> f32 {
    s.clamp(-1.0, 1.0).asin()
}

/// The baja's and the buggy's rig as the original writes it (S264), every turn set afresh rather
/// than added to the model's own, so a car at rest is not quite its model: the turns the model's
/// tires, hubs and struts carry are dropped.
///
/// * Each front hub is set about y by its steer, each tire about x by its spin.
/// * Right then left, each upper arm is set about z (−z on the left) by 1.25 × compression ÷ (the
///   front right hub's distance from its upper arm). The lower arm is set about z by the angle whose
///   sine is the z of (to its bottom swingarm node × to the hub's bottom node), both from its own
///   place; then the hub is turned in its own frame about z by the angle whose sine is the z of (to
///   the hub's bottom node × to the bottom swingarm node), both from the top swingarm node.
/// * The swing arm's frame looks along from the rear left tire's rest place, lifted by the higher
///   rear compression and brought to the middle, toward the swing arm, with y kept as near up as it
///   goes.
/// * The rear tires are set about x by their spin, and all four stretched in y by their scale.
/// * Each strut pair's two nodes both take the frame whose y runs from the lower node to the upper,
///   z the car's z and x the two's cross (neither squared nor made unit, as the original's).
///
/// False, and nothing written, for a model without the rig's nodes ([`has_buggy_rig`]).
fn buggy(model: &Model, local: &mut [M4], bind: &[M4], tires: &[Tire; 4]) -> bool {
    if !has_buggy_rig(model) {
        return false;
    }
    let at = |name: &str| find(model, name).expect("checked by has_buggy_rig");
    let (x, y, z) = (v3(1.0, 0.0, 0.0), v3(0.0, 1.0, 0.0), v3(0.0, 0.0, 1.0));
    let tire = TIRES.map(at);
    let length = origin(bind[at(ARMS[1][2])]).sub(origin(bind[at(ARMS[1][0])])).len();
    let swing = if length > 1e-6 { ARM_SWING / length } else { 0.0 };
    for side in 0..2 {
        set(&mut local[at(ARMS[side][2])], y, tires[side].steer);
        set(&mut local[tire[side]], x, tires[side].spin);
    }
    for side in [1, 0] {
        let [upper, lower, hub, bottom] = ARMS[side].map(at);
        let [arm_bottom, arm_top] = SWINGARM_NODES[side].map(at);
        let up = if side == 1 { z } else { z.scale(-1.0) };
        set(&mut local[upper], up, swing * tires[side].compression);
        set(&mut local[lower], z, 0.0);
        let now = compose(model, local);
        let pivot = origin(bind[lower]);
        let (a, b) = (origin(now[bottom]).sub(pivot).norm(), origin(now[arm_bottom]).sub(pivot).norm());
        set(&mut local[lower], z, asin(b.cross(a).z));
        let now = compose(model, local);
        let top = origin(now[arm_top]);
        let (a, b) = (origin(now[bottom]).sub(top).norm(), origin(now[arm_bottom]).sub(top).norm());
        turn(&mut local[hub], z, asin(a.cross(b).z));
    }
    let arm = at(SWING_ARM);
    let rest = origin(bind[tire[2]]);
    let target = v3(0.0, rest.y + tires[2].compression.max(tires[3].compression), rest.z);
    let along = origin(bind[arm]).sub(target).norm();
    let square = along.cross(y.cross(along)).norm();
    local[arm] = of_rows(square.cross(along), square, along, local[arm].0[3]);
    for k in 2..4 {
        set(&mut local[tire[k]], x, tires[k].spin);
    }
    for (k, t) in tire.iter().enumerate() {
        let keep = local[*t].0[3];
        let mut s = M4::IDENTITY;
        s.0[1][1] = tires[k].scale;
        local[*t] = local[*t].mul(s);
        local[*t].0[3] = keep;
    }
    let now = compose(model, local);
    for side in ["FrontLeft", "FrontRight", "RearLeft", "RearRight"] {
        for n in ["01", "02"] {
            let (Some(u), Some(l)) = (find(model, &format!("{side}Strut_{n}_Upper")), find(model, &format!("{side}Strut_{n}_Lower"))) else { continue };
            let dir = origin(now[u]).sub(origin(now[l])).norm();
            let frame = of_rows(dir.cross(z), dir, z, [0.0, 0.0, 0.0, 1.0]);
            for i in [l, u] {
                // Into the parent's frame: its turn undone (a rigid one, so turned back).
                let p = model.nodes[i].parent.map_or(M4::IDENTITY, |p| now[p]);
                let back = M4(std::array::from_fn(|r| if r == 3 { [0.0, 0.0, 0.0, 1.0] } else { [p.0[0][r], p.0[1][r], p.0[2][r], 0.0] }));
                let keep = local[i].0[3];
                local[i] = frame.mul(back);
                local[i].0[3] = keep;
            }
        }
    }
    true
}

/// The baja's and the buggy's rig: the front arms swung and the hubs steered, the lower arms aimed,
/// the swing arm aimed at the rear tires, the tires spun, then every strut pair aimed at each other.
fn arms(model: &Model, local: &mut [M4], bind: &[M4], tires: &[Tire; 4]) {
    let at = |name: &str| find(model, name);
    let z = v3(0.0, 0.0, 1.0);
    // How far an arm swings for a foot: the front right hub's distance from its upper arm.
    let length = match (at(ARMS[1][0]), at(ARMS[1][2])) {
        (Some(u), Some(h)) => origin(bind[h]).sub(origin(bind[u])).len(),
        _ => 0.0,
    };
    for (side, names) in ARMS.iter().enumerate() {
        let tire = &tires[side];
        let (Some(upper), Some(hub)) = (at(names[0]), at(names[2])) else { continue };
        // Up on each side: the way the hub lies from the arm's pivot, across.
        let out = into(bind[upper], origin(bind[hub])).x.signum();
        let swing = if length > 1e-6 { ARM_SWING * tire.compression / length } else { 0.0 } * out;
        turn(&mut local[upper], z, swing);
        turn(&mut local[hub], z, -swing);
        turn(&mut local[hub], v3(0.0, 1.0, 0.0), tire.steer);
        if let Some(t) = at(TIRES[side]) {
            spin_and_stretch(&mut local[t], tire, false);
        }
    }
    let now = compose(model, local);
    for names in ARMS {
        if let (Some(lower), Some(bottom)) = (at(names[1]), at(names[3])) {
            aim(local, lower, &now, bind, origin(now[bottom]), origin(bind[bottom]), Some(z));
        }
    }
    if let (Some(arm), Some(rl)) = (at(SWING_ARM), at(TIRES[2])) {
        let up = tires[2].compression.max(tires[3].compression);
        let rest = origin(bind[rl]);
        let rest = v3(0.0, rest.y, rest.z);
        aim(local, arm, &now, bind, rest.add(v3(0.0, up, 0.0)), rest, Some(v3(1.0, 0.0, 0.0)));
    }
    for k in 2..4 {
        if let Some(t) = at(TIRES[k]) {
            spin_and_stretch(&mut local[t], &tires[k], true);
        }
    }
    let now = compose(model, local);
    for side in ["FrontLeft", "FrontRight", "RearLeft", "RearRight"] {
        for n in ["01", "02"] {
            let (Some(u), Some(l)) = (at(&format!("{side}Strut_{n}_Upper")), at(&format!("{side}Strut_{n}_Lower"))) else { continue };
            aim(local, u, &now, bind, origin(now[l]), origin(bind[l]), None);
            aim(local, l, &now, bind, origin(now[u]), origin(bind[u]), None);
        }
    }
}

// ---------------------------------------------------------------------------------------------------
// the golf cart's driver (F104b)
// ---------------------------------------------------------------------------------------------------

/// The feet's offsets from the golf cart's request's foot points, in the cart's frame, left then
/// right: SLUS-21104's rider actor's own (MD39a golf.ee.bin, actor `+0x400`, `+0x410`), not MX
/// Unleashed's (`game_sim::ragdoll_riding`'s).
pub const GOLF_FOOT_POINTS: [ps2_float::Vf; 2] = [
    ps2_float::Vf([f32::from_bits(0xbccb_48d0), f32::from_bits(0xbdf1_7ce3), f32::from_bits(0xbe24_9eed), 1.0]),
    ps2_float::Vf([f32::from_bits(0x3d16_9a09), f32::from_bits(0xbdf1_7ce3), f32::from_bits(0xbe24_9eed), 1.0]),
];

/// Each of the rider's 18 parts' centre of mass in its node's frame, in `mrider.phy`'s order, as
/// SLUS-21104's part records hold them (MD39a golf.ee.bin, each part's body `+0x1a0`): the file's `CG`
/// for a `DefaultCG = F` part, and for the rest the bounding centre of that node in SLUS-21104's own
/// rider model, `Rider\Anim\mrider.psg` (F112: `Body::ragdoll_rig` over that model and SLUS-21104's
/// `mrider.phy` gives these bit for bit), which MX Unleashed's thq1 model has otherwise (the head, the
/// shoulders, the arms, the hands and the feet by up to 0.42 ft). Kept here as numbers since the car
/// pack carries no `mrider.psg`.
pub const MXVATV_RIDER_COFG: [[u32; 3]; 18] = [
    [0x0000_0000, 0x390f_a400, 0x392d_8c00],
    [0x0000_0000, 0x3e32_8d87, 0x3e1c_4956],
    [0x0000_0000, 0x3e99_9999, 0x0000_0000],
    [0x0000_0000, 0x3e99_9999, 0x0000_0000],
    [0x3f1a_7a7d, 0xbe84_5308, 0xbbc3_1160],
    [0x3f10_d784, 0xbe0c_968a, 0x3b5e_b940],
    [0x3ecc_cccc, 0x0000_0000, 0x0000_0000],
    [0x3e87_f79c, 0xbd51_5cea, 0x3d62_2680],
    [0xbf1a_753f, 0xbe84_5308, 0xbbc3_1160],
    [0xbf10_e8d1, 0xbe1b_cf2d, 0x3b5e_b940],
    [0xbecc_cccc, 0x0000_0000, 0x0000_0000],
    [0xbe7a_4010, 0xbd0c_2a46, 0x3d62_2680],
    [0x0000_0000, 0xbf00_0000, 0x0000_0000],
    [0x0000_0000, 0xbf00_0000, 0x0000_0000],
    [0xbbfb_c1a0, 0xbe30_24b4, 0x3e80_a277],
    [0x0000_0000, 0xbf00_0000, 0x0000_0000],
    [0x0000_0000, 0xbf00_0000, 0x0000_0000],
    [0x3bfb_c1a0, 0xbe30_24b4, 0x3e80_a277],
];

/// `rig` (the thq1 body's, [`crate::rider::Body::ragdoll_rig`]) with SLUS-21104's centres of mass
/// ([`MXVATV_RIDER_COFG`]): the riding skeleton SLUS-21104's ride kit is built over.
pub fn mxvatv_rider_rig(mut rig: game_sim::ragdoll_ride::Rig) -> game_sim::ragdoll_ride::Rig {
    for (p, c) in rig.parts.iter_mut().zip(MXVATV_RIDER_COFG) {
        p.cofg = ps2_float::Vf::new(f32::from_bits(c[0]), f32::from_bits(c[1]), f32::from_bits(c[2]), 1.0);
    }
    rig
}

/// SLUS-21104's riding world: three passes, at least 27 substeps a second (MD39a golf.ee.bin's world,
/// the golf actor's `+0x27c`), where MX Unleashed's runs 25 (`game_sim::ragdoll::RIDE_WORLD`).
pub const GOLF_RIDE_WORLD: game_sim::biplane::World = game_sim::biplane::World { iterations: 3, rate: ps2_float::F(27.0) };

/// **The golf cart's driver's skeleton for the spring** (F104b): SLUS-21104's own `Golf_steer`
/// (`clip`, bound with [`bind_mxvatv_steer`]) posed at `phase`, as the riding body reads it
/// ([`crate::rider::Body::ragdoll_posed`]). It hangs at the cart's request's frame itself, with no
/// seat offset: SLUS-21104 places a ridden request's skeleton at the request's base (`+0x1b0`, zero
/// on the cart), not at the pelvis box, which misses the image's bones by up to 1 ft. The body's own
/// pose is put back. `None` without the clip.
pub fn golf_driver_posed(
    body: &mut crate::rider::Body,
    doll: &crate::rider::Ragdolled,
    clip: &str,
    phase: f32,
) -> Option<game_sim::ragdoll_ride::Posed> {
    use game_sim::motion::Animations;
    let set = &mut body.rig.set;
    set.load(clip);
    let id = set.id(clip)?;
    let pose = set.pose.clone();
    {
        let b = &set.clips[id.0 as usize];
        b.clip.pose(phase.clamp(0.0, 1.0) * b.clip.duration(), &b.joints, &mut set.pose);
    }
    let posed = body.ragdoll_posed(doll);
    body.rig.set.pose = pose;
    Some(posed)
}

/// **The golf cart's driver's node matrices off its riding body** (F104b): each part's node at its
/// body (`nodes`, `GolfDriver::riding`'s `Riding::nodes`, in the world), every other node under its
/// parent as `clip` at `phase` has it, in the space of `at`. The body's own pose is put back. `None`
/// without the clip.
pub fn golf_driver_palette(
    body: &mut crate::rider::Body,
    doll: &crate::rider::Ragdolled,
    clip: &str,
    phase: f32,
    nodes: &[game_sim::math::Mat4],
    at: M4,
) -> Option<Vec<M4>> {
    use game_sim::motion::Animations;
    let set = &mut body.rig.set;
    set.load(clip);
    let id = set.id(clip)?;
    let pose = set.pose.clone();
    {
        let b = &set.clips[id.0 as usize];
        b.clip.pose(phase.clamp(0.0, 1.0) * b.clip.duration(), &b.joints, &mut set.pose);
    }
    let palette = body.ragdoll_palette(doll, nodes, at);
    body.rig.set.pose = pose;
    Some(palette)
}

/// **The golf cart's driver as SLUS-21104 holds it** (F104b): MX Unleashed's riding body
/// (`game_sim::ragdoll_riding::Riding`) with SLUS-21104's foot offsets ([`GOLF_FOOT_POINTS`]) and
/// riding world ([`GOLF_RIDE_WORLD`]), and five box constraints where MX Unleashed has one: the cart's
/// request's pelvis, head, upper torso and shoulder boxes, each on its part
/// (`game_sim::ragdoll::GOLF_BOX_PARTS`), all in the request's frame and carried by the hold velocity.
pub struct GolfDriver {
    pub riding: game_sim::ragdoll_riding::Riding,
    /// The main part's rest as the last tick's skeleton had it (B42, F110): what this tick's main
    /// bone is set with, as `Riding::step` sets it.
    main_rest: Option<ps2_float::Vf>,
}

impl GolfDriver {
    pub fn new(kit: &game_sim::ragdoll_ride::Kit) -> GolfDriver {
        let mut riding = game_sim::ragdoll_riding::Riding::new(kit);
        riding.actor.foot_points = GOLF_FOOT_POINTS;
        GolfDriver { riding, main_rest: None }
    }

    /// **One tick**: the actor's mode machine (the first tick's riding entry poses the bones where
    /// `posed` has them under the request's frame), then the world stepped with the five `boxes`
    /// (centre and half-size each, in the request's order) on every tick, the first included (F112),
    /// the spring pulling each bone to `posed`.
    pub fn step(
        &mut self,
        kit: &game_sim::ragdoll_ride::Kit,
        posed: &game_sim::ragdoll_ride::Posed,
        r: &game_sim::ragdoll_body::Request,
        boxes: &[(ps2_float::Vf, ps2_float::Vf); 5],
        dt: ps2_float::F,
        world: &mut dyn game_sim::world::World,
    ) {
        use game_sim::ragdoll::{Among, Carrier, Drive, GOLF_BOX_PARTS, MAIN, PARTS, PartBox};
        use game_sim::ragdoll_contact::{BikeBox, Open};
        use ps2_float::{F, Vf};
        const UNIT_W: Vf = Vf([0.0, 0.0, 0.0, 1.0]);
        let mut rests = [UNIT_W; PARTS];
        for (i, rest) in rests.iter_mut().enumerate() {
            *rest = posed.rests.get(i).or(kit.rig.parts.get(i).map(|p| &p.rest)).copied().unwrap_or(UNIT_W);
        }
        let rig_rest = kit.rig.parts.get(MAIN).map_or(UNIT_W, |p| p.rest);
        let main_rest = self.main_rest.unwrap_or(rig_rest);
        self.main_rest = Some(rests[MAIN]);
        let now = game_sim::ragdoll_ride::nodes(kit, Some(posed), &r.frame);
        let mut points = [UNIT_W; PARTS];
        for ((p, b), part) in points.iter_mut().zip(&now).zip(&kit.rig.parts) {
            let (mut drawn, mut start) = (game_sim::math::Mat4([Vf::ZERO; 4]), game_sim::ragdoll_pose::Start::default());
            game_sim::ragdoll_pose::pose(b, part.cofg, &mut drawn, &mut start, None, &kit.tables.acos, &kit.tables.curve);
            *p = start.position;
        }
        let skeleton = game_sim::ragdoll_body::Skeleton { points, rests, main_rest };
        // The first tick's riding entry poses every bone still where the skeleton has it (an unplaced
        // body has no drawn matrices to move from), as `Riding::step`'s entry does.
        let mut entry = GolfEntry { kit, now: &now, first: !self.riding.placed() };
        if entry.first {
            self.riding.actor.clip = 0;
        }
        // As the actor's own update (`Actor::tick`, F110): the look clocks, the mode machine while the
        // request is live, the physics, then the tail's impact. The riding body's own random numbers.
        // (The request carries no effect or fade.) The first tick is no different (F112): SLUS-21104's
        // riding entry (atv 0x004eef40) puts its own world in (actor `+0x544`, `+0x54c`: 27 a second)
        // and turns the pelvis box on and, with the actor's five-box switch `+0x4f0` set (1 in MD39a's
        // golf image), the other four too, so its first physics step already holds all five.
        self.riding.stepped_with_rng(kit, |actor, rng| {
            actor.look.tick(dt);
            if r.live {
                actor.mode(dt, r, &skeleton, &kit.wrecks, &mut *world, rng, &mut entry);
            } else {
                actor.placed = false;
            }
            let tail = |actor: &mut game_sim::ragdoll_body::Actor| {
                actor.impact = if actor.touching { game_sim::ragdoll_body::impact(&actor.contacts) } else { UNIT_W };
            };
            // As the actor's own physics: a repose tick runs the outside pose (none here) and clears it.
            if actor.repose {
                actor.repose = false;
                return tail(actor);
            }
            if !(actor.placed && actor.active) {
                return tail(actor);
            }
            // A riding re-entry puts back MX Unleashed's world: SLUS-21104's every tick.
            actor.ragdoll.world = GOLF_RIDE_WORLD;
            let drive = Drive {
                bike: Carrier { rows: r.rows, spin: F(r.rates.z()), velocity: r.velocity, centre: r.centre, quat: r.quat },
                points: skeleton.points,
                rests: skeleton.rests,
                hold_targets: actor.hold_targets,
                hold_velocity: actor.hold_velocity,
                gravity_scale: actor.gravity_scale,
                pose_spring: actor.pose_spring,
                pose_damping: actor.pose_damping,
                torques: actor.torques,
                mode: actor.mode as i32,
                fade_length: actor.fade.length,
                fade_left: actor.fade.left,
            };
            let five: [PartBox; 5] = std::array::from_fn(|k| PartBox {
                part: GOLF_BOX_PARTS[k],
                hold: BikeBox { frame: r.frame, centre: boxes[k].0, half: boxes[k].1, carried: Some(actor.hold_velocity) },
            });
            let far = (Vf([-1.0e30, -1.0e30, -1.0e30, 1.0]), Vf([1.0e30, 1.0e30, 1.0e30, 1.0]));
            actor.ragdoll.step_among(
                dt,
                &drive,
                &kit.tables,
                Among { spheres: &kit.spheres, contacts: &mut actor.contacts, terrain: Some((world, far.0, far.1)), scene: &mut Open, bike_box: Some(&five) },
            );
            for b in &mut actor.ragdoll.bones {
                b.body.quat = game_sim::ragdoll_ride::node_of(b.body.position, b.body.quat, UNIT_W).1;
            }
            tail(actor);
        });
    }
}

/// The golf cart's driver's outside on its first tick (F112): the riding entry poses every bone still
/// at `now` (the skeleton under the request's frame) and resets it there, as `Riding::step`'s entry
/// does for a body with no drawn matrices yet. Every other pose (a later entry, a repose) is none.
struct GolfEntry<'a> {
    kit: &'a game_sim::ragdoll_ride::Kit,
    now: &'a [game_sim::ragdoll_pose::Bone],
    first: bool,
}

impl game_sim::ragdoll_body::Outside for GolfEntry<'_> {
    fn pose(&mut self, ragdoll: &mut game_sim::ragdoll::Ragdoll, dt: ps2_float::F, carried: bool) {
        use game_sim::ragdoll::PARTS;
        use game_sim::ragdoll_pose::{Start, pose_all, reset};
        if !self.first || carried {
            return;
        }
        let t = &self.kit.tables;
        let mut starts = [Start::default(); PARTS];
        let mut drawn = [game_sim::math::Mat4([ps2_float::Vf::ZERO; 4]); PARTS];
        pose_all(
            self.now.iter().zip(&self.kit.rig.parts).zip(drawn.iter_mut().zip(starts.iter_mut())).map(|((b, p), (d, s))| (b, p.cofg, d, s)),
            true,
            dt,
            &t.acos,
            &t.curve,
        );
        reset(ragdoll.bones.iter_mut().map(|b| &mut b.body).zip(starts.iter()));
    }
}

/// The golf cart's `.phy` `[Animation]` boxes the cart's request points at (B77), in its order:
/// pelvis, head, upper torso, right shoulder, left shoulder ([`GolfDriver::step`]'s `boxes`).
pub const GOLF_BOXES: [&str; 5] = ["PelvisBox", "HeadBox", "UpperTorsoBox", "UpperRShoulderBox", "UpperLShoulderBox"];

/// The five [`GOLF_BOXES`] (centre and half-size each, in the cart's frame) off the cart's `.phy`
/// (F110). `None` for a file missing one.
pub fn golf_boxes(phy: &[u8]) -> Option<[(ps2_float::Vf, ps2_float::Vf); 5]> {
    const UNIT_W: ps2_float::Vf = ps2_float::Vf([0.0, 0.0, 0.0, 1.0]);
    let ini = game_sim::phy::Ini::parse_bytes(phy);
    let s = ini.section("Animation");
    let mut out = [(UNIT_W, UNIT_W); 5];
    for (o, key) in out.iter_mut().zip(GOLF_BOXES) {
        let (at, size) = (format!("{key}Position"), format!("{key}Size"));
        s.text(&at)?;
        s.text(&size)?;
        *o = (s.vector(&at, UNIT_W), s.vector(&size, UNIT_W));
    }
    Some(out)
}

/// The golf cart's model nodes its driver's hands and feet hold (B77), in the request's order: the
/// hands (`+0xc0`, `+0xd0`), then the feet (`+0xe0`, `+0xf0`), each left then right.
pub const GOLF_HOLDS: [&str; 4] = ["Dummy_Hand_L", "Dummy_Hand_R", "Dummy_Foot_L", "Dummy_Foot_R"];

/// Where each of [`GOLF_HOLDS`] sits in the golf cart's model space. `None` for a model lacking one.
pub fn golf_holds(model: &Model) -> Option<[ps2_float::Vf; 4]> {
    let at = |name: &str| node_at(model, name).map(|v| ps2_float::Vf::new(v.x, v.y, v.z, 1.0));
    let [a, b, c, d] = GOLF_HOLDS.map(at);
    Some([a?, b?, c?, d?])
}

/// **What the live golf cart hands its driver** (F110), as SLUS-21104's golf cart request leaves it
/// (MD39a golf.ee.bin, the request at car `+0x730`): `frame` the cart's scene node in the world
/// (the request's rows, frame, centre and quaternion all come off it), `velocity` and `rates` its
/// rigid body's (`+0x80`, `+0x1d0`), `phase` the driver's phase (car `+0x8d0`, which the request
/// reads as its pitch, [`mxvatv_driver_phase`]).
#[derive(Clone, Copy, Debug)]
pub struct GolfCart {
    pub frame: game_sim::math::Mat4,
    pub velocity: ps2_float::Vf,
    pub rates: ps2_float::Vf,
    pub phase: ps2_float::F,
}

/// **The golf cart's driver request** (F110), field by field as the image holds it: the rows and the
/// centre off the frame, the hands and feet the cart's [`golf_holds`] (`holds`, model space) carried
/// by the frame, the speed the velocity's length, the pitch the phase, the hit velocity the velocity.
/// The look-around is on (`looking`), as F104b's settle has it: it keeps the feet held.
pub fn golf_request(cart: &GolfCart, holds: &[ps2_float::Vf; 4]) -> game_sim::ragdoll_body::Request {
    use ps2_float::{F, Vf};
    let f = &cart.frame;
    let at = f.0[3];
    let world = |p: Vf| game_sim::math::transform_point(f, p);
    let v = cart.velocity;
    let speed = (F(v.x()) * F(v.x()) + F(v.y()) * F(v.y()) + F(v.z()) * F(v.z())).sqrt();
    game_sim::ragdoll_body::Request {
        rows: [f.0[0], f.0[1], f.0[2]],
        frame: *f,
        velocity: v,
        rates: cart.rates,
        hands: [world(holds[0]), world(holds[1])],
        feet: [world(holds[2]), world(holds[3])],
        looking: true,
        hit_velocity: v,
        pitch: cart.phase,
        speed,
        centre: Vf::new(at.x(), at.y(), at.z(), 1.0),
        quat: game_sim::math::mat4_to_quat(f),
        ..Default::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::psg::Node;

    fn node(name: &str, parent: Option<usize>, at: V3) -> Node {
        let mut local = M4::IDENTITY;
        local.0[3] = [at.x, at.y, at.z, 1.0];
        Node { name: name.into(), local, parent, center: at, half_extents: v3(1.0, 1.0, 1.0), radius: 1.0 }
    }

    fn model(nodes: Vec<Node>) -> Model {
        Model { nodes, materials: Vec::new(), meshes: Vec::new(), groups: 1, group_distance: vec![f32::MAX] }
    }

    fn close(a: V3, b: V3) -> bool {
        (a.x - b.x).abs() < 1e-4 && (a.y - b.y).abs() < 1e-4 && (a.z - b.z).abs() < 1e-4
    }

    /// A truck in miniature: two front hubs with their tires, the front axle, a lower strut and its
    /// swingarm node, the swingarm.
    fn truck_model() -> Model {
        model(vec![
            node("MonsterTruck", None, v3(0.0, 0.0, 0.0)),
            node(HUBS[0], Some(0), v3(-4.0, 3.0, 6.0)),
            node(HUBS[1], Some(0), v3(4.0, 3.0, 6.0)),
            node(TIRES[0], Some(1), v3(-1.4, 0.0, 0.0)),
            node(TIRES[1], Some(2), v3(1.4, 0.0, 0.0)),
            node("FrontAxle", Some(0), v3(0.0, 3.0, 6.0)),
            node("FrontLeftLowerStrut", Some(0), v3(0.0, 4.0, 6.0)),
            node("FrontLeftLowerSwingarmNode", Some(6), v3(0.0, -1.0, 0.0)),
            node("FrontLeftLowerSwingarm", Some(0), v3(0.0, 5.0, 1.0)),
        ])
    }

    #[test]
    fn at_rest_a_car_is_its_model() {
        for m in [truck_model(), arms_model()] {
            let p = pose(&m, &[Tire::REST; 4]);
            for (i, posed) in p.iter().enumerate() {
                let w = m.world(i);
                for r in 0..4 {
                    for c in 0..4 {
                        assert!((posed.0[r][c] - w.0[r][c]).abs() < 1e-5, "node {i}: {posed:?} against {w:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn a_truck_hub_rises_with_its_compression_and_the_axle_rolls_to_meet_it() {
        let m = truck_model();
        let mut tires = [Tire::REST; 4];
        tires[1].compression = 1.0;
        let p = pose(&m, &tires);
        assert!(close(origin(p[2]), v3(4.0, 4.0, 6.0)), "{:?}", origin(p[2]));
        assert!(close(origin(p[1]), v3(-4.0, 3.0, 6.0)));
        // The axle, lifted by the pair's mean, points its x up toward the raised right hub.
        let axle = p[5];
        assert!((origin(axle).y - 3.5).abs() < 1e-4);
        let x = v3(axle.0[0][0], axle.0[0][1], axle.0[0][2]);
        assert!((x.y - (1.0f32 / 8.0).atan().sin()).abs() < 1e-4, "{x:?}");
        // The lower strut rises with nothing (its tire is the left), and the swingarm still aims at
        // its node as it did.
        assert!(close(origin(p[6]), v3(0.0, 4.0, 6.0)));
    }

    #[test]
    fn a_tire_spins_about_x_and_a_hub_steers_about_y() {
        let m = truck_model();
        let mut tires = [Tire::REST; 4];
        tires[0].spin = std::f32::consts::FRAC_PI_2;
        tires[0].steer = 0.3;
        let p = pose(&m, &tires);
        // The tire's place swings round the hub by the steer.
        let t = origin(p[3]);
        let d = t.sub(v3(-4.0, 3.0, 6.0));
        assert!((d.len() - 1.4).abs() < 1e-4 && d.z.abs() > 0.3, "{d:?}");
        // Its own y now lies along the hub's z, a quarter turn about x.
        let y = v3(p[3].0[1][0], p[3].0[1][1], p[3].0[1][2]);
        assert!(y.y.abs() < 1e-4 && (y.len() - 1.0).abs() < 1e-4, "{y:?}");
    }

    #[test]
    fn a_squash_is_one_at_rest_and_the_scale_fully_compressed() {
        assert_eq!(squash(0.0, 2.0, 1.2), 1.0);
        assert!((squash(2.0, 2.0, 1.2) - 1.2).abs() < 1e-6);
        assert!((squash(5.0, 2.0, 1.2) - 1.2).abs() < 1e-6);
        assert!((squash(1.0, 2.0, 0.8) - 0.9).abs() < 1e-6);
        assert_eq!(squash(1.0, 0.0, 1.2), 1.0);
    }

    /// A baja in miniature: the front right arm and hub with its tire and bottom node, the lower
    /// arm, and the swing arm with a rear tire.
    fn arms_model() -> Model {
        model(vec![
            node("Baja", None, v3(0.0, 0.0, 0.0)),
            node(ARMS[1][0], Some(0), v3(0.4, 3.0, 6.0)),
            node(ARMS[1][2], Some(1), v3(1.6, -1.5, 0.0)),
            node(TIRES[1], Some(2), v3(0.8, 0.0, 0.0)),
            node(ARMS[1][3], Some(2), v3(0.0, -0.2, 0.0)),
            node(ARMS[1][1], Some(0), v3(0.3, 2.4, 6.0)),
            node(SWING_ARM, Some(0), v3(0.0, 2.2, 0.0)),
            node(TIRES[2], Some(6), v3(-3.2, -0.7, -5.0)),
        ])
    }

    #[test]
    fn an_arm_swings_its_hub_up_and_keeps_it_upright() {
        let m = arms_model();
        let mut tires = [Tire::REST; 4];
        tires[1].compression = 0.5;
        let p = pose(&m, &tires);
        let rest = m.world(2);
        assert!(origin(p[2]).y > origin(rest).y + 0.3, "{:?} from {:?}", origin(p[2]), origin(rest));
        // Upright: the hub's own axes are the model's.
        let y = v3(p[2].0[1][0], p[2].0[1][1], p[2].0[1][2]);
        assert!(close(y, v3(0.0, 1.0, 0.0)), "{y:?}");
        // And the lower arm turned up after it: its x now climbs.
        let x = v3(p[5].0[0][0], p[5].0[0][1], p[5].0[0][2]);
        assert!(x.y > 0.05, "{x:?}");
    }

    #[test]
    fn the_swing_arm_lifts_the_rear_tires_with_the_higher_compression() {
        let m = arms_model();
        let mut tires = [Tire::REST; 4];
        tires[3].compression = 0.6;
        let p = pose(&m, &tires);
        let (was, is) = (origin(m.world(7)), origin(p[7]));
        assert!((is.y - was.y - 0.6).abs() < 0.1, "{was:?} -> {is:?}");
    }
}

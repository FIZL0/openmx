//! What B183's tests ride: a rider off the disc with the shell's kit, wreck body and grips, the wreck
//! and the put-back they go through, and what a riding body's joints say of the bones it entered from.
//! `crates/openmx/tests/drawn_riding_wreck.rs` mounts it too.

use std::sync::Arc;

use game_sim::math::Mat4;
use game_sim::phy::Phy;
use game_sim::ragdoll_ride::Kit;
use game_sim::ragdoll_riding::{Holds, Riding};
use game_sim::ride::Controls;
use game_sim::rider::{Frame, Rider, Tables, Wreckage};
use game_sim::world::Flat;
use ps2_float::{F, Vf};

pub const DT: F = F(game_sim::tick::DeltaTime::CAP_30);

pub struct Setup {
    pub kit: Arc<Kit>,
    pub tables: Tables,
    pub phy: Phy,
    pub world: Flat,
    wreckage: Wreckage,
}

/// The setup, or `None` (said) without the disc.
pub fn setup() -> Option<Setup> {
    use game_render::disc::Disc;
    let mut disc = match Disc::open_configured() {
        Ok(d) => d,
        Err(why) => {
            eprintln!("skipped: {why}");
            return None;
        }
    };
    let names: Vec<String> = disc.entries().iter().map(|e| e.name.clone()).filter(|n| n.to_ascii_lowercase().ends_with(".res")).collect();
    let rider = names.iter().filter(|n| n.to_ascii_lowercase().ends_with("thq1.res")).min_by_key(|n| n.len()).expect("a rider archive").clone();
    let res = disc.res(&rider).expect("the rider archive opens");
    let file = res.read_suffix("anim\\mrider.phy").expect("the rider's archive carries mrider.phy");
    let archives = vec![disc.res(&rider).expect("the rider archive opens")];
    let mut body =
        game_render::rider::Body::load(archives, "thq1", game_render::rider::Sex::Male, "", &[], game_sim::motion::Params::default())
            .expect("the rider's body loads");
    let model = res.read_suffix(&format!("{}.psg", body.geometry())).expect("its model");
    let model = game_render::psg::Model::parse(&model).expect("the model parses");
    let doll = body.ragdoll_rig(&model, &file).expect("every part names a node");
    let mut any = |suffix: &str| {
        let found = names.iter().find_map(|n| disc.res(n).ok().and_then(|r| r.read_suffix(suffix).ok()));
        found.unwrap_or_else(|| panic!("no archive carries {suffix}"))
    };
    let mut kit = Kit::new(&file, doll.rig);
    kit.bike = game_sim::ragdoll_ride::bike_sphere(&any("wreckbikef.col"));
    let part = game_sim::phy::Part::read_bytes(&any("wreckbike.phy"), "PhysicsPart1");
    let wrecks = game_sim::phy::Wrecks::read_bytes(&file);
    let tables = Tables::build();
    let phy = Phy::read_bytes(include_str!("../freeride-bike.phy.txt").as_bytes(), &tables.ride.curve);
    Some(Setup {
        kit: Arc::new(kit),
        tables,
        phy,
        world: Flat { y: F::ZERO, normal: Vf::new(0.0, 1.0, 0.0, 0.0) },
        wreckage: Wreckage { part, wrecks, inertia: game_sim::ride::WRECK_INERTIA },
    })
}

/// The grips and pegs a shell hands over off the drawn bike.
pub fn holds() -> Arc<Holds> {
    Arc::new(Holds {
        root: Mat4::IDENTITY,
        hands: [Vf::new(-0.9, 3.6, 1.4, 1.0), Vf::new(0.9, 3.6, 1.4, 1.0)],
        feet: [Vf::new(-0.6, 1.3, -0.2, 1.0), Vf::new(0.6, 1.3, -0.2, 1.0)],
    })
}

impl Setup {
    /// A rider upside down in the air, who wrecks as soon as wrecks are on.
    pub fn rider(&self, holds: Option<Arc<Holds>>) -> Rider {
        let (up, ahead) = (Vf::new(0.0, 1.0, 0.0, 1.0), Vf::new(0.0, 0.0, 1.0, 0.0));
        let mut r = Rider::new(&self.phy, game_sim::stock::MOUNTS, up, ahead, game_sim::trick::Set::default());
        r.wreckage = Some(self.wreckage.clone());
        r.ragdoll_kit = Some(self.kit.clone());
        r.sense.wrecks_enabled = false;
        r.sense.air_wrecks = true;
        r.holds = holds;
        r.ride.place_on(Vf::new(0.0, 40.0, 0.0, 1.0), ahead, Vf::new(0.0, -1.0, 0.0, 0.0));
        r.ride.chassis.vel = Vf::new(0.0, 10.0, 30.0, 0.0);
        r
    }

    pub fn frame(&mut self, r: &mut Rider, respawn: bool) -> Frame {
        r.frame(&self.phy, &self.tables, &Controls { respawn, ..Controls::default() }, DT, &mut self.world)
    }

    /// Every joint's critical damping after a riding entry from bones on the wreck's inertia, or on
    /// the riding one's.
    fn entered(&self, wreck: bool) -> Vec<[u32; 4]> {
        let mut doll = self.kit.ragdoll.clone();
        for (b, p) in doll.bones.iter_mut().zip(&doll.records.parts) {
            b.set_inertia(if wreck { p.wreck_inertia } else { p.ride_inertia });
        }
        doll.ride_enter(true);
        doll.joints.iter().map(|j| j.critical.to_bits()).collect()
    }

    /// Whether a riding body's joints were set from the wreck's bone inertia (or from the riding
    /// one's). Panics when they are neither.
    pub fn from_the_wreck(&self, riding: &Riding) -> bool {
        assert!(riding.placed(), "the riding body is not on the bike");
        let (wreck, fresh) = (self.entered(true), self.entered(false));
        assert_ne!(wreck, fresh, "the wreck's bone inertia is the riding one's: nothing to tell apart");
        let have: Vec<_> = riding.actor.ragdoll.joints.iter().map(|j| j.critical.to_bits()).collect();
        assert!(have == wreck || have == fresh, "the joints were set from neither inertia");
        have == wreck
    }
}

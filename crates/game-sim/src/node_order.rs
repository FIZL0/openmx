//! **The order the level's collision node lists the riders' bikes in** (S513), which is the order
//! their searches go in ([`crate::rider_contact::gather_in`]): when two bikes' rays strike each other,
//! each list's order (the mirrors before or after its own rays) and so the resolve follow it.
//!
//! The node's list (node `+0x30` count, `+0x38` array) is filed by two calls and nothing else:
//!
//! - add (`0x0026f680` → `0x00273720`): nothing when the object is listed already, else it goes on
//!   the end;
//! - remove (`0x0026f720` → `0x002737e0`): the last object is moved into the removed one's slot.
//!
//! A bike's object goes in when the bike is built (`0x00252ff0`, the players in player order) and at
//! every put-back (`ghost_start`, `0x00250580`). A wreck (`0x00252ca0`) starts the wreck part first,
//! which files the wreck bike's object at the end, and then removes the bike's: the last object, the
//! wreck bike's, moves into the bike's slot. The put-back (`bike_unwreck`, `0x00252ee0`) stops the
//! wreck part first, which removes the wreck bike's object, and then adds the bike's at the end.
//!
//! So every player keeps exactly one slot (the bike's, or its wreck bike's while it is down): a wreck
//! leaves the order as it is, and a put-back takes the player out of the list swap-last and puts it
//! on the end. A put-back of a rider who is not down finds the bike listed and changes nothing. S93's
//! long ride holds P1 before P2 from its start (3113) until P1's put-back at 3461, P2 first until P2's
//! at 5164, then P1 first again; its images 3402, 4661, 5074 and 5505 show just that
//! (`tests/rider_rider_capture.rs`). C10's 2p state was saved with P2 first.
//!
//! A player who leaves the bike for another machine (S514) is wrecked by Switch To Machine (reason
//! `0xe`): its wreck bike holds the slot while it is up on the machine, and the way back is a
//! put-back. C34's free06 images show the slot holding the wreck bike on the buggy and the bike once
//! back on it; biplane.p2m2's shows player 1's wreck bike in its slot between three AI riders'
//! while it flies (`tests/node_order_machine.rs`). The machines' own records are listed ahead of
//! every rider's slot, built with the level, so they do not move the riders' order. The port follows
//! a player on a machine as [`Slot::Down`] ([`crate::rider_contact::slot_on`]): a Sim's player 1 on
//! its plane, car or quad, and split screen's seats, whose order the shell keeps across their Sims.
//!
//! Not proved: the wreck bike's object leaving the node before the put-back (an at-rest disable)
//! gives the same order only with two riders; and no image holds several riders after a return from
//! a machine, so the put-back on the way back is proved only for one rider.

/// What stands in a player's slot.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Slot {
    /// In no slot: no bike in the riders' world (no collision files).
    #[default]
    Away,
    /// The bike's own object.
    Riding,
    /// The wreck bike's object, in the bike's slot, while the rider is down or up on another machine.
    Down,
}

/// The players in the node's list order, and what each one's slot held when last followed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NodeOrder {
    /// The listed players, in the list's order.
    listed: Vec<usize>,
    /// Every player's slot when last followed, by player.
    was: Vec<Slot>,
}

impl NodeOrder {
    /// An order a saved state holds: `listed` (players) in the list's order, each one riding.
    pub fn saved(listed: &[usize], players: usize) -> NodeOrder {
        let mut was = vec![Slot::Away; players];
        for &p in listed {
            was[p] = Slot::Riding;
        }
        NodeOrder { listed: listed.to_vec(), was }
    }

    /// **The list after a tick**, from what each player's slot holds now (`now`, by player): players
    /// new to the order are built, in player order, at its end; then each player's change is filed in
    /// the order the riders are stepped, the last player first ([`crate::Sim::step`]).
    pub fn follow(&mut self, now: &[Slot]) {
        for (p, &s) in now.iter().enumerate().skip(self.was.len()) {
            if s != Slot::Away {
                self.listed.push(p);
            }
            self.was.push(s);
        }
        for (p, &s) in now.iter().enumerate().rev() {
            match (self.was[p], s) {
                (Slot::Down, Slot::Riding) => {
                    self.leave(p);
                    self.listed.push(p);
                }
                (Slot::Riding | Slot::Down, Slot::Away) => self.leave(p),
                (Slot::Away, Slot::Riding | Slot::Down) => self.listed.push(p),
                _ => {}
            }
            self.was[p] = s;
        }
    }

    /// `p` out of the list, the last one moved into its slot.
    fn leave(&mut self, p: usize) {
        if let Some(k) = self.listed.iter().position(|&q| q == p) {
            self.listed.swap_remove(k);
        }
    }

    /// The listed players in the list's order.
    pub fn listed(&self) -> &[usize] {
        &self.listed
    }

    /// Whether the order is one a fresh session would build from the riders as they are: the listed
    /// players in player order. Only another order goes on the wire and in the state's hash, so a
    /// state of one never put back keeps its bytes; [`NodeOrder::default`] stands for it, as the next
    /// [`NodeOrder::follow`] lists the riders in player order.
    pub fn plain(&self) -> bool {
        self.listed.windows(2).all(|w| w[0] < w[1])
    }

    /// The order as bytes: the listed players, then every player's slot (0 away, 1 riding, 2 down).
    pub fn bytes(&self) -> Vec<u8> {
        let mut out = vec![self.listed.len() as u8];
        out.extend(self.listed.iter().map(|&p| p as u8));
        out.push(self.was.len() as u8);
        out.extend(self.was.iter().map(|s| *s as u8));
        out
    }

    /// The order from [`NodeOrder::bytes`] at the start of `b`, and how many bytes it took.
    pub fn from_bytes(b: &[u8]) -> Result<(NodeOrder, usize), String> {
        let short = || "the riders' list order cut short".to_string();
        let n = *b.first().ok_or_else(short)? as usize;
        let listed: Vec<usize> = b.get(1..1 + n).ok_or_else(short)?.iter().map(|&p| p as usize).collect();
        let m = *b.get(1 + n).ok_or_else(short)? as usize;
        let was = b
            .get(2 + n..2 + n + m)
            .ok_or_else(short)?
            .iter()
            .map(|&s| match s {
                0 => Ok(Slot::Away),
                1 => Ok(Slot::Riding),
                2 => Ok(Slot::Down),
                _ => Err(format!("a rider's list slot {s}")),
            })
            .collect::<Result<Vec<Slot>, String>>()?;
        if listed.iter().any(|&p| p >= m) {
            return Err("a listed rider with no slot".to_string());
        }
        Ok((NodeOrder { listed, was }, 2 + n + m))
    }

    /// The order the `players` bikes are searched in: the listed ones in the list's order, then any
    /// other in player order (none of which is searched, [`crate::rider_contact::Seat`]).
    pub fn of(&self, players: usize) -> Vec<usize> {
        let mut order: Vec<usize> = self.listed.iter().copied().filter(|&p| p < players).collect();
        order.extend((0..players).filter(|p| !self.listed.contains(p)));
        order
    }
}

#[cfg(test)]
mod tests {
    use super::Slot::{Away, Down, Riding};
    use super::*;

    #[test]
    fn a_fresh_session_lists_its_players_in_player_order() {
        let mut o = NodeOrder::default();
        o.follow(&[Riding, Riding]);
        assert_eq!(o.listed(), [0, 1]);
        assert_eq!(o.of(2), [0, 1]);
    }

    #[test]
    fn a_wreck_keeps_the_slot_and_its_put_back_goes_last() {
        let mut o = NodeOrder::default();
        o.follow(&[Riding, Riding]);
        o.follow(&[Down, Riding]);
        assert_eq!(o.listed(), [0, 1], "the wreck bike stands in the bike's slot");
        o.follow(&[Riding, Riding]);
        assert_eq!(o.listed(), [1, 0]);
        // a put-back of a rider who is not down finds the bike listed
        o.follow(&[Riding, Riding]);
        assert_eq!(o.listed(), [1, 0]);
    }

    #[test]
    fn a_put_back_moves_the_last_rider_into_its_slot() {
        let mut o = NodeOrder::default();
        o.follow(&[Riding, Riding, Riding, Riding]);
        o.follow(&[Riding, Down, Riding, Riding]);
        o.follow(&[Riding, Riding, Riding, Riding]);
        assert_eq!(o.listed(), [0, 3, 2, 1], "swap-last, not moved to the end");
    }

    #[test]
    fn put_backs_in_one_tick_go_in_step_order() {
        let mut o = NodeOrder::default();
        o.follow(&[Riding, Riding, Riding]);
        o.follow(&[Down, Riding, Down]);
        o.follow(&[Riding, Riding, Riding]);
        // P3 is stepped first: [P1 P2 P3] → [P1 P2 P3]; then P1: [P3 P2 P1]
        assert_eq!(o.listed(), [2, 1, 0]);
    }

    #[test]
    fn a_rider_away_leaves_swap_last_and_comes_back_on_the_end() {
        let mut o = NodeOrder::saved(&[1, 0, 2], 3);
        o.follow(&[Riding, Away, Riding]);
        assert_eq!(o.listed(), [2, 0]);
        assert_eq!(o.of(3), [2, 0, 1]);
        o.follow(&[Riding, Riding, Riding]);
        assert_eq!(o.listed(), [2, 0, 1]);
    }

    #[test]
    fn an_order_round_trips_its_bytes_and_a_plain_one_rebuilds() {
        let mut o = NodeOrder::saved(&[1, 0], 2);
        o.follow(&[Down, Riding]);
        assert!(!o.plain());
        let b = o.bytes();
        assert_eq!(NodeOrder::from_bytes(&b), Ok((o.clone(), b.len())));
        let mut fresh = NodeOrder::default();
        assert!(fresh.plain());
        fresh.follow(&[Riding, Down]);
        assert_eq!(fresh.listed(), [0, 1]);
        assert!(fresh.plain());
    }
}

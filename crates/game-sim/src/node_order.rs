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
//! Not proved: a player who leaves the bike for another machine is taken out swap-last and put on the
//! end when back, as a put-back does, without the machine's own objects (which the node lists too)
//! in the order; and the wreck bike's object leaving the node before the put-back (an at-rest
//! disable) gives the same order only with two riders.

/// What stands in a player's slot.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Slot {
    /// In no slot: no bike in the riders' world (no collision files, or on another machine).
    #[default]
    Away,
    /// The bike's own object.
    Riding,
    /// The wreck bike's object, in the bike's slot, while the rider is down.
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
}

# F75a1: split screen's two planes flown together meet the shared parked cars

Next: none; the original has no capture of two planes and a parked car, so the match is to a lone plane's (F75a).

## What I did

- Started from the earlier attempt on wip/F75a1. It did not land: the merge's test run failed 3 tests in
  `game-sim --test ai`. With its game-sim changes on today's main that suite passes (86 of 86), so the
  failure was not from this work (it was a merge stacked on S511, which did not land as it was).
- game-sim (taken as they were; these files have not changed on main since):
  - `flight::frames_together` holds the parked cars in the planes' one world: one body per car among the
    wreck bikes' bodies, woken by any plane's rays (each met's `Met::hit` kept), each awake car searched
    once with every plane's hull, stepped after the planes and wreck bikes, its resolve meeting every
    plane's body; wreck bikes' resolves meet the cars' bodies too.
  - `car::InPlane` gets `search_among` / `preforce_among` / `force_among` / `post_among` (several planes);
    the one-plane calls go through them.
  - `wreck_plane::search_downed_parked_by`: every plane's met takes each car's hull and body; the downed
    wreck bikes search the cars' hulls in plane 0's met.
- Shell (`main/world_pass.rs`, which main.rs was split into since the first attempt): with more than one
  hulled plane flown, the cars are not framed alone at the pass's start; `fly_held` hands them to the first
  plane's met, steps them in the joint frame, writes them back and says which went to rest.
- Test `split_screens_planes_flown_together_wake_and_push_the_shared_truck` (split_contact_tests.rs):
  whichever seat flies at the disc's truck, it wakes on the same tick as with a lone plane, is pushed
  along, the plane stays behind it, both seats hold one truck, and it ends within 0.05 ft of a lone
  plane's truck.

## Not verified

- No capture of the original with two planes and a parked car exists, so the result is matched only to
  a lone plane's in this port (F75a), not to the original.
- Result: both seats' truck woken at tick 19, pushed 7.130253 ft, plane at z 19.950392: identical to a
  lone plane's. The new test was not run against the code before this change (the first attempt's note
  says both planes flew through the truck then); I did not rebuild main to see it fail.
- Downed wreck bikes meeting the cars under two planes is not covered by a test of its own (the test
  rides with wrecks off).

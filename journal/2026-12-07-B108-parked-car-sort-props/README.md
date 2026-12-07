# B108: a parked car's tire sort meets knockable props and wakes them

Fixed. A parked car's tire contact sort now meets free09's knockable props and wakes them, as the original's sort 0x00397120 does (R83). This covers a sleeping parked car and an awake one on the ground. A driven car's sort now wakes a prop it meets too.

Next: B109 (the shell's shared parked cars) and B110 (a parked car stepped inside a plane's world).

## What was done

- New in `crates/game-sim/src/car.rs`:
  - `Machine::sort_contacts_struck`: the sort, and which props its rays struck.
  - `Machine::sort_contacts_waking`: the sort among a prop set's props. Each struck prop is woken with `PropSet::struck`, in strike order.
  - `Machine::step_struck_sorting`: an awake parked car's step with the props in its tire sort. Each prop struck is woken after the step.
  - `Parked::preforce_asleep_among` and `Parked::frame_among`: the sleeping car's preforce with the props. `frame_among` also runs the awake car's step.
- Wired in:
  - The Sim's ground lane: `Sim::parked_cars_frame` in `lib.rs` passes its traffic props.
  - A driven car's world: `step_among`. Sleeping cars not stepped get the props. The driven car's own sort records struck props and wakes them after its step.
  - The lone plane's frame and two planes' frame in flight: `flight.rs`. Sleeping cars not stepped get the props.
- Test: `crates/game-sim/tests/parked_car_sort_props.rs`. Four tests on recording2's parked truck (0x00e1e210):
  - For each of free09's 52 sleeping props the original's sort meets: same tire, same contact point and normal, bit for bit. The prop wakes in both. The same tire also takes a contact among all the props.
  - The sleeping truck's preforce wakes a prop under it.
  - A driven truck (body far from the prop, matrix over it) wakes the prop through its sort alone.
  - A woken parked truck (body far from the prop, matrix over it): one `Parked::frame_among` wakes the prop.

## Reproduced

- Before: a test variant using main's code paths (`sort_contacts`, `Parked::preforce_asleep`, `step_props`), with main's src checked out. All 3 failed:
  - "0x11bcae0: the port's tire 1 takes no contact"
  - "the sleeping truck's preforce wakes its prop (0, 0)" failed
  - "the driven truck's sort wakes its prop (0, 0)" failed
- Before the fix, the awake test failed with the awake step given no props: "the awake truck's frame wakes its prop" failed. With the fix it passes.
- After: all 4 pass. "52 sleeping props met and woken as the original's."

## What failed on the way

- Ray straight down a prop's centre: 3 identity-oriented props gave the same point, but the normal's z sign flipped. The ray hit a symmetric prop's apex, where two facets tie. The test now stands the ray 0.13 ft in x and 0.07 ft in z off the centre.
- With every prop in the port's scene, prop 0x11f3110's tire point was 3 ft higher than the original's. Another prop stood above it on that ray, and the original's list held only the one prop.
  - The contact compare now hands the port's sort that one prop alone (`sort_contacts_struck`).
  - The wake check uses the whole set.

## Decisions

- The driven car's sort wakes its props after its step, not inside the preforce.
  - The step's struck props from its body search are already woken before the step.
  - Nothing between reads a woken prop's flag.
- Struck props are recorded once per step. A second wake changes nothing: the body is already enabled and its collection active.
- The sort calls `PropSet::struck` (body enabled, then collection activated). The riding bike's wheel probe wakes props the same way.
- A parked car stepped in a plane's world (`InPlane::listen`) is left for B110. Threading the prop set through the plane world's listeners is wider work.
- The shell's own framing of shared parked cars (`crates/openmx/src/main/world_pass.rs`) is left for B109.

## Spec review

- The review asked for the awake parked car (done here) and `InPlane::listen` (left to B110).
- It flagged waking after the step rather than at the hit. Kept: the car's substeps do not read a sort-struck prop, and its resolve pushes only props its body search struck.
- `lib.rs` is changed though it is not in the task's files. Needed: the Sim's parked-car lane is where the props reach the car.

## Not verified

- No whole game frame or PCSX2 run has a prop under a parked car. No state has one. The placement is poked, as in R83.
- The original's prop list held one prop at distance 0. The port measures each prop's distance fresh. A cull by distance was not compared.
- Only the monster truck was run. Buggy and baja were not.
- The wake inside a plane's world and in the shell was not run by a test. The `flight.rs` callers only pass the set through.
- Which original listener wakes the prop was not separated, as in R83.

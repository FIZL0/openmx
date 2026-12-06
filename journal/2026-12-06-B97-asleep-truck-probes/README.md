# B97: the sleeping truck still probes its ground

R53: P2's wreck bike and the parked truck parted from the original's by an ulp after tick 373, the
wreck bike's second touch on the truck. Found and fixed.

## Reproduced

New test `r53_the_second_touch_is_the_originals_to_the_bit` (crates/game-sim/tests/c16_fly.rs). It
checks the Sim's truck and wreck bike (place, velocity, quat, rates) against the original's node
update replay, bit for bit, after every tick from 348 to 373. On main's code it failed:

```
after tick 373: the truck's velocity [-0.17697169, -0.22965728, -0.0617024, 1.0] vs [-0.17696555, -0.22965728, -0.06170238, 1.0]
  left: [3191158801, 3194694471, 3179068328, 1065353216]
 right: [3191158389, 3194694471, 3179068323, 1065353216]
```

With the fix: c16_fly 23 passed, 0 failed, 8 ignored.

## How the first differing input was found

B81a's method: hooks on the original's functions, each running the function as a nested `ee.call`
and printing around it, against matching prints in the Sim. The hooks and prints are in
`probe.diff` here (removed from the code).

1. Tick 373, substep 1: the wreck bike's resolve (3 entries) and the truck's (1 mirror entry) had
   bit-equal inputs, and the truck's force and moment after its resolve matched.
2. Stage by stage through the truck's force pass (anti-slide, launch, engine, then each tire): the
   first tire step (front left) added a different force (x -423.47284 vs -423.49194).
3. That tire's inputs all matched but one: the normal as the car sees it (tire +0x130): Sim
   `[0.0068892273, 0.99991226, 0.01131234]`, original `[0.006887259, 0.9999123, 0.011312341]`.
4. A store log (`ee.log`) on the tick: only the probe loop writes +0x130 (pc 0x39b270), turning the
   probe normal (+0x1d0) by the body's quat. So the probe normal coming into 373 already differed.
5. A per-tick print of +0x1d0 against the Sim's `probe_normal`: equal to 362, and from 364 on the
   original holds `-0.007781777` where the Sim holds `-0.007783746`.
6. The store log on 363 and 365: the original runs the truck's tire probe (0x0039b090, both stores)
   on every tick it sleeps, though no tire step runs. The Sim ran no probe for a car asleep and not
   stepped. On 363, the tick the truck falls asleep, the probe from where its last step left it
   gives a new normal; later sleeping ticks give the same one again.

## Fix

- `Parked::preforce_asleep` (car.rs): the car's preforce (controls, cofg travel, contact sort, the
  four probes) for a car asleep in the plane's world.
- The plane lane in `Sim::step` (lib.rs) calls it for each parked car that is asleep and was not
  stepped this frame, after the plane's frame.

## What failed

- Turning +0x130 again from the final probe normal after the probe loop made the new test pass but
  broke `r48_the_plane_keeps_pushing_the_truck` (row 1570 body_vel). Dropped: the original turns it
  inside the loop, from the normal it asked from; the stale input was the probe normal itself.

## Not verified

- Only the plane lane gets the sleeping preforce. Whether the original also probes a sleeping car
  in the ground lane (`Sim::parked_cars_frame`) was not checked; no ground-lane capture was run
  against it.
- That the original runs the whole `car_preforce` (not just the probes) while asleep is inferred
  from its probe running; only the probe stores were logged.
- Side note, not this task: in R53 the plane's force is -1499.9999 in the Sim against -1500.0 in
  the original from substep 1 of 373; the plane is about 391 ft away and touches nothing here.

Next: check the ground lane for the same sleeping probe, on a capture where a parked car sleeps and
is woken again on the ground.

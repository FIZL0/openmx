# R83: a parked car's tire sort meets knockable props

Yes. In the original, a parked car's tire contact sort (0x00397120) meets knockable props. A sort hit wakes a sleeping prop. The port's parked sort never includes props.

Next: B108.

## What was asked

- Does the original's tire contact sort on a parked car meet knockable props?
- Port today: no. `Parked::preforce_asleep` uses `Machine::sort_contacts` with no knocks. The InPlane listen passes `knocks: &[]`.
- A driven car's sort does meet props (`Machine::sort_contacts_knocking`, S335).

## What was done

- Ran the original's code in the interpreter.
- State: `context/states/recording2.p2m2_SaveState.eeMemory.bin` (free09).
- Parked monster truck at 0x00e1e210, asleep (body word 0). Its nearby search is at car +0x16c.
- Probe: `research/r83/r83_probe.rs`. To run it, copy it to `crates/game-sim/tests/` and run `cargo test --release -p game-sim --test r83_probe -- --nocapture`.

## Results

- The image's own list for the parked truck has 23 entries. 10 of them are knockable props (mesh collidable category 0x18). So the game's gather puts props in a parked car's list.
- None of those 10 is naturally under a sort ray. The nearest is about 20 ft away.
- Contact: all 62 of free09's knockable props were tried, one at a time.
  - The truck was parked 30 ft aside with the game's own store, put-back and wake calls, which gather its list. It was then put to sleep, and the prop's listed distance set to 0.
  - Its machine matrix (car +0x5c0) was set level with the front right tire's sort ray over the prop.
  - All 62 were gathered into the list, and the tire took the contact every time, 62 of 62. Tire +0xb8 = 1, +0x1ac = the prop's collision object.
- Wake: 52 props were asleep in the image (collidable +0x116 bit 0x10 clear).
  - Each one went into the truck's own list (entry 0, distance 0), with no park calls.
  - The sort met all 52. All 52 woke (flag 0x10 set, for example 0x04 to 0x14).
- Why it wakes: the sort is the same code for parked and driven cars. `car_preforce` 0x00397500 runs asleep too (B97a).
  - After the search, 0x00397120 calls the struck object's listeners (hit +0x80, then +0x1f8, then the +0xf4 list, vtable +0xc).
  - Then 0x0039af90 gives the contact to the tire.
- The prop's collidable has no mover (+0x7c is 0), so the contact has no ground velocity.

## What failed on the way

- Moving the matrix alone, with the image's list, found nothing. The listed distances were stale.
- The gather 0x0015b210 does not follow a poked body position. So the truck was moved with the game's own park calls instead.
- In the 62-prop run the park calls had already set each prop's flag 0x10. So that run cannot show a wake. The 52-prop run does.

## Not verified

- No state or PCSX2 run has a prop naturally under a parked car. The placement was poked in the interpreter.
- Both runs set the prop's listed distance to 0 by hand. So "meets" holds for a prop the gather has measured as near. Any cull by that distance was not tested.
- A whole parked frame was not run. The probe calls 0x00397120 directly. That a parked car reaches it rests on B97a.
- Only the monster truck was run. Buggy and baja share `car_preforce`, but were not run.
- Which listener call wakes the prop was not separated. The search's own call (`collide_against_search` 0x0011a9d0) was not ruled out.
- The port's behaviour was read from the code, not run.

## Follow-up

- B108: port the parked sort's knockable props, and check the driven sort's wake. Test: `crates/game-sim/tests/parked_car_sort_props.rs`.
- Oracle notes: `research/oracle.txt`, the block after the S229a tire contact sort.

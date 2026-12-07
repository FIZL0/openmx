# B106: split-screen cars take their physics from the `_ss` model

Result: fixed. In split screen the shell now builds each car's physics from the split-screen model (`monstertruck_ss`, …). One player is unchanged. What is drawn is unchanged.

## The original's code, read first

- The machine factory (boot 0x0020eb10) takes the machine kind and a skin index 0–3. It picks the model name by skin: 0 the livery, 1 the alternate, 2 and 3 the same two `_ss`. It builds the whole machine, physics included, from that one model. Every kind goes through it, the planes too.
- Its caller, the machine placement (0x0020f6e0), picks the skin from the session event's byte +0x114:
  - byte == 1: slot 0 gets the event's pick (+0x124), slot 1 gets 1.
  - otherwise: slot 0 gets 2, slot 1 gets 3 (the `_ss` models).
- The byte is the player count: R53's boot image has 2, R48's has 1 (`event_byte.py` here reads it).
- So "two or more players load `_ss`" is now read off the code, not only the images.

## Done

- `vehicle.rs`: `Machine::physics_model(livery, players)` gives the model name. `CarRide::for_players`, `car_kit_for` and `InPlay::settled_for` take the player count. The old `CarRide::new`, `car_kit`, `InPlay::settled_from` stay as the one-player forms.
- `main/ride.rs`: the ride load reads the `_ss` car models when there are two or more players and passes the player count to the garage cars and to the in-play cars (free09's parked truck).
- `split_contact_r53_tests.rs`: a new test (`split_screen_monster_truck_is_built_off_monstertruck_ss`) checks the names, the built car, the garage kit and the in-play truck for 1, 2 and 3 players. The R53 split-screen ride now takes its truck model from the shell's split-screen pick. It still passes.

## Before and after

- Before (`before.txt`): a probe on main's code. The shell's truck had the plain model's bounds (centre y 6.3906, half y 6.3503), not `_ss`'s (6.4122, 6.3287). The test failed.
- After (`after.txt`): `cargo test -p openmx --bin openmx split_contact`: 24 passed, 0 failed, no skips.

## Driven cars and planes

- Driven cars: the garage's cars (car kit) are built with the player count, so a driven split-screen car uses `_ss` too.
- Planes: their physics reads one thing from the model, the spawn lift (bounds centre y). The `_ss` models of the biplane and the helicopter, both liveries, give the same lift as the plain ones. The new test checks it. So the planes need no change.

## Not verified

- The helicopter's wreck reads blade nodes from `kiowa.psg`. Whether `kiowa_ss`'s node places differ was not checked. R69 found car tire nodes differ only in the last bits, and the wreck is not split-screen-checked anywhere.
- A player who joins after the load keeps the cars built at load (the plain model if the ride started with one player). The original only picks at load, so this was left as is.
- The original gives the second machine slot skin 1 or 3 (the alternate livery). The shell's in-play cars always take livery 0. The monster truck's two `_ss` models have the same bounds centre, so it does not matter for the truck. Not changed: livery is outside this task.
- Online play builds its cars elsewhere (online.rs). The original has no online mode, so it was left on the plain model.

Next: none.

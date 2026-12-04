# T20 — the builder test skips without kit.toml

`the_builder_is_the_originals` (`crates/game-sim/tests/bindings.rs`) failed in B51b2's merge gate.
It passed when run alone. The cause was not load.

## Cause

- The merge gate runs in `/home/rycs/runs/openmx/merge2`. That checkout has no `kit.toml`.
- `states()` skipped every save state, as it should with no kit.
- The test then called `addr("binding_table_build").unwrap()` anyway. The address lookup also needs
  `kit.toml`, so it panicked instead of skipping.
- The gate log shows it in `.runner/merge-gate.log`:
  `called Result::unwrap() on an Err value: no kit.toml in /home/rycs/runs/openmx/merge2 yet`
- Slots have `kit.toml`, so the test passes there.

## Fix

- The test returns early when no state loaded, before the address lookup.
- The sibling test `the_shipped_table_is_the_save_states` already looked up addresses only per loaded
  state, so it needed no change.

## How it was checked

- `KIT_ROOT=<empty folder> cargo test -p game-sim --test bindings` gives 5 passed. The test skips.
- With the real kit, `--nocapture` prints "P73: the original's builder matched 24 times".

## Not verified

- None.

## Next

- None.

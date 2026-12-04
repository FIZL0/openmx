# B61 — the mod store's jobs share one runtime

On the iPhone (0.21.0 build 6016, seen 12-04 during B51b1), opening the mod store logged
`mod store: no runtime for a job: Too many open files (os error 24)` about 24 times. Those cards'
preview pictures never came.

## Cause

Every store job in `crates/openmx/src/modstore.rs` (`spawn`) started its own thread and its own tokio
runtime. Forty card previews at once meant forty runtimes, each with its sockets. That went past iOS's
open-file limit.

## Fix

- One shared current-thread tokio runtime, on its own thread named "mod store". It is built on first
  use, and built again only if building failed. It runs the listing, the previews and the upload
  side's jobs.
- Previews queue and run at most `PREVIEWS_AT_ONCE = 6` at a time. That also bounds the sockets. The
  rest run in the order they were asked for.
- If no runtime can be had, a preview comes back empty. The queue does not stall.
- A preview's turn is given back when its job ends, even by a panic (found in the spec review), so
  a crashing decode can't use up the six turns for good.
- The test checks at most 6 at once, not exactly 6, so a loaded machine can't make it flaky.
- Installs keep a thread and a runtime each (`spawn_own`). Their unpack does blocking file writes, which
  would stall every other job on the one shared thread. They were already capped at `PARALLEL = 3`, so
  at most 1 + 3 runtimes are alive.
- Tokio's multi-thread feature is not enabled. Cargo.toml is not in this task's files, and only the
  dev-dependencies have it.
- On wasm, `spawn` returns true, and `spawn_own` is `spawn_local`.

## How it was proved

- New test `forty_previews_share_one_runtime_and_all_come_back`
  (`crates/openmx/src/modstore_tests.rs`). It queues 40 previews at a fake store that holds its answers.
- On main's code, with only a temporary counter added, the test failed. It showed 40 previews asked for
  at once, not 6.
- On main's code under `prlimit --nofile=64`, the iPhone's exact error printed 27 times. Only 13 of 40
  previews came back. See `before-nofile64.txt`.
- With the fix, the same run under the 64 limit passes. All 40 previews come back. See
  `after-nofile64.txt`.

## Tried and failed

- `cargo check --target wasm32-unknown-unknown` could not run. The wasm32 standard library is not
  installed on this machine (`can't find crate for core`).

## Not verified

- On the iPhone itself. There was no device run here. The Linux run under a 64 open-file limit stands in
  for it.
- That the browser (wasm) build compiles. There is no wasm32 std here. The wasm change is only that
  `spawn` returns true, and `spawn_own` is `spawn_local`.
- An upload's blocking work (packing the zip, in `modstore_up.rs`) now runs on the shared thread. So
  previews may wait while an upload packs. This was not measured.

## Next

- If an upload is seen to stall the store's previews, move uploads to `spawn_own` too
  (`modstore_up.rs`).

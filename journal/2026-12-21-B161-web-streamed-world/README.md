# B161: the web build rides a streamed world (world_mxu_free)

## Before: the bug on main

- Main at cd938c156. Built with `tools/web.sh --check`.
- Ran T73's check (`journal/2026-12-22-T73-webgl2-free09-near-detail/shot.mjs`, command in its README) on webgl2 with
  `--ride --mods mods --track world_mxu_free` and the free09 pose.
- It failed the way T73 saw it (`before.log`):
  - `panicked at .../std/src/sys/process/unsupported.rs:335:5: no pids on this platform`
  - The page fell back to software and panicked the same way again.
  - The script ended with `the page draws on software, not webgl2: the shot is not the check's` (exit 1).

## Why P121's check missed it

- P121 is the ride HUD redo. Its checks are HUD tests (`tests/overlay.rs`) and desktop `--shot`s.
- None of them opens the web page, and none rides a world mod. So nothing it checked could see this.
- The brief names P121 by mistake, it seems: no earlier task fixed web world rides. T73 found the bug.

## What was done

- `worlds.rs`: world mods are read through `crate::files` (`is_world`, `listed`, `find`, `find_watched`, the tiles'
  and joins' folders and files, a terrain's head). In the browser that is the page's OPFS `mods/`.
- `disc_worlds.rs`: the browser does not build a disc world's joins. It stops with a plain error
  ("install it from the mod store") before the build, so no process id is asked for. Joins already in the
  mods folder are read through `crate::files`.
  - Why not build them in the page: the build (`stitch`) runs on threads, reads the clock and writes with
    `std::fs`, and takes minutes. So the "cache writes through crate::files" part of the brief has nothing to do.
- With the world found, the next panic was `failed to spawn thread` (`files-only.log`). The world's background
  workers now run on the page's one thread, a bit each frame (desktop unchanged):
  - ground pieces (`GroundStream`): the pieces a rider is on, and one more, per frame;
  - the simulation's read-ahead (`Ahead`): not used; a piece is read when asked;
  - skies (`SkyStream`), paint pages (`paint_stream.rs`), dressing (`world_dress.rs`): one a frame.
- `machine_loading.rs` needed no change.
- New gate test `tests/web_world.rs` with `tests/web/world.mjs` (T73's shot plus a lit-pixel count).

## After

- Same T73 command on the fixed build: exit 0, `"gpu":"webgl2"`, no panic (`after.log`).
- `after-webgl2.jpg` matches T73's desktop `gl.jpg` at the same pose.

## Not verified

- Frame rate of a world ride in the browser: not measured. Building a ground piece on the page's thread can make
  a frame slow when a new piece comes in reach.
- A disc world with no installed mod in the browser: now an error message, not checked in a page.
- Desktop rides: code paths unchanged (all changes are behind `wasm32`, or `std::fs` → `crate::files`, which is
  `std::fs` on desktop); the gate runs the world tests.

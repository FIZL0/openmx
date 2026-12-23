# B168: the home folder no longer shows in openmx-log.txt

Done: every line the shell prints now writes the home folder as `~`. On Windows the data folder is written as `%APPDATA%`. So a sent log no longer shows the user name through it.

## Goal

- `openmx-log.txt` showed the home folder, so the user name, in the paths it printed.
- Players send us this log, so the user name should not reach us.

## What changed

- New file `crates/openmx/src/home_path.rs`: the shell's own `println!` and `eprintln!`. They replace std's.
- `crates/openmx/src/main.rs` mounts it ahead of all other modules.
- The 14 files the task named needed no edit.
- Errors that name a path are covered too, and so are lines added later.
- The task was not split into parts. The plan text says so.

## Matching

- Only whole folders match.
  - `/home/pat` is not shortened in `/home/patricia`.
  - `/home/pat` is not shortened in `/mnt/home/pat`.
- `/home/pat.old` becomes `~.old`, on purpose: it shows the name too.
- The home folder is matched with its links resolved too.
- Windows:
  - either letter case;
  - either slash;
  - doubled backslashes.

## Kept on purpose

- `--where` still prints whole paths. It is a report asked for in a terminal, and existing tests read it.

## Tests

- `crates/openmx/tests/home_path.rs` starts the real shell as a player:
  - no `kit.toml`;
  - everything under a home folder named `pat-doe`;
  - broken mod packs.
- Two headless rides: a menu photo ride and a track ride.
- One failed start.
- Unit tests sit in `home_path.rs`.
- `crates/openmx/tests/disc_browser.rs` and `crates/openmx/tests/photo_mode.rs` now expect `~`.

## Before the fix

- Before the fix, on main's code: the new test failed. Six lines showed the home folder.
- The output is saved in `journal/2026-12-22-B168-home-in-the-log/before.txt`.
- After the fix the same test passes.
- The first try of the test failed for its own reason: `--mods` needs a folder argument.
- A headless ride in the dev checkout showed no home folder even before the fix. Its paths are relative. So the test uses a player's start.

## Not verified

- A real Windows PC or Mac run. None is here. Windows path rules are unit-tested on Linux.
- The Mac build was not type-checked: a dependency's C code (blake3) did not build for it here. The Mac takes the same code as Linux.

## Checked besides the tests

- The Windows target passes `cargo check`; the browser build passes `tools/web.sh --check`.
- `disc_browser.rs`, `auto_photos.rs`, `photo_mode.rs` and `player_start.rs` pass, the first two on `./kit display`.

## Known

- Only the home folder is shortened. A disc on a drive mounted under the user's name (`/run/media/pat/...`) still shows it.
- Lines the smaller crates print themselves (`openmx-net`, `openmx-sdl`) still use std's. None found prints a path.
- A panic's own message is printed by std. It is not shortened.
- A Windows short name such as `PATRIC~1` in a path is not recognised.

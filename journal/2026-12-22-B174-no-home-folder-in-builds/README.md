# B174: the builds leave the build machine's home folder out

Done: the player builds now store `~` and `openmx` for the home folder and the checkout, not the builder's folder. Six builds were rebuilt and searched: none has the builder's user name left in it. Builds already released still carry it; the next release is the first clean one.

## Found

- The released v0.33.0 Windows exe had the builder's home folder about 3,200 times, mostly as `~/.cargo/registry/...` source paths of dependencies.
- A crash prints those paths into `openmx-log.txt`, so players saw the builder's user name.
- Found in T96. Filed as B174.

## Before the fix

- Check on `main`, reproduced: the home folder in the binaries built from `main`:
  - `openmx.exe`: 3,216 lines (3,215 under `~/.cargo/registry`, 1 in the checkout's `target` folder, from a file made by glutin_wgl_sys).
  - Older builds on this machine from November, stripped: Android 1,967, iPhone 1,800, Mac 1,847, web page 895.
  - Linux: 0. It builds in a container whose paths are `/cache/cargo` and `/src`.
- The new test `the_player_builds_leave_out_the_builders_home_folder` in `crates/openmx/tests/player_build.rs` failed too: `tools/remap-paths.sh` was missing.

## Fix

- New `tools/remap-paths.sh` prints the rustc flags `--remap-path-prefix`.
  - The home folder becomes `~`.
  - The checkout becomes `openmx`. It comes last, because rustc uses the last prefix that fits.
  - A home of `/` or an empty one is skipped.
  - When home is a link, the real folder is added too.
  - A folder with a space stops the script with an error, since RUSTFLAGS cannot carry one.
- These scripts pass the flags:
  - `tools/build.sh`: Linux inside the container, and Windows beside its `crt-static`.
  - `apk.sh`, `macos-build.sh`, `ios-build.sh` and `web.sh`.
- `ios-build.sh` was not on the task's list, but the iPhone flags are set there.
- `macos-app.sh` and `ios-ipa.sh` did not change. They build through `macos-build.sh` and `ios-build.sh`.
- `web.sh --check`, the tests' page, is unchanged, so its cache stays.

## After

- Built on this machine with the scripts: `tools/build.sh all`, `ios-ipa.sh`, `build.sh android`, `build.sh macos` and `web.sh`. About 12 minutes together.
- Searched for the builder's home folder and user name (any letter case): 0 in each of `openmx.exe`, the Linux `openmx`, the iPhone app, the Android library, the Mac app and the web module.
- Paths now read `~/.cargo/registry/src/.../lib.rs`.
- Linux still has three `/cache/` paths, from SDL's C code, which the rustc flag does not reach. That is the container's folder, nobody's name.
- 4 tests of `player_build` pass.
- Spec review: nothing missing. It led to two small fixes: the comment in `build.sh` about those C paths, and the test now covers the iPhone build on a Mac too.

## Side effect

- The first player build after this change recompiles everything once, because the flags changed.

## Not verified

- The `ios-build.sh` branch that runs on a Mac itself (uname Darwin): not run, no Mac here.
- The already published releases still have the name. They were not replaced.
- No crash was provoked in the new builds to see the log line. Only the strings in the files were searched.
- The Android, iPhone and Mac apps were not started on a device.

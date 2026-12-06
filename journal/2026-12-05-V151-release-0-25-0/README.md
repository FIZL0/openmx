# V151 — release 0.25.0

Released openMX 0.25.0 with `tools/release.sh`, the same way B75 released 0.24.0.

## What I found

- This repo has no CHANGELOG.md and no release workflow. Player notes live in RELEASE_NOTES.md. `tools/release.sh` bumps Cargo.toml, builds every platform here, signs, and uploads to GitHub.
- Since v0.24.0, game changes landed: B71, B72, B74, B76, B78, B79, B84, B85, B86, B87, B87a, B88, B89, B92, F101, F102, MD262, P402, S517.
- RELEASE_NOTES.md had only 4 bullets (the car-driver changes). The rest had no line.

## What I did

- Added 11 player lines to RELEASE_NOTES.md for the missing changes. The docs agent drafted them. I fixed the trick line to name the "MX vs. ATV" trick setting.
- Made it a minor bump (0.25.0), as for 0.22.0–0.24.0.
- Ran `OPENMX_RELEASE_BRANCH=task/V151 tools/release.sh 0.25.0 publish`, with `~/.cargo/bin` first on PATH and mise's shims on it, for gh.

## What failed

- First run: the Mac build broke. This was the first release since B85 put SDL3 in the game, and SDL3 is built with CMake, which `tools/macos-build.sh` never had to cross-build before. Four problems came up, one after another:
  1. CMake's compiler check linked with the system's Linux `ld` ("unrecognised emulation mode: llvm"). Fixed with `LDFLAGS` pointing CMake at rustup's ld64.lld.
  2. The Objective-C check had no Mac target flags (`-arch` refused for x86_64 Linux). Fixed with `OBJCFLAGS`.
  3. SDL found this machine's Linux libusb ("is not a .dylib shared library"), through pkg-config and through CMake's own search. Fixed by hiding pkg-config from the Mac target and adding `tools/macos-toolchain.cmake`. That file keeps CMake's library search inside MacOSX.sdk.
  4. SDL's unused `libSDL3.dylib` could not link: `__isPlatformVersionAtLeast` lives in compiler-rt, and this machine has no Mac copy of it. Rust's std provides it to the game's own link, so the toolchain file turns `SDL_SHARED` off.
- After each change I deleted SDL's CMake build folder (in target/macos), because CMake keeps the old settings in its cache.
- `tools/build.sh macos` then built `openmx-macos-arm64.dmg`, with SDL3 inside the binary.

## Result

- The second run published v0.25.0. `gh release view v0.25.0`: not a draft, 11 assets. It started FIZL0/apps' source rebuild and emptied RELEASE_NOTES.md.
- The tag v0.25.0 points at 3541e1cae, the commit with the Mac build fix. The second run found the version already at 0.25.0, so it made no new commit.
- There is no release workflow here. `gh run list` shows pages.yml's `release` run for v0.25.0: completed, success.
- Version rule: openMX bumps the minor version for each release with player-facing changes (0.22.0, 0.23.0, 0.24.0 did too).

## Not verified

- The Mac app was not run on a Mac (there is none here). It only links and packs.
- The review noted that `LDFLAGS` and `OBJCFLAGS` in `tools/macos-build.sh` would also reach a CMake build for this Linux machine in the same cargo run. No such build is in openmx today (only sdl3-sys uses CMake, and only for the target), so I left them as they are.

Next: none.

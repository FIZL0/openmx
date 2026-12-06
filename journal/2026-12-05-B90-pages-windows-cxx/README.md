# B90: pages.yml windows job red on main

The windows job in `pages.yml` failed on main after B85. The fix is to install the C++ cross compiler too.

## Cause

- B85 added `sdl3-sys`. It builds SDL 3.4.22 from source with cmake.
- SDL's `CMakeLists.txt` enables C++ (line 2175).
- The cmake crate passes `CMAKE_CXX_COMPILER=x86_64-w64-mingw32-g++`.
- The windows job installed only `gcc-mingw-w64-x86-64` and `binutils-mingw-w64-x86-64`. No C++ compiler.
- Configure failed: "x86_64-w64-mingw32-g++ is not a full path and was not found in the PATH".
- Local builds never hit this. Arch's `mingw-w64-gcc` includes g++.
- Failing run: 47574342427, commit b758f2f8.

## Fix

- `.github/workflows/pages.yml`, windows job: also install `g++-mingw-w64-x86-64`.

## Checks

- `repro.sh` runs SDL's exact cmake configure in a `ubuntu:24.04` container, like `ubuntu-latest`.
  - Old packages: same CMake error, exit 1.
  - With `g++-mingw-w64-x86-64`: configure exit 0. `cmake --build` builds SDL3-static and SDL3.dll, exit 0.
- `tools/build.sh windows` on Arch built and linked `dist/windows/openmx.exe` (50 MB), exit 0.
  - First try stopped with "windows build needs (once) ...". The system rustc came first on PATH.
  - Fixed by putting `~/.cargo/bin` first on PATH.
- `build-ubuntu.sh` runs the whole pages.yml windows job in a `ubuntu:24.04` container on a copy of the repo.
  - Installs rustup stable and `x86_64-pc-windows-gnu`, then the job's three apt packages (gcc, g++, binutils for mingw-w64-x86-64), with Ubuntu's default win32 thread model.
  - Runs `tools/build.sh windows`.
  - Result: Finished release, `dist/windows/openmx.exe` 49.9 MB, exit 0.

## Not verified

- The run on GitHub's own ubuntu-latest runner itself. There is no way to trigger it from a branch here. The next pages.yml run on main shows it.

Next: none.

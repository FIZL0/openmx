#!/usr/bin/env bash
# B90 repro: the pages.yml windows job's SDL cmake configure (the command from run 47574342427's log) on
# ubuntu 24.04, with the apt packages given as arguments. Run in a container:
#   docker run --rm -v ~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/sdl3-src-3.4.22:/sdl:ro \
#     -v "$PWD/journal/2026-12-05-B90-pages-windows-cxx:/s:ro" ubuntu:24.04 bash /s/repro.sh <packages>
set -u
apt-get update -q >/dev/null
apt-get install -yq --no-install-recommends cmake make "$@" >/dev/null 2>&1 || { echo "apt failed"; exit 2; }
rm -rf /tmp/b
cmake /sdl/SDL -B /tmp/b -DCMAKE_RC_COMPILER=/usr/bin/x86_64-w64-mingw32-windres -DCMAKE_POLICY_DEFAULT_CMP0091=NEW \
  -DSDL_EXAMPLES=OFF -DSDL_TESTS=OFF -DSDL_STATIC=ON -DSDL_UNIX_CONSOLE_BUILD=ON -DSDL_AUDIO=OFF -DSDL_VIDEO=OFF \
  -DSDL_GPU=OFF -DSDL_RENDER=OFF -DSDL_CAMERA=OFF -DSDL_DIALOG=OFF -DSDL_TRAY=OFF -DCMAKE_SYSTEM_NAME=Windows \
  -DCMAKE_SYSTEM_PROCESSOR=AMD64 -DCMAKE_C_COMPILER=/usr/bin/x86_64-w64-mingw32-gcc \
  -DCMAKE_CXX_COMPILER=x86_64-w64-mingw32-g++ -DCMAKE_ASM_COMPILER=/usr/bin/x86_64-w64-mingw32-gcc \
  -DCMAKE_BUILD_TYPE=Release > /tmp/cmake.log 2>&1
code=$?
tail -n 12 /tmp/cmake.log
echo "cmake exit: $code"
[ "$code" = 0 ] || exit "$code"
cmake --build /tmp/b -j8 > /tmp/build.log 2>&1
code=$?
tail -n 3 /tmp/build.log
echo "build exit: $code"

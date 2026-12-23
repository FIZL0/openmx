#!/bin/bash
# tools/build.sh [linux|windows|android|macos|all|features] [--exact-sim] — the optimised builds players download, into dist/ (as opentennis's tools/build.sh):
#   dist/linux/         openmx, openmx.png (the icon, for a launcher or Steam shortcut), README.txt: unpack,
#                       ./openmx "your disc.iso" (or drop the .iso on it) the first time, ./openmx after that;
#                       settings, controls and mods/ in ~/.local/share/openmx (P190)
#   dist/windows/       openmx.exe (P192), its icon built in: drop the .iso on it the first time; settings, controls
#                       and mods\ in %APPDATA%\openmx. Cross-compiled with MinGW, once (Arch):
#                         sudo pacman -S mingw-w64-gcc && rustup target add x86_64-pc-windows-gnu
#   dist/openmx.apk     P308: the Android app (tools/apk.sh, its SDK/NDK setup there; arm64 phones, OPENMX_ABIS adds
#                       the emulator's x86_64): the player picks the ISO on first start. Not in `all`, as the iPhone
#                       app is not: tools/release.sh builds it beside.
#   dist/macos/openmx-macos-arm64.dmg  P351 (opentennis's M162): openMX.app for Apple Silicon (tools/macos-app.sh),
#                       ad-hoc signed, not notarized (open it once with right-click → Open); the first start asks for
#                       the ISO, like Linux. Needs MacOSX.sdk in ~/.local/share/hst-ios and rcodesign (see
#                       tools/macos-build.sh, tools/macos-app.sh). Not in `all` either: tools/release.sh builds it beside.
# The sim (P262): player builds run the native sim, the simulation on the host's plain f32 rather than the PS2's
# arithmetic (openmx's `native-sim` feature, F15) — about twice as fast on a Steam Deck, not bit-exact, online only
# with other native builds (its online build id ends ", native sim"; the corner and --version do not say, P267),
# and its tapes say `sim native`. --exact-sim (after the target) builds the PS2-arithmetic reference instead, the sim
# plain `cargo run -p openmx` and the ./kit check gate run (native-sim is not a default feature, and must not be).
# Every player build takes openmx's `ship` too (P312, opentennis's B492): the developers' OPENMX_* variables are
# dropped as it starts (main.rs's dev_env), --exact-sim's as well, and tools/release.sh refuses a script without it.
# `tools/build.sh features [--exact-sim]` prints the cargo arguments that choice makes, for the Actions jobs and
# crates/openmx/tests/player_build.rs. (--native-sim, F15's flag, is still taken: it is the default now.)
# No game data goes into dist/. OPENMX_COMMIT / OPENMX_VERSION in the environment are passed into the build
# (tools/release.sh and the Actions jobs set them).
#
# Linux is built inside Valve's Steam Runtime "sniper" SDK container (glibc 2.31, Debian 11), so it runs on every
# SteamOS 3.x / Steam Deck and any desktop distribution of the last five years. One-time setup:
#   sudo pacman -S docker && sudo systemctl enable --now docker && sudo usermod -aG docker $USER   # then log in again
# The container's Rust toolchain and cargo cache live in ~/.cache/openmx-steamrt; its build in target/steamrt.
set -e
cd "$(dirname "$0")/.."
what=${1:-linux}
features="--features ship,native-sim" exact=
case $2 in
    --exact-sim) features="--features ship" exact=1 ;;
    --native-sim|"") ;;
    *) echo "usage: tools/build.sh [linux|windows|android|macos|all|features] [--exact-sim]" >&2; exit 2 ;;
esac
[ "$what" != features ] || { echo "$features"; exit 0; }

sdk=${SNIPER_IMAGE:-registry.gitlab.steamos.cloud/steamrt/sniper/sdk:latest}

if [ -z "$OPENMX_COMMIT" ]; then
    OPENMX_COMMIT=$(git rev-parse HEAD | cut -c1-7)
    [ -z "$(git status --porcelain --untracked-files=no)" ] || OPENMX_COMMIT=$OPENMX_COMMIT+
fi
export OPENMX_COMMIT

# what goes beside the binary: how to start it. With no kit.toml the shell takes its disc from its first argument
# and remembers it, its settings in the per-user data folder (P190). $1 is the folder.
extras() {
    cp web/icon-512.png "$1/openmx.png"
    # add-to-steam.sh: a Steam shortcut with its artwork (Steam takes art for non-Steam games only from its own grid folder)
    cp tools/steam/add-to-steam.sh "$1/" && mkdir -p "$1/steam" && cp tools/steam/*.png "$1/steam/"
    cat >"$1/README.txt" <<'EOF'
openMX — MX Unleashed (PS2) rewritten. https://openmx.dev/

No game data is included. You need your own disc image of MX Unleashed (USA, SLUS-20767).

1. The first time, start it with your disc: ./openmx "/path/to/MX Unleashed (USA).iso",
   or drop the .iso on openmx in your file manager. Started with nothing, it asks for the disc
   (a file picker when zenity or kdialog is installed, else in the terminal).
2. After that, ./openmx: it remembers the disc. Start it with another .iso to change it.

Settings, controls and the mods/ folder live in ~/.local/share/openmx ($XDG_DATA_HOME/openmx),
beside disc.txt, the disc it remembers. ./openmx --where says which disc and which folder;
./openmx --help lists the options.

Steam / Steam Deck: run ./add-to-steam.sh (Deck: in Desktop Mode, double-click it) to add openMX
to Steam with its artwork. It closes Steam while it writes and starts it again.
EOF
}

linux() {
    if ! docker info >/dev/null 2>&1; then
        echo "linux build needs docker (once): sudo pacman -S docker; sudo systemctl enable --now docker; sudo usermod -aG docker \$USER; log in again" >&2
        exit 1
    fi
    # B115: pulls it, or builds it from repo.steampowered.com when Valve's registry is down
    tools/sniper-image.sh
    mkdir -p ~/.cache/openmx-steamrt
    docker run --rm -u "$(id -u):$(id -g)" -v "$PWD:/src" -v ~/.cache/openmx-steamrt:/cache -w /src \
        -e OPENMX_VERSION -e OPENMX_COMMIT -e FEATURES="$features" -e HOME=/cache -e CARGO_HOME=/cache/cargo -e RUSTUP_HOME=/cache/rustup -e CARGO_TARGET_DIR=/src/target/steamrt \
        $sdk sh -ec '
            [ -x /cache/cargo/bin/cargo ] || curl -sSf https://sh.rustup.rs | sh -s -- -y -q --profile minimal --no-modify-path
            /cache/cargo/bin/rustup update stable >/dev/null 2>&1
            remap=$(tools/remap-paths.sh)  # B174: as the other builds (C files keep /cache, the containers home)
            RUSTFLAGS="$RUSTFLAGS $remap" /cache/cargo/bin/cargo build --locked --release -p openmx --bin openmx $FEATURES'
    rm -rf dist/linux && mkdir -p dist/linux  # the tarball is the whole folder: nothing stale in it
    strip -o dist/linux/openmx target/steamrt/release/openmx
    extras dist/linux
    local need glibc=2.31
    need=$(objdump -T dist/linux/openmx | grep -o 'GLIBC_[0-9.]*' | sort -uV | tail -1)
    echo "dist/linux/openmx needs $need (sniper has GLIBC_$glibc)"
    if [ "$(printf '%s\n' "${need#GLIBC_}" $glibc | sort -V | tail -1)" != $glibc ]; then
        echo "dist/linux/openmx needs $need, newer than GLIBC_$glibc: won't start on SteamOS" >&2
        exit 1
    fi
}

windows() {
    local t=x86_64-pc-windows-gnu
    if ! command -v x86_64-w64-mingw32-gcc >/dev/null || ! rustc --print target-libdir --target $t 2>/dev/null | xargs test -d; then
        echo "windows build needs (once): sudo pacman -S mingw-w64-gcc; rustup target add $t" >&2
        exit 1
    fi
    local remap
    remap=$(tools/remap-paths.sh)  # B174: the builder's home folder stays out of the .exe
    # crt-static: no MinGW runtime DLLs to ship beside the .exe
    CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=x86_64-w64-mingw32-gcc RUSTFLAGS="-C target-feature=+crt-static $remap" \
        cargo build --locked --release -p openmx --bin openmx --target $t $features
    rm -rf dist/windows && mkdir -p dist/windows
    x86_64-w64-mingw32-strip -o dist/windows/openmx.exe target/$t/release/openmx.exe
    echo "dist/windows/openmx.exe"
}

case $what in
    linux) linux ;;
    windows) windows ;;
    android) tools/apk.sh ${exact:+--exact-sim} ;;  # apk.sh builds native and ship unless told --exact-sim
    macos) mkdir -p dist/macos && tools/macos-app.sh dist/macos/openmx-macos-arm64.dmg ${exact:+--exact-sim} ;;
    all) linux; windows ;;
    *) echo "usage: tools/build.sh [linux|windows|android|macos|all|features] [--exact-sim]" >&2; exit 2 ;;
esac

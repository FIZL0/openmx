#!/bin/sh
# tools/remap-paths.sh — prints the rustc flags that keep the builder's folders out of a player build (B174), for
# RUSTFLAGS: the home folder is written ~, this checkout openmx. A build names its source files (a panic prints them,
# into openmx-log.txt too), and the dependencies' are in ~/.cargo: without this the builder's user name ships.
# Every player build passes them (crates/openmx/tests/player_build.rs). In the Linux build's container it runs inside,
# where the two are /cache and /src.
set -eu
checkout=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd -P)
flags=
add() { # <folder> <what it is written as>
    case $1 in
        ""|/) return 0 ;;  # a container's HOME may be /, which every path starts with
        *[[:space:]]*) echo "remap-paths.sh: '$1' has a space, which RUSTFLAGS cannot carry: build from a folder without one" >&2; exit 1 ;;
    esac
    flags="$flags${flags:+ }--remap-path-prefix=$1=$2"
}
HOME=${HOME:-/}
add "${HOME%/}" "~"
# a home folder that is a link (/home → /var/home): cargo may name either
real=$(CDPATH= cd -- "$HOME" 2>/dev/null && pwd -P || true)
[ "$real" = "${HOME%/}" ] || add "$real" "~"
# last: rustc takes the last that fits, and the checkout is mostly inside the home folder
add "$checkout" openmx
echo "$flags"

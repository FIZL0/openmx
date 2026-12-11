#!/usr/bin/env bash
# T55: time the test binaries that open windows, plain vs. through ./kit display, alternating
# the order each round so a load swing hits both sides alike. Build first: cargo test --no-run.
#
#   journal/2026-12-10-T55-gate-display-quiet-time/ab_window_tests.sh ROUNDS > ab.csv
#
# Prints CSV: round,binary,mode,seconds,load_before,load_after,exit
set -u
rounds=${1:-3}
bins="openmx:original_mode openmx:disc_browser openmx:menu openmx:player_start openmx:web openmx:netplay_browser game-render:ground_tree game-render:ground_mesh_band"
unset DISPLAY WAYLAND_DISPLAY
echo "round,binary,mode,seconds,load_before,load_after,exit"
run() {  # mode pkg test
    local l0 l1 t0 t1 rc
    l0=$(cut -d' ' -f1 /proc/loadavg)
    t0=$(date +%s.%N)
    if [ "$1" = display ]; then
        ./kit display cargo test -q -p "$2" --test "$3" > /dev/null 2>&1
    else
        cargo test -q -p "$2" --test "$3" > /dev/null 2>&1
    fi
    rc=$?
    t1=$(date +%s.%N)
    l1=$(cut -d' ' -f1 /proc/loadavg)
    echo "$r,$3,$1,$(python3 -c "print(round($t1 - $t0, 2))"),$l0,$l1,$rc"
}
for r in $(seq 1 "$rounds"); do
    for b in $bins; do
        pkg=${b%%:*}; t=${b#*:}
        if [ $((r % 2)) = 1 ]; then run plain "$pkg" "$t"; run display "$pkg" "$t"
        else run display "$pkg" "$t"; run plain "$pkg" "$t"; fi
    done
done

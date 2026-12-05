#!/bin/bash
# B88: the port's shots, run from the worktree after `cargo build --release -p openmx`.
# main's binary was built from `git archive main crates third_party Cargo.toml Cargo.lock` into
# target/b88/main-src, with --target-dir target/b88/main-target.
# Shots go to target/b88/shots (game data, not in the repo).
set -e
cd "$(git rev-parse --show-toplevel)"
out=target/b88/shots
mkdir -p "$out"
main=target/b88/main-target/release/openmx
this=target/release/openmx
race=(--track nat11 --race --racers 8 --laps 5 --headless --frames 200 --shot-frame 180 --size 640x448)
free=(--track free06 --headless --frames 90 --shot-frame 80 --size 640x448)
# Before: main's race on Hillsboro (nat11) draws free ride's radar.
DISPLAY=:0 "$main" "${race[@]}" --shot "$out/port-before.png"
# After: the race map.
DISPLAY=:0 "$this" "${race[@]}" --shot "$out/port-after.png"
# Two players: a map in each view.
DISPLAY=:0 "$this" --track sx01 --race --racers 4 --laps 1 --players 2 --headless --frames 200 --shot-frame 190 --size 640x448 --shot "$out/port-2p.png"
# Free ride, main and this branch, and main twice for the run-to-run noise.
DISPLAY=:0 "$main" "${free[@]}" --shot "$out/free-main.png"
DISPLAY=:0 "$main" "${free[@]}" --shot "$out/free-main2.png"
DISPLAY=:0 "$this" "${free[@]}" --shot "$out/free-b88.png"
magick compare -metric AE "$out/free-main.png" "$out/free-b88.png" null: || true; echo
magick compare -metric AE "$out/free-main.png" "$out/free-main2.png" null: || true; echo
# The original's shot (raw-o7.png, from PCSX2 copy 3) beside the port's, corners at 2x.
magick "$out/raw-o7.png" -resize '640x448!' "$out/orig-640.png"
magick "$out/orig-640.png" "$out/port-after.png" +append "$out/side-by-side.png"
magick "$out/orig-640.png" -crop 200x180+0+268 +repage -scale 200% "$out/oc.png"
magick "$out/port-after.png" -crop 200x180+0+268 +repage -scale 200% "$out/pc.png"
magick "$out/oc.png" "$out/pc.png" +append "$out/corner-pair.png"

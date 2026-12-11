#!/bin/bash
# T57: T53's load run: 8 copies of the audio test binary at once, N rounds, a busy loop on
# every core. Runs the old test (t57_old_, added for the run and removed after) beside the
# b89_ device tests.
# usage: load.sh <audio test binary> <rounds> <log dir>
bin=$1
rounds=$2
out=$3
mkdir -p "$out"
busy=()
for _ in $(seq "$(nproc)"); do
  timeout 3600 sh -c 'while :; do :; done' &
  busy+=($!)
done
for r in $(seq "$rounds"); do
  pids=()
  for c in $(seq 8); do
    timeout 300 "$bin" --include-ignored --test-threads=4 b89_ t57_old_ > "$out/r$r-c$c.log" 2>&1 &
    pids+=($!)
  done
  for p in "${pids[@]}"; do wait "$p"; done
  echo "round $r done"
done
for p in "${busy[@]}"; do kill "$p"; done

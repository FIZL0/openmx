#!/bin/bash
# B152: T57's load run (8 copies of the audio test binary at once, a busy loop on every core, N
# rounds), each copy under watch.py: a copy past 90 s has its threads' stacks dumped and is killed.
# usage: load.sh <audio test binary> <rounds> <log dir>
here=$(dirname "$0")
bin=$1
rounds=$2
out=$3
mkdir -p "$out"
busy=()
for _ in $(seq "$(nproc)"); do
  timeout 7200 sh -c 'while :; do :; done' &
  busy+=($!)
done
for r in $(seq "$rounds"); do
  pids=()
  for c in $(seq 8); do
    timeout 400 python3 "$here/watch.py" 90 "$out/r$r-c$c.log" "$bin" --include-ignored --test-threads=4 b89_ &
    pids+=($!)
  done
  for p in "${pids[@]}"; do wait "$p"; done
  echo "round $r done"
done
for p in "${busy[@]}"; do kill "$p"; done

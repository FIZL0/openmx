#!/bin/bash
# T83: 8 copies of b89_the_device_stream_opens_again at once, 5 rounds, beside 4 busy loops.
# Give it the test binary (cargo test -p openmx --test audio --no-run prints it); logs go to target/t83.
bin=$1
logs=target/t83
mkdir -p "$logs"
busy=()
for i in 1 2 3 4; do timeout 120 sh -c 'while :; do :; done' & busy+=($!); done
fails=0
for r in 1 2 3 4 5; do
  pids=()
  for i in 1 2 3 4 5 6 7 8; do
    timeout 120 "$bin" b89_the_device_stream_opens_again --exact --nocapture > "$logs/r$r-$i.log" 2>&1 & pids+=($!)
  done
  for p in "${pids[@]}"; do wait "$p" || fails=$((fails+1)); done
done
for p in "${busy[@]}"; do kill "$p" 2>/dev/null; done
echo "failed: $fails of 40"
echo "runs where the device failed a stream by itself: $(grep -l POLLERR "$logs"/r*.log | wc -l)"
echo "runs skipped (no device): $(grep -l skipped "$logs"/r*.log | wc -l)"

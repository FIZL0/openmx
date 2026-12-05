#!/bin/bash
# B84's live check. usage: live.sh <binary> <label> [NAME=value ...]
# Starts the shell with those variables, waits for its window, prints its hyprctl client
# (xwayland true/false) and the head of its log, then stops it.
bin=$1; label=$2; shift 2
log=${TMPDIR:-/tmp}/b84-$label.log
env "$@" "$bin" > "$log" 2>&1 &
pid=$!
hit="[]"
for i in $(seq 1 30); do
  read -t 1 < /dev/zero 2>/dev/null || true
  hit=$(hyprctl clients -j | python3 -c "import json,sys; p=int(sys.argv[1]); print([dict(cls=c['class'],xwayland=c['xwayland'],pid=c['pid']) for c in json.load(sys.stdin) if c['pid']==p])" $pid)
  [ "$hit" != "[]" ] && break
done
echo "$label: pid $pid after ${i}s: $hit"
kill $pid
wait $pid 2>/dev/null
grep -m3 -i "steam\|wayland" "$log"

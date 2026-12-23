#!/bin/bash
# shots.sh — runs inside the VM's container: a picture of the VM's screen every second, through QEMU's monitor,
# from when the race starts (/shared/out/start.txt) until it ends (end.txt), into /shared/out/shots/<ms>.png.
# The name is the host's clock in ms, so the time between pictures is known. At most 10 minutes.
out=/shared/out/shots
mkdir -p $out
limit=$((SECONDS + 600))
until [ -e /shared/out/start.txt ]; do
    [ $SECONDS -lt $limit ] || { echo "no race started" >&2; exit 1; }
    sleep 0.2
done
# One connection for them all: nc waits a while after each one it closes.
while [ ! -e /shared/out/end.txt ] && [ $SECONDS -lt $limit ]; do
    now=$(date +%s%3N)
    echo "screendump $out/$now.png -f png"
    left=$((1000 - ($(date +%s%3N) - now)))
    [ $left -le 0 ] || sleep "$(printf '0.%03d' $((left > 999 ? 999 : left)))"
done | nc -U -q 1 /run/t99-monitor.sock >/dev/null

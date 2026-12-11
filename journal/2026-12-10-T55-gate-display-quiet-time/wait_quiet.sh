#!/usr/bin/env bash
# T55: wait (at most $2 seconds) for the 1-minute load to drop under $1, then print it and exit 0; exit 1 on timeout.
lim=${1:-6}; deadline=$(( $(date +%s) + ${2:-1800} ))
while [ "$(date +%s)" -lt "$deadline" ]; do
    l=$(cut -d' ' -f1 /proc/loadavg)
    if python3 -c "import sys; sys.exit(0 if $l < $lim else 1)"; then echo "quiet at load $l, $(date +%T)"; exit 0; fi
    timeout 20 tail -f /dev/null
done
echo "no quiet window; load $(cut -d' ' -f1 /proc/loadavg)"; exit 1

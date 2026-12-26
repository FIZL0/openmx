#!/bin/bash
# S509: play each of C47's six tapes N times on the original, one file per play, for `merge_plays.py`.
# From the repo root, on a copy started as play_bones.sh says, holding the lock:
#   KIT_PCSX2=2 ./kit pcsx2 with -- bash research/journal/2026-12-26-s509-late-rows/capture/play_all.sh PID context/c47 context/s509 1 2 3
# PID the copy's, then C47's tape folder, the folder for the plays, and the plays' numbers.
set -u
JOURNAL=$(cd "$(dirname "$0")/../.." && pwd)
PID=$1 TAPES=$2 OUT=$3
shift 3
for n in "$@"; do
  mkdir -p "$OUT/s74-$n" "$OUT/s201-$n"
  for t in free06-ride:2773 free06-down:2773 free06-downchord:2773 free09-ride:2373 free09-down:2373; do
    timeout 300 bash "$JOURNAL/2026-11-22-c47-rerecord-bones/capture/play_bones.sh" "$PID" "$TAPES/${t%:*}.p2m2" "${t#*:}" "$OUT/s74-$n/${t%:*}.txt" || echo "FAILED $t $n"
  done
  timeout 300 bash "$JOURNAL/2026-11-02-s201-riding-entry/capture/play_entry.sh" "$PID" "$TAPES/s201/work/play.p2m2" 2373 62 "$OUT/s201-$n/free09-ride3.txt" || echo "FAILED s201 $n"
done

#!/bin/bash
# S509: merge C47's plays and play_all.sh's into the captures the tests read, by folder (repo root):
#   bash research/journal/2026-12-26-s509-late-rows/capture/merge_all.sh context/c47 context/s509 context
# S201's ride2 and ride3 are one tape in C47's set, so both are plays of the one ride3 written here.
HERE=$(cd "$(dirname "$0")" && pwd)
C47=$1 PLAYS=$2 OUT=$3
mkdir -p "$OUT/s74" "$OUT/s201"
for t in free06-ride free06-down free06-downchord free09-ride free09-down; do
  python3 -B "$HERE/merge_plays.py" "$OUT/s74/$t.txt" "$C47/s74/$t.txt" "$PLAYS"/s74-*/$t.txt
done
python3 -B "$HERE/merge_plays.py" "$OUT/s201/free09-ride3.txt" "$C47"/s201/*.txt "$PLAYS"/s201-*/*.txt

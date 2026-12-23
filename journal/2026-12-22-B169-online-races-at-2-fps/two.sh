#!/bin/bash
# Two online shells on this machine, each held to a share of one core.
# The quota is dealt every 10 ms: at the usual 100 ms the shell freezes and wakes ten times a second,
# and its picture locks to that instead of to its own speed.
# two.sh BIN OUTDIR HOST_QUOTA GUEST_QUOTA TRACK TICKS PORT SEATS [more shell words]
# e.g. two.sh target/release/openmx target/b169/new 400% 12% nat01 600 47310 host,g
bin=$1 out=$2 qh=$3 qg=$4 track=$5 ticks=$6 port=$7 seats=$8
shift 8
cd "$(dirname "$0")/../.." || exit 1
mkdir -p "$out"
export OPENMX_THREADS=1
other=$((port + 1))
shell() { # QUOTA ME PEER [words]
    local quota=$1 me=$2 peer=$3
    shift 3
    timeout 300 systemd-run --user --scope -q -p CPUQuota="$quota" -p CPUQuotaPeriodSec=10ms \
        "$bin" --headless --track "$track" --frames "$ticks" --timings --seats "$seats" --online "$me" --peer "$peer" "$@"
}
shell "$qh" "host@127.0.0.1:$port" "g@127.0.0.1:$other" "$@" > "$out/host.txt" 2>&1 &
a=$!
shell "$qg" "g@127.0.0.1:$other" "host@127.0.0.1:$port" "$@" > "$out/guest.txt" 2>&1 &
b=$!
wait $a
echo "host exit $?"
wait $b
echo "guest exit $?"
# What each drew, second by second, and whether the two rode one ride and agreed on it.
for who in host guest; do
    echo "$who fps:" $(grep -oE '^ *[0-9]+s +[0-9.]+ fps' "$out/$who.txt" | awk '{print $2}')
    grep "settled" "$out/$who.txt"
done
if grep -qE "did not come back|takes the ride over" "$out/host.txt" "$out/guest.txt"; then
    echo "SPLIT: one gave up on the other while it loaded, so this run says nothing: run it again"
    exit 1
fi
[ "$(cat "$out/host.txt" "$out/guest.txt" | grep -c "settled, 0 desyncs")" = 2 ] || { echo "DESYNC"; exit 1; }

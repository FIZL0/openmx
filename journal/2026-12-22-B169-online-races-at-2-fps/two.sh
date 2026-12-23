#!/bin/bash
# Two online shells on this machine, each held to a share of one core.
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
    timeout 300 systemd-run --user --scope -q -p CPUQuota="$quota" \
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

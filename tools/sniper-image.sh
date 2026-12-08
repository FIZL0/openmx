#!/bin/bash
# Makes sure docker has Valve's Steam Runtime "sniper" SDK image (tools/build.sh linux builds in it), tagged as
# registry.gitlab.steamos.cloud/steamrt/sniper/sdk:latest.
# - Already there (a machine that pulled it once): nothing to do.
# - Else docker pull, a few tries over about two minutes.
# - Else (B115: gitlab.steamos.cloud answered 502 for hours and pages.yml went red) the same SDK from Valve's other
#   site, repo.steampowered.com: its sysroot tarball and the Dockerfile Valve builds the registry image with,
#   checked against its SHA256SUMS.
# SNIPER_IMAGE_SKIP_PULL=1 goes straight to the tarball; SNIPER_IMAGE=<name:tag> tags it so instead (both to try the
# fallback on a machine that has the image, as tools/build.sh linux reads SNIPER_IMAGE too).
set -e
sdk=${SNIPER_IMAGE:-registry.gitlab.steamos.cloud/steamrt/sniper/sdk:latest}
snapshot=https://repo.steampowered.com/steamrt-images-sniper/snapshots/latest-public-stable
tarball=com.valvesoftware.SteamRuntime.Sdk-amd64,i386-sniper-sysroot.tar.gz
dockerfile=com.valvesoftware.SteamRuntime.Sdk-amd64,i386-sniper-sysroot.Dockerfile

if docker image inspect "$sdk" >/dev/null 2>&1; then
    echo "sniper image: $sdk is here"
    exit 0
fi

if [ -z "$SNIPER_IMAGE_SKIP_PULL" ]; then
    for wait in 10 20 40 60 0; do
        docker pull -q "$sdk" && exit 0
        [ "$wait" = 0 ] || { echo "sniper image: pull failed, again in ${wait}s" >&2; sleep "$wait"; }
    done
    echo "sniper image: the registry does not answer; building it from $snapshot" >&2
fi

dir=$(mktemp -d)
trap 'rm -rf "$dir"' EXIT
curl -fsSL --retry 5 -o "$dir/SHA256SUMS" "$snapshot/SHA256SUMS"
curl -fsSL --retry 5 -o "$dir/$dockerfile" "$snapshot/${dockerfile//,/%2C}"
curl -fsSL --retry 5 -o "$dir/$tarball" "$snapshot/${tarball//,/%2C}"
# SHA256SUMS lines are "<sum> *<name>" (binary) or "<sum>  <name>"
line="[0-9a-f]{64} [ *]($tarball|$dockerfile)"
(cd "$dir" && grep -x -E "$line" SHA256SUMS | sha256sum -c --strict -)
[ "$(cd "$dir" && grep -c -x -E "$line" SHA256SUMS)" = 2 ]
docker build -q -t "$sdk" -f "$dir/$dockerfile" "$dir"
echo "sniper image: built $sdk from $snapshot"

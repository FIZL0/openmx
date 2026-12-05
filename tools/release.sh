#!/bin/bash
# tools/release.sh VERSION [notes.md] [publish|--dry-run] — a full release (v1.0.0, "openMX 1.0.0"), as opentennis's tools/release.sh:
# set the workspace's version to VERSION (a "Release vVERSION" commit if it changes), build every platform tools/build.sh
# builds (Linux, Windows), the Android, iPhone and Mac apps, and the website (tools/web.sh), every one on the native sim (P262; the notes say so), sign SHA256SUMS with the minisign key
# (~/.config/openmx/release.key, asks its password unless ~/.config/openmx/release.pass holds it) and upload to GitHub:
#   openmx-linux-x86_64.tar.gz   what players download: openmx and README.txt. ./openmx "disc.iso" (or drop the .iso on
#                                it) the first time, ./openmx after: it remembers the disc, and keeps settings, controls and
#                                mods/ in ~/.local/share/openmx (P190)
#   openmx-windows-x86_64.zip    openmx.exe (P192, its icon built in): drop the .iso on it the first time; %APPDATA%\openmx
#   openmx-linux-x86_64          the bare binary, for the in-game updater (P191, crates/openmx/src/update.rs) to fetch
#   openmx-windows-x86_64.exe    the same for Windows
#   openmx-ios.ipa               P201: the unsigned iPhone / iPad app (tools/ios-ipa.sh; needs the iOS SDK, tools/ios-sdk.py)
#   openmx-android.apk           P308: the Android app (tools/build.sh android, tools/apk.sh; needs ~/Android/Sdk), signed with
#                                this machine's ~/.android/debug.keystore: keep that file, a phone only takes an update (the
#                                in-game updater's too, M140) signed with the same key
#   openmx-macos-arm64.dmg       P351 (opentennis's M162): openMX.app for Apple Silicon (tools/macos-app.sh; needs
#                                MacOSX.sdk and rcodesign), ad-hoc signed, not notarized (its row says how to open it). No
#                                updater asset: swapping the binary would break the bundle's signature, so a Mac's update
#                                notice opens the release page. Built here only: pages.yml has no macOS job (its runners
#                                were dropped 11-03)
#   altstore-source.json         P201: that app as an AltStore / SideStore / Feather source (tools/ios-source.sh). FIZL0's
#                                shared source (github.com/FIZL0/apps) merges it; players add https://fizl0.github.io/apps/source.json
#                                (web/ios.html), which a published release rebuilds at once (`gh workflow run source -R FIZL0/apps`)
#   SHA256SUMS  SHA256SUMS.sig
#   web.tar.gz                   the website, which pages.yml deploys to openmx.dev as built here
# VERSION with a suffix (1.1.0-rc.1) is a pre-release, never Latest. notes.md is the "New in …" list (Markdown
# bullets); without it, RELEASE_NOTES.md (kept up to date as changes land; emptied and committed after the release),
# and if that has no bullets either, the commit subjects since the last v* tag (required for the first release). A draft
# unless `publish` is given: check it on GitHub and publish there. Publishing it puts its website on openmx.dev
# (pages.yml's release run). This repo's only releases are these vX.Y.Z (P392: there is no beta).
# --dry-run (P308): no key, builds, commit or upload; lists the assets a release uploads and writes its notes into
# dist/release-dry/notes.md.
set -e
cd "$(dirname "$0")/.."
key=~/.config/openmx/release.key
pubfile=~/.config/openmx/release.pub
repo=FIZL0/openmx
# where the release commits go: main, or OPENMX_RELEASE_BRANCH (an agent's task branch, which reaches main by its merge)
branch=${OPENMX_RELEASE_BRANCH:-main}
notes= publish=--draft version= dry=
for a; do
    case $a in
        publish) publish=--latest ;;
        --dry-run) dry=1 ;;
        v[0-9]*|[0-9]*) version=${a#v} ;;
        *) notes=$a ;;
    esac
done
[[ $version =~ ^[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.]+)?$ ]] || { echo "usage: tools/release.sh VERSION [notes.md] [publish]  (VERSION like 1.0.0)" >&2; exit 1; }
tag=v$version
pre=
[[ $version == *-* ]] && { pre=--prerelease; [ "$publish" = --draft ] || publish=--latest=false; }
[ -n "$notes" ] || ! grep -q '^- ' RELEASE_NOTES.md || notes=RELEASE_NOTES.md
last=$(git describe --tags --abbrev=0 --match 'v[0-9]*' 2>/dev/null || true)
[ -n "$notes" ] || [ -n "$last" ] || { echo "the first release needs a notes.md or bullets in RELEASE_NOTES.md (no earlier v* tag to list commits from)" >&2; exit 1; }
[ -z "$notes" ] || [ -f "$notes" ] || { echo "no such notes file: $notes" >&2; exit 1; }
command -v zip >/dev/null || { echo "zip missing: sudo pacman -S zip" >&2; exit 1; }
command -v jq >/dev/null || { echo "jq missing: sudo pacman -S jq" >&2; exit 1; }
# B75: without gh the "already released?" check passes silently and the upload fails only after every build
[ -n "$dry" ] || command -v gh >/dev/null || { echo "gh missing from PATH (mise's shims?): the release lists and uploads with it" >&2; exit 1; }
sdk=${OPENMX_IOS_SDK:-$HOME/.local/share/hst-ios/iPhoneOS.sdk}
[ -d "$sdk" ] || { echo "no iOS SDK at $sdk (the release carries openmx-ios.ipa): run tools/ios-sdk.py Xcode.xip" >&2; exit 1; }
macsdk=${OPENMX_MACOS_SDK:-$HOME/.local/share/hst-ios/MacOSX.sdk}
[ -d "$macsdk" ] || { echo "no macOS SDK at $macsdk (the release carries openmx-macos-arm64.dmg): see tools/macos-build.sh" >&2; exit 1; }
[ -d "${ANDROID_HOME:-$HOME/Android/Sdk}" ] || { echo "no Android SDK (the release carries openmx-android.apk): see tools/apk.sh" >&2; exit 1; }
# P312 (opentennis's B492): every player build drops the developers' OPENMX_* variables (openmx's `ship` feature)
for f in tools/build.sh tools/apk.sh tools/ios-ipa.sh tools/macos-app.sh tools/web.sh; do
    grep -q 'features="--features [a-z,-]*ship' "$f" || { echo "$f doesn't build with --features ship (B492)" >&2; exit 1; }
done
# what the release uploads, in dist/release
assets=(openmx-linux-x86_64.tar.gz openmx-windows-x86_64.zip openmx-macos-arm64.dmg openmx-ios.ipa openmx-android.apk openmx-linux-x86_64
    openmx-windows-x86_64.exe web.tar.gz SHA256SUMS SHA256SUMS.sig altstore-source.json)
if [ -n "$dry" ]; then
    out=dist/release-dry pub=$(tail -1 "$pubfile" 2>/dev/null || echo "<the key in $pubfile>")
    rm -rf "$out" && mkdir -p "$out"
else
command -v minisign >/dev/null || { echo "minisign missing: sudo pacman -S minisign" >&2; exit 1; }
[ -f "$key" ] && [ -f "$pubfile" ] || { echo "no signing key at $key (once: mkdir -p ~/.config/openmx && minisign -G -p $pubfile -s $key)" >&2; exit 1; }
pub=$(tail -1 "$pubfile")
# the key's password up front, checked on a scratch file, so a typo fails now and not after the builds
pwfile=~/.config/openmx/release.pass
if [ -f "$pwfile" ]; then pw=$(<"$pwfile"); else read -rsp "release key password: " pw; echo; fi
t=$(mktemp); trap 'rm -f "$t" "$t.minisig"' EXIT
printf %s "$pw" | minisign -S -s "$key" -m "$t" >/dev/null 2>&1 || { echo "wrong password for $key" >&2; exit 1; }
[ -z "$(git status --porcelain --untracked-files=no)" ] || { echo "commit first: the release is tagged at HEAD" >&2; exit 1; }
# `gh release view` can't see drafts (they have no tag yet); the list can
! gh release list -R $repo -L 100 --json tagName -q '.[].tagName' | grep -qx "$tag" || { echo "$tag already has a release (a draft?): delete or publish it on GitHub first" >&2; exit 1; }

# the shell reports the workspace's version (the online handshake's build id), so it must be the tag's
if ! grep -qx "version = \"$version\"" Cargo.toml; then
    sed -i "0,/^version = \".*\"/s//version = \"$version\"/" Cargo.toml
    cargo metadata -q --offline --format-version 1 >/dev/null  # rewrites the workspace crates' entries in Cargo.lock
    git commit -q -m "Release $tag" Cargo.toml Cargo.lock
fi

# one commit stamp for every platform, the browser's too (the online build id: players of one release meet)
export OPENMX_COMMIT=$(git rev-parse HEAD | cut -c1-7) OPENMX_VERSION=$tag
tools/build.sh all
out=dist/release
rm -rf "$out" && mkdir -p "$out"
tar -czf "$out/openmx-linux-x86_64.tar.gz" -C dist/linux .
cp dist/linux/openmx "$out/openmx-linux-x86_64"
(cd dist/windows && zip -q "../release/openmx-windows-x86_64.zip" openmx.exe)
cp dist/windows/openmx.exe "$out/openmx-windows-x86_64.exe"
tools/ios-ipa.sh "$out/openmx-ios.ipa"
tools/build.sh android
# P351: the Mac app, a .dmg (its UDIF trailer, "koly", in the last 512 bytes); tools/macos-app.sh signs the app before
# it packs it (an unsigned arm64 binary won't start at all)
tools/build.sh macos
mac=dist/macos/openmx-macos-arm64.dmg
[ "$(tail -c 512 "$mac" 2>/dev/null | head -c 4)" = koly ] || { echo "$mac is missing or not a .dmg (tools/macos-app.sh)" >&2; exit 1; }
# B85 (opentennis's B788): the desktops read pads through SDL3, built into each binary (sdl3-sys, statically): none may
# ship without it
for b in dist/linux/openmx dist/windows/openmx.exe "${CARGO_TARGET_DIR:-$PWD/target/macos}/aarch64-apple-darwin/release/openmx"; do
    grep -qa SDL_GAMECONTROLLER_IGNORE_DEVICES "$b" || { echo "$b has no SDL3 built in (its pads would not work)" >&2; exit 1; }
done
cp "$mac" "$out/openmx-macos-arm64.dmg"
cp dist/openmx.apk "$out/openmx-android.apk"
# P201: the sideloading source, at a URL that always serves the latest release's copy (FIZL0/apps reads it there)
tools/ios-source.sh "$version" "$out/openmx-ios.ipa" "$out/altstore-source.json" "$notes" >/dev/null
tools/web.sh
tar -czf "$out/web.tar.gz" -C web .
(cd "$out" && sha256sum openmx-* web.tar.gz > SHA256SUMS)
printf %s "$pw" | minisign -S -s "$key" -m "$out/SHA256SUMS" -x "$out/SHA256SUMS.sig" -t "openMX $tag"
minisign -V -P "$pub" -m "$out/SHA256SUMS" -x "$out/SHA256SUMS.sig" -q || { echo "SHA256SUMS.sig doesn't verify against $pubfile" >&2; exit 1; }
# the game's updater (P191) checks against the key built into it: refuse a release it would turn down
upd=crates/openmx/src/update.rs
minisign -V -P "$(sed -n 's/^pub const PUBLIC_KEY: &str = "\(.*\)";/\1/p' $upd)" -m "$out/SHA256SUMS" -x "$out/SHA256SUMS.sig" -q \
    || { echo "SHA256SUMS.sig doesn't match $upd's PUBLIC_KEY: wrong key?" >&2; exit 1; }
fi

body=$out/notes.md
{
    [ -z "$pre" ] || { echo "> **Pre-release:** a test build of the next version."; echo; }
    echo "openMX is *MX Unleashed* (PS2, 2004) rewritten from scratch: the original's physics, tricks and timing, proved"
    echo "tick for tick, on today's screens at any resolution, with split screen, online play and mods."
    echo
    echo "## Download"
    echo
    echo "| Platform | File | How to play |"
    echo "|---|---|---|"
    echo "| **Windows** 10/11 | [\`openmx-windows-x86_64.zip\`](https://github.com/$repo/releases/download/$tag/openmx-windows-x86_64.zip) | Unzip, then drop your ISO on \`openmx.exe\` once; start \`openmx.exe\` after |"
    echo "| **Mac** (Apple Silicon: M1 and later, macOS 11+) | [\`openmx-macos-arm64.dmg\`](https://github.com/$repo/releases/download/$tag/openmx-macos-arm64.dmg) | Open it and drag openMX onto Applications. It isn't notarized, so the first time: right-click it → Open; on macOS 15 and later, open it once, then System Settings → Privacy & Security → Open Anyway. It asks for your ISO on first start; the game's update notice opens the release page |"
    echo "| **Linux** / **Steam Deck** | [\`openmx-linux-x86_64.tar.gz\`](https://github.com/$repo/releases/download/$tag/openmx-linux-x86_64.tar.gz) | Unpack, run \`./openmx your.iso\` (or drop the ISO on it) once; \`./openmx\` after. For Steam (with artwork): run \`add-to-steam.sh\` |"
    echo "| **iPhone** / **iPad** (iOS 15+) | [add the source in one tap](https://openmx.dev/ios.html) | Easiest: add the source in one tap (Feather, AltStore, SideStore), or add \`https://fizl0.github.io/apps/source.json\` under Sources by hand; install openMX from it and updates arrive there. Then put your ISO in Files → On My iPhone → openMX. Touch controls or a controller. Signing it yourself instead: [\`openmx-ios.ipa\`](https://github.com/$repo/releases/download/$tag/openmx-ios.ipa) (unsigned; Sideloadly, AltStore…) |"
    echo "| **Android** 8+ | [\`openmx-android.apk\`](https://github.com/$repo/releases/download/$tag/openmx-android.apk) | Install it (allow unknown apps), then pick your ISO on first start. Touch controls or a controller; the game offers its updates |"
    echo "| **Browser** | [openmx.dev](https://openmx.dev/) | Nothing to install |"
    echo
    # P262: which sim the downloads run (tools/build.sh, tools/web.sh, tools/ios-ipa.sh and tools/macos-app.sh build the player builds native)
    echo "Every download above runs the **native sim**: the original's physics on your machine's plain floats, faster"
    echo "than the PS2's arithmetic and not bit-for-bit with it;"
    echo "online, it meets every other native build of $version. (The exact, PS2-arithmetic build is \`tools/build.sh --exact-sim\`.)"
    echo
    echo "## What you need"
    echo
    echo "Your own disc image of *MX Unleashed* (USA, SLUS-20767). **No game data is included**, and the game reads"
    echo "your ISO on your own machine: nothing is uploaded."
    echo
    echo "## New in $version"
    echo
    if [ -n "$notes" ]; then sed '/^<!--/d' "$notes"; else git log --format='- %s' "$last..HEAD" --no-merges; fi
    echo
    echo "## Verify the download"
    echo
    echo "\`SHA256SUMS\` is signed with the project's [minisign](https://jedisct1.github.io/minisign/) key:"
    echo
    echo '```'
    echo "minisign -Vm SHA256SUMS -x SHA256SUMS.sig -P $pub && sha256sum -c --ignore-missing SHA256SUMS"
    echo '```'
} > "$body"
if [ -n "$dry" ]; then
    echo "$tag would upload, from dist/release:"; printf '  %s\n' "${assets[@]}"
    echo "its notes: $body"
    exit 0
fi
git push -q origin HEAD:$branch
gh release create "$tag" -R $repo --target "$(git rev-parse HEAD)" --title "openMX $version" \
    --notes-file "$body" $pre $publish "${assets[@]/#/$out/}"
# the shared FIZL0 source (github.com/FIZL0/apps) picks up this release now, not at its next hourly poll
[ "$publish" = --latest ] && { gh workflow run source -R FIZL0/apps || echo "FIZL0/apps did not rebuild; it will within the hour" >&2; }
if [ "$notes" = RELEASE_NOTES.md ]; then
    sed -i '/^<!--/!d' RELEASE_NOTES.md
    git commit -qm "Release notes: emptied after v$version" -- RELEASE_NOTES.md && git push -q origin HEAD:$branch
fi
echo "$tag: $([ "$publish" = --draft ] && echo "draft, publish it on GitHub" || echo published)"

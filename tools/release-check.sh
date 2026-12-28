#!/bin/bash
# tools/release-check.sh SINCE — is the release of a release task that finished at SINCE (epoch seconds) settled?
# agent-runner runs it in the main checkout after the task lands (runner.toml's `release_check`): 0 yes, 75 not yet; still
# 75 two hours on, it files a "Fix the release" task.
# Yes is either a GitHub release published since (300 s of slack: the release comes out before its task finishes), or
# nothing players get having changed between the latest release and SINCE, so none was due (B184).
cd "$(dirname "$0")/.." || exit 75
since=$1
[[ $since =~ ^[0-9]+$ ]] || { echo "usage: tools/release-check.sh SINCE  (epoch seconds)" >&2; exit 1; }
read -r tag published < <(gh release view --json tagName,publishedAt -q '"\(.tagName) \(.publishedAt | fromdateiso8601)"')
[[ $tag && $published =~ ^[0-9]+$ ]] || exit 75
[ "$published" -ge $((since - 300)) ] && exit 0
git rev-parse -q --verify "refs/tags/$tag" >/dev/null || git fetch -q --no-tags origin "refs/tags/$tag:refs/tags/$tag" || exit 75
# main as the release task left it: what lands later is the next release's
at=$(git rev-list -1 --first-parent --before="$since" HEAD)
[ -n "$at" ] || exit 75
# all that never reaches a player; anything not named here counts as shipped
git diff --quiet "$tag" "$at" -- . ':!journal' ':!plan' ':!research' ':!docs' ':!notes' ':!progress' ':!tests' \
    ':!kit' ':!ps2kit' ':!watch' ':!ghidra_scripts' ':!.claude' ':!.runner' ':!fame.txt' ':!kit.toml.example' \
    ':(exclude,glob)crates/*/tests/**' ':(exclude,glob)*.md' ':!runner.toml' ':!gate.toml' ':!tools/release-check.sh' && exit 0
exit 75

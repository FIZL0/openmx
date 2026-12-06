#!/usr/bin/env bash
# B90: the pages.yml windows job end to end (rustup + the job's apt packages + tools/build.sh windows) in an
# ubuntu:24.04 container, on a copy of the repo. Run from the worktree:
#   docker run --rm -v "$PWD:/repo:ro" ubuntu:24.04 bash /repo/journal/2026-12-05-B90-pages-windows-cxx/build-ubuntu.sh
set -eu
apt-get update -q >/dev/null
# ubuntu-latest has these already; the base image does not.
apt-get install -yq --no-install-recommends build-essential cmake curl ca-certificates zip pkg-config >/dev/null 2>&1
# The job's own packages (pages.yml windows step).
apt-get install -yq --no-install-recommends gcc-mingw-w64-x86-64 g++-mingw-w64-x86-64 binutils-mingw-w64-x86-64 >/dev/null 2>&1
curl -sSf https://sh.rustup.rs | sh -s -- -y -q --profile minimal --default-toolchain stable >/dev/null 2>&1
export PATH=/root/.cargo/bin:$PATH
rustup target add x86_64-pc-windows-gnu >/dev/null 2>&1
mkdir /src
tar -C /repo --exclude=./target --exclude=./dist --exclude=./.git -cf - . | tar -C /src -xf -
cd /src
export OPENMX_COMMIT=b90test
set +e
tools/build.sh windows > /tmp/build.log 2>&1
code=$?
grep -E "^error|undefined reference|cannot find -l" /tmp/build.log | head -n 20
tail -n 4 /tmp/build.log
ls -la dist/windows 2>&1
echo "build.sh exit: $code"

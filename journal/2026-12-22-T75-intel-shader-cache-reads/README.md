# T75: no shader cache reads after the first frame, on Intel (t490)

## Goal

- Run `nothing_is_read_or_decoded_after_the_first_frame` from `crates/openmx/tests/one_fps.rs`.
- Run it on the t490 (ThinkPad T490, Intel UHD 620, Mesa iris).
- Keep Mesa's shader cache warm.
- B146 and B143 left this as a by-hand check. They only tested AMD (RADV).
- B146's fix warms Vulkan buffer-copy shapes at renderer start. The code is in `crates/game-render/src/gpu/setup.rs`, function `warm_buffer_copies`.

## Plan

- Build the test binary and `openmx` here.
- Copy both, and the disc dump, to the t490.
- Run once to warm the cache.
- Run again. Read the line "after the first frame: ... 0 bytes read".

## What happened (2026-12-21)

- `agent-runner device ssh t490 -- ...` failed: "ssh: Could not resolve hostname omarchy-tp: Temporary failure in name resolution".
- `tailscale status` lists omarchy-tp (100.90.223.53) as "offline, last seen 3d ago".
- `ssh rytp@100.90.223.53` with the t490 key: "connect to host 100.90.223.53 port 22: Connection timed out".
- So the laptop is off, asleep, or off the network.
- Nothing was built or copied.

## Result

- Blocked.
- Needs a person to turn the t490 on and get it back on Tailscale.

## Not verified

- The whole check: 0 bytes read after the first frame on Intel (iris).
- Reason: the t490 is unreachable.

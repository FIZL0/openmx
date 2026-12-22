# T84: software renderer time on the T490, Glamis far bushes, before and after B157

## Goal

- Time the software renderer on the t490 (ThinkPad T490, Intel UHD 620).
- Use T56's centre-e pose on MX vs. ATV Glamis (nat03), far bushes in view.
- Compare before B157 and after.
- B157 is the coverage levels for cut-out plants: journal/2026-12-21-B157-software-plant-levels.
- Pass check: after is within 10 percent of before, in ms a frame.

## What was done (2026-12-21)

- Before = 95ca9c261. This is main just before B157's merge, 05ffc8cd3.
- After = b4a5a1930. This is main at this task's start, and it holds B157.
- Built both release binaries here.
- Before was built from a `git archive` of 95ca9c261.
- Binaries are in the worktree, git-ignored:
  - target/t84/openmx-before
  - target/t84/openmx-after
- If lost, a rebuild takes 2-3 minutes.
- Wrote research/t490-soft-plants/time.sh.
- It uses the same pose and flags as T56's shoot.sh sw-default: `--renderer software`, 640x480, `--graphics original`.
- It adds `--timings` and 300 frames.
- It prints the session "ms a frame ... all X" line per run.
- Usage: `bash research/t490-soft-plants/time.sh BINARY MODS OUT NAME [RUNS] [FRAMES]`
- Run it from a folder with kit.toml.
- The nat03 track is mods/tracks/mxvatv_nat03 (12 MB).
- The t490 is unreachable:
  - `agent-runner device ssh t490 -- uname -a` gives "Could not resolve hostname omarchy-tp".
  - `tailscale status` shows omarchy-tp "offline, last seen 3d ago".
  - `ssh -o HostName=100.90.223.53 tp true` times out on port 22.
  - Same as T75.

## Stand-in: this desktop (not the t490)

- Software renderer, 300 frames each, ms a frame.
- Other agent slots were running beside it.

| run | before all | before scene | before ground | after all | after scene | after ground |
|---|---|---|---|---|---|---|
| 1 | 45.56* | 9.19 | 18.49 | 27.20 | 8.36 | 16.70 |
| 2 | 31.28 | 9.47 | 19.17 | 28.53 | 8.91 | 17.35 |
| 3 | 29.01 | 8.93 | 17.72 | 29.05 | 8.85 | 17.88 |

- *Before run 1 had a one-off 710 ms input stall and an 849 ms log stall. It was the first run, on a cold cache. Left out.
- Before runs 2-3 average 30.1 ms.
- After runs 1-3 average 28.3 ms.
- After is not slower here. It is within noise, and well inside 10 percent.
- The after shot shows the near and far bushes filled. Checked the picture.

## Next, when the t490 is on

- Copy these to the t490 with `agent-runner device copy`:
  - target/t84/openmx-before
  - target/t84/openmx-after
  - research/t490-soft-plants/time.sh
  - the mods track folder mxvatv_nat03
  - the disc dump: the main checkout's `MX Unleashed (USA).iso` (kit.toml's `iso`), with a kit.toml beside it in the folder time.sh runs from
  - the mods track folder sits under ~/repos/openmx-mods/out/mods/tracks/
- If target/t84 is gone, rebuild: after = `cargo build --release -p openmx --bin openmx` on main; before = the same in a `git archive 95ca9c261` tree.
- Check on the t490 whether the shell needs DISPLAY or WAYLAND_DISPLAY set for `--headless --renderer software`.
- Run time.sh with each binary, 3 runs, one at a time.
- Write the session lines here, with the before/after ratio.

## Result

- Blocked on the t490 being off.
- Local stand-in: no slowdown.

## Not verified

- ms a frame on the t490 (Intel iGPU, slow CPU), before vs. after.
- The laptop is offline: Tailscale offline 3 days, and ssh times out.

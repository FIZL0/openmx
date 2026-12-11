# T49: what the gate's private display costs

## Summary

- The gate now runs every test on a private headless display.
- T45 added that display but never measured its cost.
- T49 measures it.
- Result: keep the display gate. It peaks at about 4.3-4.4 GiB of GPU memory. Each window-opening test binary takes a few seconds longer, which is lost in the gate's load noise.

## What changed

- `ps2kit/platform_.py`: `./kit display` now samples GPU memory once a second.
  - It samples its weston and Xwayland, and every process under the command that holds GPU memory.
  - It prints one stderr line when the command ends.
  - Example line: `./kit display: GPU memory peak 4418 MiB (weston + Xwayland 345, the command's windows 4311 in at most 8 processes at once); display up in 0.1 s, command 3068 s, 3017 samples`.
  - Every gate log now carries its own cost.
- New helpers: `gpu_mib`, `descendants`, `DisplayCost`.
- `tests/test_kit_display.py`: one new case, with GPU memory faked.
  - It checks that the line keeps the window peak and the display peak apart.
  - Result: 11 ok, 0 failed.

## Measurements

Machine: AMD APU (amdgpu, 1 GiB VRAM carve-out, GTT is system RAM), 32 threads, 124 GiB RAM. Other slots ran gates at the same time, so load changed between runs.

Full gate, same day:

- Through the display, `./kit display cargo test --no-fail-fast`, no DISPLAY or WAYLAND_DISPLAY in the environment.
  - Passed: 498 test results ok.
  - Wall time: 51 min 8 s. This included rebuilding 8 crates.
  - GPU memory peak: 4418 MiB.
    - weston + Xwayland: 345 MiB.
    - test windows: 4311 MiB, in at most 8 processes at once.
    - This run counted weston's copies of the windows' frames twice (see "Counted twice" below). The true peak is between 4311 and 4418 MiB.
  - Display up in 0.1 s.
- Plain, `cargo test --no-fail-fast`, run right after (warm build).
  - Passed: 498 ok.
  - Wall time: 61 min 49 s.
  - Load average: about 2 at start, about 10 at end.

Sum of every test binary's "finished in":

- Plain: 3700 s.
- Display: 2924 s.
- The gap is load from other slots, not the display.
  - CPU-only physics tests moved most: `tick.rs` 538 s vs 390 s, `main.rs` 351 s vs 224 s.
  - Those tests open no windows.

Binaries slower with the display:

- `netplay_browser.rs`: 73 s to 104 s. It uses headless chromium, so this is not clearly the display.
- `ground_mesh_band.rs`: 22 s to 34 s.
- `original_mode.rs`: 1.0 s to 2.9 s.
- `disc_browser.rs`: 0.0 s to 3.2 s. It skips without a display and runs with one.
- Other binaries: within 1 to 3 s.

Single test, `cargo test -p openmx --test original_mode`:

- Plain: 1.6 s wall. The shell drew in software.
- Through the display: 4.5 s wall.
- One GPU window, peak 694 MiB (weston + Xwayland 139, window 564).

Idle display, `./kit display true`:

- weston + Xwayland alone hold 40 MiB.
- Display up in 0.2 s.

Counted twice, fixed after the spec review:

- weston and Xwayland hold the frames they get from each window as shared buffers (`drm-shared-vram` in their fdinfo, 34 MiB with one window).
- The first version added those to the server's total and also to the window's, so they were counted twice.
- Now the server's part leaves shared buffers out.
- `original_mode` through the display, again: peak 631 MiB (weston + Xwayland 71, window 560), down from 139 MiB for the servers.
- Self-test: 12 ok, 0 failed. New checks: a real run prints the line, and the count fails cleanly if it cannot find the processes.

Tried and dropped:

- Timing with `/usr/bin/time`. It is not installed. Used bash `time` instead.

## Verdict

- Keep the display gate.
- Time: the tests that open windows are slower, but they are a small part of the gate.
  - `original_mode` alone: 1.6 s plain, 4.5 s through the display, about 3x. A GPU window costs about 2-3 s to open and draw.
  - Window-opening binaries added about 5-15 s in the full gate, out of about 50 min.
  - The whole gate's time moved much more with the other slots' load (10 min) than with the display. This run order cannot show a cost smaller than that.
- Memory: about 4.3-4.4 GiB peak per gate.
  - All of it ends when the gate ends. Weston and Xwayland exit, and the self-test checks their sockets are gone.
  - Three slots peaking together would be about 13 GiB. That is about a tenth of RAM.
- The memory cannot pile up the way the desktop compositor's leak did (K16). It all sits in processes that end.

- The spec review asked why the sampler stays in `./kit display` for good. I kept it on purpose:
  - It is how the cost was measured, and now each gate log shows its own cost, so a rise gets seen.
  - Swapping `subprocess.run` for `Popen` was needed to get the command's pid. The kill path is the same as `subprocess.run`'s, and the SIGTERM and SIGKILL self-tests still pass.

## Not verified

- A full gate with the fixed counter. The 4418 MiB run was before the fix. `done`'s gate runs it next, and its log ends with the new line.

- A like-for-like time compare on a quiet machine.
  - Other slots ran their gates at the same time.
  - A quiet window could not be arranged from an unattended session.
  - The per-binary numbers above are the best available.
- The peak with three gates at once.
  - Only one gate of mine ran at a time.
  - The 13 GiB figure is three times one gate's peak.
- Short-lived windows.
  - The sampler looks once a second.
  - A window that lives under a second may be missed.
  - So the peak is a floor, not the true maximum.

## How to reproduce

- Run the two gates to logs: one plain, one through `./kit display`.
- Compare them:

```
python3 journal/2026-12-10-T49-gate-display-cost/compare_test_times.py bare.log display.log
```

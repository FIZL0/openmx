# T63: full gate time compare on a quiet machine (not run)

## Summary

- T63 is the third follow-up of one skipped check (T45 → T49 → T55 → T63).
- The check: time the full gate plain vs. through `./kit display` on a quiet machine.
- Not run. It needs about 2 h with no other slots. This task cannot pause the other slots.
- At the start of T63 (2026-12-11 12:42) the 1-min load was 78 on 32 cores (5-min 46, 15-min 27). Other gates were running.
- Recommendation: drop the check.
- T55 already answered the question this check serves. The display adds about 6 s per gate (about 0.2 % of a 50-min gate). All of it is in the two tests that open a GPU window, `original_mode` and `disc_browser`.
- Other slots' load moves the full gate by about 10 min. That is about 100 times the display's cost. A full compare would only show that noise.
- If someone still wants it:
  - Pause the run for about 2 h.
  - Run the gate twice: plain `cargo test`, and `./kit display cargo test`.
  - Compare the wall times.
  - T55's scripts `wait_quiet.sh` and `ab_window_tests.sh` time the window-opening test binaries alone.

## What I did

- Read the T45, T49 and T55 journals.
- Checked the load with `uptime`: 78.
- Considered the t490 laptop as a quiet machine. Rejected:
  - It is a different, much slower machine.
  - It needs the disc dump copied to it.
  - Its times would not compare to this machine's gate.
- Did not file another follow-up. This ends the chain of re-filed skips.

## Not verified

- The full gate compare on a quiet machine.
  - It needs about 2 h with no other slots.
  - An unattended task cannot stop them.
  - Load was 78 when T63 started.

# R104: web ground brightness, texel probe

Findings: `research/web-ground-brightness/README.md` (section R104). Short: upload, view and sampler are fine; the page bytes the web CPU bakes are already about 8 grey brighter than desktop's. Ended partial; follow-up R105 finds the bake stage.

## What I did

- Applied R103's `ground-debug.patch`, added mode 9: `textureLoad` of texel (64,64) at the pixel's page, level 0, plus a log of each layer's CPU byte there (to the page console on the web, via a hook).
- Desktop GL: pixel equals the CPU byte exactly. Web: pixel equals the web's CPU byte exactly. The two CPU byte lists differ (487 of 910 layers).
- Four web builds of about 20 minutes each; the code changes were reverted, the patch is `research/web-ground-brightness/texel-probe.patch`.

## Failed

- Probe on layer 0: nothing logged on the web (the streamed world does not write layer 0 first), and the web's CPU bytes were unknown, so the first "unequal" was not conclusive.
- Logging from the ride loop printed nothing; a hook set in the host's `say` worked.

## Not verified

- The bake stage that differs (R105).
- The 2% check: not met, no fix yet.
- Other browsers/GPUs.

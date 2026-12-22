# R103: why the web ground is about 10% brighter

Findings are in `research/web-ground-brightness/README.md`. Short: narrowed to the ground page texture's upload or read on WebGL; not shadows, filtering, lean, far pages, detail, light, fog, time or the canvas. Root line not found. Ended partial.

## What I did

- Reproduced the gap on a rebuilt web module (the first `target/web/pkg` was stale: the worker crashed and the page fell back to software).
- Desktop sweeps (shadows, filtering, world-lean, later frame): none moved the ground.
- Web sweeps (shadows off, filtering off, lean, 40 s wait): none moved it.
- Debug builds of the ground shader (`ground-debug.patch`, via `option_env!`), each a web build of about 20 minutes: bare paint, sun, baked page, page at mip 0/3/5, route colouring, all-black. Last two answered the question of where: in the page texture, at every mip, a fixed curve.

## Failed / dead ends

- First guess, the wasm build's smaller shadow maps: shadows change nothing on the ground at this pose.
- Guess of a blend with white from the canvas's alpha: an all-black ground stays black.

## Not verified

- The exact cause (upload vs sampler vs view format); the experiment is queued.
- Another browser or GPU than headless chromium with ANGLE on Vulkan (AMD).

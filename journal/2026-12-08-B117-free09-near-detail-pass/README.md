# B117: free09's near-ground detail pass. Found, not drawn yet.

Result: fixed, as a research task. B117 was narrowed to finding the pass when the session ran out of context room. Drawing it is filed as B117b. reproduced: no (nothing was drawn, so no before/after shots).

B122 note: B117's session wrote this journal but ended before committing it; the runner saved it on branch `leftover/B117` (21cff5857). B122 restored it unchanged except: the drawing task is B117b (the plan filed it under that id, not B117a), and the B122 section at the end.

## Answer

- The pass is one texture, drawn on the same triangles as the paint read.
- The near/far split is at about 448 ft, as B113's LOD formula gives.
- Still unknown: which disc file the texture is.
- Next: identify the texture, then draw it (B117b).

## What was found

- Source: a GS dump of R87's slot 43 pose, `research/b117/passes.py`. Vertex world positions were put back through the paint camera.
- The port's near ground is not a stand-in for this pass.
  - In the splat path of `crates/game-render/src/gpu/ground_wgsl.rs` (end of `ground_wgsl`), near ground is paint times light map, then fog. Nothing else.
  - So R87's 0.95-1.01 ground/paint factor comes from somewhere else. Not looked at.
- Texture settings:
  - TEX0 `0x2007a9a621313aa2`: TBP 15010, TBW 4, PSM T8, 256x256, CLUT CBP 15693.
  - ALPHA `0x44`: (Cs-Cd)*As+Cd.
  - TEX1 linear, K -100. Vertex colour 128.
- Tiling:
  - u = x/24 exactly. Each strip restarts its whole part; 144 = 6x24.
  - v = z/24 + 0.064. The 0.064 (1.5 ft) matches a -1.6 ft bias seen in all inverted z positions. Grid vertices sit at z/9 frac -1.6 ft. So v = z/24 is likely right.
  - One repeat per 24 ft: DetailMapTilingMultiplier 24.
  - Open point: the port's `terrain.rs` `Pages::with_detail` uses spacing x multiplier = 216 ft for mod tracks. That differs. Check which one is meant.
- Near/far rule, per 144-ft leaf (16 x 9 ft). Distance from eye to the leaf box's nearest point:
  - Colour 128 (detail) leaves: max 439 ft.
  - Colour 116 (DetailReplacementColor, no detail) leaves: min 459 ft.
  - Clean split near 448 ft.
  - 288-ft nodes do not split cleanly.
  - Leaf centres split too (521 vs 551), with less margin.
- Fog near the rider does not follow B113's formula (fit F ~ -0.1466 d + 279). Not needed for this pass.

## Not found

- Which disc file holds the 256x256 T8 texture.
  - The VRAM spot is reused by other textures in the frame (streamed).
  - Candidates: `free09_detail.pst`, or a layer texture.
- How to find it: dump the upload at TBP 15010 and its CLUT from `gsdump.py`'s uploads. Compare mean alpha (0.0715 by the brief) and colours with the disc's `.pst` files.

## Not verified

- Before/after port shots: not taken. Nothing was drawn.
- The texture's identity.
- The 1.5 ft v offset.
- The cause of R87's 0.95-1.01 factor.

Next: identify the texture from the GS upload, then draw it on leaves nearer than 448 ft, and colour 116/128 beyond (B117b).

## B122: restored and checked (2026-12-08)

- Before: on main (242fae5aa) the journal folder did not exist; the plan's B117 line pointed at it. After: this file.
- Checked against main's code:
  - The splat path's fragment end in `crates/game-render/src/gpu/ground_wgsl.rs` (`ground_wgsl`, the `match paint` near line 121) is paint, times the light map inside it, times light, then fog. No detail map. The journal's claim holds.
  - `research/b117/passes.py` is on main (it landed with B119's commit a6e8c7613).
  - `Pages::with_detail` in `crates/game-render/src/terrain.rs` sets the repeat to spacing x multiplier. With free09's 9 ft spacing and multiplier 24 that is 216 ft, against the dump's 24 ft. So the dump reads as the multiplier in feet, or 24 ft of world per repeat, not x spacing. Still open for B117b.
- For B117b: the mod-track pages shader (`ground_pages_wgsl`, same file) already blends a detail map the original's way: `t + (d - t) * (As * 255 * 0.5 / 128)`. The splat path can reuse that blend.

### Not verified (B122)

- The GS dump's numbers (TEX0, tiling, the 448 ft split): not re-run. The dump is not in this worktree and the task was to land the findings.

## Closed (2026-12-08)

- The pass is drawn: B117b landed it on a lone track (journal/2026-12-08-B117b-free09-near-detail-draw).
  - B117b's before/after shots at this task's pose give 0.937, 0.943, 0.936, 0.940 on near_l, near_r, mid_r, mid_l. Inside the 0.92-0.96 check.
  - The texture is `free09_d.pst`, 24 ft a repeat, as found above.
- F115 (same session) draws it in the streamed world too: 0.923-0.935 on the same boxes (journal/2026-12-08-F115-world-near-detail).
- B117 itself changes no code. The plan said it can close once B117b is queued; B117b has landed.

### Not verified (closing)

- No new shots for B117 itself: B117b's pair is the before/after proof.

# T88: GS dump of MX vs. ATV on the software renderer

Result: done. T85's check, run again on PCSX2's software renderer. The new GS dump is `research/plant-fade-dump/glamis-software-sw1.gs.zst`. Its 8 fading plant draws with AREF above 0 each have a port plant at the same AREF, as in T85.

## Answer

- The new dump was taken on the software renderer. T85's dumps were taken on the hardware renderer.
- The software renderer really ran. The GS local memory shows it: the new dump's render target is drawn into, and T85's is not.
- The 8 fading plant draws with AREF 1 to 32 match 8 port plants at the same AREF, so the same alpha.
- One fading draw, AREF 0, has no port plant listed. Not chased.

## Task

- Run the check T85 skipped: a GS dump of MX vs. ATV taken on PCSX2's software renderer.
- Use the same Glamis state and ride as T85, and a pose near T85's stop2.
- Compare the plant draws against the port's plants at the same pose.

## What was done

- State: T77's Glamis free-ride state, the same as T85.
- Renderer: `research/plant-fade-dump/hold_software.py` sets `Renderer = 13` (PCSX2's software renderer) under `[EmuCore/GS]` in the kit copy's `PCSX2.ini`. It runs T85's `hold.py`, then puts the ini back. Checked after: `Renderer = -1` again.
- Ride: T85's `ride.py`, with `--stop` and `--dump 30`.
- Commands, from the worktree:
  - `./kit display -- env KIT_PCSX2=2 ./kit pcsx2 with -- python3 research/plant-fade-dump/hold_software.py target/t88/hold`
  - `KIT_PCSX2_LOCKED=1 KIT_PCSX2=2 KIT_CONFIG=target/t88/hold/kit-mxvatv.toml python3 research/plant-fade-dump/ride.py 90 --load --steer 0.3 --stop --dump 30 target/t88/dumps sw1`
  - `python3 -I research/plant-fade-dump/file_software_dump.py target/t88/dumps`
  - Stop the copy by touching `target/t88/hold/stop`.
- Pose: before `2465.04,408.71,2822.04,-53.659,-6.263,85.00` (frame 28387). After `2465.03,408.70,2822.03,-53.651,-6.263,85.00` (frame 28391).
  - T85's stop2 was `2450.64,409.79,2824.27,-46.341,-8.574,85`. About 15 ft away.
  - The ride is timed by the pad, not frame by frame. So the pose cannot match T85's exactly.

## Proof of the renderer

- PCSX2's log does not name the renderer. It only logs Vulkan for the display.
- So `research/plant-fade-dump/renderer_of.py` reads the GS local memory, frozen at the start of a dump. It looks at the frame's render target pages (FBP 140, 640x448).
- Result, in `renderer.out.txt`:
  - New dump (software): 100% of pixels non-black, 28654 colours. Drawn into local memory.
  - T85 stop2 (hardware): 0% non-black, 1 colour. The target stays on the GPU.
  - T85 ride1 and stop1 (hardware, in the shared context): also 0% non-black, 1 colour.

## Comparison

- Plant draws in the new dump (`sw1.plants.out.txt`, T58's `plants.py` through `plants_of.py`): fading AREF 1, 5, 8, 16, 20, 21, 26, 32. One AREF 0. One solid AREF 64.
- `compare.py` at the new pose (`sw1.compare.out.txt`). Port plant (seen distance, port AREF) → original draw box (AREF):

| Port plant | Seen ft | Port AREF | Original box | Original AREF |
|---|---|---|---|---|
| BushF | 299.2 | 1 | 228,189-240,201 | 1 |
| BushG | 262.8 | 32 | 136,172-150,184 | 32 |
| BushD | 269.2 | 26 | 7,154-23,166 | 26 |
| BushA | 294.1 | 5 | 128,172-149,194 | 5 |
| BushA | 290.1 | 8 | 230,175-253,200 | 8 |
| BushH | 277.1 | 20 | 163,175-181,192 | 20 |
| BushH | 281.3 | 16 | 0,150-28,170 | 16 |
| BushA | 275.1 | 21 | 100,165-122,187 | 21 |

- Port plants off screen, with no original draw: BushA at sx -19 (AREF 10), and the BushB pair at sx 667 (AREF 6 and 5).
- Original AREF 0 draw, box 23,173-38,185 (implied seen 298.8-300 ft). No port plant is listed there.
  - `compare.py` lists only plants with seen 200-300 ft and fade byte above 0.
  - So this may be a plant just past the port's edge. Not chased.
- Pairing is by box and AREF inside each cluster, as in T85. Left edge: 16 and 26. Middle: 5 and 32. The 1 and 8 pair.
  - Boxes in a cluster overlap, so which plant goes with which draw is picked by AREF. What is shown: each cluster's AREFs agree, and BushH 20 and BushA 21 sit alone in their boxes.
- The renderer check reads the frame's pages: over half non-black and over 1000 colours counts as software. The split is wide (100% and 28654 colours against 0% and 1 colour).
- Frame picture: `original-software-sw1.png` (475x356, from PCSX2's dump picture). At this size it looks close to T85's hardware picture, `original-stop2.png`.

## Files

- `research/plant-fade-dump/glamis-software-sw1.gs.zst` (7.4 MB): the new dump, in git beside T85's.
- `research/plant-fade-dump/hold_software.py`: sets the software renderer for the copy, runs `hold.py`, restores the ini.
- `research/plant-fade-dump/renderer_of.py` and `renderer.out.txt`: the renderer check above.
- `research/plant-fade-dump/sw1-pose.txt`: the before and after poses.
- `research/plant-fade-dump/sw1.plants.out.txt`: plant draws in the new dump.
- `research/plant-fade-dump/sw1.compare.out.txt`: the comparison above.
- `research/plant-fade-dump/original-software-sw1.png`: the dump frame.
- Shared context, `~/repos/openmx/context/mxvatv-ps2/t88/`: `glamis-software-sw1.{gs.zst,png}`.

## Decisions

- Kept the new dump in git beside T85's, as T85 did.
- Did not take a new port shot. The port side (alpha per AREF) is T85's. This check is about the original's dump.
- No new save state. The ride starts from T77's state, and the pose is in `sw1-pose.txt`.

## What failed

- Nothing failed.
- Note: the PCSX2 log cannot tell which renderer ran. That is why `renderer_of.py` exists.

## Not verified

- The AREF 0 draw has no port plant (see above).
- No new port software shot at this pose. T85's `port-software-stop2.png` covers a pose about 15 ft away.
- The swizzled layout of local memory is not decoded into a picture. `renderer_of.py` only counts non-black pixels in the target's pages. That is enough to tell the two renderers apart.

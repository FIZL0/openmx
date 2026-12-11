# T54: R91's skipped checks (Glamis flare and plants)

## Task

- Run the checks R91 (MX vs. ATV Glamis nat03 sun flare and plants) skipped.
- Skipped checks:
  - No GS dump was taken.
  - Plant brightness and speckle causes were not found.
  - Flare size was not pixel-compared.

## Result

- Not run here.
- Each skipped check is already its own open task. R91 filed them at normal priority, with a fuller brief:
  - Flare size and strength vs. the software-renderer original: R92.
  - Plant brightness cause (eco light scales, Vu1StripDiffuse path, vertex colours; GS dump or address): R93.
  - Speckled plant edges cause (GS dump or address): R94.

## Why not here

- Running the same work in this task would duplicate R92 to R94 and their journals.
- T54 is a low-priority catch-all from the gate.
- R91's journal (`journal/2026-12-10-R91-glamis-flare-and-plants/README.md`) already lists these follow-ups.

## What was done

- Read R91's journal.
- Read the plan entries for R92, R93, R94 and T54 in `plan/TODO.md`.
- Checked that each skipped check maps to one open task.

**Not verified**: all three checks (GS dump, plant brightness and speckle causes, flare pixel compare). Left to R92, R93 and R94.

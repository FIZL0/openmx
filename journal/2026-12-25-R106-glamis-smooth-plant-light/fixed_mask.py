"""R106: the dune bushes today and with the sided light on one set of pixels, as the mask grows.
usage, from the worktree root: python3 -B .../fixed_mask.py ORIGINAL_PNG WITHOUT_PNG TODAY_PNG SIDED_PNG"""
import sys

import numpy as np

sys.path.insert(0, "journal/2026-12-25-T104-triage-by-hand-list")
import bushes as b

o, bare, today, sided = (b.read(p) for p in sys.argv[1:5])
x, y, w, h = 465, 158, 100, 42


def crop(a, dx=0, dy=0):
    return a[y + dy:y + dy + h, x + dx:x + dx + w]


masks = {name: np.abs(crop(p) - crop(bare)).max(axis=2) > 8 for name, p in (("today", today), ("sided", sided))}
for mask_name, mask in masks.items():
    for name, port in (("today", today), ("sided", sided)):
        for shift in ((1, 1), (1, 2)):
            mo, mp = crop(o, *shift)[mask].mean(axis=0), crop(port)[mask].mean(axis=0)
            print(f"mask {mask_name} ({int(mask.sum())} px), port {name}, moved {shift}: "
                  f"original {b.fmt(mo)} port {b.fmt(mp)} brightness {b.luma(mp) / b.luma(mo):.2f}")

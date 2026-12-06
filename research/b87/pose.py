"""B87: print the original's render camera as the port's --shot-pose numbers (after research/v70/shot.py).

usage: KIT_PCSX2=N python3 -B research/b87/pose.py
"""
import math, sys
sys.path.insert(0, '.')
from ps2kit.pine import Pine

RENDER_CAMERA, VIEW_PROJECTION = 0x0046A540, 0x0046A580
p = Pine(check=False, lock=False, timeout=5.0)
eye = [p.read_f32(RENDER_CAMERA + 0x30 + 4 * k) for k in range(3)]
vp = [[p.read_f32(VIEW_PROJECTION + 16 * r + 4 * c) for c in range(4)] for r in range(4)]
col = lambda c: [vp[r][c] for r in range(3)]
norm = lambda v: math.sqrt(sum(x * x for x in v))
fwd = [x / norm(col(3)) for x in col(3)]
fov_h = 2 * math.degrees(math.atan(1.0 / norm(col(0))))
yaw, pitch = math.degrees(math.atan2(fwd[0], fwd[2])), math.degrees(math.asin(fwd[1]))
print(f"frame {p.frame()}")
print(f"shot-pose {eye[0]:.3f},{eye[1]:.3f},{eye[2]:.3f},{yaw:.3f},{pitch:.3f},{fov_h:.3f}")

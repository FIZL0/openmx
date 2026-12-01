# B53 — the first frame of a ride is seated

2026-12-01. Task: `./kit plan B53`.

A ride's first ~10 frames drew the rider blending out of the bind pose: arms out, body low behind the seat.
The cause was the cross-fade starting from the unposed bind pose on the body's first restart. The fix
starts the fade from the seated pose instead, so the shell matches the original's first frame in the open.
Details in file 1.

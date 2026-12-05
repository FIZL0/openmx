# S510 — r53 truck searches asleep

2026-12-01. Task: `./kit plan S510`.

The plane lane's bounce now matches the original. The truck is searched every tick, asleep too, and
a car woken in the frame can sleep the same tick. The Sim parts from the original at row 386 now (was
359), 0.05 ft/s off on the truck's z speed. Cause not looked at.

2026-12-05: merged onto main again; the car search is `InPlane::search_with_wrecks`; split screen's planes flown together search the same way (S515 filed for split screen's awake-a-tick rule).

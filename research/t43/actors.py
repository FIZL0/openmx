#!/usr/bin/env python3
"""List the actors in a RAM image, and write a moment from the player's actor of a given type.

    python3 -B research/t43/actors.py RAM.bin                     list the actors
    python3 -B research/t43/actors.py RAM.bin --kind 2 -o OUT.txt write the moment (moment.py's keys)

research/shots/moment.py takes the vehicle as actor type 4. In T34's free09 states (B113's slot 43
line) the player's bike is actor type 2 (its +0x20 is the first player, its +0x1b0 the bike's place),
so this sets moment.py's vehicle type and runs it unchanged.
"""
import os
import sys

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "shots"))
import moment  # noqa: E402

argv = sys.argv[1:]
if "--kind" in argv:
    i = argv.index("--kind")
    moment.VEHICLE_TYPE = int(argv[i + 1])
    del argv[i : i + 2]
    sys.exit(moment.main(argv))

ram = moment.Ram(argv[0])
m = ram.u32(moment.GAME_MANAGER)
print("manager %08x" % m)
players = list(ram.walk(ram.u32(m + moment.PLAYER_MANAGER)))
print("players", ["%08x" % p for p in players])
for a in ram.walk(ram.u32(m + moment.ACTOR_MANAGER)):
    print(
        "actor %08x type %d player %08x pos %s"
        % (a, ram.u32(a), ram.u32(a + 0x20), [round(x, 1) for x in ram.vec3(a + 0x1B0)])
    )

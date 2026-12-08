"""K89: signed gap (port minus original, mean of r,g,b) per patch, from the numbers measured with
measure_free09.sh and research/b93/measure.sh. now = the port today, A = average loss, B = dither."""
orig = {
    'free09': dict(near_l=(73,71,57), near_r=(94,91,72), mid_r=(78,76,58), mid_l=(72,70,53), bank_l=(142,138,115)),
    'sx24': dict(dirt_mid_l=(86,63,44), dirt_mid_r=(84,62,44), dirt_near_l=(75,56,40), dirt_near_r=(81,60,43), dirt_far=(86,63,45)),
}
got = {
    'free09': {
        'now': dict(near_l=(80,78,63), near_r=(113,110,91), mid_r=(88,85,68), mid_l=(73,71,56), bank_l=(148,146,123)),
        'A': dict(near_l=(75,73,58), near_r=(108,105,86), mid_r=(83,80,63), mid_l=(68,66,51), bank_l=(143,141,118)),
        'B': dict(near_l=(76,74,59), near_r=(109,106,87), mid_r=(84,81,64), mid_l=(69,67,52), bank_l=(144,142,119)),
    },
    'sx24': {
        'now': dict(dirt_mid_l=(87,64,46), dirt_mid_r=(85,63,45), dirt_near_l=(81,60,43), dirt_near_r=(83,61,44), dirt_far=(87,64,46)),
        'A': dict(dirt_mid_l=(82,59,41), dirt_mid_r=(80,58,40), dirt_near_l=(76,55,38), dirt_near_r=(78,56,39), dirt_far=(82,59,41)),
        'B': dict(dirt_mid_l=(83,60,41), dirt_mid_r=(81,59,41), dirt_near_l=(77,56,39), dirt_near_r=(78,57,40), dirt_far=(83,60,42)),
    },
}
for track, o in orig.items():
    for opt, g in got[track].items():
        gaps = {p: round(sum(a - b for a, b in zip(g[p], o[p])) / 3, 1) for p in o}
        mean_abs = round(sum(abs(v) for v in gaps.values()) / len(gaps), 1)
        print(track, opt, gaps, 'mean |gap|', mean_abs)

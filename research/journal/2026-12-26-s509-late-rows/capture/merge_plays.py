#!/usr/bin/env python3
"""S509: one clean bones capture out of several plays of the same tape.

    merge_plays.py OUT.txt PLAY1.txt PLAY2.txt [PLAY3.txt ...]

`bones_watch.py` and `entry_watch.py` file a row under the frame counter they read. When the watcher is
slow the counter still reads f while the game has already run tick f+1: the row filed as f then holds
f+1's data, and the row filed as f+1 holds it again. `settle` cannot see it (two equal reads, counter
unmoved), so the file says "torn 0".

A tape plays the same every time, so a row is trusted by comparing plays: a row whose data is what any
play files under f+1 is late and is dropped, and of the rows left for f one must be in two plays or more,
byte for byte, and in more plays than any other (a row read in the middle of a tick differs from play to
play). In a wreck the bike moves at the very start of a tick, so a row can be late in `bike.node` alone:
where the plays part on it, a row that already has any play's f+1 node is dropped too. A frame with no such row is an error: play the tape again. A play that is not the others' ride is
left out. Nothing is invented; every row written
is one play's row, whole. A frame where every play agrees and the data is
also f+1's is the game standing still (or late in every play); those are listed.
Research, not product.
"""
import sys
from collections import Counter


def load(path):
    head, rows, cur = [], {}, None
    for line in open(path):
        if line.startswith('#'):
            if cur is None:
                head.append(line)
            continue
        if line.startswith('f '):
            cur = int(line[2:])
            rows[cur] = []
        else:
            rows[cur].append(line)
    return head, {f: ''.join(r) for f, r in rows.items()}


def moving(row):
    """The regions a tick rewrites whole, without `dt` and the pad (written at other points)."""
    return tuple(l for l in row.splitlines() if l.split(' ', 1)[0] in KEYS)


def node(row):
    return next(l for l in row.splitlines() if l.startswith('bike.node '))


def wrecked(row):
    """The bike's wreck reason, the first word of `bike.748`, is set."""
    return next(l for l in row.splitlines() if l.startswith('bike.748 '))[9:17] != '00000000'


KEYS = {'bike.node', 'req', 'joints'} | {f'node{j}' for j in range(22)}


def merge(out, paths):
    plays = [load(p) for p in paths]
    if any(p[0] != plays[0][0] for p in plays):
        sys.exit('the plays are not of one state and script: their headers differ')
    frames = sorted(set().union(*(p[1] for p in plays)))
    kept, still, bad = {}, [], []
    late, torn = [0] * len(plays), 0
    for f in frames:
        have = [(i, p[1][f]) for i, p in enumerate(plays) if f in p[1]]
        after = {moving(p[1][f + 1]) for p in plays if f + 1 in p[1]}
        good = [(i, r) for i, r in have if moving(r) not in after]
        if len({node(r) for _, r in good}) > 1:
            ahead = {node(p[1][f + 1]) for p in plays if f + 1 in p[1]}
            good = [(i, r) for i, r in good if node(r) not in ahead]
        if len({node(r) for _, r in good}) > 1 and any(wrecked(r) for _, r in good) \
                and any(f + 1 in p[1] and not wrecked(p[1][f + 1]) for p in plays):
            # The wreck's last tick: the put-back writes over the early node, so no play files it under
            # f+1. The tick's own node is the one a late read files under f-1; the early one never is.
            before = {node(p[1][f - 1]) for p in plays if f - 1 in p[1]}
            good = [(i, r) for i, r in good if node(r) in before] or good
        if not good:
            if len(have) > 1 and len({r for _, r in have}) == 1:
                still.append(f)
                kept[f] = have[0][1]
            else:
                bad.append((f, 'late in every play that has it'))
            continue
        for i, r in have:
            late[i] += (i, r) not in good
        votes = Counter(r for _, r in good).most_common(2)
        if votes[0][1] < 2 or (len(votes) > 1 and votes[1][1] == votes[0][1]):
            bad.append((f, f'{len(good)} rows on time, no two alike' if votes[0][1] < 2 else 'a tie'))
            continue
        torn += len(votes) > 1
        kept[f] = votes[0][0]
    # A play can part from the others (one did, of free06-down): its rows are another ride's, not to be
    # mixed in. On the same ride most rows are the kept one or, read late, the next kept one.
    for p, play in zip(paths, plays):
        same = [moving(r) in (moving(kept.get(f, '')), moving(kept.get(f + 1, ''))) for f, r in play[1].items()]
        if sum(same) < 0.6 * len(same):
            print(f'{p} left out, another ride: {sum(same)} of {len(same)} rows are the others\'')
            return merge(out, [q for q in paths if q != p])
    for p, n in zip(paths, late):
        print(f'{p}: {n} late rows')
    print(f'{len(kept)} of {len(frames)} frames, {frames[0]}..{frames[-1]}; standing still: {still}; frames with a mid-tick row outvoted: {torn}')
    for f, why in bad:
        print(f'frame {f}: {why}')
    if bad or len(kept) != frames[-1] - frames[0] + 1:
        sys.exit('not written: play the tape again and add the play')
    with open(out, 'w') as o:
        o.writelines(plays[0][0])
        for f in frames:
            o.write(f'f {f}\n{kept[f]}')
        o.write(f'# torn 0 gaps 0 merged {len(plays)}\n')
    print(f'wrote {out}')


if __name__ == '__main__':
    merge(sys.argv[1], sys.argv[2:])

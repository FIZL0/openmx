"""C49: every line of the old gpu.rs is in the new files, and what is new is only module glue.

Compares, ignoring indentation and `pub(super) `, from the worktree root.
"""
import collections
import glob
import subprocess

OLD = "crates/game-render/src/gpu.rs"
KEPT = {"scale", "timer", "parts", "sprite", "sprites", "ground_mesh", "glows", "shadows", "texture_frames"}


def norm(text):
    return collections.Counter(l.replace("pub(super) ", "").strip() for l in text.splitlines() if l.strip())


old = norm(subprocess.run(["git", "show", "main:" + OLD], capture_output=True, text=True, check=True).stdout)
new = collections.Counter()
for path in [OLD] + glob.glob("crates/game-render/src/gpu/**/*.rs", recursive=True):
    name = path.rsplit("/", 1)[1][:-3]
    if path != OLD and "/tests" not in path and name in KEPT:
        continue
    new += norm(open(path).read())

for title, diff in (("lost", old - new), ("added", new - old)):
    print(title)
    for line, n in sorted(diff.items()):
        print("  %3d %s" % (n, line))

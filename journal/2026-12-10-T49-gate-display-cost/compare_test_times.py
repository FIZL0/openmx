"""Sum each test binary's "finished in" seconds from two `cargo test` logs and print them side by side (T49).

    python3 compare_test_times.py bare.log display.log
"""
import re
import sys


def times(path):
    out, cur = {}, None
    for line in open(path, errors='replace'):
        m = re.match(r'\s*Running (\S+)', line) or re.match(r'\s*Doc-tests (\S+)', line)
        if m:
            cur = re.sub(r'-[0-9a-f]{16}$', '', m.group(1).split('/')[-1].strip('()'))
        m = re.search(r'test result: \w+\. (\d+) passed.*finished in ([\d.]+)s', line)
        if m and cur:
            out[cur] = out.get(cur, 0) + float(m.group(2))
    return out


a, b = times(sys.argv[1]), times(sys.argv[2])
rows = sorted(set(a) | set(b), key=lambda k: -(a.get(k, 0) + b.get(k, 0)))
print(f'{"binary":40} {"bare":>8} {"display":>8}')
for k in rows:
    print(f'{k:40} {a.get(k, 0):8.1f} {b.get(k, 0):8.1f}')
print(f'{"TOTAL":40} {sum(a.values()):8.1f} {sum(b.values()):8.1f}')

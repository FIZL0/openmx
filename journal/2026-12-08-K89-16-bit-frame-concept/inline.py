#!/usr/bin/env python3
"""K89: write page.html with its shots/ images inlined as data URIs, so it is one file.
usage: python3 -I inline.py page.html OUT.html"""
import base64, os, re, sys

src, out = sys.argv[1], sys.argv[2]
base = os.path.dirname(os.path.abspath(src))
html = open(src).read()


def data(m):
    path = os.path.join(base, m.group(1))
    kind = 'png' if path.endswith('.png') else 'jpeg'
    return 'src="data:image/%s;base64,%s"' % (kind, base64.b64encode(open(path, 'rb').read()).decode())


open(out, 'w').write(re.sub(r'src="(shots/[^"]+)"', data, html))

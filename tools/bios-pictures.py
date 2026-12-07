#!/usr/bin/env python3
"""bios-pictures.py OUT [BEFORE]: for a run of tools/bios-sweep.sh, each game's pictures with our BIOS
against the original's, at frames 300 and 900: how many dots the original draws (not its most common
colour), how many of ours differ, and a class: same, close (a tenth or less differs), differs, or
blank (the original draws under 600 dots at 900: a prompt that waits for keys, or nothing). With
BEFORE, the class there beside it, and the games whose class changed."""
import glob
import os
import sys
from collections import Counter

from PIL import Image


def classes(out):
    result = {}
    for f in sorted(glob.glob(os.path.join(out, 'original/pics/*-900.ppm'))):
        name = os.path.basename(f)[:-8]
        counts = []
        for frame in (300, 900):
            try:
                o = list(Image.open(f'{out}/original/pics/{name}-{frame}.ppm').convert('RGB').getdata())
                u = list(Image.open(f'{out}/ours/pics/{name}-{frame}.ppm').convert('RGB').getdata())
            except OSError:
                counts += [0, 1 << 20]
                continue
            background = Counter(o).most_common(1)[0][0]
            counts += [sum(1 for p in o if p != background), sum(1 for a, b in zip(o, u) if a != b)]
        d3, x3, d9, x9 = counts
        if d9 < 600:
            c = 'blank'
        elif x3 == 0 and x9 == 0:
            c = 'same'
        elif x3 <= max(d3, 600) * 0.1 and x9 <= d9 * 0.1:
            c = 'close'
        else:
            c = 'differs'
        result[name] = (c, x3, d3, x9, d9)
    return result


now = classes(sys.argv[1])
before = classes(sys.argv[2]) if len(sys.argv) > 2 else {}
for name, (c, x3, d3, x9, d9) in sorted(now.items(), key=lambda i: (i[1][0], i[0])):
    was = before.get(name, ('',))[0]
    mark = f"  (was {was})" if was and was != c else ""
    print(f"{c:8} {name:60} 300: {x3:6}/{d3:6}  900: {x9:6}/{d9:6}{mark}")
total = Counter(c for c, *_ in now.values())
line = ', '.join(f"{k} {total[k]}" for k in ('same', 'close', 'differs', 'blank'))
if before:
    old = Counter(c for c, *_ in before.values())
    line += '  (before: ' + ', '.join(f"{k} {old[k]}" for k in ('same', 'close', 'differs', 'blank')) + ')'
print(line)

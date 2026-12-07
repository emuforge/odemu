#!/usr/bin/env python3
"""taps-drift.py ORIGINAL OURS [--from FRAME] [--step N] [--calls]: where two `odemu-dev taps` runs
of the same game part, in what they do and in time.

Run the same game with the same --hold twice, once with --firmware and a dump of your own console
(docs/development.md) and once with ours, each to a file:

    odemu-dev taps GAME --frames 300 --hold "..." --firmware DUMP > original.txt
    odemu-dev taps GAME --frames 300 --hold "..." > ours.txt
    tools/taps-drift.py original.txt ours.txt

It goes through the writes, reads and port accesses of both in order (the lines that `taps` marks
with the time; its `#` lines about calls and registers are left out) and prints each place where
ours gets ahead or behind by more than --step cycles (2 by default) since the last place it printed,
with how far, and the first line where the two do something different. A line is 22.8 cycles of the
CPU on an NTSC console. --from starts the report at a frame, as the time before it is the same.

--calls instead times each call into the BIOS (from `# enter` to the next `# back`) on both sides,
lined up by the entries called, and prints for each entry how many calls, the original's
times in cycles and by how many ours differs: the routines to bring to the original's time.
"""
import re
import sys

CYCLES_PER_LINE = 22.8
LINES_PER_FRAME = 262
LINE = re.compile(r'(.*?) at +([0-9.]+) (?:pc \S+ )?f(\d+)(.*)')


def load(path):
    out = []
    for line in open(path):
        if line.startswith('#'):
            continue
        m = LINE.match(line.rstrip())
        if m:
            frame = int(m[3])
            out.append((m[1] + m[4], frame * LINES_PER_FRAME + float(m[2]), frame, float(m[2])))
    return out


ENTER = re.compile(r'# enter \$(\w+) .*? at +([0-9.]+) f(\d+)')
BACK = re.compile(r'# back at \$\w+ at +([0-9.]+) f(\d+)')


def calls(path):
    out, current = [], None
    for line in open(path):
        m = ENTER.match(line)
        if m:
            current = (m[1], int(m[3]) * LINES_PER_FRAME + float(m[2]))
            continue
        m = BACK.match(line)
        if m and current:
            out.append((current[0], int(m[2]) * LINES_PER_FRAME + float(m[1]) - current[1]))
            current = None
    return out


def timing(original_path, ours_path):
    from collections import defaultdict
    from difflib import SequenceMatcher
    entries = defaultdict(list)
    a, b = calls(original_path), calls(ours_path)
    # Line the two up by the entries called (an interrupt can come back to either instruction of
    # a waiting loop, so the lists are not the same call for call).
    matcher = SequenceMatcher(None, [e for e, _ in a], [e for e, _ in b], autojunk=False)
    for block in matcher.get_matching_blocks():
        for k in range(block.size):
            (entry, ta), (_, tb) = a[block.a + k], b[block.b + k]
            entries[entry].append((round(ta * CYCLES_PER_LINE), round((tb - ta) * CYCLES_PER_LINE)))
    for entry, seen in sorted(entries.items(), key=lambda e: -sum(d != 0 for _, d in e[1])):
        times = sorted({t for t, _ in seen})
        deltas = sorted({d for _, d in seen})
        off = sum(d != 0 for _, d in seen)
        print(f"${entry}: {len(seen)} calls, {off} not in the original's time; original "
              f"{','.join(map(str, times[:6]))}{'...' if len(times) > 6 else ''} cycles, "
              f"ours {','.join(f'{d:+d}' for d in deltas)}")
    return 0


def main():
    args = sys.argv[1:]
    start, step = 0, 2
    if '--from' in args:
        i = args.index('--from')
        start = int(args[i + 1])
        del args[i:i + 2]
    if '--step' in args:
        i = args.index('--step')
        step = int(args[i + 1])
        del args[i:i + 2]
    if '--calls' in args:
        args.remove('--calls')
        if len(args) == 2:
            return timing(args[0], args[1])
    if len(args) != 2:
        print(__doc__, file=sys.stderr)
        return 2
    original, ours = load(args[0]), load(args[1])
    last = None
    for i, (a, b) in enumerate(zip(original, ours)):
        if a[0] != b[0]:
            print(f"{i:7} f{a[2]:<4} line {a[3]:7.2f}  the two differ:")
            print(f"        original: {a[0]}")
            print(f"        ours:     {b[0]} (f{b[2]} line {b[3]:.2f})")
            return 1
        drift = round((b[1] - a[1]) * CYCLES_PER_LINE)
        if a[2] >= start and (last is None or abs(drift - last) > step):
            print(f"{i:7} f{a[2]:<4} line {a[3]:7.2f}  ours {drift:+5d} cycles  {a[0][:48]}")
            last = drift
    print(f"the same for {min(len(original), len(ours))} lines (original {len(original)}, "
          f"ours {len(ours)})")
    return 0


if __name__ == '__main__':
    sys.exit(main())

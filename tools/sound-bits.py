#!/usr/bin/env python3
"""sound-bits.py A.wav B.wav [N]: the sound of two runs of a test program as bits, from the first
rise, each at its own bit length (found from its edges), and where they first differ.

The 8244 plays one bit of its register at a time, so a test program's sound is a square wave
whose runs are whole bits. MAME's bit is 16 of its lines and ours 16 of ours, which are not the
same length (docs/hw/sound.md), so each file is read at its own."""
import sys
import wave
import struct


def load(path):
    w = wave.open(path)
    n, ch, rate = w.getnframes(), w.getnchannels(), w.getframerate()
    return struct.unpack('<%dh' % (n * ch), w.readframes(n))[::ch], rate


def bit_length(s, rate):
    """The shortest run between edges, refined by the mean of the runs near it."""
    th = max(s) / 2
    edges = [i for i in range(1, len(s)) if (s[i - 1] > th) != (s[i] > th)]
    runs = [b - a for a, b in zip(edges, edges[1:])]
    short = min(runs)
    total = sum(r for r in runs)
    bits = sum(round(r / short) for r in runs)
    return total / bits


def bits(path, n):
    s, rate = load(path)
    if max(s) <= 0:
        return 'silent', 0
    th = max(s) / 2
    first = next(i for i in range(len(s)) if s[i] > th)
    length = bit_length(s, rate)
    out = []
    for k in range(n):
        i = int(first + length * (k + 0.5))
        if i >= len(s):
            break
        out.append('1' if s[i] > th else '0')
    return ''.join(out), length / rate * 1e6


a, la = bits(sys.argv[1], int(sys.argv[3]) if len(sys.argv) > 3 else 1500)
b, lb = bits(sys.argv[2], int(sys.argv[3]) if len(sys.argv) > 3 else 1500)
print(f"bit: {la:.2f} us and {lb:.2f} us")
k = next((i for i in range(min(len(a), len(b))) if a[i] != b[i]), None)
if k is None and len(a) == len(b):
    print(f"the same for all {len(a)} bits")
else:
    k = k if k is not None else min(len(a), len(b))
    print(f"the same for {k} bits, then:\n  {a[k:k + 60]}\n  {b[k:k + 60]}")

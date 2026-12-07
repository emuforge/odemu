#!/usr/bin/env python3
"""sound-area.py SOUNDS TUNES [--check]: the BIOS's page of sounds and tunes ($300-$3FF), as
assembly for crates/odemu-core/src/bios/bios.s, from what was heard.

SOUNDS is `odemu-dev notes GAME --vary R2 --values ...` (the note routine $04B, with each place
that games pass), and TUNES `odemu-dev notes GAME --only 044 --vary R4 --values ...` (the tune
step, at each place of a tune that games reach), both with --firmware and a dump of your own
console (docs/development.md). docs/hw/bios.md says how they were made. As run:

    odemu-dev notes "Alpine Skiing (USA, Europe).zip" --frames 1500 --vary R2 --firmware DUMP \
        --hold "100-110:1;300-500:right;520-700:left;400-410:fire;600-610:fire;800-900:up;900-1000:down;1000-1010:fire" \
        --values (the 113 places that games pass to $04B, from odemu-dev bios over the library) > sounds.txt
    odemu-dev notes "Super Cobra (Europe).zip" --only 044 --frames 300 --vary R4 --firmware DUMP \
        --values (the 46 places of tunes that games reach at $044) > tunes.txt
    tools/sound-area.py sounds.txt tunes.txt

A place's sound is four bytes from the place on: $A7, $A8, $A9 and $AA. What a listener cannot
hear is left out: $A7 of a noise (only the low 16 bits are played), what a silent place holds
but its $AA, and the low four bits of a tune's end. Bit 6 of $AA, which does nothing to the sound,
comes from bank 0's R2, which the routine leaves holding what $AA got. A tune's command is
one byte, with a second for the place of a sound or the value of $AA:

    0x         the tune ends
    1x  place  the tune goes on at the place
    2x         a rest of x & $1F frames: $AA = 0
    4x  value  $AA = value, for x & $3F frames
    8x  place  the sound at the place, for x & $7F frames

The places overlap: a game may take a sound from the middle of a tune. Every byte must agree
with every place that it is heard in, and the script stops if two do not. --check only says so.
"""
import re
import sys

# Our entries in page 3: their code takes these bytes, and the sounds of the places that
# overlap them are not the same (docs/hw/bios.md).
CODE = set(range(0x7F, 0x91)) | {0xB1, 0xB2, 0xCF, 0xD0, 0xDD, 0xDE, 0xEA, 0xEB}

value = {}   # offset -> (bits, mask)
why = {}     # offset -> the places that it is heard in
starts = {}  # offset -> comments for the places and commands that begin there
errors = []


def put(offset, byte, mask, source):
    offset &= 0xFF
    old, old_mask = value.get(offset, (0, 0))
    if (old ^ byte) & old_mask & mask:
        errors.append(f"${offset:02X}: {why[offset]} and {source} disagree")
        return
    value[offset] = ((old & old_mask) | (byte & mask & ~old_mask), old_mask | mask)
    why.setdefault(offset, []).append(source)


LINE = re.compile(r'([0-9A-F]{2}): (.*?)\s+= ([0-9A-F]{2}) ([0-9A-F]{2}) ([0-9A-F]{2}) ([0-9A-F]{2})'
                  r'\s+R3=(\w\w) R4=(\w\w) \$3F=(\w\w) wrote (\w*)(?:.*R2=(\w\w))?')

sounds = {}
for line in open(sys.argv[1]):
    m = LINE.match(line)
    if not m:
        continue
    place, heard = int(m[1], 16), m[2]
    aa, a7, a8, a9 = (int(m[i], 16) for i in (3, 4, 5, 6))
    starts.setdefault(place, []).append(f"sound ${place:02X}: {heard.strip()}")
    # After the call, bank 0's R2 holds what $AA got, bit 6 too (seen: the original leaves it so).
    if m[11]:
        put(place + 3, int(m[11], 16), 0xFF, f"sound ${place:02X} (R2)")
    if heard.startswith('silent'):
        continue
    if heard.startswith('tone'):
        put(place, a7, 0xFF, f"sound ${place:02X}")
        sounds.setdefault((aa, a7, a8, a9), place)
    put(place + 1, a8, 0xFF, f"sound ${place:02X}")
    put(place + 2, a9, 0xFF, f"sound ${place:02X}")
    put(place + 3, aa, 0xBF, f"sound ${place:02X}")

for line in open(sys.argv[2]):
    m = LINE.match(line)
    if not m:
        continue
    place, heard = int(m[1], 16), m[2]
    aa, a7, a8, a9 = (int(m[i], 16) for i in (3, 4, 5, 6))
    frames, after, flags, wrote = int(m[7], 16), int(m[8], 16), int(m[9], 16), m[10]
    step = (after - place) & 0xFF
    source = f"tune ${place:02X}"
    if flags & 0x40 == 0:
        put(place, 0x00, 0xF0, source)
        starts.setdefault(place, []).append("tune: end")
    elif wrote == 'A789A':
        from_place = sounds.get((aa, a7, a8, a9))
        if from_place is None:
            errors.append(f"{source} plays a sound that no place has: {aa:02X} {a7:02X} {a8:02X} {a9:02X}")
            continue
        put(place, 0x80 | frames, 0xFF, source)
        put(place + 1, from_place, 0xFF, source)
        starts.setdefault(place, []).append(f"tune: sound ${from_place:02X} for {frames} frames")
    elif step == 2:
        put(place, 0x40 | frames, 0xFF, source)
        put(place + 1, int(m[11], 16) if m[11] else aa, 0xFF if m[11] else 0xBF, source)
        starts.setdefault(place, []).append(f"tune: $AA = ${aa:02X} for {frames} frames")
    elif step == 1:
        put(place, 0x20 | frames, 0xFF, source)
        starts.setdefault(place, []).append(f"tune: rest for {frames} frames")
    else:
        errors.append(f"{source}: not understood: {line.strip()}")

if errors:
    print('\n'.join(errors), file=sys.stderr)
    sys.exit(1)
if '--check' in sys.argv:
    print(f"{len(value)} bytes heard, no place disagrees")
    sys.exit(0)

print("; ---- $300-$3FF: the sounds and tunes, from tools/sound-area.py (docs/hw/bios.md). A sound is")
print("; four bytes, $A7 $A8 $A9 $AA, from its place on; a tune is commands, from its place on.")
offset = 0
while offset < 256:
    if offset in CODE:
        offset += 1
        continue
    print(f"        org ${0x300 + offset:03X}")
    while offset < 256 and offset not in CODE:
        byte = value.get(offset, (0, 0))[0]
        notes = '; '.join(starts.get(offset, []))
        print(f"        db ${byte:02X}" + (f"     ; ${offset:02X} {notes}" if notes else ""))
        offset += 1

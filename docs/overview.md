# Magnavox Odyssey 2 and Philips Videopac games

odemu plays games for the Magnavox Odyssey 2 (NTSC) and Philips Videopac G7000 (PAL) from `.bin`,
`.rom`, or `.zip` cartridge files. **No BIOS dump is needed:** odemu includes our own built-in
8048 BIOS replacement and 64-character ROM, so a game file is all you need. See
[Status](status.md) and [How it was made](how-it-was-made.md).

## Where it comes from

odemu is **our own implementation, written from public documentation and hardware measurements**,
rather than ported from another emulator. It rests on **Dan Boris**'s *Odyssey 2 Technical Specs*
(v1.1), **Intel**'s *MCS-48 User's Manual* (for forge's `forge-mcs48` CPU crate), and closed-box
measurements of our own test programs (`tools/probe/`) against 8244 and 8245 behavior.
[The credits](../ATTRIBUTION.md) list every source, with our thanks.

## What we added

- **Built-in Odyssey 2 BIOS replacement (no BIOS needed):** covers game select, character and
  sound routines, tunes, V-blank update queue, clock, keyboard, and joysticks, written from
  cartridge-boundary observations rather than a disassembly ([The BIOS](hw/bios.md)).
- **Beam-accurate Intel 8244 and 8245 video and sound:** grid, dots, box fill, characters, quads,
  sprites, mid-frame register writes, display-bit write blocking, collisions, active-low `P1.7`
  luminance control, and 3x-per-scanline audio sampling on both NTSC and PAL
  ([The video chip](hw/vdc.md), [Sound](hw/sound.md)).
- **Banked and XROM cartridges with automatic region selection:** 2 KB, 4 KB, and 8 KB banked
  cartridges plus Philips Videopac 4 KB XROM layouts, with automatic NTSC/PAL selection from
  filename tags and XROM structure ([Cartridges](hw/cartridges.md)).
- **Reusable Intel 8048 CPU crate (`forge-mcs48`):** shared in `forge` alongside a full 48-key
  host keyboard mapping, `L2`-held on-screen virtual membrane keyboard, live controller swap,
  phosphor frame-mix flicker reduction, and overscan crop ([Using odemu](using.md)).
- **Fast, bit-exact core:** lazy scanline rasterization, O(1) interrupt prediction, and
  division-free VDC timing cut headless frame times by 73.8% (3.81x geometric mean speedup across
  12 NTSC titles on an AMD Ryzen 9 5950X, verified bit-identical across NTSC and PAL frames and
  savestate reloads; headless numbers exclude window and audio backend overhead)
  ([Performance](performance.md)).
- **Cross-platform builds and cores:** standalone apps for Linux (x86-64/arm64, glibc/musl),
  universal macOS, Windows x86-64, Android arm64, and iOS arm64; dual-export libretro + `forge-c`
  core libraries; zero-import WebAssembly (`wasm32`); plus `odemu-lab` and `odemu-dev`
  ([Releasing](releasing.md)).

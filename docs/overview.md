# Magnavox Odyssey 2 and Philips Videopac games

odemu plays games for the Magnavox Odyssey 2 (NTSC) and Philips Videopac G7000 (PAL), from `.bin`,
`.rom`, or `.zip` files. It includes its own BIOS, so no console BIOS dump is needed — a
game file is all you need. [Status](status.md) says how far along it is.

## Where it comes from

odemu is **our own implementation, written from public documentation and hardware measurements**,
and not a port of another emulator. It rests on **Dan Boris**'s *Odyssey 2 Technical Specs* (v1.1),
**Intel**'s *MCS-48 User's Manual* (for forge's `forge-mcs48` CPU crate), and closed-box
measurements of our own test programs against MAME's 8244 and 8245 behaviour. [The
credits](../ATTRIBUTION.md) name every source, and [How it was made](how-it-was-made.md) explains
the process.

## What we added

- **Our own BIOS, built in:** the Odyssey 2 and Videopac rely on a 1 KB internal ROM inside the
  8048. odemu ships its own implementation — covering game select, the character and sound
  routines, tunes, update queue, clock, keyboard, and joysticks — written from cartridge-boundary
  observations rather than a disassembly ([the BIOS](hw/bios.md)).
- **Line-accurate Intel 8244 and 8245 video and sound:** grid, characters, quads, sprites,
  mid-frame register writes, display-bit write blocking, collisions, active-low luminance control,
  and sub-scanline audio sampling on both NTSC and PAL ([the video chip](hw/vdc.md),
  [sound](hw/sound.md)).
- **Banked and XROM cartridges with automatic region selection:** 2 KB, 4 KB, and 8 KB banked
  cartridges plus Philips Videopac 4 KB XROM layouts, with automatic NTSC/PAL selection in the
  app from filename region tags and XROM detection ([cartridges](hw/cartridges.md)).
- **Reusable 8048 CPU core:** the Intel 8048 lives in forge's `forge-mcs48` crate so other
  emulators can share it.

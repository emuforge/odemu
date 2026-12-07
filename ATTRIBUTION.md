# Attribution

**odemu is our own implementation, written from public documentation and hardware measurements,**
and not a port of another emulator. This code is MPL-2.0 (`COPYING`). It is not called a clean
room: AI agents wrote it with a person, and what they learned in their training cannot be ruled
out. The way it is made is in
[the harness](https://github.com/emuforge/harness/blob/main/guides/from-scratch.md), and how its
BIOS is made is in [the firmware guide](https://github.com/emuforge/harness/blob/main/guides/firmware.md).

It rests on the research of others. They have no part in odemu: please report its problems here,
and not to them.

## Not used

- The source code of any other Odyssey², Philips Videopac, Intel 8048, or Intel 8244/8245
  emulator, in any language, HDL too.
- Confidential manuals or development kits, and documents of unstated origin that look like them.
- Any disassembly, listing, or bytes of the Odyssey² or Videopac BIOS ROM. odemu includes its own
  BIOS (`crates/odemu-core/src/bios/`), written from scratch.

## Documents and measurements

- **Dan Boris**, *Odyssey 2 Technical Specs* (v1.1): the 8244/8245 register map, memory map, Port 1
  and Port 2 decoding, cartridge wiring, keyboard matrix, joystick bits, and colour names.
- **Intel**, *MCS-48 Family of Single Chip Microcomputers User's Manual*: the 8048 instruction set,
  register banks, timer/counter, ports, and interrupts, used for forge's `forge-mcs48` crate.
- **MAME**, used only as a closed box (its source code was never read) to run our own small test
  programs (`tools/probe/`) and compare their output pictures and audio waveforms for 8244/8245
  geometry, timing, status flags, collisions, luminance, and sound behaviour.
- **A developer's own Magnavox Odyssey² BIOS dump**, used only as a closed box watched at the
  cartridge boundary through `forge-firmware` (`odemu-dev compare`, `notes`, `taps`) to verify
  our own BIOS routines, without reading or shipping any of its bytes.

## In the app

The app is forge's ([forge-app](https://github.com/emuforge/forge)), with what it is built from:

- The menu's font is from `font8x8` by Daniel Hepper, in the public domain.
- **The `pulseaudio` crate** by Colin Marc, MIT, makes and reads the messages for PulseAudio and
  PipeWire, in forge's sound on Linux: <https://github.com/colinmarc/pulseaudio-rs>.
- The gamepad mappings that `gilrs` has are from the SDL game controller database.
- This software is based in part on the work of the Independent JPEG Group (through the
  `jpeg-encoder` crate, which writes screenshots).
- `sha1_smol` by Armin Ronacher (BSD-3-Clause) makes the SHA-1 that names a cartridge.

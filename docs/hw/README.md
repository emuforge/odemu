# The hardware

How the Magnavox Odyssey 2 and Philips Videopac G7000 hardware, cartridge formats, and built-in
BIOS replacement work, and how odemu emulates them in pure Rust. Each page documents its register
and memory maps, step-by-step walkthroughs, sources, and known gaps or guesses.
[Architecture](../architecture.md) explains how the parts run together.

## Hardware map

```text
  +-------------------------------------------------------------------+
  |  Intel 8048 MCU (358 kHz NTSC / 394 kHz PAL)                      |
  |  Internal 1 KB BIOS ($000-$3FF) + 64 B Internal RAM               |
  |  [forge-mcs48 / memory.md / bios.md]                              |
  +-----+------------------+-------------------+-------------------+--+
        |                  |                   |                   |
  +-----+--------+   +-----+--------+   +------+-------+    +------+-------+
  | Intel 8244 / |   | External RAM |   | Cartridges   |    | Keyboard 6x8 |
  | 8245 VDC     |   | 128 B $00-$7F|   | $400-$FFF    |    | (74LS148) &  |
  | Video + Sound|   | (P1.4 = 0)   |   | 2/4/8 KB or  |    | 2x Joysticks |
  | [vdc, sound] |   | + Copy P1.6  |   | 4 KB XROM    |    | [input.md]   |
  +--------------+   +--------------+   | [cartridges] |    +--------------+
                                        +--------------+
```

## Subsystems

- **[CPU, memory, and ports](memory.md):** Intel 8048 program memory, 64 B internal RAM, Port 1
  bus decoding, 128 B external RAM (`$00..$7F`), and `P1.6` copy mode.
- **[The video chip (8244/8245)](vdc.md):** `360x243` beam-accurate rendering, geometry and
  timing, full `$00..$FF` register map, write blocking, collisions, luminance, and palette.
- **[Sound](sound.md):** 24-bit shift register, 16-bit LFSR noise, continuous shifting across
  `$AA.7` toggles, and 3x-per-scanline sampling.
- **[Cartridges](cartridges.md):** 2 KB / 4 KB / 8 KB banked boards, Philips Videopac 4 KB XROM,
  and automatic NTSC/PAL region detection.
- **[Keyboard and joysticks](input.md):** 6x8 membrane keyboard matrix with 74LS148 encoder,
  dual 4-way fire-button joysticks, and host/virtual keyboard controls.
- **[The BIOS](bios.md):** odemu's built-in 8048 BIOS replacement, routine table, sound/tune
  generation, and boundary observations.

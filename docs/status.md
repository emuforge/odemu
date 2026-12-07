# Status

What works today, and what does not. [Roadmap](../ROADMAP.md) says what comes next. What games do
on odemu is in [its compatibility database](https://emuforge.org/emulators/odemu/compatibility/),
and not here.

## The console

| Part | State |
|---|---|
| 8048 CPU | Implemented in forge's `forge-mcs48`: all instructions, register banks, timer/counter on `T1`, external `/INT`, and ports ([memory and ports](hw/memory.md)) |
| Video chip (8244 / 8245) | Grid, dots, box fill, 12 single characters, 4 quads, 4 sprites (with shift and double size), our own 64-character ROM, mid-frame register changes, write blocking while display bits are on, character/quad Y bit-0 masking, `$A2` collisions, level-sensitive V-blank `/INT`, active-high H-blank on `$A1.0` and `T1`, and `P1.7` luminance ([the video chip](hw/vdc.md)) |
| Sound | 24-bit shift register, slow and fast rates, 16-level volume, 16-bit LFSR noise, 24-bit service flag/IRQ, live output across `$AA.7` toggles, sampled 3 times per scanline (~47.2 kHz NTSC / ~46.7 kHz PAL) ([sound](hw/sound.md)) |
| Memory and cartridges | 128 B external RAM (`$00–$7F`), copy mode (`P1.6`), 2 KB / 4 KB / 8 KB banked ROMs, and Philips Videopac 4 KB XROM (`$400–$FFF` code + `$000–$3FF` external data) ([cartridges](hw/cartridges.md)) |
| Keyboard and joysticks | 6×8 keyboard matrix with 74LS148 inverted column encoding, plus two 4-way fire-button joysticks on `INS A,BUS` ([input](hw/input.md)) |
| Regions | NTSC (8244, 263 lines, 455 ticks/line) and PAL (8245, 313 lines, 456 ticks/line) |
| Our BIOS | Built-in replacement in `crates/odemu-core/src/bios/`: game select, tunes and sound table, V-blank update queue, clock, keyboard and joystick routines, character helper, and clears ([the BIOS](hw/bios.md)). No original BIOS dump is needed |
| Add-ons | *The Voice* speech module, the C7010 Chess module, and Videopac+ G7400 extended graphics are not emulated |
| Savestates | Full console state in forge's `forge-state` (`ODCO` v1, `BUS ` v2, `8244` v3), with versioned migration |

## The app

The standalone app is forge's `forge-app` with odemu's core: window, fullscreen, sound, gamepads,
keyboard, menu overlay, ten savestate slots, fast forward, screenshots, and button mapping are
forge's ([cores and front ends](https://github.com/emuforge/harness/blob/main/guides/frontends.md)).
It opens `.bin`, `.rom`, and `.zip` files. Its **Region** setting (`Auto`, `NTSC (Odyssey 2)`,
`PAL (Videopac)`) takes effect at reset; `Auto` picks PAL or NTSC from filename region tags and
falls back to PAL for 4 KB XROM cartridges and NTSC otherwise. While player 2 holds nothing, player
1's stick drives both sticks, since Odyssey 2 games vary in which port single-player mode reads.

- `apps/odemu-libretro` provides the libretro core through forge's adapter.
- `apps/odemu-lab` provides the compatibility lab (`list`, `steady`, `sweep`, `pack`).
- The desktop app has not yet had a full scripted UI run ([how](https://github.com/emuforge/harness/blob/main/guides/playbooks/test-app.md)),
  and the libretro core has not yet been tested inside a third-party libretro front end.

## Commandments not kept yet

[What every core has to have](https://github.com/emuforge/harness/blob/main/guides/commandments.md),
and what is missing here. Take a row out when a test shows that it is kept.

| | Missing |
|---|---|
| 1, 2 | the C API is not built yet; `--core` and the libretro core have not been tried in an external front end |
| 3 | *The Voice*, the C7010 Chess module, and Videopac+ G7400 hardware are not emulated, and some rarely called BIOS routines or exact cycle timings remain to be refined |
| 4 | button mapping is forge-app's and has not been checked end-to-end on a gamepad |
| 5 | rewind, which forge does not have yet |
| 6 | a test does not yet snapshot the exact serialized byte layout of every savestate section version |
| 7 | determinism is checked by `odemu-lab steady` on real games, but not yet enforced as a unit test in CI |
| 8 | no automated speed standard or movie benchmark yet |
| 9 | compatibility results have not yet been published to `odemu-compatibility`, and no release binary has been published yet |

## Known gaps and guesses

Each guess is marked in the code with what it rests on.

- **Add-on hardware:** writes to external RAM addresses `$80–$FF` (where *The Voice* sits when
  attached) are ignored, and reads return `$FF`.
- **Palette:** the 16 RGB values (`crates/odemu-core/src/palette.rs`) use `$AA` for active channels
  and `+$55` for bright, matching Dan Boris's colour names rather than measured composite voltages.
- **Aspect ratio:** the standalone app reports `WIDTH / HEIGHT` (`360 / 243`, roughly 1.48:1) as an
  approximate television pixel aspect ratio.
- **Sprite priority and power-on state:** sprite 0 drawn over sprites 1–3, initial external RAM fill
  (`0x00` by default), and initial 8244 registers (`0x00`) are guesses.
- **Sound edge cases:** switching from noise back to tone leaves the top 8 shift-register bits as
  they were, and the 24-bit service flag is latched even while `$A0.2` is clear ([sound](hw/sound.md#what-is-not-known)).
- **BIOS:** games that read raw bytes out of `$000–$3FF` as data see our BIOS rather than the
  original ROM, and a few routines take 2 cycles longer than the original because of the jump into
  our second BIOS bank ([the BIOS](hw/bios.md)).

# Status

What is implemented today and what is not. [Roadmap](../ROADMAP.md) describes upcoming work.
Per-game test results belong strictly in the
[compatibility database](https://emuforge.org/emulators/odemu/compatibility/), never here.

## The console

| Subsystem | Crate | State |
|---|---|---|
| Intel 8048 CPU | `forge-mcs48` | Implemented: all MCS-48 instructions, register banks, timer/counter on `T1`, external level-sensitive `/INT`, and Port 1/2/BUS I/O ([CPU, memory, and ports](hw/memory.md)) |
| Video chip (8244 / 8245) | `crates/odemu-core` | Implemented: grid, dots, box fill, 12 single characters, 4 quads, 4 sprites (shift and double size), original 64-character ROM, mid-frame register writes, display-bit write blocking, character/quad Y bit-0 masking, `$A2` collisions, level-sensitive V-blank `/INT`, active-high H-blank on `$A1.0` and `T1`, and `P1.7` active-low luminance ([The video chip](hw/vdc.md)) |
| Sound (8244 / 8245) | `crates/odemu-core` | Implemented: 24-bit shift register, slow (16 lines/bit) and fast (4 lines/bit) rates, 16-level linear volume, 16-bit LFSR noise, 24-bit service flag/IRQ, live output across `$AA.7` toggles, sampled 3x per scanline (~47.2 kHz NTSC / ~46.7 kHz PAL) ([Sound](hw/sound.md)) |
| Memory and cartridges | `crates/odemu-core` | Implemented: 128 B external RAM (`$00..$7F`), copy mode (`P1.6`), 2 KB / 4 KB / 8 KB banked ROMs, and Philips Videopac 4 KB XROM (`$400..$FFF` code + `$000..$3FF` external data) ([Cartridges](hw/cartridges.md)) |
| Keyboard and joysticks | `crates/odemu-core` | Implemented: 6x8 membrane keyboard matrix with 74LS148 inverted column encoding, plus two 4-way single-button joysticks on `INS A,BUS` ([Keyboard and joysticks](hw/input.md)) |
| Regions | `crates/odemu-core` | Implemented: NTSC (8244, 263 lines, 455 ticks/line, ~59.83 Hz) and PAL (8245, 313 lines, 456 ticks/line, ~49.70 Hz) |
| Built-in BIOS | `crates/odemu-core` | Implemented (`src/bios/`): game select, tunes and sound table, V-blank update queue, clock, keyboard and joystick routines, character helpers, and clears ([The BIOS](hw/bios.md)). No original BIOS dump is needed |
| Add-ons | None yet | *The Voice* speech module (SP0256-019), C7010 Chess module, and Videopac+ G7400 extended graphics (EF9340/EF9341) are not emulated |
| Savestates | `crates/odemu-core` | Implemented: full console state in `forge-state` (`ODCO` v1, `MC48` v1, `BUS ` v2, `8244` v3) with backward-compatible migration ([Savestates](savestates.md)) |

## The app

| App | Crate | State |
|---|---|---|
| Standalone app | `apps/odemu` | Implemented on `forge-app`: Linux (x86-64/arm64, glibc/musl), universal macOS, Windows x86-64, Android arm64, iOS arm64; automatic NTSC/PAL detection, single-player dual-stick routing + live P1/P2 swap, 48-key keyboard + `L2`-held `"O2 KEYBOARD"` overlay, 10 savestate slots, fast forward, default-built extras (`phosphor`, `overscan`, `keypad`) |
| Libretro and `forge-c` core | `apps/odemu-libretro` | Implemented: dual-export dynamic library (`retro_*` + `forge-c` C ABI `emuforge_*`) with bundled Odyssey 2 controller SVG/layout assets |
| WebAssembly core | `apps/odemu-wasm` | Implemented: zero-import `wasm32-unknown-unknown` core via `forge-wasm` |
| Compatibility lab | `apps/odemu-lab` | Implemented on `forge-sweep`: `list`, `steady`, `sweep`, and `pack` |
| Developer CLI | `apps/odemu-dev` | Implemented: `run`, `shot`, `wav`, `bios`, `taps`, `vblanks`, `handoff`, `notes`, `regs`, `charset`, plus opt-in `--features firmware` (`compare`, `--firmware`) |

## Commandments not kept yet

Against [emuforge's ten commandments](https://github.com/emuforge/harness/blob/main/guides/commandments.md):

| | Missing |
|---|---|
| 1. The interface | Settings and controller mappings live in `apps/odemu/src/lib.rs` over `odemu-core`; `Region` applies on reset |
| 2. One binary | Standalone binaries and dual-export libretro/`forge-c` libraries are packaged separately by forge's release scripts |
| 3. Hardware completeness | *The Voice*, C7010 Chess module, and Videopac+ G7400 hardware are not emulated yet, and a few rarely called BIOS routines or exact cycle timings remain to be refined |
| 4. Controls | End-to-end physical gamepad remapping and scripted UI app tests have not yet been run |
| 5. The base | Rewind is not yet implemented in `forge-app` |
| 6. Savestates | A unit test does not yet snapshot the exact serialized byte layout (`shape_hash`) of every section version |
| 8. Standard build and speed | No automated CI speed benchmark or movie benchmark gate yet |
| 9. Tested in every mode | CI has no ROM files, so `odemu-lab`, `--core`, and libretro/Wasm gameplay checks run locally rather than in CI |

## Known gaps and guesses

Each guess is marked in the code with what it rests on:

- **Add-on hardware:** writes to external RAM addresses `$80..$FF` (where *The Voice* sits when
  attached) are ignored and reads return `$FF`.
- **Palette voltages:** the 16 RGB entries (`crates/odemu-core/src/palette.rs`) use `$AA` for
  active channels and `+$55` for bright, matching Dan Boris's color names rather than measured
  analog composite voltages.
- **Aspect ratio:** the standalone app reports `WIDTH / HEIGHT` (`360 / 243`, ~1.48:1) as an
  approximate television display aspect ratio.
- **Sprite priority and power-on state:** sprite 0 drawn over sprites 1..3, initial external RAM
  fill (`0x00` by default), and initial 8244 registers (`0x00`) are guesses.
- **Sound edge cases:** switching from noise mode back to tone leaves the top 8 shift-register
  bits unchanged, and the 24-bit service flag latches even while `$A0.2` is clear
  ([Sound](hw/sound.md#what-is-not-known)).
- **BIOS differences:** games that read raw bytes out of `$000..$3FF` as data see our BIOS rather
  than the original ROM, and a few routines take 2 cycles longer due to jumping into our second
  internal BIOS bank ([The BIOS](hw/bios.md)).

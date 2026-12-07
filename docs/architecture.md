# Architecture

How odemu is put together, and how its parts run and talk to each other. [The hardware](hw/README.md)
has a page for each part of the console.

## The parts

| Crate | What it is |
|---|---|
| `forge-mcs48` | The Intel 8048 microcontroller in forge: instructions, register banks, timer/counter, ports, and `/INT`. Knows no console. |
| `crates/odemu-core` | The Odyssey 2 / Videopac console: bus decoding (`bus.rs`), cartridges (`cartridge.rs`), Intel 8244/8245 video (`vdc.rs`, `charset.rs`, `palette.rs`), sound (`sound.rs`), keyboard and joysticks (`input.rs`), and our built-in BIOS (`src/bios/`). |
| `apps/odemu` | The standalone desktop and Android app (`forge-app`), region auto-detection, dual-stick single-player routing, and the `CORE` export for multi-core front ends. |
| `apps/odemu-libretro` | The libretro core: forge's `forge_libretro::export!` wrapper over `odemu::CORE`. |
| `apps/odemu-lab` | The headless compatibility lab (`list`, `steady`, `sweep`, `pack`) backed by `forge-sweep`. |
| `apps/odemu-dev` | Developer inspection and BIOS-comparison tools (`bios`, `compare`, `notes`, `taps`, `probe`). |

`odemu-core` has no window, audio device, wall clock, randomness, or file I/O. Given the same
cartridge, `Settings`, and per-frame `Input`, it produces identical pixels, audio, and savestates
on every host.

## Time

Time is measured in **8244/8245 ticks** (`u64` from power-on). The CPU advances in whole 8048
machine cycles, and the bus multiplies CPU cycles by the region's ticks-per-cycle ratio when
catching the video/sound chip up:

| Quantity | NTSC (8244) | PAL (8245) |
|---|---|---|
| CPU crystal / machine cycle | 5.3693175 MHz / 15 ≈ 357,954.5 Hz | 5.9114917 MHz / 15 ≈ 394,099.4 Hz |
| VDC ticks per CPU cycle | 20 | 18 |
| VDC ticks per scanline | 455 (227.5 colour-carrier cycles) | 456 |
| Scanlines per frame | 263 (243 visible + 20 V-blank) | 313 (243 visible + 70 V-blank) |
| Scanline rate | ≈ 15,734.26 Hz | ≈ 15,556.56 Hz |
| Frame rate | ≈ 59.83 Hz | ≈ 49.70 Hz |
| Audio sample rate (3 samples/line) | ≈ 47,202.8 Hz | ≈ 46,669.7 Hz |

## A frame

`Console::run_frame` advances from the current CPU cycle to the start of the next V-blank (line
`243`, right after the last visible row `242` finishes):

1. Clears the previous frame's sound buffer and latches the `Input` (joysticks and keyboard matrix)
   for this frame.
2. Computes the CPU cycle at which `Vdc::next_frame_end()` falls (`vblank_tick.div_ceil(ticks)`).
3. Runs `forge_mcs48::Cpu::run` instruction by instruction up to that cycle. Every bus access that
   can observe or affect the 8244/8245 catches the VDC up to that exact CPU cycle first.
4. Catches the VDC up to the CPU's ending cycle and calls `Vdc::take_frame()`.
5. Returns control to the front end, which reads `Console::picture()` (360 × 243 colour indices)
   and `Console::sound()` (mono 16-bit PCM; `apps/odemu` duplicates each sample into interleaved
   stereo for `forge-app`).

## How the parts talk

**The 8048 leads, and the 8244/8245 runs lazily behind it.** Every interaction goes through `Bus`
(`crates/odemu-core/src/bus.rs`):

| Between | Where they meet | What passes |
|---|---|---|
| 8048 and BIOS | Program fetch `$000–$3FF` (`MOVP`/`MOVP3` too) | Internal 1 KB BIOS ROM (and our BIOS's private bank 1 via `MOVD P4/P5,A`) |
| 8048 and cartridge | Program fetch `$400–$FFF`, `P1.0–P1.1`; XROM data via `MOVX` + `P2.0–P2.1` | 2 KB / 4 KB / 8 KB banked ROM, or 4 KB XROM linear code + 1 KB external data ([cartridges](hw/cartridges.md)) |
| 8048 and external RAM | `MOVX` when `P1.4 = 0` (`P1.3 = 1` or copy mode `P1.6 = 1`) | 128 B RAM at `$00–$7F`; `$80–$FF` reads `$FF` ([memory and ports](hw/memory.md)) |
| 8048 and 8244/8245 | `MOVX` when `P1.3 = 0`; `P1.7` luminance; `/INT`; `T1` | Video/sound registers (`$00–$FF`), status (`$A1`), collisions (`$A2`), beam (`$A4/$A5`), V-blank & sound `/INT`, H-blank `T1` ([the video chip](hw/vdc.md)) |
| 8048 and keyboard | `P1.2 = 0`, row on `P2.0–P2.2`, read on `P2.4–P2.7` | 74LS148 active-low key-present bit and inverted column ([input](hw/input.md)) |
| 8048 and joysticks | `P1.2 = 0`, `P1.3 = 1`, `P1.4 = 1`, stick on `P2.0–P2.2`, `INS A,BUS` | Active-low directions and fire button ([input](hw/input.md)) |

### Who holds up whom

- Neither the 8244/8245 nor external RAM inserts wait states on the 8048.
- While display enable bits in `$A0` are set (`$A0.5` foreground, `$A0.3` grid), the 8244/8245
  silently ignores writes to object registers (`$00–$9F`) and grid registers (`$C0–$FF`), so games
  and the BIOS wait for V-blank or turn display off before updating them.

### Interrupts and `T1`

- **`/INT`** is level-sensitive and asserted while either the V-blank flag is set or sound service
  is enabled (`$A0.2 = 1`) and 24 sound bits have elapsed. Reading `$A1` clears both flags. Setting
  `$A0.0` does **not** raise `/INT` on H-blank ([the video chip](hw/vdc.md#interrupts-and-timing)).
- **`T1`** is high during H-blank on active lines (242 lines on NTSC, 243 on PAL) and low during
  active drawing. `forge-mcs48` counts `T1` falling edges in event-counter mode (`STRT CNT`) via
  `Bus::t1_falls`.

## What runs late, and why nothing can see it

- **The 8244/8245 draws lazily to the beam (`Vdc::run_to`).** Whenever the CPU reads or writes
  external memory (`MOVX`), changes Port 1 or Port 2, reads the bus (`INS A,BUS`), polls `T1`, or
  samples `/INT`, the bus catches the VDC up to `cpu_cycle * ticks`. Inside `run_to`, the VDC draws
  only the horizontal pixel span from `self.drawn` to the beam's current dot on the active row,
  updates the V-blank flag when crossing line 243, advances the sound shift clock at each line end,
  and emits 3 audio samples evenly spaced across each scanline. Because every CPU-visible read or
  write catches up first, mid-line register writes (such as background colour splits or bit-banged
  `$AA.7` audio) take effect at the exact horizontal position of the beam.

## Savestates

Savestates use forge's `forge-state` with versioned sections:

- `ODCO` (version 1): wraps the 8048 CPU state (`forge-mcs48`) and the bus.
- `BUS ` (version 2): 128 B external RAM, `P1`, `P2`, latched `Input`, and (since version 2) our
  BIOS bank and saved interrupt bank.
- `8244` (version 3): all 256 VDC registers, the 360 × 243 picture buffer, `now`, `line`,
  `vblank_flag`, `collided`, latched `$A4/$A5`, `luminance` (since version 3), `frame_done`,
  `frames`, `drawn`, and `Sound` state (shift register, control, line/bit counters, service flag,
  current output bit).

A savestate can be captured and restored at any frame boundary; `odemu-lab steady` verifies
determinism across repeated runs and mid-run reloads.

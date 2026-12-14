# Architecture

odemu emulates the Magnavox Odyssey 2 (NTSC) and Philips Videopac G7000 (PAL) inside a single
deterministic, frame-stepped pure-Rust core (`crates/odemu-core`) paired with `forge-mcs48` and
shared `forge` app adapters. Neither `forge-mcs48` nor `crates/odemu-core` uses threads, host
clocks, randomness, files, or `unsafe` code.

## Crates and apps

| Layer | Crate / App | Owns |
|---|---|---|
| Shared chips (`forge`) | `forge-mcs48` | Intel 8048 microcontroller: all instructions, register banks, 64 B internal RAM, timer/counter on `T1`, Ports 1/2/BUS, and level-sensitive `/INT` |
| Core | `crates/odemu-core` | `#![forbid(unsafe_code)]`; bus decoding (`bus.rs`), cartridges and 4 KB XROM (`cartridge.rs`), Intel 8244/8245 video (`vdc.rs`, `charset.rs`, `palette.rs`), sound (`sound.rs`), keyboard/joysticks (`input.rs`), built-in BIOS (`src/bios/`), `forge-state` savestates, and `lab::identify` |
| Standalone app | `apps/odemu` | `forge-app` wrapper: region auto-detection, 48-key keyboard + dual-stick single-player routing + live swap, default-built extras (`phosphor`, `overscan`, `keypad` `"O2 KEYBOARD"` overlay) |
| Core library | `apps/odemu-libretro` | Dual-export `cdylib` (`forge-libretro` + `forge-c` v0.2 ABI) over `odemu::CORE` with Odyssey 2 controller assets |
| WebAssembly | `apps/odemu-wasm` | Zero-import `wasm32-unknown-unknown` core via `forge-wasm` over `odemu::CORE` |
| Compatibility lab | `apps/odemu-lab` | Unattended sweeps, `steady` determinism checks, and compatibility batch packing via `forge-sweep` |
| Developer CLI | `apps/odemu-dev` | `run`, `shot`, `wav`, `bios`, `taps`, `vblanks`, `handoff`, `notes`, `regs`, `charset`, plus opt-in `--features firmware` (`compare`) |

## Clocks and timing

Time is measured in **8244/8245 ticks** (`u64` from power-on). The 8048 advances in whole machine
cycles, and `Bus` multiplies CPU cycles by the region's ticks-per-cycle ratio when catching the
VDC up:

| Domain | NTSC (8244) | PAL (8245) |
|---|---|---|
| CPU crystal / machine cycle | 5.3693175 MHz / 15 (~357,954.5 Hz) | 5.9114917 MHz / 15 (~394,099.4 Hz) |
| VDC ticks per CPU cycle | `20` | `18` |
| VDC ticks per scanline | `455` (227.5 color-carrier cycles) | `456` |
| Scanlines per frame | `263` (243 visible + 20 V-blank) | `313` (243 visible + 70 V-blank) |
| Scanline rate | ~15,734.26 Hz | ~15,556.56 Hz |
| Frame rate | ~59.83 Hz | ~49.70 Hz |
| Audio sample rate (3 samples/line) | ~47,202.8 Hz | ~46,669.7 Hz |

## Subsystem interactions

**The 8048 leads, and the 8244/8245 runs lazily behind it.** Every interaction passes through
`Bus` (`crates/odemu-core/src/bus.rs`):

| Pair | Where they meet | What passes / gating |
|---|---|---|
| 8048 <-> Built-in BIOS | Program fetch `$000..$3FF` (`MOVP`/`MOVP3` too) | Internal 1 KB BIOS ROM plus private bank 1 switched via `MOVD P4/P5,A` only when executing below `$400` |
| 8048 <-> Cartridge | Program fetch `$400..$FFF`, `P1.0..P1.1`; XROM data via `MOVX` + `P2.0..P2.1` | 2 KB / 4 KB / 8 KB banked ROM, or 4 KB XROM linear code + 1 KB external data ([Cartridges](hw/cartridges.md)) |
| 8048 <-> External RAM | `MOVX` when `P1.4 = 0` (`P1.3 = 1` or copy mode `P1.6 = 1`) | 128 B RAM at `$00..$7F`; `$80..$FF` reads `$FF` ([CPU, memory, and ports](hw/memory.md)) |
| 8048 <-> 8244/8245 | `MOVX` when `P1.3 = 0`; `P1.7` luminance; `/INT`; `T1` | Video/sound registers (`$00..$FF`), status (`$A1`), collisions (`$A2`), beam (`$A4/$A5`), V-blank & sound `/INT`, H-blank `T1` ([The video chip](hw/vdc.md)) |
| 8048 <-> Keyboard | `P1.2 = 0`, row on `P2.0..P2.2`, read on `P2.4..P2.7` | 74LS148 active-low key-present bit (`P2.4`) and inverted column (`P2.5..P2.7`) ([Keyboard and joysticks](hw/input.md)) |
| 8048 <-> Joysticks | `P1.2 = 0`, `P1.3 = 1`, `P1.4 = 1`, stick on `P2.0..P2.2`, `INS A,BUS` | Active-low directions and fire button ([Keyboard and joysticks](hw/input.md)) |

### Who holds up whom

- Neither the 8244/8245 nor external RAM inserts wait states on the 8048.
- While display-enable bits in `$A0` are set (`$A0.5` foreground, `$A0.3` grid), the 8244/8245
  silently ignores writes to object registers (`$00..$9F`) and grid registers (`$C0..$FF`), so
  cartridges and the BIOS wait for V-blank or turn display off before updating them.

## Order of a frame and what runs late

`Console::run_frame` advances from the current CPU cycle to the start of the next V-blank (line
`243`, right after the last visible row `242` finishes):

1. Clear the previous frame's sound buffer and latch `Input` (joysticks and 48-key matrix).
2. Compute the CPU cycle at which `Vdc::next_frame_end()` lands (`vblank_tick.div_ceil(ticks)`).
3. Step `forge_mcs48::Cpu::run` instruction by instruction up to that cycle. Every `MOVX`, Port 1
   or Port 2 change, `INS A,BUS`, `T1` poll, or `/INT` check catches the VDC up to `cpu_cycle *
   ticks` first.
4. Catch the VDC up to the ending cycle and call `Vdc::take_frame()`.
5. Return the `360x243` palette-indexed frame and mono 16-bit PCM audio (`apps/odemu` duplicates
   each mono sample to interleaved stereo).

**What runs late and why nothing can see it:** Inside `Vdc::run_to`, the 8244/8245 draws only the
horizontal pixel span from `self.drawn` to the beam's current dot on the active row, updates the
V-blank flag at line `243`, ticks the sound shift register at each line end, and emits 3 audio
samples evenly spaced across each scanline. Because every CPU-visible access catches up first,
mid-line register writes (such as background color splits or bit-banged `$AA.7` sound) take effect
at the exact beam position.

## Step-by-step walkthrough: copy-mode V-blank update and sound IRQ

1. When the beam crosses line `243`, `Vdc::run_to` sets `vblank_flag = true`, asserting
   level-sensitive `/INT`.
2. On the next cycle with interrupts enabled, `forge-mcs48` saves `PC`/`PSW`, switches to our
   BIOS bank `0`, and jumps to `$003`, which clears `vblank_flag` by reading `$A1` and dispatches
   to the cartridge's V-blank routine (or runs the BIOS update queue).
3. To copy sprite or character tables from external RAM (or 4 KB XROM) into the 8244 without
   toggling Port 1 per byte, the routine sets `P1.6 = 1` (copy mode) and `P1.3 = 0`: `MOVX A,@R0`
   reads from RAM/XROM while `MOVX @R1,A` writes directly into the 8244 register file.
4. Once `$A0.5`/`$A0.3` are re-enabled before active display resumes, writes to `$00..$9F` and
   `$C0..$FF` are blocked again until the next V-blank.

## Savestates

Full `forge-state` envelope details, ordered section table (`ODCO`, `MC48`, `BUS `, `8244`), and
backward-compatible migration rules are documented in [Savestates](savestates.md).

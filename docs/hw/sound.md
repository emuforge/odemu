# Sound

The Intel 8244 (NTSC) and 8245 (PAL) contain a single-voice sound generator: a 24-bit shift
register clocked at one of two rates, with 16 linear volume levels and a 16-bit noise mode. odemu
emulates it in `crates/odemu-core/src/sound.rs`.

## The registers

| Register | What it does |
|---|---|
| `$A7`, `$A8`, `$A9` | 24-bit shift register: `$A9` bit 0 is shifted out first, up to `$A7` bit 7 |
| `$AA` bits 0–3 | Linear volume (`0` silent to `15` full) |
| `$AA` bit 4 | Noise mode (`1` = 16-bit LFSR) |
| `$AA` bit 5 | Shift rate (`0` = 16 lines/bit, `1` = 4 lines/bit) |
| `$AA` bit 6 | Recirculation bit in Dan Boris's spec; no effect observed (below) |
| `$AA` bit 7 | Sound output gate (`1` = on, `0` = silent) |
| `$A0` bit 2 | Enables `/INT` and `$A1` bit 2 every 24 shifted bits |

## What was measured, and how

Dan Boris's *Odyssey 2 Technical Specs* (section 4.10) documents the registers. Behaviour was
verified with our own test programs (`tools/probe/sound/`) run in MAME (as a closed box) and in
odemu via `tools/sound-probe.sh`:

- **Shift order and rates** (`snd1`, `snd2`): bits shift out from `$A9.0` toward `$A7.7` and wrap
  around. Each bit lasts **16 scanlines** at the slow rate (~983.4 Hz NTSC, ~972.3 Hz PAL) and
  **4 scanlines** at the fast rate (~3933.6 Hz NTSC, ~3889.1 Hz PAL), matching Dan Boris's 983 Hz
  and 3933 Hz figures.
- **Volume** (`snd9`): 16 even linear steps (`0` silent to `15` full).
- **Continuous shifting** (`snd141`, `snd142`): the shift register keeps advancing even while
  `$AA.7 = 0`, and its latched output bit (`bit`) stays live while shifting. When a game re-enables
  `$AA.7 = 1`, the live bit is heard immediately without waiting for the next shift edge. Games
  such as *Frogger* exploit this by loading all-1s into `$A7–$A9` and toggling `$AA.7` directly in
  a CPU loop to synthesize tones above the 4-line shift clock.
- **24-bit service flag** (`snd7a`, `snd8a–d`): set every 24 shifted bits whether sound is on or
  off, and not reset by writes to `$A7–$A9`. Exposed on `$A1.2` and `/INT` while `$A0.2 = 1`, and
  cleared when `$A1` is read.
- **Noise** (`snd4–6`, `snd10a–c`, `snd12`, `n1–n5`): the low 16 bits act as a linear-feedback
  shift register where bit 15 receives `bit 0 xor bit 5` (`x^16 + x^5 + 1`) and bit 0 is shifted
  out. An all-zero low 16 bits stays silent (`snd4`, `snd6`), and the high 8 bits are not shifted
  out (`n2`).

### `$AA` bit 6

Dan Boris's document describes `$AA.6` as recirculation (when clear, the register would play once
and stop). In MAME, bit 6 has no effect (`snd3` plays identically to `snd1`), and real games such
as *Super Cobra* require continuous recirculation even when `$AA.6 = 0` so the engine sound does
not cut out after explosions. odemu recirculates regardless of bit 6.

## Sub-scanline sampling

`Vdc::run_to` advances the shift clock once at the end of each scanline (`Sound::tick_line`) and
samples the gated output level **3 times per scanline** (`SAMPLES_PER_LINE = 3`):

- NTSC: `15,734.26 Hz × 3 ≈ 47,202.8 Hz`
- PAL: `15,556.56 Hz × 3 ≈ 46,669.7 Hz`

Sampling three times per line preserves sub-scanline `$AA.7` toggles (such as *Frogger*'s intro
music) and matches standard 48 kHz output closely enough that `forge-app`'s linear resampler
preserves the upper harmonics without muffling them.

## What is not known

- **High 8 bits after leaving noise mode:** MAME leaves the last played bits in the upper 8 bits
  when switching from noise back to tone without a write (`n5`); odemu leaves the upper 8 bits
  unchanged. No game is known to rely on this.
- **Service flag while `$A0.2 = 0`:** whether hardware suppresses latching the flag when `$A0.2` is
  clear or only masks its visibility; odemu latches it and exposes it if `$A0.2` is later set.

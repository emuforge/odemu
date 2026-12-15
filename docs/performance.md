# Performance

How `odemu-core` was profiled and optimized without changing a single bit of emulated video,
audio, memory, or savestate output.

## Methodology

Every optimization round follows the emuforge optimization loop:

1. Compare every frame of the new build against the baseline build with
   `forge/tools/builds.py compare --headless` (hashing internal and external RAM, colour-index
   picture, 3x-per-scanline audio, full savestate, and headless observable state on every frame)
   plus `builds.py reload` (mid-run savestate reload).
2. Time both builds on an idle CPU with `builds.py times --quiet` (3 alternating rounds, pinned
   with `taskset -c 4`), checking a copy of a build against itself first to measure the noise
   floor (`1.001x`, range `0.997x` to `1.008x`), and cross-check retired user instructions with
   `perf stat -e instructions:u`.

Reproduce locally against a folder of your own `.zip` cartridges:

```sh
python3 ../forge/tools/builds.py cases /tmp/odemu-cases.json --games ROM_DIR --end .zip -- --frames 2400 --plays
python3 ../forge/tools/builds.py compare /path/to/base /path/to/new /tmp/odemu-cases.json --out /tmp/compare.jsonl --headless
python3 ../forge/tools/builds.py reload /path/to/new /tmp/odemu-cases.json
python3 ../forge/tools/builds.py times /path/to/base /path/to/new /tmp/odemu-cases.json --rounds 3 --quiet
```

## Optimizations (all verified bit-exact)

| Commit | Change | Why output cannot change |
|---|---|---|
| `2a387a8` | **Incremental VDC timing and O(1) `/INT` prediction** (`crates/odemu-core/src/{vdc.rs,sound.rs}`): track `line_start`, `next_vblank_tick`, and `sample_slot` incrementally with constant 3-slot scanline offsets (`[152, 304, 455]` NTSC, `[152, 304, 456]` PAL), eliminate `dot * 456 / line_ticks` division in `beam_x`/`beam` (exact identity for `0 <= dot < line_ticks`), and add `Sound::lines_until_service` + `Vdc::int_at` (resyncing caches on savestate load without changing the `8244` v3 wire layout). | Every slot boundary, V-blank tick, and sound-service line count matches the division formula for every dot on NTSC and PAL; savestate load recomputes all derived caches from `now`. |
| `b32df29` | **Decouple VDC rasterization from per-instruction catch-up and audio sub-splits** (`crates/odemu-core/src/{bus.rs,vdc.rs}`): answer `Bus::int` via `Vdc::int_at` without catching up; remove `catch_up` from non-VDC accesses (`t1`, `bus_input`, Port 2, unchanged Port 1 luminance, external RAM and XROM `MOVX`); split `Vdc::advance_to` from `flush_line` with a whole-line fast path; flush partial lines only on visible video/collision register changes (`$A0`, `$A2`, `$A3`), luminance toggles, `$A2` collision reads, and `run_to`; render `draw_span` directly into `self.picture` clipped to `[x0, x1)` with compile-time collision specialization (`$A2 != 0`) and blank-line early-out. | Non-VDC accesses cannot observe or mutate VDC state; `draw_span` depends only on `$A0`, `$A2`, `$A3`, `luminance`, and (when enabled) object/grid registers whose writes are blocked while enabled, so flushing before any visible state change or `$A2` read produces identical pixels, bitwise-OR collisions, audio samples, and end-of-frame `drawn` state. |

## Verification

- **Unit and invariant tests** (`cargo test --workspace --locked`):
  - `sound::tests::lines_until_service_matches_exact_tick_line_count`: checks `lines_until_service()` against exact `tick_line()` iteration across fast/slow modes, starting line counts, and bit counters.
  - `vdc::tests::incremental_sample_slots_and_beam_x_match_division_formula`: checks every dot `0..line_ticks` on NTSC and PAL against the original division formulas.
  - `vdc::tests::int_at_agrees_with_stepping_for_vblank_and_sound_irq`: verifies `int_at(target)` matches full `run_to(target); int()` across NTSC and PAL, sound IRQ on/off, fast/slow sound, and mid-line timestamps.
  - `vdc::tests::lazy_midline_splits_match_eager_dot_stepping_for_color_luminance_and_collisions`: verifies mid-line `$A3` color writes, luminance toggles, `$A2` reads/writes, and `$A0` changes match 1-tick eager stepping bit-for-bit.
  - `vdc::tests::savestate_reload_restores_incremental_timing_caches`: verifies PAL savestate save/load continues identically across frames.
- **Frame-by-frame A/B equivalence**:
  - `12/12` NTSC + `4/4` PAL titles x `2,400` frames (`builds.py compare --headless` + `reload`): `0` diffs across memory, picture, sound, state, and reload.
  - `17/17` sampled NTSC + `6/6` PAL titles x `900` frames (`--plays`): `0` diffs across all parts and reload.

## Measured results

Measured on **2026-12-15** on Linux x86-64 (**AMD Ryzen 9 5950X**, release build `odemu-dev`,
`taskset -c 4`, 3 alternating rounds, `--quiet`, `3,600` frames per title with `--plays`).
Baseline `e43a554` (measured with `odemu-dev` harness `5ee1412`, untouched `odemu-core`) vs
optimized `b32df29`:

| Title | Baseline (us/frame) | Optimized (us/frame) | Speedup | Time ratio |
|---|---:|---:|---:|---:|
| K.C. Munchkin | 208.6 | 74.6 | 2.80x | 0.358x |
| Pick Axe Pete | 211.7 | 76.6 | 2.76x | 0.362x |
| Quest for the Rings | 242.7 | 70.6 | 3.44x | 0.291x |
| Monkeyshines | 236.4 | 53.5 | 4.42x | 0.226x |
| Attack of the Timelord | 206.2 | 71.9 | 2.87x | 0.349x |
| Killer Bees | 369.8 | 79.0 | 4.68x | 0.214x |
| Frogger | 260.0 | 61.7 | 4.21x | 0.237x |
| Popeye | 200.7 | 68.3 | 2.94x | 0.340x |
| Smithereens | 355.1 | 80.3 | 4.42x | 0.226x |
| Turtles | 315.0 | 50.3 | 6.27x | 0.160x |
| Power Lords | 249.8 | 54.1 | 4.62x | 0.217x |
| Alien Invaders Plus | 293.2 | 77.7 | 3.77x | 0.265x |
| **Geometric mean (12 titles)** | - | - | **3.81x** | **0.262x (-73.8%)** |

- **Range:** min `2.76x` (Pick Axe Pete), median `3.99x`, max `6.27x` (Turtles), zero regressions.
- **Hardware counters (`perf stat -e instructions:u`):** `-71.6%` geometric mean retired user
  instructions across the suite.
- **Distribution:** universal win across the entire library, with the largest gains (`4.4x` to
  `6.3x`) on titles with frequent external RAM `MOVX` and audio activity that previously triggered
  ~20 redundant full-scanline rasterizations per line.

## What these numbers do not show

- These figures measure the headless core (`odemu-dev run`) on a single desktop x86-64 CPU; they
  do not include windowing, OpenGL presentation, audio resampling, or optional extras in the
  standalone app (`apps/odemu`).
- Scripted `--plays` input exercises startup and active gameplay loops deterministically, not full
  human playthroughs to game completion.

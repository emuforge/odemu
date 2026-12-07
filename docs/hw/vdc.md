# The video chip (8244/8245)

The Intel 8244 (NTSC, Magnavox Odyssey 2) and Intel 8245 (PAL, Philips Videopac G7000) generate
both the video picture and the console's sound, as well as the `/INT` and `T1` timing signals back
to the 8048. Video emulation lives in `crates/odemu-core/src/vdc.rs`, `charset.rs`, and
`palette.rs`.

## Geometry and timing

The visible frame buffer is **360 × 243** (`WIDTH = 360`, `HEIGHT = 243`), where each horizontal
object coordinate step is 2 dots wide and `X = 0` starts at dot `X0 = 10`.

| Parameter | NTSC (8244) | PAL (8245) | Source |
|---|---|---|---|
| Ticks per CPU cycle | 20 | 18 | Measured in MAME |
| Ticks per scanline | 455 | 456 | Measured in MAME |
| Scanlines per frame | 263 | 313 | Measured in MAME |
| Visible rows | 243 (lines 1–243 draw rows 0–242) | 243 (lines 1–243 draw rows 0–242) | Measured (`tools/probe`: `when`) |
| V-blank start | Line 243 (`$F3`) | Line 243 (`$F3`) | Measured in MAME |
| H-blank window | Dots 288–488 (in 456ths of a line) | Dots 288–488 (in 456ths of a line) | Measured (`tools/probe`: `status`) |
| Active H-blank lines (`T1` falls) | 242 lines (lines 3–244) | 243 lines (lines 3–245) | Measured in MAME |

Line `y + 1` draws picture row `y`, starting 4/456ths of a line after line start. When the CPU
touches a register mid-line, `Vdc::run_to` flushes all pixels up to the current beam dot before
applying the change.

## Register map

The 8244/8245 exposes 256 register addresses via `MOVX` when `P1.3 = 0` (Dan Boris, section 4):

| Address | Purpose |
|---|---|
| `$00–$0F` | Four sprites (`4` bytes each: `Y`, `X`, attributes, unused) |
| `$10–$3F` | Twelve single characters (`4` bytes each: `Y`, `X`, pointer low, pointer bit 8 + colour) |
| `$40–$7F` | Four quads of four characters (`16` bytes each; `Y` and `X` are shared across all four slots) |
| `$80–$9F` | Four 8×8 sprite bitmaps (`8` bytes per sprite) |
| `$A0` | Control register |
| `$A1` | Status register (read clears V-blank and sound service flags) |
| `$A2` | Collision enable (write) / collision latch (read clears latch) |
| `$A3` | Background and grid colour |
| `$A4`, `$A5` | Beam `Y` (line) and `X` (half-dot) position |
| `$A7–$AA` | Sound shift register and control ([sound](sound.md)) |
| `$C0–$C8` | Horizontal grid bars, rows 0–7 (9 columns × 8 bits) |
| `$D0–$D8` | Horizontal grid bars, row 8 (bit 0 of each byte) |
| `$E0–$E9` | Vertical grid bars (10 columns × 8 bits) |

### Write blocking and Y-coordinate masking

Measured in MAME and documented in Dan Boris (sections 4.0, 4.6):

- While `$A0.5` (`FOREGROUND`) is 1, writes to `$00–$9F` are ignored.
- While `$A0.3` (`GRID`) is 1, writes to `$C0–$FF` are ignored.
- Single-character `Y` registers (`$10, $14, ..., $3C`) and quad `Y` registers (`$40, $44, ..., $7C`)
  mask off bit 0 (`value & 0xFE`). Sprite `Y` registers (`$00, $04, $08, $0C`) keep all 8 bits.
- Writing `Y` or `X` to any of a quad's four character slots updates the shared `Y` or `X` across
  all four slots of that quad.

## Control (`$A0`) and status (`$A1`)

| Bit | `$A0` Control | `$A1` Status (read) |
|---|---|---|
| 0 | Does **not** assert `/INT` on H-blank (measured in MAME) | `1` during H-blank, `0` during active draw |
| 1 | `1`: `$A4`/`$A5` follow the beam; `1 -> 0` latches them | Mirrors `$A0.1` |
| 2 | Sound 24-bit service `/INT` enable | `1` if sound needs service and `$A0.2 = 1` |
| 3 | Enable grid display (blocks `$C0–$FF` writes) | `1` if V-blank has occurred since last `$A1` read |
| 5 | Enable foreground display (blocks `$00–$9F` writes) | — |
| 6 | Draw grid crossing dots | — |
| 7 | Fill boxes to the right of active vertical grid bars | — |

Dan Boris's section 4.6 describes `$A0.1` with the opposite polarity, and section 4.6 lists `$A0.0`
as an H-blank interrupt enable. Closed-box probes in MAME and real games confirm that `$A0.1 = 1`
tracks the live beam (as *Super Cobra* polls `$A5`), and `$A0.0 = 1` does not fire H-blank `/INT`
(*Blockout!* sets `$A0.0` while polling `$A4`/`$A5` with interrupts enabled).

## Interrupts and timing

- **V-blank `/INT`:** raised when the beam reaches line 243 (`$F3`). It is **level-sensitive** and
  stays asserted until `$A1` is read.
- **Sound `/INT`:** asserted while `$A0.2 = 1` and 24 sound bits have shifted since the last `$A1`
  read. Reading `$A1` clears both the V-blank flag and the sound service flag.
- **`T1`:** connected directly to the H-blank signal (high in H-blank, low during active drawing).
  Games use `JT1`/`JNT1` or the 8048 event counter (`STRT CNT`) to count scanlines.

## Drawing planes and priority

Each span is drawn back-to-front:

1. **Background:** solid colour from `$A3` bits 3–5, optionally brightened by `P1.7 = 0`.
2. **Grid and dots** (when `$A0.3` or `$A0.6` is set): 10 vertical columns starting at dot 26,
   spaced 32 dots apart (`4` dots wide, or `32` dots wide when `$A0.7` fill mode is enabled), and
   9 horizontal rows starting at row 24, spaced 24 lines apart (`3` lines tall, `36` dots wide).
   Colour comes from `$A3` bits 0–2, brightened by `$A3.6` or `P1.7 = 0`.
3. **Characters and quads** (when `$A0.5` is set): 12 single characters (`$10–$3F`) and 4 quads of
   4 characters spaced 16 X-steps apart (`$40–$7F`). Each character uses a 9-bit pointer into our
   64-character × 8-row ROM (`crates/odemu-core/src/charset.rs`); the row fetched on scanline `y`
   is `(pointer + y / 2) & 0x1FF`, stopping before a row whose low 3 bits are 7. Each pixel is
   2 dots wide × 2 scanlines tall.
4. **Sprites** (when `$A0.5` is set): 4 sprites (`$00–$0F`, bitmaps `$80–$9F`), drawn with sprite 0
   highest priority (guess). Normal sprites are 2 dots × 2 lines per pixel; setting attribute bit 2
   doubles them to 4 dots × 4 lines. Attribute bit 0 shifts the sprite right by 1 dot; bit 1 shifts
   even rows right by 1 dot.

## Collisions (`$A2`)

Each rendered dot records an 8-bit mask of which object classes drew there:

| Bit | Object class |
|---|---|
| `0–3` | Sprites `0–3` |
| `4` | Vertical grid bars |
| `5` | Horizontal grid bars and dots |
| `7` | Characters and quads |

For every enabled bit in `$A2` that overlaps another object on the same dot, all other overlapping
object bits are ORed into the internal collision latch. Writing `$A2` changes the watched mask
without clearing already-latched hits; reading `$A2` returns the latch and clears it to `0`
(measured in MAME).

## Palette and luminance

The 16 colours are encoded as `bright << 3 | red << 2 | green << 1 | blue` (`palette.rs`):

- Foreground objects (characters, quads, sprites) are always bright (`bright = 1`), with bit order
  `bit 0 = red, bit 1 = green, bit 2 = blue`.
- Background and grid use `bit 0 = blue, bit 1 = green, bit 2 = red`. Grid brightness is controlled
  by `$A3.6`.
- Pulling Port 1 bit 7 low (`P1.7 = 0`) forces the bright bit on for both background and grid
  (measured in MAME; used by *Killer Bees*).

## Example: a mid-frame colour split

1. During active display, a game sets `$A0.1 = 1` so `$A4` follows the live scanline counter, and
   polls `MOVX A,@R0` with `R0 = $A4`.
2. Each `MOVX` read calls `Bus::catch_up`, advancing `Vdc::run_to` to the CPU's current cycle and
   drawing all scanlines up to the beam.
3. Once `$A4` reaches the target line, the game writes a new background colour to `$A3`.
4. `Vdc::run_to` draws the current scanline up to the exact horizontal dot of the write using the
   old colour, updates `regs[$A3]`, and renders the remainder of the line and subsequent lines with
   the new colour.

## Guesses and unknowns

- Exact RGB voltages of the 16 colours (`$AA` / `$FF` approximation from Dan Boris's colour names).
- Sprite-to-sprite draw priority (`0` over `1` over `2` over `3`).
- Register contents immediately after power-on (zero-initialized).

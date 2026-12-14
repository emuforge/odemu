# Keyboard and joysticks

The Odyssey 2 and Videopac have a built-in 48-key membrane keyboard and two 4-way single-button
joysticks. Input structures live in `crates/odemu-core/src/input.rs`, bus decoding in `bus.rs`, and
host mappings in `apps/odemu/src/lib.rs`.

## Keyboard matrix

The keyboard is a 6-row × 8-column matrix (Dan Boris, appendix A):

| Row | Col 0 | Col 1 | Col 2 | Col 3 | Col 4 | Col 5 | Col 6 | Col 7 |
|---|---|---|---|---|---|---|---|---|
| 0 | `0` | `1` | `2` | `3` | `4` | `5` | `6` | `7` |
| 1 | `8` | `9` | - | - | `space` | `?` | `L` | `P` |
| 2 | `+` | `W` | `E` | `R` | `T` | `U` | `I` | `O` |
| 3 | `Q` | `S` | `D` | `F` | `G` | `H` | `J` | `K` |
| 4 | `A` | `Z` | `X` | `C` | `V` | `B` | `M` | `.` |
| 5 | `-` | `*` | `/` | `=` | `yes` | `no` | `clear` | `enter` |

### Reading a key

1. The 8048 enables the keyboard scanner by pulling `P1.2` low and writes the row number (`0–5`) to
   `P2.0–P2.2`.
2. A 74LS148 active-low 8-to-3 priority encoder scans the 8 columns of that row and drives
   `P2.4–P2.7`:
   - `P2.4` is **low (`0`)** when any key in the selected row is pressed, and high (`1`) otherwise.
   - `P2.5–P2.7` hold the **inverted** column index (`7 - col`), so column 0 reads `7` (`0b111`) and
     column 7 reads `0` (`0b000`).
3. `IN A,P2` returns `latch & keyboard_pins`. The BIOS's `$0B0` routine converts the read into the
   key code `row * 8 + (7 - col)` ([the BIOS](bios.md)).

## Joysticks

Each joystick has four directional switches and one action (`FIRE`) button (`input::stick`):

| Bit | Mask | Switch |
|---|---|---|
| 0 | `$01` | Up |
| 1 | `$02` | Right |
| 2 | `$04` | Down |
| 3 | `$08` | Left |
| 4 | `$10` | Fire |

To read a joystick, the 8048 sets `P1.2 = 0` (scanner enabled) with `P1.3 = 1` and `P1.4 = 1`
(neither VDC nor external RAM selected), selects stick `0` or `1` on `P2.0–P2.2`, and executes
`INS A,BUS`. Bits are **active-low** on the bus (`0` = pressed, `1` = released; unused bits read
`1`).

## In the app

- **Keyboard:** your host keyboard maps directly to the 48 console keys (`Y` = `yes`, `N` = `no`,
  `Backspace` = `clear`, `Enter` = `enter`, `/` = `?`, plus numpad arithmetic keys).
- **Gamepad / controller buttons:** D-pad or left stick drives the joystick, bottom face button is
  `fire`, and `Start`, `Select`, left face button, and top face button press keys `1`, `2`, `3`,
  and `4` so game-select menus can be started from a controller alone.
- **Single-player dual-stick routing and live swap:** because some Odyssey 2 games read joystick 0
  for player 1 and others read joystick 1, `apps/odemu` mirrors player 1's stick onto both
  joystick ports whenever player 2 is idle (when **Swap Controllers** is `Off`). Turning **Swap
  Controllers (P1 <-> P2)** `On` routes Player 1 strictly to stick 1 and Player 2 to stick 0.
- **Virtual membrane keyboard (`keypad` extra):** holding `L2` opens the translucent `"O2
  KEYBOARD"` overlay navigated with the D-pad or left stick and pressed with South (`fire`),
  including a console `RESET` key ([Using odemu](../using.md#controls)).

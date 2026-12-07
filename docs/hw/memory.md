# CPU, memory, and ports

The Magnavox Odyssey 2 and Philips Videopac G7000 are built around an Intel 8048 microcontroller,
emulated by forge's `forge-mcs48` crate. Bus routing lives in `crates/odemu-core/src/bus.rs`.

## Program memory

The 8048 has a 12-bit program counter (`$000–$FFF`):

| Range | What is there |
|---|---|
| `$000–$3FF` | Internal 1 KB BIOS ROM ([the BIOS](bios.md)). In odemu, our built-in BIOS has a private second 1 KB bank switched by `MOVD P5,A` / `MOVD P4,A` only when executing inside `$000–$3FF`; an interrupt always returns to bank 0 and `RETR` restores the previous bank. |
| `$400–$FFF` | Cartridge ROM ([cartridges](cartridges.md)). |

Data reads from program memory (`MOVP`, `MOVP3`, `JMPP`) use the same mapping.

## Internal RAM

The 8048 contains 64 bytes of internal RAM (`$00–$3F`), managed by `forge-mcs48`:

- `$00–$07`: register bank 0 (`R0–R7`), conventionally used by the BIOS and interrupt handler.
- `$08–$17`: 8-level call stack (2 bytes per entry).
- `$18–$1F`: register bank 1 (`R0–R7`), conventionally used by the cartridge.
- `$20–$3F`: general-purpose scratchpad; `$3E` is the BIOS frame counter and `$3F` holds BIOS
  status flags (bit 7 = update queue pending, bit 6 = tune playing).

## Port 1 bus decoding

The 8048 accesses the 8244/8245, external RAM, keyboard, joysticks, and cartridge banks by setting
Port 1 (`P1`) before `MOVX`, `IN A,P2`, or `INS A,BUS` (Dan Boris, sections 1.1–5.0):

| Bit | Mask | Function |
|---|---|---|
| `P1.0–P1.1` | `$03` | Cartridge bank select (and `P1.0 = 0` selects XROM external data; [cartridges](cartridges.md)) |
| `P1.2` | `$04` | Active-low keyboard / joystick scanner enable |
| `P1.3` | `$08` | Active-low 8244/8245 VDC select for `MOVX` |
| `P1.4` | `$10` | Active-low external RAM select for `MOVX` |
| `P1.5` | `$20` | Unused by the console (available to add-ons) |
| `P1.6` | `$40` | Copy mode (active high) |
| `P1.7` | `$80` | Active-low luminance boost for background and grid colours (measured in MAME) |

At power-on and reset, `P1` and `P2` are set to `$FF` and luminance boost is off.

## External RAM (`$00–$7F`)

The console has 128 bytes of external static RAM wired to `P1.4 = 0`:

- Addresses `$00–$7F` read and write the 128-byte RAM array.
- Addresses `$80–$FF` decode to the expansion bus (where *The Voice* sits when attached). Without
  an expansion module, writes to `$80–$FF` are ignored and reads return `$FF` (verified against
  MAME).
- Initial RAM contents at power-on default to `$00` (`Settings::ram_fill`, guess).

## Copy mode (`P1.6 = 1`)

Because the 8048 has no memory-to-memory `MOVX` instruction, the Odyssey 2 hardware provides **copy
mode** (`P1.6 = 1`):

- When `P1.6 = 1`, `MOVX` **reads** are blocked from the 8244/8245 (`P1.3 = 0` is ignored on reads)
  and come instead from external RAM (if `P1.4 = 0`) or from a 4 KB XROM cartridge's external data
  ROM (if `P1.4 = 1` and `P1.0 = 0`).
- When `P1.6 = 1`, `MOVX` **writes** go to the 8244/8245 even when `P1.4 = 0` is also low (in copy
  mode with both `P1.3 = 0` and `P1.4 = 0`, writes go only to the VDC and do not overwrite RAM).

### Example: copying sprite or pattern data into the 8244

1. The game (or BIOS update queue) sets `P1` with `P1.6 = 1`, `P1.3 = 0`, and either `P1.4 = 0`
   (reading external RAM, as *Frogger* does) or `P1.4 = 1, P1.0 = 0` (reading XROM data, as *4 in 1
   Row* does).
2. `MOVX A,@R0` catches the 8244 up to the current CPU cycle, sees `copy == true`, skips the VDC,
   and reads the source byte from external RAM or XROM (with `P2.0–P2.1` supplying XROM `A8–A9`).
3. `MOVX @R1,A` catches the 8244 up again and writes `A` directly to VDC register `R1`, without
   changing `P1` between instructions.

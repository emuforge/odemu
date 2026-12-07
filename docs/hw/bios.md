# The BIOS

The Odyssey 2's 8048 has 1 KB of ROM inside it, `$000` to `$3FF`, with the console's own program:
the BIOS. Every cartridge relies on it. odemu has its own (`crates/odemu-core/src/bios/bios.s`),
and no player ever needs the original.

**How ours is made**
([the harness's firmware guide](https://github.com/emuforge/harness/blob/main/guides/firmware.md)):
it is written from what games are seen to do, and from watching the original run, from a dump of a
developer's own console, where it meets the game: the calls from the game, the registers and memory
it is given and gives back, what it writes to the RAMs, the 8244 and the ports, and when. Nothing
inside it is traced, nobody here has disassembled it or read a listing of it, and none of its bytes
are in this repository. `odemu-dev compare` (with the `firmware` feature) does the watching
([Development](../development.md#watching-the-original-bios)).

The routines are at the addresses where games call them. Our code at each is our own; how long it
takes and how it stores its state are ours too, except where a game is shown to depend on them.

## How a game meets it

Found with `odemu-dev bios GAME --calls N` and `handoff`:

- **Power on:** the BIOS jumps to the cartridge's `$400` at once (2 cycles), with nothing set up.
  The cartridge's first instruction is usually `JMP $2C3`: game select.
- **Interrupts.** The 8244's interrupt goes to `$003`, and the BIOS jumps to the cartridge's `$402`;
  the timer's to `$007` and the cartridge's `$404` (Dan Boris, 6.1). Most cartridges' `$402` jumps
  back to `$009`, where the BIOS's own handler begins:
  - **`$009`** selects register bank 0, which is the BIOS's own during an interrupt (games run in
    bank 1), points `R0` at the status register (`$A1`), reads it into `A`, and jumps to the
    cartridge's `$406`.
  - Most cartridges' `$406` jumps to **`$01A`**, the V-blank work: it counts the CPU's RAM byte
    `$3E` up once a frame, and counts `R3` (bank 0) down; when `R3` reaches 0 it jumps to the
    cartridge's `$40A`, and otherwise it returns from the interrupt (`RETR`) with the interrupted
    `A` and `R0` as they were.
  - The cartridge's `$40A` usually jumps to **`$044`** with `A = R4` (bank 0), the place in a tune:
    it plays the next note (the 8244's sound registers `$A7–$AA`), sets `R3` to how many frames it
    lasts and `R4` to the next note, and returns from the interrupt.
- **Game select (`$2C3`):** clears the CPU's RAM `$20–$3F`, the external RAM and the 8244 as `$0F1`
  does (objects and the sound registers to 0, characters to `$F8`), then **`$2C8`**: display off,
  the prompt `SELECT GAME` in single characters at `Y = $70` from `X = $28`, each letter in the
  next colour, display on, the tune at `$4A`, and each frame (with interrupts on) `$0B0` until a
  new key. Then the key's beep, the characters cleared, and the cartridge's `$408` with register
  bank 1, the key in `A` and `R1`: `row * 8 + (7 - column)` of the keyboard's matrix (key `0` is
  `$07`, `1` is `$06`, `9` is `$0E`, `A` is `$27`, the space bar `$0B`). Bank 1's `R3` to `R6` are
  what the prompt's loop leaves (`$80, $70, $58, $1A`) and bank 0's `R1` and `R7` the key.
  Multi-game cartridges such as *Catch the Ball* call `$2C8` for their own select. Ours writes,
  reads and gives the cartridge the same (`taps`: *Alien Invaders - Plus*, *Catch the Ball*, from
  power on to `$408`).

## Two banks

Ours has a second bank of 1 KB that the original does not have, so that its routines fit: the 8048
of the Odyssey 2 has no 8243 port expander, and our core takes `MOVD P5,A` inside our BIOS to
switch to the second bank and `MOVD P4,A` to switch back (`crates/odemu-core/src/bus.rs`). The next
instruction comes from the bank switched to, at the next address, so an entry that games call costs
one byte in the first bank, and the routine goes on in the second (`src/bios/bios_ext.s`). An
interrupt always runs in the first bank, and `RETR` goes back to the bank it came from. A dump of
the original has no second bank, and the switch does nothing with it, or for a cartridge.

## The routines

| Address | What it does, as found at the boundary |
|---|---|
| `$0B0` | Reads the keyboard: port 1's bits 3 and 4 set and bit 2 cleared, rows 0 to 5 through port 2 (`$F0 + row`, 10 cycles a row, counted in `R2`); with a key, 48 reads more (7 cycles each, counted in `R2`), bank 0's `R1` its code (`row * 8 + 7 - column`), `R0` its column's bits and row, `A` and `R7` the code, with bits 7 and 6 when `R7` had the same code (still held); with none `A` and `R7` are `$FF` and `R0` `$F6`. `R2 = 0`, `R6` the port 1 it gets back (`odemu-dev notes --only 0B0 --keys ...`) |
| `$0BA` | `$0B0`'s scan from the row in `R0` (`port 2 = R0`), without `$0B0`'s start: the same reads and results (`taps`: *4 in 1 Row*) |
| `$0E7` | Port 1 for the 8244: bit 3 low, bit 4 high, bit 6 low; the others kept |
| `$0EC` | Port 1 for the RAM: bit 3 high, bits 4 and 6 low |
| `$11C` | Display off: `R0 = $A0`, `A = $A0` with bits 5 and 3 cleared, written back (uses bank 0's `R0`) |
| `$127` | Display on: `R0 = $A0`, `A = $A0` with bits 5 and 3 set, written back (uses bank 0's `R0`) |
| `$134` | Port 1 for the 8244; `R0 = $3F` and the CPU's RAM byte `$3F` gets bit 7; `A` is it |
| `$0F1` | Port 1 for the 8244, the CPU's RAM `$20` to `$3F = 0` (the frame counter and the flags too), then `$0FE` with `A = 0`. 2368 cycles |
| `$0FE` | Port 1 for the RAM (bits 3 and 4 high, then 4 and 6 low), external RAM `$FF` to `$00 = A` from the top down, then `$106`. 2231 cycles |
| `$102` | External RAM `$7F` to `$00 = A` with port 1 as it is, then `$106`. 1709 cycles |
| `$106` | Port 1 for the 8244 (bits 3 and 4 high, then 3 and 6 low), display off, 8244 `$FF` to `$80 = 0` and `$7F` to `$00 = $F8` from the top down, display on (`$A0 = $28`), then interrupts on (all four clear routines enable interrupts, seen with `notes --set IE=0`). `R0` and `R1` end at 0, flags kept. 1199 cycles |
| `$13D` | Waits for a new key: each frame, as `$176` (interrupts on), `$0B0`, until a key that was not held before (bit 7 clear). `A`, bank 0's `R1` and `R7` hold its code (`taps`: *Speedway*, *Computer Programmer*) |
| `$15D` | Next pseudo-random number: bank 1's `R5` and `R6` update, `A` is `R6` |
| `$17C` | Second bank: `A` as two hex digits (`0–15`) at `R3` and `R3 + 8`, `Y = R4`, colour `R6`, for 8244 objects starting at `R1`, via the update queue (`$7F` record of 8 bytes, then 0; 9th bit of each pointer in colour bit 0). Sets port 1 as `$0EC`, then `$134`. Returns `A` and `$3F` with bit 7 set, `R0 = $3F`, `R2 = A`, `R3 + 16` |
| `$1B0` | Second bank: BCD clock with minutes in external RAM `$01` and seconds in `$02`. When frame counter low 6 bits equal `$3B` (once a second), counts down (setting bit 7 of `$3E` at `00:00`) or up (when `$3E.6 = 1`), and queues the four digits to 8244 `$42, $52, $56, $4A` at `Y = R4`, colour `R6`. Otherwise `A = ($3E & $3F) xor $3B` |
| `$1FC` | Second bank: queues `$1B0`'s four clock digits without ticking, with port 1 as-is, then selects 8244 and sets `$3F.7` (`taps`: *Catch the Ball*) |
| `$23A` | Second bank: sets up quads 0 and 1 as a clock frame at `Y = R4`, `X = R3` and `R3 + 8`, colon (`$0A`) in quad 0's second slot and spaces (`$0C`) in the unused slots, colour `R6` (`taps`: *Bowling + Basketball*) |
| `$38F` | Reads a joystick: preserves port 1 in `R0`, sets `P1.3–P1.4` and clears `P1.5, P1.2`, writes `$F0 + R1` to `P2`, reads `INS A,BUS` into `R1`, decodes `R2` (`X`: −1/0/+1), `R3` (`Y`: −1/0/+1), and `F0` (fire), restores port 1 into `A`. Ours takes 2 cycles more for the jump out of the sound page |
| `$3B1` | Packs `R2` (`y`) and `R3` (`x`) low nibbles into `R0 = y * 16 + x`; maps 7 direction pairs (`+1,+1` -> `7` down to `-1,+1` -> `1`) into `R1` with `A = 0`, else `R1 = 0` and `A = R0 xor $1F`. Carry clear. Ours takes 2 cycles more for the jump out of the sound page |
| `$3EA` | Places a character: `R0` slot in 8244, `R3` X, `R4` Y, `R5` character index, `R6` colour (bits 1–3). Computes 9-bit pointer `index * 8 - Y/2` ([the video chip](vdc.md)); at a quad's first character, writes `Y` and `X` to all four; advances `R0` to the next slot |

### Sound

Most cartridges play sound through the BIOS's tune player (`$1A2`) or single-sound routine
(`$04B`).

**The page of sounds and tunes (`$300–$3FF`).** A sound is four bytes starting at its offset:
`$A7`, `$A8`, `$A9`, and `$AA`. A tune is a sequence of 1- or 2-byte commands:

| Command | Second byte | What it does |
|---|---|---|
| `$00–$0F` | | Tune ends (bit 6 of `$3F` cleared); sound keeps playing as-is |
| `$10–$1F` | offset | Jump to offset and execute immediately in the same interrupt |
| `$20–$3F` | | Rest: `$AA = 0` for the low 5 bits' frames |
| `$40–$7F` | value | Write `$AA = value` for the low 6 bits' frames |
| `$80–$FF` | offset | Load the 4-byte sound at offset for the low 7 bits' frames |

**The routines** (all in register bank 0, verified with `odemu-dev notes`):

- **`$1A2`** starts the tune at `A`: `R4 = A`, `R3 = 1`, sets bit 6 of `$3F`, enables interrupts.
- **V-blank work (`$01A`)** decrements `R3` while `$3F.6` is set, and on zero jumps to the
  cartridge's `$40A` with complemented flags in `A`. **`$032`** performs the same check for games
  with custom interrupt handlers and returns. `R3 = 0` counts down through 255 first.
- **`$044`** fetches the command at `R4` into `R1`, the next byte into `R2`, advances `R4` by 1,
  and continues into `$04B`. **`$04A`** enters `$04B` with `R2 = A`.
- **`$04B`** executes the command in `R1` / `R2`, loads the duration into `R3`, advances `R4` past
  any second byte, and ends the interrupt. Each command matches the original's cycle count (23, 13,
  27, 22, and 62 cycles) and write spacing (`$A7–$A9` 9 cycles apart, `$AA` 16 cycles later).
- **Game select** starts the tune at `$4A` while waiting and the key-beep tune at `$56` when a key
  is pressed.

**How the sound page was constructed.** Using a dump of a developer's own console, `odemu-dev notes`
tested each sound offset passed to `$04B` and each tune offset reached by `$044`, recording the
audible 8244 bit stream and duration. `tools/sound-area.py` assembled those observations into the
`$300–$3FF` page source, where all 217 heard bytes agree across every context in which they are
referenced. Offsets occupied by our entry trampolines (`$37F–$390`, `$3B1`, `$3CF`, `$3DD`, `$3EA`)
differ.

### The update queue

Because the 8244 refuses writes to `$00–$9F` while foreground display is on, the BIOS buffers
updates in external RAM and flushes them during the next V-blank. Observed in *Football*
(`compare --watch xram:70 --watch vdc:10`): records grow downward from `$7F`, each starting with a
byte count `n` and a target 8244 address, followed by `n` data bytes stored last-first. When bit 7
of `$3F` is set, the V-blank handler writes each record upward from its target address and clears
bit 7.

### Registers

`$11C` and `$127` use bank 0's `R0` regardless of the caller's active register bank (observed in
*Football*: bank 1's `R0` is preserved while bank 0's `R0` becomes `$A0`).

`docs/development.md` lists the `odemu-dev` commands to reproduce these boundary checks with a dump
of your own console.

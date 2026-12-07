# The BIOS

The Odyssey²'s 8048 has 1 KB of ROM inside it, $000 to $3FF, with the console's own program: the
BIOS. Every cartridge relies on it. odemu has its own (`crates/odemu-core/src/bios/bios.s`), and no
player ever needs the original.

**How ours is made** ([the harness's firmware guide](https://github.com/emuforge/harness/blob/main/guides/firmware.md)):
it is written from what games are seen to do, and from watching the original run, from a dump of a
developer's own console, where it meets the game: the calls from the game, the registers and memory
it is given and gives back, what it writes to the RAMs, the 8244 and the ports, and when. Nothing
inside it is traced, nobody here has disassembled it or read a listing of it, and none of its bytes
are in this repository. `odemu-dev compare` (with the `firmware` feature) does the watching
(`docs/development.md`).

The routines are at the addresses where games call them. Our code at each is our own; how long it
takes and how it stores its state are ours too, except where a game is shown to depend on them.

## How a game meets it

Found with `odemu-dev bios GAME --calls N` and `handoff`, over the library (131 games):

- **Power on:** the BIOS jumps to the cartridge's $400 at once (2 cycles), with nothing set up.
  The cartridge's first instruction is usually `JMP $2C3`: game select.
- **Interrupts.** The 8244's interrupt goes to $003, and the BIOS jumps to the cartridge's $402;
  the timer's to $007 and the cartridge's $404 (Dan Boris, 6.1). Most cartridges' $402 jumps back
  to $009, where the BIOS's own handler begins:
  - **$009** selects register bank 0, which is the BIOS's own during an interrupt (games run in
    bank 1), points R0 at the status register ($A1), reads it into A, and jumps to the
    cartridge's $406.
  - Most cartridges' $406 jumps to **$01A**, the V-blank work: it counts the CPU's RAM byte $3E up
    once a frame, and counts R3 (bank 0) down; when R3 reaches 0 it jumps to the cartridge's $40A,
    and otherwise it returns from the interrupt (RETR) with the interrupted A and R0 as they were.
  - The cartridge's $40A usually jumps to **$044** with A = R4 (bank 0), the place in a tune: it
    plays the next note (the 8244's sound registers $A7-$AA), sets R3 to how many frames it lasts
    and R4 to the next note, and returns from the interrupt.
- **Game select ($2C3):** clears the CPU's RAM $20-$3F, the RAM and the 8244 as $0F1 does (objects
  and the sound registers to 0, characters to $F8), then **$2C8**: display off, the prompt SELECT
  GAME in single characters at Y = $70 from X = $28, each letter in the next colour, display on,
  the tune at $4A, and each frame (with interrupts on) $0B0 until a new key. Then the key's beep,
  the characters cleared, and the cartridge's $408 with register bank 1, the key in A and R1: row
  × 8 + (7 − column) of the keyboard's matrix (key 0 is $07, 1 is $06, 9 is $0E, A is $27, the
  space bar $0B). Bank 1's R3 to R6 are what the prompt's loop leaves ($80, $70, $58, $1A) and bank
  0's R1 and R7 the key. Multi-game cartridges such as Catch the Ball call $2C8 for their own
  select. Ours writes, reads and gives the cartridge the same (`taps`: Alien Invaders - Plus,
  Catch the Ball, from power on to $408).

## Two banks

Ours has a second bank of 1 KB that the original does not have, so that its routines fit: the 8048
of the Odyssey² has no 8243 port expander, and our core takes `MOVD P5,A` inside our BIOS to switch
to the second bank and `MOVD P4,A` to switch back (`crates/odemu-core/src/bus.rs`). The next
instruction comes from the bank switched to, at the next address, so an entry that games call costs
one byte in the first bank, and the routine goes on in the second (`src/bios/bios_ext.s`). An
interrupt always runs in the first bank, and `RETR` goes back to the bank it came from. A dump of
the original has no second bank, and the switch does nothing with it, or for a cartridge.

## The routines

| Address | Games | What it does, as found |
|---|---|---|
| $0B0 | 42 | Reads the keyboard: port 1's bits 3 and 4 set and bit 2 cleared, rows 0 to 5 through port 2 (F0 + row, 10 cycles a row, counted in R2); with a key, 48 reads more (7 cycles each, counted in R2), bank 0's R1 its code (row × 8 + 7 − column), R0 its column's bits and row, A and R7 the code, with bits 7 and 6 when R7 had the same code (still held); with none A and R7 are FF and R0 F6. R2 = 0, R6 the port 1 it gets back. Every key matches the original (`odemu-dev notes --only 0B0 --keys ...`) |
| $0BA | 2 | $0B0's scan from the row in R0 (port 2 = R0), without $0B0's start: the same reads and results. Matches (`taps`: 4 in 1 Row) |
| $0E7 | 110 | Port 1 for the 8244: bit 3 low, bit 4 high, bit 6 low; the others kept |
| $0EC | 104 | Port 1 for the RAM: bit 3 high, bits 4 and 6 low |
| $11C | 85 | Display off: R0 = $A0, A = $A0 with bits 5 and 3 cleared, written back |
| $127 | 78 | Display on: R0 = $A0, A = $A0 with bits 5 and 3 set, written back |
| $134 | 38 | Port 1 for the 8244; R0 = $3F and the CPU's RAM byte $3F gets bit 7; A is it |
| $0F1 | 24 | Port 1 for the 8244, the CPU's RAM $20 to $3F = 0 (the frame counter and the flags too), then $0FE with A = 0. 2368 cycles, as the original's |
| $0FE | 2 | Port 1 for the RAM (bits 3 and 4 high, then 4 and 6 low), the RAM's $FF to $00 = A (the caller's A, not 0) from the top down, then $106. 2231 cycles |
| $102 | 1 | The RAM's $7F to $00 = A with port 1 as it is, then $106. 1709 cycles |
| $106 | 2 | Port 1 for the 8244 (bits 3 and 4 high, then 3 and 6 low), display off, the 8244's $FF to $80 = 0 and $7F to $00 = $F8 from the top down, display on ($A0 = $28), then interrupts on (all four turn them on, seen with `notes --set IE=0`). R0 and R1 end at 0, the flags are kept. 1199 cycles. The writes, registers, RAM and times match the original's (`taps`, `notes --regs`: The Blobbers, Q-Bert, Buraco Negro, Robot City, Frogger) |
| $13D | 21 | Waits for a new key: each frame, as $176 (interrupts on), $0B0, until a key that was not held before (bit 7 clear). A, bank 0's R1 and R7 its code. The same writes and reads as the original's over 320 frames (`taps`: Speedway, Computer Programmer) |
| $15D | 3 | The next random number: bank 1's R5 and R6 change, A is R6 |
| $1B0 | 10 | The clock, in the second bank: minutes in the RAM's $01 and seconds in $02, in BCD. When the frame counter's low 6 bits are $3B (once a second): one second less (00 seconds are 59 and a minute less; at 00:00 bit 7 of the frame counter instead, and the clock stops), or with bit 6 of the frame counter one second more (60 seconds a minute more, 60 minutes 00); then the four digits through the update queue to the 8244's $42, $52, $56 and $4A (2-byte records: pointer and colour, at Y = R4, colour R6). Otherwise A = the counter's low 6 bits xor $3B. Every case matches (`notes --only 1B0 --set 3E=.. --set ram:01=..`) |
| $17C | 11 | In the second bank. A as two digits (its high and low 4 bits, characters 0 to 15) at R3 and R3 + 8, R4, colour R6, for the 8244's objects from R1, through the update queue: a record at $7F of 8 bytes, then 0; the ninth bit of each pointer in the colour's bit 0 (set also when Y / 2 is 0, as the original's subtraction gives). Port 1 as $0EC, then $134. Gives back A and $3F as the flags with bit 7, R0 = $3F, R2 = A, R3 + 16, R5 and R6 the second character's. Every value matches (`notes --only 17C --vary A --set R4=... --set R6=... --regs`) |
| $1FC | 2 | In the second bank. $1B0's four digits through the update queue, without a tick and with port 1 as it is; then port 1 for the 8244 and bit 7 of the flags, as $1B0 ends. Matches (`taps`: Catch the Ball) |
| $23A | 10 | The clock's frame, in the second bank: quads 0 and 1 at Y = R4, X = R3 and R3 + 8, a colon (character $0A) in quad 0's second character and spaces ($0C) in quad 0's fourth and quad 1's third and fourth, colour R6. R0 = $60, R1 = $51, A the colour. Matches (`taps`: Bowling + Basketball) |
| $38F | 91 | Reads a joystick: port 1 kept in R0, its bits 3 and 4 set, then bits 5 and 2 cleared ($9B from $AF); port 2 = $F0 + R1 (the stick, 0 or 1); the bus into R1 (a bit low for each direction held and the button); R2 its X (−1 left, 1 right), R3 its Y (−1 up, 1 down), F0 the button; port 1 back, in A. Every result matches the original's (`notes --only 38F --keys right,left,...`), in its order (`taps`: Football Electronique); ours takes 2 cycles more, for the jump out of the page of sounds |
| $3B1 | 15 | R2 and R3's low 4 bits are y and x (F is -1): R0 = y × 16 + x. When (x, y) is one of 7 steps, R1 is its number and A is 0: (+1, +1) 7, (+1, 0) 6, (+1, −1) 5, (0, −1) 4, (−1, −1) 3, (−1, 0) 2, (−1, +1) 1, tried from 7 down; otherwise R1 = 0 and A = R0 xor $1F, what the last try leaves. Carry clear. 12 cycles and 10 a try (84 with none) in the original; ours 2 more, for the jump out of the page of sounds. Every value matches (`odemu-dev notes --only 3B1 --vary R2 --set R3=... --regs`) |
| $3EA | 42 | Puts a character: R0 its slot in the 8244, R3 X, R4 Y, R5 its number, R6 its colour (bits 1 to 3). The 8244's pointer is number × 8 − Y/2, in 9 bits (the 8244's rule, `vdc.md`); at a quad's first character, Y and X go to all four. Then R0 is the next slot |

### Sound

Most games' sound is the BIOS's: 93 of the 131 start its tunes ($1A2), and 67 play single sounds
through $04B, from frames 1 to 1500 of a scripted run (`odemu-dev bios`).

**The page of sounds and tunes ($300-$3FF).** A sound is four bytes from its place on: $A7, $A8, $A9
and $AA. A tune is commands from its place on, each one or two bytes:

| Command | Second byte | What it does |
|---|---|---|
| $00-$0F | | the tune ends (bit 6 of the flags cleared); the sound goes on as it is |
| $10-$1F | a place | the tune goes on at the place |
| $20-$3F | | a rest: $AA = 0, for the low 5 bits' frames |
| $40-$7F | a value | $AA = the value, for the low 6 bits' frames |
| $80-$FF | a place | the sound at the place, for the low 7 bits' frames |

**The routines**, all with register bank 0 (seen with `odemu-dev notes`, which tries each value that
games pass, and listens to the 8244 afterwards):

- **$1A2** starts the tune at A: R4 = A, R3 = 1, bit 6 of the flags, interrupts on.
- **The V-blank work ($01A)** counts R3 down while bit 6 is set, and at 0 jumps to the cartridge's
  $40A with the flags complemented in A. **$032** does the same for a game that runs its own interrupt,
  and returns. R3 = 0 counts down to 255 first.
- **$044** is where the cartridge's $40A usually goes: the command at R4 to R1, the next byte to R2,
  R4 on by one, and then $04B. **$04A** is $04B with R2 = A.
- **$04B** plays the command in R1 with R2 as its second byte, puts its frames in R3, moves R4 on by one
  more when it has a second byte, and ends the interrupt. A jump (1x) is played at once: R4 and A = R2,
  and the cartridge's $40A, which plays the command there in the same interrupt. The end (0x) clears
  the tune's bit with R1 = $3F, and a rest (2x) leaves R2 = 0. Each command takes the original's time
  (`notes --only 04B --set R1=..`: 23, 13, 27, 22 and 62 cycles), and a sound writes $A7 to $A9 9 cycles
  apart and $AA 16 after them, as the original's.
- **Game select** starts the tune at $4A while it waits, and the tune at $56 (a beep) when a key is
  pressed. The cartridge then starts with the key in bank 0's R7 as well as in A and bank 1's R1.

**How the page was found.** With a dump of a developer's own console, `odemu-dev notes GAME --vary R2
--values ...` played each place that games pass to $04B, and `--only 044 --vary R4` each place of a tune
that games reach; each time the tool listened to the 8244 and wrote down what it heard and the
registers that make that sound. `tools/sound-area.py` put the two lists together into the page, where
every byte agreed with every place that it is heard in (217 bytes are heard; bit 6 of $AA, the noise's
$A7 and what silent places hold are not). The commands for repeating it are at the top of the script.
Places that cover our entries at $37F-$390, $3B1, $3CF, $3DD and $3EA sound different.

**What differs from the original.** Our $04B takes a few more cycles, so a fast sound starts one bit
(0.25 ms) later. R1 holds the command afterwards.

### The update queue

The 8244 refuses writes to its objects while they are shown, so the BIOS keeps updates in the
external RAM and writes them in the next V-blank. Seen in Football (frames 101 to 103, `compare
--watch xram:70` and `--watch vdc:10`): the queue grows down from $7F. Each record's top two bytes
are a count n and an 8244 address, and the n bytes below them are the data, last first. When bit 7
of the flags is set, the V-blank work writes each record, top first (the data to the address
upward), and clears bit 7. Where the queue's bottom is kept is not found yet (not in the registers
or RAM that `compare` shows changing).

### Registers

$11C and $127 use bank 0's R0 whatever bank the caller is in (Football, frame 263: bank 1's R0 kept,
bank 0's set to $A0).

Each row says what was seen; `docs/development.md` has the commands that show it again with a
dump of one's own console.

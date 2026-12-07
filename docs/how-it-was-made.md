# How it was made

AI agents wrote odemu together with a person, in December 2026. It is not a port of another
emulator: the Odyssey 2's processor (forge's `forge-mcs48`), its video and sound chip (the Intel
8244 and 8245), and the console's own program (the BIOS) are written from scratch. This page is for
people who want to do the same for another console, or who want to check how it was done.

The general rules are in [the harness](https://github.com/emuforge/harness/blob/main/guides/from-scratch.md).

## What the person decided, and what agents did

| The person (an owner of emuforge) | Agents |
|---|---|
| to write it from scratch, under **MPL-2.0**, with the 8048 in forge | surveyed what is documented of the console and built `forge-mcs48` from Intel's manual |
| our own 64-character ROM, in the 8244's cells | drew it (`crates/odemu-core/src/charset.rs`) |
| **the BIOS is never disassembled:** it is written from what games do and from the original watched and listened to at the cartridge boundary | built the boundary tools (`odemu-dev`) and wrote our BIOS (`crates/odemu-core/src/bios/`) |
| MAME as a closed box to measure the 8244/8245 against, its source never read | wrote our own test programs (`tools/probe/`) and ran them in MAME and in odemu |
| playtested real games, compared timing and audio against real-hardware recordings, and decided what still looked or sounded wrong | tracked down timing, collision, luminance, XROM, and audio bugs, and wrote the code, tests, lab, and documentation |

The games are the person's own. They stay where they are and are only read.

## Which sources, and why

| Used | Not used |
|---|---|
| Dan Boris's *Odyssey 2 Technical Specs* (v1.1), for the 8244's registers and console wiring | any listing or disassembly of the BIOS, and its raw bytes |
| Intel's *MCS-48 User's Manual*, for the 8048 CPU | the source code of MAME or any other emulator |
| what games call in the BIOS, what they pass, and what they read | any trace of instructions inside the original BIOS |
| MAME, as a closed box, running our own test programs | |
| a developer's own console BIOS dump, watched and listened to strictly at the boundary | |
| real-hardware gameplay recordings, to verify frame pacing, visual timing, and audio timbre | |

## How the 8244 and 8245 were measured

Each part of the chip has a small test program of our own in `tools/probe/` that configures its
registers and draws a pattern or plays a sound. Each probe runs in MAME (as a closed box) and in
odemu, and the resulting frames or audio bits are compared ([the video chip](hw/vdc.md),
[sound](hw/sound.md)). Where Dan Boris's document disagrees with hardware behaviour, closed-box
probes and real games decide:

- `$A0` bit 0 does not assert `/INT` on H-blank (games such as *Blockout!* set bit 0 while polling
  `$A4`/`$A5` with interrupts enabled).
- `$A0` bit 1 has the opposite polarity to Dan Boris's section 4.6: `$A4`/`$A5` follow the beam while
  bit 1 is 1 and latch on the 1-to-0 edge.
- `$A1` bit 0 and `T1` are active-high during H-blank, and `/INT` is level-sensitive until `$A1` is
  read.
- Port 1 bit 7 is active-low luminance boost for background and grid colours (used by *Killer Bees*).
- `$AA` bit 6 does not stop recirculation of the 24-bit sound shift register (*Super Cobra* relies
  on continuous recirculation), and `$AA` bit 7 gates a live shift output bit (*Frogger* bit-bangs
  `$AA` bit 7 to synthesize tones above the 24-bit shift clock).

## How the BIOS is made

The BIOS occupies `$000–$3FF` in the 8048. Games jump into it at many entry points, and
`odemu-dev bios` lists those calls along with the registers passed. With a dump of a developer's
own console, `odemu-dev compare` replays each call with our BIOS from the same machine state and
reports any boundary difference, hiding any value that could leak the original's bytes.

### Listening to its sounds and tunes

Most games play sound through the BIOS's tune player (`$1A2`) or single-sound routine (`$04B`).
`odemu-dev notes` stops a game where it invokes the BIOS note routine, tests each argument value
observed from games from the same state, and listens to the 8244 output bit by bit — recording
silence, noise or tone, shift pattern, rate, volume, and frame duration. From those observations,
`tools/sound-area.py` builds our sound and tune page (`$300–$3FF`) as source code with comments
documenting every heard sound ([the BIOS](hw/bios.md#sound)).

Because game arguments overlap — a sound index can point into the middle of a tune — every shared
byte had to match every context in which it is heard. Where our own entry-point trampolines must sit
at fixed addresses, nearby unused offsets differ.

### What it shows

The game-select prompt (`SELECT GAME`, with one colour per letter) was observed from what the
original writes to the 8244 registers when displaying it, and is drawn by our own code using our
own character set (`crates/odemu-core/src/charset.rs`).

### Its timing

Games poll the 8244 beam position and program the 8048 timer, so a routine that returns the right
registers at the wrong cycle can still alter gameplay. `odemu-dev taps` logs the exact cycle of
every external write and port access on both sides so routines can match the original's timing
where games depend on it.

## What this approach shows, and what it cannot

- **Behaviour that no game exercises is not covered.** A BIOS routine that no observed game calls,
  or whose side effect no game inspects, can still differ.
- **Closed-box probes measure MAME where real hardware was not probed directly.** Real-hardware
  recordings were used to check frame timing and audio spectrum on representative games, but not
  every edge case has been measured on physical silicon.
- **Games that read raw BIOS bytes as data** (for example *Robot City*, *Demon Attack*, *Killer
  Bees*, and *Spider-Man*) see our BIOS bytes rather than the original ROM.

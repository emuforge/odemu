# How it was made

AI agents wrote odemu together with a person, in December 2026. It is not a port of another
emulator: the Odyssey²'s processor (forge's `forge-mcs48`), its video and sound chip, the 8244, and
the console's own program, the BIOS, are written from scratch. This page is for people who want to
do the same for another console, or who want to check how it was done.

The general rules are in [the harness](https://github.com/emuforge/harness/blob/main/guides/from-scratch.md).

## What the person decided, and what agents did

| The person (an owner of emuforge) | Agents |
|---|---|
| to write it from scratch, under **MPL-2.0**, with the 8048 in forge | the survey of what is known of the console, and the 8048 from Intel's manual as known to them |
| our own character set, in the 8244's cells | drew it (`crates/odemu-core/src/charset.rs`) |
| **the BIOS is never disassembled:** it is written from what games do and from the original watched and listened to where it meets the game | the tools that watch and listen, and the routines that they showed |
| MAME as a closed box to measure the 8244 against, its source never read | test programs of our own, run in MAME and in odemu |
| which games to play, and what sounded or looked wrong | wrote all of the code, the tests and these pages |

The games are the person's own. They stay where they are and are only read.

## Which sources, and why

| Used | Not used |
|---|---|
| Dan Boris's Odyssey² technical document, for the 8244's registers and the console's wiring | any listing or disassembly of the BIOS, and its bytes as read from the ROM |
| what games do: what they call in the BIOS, what they pass, what they read | MAME's source, or another emulator's |
| MAME, as a closed box, running our own test programs | |
| the BIOS from a dump of a developer's own console, watched and listened to at the boundary | a trace of what runs inside it |

## How the 8244 was measured

Each part of the chip has a test program of our own, in `tools/probe/`, that sets its registers and
shows or plays something. It runs in MAME and in odemu, and the pictures or the sound are compared bit
for bit ([the picture](hw/README.md), [sound](hw/sound.md)). Where MAME and Dan Boris's document
differ, a game decides: Super Cobra waits on a bit of $A0 the other way round from the document, and
its engine sound needs the sound register to go round whatever $AA's bit 6 says.

## How the BIOS is made

The BIOS is 1 KB in the 8048. Games jump into it at many places, and `odemu-dev bios` lists them over
the whole library, with what each is passed. With a dump of a developer's own console, `odemu-dev
compare` runs each call again with ours from the same state and says where the two differ, hiding any
value that could be the original's own bytes.

### Listening to its sounds and tunes

Most games' sound is the BIOS's: they start its tunes, or name one of its sounds. What the BIOS writes
to the 8244 makes a sound, and the sound can be listened to. `odemu-dev notes` stops a game where it
calls the BIOS's note routine, and plays the routine once for each value that games pass, from the same
state; then it listens to the 8244, a bit at a time, and writes down what it heard: silence, noise or a
tone, its shape, rate and volume, and how many frames the note lasts. From what was heard,
`tools/sound-area.py` writes the BIOS's page of sounds and tunes ($300-$3FF) as our own source, with
each place's sound and each tune's notes as a comment. The sounds and tunes are then the same as the
original's, as heard, and the record says how each was found ([the BIOS](hw/bios.md#sound)).

The places that games name overlap: a game may take a sound from the middle of a tune, or from a place
where the original keeps code. Every byte had to agree with every place it is heard in, and they all
did. Where our own code has to be (the doors that games jump to), the places around it sound different.

### What it shows

The same goes for what the BIOS draws. Game select's prompt, SELECT GAME in a colour for each
letter, was read off the screen, from what the original writes to the 8244 when it shows it, and is
drawn by our own code with our own character set.

### Its time

Games read the 8244's beam position and set the CPU's timer, so a routine that gives the right
values at the wrong time can still change a game. `odemu-dev taps` gives the time of every write and
port access on both sides, and each routine was brought to the original's time where games show it,
by its structure (a timed copy of the character pointer for the digits, the order of the interrupt's
work) or by waiting the difference.

## What it can show, and what it cannot

- **What a game does not show is not there.** A routine that no game calls, or whose result no game
  looks at, can be wrong or missing, and nothing here finds it.
- **MAME is not a real console.** The 8244 is measured against MAME, and nobody here has compared odemu
  with a real Odyssey².
- **Games that read the BIOS's own bytes** (Robot City, Demon Attack, Killer Bees, Spider-Man) see ours.

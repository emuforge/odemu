# Sound

The 8244 (the 8245 on PAL) makes the Odyssey²'s sound: a 24-bit shift register, played one bit
at a time at one of two rates, with a volume from 0 to 15, and noise. There is one voice. odemu
emulates it in `crates/odemu-core/src/sound.rs`.

## The registers

| Register | What it does |
|---|---|
| $A7, $A8, $A9 | The shift register: $A9's bit 0 is played first, then up to $A7's bit 7 |
| $AA bits 0-3 | The volume, linear |
| $AA bit 4 | Noise |
| $AA bit 5 | The fast rate: four times the slow one |
| $AA bit 6 | Nothing seen (below) |
| $AA bit 7 | Sound on |
| $A0 bit 2 | An interrupt, and the status register's bit 2, every 24 bits |

## What was measured, and how

Dan Boris's document (4.10) gives the registers. The rest was measured in MAME, run as a
closed box with the BIOS from a dump of a developer's own console, and test programs of our own
in `tools/probe/sound/`. `tools/sound-probe.sh NAME` plays one in MAME and in odemu and compares
their bits (its first lines say what it needs). In every test program below, odemu plays the
same bits as MAME.

- **Order and rate** (snd1, snd2): the register is played from $A9's bit 0 to $A7's bit 7, and
  round again. A bit lasts 16 lines, and 4 at the fast rate: MAME's bit is 1016.9 µs and 254.2 µs
  on NTSC (983.4 Hz and 3933.6 Hz, Dan Boris's 983 Hz and 3933 Hz), and 1028.5 µs and 257.1 µs on
  PAL (`videopac`). Ours is 16 and 4 of our lines.
- **Volume** (snd9): 16 even steps, 0 silent.
- **The register goes round all the time** (snd141, snd142): with the sound off, it is where it
  would be if it had played.
- **Every 24 bits it needs service** (snd7a, snd8a-d): with the sound on or off, and whatever was
  written to the register meanwhile: a write does not start the count again. The status
  register's bit 2 shows it only while $A0's bit 2 is set, and reading the status register
  clears it.
- **Noise** (snd4-6, snd10a-c, snd12, n1-n5): the register's low 16 bits become a generator.
  As they move down, bit 15 takes bit 0 xor bit 5 (x^16 + x^5 + 1), and bit 0 is played. A
  register of 0 stays silent (snd4, snd6), and the high 8 bits are never played (n2). Noise
  turned on goes on from what the register holds (snd10a), and on at the fast rate from where it
  was (snd10c).

### Bit 6

Dan Boris's document calls $AA's bit 6 recirculation: with it clear, the register would be
played once and the sound would stop. In MAME it changes nothing (snd3 plays as snd1). The BIOS
of a developer's own console sets it for some notes and not for others. odemu does as MAME does,
because of a game: with the bit clear meaning "once", Super Cobra's engine sound stops after the
first explosion and its explosions are cut short, while with the bit doing nothing its sound has
the same shape as MAME's, frame by frame, for 30 seconds of play.

## What is not known

- **The line's length.** MAME's NTSC line is 455 dots of the 8244's clock (the NTSC standard's
  227.5 cycles of the colour carrier) and its frame 263 lines; ours are 456 dots and 262 lines.
  On PAL, MAME's line is 456 dots of a 7.094 MHz clock and its frame 313 lines; ours is 64 µs
  (1135 ticks of 17.73 MHz) and 312 lines. Our sound is so 0.2% lower than MAME's, which nobody
  can hear, and a game's tunes 0.2% longer. Which is right is a question for the picture's timing
  as a whole, and is open.
- **What the high 8 bits hold after noise.** Turned back to a tone without a write, MAME plays
  24 bits that hold the last ones played (n5). odemu leaves the high 8 bits as they were. No game
  is known to do this.
- **The status bit while $A0's bit 2 is clear:** whether it is set and only hidden, and so shows
  when the bit is set later. odemu keeps it and shows it then.
- **The real console.** All of this is MAME's behaviour, and the BIOS's own tunes are played by
  our BIOS ([bios.md](bios.md)). Nobody here has heard a real Odyssey² beside odemu.

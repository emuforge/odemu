# Status

What works today, and what does not. `ROADMAP.md` says what comes next.

- **The machine:** the 8048 (forge's `forge-mcs48`), the 8244's picture (grid, characters, quads,
  sprites, collisions, drawn up to the beam), its status, timing and interrupts, the cartridge's
  banks (2, 4 and 8 KB), the RAM and copy mode, the keyboard and the joysticks. Measured against
  MAME as a closed box with test programs of our own (`docs/hw/vdc.md`); with the developer's own
  BIOS, games' pictures are the same as MAME's.
- **Our BIOS** (`docs/hw/bios.md`) has the interrupt's work, the update queue, game select, the
  keyboard and joystick, the clock, characters, the clears and the cartridge's banks, each checked
  against the original at the boundary, most of them in the original's time. Of the 131 files, 73
  give the same pictures as the original BIOS at frames 300 and 900 of a scripted run, 28 are
  close, 16 differ, and 14 show nothing at those frames with either. Its tunes and sounds are the
  original's, as heard, and game select's prompt is what the original shows
  (`docs/how-it-was-made.md`). Left: the joystick's time ($38F), $3B1's time, and the rest of the
  list in `docs/hw/bios.md`.
- **The app** runs on forge-app: the joystick on a gamepad or the arrows, the keyboard on the
  keyboard. One player's controller drives both sticks while player 2 holds nothing, as games
  read one or the other.
- **Sound:** the 8244's sound plays the same bits as MAME's in our test programs
  (`docs/hw/sound.md`), and with the developer's own BIOS, Super Cobra's sound has the same shape
  as in MAME. With our BIOS, the tunes and sounds are the original's as heard: Super Cobra's sound
  is the same as with the developer's BIOS where the game does the same.
- **Not there:** PAL is untested; The Voice and the chess module.

## Commandments not kept yet

[What every core has to have](https://github.com/emuforge/harness/blob/main/guides/commandments.md),
and what is missing here. Take a row out when a test shows that it is kept.

| | Missing |
|---|---|
| 3 | our BIOS does not run every game yet |
| all | not checked one by one yet: the lab, libretro, movies and the documentation are to come |

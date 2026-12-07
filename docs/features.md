# Features

odemu has the
[base](https://github.com/emuforge/harness/blob/main/guides/commandments.md#the-base)
that every emuforge core has, and emulates the Magnavox Odyssey 2 and Philips Videopac G7000
hardware. **State** is *done*, *started*, *planned*, *to be surveyed*, or *not for this console*
with the reason.

## The base

The app is forge's `forge-app`, so most of the base is shared with every emuforge emulator.

| Feature | State |
|---|---|
| One binary with standard wrapping: standalone, `--core`, C API and libretro | started: standalone and `--core` from forge-app, plus the libretro core (`apps/odemu-libretro`). The C API is not built yet |
| A game from its file on the command line, and the base's options | done, from forge-app: `.bin`, `.rom`, and `.zip` with one of them |
| The menu overlay, from forge: pause, savestates, controls, settings, reset and quit | done, from forge-app. Reset asserts the 8048 reset pin and clears Port 1/Port 2 latches |
| Window and fullscreen, aspect ratio, VSync, frame rate on screen, screenshots | done, from forge-app |
| Sound and volume | done, from forge-app (mono 8244/8245 output duplicated to interleaved stereo) |
| Gamepads on every port, plugged in at any time, and the keyboard | done, from forge-app: two joysticks plus full 48-key membrane keyboard |
| Standard button mapping, with every control able to be mapped again | done, from forge-app: stick directions, fire, and keys 1–4 on a gamepad ([input](hw/input.md#in-the-app)) |
| The console's own saves | not for this console: Odyssey 2 and Videopac cartridges have no battery-backed RAM |
| Ten savestate slots for each game, with pictures, and starting from a state | done: forge-app's slots with odemu's `forge-state` savestates |
| Settings kept between runs, and changed while a game runs | done, from forge-app. Region (`Auto`, `NTSC (Odyssey 2)`, `PAL (Videopac)`) applies at reset |
| Rewind and fast forward, from forge | started: fast forward from forge-app; forge does not have rewind yet |
| 3D picture options | not for this console: it draws in 2D |
| Widescreen | not for this console: it has no widescreen mode |
| Rumble | not for this console: its joysticks have no motors |
| Disc speed | not for this console: it has no drive |
| A choice of CPU | not for this console: there is one 8048 implementation (`forge-mcs48`) |
| Host performance profile | not for this console: the core is lightweight |

## The console's hardware

| Hardware | State |
|---|---|
| Files: `.bin`, `.rom`, and `.zip` | done |
| NTSC (Intel 8244, Odyssey 2) and PAL (Intel 8245, Videopac G7000) | done ([the video chip](hw/vdc.md)) |
| Built-in Odyssey 2 BIOS replacement | done ([the BIOS](hw/bios.md)) |
| Standard 2 KB, 4 KB, and 8 KB banked cartridges | done ([cartridges](hw/cartridges.md)) |
| Philips Videopac 4 KB XROM cartridges | done ([cartridges](hw/cartridges.md#4-kb-xrom-cartridges)) |
| Membrane keyboard (6×8 matrix, 74LS148 encoder) and two joysticks | done ([input](hw/input.md)) |
| *The Voice* speech module (SP0256-019) | planned |
| C7010 Chess module | planned |
| Videopac+ G7400 / Odyssey³ extended graphics (EF9340/EF9341) | to be surveyed |

## Extras

Everything else is an
[extra](https://github.com/emuforge/harness/blob/main/guides/commandments.md#extras):
an optional crate that plugs in. There are none yet. The core exposes its frame as 4-bit palette
indices (`WIDTH × HEIGHT`) alongside its palette table, and mono 16-bit audio samples. Playing back
movies to test the core is the lab's work.

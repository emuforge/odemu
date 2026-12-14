# Features

What the emuforge base, Magnavox Odyssey 2 and Philips Videopac G7000 hardware emulation, and
optional extras cover today.

## The base

| Feature | State |
|---|---|
| Standalone app (`forge-app`), menu, 10 savestate slots, JPEG screenshots, audio, gamepads | Done (Linux, macOS, Windows, Android, iOS) |
| Dual-export Libretro and `forge-c` core (`apps/odemu-libretro`) | Done |
| Zero-import WebAssembly core (`apps/odemu-wasm`) | Done |
| Compatibility lab (`apps/odemu-lab`) | Done |
| Developer CLI, hardware probes, and `forge-firmware` watcher (`apps/odemu-dev`) | Done |
| Fast forward | Done (`forge-app`) |
| Rewind | Planned (shared in `forge`) |
| System RAM exposure (`Console::system_ram`) | Done |
| Cartridge saves | Not for this console (Odyssey 2 / Videopac cartridges have no battery-backed RAM) |

## Console hardware

| Hardware | State |
|---|---|
| Headerless `.bin` and `.rom` cartridges (and inside `.zip`) | Done |
| NTSC (Intel 8244, Odyssey 2) and PAL (Intel 8245, Videopac G7000) | Done ([The video chip](hw/vdc.md)) |
| Built-in 8048 BIOS replacement and original 64-character ROM (no BIOS dump needed) | Done ([The BIOS](hw/bios.md)) |
| Standard 2 KB, 4 KB, and 8 KB banked cartridges | Done ([Cartridges](hw/cartridges.md)) |
| Philips Videopac 4 KB XROM cartridges (`$400..$FFF` code + `$000..$3FF` external data) | Done ([Cartridges](hw/cartridges.md#4-kb-xrom-cartridges)) |
| 6x8 membrane keyboard (74LS148 encoder) and two 4-way single-button joysticks | Done ([Keyboard and joysticks](hw/input.md)) |
| *The Voice* speech module (SP0256-019) | Planned |
| C7010 Chess module | Planned |
| Videopac+ G7400 / Odyssey 3 extended graphics (EF9340/EF9341) | To be surveyed |

## Default-built extras

All extras live in the app layer (`apps/odemu`, zero dependencies in `crates/odemu-core`), are
enabled by default in published builds, and carry zero runtime overhead when off:

| Extra feature | Setting | Purpose |
|---|---|---|
| `phosphor` (`forge-extra-phosphor`) | Frame Mix (Flicker Reduction) | Phosphor persistence / frame-mix blending to soften 30 Hz flicker |
| `overscan` (`forge-extra-overscan`) | Overscan Crop | Crops outer TV overscan borders (`Off`, `Small`, `Medium`, `Large`) |
| `keypad` (`forge-keypad`) | Keyboard Opacity | Translucent `L2`-held `"O2 KEYBOARD"` virtual membrane keyboard overlay (including console `RESET`) |

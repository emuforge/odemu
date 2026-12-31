# Releases

Versioned release notes for odemu. Per-game test results live in the
[compatibility database](https://emuforge.org/emulators/odemu/compatibility/).

## 0.1.2

Shared `forge` runtime upgrade bringing the new standalone mini-frontend pause menu, cross-platform
savestate handling, Android performance hints, and `wasmemu` WebAssembly runtime integration.

- **Shared mini-frontend pause menu:** standalone builds on desktop and mobile now use `forge-app`'s
  in-game pause overlay with 16-language localization (matching OS locale automatically), DPI-aware
  landscape and portrait layouts, savestate slot cards with thumbnails, and mouse, keyboard,
  gamepad, and touch navigation.
- **Cross-platform savestates:** `forge-state` and `forge-app` now support section peek/skip and
  `EMUFORG` auto-unpack for seamless savestate sharing across standalone, `emuforge` frontend,
  `emuserver`, and `wasmemu`.
- **Android performance hints:** picks up `forge-app`'s Android ADPF `APerformanceHint` frame-pacing
  hints.
- **WebAssembly and `wasmemu`:** integrates `forge`'s shared `emuforge-worker.mjs` runtime, 180 ms
  audio ring-buffer latency cap, `soundRate` reporting on every audio packet, `wasmemu-ui.wasm`
  overlay support, and automatic publishing to `wasmemu.emuforge.org`'s `stable` channel.
- **Developer CLI and docs:** `odemu-dev --help` now exits cleanly with status 0, `tools/check.sh`
  runs the `bins` verification step, and documentation covers the full emuforge ecosystem
  (`emuforge` frontend, `emuserver`, and `wasmemu`).

## 0.1.1

The same emulation as 0.1.0, with the newer shared app and core interface from `forge`.

- **Smaller downloads:** the Linux programs, libraries and AppImages have no debug information. CI keeps
  it apart, for reading crash reports.
- **Every button has a default key,** also one that a gamepad does not have.
- **For front ends:** core interface 0.3. A page is told the exact shape of the picture, so a game in a
  browser looks as it does in the app.
- **The app** looks at gamepads less often while there is none, which uses less of the processor.

## 0.1.0 - Alpha baseline

First alpha baseline release of odemu, our pure-Rust Magnavox Odyssey 2 and Philips Videopac
G7000 emulator core and multi-platform app suite under MPL-2.0.

### Supported consoles and formats

- **Consoles:** Magnavox Odyssey 2 (NTSC Intel 8244, ~59.83 Hz) and Philips Videopac G7000
  (PAL Intel 8245, ~49.70 Hz).
- **File formats:** headerless `.bin` and `.rom` cartridge images (2 KB, 4 KB, 8 KB banked, and
  Philips Videopac 4 KB XROM), directly or inside `.zip` archives.
- **No BIOS dump required:** odemu includes our own built-in 8048 BIOS replacement and original
  64-character ROM (`crates/odemu-core/src/bios/`, `charset.rs`).

### Published platforms and packages

- **Linux (`x86_64` and `aarch64`, both `glibc` 2.28+ and `musl`):** standalone `.AppImage` and
  `.tar.gz`, `odemu-lab` tarball, and dual-export libretro + `forge-c` zip.
- **macOS (`universal` arm64 + x86-64):** `odemu.app` zip and dual-export libretro + `forge-c`
  zip with RetroArch install script.
- **Windows (`x86_64`):** portable `odemu.exe` zip (static MSVC CRT) and dual-export libretro +
  `forge-c` zip with RetroArch install script.
- **Android (`arm64`):** signed `.apk` and dual-export `odemu_libretro_android.so` zip.
- **iOS (`arm64`):** unsigned/ad-hoc `.ipa` and `odemu_core.framework` zip.
- **WebAssembly (`wasm32`):** zero-import `odemu.wasm` bundle (`emuforge-wasm.mjs` and
  TypeScript definitions) with native ROM and `.zip` loading.

### Implemented hardware and firmware

- **Intel 8048 CPU (`forge-mcs48`):** all MCS-48 instructions, register banks, `T1` event
  counter/timer, level-sensitive `/INT`, and Port 1 / Port 2 / BUS I/O.
- **Intel 8244 / 8245 VDC (`vdc.rs`, `sound.rs`):** lazy beam-accurate rendering (`360x243`),
  grid, crossing dots, box fill, 12 single characters, 4 quads, 4 sprites (shift and double size),
  original 64-character ROM, mid-frame register writes, display-bit write blocking, `$A2`
  collisions, `P1.7` active-low luminance, and 24-bit shift-register + 16-bit LFSR noise sound
  sampled 3x per scanline (preserving sub-scanline `$AA.7` bit-banged audio).
- **Memory and cartridges:** 128 B external RAM (`$00..$7F`), copy mode (`P1.6`), 2 KB / 4 KB /
  8 KB banked ROMs, and Philips Videopac 4 KB XROM (`$400..$FFF` code + `$000..$3FF` external
  data) with automatic region detection.
- **Built-in BIOS replacement:** game-select screen, tune and sound tables, V-blank update queue,
  clock, keyboard and joystick routines, character helpers, and clear routines verified at the
  boundary via `forge-firmware`.
- **Keyboard and joysticks:** 6x8 membrane keyboard matrix (74LS148 inverted column encoding) and
  two 4-way single-button joysticks.

### Core and app features

- Ten savestate slots per game (`ODCO` v1 / `MC48` v1 / `BUS ` v2 / `8244` v3 via `forge-state`
  with version migration), fast forward, JPEG screenshots, native file picker, and automatic
  NTSC/PAL detection from filename tags and XROM layout.
- Full 48-key host keyboard mapping, single-player dual-stick routing with live **Swap
  Controllers (P1 <-> P2)** toggle, and quick gamepad game-select keys (`1`..`4`).
- Default-built app extras (zero overhead when off): **Frame Mix (Flicker Reduction)** phosphor
  blending, **Overscan Crop**, and the `L2`-held `"O2 KEYBOARD"` virtual membrane keyboard
  overlay (including console `RESET`).
- Dual-export `apps/odemu-libretro` (`retro_*` + `forge-c` v0.2 `emuforge_*` ABI) with bundled
  Odyssey 2 controller SVG/layout assets.

### Known limitations

- Rewind is not yet available in `forge-app`.
- Add-on hardware (*The Voice* SP0256-019 speech module, C7010 Chess module, and Videopac+ G7400
  EF9340/EF9341 extended graphics) is not emulated yet.
- Cartridges that read raw BIOS bytes as data see our BIOS rather than the original ROM, and a
  few BIOS routines take 2 cycles longer due to internal bank switching.

### Links

- [Using odemu](using.md)
- [Status](status.md)
- [Features](features.md)
- [Architecture](architecture.md)
- [Savestates](savestates.md)
- [Releasing](releasing.md)
- [Attribution](../ATTRIBUTION.md)
- [Compatibility database](https://emuforge.org/emulators/odemu/compatibility/)

## 0.0.1

Initial tagged release introducing the dual-export `forge-c` v0.2 + libretro ABI, Odyssey 2
controller layout assets, standard options and default-built extras (`phosphor`, `overscan`,
`keypad`), and multi-platform CI packaging (Linux x86-64 glibc, universal macOS, Windows x86-64,
Android arm64, and WebAssembly). Linux arm64, Alpine musl, and iOS arm64 packages were added
immediately afterward for `0.1.0`.

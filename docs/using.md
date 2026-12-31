# Using odemu

How to run Magnavox Odyssey 2 and Philips Videopac G7000 games, use the 48-key membrane keyboard
and joysticks on keyboard or gamepad, configure settings, manage savestates, and run odemu across
supported platforms.

## Starting a game

odemu opens headerless Odyssey 2 / Videopac cartridge images in `.bin` or `.rom` format, directly
or inside `.zip` archives. No BIOS file is required: odemu boots games with its built-in 8048 BIOS
replacement and 64-character ROM.

- **Graphical picker:** start `odemu` with no arguments (from your desktop menu, Finder/Dock on
  macOS, or the app icon on Android/iOS) to open a native file picker.
- **Command line:**

```sh
odemu path/to/game.bin [options]
```

Common command-line options (shared across `forge-app` emulators):

| Option | Effect |
|---|---|
| `--data-dir DIR` | Override the data folder (settings, controls, states, screenshots) |
| `--fullscreen` | Start in fullscreen and save the setting |
| `--volume N` | Set output volume (`0` to `100`) for this run |
| `--state N\|FILE` | Start directly from savestate slot `0`..`9` or a `.state` file |
| `--log LEVEL` | Log verbosity: `off`, `error`, `warn`, `info` (default), `debug`, `trace` |
| `--frames N` | Exit after `N` frames (for automated runs) |
| `--screenshot-at N` | Save a screenshot at frame `N` |
| `--screenshot-dir DIR` | Directory for screenshots (default: `screenshots/` in the data folder) |
| `--control[=PATH]` | Open a local Unix control socket alongside the window |
| `--core` | Run front-end core mode over stdin/stdout |
| `--install-desktop` | Install the Linux desktop entry and icon in `~/.local/share` |
| `--install-libretro DIR` | Copy the bundled libretro core and `.info` file into `DIR` |
| `--version`, `--help` | Print build version/commit or command-line help |

## Controls

Up to two joysticks plus the full 48-key Odyssey 2 membrane keyboard are supported through
`forge-app`. All gamepad bindings can be customized from the menu's **Controls** page and are
saved to `controls.txt`.

### Emulator hotkeys

| Key / Input | Action |
|---|---|
| `F1`, `Escape`, or gamepad Guide button | Open or close the menu (pauses the game) |
| `F2` / `F4` | Save / load state in the current slot |
| `F6` / `F7` | Previous / next savestate slot (`0` to `9`) |
| `Tab` (hold) | Fast forward |
| `F11`, `Alt+Enter`, or double-click | Toggle fullscreen |
| `F12` | Save a JPEG screenshot |

### Default joystick and keyboard mapping

| Gamepad (by position) | Host keyboard | Odyssey 2 / Videopac control |
|---|---|---|
| D-pad / Left stick | Arrow keys | Joystick directions (`up`, `down`, `left`, `right`) |
| South button | App fire binding | Joystick action button (`fire`) |
| Start / Select / West / North | `1` / `2` / `3` / `4` | Quick game-select keys `1`, `2`, `3`, `4` |
| - | `0`..`9`, `A`..`Z`, `Space`, `.`, `/`, `-`, `=`, `Enter`, `Backspace`, numpad `+ - * /` | Full 48-key membrane keyboard (`Y` = `yes`, `N` = `no`, `Backspace` = `clear`, `Enter` = `enter`, `/` = `?`) |
| `L2` (hold) | (bindable) | On-screen virtual membrane keyboard (`O2 KEYBOARD`) |

### Single-player dual-stick routing and swapping

Because Odyssey 2 and Videopac cartridges differ on whether single-player mode reads joystick 0
(left) or joystick 1 (right), by default (`Swap Controllers = Off`) player 1's stick drives both
ports whenever player 2 is idle. As soon as player 2 presses any direction or fire, both ports
operate independently. Turning **Swap Controllers (P1 <-> P2)** `On` routes Player 1 strictly to
stick 1 and Player 2 to stick 0.

### On-screen virtual membrane keyboard

Hold `L2` (left trigger) on Player 1's gamepad to open the translucent `"O2 KEYBOARD"` overlay.
Navigate keys with the D-pad or left stick and press South (`fire`) to press the highlighted key.
Selecting the overlay's `RESET` key asserts the console's hardware reset (returning to
`SELECT GAME`).

## Settings

Press `F1`, `Escape`, or the gamepad Guide button in standalone mode to open the shared
`forge-app` mini-frontend pause menu. It supports gamepad, keyboard, mouse, and touch navigation
across 16 languages (matching the OS locale automatically), with DPI-aware landscape and portrait
layouts, ten savestate slot cards with thumbnails, and categorized display, audio, core, controls,
and touch settings.

The menu contains shared `forge-app` settings (Fullscreen, Aspect, VSync, Show FPS, Volume) plus
the Odyssey 2 / Videopac and extra settings below (defined in `apps/odemu/src/lib.rs`):

| Setting | Values (default first) | Applies | Notes |
|---|---|---|---|
| Region | `Auto`, `NTSC (Odyssey 2)`, `PAL (Videopac)` | On reset | `Auto` reads region tags from the filename and falls back to PAL for 4 KB XROM cartridges and NTSC otherwise |
| Swap Controllers (P1 <-> P2) | `Off`, `On` | Immediately | Swaps stick 0 and stick 1 routing live |
| Frame Mix (Flicker Reduction) | `Off`, `Subtle`, `Medium`, `Strong` (`phosphor` extra) | Immediately | Phosphor frame-mix blending to soften 30 Hz sprite flicker |
| Overscan Crop | `Off`, `Small`, `Medium`, `Large` (`overscan` extra) | Immediately | Crops outer TV overscan borders |
| Keyboard Opacity | `Low`, `Medium` (default), `High`, `Opaque` (`keypad` extra) | Immediately | Transparency of the `L2`-held `"O2 KEYBOARD"` overlay |

When `Frame Mix`, `Overscan Crop`, and the on-screen keyboard overlay are all off, odemu writes
palette colors directly into screen memory with zero intermediate copies.

## Data directory and savestates

Default location: `$XDG_DATA_HOME/odemu` (or `~/.local/share/odemu`) on Linux, standard app data
paths on macOS and Windows, and app-private storage on Android and iOS.

| Path | Contents |
|---|---|
| `settings.txt`, `controls.txt` | Saved menu settings and controller bindings (`name = value`) |
| `screenshots/` | JPEG screenshots captured with `F12` |
| `states/<game id>/` | Ten savestate slots (`slot0.state`..`slot9.state`) and thumbnail images |

See [Savestates](savestates.md) for the exact `forge-state` envelope and section layout.

## Platform notes and the emuforge ecosystem

- **Linux (x86-64 and arm64, glibc and musl):** Portable `.AppImage` and `.tar.gz` packages.
- **macOS (universal arm64 + x86-64):** Unpack `odemu.app` from the `.zip`. Pre-releases are
  ad-hoc signed; allow once in Privacy & Security or remove `com.apple.quarantine`.
- **Windows (x86-64):** Portable `.zip` with `odemu.exe` (static MSVC CRT).
- **Android (arm64):** Signed `.apk` and `odemu_libretro_android.so` zip for RetroArch.
- **iOS (arm64):** Unsigned/ad-hoc `.ipa` and `odemu_core.framework` zip.
- **WebAssembly (`wasm32`) and [wasmemu](https://emuforge.org/web/):** Zero-import `odemu.wasm`
  module paired with `forge`'s shared `emuforge-worker.mjs` runtime and `wasmemu-ui.wasm`
  in-game overlay. Published automatically to the `stable` and `nightly` channels at
  `wasmemu.emuforge.org` for embedding with `<emuforge-player>` or bundling with `wasmemu-pack`.
- **[emuforge frontend](https://emuforge.org/frontend/):** Multi-system desktop and mobile app
  that fetches odemu's SHA-256-verified `forge-c` core on demand and shares saves and savestates
  with standalone builds.
- **[emuserver](https://emuforge.org/server/):** Self-hosted library server that plays your games
  in any browser via WebAssembly or streams them from the server, pairs with the emuforge app for
  native playback, and syncs saves and savestates across devices.
- **Libretro and `forge-c` (`apps/odemu-libretro`):** Dual-export dynamic library
  (`odemu_libretro.so`, `.dylib`, `.dll`, or `_android.so`) exporting both the libretro ABI
  (`retro_*`) and emuforge's native `forge-c` C ABI (`emuforge_*`), bundled with
  `odemu_libretro.info` and platform RetroArch install scripts.

# odemu

odemu is a Magnavox Odyssey 2 and Philips Videopac G7000 emulator core written in pure Rust. It
opens cartridge images directly: no console BIOS dump is required because odemu includes our own
built-in 8048 BIOS replacement and 64-character ROM.

These pages are built from the `docs/` folder of [the repository](https://github.com/emuforge/odemu)
at `main`. Per-game test results live in the
[compatibility database](https://emuforge.org/emulators/odemu/compatibility/), never in these pages.

## Ecosystem

odemu runs standalone and across the broader [emuforge](https://emuforge.org) ecosystem:

- **[emuforge frontend](https://emuforge.org/frontend/):** one multi-system app for Linux, macOS,
  Windows, Android, and iOS that downloads verified `forge-c` cores on demand and shares battery
  saves and savestates with standalone builds.
- **[emuserver](https://emuforge.org/server/):** self-hosted server for your own game library with
  in-browser play, server streaming, cross-device save sync, and pairing with the emuforge app.
- **[wasmemu](https://emuforge.org/web/):** embeddable WebAssembly player and static packager
  serving odemu's `stable` and `nightly` browser cores at `wasmemu.emuforge.org`.

## Using and building

- **[Using odemu](using.md)**: running games, membrane keyboard and joystick controls, virtual on-screen keyboard, menu settings, extras, savestates, and platform notes.
- **[Status](status.md)**: what subsystems and apps are implemented, commandments remaining, and known gaps.
- **[Features](features.md)**: emuforge base features, Odyssey 2 / Videopac hardware coverage, and optional extras.
- **[Development](development.md)**: building, `tools/check.sh`, `odemu-dev`, `odemu-lab`, hardware probes, and BIOS boundary watching.
- **[Releasing](releasing.md)**: CI workflows, published artifacts for each platform, and local release builds.
- **[Releases](releases.md)**: versioned release notes starting from the `0.1.0` alpha baseline.

## Design

- **[Architecture](architecture.md)**: crates, clocks, memory/port maps, subsystem interactions, lazy beam rendering, and walkthroughs.
- **[Performance](performance.md)**: bit-exact optimization rounds, invariant proofs, verification, and measured frame times.
- **[Savestates](savestates.md)**: `forge-state` file envelope, ordered section table (`ODCO`, `MC48`, `BUS `, `8244`), and version migration rules.
- **[How it was made](how-it-was-made.md)**: owner decisions, agent work, closed-box 8244/8245 probes, BIOS construction, and caveats.

## Hardware and formats

- **[The hardware](hw/README.md)**: system map linking [CPU, memory, and ports](hw/memory.md),
  [The video chip (8244/8245)](hw/vdc.md), [Sound](hw/sound.md), [Cartridges](hw/cartridges.md),
  [Keyboard and joysticks](hw/input.md), and [The BIOS](hw/bios.md).

odemu is our own implementation written from public hardware documentation and closed-box
measurements under the Mozilla Public License 2.0 (`MPL-2.0`). Full credits are in
[Attribution](../ATTRIBUTION.md). No game or original BIOS ROM bytes are included.

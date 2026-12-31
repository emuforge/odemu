<p align="center">
  <img src="assets/logo/odemu-text.svg" alt="odemu" width="420">
</p>

A Magnavox Odyssey 2 and Philips Videopac emulator in Rust, part of
[emuforge](https://emuforge.org), written from scratch from public documents and hardware
measurements.

odemu includes its own BIOS, so you do not need a console BIOS dump: your game files are all
that is required. `docs/status.md` says what works, and `ROADMAP.md` what comes next.

- **Documentation:** <https://emuforge.org/emulators/odemu/docs/>
- **What games do on it:** <https://emuforge.org/emulators/odemu/compatibility/>
- **All-in-one app:** [emuforge](https://emuforge.org/frontend/) runs odemu and every other emuforge core on Linux, macOS, Windows, Android, and iOS.
- **Self-hosted library:** [emuserver](https://emuforge.org/server/) serves your games in any browser, streams from your server, and syncs saves with the emuforge app.
- **In the browser:** [wasmemu](https://emuforge.org/web/) embeds the odemu WebAssembly core on websites and web apps via hosted `stable` and `nightly` channels.
- **To help,** with an agent or without, start from the
  [harness](https://github.com/emuforge/harness).

odemu builds on the research of others, which `ATTRIBUTION.md` credits. You need your own games.
None are here, and please do not ask for any.

MPL-2.0 (`COPYING`).

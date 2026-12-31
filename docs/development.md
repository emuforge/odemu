# Development

How to build, check, run headless tools and hardware probes, watch the original BIOS at the
boundary, and run the compatibility lab locally.

## Prerequisites and checks

odemu targets the Rust toolchain in `rust-toolchain.toml` (Rust `1.90`, edition 2024).

```sh
cargo build --release
cargo test --workspace
./tools/check.sh          # everything CI runs; run before every push
./tools/check.sh clippy   # single stages: format, clippy, tests, bins, licenses, markdown
```

`tools/check.sh` requires `cargo-deny` and `forge-docs`:

```sh
cargo install --locked cargo-deny
cargo install --locked --git https://github.com/emuforge/forge forge-docs
```

To build Rustdoc locally:

```sh
cargo doc --workspace --no-deps --open
```

## Building and running apps

- **Standalone app (`apps/odemu`):**

```sh
cargo run --release -p odemu -- path/to/game.bin
```

- **Dual-export Libretro and `forge-c` library (`apps/odemu-libretro`):**

```sh
cargo build --release -p odemu-libretro
```

- **WebAssembly core (`apps/odemu-wasm`):**

```sh
rustup target add wasm32-unknown-unknown
cargo build --release --target wasm32-unknown-unknown -p odemu-wasm
```

## Developer CLI (`odemu-dev`)

`odemu-dev` provides headless inspection, screenshots, audio capture, bus tracing, and BIOS
diagnostics:

```sh
cargo run --release -p odemu-dev -- run GAME.bin --frames 600
cargo run --release -p odemu-dev -- verify GAME.bin --frames 600 --out /tmp/hashes.bin
cargo run --release -p odemu-dev -- core GAME.bin --frames 600 --out /tmp/core.bin
cargo run --release -p odemu-dev -- reload GAME.bin --frames 1200
cargo run --release -p odemu-dev -- shot GAME.bin --at 120,300 --out /tmp/shot
cargo run --release -p odemu-dev -- wav GAME.bin --frames 300 --out /tmp/sound.wav
cargo run --release -p odemu-dev -- bios GAME.bin --frames 600 --calls 40
cargo run --release -p odemu-dev -- taps GAME.bin --frames 60
cargo run --release -p odemu-dev -- vblanks GAME.bin --frames 10
cargo run --release -p odemu-dev -- handoff GAME.bin
cargo run --release -p odemu-dev -- regs GAME.bin --frames 60
cargo run --release -p odemu-dev -- charset /tmp/o2chars.bin
```

`--plays` applies deterministic keyboard (`1`) and joystick inputs, `--hold F:NAMES` holds
joystick directions (`up`, `down`, `left`, `right`, `fire`, `2up`..`2fire`) or keyboard keys
across frame spans (semicolon-separated), and `--pal` selects the PAL 8245 Videopac machine.
`verify`, `core`, `reload`, and JSON output from `run` match forge's `tools/builds.py`
([Performance](performance.md)).

## Watching the original BIOS

With a dump of **your own** console's BIOS, `odemu-dev` (behind the off-by-default `firmware`
Cargo feature, excluded from every published build) runs it alongside ours and compares calls
strictly at the cartridge boundary without exposing BIOS bytes
([guides/firmware.md](https://github.com/emuforge/harness/blob/main/guides/firmware.md)):

```sh
cargo build --release -p odemu-dev --features firmware
odemu-dev compare GAME --firmware DUMP --frames 2400
```

Over a local game library, `forge`'s `tools/firmware.py` ranks BIOS routines by how many games
differ. `odemu-dev notes GAME --vary R2 --values 18,1C,...` stops where a game first calls the
BIOS note routine (`$04B` by default), tests each argument observed from games, and listens to the
8244 output bit by bit; `tools/sound-area.py` regenerates the `$300..$3FF` sound/tune page from
those recordings.

## Hardware probes

`tools/probe/` holds small test programs exercising 8244/8245 video and sound registers.
`tools/sound-probe.sh NAME` runs a sound probe in MAME (as a closed box) and in odemu and
compares their output bits; [Sound](hw/sound.md) and [The video chip](hw/vdc.md) record what each
probe measured.

## Compatibility lab (`odemu-lab`)

`apps/odemu-lab` runs headless sweeps and determinism checks over your own ROM library via
`forge-sweep` (`apps/odemu-lab/README.md` covers `pack` and full options):

```sh
cargo run --release -p odemu-lab -- list
cargo run --release -p odemu-lab -- steady path/to/game.zip
cargo run --release -p odemu-lab -- sweep path/to/roms/
```

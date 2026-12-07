# Development

You need the Rust toolchain that `rust-toolchain.toml` names.

```
cargo build --release
cargo test --workspace
tools/check.sh          # everything CI runs; before every push
tools/check.sh clippy   # only one part: format, clippy, tests, licenses or markdown
```

`tools/check.sh` also needs two tools:

```
cargo install --locked cargo-deny
cargo install --locked --git https://github.com/emuforge/forge forge-docs
```

## The lab

`apps/odemu-lab` runs headless sweeps and determinism checks over your own ROM library:

```
cargo run --release -p odemu-lab -- list
cargo run --release -p odemu-lab -- steady path/to/game.zip
cargo run --release -p odemu-lab -- sweep path/to/roms/
```

See `apps/odemu-lab/README.md` for `pack` and the full options.

## The libretro core

`apps/odemu-libretro` builds `libodemu_libretro.so` using forge's libretro adapter:

```
cargo build --release -p odemu-libretro
```

You can verify the compiled shared library with `forge-libretro-check` from the `forge` repository
against a game file of your own.

## Watching the original BIOS

With a dump of **your own** console's BIOS, `odemu-dev` (behind the `firmware` feature, off by
default and never included in published builds) runs it alongside ours and compares calls at the
cartridge boundary without exposing its bytes
([the harness's firmware guide](https://github.com/emuforge/harness/blob/main/guides/firmware.md)):

```
cargo build --release -p odemu-dev --features firmware
odemu-dev compare GAME --firmware DUMP --frames 2400
```

Over a library of games, forge's `tools/firmware.py` ranks BIOS routines by how many games differ.

`odemu-dev notes GAME --vary R2 --values 18,1C,...` stops where a game first calls the BIOS's note
routine and tries each value that games are seen to pass (`odemu-dev bios GAME --calls N`),
recording what the 8244 sounds like bit by bit and how long the note lasts. `tools/sound-area.py`
generates the BIOS's sound and tune page (`$300–$3FF`) from those recordings; its header comments
show the exact commands.

## Hardware probes

`tools/probe/` holds small test programs that exercise the 8244/8245 video and sound registers.
`tools/sound-probe.sh NAME` runs a sound probe in MAME (as a closed box) and in odemu and compares
their output bits; [sound](hw/sound.md) and [the video chip](hw/vdc.md) record what each probe
measured.

## Documentation

The documentation is the Markdown in `docs/`, published by emuforge.org. Check it locally with
`forge-docs check .` (also run by `tools/check.sh markdown`). To build Rustdoc locally:

```
cargo doc --workspace --no-deps --open
```

The harness describes [how documentation is written](https://github.com/emuforge/harness/blob/main/guides/documentation.md).

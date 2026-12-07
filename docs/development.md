# Development

You need the Rust toolchain that `rust-toolchain.toml` names.

```
cargo build --release
cargo test --workspace
tools/check.sh          # everything CI runs; before every push
tools/check.sh clippy   # only one of its parts: format, clippy, tests, licenses or markdown
```

`tools/check.sh` also needs two tools:

```
cargo install --locked cargo-deny
cargo install --locked --git https://github.com/emuforge/forge forge-docs
```

## Watching the original

For a console that runs a program of its own (a BIOS, a boot ROM, a chip's firmware): with a dump of
**your own** console, the developer program runs it in place of ours and compares each call with ours
where it meets the game, without showing its bytes
([the harness's rules](https://github.com/emuforge/harness/blob/main/guides/firmware.md)). It is the
`firmware` feature, off by default and in no build that is published:

```
cargo build --release -p odemu-dev --features firmware
odemu-dev compare GAME --firmware DUMP --frames 2400
```

Over many games, forge's `tools/firmware.py` ranks the routines by how many games ours changes.

`odemu-dev notes GAME --vary R2 --values 18,1C,...` stops where the game first jumps to the BIOS's
note routine and tries it with each value: what the 8244 then sounds like, listened to a bit at a
time, the registers that make that sound, and how long the note lasts. Give only values that games
are seen to pass (`odemu-dev bios GAME --calls N`). `tools/sound-area.py` makes the BIOS's page of
sounds and tunes from two such lists; its first lines say how.

## The sound

`tools/sound-probe.sh NAME` plays one of our test programs in `tools/probe/sound/` in MAME and in
odemu, and compares the bits of their sound; its first lines say what it needs. `docs/hw/sound.md`
says what each one shows.

## This documentation

It is the Markdown in `docs/`, and emuforge.org makes the pages. The harness says
[how it is written](https://github.com/emuforge/harness/blob/main/guides/documentation.md).

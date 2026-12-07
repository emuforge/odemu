# odemu-lab (the compatibility lab)

Runs games without a window and with nobody looking, to find out what they do.
What it finds is published through
[odemu-compatibility](https://github.com/emuforge/odemu-compatibility) and shown
on [emuforge.org](https://emuforge.org/emulators/odemu/compatibility/). The
[harness](https://github.com/emuforge/harness) runs it:

```
./harness library odyssey2 FOLDER
./harness sweep odemu --jobs 8
./harness summary odemu
./harness pack odemu
```

```
cargo run --release -p odemu-lab -- help
cargo test -p odemu-lab
```

It is [forge](https://github.com/emuforge/forge)'s lab of stepped consoles
(`forge-sweep`), with what that needs to know of the Magnavox Odyssey² and
Philips Videopac G7000: how a game is read and identified, region selection from
filename tags and 4 KB XROM layout, and the joystick and start keys. Every
command is forge's. It has no `unsafe`.

## Which games

`games.tsv` has the releases that it runs. **A game is known by what is in it,
and not by its file's name:** by the SHA-1 of its data (`odemu_core::lab::identify`).
These cartridges have no header that a dumper added, so it is the SHA-1 of the
whole ROM. It has hashes and names, and no game data.

- **Retail Magnavox Odyssey² and Philips Videopac G7000 cartridges** (all regions:
  USA, Europe, France, Germany, Brazil, Canada), including educational and music
  cartridges sold at retail.
- Not there: prototypes, betas, unlicensed/aftermarket releases, and BIOS dumps.
- A title has one line per unique ROM SHA-1. To add a retail release, run
  `odemu-lab identify FILE` and add its line.

Region selection matches the standalone app's `Auto` setting: European/PAL
filename tags (and untagged 4 KB Videopac XROM cartridges) run on PAL (8245);
NTSC and multi-region `(USA, Europe)` / Brazil (60 Hz PAL-M) releases run on
NTSC (8244).

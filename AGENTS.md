# odemu: rules for agents and humans

odemu is a Magnavox Odyssey 2 and Philips Videopac emulator in Rust, part of
[emuforge](https://emuforge.org), written from scratch. Start from the
[harness](https://github.com/emuforge/harness): it has
[the ten commandments](https://github.com/emuforge/harness/blob/main/guides/commandments.md)
that every core keeps, the
[spec](https://github.com/emuforge/harness/blob/main/guides/spec.md) every
emulator meets, the
[rules](https://github.com/emuforge/harness/blob/main/guides/rules.md), how an
emulator is
[written from scratch](https://github.com/emuforge/harness/blob/main/guides/from-scratch.md),
how a console's own program is
[replaced](https://github.com/emuforge/harness/blob/main/guides/firmware.md),
how it is tested with
[movies](https://github.com/emuforge/harness/blob/main/guides/movies.md), and how
[cores and front ends](https://github.com/emuforge/harness/blob/main/guides/frontends.md)
work together. They all hold here. MUST, SHOULD and MAY are used as in RFC 2119.

- `docs/status.md` says what works, `docs/features.md` which features there are,
  `docs/using.md` how to run and configure it, `docs/releasing.md` what CI builds,
  `docs/savestates.md` the savestate layout, `docs/releases.md` the release notes
  for every version tag, and `ROADMAP.md` what comes next. Keep all of `docs/`
  (`overview.md`, `README.md`, `using.md`, `status.md`, `features.md`,
  `development.md`, `releasing.md`, `releases.md`, `architecture.md`,
  `performance.md`, `savestates.md`, `how-it-was-made.md`, and `hw/*.md`) in sync
  with code changes in the same piece of work (no HTML, no em dashes, no per-game
  compatibility counts, verified with `forge-docs check .`), and update
  `docs/releases.md` on `main` before cutting any version tag
  ([documentation](https://github.com/emuforge/harness/blob/main/guides/documentation.md)).
- `ATTRIBUTION.md` names the documents and measurements odemu rests on. Do not
  read the source code of any other Odyssey², Videopac, 8048, or 8244/8245
  emulator.

## Code

- Every crate has `#![forbid(unsafe_code)]`, except:
  - `apps/odemu`, which uses `#![deny(unsafe_code)]` solely for Android's
    `#[unsafe(no_mangle)] fn android_main` entry point.
  - `apps/odemu-libretro`, which delegates its C ABI exports to `forge_libretro::export!`.
- `crates/odemu-core` is a core that others build on, through emuforge's own
  interface. It has no code for libretro or any other front end. Its settings are
  data. A game can be unloaded and another loaded, and several cores can run at
  once.
- It is published as one binary for each platform: standalone, `--core`, a library
  with the C API, and a libretro core. The app's
  [basics](https://github.com/emuforge/harness/blob/main/guides/frontends.md#the-basics),
  the menu, the wrapping and the button mapping are forge's, and odemu has none of its own.
  The core only gives its controllers and their default mapping, as data. The menu overlay
  is on in standalone mode only.
- The core has the
  [base](https://github.com/emuforge/harness/blob/main/guides/commandments.md#the-base)
  and stays pure. Anything else (HD textures, shaders, frame rate changes, cheats) is an
  [extra](https://github.com/emuforge/harness/blob/main/guides/commandments.md#extras):
  welcome as an optional crate that plugs in, here in `extras/<name>` or elsewhere.
  Nothing in `crates/` depends on it.
- There is one
  [standard build](https://github.com/emuforge/harness/blob/main/guides/commandments.md#the-standard-build),
  and its speed is measured automatically. No Cargo feature or environment
  variable may change what the core does or how fast it is; the app's features for
  extras only leave an extra out. **Switches that development
  or sweeps need are kept.** They are off by default, documented with the tests, and
  in no build that is published or measured.
- The core is deterministic. It reads no clock, random source, file or
  environment variable.
- Savestates use forge's `forge-state`. Each section has a version, and older ones are
  still read. A test records each layout.
- Emulate the hardware. Never recognise a game to treat it specially.
- **What the console itself runs is ours.** No BIOS, boot ROM or firmware is needed, shipped or
  used in a test; our replacement is part of the core. The original can be watched, never read:
  from a dump of a developer's own console, in the developer program behind the `firmware`
  feature, with forge's `forge-firmware`
  ([how](https://github.com/emuforge/harness/blob/main/guides/firmware.md)). It is never disassembled,
  none of its bytes are in the repository, and every change to the replacement says what was seen.
- No guessed behavior without saying so: a comment says what each rule rests on (a document,
  a closed-box measurement, or a guess).
- `//!` on every module and `///` on every public item. Comments say what is
  true now, not how it came to be.

## Tests

- Named as a sentence that must be true. A fix has a test that fails without it.
  No test is weakened to make a check pass.
- Test programs are in git only with a license that allows it, which goes beside them.
- A test that needs a person's own game passes, with a printed note, when it is
  not there.
- The app is [tested as a player sees it](https://github.com/emuforge/harness/blob/main/guides/playbooks/test-app.md).

## Working

- What knows no console and the next emulator needs is made in forge or the
  harness, in the same piece of work, and not here.
- Commit each milestone as it is built once its tests pass. Never squash or
  bundle unrelated changes into a single commit.
- `tools/check.sh` (format, clippy, tests, bins, licenses, markdown) MUST pass
  before every push. Say which checks ran, and which did not.
- Documentation and comments describe what is there, without diaries.
- No AI attribution lines in commits. No comparison with another project.

# Savestates

odemu supports deterministic full-console savestates at any frame boundary through
`Console::save_state` and `Console::load_state` (`crates/odemu-core/src/lib.rs`). The standalone
app provides ten slots per game (`F2` save, `F4` load, `F6`/`F7` select slot) with thumbnail
pictures and `--state N|FILE` startup loading.

## File envelope and encoding

All state serialization uses forge's `forge-state` crate (`StateIo` and `Stateful`): values are
little-endian and unpadded, sequences carry their length, and every section carries a 4-byte ASCII
tag, a version number, and a byte length.

- **Raw core state (`Console::save_state` / libretro / Wasm):** returns the uncompressed
  `StateIo` section stream directly.
- **Standalone `.state` slot files (`forge-app`):** wrapped by `forge_state::pack` with the
  8-byte magic `EMUFORG\x01`, followed by a `FILE` (v1) header section naming `"odemu"`, the
  game's SHA-1 ID, and a 64-bit FNV-1a integrity checksum of the core payload.
  `forge_state::unpack` rejects files belonging to another emulator, another game, or damaged
  bytes before passing the payload to `Console::load_state`.

## Ordered sections

Sections are nested inside the top-level `ODCO` container in a fixed order:

| Order | Tag | Current version | Owning crate | Contents |
|---|---|---|---|---|
| 0 | `ODCO` | 1 | `odemu-core` | Outer container for the Odyssey 2 / Videopac console |
| 1 | `MC48` | 1 | `forge-mcs48` | Intel 8048 CPU registers (`A`, `PC`, `PSW`, `F1`, `DBF`, `MB`), 64 B internal RAM (register banks 0/1, 8-level stack, scratchpad), timer/counter and prescaler, interrupt enables/in-service flags, and cycle counter |
| 2 | `BUS ` | 2 | `odemu-core` | 128 B external RAM (`$00..$7F`), `P1` and `P2` latches, latched `Input` (joysticks and 48-key bitmask), and (v2+) built-in BIOS private `bank` and `saved_bank` |
| 3 | `8244` | 3 | `odemu-core` | All 256 VDC registers, `360x243` palette-indexed picture buffer, `now` tick counter, `line`, `vblank_flag`, `$A2` collision latch (`collided`), latched `$A4`/`$A5`, `luminance` (`P1.7`, v3+), `frame_done`, `frames`, `drawn` beam dot, and nested `Sound` state (24-bit shift register, control, line/bit counters, service flag, live output bit) |

Not stored in a savestate: cartridge ROM bytes, built-in BIOS ROM and 64-character ROM tables,
host controller bindings, and app-level post-processing settings (`Frame Mix`, `Overscan Crop`,
`Keyboard Opacity`, `Swap Controllers`).

## Save and load protocol

1. **Pre-validation and transactional load:** `Console::load_state` first verifies top-level
   framing (`forge_state::check(state)? == [*b"ODCO"]`), clones the live `Console`, decodes into
   the clone, and checks `io.failed()`. Only on complete success does the clone replace live state;
   any malformed, truncated, or wrong-console state leaves the running game untouched.
2. **Backward-compatible section migration:**
   - `BUS ` v1 loads cleanly by leaving `bank` and `saved_bank` at their default `0`.
   - `8244` v1 and v2 load cleanly by skipping the legacy `old_hb` flag (v1/v2), skipping the
     legacy 8-byte collision matrix (v2, resetting `collided = 0`), and defaulting `luminance` to
     `false` (v1/v2).
3. **App filter reset:** After loading a state in `apps/odemu`, the phosphor frame-mix history
   and on-screen keyboard overlay state are reset so frames from before the load do not bleed into
   the restored scene.

## Versioning and testing

- Adding fields appends them under a new section version while keeping deserialization support for
  older versions (`BUS ` v1 -> v2 and `8244` v1 -> v2 -> v3 demonstrate this pattern).
- `odemu-lab steady GAME` verifies bit-for-bit determinism across repeated runs and mid-run
  savestate reloads.

## Limitations

- An explicit unit test pinning `io.shape_hash()` for `ODCO` / `BUS ` / `8244` is not yet in
  place (tracked in [Status](status.md#commandments-not-kept-yet)).
- Savestates captured on NTSC (`8244`) should be restored on NTSC, and PAL (`8245`) on PAL, so
  frame-line counters match the active timing standard.

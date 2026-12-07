# Cartridges

Odyssey 2 and Philips Videopac cartridges contain mask ROM in 2 KB banks (or a 4 KB XROM layout on
selected Videopac releases). Cartridge loading and banking live in
`crates/odemu-core/src/cartridge.rs`.

## File formats

`odemu` opens raw headerless ROM images (`.bin`, `.rom`) or `.zip` archives containing one.
Files up to 8 KB (`4 × 2 KB`) are accepted; non-bank-aligned sizes are padded with `$FF` to the
next power-of-two bank count. Every cartridge is identified by the SHA-1 hash of its raw file bytes
(`Cartridge::sha1`).

## Standard banked cartridges (2 KB, 4 KB, 8 KB)

On standard Odyssey 2 / Videopac boards (Dan Boris, section 2.0):

- The cartridge slot receives 8048 address lines `A0–A9` and `A11`, omitting `A10`.
- The first 1 KB of the selected 2 KB bank appears at `$400–$7FF`, and the second 1 KB appears at
  `$C00–$FFF` (and mirrors at `$800–$BFF` because `A10` is not decoded by standard boards):
  `offset = (address & 0x3FF) | ((address >> 1) & 0x400)`.
- Port 1 bits `P1.0–P1.1` select the active 2 KB bank:
  - **2 KB** (1 bank): `P1.0–P1.1` ignored.
  - **4 KB** (2 banks): `P1.0` selects bank 0 or bank 1. At power-on (`P1 = $FF`), bank 1 is
    selected first.
  - **8 KB** (4 banks): `P1.0–P1.1` select banks 0–3. At power-on (`P1 = $FF`), bank 3 is selected
    first.

## 4 KB XROM cartridges

Several Philips Videopac releases (such as *4 in 1 Row*) use a 4 KB **XROM** board instead of
2×2 KB banking:

- **Linear program space (`$400–$FFF`):** address line `A10` is connected, so 3 KB of program code
  maps linearly from ROM offset `$400` to `$FFF` without bank switching.
- **External data ROM (`$000–$3FF`):** the first 1 KB of the ROM is wired as external data memory,
  read via `MOVX` when `P1.0 = 0`, `P1.4 = 1` (external RAM deselected), and either `P1.3 = 1` or
  copy mode `P1.6 = 1`. The 8-bit `MOVX` address provides `A0–A7`, and `P2.0–P2.1` provide `A8–A9`.

### Detection

`Cartridge::load` identifies a 4 KB XROM purely from the ROM's own layout without a game list:
a 4 KB file whose BIOS interrupt trampoline `JMP $009` (`04 09`) appears at `$402` and **not** at
`$802` (where a standard 2×2 KB cartridge places its power-on bank-1 vectors) is loaded as XROM.

## Region selection in the app

The core itself takes an explicit `Video::Ntsc` or `Video::Pal` setting (`Settings::video`). In the
standalone app (`apps/odemu`) and the lab (`apps/odemu-lab`), the default **Auto** region setting
chooses PAL or NTSC automatically:

1. Inspects parenthesized or bracketed tags in the file name (for example `(Europe)`, `(France)`,
   `(Germany)`, `(PAL)`, `(Videopac)` -> PAL; `(USA)`, `(USA, Europe)`, `(Brazil)`, `(Canada)`,
   `(NTSC)` -> NTSC).
2. If no region tag is present, chooses PAL when `Cartridge::is_xrom()` is true, and NTSC
   otherwise.
3. Selecting **NTSC (Odyssey 2)** or **PAL (Videopac)** in settings overrides automatic detection.

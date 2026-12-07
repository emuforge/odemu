# Roadmap

Where odemu is going, in order. `docs/status.md` says where it is.

1. **The first compatibility sweep and launch.** Publish odemu, run the compatibility lab across a
   full library, review the pictures, and publish the first compatibility results on emuforge.org.
2. **Remaining BIOS edge cases.** Close any remaining timing or routine differences found by
   games and boundary comparisons (`docs/hw/bios.md`).
3. **Add-on hardware:** *The Voice* speech module (SP0256-019) and the C7010 Chess module.
4. **Videopac+ G7400 / Odyssey³** extended graphics (EF9340/EF9341), once surveyed.
5. **App and front-end checks:** test the desktop app as a player sees it, try `--core` and the
   libretro core in front ends, and build the C API.
6. **A speed standard and movies:** movies or deterministic test programs measured automatically
   with limits, and the app measured from core to screen on modest hardware.

It is complete when it keeps all of
[the commandments](https://github.com/emuforge/harness/blob/main/guides/commandments.md).
`docs/status.md` lists those it does not keep yet.

#!/usr/bin/env bash
# sound-probe.sh NAME [SECONDS] [DRIVER]: assembles tools/probe/sound/NAME.s, plays it in MAME (a
# closed box, odyssey2 or videopac) and in odemu, both with the BIOS from a dump of your own
# console, and writes their sound to $OUT/NAME-mame.wav and $OUT/NAME-ours.wav; then compares
# their bits with tools/sound-bits.py. docs/hw/sound.md says what each test program shows.
#
#   ODEMU_FIRMWARE  the dump of your own console's BIOS
#   ODEMU_MAME      a folder for MAME: roms/odyssey2/ (and roms/videopac/) with the dump as
#                   o2bios.rom and our character set as charset_i8244.bin (odemu-dev charset)
#   OUT             where the sound goes (default: target/sound)
set -euo pipefail
cd "$(dirname "$0")/.."
name=$1; secs=${2:-2}; driver=${3:-odyssey2}
out=${OUT:-target/sound}; mkdir -p "$out"; out=$(realpath "$out")
asm=${MCS48_ASM:-../forge/target/release/mcs48-asm}
"$asm" "tools/probe/sound/$name.s" "$out/$name.bin" '$400' '$C00'
(cd "$ODEMU_MAME" && rm -rf cfg && mkdir cfg && timeout 120 mame "$driver" -rompath roms \
  -cart "$out/$name.bin" -video none -nothrottle -skip_gameinfo -seconds_to_run "$secs" \
  -samplerate 192000 -wavwrite "$out/$name-mame.wav" -cfg_directory cfg -nvram_directory cfg \
  >/dev/null 2>&1)
pal=(); [[ $driver == videopac ]] && pal=(--pal)
cargo run -q --release -p odemu-dev --features firmware -- wav "$out/$name.bin" \
  --frames $((secs * 60)) --out "$out/$name-ours.wav" --firmware "$ODEMU_FIRMWARE" "${pal[@]}"
python3 tools/sound-bits.py "$out/$name-mame.wav" "$out/$name-ours.wav"

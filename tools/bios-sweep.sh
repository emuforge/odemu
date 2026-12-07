#!/usr/bin/env bash
# bios-sweep.sh GAMES OUT [BEFORE]: the whole library through odemu-dev, with our BIOS and with the
# original from a dump of your own console, for the loop of docs/hw/bios.md: what each game asks of
# the BIOS on both sides (bios), the pictures at frames 300 and 900 (shot), and every call of the
# original run again with ours from the same state (compare, ranked by forge's tools/firmware.py).
# Then the ranking and a class for each game's pictures, beside BEFORE (an earlier OUT) if given.
#
#   GAMES           a folder of your own games (.zip or .bin); only read
#   OUT             a new folder outside every repository: it names games and holds what the original did
#   ODEMU_FIRMWARE  the dump of your own console's BIOS
#   JOBS            how many at once (default 16)
set -euo pipefail
cd "$(dirname "$0")/.."
games=$(realpath "$1"); out=$(realpath -m "$2"); before=${3:+$(realpath "$3")}
jobs=${JOBS:-16}; fw=${ODEMU_FIRMWARE:?the dump of your own console}
hold="100-110:1;300-500:right;520-700:left;400-410:fire;600-610:fire;800-900:up;900-1000:down;1000-1010:fire"
cargo build -q --release -p odemu-dev --features firmware
dev=$(realpath target/release/odemu-dev)
mkdir -p "$out"/{ours,original}/{bios,pics}
export dev fw hold out
find "$games" -maxdepth 1 \( -name '*.zip' -o -name '*.bin' \) ! -name '*BIOS*' -print0 |
  xargs -0 -P "$jobs" -I{} bash -c '
    g="{}"; n=$(basename "$g"); n=${n%.*}
    nice -n 19 "$dev" bios "$g" --frames 1500 --hold "$hold" > "$out/ours/bios/$n.txt" 2>/dev/null || true
    nice -n 19 "$dev" shot "$g" --at 300,900 --hold "$hold" --out "$out/ours/pics/$n" 2>/dev/null || true
    nice -n 19 "$dev" bios "$g" --frames 1500 --hold "$hold" --firmware "$fw" > "$out/original/bios/$n.txt" 2>/dev/null || true
    nice -n 19 "$dev" shot "$g" --at 300,900 --hold "$hold" --out "$out/original/pics/$n" --firmware "$fw" 2>/dev/null || true'
python3 - "$games" "$hold" "$out/cases.json" <<'PY'
import json, os, sys
games, hold, path = sys.argv[1:]
cases = [{"name": os.path.splitext(f)[0], "args": [os.path.join(games, f), "--frames", "1500", "--hold", hold]}
         for f in sorted(os.listdir(games)) if f.endswith(('.zip', '.bin')) and 'BIOS' not in f]
json.dump(cases, open(path, 'w'))
PY
firmware=${FORGE:-../forge}/tools/firmware.py
python3 "$firmware" run "$dev" "$out/cases.json" "$out/compare" --firmware "$fw" --jobs "$jobs" | tail -1
python3 "$firmware" rank "$out/compare" ${before:+--before "$before/compare"} --top 60 > "$out/rank.txt"
python3 tools/bios-pictures.py "$out" ${before:+"$before"} > "$out/pictures.txt"
tail -1 "$out/pictures.txt"; head -25 "$out/rank.txt"

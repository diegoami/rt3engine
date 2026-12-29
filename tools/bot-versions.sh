#!/usr/bin/env bash
# Two versions of the bot against each other, the same on every machine: games in pairs, each
# version from its own commit (docs/evidence/bot-rights-v1.md).
#
#   tools/bot-versions.sh OLD NEW GAMES PART OUT [CONTROLLER]
#
# OLD and NEW are full commit hashes, GAMES a file with a line `map|seed` for each pair, PART 1, 2
# or 3 of three (every third pair), OUT a folder outside the repository. Each commit is taken out
# into OUT and built there; the checkout this stands in is left alone. It may be stopped and begun
# again. CONTROLLER is what NEW is played by, `objective` if it is not named: a version on trial
# has one of its own, and OLD and NEW may then be the same commit. RT3_BOT_JOBS games run at the same time, 4 if it is not set.
set -euo pipefail
old=${1:?the old commit} new=${2:?the new commit} part=${4:?a part}
games=$(cd "$(dirname "${3:?a list of games}")" && pwd)/$(basename "$3")
out=$(mkdir -p "${5:?a folder}" && cd "$5" && pwd)
controller=${6:-objective}
cd "$(dirname "$0")/.."
: "${RT3_HOME:?begin with . .cache/env.sh}"
for way in old new; do
    [ -x "$out/$way" ] && continue
    commit=${!way}
    mkdir -p "$out/src-$way"
    git archive "$commit" | tar x -C "$out/src-$way"
    (cd "$out/src-$way" && CARGO_TARGET_DIR="$out/target-$way" cargo build --release -p rt3ctl)
    cp "$out/target-$way/release/rt3ctl" "$out/$way"
done
if [ "$controller" = objective ] && cmp -s "$out/old" "$out/new"; then
    echo "Both programs are the same: nothing would be compared." >&2
    exit 1
fi
{
    for way in old new; do
        echo "$way ${!way} program $(sha256sum "$out/$way" | cut -d' ' -f1)"
    done
    echo "new is played by $controller"
    echo "games $(sha256sum "$games" | cut -d' ' -f1)"
    rustc -V
} | tee "$out/build-$part.txt"

play() {
    IFS='|' read -r way map seed <<<"$1"
    local name="$out/$way-${map// /_}-$seed"
    [ -s "$name.json" ] && return
    local by=objective
    [ "$way" = new ] && by=$controller
    if "$out/$way" experiment run --scenario "$map" --seed "$seed" --controller "$by" \
        --output "$name.game" >"$name.part" 2>"$name.err"; then
        mv "$name.part" "$name.json"
        rm -rf "$name.game" "$name.err"
    else
        echo "failed: $1" >&2
    fi
}
export -f play
export out controller
all() { awk -v part="$part" 'NR % 3 + 1 == part { print "old|" $0; print "new|" $0 }' "$games"; }
all | xargs -d '\n' -P "${RT3_BOT_JOBS:-4}" -I{} bash -c 'play "$1"' _ {}
all | python3 -c '
import json, sys
out, part = sys.argv[1:]
rows = []
for line in sys.stdin:
    way, scenario, seed = line.strip().split("|")
    with open(f"{out}/{way}-{scenario.replace(chr(32), chr(95))}-{seed}.json") as file:
        end = json.load(file)["finish"]
    lost, worth = end.get("company_lost_on") or "", end.get("personal_net_worth")
    rows.append([way, scenario, seed, end["result"], lost, worth, end["state_sha256"]])
with open(f"{out}/part-{part}.tsv", "w") as table:
    print("way", "map", "seed", "result", "company lost", "fortune", "state", sep="\t", file=table)
    for row in sorted(rows):
        print(*row, sep="\t", file=table)
print(len(rows), "games")
' "$out" "$part" | tee -a "$out/build-$part.txt"
echo "send: $out/part-$part.tsv and $out/build-$part.txt"

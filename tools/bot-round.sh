#!/usr/bin/env bash
# One part of a round of the bot's games, the same on every machine (docs/evidence/bot-houses-v1.md).
#
#   tools/bot-round.sh ROUND PART OUT     PART is 1, 2 or 3, OUT a folder outside the repository
#
# ROUND `joined`: seeds 7 to 10, the bot on the maps that bind track together, and on the others
# in pairs with and without its way of building there. Each part has a seed of its own and a third
# of the maps of the fourth. ROUND `mine`: seeds 71 to 78, in pairs with and without the rule of a
# mine before a line; a part has the seeds that leave it, divided by three. Begin that one with
# RT3_BOT_JOINED=1 if the first round brings the new way to all maps.
#
# The switches are in docs/evidence/bot-trials/houses-round.patch, which has to be applied. It may
# be stopped and begun again: a game that is there is not played twice. RT3_BOT_JOBS games run at
# the same time, 4 if it is not set.
set -euo pipefail
round=${1:?a round} part=${2:?a part} out=$(mkdir -p "${3:?a folder}" && cd "$3" && pwd)
cd "$(dirname "$0")/.."
: "${RT3_HOME:?begin with . .cache/env.sh}"
patch=docs/evidence/bot-trials/houses-round.patch
same() { git patch-id --stable | cut -d' ' -f1; }
[ "$(git diff HEAD -- crates | same)" = "$(git show "HEAD:$patch" | same)" ] || {
    echo "The crates are not those of the commit with $patch and nothing else." >&2
    exit 1
}
cargo build --release -p rt3ctl
program=${CARGO_TARGET_DIR:-target}/release/rt3ctl
cp "$program" "$out/rt3ctl"
{
    echo "commit $(git rev-parse HEAD)"
    echo "joined everywhere ${RT3_BOT_JOINED:-no}"
    echo "patch $(sha256sum "$patch" | cut -d' ' -f1)"
    echo "program $(sha256sum "$out/rt3ctl" | cut -d' ' -f1)"
    rustc -V
} | tee "$out/build-$round-$part.txt"

bound='Alternate USA|California Island|Central Pacific|Chicago to New York|Crossing the Alps|Dutchlantis|Rhodes Unfinished|Southern Pacific|State of Germany|War Effort'
open='Argentina Opens Up|Britain|British Isles|Coast to Coast|East Coast, USA|East of Mississippi|Eastern Canada|Eastern China|Germantown|Germany|Ireland|Italy|Japan Trembles|Louisiana|Mississippi Valley|New Beginnings|Orient Express|Pacific NW|Poland|Russia|South East Australia|South East USA|Spanish Mainline|Tex-Mex|Texas Tea|Third Republic'

games() {
    local nth=0 map seed
    if [ "$round" = joined ]; then
        for seed in 7 8 9 10; do
            while IFS= read -r map; do
                nth=$((nth + 1))
                [ "$seed" = 10 ] && [ $((nth % 3 + 1)) != "$part" ] && continue
                [ "$seed" != 10 ] && [ $((seed - 6)) != "$part" ] && continue
                echo "as-it-is|$map|$seed"
                case "|$bound|" in *"|$map|"*) ;; *) echo "joined|$map|$seed" ;; esac
            done < <(tr '|' '\n' <<<"$bound|$open")
        done
    else
        for seed in 71 72 73 74 75 76 77 78; do
            [ $((seed % 3 + 1)) = "$part" ] || continue
            while IFS= read -r map; do
                echo "with|$map|$seed"
                echo "without|$map|$seed"
            done <"docs/evidence/bot-trials/houses-round-maps.txt"
        done
    fi
}

play() {
    IFS='|' read -r way map seed <<<"$1"
    local name="$out/$round-$way-${map// /_}-$seed"
    [ -s "$name.json" ] && return
    case $way in
    joined) export RT3_BOT_JOINED=1 ;;
    without) export RT3_BOT_NO_MINE_FIRST=1 ;;
    esac
    if "$out/rt3ctl" experiment run --scenario "$map" --seed "$seed" --controller objective \
        --output "$name.game" >"$name.part" 2>"$name.err"; then
        mv "$name.part" "$name.json"
        rm -rf "$name.game" "$name.err"
    else
        echo "failed: $1" >&2
    fi
}
export -f play
export out round

# The same game first everywhere: it has to end in the same state.
play "check|Germantown|7"
python3 -c 'import json,sys; print("check game", json.load(open(sys.argv[1]))["finish"]["state_sha256"])' \
    "$out/$round-check-Germantown-7.json" | tee -a "$out/build-$round-$part.txt"
games | xargs -d '\n' -P "${RT3_BOT_JOBS:-4}" -I{} bash -c 'play "$1"' _ {}
wanted=$(games | wc -l)
there=$(find "$out" -name "$round-*.json" ! -name "$round-check-*" | wc -l)
echo "$there of $wanted games" | tee -a "$out/build-$round-$part.txt"
python3 - "$out" "$round" "$part" <<'P'
import glob, json, os, sys
out, round_, part = sys.argv[1:]
rows = []
for name in sorted(glob.glob(f"{out}/{round_}-*.json")):
    way, game = os.path.basename(name)[len(round_) + 1:-5], json.load(open(name))["finish"]
    for start in ("as-it-is", "joined", "without", "with", "check"):
        if way.startswith(start + "-"):
            way, rest = start, way[len(start) + 1:]
            break
    scenario, seed = rest.rsplit("-", 1)
    lost, worth = game.get("company_lost_on") or "", game.get("personal_net_worth")
    rows.append([way, scenario.replace("_", " "), seed, game["result"], lost, worth, game["state_sha256"]])
with open(f"{out}/{round_}-part-{part}.tsv", "w") as table:
    print("way", "map", "seed", "result", "company lost", "fortune", "state", sep="\t", file=table)
    for row in rows:
        print(*row, sep="\t", file=table)
P
echo "send: $out/$round-part-$part.tsv and $out/build-$round-$part.txt"

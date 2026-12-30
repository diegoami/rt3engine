#!/usr/bin/env bash
# Plays the games of the list in docs/games-worth-watching.md again, and says which of them no
# longer go as it says. A new version of the bot or of the engine may play another game.
#
#   tools/games-worth-watching.sh OUT     OUT is a folder outside the repository
#
# A game that this same program played there already is not played twice. RT3_BOT_JOBS games run at the same time, 4 if it is
# not set. The numbers and digests are in docs/evidence/bot-trials/worth-watching.tsv.
set -euo pipefail
out=$(mkdir -p "${1:?a folder}" && cd "$1" && pwd)
cd "$(dirname "$0")/.."
: "${RT3_HOME:?begin with . .cache/env.sh}"
list=docs/evidence/bot-trials/worth-watching.tsv
cargo build --release -p rt3ctl
cp "${CARGO_TARGET_DIR:-target}/release/rt3ctl" "$out/rt3ctl"
play() {
    IFS=$'\t' read -r map seed _ <<<"$1"
    local name="$out/${map// /_}-$seed"
    grep -qs "$program" "$name.json" && return
    rm -f "$name.json"
    if "$out/rt3ctl" experiment run --scenario "$map" --seed "$seed" --controller objective \
        --output "$name.game" >"$name.part" 2>"$name.err"; then
        mv "$name.part" "$name.json"
        rm -rf "$name.game" "$name.err"
    else
        echo "failed: $map $seed" >&2
    fi
}
export -f play
program=$(sha256sum "$out/rt3ctl" | cut -d' ' -f1)
export out program
tail -n +2 "$list" | xargs -d '\n' -P "${RT3_BOT_JOBS:-4}" -I{} bash -c 'play "$1"' _ {}
python3 - "$list" "$out" <<'P'
import csv, json, sys

wrong = 0
for game in csv.DictReader(open(sys.argv[1]), delimiter="\t"):
    name = f"{sys.argv[2]}/{game['map'].replace(' ', '_')}-{game['seed']}.json"
    try:
        played = json.load(open(name))
    except OSError:
        wrong += 1
        print("not played", game["map"], game["seed"])
        continue
    trains = [str(year["trains"]) for year in played["years"]]
    finish = played["finish"]
    now = {
        "medal": finish["result"],
        "when": finish["outcome_date"],
        "trains": " ".join(trains[at] for at in (0, 1, 2, 9)),
        "state": finish["state_sha256"],
    }
    same = all(game[key] == value for key, value in now.items())
    wrong += not same
    print("same" if same else "OTHER", game["map"], game["seed"], *now.values(), sep="\t")
sys.exit(1 if wrong else 0)
P

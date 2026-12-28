#!/usr/bin/env bash
# One part of the trial of the bot that plays by the mirror (docs/evidence/bot-mirrored-v1.md).
#
#   tools/bot-mirrored.sh COMMIT PART OUT [LIST]     PART is the 1st or 2nd half of the list, OUT
#                                                    a folder outside the repository, LIST a file
#                                                    of docs/evidence/bot-trials in the commit
#
# Each game of the list is played straight and by the mirror, by the program of the commit. It
# may be stopped and begun again: a game that is there is not played twice. RT3_BOT_JOBS games
# run at the same time, 4 if it is not set. Look at nothing before both parts are whole.
set -euo pipefail
commit=${1:?a commit} part=${2:?a part} list=${4:-mirrored-games.txt} out=$(mkdir -p "${3:?a folder}" && cd "$3" && pwd)
cd "$(dirname "$0")/.."
: "${RT3_HOME:?begin with . .cache/env.sh}"
commit=$(git rev-parse --verify "$commit^{commit}")
rm -rf "$out/src" && mkdir -p "$out/src"
git archive "$commit" | tar -x -C "$out/src"
(cd "$out/src" && CARGO_TARGET_DIR="$out/target" cargo build --release -p rt3ctl)
cp "$out/target/release/rt3ctl" "$out/rt3ctl"
{
    echo "commit $commit program $(sha256sum "$out/rt3ctl" | cut -d' ' -f1)"
    rustc --version
} | tee "$out/build-$part.txt"
play() {
    IFS='|' read -r map seed way <<<"$1"
    local name="$out/${way:-straight}-${map// /_}-$seed" how=()
    [ "$way" = mirrored ] && how=(--mirrored)
    [ -s "$name.json" ] && return
    if "$out/rt3ctl" experiment run --scenario "$map" --seed "$seed" --controller objective \
        "${how[@]}" --output "$name.game" >"$name.part" 2>"$name.err"; then
        mv "$name.part" "$name.json"
        rm -rf "$name.game" "$name.err"
    else
        echo "failed: $1" >&2
    fi
}
export -f play
export out
all() {
    local file="$out/src/docs/evidence/bot-trials/$list"
    awk -v part="$part" -v count="$(wc -l <"$file")" \
        'int(2 * (NR - 1) / count) + 1 == part { print $0 "|"; print $0 "|mirrored" }' "$file"
}
all | xargs -d '\n' -P "${RT3_BOT_JOBS:-4}" -I{} bash -c 'play "$1"' _ {}
all | python3 -c '
import json, sys

out = sys.argv[1]
print("way\tmap\tseed\tresult\tcompany lost\tfortune\tstate")
for line in sys.stdin.read().splitlines():
    name, seed, way = line.split("|")
    way = way or "straight"
    kept = json.load(open(f"{out}/{way}-{name.replace(chr(32), chr(95))}-{seed}.json"))
    end = kept["finish"]
    lost = end["company_lost_on"] or ""
    print(way, name, seed, end["result"], lost, end["personal_net_worth"], end["state_sha256"], sep="\t")
' "$out" >"$out/part-$part.tsv"
echo "$(($(wc -l <"$out/part-$part.tsv") - 1)) games; send $out/part-$part.tsv and $out/build-$part.txt"

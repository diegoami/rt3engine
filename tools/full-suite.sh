#!/usr/bin/env bash
# Every test program of the workspace, built once and run two at a time: the
# tests, assertions and overflow checks of `cargo test --workspace`, at
# opt-level 2, so that the install-backed play-throughs take minutes.
#
#     bash tools/full-suite.sh [OUT]
#
# Needs `.cache/env.sh` (tools/cloud-setup.sh) for the install-backed tests;
# without it they skip themselves, and this says so. OUT (default
# target/full-suite) gets a log for each program. Nothing runs unless the whole
# build succeeded. Exits 1 if a program failed. At the end it lists what tests skipped
# themselves for want of a private file: the numbers count those as passed.
set -uo pipefail
cd "$(dirname "$0")/.." || exit 2
out="${1:-target/full-suite}"
mkdir -p "$out/logs" && out="$(cd "$out" && pwd)" || exit 2
rm -f "$out"/logs/*.log "$out/results" "$out/programs"
if [ -f .cache/env.sh ]; then
  # shellcheck disable=SC1091
  . .cache/env.sh
fi
[ -n "${RT3_HOME:-}" ] || echo "full-suite: RT3_HOME unset; the install-backed tests skip themselves"
funded="$(bash tools/funded-homes.sh "$out/funded" 2>/dev/null)" && eval "$funded"
export CARGO_PROFILE_DEV_OPT_LEVEL=2 CARGO_PROFILE_TEST_OPT_LEVEL=2
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_INCREMENTAL=0
export CARGO_TARGET_DIR="$out/target"
list='
import json, sys
for line in sys.stdin:
    one = json.loads(line)
    if one.get("executable") and one.get("profile", {}).get("test"):
        assert one["profile"]["debug_assertions"] and one["profile"]["overflow_checks"]
        print(one["target"]["name"], one["target"]["kind"][0], one["executable"], one["manifest_path"].rsplit("/", 1)[0], sep="\t")
'
if ! cargo test --workspace --no-run --message-format=json 2>"$out/build.log" | python3 -c "$list" >"$out/programs"; then
  echo "full-suite: the build failed; see $out/build.log" >&2
  exit 1
fi
run_one() {
  local name kind program dir code start id
  IFS=$'\t' read -r name kind program dir <<<"$1"
  id="$(basename "$dir")-$name-$kind"
  start=$(date +%s)
  # The program's own window wants a display; without one these tests skip themselves.
  local display=()
  if [[ "$name" = launcher || "$name" = display ]] && [ -z "${DISPLAY:-}" ] && command -v xvfb-run >/dev/null; then
    display=(xvfb-run -a -s "-screen 0 1280x1024x24 -noreset")
  fi
  # As cargo runs it: in its package's folder.
  (cd "$dir" && CARGO_MANIFEST_DIR="$dir" "${display[@]}" "$program" --test-threads=2 --show-output >"$OUT/logs/$id.log" 2>&1)
  code=$?
  echo "$code $(($(date +%s) - start))s $id $(grep '^test result' "$OUT/logs/$id.log")" >>"$OUT/results"
}
export -f run_one
export OUT="$out"
slow='^(playthrough|rehearsal|mouse_journey|other_scen)'
{ grep -E "$slow" "$out/programs"; grep -vE "$slow" "$out/programs"; } |
  tr '\n' '\0' | xargs -0 -P2 -I{} bash -c 'run_one "$1"' _ {}
all=$(wc -l <"$out/programs")
ran=$(wc -l <"$out/results")
bad=$(awk '$1 != 0' "$out/results" | wc -l)
echo "full-suite $(git rev-parse HEAD): $ran of $all programs ran, $bad failed"
awk '$1 != 0' "$out/results"
for what in passed failed ignored; do
  grep -oE "[0-9]+ $what" "$out/results" | awk -v what="$what" '{ sum += $1 } END { print sum + 0, what }'
done
# A test that wants a private file which is not there says so and passes. Those are no
# passes of anything.
echo "skipped themselves, in whole or in part:"
grep -iE '(^|[^a-z])skipping' "$out"/logs/*.log | sed 's|.*/||' | sort | uniq -c
[ "$bad" -eq 0 ] && [ "$ran" -eq "$all" ]

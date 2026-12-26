#!/bin/sh
# Exercise evidence check with an install path, every save fixture and every
# research input (#446, #449) unset: each optional check must say so and skip.
set -eu

repo_root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
work=$(mktemp -d "${TMPDIR:-/tmp}/evidence-skip-test.XXXXXX")
trap 'rm -rf "$work"' 0

# Replay the checked-in install artifacts. Unexpected producers fail.
fake="$work/cargo"
cat > "$fake" <<'FAKE'
#!/bin/sh
while [ "$#" -gt 0 ] && [ "$1" != "--" ]; do
    shift
done
[ "$#" -gt 0 ] || exit 2
shift
case "$*" in
    'inventory --json') cat docs/evidence/install-inventory-v1.json ;;
    'pk4 list --json') cat docs/evidence/pk4-archives-v1.json ;;
    'models corpus --json') cat docs/evidence/three-dp-corpus-v1.json ;;
    'typed list --json') cat docs/evidence/typed-tables-v1.json ;;
    'map list --json') cat docs/evidence/maps-inventory-v1.json ;;
    'map terrain --all --json') cat docs/evidence/terrain-scan-v1.json ;;
    *) printf 'unexpected evidence producer: %s\n' "$*" >&2; exit 2 ;;
esac
FAKE
chmod +x "$fake"

status=0
output=$(
    unset RT3_SAVE RT3_CONTROL_SAVE RT3_CONTROL_SAVE_2 RT3_TRACK_SAVE
    unset RT3_CONTROL_SAVE_105 RT3_CONTROL_SAVE_106 RT3_CONTROL_SAVE_106_FULL
    unset RT3_HOME_105 RT3_HOME_106 RT3_HOME_106_FULL OPENRT3_REFERENCE RT3_BASELINE_RUNS RT3_ORDER_RUNS \
        RT3_TOWN_RUNS RT3_TRIP_RUNS RT3_EVENT_RUNS RT3_RULES_RUNS RT3_RIVALS_RUNS
    RT3_HOME="$work" CARGO="$fake" sh "$repo_root/tools/evidence.sh" check 2>&1
) || status=$?
if [ "$status" -ne 0 ] ||
    ! printf '%s\n' "$output" |
        grep -Fxq 'RT3_TRACK_SAVE unset; skipping optional save-entry-check'; then
    printf '%s\n' "expected a successful save-entry skip, got exit $status" "$output" >&2
    exit 1
fi
for line in \
    'RT3_HOME_105, RT3_HOME_106 or RT3_HOME_106_FULL unset; skipping install-comparison-check' \
    'RT3_HOME_105, RT3_HOME_106 or RT3_HOME_106_FULL unset; skipping version-differences-check' \
    'RT3_HOME_105, RT3_HOME_106 or RT3_HOME_106_FULL unset; skipping version-cases-check' \
    'RT3_HOME_105 or RT3_HOME_106 unset; skipping community-106-exe-diff-check' \
    'RT3_CONTROL_SAVE_105 unset; skipping optional controlled-save-inventory-105-check' \
    'RT3_CONTROL_SAVE_106 unset; skipping optional controlled-save-inventory-106-check' \
    'RT3_CONTROL_SAVE_106_FULL unset; skipping optional controlled-save-inventory-106-full-check' \
    'RT3_HOME_106 or RT3_HOME_106_FULL unset; skipping profile-catalogues-check' \
    'RT3_CONTROL_SAVE_105 or RT3_BASELINE_RUNS unset; skipping original-baseline-check' \
    'RT3_CONTROL_SAVE_105 or RT3_BASELINE_RUNS unset; skipping fidelity-first-difference-check' \
    'RT3_CONTROL_SAVE_105 or RT3_BASELINE_RUNS unset; skipping save-state-import-check' \
    'RT3_CONTROL_SAVE_105, RT3_TRACK_SAVE or RT3_ORDER_RUNS unset; skipping clock-and-order-check' \
    'RT3_TOWN_RUNS unset; skipping town-change-observed-check' \
    'RT3_TRIP_RUNS unset; skipping cargo-trip-check' \
    'RT3_TRIP_RUNS unset; skipping cargo-trip-engine-check' \
    'RT3_EVENT_RUNS unset; skipping event-case-check' \
    'RT3_RULES_RUNS unset; skipping named-car and rival-industry-played-check' \
    'RT3_RIVALS_RUNS unset; skipping rivals-observed-check' \
    'RT3_LEVEL_RUNS or RT3_RIVALS_RUNS unset; skipping rivals-by-month-and-levels-check' \
    'RT3_RIVALS_RUNS or RT3_TRIP_RUNS unset; skipping events-in-saves-check' \
    'OPENRT3_REFERENCE unset; skipping address-survey-check'; do
    if ! printf '%s\n' "$output" | grep -Fxq "$line"; then
        printf 'expected the research check to skip, missing: %s\n%s\n' "$line" "$output" >&2
        exit 1
    fi
done
printf '%s\n' 'evidence skip regression passed'

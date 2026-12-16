#!/bin/sh
# Exercise evidence check with an install path and every save fixture unset.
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
    RT3_HOME="$work" CARGO="$fake" sh "$repo_root/tools/evidence.sh" check 2>&1
) || status=$?
if [ "$status" -ne 0 ] ||
    ! printf '%s\n' "$output" |
        grep -Fxq 'RT3_TRACK_SAVE unset; skipping optional save-entry-check'; then
    printf '%s\n' "expected a successful save-entry skip, got exit $status" "$output" >&2
    exit 1
fi
printf '%s\n' 'evidence skip regression passed'

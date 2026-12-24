#!/bin/sh
# Makes one save of a fresh *British Isles* start through the original, for a
# research profile (#449): a new scenario on the default map at the default
# difficulty, the briefing dismissed, the default company Great Republic
# started with its $100K, and the game saved at once — the clock still at
# January 1829, nothing built, nothing bought.
#
#   sh tools/oracle/save_start.sh <profile> <save-name> [--work DIR] [--keep DIR]
#
# It is the driver (tools/oracle/drive.py) on one stage file, so the three
# profiles get the same clicks; the capture lock, the staging and the run log
# are its. The save lands in the staged copy's `Saved Games` (never in the
# installation) and is copied to `<keep>/<save-name>.gms`, by default under
# review-tmp/saves. A frame is taken on the way, under the profile's `out/`
# folder, named after the save.
#
# Nothing here waits for the clock: each click waits for the evidence that
# what it clicks is on the screen, and a condition that does not come true
# ends the run (the driver exits with 3 and keeps the screen as
# shot-failed.xwd).
#   - The main menu stands still after 100 s with the sound on and after
#     170 s in a silent run, whose opening film shows nothing: `settle`.
#   - Over the map no whole picture stands still — 3 to 4 % of it changes
#     every second — so each dialog is waited for by the colour around one
#     of its points: `waitfor`, the point and its colour read off frames of
#     the original, each unlike the screen before it.
#   - A save is written in one go: `waitfile` waits until the file exists,
#     holds something and has stopped changing.
#
# A save of that name already in the staged copy would end the wait for this
# one's — and the game would be asking whether to overwrite it — so the
# script refuses to run over one, here or in `<keep>`.
#
# Exits 0 with the save's size and digest; 2 when none was made or the name
# is taken, 3 when a condition did not come true.
#
# What the clicks are, each found in the game and all in window coordinates:
#   Single Player; New Scenario (the first map is British Isles, Easy); Start;
#   the briefing's OK; `<<Start New Company>>`, a list entry that opens only
#   on a double click; OK (Great Republic, $100K of your own money, $1,100K
#   in all); the file button at the foot of the tool column; Save; the name
#   field under the list; Save, which an instant click leaves cold.
set -u
PROFILE=${1:?profile: vanilla-105, community-106 or community-106-full}
NAME=${2:?save name, without folder or extension: letters, digits, - and _}
WORK=${RT3_ORACLE_WORK:-"$(CDPATH= cd -- "$(dirname -- "$0")/../.." && pwd)/review-tmp/oracle"}
KEEP="$(CDPATH= cd -- "$(dirname -- "$0")/../.." && pwd)/review-tmp/saves"
shift 2
while [ $# -gt 0 ]; do
    case $1 in
        --work) WORK=$2; shift 2 ;;
        --keep) KEEP=$2; shift 2 ;;
        *) echo "unknown option: $1" >&2; exit 2 ;;
    esac
done
case $NAME in
    *[!A-Za-z0-9_-]*|'') echo "save name must be letters, digits, - and _" >&2; exit 2 ;;
esac
ROOT="$(CDPATH= cd -- "$(dirname -- "$0")/../.." && pwd)"
# the Wine loader, as the driver finds it
WINE=${WINE:-$(command -v wine || command -v wine64 || echo wine)}
export WINE
SAVED="$WORK/$PROFILE/game/Saved Games/$NAME.gms"
for TAKEN in "$SAVED" "$KEEP/$NAME.gms"; do
    if [ -e "$TAKEN" ]; then
        echo "a save of that name is already there: $TAKEN" >&2
        echo "another name, or remove it: this script does not overwrite a save" >&2
        exit 2
    fi
done
mkdir -p "$KEEP"
OUT="$WORK/$PROFILE/out"
mkdir -p /tmp/opencode
STAGE=$(mktemp /tmp/opencode/rt3-save-start.XXXXXX)
trap 'rm -f "$STAGE"' EXIT
cat > "$STAGE" <<EOF
# The main menu, still: the opening film comes first, and shows nothing in a
# silent run.
settle 240
click 400 238
settle 30
click 400 294
settle 30
# The briefing over the map; each colour is the 7 by 7 pixels around the point
click 400 446
waitfor 387 466 dbc063 60
shot $NAME-1-briefing
click 384 456
waitfor 400 441 1e4d30
shot $NAME-2-list
dblclick 545 443
waitfor 347 444 d5b85a
shot $NAME-3-company-dialog
click 326 458
waitfor 415 452 285831
shot $NAME-4-started
click 197 552
waitfor 433 147 d5bc5a
click 434 136
waitfor 300 347 1f5634
shot $NAME-5-save-dialog
click 390 348
type $NAME
press 335 388
waitfile 120 Saved Games/$NAME.gms
shot $NAME-6-saved
end
EOF
rm -f "$OUT/shot-$NAME-"*.xwd "$OUT/shot-failed.xwd"
python3 "$ROOT/tools/oracle/drive.py" --profile "$PROFILE" --work "$WORK" "$STAGE"
STATUS=$?
if [ "$STATUS" -eq 0 ] && [ ! -s "$SAVED" ]; then
    echo "no save was made: $SAVED is missing or empty (frames: $OUT/shot-$NAME-*.xwd)" >&2
    STATUS=2
fi
[ "$STATUS" -ne 0 ] && exit "$STATUS"
cp "$SAVED" "$KEEP/$NAME.gms"
ls -la "$KEEP/$NAME.gms" | awk '{print $5, "bytes", $9}'
sha256sum "$KEEP/$NAME.gms" | cut -c1-64

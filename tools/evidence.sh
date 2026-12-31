#!/bin/sh
# Install-backed evidence regeneration and verification.
#
# Usage: evidence.sh {check|regen}
#
# Requires RT3_HOME (self-skips with status 0 otherwise) and cargo (or CARGO).
# Artifacts are produced into temporary files and only moved into place after
# the producer succeeds, so a failed producer never truncates a committed
# artifact. In check mode every artifact is compared; any drift or producer
# failure exits non-zero after reporting all of them.

set -u

mode="${1:-}"
RT3_HOME="${RT3_HOME:-}"
RT3_SAVE="${RT3_SAVE:-}"
RT3_CONTROL_SAVE="${RT3_CONTROL_SAVE:-}"
RT3_CONTROL_SAVE_2="${RT3_CONTROL_SAVE_2:-}"
RT3_TRACK_SAVE="${RT3_TRACK_SAVE:-}"
RT3_CONTROL_SAVE_105="${RT3_CONTROL_SAVE_105:-}"
RT3_CONTROL_SAVE_106="${RT3_CONTROL_SAVE_106:-}"
RT3_CONTROL_SAVE_106_FULL="${RT3_CONTROL_SAVE_106_FULL:-}"
CARGO="${CARGO:-cargo}"

if [ "$mode" != "check" ] && [ "$mode" != "regen" ]; then
    echo "usage: evidence.sh {check|regen}" >&2
    exit 2
fi

repo_root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd) || exit 2
cd "$repo_root" || exit 2

# documented_total_line_matches LINE FILES GB — true when LINE states exactly
# these totals: the whole file count and the whole two-decimal GB size, not a
# value that merely contains them as a substring.
documented_total_line_matches() {
    line=$1
    want_files=$2
    want_gb=$3
    files_matches=$(printf '%s\n' "$line" | tr -d ',' | grep -Eo '[0-9]+ files' || true)
    gb_matches=$(printf '%s\n' "$line" | grep -Eo '[0-9]+\.[0-9]+ GB' || true)
    [ -n "$files_matches" ] && [ -n "$gb_matches" ] || return 1
    [ "$(printf '%s\n' "$files_matches" | wc -l | tr -d ' ')" = 1 ] || return 1
    [ "$(printf '%s\n' "$gb_matches" | wc -l | tr -d ' ')" = 1 ] || return 1
    [ "${files_matches%% *}" = "$want_files" ] || return 1
    awk -v a="${gb_matches%% *}" -v b="$want_gb" 'BEGIN { exit (a == b ? 0 : 1) }'
}

# check_doc_totals_file DOC FILES GB — every row in DOC that names the install
# artifact must state exactly these totals; a missing row is drift too, so a
# stale duplicate row cannot hide behind a correct one.
check_doc_totals_file() {
    doc=$1
    want_files=$2
    want_gb=$3
    rows=0
    row_drift=0
    while IFS= read -r line; do
        [ -n "$line" ] || continue
        rows=$((rows + 1))
        if ! documented_total_line_matches "$line" "$want_files" "$want_gb"; then
            echo "documented totals drift: $doc row does not state $want_files files and ~$want_gb GB: $line" >&2
            row_drift=1
        fi
    done <<EOF
$(grep -E '(^|[^A-Za-z0-9._~-])install-inventory-v1\.json([^A-Za-z0-9._~-]|$)' "$doc" || true)
EOF
    if [ "$rows" -eq 0 ]; then
        echo "documented totals drift: $doc has no install-inventory-v1.json row" >&2
        row_drift=1
    fi
    return "$row_drift"
}

# selftest_documented_totals guards the matcher and the row walk against stale
# totals: a value that only contains the expected one, and a stale duplicate
# row behind a correct one, must both be rejected. It runs with the check.
selftest_documented_totals() {
    ok=0
    documented_total_line_matches 'Aggregate installation inventory: 1,175 files, ~2.02 GB;' 1175 2.02 || ok=1
    if documented_total_line_matches 'Aggregate installation inventory: 11,175 files, ~2.02 GB;' 1175 2.02; then
        echo "documented totals self-test: accepted a stale file count" >&2
        ok=1
    fi
    if documented_total_line_matches 'Aggregate installation inventory: 1,175 files, ~12.02 GB;' 1175 2.02; then
        echo "documented totals self-test: accepted a stale size" >&2
        ok=1
    fi
    if documented_total_line_matches 'Aggregate installation inventory: 1,177 files, ~2.02 GB;' 1175 2.02; then
        echo "documented totals self-test: accepted a stale file count" >&2
        ok=1
    fi
    if documented_total_line_matches 'Aggregate installation inventory: 1,175 files, ~2.02 GB, previously 1,177 files;' 1175 2.02; then
        echo "documented totals self-test: accepted two file counts on one row" >&2
        ok=1
    fi
    tmp=$(mktemp "${TMPDIR:-/tmp}/evidence-totals.XXXXXX") || return 2
    printf '%s\n%s\n' \
        '| `install-inventory-v1.json` | 1,175 files, ~2.02 GB |' \
        '| `install-inventory-v1.json` | 11,175 files, ~2.02 GB |' > "$tmp"
    if check_doc_totals_file "$tmp" 1175 2.02 2>/dev/null; then
        echo "documented totals self-test: accepted a stale duplicate row" >&2
        ok=1
    fi
    printf '%s\n' 'no install-inventory-v1.json row here' > "$tmp"
    if check_doc_totals_file "$tmp" 1175 2.02 2>/dev/null; then
        echo "documented totals self-test: accepted a missing row" >&2
        ok=1
    fi
    printf '%s\n' '| `install-inventory-v1xjson` | 1,175 files, ~2.02 GB |' > "$tmp"
    if check_doc_totals_file "$tmp" 1175 2.02 2>/dev/null; then
        echo "documented totals self-test: accepted a near-miss artifact name" >&2
        ok=1
    fi
    for lookalike in \
        'install-inventory-v1.json.bak' \
        'install-inventory-v1.json~' \
        'xinstall-inventory-v1.json'; do
        printf '| `%s` | 1,175 files, ~2.02 GB |\n' "$lookalike" > "$tmp"
        if check_doc_totals_file "$tmp" 1175 2.02 2>/dev/null; then
            echo "documented totals self-test: accepted a lookalike artifact name ($lookalike)" >&2
            ok=1
        fi
    done
    printf '%s\n%s\n' \
        '| `install-inventory-v1.json` | 1,175 files, ~2.02 GB |' \
        '| `install-inventory-v1.json` | 1,175 files, ~2.02 GB |' > "$tmp"
    check_doc_totals_file "$tmp" 1175 2.02 2>/dev/null || ok=1
    rm -f "$tmp"
    [ "$ok" -eq 0 ] || echo "documented totals self-test failed" >&2
    return "$ok"
}

# check_documented_totals verifies the install totals that the evidence README
# and the environment doc state in prose against the committed artifact, so a
# refreshed inventory cannot leave a stale number behind. It needs no
# installation, so it also runs in check mode when RT3_HOME is unset (CI).
check_documented_totals() {
    artifact=docs/evidence/install-inventory-v1.json
    totals=$(awk '
        /"total":/ { intotal = 1; next }
        intotal && /"files":/ { line = $0; gsub(/[^0-9]/, "", line); files = line; next }
        intotal && /"bytes":/ { line = $0; gsub(/[^0-9]/, "", line); bytes = line; exit }
        END { print files, bytes }
    ' "$artifact")
    files=${totals%% *}
    bytes=${totals##* }
    if [ -z "$files" ] || [ -z "$bytes" ]; then
        echo "documented totals: cannot read install totals from $artifact" >&2
        return 2
    fi
    gb=$(awk -v b="$bytes" 'BEGIN { printf "%.2f", b / 1000000000 }')
    drift=0
    for doc in docs/evidence/README.md docs/environment.md; do
        check_doc_totals_file "$doc" "$files" "$gb" || drift=1
    done
    return "$drift"
}

# same_artifact REGENERATED COMMITTED — true when the two files hold the
# same artifact.
#
# The installation inventory names, on its "root" line, the folder that
# RT3_HOME points at. That name is the machine's, not the installation's:
# the installation lives at `.cache/RT3` (docs/artifacts.md), a GOG install
# is named otherwise, and the same bytes sit under both on the owner's two
# machines. So for that one artifact the "root" line is not compared; each
# file must still have exactly one, or they are not the same artifact.
same_artifact() {
    case $2 in
        */install-inventory-v1.json) ;;
        *) cmp -s "$1" "$2" ;;
    esac
    case $2 in
        */install-inventory-v1.json) ;;
        *) return $? ;;
    esac
    roots=$(grep -c '^  "root": ' "$1") || return 1
    [ "$roots" = 1 ] || return 1
    roots=$(grep -c '^  "root": ' "$2") || return 1
    [ "$roots" = 1 ] || return 1
    left=$(mktemp) || return 2
    right=$(mktemp) || { rm -f "$left"; return 2; }
    grep -v '^  "root": ' "$1" > "$left"
    grep -v '^  "root": ' "$2" > "$right"
    cmp -s "$left" "$right"
    result=$?
    rm -f "$left" "$right"
    return "$result"
}

# selftest_same_artifact — the comparison itself, with no installation: two
# files that differ only where a comparison must not look are one artifact,
# and two that differ anywhere else are two.
selftest_same_artifact() {
    ok=0
    dir=$(mktemp -d) || return 2
    inventory=$dir/install-inventory-v1.json
    other=$dir/other-v1.json
    printf '%s\n' '{' '  "root": "Railroad Tycoon 3",' '  "total": 1' '}' > "$dir/a"
    printf '%s\n' '{' '  "root": "RT3",' '  "total": 1' '}' > "$inventory"
    cp "$inventory" "$other"
    printf '%s\n' '{' '  "root": "RT3",' '  "total": 2' '}' > "$dir/c"
    same_artifact "$dir/a" "$inventory" \
        || { echo "same-artifact self-test failed: the folder's name is compared" >&2; ok=1; }
    same_artifact "$dir/c" "$inventory" \
        && { echo "same-artifact self-test failed: a different total is one artifact" >&2; ok=1; }
    same_artifact "$dir/a" "$other" \
        && { echo "same-artifact self-test failed: the folder's name is not compared elsewhere" >&2; ok=1; }
    # An inventory without exactly one "root" line is not the same artifact.
    printf '%s\n' '{' '  "total": 1' '}' > "$dir/d"
    same_artifact "$dir/d" "$inventory" \
        && { echo "same-artifact self-test failed: a missing root is one artifact" >&2; ok=1; }
    rm -rf "$dir"
    [ "$ok" -eq 0 ] || echo "same-artifact self-test failed" >&2
    return "$ok"
}

if [ "$mode" = "check" ]; then
    selftest_documented_totals || exit $?
    selftest_same_artifact || exit $?
    check_documented_totals || exit $?
fi

if [ -z "$RT3_HOME" ]; then
    echo "RT3_HOME unset; skipping evidence-$mode"
    exit 0
fi

if ! command -v "$CARGO" >/dev/null 2>&1; then
    echo "cargo not found (tried CARGO=$CARGO)" >&2
    exit 2
fi

# process [--release] TARGET PRODUCER-ARGS...
#   0 = ok, 1 = drift (check mode), 2 = producer or environment failure.
#   --release builds the producer with --release (the terrain scan walks
#   every map with a validating scanner and is far too slow in debug).
process() {
    release=""
    if [ "${1:-}" = "--release" ]; then
        release="--release"
        shift
    fi
    target=$1
    shift
    tmp=$(mktemp "${target}.tmp.XXXXXX") || return 2
    if ! "$CARGO" run -q $release -p rt3ctl -- "$@" > "$tmp"; then
        echo "evidence producer failed: rt3ctl $*" >&2
        rm -f "$tmp"
        return 2
    fi
    finish "$target" "$tmp"
}

# finish TARGET TMP — in check mode compares TMP with TARGET; otherwise moves
# it into place.   0 = ok, 1 = drift (check mode), 2 = failure.
finish() {
    target=$1
    tmp=$2
    if [ "$mode" = "check" ]; then
        if same_artifact "$tmp" "$target"; then
            rm -f "$tmp"
            return 0
        fi
        echo "evidence drift: $target (run make evidence-regen)" >&2
        rm -f "$tmp"
        return 1
    fi
    if mv "$tmp" "$target"; then
        echo "regenerated $target"
        return 0
    fi
    return 2
}

# produce TARGET COMMAND... — the same for a tool that writes its report to
# standard output (the research comparisons of #446 and #449). A tool that
# exits non-zero could not measure (a missing input, a reference at another
# revision than the one asked for): that is a failure, never a pass.
produce() {
    target=$1
    shift
    tmp=$(mktemp "${target}.tmp.XXXXXX") || return 2
    if ! "$@" > "$tmp"; then
        echo "evidence producer failed: $*" >&2
        rm -f "$tmp"
        return 2
    fi
    # Python ends a printed line with a carriage return too on Windows (#768).
    tr -d '\r' < "$tmp" > "$tmp.lf" && mv "$tmp.lf" "$tmp" || return 2
    finish "$target" "$tmp"
}

status=0
process docs/evidence/install-inventory-v1.json inventory --json || status=$?
process docs/evidence/pk4-archives-v1.json pk4 list --json || status=$?
process docs/evidence/three-dp-corpus-v1.json models corpus --json || status=$?
process docs/evidence/typed-tables-v1.json typed list --json || status=$?
process docs/evidence/maps-inventory-v1.json map list --json || status=$?
process --release docs/evidence/terrain-scan-v1.json map terrain --all --json || status=$?
if [ -n "$RT3_SAVE" ]; then
    process --release docs/evidence/save-inventory-v1.json save inspect --path "$RT3_SAVE" --json || status=$?
else
    echo "RT3_SAVE unset; skipping optional save-inventory-$mode"
fi
if [ -n "$RT3_CONTROL_SAVE" ]; then
    process --release docs/evidence/controlled-save-inventory-v1.json save inspect --path "$RT3_CONTROL_SAVE" --json || status=$?
else
    echo "RT3_CONTROL_SAVE unset; skipping optional controlled-save-inventory-$mode"
fi
if [ -n "$RT3_TRACK_SAVE" ]; then
    process --release docs/evidence/save-entry-v1.json sim boot --save "$RT3_TRACK_SAVE" --months 24 --station 0:Bath --station 1:Gloucester --json || status=$?
else
    echo "RT3_TRACK_SAVE unset; skipping optional save-entry-$mode"
fi
if [ -n "$RT3_CONTROL_SAVE" ] && [ -n "$RT3_CONTROL_SAVE_2" ]; then
    process --release docs/evidence/controlled-save-diff-v1.json save diff --path-a "$RT3_CONTROL_SAVE" --path-b "$RT3_CONTROL_SAVE_2" --json || status=$?
else
    echo "RT3_CONTROL_SAVE_2 unset; skipping optional controlled-save-diff-$mode"
fi

# A start through the original, made by one procedure for all three profiles
# (tools/oracle/save_start.sh, #449): the inventory of the vanilla-105 one
# where it is named, and of the two community starts (9901, #454).
if [ -n "$RT3_CONTROL_SAVE_105" ]; then
    process --release docs/evidence/controlled-save-inventory-105-v1.json save inspect --path "$RT3_CONTROL_SAVE_105" --json || status=$?
else
    echo "RT3_CONTROL_SAVE_105 unset; skipping optional controlled-save-inventory-105-$mode"
fi
if [ -n "$RT3_CONTROL_SAVE_106" ]; then
    process --release docs/evidence/controlled-save-inventory-106-v1.json save inspect --path "$RT3_CONTROL_SAVE_106" --json || status=$?
else
    echo "RT3_CONTROL_SAVE_106 unset; skipping optional controlled-save-inventory-106-$mode"
fi
if [ -n "$RT3_CONTROL_SAVE_106_FULL" ]; then
    process --release docs/evidence/controlled-save-inventory-106-full-v1.json save inspect --path "$RT3_CONTROL_SAVE_106_FULL" --json || status=$?
else
    echo "RT3_CONTROL_SAVE_106_FULL unset; skipping optional controlled-save-inventory-106-full-$mode"
fi

# The research comparisons (#446, #449): derived metadata of installations
# and of the external reference. Each skips itself without its own inputs,
# and a skipped check is no pass. The installation audit is #449's;
# the executable diff and the address survey are #446's.
if [ -n "${RT3_HOME_105:-}" ] && [ -n "${RT3_HOME_106:-}" ] && [ -n "${RT3_HOME_106_FULL:-}" ]; then
    produce docs/evidence/install-comparison-v1.json python3 tools/install-audit.py \
        --root "vanilla-105=$RT3_HOME_105" --root "community-106=$RT3_HOME_106" \
        --root "community-106-full=$RT3_HOME_106_FULL" || status=$?
    produce docs/evidence/version-differences-v1.json python3 tools/version-register.py \
        --root "vanilla-105=$RT3_HOME_105" --root "community-106=$RT3_HOME_106" \
        --root "community-106-full=$RT3_HOME_106_FULL" || status=$?
    produce docs/evidence/version-cases-v1.json python3 tools/version-cases.py \
        --root "vanilla-105=$RT3_HOME_105" --root "community-106=$RT3_HOME_106" \
        --root "community-106-full=$RT3_HOME_106_FULL" || status=$?
else
    echo "RT3_HOME_105, RT3_HOME_106 or RT3_HOME_106_FULL unset; skipping install-comparison-$mode"
    echo "RT3_HOME_105, RT3_HOME_106 or RT3_HOME_106_FULL unset; skipping version-differences-$mode"
    echo "RT3_HOME_105, RT3_HOME_106 or RT3_HOME_106_FULL unset; skipping version-cases-$mode"
fi
if [ -n "${RT3_HOME_105:-}" ] && [ -n "${RT3_HOME_106:-}" ]; then
    produce docs/evidence/community-106-exe-diff-v1.json python3 tools/exe-diff.py \
        --base "$RT3_HOME_105/RT3.exe" --other "$RT3_HOME_106/RT3.exe" \
        --label vanilla-1.05 --label community-1.06 || status=$?
else
    echo "RT3_HOME_105 or RT3_HOME_106 unset; skipping community-106-exe-diff-$mode"
fi
if [ -n "${RT3_HOME_106:-}" ] && [ -n "${RT3_HOME_106_FULL:-}" ]; then
    produce docs/evidence/profile-catalogues-v1.json "$CARGO" run -q --release -p rt3-kit --example profile_catalogues || status=$?
else
    echo "RT3_HOME_106 or RT3_HOME_106_FULL unset; skipping profile-catalogues-$mode"
fi
# How far the original agrees with itself (#437), from two runs' private saves.
if [ -n "$RT3_CONTROL_SAVE_105" ] && [ -n "${RT3_BASELINE_RUNS:-}" ]; then
    produce docs/evidence/original-baseline-105-v1.json python3 tools/oracle/baseline.py \
        "$RT3_CONTROL_SAVE_105" "$RT3_BASELINE_RUNS/a/vanilla-105" "$RT3_BASELINE_RUNS/b/vanilla-105" || status=$?
    # The engine beside those runs, from the same save (#438); half a minute.
    produce docs/evidence/fidelity-first-difference-105-v1.json python3 tools/fidelity-compare.py \
        "$RT3_CONTROL_SAVE_105" --runs "$RT3_BASELINE_RUNS" || status=$?
    produce docs/evidence/save-state-import-105-v1.json python3 tools/fidelity-compare.py \
        "$RT3_CONTROL_SAVE_105" --runs "$RT3_BASELINE_RUNS" --import-state || status=$?
else
    echo "RT3_CONTROL_SAVE_105 or RT3_BASELINE_RUNS unset; skipping original-baseline-$mode"
    echo "RT3_CONTROL_SAVE_105 or RT3_BASELINE_RUNS unset; skipping fidelity-first-difference-$mode"
    echo "RT3_CONTROL_SAVE_105 or RT3_BASELINE_RUNS unset; skipping save-state-import-$mode"
fi
# When the original does what, watched in four runs, and the engine beside it
# (#439); about a minute.
if [ -n "$RT3_CONTROL_SAVE_105" ] && [ -n "$RT3_TRACK_SAVE" ] && [ -n "${RT3_ORDER_RUNS:-}" ]; then
    produce docs/evidence/clock-and-order-105-v1.json python3 tools/clock-compare.py --runs "$RT3_ORDER_RUNS" \
        --quiet "$RT3_CONTROL_SAVE_105" --track "$RT3_TRACK_SAVE" || status=$?
else
    echo "RT3_CONTROL_SAVE_105, RT3_TRACK_SAVE or RT3_ORDER_RUNS unset; skipping clock-and-order-$mode"
fi

# How often the original's towns gain and lose buildings (#494), from the kept
# saves of eleven private runs.
if [ -n "${RT3_TOWN_RUNS:-}" ]; then
    produce docs/evidence/town-change-observed-105-v1.json python3 tools/town-change.py "$RT3_TOWN_RUNS/quiet" \
        --also "$RT3_TOWN_RUNS/after" --also "$RT3_TOWN_RUNS/track" || status=$?
else
    echo "RT3_TOWN_RUNS unset; skipping town-change-observed-$mode"
fi
# One cargo from its purchase to its delivery in the original (#440), from the
# kept saves of four private runs; about three minutes.
if [ -n "${RT3_TRIP_RUNS:-}" ]; then
    produce docs/evidence/cargo-trip-105-v1.json python3 tools/cargo-trip.py read \
        "$RT3_TRIP_RUNS/a" "$RT3_TRIP_RUNS/b" --control "$RT3_TRIP_RUNS/control" \
        --watch "$RT3_TRIP_RUNS/w/watch-w-trip.json" || status=$?
    produce docs/evidence/cargo-trip-engine-105-v1.json python3 tools/cargo-trip-engine.py \
        "$RT3_TRIP_RUNS" || status=$?
    # The same way timed, here and there (#567).
    trace=$(mktemp) || exit 2
    if "$CARGO" run -q --release -p rt3ctl --example cargo_trip_trace -- "$RT3_HOME" "$RT3_TRIP_RUNS/b/b-built.gms" trip > "$trace"; then
        produce docs/evidence/one-way-105-v1.json python3 tools/one-way.py "$RT3_TRIP_RUNS/a" "$RT3_TRIP_RUNS/b" --engine "$trace" || status=$?
    else
        status=1
    fi
    rm "$trace"
else
    echo "RT3_TRIP_RUNS unset; skipping cargo-trip-$mode"
    echo "RT3_TRIP_RUNS unset; skipping cargo-trip-engine-$mode"
fi
# Two event rules that 1.06 changes, played in both programs (#455), from the
# kept saves of four private runs.
if [ -n "${RT3_EVENT_RUNS:-}" ]; then
    produce docs/evidence/event-case-105-106-v1.json python3 tools/event-case.py read \
        "$RT3_EVENT_RUNS/105-1" "$RT3_EVENT_RUNS/105-2" \
        "$RT3_EVENT_RUNS/106-1" "$RT3_EVENT_RUNS/106-2" || status=$?
else
    echo "RT3_EVENT_RUNS unset; skipping event-case-$mode"
fi
# A car told one cargo by name, and when a rival looks for industry, in both
# programs (#455), from the kept saves of eight private runs.
if [ -n "${RT3_RULES_RUNS:-}" ]; then
    produce docs/evidence/named-car-105-106-v1.json python3 tools/named-car.py read \
        "$RT3_RULES_RUNS/named-car/105-1" "$RT3_RULES_RUNS/named-car/105-2" \
        "$RT3_RULES_RUNS/named-car/106-1" "$RT3_RULES_RUNS/named-car/106-2" || status=$?
    produce docs/evidence/rival-industry-played-105-106-v1.json python3 tools/rival-industry.py read \
        "$RT3_RULES_RUNS/rival-industry/105-1" "$RT3_RULES_RUNS/rival-industry/105-2" \
        "$RT3_RULES_RUNS/rival-industry/106-1" "$RT3_RULES_RUNS/rival-industry/106-2" || status=$?
else
    echo "RT3_RULES_RUNS unset; skipping named-car and rival-industry-played-$mode"
fi
# What rivals pay on Expert beside Normal (#577), from the tables of three games
# that are kept here; no private file.
produce docs/evidence/level-rivals-105-v1.json python3 tools/level-rivals.py Expert \
    docs/evidence/rival-money-y3-105-v1.json --beside docs/evidence/rival-money-g1-105-v1.json \
    docs/evidence/rival-money-g2-105-v1.json || status=$?
# Other companies in new games of the original (#494, #538).
if [ -n "${RT3_RIVALS_RUNS:-}" ]; then
    new="$RT3_RIVALS_RUNS/new-games"
    produce docs/evidence/rivals-new-games-105-v1.json python3 tools/rivals-count.py \
        "$new/n1" "$new/n2" "$new/n3" "$new/n4" "$new/n5" || status=$?
    produce docs/evidence/rivals-germantown-years-105-v1.json python3 tools/rivals-count.py \
        --years "$RT3_RIVALS_RUNS/germantown/g1" || status=$?
    produce docs/evidence/rival-trains-106-v1.json python3 tools/rival-trains.py 106 \
        "$RT3_RIVALS_RUNS/germantown/h1" || status=$?
    produce docs/evidence/rival-money-g1-105-v1.json python3 tools/rival-money.py \
        "$RT3_RIVALS_RUNS/germantown/g1" --to 12 || status=$?
    produce docs/evidence/price-hold-106-v1.json python3 tools/price-hold.py 106 \
        "$RT3_RIVALS_RUNS/germantown/h1" || status=$?
else
    echo "RT3_RIVALS_RUNS unset; skipping rivals-observed-$mode"
fi
# The rivals of Germantown by the month, and Expert and Easy played (#538, #577).
if [ -n "${RT3_LEVEL_RUNS:-}" ] && [ -n "${RT3_RIVALS_RUNS:-}" ]; then
    money="$RT3_LEVEL_RUNS/rivals-money-saves"
    levels="$RT3_LEVEL_RUNS/levels-saves"
    # Links alone: g1's first year, and k1 with what was played on from it.
    joined=$(mktemp -d) || exit 2
    mkdir "$joined/g1" "$joined/k1"
    for month in 1 2 3 4 5 6 7 8 9 10 11 12; do
        ln -s "$(realpath "$RT3_RIVALS_RUNS/germantown/g1/month-$month.gms")" "$joined/g1/"
    done
    for save in "$money"/k1/month-*.gms "$money"/k1b/month-*.gms; do
        ln -s "$(realpath "$save")" "$joined/k1/"
    done
    for game in "$money/g2" "$joined/k1" "$levels/y3"; do
        produce "docs/evidence/rival-money-$(basename "$game")-105-v1.json" python3 tools/rival-money.py "$game" || status=$?
    done
    for game in "$money/g2" "$joined/k1"; do
        produce "docs/evidence/rival-trains-$(basename "$game")-105-v1.json" python3 tools/rival-trains.py 105 "$game" || status=$?
    done
    produce docs/evidence/rivals-germantown-g2-105-v1.json python3 tools/rivals-count.py "$money/g2" || status=$?
    produce docs/evidence/price-hold-105-v1.json python3 tools/price-hold.py 105 "$joined/g1" "$money/g2" "$joined/k1" || status=$?
    produce docs/evidence/line-refused-105-v1.json python3 tools/line-refused.py "$joined/g1" "$money/g2" "$joined/k1" || status=$?
    produce docs/evidence/level-pay-105-v1.json python3 tools/level-pay.py "$joined/g1" "$money/g2" "$levels/y3" || status=$?
    if [ -n "${RT3_RULES_RUNS:-}" ]; then
        produce docs/evidence/level-in-saves-v1.json python3 tools/level-in-saves.py \
            germantown="$RT3_RIVALS_RUNS/germantown" new-games="$RT3_RIVALS_RUNS/new-games" \
            rival-industry="$RT3_RULES_RUNS/rival-industry" seats="$RT3_RIVALS_RUNS/seats" \
            k1="$money/k1" k1b="$money/k1b" g2="$money/g2" third="$money/third" || status=$?
    fi
    if [ -n "${RT3_TRIP_RUNS:-}" ]; then
        produce docs/evidence/level-trip-105-v1.json python3 tools/level-trip.py read "$RT3_TRIP_RUNS/a" "$RT3_TRIP_RUNS/b" \
            --at Expert="$levels/x3" --at Easy="$levels/x0" || status=$?
    fi
    rm -r "$joined"
else
    echo "RT3_LEVEL_RUNS or RT3_RIVALS_RUNS unset; skipping rivals-by-month-and-levels-$mode"
fi
# What saves know of their scenario's events (#605): the saves of four sets of runs.
files="${RT3_RAILWAY_FILES:-.cache/research/original-railway-files-2026-12-24}"
if [ -n "${RT3_RIVALS_RUNS:-}" ] && [ -n "${RT3_TRIP_RUNS:-}" ] && [ -n "$RT3_TRACK_SAVE" ] &&
    [ -n "$RT3_CONTROL_SAVE_106_FULL" ] && [ -d "$files" ]; then
    seats="$RT3_RIVALS_RUNS/seats"
    produce docs/evidence/events-in-saves-105-v1.json python3 tools/events-in-saves.py \
        g1="$RT3_RIVALS_RUNS/germantown/g1" h1="$RT3_RIVALS_RUNS/germantown/h1" n1="$RT3_RIVALS_RUNS/new-games/n1" \
        seat-alternate-a-start="$seats/seat-alternate-a-start.gms" seat-alternate-b-start="$seats/seat-alternate-b-start.gms" \
        seat-coast-start="$seats/seat-coast-start.gms" seat-east-start="$seats/seat-east-start.gms" \
        seat-france-start="$seats/seat-france-start.gms" seat-louisiana-start="$seats/seat-louisiana-start.gms" \
        seat-mississippi-start="$seats/seat-mississippi-start.gms" \
        bi-105="$RT3_CONTROL_SAVE_105" bi-106="$RT3_CONTROL_SAVE_106" bi-106-full="$RT3_CONTROL_SAVE_106_FULL" \
        b1="$RT3_TRACK_SAVE" line-105="$files/rt3c-bi-line-105.gms" line-106-full="$files/rt3c-bi-line-106-full.gms" \
        line-9801="$files/rt3c-ec-line-105.gms" trip-a="$RT3_TRIP_RUNS/a.gms" --maps "$RT3_HOME/maps" || status=$?
else
    echo "RT3_RIVALS_RUNS or RT3_TRIP_RUNS unset; skipping events-in-saves-$mode"
fi
if [ -n "${OPENRT3_REFERENCE:-}" ]; then
    produce docs/evidence/address-survey-v1.json python3 tools/address-survey.py \
        --revision 076f56a5 --reference "$OPENRT3_REFERENCE" \
        --reference-revision 2c8e817eb387c53b06eb85f1c861c19238fc8385 || status=$?
else
    echo "OPENRT3_REFERENCE unset; skipping address-survey-$mode"
fi
exit "$status"

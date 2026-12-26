#!/usr/bin/env python3
"""Events that shake, hand over and destroy, played in the original from one authored save
(#585, #588, #575).

    python3 tools/event-property.py author <save> <out.gms> [--everything]
    python3 tools/event-property.py stage [--everything] > FILE
    python3 tools/event-property.py read FOLDER [--everything] [--check FILE | --out FILE]

`author` turns five events of a version-9701 save of January 1851 into those of CASE, in
place, as tools/event-case.py does. `stage` writes the stage file for
tools/oracle/play_stage.py: a save on the last day before each month of the case, `b2.gms`
to `b5.gms`, and one as the month begins, `a2.gms` to `a5.gms`. With `--everything` the case
is another: *Destroy all* for no company, in February alone. The saves are the original's and
private.

What each month should show was declared before (docs/evidence/event-property-v1.md).
"""
import argparse
import collections
import importlib.util
import json
import re
import struct
import subprocess
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(REPO / "tools" / "oracle"))
import save_state

spec = importlib.util.spec_from_file_location("event_case", REPO / "tools" / "event-case.py")
event_case = importlib.util.module_from_spec(spec)
spec.loader.exec_module(event_case)
Unfit = event_case.Unfit

SCHEMA = "event-property/v1"
READER = ["cargo", "run", "-q", "--release", "-p", "rt3ctl", "--example", "property_state", "--"]
YEAR = 1851
MONTHS = {2: "earthquake", 3: "confiscate", 4: "destroy_trains", 5: "destroy_track"}
EVERYTHING = {2: "destroy_all_of_nobody"}
FLAG, GAME, HUMAN = 1, 1, 3             # an effect's operation; what its list applies to
QUAKE, TRAINS_OVER, TRACK_OVER, STATIONS_OVER = 28, 23, 10, 11
NO_TRAINS, NO_TRACK, NO_OTHERS, NOTHING_LEFT = 19, 18, 21, 17
one = lambda kind: (kind, 1, FLAG, None)
# Slot, month, effects, whom they apply to. Kind 21, other buildings, fills a second place
# and finds nothing: the person's company has none.
CASE = (
    (4, 2, [one(QUAKE)], GAME),
    (13, 3, [one(TRAINS_OVER), one(TRACK_OVER)], HUMAN),
    (6, 3, [one(STATIONS_OVER)], HUMAN),
    (7, 4, [one(NO_TRAINS)], HUMAN),
    (11, 5, [one(NO_TRACK), one(NO_OTHERS)], HUMAN),
)
CASE_OF_ALL = ((4, 2, [one(NOTHING_LEFT)], GAME),)
QUICKSAVE = event_case.QUICKSAVE


def stage(months=MONTHS):
    """The stage file of the run."""
    out = []
    for month in months:
        for tag, day in ((f"b{month}", f"{YEAR}-{month - 1:02}-28"), (f"a{month}", f"{YEAR}-{month:02}-01")):
            out += [f"speed {3 if tag[0] == 'b' else 1}", f"waitdate {day} 240", "speed 0", "key shift+F7", f"waitfile 60 {QUICKSAVE}",
                    f"keep {QUICKSAVE} {{name}}-{tag}", f"observe {tag}", f"shot {{name}}-{tag}"]
    return out


def seen(path):
    """What a save has of the case."""
    run = subprocess.run(READER + [str(path)], cwd=REPO, capture_output=True, text=True)
    if run.returncode:
        raise Unfit((run.stderr.strip().splitlines() or ["the reader failed"])[-1])
    held, state = json.loads(run.stdout), save_state.read(path)
    fields = state["fields"]
    held["date"], held["placed"] = fields["date"], [list(place) for place in state["placed"]]
    held["books"] = {str(fields[f"companies[{n}].id"]): {line: round(fields[f"companies[{n}].{line}"], 2) for line in save_state.LEDGER if line}
                     for n in range(fields["count.companies"])}
    return held


def counted(save):
    """How many pieces, stations, other buildings and trains each company has."""
    of = lambda owners: {str(owner): count for owner, count in sorted(collections.Counter(owners).items())}
    return {"pieces": of(owner for _, owner in save["pieces"]), "stations": of(row[1] for row in save["stations"]),
            "works": of(row[0] for row in save["works"]), "trains": of(train["owner"] for train in save["trains"])}


def moved(before, after):
    """Which lines of whose books changed over the turn, and by how much."""
    out = {}
    for company, book in after["books"].items():
        rows = {line: round(value - before["books"][company][line], 2) for line, value in book.items() if value != before["books"][company][line]}
        if rows:
            out[company] = rows
    return out


def orders(save):
    """The trains but for their owners, and for the loads and the stop they are bound for,
    which a day under way may change."""
    return [[train["bought"], train["vehicles"], train["stops"]] for train in save["trains"]]


def told(saves, names=MONTHS):
    """The artifact from the saves by tag."""
    if [saves[f"a{month}"]["date"][:10] for month in names] != [f"{YEAR}-{month:02}-01" for month in names]:
        raise Unfit("the saves are not of the first days of the months")
    months = {}
    for month, name in names.items():
        before, after = saves[f"b{month}"], saves[f"a{month}"]
        left = collections.Counter(map(tuple, before["placed"])) - collections.Counter(map(tuple, after["placed"]))
        months[name] = {
            "saved": [before["date"], after["date"]], "before": counted(before), "after": counted(after),
            "buildings": [len(before["placed"]), len(after["placed"])], "gone": sorted(place[0] for place in left.elements()),
            "stayed": len(before["placed"]) - sum(left.values()),
            "trains_same": orders(before) == orders(after),
            "loads": [round(sum(load for train in save["trains"] for _, load in train["loads"]), 3) for save in (before, after)],
            "books": moved(before, after),
        }
    return {"schema": SCHEMA, "player": str(saves["b2"]["player"]), "months": months}


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    sub = ap.add_subparsers(dest="does", required=True)
    made = sub.add_parser("author")
    made.add_argument("save", type=Path)
    made.add_argument("out", type=Path)
    staged = sub.add_parser("stage")
    of = sub.add_parser("read")
    of.add_argument("folder", type=Path)
    of.add_argument("--check", type=Path)
    of.add_argument("--out", type=Path)
    for one_of in (made, staged, of):
        one_of.add_argument("--everything", action="store_true", help="the case of all that nobody is named for")
    args = ap.parse_args(argv)
    months, case = (EVERYTHING, CASE_OF_ALL) if args.everything else (MONTHS, CASE)
    if args.does == "stage":
        print("\n".join(stage(months)))
        return 0
    try:
        if args.does == "author":
            held = save_state.inspect(args.save)
            if held["version"] != 9701 or not held["calendar"]["current"].startswith(f"{YEAR}-01"):
                raise Unfit(f"not a version-9701 save of January {YEAR}")
            if args.out.exists():
                raise Unfit(f"{args.out.name} is already there")
            args.out.write_bytes(event_case.author(args.save.read_bytes(), held["events"], case, YEAR))
            return 0
        found = told({f"{when}{month}": seen(args.folder.absolute() / f"{when}{month}.gms") for month in months for when in "ba"}, months)
    except (Unfit, save_state.Unreadable, OSError, KeyError, struct.error) as exc:
        print(f"event-property: refused: {exc}", file=sys.stderr)
        return 2
    text = re.sub(r"\[\s+((?:[^\[\]{}]|\n)*?)\s+\]", lambda m: "[" + re.sub(r"\s*\n\s*", " ", m.group(1)) + "]", json.dumps(found, indent=1)) + "\n"
    if args.check:
        if args.check.read_text(encoding="utf-8") != text:
            print("event-property: the artifact is not what the saves give", file=sys.stderr)
            return 1
    elif args.out:
        args.out.write_text(text, encoding="utf-8")
    else:
        print(text, end="")
    return 0


if __name__ == "__main__":
    sys.exit(main())

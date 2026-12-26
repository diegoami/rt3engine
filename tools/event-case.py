#!/usr/bin/env python3
"""Two rules of events that 1.06 changes, played in both programs from one authored
save (#455, C and G of docs/evidence/rules-106-v1.md).

    python3 tools/event-case.py author <save> <out.gms>
    python3 tools/event-case.py stage > FILE
    python3 tools/event-case.py read RUN... [--check FILE | --out FILE]

`author` turns events of a version-9701 save into those of CASE, in place: no length
changes and nothing else is touched. The save it is made from is the original's and
private, and so is what it writes. `stage` writes the stage file for
tools/oracle/play_stage.py: a save as each month begins. A RUN is a folder
`<program>-<n>` with the saves of one run, `<tag>.gms`; the program is `105` or `106`.

What each program should show was declared before the runs (docs/evidence/event-case-v1.md).
"""
import argparse
import json
import re
import struct
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(REPO / "tools" / "oracle"))
import save_state

SCHEMA = "event-case/v1"
BLOB, HEAD = 2191, 8                    # an event's record, and what stands before it
CONDITION, EFFECT = 22, 45
YEAR_MONTH, EQUAL = 60, 0
SET, ADD = 4, 2
GAME = 1                                # an effect list's target
VARIABLE, ECONOMY = 38, 8               # effect kinds: 39 to 42 are the game's variables 1 to 4
TABLE, STATE, YEAR = 0x8a, 0x2d, 0xd    # in the scenario's record
QUICKSAVE = "Saved Games/Quicksave.gms"
MONTHS = 8

# What each event does as a month of 1829 begins: slot, month, [(kind, value, action, months it lasts)].
CASE = (
    (6, 2, [(VARIABLE + 1, 5, SET, None)]),
    (14, 2, [(VARIABLE + 2, 5, SET, None), (VARIABLE + 3, 5, SET, None)]),
    (8, 3, [(VARIABLE + 1, 9, SET, 2)]),
    (12, 3, [(VARIABLE + 2, 4, ADD, 2)]),
    (19, 3, [(VARIABLE + 3, 9, SET, 2)]),
    (20, 4, [(VARIABLE + 3, 9, SET, 2)]),
    (13, 4, [(ECONOMY, -1, SET, None)]),
)
# The variables 1 to 3 as January to August begin.
SHOULD = {
    "105": {"set": [0, 5, 9, 9, 0, 0, 0, 0], "added": [0, 5, 9, 9, 5, 5, 5, 5], "set_again": [0, 5, 9, 9, 0, 0, 0, 0]},
    "106": {"set": [0, 5, 9, 9, 5, 5, 5, 5], "added": [0, 5, 9, 9, 5, 5, 5, 5], "set_again": [0, 5, 9, 9, 5, 9, 9, 9]},
}


class Unfit(Exception):
    """The save cannot be made into the case, or a run does not show it."""


def named_effect(kind):
    """Whether an effect names a cargo, a locomotive or a building, and so is 100 bytes longer."""
    return any(first <= kind <= last for first, last in ((0x6a, 0xb0), (0xb4, 0x1c4), (0x1f7, 0x265)))


def lists(data, at, slots):
    """Where each event's conditions and effects lie: slot -> (conditions, effects), the
    effects of its first list. Named kinds are longer and are only passed over."""
    def word():
        nonlocal at
        at += 4
        return struct.unpack_from("<i", data, at - 4)[0]
    def tag(*wanted):
        if word() not in wanted:
            raise Unfit("the events' lists do not have their documented shape")
    def items(size, named):
        nonlocal at
        found = []
        for _ in range(word()):
            kind = struct.unpack_from("<i", data, at)[0]
            found.append(at)
            at += size + (100 if named(kind) else 0)
        return found
    out = {}
    tag(0x4e9a)
    for slot in slots:
        tag(0x526e, 0x526f)
        conditions = items(CONDITION, lambda kind: 131 <= kind <= 862)
        tag(0x4eb8)
        effects = [items(EFFECT, named_effect) for _ in range(4)]
        tag(0x4eb9)
        out[slot] = conditions, effects[0]
    tag(0x4e9b)
    return out


def author(data, events, case=CASE, year=1829):
    """The save with the events of the case in place of its own. `events` is the reader's
    inventory of the section. A fourth part of an event is what its effects apply to, the
    whole game if there is none."""
    data, count = bytearray(data), events["records"]
    begin = events["end_offset"] - count * (BLOB + HEAD)
    places = {}
    for number in range(count):
        at = begin + number * (BLOB + HEAD) + HEAD
        slot = struct.unpack_from("<i", data, at + 0x14)[0]
        if struct.unpack_from("<H", data, at - 2)[0] != BLOB or slot in places:
            raise Unfit("the events' records do not have their documented shape")
        places[slot] = at
    parts = lists(data, events["end_offset"], places)
    for slot, month, effects, *target in case:
        if slot not in places or len(parts[slot][0]) != 1 or len(parts[slot][1]) != len(effects):
            raise Unfit(f"event {slot} is not one condition and {len(effects)} effects")
        # A named kind's name follows it: another kind in its place would be read out of step.
        kinds = [struct.unpack_from("<i", data, place)[0] for place in (*parts[slot][0], *parts[slot][1])]
        if 131 <= kinds[0] <= 862 or any(map(named_effect, kinds[1:])):
            raise Unfit(f"event {slot} names a cargo, a locomotive or a building")
        at = places[slot]
        data[at + 0x7ee] = 3                                    # a message, which stops nothing
        data[at + 0x7ef] = 2                                    # as a month begins
        struct.pack_into("<i", data, at + 0x7f0, 0)             # no one territory
        data[at + 0x7f4] = 2                                    # in every kind of game
        struct.pack_into("<i", data, at + 0x7f5, 1)             # once
        data[at + 0x7fb] = target[0] if target else GAME
        struct.pack_into("<i", data, at + 0x7ff, 0)
        struct.pack_into("<3i", data, at + 0x81f, 0, 0, 0)
        struct.pack_into("<iBii", data, parts[slot][0][0], YEAR_MONTH, EQUAL, 0, 100 * year + month)
        for place, (kind, value, action, lasts) in zip(parts[slot][1], effects):
            years = (0, lasts) if lasts else (-1, -1)
            struct.pack_into("<iiBii", data, place, kind, value, action, *years)
    return bytes(data)


def stage():
    """The stage file of one run."""
    out = []
    for month in range(1, MONTHS + 1):
        if month > 1:
            out += ["speed 3", f"waitdate 1829-{month - 1:02}-28 180", "speed 1", f"waitdate 1829-{month:02}-01 60", "speed 0"]
        out += ["key shift+F7", f"waitfile 60 {QUICKSAVE}", f"keep {QUICKSAVE} {{name}}-m{month}", f"observe m{month}", f"shot {{name}}-m{month}"]
    return out


def seen(data):
    """The year and month, the economy's state and the game's four variables in a save."""
    at = save_state.SCENARIO
    year, month = struct.unpack_from("<HB", data, at + YEAR)
    return {"month": [year, month], "economy": struct.unpack_from("<i", data, at + STATE)[0],
            "variables": list(struct.unpack_from("<4i", data, at + TABLE + 4 * (VARIABLE + 1)))}


def says(run, program):
    """A run beside what its program should show, and which rules that refutes."""
    if [one["month"] for one in run] != [[1829, month] for month in range(1, MONTHS + 1)]:
        raise Unfit("a run does not have the first save of each month")
    out = {"economy": [one["economy"] for one in run], "variables": {}}
    for number, name in enumerate(("set", "added", "set_again")):
        got = [one["variables"][number] for one in run]
        out["variables"][name] = {"got": got, "should": SHOULD[program][name], "result": "holds" if got == SHOULD[program][name] else "refuted"}
    before, after = out["economy"][2:4]
    # A step of the economy by itself is by one state: from 2 or more it cannot reach 0 alone.
    held = (after == 0) if program == "106" else (after != 0)
    out["below_nothing"] = {"before": before, "after": after, "result": "not-seen" if before < 2 else "holds" if held else "refuted"}
    return out


def told(runs):
    """The artifact from the runs, by name."""
    if sorted({name.split("-")[0] for name in runs}) != ["105", "106"]:
        raise Unfit("both programs are asked for")
    return {"schema": SCHEMA, "runs": {name: says(run, name.split("-")[0]) for name, run in sorted(runs.items())}}


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    sub = ap.add_subparsers(dest="does", required=True)
    made = sub.add_parser("author")
    made.add_argument("save", type=Path)
    made.add_argument("out", type=Path)
    sub.add_parser("stage")
    of = sub.add_parser("read")
    of.add_argument("runs", type=Path, nargs="+")
    of.add_argument("--check", type=Path)
    of.add_argument("--out", type=Path)
    args = ap.parse_args(argv)
    if args.does == "stage":
        print("\n".join(stage()))
        return 0
    try:
        if args.does == "author":
            held = save_state.inspect(args.save)
            if held["version"] != 9701:
                raise Unfit("not a version-9701 save: 1.05 could not load it")
            if args.out.exists():
                raise Unfit(f"{args.out.name} is already there")
            args.out.write_bytes(author(args.save.read_bytes(), held["events"]))
            return 0
        found = told({folder.name: [seen((folder / f"m{month}.gms").read_bytes()) for month in range(1, MONTHS + 1)] for folder in args.runs})
    except (Unfit, save_state.Unreadable, OSError, KeyError, struct.error) as exc:
        print(f"event-case: refused: {exc}", file=sys.stderr)
        return 2
    text = re.sub(r"\[\s+((?:[^\[\]{}]|\n)*?)\s+\]", lambda m: "[" + re.sub(r"\s*\n\s*", " ", m.group(1)) + "]", json.dumps(found, indent=1)) + "\n"
    if args.check:
        if args.check.read_text(encoding="utf-8") != text:
            print("event-case: the artifact is not what the runs give", file=sys.stderr)
            return 1
    elif args.out:
        args.out.write_text(text, encoding="utf-8")
    else:
        print(text, end="")
    for name, run in found["runs"].items():
        print(f"event-case: {name}: " + ", ".join(f"{rule} {one['result']}" for rule, one in [*run["variables"].items(), ("below_nothing", run["below_nothing"])]), file=sys.stderr)
    return 0


if __name__ == "__main__":
    sys.exit(main())

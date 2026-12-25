#!/usr/bin/env python3
"""In which months a rival looks for an industry to buy, in both programs (#455, E of
docs/evidence/rules-106-v1.md).

    python3 tools/rival-industry.py author <save> <out.gms>
    python3 tools/rival-industry.py stage > FILE
    python3 tools/rival-industry.py read RUN... [--check FILE | --out FILE]

`author` gives the two companies of a new game of *East Coast, USA* money enough, in
place. `stage` writes the stage file for tools/oracle/play_stage.py. A RUN is a folder
`<program>-<n>` with the saves of one run, `<MMDD>.gms`; the program is `105` or `106`.

A company's record holds the minute of its last look (`+0xd29`, 0x00401c07), whether it
bought or not. The companies are found by their numbers and names, in both versions of a
save alike. What each program should show was declared before the runs
(docs/evidence/rival-industry-played-v1.md).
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

SCHEMA = "rival-industry/v1"
QUICKSAVE = "Saved Games/Quicksave.gms"
WHOM = ((1, b"Atlantic & Southern\0"), (2, b"Roanoke Railroad\0"))
LOOKED, CASH, OWNED = 0xd29, 0xd7f + 13 * 88, 0xd7f + 17 * 88
MONEY, BAR = 3_000_000.0, 300_000.0
YEAR, FIRST_MONTH, WAIT = 1830, 11, 0x3b100
# The saves: as February to December begin, and the last day of the year.
DAYS = [(month, 1) for month in range(2, 13)] + [(12, 28)]


class Unfit(Exception):
    """The save cannot be made into the case, or a run cannot be read."""


def company(data, number, name):
    """Where the record of a company begins: its number, its name, not wound up."""
    found, at = [], data.find(name)
    while at >= 0:
        if at >= 4 and at - 4 + save_state.COMPANY <= len(data) and struct.unpack_from("<i", data, at - 4)[0] == number and struct.unpack_from("<i", data, at + 0x3b)[0] == 1:
            found.append(at - 4)
        at = data.find(name, at + 1)
    if len(found) != 1:
        raise Unfit(f"{len(found)} records of company {number}")
    return found[0]


def author(data):
    """The save with $3,000,000 in the cash of both companies."""
    data = bytearray(data)
    for number, name in WHOM:
        at = company(data, number, name)
        if struct.unpack_from("<I", data, at + LOOKED)[0]:
            raise Unfit(f"company {number} has looked before")
        struct.pack_into("<d", data, at + CASH, MONEY)
    return bytes(data)


def moments():
    return [save_state.minutes_of(YEAR, month, day) for month, day in DAYS]


def stage():
    """The stage file of one run."""
    out = []
    for (month, day), minutes in zip(DAYS, moments()):
        out += ["speed 3", f"waitdate {save_state.date_of(minutes - save_state.DAY).split()[0]} 240", "speed 1", f"waitdate {YEAR}-{month:02}-{day:02} 60", "speed 0",
                "key shift+F7", f"waitfile 60 {QUICKSAVE}", f"keep {QUICKSAVE} {{name}}-{month:02}{day:02}", f"observe {month:02}{day:02}"]
    return out


def seen(data):
    out = {"minutes": struct.unpack_from("<I", data, save_state.SCENARIO + 0x15)[0], "companies": []}
    for number, name in WHOM:
        at = company(data, number, name)
        out["companies"].append({"looked": struct.unpack_from("<I", data, at + LOOKED)[0], "cash": struct.unpack_from("<d", data, at + CASH)[0], "owned": struct.unpack_from("<d", data, at + OWNED)[0]})
    return out


def month_of(minutes):
    return int(save_state.date_of(minutes)[5:7])


def says(run, program):
    """Each company's looks and purchases beside what its program should show."""
    out = []
    for n in range(len(WHOM)):
        looks = sorted({one["companies"][n]["looked"] for one in run} - {0})
        months = [month_of(minutes) for minutes in looks]
        owned = [one["companies"][n]["owned"] for one in run]
        # The saves that first show more industry than the one before; the first save's own is counted from nothing.
        bought = [save_state.date_of(one["minutes"])[:10] for one, before, now in zip(run, [0.0, *owned], owned) if now > before]
        if program == "105":
            result = "holds" if months and min(months) >= FIRST_MONTH and len(looks) == 1 else "not-seen" if not months else "refuted"
        else:
            # A company's turn is as a month begins: the first is January's own if a new game has one, or February's.
            result = "holds" if months[:1] in ([1], [2]) and months == list(range(months[0], months[0] + len(months))) and len(months) >= 11 else "refuted"
        # The save of 1 November is made after that month's turn: what it is the first to show was bought in November.
        early = [date for date in bought if int(date[5:7]) < FIRST_MONTH]
        out.append({"looks": [save_state.date_of(minutes) for minutes in looks], "result": result, "cash": [round(one["companies"][n]["cash"]) for one in run],
                    "owned": [round(value) for value in owned], "bought_by": bought,
                    "purchase": ("refuted" if early else "holds" if bought else "not-seen") if program == "105" else "holds" if early else "not-seen"})
    return out


def told(runs):
    """The artifact from the runs, by name."""
    if sorted({name.split("-")[0] for name in runs}) != ["105", "106"]:
        raise Unfit("both programs are asked for")
    return {"schema": SCHEMA, "saves": [f"{month:02}-{day:02}" for month, day in DAYS], "runs": {name: says(run, name.split("-")[0]) for name, run in sorted(runs.items())}}


def read(folder):
    run = [seen((folder / f"{month:02}{day:02}.gms").read_bytes()) for month, day in DAYS]
    for one, minutes in zip(run, moments()):
        if not 0 <= one["minutes"] - minutes < save_state.DAY // 2:
            raise Unfit(f"{folder.name}: a save is not of its day")
    return run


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
            data = args.save.read_bytes()
            if struct.unpack_from("<I", data)[0] != 9701 or args.out.exists():
                raise Unfit("not a version-9701 save, or the new one is already there")
            args.out.write_bytes(author(data))
            return 0
        found = told({folder.name: read(folder) for folder in args.runs})
    except (Unfit, OSError, KeyError, struct.error) as exc:
        print(f"rival-industry: refused: {exc}", file=sys.stderr)
        return 2
    text = re.sub(r"\[\s+((?:[^\[\]{}]|\n)*?)\s+\]", lambda m: "[" + re.sub(r"\s*\n\s*", " ", m.group(1)) + "]", json.dumps(found, indent=1)) + "\n"
    if args.check:
        if args.check.read_text(encoding="utf-8") != text:
            print("rival-industry: the artifact is not what the runs give", file=sys.stderr)
            return 1
    elif args.out:
        args.out.write_text(text, encoding="utf-8")
    else:
        print(text, end="")
    for name, run in found["runs"].items():
        print(f"rival-industry: {name}: " + "; ".join(f"looks {one['result']}, purchase {one['purchase']}" for one in run), file=sys.stderr)
    return 0


if __name__ == "__main__":
    sys.exit(main())

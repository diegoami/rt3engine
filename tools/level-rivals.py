#!/usr/bin/env python3
"""What computers' companies pay for track and upkeep at another level, beside *Normal* (#577).

    python3 tools/level-rivals.py LEVEL PLAYED --beside NORMAL... [--check FILE | --out FILE]

PLAYED and each NORMAL are what tools/rival-money.py wrote of a game of the same map. A company
is set beside one of *Normal* that has stations in the same towns. What each figure should be was declared
before the game (docs/evidence/difficulty-played-v1.md).
"""
import argparse
import json
import sys
from pathlib import Path

SCHEMA = "level-rivals/v1"
NAMES = ("Easy", "Normal", "Hard", "Expert")
COST = (1.0, 1.0, 0.95, 0.9)                            # a computer's rows (0x005f3ce8, 0x005f3d08)
YEARLY = 0.05                                           # of what track and stations stand at (0x004276d0)
TRACK_OFF, DOLLAR = 1e-3, 1.0


def founded(game):
    """Each company as its first save has it."""
    out = {}
    for month, save in sorted(game["months"].items(), key=lambda item: int(item[0])):
        for one in save["companies"]:
            out.setdefault(one["id"], (int(month), one))
    return out


def upkeep(game, factor):
    """Each whole month's charge for track and stations: seen and foretold. The books begin anew in January."""
    out, months = [], sorted(game["months"].items(), key=lambda item: int(item[0]))
    for (_, before), (month, after) in zip(months, months[1:]):
        old = {one["id"]: one for one in before["companies"]}
        for one in after["companies"]:
            if one["id"] not in old:
                continue
            for line, stands in (("track_maintenance", "track"), ("station_maintenance", "stations")):
                last = 0 if after["date"][5:7] == "01" else old[one["id"]]["books"].get(line, 0)
                out.append([int(month), one["id"], stands, round(last - one["books"].get(line, 0), 2), round(old[one["id"]]["stands_at"][stands] * YEARLY / 12 * factor, 2)])
    return out


def told(level, played, normal):
    factor, lines = COST[level], []
    beside = [one for game in normal for one in founded(game).values()]
    for number, (month, one) in founded(played).items():
        towns = sorted(one["towns"], key=int)
        row = {"company": number, "founded_by_month": month, "towns": towns, "track": one["stands_at"]["track"], "stations": one["stands_at"]["stations"]}
        same = [other for _, other in beside if sorted(other["towns"], key=int) == towns]
        if same:
            wanted = [other["stands_at"]["track"] * factor for other in same]
            row.update(track_on_normal=same[0]["stands_at"]["track"], by=round(row["track"] / same[0]["stands_at"]["track"], 5), stations_on_normal=same[0]["stands_at"]["stations"],
                       result="holds" if any(abs(row["track"] - track) <= track * TRACK_OFF for track in wanted) and row["stations"] in [other["stands_at"]["stations"] for other in same] else "refuted")
        else:
            row["result"] = "no line to set beside"
        lines.append(row)
    charges = upkeep(played, factor)
    off = [charge for charge in charges if abs(charge[3] - charge[4]) > DOLLAR]
    judged = {row["result"] for row in lines} - {"no line to set beside"}
    return {"schema": SCHEMA, "level": NAMES[level], "factor": factor, "lines": lines, "track": "not-seen" if not judged else "refuted" if "refuted" in judged else "holds",
            "charges": len(charges), "charges_off": off, "upkeep": "not-seen" if not charges else "refuted" if off else "holds"}


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("level", choices=NAMES)
    ap.add_argument("played", type=Path)
    ap.add_argument("--beside", type=Path, nargs="+", required=True)
    ap.add_argument("--check", type=Path)
    ap.add_argument("--out", type=Path)
    args = ap.parse_args(argv)
    try:
        load = lambda path: json.loads(path.read_text(encoding="utf-8"))
        text = json.dumps(told(NAMES.index(args.level), load(args.played), [load(path) for path in args.beside]), indent=1) + "\n"
    except (OSError, ValueError, KeyError) as exc:
        print(f"level-rivals: refused: {exc}", file=sys.stderr)
        return 2
    if args.check:
        if args.check.read_text(encoding="utf-8") != text:
            print("level-rivals: the artifact is not what the games give", file=sys.stderr)
            return 1
    elif args.out:
        args.out.write_text(text, encoding="utf-8")
    else:
        print(text, end="")
    return 0


if __name__ == "__main__":
    sys.exit(main())

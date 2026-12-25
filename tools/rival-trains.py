#!/usr/bin/env python3
"""Whether a rival's train leaves its first stop empty, and whether a price is held to where
its cargo went (#532, D and A of docs/evidence/rules-106-v1.md).

    python3 tools/rival-trains.py {105|106} FOLDER [--check FILE | --out FILE]

FOLDER holds one game's saves, `month-1.gms`, `month-2.gms` and on, a month apart, read
through the example `rail_state`. What each program should show was declared before
(docs/evidence/rival-orders-v1.md).
"""
import argparse
import json
import re
import subprocess
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
READER = ["cargo", "run", "-q", "--release", "-p", "rt3ctl", "--example", "rail_state", "--"]
SCHEMA = "rival-trains/v1"
LEAST = 4000                    # what a cargo's far price counts as at the least (0x0042cb30)


class Unfit(Exception):
    """The saves cannot be read as one game."""


def under_way(save):
    """The trains that run to their second stop, with the loads aboard."""
    out = []
    for number, train in enumerate(save["trains"], 1):
        if train["to"] == 1 and train["speed"] > 0:
            out.append([number, round(sum(car["loads"] for car in save["cars"] if car["train"] == number), 3)])
    return out


def carried(save):
    """What a car has aboard: the cargo, the station it was loaded at and the one it goes to.
    Goods alone: those with a price at both ends. Moving trains alone: one that stands at a stop
    has that stop as the one it goes to until it leaves, and one that stands on the way, for
    another train, cannot be told from it."""
    out, price = set(), {station["slot"]: station["price"] for station in save["stations"]}
    for number, train in enumerate(save["trains"], 1):
        stops = train["stops"]
        if len(stops) != 2 or None in stops or train["to"] not in (0, 1) or not train["speed"] > 0 or not set(stops) <= set(price):
            continue
        there, here = stops[train["to"]], stops[1 - train["to"]]
        for car in save["cars"]:
            if car["train"] == number and car["loads"] > 0 and price[here][car["cargo"]] and price[there][car["cargo"]]:
                out.add((car["cargo"], here, there))
    return out


def told(program, saves):
    """The artifact from a game's saves in order, by month."""
    empty, seen, ways, over, tried = [], 0, {}, {}, 0
    for month, save in saves:
        for number, loads in under_way(save):
            seen += 1
            if not loads:
                empty.append([month, number])
        price = {station["slot"]: station["price"] for station in save["stations"]}
        for way in ways:
            cargo, here, there = way
            if here in price and there in price:
                tried += 1
                above = price[here][cargo] - max(price[there][cargo], LEAST)
                over.setdefault(way, []).append([month, above])
        for way in carried(save):
            ways.setdefault(way, month)
    crossed = []
    for way, found in over.items():
        for before, after in zip(found, found[1:]):
            if before[1] > 0 and after[1] > 0:
                crossed.append({"cargo": way[0], "from": way[1], "to": way[2], "months": [before[0], after[0]], "above": [before[1], after[1]]})
                break
    if program == "105":
        held = "not-seen" if not tried else "refuted" if crossed else "holds"
        left = "not-asked"
    else:
        held = "holds" if crossed else "not-seen"
        left = "not-seen" if not seen else "refuted" if empty else "holds"
    return {"schema": SCHEMA, "program": program, "months": [month for month, _ in saves],
            "leaving": {"trains_under_way": seen, "without_a_load": empty, "result": left},
            "price": {"ways": len(ways), "tried": tried, "above_in_two_saves": crossed, "result": held}}


def read(folder, reader=READER):
    paths = sorted(folder.glob("month-*.gms"), key=lambda path: int(path.stem.split("-")[1]))
    months = [int(path.stem.split("-")[1]) for path in paths]
    if not months or months != list(range(months[0], months[0] + len(months))):
        raise Unfit(f"{folder.name}: a month is missing")
    ran = subprocess.run([*reader, *map(str, paths)], cwd=REPO, capture_output=True, text=True)
    if ran.returncode:
        raise Unfit(ran.stderr.strip())
    return list(zip(months, map(json.loads, ran.stdout.splitlines())))


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("program", choices=("105", "106"))
    ap.add_argument("folder", type=Path)
    ap.add_argument("--check", type=Path)
    ap.add_argument("--out", type=Path)
    args = ap.parse_args(argv)
    try:
        found = told(args.program, read(args.folder))
    except (Unfit, OSError, ValueError, KeyError) as exc:
        print(f"rival-trains: refused: {exc}", file=sys.stderr)
        return 2
    text = re.sub(r"\[\s+((?:[^\[\]{}]|\n)*?)\s+\]", lambda m: "[" + re.sub(r"\s*\n\s*", " ", m.group(1)) + "]", json.dumps(found, indent=1)) + "\n"
    if args.check:
        if args.check.read_text(encoding="utf-8") != text:
            print("rival-trains: the artifact is not what the saves give", file=sys.stderr)
            return 1
    elif args.out:
        args.out.write_text(text, encoding="utf-8")
    else:
        print(text, end="")
    print(f"rival-trains: {args.program}: leaving {found['leaving']['result']}, price {found['price']['result']}", file=sys.stderr)
    return 0


if __name__ == "__main__":
    sys.exit(main())

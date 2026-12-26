#!/usr/bin/env python3
"""Whether a station's price is held to where its cargo last went, for 24 months (rule A of
docs/evidence/rules-106-v1.md), from the marks that the station itself holds.

    python3 tools/price-hold.py {105|106} FOLDER... [--check FILE | --out FILE]

A FOLDER holds one game's saves `month-N.gms`. Declared before the marks were looked at
(docs/evidence/rival-orders-v1.md).
"""
import argparse
import json
import re
import struct
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(REPO / "tools" / "oracle"))
import save_state

SCHEMA = "price-hold/v1"
READER = ["cargo", "run", "-q", "--release", "-p", "rt3ctl", "--example", "rail_state", "--"]
STATION, WENT, TAKEN = 1549, 0x2ba, 0x38e              # of a station, by cargo (0x0042c110)
HELD = 0xec400                                         # minutes: 24 months of 28 days
LEAST = 4000                                           # what the price there counts as at the least


class Unfit(Exception):
    """The saves cannot be read for this."""


def pairs(records, prices, clock):
    """Each station and cargo with a mark: how far its price is above the one it is held to."""
    out = []
    for here, record in records.items():
        for cargo, price in enumerate(prices[here]):
            there, taken = struct.unpack_from("<i", record, WENT + 4 * cargo)[0], struct.unpack_from("<i", record, TAKEN + 4 * cargo)[0]
            if cargo and taken > 0 and there in prices:
                out.append({"cargo": cargo, "from": here, "to": there, "taken": taken, "held": clock - taken < HELD, "above": price - max(prices[there][cargo], LEAST)})
    return out


def read(folder):
    paths = sorted(folder.glob("month-*.gms"), key=lambda path: int(path.stem.split("-")[1]))
    if not paths:
        raise Unfit(f"{folder.name}: no saves")
    ran = subprocess.run([*READER, *map(str, paths)], cwd=REPO, capture_output=True, text=True)
    if ran.returncode:
        raise Unfit(ran.stderr.strip())

    def one(path, line):
        state, held = json.loads(line), save_state.inspect(path)
        records = save_state.tail(path.read_bytes(), held["stations"], STATION)
        prices = {station["slot"]: station["price"] for station in state["stations"]}
        if len(records) != len(prices):
            raise Unfit(f"{path.name}: stations that do not match")
        return int(path.stem.split("-")[1]), pairs(dict(zip(sorted(prices), records)), prices, held["calendar"]["minutes"])
    with ThreadPoolExecutor(4) as pool:
        return list(pool.map(one, paths, ran.stdout.splitlines()))


def told(program, games):
    """The artifact, by game."""
    out = {"schema": SCHEMA, "program": program, "games": {}}
    for name, saves in games.items():
        held = [(month, one) for month, found in saves for one in found if one["held"]]
        free = [(month, one) for month, found in saves for one in found if not one["held"]]
        above = [{"month": month, "cargo": one["cargo"], "from": one["from"], "to": one["to"], "above": one["above"], "taken": save_state.date_of(one["taken"])} for month, one in held if one["above"] > 0]
        result = "not-seen" if not held else ("refuted" if above else "holds") if program == "105" else "holds" if above else "not-seen"
        out["games"][name] = {"saves": len(saves), "within_24_months": len(held), "as_high_as_there": sum(one["above"] == 0 for _, one in held), "above": above,
                              "after_24_months": len(free), "after_and_above": sum(one["above"] > 0 for _, one in free), "result": result}
    return out


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("program", choices=("105", "106"))
    ap.add_argument("folders", type=Path, nargs="+")
    ap.add_argument("--check", type=Path)
    ap.add_argument("--out", type=Path)
    args = ap.parse_args(argv)
    try:
        found = told(args.program, {folder.name: read(folder) for folder in args.folders})
    except (Unfit, save_state.Unreadable, OSError, ValueError, KeyError, struct.error) as exc:
        print(f"price-hold: refused: {exc}", file=sys.stderr)
        return 2
    text = re.sub(r"\{\s+([^\[\]{}]*?)\s+\}", lambda m: "{" + re.sub(r"\s*\n\s*", " ", m.group(1)) + "}", json.dumps(found, indent=1)) + "\n"
    if args.check:
        if args.check.read_text(encoding="utf-8") != text:
            print("price-hold: the artifact is not what the saves give", file=sys.stderr)
            return 1
    elif args.out:
        args.out.write_text(text, encoding="utf-8")
    else:
        print(text, end="")
    for name, game in found["games"].items():
        print(f"price-hold: {args.program} {name}: {game['result']}, {len(game['above'])} above of {game['within_24_months']}", file=sys.stderr)
    return 0


if __name__ == "__main__":
    sys.exit(main())

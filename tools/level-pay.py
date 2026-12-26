#!/usr/bin/env python3
"""By which factor the original values the loads of computers' trains, from cars just loaded (#577).

    python3 tools/level-pay.py FOLDER... [--check FILE | --out FILE]

A FOLDER holds the saves `month-N.gms` of a game's first year. A car's value is settled as it is
loaded: (price there x loads - cost here) x factor x 1.15 x 1.15, both towns being in their first
year with a station (docs/evidence/train-cargo-v1.md). So where a train still stands at the stop it loaded
at, within half a day, the save's prices are those it was valued by, and the factor comes out.
"""
import argparse
import json
import subprocess
import sys
from collections import Counter
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
READ = ["cargo", "run", "-q", "--release", "-p", "rt3ctl", "--example"]
SCHEMA = "level-pay/v1"
TERMS = 1.15 * 1.15
FRESH = 0.9995                                          # of a load is kept: none has stood longer than some hours


class Unfit(Exception):
    """The saves cannot be read for this."""


def factors(cars, rail):
    """The factor of each car just loaded. `cars` is what trip_state says, `rail` what rail_state does."""
    price, out = {station["slot"]: station["price"] for station in rail["stations"]}, []
    for car in cars:
        train = rail["trains"][car["train"] - 1]
        stops = train["stops"]
        if not (car["loads"] > 0 and car["cost"] > 0 and car["kept"] > FRESH) or train["speed"] > 0 or len(stops) != 2 or train["to"] not in (0, 1) or not set(stops) <= set(price):
            continue
        there = stops[1 - train["to"]]                  # a train that stands names the stop where it stands
        gain = price[there][car["cargo"]] * car["loads"] - car["cost"]
        if gain > 0 and car["value"] > 0:
            out.append(round(car["value"] / gain / TERMS, 3))
    return out


def read(folder):
    paths = sorted(folder.glob("month-*.gms"), key=lambda path: int(path.stem.split("-")[1]))
    if not paths:
        raise Unfit(f"{folder.name}: no saves")
    out = []
    for path in paths:
        said = []
        for example in ("trip_state", "rail_state"):
            ran = subprocess.run([*READ, example, "--", str(path)], cwd=REPO, capture_output=True, text=True)
            if ran.returncode:
                raise Unfit(ran.stderr.strip())
            said.append(json.loads(ran.stdout.splitlines()[0]))
        out.append((said[0]["level"], factors(said[0]["cars"], said[1])))
    return out


def told(games):
    out = {"schema": SCHEMA, "games": {}}
    for name, saves in games.items():
        found = Counter(str(factor) for _, factors_ in saves for factor in factors_)
        out["games"][name] = {"levels": sorted({level for level, _ in saves}), "cars": sum(found.values()), "factors": dict(sorted(found.items()))}
    return out


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("folders", type=Path, nargs="+")
    ap.add_argument("--check", type=Path)
    ap.add_argument("--out", type=Path)
    args = ap.parse_args(argv)
    try:
        text = json.dumps(told({folder.name: read(folder) for folder in args.folders}), indent=1) + "\n"
    except (Unfit, OSError, ValueError, KeyError) as exc:
        print(f"level-pay: refused: {exc}", file=sys.stderr)
        return 2
    if args.check:
        if args.check.read_text(encoding="utf-8") != text:
            print("level-pay: the artifact is not what the saves give", file=sys.stderr)
            return 1
    elif args.out:
        args.out.write_text(text, encoding="utf-8")
    else:
        print(text, end="")
    return 0


if __name__ == "__main__":
    sys.exit(main())

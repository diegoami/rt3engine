#!/usr/bin/env python3
"""One railway and one delivery of the original at other levels of difficulty, beside *Normal* (#577).

    python3 tools/level-trip.py start SAVE LEVEL OUT       a copy of a save with the level alone changed
    python3 tools/level-trip.py stage > FILE               the run, for tools/oracle/play_stage.py
    python3 tools/level-trip.py read NORMAL... --at LEVEL=FOLDER... [--check FILE | --out FILE]

The railway is that of docs/evidence/cargo-trip-v1.md, from the same start. A folder holds one run's saves
`<name>-built.gms`, `-bought`, `-0202-00` and `-0209-00`. What each figure should be at a level was
declared before the runs (docs/evidence/difficulty-played-v1.md).
"""
import argparse
import json
import re
import struct
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = HERE.parent
sys.path.insert(0, str(HERE / "oracle"))
import save_state

SCHEMA = "level-trip/v1"
READER = ["cargo", "run", "-q", "--release", "-p", "rt3ctl", "--example", "trip_state", "--"]
RAILWAY = HERE / "oracle" / "stages" / "railway-british-isles.txt"
QUICKSAVE = "Saved Games/Quicksave.gms"
SETTINGS, LEVEL, MAP_NAME = struct.pack("<I", 0x3714), 0x7d, 17
NAMES = ("Easy", "Normal", "Hard", "Expert")
PAY, COST = (1.37, 1.13, 1.03, 0.93), (0.9, 1.0, 1.05, 1.1)          # a person's rows (0x005f3c98, 0x005f3cd8, 0x005f3cf8)
MOMENTS = ("built", "bought", "0202-00", "0209-00")
# figure: (the moment, its factor by level, how far it may be off, as a part of itself)
FIGURES = {
    "track": ("built", lambda at: COST[at], 1e-3),                    # each piece is cut to a whole dollar
    "stations": ("built", lambda at: 1, 1e-9),
    "train": ("bought", lambda at: 1, 1e-9),
    "value": ("bought", lambda at: PAY[at] / PAY[1], 1e-6),
    "track_upkeep": ("0202-00", lambda at: COST[at] ** 2, 1e-3),      # of track that cost more or less
    "station_upkeep": ("0202-00", lambda at: COST[at], 1e-6),
    "overhead": ("0202-00", lambda at: 1, 1e-6),
    "salaries": ("0202-00", lambda at: 1, 1e-6),
    "train_upkeep": ("0209-00", lambda at: COST[at], 1e-6),
    "fuel": ("0202-00", lambda at: COST[at], 0.04),                   # what it ran can differ a little by the run
    "paid": ("0209-00", lambda at: PAY[at] / PAY[1], 2e-3),           # the days on the way take a little
}


class Unfit(Exception):
    """The files do not hold what is asked of them."""


def place(data, name):
    """Where the level lies in a save: behind the tag that has the map's name."""
    found, at = [], data.find(SETTINGS)
    while at >= 0:
        if data.startswith(name.encode("latin-1"), at + 4 + MAP_NAME):
            found.append(at + 4 + LEVEL)
        at = data.find(SETTINGS, at + 1)
    if len(found) != 1 or data[found[0]] > 3:
        raise Unfit(f"{len(found)} places for the level")
    return found[0]


def at_level(data, name, wanted):
    at = place(data, name)
    return data[:at] + bytes([wanted]) + data[at + 1:]


def stage():
    """The railway's stage file up to its last wait, with a save at each moment."""
    save = lambda tag: ["speed 0", "key shift+F7", f"waitfile 60 {QUICKSAVE}", f"keep {QUICKSAVE} {{name}}-{tag}", f"observe {tag}"]
    out = []
    for line in RAILWAY.read_text(encoding="utf-8").splitlines():
        if line.startswith("speed"):
            break
        if line and not line.startswith("#"):
            out.append(line)
        if line == "shot {name}-stations":
            out += save("built")
    out += save("bought")
    for day in ("0202-00", "0209-00"):
        out += ["speed 1", f"waitdate 1829-{day[:2]}-{day[2:]} 240", *save(day)]
    return "\n".join(out) + "\n"


def figures(folder, reader=READER):
    """What one run's saves say, by figure."""
    paths = {}
    for moment in MOMENTS:
        found = list(folder.glob(f"*-{moment}.gms"))
        if len(found) != 1:
            raise Unfit(f"{folder.name}: no save {moment}")
        paths[moment] = found[0]
    books, levels = {}, set()
    for moment, path in paths.items():
        data = path.read_bytes()
        held = save_state.inspect(path)
        levels.add(data[place(data, held["source_map"])])
        books[moment] = next(one for one in map(save_state.company, save_state.tail(data, held["companies"], save_state.COMPANY)) if one["active"])
    if len(levels) != 1:
        raise Unfit(f"{folder.name}: the level changes")
    ran = subprocess.run([*reader, str(paths["bought"])], cwd=REPO, capture_output=True, text=True)
    if ran.returncode:
        raise Unfit(ran.stderr.strip())
    loaded = [car for car in json.loads(ran.stdout)["cars"] if car["loads"] > 0]
    if len(loaded) != 1:
        raise Unfit(f"{folder.name}: {len(loaded)} cars with a load")
    month, week = books["0202-00"], books["0209-00"]
    out = {"track": books["built"]["track"], "stations": books["built"]["stations"], "train": books["bought"]["trains"], "value": loaded[0]["value"],
           "track_upkeep": month["track_maintenance"], "station_upkeep": month["station_maintenance"], "overhead": month["overhead"], "salaries": month["salaries"],
           "train_upkeep": week["train_maintenance"], "fuel": month["fuel"], "paid": week["freight_revenue"]}
    return levels.pop(), {name: round(value, 6) for name, value in out.items()}


def told(normal, others):
    """The artifact: each figure at a level beside *Normal*'s, of which there may be several runs."""
    out = {"schema": SCHEMA, "normal": normal, "levels": {}}
    for at, found in others.items():
        rows = {}
        for name, (_, factor, off) in FIGURES.items():
            most = [one[name] * factor(at) for one in normal]
            fits = any(abs(found[name] - one) <= abs(one) * off + 1e-9 for one in most)
            rows[name] = {"seen": found[name], "foretold": round(most[0], 6), "by": round(found[name] / normal[0][name], 6), "factor": round(factor(at), 6),
                          "result": "holds" if fits else "refuted"}
        out["levels"][NAMES[at]] = rows
    return out


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    sub = ap.add_subparsers(dest="what", required=True)
    one = sub.add_parser("start")
    one.add_argument("save", type=Path)
    one.add_argument("level", type=int, choices=range(4))
    one.add_argument("out", type=Path)
    sub.add_parser("stage")
    one = sub.add_parser("read")
    one.add_argument("normal", type=Path, nargs="+")
    one.add_argument("--at", action="append", required=True, metavar="LEVEL=FOLDER")
    one.add_argument("--check", type=Path)
    one.add_argument("--out", type=Path)
    args = ap.parse_args(argv)
    try:
        if args.what == "start":
            if args.out.exists():
                raise Unfit(f"{args.out.name} is there already")
            args.out.write_bytes(at_level(args.save.read_bytes(), save_state.inspect(args.save)["source_map"], args.level))
            return 0
        if args.what == "stage":
            print(stage(), end="")
            return 0
        normal, others = [], {}
        for folder in args.normal:
            at, found = figures(folder)
            if at != 1:
                raise Unfit(f"{folder.name} is not on Normal")
            normal.append(found)
        for pair in args.at:
            name, _, folder = pair.partition("=")
            at, found = figures(Path(folder))
            if NAMES[at] != name:
                raise Unfit(f"{Path(folder).name} is on {NAMES[at]}, not {name}")
            others[at] = found
    except (Unfit, save_state.Unreadable, OSError, ValueError, StopIteration, struct.error) as exc:
        print(f"level-trip: refused: {exc}", file=sys.stderr)
        return 2
    text = json.dumps(told(normal, others), indent=1) + "\n"
    if args.check:
        if args.check.read_text(encoding="utf-8") != text:
            print("level-trip: the artifact is not what the saves give", file=sys.stderr)
            return 1
    elif args.out:
        args.out.write_text(text, encoding="utf-8")
    else:
        print(text, end="")
    return 0


if __name__ == "__main__":
    sys.exit(main())

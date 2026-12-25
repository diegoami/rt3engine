#!/usr/bin/env python3
"""The other companies and chairmen of the original, month by month (#494, #431).

    python3 tools/rivals-count.py RUN... [--check FILE | --out FILE]

A RUN is a folder with `start.gms`, `month-1.gms`, `month-2.gms` and so on, a month
apart. The player gave no order and has no train, so every train is another's.

What is counted, and what a chairman's search is taken for, was declared before the
new games were played (docs/evidence/rivals-observed-v1.md).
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

SCHEMA = "rivals-count/v1"
MINUTES, DAY = 0x15, save_state.DAY
# In a player's record: played by a person, the minutes from the game's start before which none
# founds a company (0x004073a0).
PERSON, WAIT = 0x1e1, 0x1e5
SETTINGS, LEVEL, MAP_NAME = struct.pack("<I", 0x3714), 0x7d, 17
YEAR = 336


class Unfit(Exception):
    """The runs do not hold what is counted here."""


def level(data, name):
    """The level of difficulty in a save's settings: 0 Easy, 1 Normal, 2 Hard, 3 Expert."""
    at = data.find(SETTINGS)
    while at >= 0 and not data.startswith(name.encode("latin-1"), at + 4 + MAP_NAME):
        at = data.find(SETTINGS, at + 1)
    if at < 0:
        raise Unfit("no settings")
    return data[at + 4 + LEVEL]


def counted(fields, records, level_):
    """What one save says: the others' companies and trains, and every chairman."""
    slots = sorted({int(key.split("]")[0].split("[")[1]) for key in fields if key.startswith("companies[")})
    own = {fields[f"players[{n}].company"] for n, record in enumerate(records) if struct.unpack_from("<i", record, PERSON)[0]}
    others = [fields[f"companies[{n}].id"] for n in slots if fields[f"companies[{n}].active"] and fields[f"companies[{n}].id"] not in own]
    chairmen = [{"id": fields[f"players[{n}].id"], "in_use": fields[f"players[{n}].in_use"], "person": bool(struct.unpack_from("<i", record, PERSON)[0]),
                 "company": fields[f"players[{n}].company"], "cash": round(fields[f"players[{n}].cash"], 2),
                 "wait": struct.unpack_from("<i", record, WAIT)[0] / DAY, "shares": sum(fields[f"players[{n}].holdings"])} for n, record in enumerate(records)]
    return {"minutes": fields["minutes"], "level": level_, "companies": len(others), "wound_up": sum(not fields[f"companies[{n}].active"] for n in slots),
            "trains": fields["count.trains"], "stations": fields["count.stations"], "chairmen": chairmen}


def fate(run, at):
    """What became of one chairman's search: founded, set back by one or five years, or not due."""
    first, begun = run[0]["chairmen"][at], run[0]["minutes"]
    if first["person"] or not first["in_use"]:
        return {"wait": first["wait"], "fate": "not-asked"}
    for month, one in enumerate(run[1:], 1):
        him = one["chairmen"][at]
        if him["company"]:
            return {"wait": first["wait"], "fate": "founded", "month": month}
        if him["wait"] != first["wait"]:
            back = round(him["wait"] - first["wait"], 3)
            return {"wait": first["wait"], "fate": {YEAR: "set-back-one-year", 5 * YEAR: "set-back-five-years"}.get(back, "set-back-otherwise"), "by": back, "month": month}
    due = (run[-1]["minutes"] - begun) // DAY >= first["wait"]
    return {"wait": first["wait"], "fate": "due-and-nothing" if due else "not-due"}


def told(runs):
    """The artifact from the runs, by name."""
    out = {"schema": SCHEMA, "runs": {}}
    for name, run in runs.items():
        if len({len(one["chairmen"]) for one in run}) != 1:
            raise Unfit(f"{name}: the number of chairmen changes")
        out["runs"][name] = {
            "level": run[0]["level"], "wound_up": run[0]["wound_up"], "companies": [one["companies"] for one in run], "trains": [one["trains"] for one in run],
            "stations": [one["stations"] for one in run], "cash": [[one["chairmen"][n]["cash"] for one in run] for n in range(len(run[0]["chairmen"]))],
            "chairmen": [fate(run, n) for n in range(len(run[0]["chairmen"]))]}
    return out


def read(folder):
    """A run's saves, from the start on, a month apart."""
    months = sorted(int(found[1]) for path in folder.glob("month-*.gms") if (found := re.fullmatch(r"month-(\d+)\.gms", path.name)))
    if not months or months != list(range(1, len(months) + 1)):
        raise Unfit(f"{folder.name}: a month is missing")
    run = []
    for tag in ("start", *(f"month-{n}" for n in months)):
        path = folder / f"{tag}.gms"
        held, state = save_state.inspect(path), save_state.read(path)
        data = path.read_bytes()
        run.append(counted(state["fields"], save_state.tail(data, held["players"], save_state.PLAYER), level(data, held["source_map"])))
    for month, one in enumerate(run):
        if one["minutes"] // save_state.MONTH != run[0]["minutes"] // save_state.MONTH + month:
            raise Unfit(f"{folder.name}: the saves are not a month apart")
    return run


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("runs", type=Path, nargs="+")
    ap.add_argument("--check", type=Path)
    ap.add_argument("--out", type=Path)
    args = ap.parse_args(argv)
    try:
        # A run's saves lie in a folder of its name, or as replay_save.py leaves them.
        name = lambda folder: folder.parent.parent.name if folder.name == "saves" else folder.name
        found = told({name(folder): read(folder) for folder in args.runs})
        if len(found["runs"]) != len(args.runs):
            raise Unfit("two runs of one name")
    except (Unfit, save_state.Unreadable, OSError, KeyError, struct.error) as exc:
        print(f"rivals-count: refused: {exc}", file=sys.stderr)
        return 2
    text = re.sub(r"\[\s+((?:[^\[\]{}]|\n)*?)\s+\]", lambda m: "[" + re.sub(r"\s*\n\s*", " ", m.group(1)) + "]", json.dumps(found, indent=1)) + "\n"
    if args.check:
        if args.check.read_text(encoding="utf-8") != text:
            print("rivals-count: the artifact is not what the runs give", file=sys.stderr)
            return 1
    elif args.out:
        args.out.write_text(text, encoding="utf-8")
    else:
        print(text, end="")
    return 0


if __name__ == "__main__":
    sys.exit(main())

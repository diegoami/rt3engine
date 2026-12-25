#!/usr/bin/env python3
"""One car told to carry one cargo by name to where it is worth less, in both programs
(#455, F and B of docs/evidence/rules-106-v1.md).

    python3 tools/named-car.py author <save> <out.gms> [--cargo 8]
    python3 tools/named-car.py stage > FILE
    python3 tools/named-car.py read RUN... [--check FILE | --out FILE]

`author` changes the orders of the one train of a version-9701 save, in place: at every
stop its cars are chosen one by one, and the first is for that cargo by name. `stage`
writes the stage file for tools/oracle/play_stage.py. A RUN is a folder `<program>-<n>`
with the saves of one run, `<MMDD>-<HH>.gms`; the program is `105` or `106`.

A version-9901 save with a railway is not listed by the project's reader. So the car and
the company are found here by what their records begin with, in both versions alike, and a
save in which that is not one place each is refused. What each program should show was
declared before the runs (docs/evidence/named-car-v1.md).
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

SCHEMA = "named-car/v1"
DAY = save_state.DAY
QUICKSAVE = "Saved Games/Quicksave.gms"
STOP, STOPS_AT, BY_CAR = 51, 8, 0x40    # a stop's bytes; where the first lies after the trains' records
VEHICLE = 0x36a                         # the car's kind in its record; the cargo and what follows it
CARGO, LOADS, VALUE, PART, COST = 0x38c, 0x398, 0x39c, 0x3a0, 0x3a4
FREIGHT, CASH = 0xd7f + 2 * 88, 0xd7f + 13 * 88
TERMS = 1.13 * 1.15 * 1.15              # the level Normal, both towns' railways in their first year
MOVING = 1 - 0.2 * 1.1 / 336            # a day of clothing on the way
FIRST_PAY = 12211.141                   # of the load that is aboard at the start
# From, to (days after 1 January), saves a day.
PLAN = ((33, 54, 4), (68, 94, 1))
OPENED = save_state.minutes_of(1829, 1, 1)


class Unfit(Exception):
    """The save cannot be made into the case, or a run cannot be read."""


def author(data, trains, cargo):
    """The save with its one train told to take a car of one cargo at each stop."""
    if trains["records"] != 1:
        raise Unfit(f"{trains['records']} trains: the case has one")
    data, first = bytearray(data), trains["end_offset"] + STOPS_AT
    count, rest = divmod(trains["trailer_bytes"] - STOPS_AT, STOP)
    if count != 2 or rest != 0:
        raise Unfit("the train does not have two stops")
    for number in range(count):
        at = first + number * STOP
        if struct.unpack_from("<i", data, at + 0x24)[0] != 900 or data[at + 0x28] != 0 or struct.unpack_from("<H", data, at + 0x29)[0] != number + 1:
            raise Unfit("the orders are not those of a new train between stations 1 and 2")
        struct.pack_into("<8i", data, at + 1, cargo, *[0] * 7)
        data[at + 0x28] |= BY_CAR
    return bytes(data)


def moments():
    return [OPENED + part * DAY // each for first, last, each in PLAN for part in range(first * each, last * each + 1)]


def named(minutes):
    date, clock = save_state.date_of(minutes).split()
    return date[5:7] + date[8:10] + "-" + clock[:2]


def stage():
    """The stage file of one run."""
    out, before = [], None
    for minutes in moments():
        date, clock = save_state.date_of(minutes).split()
        if before is None or minutes - before > DAY:
            eve = save_state.date_of(minutes - DAY).split()[0]
            out += ["speed 3", f"waitdate {eve} 300"]
        out += ["speed 1", f"waitdate {date}-{clock[:2]} 60", "speed 0", "key shift+F7", f"waitfile 60 {QUICKSAVE}", f"keep {QUICKSAVE} {{name}}-{named(minutes)}", f"observe {named(minutes)}"]
        before = minutes
    return out


def places(data, key, ahead, fits):
    """Where the records begin that have `key` at `ahead` and hold what `fits` asks."""
    found, at = [], data.find(key)
    while at >= 0:
        if at >= ahead and fits(at - ahead):
            found.append(at - ahead)
        at = data.find(key, at + 1)
    return found


def seen(data, kind=b"BoxA\0", company=(3, b"Great Republic\0")):
    """The date, the freight car if the train has one, and the company's money."""
    number = lambda at: struct.unpack_from("<i", data, at)[0]
    whom = places(data, company[1], 4, lambda at: number(at) == company[0] and number(at + 0x3f) == 1)
    if len(whom) != 1:
        raise Unfit(f"{len(whom)} records of the company")
    cars = places(data, kind, VEHICLE, lambda at: at + COST + 4 <= len(data) and number(at + 0x390) == 1 and 0 <= number(at + CARGO) < save_state.CARGOES)
    if len(cars) > 1:
        raise Unfit(f"{len(cars)} freight cars: the case has one")
    real = lambda at: struct.unpack_from("<f", data, at)[0]
    car = None
    if cars and real(cars[0] + LOADS) > 0:
        car = {"cargo": number(cars[0] + CARGO), "loads": real(cars[0] + LOADS), "value": real(cars[0] + VALUE), "kept": real(cars[0] + PART), "cost": real(cars[0] + COST)}
    return {"minutes": struct.unpack_from("<I", data, save_state.SCENARIO + 0x15)[0], "car": car,
            "freight": struct.unpack_from("<d", data, whom[0] + FREIGHT)[0], "cash": struct.unpack_from("<d", data, whom[0] + CASH)[0]}


def says(run, program, cargo=8):
    """What a run shows of each rule, and whether it is what its program should show."""
    first = next((n for n, one in enumerate(run) if one["freight"] > 0), None)
    if not first or run[first]["car"] or abs(run[first]["freight"] - FIRST_PAY) > 0.02:
        raise Unfit("the saves do not show the first load come in")
    rows = [save_state.date_of(run[first]["minutes"])]
    back = next((n for n in range(first, len(run)) if run[n]["car"]), None)
    out = {"first_load_in": rows[0], "loaded_back": None, "taken": None, "loss": "not-seen", "price": "not-seen", "paid": "not-seen"}
    # The way back takes a month: a car that is first seen after the first stretch of saves was loaded at Bath.
    here = back is not None and run[back]["minutes"] <= OPENED + PLAN[0][1] * DAY + DAY // 2
    out["taken"] = here
    out["choice"] = "holds" if here == (program == "106") else "refuted"
    if not here:
        return out
    car = run[back]["car"]
    there = (car["value"] / TERMS + car["cost"]) / car["loads"]
    out.update(loaded_back=save_state.date_of(run[back]["minutes"]), car={name: round(value, 4) for name, value in car.items()}, price_here=round(car["cost"] / car["loads"], 2), price_there=round(there, 2))
    out["loss"] = "holds" if car["cargo"] == cargo and car["value"] < 0 else "refuted"
    out["price"] = "holds" if abs(there - 16 * round(there / 16)) <= 1 else "refuted"
    came = next((n for n in range(back, len(run)) if run[n]["freight"] != run[first]["freight"]), None)
    if came is not None and run[came - 1]["car"]:
        last = run[came - 1]["car"]
        got, cash = run[came]["freight"] - run[came - 1]["freight"], run[came]["cash"] - run[came - 1]["cash"]
        turns = run[came]["minutes"] // DAY - run[came - 1]["minutes"] // DAY
        could = [last["value"] * last["kept"] * MOVING ** n for n in range(turns + 1)]
        out.update(came_back=save_state.date_of(run[came]["minutes"]), got=round(got, 3), cash=round(cash, 3), figured=[round(one, 3) for one in could])
        out["paid"] = "holds" if any(abs(got - one) <= 0.02 for one in could) else "refuted"
    return out


def told(runs):
    """The artifact from the runs, by name."""
    if sorted({name.split("-")[0] for name in runs}) != ["105", "106"]:
        raise Unfit("both programs are asked for")
    return {"schema": SCHEMA, "runs": {name: says(run, name.split("-")[0]) for name, run in sorted(runs.items())}}


def read(folder):
    run = [seen((folder / f"{named(minutes)}.gms").read_bytes()) for minutes in moments()]
    for one, minutes in zip(run, moments()):
        if not 0 <= one["minutes"] - minutes < DAY // 4:
            raise Unfit(f"{folder.name}: a save is not of its moment")
    return run


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    sub = ap.add_subparsers(dest="does", required=True)
    made = sub.add_parser("author")
    made.add_argument("save", type=Path)
    made.add_argument("out", type=Path)
    made.add_argument("--cargo", type=int, default=8)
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
            if held["version"] != 9701 or args.out.exists():
                raise Unfit("not a version-9701 save, or the new one is already there")
            args.out.write_bytes(author(args.save.read_bytes(), held["trains"], args.cargo))
            return 0
        found = told({folder.name: read(folder) for folder in args.runs})
    except (Unfit, save_state.Unreadable, OSError, KeyError, struct.error) as exc:
        print(f"named-car: refused: {exc}", file=sys.stderr)
        return 2
    text = re.sub(r"\[\s+((?:[^\[\]{}]|\n)*?)\s+\]", lambda m: "[" + re.sub(r"\s*\n\s*", " ", m.group(1)) + "]", json.dumps(found, indent=1)) + "\n"
    if args.check:
        if args.check.read_text(encoding="utf-8") != text:
            print("named-car: the artifact is not what the runs give", file=sys.stderr)
            return 1
    elif args.out:
        args.out.write_text(text, encoding="utf-8")
    else:
        print(text, end="")
    for name, run in found["runs"].items():
        print(f"named-car: {name}: " + ", ".join(f"{rule} {run[rule]}" for rule in ("choice", "loss", "price", "paid")), file=sys.stderr)
    return 0


if __name__ == "__main__":
    sys.exit(main())

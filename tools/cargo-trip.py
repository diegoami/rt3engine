#!/usr/bin/env python3
"""One train's one cargo in the original, from its purchase to the month after its
delivery, against the rules read from the program (#440).

    python3 tools/cargo-trip.py stage {trip|control|watch} > FILE
    python3 tools/cargo-trip.py read TRIP TRIP --control CONTROL [--watch JSON] [--check FILE | --out FILE]

`stage` writes the stage file of a run for tools/oracle/play_stage.py: the railway of
tools/oracle/stages/railway-british-isles.txt, built step by step while the game
stands, and a save at each moment of the plan. `control` buys no train. `watch` has no save
between two days, but every change of the clock and the money there.

A TRIP, or the CONTROL, is a folder with the saves of one run, `<name>-<moment>.gms`. The
rules, what each could be refuted by and the tolerances were declared before the
runs (docs/evidence/cargo-trip-v1.md). A rule of which the saves do not show the moment
is `not-seen`, never held.
"""
import argparse
import json
import math
import re
import struct
import subprocess
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(REPO / "tools" / "oracle"))
import save_state

SCHEMA = "cargo-trip/v1"
READER = ["cargo", "run", "-q", "--release", "-p", "rt3ctl", "--example", "trip_state", "--"]
KEPT = REPO / "tools" / "oracle" / "stages" / "railway-british-isles.txt"
QUICKSAVE = "Saved Games/Quicksave.gms"
DAY, QUARTER = save_state.DAY, save_state.QUARTER_DAY
OPENED = save_state.minutes_of(1829, 1, 1)
# Days after the opening: (from, to, saves a day). The first trip is known to end
# about the 38th. Run `a` was played with single days to the 34th, and ended its trip on the 33rd.
PLAN = ((0, 9, 4), (9, 27, 1), (27, 30, 4), (30, 32, 1), (32, 54, 4), (54, 55, 1), (55, 58, 4))
WATCHED = (33, 58)

LEVELS = (1.37, 1.13, 1.03, 0.93)       # 0x005f3c98
FLOOR = 1500                            # 0x0047f910
MOST_CARS = 8                           # the same
FIRST_CAR = 8064                        # 0x004ac6d0
UNLOAD, VARIES = (3 + 4 * 1) * 1152, 0.25     # 0x004adf30, one load
FACTOR = {8: 0.2}                       # the cargo's own file: clothing


class Unfit(Exception):
    """The runs do not hold what is asked of them."""


def moments():
    """The minutes at which a run is saved after its purchase, in order."""
    found = {OPENED + at * DAY // each for first, last, each in PLAN for at in range(first * each + 1, last * each + 1)}
    return sorted(found)


def named(minutes):
    """`0201-06` for six in the morning of 1 February."""
    date, clock = save_state.date_of(minutes).split()
    return date[5:7] + date[8:10] + "-" + clock[:2]


def until(minutes):
    """A moment as `waitdate` takes it: the hour after the day."""
    date, clock = save_state.date_of(minutes).split()
    return f"{date}-{clock[:2]}"


def stage(case, kept):
    """The stage file of one run."""
    def save(tag):
        return ["key shift+F7", f"waitfile 60 {QUICKSAVE}", f"keep {QUICKSAVE} {{name}}-{tag}", f"observe {tag}"]
    lines = kept.splitlines()
    train = next(at for at, line in enumerate(lines) if line.startswith("# The train:"))
    bought = next(at for at, line in enumerate(lines) if line == "shot {name}-train")
    out = [*save("opened"), *lines[:train], *save("built")]
    if case != "control":
        out += [*lines[train:bought + 1], *save("bought")]
    at = moments()
    if case == "watch":
        first, last = (OPENED + day * DAY for day in WATCHED)
        date = save_state.date_of(last).split()[0]
        return out + ["speed 3", f"waitdate {until(first - DAY)} 180", "speed 1", f"waitdate {until(first)} 60", "speed 0", *save(named(first)),
                      "speed 1", f"watch {{name}}-trip {date} 400", "speed 0", *save(named(last))]
    for minutes in at:
        out += ["speed 1", f"waitdate {until(minutes)} 60", "speed 0", *save(named(minutes))]
    return out


# ---- reading


def cells(state, spot):
    """The nine cells of a medium station and its own: those whose middle is nearer than
    two cells to the middle of the station's (0x0047f320)."""
    x, z = (math.floor(part) for part in spot)
    return (x, z), [(x + dx, z + dz) for dz in (-1, 0, 1) for dx in (-1, 0, 1)]


def held(state, told, across):
    """What one save says of the trip."""
    grid, fields = state["grid"], state["fields"]
    own = next(key[:-3] for key in fields if re.fullmatch(r"companies\[\d+\]\.id", key) and fields[key] == fields["players[0].company"])
    stations = []
    for station in told["stations"]:
        home, near = cells(state, station["cell"])
        at = lambda name, cell, cargo: grid[name][(cell[1] * across + cell[0]) * save_state.CARGOES + cargo]
        stations.append({**station,
                         "price": [at("price", home, cargo) for cargo in range(save_state.CARGOES)],
                         "home": [at("stock", home, cargo) for cargo in range(save_state.CARGOES)],
                         "stock": [math.fsum(at("stock", cell, cargo) for cell in near) for cargo in range(save_state.CARGOES)],
                         "prices_near": [[at("price", cell, cargo) for cell in near] for cargo in range(save_state.CARGOES)]})
    books = {name: fields[f"{own}.{name}"] for name in ("cash", "loads_this_year", *(name for name in save_state.LEDGER if name and name != "cash"))}
    aboard = [car for car in told["cars"] if car["loads"] > 0]
    return {"minutes": fields["minutes"], "level": told["level"], "stations": stations, "books": books,
            "cars": aboard, "speed": told["trains"][0]["speed"] if told["trains"] else None, "trains": len(told["trains"])}


def wagons(stock):
    """How many cars a stock fills: one a load, and one more for half a load or more."""
    return math.floor(stock) + (stock % 1 >= 0.5)


def keeps(factor, standing):
    """What a day leaves of a load's worth (0x0041bee0, 0x0041ede0)."""
    moving = struct.unpack("<f", struct.pack("<f", 1 - factor * 1.1 / 336))[0]
    return (moving + 1) / 2 if standing else moving


def events(run):
    """The indices of the first saves that show the car loaded, the train under way, the car
    paid and the car loaded again."""
    def first(start, true):
        return None if start is None else next((at for at in range(start, len(run)) if true(run[at])), None)
    loaded = first(0, lambda one: one["cars"])
    left = first(loaded, lambda one: one["speed"] > 0)
    paid = first(left, lambda one: one["books"]["freight_revenue"] > 0)
    unloaded = first(left, lambda one: not one["cars"] or one["cars"][0]["value"] != run[left]["cars"][0]["value"])
    away = first(paid, lambda one: one["speed"] > 0)
    return {"loaded": loaded, "left": left, "paid": paid, "unloaded": unloaded, "away": away}


def says(result, **what):
    return {"result": result, **what}


def judge(run):
    """Each rule against one run: `holds`, `refuted` or `not-seen`, with its figures."""
    seen, out = events(run), {}
    dated = {name: at if at is None else save_state.date_of(run[at]["minutes"]) for name, at in seen.items()}
    names = ("choice", "cars", "taking", "value", "loading", "keeping", "pay", "loads", "putting_down", "unloading")
    if seen["loaded"] is None or not seen["loaded"]:
        return dated, {name: says("not-seen") for name in names}
    at = seen["loaded"]
    before, after = run[at - 1], run[at]
    car = after["cars"][0]
    here, there = ends(before)
    cargo, loads = car["cargo"], car["loads"]
    gains = {number: (there["price"][number] - here["price"][number]) * min(here["stock"][number], 1)
             for number in range(1, save_state.CARGOES) if here["stock"][number] >= 0.5 and here["price"][number]}
    fit = sorted((gain, number) for number, gain in gains.items() if gain > FLOOR)
    out["choice"] = says("holds" if fit and fit[-1][1] == cargo else "refuted", took=cargo, best=[[number, round(gain, 1)] for gain, number in fit[::-1]],
                         below=[[number, round(gain, 1)] for number, gain in sorted(gains.items(), key=lambda one: -one[1]) if gain <= FLOOR][:3])
    due = min(sum(wagons(here["stock"][number]) for _, number in fit), MOST_CARS)
    out["cars"] = says("holds" if len(after["cars"]) == due else "refuted", has=len(after["cars"]), due=due)
    gone = here["stock"][cargo] - ends(after)[0]["stock"][cargo]
    same = before["minutes"] == after["minutes"]
    out["taking"] = says(("holds" if abs(gone - loads) <= 1e-4 else "refuted") if same else "not-seen", gone=round(gone, 5), loads=round(loads, 5))
    terms = LEVELS[after["level"]] * (here["terms"] + 1) / 2 * (there["terms"] + 1) / 2
    figured = (there["price"][cargo] * loads - car["cost"]) * terms
    out["value"] = says(("holds" if abs(figured - car["value"]) <= 0.01 else "refuted") if same else "not-seen",
                        figured=round(figured, 3), has=round(car["value"], 3), level=after["level"], terms=[round(here["terms"], 4), round(there["terms"], 4)],
                        price_here=here["price"][cargo], price_there=there["price"][cargo], cost=round(car["cost"], 2))
    left = seen["left"]
    if left is None:
        out.update({name: says("not-seen") for name in names if name not in out})
        return dated, out
    stood = [run[left - 1]["minutes"] - run[0]["minutes"], run[left]["minutes"] - run[0]["minutes"]]
    due = FIRST_CAR
    out["loading"] = says("holds" if stood[0] <= due <= stood[1] else "refuted", between=stood, due=due)
    out["keeping"] = kept(run, at, seen["unloaded"], left)
    out["pay"] = out["loads"] = out["putting_down"] = out["unloading"] = says("not-seen")
    if seen["paid"] is None:
        return dated, out
    paid = seen["paid"]
    last, now = run[paid - 1], run[paid]
    carried = last["cars"][0]
    got = now["books"]["freight_revenue"] - last["books"]["freight_revenue"]
    days = now["minutes"] // DAY - last["minutes"] // DAY
    # The train came in after any number of the days' turns between the two saves.
    could = [carried["value"] * carried["kept"] * keeps(FACTOR[cargo], False) ** turns for turns in range(days + 1)] if cargo in FACTOR else []
    out["pay"] = says("holds" if any(abs(got - one) <= 0.02 for one in could) else "refuted", got=round(got, 3), figured=[round(one, 3) for one in could])
    more = now["books"]["loads_this_year"] - last["books"]["loads_this_year"]
    out["loads"] = says("holds" if abs(more - carried["loads"]) <= 1e-4 else "refuted", counted=round(more, 5), aboard=round(carried["loads"], 5))
    came = ends(now)[1]["home"][cargo] - ends(last)[1]["home"][cargo]
    out["putting_down"] = says("holds" if abs(came - carried["loads"]) <= 0.1 else "refuted", came=round(came, 4), aboard=round(carried["loads"], 4))
    out["unloading"] = unloading(run, paid, seen["away"])
    return dated, out


def unloading(run, paid, away):
    """The stand at the far end: at least the unloading, and with a new car its loading."""
    if away is None:
        return says("not-seen")
    span = [run[away - 1]["minutes"] - run[paid]["minutes"], run[away]["minutes"] - run[paid - 1]["minutes"]]
    again = FIRST_CAR if run[away]["cars"] else 0
    due = [UNLOAD * (1 - VARIES) + again, UNLOAD * (1 + VARIES) + again]
    return says("holds" if span[1] >= due[0] and span[0] <= due[1] else "refuted", between=span, due=due, loaded_again=bool(again))


def ends(one):
    """The station the train is bought at and the one it goes to, in the route's order."""
    if len(one["stations"]) != 2:
        raise Unfit(f"{len(one['stations'])} stations: the trip is between two")
    return one["stations"]


def kept(run, loaded, until_, left):
    """The part kept, day by day: each day takes the moving share or, standing, half of it."""
    last = until_ if until_ is not None else len(run)
    steps, wrong = [], []
    for before, after in zip(run[loaded:last - 1], run[loaded + 1:last]):
        cargo = after["cars"][0]["cargo"]
        if after["cars"][0]["loads"] != before["cars"][0]["loads"]:
            continue            # topped up: the new part is whole
        if cargo not in FACTOR:
            return says("not-seen", why="the cargo's own factor is not declared")
        days = after["minutes"] // DAY - before["minutes"] // DAY
        ratio = after["cars"][0]["kept"] / before["cars"][0]["kept"]
        standing = after["speed"] == 0
        fits = abs(ratio - keeps(FACTOR[cargo], standing) ** days) <= 2e-7 * max(days, 1)
        steps.append([days, standing])
        if not fits:
            wrong.append([save_state.date_of(after["minutes"]), days, standing, ratio])
    if not steps:
        return says("not-seen")
    return says("refuted" if wrong else "holds", days=sum(days for days, _ in steps), standing=sum(days for days, still in steps if still), wrong=wrong[:5])


def read(folder, across, reader=READER):
    """A run's saves in the order of the game's clock and of the steps before it."""
    order = {"opened": 0, "built": 1, "bought": 2}
    paths = sorted(folder.glob("*.gms"), key=lambda path: (order.get(path.stem.split("-", 1)[1], 3), path.stem))
    if not paths:
        raise Unfit(f"{folder.name}: no saves")
    ran = subprocess.run([*reader, *map(str, paths)], cwd=REPO, capture_output=True, text=True)
    if ran.returncode:
        raise Unfit(f"{folder.name}: {ran.stderr.strip()}")
    run = [held(save_state.read(path), told, across) for path, told in zip(paths, map(json.loads, ran.stdout.splitlines()))]
    if any(b["minutes"] < a["minutes"] for a, b in zip(run, run[1:])):
        raise Unfit(f"{folder.name}: the saves do not follow the game's clock")
    return [one for one in run if len(one["stations"]) == 2]


def table(run, cargo):
    """The run as rows: the date, the car, both stations' price and stock of the cargo, the books."""
    rows = []
    for one in run:
        car = one["cars"][0] if one["cars"] else None
        here, there = ends(one)
        rows.append([save_state.date_of(one["minutes"]), one["speed"] and round(one["speed"], 2),
                     car and [car["cargo"], round(car["loads"], 4), round(car["value"], 3), round(car["kept"], 7)],
                     here["price"][cargo], round(here["stock"][cargo], 4), there["price"][cargo], round(there["home"][cargo], 4), round(there["stock"][cargo], 4),
                     round(one["books"]["cash"], 2), round(one["books"]["freight_revenue"], 3)])
    return rows


def months(run):
    """What the books took on across each turn of a month."""
    out = []
    for before, after in zip(run, run[1:]):
        if before["minutes"] // save_state.MONTH != after["minutes"] // save_state.MONTH:
            lines = {name: round(after["books"][name] - before["books"][name], 3) for name in after["books"]}
            out.append({"from": save_state.date_of(before["minutes"]), "to": save_state.date_of(after["minutes"]),
                        "changed": {name: value for name, value in lines.items() if value}})
    return out


def upkeep(run):
    """Each change of the train's own lines in the books, by the save that shows it first."""
    lines, out = ("train_maintenance", "fuel"), []
    for before, after in zip(run, run[1:]):
        changed = {line: round(after["books"][line] - before["books"][line], 3) for line in lines}
        if any(changed.values()):
            out.append([save_state.date_of(after["minutes"])[:10], *changed.values()])
    return out


def offered(run, at):
    """What a station's cargoes would gain at the other end when the train stands there empty."""
    if at is None:
        return None
    other, here = ends(run[at])
    gains = [[number, round(here["stock"][number], 3), other["price"][number] - here["price"][number]]
             for number in range(1, save_state.CARGOES) if here["stock"][number] >= 0.5 and here["price"][number]]
    return sorted(gains, key=lambda one: -one[2])[:3]


def seen_paid(watched):
    """Each change of the freight's revenue in a watched run: when, how much, and what else
    of the books changed in the same sample or the next."""
    names, out, entries = watched["names"], [], [entry[1:] for entry in watched["entries"]]
    at = names.index("freight_revenue")
    books = [n for n, name in enumerate(names) if name not in ("minutes", "random")]
    for n in range(1, len(entries)):
        if entries[n][at] != entries[n - 1][at]:
            then = entries[min(n + 1, len(entries) - 1)]
            out.append({"date": save_state.date_of(entries[n][0]), "revenue": round(entries[n][at] - entries[n - 1][at], 3),
                        "with": {names[b]: round(then[b] - entries[n - 1][b], 3) for b in books if b != at and then[b] != entries[n - 1][b]}})
    return out


def told(trips, control, watched=None):
    """The artifact from the runs, by name."""
    out = {"schema": SCHEMA, "runs": {}, "rules": {}}
    cargoes = set()
    for name, run in trips.items():
        dated, rules = judge(run)
        cargo = next((one["cars"][0]["cargo"] for one in run if one["cars"]), None)
        cargoes.add(cargo)
        out["runs"][name] = {"cargo": cargo, "events": dated, "rules": rules, "months": months(run), "upkeep": upkeep(run),
                             "offered_back": offered(run, events(run)["paid"]), "rows": table(run, cargo or 0)}
        for rule, found in rules.items():
            out["rules"].setdefault(rule, []).append(found["result"])
    if any(one["trains"] or one["cars"] or one["books"]["freight_revenue"] for one in control):
        raise Unfit("the control has a train or earned from freight")
    out["control"] = {"months": months(control), "rows": table(control, next(iter(cargoes - {None}), 0))}
    if watched:
        steps = seen_paid(watched)
        pays = [step for step in steps if step["revenue"] > 0]
        out["watched"] = {"steps": steps, "result": "not-seen" if not pays else "holds" if all(
            step["with"].keys() == {"cash"} and abs(step["with"]["cash"] - step["revenue"]) <= 0.01 for step in pays) and len(pays) == 1 else "refuted"}
        out["rules"]["at_once"] = [out["watched"]["result"]]
    return out


def format_report(found):
    text = json.dumps(found, indent=1) + "\n"
    return re.sub(r"\[\s+((?:[^\[\]{}]|\n)*?)\s+\]", lambda m: "[" + re.sub(r"\s*\n\s*", " ", m.group(1)) + "]", text)


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    sub = ap.add_subparsers(dest="does", required=True)
    plan = sub.add_parser("stage")
    plan.add_argument("case", choices=("trip", "control", "watch"))
    of = sub.add_parser("read")
    of.add_argument("trips", type=Path, nargs="+")
    of.add_argument("--control", type=Path, required=True)
    of.add_argument("--watch", type=Path)
    of.add_argument("--across", type=int, default=80)
    of.add_argument("--check", type=Path)
    of.add_argument("--out", type=Path)
    args = ap.parse_args(argv)
    if args.does == "stage":
        print("\n".join(stage(args.case, KEPT.read_text(encoding="utf-8"))))
        return 0
    try:
        if len(args.trips) < 2:
            raise Unfit("one trip is no pair")
        found = told({folder.name: read(folder, args.across) for folder in args.trips}, read(args.control, args.across),
                     json.loads(args.watch.read_text(encoding="utf-8")) if args.watch else None)
    except (Unfit, save_state.Unreadable, OSError, KeyError, ValueError) as exc:
        print(f"cargo-trip: refused: {exc}", file=sys.stderr)
        return 2
    text = format_report(found)
    if args.check:
        if args.check.read_text(encoding="utf-8") != text:
            print("cargo-trip: the artifact is not what the runs give", file=sys.stderr)
            return 1
    elif args.out:
        args.out.write_text(text, encoding="utf-8")
    else:
        print(text, end="")
    for rule, results in found["rules"].items():
        print(f"cargo-trip: {rule}: {', '.join(results)}", file=sys.stderr)
    return 0


if __name__ == "__main__":
    sys.exit(main())

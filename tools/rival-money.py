#!/usr/bin/env python3
"""What the other companies of the original have, owe, earn and look for, month by month (#538).

    python3 tools/rival-money.py FOLDER [--from N] [--to N] [--check FILE | --out FILE] [--table]

FOLDER holds a game's saves `month-N.gms`, a month apart. For each company that is not the
player's: cash, each bond, shares, the year's books, trains, buildings, track, and the marks of its last
look for a line and for an industry; for each of its trains the year's revenue, upkeep and fuel;
for the towns of its stations the sums of the year. Then what changed between two saves: bonds
issued, repaid or exchanged, shares, trains, a look for a line and whether the track grew.

What is read and how a change is named was declared before the runs
(docs/evidence/rivals-observed-v1.md). A change is seen between two saves; the order of two in
one month is not.
"""
import argparse
import json
import re
import struct
import subprocess
import sys
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(REPO / "tools" / "oracle"))
import save_state

SCHEMA = "rival-money/v1"
TOWNS = ["cargo", "run", "-q", "--release", "-p", "rt3ctl", "--example", "town_buildings", "--"]
PERSON = 0x1e1                                          # a player's record: played by a person
BONDS, DIVIDEND_PAID, LOADS, PRICE = 0x5f, 0x53, 0x323, 0xd7b
# A company's marks: its next look for a line, its last turn of trains, its last look for an industry
# (0x00401a95, 0x00401b91, 0x00401c07).
NEXT_LINE, TRAINS_TURN, INDUSTRY = 0xd1d, 0xd25, 0xd29
TRAIN, OWNER, BOUGHT = 473, 0x51, 0xd4
REVENUE, UPKEEP, FUEL = 0x109, 0x131, 0x159             # of a train by years ago, ten each
STATION, STATION_BUILDING = 1549, 0x4
NUMBER, OWNED, TOWN_OF, TOWN_SUMS, TOWN_WORTH = 0x2a4, 0x276, 0x26e, 0x2ca, 0x306
PREFIX = 8
KIND = 0x3ae                                            # the name of a building's model
LINES = ("express_revenue", "freight_revenue", "industry_profits", "misc_revenue", "track_maintenance", "station_maintenance", "train_maintenance",
         "fuel", "interest", "overhead", "salaries", "misc_costs")


class Unfit(Exception):
    """The saves cannot be read as one game."""


def word(record, at, kind="i"):
    return struct.unpack_from("<" + kind, record, at)[0]


def mark(minutes):
    return save_state.date_of(minutes) if minutes else None


def company(record):
    """One company's money, its books of the year and its marks."""
    one = save_state.company(record)
    bonds = [[word(record, BONDS + 12 * n), word(record, BONDS + 12 * n + 4), round(word(record, BONDS + 12 * n + 8, "f"), 5)] for n in range(one["bond_count"])]
    return {"id": one["id"], "name": one["name"], "cash": round(one["cash"], 2), "bonds": sorted(bonds), "shares": one["shares"], "price": round(word(record, PRICE, "f"), 2),
            "dividend": round(one["dividend_rate"], 3), "dividend_paid": round(word(record, DIVIDEND_PAID, "f"), 3), "loads": round(word(record, LOADS, "f"), 2),
            "books": {line: round(one[line], 2) for line in LINES if round(one[line], 2)},
            "stands_at": {line: round(one[line]) for line in ("stations", "track", "trains", "industry_buildings")},
            "next_line": mark(word(record, NEXT_LINE)), "trains_turn": mark(word(record, TRAINS_TURN)), "industry": mark(word(record, INDUSTRY))}


def train(record):
    return {"company": word(record, OWNER), "bought": word(record, BOUGHT), **{name: round(word(record, at, "f"), 2) for name, at in (("revenue", REVENUE), ("upkeep", UPKEEP), ("fuel", FUEL))}}


def slots(path, reader=TOWNS):
    """The numbers of a game's towns in the order of their records: a map can have gaps."""
    ran = subprocess.run([*reader, str(path)], cwd=REPO, capture_output=True, text=True)
    if ran.returncode:
        raise Unfit(ran.stderr.strip())
    return [town["slot"] for town in json.loads(ran.stdout)["towns"]]


def read(path, numbers):
    """One save: the others' companies, by number. `numbers` are the towns'."""
    held, data = save_state.inspect(path), path.read_bytes()
    part = lambda name, size: save_state.tail(data, held[name], size)
    own = {word(record, 0x1dd) for record in part("players", save_state.PLAYER) if word(record, PERSON)}
    companies = {one["id"]: one for one in map(company, (record for record in part("companies", save_state.COMPANY) if word(record, 0x3f))) if one["id"] not in own}
    trains = part("trains", TRAIN)
    records = part("cities", save_state.CITY)
    if len(records) != len(numbers):
        raise Unfit(f"{path.name}: other towns than the first save has")
    towns = {number: record[PREFIX:] for number, record in zip(numbers, records)}
    buildings = {word(record, PREFIX + NUMBER): record[PREFIX:] for record in part("buildings", save_state.BUILDING)}
    for one in companies.values():
        one.update(trains=[], stations=0, towns={}, buildings=Counter())
    for building in buildings.values():
        if word(building, OWNED) in companies:
            companies[word(building, OWNED)]["buildings"][building[KIND:].split(b"\0")[0].decode("latin-1")] += 1
    for record in trains:
        if word(record, OWNER) in companies:
            found = train(record)
            companies[found.pop("company")]["trains"].append(found)
    for record in part("stations", STATION):
        building = buildings.get(word(record, STATION_BUILDING))
        if building is None or word(building, OWNED) not in companies:
            continue
        one, number = companies[word(building, OWNED)], word(building, TOWN_OF, "H")
        one["stations"] += 1
        if number in towns:
            body = towns[number]
            one["towns"][str(number)] = {"size": round(word(body, 0x25e, "f"), 2), "year": [round(word(body, TOWN_SUMS + 4 * n, "f"), 2) for n in range(6)],
                                                       "worth": [round(word(body, TOWN_WORTH + 4 * n, "f"), 2) for n in range(3)]}
    for one in companies.values():
        one["buildings"] = dict(sorted(one["buildings"].items()))
    return {"minutes": held["calendar"]["minutes"], "track": held["track"]["records"], "companies": companies}


def changes(before, after, track):
    """What one company did between two saves, named by what differs. `track` is how many
    pieces the whole map gained."""
    out = []
    old, new = Counter(map(tuple, before["bonds"])), Counter(map(tuple, after["bonds"]))
    came, went = sorted((new - old).elements()), sorted((old - new).elements())
    owed = lambda bonds: sum(bond[0] for bond in bonds)
    if came or went:
        what = "issued" if not went else "repaid" if not came else "exchanged" if owed(came) == owed(went) else "exchanged and changed"
        out.append({"what": f"bond {what}", "gone": [list(bond) for bond in went], "come": [list(bond) for bond in came]})
    if after["shares"] != before["shares"]:
        out.append({"what": "shares sold" if after["shares"] > before["shares"] else "shares bought back", "by": abs(after["shares"] - before["shares"])})
    if len(after["trains"]) != len(before["trains"]):
        out.append({"what": "trains", "by": len(after["trains"]) - len(before["trains"])})
    if after["next_line"] != before["next_line"]:
        grown = after["stands_at"]["track"] > before["stands_at"]["track"] and track > 0
        out.append({"what": "looked for a line: " + ("laid" if grown else "none"), "mark": [before["next_line"], after["next_line"]]})
    if after["industry"] != before["industry"]:
        out.append({"what": "looked for an industry", "paid": after["stands_at"]["industry_buildings"] - before["stands_at"]["industry_buildings"]})
    if after["dividend"] != before["dividend"]:
        out.append({"what": "dividend", "from": before["dividend"], "to": after["dividend"]})
    return [{**one, "cash": [before["cash"], after["cash"]], "debt": [owed(before["bonds"]), owed(after["bonds"])]} for one in out]


def told(saves):
    """The artifact from a game's saves in order, by month."""
    out = {"schema": SCHEMA, "months": {}, "changes": []}
    for month, save in saves:
        out["months"][str(month)] = {"date": save_state.date_of(save["minutes"]), "track": save["track"], "companies": list(save["companies"].values())}
    for (_, before), (month, after) in zip(saves, saves[1:]):
        for number, one in after["companies"].items():
            if number not in before["companies"]:
                out["changes"].append({"month": month, "company": number, "what": "founded", "cash": [None, one["cash"]], "debt": [None, sum(bond[0] for bond in one["bonds"])]})
            else:
                out["changes"] += [{"month": month, "company": number, **what} for what in changes(before["companies"][number], one, after["track"] - before["track"])]
    return out


def load(folder, first, last):
    found = {int(path.stem.split("-")[1]): path for path in folder.glob("month-*.gms")}
    months = sorted(month for month in found if (first is None or month >= first) and (last is None or month <= last))
    if not months or months != list(range(months[0], months[-1] + 1)):
        raise Unfit(f"{folder.name}: a month is missing")
    numbers = slots(found[months[0]])
    with ThreadPoolExecutor(4) as pool:
        saves = list(pool.map(lambda month: read(found[month], numbers), months))
    if any(after["minutes"] // save_state.MONTH != before["minutes"] // save_state.MONTH + 1 for before, after in zip(saves, saves[1:])):
        raise Unfit(f"{folder.name}: the saves are not a month apart")
    return list(zip(months, saves))


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("folder", type=Path)
    ap.add_argument("--from", dest="first", type=int)
    ap.add_argument("--to", dest="last", type=int)
    ap.add_argument("--check", type=Path)
    ap.add_argument("--out", type=Path)
    ap.add_argument("--table", action="store_true")
    args = ap.parse_args(argv)
    try:
        found = told(load(args.folder, args.first, args.last))
    except (Unfit, save_state.Unreadable, OSError, struct.error) as exc:
        print(f"rival-money: refused: {exc}", file=sys.stderr)
        return 2
    if args.table:
        for one in found["changes"]:
            print(*(f"{name} {value}" for name, value in one.items()), sep="  ")
        return 0
    text = re.sub(r"\[\s+((?:[^\[\]{}]|\n)*?)\s+\]", lambda m: "[" + re.sub(r"\s*\n\s*", " ", m.group(1)) + "]", json.dumps(found, indent=1)) + "\n"
    if args.check:
        if args.check.read_text(encoding="utf-8") != text:
            print("rival-money: the artifact is not what the saves give", file=sys.stderr)
            return 1
    elif args.out:
        args.out.write_text(text, encoding="utf-8")
    else:
        print(text, end="")
    return 0


if __name__ == "__main__":
    sys.exit(main())

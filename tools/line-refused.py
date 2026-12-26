#!/usr/bin/env python3
"""Which test refused a rival its next line, from what the program leaves in the company's record (#538).

    python3 tools/line-refused.py FOLDER... [--check FILE | --out FILE]

A FOLDER holds a game's saves `month-N.gms`, a month apart, each made in the month whose turn it
shows. The meaning of the two fields and what would refute it were declared before they were
looked at (docs/evidence/rival-line-refused-v1.md). The characters' numbers come from the
executable of the installation at RT3_HOME.
"""
import argparse
import json
import os
import re
import struct
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(REPO / "tools" / "oracle"))
import save_state

SCHEMA = "line-refused/v1"
BASE, TABLE, ROW, SPEND, EXTEND = 0x400000, 0x5f2d2b, 39, 0x10, 0x14
CHAIRMAN, NEXT_LINE, NOTHING, FAILED = 0x3b, 0xd1d, 0xd18, 0xd42       # of a company
PERSON, COMPANY_OF, CHARACTER = 0x1e1, 0x1dd, 0x291                    # of a player
LEAST = 400000
YEAR, ECONOMY = 0xd, 0x2d                                              # of the scenario
BONDS, FOUNDED, LEDGER, CASH, OWED, INTEREST = 0x5f, 0x157, 0xd7f, 13, 18, 9
BOND, FEE, MORE = 500000, 0.02, 1000000
BANK = {5: 400000, 6: 800000, 7: 1200000, 8: 1600000, 9: 2000000}      # by the rating with MORE (0x00406118)
OVERDRAFT, NO_BANK = 150000, -100000                                   # what a line may cost beyond the money (0x0040636f, 0x004064b2)


class Unfit(Exception):
    """The saves cannot be read for this."""


def characters(program):
    """Readiness to spend and to extend of a character, from the program's table."""
    header = struct.unpack_from("<I", program, 0x3c)[0]
    count, optional = struct.unpack_from("<H", program, header + 6)[0], struct.unpack_from("<H", program, header + 20)[0]
    for n in range(count):
        _, start, size, at = struct.unpack_from("<4I", program, header + 24 + optional + 40 * n + 8)
        if start <= TABLE - BASE < start + size:
            place = TABLE - BASE - start + at
            return lambda number: struct.unpack_from("<2i", program, place + ROW * number + SPEND)
    raise Unfit("the program has no table of characters where 1.05 has it")


def rating(record, bonds, cash, year, economy, more):
    """The credit rating before it is rounded (0x00425320), for a company never bankrupt, with
    these bonds and this cash in place of the record's. The first five years of a company alone."""
    line = lambda number, ago=0: struct.unpack_from("<d", record, LEDGER + 88 * number + 8 * ago)[0]
    age, prime = year - struct.unpack_from("<H", record, FOUNDED)[0], (9 - economy) / 100
    if not 0 <= age < 5:
        raise Unfit("a company too old for this")
    owed = sum(bond[0] for bond in bonds)
    mean = sum(bond[0] * bond[2] for bond in bonds) / owed if owed else 0
    earned = sum((5 - ago) * sum(line(number, ago) for number in range(1, 13) if number != INTEREST) for ago in range(1, min(age, 4) + 1)) / 10
    interest = (more - owed) * mean + min(cash, 0) * (prime + 0.03)
    cover = earned / -interest if interest else 10
    safe = 10 if cover >= 5 else 5 + cover if cover > 2 else 7 - (2 - cover) * 2 if cover > 1 else 5 - (1 - cover) * 4 if cover > 0 else 0
    safe += (10 - safe) * (5 - age) * 0.1
    assets = cash + sum(line(number) for number in range(14, 18))
    part = (owed + more) / assets if assets > 0 else 1
    sound = (10 if part <= 0.1 else 10 - part * 4 if part < 0.25 else 9 - (part - 0.25) * 8 if part < 0.5 else 7 - (part - 0.5) * 12 if part < 0.75
             else 4 - (part - 0.75) * 16 if part < 1 else 0)
    value = ((sound + safe) / 2 + 2 * sound * safe / 10) / 3 * (0.8, 0.9, 1, 1.1, 1.2)[economy]
    book = assets - owed
    if book < 1e6:
        value -= 10 - book / 1e5
    return min(value - (5 - max(age, 1)) * 0.5, max(age, 1) + 5)


def rounded(value):
    return int(max(0, min(10, value + 0.5)))


def exchanged(record, bonds, cash, year, economy):
    """The rates of a month's new bonds, foretold: all old ones are repaid first, then each new one is
    asked for (0x00401f2c, 0x00401f4c). `bonds` and `cash` are those after it."""
    out, have, cash = [], [], cash - len(bonds) * BOND * (1 - FEE)
    for bond in bonds:
        out.append(round((9 - economy) / 100 + (10 - rounded(rating(record, have, cash, year, economy, BOND))) / 100, 3))
        have.append(bond)
        cash += BOND * (1 - FEE)
    return out


def allowed(record, bonds, cash, year, economy, spend):
    """What a look has to spend, whether the bank would lend, and the most its line may cost."""
    money = int(cash * (200 + spend) / 300)
    lends = rounded(rating(record, bonds, cash, year, economy, 0)) >= 5
    if lends and money > 50000:
        money += BANK.get(min(9, rounded(rating(record, bonds, cash, year, economy, MORE)) + 1), 0)
    return money, lends, money + (OVERDRAFT if lends else NO_BANK)


def read(path, numbers):
    """One save: the others' companies by number."""
    held, data = save_state.inspect(path), path.read_bytes()
    players = {struct.unpack_from("<i", record, 0)[0]: record for record in save_state.tail(data, held["players"], save_state.PLAYER)}
    out = {}
    for record in save_state.tail(data, held["companies"], save_state.COMPANY):
        one, chairman = save_state.company(record), players.get(struct.unpack_from("<i", record, CHAIRMAN)[0])
        if not one["active"] or chairman is None or struct.unpack_from("<i", chairman, PERSON)[0]:
            continue
        spend, extend = numbers(chairman[CHARACTER])
        out[one["id"]] = {"next": struct.unpack_from("<i", record, NEXT_LINE)[0], "nothing": record[NOTHING], "failed": [town for town in struct.unpack_from("<10H", record, FAILED) if town],
                          "cash": one["cash"], "owed": sum(struct.unpack_from("<i", record, 0x5f + 12 * n)[0] for n in range(one["bond_count"])), "spend": spend, "extend": extend,
                          "bonds": [struct.unpack_from("<2if", record, BONDS + 12 * n) for n in range(one["bond_count"])], "record": record}
    at = save_state.SCENARIO
    return {"minutes": held["calendar"]["minutes"], "companies": out, "year": struct.unpack_from("<H", data, at + YEAR)[0], "economy": struct.unpack_from("<i", data, at + ECONOMY)[0]}


def told(games):
    """The artifact: every look for a line, and whether the byte is set where there was none."""
    out = {"schema": SCHEMA, "games": {}}
    for name, saves in games.items():
        looks, quiet, odd, rates = [], 0, [], []
        for (_, before), (month, after) in zip(saves, saves[1:]):
            for number, one in after["companies"].items():
                old = before["companies"].get(number)
                if old is None:
                    continue
                # All bonds of these companies are of BOND, and an exchange renews all of them.
                new = old["bonds"] != one["bonds"] and len(old["bonds"]) == len(one["bonds"])
                if new:
                    rates.append({"month": month, "company": number, "foretold": exchanged(one["record"], one["bonds"], one["cash"], after["year"], after["economy"]), "seen": [round(bond[2], 3) for bond in one["bonds"]]})
                if old["next"] == one["next"]:
                    quiet += 1
                    if one["nothing"]:
                        odd.append([month, number])
                    continue
                refused = "money or size" if not one["nothing"] else "the way or its price" if one["failed"] else "no town worth it"
                as_it_looked = one["cash"] + (2 * FEE * BOND * len(one["bonds"]) if new else 0)
                money, lends, most = allowed(one["record"], old["bonds"], as_it_looked, after["year"], after["economy"], one["spend"])
                looks.append({"month": month, "company": number, "cash": [round(old["cash"]), round(one["cash"])], "owed": old["owed"], "spend": one["spend"], "extend": one["extend"],
                              "money": money, "enough": money >= LEAST, "bank_lends": lends, "line_may_cost": most, "nothing": one["nothing"], "failed": one["failed"], "refused": refused})
        out["games"][name] = {"looks": looks, "months_without_a_look": quiet, "set_without_a_look": odd, "new_bonds": rates,
                              "result": "refuted" if odd else "holds"}
    return out


def load(folder, numbers):
    found = {int(path.stem.split("-")[1]): path for path in folder.glob("month-*.gms")}
    months = sorted(found)
    if len(months) < 2 or months != list(range(months[0], months[-1] + 1)):
        raise Unfit(f"{folder.name}: a month is missing")
    with ThreadPoolExecutor(4) as pool:
        return list(zip(months, pool.map(lambda month: read(found[month], numbers), months)))


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("folders", type=Path, nargs="+")
    ap.add_argument("--check", type=Path)
    ap.add_argument("--out", type=Path)
    args = ap.parse_args(argv)
    try:
        numbers = characters(Path(os.environ["RT3_HOME"], "RT3.exe").read_bytes())
        found = told({folder.name: load(folder, numbers) for folder in args.folders})
    except (Unfit, save_state.Unreadable, OSError, KeyError, struct.error) as exc:
        print(f"line-refused: refused: {exc}", file=sys.stderr)
        return 2
    text = re.sub(r"\{\s+((?:[^{}\[\]]|\[[^\[\]{}]*\])*?)\s+\}", lambda m: "{" + re.sub(r"\s*\n\s*", " ", m.group(1)) + "}", json.dumps(found, indent=1)) + "\n"
    if args.check:
        if args.check.read_text(encoding="utf-8") != text:
            print("line-refused: the artifact is not what the saves give", file=sys.stderr)
            return 1
    elif args.out:
        args.out.write_text(text, encoding="utf-8")
    else:
        print(text, end="")
    return 0


if __name__ == "__main__":
    sys.exit(main())

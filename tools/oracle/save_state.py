#!/usr/bin/env python3
"""What a version-9701 save of the original says, as the fields a comparison
of two runs is made of (#437).

    python3 tools/oracle/save_state.py <save> [--json]

Which file is a save this project can read, and where its sections are, is
`rt3ctl save inspect`'s to say; a save it refuses is refused here with its
reason. The fields inside the records are read at the offsets the evidence
records: company-finance-v1.md, freight-movement-v1.md (*The grid*),
gmp-actors-v1.md and gmp-format-v1.md (*Scenario calendar*). Nothing is
guessed: a record that does not have its documented size is an error.
"""
import argparse
import hashlib
import json
import math
import os
import shlex
import struct
import subprocess
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent.parent
# The reader as a command. `RT3_SAVE_READER` names another.
READER = "cargo run -q --release -p rt3ctl --"

SCENARIO = 974              # the scenario object's place in the file
COMPANY, PLAYER = 30340, 3243
CITY, BUILDING = 905 + 8, 993 + 8       # with the slot's prefix and length
CARGOES = 53
QUARTER_DAY, DAY, MONTH = 360, 1440, 28 * 1440
LEDGER = ("", "express_revenue", "freight_revenue", "industry_profits", "misc_revenue",
          "track_maintenance", "station_maintenance", "train_maintenance", "fuel", "interest",
          "overhead", "salaries", "misc_costs", "cash", "stations", "track", "trains",
          "industry_buildings", "bonds")
COUNTED = ("cities", "buildings", "companies", "players", "stations", "cars", "trains",
           "track", "track_lines", "events")


class Unreadable(Exception):
    """The file is no save that can be compared; the message says why."""


def minutes_of(year, month, day, hour=0, minute=0):
    """The game's minute counter at a date of its 28-day-month calendar."""
    return ((12 * year + month) * 28 + day - 29) * DAY + hour * 60 + minute


def date_of(minutes):
    """The date at a minute counter, as `YYYY-MM-DD HH:MM`."""
    days, rest = divmod(minutes, DAY)
    months, day = divmod(days, 28)
    year, month = divmod(months, 12)
    return f"{year:04}-{month + 1:02}-{day + 1:02} {rest // 60:02}:{rest % 60:02}"


def inspect(path, reader=None):
    """The reader's inventory of a save, calendar included."""
    command = shlex.split(reader or os.environ.get("RT3_SAVE_READER") or READER)
    try:
        run = subprocess.run(command + ["save", "inspect", "--path", str(path), "--calendar", "--json"],
                             cwd=REPO, capture_output=True, text=True)
    except OSError as exc:
        raise Unreadable(f"the save reader could not be run ({exc.strerror}: {command[0]})") from exc
    if run.returncode:
        said = (run.stderr.strip().splitlines() or [f"the reader exited {run.returncode}"])[-1]
        raise Unreadable(said.replace(str(path), Path(path).name))
    return json.loads(run.stdout)


def tail(data, section, size):
    """The records of a collection: each of one size, up to its end."""
    start = section["end_offset"] - section["records"] * size
    if start < section["section_offset"]:
        raise Unreadable("a collection is shorter than its records")
    return [data[start + i * size:start + (i + 1) * size] for i in range(section["records"])]


def text(raw):
    return raw.split(b"\0")[0].decode("latin-1")


def company(record):
    i32 = lambda at: struct.unpack_from("<i", record, at)[0]
    f32 = lambda at: struct.unpack_from("<f", record, at)[0]
    ledger = {name: struct.unpack_from("<d", record, 0xd7f + line * 11 * 8)[0]
              for line, name in enumerate(LEDGER) if name}
    bonds = i32(0x5b)
    if not 0 <= bonds <= 20:
        raise Unreadable(f"a company with {bonds} bonds")
    return {
        "id": i32(0), "name": text(record[4:68]), "active": i32(0x3f) != 0, "chairman": i32(0x3b),
        "shares": i32(0x47), "share_price": f32(0xd7b), "trade_pressure": f32(0x4f),
        "dividend_rate": f32(0x4b), "bond_count": bonds,
        "bond_principal": sum(i32(0x5f + 12 * n) for n in range(bonds)),
        "yearly_overhead": i32(0x153), "salary": i32(0x14f), "bankruptcy_year": i32(0x163),
        "loads_this_year": f32(0x323),
        "book_value": sum(ledger[name] for name in LEDGER[13:19]), **ledger}


def player(record):
    return {"id": struct.unpack_from("<i", record, 0)[0], "name": text(record[8:39]),
            "in_use": struct.unpack_from("<i", record, 4)[0] != 0,
            "cash": struct.unpack_from("<d", record, 0x154)[0],
            "company": struct.unpack_from("<i", record, 0x1dd)[0],
            "holdings": list(struct.unpack_from("<32i", record, 0x15d))}


def placed(data, held):
    """The placed buildings, as `(type, x, z)`: the marker stream after the
    collection (gmp-building-markers-v1.md), one marker a building."""
    at, found = held["buildings"]["end_offset"], []

    def take(size):
        nonlocal at
        at += size
        return data[at - size:at]

    def tag(expected):
        if take(4) != struct.pack("<I", expected):
            raise Unreadable("the buildings' markers do not have their documented shape")

    tag(0x36b2)
    for _ in range(held["buildings"]["records"]):
        tag(0x55f1)
        kind = [take(take(1)[0]) for _ in range(3)][0]
        tag(0x55f2)
        x, _, z = struct.unpack("<3f", take(26)[:12])
        tag(0x55f3)
        tag(0x5dc1)
        for _ in range(2):
            take(take(1)[0])
        take(9)
        tag(0x5dc2)
        found.append((kind.decode("latin-1"), x, z))
    return found


def grid(data, held):
    """The freight grid: price in dollars, demand and stock in loads, by cell
    and cargo index, as three flat lists."""
    cells = (held["terrain"]["rows"] + 1) * (held["terrain"]["cols"] + 1)
    at = held["tiles"]["section_offset"] + 16 + cells * 4
    price, demand, stock = [], [], []
    for _ in range(held["tiles"]["records"]):
        mask = int.from_bytes(data[at:at + 20], "little")
        at += 20
        for cargo in range(CARGOES):
            here = mask >> (3 * cargo)
            word = [0, 0]
            for part in range(2):
                if here >> part & 1:
                    word[part] = data[at] | data[at + 1] << 8
                    at += 2
            price.append(word[0] * 16)
            demand.append(word[1] / 1024)
            if here & 4:
                stock.append(struct.unpack_from("<f", data, at)[0])
                at += 4
            else:
                stock.append(0.0)
        at += 12
        at += 2 + 6 * struct.unpack_from("<h", data, at)[0]
    if at != held["tiles"]["end_offset"]:
        raise Unreadable("the freight grid does not end where the reader says")
    return {"price": price, "demand": demand, "stock": stock}


def read(path, reader=None):
    """A save's fields, its grid and its raw sections."""
    held = inspect(path, reader)
    data = Path(path).read_bytes()
    if hashlib.sha256(data).hexdigest() != held["sha256"]:
        raise Unreadable("the file changed while it was read")
    fields = {"minutes": held["calendar"]["minutes"], "date": held["calendar"]["current"],
              "source_map": held["source_map"],
              "economic_state": struct.unpack_from("<i", data, SCENARIO + 0x2d)[0],
              "prime_rate": struct.unpack_from("<f", data, SCENARIO + 0x29)[0]}
    fields.update({f"count.{name}": held[name]["records"] for name in COUNTED})
    for kind, size, decode in (("companies", COMPANY, company), ("players", PLAYER, player)):
        for index, record in enumerate(tail(data, held[kind], size)):
            for name, value in decode(record).items():
                fields[f"{kind}[{index}].{name}"] = value
    if any(isinstance(value, float) and not math.isfinite(value) for value in fields.values()):
        raise Unreadable("a field that is no finite number")
    cells = grid(data, held)
    for name, values in cells.items():
        fields[f"grid.{name}.total"] = math.fsum(values)
    return {"file": {"bytes": len(data), "sha256": held["sha256"]}, "fields": fields, "grid": cells,
            "placed": placed(data, held),
            "sections": sections(data, held)}


def sections(data, held):
    """The file cut into its known sections and what lies between, in order:
    name, offset and bytes. What a cut holds beyond the fields above is
    compared as bytes only."""
    names = ("tiles", "buildings", "stations", "cars", "trains", "companies", "track",
             "track_lines", "players", "cities", "events")
    ends = sorted((held[name]["section_offset"], held[name]["end_offset"], name) for name in names)
    cuts, at = [], 0
    for start, end, name in ends:
        start = max(start, at)      # a trailer that a neighbour's search ran into
        cuts.append((f"before {name}", at, data[at:start]))
        cuts.append((name, start, data[start:max(end, start)]))
        at = max(end, start)
    cuts.append(("rest", at, data[at:]))
    return cuts


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("save")
    ap.add_argument("--json", action="store_true")
    args = ap.parse_args(argv)
    try:
        state = read(args.save)
    except (Unreadable, OSError) as exc:
        print(f"{Path(args.save).name}: {exc}", file=sys.stderr)
        return 1
    if args.json:
        print(json.dumps({"file": state["file"], "fields": state["fields"]}, indent=1))
    else:
        for name, value in state["fields"].items():
            print(f"{name:40} {value}")
    return 0


if __name__ == "__main__":
    sys.exit(main())

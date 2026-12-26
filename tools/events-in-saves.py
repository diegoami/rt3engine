#!/usr/bin/env python3
"""What saves of the original know of their scenario's events (#603).

    python3 tools/events-in-saves.py NAME=PATH... --maps FOLDER [--check FILE | --out FILE]

A PATH is a save, or a folder of a game's `start.gms`, `month-1.gms`, `month-2.gms` and so on. For
each save: the events that are done and how often each was looked at and happened; the entries that
are not 0 in the tables of the game, the companies, the players and the territories; the territories a
company has no right in; its limit to track; the outcome. And whether its events are those of the
map it is of. What they should say was declared before one was read (docs/evidence/events-in-saves-v1.md).
"""
import argparse
import json
import re
import struct
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(REPO / "tools" / "oracle"))
import save_state

SCHEMA = "events-in-saves/v1"
EVENTS, TERRITORIES = (0x32dc, 0x4e99, 1001, 2191), (0x32d2, 0x61a9, None, 3537)
DONE, LOOKED, HAPPENED, UNDOES, TRIGGER = 0x81f, 0x823, 0x827, 0x82b, 0x7ef
KINDS = 614                                             # entries of each table
GAME, COMPANY, PLAYER, TERRITORY = 0x8a, 0x35b, 0x2ab, 0x3b5
RIGHT, ACCOUNT, SLOTS, TRACK_LEFT = 0x1d9f, 0x38d, 25, 0x7680
OUTCOME, PERSON, CELLS = 0x4a73, 0x1e1, 0x41
OUTCOMES = ("none", "lost", "bronze", "silver", "gold")


class Unfit(Exception):
    """A file that does not hold what is read here."""


def word(data, at):
    return struct.unpack_from("<i", data, at)[0]


def collection(data, outer, inner, version, size):
    """The records of a sparse collection by their slots, and the slots in the order of its list."""
    tag = struct.pack("<II", outer, inner) + (struct.pack("<I", version) if version else b"")
    at = data.find(tag)
    while at >= 0:
        head = at + len(tag)
        fixed = struct.unpack_from("<7I", data, head)
        if fixed[:2] == (0, 6) and fixed[6] == 0 and fixed[5] <= fixed[4] <= 65536:
            break
        at = data.find(tag, at + 1)
    if at < 0:
        raise Unfit(f"no collection {outer:#x}")
    capacity, active, at, order = fixed[4], fixed[5], head + 28, []
    for level in range(4):
        present, first, _ = struct.unpack_from("<3I", data, at)
        at += 12
        if level and present:
            links = [struct.unpack_from("<3I", data, at + 12 * slot) for slot in range(capacity)]
            at += 12 * capacity
            if level == 2:
                order, slot = [first], first
                while len(order) < active:
                    slot = links[slot][2]
                    order.append(slot)
    mask = data[at:at + (capacity + 8 >> 3)]
    at += len(mask)
    records = {}
    for slot in range(capacity):
        if not mask[slot // 8] >> slot % 8 & 1:
            length = struct.unpack_from("<H", data, at + 6)[0]
            if length != size:
                raise Unfit(f"a record of {length} bytes in {outer:#x}")
            records[slot] = data[at + 8:at + 8 + size]
            at += 8 + size
    if len(records) != active:
        raise Unfit(f"{len(records)} records of {active} in {outer:#x}")
    return records, order, at


def lists(data, at):
    """The bytes of the conditions and effects behind the events: up to the closing tag."""
    end = data.find(struct.pack("<I", 0x4e9b), at)
    if end < 0:
        raise Unfit("the events' lists do not end")
    return data[at:end]


def renumbered(ours, theirs):
    """The numbers of kinds in which two events' lists differ, as [the map's, the save's]: 1.06 counts
    locomotives otherwise, and writes its own numbers. None where they differ in anything else."""
    if len(ours) != len(theirs):
        return None
    found, at = [], 0
    while at < len(ours):
        if ours[at] == theirs[at]:
            at += 1
            continue
        pair = [word(theirs, at), word(ours, at)] if at + 4 <= len(ours) else [0, 0]
        if not all(0xf1 <= one <= 0x1f6 for one in pair):
            return None
        found.append(pair)
        at += 4
    return found


def entries(record, table):
    numbers = struct.unpack_from(f"<{KINDS}i", record, table)
    return {str(kind): number for kind, number in enumerate(numbers) if number}


# The texts of an event: the name, the message, the second one and the four answers.
TEXTS = [(0x18, 0xe0), (0xe0, 0x401), (0x401, 0x4ca)] + [(0x4ca + 201 * n, 0x4ca + 201 * (n + 1)) for n in range(4)]


def texts(record):
    return [record[start:end].split(b"\0")[0] for start, end in TEXTS]


def fixed_part(record):
    """An event without its texts, what moves in play and its pointers in memory."""
    return record[0x14:0x18] + record[0x7ee:DONE] + record[UNDOES:]


def of_the_map(event, shipped):
    """Whether an event is that of the map, and whether its texts have lost their last blanks, as
    those of a question have that was asked."""
    ours, theirs = texts(event), texts(shipped)
    same = fixed_part(event) == fixed_part(shipped) and [one.strip() for one in ours] == [one.strip() for one in theirs]
    return same, ours != theirs


def shipped_map(maps, name):
    """The map of a save. Some runs had a copy whose name puts it first in the original's list."""
    wanted = name.lower().removeprefix("aaa ")
    for one in maps.iterdir():
        if one.name.lower() == wanted:
            return one
    raise Unfit(f"no map {name}")


def read(path, maps):
    data = path.read_bytes()
    held = save_state.inspect(path)
    events, order, behind = collection(data, *EVENTS)
    shipped = shipped_map(maps, held["source_map"]).read_bytes()
    of_map, order_of_map, behind_map = collection(shipped, *EVENTS)
    same = order == order_of_map and events.keys() == of_map.keys()
    each = {slot: of_the_map(events[slot], of_map[slot]) for slot in events if slot in of_map}
    same = same and all(one for one, _ in each.values())
    changed = renumbered(lists(data, behind), lists(shipped, behind_map))
    scenario = data[save_state.SCENARIO:]
    companies, players = {}, {}
    for record in save_state.tail(data, held["companies"], save_state.COMPANY):
        if word(record, 0x3f):
            shut = [slot for slot in range(1, SLOTS) if not record[RIGHT + ACCOUNT * slot]]
            companies[str(word(record, 0))] = {"table": entries(record, COMPANY), "no_right_in": shut, "track_left": word(record, TRACK_LEFT)}
    for record in save_state.tail(data, held["players"], save_state.PLAYER):
        table = entries(record, PLAYER)
        if table or word(record, PERSON):
            players[str(word(record, 0))] = {"person": bool(word(record, PERSON)), "company": word(record, 0x1dd), "table": table}
    lands = collection(data, *TERRITORIES)[0]
    outcome = word(scenario, OUTCOME)
    return {
        "map": held["source_map"], "date": save_state.date_of(word(scenario, 0x15)),
        "events": len(events), "as_the_map": same and changed is not None, "renumbered": changed or [], "trimmed": sorted(slot for slot, (_, trimmed) in each.items() if trimmed),
        "undo": sorted(slot for slot in events if events[slot][UNDOES]),
        "done": sorted(slot for slot in events if word(events[slot], DONE)),
        "looked": {str(slot): word(events[slot], LOOKED) for slot in sorted(events) if word(events[slot], LOOKED)},
        "happened": {str(slot): word(events[slot], HAPPENED) for slot in sorted(events) if word(events[slot], HAPPENED)},
        "game": entries(scenario, GAME), "companies": companies, "players": players,
        "territories": {str(slot): table for slot in sorted(lands) if (table := entries(lands[slot], TERRITORY))},
        "outcome": OUTCOMES[outcome] if 0 <= outcome < len(OUTCOMES) else outcome,
    }


def saves(name, path):
    """A game's saves in their order, by name."""
    if path.is_file():
        return [(name, path)]
    month = lambda one: 0 if one.stem == "start" else int(one.stem.split("-")[1])
    found = [one for one in path.glob("*.gms") if one.stem == "start" or re.fullmatch(r"month-\d+", one.stem)]
    if not found:
        raise Unfit(f"{name}: no saves")
    return [(f"{name}/{one.stem}", one) for one in sorted(found, key=month)]


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("games", nargs="+", metavar="NAME=PATH")
    ap.add_argument("--maps", type=Path, required=True)
    ap.add_argument("--check", type=Path)
    ap.add_argument("--out", type=Path)
    args = ap.parse_args(argv)
    try:
        wanted = [one for game in args.games for one in saves(game.partition("=")[0], Path(game.partition("=")[2]))]
        with ThreadPoolExecutor(4) as pool:
            told = dict(zip([name for name, _ in wanted], pool.map(lambda one: read(one[1], args.maps), wanted)))
    except (Unfit, save_state.Unreadable, OSError, struct.error) as why:
        print(f"events-in-saves: refused: {why}", file=sys.stderr)
        return 2
    text = json.dumps({"schema": SCHEMA, "saves": told}, indent=1)
    text = re.sub(r"\{\s+([^{}\[\]]*?)\s+\}", lambda m: "{" + re.sub(r"\s*\n\s*", " ", m[1]) + "}", text)
    text = re.sub(r"\[\s+([^{}\[\]]*?)\s+\]", lambda m: "[" + re.sub(r"\s*\n\s*", " ", m[1]) + "]", text) + "\n"
    if args.check:
        if args.check.read_text(encoding="utf-8") != text:
            print("events-in-saves: the artifact is not what the saves give", file=sys.stderr)
            return 1
    elif args.out:
        args.out.write_text(text, encoding="utf-8")
    else:
        print(text, end="")
    return 0


if __name__ == "__main__":
    sys.exit(main())

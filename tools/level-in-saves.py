#!/usr/bin/env python3
"""The level of difficulty in saves, and how far each company is on the computers' row (#577).

    python3 tools/level-in-saves.py NAME=FOLDER... [--check FILE | --out FILE]

Every `.gms` under a FOLDER is read. What they should say was declared before
(docs/evidence/difficulty-second-reading-v1.md).
"""
import argparse
import json
import re
import struct
import sys
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(REPO / "tools" / "oracle"))
import save_state

SCHEMA = "level-in-saves/v1"
SETTINGS, LEVEL, MAP_NAME = struct.pack("<I", 0x3714), 0x7d, 17
CHAIRMAN, ROW = 0x3b, 0xd31                             # of a company
PERSON = 0x1e1                                          # of a player


class Unfit(Exception):
    """A save without what is looked for."""


def level(data, name):
    at = data.find(SETTINGS)
    while at >= 0 and not data.startswith(name.encode("latin-1"), at + 4 + MAP_NAME):
        at = data.find(SETTINGS, at + 1)
    if at < 0:
        raise Unfit("no settings")
    return data[at + 4 + LEVEL]


def rows(players, companies):
    """For each active company: whose it is, whether a person holds shares of it, its value at ROW."""
    persons = {struct.unpack_from("<i", record, 0)[0]: save_state.player(record) for record in players if struct.unpack_from("<i", record, PERSON)[0]}
    out = []
    for record in companies:
        one = save_state.company(record)
        if one["active"]:
            whose = "person" if struct.unpack_from("<i", record, CHAIRMAN)[0] in persons else "other"
            held = any(player["holdings"][one["id"]] > 0 for player in persons.values() if one["id"] < len(player["holdings"]))
            out.append((whose, held, round(struct.unpack_from("<f", record, ROW)[0], 4)))
    return out


def read(path):
    try:
        held, data = save_state.inspect(path), path.read_bytes()
        part = lambda name, size: save_state.tail(data, held[name], size)
        return level(data, held["source_map"]), rows(part("players", save_state.PLAYER), part("companies", save_state.COMPANY))
    except (Unfit, save_state.Unreadable, KeyError, struct.error, UnicodeError):
        return None


def told(groups):
    out = {"schema": SCHEMA, "groups": {}}
    for name, saves in groups.items():
        good = [save for save in saves if save]
        kinds = {"person": Counter(), "other, no person holds shares": Counter(), "other, a person holds shares": Counter()}
        for _, companies in good:
            for whose, held, value in companies:
                kinds[whose if whose == "person" else "other, a person holds shares" if held else "other, no person holds shares"][str(value)] += 1
        out["groups"][name] = {"saves": len(good), "not_read": len(saves) - len(good), "levels": dict(sorted(Counter(str(save[0]) for save in good).items())),
                               "companies_at": {kind: dict(sorted(found.items())) for kind, found in kinds.items() if found}}
    return out


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("groups", nargs="+", metavar="NAME=FOLDER")
    ap.add_argument("--check", type=Path)
    ap.add_argument("--out", type=Path)
    args = ap.parse_args(argv)
    found = {}
    with ThreadPoolExecutor(4) as pool:
        for group in args.groups:
            name, _, folder = group.partition("=")
            paths = sorted(Path(folder).rglob("*.gms")) if folder else []
            if not paths:
                print(f"level-in-saves: refused: no saves for {group}", file=sys.stderr)
                return 2
            found[name] = list(pool.map(read, paths))
    text = re.sub(r"\{\s+([^{}]*?)\s+\}", lambda m: "{" + re.sub(r"\s*\n\s*", " ", m.group(1)) + "}", json.dumps(told(found), indent=1)) + "\n"
    if args.check:
        if args.check.read_text(encoding="utf-8") != text:
            print("level-in-saves: the artifact is not what the saves give", file=sys.stderr)
            return 1
    elif args.out:
        args.out.write_text(text, encoding="utf-8")
    else:
        print(text, end="")
    return 0


if __name__ == "__main__":
    sys.exit(main())

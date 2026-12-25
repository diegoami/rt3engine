#!/usr/bin/env python3
"""The orders of the trains in saves of both programs (#532, D of docs/evidence/rules-106-v1.md).

    python3 tools/rival-orders.py {105|106} SAVE... [--check FILE | --out FILE]

For each train its stops: the least and the most cars (`+0x22`, `+0x23` of an order), the
cargo (`+0x24`), the marks (`+0x28`) and the station (`+0x29`). They stand behind the
trains' records, a tag before and after each train's, in both versions of a save alike. The
player of these games has no train, so every train is a rival's. What each program should
write was declared before the 1.06 game was played (docs/evidence/rival-orders-v1.md).
"""
import argparse
import json
import re
import struct
import sys
from pathlib import Path

SCHEMA = "rival-orders/v1"
END_OF_TRAINS, BEGIN, END, STOP = 0x520a, 0x5dc1, 0x5dc2, 51
MOST_STOPS = 40


class Unfit(Exception):
    """No save, or one without its trains' orders."""


def orders(data):
    """The stops of every train, in the order of the records; [] where there is no train."""
    def word(at):
        return struct.unpack_from("<I", data, at)[0]
    def read(at):
        found = []
        while word(at) == BEGIN:
            at, stops = at + 4, []
            while word(at) != END:
                if len(stops) == MOST_STOPS:
                    return None
                stop = data[at:at + STOP]
                stops.append({"least": stop[0x22], "most": stop[0x23], "cargo": struct.unpack_from("<i", stop, 0x24)[0], "marks": stop[0x28], "station": struct.unpack_from("<H", stop, 0x29)[0]})
                at += STOP
            found.append(stops)
            at += 4
        return found
    key, at, found = struct.pack("<2I", END_OF_TRAINS, BEGIN), 0, []
    while (at := data.find(key, at)) >= 0:
        try:
            some = read(at + 4)
        except struct.error:
            some = None
        if some:
            found.append(some)
        at += 1
    if len(found) > 1:
        raise Unfit("the trains' orders are found in more than one place")
    return found[0] if found else []


def judge(program, trains):
    """1.05 asks for no car anywhere. 1.06 asks for one at the first stop and none at the others."""
    if not trains:
        return "not-seen"
    want = 0 if program == "105" else 1
    return "holds" if all([stop["least"] for stop in stops] == [want] + [0] * (len(stops) - 1) for stops in trains) else "refuted"


def told(program, saves):
    out = {"schema": SCHEMA, "program": program, "saves": {}}
    for name, trains in saves.items():
        out["saves"][name] = {"trains": len(trains), "least": [[stop["least"] for stop in stops] for stops in trains],
                              "stations": [[stop["station"] for stop in stops] for stops in trains], "result": judge(program, trains)}
    results = {one["result"] for one in out["saves"].values()} - {"not-seen"}
    out["result"] = "refuted" if "refuted" in results else "holds" if results else "not-seen"
    return out


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("program", choices=("105", "106"))
    ap.add_argument("saves", type=Path, nargs="+")
    ap.add_argument("--check", type=Path)
    ap.add_argument("--out", type=Path)
    args = ap.parse_args(argv)
    try:
        saves = {f"{path.parent.name}/{path.stem}": orders(path.read_bytes()) for path in args.saves}
        if len(saves) != len(args.saves):
            raise Unfit("two saves of one name")
    except (Unfit, OSError) as exc:
        print(f"rival-orders: refused: {exc}", file=sys.stderr)
        return 2
    found = told(args.program, saves)
    text = re.sub(r"\[\s+((?:[^\[\]{}]|\n)*?)\s+\]", lambda m: "[" + re.sub(r"\s*\n\s*", " ", m.group(1)) + "]", json.dumps(found, indent=1)) + "\n"
    if args.check:
        if args.check.read_text(encoding="utf-8") != text:
            print("rival-orders: the artifact is not what the saves give", file=sys.stderr)
            return 1
    elif args.out:
        args.out.write_text(text, encoding="utf-8")
    else:
        print(text, end="")
    print(f"rival-orders: {args.program}: {found['result']}", file=sys.stderr)
    return 0


if __name__ == "__main__":
    sys.exit(main())

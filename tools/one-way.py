#!/usr/bin/env python3
"""One way of one train, timed in the original and in the engine, term by term (#567).

    python3 tools/one-way.py RUN... --engine TRACE [--check FILE | --out FILE]

A RUN is a folder with the saves of docs/evidence/cargo-trip-v1.md; TRACE is what the example
cargo_trip_trace prints of the same start. The terms, and what would clear each, were declared
before the two were laid side by side (docs/evidence/one-way-timed-v1.md).
"""
import argparse
import json
import math
import struct
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(REPO / "tools" / "oracle"))
import save_state

SCHEMA = "one-way/v1"
OPENED = save_state.minutes_of(1829, 1, 1)
TRAIN, SPEED, REACH, PIECES = 473, 0xcc, 0x55, 0x39
UNITS = 92 / 24000                                      # a minute for each mile an hour (0x004b0310)
PIECE, DAY, STEP = 33.3, 1440, 1
SETTLED = (10 * DAY, 20 * DAY)                          # after leaving: on level track in both


class Unfit(Exception):
    """The runs do not hold what is asked of them."""


def course(rows):
    """Of a train's speeds in order, (minute, mph): when it left, was quickest and stood again, what it gained a day in the settled part, how fast
    its speed fell on the approach, and the way it ran, by the speeds between the moments."""
    going = [at for at, (_, speed) in enumerate(rows) if speed > 0]
    if not going or going[0] < 1 or going[-1] + 1 >= len(rows):
        raise Unfit("no whole way")
    first, last = going[0], going[-1]
    trip = rows[first:last + 1]
    gain = (trip[1][1] - trip[0][1]) / (trip[1][0] - trip[0][0])
    left = max(rows[first - 1][0], trip[0][0] - trip[0][1] / gain)
    top = max(range(len(trip)), key=lambda at: trip[at][1])
    settled = [row for row in trip[:top + 1] if SETTLED[0] <= row[0] - left <= SETTLED[1]]
    falls = [(a, b) for a, b in zip(trip[top + 1:], trip[top + 2:]) if a[1] > b[1] > 1.2]
    if len(settled) < 2 or not falls:
        raise Unfit("too few moments")
    rates = sorted(math.log(a[1] / b[1]) / (b[0] - a[0]) for a, b in falls)
    fall = rates[len(rates) // 2]
    # Speed grows evenly, falls by a constant part of itself, and is 1 at the least.
    began = min((at for at in range(trip[top][0], trip[top + 1][0] + 1)), key=lambda at: abs(quickest(trip, top, settled, at) - trip[top + 1][1] * math.exp(fall * (trip[top + 1][0] - at))))
    peak = quickest(trip, top, settled, began)
    return {"left": round(left), "braked": began, "stood": [rows[last][0], rows[last + 1][0]], "peak": round(peak, 3), "gained_a_day": round(gained(settled) * DAY, 4),
            "braking_way": round(peak * UNITS / fall, 1), "way_before_braking": round(run(rows[first:first + top + 1] + [(began, peak)], left) * UNITS, 1), "before_braking": round(began - left), "braking": [rows[last][0] - began, rows[last + 1][0] - began]}


def run(trip, left):
    """Miles an hour times minutes from its leaving, by the speeds between the moments."""
    rows = [(left, 0.0), *trip]
    return sum((a[1] + b[1]) / 2 * (b[0] - a[0]) for a, b in zip(rows, rows[1:]))


def gained(settled):
    return (settled[-1][1] - settled[0][1]) / (settled[-1][0] - settled[0][0])


def quickest(trip, top, settled, at):
    return trip[top][1] + gained(settled) * (at - trip[top][0])


def braking(peak, way):
    """The minutes from the start of the braking to the stop: speed falls with the way that is left, to 1 mph."""
    left, minutes = way, 0
    while left > 0:
        left -= max(peak * left / way, 1.0) * UNITS * STEP
        minutes += STEP
    return minutes


def later(peak, gain, way):
    """The minutes a train that gains so much a day needs for a stretch more at full pace."""
    minutes, speed = 0, peak
    while way > 0:
        way -= speed * UNITS * STEP
        speed += gain / DAY * STEP
        minutes += STEP
    return minutes, speed


def original(folder):
    paths = sorted(folder.glob("*.gms"))

    def one(path):
        held, data = save_state.inspect(path), path.read_bytes()
        if not held["trains"]["records"]:
            return None
        end = held["trains"]["end_offset"]
        record = data[end - TRAIN * held["trains"]["records"]:][:TRAIN]
        value = lambda at: struct.unpack_from("<f", record, at)[0]
        return held["calendar"]["minutes"] - OPENED, value(SPEED), value(REACH), value(PIECES)
    with ThreadPoolExecutor(4) as pool:
        rows = sorted(row for row in pool.map(one, paths) if row)
    going = next((at for at, row in enumerate(rows) if row[1] > 0), None)
    if going is None:
        raise Unfit(f"{folder.name}: no train under way")
    end = next((at for at in range(going, len(rows)) if rows[at][1] == 0), None)
    if end is None:
        raise Unfit(f"{folder.name}: it does not arrive")
    trip = rows[going:end]
    return {**course([row[:2] for row in rows[going - 1:end + 1]]), "pieces": rows[end][3], "reach": [round(min(row[2] for row in trip), 3), round(max(row[2] for row in trip), 3)]}


def engine(trace):
    points = trace["points"]
    start, tick = points[0]["minute"], points[1]["minute"] - points[0]["minute"]
    rows = [(point["minute"] - start, point["train"]["moved"] / (UNITS * tick)) for point in points]
    first = next(at for at, row in enumerate(rows) if row[1] > 0)
    end = next(at for at in range(first, len(rows)) if rows[at][1] > 0 and points[at]["train"]["dwelling"])
    found = course([*rows[first - 1:end], (rows[end][0], 0.0)])
    return {**found, "left": rows[first - 1][0], "tick": tick, "before_braking": found["braked"] - rows[first - 1][0]}


def told(runs, trace):
    ours, out = engine(trace), {"schema": SCHEMA, "original": runs}
    out["engine"] = ours
    theirs = next(iter(runs.values()))
    # The rule alone, from the engine's own state as it brakes: over five pieces, and over three.
    five = braking(ours["peak"], 5 * PIECE)
    more, peak = later(ours["peak"], ours["gained_a_day"], 2 * PIECE)
    three = more + braking(peak, 3 * PIECE)
    out["rule"] = {"five_pieces": five, "three_pieces": three, "sooner_by": five - three, "peak_with_three": round(peak, 3), "original_peak": theirs["peak"]}
    way = lambda one: [one["stood"][0] - one["left"], one["stood"][1] - one["left"]]
    out["on_the_way"] = {"original": way(theirs), "engine": way(ours), "engine_with_three": [at - (five - three) for at in way(ours)]}
    return out


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("runs", type=Path, nargs="+")
    ap.add_argument("--engine", type=Path, required=True)
    ap.add_argument("--check", type=Path)
    ap.add_argument("--out", type=Path)
    args = ap.parse_args(argv)
    try:
        text = json.dumps(told({run.name: original(run) for run in args.runs}, json.loads(args.engine.read_text(encoding="utf-8"))), indent=1) + "\n"
    except (Unfit, save_state.Unreadable, OSError, ValueError, KeyError, StopIteration, struct.error) as exc:
        print(f"one-way: refused: {exc}", file=sys.stderr)
        return 2
    if args.check:
        if args.check.read_text(encoding="utf-8") != text:
            print("one-way: the artifact is not what the runs give", file=sys.stderr)
            return 1
    elif args.out:
        args.out.write_text(text, encoding="utf-8")
    else:
        print(text, end="")
    return 0


if __name__ == "__main__":
    sys.exit(main())

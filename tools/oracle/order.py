#!/usr/bin/env python3
"""What watched runs of the original say of its clock, its order and its draws
(#439), from the files that `replay_save.py --watch` leaves.

    python3 tools/oracle/order.py <run>... [--out FILE]

Rules, declared before these runs were made, from the program's code and one
earlier watch that is not among them:

- **quarters**: the random state moves only in the step that ends a quarter of a day.
  The program sets its counter late in a step, so a draw may be seen with the
  minute before it: it counts for the quarter whose end the counter shows next;
- **reseed**: as a day begins the state becomes itself + the minute counter of that
  midnight + 0x25 x the day of the month, in 32 bits, with no draw in between;
- **turn**: the money changes once, as the date does, and with no draw;
- **still**: at a month's turn every change of the money and the change of the date fall
  between two draws: the state is one and the same from the first of them to the last.
  *Declared later*, when the first run read, `q`, had refuted **turn** at its first
  boundary and before any other run was opened: the money was seen to change in two samples;
- **turns**: the table of 256 draws is the one from the seed 0x61;
- **cells**: what changed between the middles of two quarters is exactly what was
  due in the quarter that ended, by its own day;
- **undue**: no cell changed that was not due. *Read off the runs* after `y` had refuted
  **cells**, where a few due cells kept their prices: a count, and no test foretold.

Each rule comes with what was tried and what refuted it. Exits 0 when the runs were
measured, whatever they say; 1 when one is not complete.
"""
import argparse
import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import save_state
import watch

SCHEMA = "original-order/v1"
DAY, QUARTER = save_state.DAY, save_state.QUARTER_DAY
RULES = ("quarters", "reseed", "turn", "still", "turns", "cells", "undue")


def midnight(before, after):
    """The midnight a change belongs to: the first after the minute it was seen
    from. The clock is read before the state, so a change may be seen with the old minute."""
    return max(after // DAY, (before + 1) // DAY) * DAY


def day_of(minutes):
    return minutes // DAY % 28 + 1


def next_minutes(minutes):
    """For each entry the next other value that the counter shows; its own at the end."""
    out, following = [], minutes[-1] if minutes else None
    for at in range(len(minutes) - 1, -1, -1):
        if at + 1 < len(minutes) and minutes[at + 1] != minutes[at]:
            following = minutes[at + 1]
        out.append(following)
    return out[::-1]


def quarter_end(before, after, following):
    """The end of a quarter that a draw belongs to: one that the counter reaches
    from the value before the draw to the next it shows, its last minute
    counting as reached. None where there is none."""
    end = (max(before, after, following) + 1) // QUARTER * QUARTER
    return end if end >= before else None


def read_watch(watched):
    """One watch, step by step: the draws in each quarter's step, each reseed, and
    each change of the money, tried against the rules."""
    names = watched["names"]
    money = names[2:]
    out = {"seconds": watched["seconds"], "samples_with_a_change": len(watched["entries"]),
           "draws": {}, "reseeds": [], "money": [], "off_quarter": []}
    last = None
    shown = next_minutes([values[1] for values in watched["entries"]])
    for (gap, *values), after_it in zip(watched["entries"], shown):
        if last is None:
            last = values
            continue
        before, after = dict(zip(names, last)), dict(zip(names, values))
        if before["random"] != after["random"]:
            count = watch.draws_between(before["random"], after["random"], 3000)
            if count is None:
                at = midnight(before["minutes"], after["minutes"])
                fits = watch.day_seed(before["random"], at, day_of(at)) == after["random"]
                out["reseeds"].append({"date": save_state.date_of(at), "fits": fits})
            else:
                end = quarter_end(before["minutes"], after["minutes"], after_it)
                if end is None:
                    out["off_quarter"].append(save_state.date_of(after["minutes"]))
                else:
                    step = save_state.date_of(end)
                    out["draws"][step] = out["draws"].get(step, 0) + count
        moved = [name for name in money if before[name] != after[name]]
        if moved:
            out["money"].append({"date": save_state.date_of(after["minutes"]), "gap_us": gap, "changed": moved,
                                 "date_moved_too": before["minutes"] // DAY != after["minutes"] // DAY,
                                 "drawn_too": before["random"] != after["random"], "state": after["random"],
                                 "values": {name: after[name] for name in moved}})
        last = values
    return out


def with_turns(watched):
    """`read_watch` with its month's turns; of the states only their number is kept."""
    return {**read_watch(watched), "month_turns": [
        {"date": turn["date"], "states": len(turn["states"]), "changes": turn["changes"]} for turn in month_turns(watched)]}


def read_cells(seen):
    """The freight grid's quarters against the table."""
    table = watch.turns()
    out = {"cells": seen["cells"], "turns_fit": seen["turns"] == table, "quarters": []}
    for quarter, changed in seen["quarters"]:
        changed = set(changed)
        ended, begun = watch.due(quarter, seen["cells"], table), watch.due(quarter + 1, seen["cells"], table)
        out["quarters"].append({"ended": save_state.date_of(quarter * QUARTER), "changed": len(changed), "due": len(ended),
                                "not_due": len(changed - ended), "due_and_unchanged": len(ended - changed),
                                "due_in_the_next": len(begun), "of_them_changed": len(changed & begun)})
    return out


def month_turns(watched):
    """At each beginning of a month that a watch passes: the changes of the money
    around that midnight, from its last minute on, and the state the date changed in."""
    out = []
    names, last = watched["names"], None
    for _, *values in watched["entries"]:
        now = dict(zip(names, values))
        if last is not None:
            end = now["minutes"] // DAY * DAY
            if last["minutes"] < end <= now["minutes"] and day_of(end) == 1:
                out.append({"date": save_state.date_of(end), "end": end, "states": {last["random"], now["random"]}, "changes": []})
        last = now
    seen = read_watch(watched)["money"]
    for turn in out:
        turn["changes"] = [change for change in seen
                           if turn["end"] - 1 <= save_state.minutes_of(*map(int, change["date"][:10].split("-")), *map(int, change["date"][11:].split(":")))
                           < turn["end"] + 60]
        turn["states"] |= {change["state"] for change in turn["changes"]}
    return out


def judge(run):
    """Each rule on one run: how often it was tried, and how often refuted."""
    watches, grids = run["watches"].values(), run["grids"].values()
    turns = [turn for seen in watches for turn in seen["month_turns"]]
    quarters = [quarter for grid in grids for quarter in grid["quarters"]]
    reseeds = [one for seen in watches for one in seen["reseeds"]]
    tried = {
        "quarters": (sum(len(seen["draws"]) for seen in watches), sum(len(seen["off_quarter"]) for seen in watches)),
        "reseed": (len(reseeds), sum(not one["fits"] for one in reseeds)),
        "turn": (len(turns), sum(len(turn["changes"]) != 1 or turn["changes"][0]["drawn_too"]
                                 or not turn["changes"][0]["date_moved_too"] for turn in turns)),
        "still": (len(turns), sum(not turn["changes"] or turn["states"] != 1 for turn in turns)),
        "turns": (len(grids), sum(not grid["turns_fit"] for grid in grids)),
        "cells": (len(quarters), sum(bool(quarter["not_due"] or quarter["due_and_unchanged"]) for quarter in quarters)),
        "undue": (len(quarters), sum(bool(quarter["not_due"]) for quarter in quarters)),
    }
    return {name: {"tried": count, "refuted": against} for name, (count, against) in tried.items()}


def derive(folders):
    out = {"schema": SCHEMA, "status": "incomplete", "reasons": [], "runs": {}, "declared": __doc__.split("\n\n")[2:4]}
    for folder in folders:
        name = folder.parent.name if folder.name == "vanilla-105" else folder.name
        try:
            record = json.loads((folder / "replay.json").read_text(encoding="utf-8"))
        except (OSError, ValueError):
            out["reasons"].append(f"{name}: no readable replay.json")
            continue
        run = record.get("run") or {}
        if record.get("driver_status") != 0 or run.get("failed") or run.get("installation_unchanged") is not True:
            out["reasons"].append(f"{name}: the run did not end well ({run.get('failed') or record.get('driver_status')})")
            continue
        held = {"input": record["input"], "executable": run["executable_sha256"], "watches": {}, "grids": {}}
        for number in record["watched"] if "watched" in record else range(1, len(record["boundaries"]) + 1):
            for kind, read, into in (("watch", with_turns, "watches"), ("cells", read_cells, "grids")):
                path = folder / "saves" / f"{kind}-month-{number}.json"
                if not path.is_file():
                    out["reasons"].append(f"{name}: no {path.name}")
                    continue
                held[into][f"month-{number}"] = read(json.loads(path.read_text(encoding="utf-8")))
        held["rules"] = judge(held)
        untried = [rule for rule in RULES if not held["rules"][rule]["tried"]]
        if untried:
            out["reasons"].append(f"{name}: nothing to try {', '.join(untried)} on")
        out["runs"][name] = held
    if not folders:
        out["reasons"].append("no run was given")
    if not out["reasons"]:
        out["status"] = "measured"
        out["rules"] = {rule: {what: sum(run["rules"][rule][what] for run in out["runs"].values())
                               for what in ("tried", "refuted")} for rule in RULES}
    return out


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("runs", type=Path, nargs="+")
    ap.add_argument("--out", type=Path)
    args = ap.parse_args(argv)
    out = derive(args.runs)
    text = json.dumps(out, indent=1, sort_keys=True) + "\n"
    if args.out:
        args.out.write_text(text, encoding="utf-8")
    else:
        print(text, end="")
    print(f"order: {out['status']}", *out["reasons"], sep="\n  ", file=sys.stderr)
    for name, rule in out.get("rules", {}).items():
        print(f"  {name}: tried {rule['tried']}, refuted {rule['refuted']}", file=sys.stderr)
    return 0 if out["status"] == "measured" else 1


if __name__ == "__main__":
    sys.exit(main())

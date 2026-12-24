#!/usr/bin/env python3
"""Sets the engine's clock, order and one bounded draw beside the original's (#439).

    python3 tools/clock-compare.py --runs DIR --quiet SAVE --track SAVE [--home ROOT] [--out FILE]

DIR holds watched runs of the original (`replay_save.py --watch`), `<name>/vanilla-105/`:
those whose name begins with `q` are of the quiet save, those with `t` of the one with
a train, at least two of these. The engine runs from the same saves through the example
`fidelity_order`. No original is booted.

- **the turn**: in the original the money changes with the date; in the engine at the
  one tick at which its date does, and at no other;
- **the turns of the grid**: for each quarter of a day of the calendar that both sides
  show, the cells that changed. They are compared as sets: a quarter or a day off is
  another set;
- **the checkpoint**: the engine's state after so many ticks in one go, and saved and
  opened again on the way, before the month's turn, at it and after it;
- **the start**: what the engine has of the save with a train at time zero.

Exits 0 when it was compared, whatever came of it; 1 when something is missing.
"""
import argparse
import importlib.util
import json
import os
import shlex
import subprocess
import sys
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = HERE.parent
sys.path.insert(0, str(HERE / "oracle"))
import baseline
import order
import save_state

spec = importlib.util.spec_from_file_location("fidelity_compare", HERE / "fidelity-compare.py")
fidelity = importlib.util.module_from_spec(spec)
spec.loader.exec_module(fidelity)
Incomplete = fidelity.Incomplete

SCHEMA = "clock-and-order/v1"
TRACER = "cargo run -q --release -p rt3ctl --example fidelity_order --"
RT3CTL = "cargo run -q --release -p rt3ctl --"
SEED, TICKS_A_MONTH, QUARTERS_A_MONTH = 7, 30, 112
MONEY = ("interest", "overhead", "salaries", "cash", "player_cash")
# Where the engine's game is saved and opened again: two ticks before the month's turn, at it, two after.
SPLITS, TICKS = (28, 30, 32), 45


def turns_of_the_month(ticks):
    """The ticks at which the engine's date and its money change, and whether each
    change of the one is a change of the other."""
    out = []
    for before, after in zip(ticks, ticks[1:]):
        dated = (before["year"], before["month"]) != (after["year"], after["month"])
        paid = [name for name in MONEY if before[name] != after[name]]
        if dated or paid:
            out.append({"tick": after["tick"], "date_moves": dated, "changed": paid})
    return out


def compare_cells(grids, engine, opening):
    """Each quarter that both sides show. The engine's quarters count from its
    opening, the original's from the calendar's beginning."""
    ours = {opening + quarter: set(changed) for quarter, changed in engine["quarters"]}
    out = []
    for grid in grids:
        if grid["cells"] != engine["cells"]:
            raise Incomplete("the engine's grid is not the original's")
        for quarter, changed in grid["quarters"]:
            if quarter in ours:
                theirs, held = set(changed), ours[quarter]
                near = [len(theirs & ours[quarter + by]) for by in (-1, 1) if quarter + by in ours]
                out.append({"quarter": save_state.date_of(quarter * save_state.QUARTER_DAY), "original": len(theirs), "engine": len(held),
                            "in_one_alone": len(theirs ^ held), "shared_with_a_quarter_beside": max(near, default=None)})
    return out


def run(command, *args):
    done = subprocess.run([*command, *map(str, args)], cwd=REPO, capture_output=True, text=True)
    if done.returncode:
        raise Incomplete(f"the engine did not run: {(done.stderr.strip().splitlines() or ['it said nothing'])[0]}")
    return done.stdout


def checkpoints(root, name, command):
    """The digest of the engine's state after TICKS, in one go and from each split."""
    digests = {}
    with tempfile.TemporaryDirectory(dir=fidelity.SCRATCH) as folder:
        for split in (0, *SPLITS):
            files = ["--checkpoint", f"{folder}/{split}.json", "--log", f"{folder}/{split}.jsonl", "--path", str(root)]
            run(command, "sim", "session", "init", "--map", name, "--months", 24, "--seed", SEED, "--costs", *files)
            for ticks in filter(None, (split, TICKS - split)):
                run(command, "sim", "session", "step", "--ticks", ticks, *files)
            state = json.loads(run(command, "sim", "session", "resume", "--json", *files))
            if state["tick"] != TICKS:
                raise Incomplete(f"the engine stands at tick {state['tick']}, not {TICKS}")
            digests["in one go" if split == 0 else f"saved at tick {split}"] = state["state_sha256"]
    return {"ticks": TICKS, "digests": digests, "alike": len(set(digests.values())) == 1}


def differences(first, second):
    """The declared fields that two saves of the original differ in, with both values."""
    names = [name for name in first["fields"] if name not in ("minutes", "date") and first["fields"][name] != second["fields"].get(name)]
    return {name: [first["fields"][name], second["fields"].get(name)] for name in names}


def derive(runs, quiet, track, home, tracer=None, rt3ctl=None):
    out = {"schema": SCHEMA, "status": "incomplete", "reasons": []}
    folders = sorted(folder / "vanilla-105" for folder in Path(runs).iterdir() if (folder / "vanilla-105").is_dir())
    kinds = {kind: [folder for folder in folders if folder.parent.name.startswith(kind)] for kind in "qt"}
    original = order.derive(folders)
    out["original"] = original
    out["reasons"] = list(original["reasons"])
    if not kinds["q"] or len(kinds["t"]) < 2:
        out["reasons"].append("one run of the quiet save and two of the other are needed")
    if out["reasons"]:
        return out
    tracer = shlex.split(tracer or os.environ.get("RT3_ORDER_TRACER") or TRACER)
    rt3ctl = shlex.split(rt3ctl or os.environ.get("RT3_SAVE_READER") or RT3CTL)
    out["engine"] = {}
    try:
        fidelity.SCRATCH.mkdir(exist_ok=True)
        for kind, save in (("q", quiet), ("t", track)):
            opened = save_state.read(save)
            for folder in kinds[kind]:
                if original["runs"][folder.parent.name]["input"]["sha256"] != opened["file"]["sha256"]:
                    raise Incomplete(f"{folder.parent.name}: it was given another save")
            grids = [json.loads(path.read_text(encoding="utf-8")) for folder in kinds[kind]
                     for path in sorted((folder / "saves").glob("cells-*.json"))]
            seen = [quarter for grid in grids for quarter, _ in grid["quarters"]]
            # The engine begins at the first of January, whatever the save's own date.
            opening = save_state.minutes_of(int(opened["fields"]["date"][:4]), 1, 1) // save_state.QUARTER_DAY
            first, last = min(seen) - 1 - opening, max(seen) + 1 - opening
            with tempfile.TemporaryDirectory(prefix="order-", dir=fidelity.SCRATCH) as folder:
                root = fidelity.scratch_root(folder, home, save)
                told = json.loads(run(tracer, root, fidelity.MAP, SEED, 2 * TICKS_A_MONTH + 2, first, last - first + 1))
                entry = {"turns": turns_of_the_month(told["ticks"]),
                         "quarters_at_ticks": [step["quarters"] for step in told["ticks"]][:TICKS_A_MONTH + 1],
                         "cells": compare_cells(grids, told["cells"], opening), "checkpoint": checkpoints(root, fidelity.MAP, rt3ctl)}
                if kind == "t":
                    states = [save_state.read(folder / "saves" / "start.gms") for folder in kinds["t"]]
                    unlike = [what for state in states for what in baseline.same_state(opened, state)]
                    if unlike:
                        raise Incomplete(f"a run did not begin as the save: {unlike[0]}")
                    traces = fidelity.engine_runs(root, fidelity.MAP, 1, [7, 8, 9])
                    at = [trace["points"][0] for trace in traces]
                    begun = fidelity.compare_fields("start", states, at) + [fidelity.compare_places("start", states, at)]
                    begun += fidelity.compare_grid("start", states, at)
                    entry["start"] = [one for one in begun if one["result"] != "equal"]
                    entry["start_equal"] = [one["field"] for one in begun if one["result"] == "equal"]
                    ends = [save_state.read(folder / "saves" / "after-1.gms") for folder in kinds["t"][:2]]
                    out["track_runs_differ_in"] = differences(*ends)
            out["engine"][{"q": "quiet", "t": "track"}[kind]] = entry
    except (Incomplete, save_state.Unreadable, OSError, ValueError, KeyError) as exc:
        out["reasons"].append(str(exc))
        return out
    engine = out["engine"].values()
    turned = [turn for one in engine for turn in one["turns"]]
    cells = [quarter for one in engine for quarter in one["cells"]]
    out["results"] = {
        "turn": {"tried": len(turned), "refuted": sum(not (turn["date_moves"] and "cash" in turn["changed"]) for turn in turned)},
        "cells": {"tried": len(cells), "refuted": sum(bool(quarter["in_one_alone"]) for quarter in cells)},
        "checkpoint": {"tried": len(engine) * len(SPLITS), "refuted": sum(
            digest != one["checkpoint"]["digests"]["in one go"] for one in engine for digest in one["checkpoint"]["digests"].values())}}
    out["rows"] = {"freight-turns": {"result": "pass" if cells and not out["results"]["cells"]["refuted"] else "mismatch"}}
    out["status"] = "compared"
    return out


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    for name in ("--runs", "--quiet", "--track"):
        ap.add_argument(name, type=Path, required=True)
    ap.add_argument("--home", type=Path, default=os.environ.get("RT3_HOME"))
    ap.add_argument("--out", type=Path)
    args = ap.parse_args(argv)
    if not args.home:
        print("clock-compare: no installation: pass --home or set RT3_HOME", file=sys.stderr)
        return 1
    try:
        out = derive(args.runs, args.quiet, args.track, args.home)
    except (save_state.Unreadable, OSError) as exc:
        print(f"clock-compare: {exc}", file=sys.stderr)
        return 1
    text = json.dumps(out, indent=1, sort_keys=True) + "\n"
    if args.out:
        args.out.write_text(text, encoding="utf-8")
    else:
        print(text, end="")
    print(f"clock-compare: {out['status']}", *out["reasons"], sep="\n  ", file=sys.stderr)
    for side, rules in (("original", out["original"].get("rules", {})), ("engine", out.get("results", {}))):
        for name, rule in rules.items():
            print(f"  {side}, {name}: tried {rule['tried']}, refuted {rule['refuted']}", file=sys.stderr)
    return 0 if out["status"] == "compared" else 1


if __name__ == "__main__":
    sys.exit(main())

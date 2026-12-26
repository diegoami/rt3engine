#!/usr/bin/env python3
"""Sets the engine beside the original from one save, and says what differs
first (#438).

    python3 tools/fidelity-compare.py <save> --runs DIR [--home ROOT] [--seeds 7,8,9] [--import-state] [--out FILE]

DIR holds runs of the original from that save, `<name>/vanilla-105/` as
tools/oracle/replay_save.py leaves them; at least two. The engine runs from the
same save, once for each seed, through the example `fidelity_trace`, and from a new
game of the save's map as a side check. The historical comparison uses the save
as a map. `--import-state` compares a real save-state start (#488). No original is booted here.

Each value of the engine is one of

- `equal`: the runs of the original agree, and it is within the tolerance;
- `mismatch`: they agree, and with every seed the engine is outside it;
- `engine-varies`: they agree, and it is outside with some seeds only;
- `within-noise`: they differ among themselves, and it lies between them;
- `outside-noise`: it lies beyond all of them. That is no proven mismatch:
  a few runs do not bound what the original can do;
- `missing`: the engine has nothing of the kind.

Apart from that each entry says whether the engine's value depends on the seed.

The derived comparison (`fidelity-comparison/v1`) has `status` `compared` or
`incomplete` with its reasons. Exits 0 when it is compared, **whatever came of
it**: a mismatch that is faithfully said is a result. 1 when it is incomplete.
"""
import argparse
import json
import os
import shlex
import subprocess
import sys
import tempfile
from collections import Counter
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = HERE.parent
sys.path.insert(0, str(HERE / "oracle"))
import baseline
import save_state

SCHEMA = "fidelity-comparison/v1"
TRACE = "fidelity-trace/v1"
TRACER = "cargo run -q --release -p rt3ctl --example fidelity_trace --"
MAP = "Baseline Start"
# Where the scratch root is made: this checkout's working area, which git ignores.
SCRATCH = REPO / "review-tmp"
MONEY = ("the original books in double precision what it worked out in single, which steps by 12.5 cents near "
         "$1.1M: up to 6.25 cents a booking, and eight bookings at most in two months")
# What is compared, in the order in which a difference counts as the first at
# one moment: name, the original's field, unit, tolerance, reason. `{own}` is
# the company that the first player chairs.
DECLARED = (
    ("minutes", "minutes", "game minutes", save_state.QUARTER_DAY - 1,
     "the original is paused within the first quarter of a day; the engine stands at the first minute"),
    ("economic_state", "economic_state", "state 0 to 4", 0, "a whole number"),
    ("company.shares", "{own}.shares", "shares", 0, "a whole number"),
    ("company.share_price", "{own}.share_price", "dollars a share", 0, "a whole number in both"),
    ("company.cash", "{own}.cash", "dollars", 0.5, MONEY),
    ("company.book_value", "{own}.book_value", "dollars", 0.5, MONEY),
    ("company.dividend_rate", "{own}.dividend_rate", "dollars a share and year", 0, "read as stored"),
    ("company.yearly_overhead", "{own}.yearly_overhead", "dollars a year", 0, "a whole number"),
    ("company.salary", "{own}.salary", "dollars a year", 0, "a whole number"),
    ("company.bond_count", "{own}.bond_count", "bonds", 0, "a whole number"),
    *((f"company.{line}", "{own}." + line, "dollars", 0.01, "single precision steps by less than a cent below $100,000")
      for line in ("interest", "overhead", "salaries", "misc_costs", "express_revenue", "freight_revenue",
                   "industry_profits", "stations", "track", "trains", "industry_buildings", "bonds")),
    ("player.cash", "players[0].cash", "dollars", 1, "the engine keeps whole dollars"),
    ("player.shares", "players[0].shares", "shares of the own company", 0, "a whole number"),
    ("count.companies", "count.companies", "records, those wound up included", 0, "a whole number"),
    ("count.trains", "count.trains", "records", 0, "a whole number"),
    ("count.stations", "count.stations", "records", 0, "a whole number"),
    ("count.track", "count.track", "pieces", 0, "a whole number"),
    ("count.buildings", "count.buildings", "records", 0, "a whole number"),
)
PLACE = ("terrain cells", 0.001, "a place is stored in single precision, 92 units to a cell; no two buildings stand so near. "
         "Compared by place alone: the engine keeps what a building does and not its model")
GRID = (
    ("price", "dollars a load", 16, "the original stores prices in steps of $16"),
    ("demand", "loads", 1 / 1024, "the original stores demand in steps of 1/1024 load"),
    ("stock", "loads", 0.001, "single precision on both sides; a thousandth of a load is worth no dollar step"),
)
# Which of the board's rows a comparison of the save itself answers, by what and when.
ROWS = {
    "monthly-charges": (("company.cash", "company.interest", "company.overhead", "company.salaries"),
                        ("start", "month-1", "month-2")),
    "building-import": (("placed",), ("start",)),
    "cargo-import": (("grid.price", "grid.demand", "grid.stock"), ("start",)),
}


class Incomplete(Exception):
    """The comparison cannot be made; the message says why."""


def judge(originals, engine, tolerance):
    """One value: what the original's runs have, what the engine has with each seed."""
    if any(value is None for value in engine):
        return "missing"
    if all(value == originals[0] for value in originals):
        off = [abs(value - originals[0]) > tolerance for value in engine]
        return "mismatch" if all(off) else "engine-varies" if any(off) else "equal"
    low, high = min(originals) - tolerance, max(originals) + tolerance
    return "within-noise" if all(low <= value <= high for value in engine) else "outside-noise"


def original_value(state, field):
    """A declared field of a decoded save; its own company found by its chairman."""
    fields = state["fields"]
    own = fields["players[0].company"]
    if field == "players[0].shares":
        return fields["players[0].holdings"][own]
    if "{own}" in field:
        slots = [name.split(".")[0] for name, value in fields.items()
                 if name.startswith("companies[") and name.endswith("].id") and value == own]
        if len(slots) != 1:
            raise Incomplete("the first player chairs no company of the save")
        field = field.replace("{own}", slots[0])
    return fields[field]


def compare_fields(tag, originals, points):
    found = []
    for name, field, unit, tolerance, _ in DECLARED:
        expected = [original_value(state, field) for state in originals]
        actual = [point["fields"].get(name) for point in points]
        found.append({"time": tag, "entity": name.split(".")[0] if "." in name else "game", "field": name, "unit": unit,
                      "expected": expected, "actual": actual, "tolerance": tolerance,
                      "varies_by_seed": len(set(actual)) > 1, "result": judge(expected, actual, tolerance)})
    return found


def cell_of(x, z):
    """A place to a thousandth of a cell, as a key."""
    return round(x * 1000), round(z * 1000)


def compare_places(tag, originals, points):
    """Which places have a building in every run of the original, and in the
    engine with every seed."""
    theirs = [Counter(cell_of(x / 92, z / 92) for _, x, z in state["placed"]) for state in originals]
    ours = [Counter(cell_of(x, z) for x, z in point["placed"]) for point in points]
    always, ever = theirs[0], theirs[0]
    for one in theirs[1:]:
        always, ever = always & one, ever | one
    lacking = [(always - one).total() for one in ours]
    extra = [(one - ever).total() for one in ours]
    alike = all(one == theirs[0] for one in theirs)
    if alike:
        off = [bool(lack or more) for lack, more in zip(lacking, extra)]
        result = "mismatch" if all(off) else "engine-varies" if any(off) else "equal"
    else:
        result = "outside-noise" if any(lacking) or any(extra) else "within-noise"
    return {"time": tag, "entity": "buildings", "field": "placed", "unit": PLACE[0], "tolerance": PLACE[1],
            "expected": [one.total() for one in theirs], "actual": [one.total() for one in ours],
            "in_every_run": always.total(), "lacking": lacking, "extra": extra,
            "varies_by_seed": any(one != ours[0] for one in ours), "result": result}


def compare_grid(tag, originals, points):
    found = []
    for name, unit, tolerance, _ in GRID:
        cells, cargoes = points[0]["cells"], points[0]["cargoes"]
        # The original's cargo indices begin at 1 and leave places free at the end.
        if cells * save_state.CARGOES != len(originals[0]["grid"][name]) or cargoes >= save_state.CARGOES:
            raise Incomplete("the engine's grid is not the save's")
        counts, largest, first = Counter(), 0, None
        theirs = [state["grid"][name] for state in originals]
        ours = [point["grid"][name] for point in points]
        for cell in range(cells):
            for cargo in range(cargoes):
                at = cell * save_state.CARGOES + cargo + 1
                expected = [values[at] for values in theirs]
                actual = [values[cell * cargoes + cargo] for values in ours]
                result = judge(expected, actual, tolerance)
                counts[result] += 1
                if result in ("mismatch", "engine-varies"):
                    largest = max(largest, *(abs(value - expected[0]) for value in actual))
                    if first is None:
                        first = {"cell": cell, "cargo": cargo + 1, "expected": expected[0], "actual": actual}
        order = ("mismatch", "engine-varies", "outside-noise", "within-noise", "equal")
        found.append({"time": tag, "entity": "freight grid", "field": f"grid.{name}", "unit": unit, "tolerance": tolerance,
                      "values": cells * cargoes, "counts": dict(sorted(counts.items())), "largest": largest, "first": first,
                      "varies_by_seed": any(values != ours[0] for values in ours), "result": next(result for result in order if counts[result])})
    return found


def compare(originals, traces):
    """Every declared value of one start at each point, in order: the
    comparisons, and what of it differs first."""
    entries = []
    for number, tag in enumerate(originals[0]):
        points = [point for trace in traces for point in trace["points"][number:number + 1]]
        if len(points) != len(traces) or any(point["tag"] != tag for point in points):
            raise Incomplete(f"the engine has no point {tag}")
        states = [run[tag] for run in originals]
        entries += compare_fields(tag, states, points)
        entries.append(compare_places(tag, states, points))
        entries += compare_grid(tag, states, points)
    first = next((entry for entry in entries if entry["result"] == "mismatch"), None)
    return {"first_difference": first, "entries": entries,
            "counts": dict(sorted(Counter(entry["result"] for entry in entries).items()))}


def rows(entries):
    """The board's rows that a comparison of the save itself answers."""
    out = {}
    for name, (fields, tags) in ROWS.items():
        got = [entry["result"] for entry in entries if entry["field"] in fields and entry["time"] in tags]
        if len(got) != len(fields) * len(tags):
            continue
        off = [entry for entry in entries if entry["field"] in fields and entry["time"] in tags and entry["result"] == "mismatch"]
        result = "mismatch" if off else "pass" if set(got) == {"equal"} else "unstable"
        out[name] = {"result": result, "fields": list(fields), "times": list(tags),
                     "first_mismatch": f"{off[0]['field']} at {off[0]['time']}" if off else None}
    return out


def not_compared(state):
    """What the save holds, decoded, that no declared field takes up."""
    taken = {original_name(state, field) for _, field, *_ in DECLARED}
    return sorted(name for name in state["fields"]
                  if name not in taken and name != "date" and not name.startswith("grid."))


def original_name(state, field):
    own = state["fields"]["players[0].company"]
    slot = next(name.split(".")[0] for name, value in state["fields"].items()
                if name.startswith("companies[") and name.endswith("].id") and value == own)
    return "players[0].holdings" if field == "players[0].shares" else field.replace("{own}", slot)


def engine_runs(root, name, months, seeds, tracer=None, import_state=False):
    """The engine's trace for each seed. The first seed is run twice: an
    engine that does not repeat itself has nothing to compare."""
    command = shlex.split(tracer or os.environ.get("RT3_FIDELITY_TRACER") or TRACER)
    options = ["--import-state"] if import_state else []
    traces = []
    for seed in (seeds[0], *seeds):
        run = subprocess.run([*command, str(root), name, str(months), str(seed), *options], cwd=REPO, capture_output=True, text=True)
        if run.returncode:
            raise Incomplete(f"the engine did not run: {(run.stderr.strip().splitlines() or ['it said nothing'])[-1]}")
        trace = json.loads(run.stdout)
        if trace.get("schema") != TRACE or trace["seed"] != seed:
            raise Incomplete("the engine's trace is not one")
        traces.append(trace)
    if traces[0] != traces[1]:
        raise Incomplete("the engine does not repeat itself with one seed")
    return traces[1:]


def scratch_root(folder, home, save):
    """A root the engine reads the save from as a map: links to the
    installation, and nothing written there."""
    root = Path(folder)
    (root / "maps").mkdir()
    for entry in Path(home).iterdir():
        if entry.name.lower() != "maps":
            (root / entry.name).symlink_to(entry.resolve())
    (root / "maps" / f"{MAP}.gmp").symlink_to(Path(save).resolve())
    return root


def derive(save, runs, home, seeds, tracer=None, import_state=False):
    opened = save_state.read(save)
    folders = sorted(folder / "vanilla-105" for folder in Path(runs).iterdir() if (folder / "vanilla-105").is_dir())
    out = {"schema": SCHEMA, "status": "incomplete", "reasons": [],
           "input": {**opened["file"], "date": opened["fields"]["date"], "source_map": opened["fields"]["source_map"]},
           "seeds": list(seeds),
           "declared": [dict(zip(("field", "original", "unit", "tolerance", "reason"), entry)) for entry in DECLARED]
           + [dict(zip(("field", "original", "unit", "tolerance", "reason"), ("placed", "the placed buildings", *PLACE)))]
           + [dict(zip(("field", "original", "unit", "tolerance", "reason"), (f"grid.{name}", f"grid.{name}", *rest)))
              for name, *rest in GRID]}
    loaded = [baseline.load_run(folder, opened) for folder in folders]
    out["reasons"] = [f"original run {folder.parent.name}: {why}" for folder, entry in zip(folders, loaded) for why in entry[2]]
    if len(folders) < 2:
        out["reasons"].append(f"{len(folders)} runs of the original: its noise needs two")
    if out["reasons"]:
        return out
    states = [entry[1] for entry in loaded]
    if any(list(state) != list(states[0]) for state in states):
        out["reasons"].append("the original's runs were not observed at the same boundaries")
    out["reasons"] += [f"original run {folder.parent.name} did not begin as the input: {what}"
                       for folder, state in zip(folders, states) for what in baseline.same_state(opened, state["start"])]
    if out["reasons"]:
        return out
    out["original_runs"] = {folder.parent.name: {tag: state["file"]["sha256"] for tag, state in run.items()}
                            for folder, run in zip(folders, states)}
    out["build"] = {"original": loaded[0][0]["run"]["executable_sha256"]}
    months = len(states[0]) - 1
    try:
        if import_state:
            out["engine_start"] = "save-state"
            traces = engine_runs(home, str(Path(save).resolve()), months, seeds, tracer, import_state=True)
        else:
            SCRATCH.mkdir(exist_ok=True)
            with tempfile.TemporaryDirectory(prefix="fidelity-", dir=SCRATCH) as folder:
                traces = engine_runs(scratch_root(folder, home, save), MAP, months, seeds, tracer)
        fresh = engine_runs(home, opened["fields"]["source_map"].removesuffix(".gmp"), months, seeds, tracer)
        same, other = compare(states, traces), compare(states, fresh)
    except (Incomplete, OSError, ValueError) as exc:
        out["reasons"].append(str(exc))
        return out
    # The side check is of the money and the counts: its towns are another draw.
    kept = [entry for entry in other["entries"] if entry["entity"] in ("game", "company", "player", "count")]
    out.update({"status": "compared", "save_itself": same, "rows": rows(same["entries"]),
                "new_game": {"note": "another start: a new game of the same map, its towns drawn anew. No row is judged by it",
                             "money": [entry for entry in kept if entry["field"] in ("company.cash", "player.cash")],
                             "entries": [entry for entry in kept if entry["result"] != "equal"],
                             "counts": dict(sorted(Counter(entry["result"] for entry in kept).items()))},
                "not_compared": not_compared(opened)})
    return out


def report(out):
    """The short report: what differs first, and how much of what."""
    lines = [f"fidelity-compare: {out['status']}"] + [f"  {why}" for why in out["reasons"]]
    if out["status"] == "compared":
        first = out["save_itself"]["first_difference"]
        lines.append("first difference: none" if first is None else
                     f"first difference: {first['time']}, {first['entity']}, {first['field']} ({first['unit']}): expected "
                     f"{first.get('expected', first.get('first'))}, actual {first.get('actual', first.get('counts'))}, "
                     f"tolerance {first['tolerance']}")
        lines.append(f"the save itself: {out['save_itself']['counts']}")
        lines.append("depends on the seed: " + (", ".join(sorted({
            entry["field"] for entry in out["save_itself"]["entries"] if entry["varies_by_seed"]})) or "nothing"))
        lines.append(f"a new game, money and counts alone: {out['new_game']['counts']}")
        lines += [f"row {name}: {row['result']}" for name, row in out["rows"].items()]
    return "\n".join(lines)


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("save", type=Path)
    ap.add_argument("--runs", type=Path, required=True)
    ap.add_argument("--home", type=Path, default=os.environ.get("RT3_HOME"))
    ap.add_argument("--seeds", default="7,8,9")
    ap.add_argument("--import-state", action="store_true")
    ap.add_argument("--out", type=Path)
    args = ap.parse_args(argv)
    try:
        seeds = [int(seed) for seed in args.seeds.split(",")]
        if len(set(seeds)) < 3:
            raise Incomplete("three seeds are needed to tell the engine's chance from its rules")
        if not args.home:
            raise Incomplete("no installation: pass --home or set RT3_HOME")
        out = derive(args.save, args.runs, args.home, seeds, import_state=args.import_state)
    except (Incomplete, save_state.Unreadable, OSError, ValueError) as exc:
        print(f"fidelity-compare: {exc}", file=sys.stderr)
        return 1
    text = json.dumps(out, indent=1, sort_keys=True) + "\n"
    if args.out:
        args.out.write_text(text, encoding="utf-8")
    else:
        print(text, end="")
    print(report(out), file=sys.stderr)
    return 0 if out["status"] == "compared" else 1


if __name__ == "__main__":
    sys.exit(main())

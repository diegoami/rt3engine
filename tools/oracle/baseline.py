#!/usr/bin/env python3
"""What two runs of the original from one save differ in by themselves (#437).

    python3 tools/oracle/baseline.py <save> <run A> <run B> [--out FILE]

A run is the folder `<DIR>/<profile>` that replay_save.py filled. The derived
baseline (`original-baseline/v1`) goes to FILE or the standard output: fields,
counts and digests, no byte of a save. Its `status` is

- `measured`: both runs came to every observation and began alike;
- `unequal-start`: they did not begin alike, so nothing after says anything;
- `incomplete`: something is missing, with each reason.

Only `measured` exits 0. It is no verdict on the engine and no pass of
anything: it says how far the original agrees with itself.

What is compared was declared before the runs were (DECLARED below). The
tolerance is zero nearly everywhere because the difference itself is what is
measured; none of these is a tolerance for the engine.
"""
import argparse
import fnmatch
import json
import sys
from collections import Counter
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import save_state

SCHEMA = "original-baseline/v1"
QUARTER = save_state.QUARTER_DAY
# Fields by name, first match: unit, tolerance, reason.
DECLARED = (
    ("minutes", "game minutes", "the same quarter of a day",
     "the game is paused by a key, some minutes after the boundary; its clock runs the world in quarters of a day"),
    ("date", "date", "not compared", "the minutes as a date"),
    ("source_map", "name", 0, "identity"),
    ("*.name", "name", 0, "identity"),
    ("*.id", "id", 0, "identity"),
    ("*.active", "yes or no", 0, "identity"),
    ("*.in_use", "yes or no", 0, "identity"),
    ("*.chairman", "player id", 0, "identity"),
    ("*.company", "company id", 0, "identity"),
    ("count.*", "records", 0, "a whole number"),
    ("*.bond_count", "bonds", 0, "a whole number"),
    ("*.shares", "shares", 0, "a whole number"),
    ("*.holdings", "shares by company id", 0, "whole numbers"),
    ("*.trade_pressure", "shares", 0, "read as stored"),
    ("*.share_price", "dollars a share", 0, "read as stored"),
    ("*.dividend_rate", "dollars a share and year", 0, "read as stored"),
    ("*.bankruptcy_year", "year", 0, "a whole number"),
    ("*.loads_this_year", "loads", 0, "read as stored"),
    ("economic_state", "state 0 to 4", 0, "a whole number"),
    ("prime_rate", "a year", 0, "read as stored"),
    ("grid.price.total", "dollars, summed over cells and cargoes", 0, "sum of what is stored"),
    ("grid.*.total", "loads, summed over cells and cargoes", 0, "sum of what is stored"),
    ("companies*", "dollars", 0, "read as stored"),
    ("players*", "dollars", 0, "read as stored"),
)
GRID = {"price": "dollars", "demand": "loads", "stock": "loads"}
# What is not compared as state, and why.
EXCLUDED = {
    "file bytes": "a save holds addresses of the running program and a packed part; two saves of one paused "
                  "game differ in them. They are counted by section, not judged",
    "cities, events, terrain, cell arrays and the rest of a building's, company's or player's record":
        "no reader of this repository names what they hold; their bytes are counted by section",
    "the random state": "read from the running game's memory at each observation; the save does not name it",
    "weather": "no reader names it",
}


def declared(name):
    for pattern, unit, tolerance, reason in DECLARED:
        if fnmatch.fnmatchcase(name, pattern):
            return unit, tolerance, reason
    raise KeyError(f"{name}: compared, but never declared")


def load_run(folder, opened):
    """A run's record and its decoded saves; the reasons it is not complete."""
    wrong = []
    try:
        record = json.loads((folder / "replay.json").read_text(encoding="utf-8"))
    except (OSError, ValueError) as exc:
        return None, {}, [f"no readable replay.json ({type(exc).__name__})"]
    run = record.get("run")
    if record.get("driver_status") != 0:
        wrong.append(f"the driver ended with {record.get('driver_status')}")
    if not run:
        return record, {}, wrong + ["no run log"]
    if run.get("failed"):
        wrong.append(f"a condition did not come true: {run['failed']}")
    if run.get("installation_unchanged") is not True:
        wrong.append("the installation did not read the same after the run")
    if run.get("content") != "recorded":
        wrong.append("the installation is not a recorded one")
    if record["input"]["sha256"] != opened["file"]["sha256"]:
        wrong.append("it was given another save")
    seen = {entry["tag"]: entry for entry in run.get("observations", [])}
    asked = {"start": record["start"]["minutes"]}
    asked.update({f"month-{n}": end["minutes"] for n, end in enumerate(record["boundaries"], 1)})
    states = {}
    for tag, minutes in asked.items():
        held = record["saves"].get(tag)
        if tag not in seen or held is None:
            wrong.append(f"{tag}: not observed or not saved")
            continue
        try:
            state = save_state.read(folder / "saves" / f"{tag}.gms")
        except (save_state.Unreadable, OSError) as exc:
            wrong.append(f"{tag}: {exc}")
            continue
        if state["file"]["sha256"] != held["sha256"]:
            wrong.append(f"{tag}: not the save the run made")
        if state["fields"]["minutes"] != seen[tag]["minutes"] or seen[tag]["speed"] != 0:
            wrong.append(f"{tag}: the game was not paused at what was saved")
        late = state["fields"]["minutes"] - minutes
        if not 0 <= late < (QUARTER if tag != "start" else 1):
            wrong.append(f"{tag}: {late} minutes from what was asked")
        states[tag] = state
    return record, states, wrong


def same_state(a, b):
    """What two decoded saves differ in, by name."""
    names = [name for name in sorted(set(a["fields"]) | set(b["fields"]))
             if a["fields"].get(name) != b["fields"].get(name)]
    names += [f"grid.{name}" for name in GRID if a["grid"][name] != b["grid"][name]]
    if Counter(a["placed"]) != Counter(b["placed"]):
        names.append("the placed buildings")
    return names


def compare_fields(runs, tags):
    """Every declared field, sorted into those that never moved, those that
    moved alike in both runs, and those that differ."""
    names = sorted({name for run in runs for state in run.values() for name in state["fields"]})
    constant, moved, unstable = [], {}, {}
    for name in names:
        unit, tolerance, _ = declared(name)
        if tolerance != 0:
            continue
        values = [[run[tag]["fields"].get(name) for tag in tags] for run in runs]
        if values[0] != values[1]:
            first = next(tag for tag, *pair in zip(tags, *values) if pair[0] != pair[1])
            unstable[name] = {"unit": unit, "first": first, "a": values[0], "b": values[1]}
            if all(isinstance(value, (int, float)) and not isinstance(value, bool) for value in sum(values, [])):
                unstable[name]["spread"] = max(abs(a - b) for a, b in zip(*values))
        elif len({json.dumps(value) for value in values[0]}) == 1:
            constant.append(name)
        else:
            moved[name] = {"unit": unit, "values": values[0]}
    return {"never_moved": constant, "moved_alike": moved, "unstable": unstable}


def compare_grid(a, b):
    out = {}
    for name, unit in GRID.items():
        pairs = list(zip(a["grid"][name], b["grid"][name]))
        apart = [(index, abs(x - y)) for index, (x, y) in enumerate(pairs) if x != y]
        out[name] = {"unit": unit, "values": len(pairs), "differ": len(apart),
                     "cargoes": len({index % save_state.CARGOES for index, _ in apart}),
                     "largest": max((size for _, size in apart), default=0),
                     "held": sum(x != 0 or y != 0 for x, y in pairs)}
    return out


def compare_buildings(start, a, b):
    """Which buildings came and went since the start, in each run and in both."""
    begun, here = Counter(start["placed"]), [Counter(a["placed"]), Counter(b["placed"])]
    came, went = [now - begun for now in here], [begun - now for now in here]
    kinds = lambda found: dict(sorted(Counter(kind for kind, _, _ in found.elements()).items()))
    return {"unit": "buildings, alike in type and place", "a": here[0].total(), "b": here[1].total(),
            "came": {"a": kinds(came[0]), "b": kinds(came[1]), "both": (came[0] & came[1]).total()},
            "went": {"a": kinds(went[0]), "b": kinds(went[1]), "both": (went[0] & went[1]).total()}}


def differing(a, b):
    """The places where two byte strings of one length differ."""
    found = set()
    for at in range(0, len(a), 4096):
        left, right = a[at:at + 4096], b[at:at + 4096]
        if left != right:
            found.update(at + n for n, (x, y) in enumerate(zip(left, right)) if x != y)
    return found


def layout_places(opened, starts):
    """By section, the places whose bytes differ among saves of one state —
    the input and what each run saved of it before its clock moved — or None
    where even the length does."""
    places = {}
    for cuts in zip(opened["sections"], *(state["sections"] for state in starts)):
        raws = [raw for _, _, raw in cuts]
        if len({len(raw) for raw in raws}) != 1:
            places[cuts[0][0]] = None
        else:
            places[cuts[0][0]] = set().union(*(differing(raws[x], raws[y]) for x, y in ((0, 1), (0, 2), (1, 2))))
    return places


def compare_sections(a, b, places):
    """The files' bytes by section. `beyond_layout` counts differing places
    that no save of the unmoved start differs in."""
    out = {}
    for (name, _, left), (_, _, right) in zip(a["sections"], b["sections"]):
        entry = {"a": len(left), "b": len(right)}
        if len(left) == len(right):
            apart = differing(left, right)
            entry["differ"] = len(apart)
            if places.get(name) is not None:
                entry["beyond_layout"] = len(apart - places[name])
        if left != right:
            out[name] = entry
    return out


def derive(opened, folders):
    """The derived baseline of two runs from one opened save."""
    loaded = [load_run(folder, opened) for folder in folders]
    records, runs = [entry[0] for entry in loaded], [entry[1] for entry in loaded]
    reasons = [f"run {name}: {why}" for name, entry in zip("AB", loaded) for why in entry[2]]
    out = {"schema": SCHEMA, "status": "incomplete", "reasons": reasons, "claim": "oracle reproducibility",
           "input": {**opened["file"], "date": opened["fields"]["date"], "source_map": opened["fields"]["source_map"],
                     "decoded_by": "rt3ctl save inspect; tools/oracle/save_state.py"},
           "declared": [dict(zip(("fields", "unit", "tolerance", "reason"), entry)) for entry in DECLARED],
           "excluded": EXCLUDED}
    if all(records) and all(record.get("run") for record in records):
        same = lambda pick: pick(records[0]) == pick(records[1])
        for what, pick in (("executable", lambda r: r["run"]["executable_sha256"]),
                           ("content", lambda r: r["run"]["fingerprint"]),
                           ("stages", lambda r: r["stages"]),
                           ("settings", lambda r: r["settings_before"])):
            if not same(pick):
                reasons.append(f"the runs did not have the same {what}")
        run = records[0]["run"]
        out["build"] = {"profile": run["profile"], "executable_sha256": run["executable_sha256"],
                        "fingerprint": run["fingerprint"]}
        out["procedure"] = {"stages": records[0]["stages"], "settings_sha256": records[0]["settings_before"],
                            "orders": "none"}
        out["runs"] = {name: {"driver_status": record["driver_status"], "failed": record["run"]["failed"],
                              "installation_unchanged": record["run"]["installation_unchanged"],
                              "observations": record["run"]["observations"], "saves": record["saves"]}
                       for name, record in zip("ab", records)}
    if reasons:
        return out
    unlike = [f"run {name} against the input: {what}" for name, run in zip("AB", runs)
              for what in same_state(opened, run["start"])]
    unlike += [f"run A against run B: {what}" for what in same_state(runs[0]["start"], runs[1]["start"])]
    if unlike:
        return {**out, "status": "unequal-start", "reasons": unlike}
    tags = list(runs[0])
    places = layout_places(opened, [run["start"] for run in runs])
    out["status"] = "measured"
    out["points"] = tags
    out["fields"] = compare_fields(runs, tags)
    out["grid"] = {tag: compare_grid(runs[0][tag], runs[1][tag]) for tag in tags}
    out["buildings"] = {tag: compare_buildings(opened, runs[0][tag], runs[1][tag]) for tag in tags}
    out["layout"] = {tag: compare_sections(runs[0][tag], runs[1][tag], places) for tag in tags}
    return out


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("save", type=Path)
    ap.add_argument("runs", type=Path, nargs=2)
    ap.add_argument("--out", type=Path)
    args = ap.parse_args(argv)
    try:
        opened = save_state.read(args.save)
    except (save_state.Unreadable, OSError) as exc:
        print(f"baseline: the save cannot be read: {exc}", file=sys.stderr)
        return 2
    if args.runs[0].resolve() == args.runs[1].resolve():
        print("baseline: one run given twice says nothing", file=sys.stderr)
        return 2
    derived = derive(opened, args.runs)
    text = json.dumps(derived, indent=1, sort_keys=True) + "\n"
    if args.out:
        args.out.write_text(text, encoding="utf-8")
    else:
        print(text, end="")
    print(f"baseline: {derived['status']}", file=sys.stderr)
    for reason in derived["reasons"]:
        print(f"  {reason}", file=sys.stderr)
    return 0 if derived["status"] == "measured" else 1


if __name__ == "__main__":
    sys.exit(main())

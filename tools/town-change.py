#!/usr/bin/env python3
"""How often buildings come and go in the towns of the original, from saves made
at every month's beginning (#494).

    python3 tools/town-change.py DIR [--also DIR]... [--check FILE | --out FILE]

DIR holds runs of tools/oracle/replay_save.py from one save, `<run>/vanilla-105/`.
A run whose name begins with `slow` was played at the slowest speed throughout; the
others are the sample. The figures and the rule for the speed were declared before the
runs were made (docs/evidence/town-change-observed-v1.md):

- A building is its type, the slot of its town or region, and its place. Between two
  saves that follow each other it *came* if only the later has it, *went* if only the
  earlier. One that comes and goes within a month is not seen.
- *Swapped* are the pairs of one gone and one come on the same spot between two saves.
  They count in came and in went as well.
- A figure is given for each run, and over the sample as least, median, most, mean
  and the sample's standard deviation. No figure is pooled over the runs alone.
- The speed: each slow run's came and went of the year have to lie in the 95 %
  prediction interval of the sample, mean +- t * sd * sqrt(1 + 1/n).
- `--also` holds further runs, from any saves and of any length: each is told by
  itself, and none enters the sample.
"""
import argparse
import json
import math
import re
import statistics
import subprocess
import sys
from collections import Counter
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
SCHEMA = "town-change/v1"
READER = ["cargo", "run", "-q", "--release", "-p", "rt3ctl", "--example", "town_buildings", "--"]
# Student's t, two-sided 95 %, by the degrees of freedom.
T95 = {4: 2.776, 5: 2.571, 6: 2.447, 7: 2.365, 8: 2.306, 9: 2.262}
GROUPS = ((r"(Victorian|Tudor)House\d+", "House"), (r"Commercial[SML]\d+", "Commercial"), (r"Retail(Sml|Med|Lrg)", "Retail"))


class Unfit(Exception):
    """The runs do not hold what is counted here."""


def kind(name):
    """A type's kind: the styles and sizes of houses, offices and shops are one each."""
    return next((group for pattern, group in GROUPS if re.fullmatch(pattern, name)), name)


def change(before, after):
    """What came and what went between two lists of `(type, town, x, z)`, and how
    many of them stand on one another's spot."""
    before, after = Counter(map(tuple, before)), Counter(map(tuple, after))
    came, went = list((after - before).elements()), list((before - after).elements())
    spots = Counter(one[2:] for one in came) & Counter(one[2:] for one in went)
    return came, went, spots.total()


def spread(values):
    return {"runs": values, "least": min(values), "median": statistics.median(values), "most": max(values),
            "mean": round(statistics.fmean(values), 3), "sd": round(statistics.stdev(values), 3) if len(values) > 1 else None}


def one_run(saves):
    """The counts of one run from its saves in order, the first the start."""
    names = {town["slot"]: town["name"] for town in saves[0]["towns"]}
    regions = {town["slot"] for town in saves[0]["towns"] if town["region"]}
    out = {"standing": [len(save["buildings"]) for save in saves], "came": [], "went": [], "swapped": [],
           "kinds": {"came": Counter(), "went": Counter()}, "towns": {"came": Counter(), "went": Counter()},
           "in_regions": {"came": 0, "went": 0}, "list": [],
           "density": [round(save["density"], 6) for save in saves],
           "sizes": [round(sum(town["size"] for town in save["towns"] if not town["region"]), 2) for save in saves]}
    for month, (before, after) in enumerate(zip(saves, saves[1:]), 1):
        came, went, swapped = change(before["buildings"], after["buildings"])
        out["swapped"].append(swapped)
        for way, those in (("came", came), ("went", went)):
            out[way].append(len(those))
            for name, town, x, z in sorted(those):
                out["kinds"][way][kind(name)] += 1
                out["towns"][way][names.get(town, "none")] += 1
                out["in_regions"][way] += town in regions
                out["list"].append([month, way, name, names.get(town, "none"), round(x, 2), round(z, 2)])
    return out


def interval(values):
    """Where one more run of the same kind would lie 19 times of 20."""
    reach = T95[len(values) - 1] * statistics.stdev(values) * math.sqrt(1 + 1 / len(values))
    mean = statistics.fmean(values)
    return [round(mean - reach, 2), round(mean + reach, 2)]


def told(runs, slow):
    """The artifact from the counted runs, by name."""
    if len(runs) < 5:
        raise Unfit(f"{len(runs)} runs in the sample: five are the least")
    months = {len(run["came"]) for run in [*runs.values(), *slow.values()]}
    if len(months) != 1:
        raise Unfit("the runs do not have the same months")
    names, sample = list(runs), list(runs.values())
    year = {way: spread([sum(run[way]) for run in sample]) for way in ("came", "went", "swapped")}
    year["net"] = spread([run["standing"][-1] - run["standing"][0] for run in sample])
    held = {}
    for way in ("came", "went"):
        within = interval(year[way]["runs"])
        held[way] = {"interval": within, "slow": {name: sum(run[way]) for name, run in slow.items()},
                     "holds": all(within[0] <= sum(run[way]) <= within[1] for run in slow.values()) if slow else None}
    return {
        "schema": SCHEMA, "sample": names, "slow": list(slow), "months": months.pop(),
        "standing": {name: run["standing"] for name, run in [*runs.items(), *slow.items()]},
        **{what: {name: run[what] for name, run in [*runs.items(), *slow.items()]} for what in ("density", "sizes")},
        "year": year,
        "by_month": {way: [spread([run[way][at] for run in sample]) for at in range(len(sample[0][way]))] for way in ("came", "went")},
        "in_regions": {way: spread([run["in_regions"][way] for run in sample]) for way in ("came", "went")},
        "kinds": by(sample, "kinds"), "towns": by(sample, "towns"), "speed": held,
        "lists": {name: run["list"] for name, run in [*runs.items(), *slow.items()]}}


def by(sample, what):
    """For each kind or town that changed in any run: each run's count, and the mean."""
    seen = sorted({key for run in sample for way in ("came", "went") for key in run[what][way]})
    return {key: {way: {"runs": [run[what][way][key] for run in sample],
                        "mean": round(statistics.fmean(run[what][way][key] for run in sample), 2)} for way in ("came", "went")}
            for key in seen}


def counted(folder, reader):
    """Every run under a folder, counted, with the save it began from; refuses one that failed."""
    for path in sorted(folder.glob("*/vanilla-105/replay.json")):
        name, record = path.parts[-3], json.loads(path.read_text(encoding="utf-8"))
        if record["driver_status"] or not record["run"]["installation_unchanged"]:
            raise Unfit(f"{name}: the run failed or changed the installation")
        tags = ["start", *(f"month-{n}" for n in range(1, len(record["boundaries"]) + 1))]
        dates = {seen["tag"]: seen["date"][:10] for seen in record["run"]["observations"]}
        for tag, end in zip(tags[1:], record["boundaries"]):
            if dates[tag] != end["date"][:10]:
                raise Unfit(f"{name}: {tag} was saved on {dates[tag]}, not on {end['date'][:10]}")
        ran = subprocess.run([*reader, *(str(path.parent / "saves" / f"{tag}.gms") for tag in tags)],
                             cwd=REPO, capture_output=True, text=True)
        if ran.returncode:
            raise Unfit(f"{name}: {ran.stderr.strip()}")
        yield name, record["input"]["sha256"], one_run([json.loads(line) for line in ran.stdout.splitlines()])


def read(folder, also=(), reader=READER):
    """The artifact: the sample and the slow runs of a folder, and the further runs."""
    runs, slow, inputs, further = {}, {}, set(), {}
    for name, sha, run in counted(folder, reader):
        inputs.add(sha)
        (slow if name.startswith("slow") else runs)[name] = run
    if len(inputs) != 1:
        raise Unfit(f"{len(inputs)} different saves were loaded: one is the start of all")
    for more in also:
        found = [(name, {"input_sha256": sha, **run}) for name, sha, run in counted(more, reader)]
        if not found or {name for name, _ in found} & {*runs, *slow, *further}:
            raise Unfit(f"{more.name}: no runs, or one named like another")
        further.update(found)
    return {"input_sha256": inputs.pop(), **told(runs, slow), "further": further}


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("runs", type=Path)
    ap.add_argument("--also", type=Path, action="append", default=[])
    ap.add_argument("--check", type=Path)
    ap.add_argument("--out", type=Path)
    args = ap.parse_args(argv)
    try:
        found = read(args.runs, args.also)
    except (Unfit, OSError, KeyError, ValueError) as exc:
        print(f"town-change: refused: {exc}", file=sys.stderr)
        return 2
    text = json.dumps(found, indent=1, ensure_ascii=False) + "\n"
    # Short lists of plain values stand on one line.
    text = re.sub(r"\[\s+((?:[^\[\]{}]|\n)*?)\s+\]", lambda m: "[" + re.sub(r"\s*\n\s*", " ", m.group(1)) + "]", text)
    if args.check:
        if args.check.read_text(encoding="utf-8") != text:
            print("town-change: the artifact is not what the runs give", file=sys.stderr)
            return 1
    elif args.out:
        args.out.write_text(text, encoding="utf-8")
    else:
        print(text, end="")
    year = found["year"]
    print(f"town-change: {len(found['sample'])} runs of {found['months']} months: came {year['came']['runs']}, went {year['went']['runs']}, "
          f"net {year['net']['runs']}; at the slowest speed {found['speed']}", file=sys.stderr)
    return 0


if __name__ == "__main__":
    sys.exit(main())

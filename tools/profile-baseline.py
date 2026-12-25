#!/usr/bin/env python3
"""The vanilla 1.05 regression baseline of the three-profile plan (#450, #451).

Runs bounded, public `rt3ctl` commands with no profile named, against the
vanilla installation, and writes what they answer: which maps and files are
admitted, the catalogue's counts, two games with orders at every month's end,
their resume and replay, and a game kept by release v0.11.0. The numbers are
this engine's own; nothing here is a claim about the original game.

    cargo build --release -p rt3ctl
    python3 tools/profile-baseline.py --out docs/evidence/profile-baseline-105-v1.json
    python3 tools/profile-baseline.py --check docs/evidence/profile-baseline-105-v1.json

The installation is --root, else RT3_HOME; it is read only. `--check` exits 1 on
any difference and names it. A case that needs a private save is listed as
`not-run` with what it needs: it is never a pass, and `complete` is then false.

A change of rules that new games get moves their entries. That the games kept
before play on as they were is shown with the program of before the change:

    git show origin/main:docs/evidence/profile-baseline-105-v1.json > old.json
    python3 tools/profile-baseline.py --begun-by <old rt3ctl> --check old.json

Every game is then begun by the old program and goes on in this one.
"""
import argparse
import concurrent.futures
import hashlib
import json
import os
import shutil
import struct
import subprocess
import sys
import tempfile
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
LEGACY = REPO / "tools/fixtures/session-v0.11.0"
SCHEMA = "profile-baseline/v1"
MONTH = 30

GO_WEST = {
    "map": "Go West!", "costs": False,
    "orders": [
        {"build-station": {"at": [31312.630859375, 9111.4873046875], "heading": 0.0}},
        {"build-station": {"at": [582.3059692382812, 13696.8623046875], "heading": 0.0}},
        "route",
        {"buy-train": {"cars": ["Boxcar", "Boxcar"], "locomotive": "Planet Loco"}},
        {"assign-schedule": {"dwell_ticks": 5, "stops": [1000000, 1000001], "train": 1}},
    ],
}
BRITISH_ISLES = {
    "map": "British Isles", "costs": True,
    "orders": [
        {"build-trackside-station": {"at": [15938.232421875, 8180.8466796875], "heading": 0.0}},
        {"build-trackside-station": {"at": [16289.8076171875, 10286.51171875], "heading": 0.0}},
        "route",
        {"buy-train": {"cars": ["Boxcar", "Boxcar"], "locomotive": "Planet Loco"}},
        {"assign-schedule": {"dwell_ticks": 5, "stops": [1000000, 1000001], "train": 1}},
    ],
}

# What only the private save (RT3_TRACK_SAVE) can show, and the check that shows
# it where the save is. This tool does not run them: it lists them as not run.
SAVE_BACKED = [
    ("save admission and the monthly digests of a boot from it",
     "make evidence-check, against docs/evidence/save-entry-v1.json"),
    ("a session from a save: orders, checkpoint, resume",
     "cargo test -p rt3ctl --test sim_session --test boot"),
    ("a company run and the observer over a save's track",
     "cargo test -p rt3ctl --test sim_company --test observe"),
]


class Failed(Exception):
    pass


def sha256(data):
    return hashlib.sha256(data).hexdigest()


def canonical(order):
    return json.dumps(order, separators=(",", ":"), sort_keys=True)


class Program:
    """The `rt3ctl` under test, always given the installation by RT3_HOME and
    never told a profile: the unqualified run is what the baseline freezes."""

    def __init__(self, path, root, begun_by=None):
        self.path, self.root = str(path), str(root)
        self.begun_by = str(begun_by or path)

    def run(self, *args, root=None):
        env = {k: v for k, v in os.environ.items() if not k.startswith("RT3_")}
        env["RT3_HOME"] = str(root or self.root)
        path = self.begun_by if args[:3] == ("sim", "session", "init") else self.path
        return subprocess.run([path, *map(str, args)], env=env, capture_output=True, text=True)

    def text(self, *args):
        done = self.run(*args)
        if done.returncode:
            raise Failed(f"rt3ctl {' '.join(map(str, args))}: exit {done.returncode}: {done.stderr.strip()}")
        return done.stdout

    def last(self, *args):
        return json.loads(self.text(*args).splitlines()[-1])


def catalogue(program):
    text = program.text("typed", "list", "--json")
    return {"command": "rt3ctl typed list --json", "sha256": sha256(text.encode()), "report": json.loads(text)}


def maps(program):
    report = json.loads(program.text("map", "list", "--json"))
    versions = {}
    for one in report["maps"]:
        key = f"{one['version']} {one['status']}"
        versions[key] = versions.get(key, 0) + 1
    return {"command": "rt3ctl map list --json", "total": report["total"], "versions": versions}


def refusals(program, work):
    """Files of the versions this engine does not read, all zeros behind the
    version word: what is frozen is that they are refused, and how."""
    out = []
    for version in (9801, 9901):
        data = struct.pack("<I", version) + b"\0" * 40000
        save = work / f"v{version}.gms"
        save.write_bytes(data)
        root = work / f"root-{version}"
        (root / "maps").mkdir(parents=True)
        (root / "maps" / "Synthetic.gmp").write_bytes(data)
        for command, done in (
            ("save inspect", program.run("save", "inspect", "--path", save)),
            ("sim inspect", program.run("sim", "inspect", "Synthetic", root=root)),
        ):
            if done.returncode == 0:
                raise Failed(f"{command}: a version-{version} file was admitted")
            out.append({"version": version, "command": command, "exit": done.returncode,
                        "message": done.stderr.strip().splitlines()[0].replace(f"{work}{os.sep}", "")})
    return out


def runs(program):
    text = program.text("sim", "run", "British Isles", "--months", 3)
    freight = program.text("sim", "freight", "British Isles", "--months", 2, "--json")
    return {
        "sim run British Isles --months 3": json.loads(text.splitlines()[0]),
        "sim freight British Isles --months 2 --json": {"stdout_sha256": sha256(freight.encode())},
    }


def state(answer):
    keep = ("tick", "month", "date", "orders", "outcome", "money", "rivals", "state_sha256")
    return {key: answer[key] for key in keep if key in answer}


def game(program, work, tag, spec):
    """A new game: every order at tick 0, then three month ends. The same
    orders stepped once to the same tick, and a resume of a moved copy, must
    reach the same state."""
    here = work / tag
    here.mkdir()

    def pair(folder):
        return ["--checkpoint", folder / "session.json", "--log", folder / "orders.jsonl"]

    def play(folder):
        folder.mkdir()
        costs = ["--costs"] if spec["costs"] else []
        states = [state(program.last("sim", "session", "init", *pair(folder), "--map", spec["map"],
                                     "--months", 120, "--seed", 7, *costs))]
        for order in spec["orders"]:
            how = ["route", *pair(folder), "--from", 1, "--to", 2] if order == "route" else \
                  ["order", *pair(folder), "--order", canonical(order)]
            states.append(state(program.last("sim", "session", *how)))
        return states

    monthly, at_once = here / "monthly", here / "at-once"
    orders = play(monthly)
    months = [state(program.last("sim", "session", "step", *pair(monthly), "--ticks", MONTH)) for _ in range(3)]
    if play(at_once) != orders:
        raise Failed(f"{spec['map']}: the same orders gave another state")
    whole = state(program.last("sim", "session", "step", *pair(at_once), "--ticks", 3 * MONTH))
    moved = here / "moved"
    shutil.copytree(monthly, moved)
    resumed = state(program.last("sim", "session", "resume", *pair(moved), "--json"))
    for what, other in (("one step", whole), ("a resume", resumed)):
        if other["state_sha256"] != months[-1]["state_sha256"]:
            raise Failed(f"{spec['map']}: {what} reached another state than month by month")
    checkpoint = json.loads((monthly / "session.json").read_text())
    versions = {k: checkpoint[k] for k in ("format", "version", "session_version")}
    return {"map": spec["map"], "seed": 7, "costs": spec["costs"], "checkpoint": versions,
            "boot": {k: v for k, v in checkpoint["boot"].items()},
            "orders": orders, "month_ends": months, "resumed_equals_played": True, "one_step_equals_monthly": True}


def order_pair(program, work):
    """The older order pair of `sim init`, which knows no installation."""
    files = ["--checkpoint", work / "o.json", "--log", work / "o.jsonl"]
    steps = [
        ("init", ["--station", "0:Alpha", "--station", "1:Beta"]),
        ("build-track", ["--from", 0, "--to", 1, "--length", 100]),
        ("buy-train", ["--locomotive", "Planet Loco", "--car", "Boxcar"]),
        ("assign-schedule", []),
    ]
    digests = [program.last("sim", name, *files, *rest)["state_sha256"] for name, rest in steps]
    replayed = program.last("sim", "replay", *files, "--json")["state_sha256"]
    if replayed != digests[-1]:
        raise Failed("the order pair replays to another state")
    return {"orders": [name for name, _ in steps], "state_sha256": digests, "replayed_equals_played": True}


def legacy(program, work):
    """A game kept by v0.11.0, opened by this program and played on."""
    here = work / "legacy"
    here.mkdir()
    for name in ("session.json", "orders.jsonl"):
        shutil.copyfile(LEGACY / name, here / name)
    files = ["--checkpoint", here / "session.json", "--log", here / "orders.jsonl"]
    kept = json.loads((LEGACY / "session.json").read_text())
    resumed = state(program.last("sim", "session", "resume", *files, "--json"))
    if resumed["state_sha256"] != kept["state_sha256"]:
        raise Failed("the v0.11.0 game resumes to another state than it was kept in")
    return {
        "fixture": "tools/fixtures/session-v0.11.0",
        "checkpoint_sha256": sha256((LEGACY / "session.json").read_bytes()),
        "log_sha256": sha256((LEGACY / "orders.jsonl").read_bytes()),
        "resumed": resumed,
        "two_months_on": state(program.last("sim", "session", "step", *files, "--ticks", 2 * MONTH)),
    }


def measure(program):
    root = Path(program.root)
    exe = root / "RT3.exe"
    with tempfile.TemporaryDirectory(prefix="rt3-baseline-") as temp:
        work = Path(temp)
        with concurrent.futures.ThreadPoolExecutor(4) as pool:
            west = pool.submit(game, program, work, "west", GO_WEST)
            isles = pool.submit(game, program, work, "isles", BRITISH_ISLES)
            old = pool.submit(legacy, program, work)
            report = {
                "schema": SCHEMA,
                "producer": "tools/profile-baseline.py",
                "profile": "vanilla-105, implicit: no profile was named",
                "executable_sha256": sha256(exe.read_bytes()) if exe.is_file() else None,
                "catalogue": catalogue(program),
                "maps": maps(program),
                "refused_versions": refusals(program, work),
                "runs": runs(program),
                "order_pair": order_pair(program, work),
                "games": [west.result(), isles.result()],
                "legacy_session": old.result(),
            }
    report["save_backed"] = [{"case": case, "check": check, "status": "not-run", "needs": "RT3_TRACK_SAVE"}
                             for case, check in SAVE_BACKED]
    report["complete"] = False
    return report


def differences(held, fresh, at=""):
    if isinstance(held, dict) and isinstance(fresh, dict):
        for key in sorted(held.keys() | fresh.keys()):
            yield from differences(held.get(key), fresh.get(key), f"{at}.{key}" if at else key)
    elif isinstance(held, list) and isinstance(fresh, list) and len(held) == len(fresh):
        for i, (a, b) in enumerate(zip(held, fresh)):
            yield from differences(a, b, f"{at}[{i}]")
    elif held != fresh:
        yield f"{at}: {json.dumps(held)[:120]} is now {json.dumps(fresh)[:120]}"


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("--rt3ctl", default=str(REPO / "target/release/rt3ctl"), help="the program to run")
    ap.add_argument("--begun-by", metavar="RT3CTL",
                    help="an older program that begins each game, which --rt3ctl then plays on")
    ap.add_argument("--root", default=os.environ.get("RT3_HOME") or None, help="the vanilla installation")
    ap.add_argument("--out", help="write the report here")
    ap.add_argument("--check", metavar="REPORT", help="compare with this report")
    args = ap.parse_args(argv)
    if not args.root:
        print("RT3_HOME unset; the 1.05 baseline is not checked (skipped, no pass)")
        return 0
    try:
        report = measure(Program(args.rt3ctl, args.root, args.begun_by))
    except (Failed, OSError) as error:
        print(f"baseline failed: {error}", file=sys.stderr)
        return 2
    if args.out:
        Path(args.out).write_text(json.dumps(report, indent=1, sort_keys=True, ensure_ascii=False) + "\n", encoding="utf-8")
    if args.check:
        held = json.loads(Path(args.check).read_text(encoding="utf-8"))
        found = list(differences(held, report))
        for line in found:
            print(f"baseline drift: {line}", file=sys.stderr)
        if found:
            return 1
        whose = f" for games begun by {args.begun_by}" if args.begun_by else ""
        print(f"the 1.05 baseline holds{whose}; {len(report['save_backed'])} save-backed cases were NOT run")
    elif not args.out:
        print(json.dumps(report, indent=1, sort_keys=True, ensure_ascii=False))
    return 0


if __name__ == "__main__":
    sys.exit(main())

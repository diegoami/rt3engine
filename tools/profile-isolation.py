#!/usr/bin/env python3
"""Vanilla 1.05 before and after games of each 1.06 profile (#459).

With all three installations named at once, runs: the 1.05 baseline with no
profile named, the baseline's two games under `community-106`, the baseline
again, the two games under `community-106-full`, and the baseline again. Then:

- each of the three baselines must equal the frozen one;
- no file of an installation may be other than before (every file is hashed);
- no game may change a file of another, name another's profile, or hold a path;
- nothing may be written outside the games' own folders.

The two games of each profile are also held against vanilla's, which shows the
first month in which the data and the rules of 1.06 make a difference.

    cargo build --release -p rt3ctl
    python3 tools/profile-isolation.py --out docs/evidence/profile-isolation-v1.json

The roots are RT3_HOME, RT3_HOME_106 and RT3_HOME_106_FULL, and only read. With
one missing nothing is run and nothing is claimed. Exit 1 is a difference, 2 a
command that failed.
"""
import argparse
import concurrent.futures
import hashlib
import importlib.util
import json
import os
import subprocess
import sys
import tempfile
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
SPEC = importlib.util.spec_from_file_location("profile_baseline", REPO / "tools/profile-baseline.py")
baseline = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(baseline)

SCHEMA = "profile-isolation/v1"
FROZEN = REPO / "docs/evidence/profile-baseline-105-v1.json"
VARIABLES = {"vanilla-105": "RT3_HOME", "community-106": "RT3_HOME_106", "community-106-full": "RT3_HOME_106_FULL"}
GAMES = (("west", baseline.GO_WEST), ("isles", baseline.BRITISH_ISLES))


class Program(baseline.Program):
    """`rt3ctl` with all three roots named and a home folder of its own."""

    def __init__(self, path, roots, home, profile=None):
        super().__init__(path, roots["vanilla-105"])
        self.roots, self.home, self.profile = roots, home, profile

    def run(self, *args, root=None):
        env = {k: v for k, v in os.environ.items() if not k.startswith(("RT3_", "XDG_"))}
        env.update({VARIABLES[profile]: str(path) for profile, path in self.roots.items()})
        env.update(HOME=str(self.home), APPDATA=str(self.home))
        if root:
            env["RT3_HOME"] = str(root)
        named = ["--profile", self.profile] if self.profile else []
        return subprocess.run([self.path, *map(str, args), *named], env=env, cwd=self.home,
                              capture_output=True, text=True)


def digest(path):
    with open(path, "rb") as file:
        return hashlib.file_digest(file, "sha256").hexdigest()


def tree(folder):
    """Every file under a folder, by its name there, with its digest."""
    files = sorted(p for p in Path(folder).rglob("*") if p.is_file())
    with concurrent.futures.ThreadPoolExecutor(4) as pool:
        return dict(zip((p.relative_to(folder).as_posix() for p in files), pool.map(digest, files)))


def changed(before, after):
    return sorted(name for name in before.keys() | after.keys() if before.get(name) != after.get(name))


def strangers(folder, own, private):
    """Files of a game that name a profile not its own, or a private path."""
    found = []
    for path in sorted(p for p in Path(folder).rglob("*") if p.is_file()):
        text = path.read_text(encoding="utf-8", errors="replace")
        for word in [f'"{one}"' for one in VARIABLES if one != own] + [str(p) for p in private]:
            if word in text:
                found.append(path.relative_to(folder).as_posix())
                break
    return found


def first_difference(ours, theirs, but=()):
    """Where a game's states part from another's: after which order or month.
    What `but` names is not looked at."""
    for part in ("orders", "month_ends"):
        for place, (a, b) in enumerate(zip(ours[part], theirs[part])):
            keys = sorted(k for k in a.keys() | b.keys() if k not in but and a.get(k) != b.get(k))
            if keys:
                return {"at": f"{part}[{place}]", "keys": keys}
    return None


def measure(path, roots, work, frozen):
    home, games = work / "home", work / "games"
    home.mkdir()
    games.mkdir()
    faults, steps, played = [], [], {}
    installed = {profile: tree(root) for profile, root in roots.items()}
    for profile in (None, "community-106", None, "community-106-full", None):
        program = Program(path, roots, home, profile)
        kept = tree(games)
        if profile is None:
            drift = list(baseline.differences(frozen, baseline.measure(program)))
            faults += [f"the 1.05 baseline: {line}" for line in drift]
            steps.append({"step": "the 1.05 baseline, no profile named", "equal_to_frozen": not drift})
        own = profile or "vanilla-105"
        if own not in played:
            folder = games / own
            folder.mkdir()
            played[own] = [baseline.game(program, folder, tag, spec) for tag, spec in GAMES]
            faults += [f"{own}: {name} names another profile or a path"
                       for name in strangers(folder, profile, [*roots.values(), work])]
            if profile:
                steps.append({"step": f"two games under {profile}", "equal_to_frozen": None})
        now = tree(games)
        faults += [f"{own} changed {name}" for name in changed(kept, now) if name in kept]
        faults += [f"{own} wrote {name} in the home folder" for name in tree(home)]
    files = {}
    for profile, root in roots.items():
        moved = changed(installed[profile], tree(root))
        faults += [f"{profile}: {name} is not as before" for name in moved]
        text = "".join(f"{name}\0{value}\n" for name, value in sorted(installed[profile].items()))
        files[profile] = {"files": len(installed[profile]), "sha256": baseline.sha256(text.encode()),
                          "unchanged": not moved}
    vanilla = played["vanilla-105"]
    return faults, {
        "schema": SCHEMA,
        "producer": "tools/profile-isolation.py",
        "steps": steps,
        "installations": files,
        "outputs_kept_apart": not any("changed" in f or "names another" in f or "home" in f for f in faults),
        "games": {
            profile: [{"map": game["map"], "costs": game["costs"],
                       "rules_of_1_06": game["boot"].get("community"),
                       "checkpoint_version": game["checkpoint"]["session_version"],
                       "resumed_equals_played": game["resumed_equals_played"],
                       "first_other_state_than_vanilla": first_difference(game, base),
                       "first_other_money_or_outcome": first_difference(game, base, ("state_sha256",))}
                      for game, base in zip(played[profile], vanilla)]
            for profile in played
        },
        "faults": faults,
    }


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("--rt3ctl", default=str(REPO / "target/release/rt3ctl"), help="the program to run")
    ap.add_argument("--out", help="write the report here")
    args = ap.parse_args(argv)
    missing = [name for name in VARIABLES.values() if not os.environ.get(name)]
    if missing:
        print(f"{', '.join(missing)} unset; the isolation of the profiles is not checked (skipped, no pass)")
        return 0
    roots = {profile: Path(os.environ[name]).resolve() for profile, name in VARIABLES.items()}
    try:
        with tempfile.TemporaryDirectory(prefix="rt3-isolation-") as temp:
            frozen = json.loads(FROZEN.read_text(encoding="utf-8"))
            faults, report = measure(Path(args.rt3ctl).resolve(), roots, Path(temp), frozen)
    except (baseline.Failed, OSError) as error:
        print(f"isolation failed: {error}", file=sys.stderr)
        return 2
    if args.out:
        Path(args.out).write_text(json.dumps(report, indent=1, ensure_ascii=False) + "\n", encoding="utf-8")
    for fault in faults:
        print(fault, file=sys.stderr)
    if not faults:
        print("vanilla 1.05 is the frozen baseline before, between and after the 1.06 games; "
              "the installations are unchanged")
    return 1 if faults else 0


if __name__ == "__main__":
    sys.exit(main())

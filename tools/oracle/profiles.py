#!/usr/bin/env python3
"""Research selection (#449): which installation a research run uses, and
where it works.

Which profile there is, where its root is and whether its content is what was
recorded are **not decided here**: they are asked of the engine's resolver
(`rt3_kit::profile`, #452, through its example `resolve_profile`), so the
research tools and the product cannot disagree. This module adds what a
research run needs beside that:

- `RT3_HOME_105`, the research tools' own name for the vanilla root, stands
  for the product's `RT3_HOME` when it is set (`docs/compatibility-profiles.md`).
- An installation the resolver marks `altered` is refused: a research run
  takes its evidence from a recorded installation. `--allow-altered` runs on
  one anyway, and the log says so.
- A selected installation is staged into a working directory of its own — a
  real copy of what the game ships, no hard link and no link of any kind —
  with a Wine prefix, a configuration folder, a saves folder and an output
  folder beside it. The installation itself is only read.
- Every run writes a log: the profile, the rules revision, the content
  fingerprint, the executable's digest, where the root came from, whether
  the installation still read the same after the run, and whether the driver
  stopped the game or the game ended by itself.

    python3 tools/oracle/profiles.py --profile community-106-full stage.txt

A research run is silent: the prefix's audio drivers are turned off before
the boot, unless `RT3_AUDIO` is `on`. `RT3_WINEDEBUG` raises Wine's debug
level for a traced run.

A refusal never falls back to another profile or variable. The resolver finds
the first root that is named and stops there, empty variables counting as
unset; a community profile reads no other's variable.
"""
import argparse
import dataclasses
import datetime
import hashlib
import importlib.util
import json
import os
import shlex
import shutil
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = HERE.parent.parent
SCHEMA = "research-run/v1"
PROFILES = ("vanilla-105", "community-106", "community-106-full")
# The research tools' name for the vanilla root; the product reads `RT3_HOME`.
RESEARCH_VARIABLE = "RT3_HOME_105"
# The resolver as a command. `RT3_PROFILE_RESOLVER` names another.
RESOLVER = "cargo run -q -p rt3-kit --example resolve_profile --"
FOLDERS = ("game", "prefix", "config", "out", "saves", "runs")


class Refused(Exception):
    """The selection cannot be made. The message says why, and the way out."""


@dataclasses.dataclass(frozen=True)
class Selection:
    profile: str
    root: Path                 # this machine's: never written to a log
    root_from: str             # "--path", or the name of a variable
    rules: str
    fingerprint: str           # of scheme rt3-content/v1
    content: str               # "recorded" or "altered"
    altered: str
    executable: str            # "recorded", "unrecorded" or "absent"
    executable_rules: str
    executable_sha256: str

    def identity(self):
        """What the log records. No path: a path is this machine's."""
        return {name: getattr(self, name) for name in (
            "profile", "root_from", "rules", "fingerprint", "content", "altered",
            "executable", "executable_rules", "executable_sha256")}


def ask(profile, path, env, resolver):
    """One question to the resolver, answered in one JSON object. A refusal
    is the resolver's own message."""
    command = shlex.split(resolver) + ["--profile", profile, "--json"]
    if path is not None:
        command += ["--path", str(path)]
    try:
        run = subprocess.run(command, env=env, cwd=str(REPO), capture_output=True, text=True)
    except OSError as exc:
        raise Refused(f"the resolver could not be run ({exc.strerror}: {command[0]}). "
                      "Build the workspace, or name the command in RT3_PROFILE_RESOLVER") from exc
    line = (run.stdout.strip().splitlines() or [""])[-1]
    try:
        answer = json.loads(line) if line.startswith("{") else None
    except ValueError:
        answer = None
    if answer is None:
        raise Refused(run.stderr.strip() or f"the resolver said nothing and exited {run.returncode}")
    if "refused" in answer:
        raise Refused(answer["refused"])
    if run.returncode != 0:
        raise Refused(run.stderr.strip() or f"the resolver exited {run.returncode}")
    return answer


def resolve(profile, root=None, env=None, allow_altered=False, resolver=None):
    """The selection for `profile`: one installation the resolver has
    checked. Refuses with the resolver's reason or this module's own."""
    env = dict(os.environ if env is None else env)
    resolver = resolver or RESOLVER
    mapped = profile == "vanilla-105" and bool(env.get(RESEARCH_VARIABLE))
    if mapped:
        env["RT3_HOME"] = env[RESEARCH_VARIABLE]
    answer = ask(profile, root, env, resolver)
    found = root
    root_from = answer["root_from"]
    if found is None:
        if root_from not in env:
            raise Refused(f"the resolver found the root by {root_from!r}, which is not a variable "
                          "this launcher can read: pass --root")
        found = Path(env[root_from])
        if mapped and root_from == "RT3_HOME":
            root_from = RESEARCH_VARIABLE       # the research tools' own name
    selection = Selection(profile, found, root_from, answer["rules"], answer["fingerprint"],
                          answer["content"], answer["altered"], answer["executable"],
                          answer["executable_rules"], answer["executable_sha256"])
    if selection.content != "recorded" and not allow_altered:
        raise Refused(
            f"an altered {profile} installation ({selection.altered}): recorded for no profile. "
            "A research run takes its evidence from a recorded installation; pass --allow-altered "
            "to run on it anyway, which its log then says")
    return selection


def sha256_file(path):
    digest = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            digest.update(chunk)
    return digest.hexdigest()


def reads_as(selection, folder, env=None, resolver=None):
    """Whether `folder` resolves to the selection's content: the same
    fingerprint, and the same executable where there is one."""
    try:
        answer = ask(selection.profile, folder, dict(os.environ if env is None else env),
                     resolver or RESOLVER)
    except Refused:
        return False
    if answer["fingerprint"] != selection.fingerprint:
        return False
    if selection.executable_sha256:
        try:
            return sha256_file(Path(folder) / "RT3.exe") == selection.executable_sha256
        except OSError:
            return False
    return answer["executable"] == selection.executable


@dataclasses.dataclass(frozen=True)
class Place:
    """Where one profile works: its copy of the game, and what belongs to a run."""
    profile: str
    base: Path

    def __post_init__(self):
        object.__setattr__(self, "base", Path(self.base))

    @property
    def game(self):
        return self.base / "game"

    @property
    def prefix(self):
        return self.base / "wine"

    @property
    def config(self):
        return self.base / "config"

    @property
    def out(self):
        return self.base / "out"

    @property
    def saves(self):
        return self.base / "saves"

    @property
    def runs(self):
        return self.base / "runs"

    def record(self):
        return self.base / "staged.json"

    def folders(self):
        return [getattr(self, name) for name in FOLDERS if name != "game"]


def audit():
    """The installation audit's classification, as this repository defines it."""
    spec = importlib.util.spec_from_file_location("install_audit", HERE.parent / "install-audit.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def staging_record(selection):
    return {"profile": selection.profile, "fingerprint": selection.fingerprint,
            "executable_sha256": selection.executable_sha256}


def stage(selection, place, env=None, resolver=None):
    """Copies the selected installation into `place`, or keeps the copy that
    is already there while it still reads as this installation. Returns
    `{"staged": "copied" | "kept", "verified": True}`. The installation is
    only read; the copy is real: every file its own, no hard link, no symlink."""
    for folder in place.folders():
        folder.mkdir(parents=True, exist_ok=True)
    held = place.record()
    if place.game.is_dir() and held.is_file():
        try:
            before = json.loads(held.read_text(encoding="utf-8"))
        except ValueError:
            before = None
        # Kept only when the record names this installation and the copy
        # still reads as it: a record built from the copy would always agree
        # with itself.
        if before == staging_record(selection) and reads_as(selection, place.game, env, resolver):
            return {"staged": "kept", "verified": True}
    if place.game.exists():
        shutil.rmtree(place.game)
    root = str(selection.root)
    classify = audit().classify

    def beside_the_game(directory, names):
        """What the copy leaves out: the user's files and this project's own
        programs, by the audit's rules. Folders are kept, so the game finds
        its `Saved Games` and the rest where it expects them."""
        return [name for name in names
                if not os.path.isdir(os.path.join(directory, name))
                and classify(os.path.relpath(os.path.join(directory, name), root).replace(os.sep, "/"))
                in ("user-generated", "project-tooling")]

    shutil.copytree(root, place.game, symlinks=False, copy_function=shutil.copy2, ignore=beside_the_game)
    for name in ("Saved Games", "Screenshots"):
        (place.game / name).mkdir(exist_ok=True)
    if not reads_as(selection, place.game, env, resolver):
        shutil.rmtree(place.game, ignore_errors=True)
        raise Refused(f"the copy of {selection.profile} does not read as its installation; it was removed")
    held.write_text(json.dumps(staging_record(selection), indent=1, sort_keys=True) + "\n", encoding="utf-8")
    return {"staged": "copied", "verified": True}


def unchanged(selection, env=None, resolver=None):
    """Whether the installation still reads as it was selected."""
    return reads_as(selection, selection.root, env, resolver)


def write_run_log(place, record):
    stamp = datetime.datetime.now(datetime.UTC).strftime("%Y%m%dT%H%M%SZ")
    path = place.runs / f"{stamp}-{os.getpid()}.json"
    path.write_text(json.dumps(record, indent=1, sort_keys=True) + "\n", encoding="utf-8")
    return path


def sound_on(env=None):
    """Whether a research run makes sound. It does not, unless `RT3_AUDIO` is
    `on`: the game's music and films have no part in a measurement."""
    return (os.environ if env is None else env).get("RT3_AUDIO", "off").lower() == "on"


def silence(prefix, wine, env=None):
    """Turns the prefix's audio drivers off, so nothing a run plays leaves
    the machine. Writes only in the prefix, which is the profile's own."""
    if wine is None:
        return "no wine found: nothing to silence"
    run = subprocess.run([wine, "reg", "add", "HKCU\\Software\\Wine\\Drivers", "/v", "Audio", "/d", "", "/f"],
                         env=dict(os.environ if env is None else env, WINEPREFIX=str(prefix), WINEDEBUG="-all"),
                         capture_output=True, text=True)
    if run.returncode:
        raise Refused(f"the prefix's audio could not be turned off: {run.stderr.strip()[-200:]}")
    return "silent"


def wine_binary(env=None):
    """The Wine loader: `WINE` if set, else the first of the usual names."""
    env = os.environ if env is None else env
    if env.get("WINE"):
        return env["WINE"]
    for name in ("wine", "wine64"):
        if shutil.which(name):
            return name
    return None


USAGE = "drive.py <stage-file> [--profile PROFILE [--root ROOT] [--work DIR] [--allow-altered] [--plan-only]]"


def prepare(argv, env=None):
    """What the driver is to run on, from its arguments. `None` when no
    profile was asked for: the driver then runs as it always did (the 1.05
    route, unqualified). With `--plan-only` nothing is booted: the selection
    and its staging are made and the plan is printed. Refuses with exit 2."""
    ap = argparse.ArgumentParser(prog="drive.py", usage=USAGE, add_help=False)
    ap.add_argument("stage", nargs="?")
    ap.add_argument("--profile")
    ap.add_argument("--root")
    ap.add_argument("--work", default=str(REPO / "review-tmp" / "oracle"))
    ap.add_argument("--allow-altered", action="store_true")
    ap.add_argument("--plan-only", action="store_true")
    try:
        args = ap.parse_args(argv)
    except SystemExit:
        print(f"usage: {USAGE}", file=sys.stderr)
        raise SystemExit(2)
    if args.profile is None:
        if args.root or args.plan_only or args.allow_altered:
            print("refused: --root, --allow-altered and --plan-only say which installation to use; "
                  "give --profile too", file=sys.stderr)
            raise SystemExit(2)
        if args.stage is None:
            print(f"usage: {USAGE}", file=sys.stderr)
            raise SystemExit(2)
        return None      # the unqualified route: the driver runs as it always did
    if args.stage is None and not args.plan_only:
        print(f"refused: a run needs its stage file; usage: {USAGE}", file=sys.stderr)
        raise SystemExit(2)
    work = Path(os.path.abspath(args.work))      # Wine takes no prefix by a relative path
    env = dict(os.environ if env is None else env)
    resolver = env.get("RT3_PROFILE_RESOLVER") or RESOLVER
    try:
        selection = resolve(args.profile, args.root, env, args.allow_altered, resolver)
        place = Place(args.profile, work / args.profile)
        staged = stage(selection, place, env, resolver)
    except Refused as refused:
        print(f"refused: {refused}", file=sys.stderr)
        raise SystemExit(2)
    return {
        "schema": SCHEMA,
        "stage_file": os.path.basename(args.stage) if args.stage else None,
        "plan_only": args.plan_only,
        **selection.identity(),
        "staged": staged,
        # The folders by name: a log says what a run used, never where on
        # this machine it lies.
        "work": list(FOLDERS),
        "wine": wine_binary(env),
        "_work": {name: str(getattr(place, name)) for name in FOLDERS},
        "_place": place,
        "_selection": selection,
        "_env": env,
        "_resolver": resolver,
        "_stage": args.stage,
        "_work_base": str(work),
    }


def finish(plan, exit_code, stopped_by_driver=False, failed=None, observations=()):
    """After the run: is the installation as it was, and the log written.
    The log says too whether the driver stopped the game — at `end`, or
    after a condition that did not come true, which `failed` names — as
    against the game ending by itself, and what `observe` saw on the way."""
    selection, place = plan["_selection"], plan["_place"]
    same = unchanged(selection, plan["_env"], plan["_resolver"])
    record = {key: value for key, value in plan.items() if not key.startswith("_")}
    record.pop("plan_only", None)
    record.update({"exit_code": exit_code, "installation_unchanged": same,
                   "stopped_by_driver": stopped_by_driver, "failed": failed,
                   "observations": list(observations),
                   "finished": datetime.datetime.now(datetime.UTC).strftime("%Y-%m-%dT%H:%M:%SZ")})
    path = write_run_log(place, record)
    print(f"run log: {path}  installation unchanged: {same}")
    return path


def self_check(argv=None):
    """`profiles.py --profile P [--root R] [--work W]`: select and stage, print the plan."""
    try:
        plan = prepare(argv)
    except SystemExit as held:
        return held.code
    if plan is None:
        print("usage: profiles.py --profile PROFILE [--root ROOT] [--work DIR]", file=sys.stderr)
        return 2
    print(json.dumps({k: v for k, v in plan.items() if not k.startswith("_")}, indent=1, sort_keys=True))
    print(f"work directory: {plan['_work_base']}", file=sys.stderr)
    return 0


if __name__ == "__main__":
    sys.exit(self_check(sys.argv[1:]))

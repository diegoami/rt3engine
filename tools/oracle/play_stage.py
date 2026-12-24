#!/usr/bin/env python3
"""Plays a kept stage file in the original from one save, and saves the game (#454).

    python3 tools/oracle/play_stage.py <profile> <start.gms> <stage file> <name> [--work DIR] [--keep DIR]

The stage files are under tools/oracle/stages/, one for each case; `{name}` in
one is the save's name. `new` in place of the start plays a stage file that begins its own
scenario from the main menu, and `editor` one that saves a map as `{name}` in the
map editor: what is kept is then `<name>.gmp`. This adds what is the same for all: *Load Scenario* with
the start as the only save there, the wait for the game's own panel, and at the end the
quick save, moved to `<keep>/<name>.gms` with a sidecar `<name>.json` beside it: its
digest, what it was made from and by, and what the run's log says. The driver
(tools/oracle/drive.py) stages the copy, takes the lock and ends the run at a
condition that does not come true. Exits as it does; 2 when nothing could be run.
"""
import argparse
import datetime
import hashlib
import json
import re
import shutil
import struct
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import profiles

LOAD = ("settle 240", "click 400 238", "settle 30", "click 400 356", "settle 30", "shot {name}-list",
        "click 470 452", "waitfor 197 552 cdb567 90")
SAVE = ("key shift+F7", "waitfile 60 Saved Games/Quicksave.gms", "keep Saved Games/Quicksave.gms {name}", "end")
MAP = ("waitfile 60 maps/{name}.gmp", "keep maps/{name}.gmp {name}", "end")
WITHOUT = {"new": "a new scenario", "editor": "the map editor"}


def lines(stage, name, start=""):
    """The whole run: loading, or the main menu alone; the kept stages; the save or map."""
    kept = [line for line in stage.splitlines()]
    if any(line.split()[:1] == ["end"] for line in kept):
        raise ValueError("a kept stage file does not end the run: the save comes after it")
    return [line.replace("{name}", name) for line in (*(LOAD[:1] if start in WITHOUT else LOAD), *kept, *(MAP if start == "editor" else SAVE))]


def digest(path):
    return hashlib.sha256(Path(path).read_bytes()).hexdigest()


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("profile", choices=profiles.PROFILES)
    ap.add_argument("start", type=Path)
    ap.add_argument("stage", type=Path)
    ap.add_argument("name")
    ap.add_argument("--work", type=Path, default=profiles.REPO / "review-tmp" / "oracle")
    ap.add_argument("--keep", type=Path, default=profiles.REPO / "review-tmp" / "saves")
    args = ap.parse_args(argv)
    place = profiles.Place(args.profile, args.work.absolute() / args.profile)
    begin = str(args.start)
    ending = ".gmp" if begin == "editor" else ".gms"
    kept, sidecar = args.keep / f"{args.name}{ending}", args.keep / f"{args.name}.json"
    try:
        if not re.fullmatch(r"[A-Za-z0-9_-]+", args.name):
            raise ValueError("a save's name is letters, digits, - and _")
        for taken in (kept, sidecar, place.saves / f"{args.name}{ending}", place.game / "maps" / f"{args.name}.gmp"):
            if taken.exists():
                raise ValueError(f"{taken.name} is already there: another name")
        run = lines(args.stage.read_text(encoding="utf-8"), args.name, begin)
        start = WITHOUT[begin] if begin in WITHOUT else {"name": args.start.name, "sha256": digest(args.start)}
    except (ValueError, OSError) as exc:
        print(f"refused: {exc}", file=sys.stderr)
        return 2
    drive = [sys.executable, str(HERE / "drive.py"), "--profile", args.profile, "--work", str(args.work)]
    staged = subprocess.run([*drive, "--plan-only"], stdout=subprocess.DEVNULL)
    if staged.returncode:
        return staged.returncode
    folder = place.game / "Saved Games"
    if any(folder.iterdir()):
        print("refused: the staged copy holds saves: the start has to be the only one in the game's list", file=sys.stderr)
        return 2
    script = place.config / f"{args.name}.txt"
    script.write_text("\n".join(run) + "\n", encoding="utf-8")
    copy = folder / "start.gms"
    if begin not in WITHOUT:
        shutil.copyfile(args.start, copy)
    try:
        status = subprocess.run([*drive, str(script)]).returncode
    finally:
        copy.unlink(missing_ok=True)
    made = place.saves / f"{args.name}{ending}"
    if status or not made.is_file():
        print(f"nothing kept: the driver ended with {status}", file=sys.stderr)
        return status or 2
    log = json.loads(sorted(place.runs.glob("*.json"))[-1].read_text(encoding="utf-8"))
    args.keep.mkdir(parents=True, exist_ok=True)
    shutil.move(made, kept)
    held = kept.read_bytes()
    sidecar.write_text(json.dumps({
        "file": kept.name, "bytes": len(held), "sha256": hashlib.sha256(held).hexdigest(),
        "version_word": struct.unpack_from("<I", held)[0],
        "made": datetime.datetime.now(datetime.UTC).strftime("%Y-%m-%dT%H:%M:%SZ"),
        "by": "tools/oracle/play_stage.py", "stage_file": args.stage.name, "stage_sha256": digest(args.stage), "start": start,
        **{key: log[key] for key in ("profile", "rules", "fingerprint", "executable_sha256", "installation_unchanged", "observations")},
    }, indent=1) + "\n", encoding="utf-8")
    print(f"{kept.name}: {len(held)} bytes, version word {struct.unpack_from('<I', held)[0]}")
    return 0


if __name__ == "__main__":
    sys.exit(main())

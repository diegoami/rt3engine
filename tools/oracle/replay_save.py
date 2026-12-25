#!/usr/bin/env python3
"""Loads one save in the original, in a working copy of its own, and saves
again at the start and at each of the next month boundaries (#437).

    python3 tools/oracle/replay_save.py <save> --work DIR [--months 2] [--profile vanilla-105] [--watch [--last]] [--speed N] [--lean]

DIR must be new: a run shares nothing with another, neither the copy of the
game nor the Wine prefix. No order is given to the game. It is the driver
(tools/oracle/drive.py) on one stage file, so the capture lock, the staging,
the silence and the run log are its; nothing waits for this machine's clock.

- *Load Scenario* holds the one save, and it is the one chosen.
- The save opens paused; it is saved again before the clock has moved
  (`start`), so what a save round trip alone changes is known.
- At speed 3 to the last day of the month, then at speed 1, the slowest, over
  the boundary, and paused as soon as the game's clock shows the new month:
  within its first quarter of a day, the step the game's own clock works in.
- Each save is the game's quick save, which asks nothing, moved away.
- With `--watch` the last day of each month and the first of the next are watched
  from outside, and then four days of the freight grid, at the slowest speed; the
  save at the boundary is then not made, since the game does not stop there
  (docs/evidence/clock-and-order-v1.md). `--last` lets all boundaries but the last
  pass unwatched and unsaved: for a year's end.
- As a year begins the game opens its ledger and stands. A boundary that is not
  watched is then saved after the ledger has been closed.
- `--speed` is the speed up to each month's last day, 3 unless said. `--lean` takes
  the staged game and the prefix away again after the run; what it wrote stays.

Writes DIR/<profile>/replay.json: what went in, the stages, what the driver
saw and what came out. It states no comparison: baseline.py does. Exits as
the driver does: 0, or 3 where a condition did not come true; 2 when the run
could not be made at all.
"""
import argparse
import hashlib
import json
import os
import shutil
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import profiles
import save_state

SCHEMA = "original-replay/v1"
QUICKSAVE = "Saved Games/Quicksave.gms"
PASSING, FAST, SLOW = 5, 3, 1
# What a run takes on the disk, measured: 1.9 GB of game and 1.3 GB of prefix, and some to spare.
ROOM = 5 << 30


def day(minutes):
    return save_state.date_of(minutes)[:10]


def boundaries(minutes, months):
    """The minute counters of the next month beginnings after a date."""
    first = minutes // save_state.MONTH + 1
    return [(first + n) * save_state.MONTH for n in range(months)]


def over(number, end):
    """Watching a month's turn. As a year begins the game opens its ledger and stands
    until it is closed: the watch then ends a little after the turn, and the ledger's
    red ribbon, at 182 414, closes it."""
    if end // save_state.MONTH % 12:
        return [f"watch month-{number} {day(end + save_state.DAY)} 60"]
    return [f"watch month-{number} {day(end)} 60 3", f"shot ledger-{number}", "click 182 414", f"speed {SLOW}"]


def stages(start, ends, watched=False, last=False, fast=FAST):
    """The stage file: the save's own minute and the boundaries to stop at, or
    to watch as they pass."""
    save = [f"key shift+F7", f"waitfile 60 {QUICKSAVE}"]
    lines = ["# The main menu, still; Single Player; Load Scenario; Start",
             "settle 240", "click 400 238", "settle 30", "click 400 356", "settle 30", "shot list",
             "click 470 452", f"waitdate {day(start)} 90",
             "# The file button: the game's own panel is up",
             "waitfor 197 552 cdb567 90", "speed 0",
             "observe start", *save, f"keep {QUICKSAVE} start", "shot start"]
    for number, end in enumerate(ends, 1):
        if last and number < len(ends):
            lines += [f"# Month boundary {number}, passed", f"speed {PASSING}", f"waitdate {day(end)} 180"]
            continue
        if watched:
            lines += [f"# Month boundary {number}, watched", f"speed {FAST}",
                      f"waitdate {day(end - 2 * save_state.DAY)} 180", f"speed {SLOW}",
                      f"waitdate {day(end - save_state.DAY)} 60",
                      *over(number, end),
                      f"cells month-{number} {day(end + 5 * save_state.DAY)} 90",
                      "speed 0", f"observe after-{number}", *save, f"keep {QUICKSAVE} after-{number}"]
            continue
        ledger = [] if end // save_state.MONTH % 12 else [
            "waitfor 182 395 bc361f", f"shot ledger-{number}", "click 182 414", f"speed {SLOW}"]
        lines += [f"# Month boundary {number}", f"speed {fast}",
                  f"waitdate {day(end - save_state.DAY)} {180 if fast >= FAST else 900}", f"speed {SLOW}",
                  f"waitdate {day(end)} 60", *ledger, "speed 0",
                  f"observe month-{number}", *save, f"keep {QUICKSAVE} month-{number}", f"shot month-{number}"]
    return lines + ["end"]


def whom(fields):
    """Whom to watch: the first player and the company they chair, by number and name."""
    own = fields["players[0].company"]
    name = next(fields[f"{slot}.name"] for slot in (key[:-3] for key in fields if key.startswith("companies[") and key.endswith("].id"))
                if fields[f"{slot}.id"] == own)
    return {"company": [own, name], "player": [fields["players[0].id"], fields["players[0].name"]]}


def digest(path):
    return {"bytes": path.stat().st_size, "sha256": hashlib.sha256(path.read_bytes()).hexdigest()}


def settings(game):
    """The digests of the game's own settings, by name."""
    folder = game / "Data" / "Configuration"
    return {path.name: digest(path)["sha256"] for path in sorted(folder.glob("*.cfg"))}


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("save", type=Path)
    ap.add_argument("--work", type=Path, required=True)
    ap.add_argument("--profile", default="vanilla-105")
    ap.add_argument("--months", type=int, default=2)
    ap.add_argument("--watch", action="store_true")
    ap.add_argument("--last", action="store_true")
    ap.add_argument("--speed", type=int, choices=range(SLOW, PASSING + 1), default=FAST)
    ap.add_argument("--lean", action="store_true")
    args = ap.parse_args(argv)
    work = Path(os.path.abspath(args.work))
    try:
        if args.last and not args.watch:
            raise save_state.Unreadable("--last says which boundary to watch: give --watch too")
        if args.months < 1:
            raise save_state.Unreadable("no month boundary was asked for")
        if work.exists() and any(work.iterdir()):
            raise save_state.Unreadable("the working directory is not new: a run shares nothing with another")
        near = next(folder for folder in (work, *work.parents) if folder.exists())
        if shutil.disk_usage(near).free < ROOM:
            raise save_state.Unreadable("too little room on the disk: a run stages a copy of the game and a Wine prefix of its own")
        opened = save_state.inspect(args.save)
        start = opened["calendar"]["minutes"]
    except (save_state.Unreadable, OSError) as exc:
        print(f"refused: {exc}", file=sys.stderr)
        return 2
    drive = [sys.executable, str(HERE / "drive.py"), "--profile", args.profile, "--work", str(work)]
    staged = subprocess.run([*drive, "--plan-only"], stdout=subprocess.DEVNULL)
    if staged.returncode:
        return staged.returncode
    place = profiles.Place(args.profile, work / args.profile)
    ends = boundaries(start, args.months)
    lines = stages(start, ends, args.watch, args.last, args.speed)
    stage = place.config / "replay.txt"
    stage.write_text("\n".join(lines) + "\n", encoding="utf-8")
    if args.watch:
        (place.config / "watch.json").write_text(json.dumps(whom(save_state.read(args.save)["fields"])), encoding="utf-8")
    copy = place.game / "Saved Games" / "replay-input.gms"
    shutil.copyfile(args.save, copy)
    record = {"schema": SCHEMA, "profile": args.profile, "input": {"name": args.save.name, **digest(copy)},
              "start": {"minutes": start, "date": save_state.date_of(start)},
              "boundaries": [{"minutes": end, "date": save_state.date_of(end)} for end in ends],
              "watched": [n for n in range(1, len(ends) + 1) if args.watch and (not args.last or n == len(ends))],
              "stages": lines, "settings_before": settings(place.game)}
    status = subprocess.run([*drive, str(stage)]).returncode
    logs = sorted(place.runs.glob("*.json"))
    record.update({
        "driver_status": status, "settings_after": settings(place.game),
        "run": json.loads(logs[-1].read_text(encoding="utf-8")) if logs else None,
        "saves": {path.stem: digest(path) for path in sorted(place.saves.glob("*.gms"))}})
    (place.base / "replay.json").write_text(json.dumps(record, indent=1, sort_keys=True) + "\n", encoding="utf-8")
    if args.lean:
        for made in (place.game, place.prefix):
            shutil.rmtree(made)
    print(f"replay: driver status {status}, saves {', '.join(record['saves']) or 'none'}")
    return status


if __name__ == "__main__":
    sys.exit(main())

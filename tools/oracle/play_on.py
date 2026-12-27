#!/usr/bin/env python3
"""Plays a new game of a map, or goes on from a save, month by month with a save at each
month's or year's beginning, in the original (#494).

    python3 tools/oracle/play_on.py <profile> NAME (--map MAP | --save SAVE) --from N --to N [--yearly]
                                    [--level LEVEL] [--work DIR] [--keep DIR]

`--map` begins a new game by *New Scenario* with the setup as it opens, the default company and
the first answer to what the game asks at its start. The list shows no campaign map: a copy
with byte 0x28 cleared, that byte alone, is put into the staged game under a name that is the
first of the list, and taken away after the run (docs/evidence/campaign-flag-v1.md). Months are
counted from January of the game's first year: `--from 0 --to 12` is its first. `--save` goes
on from a save of month N.

Unlike play_stage.py this does not end at a window nobody foresaw. The driver holds the game
and is given a few lines at a time. Where the clock does not come on, the screen is looked at: a
newspaper is closed, the year's ledger is closed, a question gets its first answer, which the
game has marked. Anything else ends the run, with the picture kept. Each stop is printed with
its date. Exits 0 when every save was made.
"""
import argparse
import os
import shutil
import struct
import subprocess
import sys
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import profiles
import save_state

CAMPAIGN, OFFERED = 0x28, 0x1c   # in the head of a map file
GAP = 0.2                        # seconds between two looks at the driver's log
FIRST = "AAA {name}"             # before every shipped map in the list
QUICKSAVE = "Saved Games/Quicksave.gms"
MONTHS = 12
# Points of the window and their colours, read off frames of the original at 800 x 600.
PAPER, LEDGER, TOLERANCE = ((230, 95), "dddcd3"), ((182, 395), "bc361f"), 16
LEVELS = {"easy": 340, "normal": 405, "hard": 468, "expert": 533}       # the buttons of the setup, at y 172
CLOSE_PAPER, CLOSE_LEDGER = "click 638 104", "click 182 414"
VIEW_LEFT, EXIT, EXIT_RIGHT = 285, 445, 486
OK_LEFT, OK_RIGHT, OK_MIDDLE, OK_ROWS, OK_HEIGHT = 360, 411, 386, range(230, 470), 12


class Stopped(Exception):
    """The game cannot go on; the message says why."""


def cleared(data):
    """A campaign map as a single scenario: the flag cleared and nothing else."""
    if data[CAMPAIGN] not in (0, 1):
        raise Stopped("no map with a campaign flag")
    return data[:CAMPAIGN] + b"\0" + data[CAMPAIGN + 1:]


def begun(data, new):
    """The year a new game of a map begins in, which its head has for the setup, or the one a
    save's game began in."""
    return struct.unpack_from("<H", data, OFFERED if new else save_state.SCENARIO + 5)[0]


def beginning(name, level=None):
    """The stage lines of a new game of the first map of the list, up to its first minute; a level
    is clicked where one is asked for, and else stays as the setup opens, on *Normal*."""
    chosen = [f"click {LEVELS[level]} 172", "settle 30", f"shot {name}-level"] if level else []
    return ["settle 240", "click 400 238", "settle 30", "click 400 294", "settle 30", "click 266 131", "settle 30", "hold 387 235", "settle 30", f"shot {name}-map",
            "click 466 500", "settle 30", f"shot {name}-setup", *chosen, "click 404 446", "waitfor 387 466 dbc063 180", f"shot {name}-briefing", "click 384 456", "wait 4",
            "dblclick 545 443", "waitfor 347 444 d5b85a", "click 326 458", "wait 4", f"shot {name}-begun"]


def loading(name):
    """The stage lines that load the only save of the list."""
    return ["settle 240", "click 400 238", "settle 30", "click 400 356", "settle 30", f"shot {name}-list", "click 470 452", "waitfor 197 552 cdb567 90", "speed 0"]


def window(colour):
    """What stands over the map: `paper`, `ledger`, `(question, y)` with the height of its OK, or None.
    `colour` gives the mean colour about a point."""
    def near(point, wanted):
        return all(abs(have - want) <= TOLERANCE for have, want in zip(colour(*point), bytes.fromhex(wanted)))
    if near(*PAPER):
        return "paper"
    def gold(x, y):
        red, green, blue = colour(x, y)
        return red > 165 and green > 135 and blue < 130 and red - blue > 70
    rows = []                                           # of two windows, one over the other, the upper one's buttons
    for y in OK_ROWS:
        if gold(OK_LEFT, y) and gold(OK_RIGHT, y):
            rows.append(y)
        elif len(rows) >= OK_HEIGHT:
            break
        else:
            rows = []
    if len(rows) >= OK_HEIGHT:                          # before the ledger: a question opens over it
        middle = (rows[0] + rows[-1]) // 2
        # An industry seen for the first time: *View It* and *Exit*, side by side where one OK is.
        beside = all(sum(gold(x, y) for y in rows) >= OK_HEIGHT for x in (VIEW_LEFT, EXIT_RIGHT))
        return ("notice" if beside else "question", middle)
    return "ledger" if near(*LEDGER) else None


def answer(seen):
    """The line that sends a window away, None for one that is not known."""
    if seen == "paper":
        return CLOSE_PAPER
    if seen == "ledger":
        return CLOSE_LEDGER
    if not seen:
        return None
    return f"click {EXIT if seen[0] == 'notice' else OK_MIDDLE} {seen[1]}"


def day(year, month, number):
    """The date of a day in the month so many months after a year's January."""
    return f"{year + month // MONTHS}-{month % MONTHS + 1:02}-{number:02}"


class Held:
    """A game that the driver holds: lines are given to it as files and its log is read."""

    def __init__(self, place, log, name):
        self.box, self.out, self.log, self.name, self.count = place.out / "rt3-rc", place.out, log, name, 0

    def ask(self, lines, limit):
        """Has lines run; whether all were, and what the driver said."""
        self.count += 1
        tag, before = f"{self.name}-asked-{self.count}", self.log.stat().st_size
        self.box.mkdir(parents=True, exist_ok=True)
        part = self.out / f"{tag}.part"
        part.write_text("\n".join([*lines, f"shot {tag}"]) + "\n", encoding="utf-8")
        os.replace(part, self.box / f"{time.time_ns()}-{tag}")
        end = time.monotonic() + limit
        while time.monotonic() < end:
            with open(self.log, encoding="utf-8", errors="replace") as log:
                log.seek(before)
                said = log.read()
            told = said.split("\n")
            if f"shot {tag}" in told:
                return True, said
            if any(line.startswith("failed: ") and f"-{tag} is not run" in line for line in told):
                return False, said
            if any(line.startswith(("game exited", "run log")) for line in told):
                raise Stopped("the game is gone")
            time.sleep(GAP)
        raise Stopped(f"the driver did not answer: {lines}")

    def look(self, tag):
        import drive                                    # reads the pixels of a frame
        self.ask([f"shot {tag}"], 60)
        capture = (self.out / f"shot-{tag}.xwd").read_bytes()
        return window(lambda x, y: drive.mean_colour(capture, x, y))

    def until(self, date, limit, speed, then=()):
        for turn in range(12):
            done, said = self.ask([f"speed {speed}", f"waitdate {date} {limit}", *then], limit + 60)
            if done:
                return
            seen = self.look(f"{self.name}-stop-{date}-{turn}")
            line = answer(seen)
            print(f"stopped before {date}: {seen or 'a window that is not known'}", flush=True)
            if line is None:
                raise Stopped(f"see shot-{self.name}-stop-{date}-{turn}.xwd")
            self.ask([line, "wait 2"], 60)
        raise Stopped(f"{date} was not reached")

    def clear(self, tag):
        """Sends away what stands over the map: under a window the game does not save."""
        for _ in range(6):
            line = answer(self.look(f"{self.name}-{tag}-over"))
            if line is None:
                return
            self.ask([line, "wait 4"], 60)

    def save(self, tag):
        done, said = self.ask(["speed 0", "key shift+F7", f"waitfile 60 {QUICKSAVE}", f"keep {QUICKSAVE} {self.name}-{tag}", f"observe {tag}"], 150)
        if not done:
            raise Stopped(f"no save {tag}: {said.strip().splitlines()[-1]}")
        print(f"saved {tag}", flush=True)


def play(held, year, first, last, yearly):
    """From one month's beginning to another's."""
    if first == 0:
        held.clear("first")                             # the question and the papers of the first minute
        held.save("start")
    for month in range(first + 1, last + 1):
        held.until(day(year, month - 1, 28), 90, 3)
        held.until(day(year, month, 1), 60, 1, ["speed 0"])
        if not yearly or month % MONTHS == 0:
            held.clear(f"month-{month}")
            held.save(f"month-{month}")


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("profile", choices=profiles.PROFILES)
    ap.add_argument("name")
    what = ap.add_mutually_exclusive_group(required=True)
    what.add_argument("--map", type=Path)
    what.add_argument("--save", type=Path)
    ap.add_argument("--from", dest="first", type=int, required=True)
    ap.add_argument("--to", dest="last", type=int, required=True)
    ap.add_argument("--yearly", action="store_true")
    ap.add_argument("--level", choices=LEVELS, help="of a new game; as the setup opens if not given")
    ap.add_argument("--work", type=Path, default=profiles.REPO / "review-tmp" / "oracle")
    ap.add_argument("--keep", type=Path, default=profiles.REPO / "review-tmp" / "games")
    args = ap.parse_args(argv)
    place, keep = profiles.Place(args.profile, args.work.absolute() / args.profile), args.keep / args.name
    drive_ = [sys.executable, "-u", str(HERE / "drive.py"), "--profile", args.profile, "--work", str(args.work)]
    try:
        if not args.name.replace("-", "").isalnum() or args.last <= args.first or (args.first == 0) != bool(args.map) or (args.level and not args.map):
            raise Stopped("a name of letters and digits, months in order, and a new game from month 0 or a save from a later one")
        if keep.exists() and any(keep.iterdir()):
            raise Stopped(f"{args.name} has been played: another name")
        staged = subprocess.run([*drive_, "--plan-only"], stdout=subprocess.DEVNULL)
        if staged.returncode:
            return staged.returncode
        saves = place.game / "Saved Games"
        if any(saves.iterdir()):
            raise Stopped("the staged copy holds saves: move them away")
    except (Stopped, OSError) as exc:
        print(f"refused: {exc}", file=sys.stderr)
        return 2
    if args.map:
        put, lines = place.game / "maps" / f"{FIRST.format(name=args.name)}.gmp", beginning(args.name, args.level)
        put.write_bytes(cleared(args.map.read_bytes()))
    else:
        put, lines = saves / "start.gms", loading(args.name)
        shutil.copyfile(args.save, put)
    stage, log = place.config / f"{args.name}.txt", place.out / f"{args.name}.log"
    stage.write_text("\n".join(lines) + "\n", encoding="utf-8")
    status, year = 1, begun((args.map or args.save).read_bytes(), bool(args.map))
    with open(log, "w", encoding="utf-8") as out:
        driver = subprocess.Popen([*drive_, str(stage)], stdout=out, stderr=subprocess.STDOUT)
    held = Held(place, log, args.name)
    try:
        while "holding capture" not in log.read_text(encoding="utf-8", errors="replace"):
            if driver.poll() is not None:
                raise Stopped("the game did not begin: see its log")
            time.sleep(1)
        play(held, year, args.first, args.last, args.yearly)
        status = 0
    except Stopped as exc:
        print(f"stopped: {exc}", file=sys.stderr)
    finally:
        if driver.poll() is None:
            held.box.mkdir(parents=True, exist_ok=True)
            (held.box / f"{time.time_ns()}-end").write_text("end\n", encoding="utf-8")
        driver.wait()
        put.unlink(missing_ok=True)
        for path in saves.iterdir():                    # there was none before: the game's own of this run
            path.unlink()
        keep.mkdir(parents=True, exist_ok=True)
        for path in sorted(place.saves.glob(f"{args.name}-*.gms")):
            shutil.move(path, keep / path.name[len(args.name) + 1:])
    print(f"{args.name}: {len(list(keep.iterdir()))} saves in {keep.name}")
    return status


if __name__ == "__main__":
    sys.exit(main())

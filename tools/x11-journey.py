#!/usr/bin/env python3
"""Replays a rehearsed journey (P5, #349; #412) in the real rt3play program on a
virtual X display: several processes, real pointer events, no key. The plan says
which: Go West!, interrupted before the purchase and won, or the opening years of
Eastern Canada.

    RT3_REHEARSAL=PLANS cargo test -p rt3play --test rehearsal
    python3 tools/x11-journey.py --bin target/release \\
        --plan PLANS/costs-800x600 --out OUT [--scale 2] [--wine]

Each process starts at the launcher. After every click the window's title is
read, and while the clock has not run the window's pixels are compared with
the picture the test drew: they say what was lettered and drawn, whatever the
title says. A game must be opened with exactly what it was closed with. Whatever
the plan asks for, the record must hold all that belongs to its kind
(tools/journey_proof.py). Go West!: closed once with three orders and no medal
before the train is bought, a medal before the last process starts, and the
same game and medal in that one. OUT/record.json holds what was seen.

Once the clock runs, the day is the machine's and no picture is the test's. News
that comes then is read when the program says that it is open ("shows: news 3:
newspaper"), at the pixel the plan names; a question the plan does not wait for
fails the run. What the program then says is open is compared with the plan.

Needs RT3_HOME, Xvfb, python-xlib and Pillow; --wine
runs rt3play.exe and rt3ctl.exe under Wine. The captures show the
installation's art: keep them private. This is no Windows acceptance: that
is tools/windows-smoke.ps1, which replays the same plan.
"""

import argparse
import json
import os
import pathlib
import re
import subprocess
import sys
import time

from PIL import Image
from Xlib import X, display, error
from Xlib.ext import xtest

from journey_proof import (GO_WEST, MONTHS, interrupted_before_the_purchase,
                           not_all_of, ordered, shown, unequal_pixels)

# How many pixels of a picture may differ from the test's.
TOLERANCE = 0


def held(line):
    """What a line of the program says it holds, or None."""
    found = re.search(r"tick (\d+) orders (\d+) digest ([0-9a-f]{64})", line)
    return found and {
        "tick": int(found[1]), "orders": int(found[2]), "digest": found[3]
    }


class Screen:
    """The program's window on the display."""

    def __init__(self, env, size, scale):
        self.env, self.size, self.scale = env, size, scale
        self.display = display.Display(env["DISPLAY"])
        self.window = None

    def named(self, window):
        """The window titled by the program, under this one."""
        try:
            name = window.get_full_text_property(
                self.display.intern_atom("_NET_WM_NAME")
            ) or window.get_wm_name()
            if isinstance(name, bytes):
                name = name.decode("utf-8", "replace")
            if name and name.lower().startswith("rt3"):
                return window, name
            for child in window.query_tree().children:
                found = self.named(child)
                if found:
                    return found
        except error.BadWindow:
            pass
        return None

    def title(self):
        found = self.named(self.display.screen().root)
        if not found:
            return None
        self.window = found[0]
        return found[1]

    def origin(self):
        self.title()
        at = self.window.translate_coords(self.display.screen().root, 0, 0)
        return -at.x, -at.y

    def click(self, x, y):
        left, top = self.origin()
        at = (left + int(x * self.scale), top + int(y * self.scale))
        xtest.fake_input(self.display, X.MotionNotify, x=at[0], y=at[1])
        for kind in (X.ButtonPress, X.ButtonRelease):
            self.display.sync()
            time.sleep(0.12)
            xtest.fake_input(self.display, kind, 1)
        self.display.sync()

    def picture(self):
        """The window's pixels, one for each of the frame's."""
        left, top = self.origin()
        w, h = (n * self.scale for n in self.size)
        root = self.display.screen().root
        got = root.get_image(left, top, w, h, X.ZPixmap, 0xFFFFFFFF)
        part = Image.frombytes("RGB", (w, h), got.data, "raw", "BGRX")
        return part.resize(self.size, Image.NEAREST) if self.scale > 1 else part


def differing(one, other, box=None):
    """How many pixels of two pictures differ, in a box [x, y, w, h]."""
    if box:
        x, y, w, h = box
        one, other = (p.crop((x, y, x + w, y + h)) for p in (one, other))
    if one.size != other.size:
        return one.size[0] * one.size[1]
    return unequal_pixels(one.convert("RGB").tobytes(), other.convert("RGB").tobytes())


def wrong_pixels(after, expected, step):
    """How many differ from the test's, but for the lines in the world's corner, which
    fade by the clock on the wall."""
    fades = differing(after, expected, step["fades"]) if "fades" in step else 0
    return differing(after, expected) - fades


def looked_at(screen, expected, step, seconds=8):
    """The window's picture and how many pixels are wrong in it: as soon as none is, or
    after so long, for a slow machine needs its time to lay a long line."""
    end = time.time() + seconds
    while True:
        after = screen.picture()
        wrong = wrong_pixels(after, expected, step)
        if wrong <= TOLERANCE or time.time() > end:
            return after, wrong
        time.sleep(0.3)


def until(what, seconds, check):
    """Waits for `check` to give something, or says what did not come."""
    end = time.time() + seconds
    while time.time() < end:
        found = check()
        if found:
            return found
        time.sleep(0.25)
    raise SystemExit(f"FAIL {what}: not within {seconds} s")


def month_of(title):
    found = re.search(rf"({'|'.join(MONTHS)}) (\d{{4}})", title or "")
    return int(found[2]) * 12 + MONTHS.index(found[1]) + 1 if found else 0


def date_of(title):
    month = month_of(title)
    return f"{MONTHS[(month - 1) % 12]} {(month - 1) // 12}" if month else "no date"


def main():
    parser = argparse.ArgumentParser(
        description=__doc__, formatter_class=argparse.RawTextHelpFormatter
    )
    for name in ("bin", "plan", "out"):
        parser.add_argument(f"--{name}", required=True, type=pathlib.Path)
    parser.add_argument("--scale", type=int, default=1)
    parser.add_argument("--display", default=":97", help="a free X display")
    parser.add_argument("--wine", action="store_true")
    options = parser.parse_args()
    binaries, plan_dir = options.bin.resolve(), options.plan.resolve()
    plan = json.loads((plan_dir / "plan.json").read_text())
    kind = plan["kind"]
    size = tuple(int(n) for n in plan["size"].split("x"))
    out = options.out.resolve()
    saves = out / "saves"
    if saves.exists() and any(saves.iterdir()):
        raise SystemExit(f"{saves} holds games already; name a new --out")
    saves.mkdir(parents=True, exist_ok=True)

    def program(name):
        if options.wine:
            return ["wine", str(binaries / f"{name}.exe")]
        return [str(binaries / name)]

    def native(path):
        return "Z:" + str(path).replace("/", "\\") if options.wine else str(path)

    # Wine fails on a very large environment, so it is given a small one.
    kept = os.environ if not options.wine else {
        key: os.environ[key]
        for key in ("PATH", "HOME", "WINEPREFIX") if key in os.environ
    }
    env = {**kept, "DISPLAY": options.display, "RT3_SAVES": native(saves),
           "RT3_HOME": native(pathlib.Path(os.environ["RT3_HOME"]).resolve())}
    if options.wine:
        env["WINEDEBUG"] = "-all"
    room = [n * options.scale + 200 for n in size]
    server = subprocess.Popen(
        ["Xvfb", options.display, "-screen", "0", f"{room[0]}x{room[1]}x24"],
        stderr=subprocess.DEVNULL,
    )
    failures, processes = [], []

    def check(good, words):
        print(("ok   " if good else "FAIL ") + words, flush=True)
        if not good:
            failures.append(words)

    try:
        time.sleep(1)
        parts = list(dict.fromkeys(step["part"] for step in plan["steps"]))
        # Whether the clock ran in an earlier process.
        late = False
        for number, part in enumerate(parts, 1):
            said = open(out / f"{part}.txt", "w+")
            running = subprocess.Popen(
                program("rt3play")
                + ["--size", plan["size"], "--scale", str(options.scale)],
                env=env, stdout=said, stderr=subprocess.STDOUT,
            )
            screen = Screen(env, size, options.scale)

            def lines():
                return (out / f"{part}.txt").read_text(errors="replace")

            def states():
                """What stood open over the world, one after another."""
                states = map(shown, lines().splitlines())
                return [state for state in states if state is not None]

            def news():
                """The number and kind of the piece of news that is open now."""
                now = [line for line in lines().splitlines()
                       if line.startswith("shows: ")][-1:]
                return re.search(r"\bnews (\d+): (\w+)", now[0]) if now else None

            def read(at, wanted=None):
                """Reads the news that is open, if any: closes it, and waits until
                it is closed. True at a question that is waited for."""
                one = news()
                if one is None:
                    return False
                if one[2] == "question":
                    if wanted == "question":
                        return True
                    raise SystemExit(f"FAIL {name}: a question the plan has no answer to")
                screen.picture().save(out / f"{index:02}-{part}-news-{one[1]}.png")
                screen.click(*at)
                until(f"{name}: news {one[1]} is read", 10,
                      lambda: (news() or [0])[0] != one[0])
                print(f"     {name}: read news {one[1]}, a {one[2]}, at "
                      f"{date_of(screen.title())}", flush=True)
                return False

            def play_on(step):
                """Lets the clock run to the step's month or question, and reads what
                comes. The train must be seen to move with no sheet in between."""
                seen, moved, end = None, 0, time.time() + 900
                while time.time() < end:
                    month = month_of(screen.title())
                    asked = read(step["read"], step.get("wait"))
                    if not moved and news() is None:
                        now = screen.picture()
                        # News that came meanwhile may be in the picture.
                        if news() is None:
                            seen = seen or now
                            moved = differing(seen, now, step["moves"])
                    if "wait" in step:
                        if asked:
                            return moved
                        if month > step["until"]:
                            raise SystemExit(f"FAIL {name}: no {step['wait']} came")
                    elif month > step["until"] and moved and news() is None:
                        return moved
                    time.sleep(0.2)
                raise SystemExit(f"FAIL {name}: not within 900 s")

            def pause(step):
                """Pauses, reading first what news stands before it."""
                for _ in range(20):
                    read(step["read"])
                    if (screen.title() or "").startswith("rt3play — Paused"):
                        if news() is None:
                            return
                    else:
                        screen.click(step["x"], step["y"])
                    time.sleep(0.6)
                raise SystemExit(f"FAIL {name}: it does not pause")

            until("the launcher", 60, lambda: "launcher:" in lines())
            until("the window", 30, screen.title)
            time.sleep(1.5)
            ran, outcome, begun = late, "pending", False
            for index, step in enumerate(plan["steps"], 1):
                if step["part"] != part:
                    continue
                name = f"{part}: {step['name']}"
                if step.get("launcher"):
                    screen.click(step["x"], step["y"])
                    time.sleep(0.6)
                    if step["name"] == "quit":
                        continue
                    expected = Image.open(plan_dir / step["frame"]).convert("RGB")
                    after, wrong = looked_at(screen, expected, step)
                    after.save(out / f"{index:02}-{part}-{step['name']}.png")
                    check(wrong <= TOLERANCE,
                          f"{name}: {wrong} pixels differ from the test's")
                    continue
                if "read" in step and "until" in step:
                    moved = play_on(step)
                    ran = True
                    came = f", and the {step['wait']} came" if "wait" in step else ""
                    check(moved > 0, f"{name}: {moved} pixels of the train's part of "
                          f"the map moved{came}, {date_of(screen.title())}")
                    continue
                if "until" in step:
                    before = screen.picture()
                    # The month after, so that the whole month has passed.
                    until(name, 900,
                          lambda: month_of(screen.title()) > step["until"])
                    ran = True
                    # The month may have passed already: then it moves next.
                    moved = until(f"{name}, on the map", 30, lambda: differing(
                        before, screen.picture(), step["moves"]))
                    check(moved > 0, f"{name}: {moved} pixels of the map moved")
                    continue
                ran = ran or "frame" not in step
                before = screen.picture()
                if step.get("pauses"):
                    pause(step)
                else:
                    screen.click(step["x"], step["y"])
                if step["name"] == "quit":
                    continue
                if not begun:
                    begun = True
                    until(name, 60, lambda: "opened " in lines())
                    time.sleep(1.0)
                # A plan's step rests until words that stand for a moment are gone.
                time.sleep(0.6 + step.get("rest", 0))
                if not ran:
                    expected = Image.open(plan_dir / step["frame"]).convert("RGB")
                    after, wrong = looked_at(screen, expected, step)
                title = screen.title() or ""
                outcome = re.search(r"outcome: ([^|]*)", title)
                outcome = outcome[1].strip() if outcome else "?"
                # How long the clock ran is the machine's, so is the date.
                wanted = step["outcome"]
                if ran:
                    wanted = wanted.split(" in ")[0]
                good = f"| {step['orders']} order(s) |" in title + " |" and (
                    outcome.startswith(wanted))
                words = f"{name}: {step['orders']} orders, {outcome}"
                if "open" in step:
                    wanted = shown("shows: " + (", ".join(step["open"]) or "nothing"))
                    # News of the day may have come over it while the clock runs.
                    now = states()[-1]
                    if "frame" not in step and not step.get("pauses") and (
                            "file menu" not in now):
                        now, wanted = [
                            [one for one in open_ if not one.startswith("news: ")]
                            for open_ in (now, wanted)]
                    good = good and now == wanted
                    words += f", open: {', '.join(now) or 'nothing'}"
                if ran:
                    after = screen.picture()
                after.save(out / f"{index:02}-{part}-{step['name']}.png")
                if ran:
                    changed = differing(before, after)
                    words += f"; {changed} pixels changed"
                else:
                    good = good and wrong <= TOLERANCE
                    words += f"; {wrong} pixels differ from the test's"
                check(good, words)
            late = ran
            code = running.wait(timeout=60)
            held_lines = [held(line) for line in lines().splitlines()]
            opened, closed = [h for h in held_lines if h][:1], [
                h for h in held_lines if h][-1:]
            check(code == 0, f"{part}: the process ended with {code}")
            game = max(saves.glob("*.json"), key=lambda p: p.stat().st_mtime)
            again = subprocess.run(
                program("rt3ctl")
                + ["sim", "session", "resume", "--json", "--checkpoint",
                   native(game), "--log",
                   native(game.with_suffix(".orders.jsonl"))],
                env=env, capture_output=True, text=True, check=True,
            )
            state = json.loads(again.stdout.strip().splitlines()[-1])
            log = game.with_suffix(".orders.jsonl").read_text().splitlines()
            log = ordered(json.loads(line) for line in log)
            processes.append({
                "part": part, "opened": opened[0], "closed": closed[0],
                "outcome": outcome, "date": state.get("date"),
                "game": game.stem, "shown": states(),
                "ordered": log[opened[0]["orders"]:],
                "replayed": state["state_sha256"],
                "replayed_outcome": state.get("outcome"),
            })
            check(processes[-1]["replayed"] == closed[0]["digest"],
                  f"{part}: rt3ctl replays the digest it was closed with")
        for one, other in zip(processes, processes[1:]):
            check(one["closed"] == other["opened"],
                  f"{other['part']}: opened with what {one['part']} closed with")
        if kind == GO_WEST:
            why = interrupted_before_the_purchase(processes)
            check(why is None, "interrupted before the purchase"
                  + (f": {why}" if why else ""))
            # The older proof, a restart after the medal only, must not pass.
            check(interrupted_before_the_purchase(processes[1:]) is not None,
                  "a restart after the medal alone is no interruption")
        why = not_all_of(kind, processes)
        check(why is None, {
            GO_WEST: "three processes, a medal, and the same game and medal in the last",
        }.get(kind, f"all that belongs to {kind}") + (f": {why}" if why else ""))
        check(not_all_of(kind, processes[:-1]) is not None,
              "the journey without its last start is not the whole")
    except SystemExit as stop:
        failures.append(str(stop))
        raise
    finally:
        server.terminate()
        record = {"plan": plan_dir.name, "kind": kind, "scale": options.scale,
                  "wine": options.wine, "processes": processes,
                  "failures": failures}
        (out / "record.json").write_text(json.dumps(record, indent=2) + "\n")
    print(f"{len(failures)} check(s) failed" if failures else "all checks passed")
    sys.exit(1 if failures else 0)


if __name__ == "__main__":
    main()

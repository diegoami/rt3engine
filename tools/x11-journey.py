#!/usr/bin/env python3
"""Replays the interrupted Go West! journey (P5, #349) in the real rt3play
program on a virtual X display: three processes, real pointer events, no key.

    RT3_REHEARSAL=PLANS cargo test -p rt3play --test rehearsal
    python3 tools/x11-journey.py --bin target/release \\
        --plan PLANS/costs-800x600 --out OUT [--scale 2] [--wine]

Each process starts at the launcher. After every click the window's title is
read, and while the clock has not run the window's pixels are compared with
the picture the test drew: they say what was lettered and drawn, whatever the
title says. A game must be opened with exactly what it was closed with, and
must have been closed once with three orders and no medal before the train is
bought. OUT/record.json holds what was seen.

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

from PIL import Image, ImageChops
from Xlib import X, display, error
from Xlib.ext import xtest

MONTHS = ("January February March April May June July August September "
          "October November December").split()
# How many pixels of a picture may differ from the test's.
TOLERANCE = 0


def held(line):
    """What a line of the program says it holds, or None."""
    found = re.search(r"tick (\d+) orders (\d+) digest ([0-9a-f]{64})", line)
    return found and {
        "tick": int(found[1]), "orders": int(found[2]), "digest": found[3]
    }


def interrupted_before_the_purchase(processes):
    """Why the record shows no interruption before the purchase, or None."""
    for one, other in zip(processes, processes[1:]):
        if one["closed"]["orders"] == 3 and other["closed"]["orders"] > 4:
            if one["outcome"] != "pending":
                return f"the outcome was {one['outcome']} already"
            if one["closed"] != other["opened"]:
                return "the game was not opened with what it was closed with"
            return None
    return "no process was closed with three orders and followed by the purchase"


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
    changed = ImageChops.difference(one, other).convert("L").point(
        lambda value: 255 if value else 0
    )
    return changed.histogram()[255]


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

            until("the launcher", 60, lambda: "launcher:" in lines())
            until("the window", 30, screen.title)
            time.sleep(1.5)
            ran, outcome = False, "pending"
            for index, step in enumerate(plan["steps"], 1):
                if step["part"] != part:
                    continue
                name = f"{part}: {step['name']}"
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
                screen.click(step["x"], step["y"])
                if step["name"] == "quit":
                    continue
                if step is next(s for s in plan["steps"] if s["part"] == part):
                    until(name, 60, lambda: "opened " in lines())
                    time.sleep(1.0)
                time.sleep(0.6)
                title = screen.title() or ""
                outcome = re.search(r"outcome: ([^|]*)", title)
                outcome = outcome[1].strip() if outcome else "?"
                # How long the clock ran is the machine's, so is the date.
                wanted = step["outcome"]
                if ran or number == len(parts):
                    wanted = wanted.split(" in ")[0]
                good = f"| {step['orders']} order(s) |" in title + " |" and (
                    outcome.startswith(wanted))
                words = f"{name}: {step['orders']} orders, {outcome}"
                after = screen.picture()
                after.save(out / f"{index:02}-{part}-{step['name']}.png")
                if ran or number == len(parts):
                    changed = differing(before, after)
                    words += f"; {changed} pixels changed"
                else:
                    expected = Image.open(plan_dir / step["frame"]).convert("RGB")
                    wrong = differing(after, expected)
                    good = good and wrong <= TOLERANCE
                    words += f"; {wrong} pixels differ from the test's"
                check(good, words)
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
            processes.append({
                "part": part, "opened": opened[0], "closed": closed[0],
                "outcome": outcome, "date": state.get("date"),
                "replayed": state["state_sha256"],
            })
            check(processes[-1]["replayed"] == closed[0]["digest"],
                  f"{part}: rt3ctl replays the digest it was closed with")
        for one, other in zip(processes, processes[1:]):
            check(one["closed"] == other["opened"],
                  f"{other['part']}: opened with what {one['part']} closed with")
        why = interrupted_before_the_purchase(processes)
        check(why is None, "interrupted before the purchase"
              + (f": {why}" if why else ""))
        # The older proof, a restart after the medal only, must not pass.
        check(interrupted_before_the_purchase(processes[1:]) is not None,
              "a restart after the medal alone is no interruption")
    finally:
        server.terminate()
        record = {"plan": plan_dir.name, "scale": options.scale,
                  "wine": options.wine, "processes": processes,
                  "failures": failures}
        (out / "record.json").write_text(json.dumps(record, indent=2) + "\n")
    print(f"{len(failures)} check(s) failed" if failures else "all checks passed")
    sys.exit(1 if failures else 0)


if __name__ == "__main__":
    main()

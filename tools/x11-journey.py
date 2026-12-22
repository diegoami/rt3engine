#!/usr/bin/env python3
"""Drives the real rt3play program through the mouse journey on a virtual
X display: real processes, real pointer events, no key.

    RT3_JOURNEY_CLICKS=DIR cargo test -p rt3play --test mouse_journey
    python3 tools/x11-journey.py --bin target/release --clicks DIR --out OUT

It makes a fresh Go West! pair, opens the window, clicks what the test
clicked up to Quit, waits for the process to end, starts another on the same
pair and clicks the rest. Then `rt3ctl sim session resume` says what the pair
holds. Needs RT3_HOME, Xvfb, ImageMagick's `import` and python-xlib. The
captures show the installation's art: keep them private. This is no Windows
acceptance.
"""

import argparse
import json
import os
import pathlib
import subprocess
import time

from Xlib import X, display
from Xlib.ext import xtest

NUMBER = ":97"


def click(screen, x, y, hold=0.12, between=0.6):
    """One click at a person's pace: Route holds the window for some tenths of
    a second, and a press and release inside that time are not seen."""
    xtest.fake_input(screen, X.MotionNotify, x=int(x), y=int(y))
    screen.sync()
    time.sleep(hold)
    xtest.fake_input(screen, X.ButtonPress, 1)
    screen.sync()
    time.sleep(hold)
    xtest.fake_input(screen, X.ButtonRelease, 1)
    screen.sync()
    time.sleep(between)


def capture(env, path):
    subprocess.run(["import", "-window", "root", str(path)], env=env, check=True)


def main():
    parser = argparse.ArgumentParser()
    for name in ("bin", "clicks", "out"):
        parser.add_argument(f"--{name}", required=True, type=pathlib.Path)
    options = parser.parse_args()
    binaries = options.bin.resolve()
    out = options.out.resolve()
    out.mkdir(parents=True, exist_ok=True)
    pair = [out / "session.json", out / "orders.jsonl"]
    for path in pair:
        path.unlink(missing_ok=True)
    files = ["--checkpoint", str(pair[0]), "--log", str(pair[1])]
    subprocess.run(
        [binaries / "rt3ctl", "sim", "session", "init", *files]
        + ["--map", "Go West!", "--months", "400", "--seed", "7"],
        check=True,
        stdout=subprocess.DEVNULL,
    )
    server = subprocess.Popen(
        ["Xvfb", NUMBER, "-screen", "0", "800x600x24"], stderr=subprocess.DEVNULL
    )
    env = {**os.environ, "DISPLAY": NUMBER}
    try:
        time.sleep(1)
        screen = display.Display(NUMBER)
        for part in ("before-purchase", "after-resume"):
            points = [
                [float(value) for value in line.split()]
                for line in (options.clicks / f"{part}.txt").read_text().splitlines()
            ]
            window = subprocess.Popen([binaries / "rt3play", *files], env=env)
            time.sleep(5)
            capture(env, out / f"{part}-0-opened.png")
            for index, (x, y) in enumerate(points):
                # Let the train run before the clock is paused again.
                if part == "after-resume" and index == len(points) - 5:
                    time.sleep(10)
                if index >= len(points) - 2:
                    capture(env, out / f"{part}-{index}.png")
                click(screen, x, y)
            code = window.wait(timeout=20)
            held = subprocess.run(
                [binaries / "rt3ctl", "sim", "session", "resume", *files, "--json"],
                check=True,
                capture_output=True,
                text=True,
            )
            state = json.loads(held.stdout.strip().splitlines()[-1])
            kept = {key: state.get(key) for key in ("orders", "tick", "outcome", "date")}
            print(f"{part}: process ended with {code}; the pair holds {kept}")
    finally:
        server.terminate()


if __name__ == "__main__":
    main()

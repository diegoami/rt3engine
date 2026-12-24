#!/usr/bin/env python3
"""Tests of tools/clock-compare.py (#439) on made-up runs and a made-up engine:
the month's turn a tick off, the grid a quarter off, a checkpoint that goes on
otherwise. No game file, nothing boots."""

import contextlib
import importlib.util
import io
import json
import os
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

HERE = os.path.dirname(os.path.abspath(__file__))
spec = importlib.util.spec_from_file_location("clock_compare", os.path.join(HERE, "clock-compare.py"))
clock = importlib.util.module_from_spec(spec)
spec.loader.exec_module(clock)
import watch

OPENING = clock.save_state.minutes_of(1829, 1, 1) // 360
CELLS = 1024


def ticks(turn=30, paid=30, last=62):
    """The engine's ticks, its date moving at one tick and its money at another."""
    return [{"tick": tick, "year": 1829, "month": 1 + (tick >= turn) + (tick >= 2 * turn), "quarters": tick * 112 // 30,
             **{name: float((tick >= paid) + (tick >= 2 * paid)) for name in clock.MONEY}} for tick in range(last + 1)]


class Turn(unittest.TestCase):
    def test_the_date_and_the_money_move_at_one_tick(self):
        turns = clock.turns_of_the_month(ticks())
        self.assertEqual([(turn["tick"], turn["date_moves"], turn["changed"]) for turn in turns],
                         [(30, True, list(clock.MONEY)), (60, True, list(clock.MONEY))])

    def test_a_tick_off_is_two_changes_each_half(self):
        turns = clock.turns_of_the_month(ticks(paid=31, last=45))
        self.assertEqual([(turn["tick"], turn["date_moves"], bool(turn["changed"])) for turn in turns], [(30, True, False), (31, False, True)])


class Cells(unittest.TestCase):
    def setUp(self):
        table = watch.turns()
        self.due = lambda quarter: sorted(watch.due(OPENING + quarter, CELLS, table))
        self.grid = {"cells": CELLS, "quarters": [[OPENING + quarter, self.due(quarter)] for quarter in (112, 113, 115)]}

    def engine(self, off=0):
        return {"cells": CELLS, "quarters": [[quarter, self.due(quarter + off)] for quarter in range(111, 117)]}

    def test_the_same_quarter_is_the_same_set(self):
        found = clock.compare_cells([self.grid], self.engine(), OPENING)
        self.assertEqual([one["in_one_alone"] for one in found], [0, 0, 0])
        self.assertEqual({one["shared_with_a_quarter_beside"] for one in found}, {0}, "the quarters beside would have told")
        self.assertEqual(found[0]["quarter"], "1829-02-01 00:00")
        self.assertGreater(found[0]["original"], 0)

    def test_a_quarter_or_a_day_off_is_another_set(self):
        for off in (-1, 1, 4, -4):
            self.assertTrue(all(one["in_one_alone"] for one in clock.compare_cells([self.grid], self.engine(off), OPENING)), off)

    def test_another_grid_is_not_compared(self):
        with self.assertRaises(clock.Incomplete):
            clock.compare_cells([{**self.grid, "cells": 4}], self.engine(), OPENING)


class Checkpoint(unittest.TestCase):
    def digests(self, forgets):
        """An engine whose state is its steps; one that forgets begins anew when it is opened."""
        held = {}

        def run(_, *args):
            file = args[args.index("--checkpoint") + 1]
            if "init" in args:
                held[file] = [0, ""]
            if "step" in args:
                count = args[args.index("--ticks") + 1]
                held[file] = [held[file][0] + count, f"{held[file][1] if forgets else ''}{count if forgets else held[file][0] + count}"]
            return json.dumps({"tick": held[file][0], "state_sha256": held[file][1]})
        with tempfile.TemporaryDirectory() as tmp, mock.patch.object(clock, "run", run), \
                mock.patch.object(clock.fidelity, "SCRATCH", Path(tmp)):
            return clock.checkpoints("root", "map", [])

    def test_a_game_that_goes_on_alike_and_one_that_does_not(self):
        self.assertEqual((self.digests(False)["alike"], len(self.digests(False)["digests"])), (True, 4))
        self.assertFalse(self.digests(True)["alike"])

    def test_a_game_that_stopped_short_is_no_checkpoint(self):
        said = json.dumps({"tick": clock.TICKS - 1, "state_sha256": "x"})
        with tempfile.TemporaryDirectory() as tmp, mock.patch.object(clock, "run", lambda *_: said), \
                mock.patch.object(clock.fidelity, "SCRATCH", Path(tmp)), self.assertRaises(clock.Incomplete):
            clock.checkpoints("root", "map", [])


class Whole(unittest.TestCase):
    def test_what_is_missing_is_not_compared(self):
        with tempfile.TemporaryDirectory() as tmp:
            for name in ("q", "t1"):
                (Path(tmp) / name / "vanilla-105").mkdir(parents=True)
            measured = {"reasons": [], "runs": {}, "rules": {}}
            with mock.patch.object(clock.order, "derive", lambda _: measured):
                out = clock.derive(tmp, "q.gms", "t.gms", "home")
            self.assertEqual((out["status"], out["reasons"]), ("incomplete", ["one run of the quiet save and two of the other are needed"]))
            out = clock.derive(tmp, "q.gms", "t.gms", "home")
            self.assertIn("q: no readable replay.json", out["reasons"])
            said = io.StringIO()
            with contextlib.redirect_stdout(said), contextlib.redirect_stderr(said):
                self.assertEqual(clock.main(["--runs", tmp, "--quiet", "q", "--track", "t", "--home", "h"]), 1)

    def test_an_engine_that_refuses_says_why(self):
        with self.assertRaises(clock.Incomplete) as held:
            clock.run([sys.executable, "-c", "import sys; sys.exit('no such map')"])
        self.assertIn("no such map", str(held.exception))


if __name__ == "__main__":
    unittest.main()

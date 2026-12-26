#!/usr/bin/env python3
"""Tests of tools/one-way.py on made-up courses. No game file."""

import contextlib
import importlib.util
import io
import json
import tempfile
import unittest
from pathlib import Path
from unittest import mock

HERE = Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("one_way", HERE / "one-way.py")
ow = importlib.util.module_from_spec(spec)
spec.loader.exec_module(ow)


def drive(way, braking, gain=0.53, each=360, left=8064):
    """A train's speeds every so many minutes: it gains evenly and brakes over the last units of its way."""
    rows, at, speed, began, minute = [(left - 200, 0.0)], 0.0, 0.0, None, left
    while at < way:
        if way - at <= braking:
            began = began or speed
            speed = max(began * (way - at) / braking, 1.0)
        else:
            speed += gain / ow.DAY
        at += speed * ow.UNITS
        minute += 1
        if (minute - left) % each == 0:
            rows.append((minute, speed))
    return [*rows, (minute + each, 0.0)], minute


class Course(unittest.TestCase):
    def test_a_drive_is_read_back(self):
        for braking in (99.9, 166.5):
            with self.subTest(braking=braking):
                rows, stood = drive(900, braking)
                found = ow.course(rows)
                self.assertAlmostEqual(found["braking_way"], braking, delta=braking * 0.02)
                self.assertAlmostEqual(found["way_before_braking"], 900 - braking, delta=5)
                self.assertAlmostEqual(found["gained_a_day"], 0.53, delta=0.001)
                self.assertAlmostEqual(found["left"], 8064, delta=5)
                self.assertTrue(found["stood"][0] <= stood <= found["stood"][1])

    def test_no_whole_way(self):
        rows, _ = drive(900, 99.9)
        for part in (rows[1:], rows[:-1], [(0, 0.0), (1, 0.0)], rows[:3] + rows[-1:]):
            with self.subTest(moments=len(part)), self.assertRaises(ow.Unfit):
                ow.course(part)


class Rule(unittest.TestCase):
    def test_the_measures(self):
        """A mile an hour is 1/400 of a cell of 92 units in an hour; three pieces of 33.3 units, at 12 mph, fall by a constant part of the speed and are crept at the end."""
        self.assertAlmostEqual(ow.UNITS * 60 * 400, 92)
        self.assertAlmostEqual(3 * ow.PIECE, 99.9)
        self.assertAlmostEqual(ow.braking(12.0, 99.9), 99.9 / (12 * ow.UNITS) * (ow.math.log(12) + 1), delta=5)

    def test_the_braking_takes_as_long_as_the_drive_did(self):
        rows, stood = drive(900, 99.9)
        found = ow.course(rows)
        self.assertAlmostEqual(ow.braking(found["peak"], 99.9), stood - found["braked"], delta=60)

    def test_a_stretch_at_full_pace(self):
        minutes, speed = ow.later(12.0, 0.0, 12 * ow.UNITS * 99.5)
        self.assertEqual((minutes, speed), (100, 12.0))
        self.assertAlmostEqual(ow.later(12.0, 1.44, 46)[1], 12.0 + 0.001 * ow.later(12.0, 1.44, 46)[0], places=6)

    def test_three_pieces_are_sooner_than_five(self):
        rows, _ = drive(900, 166.5)
        tick = 1344
        points = [{"minute": 0, "train": {"moved": 0.0, "dwelling": True}}, {"minute": tick, "train": {"moved": 0.0, "dwelling": True}}]
        for minute, speed in drive(900, 166.5, each=tick, left=2 * tick)[0][1:-1]:
            points.append({"minute": minute, "train": {"moved": speed * ow.UNITS * tick, "dwelling": False}})
        points += [{"minute": points[-1]["minute"] + tick, "train": {"moved": 1.0, "dwelling": True}}]
        out = ow.told({"r": {**ow.course(rows), "pieces": 27}}, {"points": points})
        self.assertAlmostEqual(out["engine"]["braking_way"], 166.5, delta=6)
        self.assertTrue(3500 < out["rule"]["sooner_by"] < 4300, out["rule"])
        self.assertEqual(out["on_the_way"]["engine"][0] - out["on_the_way"]["engine_with_three"][0], out["rule"]["sooner_by"])


class Command(unittest.TestCase):
    def test_an_artifact_that_differs(self):
        with tempfile.TemporaryDirectory() as tmp, contextlib.redirect_stderr(io.StringIO()):
            trace, out = Path(tmp, "t.json"), Path(tmp, "a.json")
            trace.write_text(json.dumps({}))
            ask = lambda how: ow.main([tmp, "--engine", str(trace), how, str(out)])
            with mock.patch.object(ow, "original", lambda folder: {}), mock.patch.object(ow, "told", lambda runs, trace: {"n": 1}):
                self.assertEqual([ask("--out"), ask("--check")], [0, 0])
            with mock.patch.object(ow, "original", lambda folder: {}), mock.patch.object(ow, "told", lambda runs, trace: {"n": 2}):
                self.assertEqual(ask("--check"), 1)
            self.assertEqual(ask("--check"), 2, "no saves in the folder")


if __name__ == "__main__":
    unittest.main()

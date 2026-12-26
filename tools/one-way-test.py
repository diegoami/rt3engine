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


class Told(unittest.TestCase):
    def told(self, way, braking, *runs):
        """The engine's drive over a way beside the original's runs."""
        tick, points = 1344, []
        rows = drive(way, braking, each=1344, left=2688)[0]
        for minute, speed in [(0, 0.0), (1344, 0.0), (2688, 0.0), *rows[1:-1]]:
            points.append({"minute": minute, "train": {"moved": speed * ow.UNITS * tick, "dwelling": minute < 2688}})
        points.append({"minute": points[-1]["minute"] + tick, "train": {"moved": 1.0, "dwelling": True}})
        runs = runs or (drive(900, 99.9)[0],)
        return ow.told({str(at): ow.course(run) for at, run in enumerate(runs)}, {"points": points})

    def test_the_measures(self):
        """A mile an hour is 1/400 of a cell of 92 units in an hour."""
        self.assertAlmostEqual(ow.UNITS * 60 * 400, 92)

    def test_the_time_on_the_way(self):
        self.assertEqual(self.told(900, 99.9)["result"], "holds")
        late = self.told(900, 166.5)
        self.assertEqual(late["result"], "refuted")
        self.assertAlmostEqual(late["engine"]["braking_way"], 166.5, delta=6)
        self.assertEqual(self.told(700, 99.9)["result"], "refuted", "too soon")

    def test_the_runs_narrow_one_another(self):
        one, other = drive(900, 99.9, each=360)[0], drive(900, 99.9, each=1440)[0]
        alone = ow.told({"a": ow.course(one)}, {"points": self.points()})["on_the_way"]["original"]
        both = ow.told({"a": ow.course(one), "b": ow.course(other)}, {"points": self.points()})["on_the_way"]["original"]
        self.assertTrue(alone[0] <= both[0] <= both[1] <= alone[1])
        with self.assertRaises(ow.Unfit):
            self.told(900, 99.9, one, drive(1100, 99.9)[0])

    def points(self):
        rows = drive(900, 99.9, each=1344, left=1344)[0]
        points = [{"minute": at, "train": {"moved": 0.0, "dwelling": True}} for at in (0, 1344)]
        points += [{"minute": at, "train": {"moved": speed * ow.UNITS * 1344, "dwelling": False}} for at, speed in rows[1:-1]]
        return [*points, {"minute": points[-1]["minute"] + 1344, "train": {"moved": 1.0, "dwelling": True}}]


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

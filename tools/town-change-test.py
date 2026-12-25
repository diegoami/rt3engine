#!/usr/bin/env python3
"""Tests of tools/town-change.py on made-up runs. No game file."""

import contextlib
import importlib.util
import io
import json
import os
import sys
import tempfile
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("town_change", HERE / "town-change.py")
tc = importlib.util.module_from_spec(spec)
spec.loader.exec_module(tc)

TOWNS = [{"slot": 1, "name": "Wold", "region": True, "size": 90}, {"slot": 2, "name": "Bath", "region": False, "size": 60}]
CHURCH, HOUSE, FARM = ["Church", 2, 1.0, 1.0], ["VictorianHouse03", 2, 2.0, 2.0], ["FarmDairy", 1, 9.0, 9.0]


def save(*buildings):
    return {"towns": TOWNS, "buildings": list(buildings), "density": 0.5 + len(buildings)}


class Counting(unittest.TestCase):
    def test_kinds(self):
        for name, group in (("VictorianHouse103", "House"), ("TudorHouse01", "House"), ("CommercialM01", "Commercial"),
                            ("RetailSml", "Retail"), ("FarmDairy", "FarmDairy"), ("Warehouse", "Warehouse")):
            self.assertEqual(tc.kind(name), group)

    def test_a_building_is_its_type_town_and_place(self):
        other = ["TudorHouse01", 2, 2.0, 2.0]
        self.assertEqual(tc.change([CHURCH, HOUSE], [CHURCH, HOUSE]), ([], [], 0))
        self.assertEqual(tc.change([CHURCH, HOUSE], [CHURCH, other]), ([tuple(other)], [tuple(HOUSE)], 1))
        self.assertEqual(tc.change([HOUSE], [HOUSE, HOUSE]), ([tuple(HOUSE)], [], 0), "two alike are two")
        self.assertEqual(tc.change([HOUSE], [["VictorianHouse03", 1, 2.0, 2.0]])[2], 1, "another town's is another")
        self.assertEqual(tc.change([HOUSE], [CHURCH])[2], 0)

    def test_a_run_is_counted_by_month_kind_town_and_region(self):
        run = tc.one_run([save(CHURCH), save(CHURCH, HOUSE, FARM), save(CHURCH, FARM), save(HOUSE, FARM)])
        self.assertEqual((run["came"], run["went"], run["standing"], run["swapped"]), ([2, 0, 1], [0, 1, 1], [1, 3, 2, 2], [0, 0, 0]))
        self.assertEqual(run["kinds"], {"came": {"House": 2, "FarmDairy": 1}, "went": {"House": 1, "Church": 1}})
        self.assertEqual((run["towns"]["came"], run["in_regions"]), ({"Bath": 2, "Wold": 1}, {"came": 1, "went": 0}))
        self.assertEqual((run["density"], run["sizes"]), ([1.5, 3.5, 2.5, 2.5], [60] * 4), "a region has no size to add")
        self.assertEqual(run["list"][-1], [3, "went", "Church", "Bath", 1.0, 1.0])

    def test_a_spread_keeps_every_run(self):
        self.assertEqual(tc.spread([1, 5, 3, 3, 3]), {"runs": [1, 5, 3, 3, 3], "least": 1, "median": 3, "most": 5, "mean": 3.0, "sd": 1.414})
        self.assertEqual(tc.spread([0, 9, 1, 0, 0])["median"], 0, "the middle run, not the mean")

    def test_the_interval_of_one_more_run(self):
        self.assertEqual(tc.interval([1, 5, 3, 3, 3]), [-1.3, 7.3])


class Telling(unittest.TestCase):
    def sample(self, *numbers):
        return {f"r{at}": tc.one_run([save(), save(*[HOUSE] * number)]) for at, number in enumerate(numbers)}

    def test_the_slow_runs_are_held_against_the_sample_and_not_counted_in_it(self):
        found = tc.told(self.sample(1, 5, 3, 3, 3), {"slow1": self.sample(7)["r0"]})
        self.assertEqual((found["year"]["came"]["runs"], found["year"]["net"]["mean"]), ([1, 5, 3, 3, 3], 3.0))
        self.assertTrue(found["speed"]["came"]["holds"])
        self.assertEqual(found["kinds"]["House"]["came"], {"runs": [1, 5, 3, 3, 3], "mean": 3.0})
        self.assertFalse(tc.told(self.sample(1, 5, 3, 3, 3), {"slow1": self.sample(8)["r0"]})["speed"]["came"]["holds"])
        self.assertFalse(tc.told(self.sample(11, 15, 13, 13, 13), {"slow1": self.sample(8)["r0"]})["speed"]["came"]["holds"], "too few")
        self.assertIsNone(tc.told(self.sample(1, 5, 3, 3, 3), {})["speed"]["came"]["holds"], "no slow run is no pass")

    def test_too_few_runs_or_other_months_are_refused(self):
        with self.assertRaises(tc.Unfit):
            tc.told(self.sample(1, 2, 3, 4), {})
        with self.assertRaises(tc.Unfit):
            tc.told({**self.sample(1, 2, 3, 4), "long": tc.one_run([save(), save(), save()])}, {})


class Reading(unittest.TestCase):
    def setUp(self):
        held = tempfile.TemporaryDirectory()
        self.addCleanup(held.cleanup)
        self.tmp = Path(held.name)
        self.reader = self.tmp / "reader.py"
        self.reader.write_text("import sys\nfor path in sys.argv[1:]:\n    print(open(path).read())\n")
        for at in range(5):
            self.run_of(f"r{at}")

    def run_of(self, name, status=0, sha="s", date="1829-02-01", unchanged=True, under="runs"):
        base = self.tmp / under / name / "vanilla-105"
        (base / "saves").mkdir(parents=True, exist_ok=True)
        (base / "saves" / "start.gms").write_text(json.dumps(save(CHURCH)))
        (base / "saves" / "month-1.gms").write_text(json.dumps(save(CHURCH, HOUSE)))
        (base / "replay.json").write_text(json.dumps({
            "driver_status": status, "input": {"sha256": sha}, "boundaries": [{"date": "1829-02-01 00:00"}],
            "run": {"installation_unchanged": unchanged, "observations": [{"tag": "month-1", "date": date + " 00:12"}]}}))

    def read(self, *also):
        return tc.read(self.tmp / "runs", [self.tmp / one for one in also], [sys.executable, str(self.reader)])

    def test_the_runs_are_read(self):
        self.run_of("slow1")
        found = self.read()
        self.assertEqual((found["sample"], found["slow"], found["year"]["came"]["runs"]), ([f"r{at}" for at in range(5)], ["slow1"], [1] * 5))

    def test_further_runs_are_told_by_themselves(self):
        self.run_of("t1", sha="other", under="more")
        found = self.read("more")
        self.assertEqual((len(found["sample"]), found["year"]["came"]["runs"]), (5, [1] * 5))
        self.assertEqual((found["further"]["t1"]["input_sha256"], found["further"]["t1"]["came"]), ("other", [1]))
        self.assertEqual(found["density"]["r0"], [1.5, 2.5])
        with self.assertRaises(tc.Unfit):
            self.read("none")
        self.run_of("r1", under="more")
        with self.assertRaises(tc.Unfit):
            self.read("more")
        os.remove(self.tmp / "more" / "r1" / "vanilla-105" / "replay.json")
        self.run_of("t1", status=3, under="more")
        with self.assertRaises(tc.Unfit):
            self.read("more")

    def test_the_check_tells_another_artifact_from_the_same(self):
        given, tc.read.__defaults__ = tc.read.__defaults__, ((), [sys.executable, str(self.reader)])
        self.addCleanup(setattr, tc.read, "__defaults__", given)
        out = self.tmp / "told.json"
        runs = str(self.tmp / "runs")
        with contextlib.redirect_stderr(io.StringIO()):
            self.assertEqual(tc.main([runs, "--out", str(out)]), 0)
            self.assertEqual(tc.main([runs, "--check", str(out)]), 0)
            out.write_text(out.read_text().replace('"months": 1', '"months": 2'))
            self.assertEqual(tc.main([runs, "--check", str(out)]), 1)

    def test_a_run_that_does_not_fit_is_refused(self):
        for wrong in ({"status": 3}, {"sha": "other"}, {"date": "1829-02-02"}, {"unchanged": False}):
            with self.subTest(wrong=wrong):
                self.run_of("r2", **wrong)
                with self.assertRaises(tc.Unfit):
                    self.read()
        self.run_of("r2")
        os.remove(self.tmp / "runs" / "r2" / "vanilla-105" / "saves" / "start.gms")
        with self.assertRaises(tc.Unfit):
            self.read()


if __name__ == "__main__":
    unittest.main()

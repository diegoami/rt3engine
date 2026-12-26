#!/usr/bin/env python3
"""Tests of tools/level-trip.py on made-up files. No game file."""

import contextlib
import importlib.util
import io
import tempfile
import unittest
from pathlib import Path
from unittest import mock

HERE = Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("level_trip", HERE / "level-trip.py")
lt = importlib.util.module_from_spec(spec)
spec.loader.exec_module(lt)

NORMAL = {"track": 52571.0, "stations": 200000.0, "train": 10000.0, "value": 12457.527, "track_upkeep": -219.045837, "station_upkeep": -833.333313, "overhead": -500.0,
          "salaries": -833.333313, "train_upkeep": -625.0, "fuel": -213.9, "paid": 12211.140625}


def settings(name, level):
    out = bytearray(200)
    out[lt.MAP_NAME:lt.MAP_NAME + len(name)] = name.encode()
    out[lt.LEVEL] = level
    return lt.SETTINGS + bytes(out)


class Start(unittest.TestCase):
    def test_one_byte_is_changed(self):
        data = b"head" + settings("Other", 9) + settings("Isles", 1) + b"tail"
        found = lt.at_level(data, "Isles", 3)
        self.assertEqual([(at, one, two) for at, (one, two) in enumerate(zip(data, found)) if one != two], [(4 + 204 + 4 + lt.LEVEL, 1, 3)])
        self.assertEqual(len(found), len(data))

    def test_a_save_that_is_not_clear(self):
        for data in (b"", settings("Isles", 1) * 2, settings("Isles", 7)):
            with self.subTest(size=len(data)), self.assertRaises(lt.Unfit):
                lt.at_level(data, "Isles", 3)


class Stage(unittest.TestCase):
    def test_the_railway_is_the_kept_one_with_four_saves(self):
        lines = lt.stage().splitlines()
        self.assertEqual([line.split("}-")[1] for line in lines if line.startswith("keep ")], list(lt.MOMENTS))
        kept = [line for line in lt.RAILWAY.read_text().splitlines() if line and not line.startswith("#")]
        built = [line for line in lines if line.startswith(("click", "hold", "drag"))]
        self.assertEqual(built, [line for line in kept if line.startswith(("click", "hold", "drag"))])
        self.assertIn("waitdate 1829-02-02-00 240", lines)


class Told(unittest.TestCase):
    def at(self, level, **changed):
        """What a run gives that is as foretold but for what is changed."""
        run = {name: value * lt.FIGURES[name][1](level) for name, value in NORMAL.items()} | changed
        return {name: row["result"] for name, row in lt.told([NORMAL], {level: run})["levels"][lt.NAMES[level]].items()}

    def test_the_factors_of_the_levels(self):
        rows = lt.told([NORMAL], {3: NORMAL, 0: NORMAL})["levels"]
        self.assertEqual([round(rows["Expert"][name]["foretold"], 2) for name in ("track", "value", "track_upkeep", "station_upkeep", "train_upkeep", "overhead")], [57828.1, 10252.65, -265.05, -916.67, -687.5, -500.0])
        self.assertEqual([round(rows["Easy"][name]["foretold"], 2) for name in ("track", "value", "track_upkeep", "station_upkeep", "train_upkeep", "stations")], [47313.9, 15103.37, -177.43, -750.0, -562.5, 200000.0])

    def test_a_figure_that_is_off(self):
        self.assertEqual(set(self.at(3).values()), {"holds"})
        for name, value in (("track", 57700), ("stations", 200001), ("value", 10252.7), ("station_upkeep", -916.6), ("fuel", -213.9), ("paid", 10080), ("overhead", -550)):
            with self.subTest(name=name):
                self.assertEqual({one for one, result in self.at(3, **{name: value}).items() if result != "holds"}, {name})

    def test_normal_itself_does_not_pass_for_another_level(self):
        found = self.at(3, **NORMAL)
        self.assertEqual({name for name, result in found.items() if result == "holds"}, {"stations", "train", "overhead", "salaries"})

    def test_a_run_named_wrongly_is_refused(self):
        with tempfile.TemporaryDirectory() as tmp, contextlib.redirect_stderr(io.StringIO()), contextlib.redirect_stdout(io.StringIO()):
            with mock.patch.object(lt, "figures", lambda folder: ({"n": 1, "x": 3}[folder.name], NORMAL)):
                self.assertEqual([lt.main(["read", f"{tmp}/n", "--at", f"{name}={tmp}/{folder}"]) for name, folder in (("Expert", "x"), ("Easy", "x"))], [0, 2])
                self.assertEqual(lt.main(["read", f"{tmp}/x", "--at", f"Expert={tmp}/x"]), 2)
                out = f"{tmp}/a.json"
                self.assertEqual([lt.main(["read", f"{tmp}/n", "--at", f"Expert={tmp}/x", how, out]) for how in ("--out", "--check")], [0, 0])


if __name__ == "__main__":
    unittest.main()

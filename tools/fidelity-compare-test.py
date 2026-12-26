#!/usr/bin/env python3
"""Tests of tools/fidelity-compare.py (#438), on made-up states of the original
and made-up traces of the engine: equal, perturbed, missing, unstable and out of
tolerance. No game file, no save, no engine; nothing boots."""

import contextlib
import copy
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
spec = importlib.util.spec_from_file_location("fidelity_compare", os.path.join(HERE, "fidelity-compare.py"))
fidelity = importlib.util.module_from_spec(spec)
spec.loader.exec_module(fidelity)
save_state = fidelity.save_state

START = save_state.minutes_of(1829, 1, 1)
TAGS = ("start", "month-1")
CELLS, CARGOES = 2, 3


def original(tag, late=9, **changes):
    """A decoded save, its own company the second."""
    fields = {"minutes": START + (0 if tag == "start" else save_state.MONTH + late), "date": "x", "source_map": "Made Up.gmp",
              "economic_state": 2, "prime_rate": 0.07, "players[0].company": 5, "players[0].cash": -10000.0,
              "players[0].holdings": [0, 0, 0, 0, 0, 2000], "companies[0].id": 4, "companies[1].id": 5,
              "companies[0].cash": 1.0}
    for _, field, *_ in fidelity.DECLARED:
        if field.startswith("{own}"):
            fields[field.replace("{own}", "companies[1]")] = 100.0
        elif field.startswith("count."):
            fields[field] = 2
    fields.update(changes)
    grid = {name: [0.0] * (CELLS * save_state.CARGOES) for name in ("price", "demand", "stock")}
    grid["price"][1] = 160
    return {"file": {"bytes": 1, "sha256": f"{tag}{late}"}, "fields": fields, "grid": grid,
            "placed": [("House", 92.0, 184.0), ("Farm", 920.0, 92.0)], "sections": []}


def point(tag, **changes):
    """The engine's point that agrees with `original`."""
    fields = {name: 100.0 for name, field, *_ in fidelity.DECLARED if field.startswith("{own}")}
    fields.update({name: 2 for name, *_ in fidelity.DECLARED if name.startswith("count.")})
    fields.update({"minutes": START + (0 if tag == "start" else save_state.MONTH), "economic_state": 2,
                   "player.cash": -10000, "player.shares": 2000, **changes})
    grid = {name: [0.0] * (CELLS * CARGOES) for name in ("price", "demand", "stock")}
    grid["price"][0] = 160
    return {"tag": tag, "fields": fields, "placed": [[1.0, 2.0], [10.0, 1.0]], "cells": CELLS, "cargoes": CARGOES, "grid": grid}


class Judging(unittest.TestCase):
    def test_each_result(self):
        for originals, engine, tolerance, result in (
                ([5, 5], [5, 5], 0, "equal"), ([5, 5], [5.5, 4.5], 0.5, "equal"), ([5, 5], [5.6, 5.6], 0.5, "mismatch"),
                ([5, 5], [4.4, 5.6], 0.5, "mismatch"), ([5, 5], [5, 6], 0.5, "engine-varies"),
                ([5, 7], [6, 6], 0, "within-noise"), ([5, 7], [5, 7.5], 0.5, "within-noise"), ([5, 7], [6, 8], 0.5, "outside-noise"),
                ([5, 7], [4, 4], 0.5, "outside-noise"), ([5, 5], [None, None], 0, "missing"), ([5, 5], [5, None], 0, "missing")):
            with self.subTest(originals=originals, engine=engine):
                self.assertEqual(fidelity.judge(originals, engine, tolerance), result)


class Comparing(unittest.TestCase):
    def setUp(self):
        self.runs = [{tag: original(tag, late) for tag in TAGS} for late in (9, 3)]
        self.traces = [{"points": [point(tag) for tag in TAGS]} for _ in range(2)]

    def result(self, field, tag="month-1"):
        out = fidelity.compare(self.runs, self.traces)
        entry = next(entry for entry in out["entries"] if (entry["field"], entry["time"]) == (field, tag))
        return entry["result"], entry, out

    def change(self, field, value, tag=1, seeds=(0, 1)):
        for seed in seeds:
            self.traces[seed]["points"][tag]["fields"][field] = value

    def test_an_engine_that_agrees_has_no_difference(self):
        out = fidelity.compare(self.runs, self.traces)
        self.assertIsNone(out["first_difference"])
        self.assertEqual([entry["field"] for entry in out["entries"] if entry["result"] != "equal"], ["minutes"])
        self.assertEqual(out["counts"], {"equal": len(out["entries"]) - 1, "within-noise": 1})

    def test_the_pause_is_within_a_quarter_of_a_day(self):
        self.assertEqual(self.result("minutes")[0], "within-noise")
        self.change("minutes", START + save_state.MONTH - 400)
        self.assertEqual(self.result("minutes")[0], "outside-noise")

    def test_the_first_difference_is_the_earliest_and_then_the_first_declared(self):
        self.change("company.cash", 101.0)
        self.change("economic_state", 3)
        out = fidelity.compare(self.runs, self.traces)
        self.assertEqual((out["first_difference"]["time"], out["first_difference"]["field"]), ("month-1", "economic_state"))
        self.change("count.buildings", 7, tag=0)
        first = fidelity.compare(self.runs, self.traces)["first_difference"]
        self.assertEqual({key: first[key] for key in ("time", "entity", "field", "unit", "expected", "actual", "tolerance")},
                         {"time": "start", "entity": "count", "field": "count.buildings", "unit": "records",
                          "expected": [2, 2], "actual": [7, 7], "tolerance": 0})

    def test_a_cash_within_its_tolerance_and_beyond(self):
        for value, result in ((100.5, "equal"), (100.51, "mismatch"), (99.4, "mismatch")):
            self.change("company.cash", value)
            self.assertEqual(self.result("company.cash")[0], result, value)
        self.change("company.cash", 100.0, seeds=(0,))
        self.assertEqual(self.result("company.cash")[0], "engine-varies")
        self.assertTrue(self.result("company.cash")[1]["varies_by_seed"])
        self.assertIsNone(fidelity.compare(self.runs, self.traces)["first_difference"], "one seed's difference is no reproducible one")

    def test_what_the_engine_has_not_is_missing_and_no_mismatch(self):
        for trace in self.traces:
            del trace["points"][0]["fields"]["player.cash"]
        result, _, out = self.result("player.cash", "start")
        self.assertEqual(result, "missing")
        self.assertIsNone(out["first_difference"])
        self.assertEqual(out["counts"]["missing"], 1)

    def test_what_the_original_does_not_repeat_is_never_a_mismatch(self):
        self.runs[1]["month-1"]["fields"]["count.buildings"] = 4
        self.change("count.buildings", 9)
        result, _, out = self.result("count.buildings")
        self.assertEqual(result, "outside-noise")
        self.assertIsNone(out["first_difference"])

    def test_what_depends_on_the_seed_is_said_whatever_the_result(self):
        self.assertFalse([entry for entry in fidelity.compare(self.runs, self.traces)["entries"] if entry["varies_by_seed"]])
        self.change("company.cash", 100.25, seeds=(1,))
        self.traces[1]["points"][1]["placed"].append([7.0, 7.0])
        self.traces[1]["points"][1]["grid"]["price"][0] = 161
        out = fidelity.compare(self.runs, self.traces)
        self.assertEqual({(entry["field"], entry["result"]) for entry in out["entries"] if entry["varies_by_seed"]},
                         {("company.cash", "equal"), ("placed", "engine-varies"), ("grid.price", "equal")})

    def test_places(self):
        self.assertEqual(self.result("placed")[0], "equal")
        self.traces[0]["points"][1]["placed"][0] = [1.0, 2.5]
        result, entry, _ = self.result("placed")
        self.assertEqual((result, entry["lacking"], entry["extra"], entry["actual"]), ("engine-varies", [1, 0], [1, 0], [2, 2]))
        self.traces[1]["points"][1]["placed"].append([7.0, 7.0])
        self.assertEqual(self.result("placed")[0], "mismatch")
        self.runs[0]["month-1"]["placed"].append(("House", 0.0, 0.0))
        result, entry, _ = self.result("placed")
        self.assertEqual((result, entry["in_every_run"], entry["lacking"]), ("outside-noise", 2, [1, 0]))

    def test_the_grid_is_set_cell_beside_cell_with_the_originals_indices(self):
        self.assertEqual(self.result("grid.price")[0], "equal")
        for trace in self.traces:
            trace["points"][1]["grid"]["price"][CARGOES + 2] = 17
            trace["points"][1]["grid"]["price"][CARGOES + 1] = 40
        result, entry, _ = self.result("grid.price")
        self.assertEqual((result, entry["counts"], entry["largest"]), ("mismatch", {"equal": 4, "mismatch": 2}, 40))
        self.assertEqual(entry["first"], {"cell": 1, "cargo": 2, "expected": 0.0, "actual": [40, 40]})
        for trace in self.traces:
            trace["points"][1]["grid"]["price"][CARGOES + 2] = 16
            trace["points"][1]["grid"]["price"][CARGOES + 1] = 0
        self.assertEqual(self.result("grid.price")[0], "equal", "one step of storage")
        self.runs[1]["month-1"]["grid"]["stock"][2] = 1.0
        self.assertEqual(self.result("grid.stock")[0], "within-noise")

    def test_another_grid_or_another_point_is_not_compared(self):
        self.traces[0]["points"][0]["cells"] = 3
        with self.assertRaises(fidelity.Incomplete):
            fidelity.compare(self.runs, self.traces)
        self.traces[0]["points"][0]["cells"] = CELLS
        self.traces[1]["points"][1]["tag"] = "month-2"
        with self.assertRaises(fidelity.Incomplete):
            fidelity.compare(self.runs, self.traces)

    def test_the_rows_say_what_their_fields_came_to(self):
        runs = [{**run, "month-2": original("month-2")} for run in self.runs]
        traces = [{"points": [*trace["points"], point("month-2")]} for trace in self.traces]
        out = lambda: fidelity.rows(fidelity.compare(runs, traces)["entries"])
        self.assertEqual({name: row["result"] for name, row in out().items()}, dict.fromkeys(fidelity.ROWS, "pass"))
        for trace in traces:
            trace["points"][2]["fields"]["company.interest"] = 101
        self.assertEqual((out()["monthly-charges"]["result"], out()["monthly-charges"]["first_mismatch"]),
                         ("mismatch", "company.interest at month-2"))
        for trace in traces:
            del trace["points"][2]["fields"]["company.interest"]
        self.assertEqual(out()["monthly-charges"]["result"], "unstable", "what is missing passed")
        self.assertNotIn("monthly-charges", fidelity.rows(fidelity.compare(self.runs, self.traces)["entries"]),
                         "a row passed on fewer boundaries than it declares")

    def test_the_own_company_is_the_one_the_player_chairs(self):
        self.assertEqual(fidelity.original_value(original("start"), "{own}.cash"), 100.0)
        with self.assertRaises(fidelity.Incomplete):
            fidelity.original_value(original("start", **{"players[0].company": 9}), "{own}.cash")
        left = fidelity.not_compared(original("start"))
        self.assertIn("companies[0].cash", left)
        self.assertIn("prime_rate", left)
        self.assertNotIn("companies[1].cash", left)


class WholeRun(unittest.TestCase):
    """From the folders of the runs to the exit status, the engine a script."""

    def setUp(self):
        held = tempfile.TemporaryDirectory()
        self.addCleanup(held.cleanup)
        self.tmp = Path(held.name)
        for name in "ab":
            (self.tmp / "runs" / name / "vanilla-105").mkdir(parents=True)
        (self.tmp / "home" / "maps").mkdir(parents=True)
        (self.tmp / "home" / "Data").mkdir()
        self.save = self.tmp / "in.gms"
        self.save.write_bytes(b"save")
        self.trace = {"schema": fidelity.TRACE, "points": [point(tag) for tag in TAGS]}
        self.wrong = {"a": [], "b": []}
        scratch = mock.patch.object(fidelity, "SCRATCH", self.tmp / "scratch")
        scratch.start()
        self.addCleanup(scratch.stop)

    def derive(self, seeds=(7, 8), engine=None, import_state=False):
        script = self.tmp / "engine.py"
        (self.tmp / "trace.json").write_text(json.dumps(self.trace))
        script.write_text(engine or (
            "import json, os, sys\nroot, name, months, seed, *flags = sys.argv[1:]\n"
            f"trace = json.load(open({str(self.tmp / 'trace.json')!r}))\n"
            "if flags:\n"
            "    assert flags == ['--import-state']\n"
            f"    assert root == {str(self.tmp / 'home')!r} and name == {str(self.save)!r}\n"
            "    assert open(name, 'rb').read() == b'save'\n"
            "else:\n"
            "    saved = os.path.join(root, 'maps', name + '.gmp')\n"
            "    assert name == 'Made Up' or open(saved, 'rb').read() == b'save', 'not the save'\n"
            f"    assert name == 'Made Up' or os.path.dirname(root) == {str(self.tmp / 'scratch')!r}, 'made elsewhere'\n"
            "assert months == '1' and os.path.isdir(os.path.join(root, 'Data'))\n"
            "print(json.dumps({**trace, 'seed': int(seed)}))\n"))
        record = {"run": {"executable_sha256": "e"}}
        load = lambda folder, _: (record, {tag: original(tag, 9 if folder.parent.name == "a" else 3) for tag in TAGS},
                                  self.wrong[folder.parent.name])
        with mock.patch.object(fidelity.baseline, "load_run", load), \
                mock.patch.object(save_state, "read", lambda path: copy.deepcopy(original("start"))):
            return fidelity.derive(self.save, self.tmp / "runs", self.tmp / "home", seeds, f"{sys.executable} {script}",
                                   import_state=import_state)

    def test_a_run_is_compared_and_a_mismatch_is_a_result(self):
        out = self.derive()
        self.assertEqual((out["status"], out["reasons"], out["save_itself"]["first_difference"]), ("compared", [], None))
        for one in self.trace["points"]:
            one["fields"]["count.buildings"] = 9
        out = self.derive()
        self.assertEqual((out["status"], out["save_itself"]["first_difference"]["field"]), ("compared", "count.buildings"))
        self.assertEqual({entry["field"] for entry in out["new_game"]["entries"]}, {"count.buildings", "minutes"})
        self.assertIn("first difference: start, count, count.buildings (records): expected [2, 2], actual [9, 9], tolerance 0",
                      fidelity.report(out))
        self.assertEqual(list((self.tmp / "home" / "maps").iterdir()), [], "something was written to the installation")
        self.assertEqual(list((self.tmp / "scratch").iterdir()), [], "the scratch root was left behind")

    def incomplete(self, why, **kwargs):
        out = self.derive(**kwargs)
        self.assertEqual(out["status"], "incomplete")
        self.assertTrue([said for said in out["reasons"] if why in said], out["reasons"])
        self.assertNotIn("save_itself", out)

    def test_explicit_import_passes_the_save_to_the_engine(self):
        out = self.derive(import_state=True)
        self.assertEqual(out["status"], "compared")
        self.assertEqual(out["engine_start"], "save-state")
        self.assertFalse((self.tmp / "scratch").exists())

    def test_what_is_missing_or_went_wrong_is_not_compared(self):
        self.wrong["b"] = ["the driver ended with 3"]
        self.incomplete("original run b: the driver ended with 3")
        self.wrong["b"] = []
        self.incomplete("the engine did not run: no such map", engine="import sys\nsys.exit('no such map')\n")
        self.incomplete("trace is not one", engine="import json, sys\nprint(json.dumps({'schema': 'x', 'seed': int(sys.argv[4])}))\n")
        self.incomplete("does not repeat itself", engine="import json, sys, time\n"
                        f"print(json.dumps({{'schema': {fidelity.TRACE!r}, 'seed': int(sys.argv[4]), 'at': time.time_ns()}}))\n")
        self.trace["points"].pop()
        self.incomplete("the engine has no point month-1")

    def test_one_run_of_the_original_has_no_noise(self):
        (self.tmp / "runs" / "b" / "vanilla-105").rmdir()
        self.incomplete("1 runs of the original: its noise needs two")

    def test_the_status_of_the_command(self):
        said = io.StringIO()
        with contextlib.redirect_stdout(said), contextlib.redirect_stderr(said):
            for status, code in (("compared", 0), ("incomplete", 1)):
                out = {"status": status, "reasons": [], "rows": {}, "save_itself": {"first_difference": None, "counts": {}, "entries": []},
                       "new_game": {"counts": {}}}
                with mock.patch.object(fidelity, "derive", lambda *_, **__: out):
                    self.assertEqual(fidelity.main([str(self.save), "--runs", "r", "--home", "h"]), code)
                    self.assertEqual(fidelity.main([str(self.save), "--runs", "r", "--home", "h", "--seeds", "7,8"]), 1)
                    self.assertEqual(fidelity.main([str(self.save), "--runs", "r", "--home", "h", "--seeds", "7,8,8"]), 1)


if __name__ == "__main__":
    unittest.main()

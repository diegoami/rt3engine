#!/usr/bin/env python3
"""Tests of profile-matrix.py and profile-isolation.py, with no game files."""
import importlib.util
import os
import re
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

TOOLS = Path(__file__).resolve().parent


def load(name):
    spec = importlib.util.spec_from_file_location(name.replace("-", "_"), TOOLS / f"{name}.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


matrix, isolation = load("profile-matrix"), load("profile-isolation")
GOOD = "test result: ok. 2 passed; 0 failed; 0 ignored"


class Matrix(unittest.TestCase):
    def test_a_skip_is_never_a_pass(self):
        self.assertEqual(matrix.verdict(0, GOOD, 2)[0], "passed")
        state, words = matrix.verdict(0, f"RT3_HOME_106 unset; skipping it\n{GOOD}", 2)
        self.assertEqual((state, words), ("skipped", "RT3_HOME_106 unset; skipping it"))

    def test_a_failure_and_a_test_that_is_gone_fail(self):
        self.assertEqual(matrix.verdict(101, "test result: FAILED. 1 passed; 1 failed", 2)[0], "FAILED")
        self.assertEqual(matrix.verdict(101, "error: could not compile", 1)[0], "FAILED")
        self.assertEqual(matrix.verdict(0, GOOD, 3)[0], "FAILED")
        self.assertEqual(matrix.verdict(101, f"skipping\n{GOOD}", 2)[0], "FAILED")

    def test_every_cell_names_tests_that_exist(self):
        for _, package, file, tests in matrix.MADE_UP + matrix.INSTALLED:
            text = (TOOLS.parent / "crates" / package / "tests" / f"{file}.rs").read_text(encoding="utf-8")
            for test in tests:
                self.assertRegex(text, rf"#\[test\]\nfn {re.escape(test)}\(")


class Isolation(unittest.TestCase):
    def test_a_changed_an_added_and_a_removed_file_show(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            (root / "a").mkdir()
            for name in ("a/1", "2", "3"):
                (root / name).write_text(name)
            before = isolation.tree(root)
            self.assertEqual(isolation.changed(before, isolation.tree(root)), [])
            (root / "a/1").write_text("other")
            (root / "2").unlink()
            (root / "4").write_text("new")
            self.assertEqual(isolation.changed(before, isolation.tree(root)), ["2", "4", "a/1"])

    def test_another_profile_or_a_path_in_a_game_shows(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            (root / "session.json").write_text('{"id":"community-106"}')
            self.assertEqual(isolation.strangers(root, "community-106", ["/games/rt3"]), [])
            self.assertEqual(isolation.strangers(root, None, []), ["session.json"])
            self.assertEqual(isolation.strangers(root, "community-106-full", []), ["session.json"])
            (root / "session.json").write_text('{"root":"/games/rt3/maps"}')
            self.assertEqual(isolation.strangers(root, None, ["/games/rt3"]), ["session.json"])

    def test_the_first_difference_of_two_games(self):
        game = {"orders": [{"tick": 0}], "month_ends": [{"money": 1}, {"money": 2}]}
        other = {"orders": [{"tick": 0}], "month_ends": [{"money": 1}, {"money": 3}]}
        self.assertIsNone(isolation.first_difference(game, game))
        self.assertEqual(isolation.first_difference(game, other), {"at": "month_ends[1]", "keys": ["money"]})
        self.assertIsNone(isolation.first_difference(game, other, ("money",)))

    def test_a_missing_root_is_said_and_nothing_is_written(self):
        with tempfile.TemporaryDirectory() as temp:
            out = Path(temp) / "report.json"
            env = {k: v for k, v in os.environ.items() if not k.startswith("RT3_")}
            env["RT3_HOME"] = temp
            done = subprocess.run([sys.executable, TOOLS / "profile-isolation.py", "--out", out],
                                  env=env, capture_output=True, text=True)
            self.assertEqual(done.returncode, 0)
            self.assertIn("RT3_HOME_106, RT3_HOME_106_FULL unset", done.stdout)
            self.assertIn("no pass", done.stdout)
            self.assertFalse(out.exists())


if __name__ == "__main__":
    unittest.main()

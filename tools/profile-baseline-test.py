#!/usr/bin/env python3
"""Tests of tools/profile-baseline.py with a stub in place of `rt3ctl`: no game
file and no installation is read. Each guard is shown to fail when it should."""
import contextlib
import importlib.util
import io
import json
import os
import shutil
import stat
import sys
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
spec = importlib.util.spec_from_file_location("profile_baseline", os.path.join(HERE, "profile-baseline.py"))
baseline = importlib.util.module_from_spec(spec)
spec.loader.exec_module(baseline)

# Keeps a session as `ticks` and `orders`; its digest is a hash of both.
# STUB_FAULT breaks one behaviour at a time.
STUB = r'''#!/usr/bin/env python3
import hashlib, json, os, sys
a = sys.argv[1:]
fault = open(os.path.join(os.path.dirname(sys.argv[0]), "fault")).read()
if any(k.startswith("RT3_") and k != "RT3_HOME" for k in os.environ): sys.exit("an RT3_ variable leaked")
def digest(s): return hashlib.sha256(json.dumps([s["tick"], s["orders"]] + s["boot"].get("rules", [])).encode()).hexdigest()
def opt(name): return a[a.index(name) + 1]
if a[:2] == ["typed", "list"]: print(json.dumps({"cargo_types": {"files": 40 if fault == "count" else 41}}))
elif a[:2] == ["map", "list"]: print(json.dumps({"maps": [{"version": 9701, "status": "current"}], "total": {"maps": 1}}))
elif a[:2] in (["save", "inspect"], ["sim", "inspect"]):
    if fault == "admits": print("{}")
    else: sys.exit("rt3ctl: %s: not supported" % (opt("--path") if a[0] == "save" else a[2]))
elif a[:2] in (["sim", "run"], ["sim", "freight"]): print("{}")
elif a[:2] == ["sim", "session"]:
    path = opt("--checkpoint"); verb = a[2]
    if verb == "init":
        s = {"tick": 0, "orders": 0, "format": "f", "version": 1, "session_version": 5,
             "boot": {"rules": [2]} if fault == "new-rules" else {}}
        open(opt("--log"), "w").close()
    else: s = json.load(open(path))
    if verb in ("order", "route"): s["orders"] += 1
    if verb == "step": s["tick"] += int(opt("--ticks")) + (fault == "steps" and opt("--ticks") == "90")
    s["state_sha256"] = digest(s)
    if verb == "resume" and fault == "resume" and s["orders"]: s["state_sha256"] = "0" * 64
    if verb != "resume": json.dump(s, open(path, "w"))
    print(json.dumps(s))
else: print(json.dumps({"state_sha256": "1" * 64 if a[1] == "replay" and fault == "replay" else "2" * 64}))
'''


class Baseline(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory(prefix="rt3-baseline-test-")
        self.addCleanup(temp.cleanup)
        self.dir = temp.name
        self.stub = os.path.join(self.dir, "rt3ctl")
        with open(self.stub, "w") as f:
            f.write(STUB)
        os.chmod(self.stub, os.stat(self.stub).st_mode | stat.S_IXUSR)
        self.fault("")
        # The kept v0.11.0 game, as the stub would have kept it.
        legacy = os.path.join(self.dir, "legacy")
        os.makedirs(legacy)
        kept = {"tick": 60, "orders": 5, "boot": {}}
        kept["state_sha256"] = baseline.sha256(json.dumps([60, 5]).encode())
        with open(os.path.join(legacy, "session.json"), "w") as f:
            json.dump(kept, f)
        open(os.path.join(legacy, "orders.jsonl"), "w").close()
        held = baseline.LEGACY
        self.addCleanup(setattr, baseline, "LEGACY", held)
        baseline.LEGACY = baseline.Path(legacy)
        self.report = os.path.join(self.dir, "report.json")

    def fault(self, name):
        with open(os.path.join(self.dir, "fault"), "w") as f:
            f.write(name)

    def main(self, *args):
        out, err = io.StringIO(), io.StringIO()
        with contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
            code = baseline.main(["--rt3ctl", self.stub, "--root", self.dir, *args])
        return code, out.getvalue(), err.getvalue()

    def test_a_sound_program_reproduces_its_report_and_says_what_was_not_run(self):
        self.assertEqual(self.main("--out", self.report)[0], 0)
        code, out, _ = self.main("--check", self.report)
        self.assertEqual(code, 0)
        self.assertIn("3 save-backed cases were NOT run", out)
        with open(self.report) as f:
            text = f.read()
        self.assertNotIn(tempfile.gettempdir(), text)
        report = json.loads(text)
        self.assertFalse(report["complete"])
        self.assertEqual({one["status"] for one in report["save_backed"]}, {"not-run"})

    def test_a_changed_answer_is_named(self):
        self.main("--out", self.report)
        self.fault("count")
        code, _, err = self.main("--check", self.report)
        self.assertEqual(code, 1)
        self.assertIn("catalogue.report.cargo_types.files: 41 is now 40", err)

    def test_each_guard_fails_the_run(self):
        for fault, words in (("admits", "was admitted"), ("steps", "one step reached another state"),
                             ("resume", "another state"), ("replay", "order pair replays")):
            with self.subTest(fault=fault):
                self.fault(fault)
                code, _, err = self.main("--out", self.report)
                self.assertEqual(code, 2)
                self.assertIn(words, err)

    def test_games_an_older_program_began_go_on_by_their_own_rules(self):
        self.main("--out", self.report)
        older = os.path.join(self.dir, "older")
        os.makedirs(older)
        older = shutil.copy(self.stub, older)
        with open(os.path.join(os.path.dirname(older), "fault"), "w"):
            pass
        self.fault("new-rules")
        code, _, err = self.main("--check", self.report)
        self.assertEqual(code, 1)
        self.assertIn("games[0]", err)
        self.assertNotIn("legacy", err)
        code, out, _ = self.main("--begun-by", older, "--check", self.report)
        self.assertEqual(code, 0)
        self.assertIn(f"holds for games begun by {older}", out)
        # Only their beginning is the older program's.
        self.fault("steps")
        self.assertEqual(self.main("--begun-by", older, "--check", self.report)[0], 2)

    def test_no_installation_is_a_skip_that_says_so(self):
        out = io.StringIO()
        home = os.environ.pop("RT3_HOME", None)
        try:
            with contextlib.redirect_stdout(out):
                self.assertEqual(baseline.main(["--check", "nowhere.json"]), 0)
        finally:
            if home is not None:
                os.environ["RT3_HOME"] = home
        self.assertIn("skipped, no pass", out.getvalue())


if __name__ == "__main__":
    sys.exit(unittest.main())

#!/usr/bin/env python3
"""Tests of tools/oracle/play_stage.py, the kept stage files and the driver's
`hold` and `drag` (#454). No game file, nothing boots."""

import contextlib
import io
import json
import os
import socket
import struct
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "oracle"))
import drive
import play_stage

WORDS = {"wait", "click", "dblclick", "press", "hold", "drag", "settle", "waitfor", "waitnot", "key", "holdkey", "type", "waitfile", "speed",
         "waitdate", "observe", "shot"}


class KeptStages(unittest.TestCase):
    def test_every_line_is_known_and_none_ends_the_run_or_waits_long(self):
        stages = sorted(Path(HERE, "oracle", "stages").glob("*.txt"))
        self.assertTrue(stages)
        for stage in stages:
            for line in play_stage.lines(stage.read_text(encoding="utf-8"), "x"):
                word, *args = line.split() or ["#"]
                with self.subTest(stage=stage.name, line=line):
                    self.assertTrue(word.startswith("#") or word in WORDS | {"keep", "end"})
                    self.assertNotIn("{", line)
                    if word == "wait":
                        self.assertLessEqual(float(args[0]), 3, "a stage waits for the clock")
                    if word in ("click", "hold", "press", "dblclick", "drag"):
                        for x, y in zip(args[::2], args[1::2]):
                            self.assertTrue(0 <= int(x) < 800 and 0 <= int(y) < 600)

    def test_the_save_comes_after_the_stages_and_a_stage_cannot_end_the_run(self):
        run = play_stage.lines("# one\nhold 1 2\nshot {name}-a", "my")
        self.assertEqual(run[-5:], ["shot my-a", "key shift+F7", "waitfile 60 Saved Games/Quicksave.gms",
                                    "keep Saved Games/Quicksave.gms my", "end"])
        self.assertEqual(play_stage.lines("hold 1 2", "my", "new"), ["settle 240", "hold 1 2", *play_stage.lines("", "my")[-4:]])
        self.assertEqual(play_stage.lines("hold 1 2", "my", "editor"),
                         ["settle 240", "hold 1 2", "waitfile 60 maps/my.gmp", "keep maps/my.gmp my", "end"])
        with self.assertRaises(ValueError):
            play_stage.lines("end", "my")


class Display(unittest.TestCase):
    """A file left by a dead server is no display: the machine had been started again."""

    def test_a_socket_that_nobody_serves_does_not_answer(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = str(Path(tmp, "X99"))
            self.assertFalse(drive.display_answers(path), "no file")
            with socket.socket(socket.AF_UNIX) as server:
                server.bind(path)
                server.listen()
                self.assertTrue(drive.display_answers(path))
            self.assertTrue(os.path.exists(path))
            self.assertFalse(drive.display_answers(path), "its file outlives it")

    def started(self, answers, ended=None):
        """What is begun, with the display answering as told at each look."""
        with tempfile.TemporaryDirectory() as tmp, mock.patch.object(drive, "OUT", tmp), mock.patch.object(drive, "display_answers", mock.Mock(side_effect=answers)), \
                mock.patch.object(drive.time, "sleep"), mock.patch.object(drive.subprocess, "Popen") as begun:
            begun.return_value.poll.return_value = ended
            drive.ensure_display()
        return begun.call_count

    def test_one_is_started_only_where_none_answers(self):
        self.assertEqual(self.started([True]), 0)
        self.assertEqual(self.started([False, False, True]), 1)

    def test_one_that_does_not_start_ends_the_run(self):
        with self.assertRaises(SystemExit):
            self.started([False, False], ended=1)


class Pointer(unittest.TestCase):
    def acts(self, line):
        done = []
        with mock.patch.object(drive.subprocess, "run", lambda command, **_: done.append(command[1:])), \
                mock.patch.object(drive.time, "sleep", lambda _: done.append("wait")), contextlib.redirect_stdout(io.StringIO()):
            drive.run_actions([line])
        return done

    def test_a_hold_rests_first_and_a_drag_goes_by_every_point(self):
        self.assertEqual(self.acts("hold 5 6"), [["mousemove", "5", "6"], "wait", ["mousedown", "1"], "wait", ["mouseup", "1"], "wait"])
        drag = [act for act in self.acts("drag 1 2 3 4 5 6") if act != "wait"]
        self.assertEqual(drag, [["mousemove", "1", "2"], ["mousedown", "1"], ["mousemove", "3", "4"], ["mousemove", "5", "6"], ["mouseup", "1"]])

    def test_keys_are_held_together_and_let_go(self):
        self.assertEqual([act for act in self.acts("holdkey 2.5 shift Down") if act != "wait"],
                         [["keydown", "shift"], ["keydown", "Down"], ["keyup", "Down"], ["keyup", "shift"]])

    def test_points_that_are_no_pairs_fail_before_the_button_goes_down(self):
        for line in ("hold 5", "hold 1 2 3 4", "drag 1 2", "drag 1 2 3", "drag 1 2 x 4", "holdkey 2", "holdkey Down 2"):
            with self.subTest(line=line), mock.patch.object(drive.subprocess, "run") as ran, self.assertRaises(drive.Failed):
                drive.run_actions([line])
            ran.assert_not_called()


class WaitNot(unittest.TestCase):
    def looks(self, colours, limit=3):
        """Whether a point left #1d4c2f in these looks, half a second apart, and how many were taken."""
        clock, seen = [0.0], []
        def look(*_):
            seen.append(colours[min(len(seen), len(colours) - 1)])
            return seen[-1]
        with mock.patch.object(drive, "frame", lambda: b""), mock.patch.object(drive, "mean_colour", look), \
                mock.patch.object(drive.time, "time", lambda: clock[0]), \
                mock.patch.object(drive.time, "sleep", lambda s: clock.__setitem__(0, clock[0] + s)):
            return drive.waitnot(5, 5, bytes.fromhex("1d4c2f"), limit), len(seen)

    def test_something_else_has_to_stand_there_twice_in_a_row(self):
        green, near, car = (29, 76, 47), (29 + 16, 76, 47 - 16), (79, 68, 49)
        self.assertEqual(self.looks([green, green, car, car]), (True, 4))
        self.assertEqual(self.looks([car, green, car, None, car, car]), (True, 6))
        self.assertEqual(self.looks([near]), (False, 7))
        self.assertEqual(self.looks([None]), (False, 7), "no picture counted as something else")
        self.assertEqual(self.looks([(29 + 17, 76, 47)]), (True, 2))

    def test_the_line_says_what_went_on(self):
        with mock.patch.object(drive, "waitnot", return_value=False), self.assertRaises(drive.Failed) as held:
            drive.run_actions(["waitnot 5 5 1D4C2F 2"])
        self.assertIn("waitnot: (5, 5) went on showing #1d4c2f for 2s", str(held.exception))


class Playing(unittest.TestCase):
    def setUp(self):
        held = tempfile.TemporaryDirectory()
        self.addCleanup(held.cleanup)
        self.tmp = Path(held.name)
        self.place = play_stage.profiles.Place("vanilla-105", self.tmp / "work" / "vanilla-105")
        (self.place.game / "Saved Games").mkdir(parents=True)
        for folder in self.place.folders():
            folder.mkdir()
        (self.tmp / "start.gms").write_bytes(b"start")
        (self.tmp / "stage.txt").write_text("hold 1 2\n")
        self.status, self.seen = 0, []

    def play(self, name="made", start=None):
        def run(command, **_):
            done = mock.Mock(returncode=0)
            if "--plan-only" not in command:
                self.seen = sorted(path.name for path in (self.place.game / "Saved Games").iterdir())
                done.returncode = self.status
                if not self.status:
                    (self.place.saves / f"{name}{'.gmp' if start == 'editor' else '.gms'}").write_bytes(struct.pack("<I", 9801) + b"rest")
                    (self.place.runs / "1.json").write_text(json.dumps({key: key for key in (
                        "profile", "rules", "fingerprint", "executable_sha256", "installation_unchanged", "observations")}))
            return done
        said = io.StringIO()
        with mock.patch.object(play_stage.subprocess, "run", run), contextlib.redirect_stdout(said), contextlib.redirect_stderr(said):
            code = play_stage.main(["vanilla-105", start or str(self.tmp / "start.gms"), str(self.tmp / "stage.txt"), name,
                                    "--work", str(self.tmp / "work"), "--keep", str(self.tmp / "keep")])
        return code, said.getvalue()

    def test_a_save_is_kept_with_its_sidecar(self):
        code, said = self.play()
        self.assertEqual(code, 0, said)
        self.assertEqual(self.seen, ["start.gms"])
        self.assertEqual(list((self.place.game / "Saved Games").iterdir()), [], "the start was left in the staged copy")
        sidecar = json.loads((self.tmp / "keep" / "made.json").read_text())
        self.assertEqual((sidecar["bytes"], sidecar["version_word"], sidecar["start"]["name"], sidecar["stage_file"]),
                         (8, 9801, "start.gms", "stage.txt"))
        self.assertEqual(sidecar["sha256"], play_stage.digest(self.tmp / "keep" / "made.gms"))
        self.assertNotIn(str(self.tmp), json.dumps(sidecar), "a path of this machine")

    def test_a_new_scenario_takes_no_save_along(self):
        self.assertEqual((self.play(start="new")[0], self.seen), (0, []))
        self.assertEqual(json.loads((self.tmp / "keep" / "made.json").read_text())["start"], "a new scenario")

    def test_the_editor_leaves_a_map(self):
        self.assertEqual((self.play(start="editor")[0], self.seen), (0, []))
        sidecar = json.loads((self.tmp / "keep" / "made.json").read_text())
        self.assertEqual((sidecar["file"], sidecar["start"]), ("made.gmp", "the map editor"))
        (self.place.game / "maps").mkdir()
        (self.place.game / "maps" / "second.gmp").write_bytes(b"x")
        self.assertEqual(self.play("second", "editor")[0], 2)

    def test_nothing_is_overwritten_and_a_failed_run_makes_nothing(self):
        self.status = 3
        self.assertEqual(self.play()[0], 3)
        self.assertFalse((self.tmp / "keep").exists())
        self.status = 0
        self.assertEqual(self.play()[0], 0)
        code, said = self.play()
        self.assertEqual((code, "already there" in said), (2, True))
        self.assertEqual(self.play("a/b")[0], 2)
        (self.place.game / "Saved Games" / "other.gms").write_bytes(b"x")
        code, said = self.play("second")
        self.assertEqual((code, "only one" in said), (2, True))


if __name__ == "__main__":
    unittest.main()

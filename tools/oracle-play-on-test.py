#!/usr/bin/env python3
"""Tests of tools/oracle/play_on.py with a made-up driver. No game and no game file."""

import contextlib
import io
import struct
import sys
import tempfile
import threading
import time
import types
import unittest
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parent / "oracle"))
import play_on as po


def screen(points=(), ok=None, at=(po.OK_LEFT, po.OK_RIGHT)):
    """The mean colours of a map without a window, but for some points and an OK button about a row,
    or the buttons at other columns."""
    known = {point: tuple(bytes.fromhex(colour)) for point, colour in points}
    def colour(x, y):
        if ok and abs(y - ok) <= 16 and x in at:
            return (212, 184, 89)
        return known.get((x, y), (226, 185, 171))
    return colour


class Beginning(unittest.TestCase):
    def test_a_level_is_clicked_in_the_setup_and_nowhere_else(self):
        plain, expert = po.beginning("g"), po.beginning("g", "expert")
        at = expert.index("click 533 172")
        self.assertEqual(expert[at - 1], "shot g-setup")
        self.assertEqual(expert[:at] + expert[at + 3:], plain)


class Windows(unittest.TestCase):
    def test_what_stands_over_the_map(self):
        self.assertIsNone(po.window(screen()))
        self.assertEqual(po.window(screen([po.PAPER])), "paper")
        self.assertEqual(po.window(screen([po.LEDGER])), "ledger")
        self.assertEqual(po.window(screen(ok=302)), ("question", 302))
        self.assertEqual(po.window(screen([po.LEDGER], ok=302)), ("question", 302), "one that opened over the ledger, as at the end of 1852 in Germantown")
        self.assertIsNone(po.window(screen(ok=220)), "too little of it: no OK of a question")

    def test_an_industry_seen_for_the_first_time_is_left(self):
        two = (po.VIEW_LEFT, po.OK_LEFT, po.OK_RIGHT, po.EXIT_RIGHT)
        seen = po.window(screen(ok=304, at=two))
        self.assertEqual(seen, ("notice", 304))
        self.assertEqual(po.answer(seen), "click 445 304", "Exit, and not the gap between the two")

    def test_of_two_windows_the_upper_one_is_answered(self):
        # New Year 1853 in Germantown: a question over the notice of a bonus, whose buttons show below it.
        question, notice = screen(ok=302), screen(ok=457, at=(po.VIEW_LEFT, po.OK_LEFT, po.OK_RIGHT, po.EXIT_RIGHT))
        both = lambda x, y: question(x, y) if y < 380 else notice(x, y)
        self.assertEqual(po.window(both), ("question", 302))
        self.assertEqual(po.window(notice), ("notice", 455), "left alone, it is the one that is answered: the rows end at 469")

    def test_the_answers(self):
        self.assertEqual([po.answer(seen) for seen in ("paper", "ledger", ("question", 302), None)], ["click 638 104", "click 182 414", "click 386 302", None])


class Beginnings(unittest.TestCase):
    def test_a_campaign_map_is_changed_in_one_byte(self):
        data = bytes(range(1, 0x29)) + b"\1" + b"rest"
        self.assertEqual([(at, new) for at, (old, new) in enumerate(zip(data, po.cleared(data))) if old != new], [(0x28, 0)])
        self.assertEqual(len(po.cleared(data)), len(data))
        with self.assertRaises(po.Stopped):
            po.cleared(b"\7" * 60)

    def test_the_dates_and_the_year(self):
        self.assertEqual([po.day(1850, *of) for of in ((0, 28), (11, 28), (12, 1), (47, 1))], ["1850-01-28", "1850-12-28", "1851-01-01", "1853-12-01"])
        data = bytearray(1000)
        struct.pack_into("<H", data, 0x1c, 1850)
        struct.pack_into("<H", data, 974 + 5, 1830)
        self.assertEqual((po.begun(data, True), po.begun(data, False)), (1850, 1830))

    def test_the_stage_lines_leave_the_game_held(self):
        for lines in (po.beginning("g2"), po.loading("k1")):
            self.assertEqual(lines[0], "settle 240")
            self.assertNotIn("end", lines)


class Playing(unittest.TestCase):
    """A driver that reads the files it is given and lets a script say how each goes."""

    def setUp(self):
        held = tempfile.TemporaryDirectory()
        self.addCleanup(held.cleanup)
        self.out = Path(held.name)
        self.log = self.out / "log"
        self.log.write_text("holding capture\n")
        self.asked, self.fails, self.seen, self.over = [], [], [], False
        thread = threading.Thread(target=self.drive, daemon=True)
        thread.start()
        self.addCleanup(thread.join)
        self.addCleanup(setattr, self, "over", True)
        self.held = po.Held(types.SimpleNamespace(out=self.out), self.log, "g2")
        faster = mock.patch.object(po, "GAP", 0.005)
        faster.start()
        self.addCleanup(faster.stop)
        self.held.look = lambda tag: self.seen.pop(0) if self.seen else None
        quiet = contextlib.redirect_stdout(io.StringIO())
        quiet.__enter__()
        self.addCleanup(quiet.__exit__, None, None, None)

    def drive(self):
        while not self.over:
            for path in sorted((self.out / "rt3-rc").glob("*")) if (self.out / "rt3-rc").is_dir() else ():
                lines = path.read_text().splitlines()
                path.unlink()
                self.asked.append(lines[:-1])
                bad = next((line for line in lines if line in self.fails), None)
                if bad:
                    self.fails.remove(bad)
                with open(self.log, "a") as log:
                    log.write(f"rc {path.name}: {lines}\n" + (f"failed: {bad}; the rest of {path.name} is not run\n" if bad else f"{lines[-1]}\n"))
            time.sleep(0.005)

    def saves(self):
        return [line.split("-", 1)[1] for lines in self.asked for line in lines if line.startswith("keep")]

    def test_a_year_by_month(self):
        self.seen = [("question", 379), "paper", None]
        po.play(self.held, 1850, 0, 2, False)
        self.assertEqual(self.asked[:2], [["click 386 379", "wait 4"], ["click 638 104", "wait 4"]])
        self.assertEqual(self.saves(), ["start", "month-1", "month-2"])
        self.assertIn(["speed 1", "waitdate 1850-02-01 60", "speed 0"], self.asked)

    def test_years_and_the_ledger(self):
        self.seen = ["ledger", None]
        po.play(self.held, 1850, 11, 24, True)
        self.assertEqual(self.saves(), ["month-12", "month-24"])
        self.assertEqual(self.asked.count(["click 182 414", "wait 4"]), 1)

    def test_a_window_that_stops_the_clock_is_answered_and_the_day_waited_for_again(self):
        self.fails, self.seen = ["waitdate 1853-01-01 60"], [("question", 302)]
        self.held.until("1853-01-01", 60, 1)
        self.assertEqual(self.asked, [["speed 1", "waitdate 1853-01-01 60"], ["click 386 302", "wait 2"], ["speed 1", "waitdate 1853-01-01 60"]])

    def test_an_unknown_window_a_save_not_made_and_a_game_gone_stop_it(self):
        self.fails = ["waitdate 1853-01-01 60"]
        with self.assertRaisesRegex(po.Stopped, "see shot-g2-stop-1853-01-01-0"):
            self.held.until("1853-01-01", 60, 1)
        self.fails = ["key shift+F7"]
        with self.assertRaisesRegex(po.Stopped, "no save month-3"):
            self.held.save("month-3")
        self.over = True
        with open(self.log, "a") as log:
            log.write("")
        with mock.patch.object(po.time, "monotonic", iter(range(0, 1000, 40)).__next__), self.assertRaisesRegex(po.Stopped, "did not answer"):
            self.held.ask(["wait 1"], 60)


if __name__ == "__main__":
    unittest.main()

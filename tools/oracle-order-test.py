#!/usr/bin/env python3
"""Tests of tools/oracle/watch.py and order.py (#439): the generator, the turns
of the freight grid and the rules, on made-up watches. No game file, nothing boots."""

import contextlib
import copy
import io
import json
import os
import struct
import sys
import tempfile
import unittest
from pathlib import Path

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "oracle"))
import order
import save_state
import watch

FEB = save_state.minutes_of(1829, 2, 1)
NAMES = ["minutes", "random", "overhead", "cash"]


class Generator(unittest.TestCase):
    def test_the_step_adds_its_own_high_half_as_a_signed_word(self):
        # Two steps of the running original, one from each side of the sign.
        self.assertEqual(watch.draw(0x946701e4), 0xecc70ab4)
        self.assertEqual(watch.draw(0x35c02f30) & 0xffffffff, (0x35c02f30 * 0x41c64e6d + 0x3039 + 0x35c0) & 0xffffffff)

    def test_draws_are_counted_and_a_new_seed_is_none(self):
        state = first = 0x61
        for _ in range(9):
            state = watch.draw(state)
        self.assertEqual(watch.draws_between(first, state), 9)
        self.assertEqual(watch.draws_between(first, first), 0)
        self.assertIsNone(watch.draws_between(first, state, 8))

    def test_a_range_holds_both_ends(self):
        found = {watch.drawn(state, 3, 5) for state in range(100)}
        self.assertEqual(found, {3, 4, 5})
        self.assertEqual(watch.drawn(0x80000000, 0, 13), 0, "the highest bit is not looked at")

    def test_a_day_begins_with_a_seed_of_its_minute_and_its_day(self):
        self.assertEqual(watch.day_seed(1, 1000, 2), 1 + 1000 + 2 * 37)
        self.assertEqual(watch.day_seed(0xffffffff, 1, 0), 0, "in 32 bits")

    def test_the_turns_are_the_programs_table(self):
        # The first of the 256 bytes that the running original holds.
        self.assertEqual(watch.turns()[:12], [4, 4, 9, 0, 1, 5, 6, 12, 10, 12, 5, 0])
        self.assertEqual((len(watch.turns()), set(watch.turns())), (256, set(range(14))))


class Turns(unittest.TestCase):
    """An off-by-one of a quarter or a day is another set of cells."""

    def test_a_cell_acts_twice_a_month(self):
        table, first = watch.turns(), FEB // 360
        seen = [cell for quarter in range(first, first + 112) for cell in watch.due(quarter, 1024, table)]
        self.assertEqual({seen.count(cell) for cell in range(1024)}, {2})

    def test_the_part_of_the_day_and_the_day_decide(self):
        table = watch.turns()
        due = watch.due(FEB // 360, 1024, table)
        self.assertEqual({cell % 4 for cell in due}, {1}, "the first quarter of a day is number 1")
        self.assertEqual({table[cell & 255] for cell in due}, {1}, "the first day is day 1")
        self.assertEqual({cell % 4 for cell in watch.due(FEB // 360 + 3, 1024, table)}, {0})
        self.assertFalse(due & watch.due(FEB // 360 + 1, 1024, table))
        self.assertEqual(due, watch.due(FEB // 360 + 56, 1024, table), "fourteen days on")

    def test_a_changed_cell_is_one_whose_prices_changed(self):
        before = bytes(3 * watch.CELL_BYTES)
        after = bytearray(before)
        after[watch.CELL_BYTES + 5] = 1
        after[2 * watch.CELL_BYTES + watch.PRICE_BYTES] = 1
        self.assertEqual(watch.changed_cells(before, bytes(after)), {1})


class Memory:
    """What a process holds, for a watch: a moving clock."""

    def __init__(self, frames):
        self.frames, self.at, self.reads = frames, 0, 0

    def seek(self, address):
        self.at = address

    def read(self, size):
        frame = self.frames[min(self.reads // 3, len(self.frames) - 1)]
        self.reads += 1
        return struct.pack("<d", frame[2]) if size == 8 else struct.pack("<I", frame[0] if self.at == 1 else frame[1])


class Watching(unittest.TestCase):
    def test_each_change_is_kept_once_until_the_minute(self):
        memory = Memory([(5, 1, 0.0), (5, 1, 0.0), (6, 1, 0.0), (6, 2, 7.0), (9, 2, 7.0)])
        seen = watch.watch(memory, 1, 2, [("cash", 3)], 9, 10)
        self.assertEqual(seen["names"], ["minutes", "random", "cash"])
        self.assertEqual([entry[1:] for entry in seen["entries"]], [[5, 1, 0.0], [6, 1, 0.0], [6, 2, 7.0], [9, 2, 7.0]])
        self.assertIsNone(watch.watch(Memory([(5, 1, 0.0)]), 1, 2, [("cash", 3)], 9, 0.01))

    def test_a_watch_goes_on_after_its_minute_when_told(self):
        frames = [(5, 1, 0.0), (9, 1, 0.0), (9, 2, 0.0)]
        ends = [watch.watch(Memory(frames), 1, 2, [("cash", 3)], 9, 10, after, iter(range(100)).__next__)["entries"][-1][2] for after in (0, 3)]
        self.assertEqual(ends, [1, 2])

    def test_a_record_is_known_by_its_number_and_its_name(self):
        data = bytearray(200_000)
        for at, number in ((100, 3), (50_000, 4)):
            struct.pack_into("<I", data, at, number)
            data[at + 4:at + 10] = b"Great\0"
        struct.pack_into("<I", data, 90_000, 1)
        data[90_008:90_015] = b"George\0"
        memory = io.BytesIO(bytes(0x1000) + bytes(data))
        found = watch.find_records(memory, [(0x1000, 0x1000 + len(data))], (3, "Great"), (1, "George"))
        self.assertEqual(found, {"company": [0x1000 + 100], "player": [0x1000 + 90_000]})


def month_turn():
    """A made-up watch over a month's turn that keeps every rule."""
    seeds = [0x1234]
    for _ in range(9):
        seeds.append(watch.draw(seeds[-1]))
    fresh = watch.day_seed(seeds[8], FEB, 1)
    return {"names": NAMES, "seconds": 1.0, "entries": [
        [0, FEB - 366, seeds[0], 0.0, 10.0], [7, FEB - 361, seeds[3], 0.0, 10.0], [7, FEB - 300, seeds[3], 0.0, 10.0],
        [7, FEB - 6, seeds[3], 0.0, 10.0], [7, FEB - 6, seeds[4], 0.0, 10.0], [7, FEB - 1, seeds[6], 0.0, 10.0],
        [18, FEB, seeds[6], -5.0, 5.0], [7, FEB, seeds[8], -5.0, 5.0], [7, FEB, fresh, -5.0, 5.0], [7, FEB + 9, fresh, -5.0, 5.0]]}


class Rules(unittest.TestCase):
    def setUp(self):
        self.watched = month_turn()

    def judged(self):
        table = watch.turns()
        grid = {"cells": 1024, "turns": table, "quarters": [[FEB // 360, sorted(watch.due(FEB // 360, 1024, table))]]}
        run = {"watches": {"month-1": order.with_turns(self.watched)}, "grids": {"month-1": order.read_cells(grid)}}
        return {name: (rule["tried"], rule["refuted"]) for name, rule in order.judge(run).items()}

    def test_a_watch_that_keeps_them(self):
        self.assertEqual(self.judged(), {"quarters": (2, 0), "reseed": (1, 0), "turn": (1, 0), "still": (1, 0), "turns": (1, 0), "cells": (1, 0), "undue": (1, 0)})
        seen = order.read_watch(self.watched)
        self.assertEqual(seen["draws"], {"1829-01-28 18:00": 3, "1829-02-01 00:00": 5}, "a draw seen with the old minute is the next quarter's")
        self.assertEqual(seen["money"][0]["changed"], ["overhead", "cash"])

    def test_a_draw_in_the_middle_of_a_quarter(self):
        self.watched["entries"].insert(3, [7, FEB - 300, watch.draw(self.watched["entries"][2][2]), 0.0, 10.0])
        self.watched["entries"].insert(4, [7, FEB - 200, self.watched["entries"][3][2], 0.0, 10.0])
        self.assertEqual(self.judged()["quarters"][1], 1)

    def test_a_reseeding_by_another_minute_or_another_day(self):
        for minutes, day in ((FEB - 1, 1), (FEB, 28), (FEB, 0), (FEB + 1440, 1)):
            with self.subTest(minutes=minutes - FEB, day=day):
                self.watched = month_turn()
                for entry in self.watched["entries"][-2:]:
                    entry[2] = watch.day_seed(self.watched["entries"][-3][2], minutes, day)
                self.assertEqual(self.judged()["reseed"], (1, 1))

    def test_money_that_moves_before_the_date_or_with_a_draw(self):
        self.watched["entries"][5][3:] = [-5.0, 5.0]
        judged = self.judged()
        self.assertEqual(judged["turn"], (1, 1), "a boundary whose money moved early is counted, and against the rule")
        self.assertEqual(judged["still"], (1, 0), "in the old month's last minute, and with no draw between: one state")
        self.watched = month_turn()
        self.watched["entries"][6][2] = watch.draw(self.watched["entries"][6][2])
        self.assertEqual((self.judged()["turn"], self.judged()["still"]), ((1, 1), (1, 1)))

    def test_a_reseeding_first_seen_with_the_new_minute(self):
        entries = self.watched["entries"]
        entries[7][2] = entries[8][2] = entries[9][2] = watch.day_seed(entries[5][2], FEB, 1)
        del entries[6]
        self.assertEqual(self.judged()["reseed"], (1, 0))

    def test_the_money_and_the_date_apart_with_no_draw(self):
        entries = self.watched["entries"]
        entries.insert(6, [7, FEB - 1, entries[5][2], -5.0, 5.0])
        self.assertEqual((self.judged()["turn"], self.judged()["still"]), ((1, 1), (1, 0)), "the whole of it before the date")
        self.watched = month_turn()
        self.watched["entries"][6][3:] = [-5.0, 10.0]
        self.watched["entries"].insert(7, [7, FEB, self.watched["entries"][6][2], -5.0, 5.0])
        self.assertEqual((self.judged()["turn"], self.judged()["still"]), ((1, 1), (1, 0)), "a second change after the date")

    def test_money_in_two_samples_and_money_that_does_not_move(self):
        self.watched["entries"].insert(6, [7, FEB - 1, self.watched["entries"][5][2], -5.0, 10.0])
        self.assertEqual((self.judged()["turn"], self.judged()["still"]), ((1, 1), (1, 0)))
        self.watched = month_turn()
        self.watched["entries"].insert(6, [7, FEB - 1, watch.draw(self.watched["entries"][5][2]), -5.0, 10.0])
        self.watched["entries"].insert(7, [7, FEB - 1, watch.draw(self.watched["entries"][6][2]), -5.0, 10.0])
        self.assertEqual(self.judged()["still"], (1, 1), "a draw between the money and the date")
        self.watched = month_turn()
        for entry in self.watched["entries"]:
            entry[3:] = [0.0, 10.0]
        self.assertEqual((self.judged()["turn"], self.judged()["still"]), ((1, 1), (1, 1)), "an idle turn passed for one that was seen")

    def test_cells_a_quarter_too_early_or_too_late(self):
        table = watch.turns()
        for by in (-1, 1, 4, -4):
            grid = {"cells": 1024, "turns": table, "quarters": [[FEB // 360, sorted(watch.due(FEB // 360 + by, 1024, table))]]}
            quarter = order.read_cells(grid)["quarters"][0]
            self.assertGreater(quarter["not_due"], 0, by)
            self.assertGreater(quarter["due_and_unchanged"], 0, by)
        due = sorted(watch.due(FEB // 360, 1024, table))
        for changed, undue in ((due[1:], 0), (sorted({*due, 0, 3}), 1)):
            seen = order.read_cells({"cells": 1024, "turns": table, "quarters": [[FEB // 360, changed]]})
            judged = order.judge({"watches": {}, "grids": {"g": seen}})
            self.assertEqual((judged["cells"], judged["undue"]), ({"tried": 1, "refuted": 1}, {"tried": 1, "refuted": undue}))
        self.assertFalse(order.read_cells({"cells": 4, "turns": table[::-1], "quarters": []})["turns_fit"])


class WholeRun(unittest.TestCase):
    def setUp(self):
        held = tempfile.TemporaryDirectory()
        self.addCleanup(held.cleanup)
        self.folder = Path(held.name, "q", "vanilla-105")
        (self.folder / "saves").mkdir(parents=True)
        table = watch.turns()
        self.files = {"watch": month_turn(), "cells": {"cells": 1024, "turns": table, "quarters": [
            [FEB // 360, sorted(watch.due(FEB // 360, 1024, table))]]}}
        self.record = {"driver_status": 0, "input": {"name": "in"}, "boundaries": [{}],
                       "run": {"failed": None, "installation_unchanged": True, "executable_sha256": "e"}}

    def derive(self):
        for kind, seen in self.files.items():
            (self.folder / "saves" / f"{kind}-month-1.json").write_text(json.dumps(seen))
        (self.folder / "replay.json").write_text(json.dumps(self.record))
        with contextlib.redirect_stdout(io.StringIO()), contextlib.redirect_stderr(io.StringIO()):
            code = order.main([str(self.folder)])
        return code, order.derive([self.folder])

    def test_a_whole_run_is_measured(self):
        code, out = self.derive()
        self.assertEqual((code, out["status"], out["reasons"]), (0, "measured", []))
        self.assertEqual(out["rules"]["reseed"], {"tried": 1, "refuted": 0})

    def test_what_is_not_whole_is_not(self):
        for change, why in ((lambda: self.record.update(driver_status=3), "did not end well"),
                            (lambda: self.record["run"].update(failed="watch: too late"), "watch: too late"),
                            (lambda: self.record["run"].update(installation_unchanged=False), "did not end well"),
                            (lambda: self.files["cells"].update(quarters=[]), "nothing to try cells, undue on"),
                            (lambda: self.record["boundaries"].append({}), "no watch-month-2.json")):
            with self.subTest(why=why):
                self.setUp()
                change()
                code, out = self.derive()
                self.assertEqual((code, out["status"]), (1, "incomplete"))
                self.assertTrue([said for said in out["reasons"] if why in said], out["reasons"])
                self.assertNotIn("rules", out)


if __name__ == "__main__":
    unittest.main()

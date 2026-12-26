#!/usr/bin/env python3
"""Tests of tools/event-case.py on made-up saves. No game file."""

import contextlib
import importlib.util
import io
import struct
import sys
import tempfile
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("event_case", HERE / "event-case.py")
ec = importlib.util.module_from_spec(spec)
spec.loader.exec_module(ec)

CASE = ((4, 2, [(39, 5, ec.SET, None)]), (7, 3, [(40, 4, ec.ADD, 2), (8, -1, ec.SET, None)]))


def made_up(effects=None):
    """Three events, the second with a named condition and effect, and their inventory."""
    effects = effects or {4: 1, 5: 1, 7: 2}
    out = bytearray(b"before")
    for slot in effects:
        blob = bytearray(b"\x07" * ec.BLOB)
        struct.pack_into("<i", blob, 0x14, slot)
        out += b"\0" * 6 + struct.pack("<H", ec.BLOB) + blob
    end = len(out)
    out += struct.pack("<I", 0x4e9a)
    for slot, count in effects.items():
        named = b"n" * 100 if slot == 5 else b""
        kind = 0x6a if slot == 5 else 66
        out += struct.pack("<Ii", 0x526f, 1) + struct.pack("<iBiiBii", 133 if slot == 5 else 60, 4, 0, 184006, 2, -1, -1) + named + struct.pack("<I", 0x4eb8)
        out += struct.pack("<i", count) + (struct.pack("<iiBii", kind, 10, 2, -1, -1) + b"s" * 28 + named) * count + bytes(12) + struct.pack("<I", 0x4eb9)
    return bytes(out + struct.pack("<I", 0x4e9b) + b"after"), {"records": len(effects), "end_offset": end}


def played(program, economy=(2, 2, 2, 2, 2, 2, 2, 2)):
    should = ec.SHOULD[program]
    return [{"month": [1829, month + 1], "economy": economy[month], "variables": [should["set"][month], should["added"][month], should["set_again"][month], 0]}
            for month in range(ec.MONTHS)]


class Authoring(unittest.TestCase):
    def test_the_events_are_rewritten_in_place_and_nothing_else(self):
        data, events = made_up()
        new = ec.author(data, events, CASE)
        self.assertEqual((len(new), new[:6], new[-5:]), (len(data), b"before", b"after"))
        first, second, third = (6 + number * (ec.BLOB + ec.HEAD) + ec.HEAD for number in range(3))
        self.assertEqual(new[second - 8:second + ec.BLOB], data[second - 8:second + ec.BLOB])
        for at in (first, third):
            self.assertEqual((new[at + 0x7ee], new[at + 0x7ef], new[at + 0x7f4], new[at + 0x7fb]), (3, 2, 2, 1))
            self.assertEqual([struct.unpack_from("<i", new, at + field)[0] for field in (0x7f0, 0x7f5, 0x7ff, 0x81f)], [0, 1, 0, 0])
            self.assertEqual(new[at + 0x18:at + 0x7ee], data[at + 0x18:at + 0x7ee])
        parts = ec.lists(new, events["end_offset"], [4, 5, 7])
        effect = lambda at: struct.unpack_from("<iiBii", new, at)
        self.assertEqual(struct.unpack_from("<iBii", new, parts[4][0][0]), (60, 0, 0, 182902))
        self.assertEqual(effect(parts[4][1][0]), (39, 5, 4, -1, -1))
        self.assertEqual([effect(at) for at in parts[7][1]], [(40, 4, 2, 0, 2), (8, -1, 4, -1, -1)])
        self.assertEqual(ec.lists(data, events["end_offset"], [4, 5, 7]), parts, "no place moved")

    def test_a_case_may_name_its_year_and_whom_a_list_applies_to(self):
        data, events = made_up()
        new = ec.author(data, events, ((4, 2, [(23, 1, 1, None)], 3), CASE[1]), 1851)
        first, third = (6 + number * (ec.BLOB + ec.HEAD) + ec.HEAD for number in (0, 2))
        self.assertEqual((new[first + 0x7fb], new[third + 0x7fb]), (3, 1))
        parts = ec.lists(new, events["end_offset"], [4, 5, 7])
        self.assertEqual(struct.unpack_from("<iBii", new, parts[4][0][0]), (60, 0, 0, 185102))

    def test_events_that_do_not_fit_are_refused(self):
        for effects in ({4: 2, 5: 1, 7: 2}, {4: 1, 5: 1}):
            with self.assertRaises(ec.Unfit):
                ec.author(*made_up(effects), CASE)
        data, events = made_up()
        with self.assertRaisesRegex(ec.Unfit, "names"):
            ec.author(data, events, ((5, 2, [(39, 5, ec.SET, None)]),))
        with self.assertRaises(ec.Unfit):
            ec.author(data[:-9] + b"\0\0\0\0after", events, CASE)
        with self.assertRaises(ec.Unfit):
            ec.author(data, {**events, "end_offset": events["end_offset"] - 1}, CASE)
        twice = bytearray(data)
        struct.pack_into("<i", twice, 6 + ec.BLOB + 2 * ec.HEAD + 0x14, 4)
        with self.assertRaisesRegex(ec.Unfit, "records"):
            ec.author(twice, events, CASE)

    def test_the_case_and_what_it_should_show_are_one(self):
        """The two rules worked through CASE give SHOULD: 1.05 undoes a set with 0, 1.06 with the value before."""
        for program, should in ec.SHOULD.items():
            values, undo, rows = {39: 0, 40: 0, 41: 0}, [], []
            for month in range(1, ec.MONTHS + 1):
                for due, kind, how, value in undo:
                    if due == month:
                        values[kind] = values[kind] - value if how == ec.ADD else value
                for _, when, effects in ec.CASE:
                    for kind, value, action, lasts in effects if when == month and effects[0][0] != ec.ECONOMY else ():
                        if lasts:
                            undo.append((month + lasts, kind, action, value if action == ec.ADD else values[kind] if program == "106" else 0))
                        values[kind] = values[kind] + value if action == ec.ADD else value
                rows.append(dict(values))
            self.assertEqual({name: [row[kind] for row in rows] for kind, name in ((39, "set"), (40, "added"), (41, "set_again"))}, should, program)


class Reading(unittest.TestCase):
    def results(self, program, run):
        found = ec.says(run, program)
        return [*(one["result"] for one in found["variables"].values()), found["below_nothing"]["result"]]

    def test_what_each_program_should_show(self):
        fell = (2, 2, 2, 0, 0, 0, 0, 0)
        self.assertEqual(self.results("105", played("105")), ["holds"] * 4)
        self.assertEqual(self.results("106", played("106", fell)), ["holds"] * 4)
        self.assertEqual(self.results("105", played("106", fell)), ["refuted", "holds", "refuted", "refuted"])
        self.assertEqual(self.results("106", played("105")), ["refuted", "holds", "refuted", "refuted"])
        self.assertEqual(self.results("106", played("106", (2, 2, 1, 0, 0, 0, 0, 0)))[3], "not-seen")
        self.assertEqual(self.results("106", played("106", (2, 2, 2, 1, 0, 0, 0, 0)))[3], "refuted")

    def test_a_month_missing_or_a_program_missing_is_refused(self):
        with self.assertRaises(ec.Unfit):
            ec.says(played("105")[:-1], "105")
        with self.assertRaises(ec.Unfit):
            ec.told({"105-1": played("105"), "105-2": played("105")})

    def test_the_save_and_the_artifact(self):
        with tempfile.TemporaryDirectory() as tmp, contextlib.redirect_stderr(io.StringIO()):
            for program in ("105", "106"):
                folder = Path(tmp, f"{program}-1")
                folder.mkdir()
                for number, one in enumerate(played(program), 1):
                    data = bytearray(ec.save_state.SCENARIO + 0x200)
                    struct.pack_into("<HB", data, ec.save_state.SCENARIO + 0xd, *one["month"])
                    struct.pack_into("<i", data, ec.save_state.SCENARIO + 0x2d, one["economy"])
                    struct.pack_into("<4i", data, ec.save_state.SCENARIO + 0x126, *one["variables"])
                    (folder / f"m{number}.gms").write_bytes(data)
                    self.assertEqual(ec.seen(data), one)
            runs, out = [str(Path(tmp, "105-1")), str(Path(tmp, "106-1"))], Path(tmp, "told.json")
            self.assertEqual(ec.main(["read", *runs, "--out", str(out)]), 0)
            self.assertEqual(ec.main(["read", *runs, "--check", str(out)]), 0)
            out.write_text(out.read_text().replace("holds", "refuted", 1))
            self.assertEqual(ec.main(["read", *runs, "--check", str(out)]), 1)

    def test_the_stage_has_a_save_for_each_month(self):
        lines = ec.stage()
        self.assertEqual([line.split()[-1] for line in lines if line.startswith("keep")], [f"{{name}}-m{month}" for month in range(1, 9)])
        self.assertEqual([line for line in lines if line.startswith("waitdate")][:2], ["waitdate 1829-01-28 180", "waitdate 1829-02-01 60"])


if __name__ == "__main__":
    unittest.main()

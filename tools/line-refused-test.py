#!/usr/bin/env python3
"""Tests of tools/line-refused.py on made-up records. No game file."""

import importlib.util
import struct
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("line_refused", HERE / "line-refused.py")
lr = importlib.util.module_from_spec(spec)
spec.loader.exec_module(lr)
OLD, NEW = (500000, 1880, 0.15), (500000, 1881, 0.11)


def record(founded=1850, **lines):
    """A company's books: l14=280000 is line 14 now, l2_1=9 line 2 a year ago."""
    out = bytearray(lr.save_state.COMPANY)
    struct.pack_into("<H", out, lr.FOUNDED, founded)
    for name, value in lines.items():
        number, _, ago = name[1:].partition("_")
        struct.pack_into("<d", out, lr.LEDGER + 88 * int(number) + 8 * int(ago or 0), value)
    return bytes(out)


STANDS = {"l14": 280000, "l15": 772000, "l16": 90000}


class Rating(unittest.TestCase):
    def test_a_company_without_a_debt(self):
        """All safe and all sound: (10 + 20) / 3, less two points for its youth, and 6 at most."""
        self.assertEqual(lr.rating(record(**STANDS), [], 500000, 1851, 2, 0), 6)
        self.assertAlmostEqual(lr.rating(record(1847, **STANDS), [], 500000, 1851, 0, 0), 8 - 0.5)

    def test_what_is_owed_against_what_there_is(self):
        """$500,000 of $2,000,000 is a quarter: sound 9; nothing earned: safe 4 for four years."""
        one = record(l14=1000000)
        self.assertAlmostEqual(lr.rating(one, [OLD], 1000000, 1851, 2, 0), ((9 + 4) / 2 + 2 * 9 * 4 / 10) / 3 - 2)

    def test_a_little_owed(self):
        """$500,000 of $2,200,000: sound a little over 9."""
        self.assertAlmostEqual(lr.rating(record(l14=700000), [OLD], 1500000, 1851, 2, 0), (((10 - 20 / 22) + 4) / 2 + 2 * (10 - 20 / 22) * 4 / 10) / 3 - 2)

    def test_last_years_earnings_without_the_interest(self):
        """$750,000 a year ago counts four parts of ten: $300,000 is four times the interest, safe 9."""
        one = record(l14=1000000, l2_1=750000, l9_1=-400000)
        self.assertAlmostEqual(lr.rating(one, [OLD], 1000000, 1851, 2, 0), min(6, ((9 + 9.4) / 2 + 2 * 9 * 9.4 / 10) / 3 - 2))

    def test_a_small_book_and_an_old_company(self):
        self.assertAlmostEqual(lr.rating(record(l14=900000), [], 0, 1851, 2, 0), min(6, 10 - 1 - 2))
        self.assertAlmostEqual(lr.rating(record(l14=400000), [], 0, 1851, 2, 0), 10 - 6 - 2)
        with self.assertRaises(lr.Unfit):
            lr.rating(record(1840), [], 0, 1851, 2, 0)

    def test_it_is_rounded_and_cut_off(self):
        self.assertEqual([lr.rounded(value) for value in (4.49, 4.5, -3, 12)], [4, 5, 0, 10])


class Money(unittest.TestCase):
    def test_the_old_bonds_are_repaid_before_the_new_are_asked_for(self):
        """The second of two is asked for with the first already there, and so is dearer or the same."""
        one = record(**{**STANDS, "l15": 1148000, "l14": 360000})
        first, second = lr.exchanged(one, [NEW, NEW], 400000, 1851, 2)
        self.assertEqual(first, round(0.07 + (10 - lr.rounded(lr.rating(one, [], 400000 - 980000, 1851, 2, 500000))) / 100, 3))
        self.assertEqual(second, round(0.07 + (10 - lr.rounded(lr.rating(one, [NEW], 400000 - 490000, 1851, 2, 500000))) / 100, 3))

    def test_what_a_line_may_cost(self):
        rich = record(l14=5000000)
        self.assertEqual(lr.allowed(rich, [], 300000, 1851, 2, 100), (300000 + 1200000, True, 1500000 + 150000), "a rating of 6, and one better")
        self.assertEqual(lr.allowed(rich, [], 40000, 1851, 2, 100), (40000, True, 190000), "the bank is not asked under $50,000")
        poor = record(l14=100000)
        self.assertEqual(lr.allowed(record(l14=600000), [], 0, 1851, 2, 100), (0, False, -100000), "a rating of 4")
        self.assertEqual(lr.allowed(poor, [], 300000, 1851, 2, 200), (400000, False, 300000))


class Told(unittest.TestCase):
    def game(self, **after):
        one = {"next": 5, "nothing": 0, "failed": [], "cash": 300000.0, "owed": 0, "spend": 100, "extend": 100, "bonds": [], "record": record(**STANDS)}
        save = lambda **changed: {"minutes": 0, "year": 1851, "economy": 2, "companies": {2: {**one, **changed}}}
        return lr.told({"g": [(1, save()), (2, save(**after))]})["games"]["g"]

    def test_the_test_that_refused(self):
        why = lambda **after: self.game(next=9, **after)["looks"][0]["refused"]
        self.assertEqual([why(), why(nothing=1), why(nothing=1, failed=[27]), why(failed=[27])], ["money or size", "no town worth it", "the way or its price", "money or size"])

    def test_a_month_without_a_look(self):
        self.assertEqual((self.game()["looks"], self.game()["months_without_a_look"], self.game()["result"]), ([], 1, "holds"))
        self.assertEqual((self.game(nothing=1)["set_without_a_look"], self.game(nothing=1)["result"]), ([[2, 2]], "refuted"))

    def test_the_characters_table(self):
        program = bytearray(0x400)
        struct.pack_into("<I", program, 0x3c, 0x80)
        struct.pack_into("<H", program, 0x86, 1)
        struct.pack_into("<4I", program, 0x98 + 8, 0x1000, lr.TABLE - lr.BASE - 0x100, 0x200, 0x200)
        struct.pack_into("<2i", program, 0x300 + 39 * 2 + 0x10, 85, 200)
        self.assertEqual(lr.characters(bytes(program))(2), (85, 200))


if __name__ == "__main__":
    unittest.main()

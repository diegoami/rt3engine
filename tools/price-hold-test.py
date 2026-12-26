#!/usr/bin/env python3
"""Tests of tools/price-hold.py on made-up stations. No game file."""

import contextlib
import importlib.util
import io
import struct
import tempfile
import unittest
from pathlib import Path
from unittest import mock

HERE = Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("price_hold", HERE / "price-hold.py")
ph = importlib.util.module_from_spec(spec)
spec.loader.exec_module(ph)


def station(**marks):
    """A station's record with, by cargo, where it went and when: c2=(7, 100)."""
    out = bytearray(ph.STATION)
    for cargo in range(40):
        struct.pack_into("<i", out, ph.TAKEN + 4 * cargo, -1)
    for name, (there, taken) in marks.items():
        struct.pack_into("<i", out, ph.WENT + 4 * int(name[1:]), there)
        struct.pack_into("<i", out, ph.TAKEN + 4 * int(name[1:]), taken)
    return bytes(out)


class Pairs(unittest.TestCase):
    PRICES = {3: [0, 0, 9000, 5000], 7: [0, 0, 8000, 100]}

    def of(self, record, clock=1000):
        return ph.pairs({3: record, 7: station()}, self.PRICES, clock)

    def test_the_price_against_the_one_there(self):
        self.assertEqual(self.of(station(c2=(7, 100))), [{"cargo": 2, "from": 3, "to": 7, "taken": 100, "held": True, "above": 1000}])
        self.assertEqual(self.of(station(c3=(7, 100)))[0]["above"], 1000, "$4,000 there at the least")

    def test_the_months_run_out_at_24(self):
        self.assertEqual(24 * ph.save_state.MONTH, ph.HELD)
        for clock, held in ((100 + ph.HELD - 1, True), (100 + ph.HELD, False)):
            self.assertEqual(self.of(station(c2=(7, 100)), clock)[0]["held"], held)

    def test_no_mark_and_no_station_there(self):
        self.assertEqual(self.of(station()), [])
        self.assertEqual(self.of(station(c2=(7, 0))), [])
        self.assertEqual(self.of(station(c2=(8, 100))), [])


class Told(unittest.TestCase):
    def result(self, program, *found):
        ones = [{"cargo": 2, "from": 3, "to": 7, "taken": 1, "held": held, "above": above} for held, above in found]
        return ph.told(program, {"g": [(1, ones)]})["games"]["g"]

    def test_the_results(self):
        self.assertEqual([self.result("105", *found)["result"] for found in ([(True, 0), (False, 9)], [(True, 1)], [(False, 9)])], ["holds", "refuted", "not-seen"])
        self.assertEqual([self.result("106", *found)["result"] for found in ([(True, 0), (False, 9)], [(True, 1)])], ["not-seen", "holds"])

    def test_the_counts(self):
        one = self.result("105", (True, 0), (True, -5), (True, 4), (False, 3), (False, 0))
        self.assertEqual((one["within_24_months"], one["as_high_as_there"], len(one["above"]), one["after_24_months"], one["after_and_above"]), (3, 1, 1, 2, 1))

    def test_an_artifact_that_differs_is_told(self):
        with tempfile.TemporaryDirectory() as tmp, mock.patch.object(ph, "read", lambda folder: [(1, [])]), contextlib.redirect_stderr(io.StringIO()):
            out = Path(tmp, "a.json")
            self.assertEqual([ph.main(["105", tmp, "--out", str(out)]), ph.main(["105", tmp, "--check", str(out)]), ph.main(["106", tmp, "--check", str(out)])], [0, 0, 1])


if __name__ == "__main__":
    unittest.main()

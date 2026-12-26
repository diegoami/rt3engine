#!/usr/bin/env python3
"""Tests of tools/level-rivals.py on made-up games. No game file."""

import contextlib
import importlib.util
import io
import json
import tempfile
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("level_rivals", HERE / "level-rivals.py")
lr = importlib.util.module_from_spec(spec)
spec.loader.exec_module(lr)


def company(number, towns, track, stations=280000, **books):
    return {"id": number, "towns": {str(town): {} for town in towns}, "stands_at": {"track": track, "stations": stations}, "books": books}


def game(*months, first=11):
    """Saves a month apart from November on; the third is of January."""
    dates = ("1850-11-01", "1850-12-01", "1851-01-01")
    return {"months": {str(first + at): {"date": date, "companies": list(companies)} for at, (date, companies) in enumerate(zip(dates, months))}}


NORMAL = game([company(2, (94, 87), 771934)])


class Lines(unittest.TestCase):
    def result(self, level, *companies):
        return lr.told(level, game(companies), [NORMAL])

    def test_the_same_towns_are_set_beside_one_another(self):
        found = self.result(3, company(5, (87, 94), 694600), company(4, (1, 2), 5))
        self.assertEqual([row["result"] for row in found["lines"]], ["holds", "no line to set beside"])
        self.assertEqual((found["track"], found["lines"][0]["by"]), ("holds", 0.89982))

    def test_a_price_or_a_station_that_is_off(self):
        self.assertEqual(self.result(3, company(2, (87, 94), 771934))["track"], "refuted")
        self.assertEqual(self.result(3, company(2, (87, 94), 694741, 252000))["track"], "refuted")
        self.assertEqual(self.result(3, company(2, (1, 2), 9))["track"], "not-seen")

    def test_the_rows(self):
        self.assertEqual([self.result(level, company(2, (87, 94), round(771934 * by)))["track"] for level, by in enumerate((1, 1, 0.95, 0.9))], ["holds"] * 4)


class Upkeep(unittest.TestCase):
    def played(self, december=-2700.0, january=-2700.0):
        one = lambda track: company(2, (1, 2), 720000, 0, track_maintenance=track)
        return lr.told(3, game([one(0)], [one(december)], [one(january)]), [NORMAL])

    def test_a_months_charge_and_january_beginning_anew(self):
        found = self.played()
        self.assertEqual((found["upkeep"], found["charges"], found["charges_off"]), ("holds", 4, []))

    def test_a_charge_that_is_off(self):
        self.assertEqual(self.played(december=-3000.0)["charges_off"], [[12, 2, "track", 3000.0, 2700.0]])
        self.assertEqual(self.played(january=-5400.0)["upkeep"], "refuted")

    def test_the_month_of_the_founding_is_not_judged(self):
        self.assertEqual(lr.told(3, game([], [company(2, (1, 2), 720000)]), [NORMAL])["upkeep"], "not-seen")


class Command(unittest.TestCase):
    def test_an_artifact_that_differs(self):
        with tempfile.TemporaryDirectory() as tmp, contextlib.redirect_stderr(io.StringIO()):
            path, out = Path(tmp, "g.json"), Path(tmp, "a.json")
            path.write_text(json.dumps(NORMAL))
            ask = lambda level, how: lr.main([level, str(path), "--beside", str(path), how, str(out)])
            self.assertEqual([ask("Normal", "--out"), ask("Normal", "--check"), ask("Expert", "--check")], [0, 0, 1])


if __name__ == "__main__":
    unittest.main()

#!/usr/bin/env python3
"""Tests of tools/event-property.py on made-up saves. No game file."""

import copy
import importlib.util
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("event_property", HERE / "event-property.py")
ep = importlib.util.module_from_spec(spec)
spec.loader.exec_module(ep)


def save(date):
    train = {"owner": 2, "bought": 1850, "vehicles": ["L", "T", "Box"], "stops": [1, 2], "next": 0, "loads": [[8, 0.5]]}
    return {"date": date, "player": 1, "pieces": [[1, 2], [2, 2], [3, 3]], "stations": [[1, 2, "Sml"], [2, 2, "Med"]], "works": [[3, "Mill"]],
            "trains": [train], "placed": [["House", 1.0, 2.0], ["House", 1.0, 2.0], ["Mill", 3.0, 4.0]],
            "books": {"1": {"cash": 100.0, "track": 0.0}, "2": {"cash": 50.0, "track": 10.0}}}


def saves():
    out = {}
    for month in ep.MONTHS:
        out[f"b{month}"], out[f"a{month}"] = save(f"1851-{month - 1:02}-28 01:00"), save(f"1851-{month:02}-01 01:00")
    return out


class Reading(unittest.TestCase):
    def test_a_turn_that_changes_nothing(self):
        month = ep.told(saves())["months"]["earthquake"]
        self.assertEqual(month["before"], month["after"])
        self.assertEqual(month["after"], {"pieces": {"2": 2, "3": 1}, "stations": {"2": 2}, "works": {"3": 1}, "trains": {"2": 1}})
        self.assertEqual((month["gone"], month["books"], month["trains_same"], month["buildings"], month["stayed"]), ([], {}, True, [3, 3], 3))

    def test_what_went_and_what_moved_is_told(self):
        held = saves()
        after = held["a3"]
        after["trains"][0]["owner"] = 1
        after["pieces"] = [[1, 1], [2, 1], [3, 1]]
        after["placed"] = after["placed"][1:] + [["Barn", 0.0, 0.0]]
        after["books"]["2"]["track"] = 4.5
        month = ep.told(held)["months"]["confiscate"]
        self.assertEqual((month["after"]["trains"], month["after"]["pieces"]), ({"1": 1}, {"1": 3}))
        self.assertEqual((month["gone"], month["stayed"], month["books"]), (["House"], 2, {"2": {"track": -5.5}}))
        self.assertTrue(month["trains_same"], "an owner is no order")
        held["a3"]["trains"][0]["stops"] = [2, 1]
        self.assertFalse(ep.told(held)["months"]["confiscate"]["trains_same"])

    def test_the_other_case_is_one_month_alone(self):
        held = {tag: one for tag, one in saves().items() if tag in ("b2", "a2")}
        held["a2"]["placed"] = [["Barn", 0.0, 0.0]]
        months = ep.told(held, ep.EVERYTHING)["months"]
        self.assertEqual([(name, month["stayed"], month["buildings"]) for name, month in months.items()], [("destroy_all_of_nobody", 0, [3, 1])])

    def test_saves_of_other_days_are_refused(self):
        held = copy.deepcopy(saves())
        held["a4"]["date"] = "1851-04-02 00:00"
        with self.assertRaises(ep.Unfit):
            ep.told(held)


class Case(unittest.TestCase):
    def test_each_month_of_the_case_is_saved_before_and_after(self):
        lines = ep.stage()
        self.assertEqual([line.split("-")[-1] for line in lines if line.startswith("keep")], ["b2", "a2", "b3", "a3", "b4", "a4", "b5", "a5"])
        self.assertEqual({month for _, month, *_ in ep.CASE}, set(ep.MONTHS))
        self.assertEqual({month for _, month, *_ in ep.CASE_OF_ALL}, set(ep.EVERYTHING))
        self.assertEqual([line for line in lines if line.startswith("waitdate")][:2], ["waitdate 1851-01-28 240", "waitdate 1851-02-01 240"])

    def test_only_the_earthquake_is_for_the_whole_game(self):
        self.assertEqual([slot for slot, _, _, target in ep.CASE if target == ep.GAME], [4])


if __name__ == "__main__":
    unittest.main()

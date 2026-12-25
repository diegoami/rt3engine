#!/usr/bin/env python3
"""Tests of tools/cargo-trip.py on a made-up trip. No game file."""

import contextlib
import copy
import importlib.util
import io
import json
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

HERE = Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("cargo_trip", HERE / "cargo-trip.py")
ct = importlib.util.module_from_spec(spec)
spec.loader.exec_module(ct)

CARGO, OTHER = 8, 9
DAY = ct.DAY
TERMS = 1.13 * 1.15 * 1.15
VALUE = 8000 * TERMS
MOVING, STANDING = ct.keeps(0.2, False), ct.keeps(0.2, True)
# Bought at the opening, on its way on the 6th day, paid on the 12th, away again on the 24th.
LEFT, PAID, AWAY = 6, 12, 24


def station(name, price, stock, home, other=(50000, 0.9)):
    row = lambda value, second: [0] * CARGO + [value, second] + [0] * (ct.save_state.CARGOES - CARGO - 2)
    return {"name": name, "terms": 1.3, "price": row(price, other[0]), "stock": row(stock, other[1]), "home": row(home, 0)}


def trip():
    """The saves `built` and `bought`, then one a day."""
    kept, run = 1.0, []
    for at, day in enumerate([0, *range(AWAY + 2)]):
        moving = LEFT <= day < PAID or day >= AWAY
        if day and at:
            kept *= MOVING if moving else STANDING
        if day == AWAY - 5:
            kept = 1.0
        car = {"cargo": CARGO, "loads": 1.0, "value": VALUE if day < PAID else 500.0, "kept": kept, "cost": 100000.0}
        aboard = at > 0 and not PAID <= day < AWAY - 5
        paid = day >= PAID
        run.append({"minutes": ct.OPENED + day * DAY + 5, "level": 1, "trains": int(at > 0), "speed": 12.0 if moving else 0.0 if at else None,
                    "stations": [station("A", 100000, 1.2 if not at else 0.2, 0.5), station("B", 108000, 0.3 + paid, 0.1 + paid)],
                    "cars": [car] if aboard else [],
                    "books": {"cash": 5.0, "freight_revenue": 0.0, "loads_this_year": float(paid), "fuel": -float(day // 7), "train_maintenance": 0.0}})
    before = next(one for one in run if one["minutes"] == ct.OPENED + (PAID - 1) * DAY + 5)["cars"][0]
    for one in run:
        if one["books"]["loads_this_year"]:
            one["books"]["freight_revenue"] = before["value"] * before["kept"] * MOVING
    return run


def results(run):
    return {rule: found["result"] for rule, found in ct.judge(run)[1].items()}


class Judging(unittest.TestCase):
    def test_a_trip_by_the_rules_holds_them_all(self):
        dated, rules = ct.judge(trip())
        self.assertEqual({found["result"] for found in rules.values()}, {"holds"}, rules)
        self.assertEqual((dated["left"], dated["paid"], dated["away"]), ("1829-01-07 00:05", "1829-01-13 00:05", "1829-01-25 00:05"))
        self.assertEqual((rules["loading"]["between"], rules["value"]["price_there"]), ([5 * DAY, 6 * DAY], 108000))
        self.assertEqual((rules["keeping"]["days"], rules["keeping"]["standing"]), (11, 5))

    def broken(self, rule, change):
        run = trip()
        change(run)
        found = results(run)
        self.assertEqual(found.pop(rule), "refuted", rule)
        return found

    def test_each_rule_can_be_refuted_alone(self):
        def each(rule, change, also=()):
            left = self.broken(rule, change)
            self.assertEqual({name for name, result in left.items() if result != "holds"}, set(also), rule)

        def better(run):
            run[0]["stations"][1]["price"][OTHER] = 63000
        each("choice", better, {"cars"})
        def second(run):
            run[1]["cars"].append(copy.deepcopy(run[1]["cars"][0]))
        each("cars", second)
        def more(run):
            run[1]["stations"][0]["stock"][CARGO] = 0.21
        each("taking", more)
        def price(run):
            run[0]["stations"][1]["price"][CARGO] += 16
        each("value", price)
        def slow(run):
            run[1 + LEFT]["speed"] = 0.0
        each("loading", slow, {"keeping"})
        def lost(run):
            run[4]["cars"][0]["kept"] *= 0.99999
        each("keeping", lost)
        def paid(run):
            for one in run[1 + PAID:]:
                one["books"]["freight_revenue"] += 0.05
        each("pay", paid)
        def counted(run):
            for one in run[1 + PAID:]:
                one["books"]["loads_this_year"] += 0.01
        each("loads", counted)
        def put(run):
            run[1 + PAID]["stations"][1]["home"][CARGO] -= 0.2
        each("putting_down", put)
        def long(run):
            for one in run[4 + PAID:]:
                one["minutes"] += 9 * DAY
        self.assertEqual(self.broken("unloading", long)["pay"], "holds")

    def test_a_small_gain_takes_nothing(self):
        run = trip()
        run[0]["stations"][1]["price"][CARGO] = 101500
        self.assertEqual((results(run)["choice"], results(run)["cars"]), ("refuted", "refuted"), "$1,500 is not above the floor")
        run = trip()
        run[0]["stations"][0]["stock"][CARGO] = 0.49
        self.assertEqual(results(run)["choice"], "refuted", "less than half a load is not there")

    def test_the_pay_is_that_of_the_day_of_the_arrival(self):
        run = trip()
        before = run[PAID]["cars"][0]
        for one in run[1 + PAID:]:
            one["books"]["freight_revenue"] = before["value"] * before["kept"]
        found = ct.judge(run)[1]["pay"]
        self.assertEqual((found["result"], len(found["figured"])), ("holds", 2), "it came in before the day's turn")
        for one in run[1 + PAID:]:
            one["books"]["freight_revenue"] = before["value"] * before["kept"] * STANDING
        self.assertEqual(results(run)["pay"], "refuted", "it did not stand before it came in")

    def test_part_of_a_load_gains_its_part(self):
        run = trip()
        run[0]["stations"][0]["stock"][CARGO] = 0.6
        run[0]["stations"][0]["stock"][OTHER] = 1.0
        run[0]["stations"][1]["price"][OTHER] = 57000
        self.assertEqual(ct.judge(run)[1]["choice"]["best"], [[OTHER, 7000], [CARGO, 4800.0]])

    def test_a_train_that_leaves_early_or_stands_too_short_is_refuted(self):
        run = trip()
        run[LEFT]["speed"] = 3.0
        self.assertEqual(results(run)["loading"], "refuted")
        run = trip()
        for one in run[2 + PAID:]:
            one["speed"] = 9.0
        self.assertEqual(results(run)["unloading"], "refuted")

    def test_a_car_topped_up_is_not_held_against_the_keeping(self):
        run = trip()
        run[1]["cars"][0].update(loads=0.8, kept=0.9)
        self.assertEqual((ct.judge(run)[1]["keeping"]["result"], ct.judge(run)[1]["keeping"]["days"]), ("holds", 10))

    def test_what_the_saves_do_not_show_is_not_seen(self):
        run = trip()
        self.assertEqual(set(results([one for one in run if not one["cars"]]).values()), {"not-seen"})
        self.assertEqual({rule for rule, result in results(run[:4]).items() if result != "not-seen"}, {"choice", "cars", "taking", "value"})
        self.assertEqual({rule for rule, result in results(run[:10]).items() if result == "not-seen"}, {"pay", "loads", "putting_down", "unloading"})
        self.assertEqual(results(run[:20])["unloading"], "not-seen")
        run[1]["minutes"] += 1
        self.assertEqual((results(run)["taking"], results(run)["value"]), ("not-seen", "not-seen"), "the clock ran in between")


    def test_a_stock_fills_a_car_a_load_and_one_for_a_half(self):
        self.assertEqual([ct.wagons(stock) for stock in (0.49, 0.5, 1.2, 1.5, 3.0)], [0, 1, 1, 2, 3])


class Telling(unittest.TestCase):
    WATCHED = {"names": ["minutes", "random", "freight_revenue", "cash", "fuel"], "entries": [
        [0, 100, 1, 0.0, 50.0, 0.0], [9, 101, 1, 0.0, 50.0, 0.0], [9, 101, 1, 70.0, 50.0, 0.0], [9, 101, 1, 70.0, 120.0, 0.0], [9, 140, 2, 70.0, 119.0, -1.0]]}

    def test_the_watch_shows_when_the_pay_comes(self):
        watched = self.WATCHED
        self.assertEqual(ct.seen_paid(watched), [{"date": ct.save_state.date_of(101), "revenue": 70.0, "with": {"cash": 70.0}}])

    def test_a_pay_in_steps_or_with_another_line_is_not_at_once(self):
        def result(*entries):
            watched = {**self.WATCHED, "entries": [[0, 100, 1, 0.0, 50.0, 0.0], *entries]}
            return ct.told({"a": trip(), "b": trip()}, self.control(), watched)["watched"]["result"]
        self.assertEqual(result([9, 101, 1, 70.0, 120.0, 0.0]), "holds")
        self.assertEqual(result([9, 101, 1, 0.0, 49.0, 0.0]), "not-seen")
        self.assertEqual(result([9, 101, 1, 70.0, 120.0, -1.0]), "refuted")
        self.assertEqual(result([9, 101, 1, 70.0, 119.0, 0.0]), "refuted")
        self.assertEqual(result([9, 101, 1, 30.0, 80.0, 0.0], [9, 102, 1, 30.0, 80.0, 0.0], [9, 103, 1, 70.0, 120.0, 0.0]), "refuted")

    def test_a_run_is_read_in_the_order_it_was_played(self):
        with tempfile.TemporaryDirectory() as tmp:
            folder, reader = Path(tmp, "a"), Path(tmp, "reader.py")
            folder.mkdir()
            reader.write_text("import sys\nfor path in sys.argv[1:]:\n    print(open(path).read())\n")
            for tag, minutes, count in (("opened", 5, 0), ("built", 5, 2), ("bought", 5, 2), ("0101-06", 9, 2), ("0201-00", 12, 2)):
                (folder / f"a-{tag}.gms").write_text(json.dumps({"minutes": minutes, "stations": [tag] * count}))
            def read():
                with mock.patch.object(ct.save_state, "read", lambda path: None), mock.patch.object(ct, "held", lambda state, told, across: told):
                    return [one["stations"][0] for one in ct.read(folder, 80, [sys.executable, str(reader)])]
            self.assertEqual(read(), ["built", "bought", "0101-06", "0201-00"])
            (folder / "a-0201-00.gms").write_text(json.dumps({"minutes": 8, "stations": ["x", "y"]}))
            with self.assertRaises(ct.Unfit):
                read()

    def control(self):
        return [{**one, "cars": [], "trains": 0, "speed": None, "books": {**one["books"], "freight_revenue": 0.0}} for one in trip()]

    def test_a_pair_and_its_control(self):
        found = ct.told({"a": trip(), "b": trip()}, self.control())
        self.assertEqual((found["rules"]["pay"], found["runs"]["a"]["cargo"], len(found["control"]["rows"])), (["holds", "holds"], CARGO, len(trip())))
        with self.assertRaises(ct.Unfit):
            ct.told({"a": trip()}, trip())
        with self.assertRaises(ct.Unfit):
            ct.told({"a": trip()}, [{**self.control()[0], "trains": 1}])

    def test_the_months_turn(self):
        run = trip()
        run[-1]["minutes"] = ct.OPENED + 29 * DAY
        run[-1]["books"]["cash"] = 3.0
        self.assertEqual([month["changed"] for month in ct.months(run)], [{"cash": -2.0}])

    def test_the_trains_own_charges_and_what_it_leaves_behind(self):
        self.assertEqual(ct.upkeep(trip()), [["1829-01-08", 0.0, -1.0], ["1829-01-15", 0.0, -1.0], ["1829-01-22", 0.0, -1.0]])
        self.assertEqual(ct.offered(trip(), 1 + PAID), [[OTHER, 0.9, 0], [CARGO, 1.3, -8000]])
        self.assertIsNone(ct.offered(trip(), None))

    def test_one_run_is_no_pair_and_an_artifact_is_checked(self):
        with tempfile.TemporaryDirectory() as tmp, contextlib.redirect_stderr(io.StringIO()):
            out = Path(tmp, "told.json")
            with mock.patch.object(ct, "read", lambda folder, across: self.control() if folder.name == "c" else trip()):
                self.assertEqual(ct.main(["read", "a", "--control", "c"]), 2)
                self.assertEqual(ct.main(["read", "a", "b", "--control", "c", "--out", str(out)]), 0)
                self.assertEqual(ct.main(["read", "a", "b", "--control", "c", "--check", str(out)]), 0)
                out.write_text(out.read_text().replace('"holds"', '"refuted"', 1))
                self.assertEqual(ct.main(["read", "a", "b", "--control", "c", "--check", str(out)]), 1)


class Staging(unittest.TestCase):
    KEPT = "click 1 1\n# The train: x\nhold 2 2\nshot {name}-train\n# more\nspeed 3\nobserve played"

    def test_the_runs(self):
        lines = ct.stage("trip", self.KEPT)
        tags = [line.split()[-1] for line in lines if line.startswith("keep")]
        self.assertEqual(tags[:4], ["{name}-opened", "{name}-built", "{name}-bought", "{name}-0101-06"])
        self.assertEqual((tags[-1], len(tags), len(set(tags))), ("{name}-0303-00", 172, 172))
        self.assertNotIn("speed 3", lines)
        self.assertLess(lines.index("click 1 1"), lines.index("keep Saved Games/Quicksave.gms {name}-built"))
        self.assertLess(lines.index("keep Saved Games/Quicksave.gms {name}-built"), lines.index("hold 2 2"))
        alone = ct.stage("control", self.KEPT)
        self.assertEqual([line for line in alone if "hold" in line or "bought" in line], [])
        self.assertEqual([line for line in ct.stage("watch", self.KEPT) if line.startswith("watch")], ["watch {name}-trip 1829-03-03 400"])

    def test_the_moments_are_dates_the_driver_can_wait_for(self):
        for minutes in ct.moments():
            self.assertEqual(ct.save_state.minutes_of(*(int(part) for part in ct.until(minutes).split("-"))), minutes)


if __name__ == "__main__":
    unittest.main()

#!/usr/bin/env python3
"""Tests of tools/named-car.py on made-up saves. No game file."""

import contextlib
import importlib.util
import io
import struct
import tempfile
import unittest
from pathlib import Path
from unittest import mock

HERE = Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("named_car", HERE / "named-car.py")
nc = importlib.util.module_from_spec(spec)
spec.loader.exec_module(nc)

PAID, BACK, HOME = 3, 40, 95        # the saves that first show the pay, the car taken at Gloucester, and it come to Bath
CAR = {"cargo": 8, "loads": 1.0, "cost": 186928.0, "value": (182768 - 186928) * nc.TERMS, "kept": 1.0}


def played(program):
    run = []
    for n, minutes in enumerate(nc.moments()):
        taken = program == "106" and BACK <= n < HOME
        kept = nc.MOVING ** (minutes // nc.DAY - nc.moments()[BACK] // nc.DAY) if taken else 1.0
        car = {**CAR, "kept": kept} if taken else {**CAR, "value": 9.0} if n < PAID else None
        run.append({"minutes": minutes + 3, "car": car, "freight": 0.0 if n < PAID else 12211.141, "cash": 0.0 if n < PAID else 12211.141})
    if program == "106":
        last = run[HOME - 1]["car"]
        for one in run[HOME:]:
            one["freight"] += last["value"] * last["kept"]
            one["cash"] += last["value"] * last["kept"]
    return run


def results(run, program):
    found = nc.says(run, program)
    return [found[rule] for rule in ("choice", "loss", "price", "paid")]


class Judging(unittest.TestCase):
    def test_what_each_program_should_show(self):
        self.assertEqual(results(played("105"), "105"), ["holds", "not-seen", "not-seen", "not-seen"])
        self.assertEqual(results(played("106"), "106"), ["holds"] * 4)
        found = nc.says(played("106"), "106")
        self.assertEqual((found["price_here"], found["price_there"], found["got"] < 0, found["got"] == found["cash"]), (186928, 182768, True, True))
        self.assertEqual(results(played("105"), "106")[0], "refuted")
        self.assertEqual(results(played("106"), "105")[0], "refuted")

    def test_each_can_be_refuted(self):
        run = played("106")
        for one in run[BACK:HOME]:
            one["car"]["value"] = 0.0
        self.assertEqual(results(run, "106")[1], "refuted")
        run = played("106")
        for one in run[BACK:HOME]:
            one["car"]["value"] -= 8 * nc.TERMS
        self.assertEqual(results(run, "106")[2:], ["refuted", "refuted"])
        run = played("106")
        for one in run[BACK:HOME]:
            one["car"]["cargo"] = 9
        self.assertEqual(results(run, "106")[1], "refuted")
        run = played("106")
        for one in run[HOME:]:
            one["freight"] = 12211.141
        self.assertEqual(results(run, "106")[3], "not-seen", "never booked is not seen to be paid")

    def test_the_loss_is_that_of_the_day_it_comes_in(self):
        run = played("106")
        last = run[HOME - 1]["car"]
        for one in run[HOME:]:
            one["freight"] = 12211.141 + last["value"] * last["kept"] * nc.MOVING
        self.assertEqual(results(run, "106")[3], "holds", "after midnight")
        for one in run[HOME:]:
            one["freight"] = 12211.141 + last["value"] * last["kept"] * nc.MOVING ** 2
        self.assertEqual(results(run, "106")[3], "refuted", "one midnight lies between")

    def test_a_car_loaded_at_bath_is_no_choice_at_gloucester(self):
        run = played("105")
        for one in run[90:]:
            one["car"] = CAR
        self.assertEqual(results(run, "105")[0], "holds")

    def test_runs_that_do_not_show_the_first_load_come_in_are_refused(self):
        for change in (lambda run: run[PAID:], lambda run: run[:PAID], lambda run: [{**one, "freight": one["freight"] * 2} for one in run]):
            with self.assertRaises(nc.Unfit):
                nc.says(change(played("105")), "105")
        with self.assertRaises(nc.Unfit):
            nc.told({"106-1": played("106")})


class Bytes(unittest.TestCase):
    def made_up(self, stops=2, cargo=900, station=1):
        data = b"r" * 40 + bytes(8)
        for number in range(stops):
            stop = bytearray(b"\x11" * nc.STOP)
            struct.pack_into("<iBH", stop, 0x24, cargo, 0, station + number)
            data += stop
        return data + b"end", {"records": 1, "end_offset": 40, "trailer_bytes": 8 + stops * nc.STOP}

    def test_the_orders_are_changed_in_place(self):
        data, trains = self.made_up()
        new = nc.author(data, trains, 8)
        self.assertEqual((len(new), new[:48], new[-3:]), (len(data), data[:48], b"end"))
        for number in range(2):
            at = 48 + number * nc.STOP
            self.assertEqual((struct.unpack_from("<8i", new, at + 1), new[at + 0x28]), ((8, 0, 0, 0, 0, 0, 0, 0), 0x40))
            self.assertEqual((new[at], new[at + 0x21:at + 0x28], new[at + 0x29:at + 51]), (data[at], data[at + 0x21:at + 0x28], data[at + 0x29:at + 51]))

    def test_other_orders_are_refused(self):
        for wrong in ({"stops": 3}, {"cargo": 8}, {"station": 2}):
            with self.assertRaises(nc.Unfit):
                nc.author(*self.made_up(**wrong), 8)
        data, trains = self.made_up()
        with self.assertRaises(nc.Unfit):
            nc.author(data, {**trains, "records": 2}, 8)

    def save(self, cars=1, companies=1, loads=1.0, minutes=77):
        data = bytearray(nc.save_state.SCENARIO + 0x100)
        struct.pack_into("<I", data, nc.save_state.SCENARIO + 0x15, minutes)
        for _ in range(companies):
            company = bytearray(0x1300)
            struct.pack_into("<i", company, 0, 3)
            company[4:19] = b"Great Republic\0"
            struct.pack_into("<i", company, 0x3f, 1)
            struct.pack_into("<d", company, nc.FREIGHT, 12.5)
            struct.pack_into("<d", company, nc.CASH, 99.0)
            data += company
        for _ in range(cars):
            car = bytearray(0x400)
            car[nc.VEHICLE:nc.VEHICLE + 5] = b"BoxA\0"
            struct.pack_into("<2i", car, nc.CARGO, 8, 1)
            struct.pack_into("<4f", car, nc.LOADS, loads, -5.0, 0.5, 100.0)
            data += car
        return bytes(data + b"BoxA\0")

    def test_the_car_and_the_company_are_found_by_what_they_begin_with(self):
        found = nc.seen(self.save())
        self.assertEqual(found, {"minutes": 77, "car": {"cargo": 8, "loads": 1.0, "value": -5.0, "kept": 0.5, "cost": 100.0}, "freight": 12.5, "cash": 99.0})
        self.assertIsNone(nc.seen(self.save(cars=0))["car"])
        self.assertIsNone(nc.seen(self.save(loads=0.0))["car"])
        for wrong in ({"cars": 2}, {"companies": 2}, {"companies": 0}):
            with self.assertRaises(nc.Unfit):
                nc.seen(self.save(**wrong))

    def test_a_run_and_its_artifact(self):
        with tempfile.TemporaryDirectory() as tmp, contextlib.redirect_stderr(io.StringIO()):
            folder = Path(tmp, "105-1")
            folder.mkdir()
            for minutes in nc.moments():
                (folder / f"{nc.named(minutes)}.gms").write_bytes(self.save(minutes=minutes + 9))
            self.assertEqual(len(nc.read(folder)), len(nc.moments()))
            (folder / f"{nc.named(nc.moments()[5])}.gms").write_bytes(self.save(minutes=nc.moments()[6]))
            with self.assertRaises(nc.Unfit):
                nc.read(folder)
            out = Path(tmp, "told.json")
            with mock.patch.object(nc, "read", lambda folder: played(folder.name[:3])):
                self.assertEqual(nc.main(["read", "105-1", "106-1", "--out", str(out)]), 0)
                self.assertEqual(nc.main(["read", "105-1", "106-1", "--check", str(out)]), 0)
                out.write_text(out.read_text().replace("holds", "refuted", 1))
                self.assertEqual(nc.main(["read", "105-1", "106-1", "--check", str(out)]), 1)

    def test_the_stage_saves_at_every_moment(self):
        lines = nc.stage()
        self.assertEqual([line.split("}-")[1] for line in lines if line.startswith("keep")], [nc.named(minutes) for minutes in nc.moments()])
        self.assertEqual([line for line in lines if line.startswith("waitdate")][:2], ["waitdate 1829-02-05 300", "waitdate 1829-02-06-00 60"])
        self.assertEqual(sum(line == "speed 3" for line in lines), 2)


if __name__ == "__main__":
    unittest.main()

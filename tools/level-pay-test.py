#!/usr/bin/env python3
"""Tests of tools/level-pay.py on made-up trains. No game file."""

import contextlib
import importlib.util
import io
import tempfile
import unittest
from pathlib import Path
from unittest import mock

HERE = Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("level_pay", HERE / "level-pay.py")
lp = importlib.util.module_from_spec(spec)
spec.loader.exec_module(lp)

# Two stations: cargo 1 is worth 100,000 at 7 and 130,000 at 9.
STATIONS = [{"slot": 7, "price": [0, 100000]}, {"slot": 9, "price": [0, 130000]}]


def factors(car=None, train=None):
    """One car, loaded at 7 for 9 with a factor of 1.3."""
    car = {"train": 1, "cargo": 1, "loads": 1.0, "cost": 100000.0, "kept": 0.9997, "value": 30000 * 1.3 * lp.TERMS} | (car or {})
    train = {"stops": [7, 9], "to": 0, "speed": 0.0} | (train or {})
    return lp.factors([car], {"stations": STATIONS, "trains": [train]})


class Factors(unittest.TestCase):
    def test_a_car_just_loaded(self):
        self.assertEqual(factors(), [1.3])
        self.assertEqual(factors({"loads": 0.5, "cost": 50000.0, "value": 15000 * 1.19 * lp.TERMS}), [1.19])
        self.assertEqual(factors(train={"stops": [9, 7], "to": 1}), [1.3], "the way back in the orders")

    def test_what_tells_nothing_is_left_out(self):
        for car, train in (({"loads": 0.0}, {}), ({"kept": 0.999}, {}), ({"cost": 0.0}, {}), ({"value": 0.0}, {}), ({}, {"speed": 3.0}), ({}, {"to": 1}), ({}, {"stops": [7, 8]}), ({}, {"stops": [7]}), ({}, {"to": 2})):
            with self.subTest(car=car, train=train):
                self.assertEqual(factors(car, train), [])


class Told(unittest.TestCase):
    def test_the_counts_and_the_command(self):
        self.assertEqual(lp.told({"g": [(3, [1.3, 1.3]), (3, [1.19]), (3, [])]})["games"]["g"], {"levels": [3], "cars": 3, "factors": {"1.19": 1, "1.3": 2}})
        with tempfile.TemporaryDirectory() as tmp, contextlib.redirect_stderr(io.StringIO()):
            self.assertEqual(lp.main([tmp]), 2, "no saves")
            out = str(Path(tmp, "a.json"))
            with mock.patch.object(lp, "read", lambda folder: [(3, [1.3])]):
                self.assertEqual([lp.main([tmp, "--out", out]), lp.main([tmp, "--check", out])], [0, 0])
            with mock.patch.object(lp, "read", lambda folder: [(3, [1.2])]):
                self.assertEqual(lp.main([tmp, "--check", out]), 1)


if __name__ == "__main__":
    unittest.main()

#!/usr/bin/env python3
"""Synthetic engine ledger checks for the paired cargo-trip report."""

import runpy
import unittest
from pathlib import Path

REPORT = runpy.run_path(str(Path(__file__).with_name("cargo-trip-engine.py")))


def point(cash, revenue=0, fuel=0, overhead=0, loads=0, clothing=0):
    return {"books": {"cash": cash, "freight_revenue": revenue,
                      "fuel": fuel, "overhead": overhead, "loads": loads},
            "clothing_hauled": clothing}


class Ledger(unittest.TestCase):
    def test_delivery_separates_fuel_and_overhead_from_the_credit(self):
        before = point(100, fuel=-1, overhead=-4)
        after = point(143, revenue=50, fuel=-4, overhead=-8, clothing=1)
        self.assertEqual(REPORT["deliver"]([before, after]), (before, after))
        self.assertEqual(REPORT["reconcile"](before, after), {
            "freight": 50.0, "cash": 43.0, "other": -7.0, "residual": 0.0,
            "book_loads": 0, "clothing_hauled": 1, "cash_reconciles": True,
        })

    def test_the_control_can_spend_without_a_delivery(self):
        start = point(100)
        quiet = point(96, overhead=-4)
        self.assertIsNone(REPORT["deliver"]([start, quiet]))
        self.assertFalse(REPORT["reconcile"](start, point(95, overhead=-4))["cash_reconciles"])


if __name__ == "__main__":
    unittest.main()

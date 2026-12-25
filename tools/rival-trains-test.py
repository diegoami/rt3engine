#!/usr/bin/env python3
"""Tests of tools/rival-trains.py on made-up saves. No game file."""

import contextlib
import importlib.util
import io
import json
import sys
import tempfile
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("rival_trains", HERE / "rival-trains.py")
rt = importlib.util.module_from_spec(spec)
spec.loader.exec_module(rt)

CARGO = 8


def save(near, far, to=1, speed=9.0, loads=1.0, cargo=CARGO):
    """One train between stations 1 and 2, and the price of its cargo at each."""
    price = lambda value: [0] * cargo + [value] + [0] * (52 - cargo)
    return {"trains": [{"id": 5, "to": to, "stops": [1, 2], "speed": speed}], "cars": [{"train": 1, "cargo": 0, "loads": 0.0}, {"train": 1, "cargo": cargo, "loads": loads}],
            "stations": [{"slot": 1, "cell": [0, 0], "price": price(near)}, {"slot": 2, "cell": [9, 9], "price": price(far)}]}


def told(program, *saves):
    return rt.told(program, list(enumerate(saves, 1)))


class Trains(unittest.TestCase):
    def test_a_train_that_left_its_first_stop_empty(self):
        self.assertEqual(told("106", save(1, 9, loads=0.0))["leaving"], {"trains_under_way": 1, "without_a_load": [[1, 1]], "result": "refuted"})
        self.assertEqual(told("106", save(1, 9))["leaving"]["result"], "holds")
        self.assertEqual(told("105", save(1, 9, loads=0.0))["leaving"]["result"], "not-asked")
        for other in (save(1, 9, loads=0.0, speed=0.0), save(1, 9, loads=0.0, to=0)):
            self.assertEqual(told("106", other)["leaving"]["result"], "not-seen", "it stands, or is on the way back")

    def test_where_a_load_goes(self):
        """As in the known trips: the stop named changes as the train leaves (docs/evidence/cargo-trip-v1.md, named-car-v1.md)."""
        self.assertEqual(rt.carried(save(1, 9)), {(CARGO, 1, 2)}, "on the way to the second")
        self.assertEqual(rt.carried(save(1, 9, to=0, speed=0.0)), set(), "standing at the first, loaded for the second")
        self.assertEqual(rt.carried(save(1, 9, to=1, speed=0.0)), set(), "standing at the second, loaded for the first, or on the way to it")
        self.assertEqual(rt.carried(save(1, 9, to=0)), {(CARGO, 2, 1)}, "on the way back")
        self.assertEqual(rt.carried(save(0, 9)), set(), "no price: no goods")
        self.assertEqual(rt.carried(save(1, 9, loads=0.0)), set())

    def test_a_price_above_where_the_cargo_went(self):
        results = lambda *saves: [told(program, *saves)["price"]["result"] for program in ("105", "106")]
        self.assertEqual(results(save(10000, 20000), save(20001, 20000), save(20001, 20000)), ["refuted", "holds"])
        self.assertEqual(results(save(10000, 20000), save(20001, 20000), save(20000, 20000)), ["holds", "not-seen"], "in one save alone")
        self.assertEqual(results(save(10000, 20000), save(20000, 20000), save(20001, 20000)), ["holds", "not-seen"], "in the last alone")
        self.assertEqual(results(save(30000, 40000), save(20000, 20000), save(20000, 20000)), ["holds", "not-seen"])
        self.assertEqual(results(save(1000, 3000), save(4000, 100), save(4000, 100)), ["holds", "not-seen"], "$4,000 at the least")
        self.assertEqual(results(save(1000, 3000)), ["not-seen", "not-seen"])
        self.assertEqual(results(save(20001, 20000, loads=0.0), save(20001, 20000, loads=0.0)), ["not-seen", "not-seen"], "nothing was carried")

    def test_the_saves_and_the_artifact(self):
        with tempfile.TemporaryDirectory() as tmp, contextlib.redirect_stderr(io.StringIO()):
            folder, reader, out = Path(tmp, "game"), Path(tmp, "reader.py"), Path(tmp, "told.json")
            folder.mkdir()
            reader.write_text("import sys\nfor path in sys.argv[1:]:\n    print(open(path).read())\n")
            for month in (9, 10, 11):
                (folder / f"month-{month}.gms").write_text(json.dumps(save(month, 20)))
            given, rt.read.__defaults__ = rt.read.__defaults__, ([sys.executable, str(reader)],)
            self.addCleanup(setattr, rt.read, "__defaults__", given)
            self.assertEqual([month for month, _ in rt.read(folder)], [9, 10, 11])
            self.assertEqual(rt.main(["106", str(folder), "--out", str(out)]), 0)
            self.assertEqual(rt.main(["106", str(folder), "--check", str(out)]), 0)
            self.assertEqual(rt.main(["105", str(folder), "--check", str(out)]), 1)
            (folder / "month-10.gms").unlink()
            self.assertEqual(rt.main(["106", str(folder)]), 2)


if __name__ == "__main__":
    unittest.main()

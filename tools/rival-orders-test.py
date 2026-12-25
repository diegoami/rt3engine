#!/usr/bin/env python3
"""Tests of tools/rival-orders.py on made-up saves. No game file."""

import contextlib
import importlib.util
import io
import struct
import tempfile
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("rival_orders", HERE / "rival-orders.py")
ro = importlib.util.module_from_spec(spec)
spec.loader.exec_module(ro)


def save(*trains, copies=1):
    """The trailer of trains given by the least cars at each of their stops."""
    body = struct.pack("<I", ro.END_OF_TRAINS)
    for least in trains:
        body += struct.pack("<I", ro.BEGIN)
        for number, one in enumerate(least, 1):
            stop = bytearray(b"\x33" * ro.STOP)
            struct.pack_into("<2BiBH", stop, 0x22, one, 4, 900, 0, number)
            body += stop
        body += struct.pack("<I", ro.END)
    return b"head" + body * copies + b"tail of the file"


class Orders(unittest.TestCase):
    def test_the_stops_of_every_train(self):
        found = ro.orders(save([1, 0], [0, 0, 2]))
        self.assertEqual([[stop["least"] for stop in stops] for stops in found], [[1, 0], [0, 0, 2]])
        self.assertEqual(found[0][1], {"least": 0, "most": 4, "cargo": 900, "marks": 0, "station": 2})
        self.assertEqual(ro.orders(save()), [])
        self.assertEqual(ro.orders(save([0, 0])[:-20]), [], "cut short")

    def test_a_save_that_could_be_read_two_ways_is_refused(self):
        with self.assertRaises(ro.Unfit):
            ro.orders(save([0, 0], copies=2))

    def test_what_each_program_should_write(self):
        judged = lambda program, *trains: ro.judge(program, ro.orders(save(*trains)))
        self.assertEqual([judged(program, [0, 0], [0, 0]) for program in ("105", "106")], ["holds", "refuted"])
        self.assertEqual([judged(program, [1, 0], [1, 0]) for program in ("105", "106")], ["refuted", "holds"])
        self.assertEqual([judged("106", *trains) for trains in (([1, 0], [0, 0]), ([0, 1],), ([1, 1],), ([2, 0],))], ["refuted"] * 4)
        self.assertEqual(judged("106"), "not-seen")

    def test_one_save_is_enough_to_refute(self):
        said = lambda *saves: ro.told("106", {str(n): ro.orders(one) for n, one in enumerate(saves)})["result"]
        self.assertEqual([said(save([1, 0]), save([0, 0])), said(save(), save([1, 0])), said(save())], ["refuted", "holds", "not-seen"])

    def test_the_artifact(self):
        with tempfile.TemporaryDirectory() as tmp, contextlib.redirect_stderr(io.StringIO()):
            paths = [Path(tmp, name) for name in ("month-1.gms", "month-2.gms")]
            paths[0].write_bytes(save())
            paths[1].write_bytes(save([1, 0]))
            out, saves = Path(tmp, "told.json"), [str(path) for path in paths]
            self.assertEqual(ro.main(["106", *saves, "--out", str(out)]), 0)
            self.assertIn('"result": "holds"', out.read_text())
            self.assertEqual(ro.main(["106", *saves, "--check", str(out)]), 0)
            self.assertEqual(ro.main(["105", *saves, "--check", str(out)]), 1)
            self.assertEqual(ro.main(["106", saves[0], saves[0]]), 2)


if __name__ == "__main__":
    unittest.main()

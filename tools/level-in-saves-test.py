#!/usr/bin/env python3
"""Tests of tools/level-in-saves.py on made-up records. No game file."""

import contextlib
import importlib.util
import io
import struct
import tempfile
import unittest
from pathlib import Path
from unittest import mock

HERE = Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("level_in_saves", HERE / "level-in-saves.py")
lv = importlib.util.module_from_spec(spec)
spec.loader.exec_module(lv)


def settings(name, level):
    out = bytearray(200)
    out[lv.MAP_NAME:lv.MAP_NAME + len(name)] = name.encode()
    out[lv.LEVEL] = level
    return lv.SETTINGS + bytes(out)


def player(number, person, **shares):
    out = bytearray(lv.save_state.PLAYER)
    struct.pack_into("<i", out, 0, number)
    struct.pack_into("<i", out, lv.PERSON, person)
    for company, held in shares.items():
        struct.pack_into("<i", out, 0x15d + 4 * int(company[1:]), held)
    return bytes(out)


def company(number, chairman, value, active=1):
    out = bytearray(lv.save_state.COMPANY)
    struct.pack_into("<i", out, 0, number)
    struct.pack_into("<i", out, 0x3f, active)
    struct.pack_into("<i", out, lv.CHAIRMAN, chairman)
    struct.pack_into("<f", out, lv.ROW, value)
    return bytes(out)


class Reading(unittest.TestCase):
    def test_the_tag_that_has_the_maps_name(self):
        data = b"xx" + settings("Other", 0) + settings("East", 3)
        self.assertEqual(lv.level(data, "East"), 3)
        with self.assertRaises(lv.Unfit):
            lv.level(data, "West")

    def test_whose_a_company_is(self):
        players = [player(1, 1, c1=500, c3=20), player(2, 0, c2=100)]
        found = lv.rows(players, [company(1, 1, 0), company(2, 2, 1), company(3, 0, 0.264), company(4, 2, 1, active=0)])
        self.assertEqual(found, [("person", True, 0.0), ("other", False, 1.0), ("other", True, 0.264)])


class Told(unittest.TestCase):
    def test_the_counts(self):
        one = lv.told({"g": [(1, [("person", True, 0.0), ("other", False, 1.0)]), (3, [("other", True, 0.5)]), None]})["groups"]["g"]
        self.assertEqual((one["saves"], one["not_read"], one["levels"]), (2, 1, {"1": 1, "3": 1}))
        self.assertEqual(one["companies_at"], {"person": {"0.0": 1}, "other, no person holds shares": {"1.0": 1}, "other, a person holds shares": {"0.5": 1}})

    def test_the_command(self):
        with tempfile.TemporaryDirectory() as tmp, mock.patch.object(lv, "read", lambda path: (1, [])), contextlib.redirect_stderr(io.StringIO()):
            self.assertEqual(lv.main([f"g={tmp}"]), 2, "no saves")
            Path(tmp, "a.gms").write_bytes(b"")
            out = Path(tmp, "a.json")
            self.assertEqual([lv.main([f"g={tmp}", "--out", str(out)]), lv.main([f"g={tmp}", "--check", str(out)]), lv.main([f"h={tmp}", "--check", str(out)])], [0, 0, 1])


if __name__ == "__main__":
    unittest.main()

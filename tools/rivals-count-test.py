#!/usr/bin/env python3
"""Tests of tools/rivals-count.py on made-up runs. No game file."""

import contextlib
import importlib.util
import io
import struct
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

HERE = Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("rivals_count", HERE / "rivals-count.py")
rc = importlib.util.module_from_spec(spec)
spec.loader.exec_module(rc)

START = rc.save_state.minutes_of(1829, 1, 1)
MONTH = rc.save_state.MONTH


def run(months=6, changes=(), wait=62, in_use=True):
    """The player, and one chairman whose company and wait change in the months named."""
    out, company = [], 0
    for month in range(months + 1):
        for when, what, value in changes:
            if when == month:
                company, wait = (value, wait) if what == "company" else (company, value)
        out.append({"minutes": START + month * MONTH + 5, "level": 1, "companies": int(company > 0), "wound_up": 2, "trains": 0, "stations": 0, "chairmen": [
            {"id": 1, "in_use": True, "person": True, "company": 3, "cash": 1.0, "wait": 141.0, "shares": 0},
            {"id": 2, "in_use": in_use, "person": False, "company": company, "cash": 5.0, "wait": wait, "shares": 0}]})
    return out


class Fates(unittest.TestCase):
    def test_what_follows_a_search(self):
        self.assertEqual(rc.fate(run(changes=[(3, "wait", 62 + 1680)]), 1), {"wait": 62, "fate": "set-back-five-years", "by": 1680, "month": 3})
        self.assertEqual(rc.fate(run(changes=[(3, "wait", 62 + 336)]), 1)["fate"], "set-back-one-year")
        self.assertEqual(rc.fate(run(changes=[(3, "wait", 63)]), 1)["fate"], "set-back-otherwise")
        self.assertEqual(rc.fate(run(changes=[(4, "company", 4)]), 1), {"wait": 62, "fate": "founded", "month": 4})
        self.assertEqual(rc.fate(run(), 1)["fate"], "due-and-nothing")
        self.assertEqual(rc.fate(run(months=2), 1)["fate"], "not-due")
        self.assertEqual((rc.fate(run(), 0)["fate"], rc.fate(run(in_use=False), 1)["fate"]), ("not-asked", "not-asked"))

    def test_a_run_as_it_is_told(self):
        found = rc.told({"n1": run(changes=[(4, "company", 4)])})["runs"]["n1"]
        self.assertEqual((found["companies"], found["level"], found["wound_up"], found["cash"][1][0]), ([0, 0, 0, 0, 1, 1, 1], 1, 2, 5.0))
        other = run()
        other[2]["chairmen"].pop()
        with self.assertRaises(rc.Unfit):
            rc.told({"n1": other})


class Reading(unittest.TestCase):
    def test_the_others_are_those_not_wound_up_and_not_the_players(self):
        records = [bytearray(0x200), bytearray(0x200)]
        struct.pack_into("<2i", records[0], rc.PERSON, 1, 141 * 1440)
        struct.pack_into("<2i", records[1], rc.PERSON, 0, 62 * 1440)
        fields = {"minutes": 7, "count.trains": 2, "count.stations": 4}
        for n, (number, active) in enumerate(((1, False), (3, True), (4, True))):
            fields.update({f"companies[{n}].id": number, f"companies[{n}].active": active})
        for n, company in enumerate((3, 4)):
            fields.update({f"players[{n}].id": n + 1, f"players[{n}].in_use": True, f"players[{n}].company": company, f"players[{n}].cash": 1.0, f"players[{n}].holdings": [0, 5]})
        found = rc.counted(fields, records, 1)
        self.assertEqual((found["companies"], found["wound_up"], found["trains"], found["stations"]), (1, 1, 2, 4))
        self.assertEqual([(one["person"], one["wait"], one["shares"]) for one in found["chairmen"]], [(True, 141.0, 5), (False, 62.0, 5)])

    def test_the_level_stands_in_the_settings_of_the_map(self):
        settings = bytearray(rc.SETTINGS + bytes(264))
        settings[4 + 17:4 + 21] = b"Isle"
        settings[4 + 0x7d] = 2
        self.assertEqual(rc.level(b"x" + rc.SETTINGS + bytes(40) + bytes(settings), "Isle"), 2)
        with self.assertRaises(rc.Unfit):
            rc.level(bytes(settings), "Other")

    def test_a_run_with_a_gap_or_other_months_is_refused(self):
        with tempfile.TemporaryDirectory() as tmp:
            for tag in ("start", "month-1", "month-3"):
                Path(tmp, f"{tag}.gms").write_bytes(b"")
            with self.assertRaises(rc.Unfit):
                rc.read(Path(tmp))
            Path(tmp, "month-3.gms").rename(Path(tmp, "month-2.gms"))
            def read(months):
                saves = iter(run(3))
                saves = [one for month, one in enumerate(saves) if month in months]
                given = iter(saves)
                with mock.patch.object(rc.save_state, "inspect", lambda path: {"players": {}, "source_map": "x"}), mock.patch.object(rc.save_state, "read", lambda path: {"fields": {}}), \
                        mock.patch.object(rc.save_state, "tail", lambda *_: []), mock.patch.object(rc, "level", lambda *_: 1), mock.patch.object(rc, "counted", lambda *_: next(given)):
                    return rc.read(Path(tmp))
            self.assertEqual(len(read((0, 1, 2))), 3)
            with self.assertRaises(rc.Unfit):
                read((0, 1, 3))

    def test_the_years_of_a_game(self):
        records = [bytearray(rc.save_state.COMPANY) for _ in range(3)]
        for number, (record, active) in enumerate(zip(records, (True, True, False)), 1):
            struct.pack_into("<i", record, 0, number)
            struct.pack_into("<i", record, 0x3f, active)
            struct.pack_into("<d", record, 0xd7f + 13 * 88, 10.0 * number)
            struct.pack_into("<d", record, 0xd7f + 17 * 88, 7.0)
        struct.pack_into("<I", records[1], rc.LOOKED, START)
        person = bytearray(0x200)
        struct.pack_into("<i", person, rc.PERSON, 1)
        fields = {"players[0].company": 1, "minutes": START, **{f"count.{name}": 4 for name in ("trains", "stations", "track", "buildings")}}
        with mock.patch.object(rc.save_state, "tail", lambda data, section, size: records if size == rc.save_state.COMPANY else [person]):
            found = rc.year({"fields": fields}, b"", {"companies": 0, "players": 0})
            struct.pack_into("<I", records[1], rc.LOOKED, 0)
            self.assertIsNone(rc.year({"fields": fields}, b"", {"companies": 0, "players": 0})["companies"][0]["looked"])
        self.assertEqual(found["companies"], [{"id": 2, "cash": 20, "industry": 7, "looked": "1829-01-01 00:00"}], "not the player's, not one wound up")
        with tempfile.TemporaryDirectory() as tmp:
            for tag in ("month-12", "month-13", "month-36"):
                Path(tmp, f"{tag}.gms").write_bytes(b"")
            with self.assertRaises(rc.Unfit):
                rc.years(Path(tmp))
            Path(tmp, "month-36.gms").rename(Path(tmp, "month-24.gms"))
            with mock.patch.object(rc.save_state, "read", lambda path: path.stem), mock.patch.object(rc.save_state, "inspect", lambda path: None), mock.patch.object(rc, "year", lambda state, data, held: state):
                self.assertEqual(rc.years(Path(tmp)), ["month-12", "month-24"])

    def test_the_artifact_is_checked(self):
        with tempfile.TemporaryDirectory() as tmp, contextlib.redirect_stderr(io.StringIO()), mock.patch.object(rc, "read", lambda folder: run()):
            out = Path(tmp, "told.json")
            self.assertEqual(rc.main(["n1", "n2/vanilla-105/saves", "--out", str(out)]), 0)
            self.assertIn('"n2"', out.read_text())
            self.assertEqual(rc.main(["n1", "n2", "--check", str(out)]), 0)
            out.write_text(out.read_text().replace('"level": 1', '"level": 0', 1))
            self.assertEqual(rc.main(["n1", "n2", "--check", str(out)]), 1)
            self.assertEqual(rc.main(["a/n1", "b/n1"]), 2)


if __name__ == "__main__":
    unittest.main()

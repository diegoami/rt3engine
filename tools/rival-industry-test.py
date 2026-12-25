#!/usr/bin/env python3
"""Tests of tools/rival-industry.py on made-up saves. No game file."""

import contextlib
import importlib.util
import io
import struct
import tempfile
import unittest
from pathlib import Path
from unittest import mock

HERE = Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("rival_industry", HERE / "rival-industry.py")
ri = importlib.util.module_from_spec(spec)
spec.loader.exec_module(ri)

AT = lambda month, day=5: ri.save_state.minutes_of(1830, month, day)


def save(minutes=0, looked=(0, 0), owned=(0.0, 0.0), twice=False, active=1):
    data = bytearray(ri.save_state.SCENARIO + 0x100)
    struct.pack_into("<I", data, 0, 9701)
    struct.pack_into("<I", data, ri.save_state.SCENARIO + 0x15, minutes)
    for (number, name), look, own in zip((*ri.WHOM, *(ri.WHOM[:1] if twice else ())), (*looked, 0), (*owned, 0.0)):
        record = bytearray(ri.save_state.COMPANY)
        struct.pack_into("<i", record, 0, number)
        record[4:4 + len(name)] = name
        struct.pack_into("<i", record, 0x3f, active)
        struct.pack_into("<I", record, ri.LOOKED, look)
        struct.pack_into("<d", record, ri.CASH, 500.0)
        struct.pack_into("<d", record, ri.OWNED, own)
        data += record
    return bytes(data + b"Roanoke Railroad\0")


def played(looks, owned=lambda minutes: 0.0):
    """A run whose two companies looked at the moments given."""
    return [{"minutes": minutes, "companies": [{"looked": max([0, *(look for look in looks if look <= minutes)]), "cash": 1.0, "owned": owned(minutes)}] * 2} for minutes in ri.moments()]


class Judging(unittest.TestCase):
    def result(self, program, looks, owned=lambda minutes: 0.0):
        found = ri.says(played(looks, owned), program)[1]
        return found["result"], found["purchase"]

    def test_the_months_of_the_looks(self):
        monthly = [AT(month) for month in range(1, 13)]
        self.assertEqual(self.result("105", [AT(11)])[0], "holds")
        self.assertEqual(self.result("105", [AT(12)])[0], "holds")
        self.assertEqual(self.result("105", [])[0], "not-seen")
        self.assertEqual(self.result("105", [AT(10)])[0], "refuted")
        self.assertEqual(self.result("105", [AT(11), AT(12)])[0], "refuted")
        self.assertEqual(self.result("105", monthly)[0], "refuted")
        self.assertEqual(self.result("106", monthly)[0], "holds")
        self.assertEqual(self.result("106", monthly[:11])[0], "holds")
        self.assertEqual(self.result("106", monthly[1:11])[0], "refuted", "ten are too few")
        self.assertEqual(self.result("106", monthly[:5] + monthly[6:])[0], "refuted")
        self.assertEqual(self.result("106", monthly[1:])[0], "holds", "the first turn is as February begins")
        self.assertEqual(self.result("106", monthly[2:])[0], "refuted")
        self.assertEqual(self.result("106", [AT(11)])[0], "refuted")
        self.assertEqual(self.result("106", [])[0], "refuted")

    def test_the_purchases(self):
        since = lambda month: lambda minutes: 9.0 if minutes >= ri.save_state.minutes_of(1830, month, 1) else 0.0
        both = lambda *run: [self.result(program, [AT(11)], *run)[1] for program in ("105", "106")]
        self.assertEqual(both(since(4)), ["refuted", "holds"])
        self.assertEqual(both(since(10)), ["refuted", "holds"])
        self.assertEqual(both(since(11)), ["holds", "not-seen"], "the save of 1 November is made after that month's turn")
        self.assertEqual(both(since(12)), ["holds", "not-seen"])
        self.assertEqual(both(), ["not-seen", "not-seen"])
        self.assertEqual(both(since(1)), ["refuted", "holds"])

    def test_both_programs_are_asked_for(self):
        with self.assertRaises(ri.Unfit):
            ri.told({"105-1": played([]), "105-2": played([])})


class Bytes(unittest.TestCase):
    def test_the_money_is_changed_and_nothing_else(self):
        data = save()
        new = ri.author(data)
        self.assertEqual([one["cash"] for one in ri.seen(new)["companies"]], [ri.MONEY] * 2)
        back = bytearray(new)
        for number, name in ri.WHOM:
            struct.pack_into("<d", back, ri.company(new, number, name) + ri.CASH, 500.0)
        self.assertEqual(bytes(back), data)

    def test_what_does_not_fit_is_refused(self):
        for wrong in (save(looked=(0, 7)), save(twice=True), save(active=0)):
            with self.assertRaises(ri.Unfit):
                ri.author(wrong)

    def test_the_places_are_those_of_the_companys_books(self):
        line = lambda name: 0xd7f + 88 * ri.save_state.LEDGER.index(name)
        self.assertEqual((ri.CASH, ri.OWNED), (line("cash"), line("industry_buildings")))

    def test_a_save_says_what_its_companies_did(self):
        found = ri.seen(save(minutes=77, looked=(5, 6), owned=(1.0, 2.0)))
        self.assertEqual((found["minutes"], found["companies"][1]), (77, {"looked": 6, "cash": 500.0, "owned": 2.0}))

    def test_a_run_and_its_artifact(self):
        with tempfile.TemporaryDirectory() as tmp, contextlib.redirect_stderr(io.StringIO()):
            folder = Path(tmp, "105-1")
            folder.mkdir()
            for (month, day), minutes in zip(ri.DAYS, ri.moments()):
                (folder / f"{month:02}{day:02}.gms").write_bytes(save(minutes=minutes + 9))
            self.assertEqual(len(ri.read(folder)), 12)
            (folder / "0301.gms").write_bytes(save(minutes=ri.moments()[2]))
            with self.assertRaises(ri.Unfit):
                ri.read(folder)
            out, whole = Path(tmp, "told.json"), Path(tmp, "a.gms")
            with mock.patch.object(ri, "read", lambda folder: played([AT(11)] if folder.name[:3] == "105" else [AT(month) for month in range(1, 13)])):
                self.assertEqual(ri.main(["read", "105-1", "106-1", "--out", str(out)]), 0)
                self.assertEqual(ri.main(["read", "105-1", "106-1", "--check", str(out)]), 0)
                out.write_text(out.read_text().replace("holds", "refuted", 1))
                self.assertEqual(ri.main(["read", "105-1", "106-1", "--check", str(out)]), 1)
            whole.write_bytes(save())
            self.assertEqual(ri.main(["author", str(whole), str(Path(tmp, "b.gms"))]), 0)
            self.assertEqual(ri.main(["author", str(whole), str(Path(tmp, "b.gms"))]), 2, "never over another")

    def test_the_stage_saves_on_every_day(self):
        lines = ri.stage()
        self.assertEqual([line.split("}-")[1] for line in lines if line.startswith("keep")], [f"{month:02}{day:02}" for month, day in ri.DAYS])
        self.assertEqual(lines[1], "waitdate 1830-01-28 240")
        self.assertIn("waitdate 1830-12-27 240", lines)


if __name__ == "__main__":
    unittest.main()

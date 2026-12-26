#!/usr/bin/env python3
"""Tests of tools/rival-money.py on made-up saves. No game file."""

import contextlib
import importlib.util
import io
import struct
import tempfile
import unittest
from pathlib import Path
from unittest import mock

HERE = Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("rival_money", HERE / "rival-money.py")
rm = importlib.util.module_from_spec(spec)
spec.loader.exec_module(rm)

START = rm.save_state.minutes_of(1852, 1, 1)
A, B = (500000, 1880, 0.13), (500000, 1880, 0.11)


def record(size, **at):
    """A record with values at places given as `x3b="i 5"`."""
    out = bytearray(size)
    for place, value in at.items():
        kind, number = value.split()
        struct.pack_into("<" + kind, out, int(place[1:], 16), float(number) if kind in "fd" else int(number))
    return out


def a_company(number=2, cash=100.0, bonds=(A,), shares=20000, next_line=START, track=10.0):
    out = record(rm.save_state.COMPANY, x0=f"i {number}", x3f="i 1", x47=f"i {shares}", x5b=f"i {len(bonds)}", xd1d=f"i {next_line}", x323="f 7.5")
    out[4:9] = b"Rail\0"
    for n, (principal, due, rate) in enumerate(bonds):
        struct.pack_into("<2if", out, 0x5f + 12 * n, principal, due, rate)
    for line, value in ((2, 9.0), (13, cash), (15, track)):
        struct.pack_into("<d", out, 0xd7f + 88 * line, value)
    return out


class Reading(unittest.TestCase):
    def test_the_places_are_those_of_the_known_records(self):
        """A train's revenue of the year is where a known delivery of $12,211.14 came (docs/evidence/cargo-trip-v1.md)."""
        self.assertEqual((rm.TRAIN, rm.OWNER, rm.REVENUE), (473, 0x51, 0x109))
        self.assertEqual((rm.UPKEEP - rm.REVENUE, rm.FUEL - rm.UPKEEP), (40, 40), "ten years each")
        self.assertEqual((rm.NEXT_LINE, rm.INDUSTRY), (0xd1d, 0xd29))

    def test_a_company(self):
        one = rm.company(a_company(bonds=(A, B)))
        self.assertEqual((one["bonds"], one["cash"], one["books"], one["stands_at"]["track"]), ([[500000, 1880, 0.11], [500000, 1880, 0.13]], 100.0, {"freight_revenue": 9.0}, 10))
        self.assertEqual((one["next_line"], one["industry"], one["loads"]), ("1852-01-01 00:00", None, 7.5))

    def test_a_save_with_its_trains_stations_and_towns(self):
        train = lambda owner: record(rm.TRAIN, x51=f"i {owner}", xd4="i 1850", x109="f 90", x131="f -3", x159="f -4")
        building = lambda number, owner, town: record(rm.PREFIX + 993, **{"x%x" % (8 + 0x2a4): f"i {number}", "x%x" % (8 + 0x276): f"i {owner}", "x%x" % (8 + 0x26e): f"H {town}"})
        named = building(7, 2, 9)
        named[rm.PREFIX + rm.KIND:rm.PREFIX + rm.KIND + 6] = b"Tower\0"
        town = lambda size: record(rm.save_state.CITY, **{"x%x" % (8 + 0x25e): f"f {size}", "x%x" % (8 + 0x2ca): "f 5", "x%x" % (8 + 0x306): "f 6"})
        parts = {rm.save_state.PLAYER: [record(rm.save_state.PLAYER, x1e1="i 1", x1dd="i 1")], rm.save_state.COMPANY: [a_company(1), a_company(2), record(rm.save_state.COMPANY, x0="i 3")],
                 rm.TRAIN: [train(1), train(2), train(2)], rm.save_state.CITY: [town(50), town(60)], rm.save_state.BUILDING: [named, building(8, 1, 4)],
                 rm.STATION: [record(rm.STATION, x4="i 7"), record(rm.STATION, x4="i 8"), record(rm.STATION, x4="i 7")]}
        held = {name: name for name in ("players", "companies", "trains", "cities", "buildings", "stations")} | {"calendar": {"minutes": START}, "track": {"records": 12}}
        with tempfile.TemporaryDirectory() as tmp, mock.patch.object(rm.save_state, "inspect", lambda path: held), mock.patch.object(rm.save_state, "tail", lambda data, section, size: parts[size]):
            path = Path(tmp, "month-1.gms")
            path.write_bytes(b"")
            found = rm.read(path, [4, 9])
            with self.assertRaises(rm.Unfit):
                rm.read(path, [4])
        self.assertEqual(list(found["companies"]), [2], "not the player's, not one wound up")
        one = found["companies"][2]
        self.assertEqual((one["trains"], one["stations"]), ([{"bought": 1850, "revenue": 90.0, "upkeep": -3.0, "fuel": -4.0}] * 2, 2))
        self.assertEqual(one["buildings"], {"Tower": 1})
        self.assertEqual((one["towns"]["9"]["year"][0], one["towns"]["9"]["worth"][0]), (5.0, 6.0))
        self.assertEqual({number: town["size"] for number, town in one["towns"].items()}, {"9": 60.0}, "by the town's number, which has a gap before it")


class Changing(unittest.TestCase):
    def named(self, before, after, track=0):
        make = lambda one: {**rm.company(a_company(**{key: value for key, value in one.items() if key != "trains"})), "trains": [0] * one.get("trains", 2)}
        return rm.changes(make(before), make(after), track)

    def test_bonds(self):
        what = lambda before, after: [one["what"] for one in self.named({"bonds": before}, {"bonds": after})]
        self.assertEqual(what((A,), (A, A)), ["bond issued"])
        self.assertEqual(what((A, A), (A,)), ["bond repaid"], "two alike are two")
        self.assertEqual(what((A, A), (B, A)), ["bond exchanged"])
        self.assertEqual(what((A, A), (B,)), ["bond exchanged and changed"])
        self.assertEqual(what((A, B), (B, A)), [], "their order is nothing")
        found = self.named({"bonds": (A,), "cash": 5.0}, {"bonds": (A, B), "cash": 7.0})[0]
        self.assertEqual((found["cash"], found["debt"], found["come"]), ([5.0, 7.0], [500000, 1000000], [[500000, 1880, 0.11]]))

    def test_a_look_for_a_line(self):
        later = {"next_line": START + 1440}
        self.assertEqual([one["what"] for one in self.named({}, later)], ["looked for a line: none"])
        self.assertEqual([one["what"] for one in self.named({}, {**later, "track": 20.0}, track=5)], ["looked for a line: laid"])
        self.assertEqual([one["what"] for one in self.named({}, {**later, "track": 20.0}, track=0)], ["looked for a line: none"], "dearer track without a piece more")
        self.assertEqual([one["what"] for one in self.named({}, later, track=5)], ["looked for a line: none"], "pieces that another laid")
        self.assertEqual(self.named({}, {}), [])

    def test_shares_and_trains(self):
        self.assertEqual([(one["what"], one["by"]) for one in self.named({}, {"shares": 22000, "trains": 3})], [("shares sold", 2000), ("trains", 1)])
        self.assertEqual([(one["what"], one["by"]) for one in self.named({}, {"shares": 19000, "trains": 1})], [("shares bought back", 1000), ("trains", -1)])

    def test_a_game_by_month(self):
        save = lambda month, **companies: {"minutes": START + month * rm.save_state.MONTH, "track": 5, "companies": {int(name[1:]): {**rm.company(a_company(int(name[1:]), **one)), "trains": []} for name, one in companies.items()}}
        found = rm.told([(1, save(0, c2={})), (2, save(1, c2={"bonds": ()}, c4={}))])
        self.assertEqual([(one["month"], one["company"], one["what"]) for one in found["changes"]], [(2, 2, "bond repaid"), (2, 4, "founded")])
        with tempfile.TemporaryDirectory() as tmp, mock.patch.object(rm, "slots", lambda path: []), mock.patch.object(rm, "read", lambda path, numbers: save(int(path.stem.split("-")[1]), c2={})), contextlib.redirect_stderr(io.StringIO()):
            for month in (24, 25, 27):
                Path(tmp, f"month-{month}.gms").write_bytes(b"")
            self.assertEqual([month for month, _ in rm.load(Path(tmp), 24, 25)], [24, 25])
            with self.assertRaises(rm.Unfit):
                rm.load(Path(tmp), None, None)
            out = Path(tmp, "told.json")
            ask = [tmp, "--from", "24", "--to", "25"]
            self.assertEqual([rm.main([*ask, "--out", str(out)]), rm.main([*ask, "--check", str(out)])], [0, 0])
            out.write_text(out.read_text().replace("100.0", "101.0", 1))
            self.assertEqual(rm.main([*ask, "--check", str(out)]), 1)


if __name__ == "__main__":
    unittest.main()

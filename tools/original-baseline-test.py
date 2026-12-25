#!/usr/bin/env python3
"""Tests of the original's baseline (#437): how a save is read
(tools/oracle/save_state.py), how one is replayed (replay_save.py) and how two
runs are compared (baseline.py). Synthetic inputs: no game file, no save of
the original, nothing boots."""

import contextlib
import copy
import hashlib
import io
import json
import os
import struct
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "oracle"))
import baseline
import replay_save
import save_state

START = save_state.minutes_of(1829, 1, 1)
ENDS = replay_save.boundaries(START, 2)


class Dates(unittest.TestCase):
    def test_the_calendar_has_months_of_28_days(self):
        self.assertEqual(START, 884943360)      # what the original's own save stores
        for minutes, date in ((START, "1829-01-01 00:00"), (START + 28 * 1440 - 1, "1829-01-28 23:59"),
                              (START + 28 * 1440, "1829-02-01 00:00"), (START + 336 * 1440, "1830-01-01 00:00")):
            self.assertEqual(save_state.date_of(minutes), date)

    def test_the_boundaries_are_the_next_month_beginnings(self):
        dates = lambda minutes: [save_state.date_of(end) for end in replay_save.boundaries(minutes, 2)]
        self.assertEqual(dates(START), ["1829-02-01 00:00", "1829-03-01 00:00"])
        self.assertEqual(dates(START + 40 * 1440 + 7), ["1829-03-01 00:00", "1829-04-01 00:00"])
        self.assertEqual(dates(START + 335 * 1440), ["1830-01-01 00:00", "1830-02-01 00:00"])


class Records(unittest.TestCase):
    """The bytes of a save, made up at their documented places."""

    def test_a_company(self):
        raw = bytearray(save_state.COMPANY)
        for at, value in ((0, 3), (0x3b, 1), (0x3f, 1), (0x47, 20000), (0x5b, 2), (0x5f, 500), (0x5f + 12, 700)):
            struct.pack_into("<i", raw, at, value)
        raw[4:9] = b"Great"
        struct.pack_into("<f", raw, 0xd7b, 55.0)
        for line, value in ((13, 1000.0), (15, 300.0), (18, -200.0), (1, 9.0)):
            struct.pack_into("<d", raw, 0xd7f + line * 88, value)
        read = save_state.company(bytes(raw))
        self.assertEqual((read["id"], read["name"], read["active"], read["shares"], read["share_price"]),
                         (3, "Great", True, 20000, 55.0))
        self.assertEqual((read["bond_count"], read["bond_principal"]), (2, 1200))
        self.assertEqual((read["cash"], read["track"], read["bonds"], read["express_revenue"]), (1000.0, 300.0, -200.0, 9.0))
        self.assertEqual(read["book_value"], 1100.0, "cash and what it owns less its bonds; revenue is not in it")
        struct.pack_into("<i", raw, 0x5b, 21)
        with self.assertRaises(save_state.Unreadable):
            save_state.company(bytes(raw))

    def test_the_grid_reads_what_is_there_and_ends_where_the_reader_says(self):
        cell = (0b111 | 0b010 << 6).to_bytes(20, "little") + struct.pack("<HHfH", 3, 512, 1.5, 2048) + bytes(12)
        cells = cell + struct.pack("<h", 1) + bytes(6) + bytes(20) + bytes(12) + struct.pack("<h", 0)
        data = bytes(16 + 4 * 4) + cells
        held = {"terrain": {"rows": 1, "cols": 1}, "tiles": {"section_offset": 0, "records": 2, "end_offset": len(data)}}
        read = save_state.grid(data, held)
        self.assertEqual((read["price"][0], read["demand"][0], read["stock"][0], read["demand"][2]), (48, 0.5, 1.5, 2.0))
        self.assertEqual({name: len(values) for name, values in read.items()}, {"price": 106, "demand": 106, "stock": 106})
        self.assertEqual(sum(read["price"][1:]), 0)
        held["tiles"]["end_offset"] += 1
        with self.assertRaises(save_state.Unreadable):
            save_state.grid(data, held)

    def test_the_placed_buildings(self):
        tag = lambda value: struct.pack("<I", value)
        marker = lambda name, x, z: (tag(0x55f1) + bytes([len(name)]) + name + b"\0\0" + tag(0x55f2)
                                     + struct.pack("<3f", x, 9, z) + bytes(14) + tag(0x55f3) + tag(0x5dc1)
                                     + b"\x01a\x01b" + bytes(9) + tag(0x5dc2))
        data = tag(0x36b2) + marker(b"House", 1, 2) + marker(b"Farm", 3, 4)
        held = {"buildings": {"end_offset": 0, "records": 2}}
        self.assertEqual(save_state.placed(data, held), [("House", 1.0, 2.0), ("Farm", 3.0, 4.0)])
        with self.assertRaises(save_state.Unreadable):
            save_state.placed(data[:4] + b"\0" + data[5:], held)

    def test_the_sections_are_the_whole_file_once(self):
        held = {name: {"section_offset": 10 * n + 5, "end_offset": 10 * n + 12} for n, name in enumerate(
            ("tiles", "buildings", "stations", "cars", "trains", "companies", "track", "track_lines", "players",
             "cities", "events"))}
        data = os.urandom(150)
        cuts = save_state.sections(data, held)
        self.assertEqual(b"".join(raw for _, _, raw in cuts), data)
        self.assertEqual(cuts[1][:2], ("tiles", 5))

    def test_a_save_the_reader_refuses_is_refused_with_its_reason(self):
        with tempfile.TemporaryDirectory() as tmp:
            reader = os.path.join(tmp, "reader.py")
            Path(reader).write_text("import sys\nprint('rt3ctl: x.gms: not a save', file=sys.stderr)\nsys.exit(1)\n")
            with self.assertRaises(save_state.Unreadable) as held:
                save_state.inspect(os.path.join(tmp, "x.gms"), f"{sys.executable} {reader}")
            self.assertIn("not a save", str(held.exception))
            with self.assertRaises(save_state.Unreadable):
                save_state.inspect("x.gms", os.path.join(tmp, "no-such-reader"))


class Stages(unittest.TestCase):
    def test_each_boundary_is_reached_slowly_paused_observed_and_saved(self):
        lines = replay_save.stages(START, ENDS)
        self.assertEqual(lines[-1], "end")
        self.assertFalse([line for line in lines if line.startswith("wait ")], "a stage waits for this machine's clock")
        at = lines.index("waitdate 1829-02-01 60")
        self.assertEqual(lines[at - 3:at + 6], [
            "speed 3", "waitdate 1829-01-28 180", "speed 1", "waitdate 1829-02-01 60", "speed 0", "observe month-1",
            "key shift+F7", "waitfile 60 Saved Games/Quicksave.gms", "keep Saved Games/Quicksave.gms month-1"])
        self.assertEqual(lines[lines.index("observe start") - 1], "speed 0", "a start that runs on is no start")
        self.assertLess(lines.index("observe start"), lines.index("speed 3"), "the start is saved after the clock moved")
        self.assertIn("waitdate 1829-03-01 60", lines)

    def test_a_watched_boundary_is_passed_slowly_and_not_stopped_at(self):
        lines = replay_save.stages(START, ENDS, watched=True)
        at = lines.index("watch month-1 1829-02-02 60")
        self.assertEqual(lines[at - 3:at + 3], ["waitdate 1829-01-27 180", "speed 1", "waitdate 1829-01-28 60",
                                                "watch month-1 1829-02-02 60", "cells month-1 1829-02-06 90", "speed 0"])
        self.assertIn("watch month-2 1829-03-02 60", lines)
        alone = replay_save.stages(START, ENDS, watched=True, last=True)
        self.assertEqual([line for line in alone if line.startswith("watch ")], ["watch month-2 1829-03-02 60"])
        self.assertIn("waitdate 1829-02-01 180", alone)

    def test_a_years_end_is_watched_until_the_ledger_opens_and_closed_by_its_ribbon(self):
        lines = replay_save.stages(START, replay_save.boundaries(START, 12), watched=True, last=True)
        at = lines.index("watch month-12 1830-01-01 60 3")
        self.assertEqual(lines[at + 1:at + 5], ["shot ledger-12", "click 182 414", "speed 1", "cells month-12 1830-01-06 90"])
        self.assertIn("speed 5", lines)

    def test_a_year_end_that_is_not_watched_is_saved_once_the_ledger_is_closed(self):
        lines = replay_save.stages(START, replay_save.boundaries(START, 12), fast=1)
        at = lines.index("waitdate 1830-01-01 60")
        self.assertEqual(lines[at - 3:at + 7], [
            "speed 1", "waitdate 1829-12-28 900", "speed 1", "waitdate 1830-01-01 60", "waitfor 182 395 bc361f", "shot ledger-12",
            "click 182 414", "speed 1", "speed 0", "observe month-12"])
        self.assertEqual(sum(line.startswith("click 182 414") for line in lines), 1)
        self.assertNotIn("speed 3", lines)

    def test_whom_to_watch(self):
        fields = {"players[0].company": 5, "players[0].id": 1, "players[0].name": "One", "companies[0].id": 4,
                  "companies[0].name": "Other", "companies[1].id": 5, "companies[1].name": "Own"}
        self.assertEqual(replay_save.whom(fields), {"company": [5, "Own"], "player": [1, "One"]})

    def test_a_lean_run_takes_the_game_and_the_prefix_away_and_nothing_else(self):
        for asked, left in ((["--lean"], False), ([], True)):
            with self.subTest(asked=asked), tempfile.TemporaryDirectory() as tmp:
                save = Path(tmp, "a.gms")
                save.write_bytes(b"save")
                work = Path(tmp, "work")
                place = replay_save.profiles.Place("vanilla-105", work / "vanilla-105")

                def ran(command, **_):
                    if "--plan-only" in command:
                        for folder in (place.game / "Saved Games", place.prefix, place.config, place.runs, place.saves):
                            folder.mkdir(parents=True)
                    else:
                        (place.saves / "start.gms").write_bytes(b"kept")
                    return mock.Mock(returncode=0)
                with mock.patch.object(replay_save.subprocess, "run", ran), mock.patch.object(replay_save, "ROOM", 0), \
                        mock.patch.object(save_state, "inspect", lambda path: {"calendar": {"minutes": START}}), \
                        contextlib.redirect_stdout(io.StringIO()):
                    self.assertEqual(replay_save.main([str(save), "--work", str(work), *asked]), 0)
                self.assertEqual((place.game.exists(), place.prefix.exists()), (left, left))
                self.assertTrue((place.saves / "start.gms").exists() and (place.base / "replay.json").exists())
                self.assertEqual(save.read_bytes(), b"save")

    def test_a_used_working_directory_and_an_unreadable_save_are_refused_before_anything_is_staged(self):
        with tempfile.TemporaryDirectory() as tmp, mock.patch.object(replay_save.subprocess, "run") as ran:
            save, used = Path(tmp, "a.gms"), Path(tmp, "used")
            save.write_bytes(b"save")
            used.mkdir()
            (used / "x").write_text("")
            for work, inspect, why in ((used, {}, "not new"),
                                       (Path(tmp, "new"), {"side_effect": save_state.Unreadable("not a save")}, "not a save")):
                said = io.StringIO()
                with mock.patch.object(save_state, "inspect", **inspect), mock.patch.object(replay_save, "ROOM", 0), contextlib.redirect_stderr(said):
                    self.assertEqual(replay_save.main([str(save), "--work", str(work)]), 2)
                self.assertIn(why, said.getvalue())
            said = io.StringIO()
            with mock.patch.object(replay_save, "ROOM", 1 << 60), contextlib.redirect_stderr(said):
                self.assertEqual(replay_save.main([str(save), "--work", str(Path(tmp, "new"))]), 2)
            self.assertIn("too little room", said.getvalue())
            ran.assert_not_called()


def made_up(minutes, cash=1100000.0, price=(16, 32), houses=1, raw=b"abcdefgh"):
    """A decoded save as save_state.read returns one."""
    return {"file": {"bytes": len(raw), "sha256": hashlib.sha256(raw + str((minutes, cash, price)).encode()).hexdigest()},
            "fields": {"minutes": minutes, "date": save_state.date_of(minutes), "source_map": "Made Up.gmp",
                       "count.trains": 0, "companies[0].name": "Great Republic", "companies[0].cash": cash,
                       "grid.price.total": float(sum(price))},
            "grid": {"price": list(price), "demand": [0.0, 0.5], "stock": [0.0, 1.5]},
            "placed": [("House", float(n), 0.0) for n in range(houses)],
            "sections": [("before tiles", 0, raw[:4]), ("tiles", 4, raw[4:])]}


class Comparing(unittest.TestCase):
    """Two runs, made up. What each case changes is what must be said."""

    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.opened = made_up(START)
        self.states, self.folders = {}, []
        for name in "ab":
            folder = Path(self.tmp.name, name)
            folder.mkdir()
            self.folders.append(folder)
            self.states[name] = {"start": made_up(START), "month-1": made_up(ENDS[0] + 30, cash=1099000.0, houses=2),
                                 "month-2": made_up(ENDS[1] + 40, cash=1098000.0, houses=3)}

    def write(self, name, change=None):
        states = self.states[name]
        record = {
            "schema": replay_save.SCHEMA, "driver_status": 0, "stages": ["end"], "settings_before": {"game.cfg": "x"},
            "input": {"name": "in.gms", **self.opened["file"]}, "start": {"minutes": START},
            "boundaries": [{"minutes": end} for end in ENDS],
            "saves": {tag: dict(state["file"]) for tag, state in states.items()},
            "run": {"failed": None, "installation_unchanged": True, "content": "recorded", "profile": "vanilla-105",
                    "executable_sha256": "e", "fingerprint": "f",
                    "observations": [{"tag": tag, "minutes": state["fields"]["minutes"], "speed": 0, "random": 7}
                                     for tag, state in states.items()]}}
        if change:
            change(record)
        (Path(self.tmp.name, name) / "replay.json").write_text(json.dumps(record))

    def derive(self, change_b=None):
        self.write("a")
        self.write("b", change_b)

        def read(path):
            path = Path(path)
            return copy.deepcopy(self.states[path.parent.parent.name][path.stem])
        with mock.patch.object(save_state, "read", read):
            return baseline.derive(self.opened, self.folders)

    def test_two_runs_alike_are_measured_and_nothing_is_unstable(self):
        out = self.derive()
        self.assertEqual((out["status"], out["reasons"]), ("measured", []))
        self.assertEqual(out["fields"]["unstable"], {})
        self.assertEqual(out["fields"]["moved_alike"]["companies[0].cash"]["values"], [1100000.0, 1099000.0, 1098000.0])
        self.assertIn("count.trains", out["fields"]["never_moved"])
        self.assertEqual(out["buildings"]["month-2"]["came"], {"a": {"House": 2}, "b": {"House": 2}, "both": 2})
        self.assertEqual(out["layout"], {"start": {}, "month-1": {}, "month-2": {}})

    def test_a_field_that_differs_is_unstable_with_its_first_point_and_spread(self):
        self.states["b"]["month-2"] = made_up(ENDS[1] + 50, cash=1098250.0, price=(16, 48), houses=2)
        out = self.derive()
        self.assertEqual(out["status"], "measured", "noise is what is measured, not a failure to measure")
        self.assertEqual(out["fields"]["unstable"]["companies[0].cash"],
                         {"unit": "dollars", "first": "month-2", "spread": 250.0,
                          "a": [1100000.0, 1099000.0, 1098000.0], "b": [1100000.0, 1099000.0, 1098250.0]})
        self.assertNotIn("companies[0].cash", out["fields"]["moved_alike"])
        self.assertNotIn("minutes", out["fields"]["unstable"], "the minutes have a tolerance of their own")
        self.assertEqual(out["grid"]["month-2"]["price"],
                         {"unit": "dollars", "values": 2, "differ": 1, "cargoes": 1, "largest": 16, "held": 2})
        self.assertEqual(out["grid"]["month-1"]["price"]["differ"], 0)
        self.assertEqual(out["buildings"]["month-2"]["came"], {"a": {"House": 2}, "b": {"House": 1}, "both": 1})

    def test_bytes_that_vary_in_one_state_are_told_from_bytes_that_do_not(self):
        self.states["b"]["start"] = made_up(START, raw=b"abcdefgX")
        self.states["b"]["month-1"] = made_up(ENDS[0] + 30, cash=1099000.0, houses=2, raw=b"abcdYfgX")
        out = self.derive()
        self.assertEqual(out["status"], "measured", "a difference of layout is no unequal start")
        self.assertEqual(out["layout"]["start"], {"tiles": {"a": 4, "b": 4, "differ": 1, "beyond_layout": 0}})
        self.assertEqual(out["layout"]["month-1"], {"tiles": {"a": 4, "b": 4, "differ": 2, "beyond_layout": 1}})

    def test_starts_that_differ_say_nothing_about_what_follows(self):
        for state in (made_up(START, cash=1.0), made_up(START, price=(16, 33)), made_up(START, price=(32, 16)),
                      made_up(START, houses=2)):
            with self.subTest(state=state["fields"]):
                self.states["b"]["start"] = state
                out = self.derive()
                self.assertEqual(out["status"], "unequal-start")
                self.assertTrue([why for why in out["reasons"] if why.startswith("run A against run B")])
                self.assertNotIn("fields", out)

    def test_both_runs_away_from_the_input_are_no_equal_start(self):
        for name in "ab":
            self.states[name]["start"] = made_up(START, cash=1.0)
        self.assertEqual(self.derive()["status"], "unequal-start")

    def test_what_is_missing_or_went_wrong_is_never_measured(self):
        def in_run(**changes):
            return lambda record: record["run"].update(changes)
        cases = {
            "the driver ended with 3": lambda record: record.update(driver_status=3),
            "a condition did not come true": in_run(failed="waitdate: the game did not reach 1829-02-01 within 60s"),
            "the installation did not read the same": in_run(installation_unchanged=False),
            "not a recorded one": in_run(content="altered"),
            "it was given another save": lambda record: record["input"].update(sha256="other"),
            "month-2: not observed or not saved": lambda record: record["saves"].pop("month-2"),
            "month-1: not observed or not saved": lambda record: record["run"]["observations"].pop(1),
            "month-1: not the save the run made": lambda record: record["saves"]["month-1"].update(sha256="other"),
            "month-1: the game was not paused": lambda record: record["run"]["observations"][1].update(speed=1),
            "no run log": lambda record: record.update(run=None),
            "the same executable": in_run(executable_sha256="another"),
            "the same stages": lambda record: record.update(stages=["wait 1", "end"]),
            "the same settings": lambda record: record.update(settings_before={}),
        }
        for why, change in cases.items():
            with self.subTest(why=why):
                out = self.derive(change)
                self.assertEqual(out["status"], "incomplete")
                self.assertTrue([said for said in out["reasons"] if why in said], out["reasons"])
                self.assertNotIn("fields", out)

    def test_a_boundary_passed_by_a_quarter_of_a_day_was_missed(self):
        for late, status in ((359, "measured"), (360, "incomplete"), (-1, "incomplete")):
            with self.subTest(late=late):
                self.states["b"]["month-1"] = made_up(ENDS[0] + late, cash=1099000.0, houses=2)
                self.assertEqual(self.derive()["status"], status)

    def test_a_run_that_is_not_there(self):
        self.write("a")
        with mock.patch.object(save_state, "read", lambda path: self.states["a"][Path(path).stem]):
            out = baseline.derive(self.opened, self.folders)
        self.assertEqual((out["status"], out["reasons"]), ("incomplete", ["run B: no readable replay.json (FileNotFoundError)"]))

    def test_only_measured_exits_0(self):
        self.write("a")
        self.write("b")
        for status, code in (("measured", 0), ("unequal-start", 1), ("incomplete", 1)):
            with mock.patch.object(save_state, "read", lambda path: self.opened), \
                    mock.patch.object(baseline, "derive", lambda *_: {"status": status, "reasons": []}), \
                    contextlib.redirect_stdout(io.StringIO()), contextlib.redirect_stderr(io.StringIO()):
                self.assertEqual(baseline.main(["in.gms", *map(str, self.folders)]), code, status)
        with mock.patch.object(save_state, "read", lambda path: self.opened), contextlib.redirect_stderr(io.StringIO()):
            self.assertEqual(baseline.main(["in.gms", str(self.folders[0]), str(self.folders[0])]), 2, "one run given twice")

    def test_a_field_nobody_declared_is_not_compared_in_silence(self):
        self.states["a"]["start"]["fields"]["weather"] = self.states["b"]["start"]["fields"]["weather"] = 1
        self.opened["fields"]["weather"] = 1
        with self.assertRaises(KeyError):
            self.derive()


if __name__ == "__main__":
    unittest.main()

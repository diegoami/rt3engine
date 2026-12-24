#!/usr/bin/env python3
"""Tests of tools/fidelity-scoreboard.py (#436), on a made-up repository: a
board that holds, and one change at a time that must be refused. No game file,
no installation, and not this repository's own rows."""

import contextlib
import copy
import importlib.util
import io
import json
import os
import tempfile
import unittest
from pathlib import Path

HERE = os.path.dirname(os.path.abspath(__file__))
spec = importlib.util.spec_from_file_location("fidelity_scoreboard", os.path.join(HERE, "fidelity-scoreboard.py"))
scoreboard = importlib.util.module_from_spec(spec)
spec.loader.exec_module(scoreboard)

RECORD = """# A record (v1)

## What `it` costs, and [why](x.md)

```sh
# not a heading
```

## Twice
## Twice
"""


def plain(name, area, **changes):
    return {"id": name, "area": area, "mechanic": "What is done", "implementation": "implemented",
            "entry_points": ["crates/engine/src/a.rs::pay"], "gap": None, "evidence": "static",
            "refs": ["docs/evidence/record.md#what-it-costs-and-why"], "build": "vanilla-105", "fixture": None,
            "comparison": None, "result": "unmeasured", "first_mismatch": None, "shows": "first-day",
            "issues": list(scoreboard.RECONCILED), "next_test": "#1: try it", **changes}


COMPARISON = {"rule": "equal within the tolerance", "observation": "the first month boundary", "fields": ["cash"],
              "units": "dollars", "tolerance": 0, "reason": "stored as whole dollars",
              "artifact": "docs/evidence/compared.json", "states": ["rows", "cash", "result"]}


def measured(result="pass", **changes):
    return {"evidence": "differentially-tested", "fixture": ["start"], "comparison": dict(COMPARISON),
            "result": result, "first_mismatch": None, **changes}


class Board(unittest.TestCase):
    def setUp(self):
        held = tempfile.TemporaryDirectory()
        self.addCleanup(held.cleanup)
        self.repo = Path(held.name, "repo")
        self.repo.mkdir()
        Path(held.name, "outside.md").write_text(RECORD, encoding="utf-8")
        for name, text in (("docs/evidence/record.md", RECORD),
                           ("crates/engine/src/a.rs", "pub(crate) fn pay() {}\nstruct Paid;\n// fn gone()\n"),
                           ("docs/evidence/compared.json", json.dumps({"rows": {"cash": {"result": "pass"}}})),
                           (scoreboard.PAGE, f"# Page\n\n{scoreboard.BEGIN}\n{scoreboard.END}\n\nAfter.\n")):
            path = self.repo / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text(text, encoding="utf-8")
        rows = [plain(f"row-{area}", area) for area in scoreboard.AREAS]
        rows += [plain(name, "track") for name in scoreboard.SEEDED]
        self.board = {"schema": scoreboard.SCHEMA, "revision": {"engine": "x"},
                      "builds": {"vanilla-105": {}}, "fixtures": {"start": "a start"},
                      "issues": {str(n): {"state": "open", "disposition": "in a row"} for n in scoreboard.RECONCILED},
                      "outside": {name: "not in the first run" for name in scoreboard.OUTSIDE}, "rows": rows}

    def with_row(self, **changes):
        board = copy.deepcopy(self.board)
        board["rows"][0].update(changes)
        return board

    def refused(self, board, *why):
        wrong = scoreboard.check(board, self.repo)
        for what in why:
            self.assertTrue([said for said in wrong if what in said], f"{what!r} is not in {wrong}")
        self.assertEqual(len(wrong), len(why), wrong)

    def test_the_board_holds(self):
        self.assertEqual(scoreboard.check(self.board, self.repo), [])

    def test_a_row_that_was_not_measured_cannot_pass(self):
        """The synthetic failing row of #436."""
        for evidence in ("static", "observed"):
            for result in ("pass", "mismatch", "unstable"):
                with self.subTest(evidence=evidence, result=result):
                    self.refused(self.with_row(evidence=evidence, fixture=["start"], result=result),
                                 f"row-clock-rng: reported as {result}, but the evidence is {evidence}")
        self.refused(self.with_row(evidence="unknown", refs=[], result="pass"), "the evidence is unknown")

    def test_a_result_is_the_one_its_artifact_states(self):
        self.assertEqual(scoreboard.check(self.with_row(**measured()), self.repo), [])
        self.refused(self.with_row(**measured("mismatch", first_mismatch="cash at month 1")), "states 'pass'")
        self.refused(self.with_row(**measured("unmeasured")), "differentially tested, but unmeasured", "states 'pass'")
        (self.repo / "docs/evidence/compared.json").write_text('{"rows": {"cash": {"result": "mismatch"}}}')
        self.refused(self.with_row(**measured()), "reported as pass, but docs/evidence/compared.json states 'mismatch'")
        self.refused(self.with_row(**measured("mismatch")), "first mismatch None")
        self.assertEqual(scoreboard.check(self.with_row(**measured("mismatch", first_mismatch="cash at month 1")), self.repo), [])

    def test_an_artifact_that_is_gone_or_states_nothing(self):
        for changes, why in (({"artifact": "docs/evidence/gone.json"}, "gone.json: no such file"),
                             ({"states": ["rows", "debt"]}, "states no result"),
                             ({"artifact": "docs/evidence/record.md"}, "states no result")):
            with self.subTest(why=why):
                self.refused(self.with_row(**measured(comparison={**COMPARISON, **changes})), why)

    def test_a_comparison_declares_everything_first(self):
        for name in scoreboard.DECLARED:
            with self.subTest(name=name):
                held = {key: value for key, value in COMPARISON.items() if key != name}
                self.refused(self.with_row(**measured(comparison=held)), f"does not declare {name}")
        self.refused(self.with_row(**measured(comparison=None)), "does not declare rule")
        self.refused(self.with_row(comparison=COMPARISON), "was not differentially tested")

    def test_broken_references(self):
        for ref, why in (("docs/evidence/gone.md", "gone.md: no such file"), ("docs/evidence", "no such file"),
                         ("docs/evidence/record.md#nowhere", "no such heading"),
                         ("docs/evidence/record.md#not-a-heading", "no such heading"),
                         ("docs/evidence/record.md#twice-2", "no such heading"), ("../outside.md", "no such file")):
            with self.subTest(ref=ref):
                self.refused(self.with_row(refs=[ref]), why)
        self.assertEqual(scoreboard.check(self.with_row(refs=["docs/evidence/record.md#twice-1"]), self.repo), [])
        for evidence, fixture in (("static", None), ("observed", ["start"])):
            self.refused(self.with_row(evidence=evidence, fixture=fixture, refs=[]), "but no reference")

    def test_broken_entry_points(self):
        self.assertEqual(scoreboard.check(self.with_row(entry_points=["crates/engine/src/a.rs::Paid"]), self.repo), [])
        for point, why in (("crates/engine/src/b.rs::pay", "no such Rust file"), ("crates/engine/src/a.rs::pays", "nothing of that name"),
                           ("crates/engine/src/a.rs::gone", "nothing of that name"),
                           ("crates/engine/src/a.rs", "nothing of that name"), ("docs/evidence/record.md::A", "no such Rust file")):
            with self.subTest(point=point):
                self.refused(self.with_row(entry_points=[point]), why)
        self.refused(self.with_row(entry_points=[]), "implemented, but no Rust entry point")
        self.refused(self.with_row(implementation="missing", entry_points=[]), "is not said")
        self.assertEqual(scoreboard.check(self.with_row(implementation="missing", entry_points=[], gap="all of it"), self.repo), [])

    def test_what_a_row_may_not_leave_out(self):
        for changes, why in (({"next_test": None}, "no next test"), ({"build": None}, "is not one of the builds"),
                             ({"evidence": "observed"}, "but no fixture"), ({"fixture": ["nobody's"]}, "is not one of the fixtures"),
                             ({"area": "sea"}, "area 'sea' is not one of"), ({"evidence": "proven"}, "evidence 'proven'"),
                             ({"implementation": "done"}, "implementation 'done'"), ({"shows": "soon"}, "shows 'soon'"),
                             ({"mechanic": " "}, "no mechanic"), ({"issues": [*scoreboard.RECONCILED, 9999]}, "#9999 is not in the list")):
            with self.subTest(why=why):
                board = self.with_row(**changes)
                if "area" in changes:
                    board["rows"].append(plain("another", "clock-rng"))
                self.refused(board, why)
        board = self.with_row()
        del board["rows"][0]["gap"]
        self.refused(board, "fields missing ['gap']")
        board = self.with_row(percent=80)
        self.refused(board, "unknown ['percent']")

    def test_what_the_board_may_not_leave_out(self):
        board = copy.deepcopy(self.board)
        board["rows"] = [row for row in board["rows"] if row["area"] != "weather"]
        self.refused(board, "no row for the area weather")
        board = copy.deepcopy(self.board)
        board["rows"] = [row for row in board["rows"] if row["id"] != "building-surcharge"]
        self.refused(board, "the row building-surcharge that #436 asks for")
        board = copy.deepcopy(self.board)
        board["outside"].pop("ui")
        self.refused(board, "ui: not recorded as outside")
        board = copy.deepcopy(self.board)
        board["issues"]["7"] = {"state": "open", "disposition": "none"}
        self.refused(board, "issue #7: no row")
        board["issues"]["7"] = {"state": "open"}
        self.refused(board, "issue #7: no state or no disposition", "issue #7: no row")
        board = copy.deepcopy(self.board)
        board["rows"].append(plain("row-cargo", "cargo"))
        self.refused(board, "row-cargo: twice")
        board = copy.deepcopy(self.board)
        board["issues"].pop("62")
        for row in board["rows"]:
            row["issues"].remove(62)
        self.refused(board, "issue #62: not reconciled")
        self.assertEqual(scoreboard.check({"schema": "x"}, self.repo), ["schema 'x', not fidelity-scoreboard/v1"])

    def test_the_gaps_are_ranked_by_when_they_show(self):
        board = copy.deepcopy(self.board)
        board["rows"] = [plain("late", "track", shows="later", implementation="missing"),
                         plain("built", "track", shows="import"),
                         plain("absent", "track", shows="import", implementation="missing"),
                         plain("proven", "track", shows="import", **measured())]
        self.assertEqual([row["id"] for row in scoreboard.gaps(board)], ["absent", "built", "late"])

    def run_main(self, *args):
        said = io.StringIO()
        with contextlib.redirect_stdout(said), contextlib.redirect_stderr(said):
            code = scoreboard.main([*args, "--repo", str(self.repo)])
        return code, said.getvalue()

    def test_the_command_writes_the_page_once_and_checks_it(self):
        rows, page = self.repo / scoreboard.ROWS, self.repo / scoreboard.PAGE
        rows.write_text(json.dumps(self.board))
        self.assertEqual(self.run_main("--check"), (1, f"fidelity-scoreboard: {scoreboard.PAGE} does not show the rows: "
                                                       "run fidelity-scoreboard.py --write\n"))
        self.assertEqual(self.run_main("--write")[0], 0)
        self.assertEqual(self.run_main("--check")[0], 0)
        text = page.read_text()
        self.assertTrue(text.startswith("# Page\n") and text.endswith("\n\nAfter.\n"))
        count = len(self.board["rows"])
        self.assertIn(f"Compared on the same input: **0 of {count}**", text)
        self.assertIn(f"Unmeasured: {count} of {count}.", text)
        self.assertIn("| 1 | first-day | `row-clock-rng` | implemented | static | **nothing** | #1: try it |", text)
        written = text
        rows.write_text(json.dumps(self.with_row(result="pass")))
        code, said = self.run_main("--write")
        self.assertEqual(code, 1)
        self.assertIn("row-clock-rng: reported as pass", said)
        self.assertEqual(page.read_text(), written, "a board that does not hold was written to the page")
        rows.write_text(json.dumps(self.board))
        page.write_text("# Page without its marks\n")
        self.assertEqual(self.run_main("--check")[0], 1)
        rows.unlink()
        self.assertEqual(self.run_main("--check")[0], 1)


if __name__ == "__main__":
    unittest.main()

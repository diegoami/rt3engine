#!/usr/bin/env python3
"""Tests of tools/address-survey.py: the extraction rules on text fixtures
and the file selection on a throwaway git repository in a temporary
directory. No external reference and no game file is read."""
import contextlib
import importlib.util
import io
import json
import os
import shutil
import subprocess
import sys
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
spec = importlib.util.spec_from_file_location("address_survey", os.path.join(HERE, "address-survey.py"))
survey = importlib.util.module_from_spec(spec)
spec.loader.exec_module(survey)

CATALOGUE = """# Rewrite progress

| Band | Functions done |
|---|---|
| game | 1 / 3 |

| 0x404ce0 | AI_PlanFirstRoute | src/game/AI.cpp |
| 0x48abf0 | Track_BuildCost | src/game/Track.cpp |
| 0x412700 | Inside_A_Function | src/game/X.cpp |
| not an address | row | skipped |
"""


OURS = ("INFO  Functions.java> FN: 00401000 FUN_00401000 body 64 to 0040103f (GhidraScript)\n"
        "FN: 00404ce0 FUN_00404ce0 body 48 to 00404d0f\n"
        "FN: 004126f0 FUN_004126f0 body 272 to 004127ff\n"
        "FN: 005a7000 FUN_005a7000 body 100 to 005a7063\n")
CATALOGUE_LIST = ("00401000 FUN_00401000\n00404ce0 AI_PlanFirstRoute\n00412700 FUN_00412700\n"
                  "00412f00 FUN_00412f00\n005a76ee FUN_005a76ee\n")
PATCHED = json.dumps({
    "schema": "exe-diff-functions/v1", "base": {"label": "base"}, "other_sha256": "ab" * 32,
    "patched_function_count": 2,
    "patched_functions": [{"entry": "0x404ce0", "ranges": [["0x404d00", "0x404d03"]]},
                          {"entry": "0x4126f0", "ranges": [["0x4126fa", "0x4126fb"]]}],
    "text_ranges_without_function": [["0x409000", "0x409001"]],
})


def git(repo, *args):
    subprocess.run(["git", "-C", repo, "-c", "user.name=t", "-c", "user.email=t@example.invalid", *args],
                   capture_output=True, check=True)


def repository(path, files):
    os.makedirs(os.path.join(path, "docs", "evidence"))
    for rel, text in files.items():
        target = os.path.join(path, *rel.split("/"))
        os.makedirs(os.path.dirname(target), exist_ok=True)
        with open(target, "w", encoding="utf-8") as f:
            f.write(text)
    git(path, "init", "-q")
    git(path, "add", "-A")
    git(path, "commit", "-q", "-m", "fixture")
    return subprocess.run(["git", "-C", path, "rev-parse", "HEAD"], capture_output=True, text=True,
                          check=True).stdout.strip()


@contextlib.contextmanager
def quiet():
    """Captures what a run prints: the report on stdout, its one-line verdict on stderr."""
    out, err = io.StringIO(), io.StringIO()
    with contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
        yield {"out": out, "err": err}


INDEX = """# Evidence
[a](a.md) [again](a.md) [anchored](a.md#x) [b](b.md) [missing](c.md) [slash](../ui/README.md)
[ui](ui-tools-v1.md) [m10](m10-assets-v1.md) [rt3play](rt3play-v1.md) [win](m9-windows-run.md) [pdf](x.pdf)
"""
A = ("The cost is at 0x0048abf0 and again 0x48ABF0; edges 0x400fff 0x401000 0x517bff 0x517c00; "
     "too short 0x12345; too long 0x123456789; glued 0x48abf0g and A0x48abf0 and 0x48abf0_.")
B = "Rivals plan at 0x404ce0; an interior label 0x412700."
FILES = {"docs/evidence/README.md": INDEX, "docs/evidence/a.md": A, "docs/evidence/b.md": B}


class Extraction(unittest.TestCase):
    def test_whole_tokens_of_six_to_eight_digits_in_the_code_band(self):
        cited = survey.cited_addresses({"a.md": A, "b.md": B})
        self.assertEqual({f"{k:#x}": sorted(v) for k, v in cited.items()},
                         {"0x48abf0": ["a.md"], "0x401000": ["a.md"], "0x517bff": ["a.md"],
                          "0x404ce0": ["b.md"], "0x412700": ["b.md"]})

    def test_the_rule_is_the_one_the_report_states(self):
        """Six to eight digits, a whole token. The address band already keeps
        out shorter and longer values, so only this pins the stated rule."""
        self.assertEqual(survey.ADDRESS.findall("0x0048abf0 0x48ABF0 0x400fff 0x401000"),
                         ["0048abf0", "48ABF0", "400fff", "401000"])
        self.assertEqual(survey.ADDRESS.findall("0x12345 0x123456789 0x48abf0g A0x48abf0 0x48abf0_ 48abf0"), [])
        self.assertEqual(survey.LINK.findall("[a](a.md) [x](a.md#part) [y](b.pdf) [z](deep/c.md)"),
                         ["a.md", "a.md", "deep/c.md"])              # the slash is filtered where the names are chosen

    def test_catalogue_rows(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = os.path.join(tmp, "progress.md")
            with open(path, "w", encoding="utf-8") as f:
                f.write(CATALOGUE)
            rows = survey.catalogue(path)
        self.assertEqual(sorted(f"{k:#x}" for k in rows), ["0x404ce0", "0x412700", "0x48abf0"])
        self.assertEqual(rows[0x48ABF0], {"name": "Track_BuildCost", "subsystem": "src/game/Track.cpp"})


class Survey(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.mkdtemp(prefix="rt3-survey-")
        self.repo = os.path.join(self.tmp, "repo")
        self.head = repository(self.repo, FILES)
        self.reference = os.path.join(self.tmp, "reference")

    def tearDown(self):
        shutil.rmtree(self.tmp, ignore_errors=True)

    def catalogue(self):
        """A reference repository holding the catalogue; returns its HEAD."""
        repository(self.reference, {"docs/progress.md": CATALOGUE})
        return subprocess.run(["git", "-C", self.reference, "rev-parse", "HEAD"], capture_output=True, text=True,
                              check=True).stdout.strip()

    def test_file_selection_follows_the_index_links(self):
        names, texts = survey.evidence_files(self.repo, "HEAD")
        self.assertEqual(names, ["a.md", "b.md", "c.md"])     # linked, anchors included; slash and excluded names out
        self.assertEqual(sorted(texts), ["a.md", "b.md"])

    def test_without_the_reference_the_correspondence_is_not_measured(self):
        with quiet() as streams:
            self.assertEqual(survey.main(["--repo", self.repo, "--revision", "HEAD"]), 1)
        self.assertIn("not measured", streams["err"].getvalue())
        report, rows = survey.survey(self.repo, "HEAD", None, None)
        self.assertEqual((report["correspondence"], rows), (None, None))
        self.assertTrue(report["status"].startswith("incomplete"))
        self.assertEqual(report["evidence"]["unreadable_files"], ["c.md"])
        self.assertEqual(report["cited"], {"total": 5, "aligned": 4, "unaligned": 1})
        self.assertEqual(report["address_columns"], ["va", "aligned", "cited_in"])
        self.assertEqual(report["addresses"][0], ["0x401000", True, [0]])   # cited in a.md, the first file
        self.assertEqual(sorted(va for va, _, _ in report["addresses"]),
                         ["0x401000", "0x404ce0", "0x412700", "0x48abf0", "0x517bff"])
        self.assertNotIn(self.tmp, json.dumps(report))

    def test_with_a_catalogue_the_counts_are_measured(self):
        self.catalogue()
        report, _ = survey.survey(self.repo, "HEAD", self.reference, None)
        c = report["correspondence"]
        self.assertEqual((c["matched"], c["aligned_total"], c["matched_aligned"], c["unaligned_matched"]), (3, 4, 3, 0))
        self.assertEqual(c["aligned_unmatched"], ["0x401000"])
        self.assertEqual(c["by_subsystem"], {"src/game/AI.cpp": 1, "src/game/Track.cpp": 1, "src/game/X.cpp": 1})
        self.assertEqual(c["cited_by_64k_block"],
                         {"0x40xxxx": 2, "0x41xxxx": 1, "0x48xxxx": 1, "0x51xxxx": 1})
        self.assertIsNone(report["reference"]["matches_requested"])      # no revision was requested
        self.assertIn("other than the requested", report["status"])
        self.assertEqual(report["address_columns"], ["va", "aligned", "cited_in", "catalogue name", "catalogue source"])
        self.assertEqual(report["addresses"][1][3:], ["AI_PlanFirstRoute", "src/game/AI.cpp"])   # 0x404ce0
        self.assertEqual(report["addresses"][0][3:], [None, None])                              # 0x401000: no entry
        self.assertEqual(report["addresses"][1][2], [1])                                       # cited in b.md

    def test_the_reference_revision_is_recorded_and_checked(self):
        reference_head = self.catalogue()
        self.assertNotEqual(reference_head, self.head)       # two repositories, two revisions
        good = ["--repo", self.repo, "--revision", "HEAD", "--reference", self.reference]
        with quiet() as streams:
            self.assertEqual(survey.main(good + ["--reference-revision", reference_head]), 0)
            self.assertEqual(survey.main(good + ["--reference-revision", "0" * 40]), 1)
        self.assertIn("status=measured on a reference revision other than the requested one", streams["err"].getvalue())
        report, _ = survey.survey(self.repo, "HEAD", self.reference, reference_head)
        self.assertEqual(report["status"], "measured")
        self.assertTrue(report["reference"]["matches_requested"])
        self.assertEqual(report["reference"]["checked_out_revision"], reference_head)

    def test_a_reference_without_a_catalogue_is_incomplete(self):
        repository(self.reference, {"README.md": "no catalogue here"})
        report, rows = survey.survey(self.repo, "HEAD", self.reference, None)
        self.assertTrue(report["status"].startswith("incomplete"))
        self.assertEqual((report["correspondence"], rows, report["reference"]["catalogue_rows"]), (None, None, None))

    def test_an_unknown_revision_of_the_evidence_stops_the_survey(self):
        with self.assertRaises(SystemExit):
            survey.evidence_files(self.repo, "0" * 40)


class Measurements(unittest.TestCase):
    """The two #446 measurements that need this repository's own Ghidra run."""

    def setUp(self):
        self.tmp = tempfile.mkdtemp(prefix="rt3-survey-m-")
        self.repo = os.path.join(self.tmp, "repo")
        repository(self.repo, FILES)
        self.reference = os.path.join(self.tmp, "reference")
        self.reference_head = repository(self.reference, {"docs/progress.md": CATALOGUE})

    def tearDown(self):
        shutil.rmtree(self.tmp, ignore_errors=True)

    def write(self, name, text):
        path = os.path.join(self.tmp, name)
        with open(path, "w", encoding="utf-8") as f:
            f.write(text)
        return path

    def test_function_entries_are_compared_by_start_and_extent(self):
        ours, theirs = self.write("ours.txt", OURS), self.write("list.txt", CATALOGUE_LIST)
        measured = survey.function_entries(ours, theirs)
        self.assertEqual((measured["ours"], measured["catalogue"], measured["common"]),
                         ({"function_starts": 4, "not_in_catalogue": 2}, {"entries": 5}, 2))
        self.assertEqual(measured["catalogue_entries_not_function_starts_of_ours"],
                         ["0x412700", "0x412f00", "0x5a76ee"])
        self.assertEqual(measured["of_which_inside_another_function_of_ours"], 1)   # 0x412700, not 0x412f00
        self.assertEqual(measured["by_band"], {
            "0x40-0x51 (game code)": {"catalogue": 4, "function_starts_of_ours": 2},
            "0x54-0x5c7 (libraries)": {"catalogue": 1, "function_starts_of_ours": 0}})
        self.assertEqual(measured["schema"], "function-entries/v1")

    def test_citations_are_joined_to_changed_functions_by_extent(self):
        extents = survey.load_extents(self.write("ours.txt", OURS))
        cited = {0x404CE0: {"b.md"}, 0x404D02: {"a.md"}, 0x412700: {"b.md"}, 0x401000: {"a.md"}, 0x409000: {"a.md"}}
        catalogue = {0x404CE0: {"name": "AI_PlanFirstRoute", "subsystem": "src/game/AI.cpp"}}
        join = survey.cited_in_patched(cited, {"a.md": 0, "b.md": 1}, catalogue, json.loads(PATCHED), extents)
        self.assertEqual((join["cited_total"], join["cited_in_changed_functions"], join["of_which_in_a_changed_range"],
                          join["patched_function_count"], join["other_sha256"]), (5, 3, 1, 2, "ab" * 32))
        self.assertEqual([(a["va"], a["function"], a["differs_itself"], a["cited_in"]) for a in join["addresses"]],
                         [("0x404ce0", "0x404ce0", False, [1]), ("0x404d02", "0x404ce0", True, [0]),
                          ("0x412700", "0x4126f0", False, [1])])
        self.assertEqual(join["addresses"][0]["catalogue"]["name"], "AI_PlanFirstRoute")   # a lead, not authority

    def test_main_writes_each_measurement_to_its_own_file(self):
        ours = self.write("ours.txt", OURS)
        theirs = self.write("list.txt", CATALOGUE_LIST)
        patched = self.write("patched.json", PATCHED)
        entries, join = os.path.join(self.tmp, "e.json"), os.path.join(self.tmp, "j.json")
        good = ["--repo", self.repo, "--revision", "HEAD", "--reference", self.reference,
                "--reference-revision", self.reference_head, "--out", os.path.join(self.tmp, "r.json")]
        with quiet() as streams:
            self.assertEqual(survey.main(good + ["--function-list", ours, "--catalogue-functions", theirs,
                                                 "--function-entries-out", entries, "--patched", patched,
                                                 "--patched-out", join]), 0)
        with open(os.path.join(self.tmp, "r.json"), encoding="utf-8") as f:
            report = json.load(f)
        self.assertEqual(sorted(report), ["address_columns", "addresses", "cited", "correspondence", "evidence",
                                          "producer", "reference", "rules", "schema", "status"])
        with open(entries, encoding="utf-8") as f:
            self.assertEqual(json.load(f)["common"], 2)
        with open(join, encoding="utf-8") as f:
            self.assertEqual(json.load(f)["schema"], "cited-in-patched/v1")
        refused = [
            (good + ["--patched", patched, "--patched-out", join], "needs --function-list"),
            (good + ["--function-list", os.path.join(self.tmp, "none.txt")], "no such file"),
            (good + ["--patched-out", join], "needs --patched"),
        ]
        for bad, why in refused:
            with self.subTest(why=why), quiet() as streams:
                with self.assertRaises(SystemExit):
                    survey.main(bad)
            self.assertIn(why, streams["err"].getvalue())


if __name__ == "__main__":
    unittest.main()

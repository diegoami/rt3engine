#!/usr/bin/env python3
"""Tests of tools/version-cases.py validation and the committed case report.
No game file or installation is read."""
import copy
import importlib.util
import json
import os
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(HERE)
spec = importlib.util.spec_from_file_location("version_cases", os.path.join(HERE, "version-cases.py"))
vc = importlib.util.module_from_spec(spec)
spec.loader.exec_module(vc)


def load(path):
    with open(os.path.join(REPO, path), encoding="utf-8") as f:
        return json.load(f)


class CaseValidation(unittest.TestCase):
    def setUp(self):
        self.report = load("docs/evidence/version-cases-v1.json")
        self.register = load("docs/evidence/version-differences-v1.json")

    def errors(self, report=None):
        return vc.validate_cases(report or self.report, self.register)

    def test_committed_cases_are_valid_and_cover_all_seven(self):
        self.assertEqual(self.errors(), [])
        ids = [c["id"] for c in self.report["cases"]]
        self.assertEqual(ids, list(vc.EXPECTED_IDS))
        s = self.report["summary"]
        self.assertEqual(s["cases"], 7)
        self.assertFalse(s["behavioural_delta_confirmed"])
        self.assertGreater(s["completed_checks"], 0)
        self.assertGreater(s["open_acceptance"], 0)
        for case in self.report["cases"]:
            self.assertTrue(case["checks_completed"])
            self.assertTrue(case["acceptance_open"])
            self.assertIn(case["register_entry"], {e["id"] for e in self.register["entries"]})
            self.assertTrue(case["missing_fixtures"])
            self.assertTrue(case["controls"])

    def test_duplicate_or_missing_case_is_rejected(self):
        bad = copy.deepcopy(self.report)
        bad["cases"].append(copy.deepcopy(bad["cases"][0]))
        bad["case_count"] += 1
        bad["summary"]["cases"] += 1
        self.assertTrue(any("duplicate case id" in e for e in self.errors(bad)))
        bad = copy.deepcopy(self.report)
        bad["cases"].pop()
        bad["case_count"] -= 1
        bad["summary"]["cases"] -= 1
        errors = self.errors(bad)
        self.assertTrue(any("expected 7 cases" in e for e in errors))
        self.assertTrue(any("case set is not the seven" in e for e in errors))

    def test_missing_provenance_and_open_criteria_are_rejected(self):
        bad = copy.deepcopy(self.report)
        bad["cases"][0]["checks_completed"] = []
        self.assertTrue(any("no completed check" in e for e in self.errors(bad)))
        bad = copy.deepcopy(self.report)
        bad["cases"][0]["acceptance_open"] = []
        self.assertTrue(any("no open acceptance" in e for e in self.errors(bad)))
        bad = copy.deepcopy(self.report)
        bad["cases"][0]["checks_completed"][0]["method"] = ""
        self.assertTrue(any("check missing method" in e for e in self.errors(bad)))
        bad = copy.deepcopy(self.report)
        bad["cases"][0]["acceptance_open"][0]["pass_criteria"] = ""
        self.assertTrue(any("missing procedure/criteria/needs" in e for e in self.errors(bad)))

    def test_unsupported_profile_and_missing_register_link_are_rejected(self):
        bad = copy.deepcopy(self.report)
        bad["baseline"]["profiles"]["vanilla-105"]["sha256"] = "0" * 64
        self.assertTrue(any("unrecognized or mislabeled digest" in e for e in self.errors(bad)))
        bad = copy.deepcopy(self.report)
        bad["cases"][0]["register_entry"] = "no-such-entry"
        self.assertTrue(any("register_entry not in" in e for e in self.errors(bad)))
        bad = copy.deepcopy(self.report)
        bad["baseline"]["profiles"]["community-999"] = {"sha256": "a" * 64}
        # Extra profiles are tolerated only if not referenced; a missing required one fails.
        del bad["baseline"]["profiles"]["community-106-full"]
        self.assertTrue(any("missing profile community-106-full" in e for e in self.errors(bad)))

    def test_unrun_acceptance_cannot_be_marked_passed_or_claim_run_equivalence(self):
        bad = copy.deepcopy(self.report)
        bad["cases"][0]["acceptance_open"][0]["status"] = "passed"
        self.assertTrue(any("marked passed without both-build runs" in e for e in self.errors(bad)))
        bad = copy.deepcopy(self.report)
        bad["cases"][0]["checks_completed"][0]["result"] = "verified in play on both builds"
        self.assertTrue(any("run-level equivalence wording" in e for e in self.errors(bad)))
        bad = copy.deepcopy(self.report)
        bad["summary"]["behavioural_delta_confirmed"] = True
        self.assertTrue(any("claims a behavioural delta" in e for e in self.errors(bad)))

    def test_summary_counts_must_match_the_cases(self):
        bad = copy.deepcopy(self.report)
        bad["summary"]["completed_checks"] += 1
        self.assertTrue(any("completed_checks mismatch" in e for e in self.errors(bad)))
        bad = copy.deepcopy(self.report)
        bad["summary"]["open_acceptance"] += 1
        self.assertTrue(any("open_acceptance mismatch" in e for e in self.errors(bad)))

    def test_static_checks_cover_the_reported_controls(self):
        by_id = {c["id"]: c for c in self.report["cases"]}
        industry = " ".join(x["result"] for x in by_id["F0c-industry-timing"]["checks_completed"])
        self.assertIn("241920", industry)
        self.assertIn("0x401bf9", industry)
        save = " ".join(x["result"] for x in by_id["F0c-save-map-framing"]["checks_completed"])
        self.assertIn("9701/9801", save)
        self.assertIn("9901", save)
        self.assertIn("v9801 exit 1", save)
        self.assertIn("v9901 exit 1", save)
        loco = " ".join(x["result"] for x in by_id["F0c-locomotive-effects"]["checks_completed"])
        self.assertIn("vanilla limit 100", loco)
        self.assertIn("community limit 129", loco)
        hidden = " ".join(x["result"] for x in by_id["F0c-hidden-recipes"]["checks_completed"])
        self.assertIn("full 25 of 159", hidden)
        self.assertIn("vanilla 0 offset-40=2 of 99", hidden)


if __name__ == "__main__":
    unittest.main()

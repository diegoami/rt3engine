#!/usr/bin/env python3
"""Tests of tools/version-register.py: validation rules and parsers on
synthetic data. No game file or installation is read by these tests; the
committed register is checked against the committed #446 citation artifact."""
import copy
import importlib.util
import json
import os
import struct
import sys
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(HERE)
spec = importlib.util.spec_from_file_location("version_register", os.path.join(HERE, "version-register.py"))
vr = importlib.util.module_from_spec(spec)
spec.loader.exec_module(vr)


def load_register():
    with open(os.path.join(REPO, "docs/evidence/version-differences-v1.json"), encoding="utf-8") as f:
        return json.load(f)


def cited_addresses():
    with open(os.path.join(REPO, "docs/evidence/community-106-cited-patch-v1.json"), encoding="utf-8") as f:
        return [r["va"] for r in json.load(f)["addresses"]]


class RegisterValidation(unittest.TestCase):
    def setUp(self):
        self.report = load_register()
        self.cited = cited_addresses()

    def errors(self, report=None):
        return vr.validate_register(report or self.report, self.cited)

    def test_committed_register_is_valid_and_partitions_the_76_addresses(self):
        self.assertEqual(self.errors(), [])
        groups = self.report["address_backlog"]["groups"]
        self.assertEqual(sum(g["address_count"] for g in groups), 76)
        self.assertEqual(len(self.cited), 76)
        self.assertEqual({a["va"] for g in groups for a in g["addresses"]}, set(self.cited))
        self.assertEqual([g["priority"] for g in groups], sorted(g["priority"] for g in groups))

    def test_duplicate_entry_id_is_rejected(self):
        bad = copy.deepcopy(self.report)
        bad["entries"].append(copy.deepcopy(bad["entries"][0]))
        self.assertTrue(any("duplicate entry id" in e for e in self.errors(bad)))

    def test_missing_provenance_is_rejected(self):
        bad = copy.deepcopy(self.report)
        bad["entries"][0]["records"] = []
        self.assertTrue(any("no records" in e for e in self.errors(bad)))
        bad = copy.deepcopy(self.report)
        bad["entries"][0]["input"] = ""
        self.assertTrue(any("missing input" in e for e in self.errors(bad)))
        bad = copy.deepcopy(self.report)
        bad["entries"][0]["records"][0]["source"] = ""
        self.assertTrue(any("missing source" in e for e in self.errors(bad)))

    def test_unsupported_profile_is_rejected(self):
        bad = copy.deepcopy(self.report)
        bad["entries"][0]["both_build_observations"][0]["profile"] = "community-999"
        self.assertTrue(any("unsupported profile" in e for e in self.errors(bad)))
        bad = copy.deepcopy(self.report)
        bad["profiles"][0]["sha256"] = "0" * 64
        self.assertTrue(any("unrecognized or mislabeled" in e for e in self.errors(bad)))

    def test_false_equivalence_and_unproven_behaviour_are_rejected(self):
        bad = copy.deepcopy(self.report)
        bad["entries"][0]["version_sensitivity"] = "shared"
        self.assertTrue(any("shared sensitivity requires" in e for e in self.errors(bad)))
        bad = copy.deepcopy(self.report)
        bad["entries"][0]["records"][0]["statement"] = "This proves equivalence of both builds."
        self.assertTrue(any("false-equivalence" in e for e in self.errors(bad)))
        bad = copy.deepcopy(self.report)
        bad["entries"][0]["behavioural_delta_confirmed"] = True
        self.assertTrue(any("behavioural_delta_confirmed" in e for e in self.errors(bad)))
        bad = copy.deepcopy(self.report)
        bad["entries"][0]["version_sensitivity"] = "different"
        bad["entries"][0]["both_build_observations"] = [
            o for o in bad["entries"][0]["both_build_observations"] if o["profile"] != "community-106"]
        self.assertTrue(any("requires observations of both" in e for e in self.errors(bad)))

    def test_duplicate_or_missing_addresses_are_rejected(self):
        bad = copy.deepcopy(self.report)
        groups = bad["address_backlog"]["groups"]
        groups[1]["addresses"].append(copy.deepcopy(groups[0]["addresses"][0]))
        groups[1]["address_count"] += 1
        self.assertTrue(any("duplicate address allocation" in e for e in self.errors(bad)))
        bad = copy.deepcopy(self.report)
        bad["address_backlog"]["groups"][0]["addresses"].pop(0)
        bad["address_backlog"]["groups"][0]["address_count"] -= 1
        self.assertTrue(any("does not partition" in e for e in self.errors(bad)))

    def test_entry_reference_outside_backlog_is_rejected(self):
        bad = copy.deepcopy(self.report)
        bad["entries"][0]["affected_addresses"].append("0x4010f0")
        bad["additional_evidence_addresses"] = [
            a for a in bad["additional_evidence_addresses"] if a != "0x4010f0"]
        self.assertTrue(any("outside the backlog" in e for e in self.errors(bad)))

    def test_a_well_formed_entry_cannot_claim_equivalence_from_addresses_alone(self):
        bad = copy.deepcopy(self.report)
        e = bad["entries"][0]
        e["records"].append({
            "class": "confirmed_observation",
            "statement": "The addresses match, so the builds are provably equivalent.",
            "source": "address list", "confidence": "high",
        })
        self.assertTrue(any("false-equivalence" in e for e in self.errors(bad)))


class Parsers(unittest.TestCase):
    def test_bca_parses_offset_40_flags_and_detects_value_2(self):
        rule = bytearray(188)
        struct.pack_into("<If", rule, 0, 1, 0.0)
        rule[8:28] = b"{Demand Only}".ljust(20, b"\0")
        struct.pack_into("<hh", rule, 0x20, 1800, 9999)
        struct.pack_into("<II", rule, 0x24, 0, 2)
        struct.pack_into("<i", rule, 0x2c, 1)
        rule[0x30:0x44] = b"Machinery".ljust(20, b"\0")
        struct.pack_into("<f", rule, 0x30 + 24, 0.1)
        header = bytearray(55)
        struct.pack_into("<i", header, 0, 1010)
        header[4:34] = b"TestWorks".ljust(30, b"\0")
        struct.pack_into("<f", header, 0x2a, 2.0)
        header[0x32] = 2
        struct.pack_into("<I", header, 0x33, 1)
        tail = bytearray(169)
        tail[20:81] = b"Test Works".ljust(61, b"\0")
        item = vr.parse_bca(bytes(header) + bytes(rule) + bytes(tail))
        self.assertEqual(item["name"], "TestWorks")
        self.assertEqual(item["rule_count"], 1)
        self.assertEqual(item["rules"][0]["kind"], 1)
        self.assertEqual(item["rules"][0]["before_upgrade_flag"], 2)
        self.assertEqual(item["rules"][0]["inputs"], [{"cargo": "Machinery", "loads": 0.1}])

    def test_changed_files_accepts_hash_dicts_lists_and_detects_all_three_sets(self):
        a = {"x": {"sha256": "a"}, "y": {"sha256": "b"}}
        b = {"x": {"sha256": "a"}, "y": {"sha256": "c"}, "z": {"sha256": "d"}}
        self.assertEqual(vr.changed_files(a, b), (["y"], ["z"], []))
        listed = vr.changed_files(["x", "y"], ["x", "z"])
        self.assertEqual(listed, ([], ["z"], ["y"]))

    def test_profile_identity_rejects_unrecognized_digest_without_reading_game_files(self):
        class Missing:
            def __truediv__(self, other):
                return self
        # A real temporary file with a wrong digest must be reported, not accepted.
        import tempfile
        with tempfile.TemporaryDirectory() as tmp:
            with open(os.path.join(tmp, "RT3.exe"), "wb") as f:
                f.write(b"MZ" + b"\0" * 128)
            with self.assertRaises(vr.Incomplete) as ctx:
                vr.profile_root_identity("vanilla-105", tmp)
            self.assertIn("unrecognized executable digest", str(ctx.exception))


if __name__ == "__main__":
    unittest.main()

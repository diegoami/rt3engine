#!/usr/bin/env python3
"""Tests of tools/exe-diff.py: two synthetic images that differ in a few
bytes (tools/fakepe.py); no game file is read."""
import contextlib
import importlib.util
import io
import json
import os
import shutil
import sys
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import fakepe

spec = importlib.util.spec_from_file_location("exe_diff", os.path.join(HERE, "exe-diff.py"))
exe_diff = importlib.util.module_from_spec(spec)
spec.loader.exec_module(exe_diff)

T, R = fakepe.TEXT_OFF, fakepe.RSRC_OFF
BASE = fakepe.image(text=bytes(range(64)) + b"\x00" * 192)


def variant(changes):
    data = bytearray(BASE)
    for offset, value in changes.items():
        data[offset] = value
    return bytes(data)


NEAR = variant({T + 3: 0xFF, T + 9: 0xEE})                 # two bytes, one gap: one range 0x401003..0x401009
OTHER = variant({T + 3: 0xFF, T + 9: 0xEE, T + 100: 0xDD, R + 16: 6})
LABELS = ["base", "other"]
TEXT_RANGES = [["0x401003", "0x401009"], ["0x401064", "0x401064"]]


class Ranges(unittest.TestCase):
    def test_differing_bytes_merge_when_close(self):
        self.assertEqual(exe_diff.diff_ranges(b"\0\0\0", b"\0\1\0", 12), [[1, 1]])
        self.assertEqual(exe_diff.diff_ranges(b"\1" + b"\0" * 11 + b"\1", b"\0" * 13, 12), [[0, 12]])
        self.assertEqual(exe_diff.diff_ranges(b"\1" + b"\0" * 12 + b"\1", b"\0" * 14, 12), [[0, 0], [13, 13]])
        self.assertEqual(exe_diff.diff_ranges(b"ab", b"ab", 12), [])

    def test_a_longer_file_is_a_trailing_difference(self):
        self.assertEqual(exe_diff.diff_ranges(b"\0", b"\0\1", 12), [[1, 1]])
        self.assertEqual(exe_diff.diff_ranges(b"\0\1", b"\0", 12), [[1, 1]])


class Diff(unittest.TestCase):
    def test_an_in_place_patch_is_located_by_address(self):
        report = exe_diff.diff(BASE, OTHER, LABELS, 12)
        self.assertEqual(sorted(report), ["base", "by_section", "complete", "differing_bytes", "gap", "header_equal",
                                          "other", "producer", "ranges", "schema", "section_table_equal"])
        self.assertEqual((report["complete"], report["header_equal"], report["section_table_equal"]), (True, True, True))
        self.assertEqual(report["differing_bytes"], 4)
        self.assertEqual(report["ranges"], {".text": TEXT_RANGES, ".rsrc": [["0x402010", "0x402010"]]})
        self.assertEqual(report["by_section"], {".text": {"ranges": 2, "span_bytes": 8}, ".rsrc": {"ranges": 1, "span_bytes": 1}})
        self.assertEqual(report["base"]["label"], "base")
        self.assertEqual(len(report["base"]["sha256"]), 64)
        self.assertNotEqual(report["base"]["sha256"], report["other"]["sha256"])
        self.assertEqual(report["gap"], 12)
        self.assertNotIn(BASE[:16].hex(), json.dumps(report))     # no bytes of either image

    def test_a_wider_gap_merges_the_two_text_ranges(self):
        report = exe_diff.diff(BASE, OTHER, LABELS, 100)
        self.assertEqual(report["ranges"][".text"], [["0x401003", "0x401064"]])

    def test_a_changed_header_field_is_reported_not_hidden(self):
        restamped = bytearray(OTHER)
        restamped[0x48] ^= 0x01                                   # TimeDateStamp
        report = exe_diff.diff(BASE, bytes(restamped), LABELS, 12)
        self.assertFalse(report["header_equal"])
        self.assertTrue(report["section_table_equal"])
        self.assertEqual(report["ranges"]["header"], [["0x400048", "0x400048"]])
        self.assertEqual(report["by_section"]["header"], {"ranges": 1, "span_bytes": 1})

    def test_a_different_length_is_incomplete(self):
        report = exe_diff.diff(BASE, OTHER + b"\0", LABELS, 12)
        self.assertFalse(report["complete"])
        self.assertEqual(report["differing_bytes"], 5)
        self.assertEqual(report["ranges"]["unmapped"], [[None, None]])
        self.assertEqual(report["by_section"]["unmapped"], {"ranges": 1, "span_bytes": 0})

    def test_non_pe_input_is_refused(self):
        with self.assertRaises(SystemExit):
            exe_diff.diff(b"not a program", OTHER, LABELS, 12)


class Functions(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.mkdtemp(prefix="rt3-exediff-")
        self.starts = os.path.join(self.tmp, "starts.fn")
        self.ends = os.path.join(self.tmp, "ends.fn")

    def tearDown(self):
        shutil.rmtree(self.tmp, ignore_errors=True)

    def write(self, path, lines):
        with open(path, "w", encoding="utf-8") as f:
            f.write("".join(line + "\n" for line in lines))

    def test_ranges_are_attributed_by_ghidras_containment_and_only_in_text(self):
        self.write(self.starts, ["INFO  Contains.java> 0x401003 00401000 300 FUN_00401000 (GhidraScript)",
                                 "0x401064 NONE", "0x402010 00401000 300 FUN_00401000"])
        self.write(self.ends, ["0x401009 00401000 300 FUN_00401000",
                               "INFO  Contains.java> 0x401064 00401020 8 FUN_00401020", "0x402010 00401000 300 F"])
        attribution = exe_diff.functions(exe_diff.diff(BASE, OTHER, LABELS, 12),
                                         exe_diff.load_contains(self.starts), exe_diff.load_contains(self.ends))
        self.assertEqual(attribution["patched_function_count"], 2)
        self.assertEqual(attribution["patched_functions"],
                         [{"entry": "0x401000", "ranges": [TEXT_RANGES[0]]},
                          {"entry": "0x401020", "ranges": [TEXT_RANGES[1]]}])
        self.assertEqual((attribution["text_ranges"], attribution["text_ranges_without_function"]), (2, []))
        self.assertEqual((attribution["base"]["label"], attribution["other_sha256"]),
                         ("base", exe_diff.diff(BASE, OTHER, LABELS, 12)["other"]["sha256"]))

    def test_a_range_held_by_no_function_stays_unattributed(self):
        report = exe_diff.diff(BASE, OTHER, LABELS, 12)
        with open(self.starts, "w", encoding="utf-8") as f:
            f.write("0x401003 NONE\n0x401064 NONE\n")
        with open(self.ends, "w", encoding="utf-8") as f:
            f.write("0x401009 NONE\n0x401064 NONE\n")
        attribution = exe_diff.functions(report, exe_diff.load_contains(self.starts), exe_diff.load_contains(self.ends))
        self.assertEqual((attribution["patched_function_count"], attribution["text_ranges_without_function"]),
                         (0, TEXT_RANGES))

    def test_boundaries_name_the_first_and_last_address_of_each_text_range(self):
        prefix = os.path.join(self.tmp, "patch")
        self.assertEqual(exe_diff.boundaries(exe_diff.diff(BASE, OTHER, LABELS, 12), prefix), 2)
        with open(prefix + ".starts.txt", encoding="utf-8") as f:
            self.assertEqual(f.read().split(), ["0x401003", "0x401064"])
        with open(prefix + ".ends.txt", encoding="utf-8") as f:
            self.assertEqual(f.read().split(), ["0x401009", "0x401064"])

    def test_main_writes_the_reports_and_exits_by_completeness(self):
        base, other, longer = (os.path.join(self.tmp, n) for n in ("base.exe", "other.exe", "longer.exe"))
        for path, data in ((base, BASE), (other, OTHER), (longer, OTHER + b"\0")):
            with open(path, "wb") as f:
                f.write(data)
        out, attributed = os.path.join(self.tmp, "report.json"), os.path.join(self.tmp, "functions.json")
        args = ["--base", base, "--other", other, "--label", "a", "--label", "b", "--out", out]
        with contextlib.redirect_stderr(io.StringIO()) as verdict:
            self.assertEqual(exe_diff.main(args + ["--boundaries", os.path.join(self.tmp, "p")]), 0)
            self.assertIn("complete", verdict.getvalue())
        self.write(self.starts, ["0x401003 00401000 300 F", "0x401064 NONE"])
        self.write(self.ends, ["0x401009 00401000 300 F", "0x401064 00401020 8 G"])
        with contextlib.redirect_stderr(io.StringIO()):
            self.assertEqual(exe_diff.main(
                args + ["--contains", self.starts, self.ends, "--functions-out", attributed]), 0)
            self.assertEqual(exe_diff.main(
                ["--base", base, "--other", longer, "--label", "a", "--label", "b", "--out", out]), 1)
        with open(out, encoding="utf-8") as f:
            held = f.read()
        self.assertFalse(json.loads(held)["complete"])
        self.assertNotIn(self.tmp, held)
        with open(attributed, encoding="utf-8") as f:
            written = f.read()
        self.assertEqual(json.loads(written)["patched_function_count"], 2)
        self.assertNotIn(self.tmp, written)

    def test_refused_inputs(self):
        self.write(self.starts, [])
        base, other = os.path.join(self.tmp, "base.exe"), os.path.join(self.tmp, "other.exe")
        for path, data in ((base, BASE), (other, OTHER)):
            with open(path, "wb") as f:
                f.write(data)
        whole = ["--base", base, "--other", other, "--label", "a", "--label", "b", "--out", os.path.join(self.tmp, "o")]
        refused = [
            (["--base", base, "--other", other, "--label", "a", "--out", os.path.join(self.tmp, "o")],
             "--label is given twice"),                                         # one label for two inputs
            (whole + ["--contains", self.starts, self.ends], "--contains and --functions-out"),
            (whole + ["--functions-out", os.path.join(self.tmp, "f")], "--contains and --functions-out"),
            (whole + ["--contains", self.starts, os.path.join(self.tmp, "absent.fn"),
                      "--functions-out", os.path.join(self.tmp, "f")], "no Ghidra answer"),
        ]
        for bad, why in refused:
            with self.subTest(why=why), contextlib.redirect_stderr(io.StringIO()) as complained:
                with self.assertRaises(SystemExit):
                    exe_diff.main(bad)
            self.assertIn(why, complained.getvalue())
        self.assertEqual(exe_diff.load_contains(self.starts), {})      # an empty answer attributes nothing


if __name__ == "__main__":
    unittest.main()

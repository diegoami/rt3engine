#!/usr/bin/env python3
"""Tests of tools/install-audit.py and tools/peutil.py: no game files; the
roots are synthetic directories holding a synthetic image (tools/fakepe.py)."""
import contextlib
import hashlib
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
import peutil


def load(name):
    spec = importlib.util.spec_from_file_location(name.replace("-", "_"), os.path.join(HERE, name + ".py"))
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


audit = load("install-audit")
VANILLA = fakepe.image(text=bytes(range(64)))
patched = bytearray(VANILLA)
patched[fakepe.TEXT_OFF + 5] ^= 0x01                    # one byte of code, in place: same size, same header
patched[fakepe.RSRC_OFF + 16] = 6                       # and the numeric version's second word
PATCHED = bytes(patched)


def write(path, data):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "wb") as f:
        f.write(data)


def root(path, exe=VANILLA, cfg=b"engine", extra=()):
    """An installation in miniature: executable, configuration, a map, a
    resource and a save."""
    write(os.path.join(path, "RT3.exe"), exe)
    write(os.path.join(path, "Data", "Configuration", "engine.cfg"), cfg)
    write(os.path.join(path, "maps", "M.gmp"), b"map")
    write(os.path.join(path, "Data", "Sound", "x.pk4"), b"pk4")
    write(os.path.join(path, "Saved Games", "a.gms"), b"a")
    for rel, data in extra:
        write(os.path.join(path, *rel.split("/")), data)
    return path


class Classification(unittest.TestCase):
    def test_each_class_by_its_rule(self):
        cases = {
            "executable": ["RT3.exe", "d8tx.dll", "CPUInfo.exe", "goggame-1445251062.dll"],
            "configuration": ["Data/Configuration/engine.cfg", "Data/Language/RT3.lng", "HotKeys/hotkeys.txt",
                              "Data/Shaders/x.fx"],
            "map": ["maps/British Isles.gmp"],
            "resource": ["Data/EngineTypes/GP7.lco", "Data/BuildingTypes/House.bca", "Data/PopTopExtraContent/x.win",
                         "Data/CargoTypes/~4465Ceramics.cty", "UserSkinningTools/CompanyLogo/a.bmp", "Movies/a.bik",
                         "Data/Other/unknown.dat"],
            "patch-artefact": ["Patches/patch106.exe", "Patches/src/ai.asm", "backup/RT3.lng", "backup/Bldg/House.bca",
                               "RT3.exe.105", "uninst106.exe"],
            "project-tooling": ["rt3ctl.exe", "rt3play.exe", "play.cmd",
                                "drive-download-20261222T164132Z-1-001/rt3ctl.exe"],
            "user-generated": ["Saved Games/a.gms", "Screenshots/a.png", "Data/Saved Games/b.gms",
                               "Data/Screenshots/c.png", "rt3.log", "goglog.ini"],
            "installer-support": ["__redist/DirectX/dxsetup.exe", "__support/1445251062/app/a.dll", "Support/a.txt",
                                  "_Extras/MapBuilder/MapBuilder.exe", "unins000.exe", "Support.ico", "x.lnk",
                                  "webcache.zip", "goggame-galaxyFileList.ini", "manual.pdf", "Readme.rtf",
                                  "History.rtf"],
        }
        self.assertEqual(sorted(cases), sorted({c for c, _ in audit.RULES}))
        self.assertEqual(audit.GAME_DATA, ("executable", "configuration", "map", "resource"))
        for cls, paths in cases.items():
            for rel in paths:
                with self.subTest(rel=rel):
                    self.assertEqual(audit.classify(rel), cls)
        self.assertEqual(audit.classify("something.odd"), "unclassified")

    def test_the_audit_and_the_engine_classify_the_shared_examples_alike(self):
        """#460: `rt3-kit::install::classify` counts the installation from the
        same rules. One list holds both to them."""
        path = os.path.join(HERE, "..", "crates", "rt3-kit", "tests", "fixtures", "install-classes.txt")
        seen = set()
        with open(path, encoding="utf-8") as f:
            examples = [line.rstrip("\n").split("\t") for line in f
                        if line.strip() and not line.startswith("#")]
        for cls, relative in examples:
            with self.subTest(relative=relative):
                self.assertEqual(audit.classify(relative), cls)
                seen.add(cls)
        self.assertEqual(seen, {c for c, _ in audit.RULES} | {"resource", "unclassified"})
        self.assertGreaterEqual(len(examples), 71)


class PE(unittest.TestCase):
    def test_header_fields_and_sections(self):
        h = peutil.header(VANILLA)
        self.assertEqual((h["machine"], h["time_date_stamp"], h["entry_point"], h["image_base"]),
                         (0x14C, 1094653622, 0x1A313B, 0x400000))
        self.assertEqual((h["size_of_image"], h["linker_version"], h["subsystem"]), (0x3000, "7.0", 2))
        self.assertIsNone(peutil.header(b"MZ" + b"\0" * 300))
        self.assertEqual([s["name"] for s in peutil.sections(VANILLA)], [".text", ".rsrc"])

    def test_numeric_version_resource(self):
        self.assertEqual(peutil.version_info(VANILLA)["product_version"], "0.5.0.1")
        self.assertEqual(peutil.version_info(PATCHED)["product_version"], "0.6.0.1")
        self.assertIsNone(peutil.version_info(b"\0" * 1024))

    def test_in_place_patch_keeps_every_header_field(self):
        """The fact behind #446: a digest tells two builds apart; no header field does."""
        self.assertEqual(peutil.header(VANILLA), peutil.header(PATCHED))
        self.assertEqual(peutil.sections(VANILLA), peutil.sections(PATCHED))
        self.assertEqual(len(VANILLA), len(PATCHED))
        self.assertNotEqual(hashlib.sha256(VANILLA).digest(), hashlib.sha256(PATCHED).digest())

    def test_address_mapping_and_literal_search(self):
        self.assertEqual(peutil.va_to_offset(VANILLA, 0x401000), fakepe.TEXT_OFF)
        self.assertEqual(peutil.va_to_offset(VANILLA, 0x402000 + 16), fakepe.RSRC_OFF + 16)
        self.assertIsNone(peutil.va_to_offset(VANILLA, 0x401FFF))
        img = fakepe.image(text=bytes(range(64))[:40] + b"\xe5\x25\x00\x00" + b"\x90" * 20)
        self.assertEqual(peutil.read_immediates(img, 9701), [(".text", 0x401000 + 40)])
        self.assertEqual(peutil.read_immediates(img, 9801), [])     # a computed constant is no literal


class Audit(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.mkdtemp(prefix="rt3-audit-")
        self.a = root(os.path.join(self.tmp, "105"))
        self.b = root(os.path.join(self.tmp, "b"), extra=[("Saved Games/b.gms", b"another save"),
                                                          ("Patches/readme.txt", b"x"), ("backup/RT3.lng", b"y"),
                                                          ("RT3.exe.105", VANILLA)])

    def tearDown(self):
        shutil.rmtree(self.tmp, ignore_errors=True)

    def run_main(self, *args):
        out = os.path.join(self.tmp, "report.json")
        with contextlib.redirect_stderr(io.StringIO()) as complained:   # an incomplete audit says so on stderr
            code = audit.main(["--out", out] + list(args))
        self.assertEqual(code == 1, "incomplete:" in complained.getvalue() or "drift:" in complained.getvalue())
        with open(out, encoding="utf-8") as f:
            text = f.read()
        return code, text, json.loads(text)

    def roots(self, b=None):
        report = audit.audit([("vanilla-105", "X", self.a), ("community-106", "Y", b or self.b)], None)
        return report, report["roots"], report["comparisons"][0]

    def test_other_user_files_and_installer_leftovers_are_not_game_data(self):
        report, roots, pair = self.roots()
        self.assertTrue(report["complete"])
        self.assertTrue(pair["equal_game_data"])
        self.assertEqual(pair["changed"], [])
        self.assertEqual(pair["only_a"], [])
        self.assertEqual(sorted(e["path"] for e in pair["only_b"]),
                         ["Patches/readme.txt", "RT3.exe.105", "Saved Games/b.gms", "backup/RT3.lng"])
        self.assertTrue(all(e["class"] in ("patch-artefact", "user-generated") for e in pair["only_b"]))
        self.assertTrue(all("sha256" not in e for e in pair["only_b"]))      # a digest only where it is identity
        library = root(os.path.join(self.tmp, "lib"), extra=[("New.dll", b"lib")])
        _, _, pair = self.roots(library)
        added, = [e for e in pair["only_b"] if e["path"] == "New.dll"]
        self.assertEqual((added["class"], added["bytes"], len(added["sha256"])), ("executable", 3, 64))
        self.assertFalse(pair["equal_game_data"])
        self.assertEqual(pair["identical"], {"Data": {"files": 2, "bytes": 9}, "(root)": {"files": 1, "bytes": 1536},
                                             "maps": {"files": 1, "bytes": 3}, "Saved Games": {"files": 1, "bytes": 1}})
        self.assertEqual(roots[0]["manifest_sha256"], roots[1]["manifest_sha256"])
        self.assertEqual(roots[1]["by_class"]["patch-artefact"], {"files": 3, "bytes": 1536 + 1 + 1})
        self.assertNotIn("patch-artefact", roots[0]["by_class"])

    def test_in_place_patch_is_a_changed_executable_with_an_unrecognized_build(self):
        patched_root = root(os.path.join(self.tmp, "c"), exe=PATCHED)
        report, roots, pair = self.roots(patched_root)
        self.assertFalse(pair["equal_game_data"])
        self.assertEqual(pair["only_a"], [])
        self.assertEqual(pair["only_b"], [])
        change, = pair["changed"]
        self.assertEqual((change["path"], change["class"], change["a_bytes"], change["b_bytes"]),
                         ("RT3.exe", "executable", len(VANILLA), len(PATCHED)))
        self.assertNotEqual(change["a_sha256"], change["b_sha256"])
        self.assertEqual(pair["by_class"]["changed"], {"executable": {"files": 1, "bytes": 0}})
        self.assertEqual(roots[0]["executable"]["build"], "unrecognized")
        self.assertEqual(roots[0]["executable"]["pe"], roots[1]["executable"]["pe"])
        self.assertEqual(roots[1]["executable"]["version_resource"]["product_version"], "0.6.0.1")
        self.assertNotEqual(roots[0]["manifest_sha256"], roots[1]["manifest_sha256"])

    def test_a_digest_in_the_known_table_names_the_build(self):
        table = dict(audit.KNOWN_BUILDS)
        try:
            audit.KNOWN_BUILDS[hashlib.sha256(VANILLA).hexdigest()] = "synthetic-1.00"
            self.assertEqual(audit.root_report("x", "--root", self.a, None)["executable"]["build"], "synthetic-1.00")
        finally:
            audit.KNOWN_BUILDS.clear()
            audit.KNOWN_BUILDS.update(table)
        self.assertEqual(audit.KNOWN_BUILDS, table)

    def test_manifest_digest_moves_with_the_files_and_follows_game_data_only(self):
        one = audit.root_report("a", "x", self.a, None)["manifest_sha256"]
        moved = root(os.path.join(self.tmp, "elsewhere", "deeper"), extra=[("Patches/a", b"zzz"), ("Screenshots/s", b"s")])
        write(os.path.join(moved, "Saved Games", "a.gms"), b"another save")
        self.assertEqual(one, audit.root_report("b", "y", moved, None)["manifest_sha256"])
        for rel, data in (("maps/M.gmp", b"map edited"), ("Data/Sound/x.pk4", b"pk5"),
                          ("Data/EngineTypes/New.lco", b"loco"), ("Data/Configuration/engine.cfg", b"engine2")):
            with self.subTest(rel=rel):
                other = root(os.path.join(self.tmp, "changed"), extra=[(rel, data)] if "New" in rel else [])
                if "New" not in rel:
                    write(os.path.join(other, *rel.split("/")), data)
                self.assertNotEqual(one, audit.root_report("c", "z", other, None)["manifest_sha256"])

    def test_an_absent_root_is_an_incomplete_audit_never_a_match(self):
        report = audit.audit([("vanilla-105", "X", self.a), ("community-106", "Y", None)], None)
        self.assertEqual((report["complete"], report["comparisons"], report["roots"][1]["present"],
                          report["roots"][1]["reason"]),
                         (False, [], False, "not selected (no --root and its variable is unset)"))
        code, _, report = self.run_main("--root", "a=" + self.a, "--root", "b=" + os.path.join(self.tmp, "missing"))
        self.assertEqual((code, report["complete"]), (1, False))
        self.assertEqual(report["roots"][1]["reason"], "selected root is not a directory")

    def test_default_roots_come_from_the_environment_with_105_as_vanilla(self):
        env = {"RT3_HOME_106_FULL": "/f", "RT3_HOME_106": "/s", "RT3_HOME_105": "/v", "RT3_HOME": "/d"}
        self.assertEqual(audit.default_roots(env),
                         [("vanilla-105", "RT3_HOME_105", "/v"), ("community-106", "RT3_HOME_106", "/s"),
                          ("community-106-full", "RT3_HOME_106_FULL", "/f")])
        self.assertEqual(audit.default_roots({"RT3_HOME": "/d"})[0], ("vanilla-105", "RT3_HOME_105", "/d"))
        self.assertEqual(audit.default_roots({})[1:], [("community-106", "RT3_HOME_106", None),
                                                       ("community-106-full", "RT3_HOME_106_FULL", None)])

    def test_check_reports_drift(self):
        args = ["--root", "a=" + self.a, "--root", "b=" + self.b]
        held = os.path.join(self.tmp, "held.json")
        self.assertEqual(audit.main(args + ["--out", held]), 0)
        with contextlib.redirect_stdout(io.StringIO()):
            self.assertEqual(audit.main(args + ["--check", held]), 0)        # the same installation: no drift
        write(os.path.join(self.a, "maps", "M.gmp"), b"map edited")
        with contextlib.redirect_stdout(io.StringIO()) as drifted, \
                contextlib.redirect_stderr(io.StringIO()) as complained:
            self.assertEqual(audit.main(args + ["--check", held]), 1)        # a changed map is drift
        self.assertIn("drift", complained.getvalue())
        self.assertEqual(json.loads(drifted.getvalue())["comparisons"][0]["changed"][0]["path"], "maps/M.gmp")
        with contextlib.redirect_stdout(io.StringIO()) as shown:   # without --out the report goes to stdout
            self.assertEqual(audit.main(args), 0)

    def test_report_holds_no_machine_path_or_time(self):
        code, text, report = self.run_main("--root", "a=" + self.a)
        self.assertEqual(code, 1)                            # one root alone is incomplete
        for secret in (self.tmp, os.path.basename(self.tmp), os.path.expanduser("~")):
            self.assertNotIn(secret, text)
        self.assertEqual(report["roots"][0]["source"], "--root")
        self.assertEqual(set(report), {"schema", "producer", "roots", "comparisons", "complete"})
        self.assertNotIn("_entries", report["roots"][0])
        for e in self.b and audit.compare(audit.root_report("a", "x", self.a, None),
                                          audit.root_report("b", "y", self.b, None))["only_b"]:
            self.assertTrue(set(e) <= {"path", "class", "bytes", "sha256"}, e)

    def test_cache_reuse_changes_nothing_and_skips_the_hashing(self):
        cache = {}
        roots = [("a", "--root", self.a), ("b", "--root", self.b)]
        first = audit.audit(roots, cache)
        self.assertEqual(len(cache), 14)                     # every file of both roots: 5 and 9
        original, audit.sha256_file = audit.sha256_file, lambda path: (_ for _ in ()).throw(AssertionError("rehashed"))
        try:
            self.assertEqual(audit.audit(roots, dict(cache)), first)
        finally:
            audit.sha256_file = original
        self.assertEqual(audit.audit(roots, None), first)    # and without any cache

    def test_duplicate_or_malformed_roots_are_refused(self):
        for args in (["--root", "a=" + self.a, "--root", "a=" + self.b], ["--root", self.a], ["--root", "=x"]):
            with self.subTest(args=args), self.assertRaises(SystemExit), tempfile.TemporaryDirectory() as err:
                sys.stderr = open(os.path.join(err, "err"), "w")
                try:
                    audit.main(args)
                finally:
                    sys.stderr.close()
                    sys.stderr = sys.__stderr__


if __name__ == "__main__":
    unittest.main()

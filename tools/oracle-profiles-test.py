#!/usr/bin/env python3
"""Tests of tools/oracle/profiles.py and the driver's use of it (#449).

Two groups. The launcher's own logic — staging, keeping a copy, the log — is
tested against a stand-in resolver, so it needs no build. Its dealings with
the real resolver (`rt3_kit::profile` through its example) are tested on
made-up installations, and on the owner's roots where the variables name
them. Nothing boots: one test runs the driver with nothing findable to boot
with and proves it did not try.

The driver's own ways are tried with made-up captures and with processes
named as the game is, never a game: how it waits for a still picture, for a
colour at a point and for a file; what the lines of a stage file do; how it
tells a running game from an ended process; and how it ends a run."""

import contextlib
import hashlib
import io
import json
import os
import shutil
import signal
import struct
import subprocess
import sys
import tempfile
import time
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.path.insert(0, os.path.join(HERE, "oracle"))
import profiles

VARIABLE = {"vanilla-105": "RT3_HOME", "community-106": "RT3_HOME_106",
            "community-106-full": "RT3_HOME_106_FULL"}

# A stand-in for the engine's resolver: the same questions and answers, with
# rules a test can build. A root is community when it holds `patched`, full
# when it holds the building pack, recorded when it holds `recorded`; its
# "fingerprint" is of its counted files, names and sizes.
STAND_IN = r'''
import hashlib, json, os, sys
args = sys.argv[1:]
profile = args[args.index("--profile") + 1]
given = "--path" in args
path = args[args.index("--path") + 1] if given else os.environ.get(VARIABLE[profile], "")
root_from = "--path" if given else VARIABLE[profile]
if os.environ.get("RT3_STAND_IN_ROOT_FROM") and not given:
    root_from = os.environ["RT3_STAND_IN_ROOT_FROM"]
    path = os.environ.get("RT3_STAND_IN_REMEMBERED", "")
def refuse(message):
    print(json.dumps({"refused": f"{profile} (root from {root_from}): {message}"}))
    sys.exit(1)
if not path:
    refuse(f"no root is named for {profile}")
if not os.path.isdir(path):
    refuse("not a folder")
def holds(name):
    return os.path.exists(os.path.join(path, name))
if (profile != "vanilla-105") != holds("patched"):
    refuse("the executable is that of another profile")
full = holds(os.path.join("Data", "PopTopExtraContent", "Building106.pk4"))
if profile == "community-106-full" and not full:
    refuse("it lacks the building pack")
if profile == "community-106" and full:
    refuse("it is community-106-full")
import importlib.util
spec = importlib.util.spec_from_file_location("install_audit", os.environ["RT3_STAND_IN_AUDIT"])
audit = importlib.util.module_from_spec(spec)
spec.loader.exec_module(audit)
listing = []
for above, dirs, files in os.walk(path):
    dirs.sort()
    for name in sorted(files):
        rel = os.path.relpath(os.path.join(above, name), path).replace(os.sep, "/")
        if audit.classify(rel) in ("user-generated", "project-tooling"):
            continue
        listing.append(f"{rel}:{os.path.getsize(os.path.join(above, name))}\n")
fingerprint = hashlib.sha256("".join(listing).encode()).hexdigest()
exe = os.path.join(path, "RT3.exe")
present = os.path.isfile(exe)
print(json.dumps({
    "profile": profile, "rules": "1.05" if profile == "vanilla-105" else "community-1.06",
    "fingerprint": fingerprint, "content": "recorded" if holds("recorded") else "altered",
    "altered": "" if holds("recorded") else "Data/CargoTypes", "root_from": root_from,
    "executable": "recorded" if present else "absent",
    "executable_rules": "1.05" if present and profile == "vanilla-105" else "community-1.06" if present else "",
    "executable_sha256": hashlib.sha256(open(exe, "rb").read()).hexdigest() if present else ""}))
'''


def write(path, data=b"x"):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "wb") as f:
        f.write(data)


def root(path, patched=False, recorded=False, full=False, extra=(), executable=True):
    """An installation in miniature, by the stand-in's markers — or, with the
    four typed folders, a made-up root for the real resolver."""
    if executable:
        write(os.path.join(path, "RT3.exe"), b"program" if not patched else b"patched program")
    for folder, record in (("Data/CargoTypes", "Grain.cty"), ("Data/BuildingTypes", "House.bca"),
                           ("Data/EngineTypes", "Loco.lco")):
        write(os.path.join(path, folder, record))
    write(os.path.join(path, "maps", "Britain.gmp"))
    os.makedirs(os.path.join(path, "Saved Games"), exist_ok=True)
    os.makedirs(os.path.join(path, "Screenshots"), exist_ok=True)
    for marker in (("patched",) if patched else ()) + (("recorded",) if recorded else ()):
        write(os.path.join(path, marker))
    if full:
        write(os.path.join(path, "Data", "PopTopExtraContent", "Building106.pk4"))
    for relative in extra:
        write(os.path.join(path, *relative.split("/")))
    return path


def clean(**extra):
    """The ambient environment without any installation named, then `extra`."""
    env = {k: v for k, v in os.environ.items() if not k.startswith("RT3_")}
    env.update(extra)
    return env


class Base(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.mkdtemp(prefix="rt3-profiles-")
        here = lambda name: os.path.join(self.tmp, name)
        self.vanilla = root(here("vanilla"), recorded=True)
        self.dirty = root(here("vanilla-dirty"), recorded=True, extra=["Patches/readme.txt"])
        self.minimal = root(here("minimal"), patched=True, recorded=True)
        self.full = root(here("full"), patched=True, recorded=True, full=True)
        self.partial = root(here("partial"), patched=True, recorded=True,
                            extra=["Data/CargoTypes/~4465Ceramics.cty"])
        self.env = clean(RT3_HOME=self.vanilla, RT3_HOME_106=self.minimal, RT3_HOME_106_FULL=self.full,
                         RT3_STAND_IN_AUDIT=os.path.join(HERE, "install-audit.py"))

    def tearDown(self):
        shutil.rmtree(self.tmp, ignore_errors=True)

    def empty_path(self):
        folder = os.path.join(self.tmp, "nothing-on-the-path")
        os.makedirs(folder, exist_ok=True)
        return folder

    def resolve(self, profile, env=None, **kwargs):
        env = self.env if env is None else env
        return profiles.resolve(profile, env=env, resolver=env.get("RT3_PROFILE_RESOLVER") or profiles.RESOLVER, **kwargs)

    def refused(self, profile, why, env=None, **kwargs):
        with self.assertRaises(profiles.Refused) as held:
            self.resolve(profile, env, **kwargs)
        self.assertIn(why, str(held.exception))
        return str(held.exception)

    def place(self, profile):
        return profiles.Place(profile, os.path.join(self.tmp, "work", profile))

    def stage(self, selection, env=None):
        env = self.env if env is None else env
        return profiles.stage(selection, self.place(selection.profile), env,
                              env.get("RT3_PROFILE_RESOLVER") or profiles.RESOLVER)

    def plan(self, *args, env=None):
        with contextlib.redirect_stderr(io.StringIO()) as err:
            plan = profiles.prepare(list(args), self.env if env is None else env)
        if plan is not None:
            self.assertNotIn(self.tmp, json.dumps({k: v for k, v in plan.items() if not k.startswith("_")}))
        return plan, err.getvalue()


def stand_in(tmp):
    """The stand-in resolver as a command to give the launcher."""
    path = os.path.join(tmp, "stand-in.py")
    with open(path, "w", encoding="utf-8") as f:
        f.write("VARIABLE = " + repr(VARIABLE) + "\n" + STAND_IN)
    return f"{sys.executable} {path}"


class WithTheStandIn(Base):
    """The launcher's own logic, with the resolver's answers supplied."""

    def setUp(self):
        super().setUp()
        self.stand_in = stand_in(self.tmp)
        self.env["RT3_PROFILE_RESOLVER"] = self.stand_in     # how prepare() finds it

    def resolve(self, profile, env=None, **kwargs):
        env = dict(self.env if env is None else env)
        env.setdefault("RT3_PROFILE_RESOLVER", self.stand_in)
        env.setdefault("RT3_STAND_IN_AUDIT", os.path.join(HERE, "install-audit.py"))
        return profiles.resolve(profile, env=env, resolver=self.stand_in, **kwargs)

    def stage(self, selection, env=None):
        env = dict(self.env if env is None else env)
        env.setdefault("RT3_PROFILE_RESOLVER", self.stand_in)
        env.setdefault("RT3_STAND_IN_AUDIT", os.path.join(HERE, "install-audit.py"))
        return profiles.stage(selection, self.place(selection.profile), env, self.stand_in)

    def test_each_profile_resolves_from_its_own_variable(self):
        for profile, expected in (("vanilla-105", self.vanilla), ("community-106", self.minimal),
                                  ("community-106-full", self.full)):
            picked = self.resolve(profile)
            self.assertEqual((os.fspath(picked.root), picked.root_from, picked.rules),
                             (expected, VARIABLE[profile],
                              "1.05" if profile == "vanilla-105" else "community-1.06"))
            self.assertEqual(picked.content, "recorded")
        self.assertEqual(sorted(VARIABLE), sorted(profiles.PROFILES))

    def test_a_root_given_outranks_the_variables_and_is_named(self):
        picked = self.resolve("vanilla-105", root=self.dirty)
        self.assertEqual((os.fspath(picked.root), picked.root_from), (self.dirty, "--path"))
        self.assertEqual(picked.executable_sha256, hashlib.sha256(b"program").hexdigest())

    def test_106_is_never_looked_for_under_the_default_variable(self):
        env = clean(RT3_HOME=self.minimal)
        self.refused("community-106", "no root is named for community-106", env)
        self.refused("vanilla-105", "the executable is that of another profile", env)

    def test_105_alone_works_where_106_is_not_selected(self):
        env = clean(RT3_HOME=self.vanilla)
        self.assertEqual(os.fspath(self.resolve("vanilla-105", env).root), self.vanilla)
        for profile in ("community-106", "community-106-full"):
            self.refused(profile, "no root is named", env)

    def test_the_research_variable_stands_for_the_product_s_and_is_named(self):
        env = clean(RT3_HOME_105=self.dirty, RT3_HOME=self.vanilla)
        picked = self.resolve("vanilla-105", env)
        self.assertEqual((os.fspath(picked.root), picked.root_from), (self.dirty, "RT3_HOME_105"))
        self.assertEqual(env["RT3_HOME"], self.vanilla, "the caller's variable was rewritten")

    def test_a_root_found_by_what_is_no_variable_is_refused(self):
        # A root the resolver found in a remembered folder is the product's
        # business; the launcher cannot read it and says to name one.
        env = dict(self.env, RT3_STAND_IN_ROOT_FROM="the remembered folder", RT3_STAND_IN_REMEMBERED=self.vanilla)
        del env["RT3_HOME"]
        self.refused("vanilla-105", "found the root by 'the remembered folder', which is not a variable "
                    "this launcher can read: pass --root", env)

    def test_the_resolvers_refusal_is_the_launchers(self):
        message = self.refused("community-106-full", "it lacks the building pack", root=self.minimal)
        self.assertIn("root from --path", message)
        self.refused("community-106", "it is community-106-full", root=self.full)
        self.refused("vanilla-105", "the executable is that of another profile", root=self.full)

    def test_an_altered_installation_is_refused_unless_asked_for(self):
        unrecorded = root(os.path.join(self.tmp, "unrecorded"), recorded=False)
        env = clean(RT3_HOME=unrecorded)
        self.refused("vanilla-105", "an altered vanilla-105 installation (Data/CargoTypes)", env)
        self.refused("vanilla-105", "pass --allow-altered", env)
        allowed = self.resolve("vanilla-105", env, allow_altered=True)
        self.assertEqual((allowed.content, allowed.altered), ("altered", "Data/CargoTypes"))

    def test_the_identity_holds_the_run_s_facts_and_no_path(self):
        identity = json.dumps(self.resolve("community-106-full").identity(), sort_keys=True)
        for key in ("profile", "root_from", "rules", "fingerprint", "content", "executable",
                    "executable_sha256"):
            self.assertIn(key, identity)
        self.assertNotIn(self.tmp, identity)

    def test_the_copy_is_real_and_holds_the_installation_only(self):
        tooling = ["rt3ctl.exe", "rt3play.exe", "play.cmd", "drive-download-20261222T164132Z-1-001/rt3ctl.exe"]
        saves = ["Saved Games/a.gms", "Screenshots/s.png", "rt3.log", "goglog.ini"]
        root(self.vanilla, recorded=True, extra=tooling)
        for name in saves:
            write(os.path.join(self.vanilla, *name.split("/")), b"a user's file")
        selection = self.resolve("vanilla-105")
        self.assertEqual(self.stage(selection), {"staged": "copied", "verified": True})
        game = self.place("vanilla-105").game
        staged = os.stat(os.path.join(game, "RT3.exe"))
        self.assertEqual(staged.st_nlink, 1)
        self.assertFalse(os.path.samefile(os.path.join(game, "RT3.exe"), os.path.join(self.vanilla, "RT3.exe")))
        self.assertFalse(os.path.islink(os.path.join(game, "RT3.exe")))
        for name in tooling + saves:
            self.assertFalse(os.path.exists(os.path.join(game, *name.split("/"))), f"{name} was staged")
        for name in ("Saved Games", "Screenshots"):
            self.assertTrue(os.path.isdir(os.path.join(game, name)), f"the game's {name} folder is missing")
        for folder in self.place("vanilla-105").folders():
            self.assertTrue(folder.is_dir(), f"{os.path.basename(folder)} is missing")
        self.assertEqual(self.stage(selection), {"staged": "kept", "verified": True})

    def test_two_profiles_never_share_a_file(self):
        for profile in ("community-106", "community-106-full"):
            self.stage(self.resolve(profile))
        one = os.path.join(self.place("community-106").game)
        two = os.path.join(self.place("community-106-full").game)
        self.assertFalse(os.path.samefile(os.path.join(one, "RT3.exe"), os.path.join(two, "RT3.exe")))
        self.assertFalse(os.path.samefile(os.path.join(one, "RT3.exe"), os.path.join(self.minimal, "RT3.exe")))
        self.assertFalse(os.path.exists(os.path.join(one, "Data", "PopTopExtraContent", "Building106.pk4")),
                         "the core patch's copy holds the full installation's building pack")
        write(os.path.join(one, "Data", "CargoTypes", "Grain.cty"), b"changed in the copy only")

        def grain(base):
            with open(os.path.join(base, "Data", "CargoTypes", "Grain.cty"), "rb") as f:
                return f.read()
        self.assertEqual((grain(self.minimal), grain(two), grain(one)), (b"x", b"x", b"changed in the copy only"))

    def test_a_copy_is_kept_only_while_it_is_still_the_installation(self):
        selection = self.resolve("community-106")
        self.assertEqual(self.stage(selection)["staged"], "copied")
        self.assertEqual(self.stage(selection)["staged"], "kept")
        write(os.path.join(self.place("community-106").game, "maps", "Britain.gmp"), b"damaged in the copy")
        self.assertEqual(self.stage(selection)["staged"], "copied", "a damaged copy was kept")
        self.assertEqual(grain_bytes(self.place("community-106").game), b"x")
        write(os.path.join(self.minimal, "Data", "EngineTypes", "New.lco"))
        again = self.resolve("community-106")
        self.assertNotEqual(again.fingerprint, selection.fingerprint)
        self.assertEqual(self.stage(again)["staged"], "copied")
        self.assertTrue(os.path.isfile(os.path.join(self.place("community-106").game, "Data", "EngineTypes", "New.lco")))

    def test_a_copy_that_does_not_read_as_the_installation_is_refused_and_removed(self):
        selection = self.resolve("vanilla-105")
        write(os.path.join(self.vanilla, "Data", "EngineTypes", "Late.lco"))    # changed after it was read
        with self.assertRaises(profiles.Refused) as held:
            self.stage(selection)
        self.assertIn("does not read as its installation", str(held.exception))
        self.assertFalse(self.place("vanilla-105").game.exists())

    def test_the_run_log_holds_the_identity_and_whether_the_installation_lasted(self):
        work = os.path.join(self.tmp, "work")
        plan, err = self.plan("stage.txt", "--profile", "vanilla-105", "--work", work, "--plan-only")
        self.assertEqual((err, plan["profile"], plan["staged"]["verified"], plan["work"]),
                         ("", "vanilla-105", True, list(profiles.FOLDERS)))
        self.assertTrue(profiles.unchanged(plan["_selection"], plan["_env"], plan["_resolver"]))
        with contextlib.redirect_stdout(io.StringIO()) as said:
            log = profiles.finish(plan, 0)
        with open(log, encoding="utf-8") as f:
            record = json.load(f)
        for key, value in plan["_selection"].identity().items():
            self.assertEqual(record[key], value, key)
        self.assertEqual((record["installation_unchanged"], record["exit_code"]), (True, 0))
        self.assertEqual((record["stopped_by_driver"], record["failed"]), (False, None),
                         "a game that ended by itself was written up as one the driver stopped")
        self.assertEqual(os.path.basename(os.path.dirname(log)), "runs")
        self.assertTrue(str(log).endswith(".json"))
        self.assertIn("installation unchanged: True", said.getvalue())
        self.assertNotIn(self.tmp, json.dumps(record))
        write(os.path.join(self.vanilla, "Data", "CargoTypes", "Grain.cty"), b"the game wrote here")
        self.assertFalse(profiles.unchanged(plan["_selection"], plan["_env"], plan["_resolver"]))
        with contextlib.redirect_stdout(io.StringIO()) as said:
            second = profiles.finish(plan, 1)
        with open(second, encoding="utf-8") as f:
            after = json.load(f)
        self.assertEqual((after["installation_unchanged"], after["exit_code"]), (False, 1))
        self.assertIn("installation unchanged: False", said.getvalue())
        self.assertEqual(after["fingerprint"], record["fingerprint"],
                         "the log tells what was selected, not what the installation became")
        with contextlib.redirect_stdout(io.StringIO()) as said:
            third = profiles.finish(plan, -15, True, "settle: the picture did not stand still within 240s")
        with open(third, encoding="utf-8") as f:
            ended = json.load(f)
        self.assertEqual((ended["exit_code"], ended["stopped_by_driver"], ended["failed"]),
                         (-15, True, "settle: the picture did not stand still within 240s"),
                         "a run the driver stopped does not say so, nor why")

    def test_the_executable_is_read_again_apart_from_the_content(self):
        # The content fingerprint leaves RT3.exe out by design; the launcher
        # compares it itself, so a swapped program is noticed after a run.
        plan, _ = self.plan("stage.txt", "--profile", "vanilla-105", "--work", os.path.join(self.tmp, "work"), "--plan-only")
        write(os.path.join(self.vanilla, "RT3.exe"), b"progrAm")      # another program, the same length
        self.assertFalse(profiles.unchanged(plan["_selection"], plan["_env"], plan["_resolver"]))

    def test_no_profile_leaves_the_driver_on_its_unqualified_route(self):
        plan, err = self.plan("stage.txt")
        self.assertIsNone(plan)
        self.assertEqual(err, "")
        for args in (["stage.txt", "--root", self.vanilla], ["--root", self.vanilla, "--plan-only"],
                     ["stage.txt", "--plan-only"], ["stage.txt", "--allow-altered"]):
            with self.assertRaises(SystemExit) as held, contextlib.redirect_stderr(io.StringIO()) as err:
                profiles.prepare(args, self.env)
            self.assertEqual(held.exception.code, 2)
            self.assertIn("give --profile", err.getvalue())
        for args in ([], ["--profile", "community-106", "--work", os.path.join(self.tmp, "w")]):
            with self.assertRaises(SystemExit) as held, contextlib.redirect_stderr(io.StringIO()) as err:
                profiles.prepare(args, self.env)
            self.assertEqual(held.exception.code, 2)
            self.assertIn("usage" if not args else "needs its stage file", err.getvalue())

    def test_the_driver_plans_without_booting_anything(self):
        """With nothing findable to boot — no Wine, no display server, no
        pointer tool on the path — a plan is still made: so none was tried."""
        work = os.path.join(self.tmp, "work")
        env = {k: v for k, v in os.environ.items()
               if not k.startswith("RT3_") and k not in ("WINE", "DISPLAY", "RT3_PROFILE_RESOLVER", "PYTHONDONTWRITEBYTECODE")}
        env.update(PATH=self.empty_path(), PYTHONDONTWRITEBYTECODE="1",
                   RT3_HOME=self.vanilla, RT3_HOME_106=self.minimal, RT3_HOME_106_FULL=self.full,
                   RT3_STAND_IN_AUDIT=os.path.join(HERE, "install-audit.py"), RT3_PROFILE_RESOLVER=self.stand_in)
        driver = os.path.join(HERE, "oracle", "drive.py")

        def run(*args):
            return subprocess.run([sys.executable, driver, *args], env=env, capture_output=True, text=True)

        made = run("stage.txt", "--profile", "community-106", "--work", work, "--plan-only")
        self.assertEqual((made.returncode, made.stderr), (0, f"work directory: {work}\n"), made.stderr)
        plan = json.loads(made.stdout)
        self.assertEqual((plan["profile"], plan["stage_file"], plan["staged"]["verified"], plan["root_from"]),
                         ("community-106", "stage.txt", True, "RT3_HOME_106"))
        for folder in ("wine", "config", "out", "saves", "runs", "game"):
            self.assertTrue(os.path.isdir(os.path.join(work, "community-106", folder)), f"{folder} is missing")

        unqualified = run("stage.txt")
        self.assertNotEqual(unqualified.returncode, 0, "the unqualified route booted with nothing to boot")
        self.assertNotIn("refused", unqualified.stderr), "the unqualified route was refused"
        self.assertNotIn("work directory", unqualified.stderr), "the unqualified route staged a copy"

        for args, why in (
            (("stage.txt", "--root", self.minimal, "--work", work), "give --profile"),
            (("--profile", "community-106-full", "--work", work), "needs its stage file"),
            (("stage.txt", "--profile", "community-106-full", "--root", self.minimal, "--work", work), "it lacks the building pack"),
            (("stage.txt", "--profile", "community-106", "--root", self.full, "--work", work), "it is community-106-full"),
        ):
            with self.subTest(args=args):
                refused = run(*args)
                self.assertEqual((refused.returncode, refused.stdout), (2, ""), refused.stderr)
                self.assertIn(why, refused.stderr)


def grain_bytes(game):
    with open(os.path.join(game, "Data", "CargoTypes", "Grain.cty"), "rb") as f:
        return f.read()


class WithTheResolver(Base):
    """The launcher asking the engine's resolver itself."""

    @classmethod
    def setUpClass(cls):
        cls.built = subprocess.run(["cargo", "build", "-q", "-p", "rt3-kit", "--example", "resolve_profile"],
                                   cwd=str(profiles.REPO), capture_output=True, text=True)
        if cls.built.returncode:
            raise unittest.SkipTest("the resolver's example could not be built: " + cls.built.stderr[-300:])

    def made(self, name, executable=False):
        return root(os.path.join(self.tmp, name), recorded=True, executable=executable)

    def test_a_made_up_root_is_altered_and_so_refused_unless_asked_for(self):
        made = self.made("made")
        env = clean()
        message = self.refused("vanilla-105", "an altered vanilla-105 installation (Data/CargoTypes, Data/BuildingTypes, Data/EngineTypes)", env, root=made)
        self.assertIn("pass --allow-altered", message)
        allowed = self.resolve("vanilla-105", env, root=made, allow_altered=True)
        self.assertEqual((allowed.content, allowed.rules, allowed.executable, allowed.root_from),
                         ("altered", "1.05", "absent", "--path"))
        self.assertEqual(len(allowed.fingerprint), 64)

    def test_a_community_profile_refuses_what_was_never_recorded_by_the_resolvers_words(self):
        made = self.made("made")
        message = self.refused("community-106", "mixes profiles", root=made)
        self.assertIn("Name a root that is community-106 alone", message)
        self.assertIn("(root from --path)", message)

    def test_an_unknown_name_is_refused_and_lists_the_three(self):
        self.refused("vanilla-106", "the profiles are vanilla-105, community-106, community-106-full", root=self.made("made"))

    def test_the_research_variable_stands_for_the_product_s(self):
        made = self.made("made")
        picked = self.resolve("vanilla-105", clean(RT3_HOME_105=made), allow_altered=True)
        self.assertEqual((os.fspath(picked.root), picked.root_from), (made, "RT3_HOME_105"))
        self.refused("community-106", "set RT3_HOME_106. No other profile's root is used instead", clean(RT3_HOME_105=made))

    def test_a_staged_copy_of_an_altered_root_reads_as_it_and_is_logged_so(self):
        made = self.made("made")
        work = os.path.join(self.tmp, "work")
        plan, err = self.plan("stage.txt", "--profile", "vanilla-105", "--root", made, "--work", work,
                              "--allow-altered", "--plan-only")
        self.assertEqual(err, "")
        self.assertEqual((plan["content"], plan["staged"]), ("altered", {"staged": "copied", "verified": True}))
        self.assertTrue(profiles.unchanged(plan["_selection"], plan["_env"], plan["_resolver"]))
        with contextlib.redirect_stdout(io.StringIO()):
            log = profiles.finish(plan, 0)
        with open(log, encoding="utf-8") as f:
            self.assertEqual(json.load(f)["content"], "altered")

    def test_on_the_owner_s_roots_each_profile_is_recorded(self):
        """Install-backed: skips itself, saying so, where a variable is unset."""
        held = {name: os.environ.get(name) for name in ("RT3_HOME_105", "RT3_HOME", "RT3_HOME_106", "RT3_HOME_106_FULL")}
        for profile, names in (("vanilla-105", ("RT3_HOME_105", "RT3_HOME")), ("community-106", ("RT3_HOME_106",)),
                               ("community-106-full", ("RT3_HOME_106_FULL",))):
            if not any(held.get(name) for name in names):
                self.skipTest(f"{profile}: none of {names} is set")
            picked = self.resolve(profile, clean(**{k: v for k, v in held.items() if v}))
            self.assertEqual((picked.content, picked.executable), ("recorded", "recorded"), profile)
        self.assertTrue(os.path.isfile(os.path.join(profiles.REPO, "crates", "rt3-kit", "examples", "resolve_profile.rs")))


class Sound(unittest.TestCase):
    def test_a_research_run_is_silent_unless_asked_otherwise(self):
        self.assertFalse(profiles.sound_on({}))
        self.assertFalse(profiles.sound_on({"RT3_AUDIO": "off"}))
        self.assertTrue(profiles.sound_on({"RT3_AUDIO": "on"}))
        self.assertTrue(profiles.sound_on({"RT3_AUDIO": "ON"}))
        self.assertEqual(profiles.silence("/nowhere", None), "no wine found: nothing to silence")
        with tempfile.TemporaryDirectory() as tmp:
            log = os.path.join(tmp, "wine.log")
            stub = os.path.join(tmp, "wine")
            with open(stub, "w", encoding="utf-8") as f:
                f.write("#!/bin/sh\nfor a in \"$@\"; do echo \"$a\" >> %s; done\necho \"$WINEPREFIX\" >> %s\n" % (log, log))
            os.chmod(stub, 0o755)
            self.assertEqual(profiles.silence(tmp, stub, env={"PATH": ""}), "silent")
            with open(log, encoding="utf-8") as f:
                asked = f.read().split("\n")
            self.assertEqual(asked[:1], ["reg"])
            self.assertIn("HKCU\\Software\\Wine\\Drivers", asked)
            self.assertEqual(asked[asked.index("/v") + 1:asked.index("/v") + 3], ["Audio", "/d"])
            self.assertEqual(asked[-2], tmp, "not written in the prefix given")
            with open(stub, "w", encoding="utf-8") as f:
                f.write("#!/bin/sh\necho refused >&2\nexit 1\n")
            with self.assertRaises(profiles.Refused) as held:
                profiles.silence(tmp, stub, env={"PATH": ""})
            self.assertIn("audio could not be turned off: refused", str(held.exception))

def xwd(width, height, pixel, name=b"Railroad Tycoon 3\x00", colours=0):
    """A capture in the X window-dump form the driver reads, laid out as the
    driver's own are (read off a real one: length 118, 256 entries): the
    length word counts the fixed header and the window's name; a colour map
    of 12-byte entries follows it; then rows of `width` pixels of 4 bytes
    as `pixel(x, y)` gives them."""
    header = bytearray(100)
    struct.pack_into(">I", header, 0, 100 + len(name))
    struct.pack_into(">II", header, 16, width, height)
    struct.pack_into(">I", header, 44, 32)
    struct.pack_into(">I", header, 48, width * 4)
    struct.pack_into(">I", header, 76, colours)
    rows = b"".join(b"".join(pixel(x, y) for x in range(width)) for y in range(height))
    return bytes(header) + name + b"\x00\x00\x00\x01" * (colours * 3) + rows


FIRST_PIXEL = 100 + len(b"Railroad Tycoon 3\x00")      # where the pixels of a capture without a colour map start
BLACK = b"\x00\x00\x00\xff"                            # a black pixel keeps its pad byte
GOLD, DARK = b"\x63\xc0\xdb\xff", b"\x0b\x07\x02\xff"  # stored blue, green, red, pad


def speckled(capture, count):
    """A black capture with its first `count` pixels of another colour, each where a pixel lies."""
    marked = bytearray(capture)
    for index in range(count):
        marked[FIRST_PIXEL + 4 * index:FIRST_PIXEL + 4 * index + 4] = b"\x01\x02\x03\xff"
    return bytes(marked)


def mean_of(pixel, x, y, size=7):
    """What the mean colour of a picture's pixels around a point is, worked
    out from the pixel function itself: red, green, blue."""
    corner = x - size // 2, y - size // 2
    pixels = [pixel(px, py) for py in range(corner[1], corner[1] + size)
              for px in range(corner[0], corner[0] + size)]
    return tuple(sum(p[2 - channel] for p in pixels) / len(pixels) for channel in range(3))


class Clock:
    """Time as a test needs it: `sleep` moves the clock on and nothing waits.
    `on_sleep` hears the time after each sleep, for a test that changes
    something while the driver waits."""

    def __init__(self, on_sleep=None):
        self.now, self.on_sleep = 0.0, on_sleep

    def time(self):
        return self.now

    def sleep(self, seconds):
        self.now += seconds
        if self.on_sleep is not None:
            self.on_sleep(self.now)


@contextlib.contextmanager
def patched(module, **changes):
    """Attributes of a module as a test needs them for the block, then as
    they were — put back, not deleted: a deleted one takes the module's own
    with it."""
    saved = {name: getattr(module, name) for name in changes}
    for name, value in changes.items():
        setattr(module, name, value)
    try:
        yield
    finally:
        for name, value in saved.items():
            setattr(module, name, value)


def waiting(shown, clock):
    """Patches for a wait: the frames of `shown` in turn (the last one
    repeats) and a clock that does not wait."""
    import drive
    return patched(drive, frame=lambda: shown.pop(0) if len(shown) > 1 else shown[0], time=clock)


class Settling(unittest.TestCase):
    """How the driver waits for a still picture (#449). A black screen was
    taken for a settled menu once: it made every following click miss."""

    def test_a_black_frame_is_blank_and_a_menu_is_not(self):
        import drive
        black = xwd(640, 480, lambda x, y: BLACK)
        self.assertEqual(drive.raster(black)[4], FIRST_PIXEL, "the case is not made: the pixels are not where the test puts them")
        self.assertTrue(drive.blank(black))
        self.assertTrue(drive.blank(b""), "nothing to see")
        menu = xwd(800, 600, lambda x, y: b"\x10\x20\x30\xff" if x % 3 else b"\x40\x50\x60\xff")
        self.assertFalse(drive.blank(menu))
        # as the driver's own captures come: a name after the fixed header
        # and a colour map of 256 entries after it
        self.assertFalse(drive.blank(xwd(64, 48, lambda x, y: b"\x10\x20\x30\xff" if x % 2 else b"\x40\x50\x60\xff", colours=256)))
        self.assertTrue(drive.blank(xwd(64, 48, lambda x, y: BLACK, colours=256)))
        # all but a 999th of one colour is still a blank screen; less is something on it
        self.assertTrue(drive.blank(speckled(black, 300)), "300 pixels in 640x480 is still a blank screen")
        self.assertFalse(drive.blank(speckled(black, 320)), "320 pixels in 640x480 is something on the screen")
        self.assertTrue(drive.blank(black[:-12]), "a capture too short for its pixels shows nothing that can be read")

    def test_settle_waits_for_two_equal_frames_that_show_something(self):
        import drive
        black = xwd(64, 48, lambda x, y: BLACK)
        first = xwd(64, 48, lambda x, y: b"\x01\x02\x03\xff" if x % 2 else b"\x04\x05\x06\xff")
        second = bytes(bytearray(first)[:104] + b"\x99" + bytearray(first)[105:])
        shown, clock = [], Clock()
        with waiting(shown, clock):
            shown[:] = [black, black, black]                 # a film that shows nothing
            self.assertFalse(drive.settle(5, gap=1))
            self.assertEqual(clock.now, 5, "gave up before its limit")
            shown[:] = [black, first, first]                 # the menu came up and stood still
            self.assertTrue(drive.settle(30, gap=1))
            self.assertEqual(clock.now, 7, "one frame of film, then the menu twice")
            shown[:] = [first, second, second, second]       # still moving, then still
            self.assertTrue(drive.settle(30, gap=1))
            self.assertEqual(clock.now, 9, "one frame that differs, one that repeats")
            shown[:] = [None, None]
            self.assertFalse(drive.settle(3, gap=1), "no window counted as a still picture")
            self.assertEqual(clock.now, 12)
        self.assertEqual((drive.frame.__name__, drive.time.sleep.__name__), ("frame", "sleep"), "not put back as they were")


class ColourAtAPoint(unittest.TestCase):
    """`waitfor`: how the driver knows that what it is about to click is on
    the screen (#449). Over the map no whole picture stands still — measured
    on the original: 3 to 4 % of it changes every second with nothing built
    — so the evidence is the colour around one point of the window."""

    def test_the_colour_is_the_mean_of_the_pixels_around_the_point_red_first(self):
        import drive
        def gold_block(x, y):
            return GOLD if 5 <= x <= 11 and 5 <= y <= 11 else DARK
        checker = lambda x, y: GOLD if (x + y) % 2 else DARK
        for colours in (0, 256):
            self.assertEqual(drive.mean_colour(xwd(16, 16, gold_block, colours=colours), 8, 8), (219.0, 192.0, 99.0),
                             "gold, as red, green, blue — a capture stores a pixel blue first")
        for picture, point in ((gold_block, (11, 8)), (gold_block, (8, 10)), (checker, (8, 8)), (checker, (12, 3))):
            with self.subTest(point=point):
                self.assertEqual(drive.mean_colour(xwd(16, 16, picture, colours=256), *point), mean_of(picture, *point))

    def test_without_a_frame_or_with_the_point_off_the_picture_there_is_no_colour(self):
        import drive
        tiny = xwd(8, 8, lambda x, y: BLACK)
        self.assertIsNone(drive.mean_colour(None, 5, 5))
        self.assertIsNone(drive.mean_colour(b"", 5, 5))
        self.assertIsNone(drive.mean_colour(tiny, 5, 5), "the 7x7 would run off an 8x8 picture")
        self.assertIsNone(drive.mean_colour(tiny, 0, 0))
        self.assertIsNone(drive.mean_colour(tiny[:-12], 4, 4), "a capture too short for its pixels: no colour can be read of it")
        self.assertEqual(drive.mean_colour(tiny, 4, 4), (0.0, 0.0, 0.0))

    def test_waitfor_holds_until_the_colour_comes_and_gives_up_at_its_limit(self):
        import drive
        before = xwd(16, 16, lambda x, y: DARK)
        briefing = xwd(16, 16, lambda x, y: GOLD if 5 <= x <= 11 and 5 <= y <= 11 else DARK)
        shown, clock = [], Clock()
        with waiting(shown, clock):
            shown[:] = [before, before, briefing, briefing]
            self.assertTrue(drive.waitfor(8, 8, bytes.fromhex("dbc063"), 30, gap=1))
            self.assertEqual(clock.now, 2, "two looks before the colour came")
            shown[:] = [before]
            self.assertFalse(drive.waitfor(8, 8, bytes.fromhex("dbc063"), 4, gap=1))
            self.assertEqual(clock.now, 6, "gave up before its limit")
            shown[:] = [None]
            self.assertFalse(drive.waitfor(8, 8, bytes.fromhex("dbc063"), 1, gap=1), "no window counted as the colour")
            shown[:] = [briefing]
            self.assertTrue(drive.waitfor(8, 8, bytes([219 + 16, 192 - 16, 99]), 1, gap=1), "16 off in a channel is the same colour")
            self.assertFalse(drive.waitfor(8, 8, bytes([219 + 17, 192, 99]), 1, gap=1), "17 off in a channel is another colour")
            self.assertFalse(drive.waitfor(8, 8, bytes.fromhex("63c0db"), 1, gap=1), "the colour is asked for red first, as stored last")


class TheSaveFile(unittest.TestCase):
    """`waitfile`: a save is written in one go — measured on the original:
    empty one moment, whole a quarter of a second later — but when is not
    this tool's to time."""

    def wait_for_save(self, writings, limit, still=3, gap=0.5):
        """`waitfile` on a save that is written as `writings` says while the
        driver waits: (the moment, what is written), by the clock. Returns
        what it returned and the clock's time then. The clock itself objects
        to a wait that outlasts the limit."""
        import drive
        with tempfile.TemporaryDirectory() as tmp:
            path = os.path.join(tmp, "Saved Games", "start.gms")
            os.makedirs(os.path.dirname(path))
            pending = list(writings)

            def on_sleep(now):
                if now > limit + 1:
                    raise AssertionError(f"still waiting at {now:g}s: the limit of {limit:g}s was not kept")
                for moment in [w for w in pending if w[0] <= now]:
                    pending.remove(moment)
                    with open(path, "wb") as f:
                        f.write(moment[1])
            clock = Clock(on_sleep)
            with patched(drive, time=clock):
                return drive.waitfile(path, limit, still=still, gap=gap), clock.now

    def test_a_file_counts_once_it_exists_holds_something_and_has_stood_still(self):
        size, now = self.wait_for_save([(0.5, b""), (1.0, b"abc"), (2.0, b"abcdef")], 10)
        self.assertEqual((size, now), (6, 5), "whole at 2 s, and still for 3 s: at 5 s")

    def test_one_rewritten_at_the_same_length_is_still_being_written(self):
        size, now = self.wait_for_save([(0.5, b"abc"), (2.0, b"abd")], 10)
        self.assertEqual((size, now), (3, 5), "written again at 2 s though no longer: it counts from then")

    def test_what_never_comes_or_never_stands_still_does_not_count(self):
        self.assertEqual(self.wait_for_save([], 2), (None, 2), "never written")
        self.assertEqual(self.wait_for_save([(0.5, b"")], 6), (None, 6), "written empty and left so: no save")
        self.assertEqual(self.wait_for_save([(0.5, b"a"), (1.5, b"ab"), (2.5, b"abc"), (3.5, b"abcd")], 4), (None, 4), "still growing at the limit")
        self.assertEqual(self.wait_for_save([(0.5, b"a"), (1.5, b"ab"), (2.5, b"abc"), (3.5, b"abcd")], 8), (4, 6.5), "whole at 3.5 s, and still for 3 s")


class StageLines(unittest.TestCase):
    """What the lines of a stage file do (#449). A condition that does not
    come true fails where it stands: nothing after it runs, and the screen
    is kept for whoever reads the run."""

    def setUp(self):
        import drive
        self.drive = drive
        self.tmp = tempfile.mkdtemp(prefix="rt3-stages-")
        self.clock = Clock()
        self.black = xwd(16, 16, lambda x, y: BLACK)
        self.gold = xwd(16, 16, lambda x, y: GOLD if 5 <= x <= 11 and 5 <= y <= 11 else DARK)

    def tearDown(self):
        shutil.rmtree(self.tmp, ignore_errors=True)

    def test_a_condition_that_does_not_come_true_fails_its_line(self):
        drive = self.drive
        with waiting([self.black], self.clock), patched(drive, GAME=self.tmp):
            for line, why in (("settle 0.5", "settle: the picture did not stand still within 0.5s"),
                              ("waitfor 5 5 dbc063 2", "waitfor: (5, 5) did not show #dbc063 within 2s"),
                              ("waitfile 1 Saved Games/none.gms", "waitfile: Saved Games/none.gms was not written and still within 1s"),
                              ("wait later", "not understood"), ("click 400", "not understood"),
                              ("waitfor 5 5 gold", "not understood"), ("waitfor 5 5 dbc06x", "not understood"),
                              ("settle soon", "not understood")):
                with self.subTest(line=line), self.assertRaises(drive.Failed) as held:
                    drive.run_actions([line])
                self.assertIn(why, str(held.exception))

    def test_the_conditions_that_come_true_say_so_and_the_file_goes_on(self):
        drive = self.drive
        write(os.path.join(self.tmp, "Saved Games", "a.gms"), b"save")
        said = io.StringIO()
        with waiting([self.gold], self.clock), patched(drive, GAME=self.tmp), contextlib.redirect_stdout(said):
            self.assertFalse(drive.run_actions(["# a comment", "", "waitfor 8 8 dbc063", "waitfile 10 Saved Games/a.gms",
                                                "frobnicate 1", "settle 1"]))
        for words in ("(8, 8) shows #dbc063", "Saved Games/a.gms: 4 bytes, and still", "settled after 1s",
                      "unknown stage action: frobnicate 1"):
            self.assertIn(words, said.getvalue())

    def test_end_stops_the_game_and_nothing_after_it_runs(self):
        drive = self.drive
        stopped = []
        said = io.StringIO()
        with patched(drive, stop_game=lambda: stopped.append(1) or "the launcher exited with 0"), \
                contextlib.redirect_stdout(said):
            self.assertTrue(drive.run_actions(["end", "settle 0.5"]))
        self.assertEqual(stopped, [1])
        self.assertIn("end: the launcher exited with 0", said.getvalue())
        self.assertNotIn("failed", said.getvalue(), "the line after `end` ran")

    def test_in_a_remote_file_the_rest_of_the_file_is_not_run_and_the_run_is_held_on(self):
        drive = self.drive
        out = os.path.join(self.tmp, "out")
        os.makedirs(os.path.join(out, "rt3-rc"))
        stopped = []
        said = io.StringIO()
        with waiting([self.black], self.clock), patched(drive, OUT=out, stop_game=lambda: stopped.append(1) or "stopped"), \
                contextlib.redirect_stdout(said):
            write(os.path.join(out, "rt3-rc", "0000000000001-first"), b"settle 0.5\nend\n")
            self.assertFalse(drive.rc_hold(None, lambda: []))
            self.assertEqual(stopped, [], "`end`, after a line that failed, ran")
            self.assertIn("failed: settle: the picture did not stand still within 0.5s; the rest of 0000000000001-first is not run\n",
                          said.getvalue())
            self.assertTrue(os.path.isdir(os.path.join(out, "rt3-rc")), "the folder remote control watches was removed")
            write(os.path.join(out, "rt3-rc", "0000000000002-second"), b"end\n")
            self.assertTrue(drive.rc_hold(None, lambda: []))
            self.assertEqual(stopped, [1], "a remote `end` did not end the run")


NAMED = ("import ctypes, sys, time\n"
         "ctypes.CDLL(None).prctl(15, sys.argv[1].encode())\n"
         "time.sleep(float(sys.argv[2]))\n")
# The same, deaf to a request to stop: only being made to ends it.
STUBBORN = ("import ctypes, signal, sys, time\n"
            "ctypes.CDLL(None).prctl(15, sys.argv[1].encode())\n"
            "signal.signal(signal.SIGTERM, signal.SIG_IGN)\n"
            "time.sleep(float(sys.argv[2]))\n")
# A process named as the game that starts one more of its own: a grandchild.
NESTED = ("import subprocess, sys, time\n"
          "subprocess.Popen([sys.executable, '-c', sys.argv[1], 'RT3.exe', '30'])\n"
          "time.sleep(30)\n")
# A process named as the game that belongs to no run: its parent gives it up
# at once, and it keeps nothing of the parent's output to hold it open.
BESIDE = ("import ctypes, os, time\n"
          "pid = os.fork()\n"
          "if pid == 0:\n"
          "    os.setsid()\n"
          "    devnull = os.open(os.devnull, os.O_WRONLY)\n"
          "    os.dup2(devnull, 1)\n"
          "    os.dup2(devnull, 2)\n"
          "    ctypes.CDLL(None).prctl(15, b'RT3.exe')\n"
          "    time.sleep(30)\n"
          "    os._exit(0)\n"
          "print(pid, flush=True)\n")


class FitEnvironment(unittest.TestCase):
    """What a run does not hand on to Wine (#437): one variable of a cloud
    session kept the game from starting, whatever its value."""

    def test_the_unfit_variables_go_and_nothing_else(self):
        import drive
        env = {"PATH": "/bin", "NoDefaultCurrentDirectoryInExePath": "", "TMPDIR": "/tmp", "TEMP": "/tmp"}
        self.assertEqual(drive.make_fit(env), ["NoDefaultCurrentDirectoryInExePath", "TMPDIR"])
        self.assertEqual(env, {"PATH": "/bin", "TEMP": "/tmp"})
        env = {"NODEFAULTCURRENTDIRECTORYINEXEPATH": "1"}
        drive.make_fit(env)
        self.assertEqual(env, {}, "a Windows name has no case")

    def test_the_driver_takes_them_out_of_what_it_and_the_launcher_hand_on(self):
        run = subprocess.run(
            [sys.executable, "-c", "import json, os, sys\nsys.path.insert(0, sys.argv[1])\nimport drive\n"
             "print(json.dumps([sorted(drive.ENV), sorted(os.environ)]))", os.path.join(HERE, "oracle")],
            env=clean(TMPDIR="/tmp", NoDefaultCurrentDirectoryInExePath="1", KEPT="1"), capture_output=True, text=True, check=True)
        for names in json.loads(run.stdout):
            self.assertIn("KEPT", names)
            self.assertNotIn("TMPDIR", names)
            self.assertNotIn("NoDefaultCurrentDirectoryInExePath", names)


class Overrides(unittest.TestCase):
    def test_a_prefix_of_the_runs_own_has_no_dxvk_and_what_is_set_wins(self):
        import drive
        self.assertEqual(drive.dll_overrides(False, {}), "d3d8=n,d3d9=n,binkw32=", "the owner's prefix, as it was")
        self.assertEqual(drive.dll_overrides(True, {}), "")
        for own in (True, False):
            for given in ("", "d3d8=b"):
                self.assertEqual(drive.dll_overrides(own, {"RT3_DLL_OVERRIDES": given}), given)


class GameClock(unittest.TestCase):
    """How the driver reads the game's clock and waits for it (#437), on a
    made-up game: a state that a test moves, no memory of any program but
    this one's own."""

    def setUp(self):
        import drive
        self.drive = drive
        self.tmp = tempfile.mkdtemp(prefix="rt3-clock-")
        self.clock = Clock()
        self.start = drive.save_state.minutes_of(1829, 1, 27)
        self.now = {"minutes": self.start, "speed": 0, "random": 5}
        self.pressed = []

    def tearDown(self):
        shutil.rmtree(self.tmp, ignore_errors=True)

    def game(self, **changes):
        """The driver on the made-up game."""
        return patched(self.drive, **{"time": self.clock, "GAME": self.tmp, "game_pids": lambda: [1],
                                      "clock_addresses": lambda folder: (1, 2),
                                      "game_state": lambda pid, addresses: self.now and dict(self.now), **changes})

    def keys(self, command, **_):
        """The game's own keys, as it takes them."""
        key = command[-1]
        self.pressed.append(key)
        speed = self.now["speed"]
        self.now["speed"] = {"Pause": 0 if speed else 1, "equal": min(speed + 1, 5), "minus": max(speed - 1, 1)}.get(key, speed)

    def run_lines(self, *lines, **changes):
        said = io.StringIO()
        with self.game(**changes), patched(self.drive.subprocess, run=self.keys), contextlib.redirect_stdout(said):
            self.drive.run_actions(lines)
        return said.getvalue()

    def fails(self, why, *lines, **changes):
        with self.assertRaises(self.drive.Failed) as held:
            self.run_lines(*lines, **changes)
        self.assertIn(why, str(held.exception))

    def test_the_state_is_read_where_it_is_and_none_without_a_scenario(self):
        import ctypes
        scenario = ctypes.create_string_buffer(64)
        struct.pack_into("<II", scenario, self.drive.MINUTES_AT, 884943360, 3)
        base = ctypes.addressof(scenario)
        cells = ctypes.create_string_buffer(8)
        with patched(self.drive.struct, unpack=lambda shape, raw: (base,) if raw == b"HERE" else struct.Struct(shape).unpack(raw)):
            cells[0:8] = b"HERE" + struct.Struct("<I").pack(77)
            at = ctypes.addressof(cells)
            self.assertEqual(self.drive.game_state(os.getpid(), (at, at + 4)), {"minutes": 884943360, "speed": 3, "random": 77})
        cells[0:4] = bytes(4)
        self.assertIsNone(self.drive.game_state(os.getpid(), (at, at + 4)), "a scenario was read where there is none")
        self.assertIsNone(self.drive.game_state(2 ** 22 + 1, (at, at + 4)), "a process that is not there")

    def test_an_executable_that_is_not_recorded_is_not_read(self):
        write(os.path.join(self.tmp, "RT3.exe"), b"another build")
        self.assertIsNone(self.drive.clock_addresses(self.tmp))
        self.assertIsNone(self.drive.clock_addresses(os.path.join(self.tmp, "nowhere")))
        self.fails("not recorded", "observe a", clock_addresses=self.drive.clock_addresses)

    def test_a_date_is_waited_for_while_the_scenario_loads_and_until_its_minute(self):
        begun, self.now = self.now, None

        def later(now):
            if now > 1:
                self.now = {**begun, "minutes": self.start + int((now - 1) * 1000)}
        self.clock.on_sleep = later
        said = self.run_lines("waitdate 1829-01-28 10")
        self.assertIn("1829-01-28 reached: 1829-01-28 00:", said)
        self.assertGreaterEqual(self.now["minutes"], self.start + 1440)

    def test_a_date_that_does_not_come_fails_and_says_where_the_game_is(self):
        self.fails("did not reach 1829-01-28 within 2s; it is 1829-01-27 00:00", "waitdate 1829-01-28 2")
        self.now = None
        self.fails("within 2s; no scenario runs", "waitdate 1829-01-28 2")
        self.fails("0 games are running, not one", "waitdate 1829-01-28 2", game_pids=lambda: [])
        self.fails("not understood", "waitdate soon")

    def test_a_speed_is_reached_by_the_games_keys_and_read_back(self):
        self.run_lines("speed 3")
        self.assertEqual((self.now["speed"], self.pressed), (3, ["Pause", "equal", "equal"]))
        self.run_lines("speed 1", "speed 0", "speed 0")
        self.assertEqual((self.now["speed"], self.pressed[3:]), (0, ["minus", "minus", "Pause"]))
        self.fails("the game did not go to speed 9", "speed 9")

    def test_what_is_observed_is_kept_for_the_run_log(self):
        with patched(self.drive, OBSERVED=[]):
            self.run_lines("observe start")
            self.assertEqual(self.drive.OBSERVED,
                             [{"tag": "start", "minutes": self.start, "speed": 0, "random": 5, "date": "1829-01-27 00:00"}])
        self.now = None
        self.fails("no scenario runs", "observe a")

    def test_a_save_is_kept_once_and_never_over_another(self):
        name, saves = os.path.join(self.tmp, "Saved Games", "Quicksave.gms"), os.path.join(self.tmp, "kept")
        os.makedirs(saves)
        write(name, b"first")
        self.run_lines("keep Saved Games/Quicksave.gms start", SAVES=saves)
        self.assertEqual(os.listdir(saves), ["start.gms"])
        self.assertFalse(os.path.exists(name), "the next save of that name would not be a new one")
        self.fails("could not be moved", "keep Saved Games/Quicksave.gms next", SAVES=saves)
        write(name, b"second")
        self.fails("start.gms is already there", "keep Saved Games/Quicksave.gms start", SAVES=saves)
        with open(os.path.join(saves, "start.gms"), "rb") as f:
            self.assertEqual(f.read(), b"first")


class GameProcesses(unittest.TestCase):
    """How the driver tells whether the game is still running (#449). A
    process is named with the game's name through `prctl`, as Wine names it;
    nothing boots."""

    def test_a_running_process_of_the_game_s_name_is_the_game_and_an_ended_one_is_not(self):
        import drive
        running = subprocess.Popen([sys.executable, "-c", NAMED, "RT3.exe", "30"])
        mentions = subprocess.Popen([sys.executable, "-c", NAMED, "other", "30", "RT3.exe"])
        ended = subprocess.Popen([sys.executable, "-c", NAMED, "RT3.exe", "0"])
        try:
            time.sleep(1.0)
            self.assertEqual(state(ended.pid), b"Z", "the ended process was reaped: the case is not made")
            with open(f"/proc/{mentions.pid}/cmdline", "rb") as f:
                self.assertIn(b"RT3.exe", f.read(), "the mentioning process does not mention it")
            alive = drive.game_pids()
            self.assertIn(running.pid, alive)
            self.assertNotIn(ended.pid, alive, "an ended process kept the run waiting")
            self.assertNotIn(mentions.pid, alive, "a command line was taken for the game")
        finally:
            for process in (running, mentions, ended):
                process.kill()
                process.wait()


class EndingTheRun(Base):
    """How the driver ends a run (#449). A run was ended by whoever waited
    on it, and a wait timed by the clock once stopped the game with its
    stages half done. Now a run ends by its own word — `end`, or a condition
    that did not come true — and stops the game it launched and no other.
    Nothing boots: a process is named with the game's name."""

    def setUp(self):
        super().setUp()
        self.env["RT3_PROFILE_RESOLVER"] = stand_in(self.tmp)
        self.work = os.path.join(self.tmp, "work")
        # A Wine that ends the run when its server is asked to, as the desktop is.
        self.asked, self.ended = os.path.join(self.tmp, "asked"), os.path.join(self.tmp, "ended")
        self.wine = os.path.join(self.tmp, "wine")
        with open(self.wine, "w", encoding="utf-8") as f:
            f.write(f'#!/bin/sh\necho "$@" >> {self.asked}\ntouch {self.ended}\n')
        os.chmod(self.wine, 0o755)
        self.started = []

    def tearDown(self):
        for thing in self.started:
            if isinstance(thing, subprocess.Popen):
                thing.kill()
                thing.wait()
            else:
                try:
                    os.kill(thing, signal.SIGKILL)      # started by a process of its own: not ours to wait for
                except OSError:
                    pass                                # gone already
        super().tearDown()

    def start(self, code, *args):
        process = subprocess.Popen([sys.executable, "-c", code, *args])
        self.started.append(process)
        return process

    def launcher(self):
        """What the driver launched: it ends when the prefix's server is told to, as the desktop does."""
        return self.start("import os, sys, time\n"
                          "while not os.path.exists(sys.argv[1]):\n"
                          "    time.sleep(0.02)\n", self.ended)

    def named_in_time(self, pid):
        """Waits until a process has taken the game's name, as Wine gives it."""
        import drive
        deadline = time.time() + 10
        while pid not in drive.game_pids() and time.time() < deadline:
            time.sleep(0.05)
        return pid in drive.game_pids()

    def plan_of(self):
        plan, err = self.plan("stage.txt", "--profile", "vanilla-105", "--work", self.work, "--plan-only")
        self.assertEqual(err, "")
        return plan

    def logs(self):
        folder = os.path.join(self.work, "vanilla-105", "runs")
        records = [json.load(open(os.path.join(folder, name), encoding="utf-8")) for name in os.listdir(folder)]
        self.assertEqual(len(records), 1, "one run, one log")
        return records[0]

    def games_started(self, before, count):
        """Waits until `count` more processes have taken the game's name, as
        Wine gives it; returns those that have."""
        import drive
        deadline = time.time() + 10
        while time.time() < deadline:
            new = set(drive.game_pids()) - before
            if len(new) >= count:
                return new
            time.sleep(0.05)
        return set(drive.game_pids()) - before

    def test_the_game_of_the_run_is_asked_to_stop_and_made_to_and_no_other_is_touched(self):
        import drive
        before = set(drive.game_pids())
        launcher = self.launcher()
        nested = self.start(NESTED, NAMED)               # a game two levels down, as Wine's is
        stubborn = self.start(STUBBORN, "RT3.exe", "30")
        beside = int(subprocess.check_output([sys.executable, "-c", BESIDE], text=True))
        self.started.append(beside)
        new = self.games_started(before, 3)
        others = [pid for pid in new if pid not in (stubborn.pid, beside)]
        self.assertEqual((len(others), stubborn.pid in new, beside in new), (1, True, True), f"the case is not made: {sorted(new)}")
        grandchild = others[0]
        self.started.append(grandchild)
        of_the_run = [pid for pid in (grandchild, stubborn.pid, beside) if drive.descended_from(pid, os.getpid())]
        self.assertEqual(sorted(of_the_run), sorted([grandchild, stubborn.pid]),
                         "a game beside the run was taken for the run's, or one of the run's for another's")
        with patched(drive, LAUNCHED=(launcher, self.wine), WINESERVER=None):
            said = drive.stop_game(grace=0.5)
        self.assertEqual(said, "the launcher exited with 0")
        self.assertEqual((launcher.poll(), nested.poll()), (0, None),
                         "the launcher was not waited for; or a process of the tree that is not the game was stopped")
        left = drive.game_pids()
        self.assertNotIn(grandchild, left, "the game of the run was left running")
        self.assertNotIn(stubborn.pid, left, "one that ignored the request to stop was left running")
        self.assertIn(beside, left, "a game beside the run was stopped")
        with open(self.asked, encoding="utf-8") as f:
            self.assertEqual(f.read().split(), ["wineserver", "-k"], "the prefix's server was not asked to end")

    def test_a_machine_with_a_server_program_has_that_asked_and_not_wine(self):
        """Ubuntu's Wine 9.0 finds no program `wineserver` when asked for one,
        and the server and its desktop were left behind (#437)."""
        import drive
        launcher = self.launcher()
        server = os.path.join(self.tmp, "server")
        with open(server, "w", encoding="utf-8") as f:
            f.write(f'#!/bin/sh\necho "server $@" >> {self.asked}\ntouch {self.ended}\n')
        os.chmod(server, 0o755)
        with patched(drive, LAUNCHED=(launcher, self.wine), WINESERVER=server):
            self.assertEqual(drive.stop_game(grace=0.1), "the launcher exited with 0")
        with open(self.asked, encoding="utf-8") as f:
            self.assertEqual(f.read().split(), ["server", "-k"])

    def test_a_condition_that_does_not_come_true_ends_the_run_with_the_game_stopped_and_the_screen_kept(self):
        import drive
        plan = self.plan_of()
        before = set(drive.game_pids())
        launcher, game = self.launcher(), self.start(NAMED, "RT3.exe", "30")
        self.assertIn(game.pid, self.games_started(before, 1), "the case is not made")
        kept, said = [], io.StringIO()
        with patched(drive, settle=lambda limit: False, take_shot=kept.append, WINESERVER=None), contextlib.redirect_stdout(said):
            status = drive.conduct(["settle 240", "click 400 238"], plan, launcher, self.wine)
        self.assertEqual(status, 3, "a failed run's status")
        self.assertEqual(kept, [os.path.join(drive.OUT, "shot-failed.xwd")], "the screen was not kept where a run's captures go")
        self.assertIn("failed: settle: the picture did not stand still within 240s\n", said.getvalue())
        self.assertIn("the screen as it was: shot-failed.xwd; the launcher exited with 0\n", said.getvalue())
        self.assertNotIn("click", said.getvalue(), "a stage after the failed one ran")
        self.assertIn("run log:", said.getvalue())
        self.assertNotIn(game.pid, drive.game_pids(), "a failed run left the game running")
        self.assertEqual(launcher.poll(), 0)
        record = self.logs()
        self.assertEqual((record["exit_code"], record["stopped_by_driver"], record["failed"], record["installation_unchanged"]),
                         (0, True, "settle: the picture did not stand still within 240s", True))

    def test_end_ends_the_run_well(self):
        import drive
        plan = self.plan_of()
        before = set(drive.game_pids())
        launcher, game = self.launcher(), self.start(NAMED, "RT3.exe", "30")
        self.assertIn(game.pid, self.games_started(before, 1), "the case is not made")
        kept, said = [], io.StringIO()
        with patched(drive, take_shot=kept.append, WINESERVER=None), contextlib.redirect_stdout(said):
            status = drive.conduct(["end"], plan, launcher, self.wine)
        self.assertEqual(status, 0)
        self.assertEqual(kept, [], "a screen was kept as if something had failed")
        self.assertIn("end: the launcher exited with 0\n", said.getvalue())
        self.assertNotIn("failed", said.getvalue())
        self.assertNotIn(game.pid, drive.game_pids(), "`end` left the game running")
        record = self.logs()
        self.assertEqual((record["exit_code"], record["stopped_by_driver"], record["failed"]), (0, True, None),
                         "the log does not say that the driver stopped the game")

    def test_a_stage_file_without_end_holds_until_the_game_is_gone(self):
        import drive
        plan = self.plan_of()
        launcher = self.launcher()
        said = io.StringIO()
        with patched(drive, game_pids=lambda: []), contextlib.redirect_stdout(said):
            status = drive.conduct(["# nothing to do"], plan, launcher, self.wine)
        self.assertEqual(status, 0)
        self.assertIn("stages complete; holding capture", said.getvalue())
        self.assertIn("game exited; capture complete", said.getvalue())
        self.assertIsNone(launcher.poll(), "the launcher was stopped though nothing said to")
        record = self.logs()
        self.assertEqual((record["stopped_by_driver"], record["failed"]), (False, None),
                         "a game that was not stopped by the driver is written up as one that was")


def state(pid):
    with open(f"/proc/{pid}/stat", "rb") as f:
        return f.read().rsplit(b")", 1)[1].split()[0]


if __name__ == "__main__":
    unittest.main()

#!/usr/bin/env python3
"""Tests of tools/oracle/profiles.py and the driver's use of it (#449).

Two groups. The launcher's own logic — staging, keeping a copy, the log — is
tested against a stand-in resolver, so it needs no build. Its dealings with
the real resolver (`rt3_kit::profile` through its example) are tested on
made-up installations, and on the owner's roots where the variables name
them. Nothing boots: one test runs the driver with nothing findable to boot
with and proves it did not try."""

import contextlib
import hashlib
import io
import json
import os
import shutil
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


class WithTheStandIn(Base):
    """The launcher's own logic, with the resolver's answers supplied."""

    def setUp(self):
        super().setUp()
        stand_in = os.path.join(self.tmp, "stand-in.py")
        with open(stand_in, "w", encoding="utf-8") as f:
            f.write("VARIABLE = " + repr(VARIABLE) + "\n" + STAND_IN)
        self.stand_in = f"{sys.executable} {stand_in}"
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


class GameProcesses(unittest.TestCase):
    """How the driver tells whether the game is still running (#449). A
    process is named with the game's name through `prctl`, as Wine names it;
    nothing boots."""

    NAMED = ("import ctypes, sys, time\n"
             "ctypes.CDLL(None).prctl(15, sys.argv[1].encode())\n"
             "time.sleep(float(sys.argv[2]))\n")

    def test_a_running_process_of_the_game_s_name_is_the_game_and_an_ended_one_is_not(self):
        import drive
        running = subprocess.Popen([sys.executable, "-c", self.NAMED, "RT3.exe", "30"])
        mentions = subprocess.Popen([sys.executable, "-c", self.NAMED, "other", "30", "RT3.exe"])
        ended = subprocess.Popen([sys.executable, "-c", self.NAMED, "RT3.exe", "0"])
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


def state(pid):
    with open(f"/proc/{pid}/stat", "rb") as f:
        return f.read().rsplit(b")", 1)[1].split()[0]


if __name__ == "__main__":
    unittest.main()

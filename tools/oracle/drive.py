#!/usr/bin/env python3
"""RT3 oracle driver: launch the game with the working config from a single
ancestor, drive it, and dump memory at stages (ptrace_scope-safe).

Usage: python3 tools/oracle/drive.py <stage-file> [--profile PROFILE [--root ROOT] [--work DIR] [--allow-altered] [--plan-only]]
The stage file lists one action per line:
  wait <seconds>
  click <x> <y>          (virtual-desktop coordinates)
  key <keysym>           (xdotool key name, e.g. Return, Escape, Down)
  type <text>
  shot <tag>             (screenshot to /tmp/opencode/shot-<tag>.xwd)
  dump <tag>             (memory dump to /tmp/opencode/mem-<tag>/)

Without --profile a run is what it always was: the game copy at C:/RT3 in the
owner's prefix, unqualified 1.05. With --profile the installation is
selected, validated and staged first (tools/oracle/profiles.py): that only
reads and copies, so it takes no lock; the boot below takes it as before.
--plan-only stops after the staging and prints the plan.
"""
import json, os, shutil, subprocess, sys, time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import capture_lock
import profiles

GAME = os.path.expanduser("~/tools/wine-rt3/drive_c/RT3")
PREFIX = os.path.expanduser("~/tools/wine-rt3")


def tool(variable, default, name):
    """A program the driver calls: the variable if set, else the owner's
    place for it, else whatever this machine's path offers."""
    if os.environ.get(variable):
        return os.environ[variable]
    if os.path.isfile(default):
        return default
    return shutil.which(name)


XD = tool("XDOTOOL", os.path.expanduser("~/tools/xdotool/bin/xdotool"), "xdotool")
XWD = tool("XWD", os.path.expanduser("~/tools/xwd-pkg/usr/bin/xwd"), "xwd")
OUT = "/tmp/opencode"

ENV = dict(
    os.environ,
    WINEPREFIX=PREFIX,
    WINEDEBUG="err+all",
    # DXVK's d3d8 and d3d9 in place of Wine's, which passes the game's D3D8.1
    # check, and the intro film disabled. A host without DXVK names its own
    # list in RT3_DLL_OVERRIDES, for instance "binkw32=".
    WINEDLLOVERRIDES=os.environ.get("RT3_DLL_OVERRIDES", "d3d8=n,d3d9=n,binkw32="),
    DISPLAY=":99",
)

def ensure_display():
    if not os.path.exists("/tmp/.X11-unix/X99"):
        subprocess.Popen(["Xvfb", ":99", "-screen", "0", "1280x1024x24", "+extension", "GLX",
                          "+render", "-dpi", "96"],
                         stdout=open(f"{OUT}/xvfb.log", "wb"), stderr=subprocess.STDOUT)
        time.sleep(2)

def game_pids():
    """The game's processes: those whose process name is RT3.exe and that
    are running. A Wine process takes the name of its program, so does
    nothing else, whereas a command line can mention it. A process that has
    ended keeps its name until it is reaped, and this driver, a subreaper,
    may inherit it: such a one is not the game running any more."""
    pids = []
    for entry in os.listdir("/proc"):
        if not entry.isdigit():
            continue
        try:
            with open(f"/proc/{entry}/comm", "rb") as f:
                if f.read().strip() != b"RT3.exe":
                    continue
            with open(f"/proc/{entry}/stat", "rb") as f:
                # after the name in parentheses: state is the first field
                state = f.read().rsplit(b")", 1)[1].split()[0]
        except OSError:
            continue          # gone meanwhile
        if state != b"Z":
            pids.append(int(entry))
    return sorted(pids)


def become_subreaper():
    """PR_SET_CHILD_SUBREAPER=36: orphans in the launched game tree reparent
    to this process (not to an outer subreaper), so this driver stays a real
    ancestor of RT3.exe and Yama (ptrace_scope=1) allows /proc/pid/mem reads
    (the game is ELF32, so the earlier x86_64 LD_PRELOAD workaround could
    never load into it)."""
    import ctypes
    libc = ctypes.CDLL(None, use_errno=True)
    if libc.prctl(36, 1, 0, 0, 0) != 0:
        raise OSError(ctypes.get_errno(), "prctl(PR_SET_CHILD_SUBREAPER)")


def dump(tag):
    for pid in game_pids():
        dest = f"{OUT}/mem-{tag}"
        os.makedirs(dest, exist_ok=True)
        n = 0
        with open(f"/proc/{pid}/maps") as f:
            for line in f:
                parts = line.split()
                rng, perms = parts[0], parts[1]
                if "rw" not in perms:
                    continue
                lo, hi = (int(x, 16) for x in rng.split("-"))
                mb = (hi - lo) / 1048576
                name = parts[5] if len(parts) > 5 else "anon"
                if mb >= 3 and name == "anon":
                    try:
                        with open(f"/proc/{pid}/mem", "rb", buffering=0) as mem:
                            mem.seek(lo)
                            data = mem.read(hi - lo)
                        with open(f"{dest}/{rng.replace('-', '_')}.bin", "wb") as o:
                            o.write(data)
                        n += 1
                    except OSError:
                        pass
        print(f"dump[{tag}] pid {pid}: {n} regions -> {dest}", flush=True)

def main():
    # A profile selects, validates and stages its installation before any
    # boot (tools/oracle/profiles.py); it refuses, with the reason, what it
    # cannot select, and never falls back to another profile. Without one the
    # run is the unqualified 1.05 route, as it was.
    global GAME, PREFIX, OUT
    plan = profiles.prepare(sys.argv[1:])
    wine = "wine"
    stage_file = sys.argv[1]
    if plan is not None:
        GAME, PREFIX, OUT = (plan["_work"][name] for name in ("game", "prefix", "out"))
        ENV["WINEPREFIX"] = PREFIX
        wine = plan["wine"] or wine
        stage_file = plan["_stage"]
        if plan["plan_only"]:
            print(json.dumps({k: v for k, v in plan.items() if not k.startswith("_")},
                             indent=1, sort_keys=True))
            # Where the copy lies is this machine's business: said apart from the plan.
            print(f"work directory: {plan['_work_base']}", file=sys.stderr)
            return
    # Coordination protocol: hold the capture lock for the whole run, from
    # display boot until the game exits (see capture_lock.py).
    lock = capture_lock.acquire()
    become_subreaper()
    ensure_display()
    child = subprocess.Popen(
        [wine, "explorer", "/desktop=RT3,1024x768", "RT3.exe"],
        cwd=GAME, env=ENV,
        stdout=open(f"{OUT}/rt3-oracle.log", "wb"), stderr=subprocess.STDOUT,
    )
    print(f"launched ancestor pid {child.pid}", flush=True)
    try:
        run_actions(open(stage_file).read().splitlines(), lock=lock)
    finally:
        if plan is not None:
            profiles.finish(plan, child.poll())


def take_shot(path):
    """Captures the game window when findable, else the root (the game
    window id changes per run and root misses the game's content). Without
    a capture tool on this machine nothing is shot, and that is said."""
    if XWD is None:
        print(f"shot skipped: no xwd here (set XWD, or put it on the path) for {path}", flush=True)
        return
    try:
        wid = subprocess.run([XD, "search", "--name", "Railroad"],
                             env=ENV, capture_output=True, text=True).stdout.split()[0]
        subprocess.run([XWD, "-id", wid, "-out", path], env=ENV)
        return
    except Exception:
        pass
    subprocess.run([XWD, "-root", "-out", path], env=ENV)


def run_actions(lines, lock=None):
    for line in lines:
        line = line.strip()
        if not line or line.startswith("#"):
            continue
        cmd, *args = line.split()
        if cmd == "wait":
            time.sleep(float(args[0]))
            print(f"waited {args[0]}s; pids={game_pids()}", flush=True)
        elif cmd == "click":
            subprocess.run([XD, "mousemove", args[0], args[1], "click", "1"], env=ENV)
            print(f"click {args}", flush=True)
            time.sleep(1.5)
        elif cmd == "key":
            subprocess.run([XD, "key", "--clearmodifiers", args[0]], env=ENV)
            print(f"key {args}", flush=True)
            time.sleep(1.5)
        elif cmd == "type":
            subprocess.run([XD, "type", "--", " ".join(args)], env=ENV)
            time.sleep(1.0)
        elif cmd == "shot":
            take_shot(f"{OUT}/shot-{args[0]}.xwd")
            print(f"shot {args[0]}", flush=True)
        elif cmd == "dump":
            dump(args[0])
        else:
            print(f"unknown stage action: {line}", flush=True)
    print("stages complete; holding capture; remote control in", f"{OUT}/rt3-rc/", flush=True)
    if lock is not None:
        rc_hold(lock, game_pids)


def rc_hold(lock, pids_of, poll_seconds=2):
    """Holds the capture (and lock) until the game exits, executing remote
    control command files placed in /tmp/opencode/rt3-rc/ (stage grammar;
    this process is the memory-dump-capable ancestor of the game)."""
    import time as _t
    rc_dir = f"{OUT}/rt3-rc"
    os.makedirs(rc_dir, exist_ok=True)
    while True:
        for name in sorted(os.listdir(rc_dir)):
            path = os.path.join(rc_dir, name)
            try:
                lines = open(path).read().splitlines()
            except OSError:
                continue
            os.unlink(path)
            print(f"rc {name}: {lines}", flush=True)
            run_actions(lines)
        if not pids_of():
            print("game exited; capture complete", flush=True)
            return
        _t.sleep(poll_seconds)

if __name__ == "__main__":
    main()

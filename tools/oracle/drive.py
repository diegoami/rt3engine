#!/usr/bin/env python3
"""RT3 oracle driver: launch the game with the working config from a single
ancestor, drive it, and dump memory at stages (ptrace_scope-safe).

Usage: python3 tools/oracle/drive.py <stage-file> [--profile PROFILE [--root ROOT] [--work DIR] [--allow-altered] [--plan-only]]
The stage file lists one action per line:
  wait <seconds>
  click <x> <y>          (virtual-desktop coordinates)
  dblclick <x> <y>        (a list entry opens only so)
  press <x> <y>           (a click held for a moment: Save needs one)
  hold <x> <y>           (the pointer rests there first, then a click held for a moment: what is
                         placed on the map follows the pointer, and a click that comes with it is lost)
  drag <x> <y> <x> <y>...
                         (pressed at the first point, by way of the others, let go at the last: track)
  settle [seconds]       (until the picture shows something and stands still: a menu)
  waitfor <x> <y> <rrggbb> [seconds]
                         (until that point of the window shows that colour: what is
                         about to be clicked is on the screen)
  waitnot <x> <y> <rrggbb> [seconds]
                         (until that point shows something else, at two looks in a row)
  key <keysym>           (xdotool key name, e.g. Return, Escape, Down)
  holdkey <seconds> <keysym>...
                         (keys held down together for so long: the camera to the end of its zoom)
  type <text>
  waitfile <seconds> <path>
                         (until the file under the game's folder exists, holds something
                         and has stopped changing: a save)
  keep <path> <tag>      (the file under the game's folder is moved to the run's saves as <tag>)
  speed <n>              (the game's speed, 0 paused to 5, set with its own keys and read back)
  waitdate <YYYY-MM-DD> [seconds]
                         (until the game's own clock has reached that day)
  watch <tag> <YYYY-MM-DD> [seconds [seconds after]]
                         (until that day every change of the clock, the random state and the
                         money of the company and the player that config/watch.json names, as
                         fast as they can be read, to watch-<tag>.json among the run's saves)
  cells <tag> <YYYY-MM-DD> [seconds]
                         (until that day which cells of the freight grid changed in each
                         quarter of a day, to cells-<tag>.json there)
  observe <tag>          (the game's date, speed and random state, into the run log)
  shot <tag>             (screenshot to /tmp/opencode/shot-<tag>.xwd)
  dump <tag>             (memory dump to /tmp/opencode/mem-<tag>/)
  end                    (the game this run launched is stopped; the run is over)

`settle`, `waitfor`, `waitnot`, `waitfile` and `waitdate` wait for a condition and never
for this machine's clock; `waitdate`, `speed` and `observe` read the game's
memory and never write to it.
One that does not come true within its limit is said and ends a stage file's
run (the driver exits with 3 and keeps the screen as shot-failed.xwd); in a
remote file the rest of that file is not run, and the run is held on.

Without --profile a run is what it always was: the game copy at C:/RT3 in the
owner's prefix, unqualified 1.05. With --profile the installation is
selected, validated and staged first (tools/oracle/profiles.py): that only
reads and copies, so it takes no lock; the boot below takes it as before.
--plan-only stops after the staging and prints the plan.
"""
import collections, hashlib, json, os, shutil, signal, socket, struct, subprocess, sys, time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import capture_lock
import profiles
import save_state
import watch

GAME = os.path.expanduser("~/tools/wine-rt3/drive_c/RT3")
PREFIX = os.path.expanduser("~/tools/wine-rt3")
# What a run launched — its launcher process, and the Wine it was launched
# with — once it has: what `end` stops.
LAUNCHED = None


def tool(variable, default, name):
    """A program the driver calls: the variable if set, else the owner's
    place for it, else whatever this machine's path offers."""
    if os.environ.get(variable):
        return os.environ[variable]
    if os.path.isfile(default):
        return default
    return shutil.which(name)


XD = tool("XDOTOOL", os.path.expanduser("~/tools/xdotool/bin/xdotool"), "xdotool")
# The prefix's server as a program of its own, where this machine has one.
WINESERVER = tool("WINESERVER", os.path.expanduser("~/tools/bin/wineserver"), "wineserver")
XWD = tool("XWD", os.path.expanduser("~/tools/xwd-pkg/usr/bin/xwd"), "xwd")
OUT = "/tmp/opencode"
# Where `keep` puts a save: a profile's own folder, else beside the captures.
SAVES = None
# A profile's configuration folder, where `watch` finds whom to watch.
CONFIG = None
os.makedirs(OUT, exist_ok=True)

# Variables of a cloud session that keep the game from starting, whatever
# their value (each measured in a cloud container, 2026-12-24; found by
# bisecting the session's 200 variables). Wine hands Unix variables on to
# Windows, whose names have no case.
UNFIT = {
    # Ubuntu's Wine 9.0 aborts at its start.
    "tmpdir",
    # Windows then leaves the working directory out where it looks for a
    # program named without a path — and `RT3.exe` is launched so: the desktop
    # comes up, and no game.
    "nodefaultcurrentdirectoryinexepath",
}


def make_fit(env):
    """Takes the unfit variables out of an environment, and returns their names."""
    names = sorted(name for name in env if name.lower() in UNFIT)
    for name in names:
        del env[name]
    return names


make_fit(os.environ)

def dll_overrides(own_prefix, env=os.environ):
    """Wine's override list: `RT3_DLL_OVERRIDES` where it is set, empty
    included. Else, in the owner's prefix, DXVK's d3d8 and d3d9 in place of
    Wine's, which passes the game's D3D8.1 check, and the film library left
    out; a prefix that a profile's run made has no DXVK, and there that list
    keeps the game from loading: none."""
    return env.get("RT3_DLL_OVERRIDES", "" if own_prefix else "d3d8=n,d3d9=n,binkw32=")


ENV = dict(
    os.environ,
    WINEPREFIX=PREFIX,
    # errors only; `RT3_WINEDEBUG` raises it for a traced run (+file, +snoop…)
    WINEDEBUG=os.environ.get("RT3_WINEDEBUG", "err+all"),
    WINEDLLOVERRIDES=dll_overrides(own_prefix=False),
    DISPLAY=":99",
)

def display_answers(path="/tmp/.X11-unix/X99"):
    """Whether a server listens there. Its file alone says nothing: it stays when the
    machine is started again without the server."""
    with socket.socket(socket.AF_UNIX) as end:
        try:
            end.connect(path)
        except OSError:
            return False
    return True


def ensure_display(limit=20):
    """The virtual display, started where none answers. It clears away what a dead one left."""
    if display_answers():
        return
    with open(f"{OUT}/xvfb.log", "wb") as log:
        server = subprocess.Popen(["Xvfb", ":99", "-screen", "0", "1280x1024x24", "+extension", "GLX",
                                   "+render", "-dpi", "96"], stdout=log, stderr=subprocess.STDOUT)
    end = time.monotonic() + limit
    while not display_answers():
        if server.poll() is not None or time.monotonic() > end:
            raise SystemExit(f"no display :99: see {OUT}/xvfb.log")
        time.sleep(0.2)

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


# Where the original keeps its running scenario, by the executable's digest:
# the address of the pointer to it, and that of the random state. Read off the
# image (docs/evidence/original-baseline-v1.md). The offsets in the scenario
# are the calendar's (gmp-format-v1.md, *Scenario calendar*) and the speed's.
CLOCKS = {
    "accb099b0d8ebac8b50c539a5cc91a863bc9ae399ae70da382ff1c22301e38a2": (0x6cec78, 0x62431c),
    # The community 1.06 image: the same places, and the routines that step the
    # generator, set the minutes and set the speed are byte for byte the same.
    "1993c46deaac37f568535214ed4016bb9372d050fdee95a2f8a87164b8a7f1b6": (0x6cec78, 0x62431c),
}
MINUTES_AT, SPEED_AT = 0x15, 0x19
# What `observe` saw, in order: the run log's `observations`.
OBSERVED = []


def clock_addresses(folder):
    """The addresses for the program in a game folder, or None when none are
    recorded for it: nothing is read at an address meant for another build."""
    try:
        with open(os.path.join(folder, "RT3.exe"), "rb") as f:
            return CLOCKS.get(hashlib.sha256(f.read()).hexdigest())
    except OSError:
        return None


def game_state(pid, addresses):
    """The running game's minute counter, speed and random state, read from
    its memory; None when it cannot be read, as while no scenario runs: the
    pointer is null then, and nothing is mapped there."""
    scenario, random = addresses
    try:
        with open(f"/proc/{pid}/mem", "rb", buffering=0) as memory:
            def word(address):
                memory.seek(address)
                return struct.unpack("<I", memory.read(4))[0]
            base = word(scenario)
            return {"minutes": word(base + MINUTES_AT), "speed": word(base + SPEED_AT),
                    "random": word(random)}
    except (OSError, struct.error, ValueError):
        return None


def running_state(must=True):
    """The state of the one game this run launched; raises `Failed` when it
    cannot be had, so that nothing goes on without it. With `must` false a
    game without a scenario is None: one is still being loaded."""
    addresses = clock_addresses(GAME)
    if addresses is None:
        raise Failed("the clock of this executable is not recorded: its memory is not read")
    pids = game_pids()
    if len(pids) != 1:
        raise Failed(f"{len(pids)} games are running, not one")
    state = game_state(pids[0], addresses)
    if state is None and must:
        raise Failed("the game's clock could not be read: no scenario runs")
    return state


def keep(name, tag):
    """Moves a file the game wrote from the game's folder to the run's saves,
    as `<tag>` with its ending, so that the next of that name is a new one.
    Never over a file that is there."""
    source = os.path.join(GAME, name)
    target = os.path.join(SAVES or OUT, tag + os.path.splitext(name)[1])
    if os.path.exists(target):
        raise Failed(f"keep: {os.path.basename(target)} is already there")
    try:
        shutil.move(source, target)
    except OSError as exc:
        raise Failed(f"keep: {name} could not be moved ({exc.strerror})") from exc
    return target


# The pointer to the map object, whose freight grid begins at its +0x2129,
# +0x2145 across and +0x2149 down (freight-movement-v1.md), and the table of turns.
MAP_AT, GRID_AT, ACROSS_AT, DOWN_AT, TURNS_AT = 0x62c120, 0x2129, 0x2145, 0x2149, 0x62c150


def watching(kind, tag, date, limit, after=0):
    """`watch` and `cells`: what is seen until a date, written among the run's
    saves. Returns its number of entries."""
    running_state()                     # one game, a recorded executable, a scenario
    pid, (scenario, random) = game_pids()[0], clock_addresses(GAME)
    until = save_state.minutes_of(*(int(part) for part in date.split("-")))
    with open(f"/proc/{pid}/mem", "rb", buffering=0) as memory:
        def word(address):
            memory.seek(address)
            return struct.unpack("<I", memory.read(4))[0]
        clock = word(scenario) + MINUTES_AT
        if kind == "watch":
            with open(os.path.join(CONFIG or "", "watch.json"), encoding="utf-8") as f:
                whom = json.load(f)
            found = watch.find_records(memory, watch.regions(pid), whom["company"], whom["player"])
            if [len(places) for places in found.values()] != [1, 1]:
                raise Failed(f"watch: not one record each: { {name: len(places) for name, places in found.items()} }")
            places = [(name, found["company"][0] + at) for name, at in watch.COMPANY.items()]
            places += [(name, found["player"][0] + at) for name, at in watch.PLAYER.items()]
            seen = watch.watch(memory, clock, random, places, until, limit, after)
        else:
            grid = word(MAP_AT)
            cells = word(grid + ACROSS_AT) * word(grid + DOWN_AT)
            quarters = watch.watch_cells(memory, clock, word(grid + GRID_AT), cells, until, limit)
            memory.seek(TURNS_AT)
            seen = quarters and {"cells": cells, "turns": list(memory.read(256)), "quarters": quarters}
    if not seen:
        raise Failed(f"{kind}: the game did not reach {date} within {limit:g}s")
    with open(os.path.join(SAVES or OUT, f"{kind}-{tag}.json"), "w", encoding="utf-8") as f:
        json.dump(seen, f)
    return len(seen["entries" if kind == "watch" else "quarters"])


def waitdate(date, limit, gap=0.02):
    """Waits until the game's clock has reached a date; until a scenario is
    there it has none. Returns the state that showed it, None at the limit."""
    target = save_state.minutes_of(*(int(part) for part in date.split("-")))
    start = time.time()
    while True:
        state = running_state(must=False)
        if state is not None and state["minutes"] >= target:
            return state
        if time.time() - start >= limit:
            return None
        time.sleep(gap)


def set_speed(speed, limit=15):
    """Brings the game to a speed with its own keys — Pause, + and - — one
    press at a time, each waited for. The + is pressed as the plain key it is
    on (`=`): sent with its Shift the game does not take it. Returns the
    state, None at the limit."""
    start = time.time()
    while True:
        state = running_state()
        now = state["speed"]
        if now == speed:
            return state
        if time.time() - start >= limit:
            return None
        key = "Pause" if speed == 0 or now == 0 else "equal" if now < speed else "minus"
        subprocess.run([XD, "key", "--clearmodifiers", key], env=ENV)
        wait_until(lambda: running_state()["speed"] != now, 2, 0.02)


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
    global GAME, PREFIX, OUT, SAVES, CONFIG
    plan = profiles.prepare(sys.argv[1:])
    wine = "wine"
    stage_file = sys.argv[1]
    if plan is not None:
        GAME, PREFIX, OUT, SAVES, CONFIG = (
            plan["_work"][name] for name in ("game", "prefix", "out", "saves", "config"))
        ENV.update(WINEPREFIX=PREFIX, WINEDLLOVERRIDES=dll_overrides(own_prefix=True))
        wine = plan["wine"] or wine
        stage_file = plan["_stage"]
        if plan["plan_only"]:
            print(json.dumps({k: v for k, v in plan.items() if not k.startswith("_")},
                             indent=1, sort_keys=True))
            # Where the copy lies is this machine's business: said apart from the plan.
            print(f"work directory: {plan['_work_base']}", file=sys.stderr)
            return
        if not profiles.sound_on():
            # A research run is silent: the music and the films are not measured.
            print(f"audio: {profiles.silence(PREFIX, wine)}", flush=True)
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
    raise SystemExit(conduct(open(stage_file).read().splitlines(), plan, child, wine, lock))


def conduct(lines, plan, child, wine, lock=None):
    """What happens after the launch: the stages, then the hold for remote
    control — or `end`, which stops the game. A condition that does not come
    true ends the run, with the game stopped and the screen kept. Returns
    the driver's exit status; the run log is written where there is a plan.
    The capture lock is held for as long as the game is up."""
    global LAUNCHED
    LAUNCHED = (child, wine)
    stopped, failed = False, None
    try:
        if run_actions(lines):
            stopped = True                  # `end`: the game is stopped already
        else:
            print("stages complete; holding capture; remote control in", f"{OUT}/rt3-rc/", flush=True)
            stopped = rc_hold(lock, game_pids)
    except Failed as not_met:
        failed = str(not_met)
        print(f"failed: {failed}", flush=True)
        take_shot(f"{OUT}/shot-failed.xwd")
        print(f"the screen as it was: shot-failed.xwd; {stop_game()}", flush=True)
        stopped = True
    finally:
        if plan is not None:
            profiles.finish(plan, child.poll(), stopped, failed, OBSERVED)
    return 3 if failed is not None else 0


def wait_until(condition, limit, gap=0.2):
    """True as soon as `condition()` holds; false when it still does not
    when the limit is reached."""
    start = time.time()
    while not condition():
        if time.time() - start >= limit:
            return False
        time.sleep(gap)
    return True


def descended_from(pid, ancestor):
    """Whether a process is of a run's tree: whether its line of parents
    leads to the driver that launched it. The driver is a subreaper, so a
    process orphaned on the way is adopted by it and still counts."""
    while pid > 1:
        try:
            with open(f"/proc/{pid}/stat", "rb") as f:
                # after the name in parentheses: the state, then the parent
                parent = int(f.read().rsplit(b")", 1)[1].split()[1])
        except (OSError, ValueError, IndexError):
            return False             # gone meanwhile
        if parent == ancestor:
            return True
        pid = parent
    return False


def stop_game(grace=10):
    """Ends the game this run launched, and says what became of it. The
    game's processes are asked to stop and, should they not within `grace`
    seconds, made to; then the prefix's server is told to end, which takes
    the desktop with it. Only the processes of this run's own tree are
    touched: a game started by hand beside the run is not this run's."""
    child, wine = LAUNCHED
    mine = lambda: [pid for pid in game_pids() if descended_from(pid, os.getpid())]
    for number in (signal.SIGTERM, signal.SIGKILL):
        for pid in mine():
            try:
                os.kill(pid, number)
            except OSError:
                pass                        # gone meanwhile
        if wait_until(lambda: not mine(), grace):
            break
    # Ubuntu's Wine 9.0 takes `wine wineserver` for a Windows program and finds
    # none; the owner's WSL host has no `wineserver` on its path, and there it
    # works (both measured 2026-12-24).
    server = [WINESERVER] if WINESERVER else [wine, "wineserver"]
    try:
        subprocess.run([*server, "-k"], env=ENV, capture_output=True, timeout=30)
    except (OSError, subprocess.TimeoutExpired) as exc:
        print(f"the prefix's server could not be told to end ({exc})", flush=True)
    try:
        child.wait(timeout=30)
    except subprocess.TimeoutExpired:
        child.kill()
        child.wait()
    left = mine()
    if left:
        print(f"still running after all that: {left}", flush=True)
    return f"the launcher exited with {child.returncode}"


def frame():
    """The game window's pixels as they are now, or None when they cannot be had."""
    try:
        wid = subprocess.run([XD, "search", "--name", "Railroad"],
                             env=ENV, capture_output=True, text=True).stdout.split()[0]
        path = f"{OUT}/.settle.xwd"
        subprocess.run([XWD, "-silent", "-id", wid, "-out", path], env=ENV, capture_output=True, check=True)
        with open(path, "rb") as f:
            return f.read()
    except Exception:
        return None


def raster(capture):
    """Where an XWD capture's pixels are — its width, height, bytes a pixel,
    bytes a line and the offset of the first pixel — or None if it is not
    one that can be read. The first word is the length of the fixed header
    and the window's name together; a colour map of so many entries of 12
    bytes follows it, as its words say; the pixels start after it."""
    try:
        header = struct.unpack_from(">I", capture, 0)[0]
        width, height = struct.unpack_from(">II", capture, 16)
        bypp = struct.unpack_from(">I", capture, 44)[0] // 8
        stride = struct.unpack_from(">I", capture, 48)[0]
        colours = struct.unpack_from(">I", capture, 76)[0]
    except (struct.error, IndexError, TypeError):
        return None
    if width == 0 or height == 0 or bypp == 0 or stride < width * bypp:
        return None
    start = header + colours * 12
    if len(capture) < start + (height - 1) * stride + width * bypp:
        return None
    return width, height, bypp, stride, start


def blank(capture):
    """Whether a frame holds next to nothing: one colour over 99.9 % of it.
    A black screen is not all zero bytes — each pixel keeps its pad byte —
    so the pixels are counted, not the bytes."""
    where = raster(capture)
    if where is None:
        return True
    width, height, bypp, stride, start = where
    common = collections.Counter(
        capture[start + y * stride + x * bypp: start + y * stride + (x + 1) * bypp]
        for y in range(height) for x in range(width)).most_common(1)
    return common[0][1] >= 0.999 * width * height


def mean_colour(capture, x, y, size=7):
    """The mean colour of the size × size pixels around a point of the
    window, as red, green and blue from 0 to 255; None without a frame.
    An XWD capture stores a pixel as blue, green, red and a pad byte."""
    where = raster(capture)
    if where is None:
        return None
    width, height, bypp, stride, start = where
    corner = x - size // 2, y - size // 2
    if min(corner) < 0 or corner[0] + size > width or corner[1] + size > height:
        return None
    total = [0, 0, 0]
    for row in range(corner[1], corner[1] + size):
        first = start + row * stride + corner[0] * bypp
        line = capture[first:first + size * bypp]
        for channel in range(3):            # stored blue first: red is asked first
            total[channel] += sum(line[2 - channel::bypp])
    return tuple(amount / (size * size) for amount in total)


def settle(limit, gap=1.0):
    """Waits until a picture that shows something stops moving. A menu or a
    dialog still animating in takes a click elsewhere than where it will
    settle, and how long it takes depends on the machine: a number of seconds
    cannot be waited. A still menu does not change at all between two frames;
    a map always does. A black frame — a film that shows nothing, a window
    not yet drawn — never counts however still it is. True when a picture
    stood still, false at the limit."""
    start = time.time()
    previous = frame()
    while time.time() - start < limit:
        time.sleep(gap)
        current = frame()
        if (current is not None and current == previous and not blank(current)
                and not blank(previous)):
            return True
        previous = current
    return False


def waitfor(x, y, colour, limit, tolerance=16, gap=1.0):
    """Waits until the pixels around a point of the window show a colour:
    the evidence that what is about to be clicked is on the screen. The
    colour is a mean over a few pixels, not one pixel: the game's panels are
    textured, and a point a pixel or two off is the same place. Over the map
    no whole picture ever stands still, so this is how a dialog there is
    waited for. True when the colour came, false at the limit."""
    start = time.time()
    while True:
        seen = mean_colour(frame(), x, y)
        if seen is not None and all(abs(have - want) <= tolerance for have, want in zip(seen, colour)):
            return True
        if time.time() - start >= limit:
            return False
        time.sleep(gap)


def waitnot(x, y, colour, limit, tolerance=16, gap=0.5):
    """Waits until a point no longer shows a colour: something, whatever it is,
    stands there now. It has to be so at two looks in a row, since one frame in a
    dozen is garbled. No picture is no evidence."""
    start, gone = time.time(), 0
    while True:
        seen = mean_colour(frame(), x, y)
        other = seen is not None and any(abs(have - want) > tolerance for have, want in zip(seen, colour))
        gone = gone + 1 if other else 0
        if gone == 2:
            return True
        if time.time() - start >= limit:
            return False
        time.sleep(gap)


def waitfile(path, limit, still=3.0, gap=0.5):
    """Waits until a file exists, holds something and has stopped changing
    — a save, which the game writes in one go, but not at a moment that can
    be timed from here. Returns its size once it stands still, None at the
    limit."""
    start = time.time()
    previous, changed = None, start
    while True:
        try:
            status = os.stat(path)
            now = (status.st_size, status.st_mtime_ns) if status.st_size else None
        except OSError:
            now = None
        if now != previous:
            previous, changed = now, time.time()
        if now is not None and time.time() - changed >= still:
            return now[0]
        if time.time() - start >= limit:
            return None
        time.sleep(gap)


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


class Failed(Exception):
    """A condition that did not come true within its limit, or a line that
    could not be understood; the message says which. In a stage file it ends
    the run; in a remote file, the rest of that file."""


def run_actions(lines):
    """Runs the lines of a stage file or of a remote file. True when `end`
    was among them: the game is stopped and the run is over. Raises `Failed`
    for a condition that did not come true."""
    for line in lines:
        line = line.strip()
        if not line or line.startswith("#"):
            continue
        cmd, *args = line.split()
        try:
            if cmd == "wait":
                time.sleep(float(args[0]))
                print(f"waited {args[0]}s; pids={game_pids()}", flush=True)
            elif cmd == "click":
                subprocess.run([XD, "mousemove", args[0], args[1], "click", "1"], env=ENV)
                print(f"click {args}", flush=True)
                time.sleep(1.5)
            elif cmd == "settle":
                limit = float(args[0]) if args else 30
                started = time.time()
                if not settle(limit):
                    raise Failed(f"settle: the picture did not stand still within {limit:g}s")
                print(f"settled after {time.time() - started:.0f}s", flush=True)
            elif cmd in ("waitfor", "waitnot"):
                x, y = int(args[0]), int(args[1])
                colour = bytes.fromhex(args[2])
                limit = float(args[3]) if len(args) > 3 else 30
                shown = f"#{args[2].lower()}"
                if cmd == "waitfor" and not waitfor(x, y, colour, limit):
                    raise Failed(f"waitfor: ({x}, {y}) did not show {shown} within {limit:g}s")
                if cmd == "waitnot" and not waitnot(x, y, colour, limit):
                    raise Failed(f"waitnot: ({x}, {y}) went on showing {shown} for {limit:g}s")
                print(f"({x}, {y}) {'shows' if cmd == 'waitfor' else 'no longer shows'} {shown}", flush=True)
            elif cmd == "dblclick":
                subprocess.run([XD, "mousemove", args[0], args[1], "click", "--repeat", "2",
                                "--delay", "120", "1"], env=ENV)
                print(f"double click {args}", flush=True)
                time.sleep(1.5)
            elif cmd == "press":
                # Held for a few frames: an instant click leaves some buttons cold.
                subprocess.run([XD, "mousemove", args[0], args[1], "mousedown", "1"], env=ENV)
                time.sleep(0.6)
                subprocess.run([XD, "mouseup", "1"], env=ENV)
                print(f"press {args}", flush=True)
                time.sleep(1.5)
            elif cmd in ("hold", "drag"):
                points = [int(word) for word in args]
                if len(points) % 2 or len(points) < (2 if cmd == "hold" else 4) or (cmd == "hold" and len(points) > 2):
                    raise ValueError("points are pairs")
                points = [(str(x), str(y)) for x, y in zip(points[::2], points[1::2])]
                subprocess.run([XD, "mousemove", *points[0]], env=ENV)
                time.sleep(0.8)
                subprocess.run([XD, "mousedown", "1"], env=ENV)
                time.sleep(0.4)
                for point in points[1:]:
                    subprocess.run([XD, "mousemove", *point], env=ENV)
                    time.sleep(0.5)
                if cmd == "drag":
                    time.sleep(1.0)             # the line is worked out while the button is down
                subprocess.run([XD, "mouseup", "1"], env=ENV)
                print(f"{cmd} {args}", flush=True)
                time.sleep(1.5)
            elif cmd == "key":
                subprocess.run([XD, "key", "--clearmodifiers", args[0]], env=ENV)
                print(f"key {args}", flush=True)
                time.sleep(1.5)
            elif cmd == "holdkey":
                if len(args) < 2:
                    raise ValueError("seconds and at least one key")
                held = float(args[0])
                for name in args[1:]:
                    subprocess.run([XD, "keydown", name], env=ENV)
                time.sleep(held)
                for name in reversed(args[1:]):
                    subprocess.run([XD, "keyup", name], env=ENV)
                print(f"holdkey {args}", flush=True)
                time.sleep(1.5)
            elif cmd == "type":
                subprocess.run([XD, "type", "--", " ".join(args)], env=ENV)
                time.sleep(1.0)
            elif cmd == "waitfile":
                name = " ".join(args[1:])
                size = waitfile(os.path.join(GAME, name), float(args[0]))
                if size is None:
                    raise Failed(f"waitfile: {name} was not written and still within {args[0]}s")
                print(f"{name}: {size} bytes, and still", flush=True)
            elif cmd == "speed":
                state = set_speed(int(args[0]))
                if state is None:
                    raise Failed(f"speed: the game did not go to speed {args[0]}")
                print(f"speed {args[0]} at {save_state.date_of(state['minutes'])}", flush=True)
            elif cmd == "waitdate":
                limit = float(args[1]) if len(args) > 1 else 120
                state = waitdate(args[0], limit)
                if state is None:
                    now = running_state(must=False)
                    raise Failed(f"waitdate: the game did not reach {args[0]} within {limit:g}s; "
                                 + (f"it is {save_state.date_of(now['minutes'])}" if now else "no scenario runs"))
                print(f"{args[0]} reached: {save_state.date_of(state['minutes'])}", flush=True)
            elif cmd in ("watch", "cells"):
                count = watching(cmd, args[0], args[1], float(args[2]) if len(args) > 2 else 300,
                                 float(args[3]) if len(args) > 3 else 0)
                print(f"{cmd} {args[0]}: {count} entries until {args[1]}", flush=True)
            elif cmd == "keep":
                tag = args[-1]
                keep(" ".join(args[:-1]), tag)
                print(f"kept {tag}", flush=True)
            elif cmd == "observe":
                state = {"tag": args[0], **running_state()}
                OBSERVED.append({**state, "date": save_state.date_of(state["minutes"])})
                print(f"observed {OBSERVED[-1]}", flush=True)
            elif cmd == "shot":
                take_shot(f"{OUT}/shot-{args[0]}.xwd")
                print(f"shot {args[0]}", flush=True)
            elif cmd == "dump":
                dump(args[0])
            elif cmd == "end":
                print(f"end: {stop_game()}", flush=True)
                return True
            else:
                print(f"unknown stage action: {line}", flush=True)
        except (ValueError, IndexError) as exc:
            raise Failed(f"{line}: not understood ({exc})") from exc
    return False


def rc_hold(lock, pids_of, poll_seconds=2):
    """Holds the capture (and lock) until the game exits, executing remote
    control command files placed in /tmp/opencode/rt3-rc/ (stage grammar;
    this process is the memory-dump-capable ancestor of the game). True
    when a remote file said `end`: the game is stopped and the run is over."""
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
            try:
                if run_actions(lines):
                    return True
            except Failed as not_met:
                print(f"failed: {not_met}; the rest of {name} is not run", flush=True)
        if not pids_of():
            print("game exited; capture complete", flush=True)
            return False
        time.sleep(poll_seconds)

if __name__ == "__main__":
    main()

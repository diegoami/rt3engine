# Research runs by profile v1 (#449)

How a research run picks one installation, where it works, and what it
leaves behind. **Claim level: oracle reproducibility at boot, and one
controlled start saved by each profile's own program.** Each of the owner's
three installations was booted to its main menu under one condition; beyond
that, each started the British Isles scenario once and saved it at once.
Nothing was built, bought or ordered, and no save was loaded back here; one
was loaded back and left to run in [original-baseline-v1.md](original-baseline-v1.md) (#437).

## Selecting

Which profiles there are, where a root is, and whether its content is what was
recorded are **the resolver's to say** (`rt3_kit::profile`,
[profile-resolver-v1.md](profile-resolver-v1.md), asked through its example
with `--json`). The research launcher adds three things to that:

- **`RT3_HOME_105` stands for `RT3_HOME`** when it is set: the research
  tools' own name for the vanilla root, which the product does not read
  ([compatibility-profiles.md](../compatibility-profiles.md)). A community
  profile reads no other's variable.
- **An `altered` installation is refused.** The product admits a vanilla root
  whose content nobody recorded, so that edited and localised 1.05
  installations keep working; a research run takes its evidence from a
  recorded installation. `--allow-altered` runs on one anyway, and its log
  says `altered`.
- **A root found by what is not a variable is refused**: a remembered folder
  is the product's business. `--root` names one.

The first root that is named is the only one looked at, and a refusal is
final: nothing falls back to another profile or another variable.

| Asked | Refused with |
| --- | --- |
| `--profile community-106-full`, the core patch's root | `this installation is community-106. Choose community-106 for this run, or name a root of community-106-full` |
| `--profile community-106`, the full root | `this installation is community-106-full. Choose community-106-full …` |
| `--profile vanilla-105`, a community root | `this installation is community-106. Choose community-106 …` |
| a made-up root as `vanilla-105` | `an altered vanilla-105 installation (Data/CargoTypes, Data/BuildingTypes, Data/EngineTypes): recorded for no profile. A research run takes its evidence from a recorded installation; pass --allow-altered to run on it anyway, which its log then says` |
| `--profile vanilla-106` | `unknown profile "vanilla-106": the profiles are vanilla-105, community-106, community-106-full` |
| `--profile community-106` with `RT3_HOME_106` unset | `community-106: no installation root: pass --path or set RT3_HOME_106. No other profile's root is used instead` |
| `--root …` with no `--profile` | `--root, --allow-altered and --plan-only say which installation to use; give --profile too` |

Each was observed on the owner's roots on 2026-12-24, through
`tools/oracle/drive.py`; all exit with status 2 and name no path.

## Staging and the log

A selected installation is staged under `<work>/<profile>/`:

| Folder | What it is |
| --- | --- |
| `game/` | a real copy of what the game ships: every file its own, no hard link and no symlink. The user's saves, screenshots and logs, and this project's own programs, are left out by the audit's classes; the game's `Saved Games` and `Screenshots` are made |
| `wine/` | the profile's own Wine prefix |
| `config/`, `saves/`, `out/`, `runs/` | its configuration, its save fixtures, its traces and captures, its logs |

The copy is kept from one run to the next while it still resolves to the
selection's fingerprint and executable; otherwise it is made again. A copy
that does not so resolve is removed and refused. The default `<work>` is
`review-tmp/oracle/`; `--work` names another.

Every run writes `runs/<time>-<pid>.json`: the profile, the rules revision,
the content fingerprint, whether the content is `recorded` or `altered`, the
executable's digest, where the root came from (a variable's name or
`--path`), what was staged, the exit status, and whether the installation
still resolved the same **after** the run. No path is in it.

```sh
python3 tools/oracle/drive.py --profile vanilla-105 stage.txt                 # a run
python3 tools/oracle/drive.py --profile community-106 stage.txt --plan-only   # select and stage, boot nothing, print the plan
sh tools/oracle/launch.sh stage.txt --profile community-106-full              # the same through the capture-locked wrapper
```

Without `--profile` a run is what it always was: the game copy in the owner's
prefix, unqualified 1.05. The selection reads and copies before the capture
lock is taken; the boot takes it as before. `--plan-only` takes no lock.

## The three boots (2026-12-24, the WSL host)

| | `vanilla-105` | `community-106` | `community-106-full` |
| --- | --- | --- | --- |
| Content fingerprint | `77cbf4f10b802780…` | `0ffdf2eaa3fdb859…` | `32fbf6a57aabfdd3…` |
| `RT3.exe` | `accb099b…` | `1993c46d…` | `1993c46d…` |
| Rules | `1.05` | `community-1.06` | `community-1.06` |
| Root came from | `RT3_HOME_105` | `RT3_HOME_106` | `RT3_HOME_106_FULL` |
| Copy | kept, verified | kept, verified | kept, verified |
| Game running at 100 s | one process | one process | one process |
| Frame at 100 s | the main menu | the main menu | the main menu |
| Exit status, installation after | 0, unchanged | 0, unchanged | 0, unchanged |

Condition, the same for all three: Wine 10.0 in its WoW64 mode; the game's
own libraries and Wine's built-in Direct3D 8 on llvmpipe under Xvfb; **no
DLL override**; a fresh prefix of the profile's own; the stage `wait 100`,
`shot boot`; no key, no click; **the sound on** (the driver is silent since
the section below). Each run took about 110 s. The three logs
above are transcribed from `runs/` in the work directory, which is private.

**A bounded comparison of the frames.** The three captures are 800×600.
`community-106-full` and `community-106` are pixel-identical. `vanilla-105`
differs from them in **57 pixels, one connected region 7 wide and 10 high at
x 58–64, y 587–596**: the last digit of the version label the game draws at
the bottom left of its menu — it reads **Version 1.05** on the vanilla root
and **Version 1.06** on both community roots. Nothing else on the menu
differs: the title with *Coast to Coast*, the eight buttons, the line under
them. No executable holds that label as text (executable-identity-v1.md); the
game composes it when it runs.

The captures show the original's art and are not committed.

## One start saved through each profile's own program

`sh tools/oracle/save_start.sh <profile> <save-name>` makes one save of a
fresh British Isles start through the original: a new scenario on the default
map at the default difficulty, the briefing dismissed, the default company
Great Republic started with its $100K (and $1,000K from outside investors),
and the game saved at once — the status bar still reading January 1829 and
$1,100K. It is the driver on one stage file, so the three profiles get the
same clicks, under the same capture lock, staging and run log. The save is
written into the staged copy's `Saved Games`, never into the installation.
The script refuses to run over a save of the same name: an old file would
end the wait for the new one while the game asked whether to overwrite it.

**Nothing in it waits for the clock.** Each click waits for evidence that
what it clicks is on the screen:

| Waiting for | The evidence | Unlike the screen before by |
| --- | --- | --- |
| the main menu | `settle 240`: a picture that shows something and stands still | — |
| the briefing's OK | `waitfor 387 466 dbc063` | 178 |
| the *Start New Company* row | `waitfor 400 441 1e4d30` | 174 |
| the company dialog's OK | `waitfor 347 444 d5b85a` | 183 |
| the company started | `waitfor 415 452 285831` | 149 |
| the file menu's Save | `waitfor 433 147 d5bc5a` | 81 |
| the save dialog's name field | `waitfor 300 347 1f5634` | 79 |

`waitfor` compares the mean colour of the 7 × 7 pixels around a point of the
window (within 16 in a channel) with the colour named. The last column is
how far that colour is from the same point on every frame of the screen
before it. A condition that does not come true ends the run: the driver
stops the game, exits with 3 and keeps the screen as `shot-failed.xwd`; the
run log says `stopped_by_driver` and, under `failed`, which condition.

What was measured on the original to choose those ways, on this host on
2026-12-24 (51 frames of one run):

- A menu changes by **0 pixels** between frames once it is up.
- Over the map **15,000–21,000 pixels (3.2–4.4 %) change every second** in
  every state, with nothing built: no whole picture ever stands still there.
- The briefing was on screen 3 s after *Start*; each later dialog was whole
  1.5 s after its click; the save file was created empty at one moment and
  whole a quarter of a second later.
- One frame in twelve was garbled (font glyphs scattered over the screen)
  and the next was whole again: a capture can catch such a frame, and a
  click is not misdirected by one.

| | `vanilla-105` | `community-106` | `community-106-full` |
| --- | --- | --- | --- |
| Menu still after | 172 s | 172 s | 172 s |
| Save | `rt3c-bi-1829-105.gms` | `rt3c-bi-1829-106.gms` | `rt3c-bi-1829-106-full.gms` |
| Bytes | 10,295,491 | 10,296,767 | 10,289,074 |
| SHA-256 | `e714873c94e00f62…` | `ab10d19b2a05a20a…` | `8db86cf47a502920…` |
| Version word (the first four bytes) | 9701 | 9901 | 9901 |
| `rt3ctl save inspect` | [inventory](controlled-save-inventory-105-v1.json) | refused: `not a supported version-9701 save with all proven sections` | the same refusal |
| Exit, stopped by the driver, failed, installation after | 0, yes, nothing, unchanged | 0, yes, nothing, unchanged | 0, yes, nothing, unchanged |

Condition, the same for all three: as the boots above, but **silent**. In a
silent run the opening film shows nothing, and the menu stood still after
172 s each time; with the sound on it was up by 100 s. Every condition was
met, and the six frames of each run show the same screens: the briefing, the
company list, the *Start New Company* dialog (Great Republic, $100K and
$1,000K), the company started, the save dialog, and the map after saving.
The six colours were read off vanilla-105 and served the community profiles
unchanged. The saves and the frames hold the original's bytes and art and
are not committed.

**Two starts of one profile are not the same bytes.** Two more vanilla-105
starts were made the same day by hand through the driver's remote control:
10,283,152 and 10,288,382 bytes with 520 and 519 building records, against
10,295,491 and 530 for the scripted one; the December control save
(`rt3engine-bi-18290101-202.gms`) has 520. The company logo was a different
design on each of the three vanilla-105 company dialogs captured that day.
`rt3ctl save diff` of the
scripted start against the first hand-made one finds the source map, the
terrain and the counts of tiles, cities, companies, players and events
equal; the two liquidated companies' records byte-identical; the player's
company record different; and two of the three player records different in
three bytes each. So a controlled start is a sample: a comparison against a
control is made with the same file, never with "an equivalent start". Why
the building count varies — the game's own chance at scenario set-up, or
how much game time passes before the save — these files do not say.

**Where they are.** On Drive, private: the saves under `saves/`, each with a
sidecar `<name>.json` (its digest, how it was made, the installation's
identity), as the earlier controlled starts; the run records, logs and
frames under `research/start-saves-2026-12-24/`, read back and checked
against local SHA-256 sums. `RT3_CONTROL_SAVE_105` names the vanilla start,
and its inventory is checked by the evidence gate where that variable is
set. The reader takes a 9701 save only: nothing reads the community starts
(9901) yet, so they have no variable; they are the 1.06-format save fixtures
that #454 waited for. The hand-made `rt3c-bi-1829-03.gms` is there too, with
a sidecar saying it is kept for comparison only.

## What this host needed

- **No override.** The documented list, `d3d8=n,d3d9=n,binkw32=`, is for the
  owner's prefix with DXVK, and there it passes the game's Direct3D check.
  Here there is no DXVK, and `binkw32=` keeps the program from loading at all
  (`c0000135`, `binkw32.dll … not found`). With no override the game loads
  its own library and Wine's D3D8 builds its device on `llvmpipe (LLVM
  22.1.2)`. The driver takes its own list from `RT3_DLL_OVERRIDES`, and its
  pointer and capture tools from the path when the owner's are not there.
- **WoW64, not a 32-bit prefix.** This Wine refuses `WINEARCH=win32`; a
  prefix made without it boots the 32-bit game. The loader is `wine64` here;
  the driver finds it when `wine` is not there.
- **Ending a run.** A stage file ends with `end`: the driver stops the game
  it launched — the processes named as the game whose line of parents leads
  back to it (Wine's are adopted by it, as it is a subreaper), asked to stop
  and made to if they are not within 10 s, then the prefix's server, which
  takes the desktop with it — and writes its log. A run held for remote
  control is ended the same way by a remote file holding `end`. The driver
  never touches a game started beside the run. By hand it remains: end the
  prefix, `WINEPREFIX=<prefix> wine64 wineserver -k`; there is no
  `wineserver` on this host's path, and a `pkill -f` pattern can match the
  shell that runs it.
- **A fix in the driver.** It used to decide that the game was still running
  by finding a process whose command line named the game. Now it looks for a
  process *named* `RT3.exe` that is running: a Wine process takes its
  program's name, a command line can mention it, and a process that has ended
  keeps its name until it is reaped — this driver, a subreaper, may inherit
  such a one, and a run held for it never ended.
- **A second fix in the driver.** It had one way to wait, a number of
  seconds, and a run was ended by whoever waited on it, by the clock. Both
  went wrong together: in a silent run the menu stood still only after
  172 s, so a click timed for 100 s met *Multi Player* on its way into
  place, and a wait of 300 s stopped the game with its stages half done.
  The grammar now has `settle`, `waitfor`, `waitfile` and `end`, and a
  condition that does not come true ends the run and says which.

## What the cloud container needed (2026-12-24, #437)

Ubuntu 24.04 with its Wine 9.0; the packages are in
[environment.md](../environment.md#the-original-in-a-cloud-container). The driver now sees to all of the following itself,
so a plain call works there:

- **One variable kept the game from starting: `NoDefaultCurrentDirectoryInExePath`.** The session sets it, and Wine takes it
  as Windows does: it leaves the working directory out where it looks for a program named without a path. The driver launches
  `RT3.exe` so, and only Wine's desktop came up. Found by bisecting the session's 200 variables, and settled from a clean slate,
  the prefix's server ended before each probe:

  | Environment (vanilla-105, the driver of `9c583af4`) | A process named `RT3.exe` after 10 s |
  | --- | --- |
  | `PATH`, `HOME` and the `RT3_*` variables | yes |
  | the same and `NoDefaultCurrentDirectoryInExePath=1` | **no** |
  | the same and the session's other 199 variables | yes |

  The driver takes it out of its environment, as it does `TMPDIR`, in any spelling of the case. With both set the game then came to its
  main menu, and three whole runs were made ([original-baseline-v1.md](original-baseline-v1.md#the-runs)).
- **The run did not end Wine.** `wine wineserver -k`, which works on the WSL host, is refused by Ubuntu's Wine (*Application could not
  be started*), and the server stayed, after a failed start the desktop too. Where there is a `wineserver` on the path the driver
  asks that; else it does as before.
- **The override list.** Without `RT3_DLL_OVERRIDES` a run with `--profile` names no override: its prefix is its own and has no DXVK, for
  which the documented list is. The run without a profile, in the owner's prefix, has that list as before. What the variable says wins, empty included.
- **A `--work` that is relative** was handed to Wine as it was, and Wine refuses it. It is made absolute.

`sh tools/oracle/save_start.sh community-106-full <name>` was run to its end there from the session's own shell, with both variables set, no `env -i`
and no `RT3_DLL_OVERRIDES`: exit 0, a save of 10,289,211 bytes with the version word 9901, the installation unchanged, no Wine left running.

The changes were run in the container alone. On the WSL host and the owner's reference machine they are not measured: there neither variable is
known to be set, the WSL host has no `wineserver` on its path and so ends a run as before, and a run without a profile keeps its override list.

New words of a stage file, for a run that goes on in time: `waitdate`, `speed`, `observe` and `keep`. The first three read the
game's own clock from its memory, for the 1.05 executable alone, and write nothing there; the + key is pressed without its Shift, with which the game does not take it.
What `observe` saw is in the run log as `observations`.

Since #454 they read it for the full 1.06 executable too, and there are `hold`, `drag`, `holdkey` and `waitnot`, for playing by the pointer. `tools/oracle/play_stage.py`
plays a kept stage file with them and saves: a small railway under two programs, a 9801 save and a map from the editor are in
[original-railway-files-v1.md](original-railway-files-v1.md).

## Limits

- One boot of each, with the sound on: the opening film had ended by 100 s.
  That it always does is not claimed.
- One start of each, on one host, through one procedure. That the menu
  always stands still at 172 s, or that a condition always comes true at
  its first look, is not claimed; a run that misses says so instead.
- A start says how a profile begins, not how it plays: nothing was built,
  bought or ordered. The cases
  of [version-cases-v1.md](version-cases-v1.md) that wait for an original
  run still wait.
- The reader takes a 9701 save only, so the community starts are dated and
  digested here but not inventoried.
- The six colours were read off this host's rendering; that they hold on
  the owner's reference machine is not measured. One that does not hold
  fails its run and says which.
- The owner's reference machine, with DXVK and Wine 9, was not used; what
  differs there is not measured.
- The three roots were selected by the resolver as recorded content; that a
  profile plays is not claimed by it
  ([compatibility-profiles.md](../compatibility-profiles.md)).

## Checks

`python3 tools/oracle-profiles-test.py` (in `make research-tools-test`): the
launcher's logic against a stand-in resolver, its dealings with the real one
on made-up roots, and the owner's roots where the variables name them; and
the driver planning with nothing findable to boot with, and how it tells a
running game from an ended process. Sixteen changes made on purpose to the
launcher and one to that detection, each against the tests: all caught.

The driver's waiting and ending are tried in the same file with made-up
captures and with processes named as the game is, never a game: how it
waits for a still picture, for a colour at a point and for a file; what the
lines of a stage file do; and how a run is ended. Twenty-eight changes made
on purpose there, each against the tests: all caught. `tools/evidence-skip-test.sh`
covers the vanilla start's inventory skipping when it is not named.

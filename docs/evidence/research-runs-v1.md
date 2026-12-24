# Research runs by profile v1 (#449)

How a research run picks one installation, where it works, and what it
leaves behind. **Claim level: oracle reproducibility at boot.** Each of the
owner's three installations was booted once, to its main menu, under one
condition; nothing was played, saved or ordered.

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
`shot boot`; no key, no click. Each run took about 110 s. The three logs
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
- **Ending a run.** The stage grammar has no *quit*: the operator ends the
  game. End the prefix, `WINEPREFIX=<prefix> wine64 wineserver -k`, and the
  driver writes its log and exits. There is no `wineserver` on this host's
  path, and a `pkill -f` pattern can match the shell that runs it.
- **A fix in the driver.** It used to decide that the game was still running
  by finding a process whose command line named the game. Now it looks for a
  process *named* `RT3.exe` that is running: a Wine process takes its
  program's name, a command line can mention it, and a process that has ended
  keeps its name until it is reaped — this driver, a subreaper, may inherit
  such a one, and a run held for it never ended.

## Limits

- One boot of each. The opening film had ended by 100 s in all three; that it
  always does is not claimed, and nothing beyond the menu is.
- No save was made or loaded, and nothing was ordered. The cases of
  [version-cases-v1.md](version-cases-v1.md) that wait for an original run
  still wait.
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

# The interrupted journey, rehearsed (P5, #349)

2026-12-23 · Task P5 of the
[interaction tasks](../ui/playability-tasks.md), issue
[#349](https://github.com/diegoami/rt3engine/issues/349). *Go West!* is played
from the launcher with the mouse alone, quit **before the train is bought**,
continued by a second process, won, quit and continued by a third. It is
the check of C9 since the owner's decision of 2026-12-23
([the runs](m10-play-acceptance.md#automated-proof-2026-12-23)), and nothing here is
an acceptance by a person.

**It has not been run on Windows.** The script for that is ready; see
[On Windows](#on-windows).

**Since 2026-12-23** (#388) the medal is judged as the month ends, by track alone. The
plans run the clock for it after the dispatch: three orders before the purchase and five
after it are as they were. The runs below are of the rule before; those of the present rule are in the
[play record](m10-play-acceptance.md#automated-proof-2026-12-23).

## What there is

- **`crates/rt3play/tests/rehearsal.rs`** plays both kinds of game in process:
  one with costs at 800 × 600, a sandbox at 1280 × 960. With `RT3_REHEARSAL`
  naming a folder it also writes a plan of each: every click, what the title
  then says, and the picture the window then shows.
- **`tools/x11-journey.py`** and **`tools/windows-smoke.ps1`** replay a plan in the
  real program with the system's pointer. They replace the two older recorders
  of [ui-play-proof-v1.md](ui-play-proof-v1.md) and
  [ui-first-playable-v1.md](ui-first-playable-v1.md), whose in-process tests stay.
- `rt3play` now prints what it holds when it opens a game and when it closes it:
  tick, orders and state digest.

## What must hold

1. A process closes the game with **three orders and no medal**, the next one
   opens it with the same tick, orders and digest, and only that one buys and
   dispatches. The older proof reloaded only after the medal; the same check
   refuses it (`a_restart_after_the_medal_is_no_interruption_before_the_purchase`,
   and both scripts check it on their own record).
2. While the clock has not run, the window's pixels **equal the test's picture**.
   This reads what is lettered and drawn, whatever the title says.
3. Once it runs, the map's pixels move, and after the pause and another restart
   the active route, the tick and the result are the same.
4. `rt3ctl sim session resume` replays every closed game to the digest the window
   closed it with.

| Game | Closed first | Closed second | Third process |
| --- | --- | --- | --- |
| With costs | 3 orders: Boston, Lowell, the line | 8 orders, gold in August 1847 | the same digest, route and medal |
| Sandbox | 3 orders: Boston, Buffalo, the line | 5 orders, gold in January 1840 | the same |

With costs the whole line cannot be paid for at first, so the first train runs to
Lowell and earns the rest. A refused site and a dispatch with one stop are part
of both, and order nothing.

## Runs

`x11-journey.py`, on Linux under Xvfb, 2026-12-23. Every check passed, and on every
step before the clock ran **0 pixels** differed from the test's picture.

| Program | Plan | Pixels a frame pixel | Steps compared |
| --- | --- | ---: | ---: |
| Linux release build | with costs, 800 × 600 | 1 | 21 |
| Linux release build | with costs, 800 × 600 | 2 | 21 |
| Linux release build | sandbox, 1280 × 960 | 1 | 22 |
| `rt3play.exe` under Wine 9 | sandbox, 1280 × 960 | 1 | 22 |

Two faults of the script itself were found and fixed on the way: it recorded the
picture before the control under a resting pointer lit up, and it could compare two
pictures of the map taken at one instant.

Private: the plans, the captures, the games and `record.json` of each run are in
`rt3drive:rt3engine/evidence/ui-rehearsal-2026-12-23-01/`. They show the
original's art.

## On Windows

In the folder `windows/` of that evidence are `rt3play.exe`, `rt3ctl.exe`,
`play.cmd`, `windows-smoke.ps1` and `plans/`. In Windows PowerShell (5.1, the one
that comes with Windows), in that folder:

```powershell
powershell -ExecutionPolicy Bypass -File windows-smoke.ps1 -Bin . -Plan plans\costs-800x600 -PlayCmd play.cmd -Install "<the game's folder>" -Out run-costs
```

```powershell
powershell -ExecutionPolicy Bypass -File windows-smoke.ps1 -Bin . -Plan plans\sandbox-1280x960 -Install "<the game's folder>" -Out run-sandbox
```

`-Scale 2` with the first plan, without `-PlayCmd`, is the larger display scale.
The script moves the real pointer for two to six minutes each time, so it runs only
with the owner's consent. It uses its own saved games. Its checks of a record were
run under PowerShell 7 on Linux; the part that drives a window was only parsed.

## Reproduce

```sh
RT3_REHEARSAL=PLANS cargo test -p rt3play --test rehearsal
cargo build --release -p rt3play -p rt3ctl
python3 tools/x11-journey.py --bin target/release --plan PLANS/costs-800x600 --out OUT
```

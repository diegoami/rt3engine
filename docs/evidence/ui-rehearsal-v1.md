# The interrupted journey, rehearsed (P5, #349)

2026-12-23 · Task P5 of the
[interaction tasks](../ui/playability-tasks.md), issue
[#349](https://github.com/diegoami/rt3engine/issues/349). *Go West!* is played
from the launcher with the mouse alone, quit **before the train is bought**,
continued by a second process, won, quit and continued by a third. It is
the check of C9 since the owner's decision of 2026-12-23
([the runs](m10-play-acceptance.md#automated-proof-2026-12-23)), and nothing here is
an acceptance by a person.

**It has not been run on Windows.** Since 2026-12-31 one command does it:
[windows-play.md](../windows-play.md), which also says what was wrong with the script
as it is described [below](#on-windows).

**A third game since #412**, *Eastern Canada* with costs, has its own section:
[The opening years](#the-opening-years-of-eastern-canada-412).

**Since 2026-12-23** (#388) the medal is judged as the month ends, by track alone. The
plans run the clock for it after the dispatch: three orders before the purchase and five
after it are as they were. The runs below are of the rule before; those of the present rule are in the
[play record](m10-play-acceptance.md#automated-proof-2026-12-23).

## What there is

- **`crates/rt3play/tests/rehearsal.rs`** plays *Go West!* in process, with costs at
  800 × 600 and as a sandbox at 1280 × 960, and *Eastern Canada*. With `RT3_REHEARSAL`
  naming a folder it also writes a plan of each: every click, what the title
  then says, and the picture the window then shows.
- **`tools/x11-journey.py`** and **`tools/windows-smoke.ps1`** replay a plan in the
  real program with the system's pointer. They replace the two older recorders
  of [ui-play-proof-v1.md](ui-play-proof-v1.md) and
  [ui-first-playable-v1.md](ui-first-playable-v1.md), whose in-process tests stay.
- `rt3play` now prints what it holds when it opens a game and when it closes it:
  tick, orders and state digest. Since #412 it also prints what stands open over the
  world whenever that changes, in the window's own words (`shows: news 2: question`).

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

The plan of *Eastern Canada*, `plans\canada-costs-800x600`, takes the first form; it is not
in that folder yet.

`-Scale 2` with the first plan, without `-PlayCmd`, is the larger display scale.
The script moves the real pointer for two to six minutes each time, so it runs only
with the owner's consent. It uses its own saved games. Its checks of a record were
run under PowerShell 7 on Linux; the part that drives a window was only parsed.

## The opening years of Eastern Canada (#412)

The things built after *Go West!* (a loan, a locomotive of the year, a choice of cargo, the
books, industry, news and questions) had been clicked in the test's own window alone. This
plan plays them in the real program. It is no road to a medal, and claims none.

| Process | What the pointer does | Orders in it | Closed |
| --- | --- | --- | --- |
| build | chooses the scenario in the launcher, reads the briefing, borrows, builds two stations and the line, reads the paper about it | loan, station, station, track | 4 orders, January 1893 |
| play | chooses a *Duke* over the *American* offered first, passengers and mail, two stops; runs a year; reads the company's page and the ledger; takes the first industry of the list and buys it; runs on | train, cargo, schedule, industry | 8 orders, at the question of January 1895 |
| answer | is asked again, answers, runs three years and reads the papers that come | answer | 9 orders, February 1898 |
| return | looks at the company's page | none | the same |

**A record is held to the list of its kind.** A plan names its kind, and
`tools/journey_proof.py` has the list, whatever the plan asks for. *Go West!* keeps all of
its own. For this one: four processes; exactly the orders above, in that order, by the
session's log; each game opened as it was closed, and replayed so by `rt3ctl`; an industry
bought after a year; the question at the end of one process and at the start of the next; and
each of the briefing, the bank's pages, the paper, the train window, the choice of cargo, the
ledger, the industry's sheet and the question seen by the program's own word. A record
without its last start, one order or one sheet is refused (`make journey-proof-test`). The PowerShell
twin gives the same verdict on three real records and 230 changed ones.

**What the clock leaves open.** Until it first runs, every picture is compared whole, as before.
Afterwards the day is the machine's, so the state and the news differ from the test's: the
economy's papers come by chance. The script does not guess. It reads the program's line that
says a sheet is open, closes it at the pixel of the plan, and waits for the line that says it
is closed. A question that the plan does not wait for fails the run. The map's own question
(January 1895) and paper (January 1898) come by date and must come. The train must be seen to
move in a part of the map where no words stand, between two pictures without a sheet. After
the clock has stopped, what is open, the orders and the outcome are compared, and no picture:
**what is lettered after the first year is not compared with anything.**

**Runs**, 2026-12-23, with the system's pointer. Until the clock runs no pixel differs.

| Program | Game | Checks | Orders | Outcome | State SHA-256 at the end |
| --- | --- | ---: | ---: | --- | --- |
| Linux | *Eastern Canada*, 800 × 600 | 67 of 67 | 9 | pending | `5fe6a7c8cae0355d2d761d460f232cc8889b766f320079b3b65799fab6efd156` |
| `rt3play.exe`, Wine 9 | *Eastern Canada*, 800 × 600 | 67 of 67 | 9 | pending | `d7a18856ee51561424eadeb29f0aaac13a4cc472a4a5f7e46ae4b8981016fe5a` |
| Linux | *Go West!* with costs, 800 × 600 | 53 of 53 | 8 | gold in August 1847 | `7f691caacdcabefc5dc795e4f678183c9f0e3094afb24642d69f61c76d8b6053` |
| Linux | *Go West!* sandbox, 1280 × 960 | 43 of 43 | 5 | gold in January 1840 | `f19a3b0aa1a511f571beb0b13fdc3e099f33c2c0ee342c210c227bb501dcdba9` |
| `rt3play.exe`, Wine 9 | *Go West!* sandbox, 1280 × 960 | 43 of 43 | 5 | gold in January 1840 | `b0ce73e8a2e604c734ed7895bb44e8a00ce19d43167e20cb47f12516dc791610` |

In both runs of *Eastern Canada* three papers came while the clock ran, two of them about the
economy, which the plan does not name; each was read. An earlier run failed one check: words that
stand for a second and a half were in the test's picture and gone from the busy machine's. The plan now
rests until such words are gone. *Go West!* passes the 43 and 53 checks it had.

**What it does not show.** Nothing ran on Windows; the part of `windows-smoke.ps1` that drives a
window was only parsed. No person played. The later years, further lines and the medal are not
played here.

### What gets in a new player's way

Found by looking at each picture as somebody who has never seen the program. No such person
has. Mended, each with a test:

- After the first train was sent nothing moved, and nothing said that the clock stood. The bar
  now says *start the clock (the yellow lamp, or P)*.
- A station just built was refused at once under the resting pointer, in red: *A station is in
  the way*. It now says that the station is built.
- The briefing lost its last line, the one that says what to do. Its paragraphs now move
  together; all 29 scenarios are checked, with costs and without.
- After a year the company's page lost its last line, the price of a share, under the buttons.
- *Dispatch* was explained as *Buy the selected locomotive*.
- A train just bought was told in red that its route needs two stops, as if by mistake.

The ten points that were left then, the most serious first, and what was done about them on 2026-12-23
([#416](https://github.com/diegoami/rt3engine/issues/416)). Each was judged by the picture before and after:

| | What got in the way | Now |
| --- | --- | --- |
| 1 | **Little seems to happen.** One trip from Montreal to Ottawa takes most of a year, and the train is a few pixels | A plate, *Train 1*, stands beside the train at every zoom with a line to it, in front of what hides it; further trains have their number. A red mark on the radar moves with each. *Find train* and *Follow* come to the closest zoom, as the original's view of a train does. How long a trip takes is [#413](https://github.com/diegoami/rt3engine/issues/413)'s |
| 2 | **Nothing says what can be bought** | *Industry* beside *News* lists what is for sale: what can be paid first, then by last year's earnings for the price. A row leads there, with the industry beside its sheet. On the map each has a coin, dim where it is too dear and green once it is yours; a click on the coin is one on the industry. While the list is open the radar has a green point for each |
| 3 | ***Save up*** gives no sum | *Next: save about $2,950K for a station at Buffalo and its line*, or *build toward* it once that is there. It is the way *Route* would lay to a site by the town, rounded up |
| 4 | **The station is hard to find** | A dark plate with its name, *Montreal Station*, under it with a line to it. The town's name stays in white letters over the town |
| 5 | **The buttons have pictures only** | Each has its name along its lower edge until it has been used, and again when the program is started: the nine, the file and the ledger, and those of the station's and the track's panes |
| 6 | **The choice of cargo** has twenty kinds without a word on which are here | What waits at the train's stops is bright and the rest dark, as in the original (capture `48`). Two lines say so, and what freight and express are |
| 7 | One loan takes the credit from 6 to 2 without a word | The question says so, and that nobody lends below 5. Paying back says what it gains |
| 8 | *Interest* is income in January and a cost later | The line is *Interest on your cash* while more came in than went out, and else *Interest on what you owe* |
| 9 | A question does not say that the clock waits | It does, beside its date |
| 10 | The reason for a refusal is cut off in the station's pane | It comes first there and is whole |

**What is drawn over the world is no part of it.** Plates and coins are put on the finished picture. **A train keeps
its size at every zoom**: it is named, not enlarged. The scene, what a click on the ground finds, the orders, the
digests and the authored golden frames are as they were.

**Left as it is.**

- The list leads with what earned most for its price last year, wherever that is; a mine may have lost
  money the year before. Its sheet has three years.
- The sum for a line is a rough one: the player chooses the site. In *Eastern Canada* the line to Quebec cost
  within a fifth of it (tested).
- A plate can be under the radar or a sheet, which stand over the world's lower edge.
- The buttons of the train window have no names: they are part of the work on that window (#413).
- Help lines still end with a key in brackets. No new words name one.

No person who has never seen the program has looked at any of this.

**The runs with these changes**, 2026-12-23. The plan of *Eastern Canada* now finds what it buys in the list instead of
on the radar.

| Program | Game | Checks | Orders | Outcome | State SHA-256 at the end |
| --- | --- | ---: | ---: | --- | --- |
| Linux | *Eastern Canada*, 800 × 600 | 68 of 68 | 9 | pending | `e5446acda2dbd964809673aeefdfb78af9d8e23e264076d5e8b685cc15f736ba` |
| `rt3play.exe`, Wine 9 | *Eastern Canada*, 800 × 600 | 68 of 68 | 9 | pending | `3fc7ed35819e7a9468225c33372c830bfff79402bcb6bc67a342c0c558a49646` |
| Linux | *Go West!* with costs, 800 × 600 | 53 of 53 | 8 | gold in August 1847 | `f66dffa1fae2fa939b050c79f1190be0bf3360f29345fc30876eb7f518b66924` |
| Linux | *Go West!* sandbox, 1280 × 960 | 43 of 43 | 5 | gold in January 1840 | `f19a3b0aa1a511f571beb0b13fdc3e099f33c2c0ee342c210c227bb501dcdba9` |
| `rt3play.exe`, Wine 9 | *Go West!* sandbox, 1280 × 960 | 43 of 43 | 5 | gold in January 1840 | `b0ce73e8a2e604c734ed7895bb44e8a00ce19d43167e20cb47f12516dc791610` |

Until the clock runs no pixel differs from the test's. Nothing ran on Windows.

Private: the plans, captures and programs of #412 are in `rt3drive:rt3engine/evidence/ui-canada-2026-12-23-01/`.

## Reproduce

```sh
RT3_REHEARSAL=PLANS cargo test -p rt3play --test rehearsal
cargo build --release -p rt3play -p rt3ctl
python3 tools/x11-journey.py --bin target/release --plan PLANS/costs-800x600 --out OUT
python3 tools/x11-journey.py --bin target/release --plan PLANS/canada-costs-800x600 --out OUT2
```

**After #413** (trains with the original's pull): Montreal to Ottawa took nearly a year and takes about five
months, so a train makes a round trip in a year. The rehearsal now watches the train's mark on the small map,
since the train can pass through a part of the view between two looks.

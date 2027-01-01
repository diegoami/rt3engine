# Handover: the bot, its trials, and the test of our claims in the original

2026-12-28, for a session that has this repository and the project's Drive and knows nothing else. The work is #554 (the bot) and #737 (the mirror). **Read first:** [`PRINCIPLES.md`](../../PRINCIPLES.md), [the plan for testing our claims](../evidence/bot-against-lab-v1.md), [the mirror's protocol](../mirror-protocol.md).

**What it is all for,** in the owner's words: *"to double check that the AI that we run on RT3engine works similarly in openrt3_lab, so that we do not make wrong claims."* And: a railway that one likes to watch.

## What stands, and what does not

| Claim | Where | How sure |
| --- | --- | --- |
| Version 8 of the bot wins a medal in 80 of 136 games (34 maps, seeds 331 to 334, 161 points), and in 47 of 50 on the five maps for level 2 | [bot-mirrored-v1.md](../evidence/bot-mirrored-v1.md) | measured, **in rt3engine alone**; the 136 with the openings of before `main` 9e8d0caa, the 50 with those since |
| Its versions 5, 6 and 8 each did no harm by the guard | [bot-trials](../evidence/bot-trials/README.md) | measured, in rt3engine alone |
| Version 7 (a city's bonus off the line's cost) is out | [bot-bonus-v1.md](../evidence/bot-bonus-v1.md) | missed its guard |
| **Version 9** (looks round again each quarter while it has no train) | [bot-look-v1.md](../evidence/bot-look-v1.md) | **built, NOT judged, not in use.** Commit 331293f4, and `look-sooner.patch` |
| **Version 10** (a line that is not kept takes its new stations with it) | [bot-stations-v1.md](../evidence/bot-stations-v1.md) | its trial **holds**, `--controller objective-10` |
| **Version 11** (a new line leaves its own track where that is worth it) | [bot-branch-v1.md](../evidence/bot-branch-v1.md) | missed its first trial by one lost company, **holds** in the second with 27 better and 7 worse; `--controller objective-11` |
| **Version 12** (stations at industry by its own track) | [bot-stops-v1.md](../evidence/bot-stops-v1.md) | its trial **holds**, narrowly; never in use by itself, `--controller objective-12` |
| **Version 13** (12, and reckons with what industry makes) | [bot-yield-v1.md](../evidence/bot-yield-v1.md) | **missed:** better in 23, worse in 30 |
| **Version 14** (13, and a load gains half from the second year on) | the same | its trial **holds**: a third more hauled for industry, medals as before (25 better, 24 worse); in use. **With the mirror nothing was tried in the original** |
| Our bot can play the original by itself, through saves and orders | [mirror-ten-years-v1.md](../evidence/mirror-ten-years-v1.md) | seen: two whole games, 71 of 71 orders of the first found in its saves |
| One month of ours from a save of the original comes to nearly its cash | the same | half of 120 months within $655; worse with a large company (single months up to $185,000 off, not looked into) |
| The bot of the mirror plays as well as the bot without it | [bot-mirrored-v1.md](../evidence/bot-mirrored-v1.md) | **NOT shown: missed** (14 better, 19 worse, 11 companies lost for 7). Two faults mended since, second round not played |
| Our bot wins **in the original** what it wins here | [the claims' table](../evidence/bot-against-lab-v1.md#our-claims-and-where-they-were-checked) | **unknown.** Both whole games there were lost, and neither counts: a fault of the protocol in one, of the adapter in the other |
| With the same orders both games come to the same books | level 1 of the plan | **not begun** |

## Where the code is

**All of it is on `main` since #740** (version 8 of the bot in use, version 9 as a patch); it came from the branch `claude/track-a-gameplay`. **Its last commit whose whole suite was green is 4b5ff35333c9e267690a19ddad3d33e940532b0b** (200 programs, 2,176 tests, 3 ignored; the evidence and the baseline too), with `main` 35d78349 in it. After it only this page changed. Some comparisons with saves of the original skipped themselves for want of the private file; `tools/full-suite.sh` lists them at its end. **95751848 and 10bd60c1 are not green:** they play version 9. What the bot is made of: `crates/rt3ctl/src/player.rs` and `player/`; its version in `player/sight.rs`; the mirror in `mirror.rs`, `mirror/carry.rs`, `player/kept.rs` (all it remembers), `player/mirrored.rs` (the mirror played inside this engine).

## The tools, as they are called

Every command that builds or tests begins with `. .cache/env.sh` (made by `bash tools/cloud-setup.sh`), else the checks that need the game skip in silence. Folders named OUT lie outside the repository.

```sh
cargo build --release -p rt3ctl                       # then target/release/rt3ctl, below `rt3ctl`

# one game: result as JSON; --record keeps orders and reasons in the --output folder
rt3ctl experiment run --scenario "South East USA" --seed 301 --controller objective --output OUT/x.game > OUT/x.json
#   --anew       the bot is made anew from its memory each month: has to end in the same digest
#   --mirrored   it plays by the mirror inside this engine
#   --months N   the first N months alone

# two versions against each other, PART 1, 2 or 3; can be stopped and begun again
tools/bot-versions.sh OLDHASH NEWHASH docs/evidence/bot-trials/LIST.txt PART OUT
# straight against by the mirror, PART 1 or 2
tools/bot-mirrored.sh HASH PART OUT LIST.txt
# the verdict; it judges nothing while a game is missing
tools/bot-judge.py part-1.tsv part-2.tsv part-3.tsv --games docs/evidence/bot-trials/LIST.txt [--results FOLDER_OF_JSON]

# the mirror (docs/mirror-protocol.md)
rt3ctl mirror next  --save turn.gms --memory bot.json [--answers last.answers.jsonl] --without double-track,hang-wire,take-down-building,take-down-track,take-down-station,take-down-service > orders.jsonl
rt3ctl mirror check --save next.gms --orders orders.jsonl --answers answers.jsonl
rt3ctl mirror list  --save start.gms --months 36 --seed 0 > list.jsonl      # what the bot does, as one list
rt3ctl mirror play  --save start.gms --orders list.jsonl --years 5 --seed 0 --answers a.jsonl > years.jsonl
rt3ctl mirror table --save after.gms > years.jsonl                          # the books of eleven years

# games to watch, played again; a film by its number
tools/games-worth-watching.sh OUT
rt3play --bot "South East USA" --seed 301 --size 1280x720 --film-ticks 8 --film-fast --no-panels --film OUT/win.mp4
```

`bot-versions.sh` and `bot-mirrored.sh` go on where they stopped: call them again with the same words and the same OUT, and a game whose `.json` is there is not played twice. `RT3_BOT_JOBS=2` for a smaller machine. A game takes half a minute to two minutes of one core, 136 pairs about an hour and a half on four cores that do nothing else.

**The adapter** that carries orders out in the original is Track E's and not in this repository:

*By Track E, 2026-12-28:*

1. **Where:** the fork `diegoami/openrt3`, branch `claude/track-e-walkthrough`, commit d81f5b8, folder `walkthrough/`: `mirror.py` is the adapter, `HANDOVER.md` there how to set everything up from an empty machine (tried up to three turns), `mirror.md` what it checks and which games were discarded.
2. **How: `walkthrough/host/play.sh <run> <first turn> <turns>`.** It boots the two copies of the game and asks our command; `RT3RE=1` with the copy `lab` plays in the Lab. What it cannot order stands in `host/ask.sh` and is widened by `WITHOUT=…`: add `take-down-track,take-down-station,take-down-service`. By hand it is: two running copies of the original 1.05, each with the remote control beside it (one is played, in the other drags are tried), then `SAVES=<the game's folder of saves> python3 mirror.py <port>:<screen>:<port>:<screen> loop <folder of the run> <first turn> <turns> '<command that prints the orders, with {save} {memory} {answers}>'`. The first save must be named `<run>-001.gms`. A new start: `mirror.py <port>:<screen> start "South East USA" <chance number> <file.gms>`. One list or one turn: `mirror.py … turn <save> <orders> <answers> <next save>`.
3. **Switches:** `MIRROR_STRICT=1`, no help at all, as level 1 wants it; the chance's number is given at `start`. It keeps one save a year and every save with a refusal, and stops below 3 GB of room.
4. **What it cannot do:** `double-track`, `hang-wire`, `take-down-building`, `take-down-track`, `take-down-station`, `take-down-service`, `sell-shares`, `issue-shares`, `offer-merger`, `declare-bankruptcy`; **name them all in `--without`.** Several cargoes for one stop; `side` is not looked at; `build-industry` was never seen to succeed. A line into the middle of our own line often fails: 16 of 44 trials joined.
5. **What broke it:** the disk full of saves (20 MB each); two games with the same names for their working saves; a station counted twice in the price (both mended). **A first whole game without any fault of the adapter has not been played yet.** The Lab agrees with the original in 852 of 861 of its own tests, so level 2 can be played there too.

**The two repositories are kept apart:** whoever has read the fork's source writes no code here, and the other way round. Only the protocol, saves, orders and answers cross.

## Where each trial stands

| Trial | Commits, list | State |
| --- | --- | --- |
| Mirror, first round | 4f1009c0, `mirrored-games.txt`, seeds 331 to 334 | whole and judged: **missed**. Drive `2026-12-28-mirrored/` |
| Memory: 34 maps, seed 302, with and without `--anew` | first round with 21e55edc: 33 of 34 the same; mended since | with the mended memory: *Chicago to New York* and 5 other maps, all 6 the same. **28 maps left.** Drive `2026-12-28-memory/` |
| **Version 9** | old 224ae8c1433167a47e1f200f23ca4d8a4d1968db, new 331293f44f4e174b87a2c46e0cccf82ea4339c0e, `look-games.txt`, seeds 351 to 354 | part 2 is whole, 92 games, not judged: Drive `2026-12-28-look/part-2/`. **Parts 1 and 3 are not begun** |
| Mirror, second round | 8ad19a90733a2612c9d728f918c4a35ca1703135, `mirrored-again-games.txt`, seeds 361 to 364 | not begun |
| The fifty for level 2 | `main` 9e8d0caab21decd8fa391cb7f852a917c3489a0f, version 8, seeds 341 to 350 on *Ireland*, *South East USA*, *Louisiana*, *Third Republic*, *Argentina Opens Up* | whole: **47 medals, 44 of them gold** ([the table](../evidence/bot-against-lab-v1.md#our-side-of-it-played)). Drive `2026-12-28-level2-ours/`. Check game *South East USA* 301 on that `main`: gold, digest `24a63257…47c0`, the same on two machines |
| Level 1 | version 8 at 224ae8c1, ten starts each of *South East USA*, *Germantown*, *Ireland* | not begun: no start was made, no list. Drive `mirror-2026-12-28/` has what the rehearsals left, and in `rehearsals-packed/` the rehearsals and both whole games; `reh-alps2-133.gms` there is the save of *Crossing the Alps* at which our command stopped for want of a word (mended) |

All folders are under `rt3drive:rt3engine/experiments/trials/`. Look at no trial before all of its parts are whole.

**Seeds that something was played or looked at with:** 1 to 78, 101 to 138, 141 to 156, 211 to 258, 301 to 364, 401 to 412 (*South East USA* alone), and 421 to 424. 431 to 440 are kept for the campaign. 441 to 456 are taken for versions 11 and 12. 457 to 464 are taken for versions 13 and 14. **Begin new trials at 465.** A seed that gave an idea never judges it.

## What to do next, in this order

1. **Merge what is green,** then finish **the memory test**: the 28 maps left, with seed 302. *Condition:* 34 same digests. A map that differs is a gap in `player/kept.rs`; the way to it is to compare `keep()` before with `keep()` after making the bot anew, month by month.
2. **Judge version 9.** Its condition is on [its page](../evidence/bot-look-v1.md): games without a train in the first year fewer by a quarter; the guard; the same digest where version 8 has a train in the first three months. `tools/bot-judge.py ... --results` tells all three. If it holds, its page says how it comes in and which test then needs another start. If it misses, leave the page and the patch.
3. **The mirror's second round.** The same condition as the first. *If it misses again, level 2 is not begun with this mirror.*
4. **Level 1:** thirty starts, one list each, both games with no help. How it is judged stands in [the plan](../evidence/bot-against-lab-v1.md). It needs neither 2 nor 3, for no bot thinks in it.
5. **Level 2,** only after 3 holds: ten games there on the five maps, beside the fifty here. Judged as the plan says.
6. **A new list of games worth watching,** on the `main` and the version that then hold: `tools/games-worth-watching.sh`. The present one is of version 8 before `opening` 2, and its numbers give other games now. The owner has been told that a new list comes.
7. **Ideas for the bot, one at a time, each with its condition written first and seeds of its own:** the bar for a line (12 % a year), on whose edge one house decided; the goal, to which it turned in 1844 for a medal in 1850; locomotives replaced on their train, and the dining car ([bot-renewal-v1.md](../evidence/bot-renewal-v1.md)).

**The guard of every version:** medals worse in no more than two pairs more than better; points no more than 3 % fewer; no more than one company more lost. By the letter, also where it hurts: version 7 missed by a hair and is out.

## Traps, each of which was walked into

- **Do not work in a folder in which a test run is going on.** The run is worth nothing then. Use a second clone. And stop a run whole: `full-suite.sh` leaves its `xargs` behind if only the script is killed, and two runs then write into one folder.
- **`git add -A` in a clone whose `.cache` is a link** puts a path of your machine into history. Write `/.cache` into `.git/info/exclude` first.
- **Two versions built into one target folder** can be the same program. `bot-versions.sh` refuses that; do not go round it.
- **Ten seeds from one save are nearly one draw.** Little changes in the first months. A draw is another start.
- **The original does not repeat itself:** the same start, orders and chance are equal for ten months, and $40,000 to $140,000 apart in years three to five.
- **Trials from before and after a change of the rules cannot be mixed,** not even one that only lets a line be laid that was refused before.
- **A word of the protocol can shut the bot off:** `why` `adapter` means *never again* for that whole kind of order. For one line it is `track`.
- **Money comes as the month turns.** Save on the 28th, ask, let the game run to the 1st, and give the orders then.
- **A question that is open on the first day** has to be answered before the first orders.
- **A guess about a cause is worth a measurement.** Three of this session's were wrong: that saves tell a train's speed badly; that goods grow otherwise in our engine than in the original; that a first turn on *South East USA* would lay a line.
- **The software card for films** needs Mesa's 64-bit Vulkan driver (`mesa-vulkan-drivers`); it draws one minute of film in seven to eight.
- **Track may need more room beside houses in the original than here:** a line into Venice (free end at `[16842, 1564]`, *Crossing the Alps*, October 1885) stopped 5.5 cells short there, and a station at Paragould (`[6383, 65038]`, *South East USA*) was refused as too close to a building. Seen by Track E, not measured: a question for the engine.
- **What the original did not have on sale:** two *Baldwin 0-6-0* that the bot ordered in June 1845. Whether our date for it is wrong was not looked into.
- **No original bytes in git:** saves, films, pictures with the game's art. Drive, private.

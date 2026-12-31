# The queue for whoever plays the games: the bot's trials and the test of our claims

**Open since 2026-12-29.** The owner, 2026-12-28: the playing of scenarios is done *outside* the Claude sessions from now on. This page is for a
session that knows nothing else, with sub-sessions of its own, in any tool. It is to work without being watched. **The goal is reached when
every item below is `done` or `parked`, and not before.** One finished item is no reason to stop: take the next.

**What it is for,** in the owner's words: *"to double check that the AI that we run on RT3engine works similarly in openrt3_lab, so that we do not
make wrong claims"*, and *"to make a bot run and win a scenario and be able to record that"*. A result that is bad for us is as good a result.

## Read first, in this order

1. [`handover/bot-and-mirror.md`](handover/bot-and-mirror.md): every tool with its command, every trial with its state, the seeds that are used up, the traps.
2. [`evidence/bot-against-lab-v1.md`](evidence/bot-against-lab-v1.md): how the claims are judged, written before any game.
3. [`mirror-protocol.md`](mirror-protocol.md): what crosses between the two games.
4. In the fork [OpenRT3_Lab](https://github.com/diegoami/OpenRT3_Lab), branch `claude/track-e-walkthrough`: `walkthrough/HANDOVER.md`, then `walkthrough/mirror.md`.
   **Only the Lab room reads these two** (below); on Drive `rt3engine/handover/lab-2026-12-28/PLACES.md` says where its files lie.
5. [`cloud-continuation.md`](cloud-continuation.md) for the set-up, [`artifacts.md`](artifacts.md) for what may go where, the project slot of [`CLAUDE.md`](../CLAUDE.md) for the gates.

## Three sub-sessions and one lead

| | Does | Writes in | Never |
| --- | --- | --- | --- |
| **Lead** | gives out the work, checks every report against files, commits and Drive, counts each verdict itself, merges, keeps the table below | `docs/`, merges | reads the fork's source |
| **Bot room** | the bot, its versions, trials, the judge, the list of games | rt3engine: `crates/rt3ctl/src/{player*,mirror*,experiment*}`, `tools/bot-*`, `docs/evidence/bot-*` | reads the fork's source |
| **Lab room** | the adapter, the Lab's build, the games in the original and in the Lab | OpenRT3_Lab, a branch of its own from `claude/track-e-walkthrough` | writes a line of rt3engine; tells the others what stands in the fork's source |
| **Player** | plays parts of trials on a machine of its own and puts them on Drive | nothing but Drive | looks at a result |

**The two rooms** are the project's rule of independence: whoever has read the fork's source writes no code of rt3engine. Only the protocol, saves,
orders, answers and what the *running* game does may cross. With one machine alone the Lab room and the others still have to be separate sessions.

## The items

| # | Item | State | Result |
| --- | --- | --- | --- |
| 1 | **The memory test:** the 28 maps left, seed 302, with and without `--anew`. Condition: all 34 the same digest | open | 6 of 6 with the mend |
| 2 | **Version 9 judged:** parts 1 and 3 of `look-games.txt` (part 2 is on Drive, unread), then `tools/bot-judge.py` by the condition on [its page](evidence/bot-look-v1.md). It holds: bring it in by `evidence/bot-trials/look-sooner.patch`, as the page says. It misses: leave it out and say so on the page | open | |
| 3 | **The mirror's second round:** `mirrored-again-games.txt`, seeds 361 to 364, commit 8ad19a90, the same condition as the first, which missed. If it misses again, item 7 is parked and the page says that the bot's play cannot be claimed there | open | |
| 4 | **The adapter's faults** (Lab room): a line into the middle of the own line, `build-industry`, several cargoes at a stop; then **one whole rehearsal game whose every refusal is looked at by hand.** Done when a whole game has none of ours | open | 16 of 44 joined |
| 5 | **The Lab beside the original** on two more starts, one with a line at once, one on another map | open | one start: they part no further than the original from itself |
| 6 | **Level 1:** thirty starts, one list of orders each, both games without help, judged as the plan says | open | |
| 7 | **Level 2:** ten whole games in the Lab on the five maps, some of them in the original from the same saves, beside the fifty that are played here. Only after 3 holds and 4 is done | open | ours: 47 medals in 50, 44 gold |
| 8 | **The table of our claims** in `bot-against-lab-v1.md` and the first page of [rt3engine-lab](https://github.com/diegoami/rt3engine-lab) brought to what 5, 6 and 7 gave, good or bad | open | the first page says since 2026-12-28 that its wins are wins in rt3engine |
| 9 | **A new list of games worth watching** on the main and the version that then hold: `tools/games-worth-watching.sh`; the old numbers give other games since `opening` 2. The owner was told that it comes | done | 2026-12-29, with version 10: seven numbers stay, three are new |
| 10 | **A campaign on seeds 431 to 440** (421 to 424 went to the trial of version 10) over all 41 maps with the bot that then holds, in the way of [experiments-campaign.md](experiments-campaign.md), and the wins of rt3engine-lab recorded anew from it ([#657](https://github.com/diegoami/rt3engine/issues/657)) | open | |
| 11 | **Films** of the three best games of 9, with sound, to Drive `rt3engine/films/`. The owner listens to `films/2026-12-28/south-east-usa-301.mp4` first; if no word came, make them all the same | open | one is there |
| 12 | **The bot's next versions,** one change each, its condition written first, fresh seeds: the bar for a line (12 %), the goal it turns to too late, a locomotive replaced on its train, the dining car, every car by itself | open | |

**What may run side by side:** 1, 2 and 3 are games of ours, for the player and the bot room; 4 and 5 are the Lab room's at the same time. 6 needs
4's faults named, not all mended (what is refused there is refused).

## The loop

1. `git fetch`; read this table on `origin/main`; take the first item that is `open` and not held up. Mark it `in work` with who has it.
2. A trial: commit, list, condition and seeds stand on a page and are pushed **before** the first game. Seeds from 465 on (457 to 464 are for versions 13 and 14; 441 to 446 and 453 to 456 are for version 11, 447 to 452 for the version after it); a seed that gave an idea never judges it.
3. Nobody looks at a result before all parts are whole. `tools/bot-judge.py` refuses while a game is missing. The lead counts once more from the tables.
4. A miss is a miss, by the letter. No second look at the same games with another condition.
5. A game is left out for a fault of the adapter that its log shows, never for how it ended; each stands on `mirror.md` with its reason.
6. Results at once to Drive, `rt3engine/experiments/trials/<date>-<name>/`, with commit, command and seeds in a small text; `rclone copy`, compared after it.
7. Code: branch from `origin/main`, a pull request, `make fmt clippy`, `bash tools/full-suite.sh`, `make evidence-check`, CI green, then merge it yourself with a merge commit. The bot's code
   changes no rule of the engine and no kept game.
8. Bring the table up to date in the same pull request, one line of result. Go to 1.

## When something is in the way

**Never wait for the owner and never end a turn to report or to ask whether to go on.** Do the first of these that fits:

- **A difference between the two games that is the engine's:** file an issue on rt3engine with both figures, the saves on Drive and the smallest way to
  see it; go on. The rules of the engine, the window, graphics and sound are not in this queue.
- **A run that will not play:** two honest tries, then say "not verified" where the claim stands, and take the next item.
- **No progress after three different approaches:** park the item with what you know, what you tried and the next step.
- **A long run:** prepare the next item meanwhile.

Stop only if `main` is broken and you cannot mend it, if the disk or the access is gone, or if the next step would do one of these:

**Never:** a byte of the original game, its pictures, sounds, saves or anything built from its program in a repository; a token or a configuration printed;
`sync`, `purge`, `delete` or an overwrite on Drive; a force-push of `main`; tags and releases; a pull request to, or a message to, the fork's author, whose code has no licence; an expected result
made anew to turn a check green; money, cargo or time set in the other game's memory in a game that counts.

## For the owner

Added to as the work goes; none of it holds anything up.

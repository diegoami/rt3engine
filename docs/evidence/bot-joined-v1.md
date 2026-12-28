# The bot where the map binds track together (v1)

2026-12-27, #554. The original binds the company's track together on 11 of its maps (Track C, `build_bars`): once the company owns
a piece, new track begins at its own, and a station on open ground is refused. The bot used to build both stations of a line first
and the track between them, and to look at a town by building there and taking it back. Both are refused there now.

## How it builds there

- One station on open ground, once. Every line begins at a station or a line of its own and ends open, past the place of the next station, which
  is then put on it (`Session::way_to_stretch`, `BuildStationOnTrack`). A line that came out too dear is taken back with its stations.
- Lines that join nothing of its own are not reckoned. A line the goal asks for that lies apart is led to first, to the end that is cheaper to come to.
- It looks at towns from afar: the houses a station would reach, as its preview shows them, and the price and the amount of each cargo there, as the original's
  map of cargo gives them (`Session::goods_round`).

## What is measured, and how it is judged

*Written before any of the games compared here was played.* Played before this was written, to see that it works, and used for no figure: seed 7 on
six of the maps, and *Crossing the Alps* and *Germantown* without the rule.

- **On the ten maps with the rule here** (*Go West!* has rules of its own in this project, which the bot does not play): seeds 7 to 10, the bot of `main` on `main`, against the
  new one on Track C's rule. **A measurement, not a condition:** it is the original's rule, and the old way is refused there.
- **On the other maps of the bot's list** the same seeds, with the old way against the new one (switch `RT3_BOT_JOINED`), both on Track C's branch. The new way takes the old one's place
  everywhere if, by medals (gold 3, silver 2, bronze 1), it is worse in no more games than it is better in, and no more than one company more is lost. Otherwise it is used on the
  maps with the rule alone.

**Stopped and begun again, 2026-12-27, 20:21.** 27 games of the new bot on the ten maps were played when Track C found a second rule of the original that this project did not hold: no plain track where the ground along
a piece is steeper than 0.8 rad. It comes with the same change, and lines in the mountains go otherwise under it. So the games of the new bot begin again on the engine with both rules, and those 27 decide nothing. They were
looked at: 26 points, against 20 of `main`'s bot in the same games, nobody lost. The games of `main`'s bot stand, for nothing changes in them. The condition for the other maps stays as it is; none of their games had been played.

**Measured on** Track C's 2ceb902c with the bot of b35c0793 and the switch. The first ten games ran on the program as it was then. The others ran on the same with one question asked more cheaply (whether the company owns track, which was
counted anew for every pair of towns): four games played on both end with the same digest, and *Crossing the Alps* takes 19 seconds for 357.

**Played in the end on the engine where houses stand in the way,** and answered no for the other maps: [bot-houses-v1.md](bot-houses-v1.md).

## What the old bot owed to building in order to look

`scripted` reads who wants to travel off the lists of stations, also of those it built to look and took back ([fair-play-v1.md](fair-play-v1.md)). Where the map binds track together that cannot be done, by anybody, so there every kind of the bot reckons travellers from the
houses and the way, as `objective` does everywhere. Twelve starts each, seeds 7 to 18, `scripted`, `rt3ctl experiment run`, before (`main` at 5369a82e) and after ([table](bot-trials/2026-12-27-joined-scripted-seeds-7-18.tsv)):

| | Gold | Silver | Bronze | None |
| --- | ---: | ---: | ---: | ---: |
| *Central Pacific*, before | 8 | 3 | 0 | 1 |
| *Central Pacific*, after | **1** | 7 | 0 | 4 |
| *Rhodes Unfinished*, before | 0 | 4 | 0 | 8 |
| *Rhodes Unfinished*, after | 0 | 0 | 1 | 11 |

The two rules of the map come in here as well, and are not told apart from the lost sight. But it is sight that shows on the first day of *Central Pacific*, seed 11, before anything is owned: the same bot, building the same way, puts the best line's yearly gain at $63,000
with the lists and at $28,000 without. It then buys industry and lays no line in the whole game. The bot whose wins count never had those lists since its version 2, so this is no loss of its own; it belongs beside the figures of [bot-blinkers-v1.md](bot-blinkers-v1.md).

**Recorded plays that end otherwise since** (`crates/rt3play/tests/player.rs`, changed with the orchestrator's leave): *Central Pacific* seed 8, silver for gold. *War Effort* is no longer asked for hauled meat, for the map bars trains, stations and track, but that nothing of the kind is ordered.
The test of a medal that is given from a year on moves from *Rhodes Unfinished* seed 13, lost now though it buys on, to seed 12, a silver of June 1932 with twenty trains bought in the last five years. That file begins its games otherwise than `experiment run` does, so a seed can end otherwise there.

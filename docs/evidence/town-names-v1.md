# The names of the maps' towns, letter by letter (#780)

2027-01-02. The maps have their texts one byte to a letter (Latin-1). The towns' names were read as UTF-8, which loses a letter beyond ASCII. **Of 3,596 towns on the 41 maps one has such a letter: *L'eau Profondément* of *Dutchlantis*.** The same in the three profiles, 1.05 and both of 1.06.

## What else was looked through

| Text | In all maps of a profile | Beyond ASCII |
|---|---|---|
| towns | 3,596 | the one |
| territories | 984 | none |
| chairmen | 141 | none |
| companies | 35 | none |
| events: names, texts, headlines, answers | all 41 maps | *Spanish Mainline* alone: *José Martí*. The window and the report read them letter by letter already. The bot's search for towns in shown texts did not, and does now; no town is concerned |
| files of buildings, cargoes, locomotives | all | none in their names |

Of the 41 new games none has a lost letter in its state (tested).

**Cut off where a name is drawn, and nowhere in the state:** three towns of *Dutchlantis* have a space at their end (*Ijsvogel*, *L'eau Profondément*, *Ontwoekeren*), which made two spaces in a sentence or one before a stop. *Louisville* on two maps and *South Bend* on one have invisible control characters before the name. They are found by those names, and `rt3ctl`'s report has them so (`text::spelled` in rt3play).

## What the lost letter did

**Not the bonus, as #780 has it.** The offer of a bonus did miss the town, but by the original's rule a city offers something from 1811 to 1909 only ([city-bonus-v1.md](city-bonus-v1.md)), and *Dutchlantis* is played from 2025 to 2050: no city offers anything there. Where nobody plays, two games with and without the letter are the same for 25 years but for the name (seeds 7 and 8).

**The scripted player overlooked the town.** It asks where the travellers of a town want to go. The answer has the right name, its own list of towns had the other (`player.rs`, `player/sight.rs`), so nobody seemed to want to go there. Seeds 7 and 8, with the letter and without:

| Seed | The same until | With the letter | Without |
|---|---|---|---|
| 7 | November 2034 | silver, December 2050 | bronze, December 2050 |
| 8 | November 2034 | lost, January 2051 | bronze, December 2050 |

Two games say that it differs, not which is better.

## The rule

- **`towns` 3** reads the towns' names as the map has them. Only a map that has such a letter begins by it, which is *Dutchlantis*, with costs, without, as a sandbox or from a save (no save of it was at hand to try). All others begin by `towns` 2 as before, and their results stay.
- **Kept games stay as they were.** One of *Dutchlantis* begun and played by 7ca3a2b9 went on in this program to the same state as in its own.
- **Older games show the name rightly too:** it is mended as it is drawn, for this one name, and no state changes. The report of `rt3ctl` still has it as their state does.

`crates/rt3ctl/tests/town_names.rs` holds it.

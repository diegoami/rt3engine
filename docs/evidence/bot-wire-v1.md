# When the bot hangs a wire (v1)

2026-12-28, #554. From 1904 on track can have a wire, and electric locomotives run under it ([electric-track-v1.md](electric-track-v1.md)). The bot's version 8 uses it (`crates/rt3ctl/src/player/wire.rs`).

## When a wire is worth it

An electric locomotive needs the wire all the way, so the bot hangs it over all of its track or none. Once a year, in the month before old locomotives are looked at, it reckons:

- **What it brings.** For each train that does not run under a wire yet: what the best electric locomotive would save or bring more in a year than the train's own, by the same reckoning with which old locomotives are renewed (upkeep, fuel, quicker trips, the price spread over seven years); less what the best other one on sale would do as well. So a wire is worth nothing to a train that a diesel serves as well. It counts from the year in which the train's locomotive is eight years old, when the bot may renew it.
- **What it costs.** The price of the wire, 1.5 times that of the same wire laid with the track, and 5 % of it a year in upkeep.
- **It is hung** where what it brings less its upkeep is more than 12 % of its price a year, and more than twice its price in the years that are left: the bar for a second track. The whole sum has to be there beside what the goal asks for.

New lines get theirs when the bot reckons again the next year. *Declared:* it knows which electric locomotives there are before it has a wire, as the original's list shows them always; the window here only does once there is one.

**Seen while it was made,** seed 7: *Italy* hung one in the late fifties, *Chicago to New York* in 1906.

## How it is judged

*Written before any of its games was played.* Seeds 321 to 328, which nothing was played on, by [the list](bot-trials/wire-games.txt): version 6, against version 6 with the wire. (Version 7 was left out, see [bot-bonus-v1.md](bot-bonus-v1.md).) Both sides, 1b3ac934 and 28a63774, stand on `main` 3319f48f, before a locomotive could be replaced on its train (#732).

The wire is not a thing of the maps from 1946 on alone: it is there from 1904, and *Chicago to New York* begins in 1905. So the line is drawn by when a map ends.

1. **On the 18 maps that begin or go on well after 1904 and on which the bot runs trains,** 144 pairs: medals better in at least as many games as worse; and among the pairs that end otherwise but with the same medal the player's fortune is higher in more games than lower.
2. **The guard there:** points no more than 3 % fewer, no more than one company more lost.
3. **On the 14 maps that end before 1904,** one pair each with seed 321: the same digest.

Left out: *Crossing the Alps* and *Argentina Opens Up*, which end about 1910; *War Effort* and *Alternate USA*, as in [bot-bonus-v1.md](bot-bonus-v1.md).

## What came out

2026-12-28, 316 games ([table](bot-trials/2026-12-28-wire-seeds-321-328.tsv)), three parts, two builds of the same two commits.

| | Version 6 | With the wire | Condition |
|---|---:|---:|---|
| Medals better / worse, 144 pairs | – | 2 / 1 | at least as many better: **holds** |
| Same medal, fortune higher / lower | – | 3 / 1 | more higher: **holds** |
| Points | 136 | 135 (0.7 % fewer) | no more than 3 % fewer: **holds** |
| Companies lost | 11 | 11 | no more than one more: **holds** |
| Same digest on the 14 early maps | – | 14 of 14 | all: **holds** |

**So it comes in. But it seldom acts, and what is good of it is *Italy* alone.** A game changed in 7 of 144 pairs:

| Map, seed | Differs from | Trains then | Without | With |
|---|---:|---:|---|---|
| *Italy* 321 | 1955 | 9 | gold, January 1970 | gold, January 1965 |
| *Italy* 322 | 1955 | 3 | silver | gold, January 1968 |
| *Italy* 324 | 1954 | 14 | gold, August 1966 | gold, January 1968 |
| *Italy* 326 | 1954 | 1 | silver, $3.7M | silver, $4.3M |
| *Italy* 327 | 1957 | 2 | silver | gold, June 1968 |
| *Eastern Canada* 321 | 1904 | 2 | loss, $8.0M | loss, $6.3M |
| *Mississippi Valley* 324 | 1907 | 2 | gold, November 1923 | loss, $8.4M of $15M |

- **Both games outside *Italy* ended worse,** and both hung their wire in the first years of electric locomotives, over a railway with two trains. Whether the wire is the cause is not shown: two games that part ways early end differently by chance as well. In *Mississippi Valley* the bot never joined St. Louis to Memphis afterwards.
- **Seven games prove little.** The conditions ask that the wire does no harm on the whole, and that is what they found.
- **Poland and *Chicago to New York* did not use it** in any of the eight games each, though the latter did so with seed 7. Why is not looked into.

*For a later version, not tried:* a wire only over a railway of some size, or some years after its locomotives come. It must be tried on other seeds than these, since these gave the idea.

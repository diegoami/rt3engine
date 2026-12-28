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

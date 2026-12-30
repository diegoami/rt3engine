# Stations at industry by the bot's own track (v1)

*The owner, 2026-12-30: "connecting industries and bringing wares out where they might be needed, or supplying them with raw materials, especially the ones we own to make them more profitable."* What was counted before, and why it is done so and not otherwise: [bot-works-v1.md](bot-works-v1.md).

## Version 12

Played as `--controller objective-12`; the rule is in `crates/rt3ctl/src/player/stops.rs`. It is version 11 and this:

- Twice a year it looks at every industry within nine cells of its own track that no station of its own reaches. Where a small station fits on that track, it is tried on a copy of the game, as somebody builds one to look and takes it back.
- A train from there to a station of the same railway is reckoned like one between two towns. It has to have what the industry makes to carry to where it is dearer, or what it takes in to fetch from where it is cheaper.
- Less the upkeep of the station it has to bring 12 % a year of what station and train cost, and more for the dollar than the best line there is to lay. Then it comes before industry that is for sale.
- Of two that bring about as much, within a tenth, the bot takes the industry it owns.
- The watcher reads: *a station by our own line, at the cotton farm near Jackson City, $90K with its train*, and *brings cotton from the cotton farm near Jackson City to Tupelo*.

Left out of what was planned: a train that takes the material for our own works alone, for nothing measured speaks for it; and that an industry is bought by what our trains would bring there, which comes with a version of its own.

## The trial

*Written before any game of it was played.* Version 11 by `objective` against version 12 by `objective-12`, the same commit; 34 maps, seeds 447 to 450: 136 pairs ([the list](bot-trials/stops-games.txt)). Seen while it was made: *Ireland*, *Germany*, *South East USA*, *Crossing the Alps* and *Dutchlantis* with seed 441, on version 10; the 34 maps with 441 are looked at for defects before it begins.

**Version 12 comes into use if all of this holds:**

1. **It is to be seen:** over all games at least two such stations a game on the mean.
2. **They pay:** all that have stood for two full years bring in these, by the accounts of their trains, at least 24 % of what station and train cost: 12 % a year.
3. **The guard:** medals worse in no more than two pairs more than better; points (3, 2, 1) no more than 3 % fewer; no more than one company more lost.

Told beside it: how many of the stations brought less than nothing; the loads that trains took from works and brought to some, with and without; the time a game takes; the pairs that end in the same digest.

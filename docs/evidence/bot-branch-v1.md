# No second line beside its own (v1)

*The owner, who watched* Russia *318, 2026-12-30: "It tends to build redundant lines when connecting towns, I saw that pattern when skipping a line Daugavpils when connecting two towns where it could have partly reused it."*

## The place, and the cause

*Russia* 318, June 1863: *Novgorod* to *Daugavpils*, $881,000, 175 cells long. 68 of them lie within five cells of the bot's own line from *Pskov* to *Daugavpils*, which it had laid in April 1862 for $549,000. *Pskov* lies in between and has a station.

The search for a way does let a line leave the company's own track, but it looks at one place only: the one nearest to the other town. Here that is the free end at *Pskov*. No way leads on from it, and no other place is tried: the line begins at the far end, in *Daugavpils*.

## Version 11

Played as `--controller objective-11` alone; `objective` is version 10 as before. The rule is in `crates/rt3ctl/src/player/branch.rs`, and the search in `Session::way_over_own`, which plans and changes no rule.

- **Every place** where track can leave the lines that the ends are on is weighed, by the straight line. The best six are looked at in haste, the best two of these exactly. The way that version 10 would take is always among them.
- **What a way is worth in a year:** what the trains of the line should bring over it, for a longer way means fewer trips, less 12 % of the price of what is laid, which is what a new line has to bring, and its upkeep. It reckons with as many trains as the bot's lines have on the mean.
- **When a line of its own is right:** where the way round costs the trains more than the track does; and where the old track is full. If trains waited for each other on the shared part in the last twelve months, the way is charged with what that waiting costs in a year, or with a second track beside all of it, whichever is less.
- It holds too where the map binds the company's track together, and the line leads to a place that gets its station afterwards.

**What it does not do:** the plan still reckons a line that is not laid yet by the straight way from town to town. So a line that would be cheap only as a branch may not be thought of. And a third line of its own that lies between two others, with no end of the new line on it, is not used.

## How it is measured

In every result, `track`: the miles laid and kept, and those *beside its own*: a stretch of a new line counts where all of it lies within five cells of older track of the bot's and goes the same way to within 30 degrees, for more than 15 cells on end. A branch runs beside the line it leaves for some ten cells; that is no second line. The numbers are declared; they were chosen on *Russia* 318, before any other game was counted.

*Seen while it was made, and no part of the trial:* *Russia* 318, and 34 maps with seeds 441 and 442.

## The trial

*Written before any game of it was played.* Version 10 by `objective` against version 11 by `objective-11`, the same commit; 34 maps, seeds 443 to 446: 136 pairs ([the list](bot-trials/branch-games.txt)).

**Version 11 comes into use if all of this holds:**

1. over all games together, the part of the laid miles that lies beside its own falls by half at least;
2. the guard: medals worse in no more than two pairs more than better; points (3, 2, 1) no more than 3 % fewer; no more than one company more lost.

Told beside it: how many lines have such a stretch, the money spent on track, the time a game takes to play, and the pairs that end in the same digest.

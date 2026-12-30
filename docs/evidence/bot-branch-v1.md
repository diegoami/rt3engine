# No second line beside its own (v1)

*The owner, who watched* Russia *318, 2026-12-30: "It tends to build redundant lines when connecting towns, I saw that pattern when skipping a line Daugavpils when connecting two towns where it could have partly reused it."*

## The place, and the cause

*Russia* 318, June 1863: *Novgorod* to *Daugavpils*, $881,000, 175 cells long. 68 of them lie within five cells of the bot's own line from *Pskov* to *Daugavpils*, which it had laid in April 1862 for $549,000. *Pskov* lies in between and has a station.

The search for a way does let a line leave the company's own track, but it looks at one place only: the one nearest to the other town. Here that is the free end at *Pskov*. No way leads on from it, and no other place is tried: the line begins at the far end, in *Daugavpils*.

## Version 11

In its trial it was played as `--controller objective-11`, and `objective` was version 10. The rule is in `crates/rt3ctl/src/player/branch.rs`, and the search in `Session::way_over_own`, which plans and changes no rule.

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

## What came out: missed

2026-12-30, 272 games at dbd84e91 on one machine ([table](bot-trials/2026-12-30-branch-seeds-443-446.tsv)).

| 136 pairs | Version 10 | Version 11 | Condition |
| --- | ---: | ---: | --- |
| Miles beside its own, of those laid | 4,983 of 198,735: 2.51 % | 1,890 of 213,517: **0.89 %** | half at least: falls by 65 %, **holds** |
| Medals better / worse | – | 19 / 9 | two more worse are allowed: **holds** |
| Points | 171 | 189 | 3 % fewer are allowed: **holds** |
| Companies lost | 13 | 15 | one more is allowed, there are two: **missed** |

**So it does not come into use by this trial,** though the rest of it is better. Both companies that were lost in addition, *Japan Trembles* 443 and *Argentina Opens Up* 445, were looked at afterwards, and no cause was found that has to do with the track.

Not judged: lines with a stretch beside its own 75 and 45; games with a medal 80 and 85; 33 pairs end in the same digest; the bot thinks 61 % longer, 63 and 101 seconds a game.

**A defect was found by it.** 81 stations stood without a line at the end, nearly all in *Germany* 445 (59) and *British Isles* 446 (19). When a new branch makes the way of a train that is running the longer one, the engine lets that train run on, and refuses until it is off that way to take back *anything*, also a station that no track leads to. The bot builds a station at each town once a year to look, and takes it back: there the money was gone. The bot puts the game back now to the copy from before such a try. The refusal itself is the engine's and stands for a person too: a question for it.

## The second round

*Written before any of its games was played.* Version 11 with that mend, the same commit for both sides, the same 34 maps, seeds 453 to 456, which nothing was played with ([the list](bot-trials/branch-again-games.txt)), and **the same condition word for word.** It counts alone, and is not added to the first. **There is no third round:** if it misses, version 11 stays out as it is.

## What came out of the second round: it holds

2026-12-30, 272 games at 6a2ad630 ([table](bot-trials/2026-12-30-branch-seeds-453-456.tsv)).

| 136 pairs | Version 10 | Version 11 | Condition |
| --- | ---: | ---: | --- |
| Miles beside its own, of those laid | 5,029 of 201,736: 2.49 % | 2,062 of 221,131: **0.93 %** | half at least: falls by 63 %, **holds** |
| Medals better / worse | – | **27 / 7** | two more worse are allowed: **holds** |
| Points | 166 | **197** | 3 % fewer are allowed: **holds** |
| Companies lost | 7 | 7 | one more is allowed: **holds** |

Not judged: no station was left behind, and one stood without a line at the end where ten did; games with a medal 82 and 90; 21 pairs end in the same digest. The bot thinks 47 % longer in all, 81 and 119 seconds a game, with much else on the machine, and 23 % in the middle game.

27 to 7 comes by chance in less than one trial of a thousand. The first round says the same (19 to 9, 171 and 189 points) but for its two companies. **So the money that no longer goes into a second line beside its own wins medals.**

**In use since 2026-12-30:** `objective`, the window's bot and a game that is handed over play version 11, `objective-10` and `objective-8` those before it. One recorded game of the bot in use changed its meaning by it: *Rhodes Unfinished* 10 in `crates/rt3play/tests/player.rs` wins 20 months earlier, on the first day that gives a medal, and so shows no more that the bot plays on after it. Of the starts 7 to 18, which it was chosen from, seed 8 shows that now.

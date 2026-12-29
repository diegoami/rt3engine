# The bot looks round again while it has no train (v1)

**Built, not judged, and not in use.** The rule is in 331293f4, which its trial builds, and as [a patch](bot-trials/look-sooner.patch) for the day it holds.

2026-12-28, #554. **Version 9: one rule.** Until now the bot looked at the goods of all towns on the first day, and again at the end of a year in which it had built nothing. Now it does so at each quarter's beginning too, **as long as it has no train.**

## Why

[Ten years of the original](mirror-ten-years-v1.md) showed what no trial of ours had. On the first day of *South East USA* no line was worth its price; the bot bought a farm and held to that look. Two months later the same map had a line at 23 % a year, there and here alike. In fresh games of ours half begin with an industry, and in 25 of 136 the bot never had a train ([bot-first-line-v1.md](bot-first-line-v1.md)).

**A quarter** is declared: often enough for what was seen, and no more looking than a person would do.

**Seen while it was made:** from that first save of the original, seeds 0 to 2, the bot laid no line in nine of ten games before. Now it buys the farm, borrows in April 1835 and lays its first line then.

## How it is judged

*Written before any of its games was played.* [136 pairs](bot-trials/look-games.txt): 34 maps, seeds 351 to 354, on `main` 9e8d0caa, whose fresh games begin as those of the original do (`opening` 2). Version 8 with the month of the first train in its result (224ae8c1), and version 9.

1. **It does what it is for:** the games without a train bought in the first twelve months become fewer by a quarter at least.
2. **The guard:** medals worse in no more than two pairs more than better, points no more than 3 % fewer, no more than one company more lost.
3. **Where it cannot act it does not:** each game in which version 8 buys its first train in the first three months ends in the same digest.

**Not in this version:** the bar for a line, 12 % a year, on whose edge one house decided. That is another change and has its own trial, for else nobody could say which of the two did what. The same for the goal, to which the bot turned late in the first whole game in the original.

## If it holds

Version 10 has come into use since ([bot-stations-v1.md](bot-stations-v1.md)), and this trial is of the rule on version 8. The patch below puts it on version 10 and calls that 11. The two were never played together: they do different things at different times, and that they do not harm each other is an assumption. A trial of 11 against 10 on fresh seeds would show it.

`git apply docs/evidence/bot-trials/look-sooner.patch`. On version 8 the patch played the trial's bot to the same digest (*South East USA* 401 and 405, five years each) and is narrower than 331293f4 in one thing: there the rule reached the old scripts too, whose recorded games have to stay as they were, and two tests of `crates/rt3play/tests/player.rs` found it. A third, `a_medal_that_is_given_from_a_year_on_is_still_played_for_after_it`, holds one chosen game of the bot in use (*Rhodes Unfinished*, seed 10, silver); with version 9 that game is lost. It is one game and no verdict. Once the version is in use the test needs another start that shows the same, found and named as the last one was, and not a new expectation for this one.

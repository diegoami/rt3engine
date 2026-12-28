# The bot under the rules of December 2026, and the cities' offers (v1)

2026-12-28, #554. New games have track that companies share, bonuses that cities offer to who connects them ([city-bonus-v1.md](city-bonus-v1.md)), weather, and rivals of the 12th rules. The bot's version 6 knows nothing of any of it.

## Version 6 as it is, before and under the new rules

*Written before any of its games was played.* The same bot at de99c08d, whose new games do not have these rules yet, against 635caa11, where they do. 34 maps, seeds 301 to 304, which nothing was played on: 136 pairs, by [the list](bot-trials/new-rules-games.txt).
*War Effort* cannot be won in this engine yet, and *Alternate USA* has no verdict but gold, late: both are left out.

**A measurement, not a condition.** The rules are the original's and stay whatever comes out. It says how hard the games are now, and is what the next version is held against.

### What came of it

272 games ([table](bot-trials/2026-12-28-new-rules-seeds-301-304.tsv)), three parts, two compilers.

| 136 games each | Gold, silver, bronze | Points | Maps with a gold | Lost | Median fortune |
| --- | ---: | ---: | ---: | ---: | ---: |
| Without the new rules | 30, 28, 25 | 171 | 15 | 10 | $4.26M |
| With them | 27, 30, 27 | 168 | 13 | 10 | $4.45M |

Better in 15 pairs and worse in 16 (two-sided p 1.0). **The new rules make the game neither harder nor easier for this bot,** as Track C saw with version 5 over 80 pairs.

## Version 7: what a city pays comes off the line

**The rule.** A city's offer stands behind its name on the map from the day it is made. When the bot weighs a line that would connect such a city, it takes the sum off what the line costs, and reckons the return on the rest; a tenth of the cost counts whatever is paid. The line still has to pay for itself in the year, and the company has to have the whole cost, for the city pays when the track stands. That is all: no line is laid for the money alone.

**How it is judged.** *Written before any of its games was played,* with the softer guard that the orchestrator set on 2026-12-28 for a trial of many pairs. Version 6 against version 7, both under the new rules and both telling in the result what cities paid, seeds 311 to 318, which nothing was played on, by [the list](bot-trials/bonus-games.txt).

1. **It does what it is for:** on the 19 maps that begin before 1901 and on which the bot runs trains, 152 pairs, cities pay the player more often and more in all than without it.
2. **It does no harm there:** medals worse in no more than two pairs more than better, points no more than 3 % fewer, no more than one company more lost.
3. **It is nothing where there are no offers:** on the 11 maps that begin after 1909, one pair each with seed 311, the same digest.

Left out: *State of Germany* and *Southern Pacific*, where the bot lays no line; *Rhodes Unfinished* and *Chicago to New York*, which begin when offers are nearly over; *War Effort* and *Alternate USA*, as above.

**Seen before:** one pair of *Germantown*, seed 232, while it was made: silver for bronze.

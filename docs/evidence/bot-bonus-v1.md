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

### What came of it

326 games ([table](bot-trials/2026-12-28-bonus-seeds-311-318.tsv)), version 6 with the field in its result at 16465c76, and version 7 at 301dfb6f, three parts, two compilers.

| 19 maps, 152 games each | Gold, silver, bronze | Points | Lost | Median fortune | Offers paid to the player | Dollars |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Version 6 | 57, 32, 23 | 258 | 3 | $6.58M | 109 | $24.8M |
| Version 7 | 57, 28, 22 | 249 | 3 | $6.19M | **125** | **$28.5M** |

1. Cities pay it more often and more: **holds,** 16 offers and $3.7M more, of 287 that were made.
2. No harm: **missed twice.** Medals are better in 7 pairs and worse in 12, five more where two were allowed; points are 3.5 % fewer where 3 % were allowed. Companies lost are the same.
3. Nothing where there are no offers: **holds,** 11 of 11 pairs end with the same digest.

**So version 7 does not come in, and version 6 stays.** That it does harm is not shown either: 7 against 12 is what chance gives in more than one trial of three (two-sided p 0.36). But it was to show that it does none, and that it did not.

A reason that would fit, and was not tested: the sum comes off once, and the line is kept for good. A line that was not worth its cost without the gift is then taken before one that was. **Version 6 gets seven eighths of that money without looking for it,** for it connects cities anyway: $24.8M for $28.5M.


# A railway from the first year on: what it would cost the bot (v1)

2026-12-28, #554. **Thoughts and a count of games that were on record. Nothing here is built, and no game was played for it.** The question is the owner's wish to watch the bot win: a film of a company that owns factories and runs no train shows no railway.

## How it is now

Version 6 under the new rules, 136 games on 34 maps, seeds 301 to 304 ([bot-bonus-v1.md](bot-bonus-v1.md)). By the number of trains at the end of each year:

| The first train runs | Games | With a medal |
|---|---:|---:|
| in the first year | 26 | 20 |
| in the second or third | 19 | 14 |
| in the fourth to sixth | 33 | 28 |
| later | 33 | 21 |
| never | 25 | 1 |

Eight of the first 26 are *Poland* and *Japan Trembles*, which begin with trains. **So of the other 128 games 18 have a train in the first year.** The rows cannot be read as cause and effect: the bot builds a line at once where one pays, and never where it has no money.

**Why it does that.** The table of Track B's openings (seed 7, three years, no goal; `experiments/trials/first-line-2026-12-28/` on Drive) says it plainly. On the 19 maps where a line to a near town could be had, the median of what came in over three years was:

| All money into factories | A near line, the rest into factories | A near line alone |
|---:|---:|---:|
| $700K | $353K | −$9K |

The line first was as good on 1 map of 19. By the medians of each map it leaves 56 %.

## What it would cost: a guess

About half of what the first three years bring, and what those dollars would have earned after. On maps with 20 to 30 years and a goal in money that is a delay of some years, not a defeat; on short ones and on those the bot wins narrowly it is the medal. **I expect fewer golds and more silver and bronze, and a few games lost that are won now. How many I do not know:** the table has no goal in it and ends after three years, and no game with a medal at its end was played this way. On 15 of the 34 maps the table has no near line at all, since the money does not reach or the site is refused; there the rule could not be kept as it is worded.

## The style

- **`first_line`**, a field of `Style` beside `trains` and `cars`, off unless it is asked for, and said in the result's configuration, so that no such game is ever counted among the others.
- **While no train runs, the bot buys no factory** unless the best line it can find stays payable after it. It takes the line that brings most among those it can pay, even if that is less than it asks for otherwise.
- **If no line can be paid,** it does as now and tries again each month. The rule bends rather than let the company stand idle.
- **After the first train** it plays as version 6 does.

## How I would measure it

One pair for each map and seed, with and without the style, from the same commit; all maps of the usual list, four seeds that nothing was played on, 136 pairs.

1. **Does it do what it is for?** A train runs within twelve months in at least nine of ten games in which any line could be paid in that time. The month of the first train goes into the result as a field of its own; so far only the count at each year's end is there.
2. **What does it cost?** Points, medals by kind and companies lost, for all maps and for each. This is a figure to report, not a bar: the style is never the default.
3. **Without the style** nothing moves: the same digests as version 6.
4. **For the film:** the list of maps on which at least three of four seeds still win a medal with it. That is what the owner needs from it, more than the sum.

## The cheaper way, first

**Choose the game, not the bot.** Among the games on record six have trains in the first year and end in gold as they are. They can be filmed today with version 6, by map and seed (`rt3ctl experiment run --scenario MAP --seed SEED --controller objective`):

| Map | Seed | Trains at the end of years 1, 2, 3, 5 and 10 | Gold in |
|---|---:|---|---|
| *South East USA* | 301 | 3, 10, 20, 46, 60 | January 1846 |
| *South East USA* | 302 | 3, 9, 20, 47, 60 | August 1847 |
| *Texas Tea* | 302 | 3, 7, 14, 27, 48 | May 1917 |
| *Coast to Coast* | 301 | 2, 10, 20, 20, 52 | December 1909 |
| *Chicago to New York* | 302 | 1, 2, 8, 16, 37 | February 1926 |
| *Louisiana* | 302 | 1, 1, 2, 1, 11 | January 1896 |

Played again on 2026-12-28 with version 6 on `main` 3319f48f (1b3ac934): all six end in the same digest as in the measurement. **I would take *South East USA* 301:** a short game with a railway that grows from the first year to the last. *Louisiana* stays small for ten years, and *Chicago to New York* loses all of its trains in its thirteenth year and builds anew.

That is choosing from what was played, so it says nothing about how often the bot wins, and a film should say which version and seed it shows. Only if none of these is good to look at is the style worth its trial.

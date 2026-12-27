# What was tried for the scripted player and left out

2026-12-27, [#554](https://github.com/diegoami/rt3engine/issues/554). Rules that looked right and did not hold, so that they are not tried again without a new reason. All plays are of this engine by the script, `objective`, on vanilla 1.05, Normal. The trials were not kept; the numbers are.

**How a rule is judged since then:** on all 32 maps, by pairs of the same start without and with it, on seeds it was not chosen by, and by a condition written down before the result is read. A win on the maps it was made on says little: the first form below gained 5 points on 16 such maps with new seeds and lost 5 on the other 16.

Points: gold 3, silver 2, bronze 1.

## The goal's line hop by hop

Of 17 lost games in 40, eleven never finished the line the goal asks for. The script lays it only with three times its whole price in cash. Tried: lay the next hop sooner, with up to three bonds.

| When the next hop is laid | Seeds | Points | Gold | Better, worse |
| --- | --- | --- | --- | --- |
| from the second year on | 11, 12 | 84 to 85 | 21 to 19 | 7, 5 |
| if last year's profit is half its price | 11, 12 | 84 to 84 | 21 to 18 | 7, 5 |
| if it is its price | 11, 12 | 84 to 87 | 21 to 19 | 8, 4 |
| **if it is the price of all the rest** | 11, 12 | 84 to 89 | 21 to 20 | 8, 3 |
| from the fifth year on | 11, 12 | 84 to 86 | 21 to 19 | 6, 6 |
| the one in bold | 13, 14 | 76 to 85 | 19 to 21 | 6, 2 |
| **the same, the last word** | 31 to 34 | 149 to 151 | 36 to 37 | **7, 7** |

Over its 256 pairs it is better in 21 and worse in 12 (sign test 0.16; 0.05 was asked), and without the seeds it was chosen by 13 and 9 (0.52). The player's fortune at the end is better in 54 and worse in 66. **Left out.**

- The last test ran with rivals 11, `freight` 3 and `trains` 6, the others before them. What of the difference is the engine's and what is chance is not known.
- *Eastern China* had four bronzes in four with the first form and none in the last test with the one in bold, which seldom fires there.
- A poor company that lays the goal's line early has nothing left to grow with: *Chicago to New York* stays at half its revenue.

## Others, by the company's value after six years

40 or 56 starts each, seeds 11 to 14. **None of these is a count of medals.** The first one gained most here, and in 40 full games it had 62 points against 61 and two golds fewer.

| Tried | Better, worse | Mean value |
| --- | --- | --- |
| no second train on a line in its first year | 24, 12 | +22 % |
| the same for two years, against one | 5, 12 | −7 % |
| later trips reckoned at 0.35 of the first load, not 0.5 | 22, 14 | +11 % |
| goods counted for half in the plans | 22, 28 | −5 % |
| goods counted for a quarter | 26, 29 | −7 % |
| a tower and a shed counted into a line's price | 8, 27 | −32 % |
| no sheds at all | 17, 18 | +4 % |
| no bonds in the first three years, beside the first of these | 7, 23 | −22 % |
| no dividend for six years | 3, 1 | +1 % |
| the second best first line instead of the best | 16, 18 | −5 % |
| the third best | 17, 19 | +3 % |

## What was found on the way

- **Passengers carry the maps the script wins.** They bring 64 % of the revenue of the lines of the first two years there, and 37 % on the others. The lines are as long and as dear.
- **Goods had piled up.** In a line's second year they bring 31 % of the first year's revenue, passengers 59 %.

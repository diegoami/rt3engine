# The final year the scripted player reckons with, and the money it puts by

The controller `objective` plans its work for the goal by the years that are left. Two faults were read out of recorded games. [#554](https://github.com/diegoami/rt3engine/issues/554), [#657](https://github.com/diegoami/rt3engine/issues/657).

## The date

The window says of *Coast to Coast* "Gold, book value $50M, profit $50M", "Silver from 1915", "Bronze from 1915". The gold names no year, so the player took the 30th year after the start, 1925. The scenario is lost as 1916 begins.

Seed 103 of the campaign of 81b6df2, replayed to the same digest: New York to Minneapolis stood, book value $86.5M, profit $94.7M. Only Minneapolis to Seattle was missing. It would have cost $3.9M in January 1915. The company laid 31 other lines from 1912 to 1915 and ended with $5.7M in cash.

On ten of the 32 maps the best medal names no year and another medal's year is not the 30th after the start.

| Map | Start | The window's year | Reckoned with |
| --- | --- | --- | --- |
| *South East USA* | 1835 | 1850 | 1865 |
| *Coast to Coast* | 1895 | 1915 | 1925 |
| *Russia* | 1858 | 1878 | 1888 |
| *Italy* | 1946 | 1970 | 1976 |
| *Chicago to New York* | 1905 | 1930 | 1935 |
| *Germany* | 1877 | 1902 | 1907 |
| *East of Mississippi* | 1990 | 2015 | 2020 |
| *Mississippi Valley* | 1900 | 1925 | 1930 |
| *Pacific NW* | 1930 | 1956 | 1960 |
| *Crossing the Alps* | 1875 | 1910 | 1905 |

**The correction (D):** where the medal it goes for names no year, the first year another medal names counts. The map's own date of the loss, which the window does not show, is not used.

### D alone: did not pass

Ten maps, seeds 7 to 10, 40 pairs, against main with `trains` 8 (064e4a5). Declared before: it goes to fresh seeds if companies lost are not more and golds not fewer.

| | Without | With D |
| --- | ---: | ---: |
| Points (3, 2, 1) | 56 | 60 |
| Golds | 13 | 12 |
| Maps with a gold | 5 | 6 |
| Companies lost | 3 | 3 |

Medals are better in 5 games and worse in 4, the player's fortune better in 11 and worse in 26 (sign test 0.02). One gold fewer: **it did not go to fresh seeds.**

## The money put by

From nine years before the date the player puts by all that the rest of the goal's work costs, and lets nothing else be built.

- *Coast to Coast*, seed 8, with D: 7 trains from January 1907 to January 1913, while its cash grew from $0.5M to $4.2M. It laid New York to Minneapolis in January 1914 and Minneapolis to Seattle never.
- *South East USA*, seed 10, with D: the goal is 5,000 miles of track. It waited until all the missing miles could be paid at once, and ended with $12.9M in cash, 1,988 miles and 12 trains of 57. With the wrong date it had come to 4,676 miles.

**The rule (M):** money that is put by for the goal's work may go into a line or a train that brings it back before the date. The test is the one the player has for goals of cash: net a year × (years left − 0.5) × 0.5 above the price. No new number.

## Declared for D and M together

Written on 2026-12-27 while the first round played and before any of it was read.

1. **Choosing round:** all 32 maps, seeds 7 to 10, 128 pairs, D and M together against main with `trains` 8. It passes if medals are better in more games than worse, companies lost are not more, and golds and maps with a gold not fewer.
2. **Last word, only if 1 passes, once:** all 32 maps, seeds 131 to 138, 256 pairs. Both go in if medals are better by the sign test, one-sided, under 0.05, companies lost are not more, and golds and maps with a gold not fewer.
3. The player's fortune is reported and does not decide. No partial result is looked at. If a condition fails, D and M both stay out.

Noted and not mixed in: track for a goal of miles laid as the money comes, and not all at once.

### 1. The choosing round: passed

Seeds 7 to 10, 32 maps, 128 pairs. The games are on Drive under `experiments/trials/2026-12-27-date-and-money-seeds-7-10/`.

| | Without | With D and M |
| --- | ---: | ---: |
| Points (3, 2, 1) | 203 | 216 |
| Golds | 48 | 53 |
| Maps with a gold | 20 | 22 |
| Companies lost | 13 | 12 |

Medals are better in 14 games and worse in 6 (sign test, two-sided 0.115), the player's fortune better in 51 and worse in 47. One game was cut off at 500 seconds while the test suite ran beside it, and was played again whole before anything was judged. The last word on seeds 131 to 138 was started after this.

### 2. The last word: passed, narrowly

Seeds 131 to 138, 32 maps, 256 pairs, once. On Drive under `experiments/trials/2026-12-27-date-and-money-seeds-131-138/`.

| | Without | With D and M |
| --- | ---: | ---: |
| Points (3, 2, 1) | 423 | 443 |
| Golds | 107 | 109 |
| Silvers | 32 | 37 |
| Bronzes | 38 | 42 |
| Games without a medal | 79 | 68 |
| Maps with a gold | 21 | 22 |
| Companies lost | 21 | 20 |

Medals are better in 22 games and worse in 11, one-sided 0.040. All conditions hold: **D and M are in**, for `objective` and `freight`. The controller `scripted` plays as before.

What stands beside it, and did not decide:

- **The gain is in medals won at all, not in golds.** Two golds more in 256 games can be chance.
- **The player's fortune is better in 82 games and worse in 104** (two-sided 0.12). On the ten maps whose date changed it is better in 22 and worse in 51 (0.001): the player works for the medal earlier and earns less. There one company more was lost, 7 to 8, and golds went from 29 to 32.
- On the other 22 maps, where M alone can tell, medals are better in 9 games and worse in 5, which says nothing yet by itself, and golds went from 78 to 77.
- Both rounds were played on `money` 3 and `freight` 4. Main has since gone on to later rules.
- M spends more on the player's own estimate of what a line will bring, and that estimate rests in part on what no person can read in the window. When the estimate changes, M is to be measured again.

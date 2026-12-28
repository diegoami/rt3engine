# The campaign of 27 December, second: mines before lines, and trains judged by their account

*These are games of rt3engine. No game of this bot was played in the original or in OpenRT3 yet: [what was checked where](evidence/bot-against-lab-v1.md#our-claims-and-where-they-were-checked).*

Source `81b6df21c16af73377a9c1dcb98319721308ce6b`, `objective` (it sees what a person sees), 32 freight scenarios, seeds 101 to 110, which no rule was chosen by, *Normal*, vanilla 1.05. All 320 starts are accounted for, none crashed. 56 minutes on four workers, the recordings with it.

Boot: `bridges` 2, `events` 3, `freight` 4, `level` 1, `money` 3, `opening` 1, `rivals` 11, `rules` 11, `services` 1, `towns` 2, `trains` 7.

**Gold 125, silver 52, bronze 48, no medal 95.** Gold at least once on 22 of the 32 maps, a medal on 27. 23 companies were wound up. The first campaign of the day ([its page](experiments-campaign-sizes.md)) had 98, 33, 41 and 148, gold on 15 maps, and 51 wound up. Its starts were others, and the engine has changed since as well, so not all of the difference is the player's. What the two new rules bring by themselves was measured by pairs of the same start: [a mine before a line](experiments-tried.md#a-mine-before-a-line), [the trains' account](evidence/bot-trains-v1.md).

The best win of each map is recorded, was played again and came to the same state: 27 of 27. They and all results are private, under `rt3engine/experiments/2026-12-27-accounts-81b6df21`. [How to watch one](experiments.md#watch-a-win). The best of all campaigns are in [issue #657](https://github.com/diegoami/rt3engine/issues/657).

| Scenario | Gold | Silver | Bronze | No medal | Wound up | The first campaign: gold / silver / bronze / none | Median personal net worth, $ | Recorded |
| --- | ---: | ---: | ---: | ---: | ---: | --- | ---: | --- |
| East Coast, USA | 10 | 0 | 0 | 0 | 0 | 10 / 0 / 0 / 0 | 4,579,754 | gold in February 1842, seed 109, 643 orders |
| Eastern Canada | 10 | 0 | 0 | 0 | 0 | 9 / 1 / 0 / 0 | 13,988,052 | gold in February 1910, seed 104, 903 orders |
| Ireland | 10 | 0 | 0 | 0 | 0 | 5 / 2 / 0 / 3 | 4,228,564 | gold in December 1890, seed 102, 1,383 orders |
| Third Republic | 10 | 0 | 0 | 0 | 0 | 9 / 0 / 0 / 1 | 4,907,562 | gold in February 1883, seed 105, 780 orders |
| Crossing the Alps | 9 | 1 | 0 | 0 | 0 | 10 / 0 / 0 / 0 | 7,565,899 | gold in November 1900, seed 108, 750 orders |
| Italy | 9 | 1 | 0 | 0 | 0 | 3 / 3 / 0 / 4 | 4,564,124 | gold in November 1965, seed 110, 1,149 orders |
| Louisiana | 9 | 0 | 0 | 1 | 0 | 7 / 0 / 0 / 3 | 9,023,322 | gold in December 1894, seed 103, 2,014 orders |
| Mississippi Valley | 7 | 2 | 1 | 0 | 0 | 1 / 4 / 1 / 4 | 15,070,085 | gold in September 1923, seed 108, 2,393 orders |
| New Beginnings | 6 | 4 | 0 | 0 | 0 | 0 / 0 / 0 / 10 | 25,303,606 | gold in September 2018, seed 109, 1,002 orders |
| British Isles | 5 | 5 | 0 | 0 | 0 | 10 / 0 / 0 / 0 | 13,758,595 | gold in December 1847, seed 102, 1,108 orders |
| South East USA | 8 | 0 | 1 | 1 | 0 | 10 / 0 / 0 / 0 | 5,557,345 | gold in August 1846, seed 104, 865 orders |
| Argentina Opens Up | 7 | 1 | 0 | 2 | 1 | 0 / 1 / 5 / 4 | 26,460,605 | gold in June 1899, seed 102, 1,511 orders |
| Central Pacific | 7 | 1 | 0 | 2 | 0 | 7 / 2 / 0 / 1 | 3,151,158 | gold in February 1871, seed 104, 881 orders |
| Chicago to New York | 3 | 5 | 2 | 0 | 0 | 4 / 1 / 2 / 3 | 4,928,964 | gold in October 1927, seed 109, 1,562 orders |
| Russia | 2 | 7 | 0 | 1 | 0 | 0 / 10 / 0 / 0 | 10,938,586 | gold in July 1877, seed 106, 1,620 orders |
| South East Australia | 2 | 5 | 3 | 0 | 0 | 0 / 0 / 2 / 8 | 1,226,038 | gold in December 1971, seed 107, 1,354 orders |
| Germantown | 1 | 7 | 0 | 2 | 1 | 2 / 6 / 0 / 2 | 12,361,301 | gold in December 1872, seed 109, 1,624 orders |
| Dutchlantis | 1 | 4 | 5 | 0 | 0 | 0 / 0 / 4 / 6 | 10,906,721 | gold in December 2049, seed 105, 1,260 orders |
| Rhodes Unfinished | 1 | 6 | 0 | 3 | 0 | 0 / 0 / 1 / 9 | 7,145,507 | gold in October 1926, seed 108, 1,324 orders |
| Spanish Mainline | 5 | 0 | 0 | 5 | 1 | 2 / 0 / 0 / 8 | 1,328,286 | gold in December 1894, seed 105, 1,709 orders |
| Britain | 0 | 0 | 10 | 0 | 0 | 9 / 0 / 1 / 0 | 7,164,823 | bronze in December 1865, seed 103, 1,269 orders |
| Germany | 0 | 0 | 10 | 0 | 0 | 0 / 2 / 8 / 0 | 14,946,024 | bronze in December 1902, seed 107, 2,013 orders |
| Tex-Mex | 0 | 0 | 10 | 0 | 0 | 0 / 0 / 10 / 0 | 26,567,410 | bronze in December 2018, seed 107, 1,268 orders |
| Eastern China | 2 | 1 | 0 | 7 | 0 | 0 / 0 / 0 / 10 | 2,193,319 | gold in July 1979, seed 109, 1,763 orders |
| Japan Trembles | 0 | 2 | 3 | 5 | 0 | 0 / 1 / 4 / 5 | 2,542,782 | silver in December 1985, seed 103, 807 orders |
| Orient Express | 0 | 0 | 3 | 7 | 0 | 0 / 0 / 0 / 10 | 7,152,648 | bronze in December 1913, seed 104, 1,844 orders |
| Texas Tea | 1 | 0 | 0 | 9 | 7 | 0 / 0 / 0 / 10 | 13,439 | gold in March 1918, seed 109, 1,729 orders |
| California Island | 0 | 0 | 0 | 10 | 0 | 0 / 0 / 0 / 10 | 2,865,432 | - |
| Coast to Coast | 0 | 0 | 0 | 10 | 0 | 0 / 0 / 0 / 10 | 4,679,281 | - |
| East of Mississippi | 0 | 0 | 0 | 10 | 0 | 0 / 0 / 3 / 7 | 9,449,356 | - |
| Pacific NW | 0 | 0 | 0 | 10 | 3 | 0 / 0 / 0 / 10 | 1,732,144 | - |
| Poland | 0 | 0 | 0 | 10 | 10 | 0 / 0 / 0 / 10 | 135,525 | - |

## What stands out

- ***Britain*: nine golds then, none now.** Its gold asks for trains of 12 mph on average, and the player buys slower and longer ones since it reckons with what comes in a year. A rule for that is being tried.
- **No medal in ten starts** on *California Island*, *Coast to Coast*, *East of Mississippi*, *Pacific NW* and *Poland*.
- ***Pacific NW*, *Japan Trembles*, *South East Australia*:** in three games that were read the company owned mines and farms for years before it had a railway. A railway first, where the medals ask for one, is tried next.
- **Easier here than in the original, as this was written:** a short line between two near towns brought some 40 % more. *Since found:* a part was where a new building stands in the original's list (`freight` 5), and with twelve games of the original no difference is shown any more ([income-of-a-line-v1.md](evidence/income-of-a-line-v1.md)). Lines for goods lie within 6 %. *Trains* 8 will change what lines bring once more.

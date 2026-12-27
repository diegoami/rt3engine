# Vanilla 1.05 campaign with rival network growth

Source `5cad4ef13edcb58f6088647b64dd8a664e08fac8`, Normal difficulty, frozen `scripted` controller, 32 standard freight scenarios and seeds 7 through 16. Accounted for 320 of 320 starts. The historical campaign uses a separate build and table. [Historical campaign](experiments-campaign.md)

Observed boot versions `bridges=1`, `costs=1`, `events=1`, `express=1`, `freight=1`, `industry=1`, `level=1`, `market=1`, `money=2`, `pull=1`, `rivals=7` where enabled, `rules=10`, `standing=1`, `territories=1`, `towns=2`, `trains=4`.

**The difference from the historical campaign (201 gold, 48 silver, 22 bronze, 49 without) is not the level's alone:** trains are billed weekly and brake as the original's do, and other companies grow by other rules. What each of these does was not taken apart. These rules are out of date already: since then `rivals` is 9, `events` 3, and lakes and rivers are water (`bridges` 2). The next grid is played after new games open as the original's ([#616](https://github.com/diegoami/rt3engine/issues/616)) and trains need towers and sheds.

The game team continues tuning rival growth in [#538](https://github.com/diegoami/rt3engine/issues/538). This grid measures the pinned rivals-7 release.

Gold 167 (52.2%). Silver 38 (11.9%). Bronze 19 (5.9%). Loss 96 (30.0%). Pending 0 (0.0%). Unsupported 0 (0.0%). Error 0 (0.0%). Crash 0 (0.0%).

Review flags mark a finishing check that disagreed with the medal or a reported omitted event effect. The private campaign archive holds each finish date, financial result and boot.

| Scenario | Starts | Gold | Silver | Bronze | Loss | Pending | Unsupported or failed | Earliest award | Median cash | Median bond debt | Median personal net worth | Review flags |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| Eastern Canada | 10/10 | 10 | 0 | 0 | 0 | 0 | 0 | March 1897 | $2,070,599 | $5,000,000 | $15,031,300 | 0 |
| Italy | 10/10 | 2 | 8 | 0 | 0 | 0 | 0 | July 1967 | $4,098,004 | $0 | $3,835,128 | 1 |
| Rhodes Unfinished | 10/10 | 6 | 0 | 1 | 3 | 0 | 0 | May 1923 | $2,374,570 | $6,500,000 | $11,122,261 | 4 |
| Louisiana | 10/10 | 10 | 0 | 0 | 0 | 0 | 0 | December 1890 | $29,963,783 | $0 | $15,311,372 | 6 |
| Crossing the Alps | 10/10 | 0 | 10 | 0 | 0 | 0 | 0 | December 1910 | $13,375,335 | $0 | $9,937,180 | 0 |
| Eastern China | 10/10 | 0 | 1 | 2 | 7 | 0 | 0 | December 1983 | -$379,861,728 | $2,000,000 | $1,341,344 | 10 |
| Ireland | 10/10 | 10 | 0 | 0 | 0 | 0 | 0 | December 1890 | $30,927,442 | $0 | $10,773,677 | 0 |
| Argentina Opens Up | 10/10 | 9 | 1 | 0 | 0 | 0 | 0 | July 1898 | $2,007,672 | $10,000,000 | $44,239,159 | 0 |
| Spanish Mainline | 10/10 | 2 | 2 | 1 | 5 | 0 | 0 | December 1895 | $938,826 | $7,500,000 | $898,982 | 0 |
| Dutchlantis | 10/10 | 0 | 1 | 1 | 8 | 0 | 0 | December 2050 | -$81,612 | $625,000 | $46,564 | 0 |
| Coast to Coast | 10/10 | 10 | 0 | 0 | 0 | 0 | 0 | October 1904 | $4,084,873 | $3,000,000 | $9,467,212 | 0 |
| Chicago to New York | 10/10 | 6 | 4 | 0 | 0 | 0 | 0 | January 1918 | $5,991,875 | $0 | $8,868,635 | 10 |
| East Coast, USA | 10/10 | 10 | 0 | 0 | 0 | 0 | 0 | August 1837 | $14,356,157 | $0 | $4,341,600 | 0 |
| Japan Trembles | 10/10 | 0 | 0 | 1 | 9 | 0 | 0 | December 1985 | $1,791,900 | $10,000,000 | $2,742,038 | 10 |
| Pacific NW | 10/10 | 0 | 0 | 0 | 10 | 0 | 0 | — | $629,564 | $4,750,000 | $894,600 | 0 |
| Central Pacific | 10/10 | 10 | 0 | 0 | 0 | 0 | 0 | December 1871 | $4,927,943 | $0 | $5,676,226 | 0 |
| South East USA | 10/10 | 10 | 0 | 0 | 0 | 0 | 0 | April 1841 | $4,281,965 | $0 | $4,912,172 | 0 |
| Russia | 10/10 | 10 | 0 | 0 | 0 | 0 | 0 | November 1871 | $7,965,220 | $0 | $10,192,930 | 0 |
| Germany | 10/10 | 5 | 5 | 0 | 0 | 0 | 0 | May 1886 | $193,200,251 | $0 | $45,197,956 | 0 |
| East of Mississippi | 10/10 | 0 | 5 | 0 | 5 | 0 | 0 | December 2015 | $1,939,998 | $4,000,000 | $2,364,845 | 0 |
| Orient Express | 10/10 | 0 | 0 | 0 | 10 | 0 | 0 | — | $2,209,027 | $5,250,000 | $5,385,532 | 0 |
| Tex-Mex | 10/10 | 0 | 0 | 10 | 0 | 0 | 0 | December 2018 | $8,499,482 | $0 | $19,265,445 | 0 |
| Germantown | 10/10 | 9 | 1 | 0 | 0 | 0 | 0 | December 1864 | $3,655,860 | $8,000,000 | $7,613,903 | 0 |
| South East Australia | 10/10 | 0 | 0 | 2 | 8 | 0 | 0 | December 1975 | $168,546 | $0 | $361,334 | 0 |
| Texas Tea | 10/10 | 8 | 0 | 0 | 2 | 0 | 0 | April 1915 | $14,770,809 | $0 | $18,155,121 | 9 |
| Third Republic | 10/10 | 10 | 0 | 0 | 0 | 0 | 0 | January 1881 | $2,241,288 | $6,500,000 | $5,575,658 | 0 |
| Britain | 10/10 | 10 | 0 | 0 | 0 | 0 | 0 | March 1842 | $1,392,122 | $4,250,000 | $1,403,970 | 0 |
| British Isles | 10/10 | 10 | 0 | 0 | 0 | 0 | 0 | December 1843 | $5,983,026 | $0 | $16,516,304 | 0 |
| Mississippi Valley | 10/10 | 10 | 0 | 0 | 0 | 0 | 0 | December 1915 | $3,318,713 | $10,000,000 | $15,393,646 | 2 |
| California Island | 10/10 | 0 | 0 | 0 | 10 | 0 | 0 | — | $747,421 | $0 | $1,605,432 | 10 |
| New Beginnings | 10/10 | 0 | 0 | 1 | 9 | 0 | 0 | December 2021 | $1,062,755 | $6,250,000 | $4,440,572 | 0 |
| Poland | 10/10 | 0 | 0 | 0 | 10 | 0 | 0 | — | -$1,996,520 | $500,000 | $94,390 | 0 |

All ten Eastern Canada starts earned gold with the required connections intact at finish. The rules in this build judge new track after the clock advances. [Rules evidence](evidence/scenario-rules-v1.md#when-a-build-is-judged)

**Medals that a rival can win for the person.** As in the original, *Central Pacific*, *Chicago to New York*, *Coast to Coast*, *Crossing the Alps*, *Dutchlantis*, *East Coast, USA*, *East of Mississippi*, *Germantown*, *Germany*, *Go West!*, *Mexico* (bronze), *Russia* and *War Effort* test every company for a medal, so an award there counts for a guide only if its news names the person's company. *New Beginnings* tested every player until `rules` 11, against the original ([Whom a medal goes to](evidence/named-maps-v1.md#whom-a-medal-goes-to-604)).

## Most frequent unfinished gold objectives

- **California Island.** Fortune of your own (10 starts).
- **California Island.** towns joined (10 starts).
- **Crossing the Alps.** weapons to Munich Ter (10 starts).
- **Japan Trembles.** clothing to Niigata (10 starts).
- **Japan Trembles.** meat to Niigata (10 starts).
- **New Beginnings.** Fortune of your own (10 starts).
- **Orient Express.** Fortune of your own (10 starts).
- **Orient Express.** Istanbul to Vienna (10 starts).
- **Pacific NW.** furniture to Seattle (10 starts).
- **Pacific NW.** meat to Seattle (10 starts).
- **Poland.** Fortune of your own (10 starts).
- **Poland.** Industry profit (10 starts).

## Reported event omissions

- `destroy-track` (224 occurrences).
- `destroy-trains` (216 occurrences).
- `confiscate-trains` (29 occurrences).
- `confiscate-stations` (19 occurrences).
- `confiscate-track` (19 occurrences).
- `destroy-all` (10 occurrences).
- `destroy-stations` (10 occurrences).

## Campaign capacity

The full run took 3.66 hours elapsed and 4.50 CPU hours. Peak RSS was 789.4 MiB. The observed pace was 87.5 starts per hour, equivalent to a projected 2,100 starts over 24 hours at the same pace. Wall time includes the documented pauses for the installation-backed merge gates.

## Slowest starts

| Scenario | Seed | Elapsed seconds | Strategy seconds | Simulation seconds | Result |
| --- | ---: | ---: | ---: | ---: | --- |
| New Beginnings | 10 | 2696.90 | 2651.50 | 42.24 | loss |
| New Beginnings | 9 | 2696.32 | 2637.55 | 51.88 | loss |
| New Beginnings | 8 | 1701.66 | 1644.50 | 53.33 | bronze |
| Argentina Opens Up | 8 | 1616.87 | 82.44 | 1533.29 | silver |
| Argentina Opens Up | 10 | 1606.40 | 74.02 | 1528.87 | gold |

Single-start elapsed time includes contention with other workers and tests. [Planner performance issue](https://github.com/diegoami/rt3engine/issues/596)

**The simulation time of *Argentina Opens Up* is not the program's.** The campaign's source, built and run again alone on 2026-12-26, simulates seed 8 in 7.3 s. Seeds 8 and 10 are both late by some 1,525 s: most likely the machine stood still for as long. Times are taken by the wall clock.

The separate seed-9 `objective` recording earned gold in May 1899. All five connections held, and the independent replay matched 474 orders. [Eastern Canada rules-10 replay](walkthroughs/eastern-canada.md#rules-10-replay)

All ten frozen Chicago starts took the default wartime answer that reported omitted confiscation effects. Their 6 native gold and 4 silver verdicts carry review flags. The troop-pledge replay below followed the other displayed choice and verified its freight request.

## Chicago confirmation

A separate seed-8 `objective` recording with six cars and the displayed troop pledge finished gold in January 1921. The replay matched 989 orders and state `2b59d2b2464d54714e38c88079d0e207cecff99943c039a83d4bb9b81d0a4e3b`. The engine reported no omitted event effects. The recording is on private Drive.

After railway transfers landed, the `c157efbc` release reopened the pinned Normal Chicago recording using its original boot. Its 989 orders matched state `2b59d2b2464d54714e38c88079d0e207cecff99943c039a83d4bb9b81d0a4e3b`. [Transfer implementation](https://github.com/diegoami/rt3engine/pull/610)

## Separate Chicago trials after railway transfers

Two seed-8 `objective` trials on `c157efbc8b0f44efaa4c12b329c687796cc1fd63` used six cars, Normal difficulty and `events=3`, `rules=10`, `rivals=7` and `trains=4`. They shared the starting settings and selected different displayed wartime answers.

- **Default displayed answer.** The opt-in planner panicked at a missing owned station in January 1918. The accepted prefix of 862 orders was replayed from the original boot. [Station-cache issue](https://github.com/diegoami/rt3engine/issues/618)
- **Troop pledge.** Gold in January 1921. The result recorded 51 of 50 automobiles. Replay matched 989 orders with 0 reported omitted effects.

A separate default-answer run on the station-cache fix source `b9a83854cd9ca95ba195eb96287fc92354de8975` reached gold in January 1926. Its replay matched 1,563 orders.

## Crossing the Alps policy comparison

The campaign baseline and the opt-in `freight` trials shared the pinned build, Normal boot and starting parameters. The goal requires 30 weapon loads to the Munich territory.

| Seed | Scripted | Freight |
| ---: | --- | --- |
| 7 | silver, 15 loads | silver, 26 loads |
| 8 | silver, 27 loads | gold, 32 loads |

Seed 8 earned recorded gold in June 1906. The replay matched 824 orders and state `a69475785b87187e8c4fa0fd2bbc9788459b5b5ce6ce09e31630c1374edc5d25`. It reported no omitted event effects. [Normal Alps walkthrough](walkthroughs/crossing-the-alps-normal.md)

## Pacific NW policy comparison

The frozen policy earned no medal in ten campaign starts. The table compares its seed-7 and seed-8 results with the two opt-in policies on the same Normal build. Seattle bronze requires 100 furniture loads and 70 meat loads.

| Seed | Controller | Result | Finish | Furniture to Seattle | Meat to Seattle | Livestock from US | Bond debt |
| ---: | --- | --- | --- | ---: | ---: | ---: | ---: |
| 7 | `scripted` | loss | January 1943 | 0 | 0 | 0 | $250,000 |
| 7 | `objective` | loss | January 1956 | 0 | 16 | 164 | $10,000,000 |
| 7 | `freight` | loss | January 1956 | 32 | 58 | 201 | $10,000,000 |
| 8 | `scripted` | loss | January 1956 | 1 | 3 | 21 | $8,000,000 |
| 8 | `objective` | loss | January 1956 | 0 | 0 | 44 | $8,500,000 |
| 8 | `freight` | loss | January 1955 | 0 | 0 | 7 | $1,250,000 |

Both opt-in policies lost on the two starts. On seed 7, `freight` reached 32 furniture and 58 meat loads and finished 68 furniture and 12 meat loads short of bronze. On seed 8, its company lost before the scenario deadline.

[Pacific NW supply and financing issue](https://github.com/diegoami/rt3engine/issues/615)

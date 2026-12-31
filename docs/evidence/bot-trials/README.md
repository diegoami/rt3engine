# The trials of the scripted player's rules, game by game

One table for each trial of [bot-trains-v1.md](../bot-trains-v1.md), where the conditions stand as they were declared
before play, and the reasoning. All: vanilla 1.05, *Normal*, new games, `rt3ctl experiment run`, `rivals` 11; `objective`
unless it says `scripted`. Columns: map, seed, rule, result, the player's fortune, the month the company was
lost, the digest of the last state. A blank in a map's name is written `_`.

| Table | Program without, and with | `trains`, `freight` | Verdict |
| --- | --- | --- | --- |
| `train-rules-seeds-7-10` | e7b5590, and the same with A, B or both behind a switch that was not kept; both together are 19089c63 | 6, 3 | A and B is chosen |
| `train-rules-seeds-25-28` | the same, both together | 6, 3 | **missed**: medals better 33, worse 21, p 0.067 where 0.05 was asked |
| `train-rules-scripted-seeds-25-28` | the same, `scripted` | 6, 3 | shown beside it, decides nothing |
| `train-rules-seeds-51-58` | 69199bb5, and 77b2d51b. Without: `../bot-trains-v1-seeds-51-58-without.tsv`, played by the orchestrator | 6, 3 | **all four conditions met**, taken in #655 |
| `speed-seeds-7-10` | 91b26221, and the same with S, T or U behind a switch that was not kept | 7, 3 | U is chosen |
| `speed-seeds-61-68` | 8cbd1af0, and 1c42b64c. With six maps more, seed 61, whose goals name no speed | 7, 4 | **missed**: medals better 8, worse 2, p 0.055 where 0.05 was asked |
| `speed-seeds-111-126` | 064e4a50, and the same with `speed.patch` | 8, 4 | **left out for good**: medals better 18, worse 6, p 0.011, but 2 companies lost for 1 where no more was allowed |
| `place-seeds-7-10` | 8cbd1af0, and the same with `place.patch` | 7, 4 | left out: 207 to 205 points, 18 to 17 maps with a gold |
| `double-count-seeds-7-10` | 8cbd1af0, and the same with `double-count.patch` | 7, 4 | left out: 207 to 205 points, 18 to 17 maps with a gold |
| `station-size-seeds-7-10` | a2c775a9, and the same with `station-size.patch` | 8, 4 | left out: 203 to 192 points, 20 to 15 maps with a gold |
| `reachable-speed-seeds-7-10` | a2c775a9, and a648f880 with `reachable-speed.patch`; between the two nothing that plays differs | 8, 4 | left out: 12 and 12 points, no medal moved |
| `first-line-seeds-7-10` | a2c775a9, and the same with `first-line.patch` | 8, 4 | left out: 203 to 207 points, but 20 to 18 maps with a gold |
| `ninety-trains-seeds-7-10` | a2c775a9, and the same with `--trains 90` | 8, 4 | left out: 203 to 207 points, but fortunes higher in 30 games and lower in 37 |
| `blinkers-seeds-7-10` | a2c775a9, and the same with `blinkers.patch` and `BLINKERS` 1, 2 or 12 ([bot-blinkers-v1.md](../bot-blinkers-v1.md)) | 8, 4 | a measurement: 48 golds, and 39, 44 and 40 |
| `strict-seeds-7-10` | without: those of `blinkers-seeds-7-10`; with: a2c775a9 and the bot's version 2 (27e552cc plays the same, compared in six games) | 8, 4 | a measurement: 48 golds and 36 |
| `rules-again-seeds-7-10` | eca0d76e, and the same with `rules-again.patch` and `TRIED` one of `mine`, `account`, `rights` (each takes a rule away) or `loads` (puts F in) ([bot-rules-again-v1.md](../bot-rules-again-v1.md)) | 8, 5 | the account helps, the mine before a line does not, F passes its first test; the rights' fault is mended, but not by its whole condition |
| `joined-scripted-seeds-7-18` | `scripted`: 5369a82e, and b35c0793 on Track C's 2ceb902c ([bot-joined-v1.md](../bot-joined-v1.md)) | 8 and 9, 5 | shown, decides nothing: what building to look was worth |
| `houses-starts-seeds-7-18` | b0d3e9a0, `scripted` and `objective` ([bot-houses-v1.md](../bot-houses-v1.md)) | 9, 5 | shown, decides nothing: twelve starts where houses stand in the way |
| `houses-joined-seeds-7-10` | b0d3e9a0 with `houses-round.patch`, and the same with `RT3_BOT_JOINED` ([bot-houses-v1.md](../bot-houses-v1.md)) | 9, 5 | left out but where the map asks for it: better in 9, worse in 30 |
| `mine-seeds-71-78` | b0d3e9a0 with `houses-round.patch`, and the same with `RT3_BOT_NO_MINE_FIRST` ([bot-rules-again-v1.md](../bot-rules-again-v1.md)) | 9, 5 | the last word: the rule stays, 52 better and 53 worse without it |
| `rights-seeds-211-218` | b0d3e9a0, and ab494610, all three rules ([bot-rights-v1.md](../bot-rights-v1.md)) | 9, 5 | missed by one point and one game |
| `rights-seeds-221-228` | b0d3e9a0, and 58211f84, rights for the goal's lines alone ([bot-rights-v1.md](../bot-rights-v1.md)) | 9, 5 | missed by one game |
| `rights-seeds-231-238` | b0d3e9a0, and b557d32f, offers and the last station ([bot-rights-v1.md](../bot-rights-v1.md)) | 9, 5 | missed on *Rhodes Unfinished*, by the station |
| `rights-seeds-251-258` | b0d3e9a0, and fbc25d94, what is offered for a line alone ([bot-rights-v1.md](../bot-rights-v1.md)) | 9, 5 | **both conditions met**, version 6 |
| `new-rules-seeds-301-304` | version 6 at de99c08d without the rules of December 2026, and at 635caa11 with them ([bot-bonus-v1.md](../bot-bonus-v1.md)) | 9, 5 | a measurement: 171 and 168 points |
| `bonus-seeds-311-318` | 16465c76, and 301dfb6f, what a city pays off a line's cost ([bot-bonus-v1.md](../bot-bonus-v1.md)) | 9, 5 | **missed**: more from the cities, but better in 7 and worse in 12 |
| `wire-seeds-321-328` | 1b3ac934, and 28a63774, a wire over the bot's railway ([bot-wire-v1.md](../bot-wire-v1.md)) | 9, 5 | **holds**: better in 2 and worse in 1, but only 7 of 144 games change |
| `mirrored-seeds-331-334` | 4f1009c0, played straight and by the mirror ([bot-mirrored-v1.md](../bot-mirrored-v1.md)) | 9, 5 | **missed**: better in 14, worse in 19, four companies more lost |
| `stations-seeds-421-424` | 11ce940d, version 8 against `objective-10`, which takes a line's new stations back with it ([bot-stations-v1.md](../bot-stations-v1.md)) | 8, 10 | **holds**: better in 7, worse in 6, one company fewer lost; stations without a line 218 and 0 |
| `branch-seeds-443-446` | dbd84e91, version 10 against `objective-11`, whose lines leave its own track where that is worth it ([bot-branch-v1.md](../bot-branch-v1.md)) | 10, 11 | **missed** by one company: better in 19, worse in 9, points 171 and 189, companies lost 13 and 15 |
| `branch-seeds-453-456` | 6a2ad630, the second round, with a mend: what cannot be taken back is no longer left | 10, 11 | **holds**: better in 27, worse in 7, points 166 and 197, companies lost 7 and 7 |
| `stops-seeds-447-450` | 38dc2c40, version 11 against `objective-12`, which puts stations at industry by its own track ([bot-stops-v1.md](../bot-stops-v1.md)) | 11, 12 | **holds**, narrowly: better in 7, worse in 8, points 187 and 182, companies lost 13 and 14; 3.7 such stations a game |
| `yield-seeds-457-460` | 92f905b6, version 11 against `objective-13`, which reckons with what industry makes ([bot-yield-v1.md](../bot-yield-v1.md)) | 11, 13 | **missed**: better in 23, worse in 30, points 194 and 182; loads from and to industry 32 % more |
| `later-seeds-461-464` | 632b9a5d, version 11 against `objective-14`, which is 13 and reckons that a load gains half from the second year on ([bot-yield-v1.md](../bot-yield-v1.md)) | 11, 14 | **holds**: better in 25, worse in 24, points 199 and 200, companies lost 10 and 7; loads from and to industry 32 % more |

**The lists of games** that `tools/bot-versions.sh` plays, a map and a seed in a line: `rights-games.txt`, `new-rules-games.txt`, `bonus-games.txt`,
`wire-games.txt`, `look-games.txt`, `mirrored-games.txt` and `mirrored-again-games.txt`. `worth-watching.tsv` is no trial: the games of [games-worth-watching.md](../../games-worth-watching.md), which
`tools/games-worth-watching.sh` plays again.

**Not kept:** the programs with a switch, of which the page describes the forms; the yearly records of the games, which
were taken away as each ended. What each game gave at its end is kept in full only in the session that played it, until
it is on the Drive.

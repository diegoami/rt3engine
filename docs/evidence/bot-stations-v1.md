# Stations that the bot pays for and gives no line (v1)

Written before any game of the trial was played. Found by the orchestrator in *Japan Trembles*, seed 82199.

## What it is

Not a slip: it was meant so. The bot builds two stations and the line between them, reads what waits at both, and reckons again. Where the line is not worth it then, it took the track back alone, so that "the stations wait for another line". Many got none. Every other way in which a line fails (no way, too dear, too little track, no place for the second station) took the stations back already, and so did the maps that bind the company's track together.

| *Japan Trembles*, seed 82199 | Stations at the end | Without a line | They cost |
| --- | ---: | ---: | ---: |
| `scripted`, the old script (the default of `experiment run`) | 19 | 3 | $400,000 |
| `objective`, version 8: the bot in use | 15 | 1 | $100,000 |
| `objective-10` | 14 | 0 | 0 |

The report was of the old script. The bot in use has the same fault, less often. The script stays as it is, for the recorded games are played by it.

## Version 10

A line that is not kept takes its new stations with it on the same day, and the money is whole. Where houses were taken down for the station, which no undo brings back, all of it is a trial on a copy, as before where such a line failed at once. A station first and its line later is meant nowhere now, so nothing has to be given up within a year.

For the trial it is played as `--controller objective-10` alone, and `objective` is version 8 as before. What the bot remembers did not change.

## The trial

The same commit for both, version 8 by `objective` against version 10 by `objective-10`; 34 maps, seeds 421 to 424, which nothing was played with: 136 pairs ([the list](bot-trials/stations-games.txt)).

```sh
tools/bot-versions.sh HASH HASH docs/evidence/bot-trials/stations-games.txt PART OUT objective-10
tools/bot-judge.py part-1.tsv part-2.tsv part-3.tsv --games docs/evidence/bot-trials/stations-games.txt
```

**Version 10 comes into use if all of this holds:**

1. in no game of version 10 is a station left behind when a line is taken back (`left_behind` in the result);
2. the guard, as for every version: medals worse in no more than two pairs more than better; points (3, 2, 1) no more than 3 % fewer; no more than one company more lost.

**Told beside it, and not judged:** the stations without a line at the end, and what they cost, before and after (some lose their line otherwise: by an event, or as idle track is given up); the pairs that end in the same digest. A pair in which version 8 left no station behind and that still ends differently is looked into before the verdict is written.

It is a mend and not a search for wins. If it misses the guard it stays out, and that is told.

## What came out: it holds

2026-12-29, 272 games at 11ce940d on one machine ([table](bot-trials/2026-12-29-stations-seeds-421-424.tsv)).

| 136 pairs | Version 8 | Version 10 | Condition |
| --- | ---: | ---: | --- |
| Stations left behind when a line was taken back | 864 | **0** | none: **holds** |
| Medals better / worse | – | 7 / 6 | two more worse are allowed: **holds** |
| Points | 168 | 169 | 3 % fewer are allowed: **holds** |
| Companies lost | 10 | 9 | one more is allowed: **holds** |

Not judged:

| | Version 8 | Version 10 |
| --- | ---: | ---: |
| Stations without a line at the end | 218 of 2,891, in 59 games | **0 of 2,487** |
| They cost, at the price of that day | $25.4M | $0 |
| Games with a medal | 84 | 84 |
| Orders | 194,269 | 200,504 |

So most of the 864 did get a line later, and 218 never did: *Britain* 25, *Eastern China* and *Russia* 24 each, *Pacific NW* 21, *Germany* 19. 57 pairs end in the same digest, and in every one of the other 79 version 8 had left a station behind: nothing else changed.

**It wins no more by it.** 7 against 6 is nothing. The money that is saved is not much beside what a railway costs, and a station that stood already did make a later line cheaper. Version 10 gives 3 % more orders, for it builds and takes back again where a station stood before.

**In use since 2026-12-29:** `objective`, and with it the window's bot, plays version 10, and `objective-8` the version before it. The name `objective-10` is of the trial's commit alone. What a bot of version 8 wrote down for the mirror is not taken up by version 10: such a game goes on with the program that began it.

A game that a person hands to the bot is played by the same version. Tested on *Russia*, number 422, handed over on the 18th day of its first month with two stations of the person's own that have no line: in its six years version 8 leaves stations behind and version 10 none, and the person's two stay. They are the person's: the bot takes back only what it built itself.

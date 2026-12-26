# Whether other companies come, in the running original (v1)

For [#494](https://github.com/diegoami/rt3engine/issues/494) and the rule that [rivals-building-v1.md](rivals-building-v1.md#declared-for-a-run-of-the-original)
declares: how many companies and trains others have, in games in which the player does nothing.

## The seven quiet years

Counted in the kept saves of [town-change-observed-v1.md](town-change-observed-v1.md) (*British Isles*, January 1829, 1.05): **no other company, no train and no station, in any month of any of
the seven.** `rivals_spread`, Track A's tool, unchanged at `a0fd4ff`, run by Track C with 0 trains for each:

```text
== British Isles, 32 games
after 1 months: trains 2 to 2, the middle 2, the mean 2.0; companies 1 to 1
  7 games of the original: the mean 0.0, the engine's middle 99 % 2.0 to 2.0: REFUTED
after 6 months: trains 2 to 4, the middle 4, the mean 3.1; companies 1 to 2
  7 games of the original: the mean 0.0, the engine's middle 99 % 2.3 to 4.0: REFUTED
after 12 months: trains 4 to 4, the middle 4, the mean 4.0; companies 2 to 2
  7 games of the original: the mean 0.0, the engine's middle 99 % 4.0 to 4.0: REFUTED
```

The seven began from one save, `RT3_CONTROL_SAVE_105`. That is a new game saved at once (`tools/oracle/save_start.sh`): its two wound-up companies are the map's own, which its start
events switch off in single player. What the seven share is what a new game draws at its start.

**Why nobody came.** Of three chairmen one is the player and one is marked as not in use. The third has $150,000 and a wait of 62 days (`+0x1e5` of his record). On 1 April, the first turn of a month past it, the wait grew by
**1,680 days, five years, in all seven years.** By the reading of the program that is what follows where no first line can be laid; for want of room it would be one year. So he looked in time and found nothing.
This was found after the count, in the same saves, and is what the new games below are asked about.

## The turn of the year in nine runs

Track A's `town_turn_against_saves` at the same commit, run by Track C on the seven years and on the two of `RT3_TRACK_SAVE`. The whole output:

```text
== quiet/r1/vanilla-105/saves: 12 months found
  a year begins; trains took from or brought to []
== quiet/r2/vanilla-105/saves: 12 months found
  + FarmGrain in General England: a field fits at 0.728 of its land
  a year begins; trains took from or brought to []
== quiet/r3/vanilla-105/saves: 12 months found
  a year begins; trains took from or brought to []
== quiet/r4/vanilla-105/saves: 12 months found
  a year begins; trains took from or brought to []
== quiet/r5/vanilla-105/saves: 12 months found
  a year begins; trains took from or brought to []
== quiet/slow1/vanilla-105/saves: 12 months found
  a year begins; trains took from or brought to []
== quiet/slow2/vanilla-105/saves: 12 months found
  a year begins; trains took from or brought to []
== track/t1/vanilla-105/saves: 13 months found
  a year begins; trains took from or brought to ["Bath"]
== track/t2/vanilla-105/saves: 13 months found
  a year begins; trains took from or brought to ["Bath"]
== all
bound: tried 612 times, refuted 0 times
earned: tried 606 times, refuted 0 times
field: tried 1 times, refuted 0 times
growth: tried 612 times, refuted 0 times
off: tried 612 times, refuted 0 times
result: tried 612 times, refuted 0 times
size: tried 612 times, refuted 0 times
took: tried 606 times, refuted 0 times
```

The digests of all saves read are at the end of [town-change-long-runs-105-v1.txt](town-change-long-runs-105-v1.txt).

## New games of *British Isles*

### Result

Five games, none failed or made again, the installation unchanged after each: [rivals-new-games-105-v1.json](rivals-new-games-105-v1.json). Level *Normal*; three chairmen: the player, one in use with $150,000, one not in use; two companies wound up at the start.
**No company of another, no train, no station in any month of any game.** The one chairman in use:

| | His wait | First month's turn not before it | What followed there |
|---|---:|---|---|
| `n1` | 195 days | the 7th, day 196 | set back five years |
| `n2` | 213 days | the 8th, day 224 | set back five years |
| `n3` | 210 days | the 8th, day 224 | set back five years |
| `n4` | 77 days | the 3rd, day 84 | set back five years |
| `n5` | 141 days | the 6th, day 168 | set back five years |

Every one drew his own wait, looked at the first turn past it and at no other time, and was set back by exactly 1,680 days. With the seven quiet years that is **twelve games of twelve, by six different waits**, and none set back by one year. So he looks when the program says he does,
and on *British Isles* he finds no first line. **Why is not explained**: Track A declared two reasons and refuted both ([rivals-building-v1.md](rivals-building-v1.md)).

The engine by `rivals_spread` (`a0fd4ff`) with 0 trains in each of the five:

```text
== British Isles, 32 games
after 1 months: trains 2 to 2, the middle 2, the mean 2.0; companies 1 to 1
  5 games of the original: the mean 0.0, the engine's middle 99 % 2.0 to 2.0: REFUTED
after 6 months: trains 2 to 4, the middle 4, the mean 3.1; companies 1 to 2
  5 games of the original: the mean 0.0, the engine's middle 99 % 2.0 to 4.0: REFUTED
after 12 months: trains 4 to 4, the middle 4, the mean 4.0; companies 2 to 2
  5 games of the original: the mean 0.0, the engine's middle 99 % 4.0 to 4.0: REFUTED
```

Track A's `building_ground_against_saves --founder` (`8c87372`, unchanged) on the five starts, asked for after its rule for them was committed (`5736d0b`). Its second rule is about a start with no free pair. None is one, so **the five do not try it**:

| | Places free, of 176 | Pairs free at both ends, of 13 | A look finds one, of 10,000 |
|---|---:|---:|---:|
| `n1` | 130 | 4 | 7,297 |
| `n2` | 129 | 7 | 10,000 |
| `n3` | 130 | 4 | 7,297 |
| `n4` | 129 | 7 | 10,000 |
| `n5` | 130 | 4 | 7,307 |

The pairs of saves about each wait's end, private, for whoever reads the search for a line:

| | Before | SHA-256 | After | SHA-256 |
|---|---|---|---|---|
| `n1` | `month-6` | `0ef1330f859fe36813a153b36fb19642c440de4b43d5a5d0f850c8520732754e` | `month-7` | `b6da25c7574d61286fe6673d3bfd5f8a904919cb7111cd58a84ea5e61e55144c` |
| `n2` | `month-7` | `2178d2dc563494aa899e847775c099305a866185c87a527f8418c3e09a7fb169` | `month-8` | `922fb683591d9fa6b31616a82c7276e2cdff0f5b6dd4af534eaa0cd4cd72fa61` |
| `n3` | `month-7` | `1fcc4549719b8cd31a5603f15f070090e2b631787f77a4349f60cb130bf03274` | `month-8` | `f7fc71c70a8af19dd0be00fc1a95e2b193116ac0ccb4b8f93eb890eadcfa3d40` |
| `n4` | `month-2` | `033244006c06b4e76e172c599ea9bfb61e3084932b285e7f8ef8371d6d6e22ed` | `month-3` | `a2f2ff690e0650b5215b48c1b4a08da8aeab6d957b3288ea4c17d06a87b3e6ec` |
| `n5` | `month-5` | `a92340b84b9874f21548db7def5a9ffa8b52869ace91c83595421755259a2398` | `month-6` | `033bcb2893fc1113bfee039804a8f4f0967c5506e7371c847e64e76843e5f072` |

### Declared before they were played

- **The runs.** `n1` to `n5`: five new games of *British Isles* in 1.05 by `tools/oracle/stages/new-british-isles.txt`: the first map of the list as it is offered, the briefing's OK, the default company with what
  the game proposes, and nothing after that. Twelve months, a save at the start and as each month begins. The game asks nothing else in that time as far as is known; if a window stands in the way the run ends there, and that is said.
- **Settings**, read from each first save: the level of difficulty, the number of chairmen and which are in use, the companies wound up.
- **Counted**, by `tools/rivals-count.py`, in every save: companies beside the player's that are not wound up, trains, stations; each chairman's cash.
- **Each chairman's search.** One who is in use and is not the player has a wait from the start, 45 to 270 days by the program. At the first turn of a month that is not before it one of these follows, and the month is given:
  he **founded** a company; he was **set back one year** (no room); he was **set back five years** (no first line). `due-and-nothing` refutes the reading of when he looks.
- **What is expected** from the seven years: set back by five years in most games or all. If in some game a company is founded, the seven years were one draw among several.
- **The rule** for the engine is Track A's: after 1, 6 and 12 months the mean of the trains against `rivals_spread`. The five are given to it by themselves, not added to the seven.
- **What it cannot tell:** why no line can be laid, and other maps. A chairman marked as not in use is not one who failed.

## Who sits at the table as a game begins

Track A declared, from the program, who is in use in new games of six maps and with what money ([rivals-building-v1.md](rivals-building-v1.md)). Each was begun by *New Scenario* with the setup screen as it opens, 1.05, level *Normal*, and saved right after the briefing; nothing was played.

| Map | The setup screen says | In use beside the person | Cash | Wait in days (on the map) |
|---|---|---|---|---|
| *Louisiana* | 1 computer | player 2 | $100,000 | 161 (226) |
| *Mississippi Valley* | 2 | 2 and 3, of 7 others that the map has in use | $100,000 each | 259 (92), 66 (114) |
| *East Coast, USA* | 2 | 2 and 3 | $300,000 each; on the map $31,700 and $8,240 | 45 (117), 142 (241) |
| *Coast to Coast* | 0 | nobody, of 3 | | |
| *France* | 0 | nobody, of 4 | | |

**All five are as declared.** Every wait is of whole days from 45 to 270 and none is the map's. Who is not in use keeps the map's wait and cash. *Third Republic* is a campaign map and is not offered; it was begun as a single scenario ([campaign-flag-v1.md](campaign-flag-v1.md)), and [is as declared too](#third-republic-played).

The project's reader refuses the saves of *Coast to Coast* and *Mississippi Valley* ([#526](https://github.com/diegoami/rt3engine/issues/526)). There the players were found by their layout, which gives the reader's own records on the three that it reads.

## *Germantown* as a single scenario

### Result: the first game, `g1`

2026-12-25, 1.05, level *Normal*, four computers on the setup screen. The question at the start of the company was answered with its first answer, and so was the one at the end of 1852. No window stopped the first year. Figures of that year: [rivals-germantown-105-v1.json](rivals-germantown-105-v1.json).

**All four chairmen found a company, each at the first month's turn not before his wait.** None was set back.

| | Wait | First turn not before it | Founded, there in the save of |
|---|---:|---|---|
| Player 5 | 101 days | the 4th, day 112 | the 4th |
| Player 3 | 141 | the 6th, day 168 | the 6th |
| Player 2 | 222 | the 8th, day 224 | the 8th |
| Player 4 | 238 | the 9th, day 252 | the 9th |

Companies of others by month, start to 12: 0 0 0 0 1 1 2 2 3 4 4 4 4. Trains: 0 0 0 0 2 2 4 4 6 8 8 8 8. So the original's search does find first lines, and the twelve empty years of *British Isles* are a matter of that map.

**Ten years of the same game**, saved a few days into each year ([rivals-germantown-years-105-v1.json](rivals-germantown-years-105-v1.json)):

| January of | 1851 | 1852 | 1853 | 1854 | 1855 | 1856 | 1857 | 1858 | 1859 | 1860 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Trains of others | 8 | 8 | 8 | 8 | 8 | 9 | 9 | 9 | 11 | 13 |
| Station records | 17 | 17 | 17 | 17 | 17 | 17 | 17 | 17 | 17 | 20 |
| Track records | 630 | 630 | 630 | 630 | 630 | 630 | 630 | 630 | 630 | 772 |

Four companies throughout, none wound up. **In nine years nobody lays a line beyond the first.** `rivals_spread` with this one game:

```text
== Germantown, 32 games
after 36 months: trains 8 to 19, the middle 13, the mean 12.4; companies 4 to 4
  1 games of the original: the mean 8.0, the engine's middle 99 % 8.0 to 19.0: not refuted
after 60 months: trains 10 to 43, the middle 26, the mean 25.2; companies 4 to 4
  1 games of the original: the mean 8.0, the engine's middle 99 % 10.0 to 43.0: REFUTED
after 84 months: trains 19 to 72, the middle 48, the mean 48.7; companies 4 to 4
  1 games of the original: the mean 9.0, the engine's middle 99 % 19.0 to 72.0: REFUTED
after 120 months: trains 51 to 140, the middle 110, the mean 104.2; companies 4 to 4
  1 games of the original: the mean 13.0, the engine's middle 99 % 51.0 to 140.0: REFUTED
```

**The engine is refuted from the fifth year on**, by far: 13 trains against 51 at its least after ten years. After one year it is not (8 trains; the engine 8 to 9). (`rivals_spread` of main `e6021b8` with [#531](https://github.com/diegoami/rt3engine/pull/531) merged in a scratch clone; without #531 no reader here takes these saves from the fourth month on.)

**The look for industry**, from the same ten saves: the mark of the last look (`+0xd29`) of each of the four is 1 November, 00:00, of the year just over, **40 of 40**. Rule E of 1.05 ([rival-industry-played-v1.md](rival-industry-played-v1.md)) has no exception there, as far as saves a year apart can show it. *Saginaw Western*
alone has industry in its books: $320,000 from 1853, $500,000 from 1857, $770,000 from 1858, $1,060,000 from 1859.

### The money of the first four years, by month

2026-12-26, for [#538](https://github.com/diegoami/rt3engine/issues/538), by `tools/rival-money.py`: `g1`'s first year ([rival-money-g1-105-v1.json](rival-money-g1-105-v1.json)), `g2`, a second new game ([rival-money-g2-105-v1.json](rival-money-g2-105-v1.json)), and `k1`, January 1852 to January 1854 from `g1`'s save
([rival-money-k1-105-v1.json](rival-money-k1-105-v1.json)). What is read was declared [below](#added-to-the-declaration-of-k1-and-g2-before-either-was-played). **Nothing that would have refuted the reading was seen.**

**How a founder pays.** With $500,000 of bonds at 15 % in the month of the founding; one of the eight with two, the second at 16 %. Three of the four companies laid **the same first line in both games, at the same cost to the cent**, in other months:

| Company | Founded by the save of month, `g1` / `g2` | Stations | Track | Cash then, `g1` / `g2` |
|---|---|---:|---:|---|
| 2, Saginaw | 4 / 6 | $280,000 | $771,934 | $347,857.67 / the same |
| 3, Madison | 6 / 8 | $330,000 | $914,635 | $155,156.67 / $175,156.67: 20,000 shares at $50 and at $51 |
| 4, Indianapolis | 8 / 9 | $280,000 | $876,193 | $263,598.67 / the same |
| 5, Toledo & Lansing in `g1` | 9 | $360,000 | $1,148,538 | $401,253.67, two bonds |
| 5, Rochester & Mason City in `g2` | 10 | $330,000 | $785,832 | $303,959.67 |

**Bonds.** Exchanged for cheaper ones, as much owed as before: three of `g1`'s four companies in the first year, all four of `g2`'s, one in `k1`. The books have $20,000 of *Misc. costs* for $500,000. In 24 months of `k1` none was issued and none repaid. Company 5 is below zero for all of it, down to −$164,348, buys no train and does not borrow.

**Looks for a line: twelve, and none laid.** Each came at the first turn past its mark, and no turn past a mark was without one.

| Game | Company | Turn | Cash in the save before | Owed |
|---|---|---|---:|---:|
| `g1` | 2 | January 1851 | **$484,492** | $500,000 |
| `g1` | 3 | January 1851 | $232,497 | $500,000 |
| `g2` | 2 | January 1851 | **$476,201** | $500,000 |
| `k1` | 2 | May 1852, June 1853 | $390,588, $373,526 | $500,000 |
| `k1` | 3 | June 1852, February, September 1853 | $286,440, $293,200, $341,252 | $500,000 |
| `k1` | 4 | August 1852, September 1853 | $141,943, $85,824 | $500,000 |
| `k1` | 5 | July 1852, October 1853 | −$67,763, −$124,970 | $500,000 |

Ten had less than the $400,000 that a line is said to need, which fits and does not prove it. **Two had more and laid none**, both the Saginaw company in its first winter: there something else refused, which these saves do not name.

**What they earn.** Revenue from January to the save of December, against all costs with interest:

| Company | 1852: revenue | left | 1853: revenue | left |
|---|---:|---:|---:|---:|
| 2 | $86,120 | −$54,528 | $99,212 | −$20,462 |
| 3 | $240,809 | $97,578 | $152,914 | −$457 |
| 4 | $142,531 | −$2,011 | $35,158 | −$111,933 |
| 5 | $119,969 | −$47,654 | $63,533 | −$110,215 |

The $20,000 for exchanging a bond are in it: company 2 in 1852, company 3 in 1853. So three of four lose money in 1852 and two heavily in 1853, and none comes near a second line. In November 1853 company 3 pays $290,000 of its $325,068 for an industry: the one purchase in `k1`. All four looked for one on 1 November of both years.

**How it was played.** `k1` is two pieces: the run stopped at New Year 1853, where a question opened over the year's ledger and the tool did not know it, and went on from its save of 1 December 1852 with the tool mended. So it was loaded once more than declared, and a loaded save draws anew. Two starts before it had no picture, for want of a display, and made no save.

### *Third Republic*, played

2026-12-26, first try, for [#551](https://github.com/diegoami/rt3engine/issues/551): begun as a single scenario from a staged copy with byte `0x28` cleared, 1.05, *Normal*, saved at 1 January 1871, 00:00, after a company was begun. The save names *Third Republic* as its map. **As declared:** players 2, 3 and 4 are in use with $200,000 each, where the map's records have $100,000; their waits are
159, 89 and 87 days, on the map 219, 112 and 193. So six maps of six. No company of another is there at the start or a month later, and in that month each of the three has $500 more: interest. The digest of the save is `3c851d955e7a1d2e8400e849220ae04fc787bf083f1d553d0a45c560349393e2`. That the game began here and hung on another machine at *Loading Color Map...* is not explained.

### Not played yet

`g3`, a third first year of *Germantown*:

```sh
python3 tools/oracle/play_on.py vanilla-105 g3 --map "$RT3_HOME/maps/Germantown.gmp" --from 0 --to 12
```

The other commands that were declared:

```sh
python3 tools/oracle/play_on.py vanilla-105 k1 --save G1/month-24.gms --from 24 --to 48
python3 tools/oracle/play_on.py vanilla-105 g2 --map "$RT3_HOME/maps/Germantown.gmp" --from 0 --to 12
python3 tools/oracle/play_on.py vanilla-105 third --map "$RT3_HOME/maps/Third Republic.gmp" --from 0 --to 1
```

### Declared before the second pass, `k1`

2026-12-25. Why nobody lays a second line, in the years when all four could: from `g1`'s save of January 1852 on, two years, a save as each month begins (`month-25` to `month-48`), the same answers. A loaded save draws anew, so `k1` is another course from that point and need not end as `g1` did.

Read for each of the four companies in every save, and nothing concluded but this:

- **Its next look for a line** (`+0xd1d`, a minute; `0x00401a95`). By the program a look comes at the first turn past it, moves it by 180 to 360 days times (300 less the chairman's readiness) / 200, and by 90 days more **if no line was found** (`0x00401b5a`). So each move of the mark is a look, and `found` or `not found` is told by whether the track grew.
  A mark that is past at two turns in a row, with no move, refutes that reading.
- **Its money**: cash, bonds, the year's revenue and costs. By the reading ([rivals-building-v1.md](rivals-building-v1.md)) nothing is built below $400,000 to spend, cash and credit together. Given: how many looks were made with cash above that and still found nothing.
- Trains, stations, track, and the look for industry in November.
- The save of month 24 has been read for its trains, stations, track, cash and industry. **The marks for the next line have not been looked at in any save of this map.**

### Added to the declaration of `k1` and `g2`, before either was played

2026-12-26, for [#538](https://github.com/diegoami/rt3engine/issues/538): the engine's rivals have 77 trains after ten years where the original's had 13. Nothing is held against a rule here but what is said in the last paragraph; the runs are to show what the original does with its money.

**Read in every month's save**, for each of the four companies, by `tools/rival-money.py`: cash; each bond's principal, due year and rate; shares out, their price, the dividend; each line of the year's books; what stations, track, trains and industry stand at; its buildings by model (asked for by Track A before the run was read; service towers and maintenance sheds have station records too); the marks of its next look for a line (`+0xd1d`), of its trains' turn
(`+0xd25`) and of its last look for an industry (`+0xd29`); the year's loads; for each train its year bought and the year's revenue, upkeep and fuel (`+0x109`, `+0x131`, `+0x159` of its record, by years ago; the first was found by the known pay of [cargo-trip-v1.md](cargo-trip-v1.md)); for the towns of its stations the six sums of the year (`+0x2ca`) and the three that a line's worth is made of
(`+0x306`).

**What a change is called**, between one month's save and the next: a bond *issued*, *repaid*, or *exchanged* (as much owed as before, other bonds); shares sold or bought back; trains; a look for a line, *laid* if the company's track is worth more and the map has more pieces, else *none*; a look for an industry and what was paid. Each is given with the cash and the debt before and
after. The order of two changes in one month is not seen.

**The questions**: at what cash a company borrows, repays or exchanges; when a line is looked for and none laid, and what cash and debt it had then; what its trains bring in the second year beside the first.

**What was known**: the yearly saves of `g1` were read for cash, trains, track and industry; its bonds after the first year were counted by another hand ($2.50 million together, #538). While the tool was made, two trains of `g1` were read in four saves: their revenue fell from $199,990 and $144,186 in 1850 to $48,528 and $60,419 in 1851. The marks for a line had not been looked at in any save of this
map.

**What would refute the reading** of the turn ([rivals-v1.md](rivals-v1.md), [rivals-building-v1.md](rivals-building-v1.md)): a mark for the next line that is past at two turns running without a move; a bond issued in a month that began with cash above −$30,000 and ended so, the bond taken off; one repaid with less than $15,000 over its principal, by the cash of the save before and the month's books.

### Declared before it was played

2026-12-25. Whether the original ever finds a first line, on a map where four chairmen sit by the map's word.

- **The runs.** `g1`, `g2`, `g3`, and more if time allows: new games in 1.05 of a staged copy of the map with byte `0x28`, the campaign flag, cleared, and nothing else changed. Begun by *New Scenario* at the level the screen has; so it is not the campaign's game, and [what differs](campaign-flag-v1.md#what-reads-it) is said there.
  The briefing's OK, the default company with what the game proposes, the first answer to what it asks, and nothing after that. Twelve months from January 1850, a save at the start and as each month begins.
- **Counted** as above: companies beside the player's that are not wound up, their trains and stations, each month; each chairman's cash, whether he is in use, his wait, the first turn of a month not before it, and what follows: **founded**, **set back one year**, **set back five years**.
- **What it decides.** If any chairman founds a company, the original's search does find lines, and *British Isles* is a matter of that map. If none of some twelve does, the engine's founding is wrong in general, whatever *British Isles* has of its own.
- **What was known:** that Track A's engine has four companies there after three years, and that the four seats are not optional. No game of this map was looked at.
- **By the program's reading** `due-and-nothing` refutes when he looks, as before. The trains go to `rivals_spread` after 12 months with the games of this map by themselves.
- If a company is founded, one of the games goes on to ten years, by Track A's declaration, saved as each year begins.
- *Third Republic* is begun the same way and saved at once, for the table above.

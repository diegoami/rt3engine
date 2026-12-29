# Rivals found companies and lay lines (v1)

2026-12-24 · [#431](https://github.com/diegoami/rt3engine/issues/431). The step after [rivals-v1.md](rivals-v1.md), which has the companies that a map starts with, a company's
month and its trains. Implemented as `engine::builders` (what they decide), `engine::session` (`builders.rs`: how they build beside the player; `ways.rs`: the way between two stations),
`engine::track` (`lines.rs`: what is built as others see it), `rt3_kit::rivals` (what a map says of it) and `rt3_kit::companies` (`Founding::of_a_rival`).

Claim levels: **corroborated** where two independent records agree, **inferred** where the code reads so and nothing contradicts it, **unknown** where neither helps. Addresses are of the
executable, base `0x00400000`. **No original game was run**, so how many lines rivals really lay, and where, was not compared. What the engine does instead is under [*Declared*](#declared).

## Do they grow too fast? (#538, 2026-12-27)

**They did, and it was the way to a later line** (`rivals` 11). The original has 13, 13 and 14 trains of others after ten years, in three games on two openings. The engine had 23 and 25 at the middle of 32 games, and has 15 and 12 now. A company of the original cannot lay a line to a town that another one serves, nor from the end of its own at a station, and its search for a town ends early: [below](#watched-why-a-later-line-fails). What its companies do with their money the engine had right: begun from g1's own railways it came to 13.0 trains before that rule and 12.6 with it.

## What the original does

A month has 28 days here and a year 336. All **inferred** unless it says otherwise.

### A chairman founds a company (`0x004073a0`)

| What | Where |
| --- | --- |
| Once a month, a player whom no person plays, with **more than $80,000**, who runs no company, while there are fewer than 29 companies | `0x004073a0` |
| **Not in the first 45 to 270 days**, drawn for each. **Corroborated:** the four saves of *British Isles* and the maps *Britain* and *Germantown* keep that number for 16 players in all, from 69 to 269 days, and in the saves, all of the first two months, a chairman with $150,000 has no company yet | `0x00476140`, `+0x1e5` |
| **Where there is room:** companies on the map, the player's too, over (cells / 65,000 + 2), times 200 less how readily they found one in percent, times 80 to 120 % by chance, may be 1 at most. The room shrinks to half in the first 30 years. Else they wait a year. Where a map bars trade in shares they found one at any rate | `0x004073a0` |
| **Where a first line can be laid**, else they wait five years | `0x004013f0`, `0x00404ce0` |
| **With what:** all their cash, of what is over $3,000,000 a half; others add what is missing to $1,500,000, up to nine times as much. So $100,000 makes a company of $1,000,000, and the chairman has one share in ten | `0x004073a0`, `0x00428420` |
| **Bars of a map:** no founding; one company for each and no second | `+0x4ad3`, `+0x4ad7` |
| Their cash earns interest while they wait. **Corroborated** by a save: $375 of $150,000 in a month | `0x00476560` |

### How a new game seats its players

Read on 2026-12-25 in `0x00437220`, `0x00476140` and the setup screen (`0x00502a83`), and **observed** in two new games of *British Isles* and one of *Go West!*.

A map has a table of 16 seats, of 9 bytes each (`+0x69d8` of the scenario, byte 802 of a file; the first is the person's): the character, *Optional* (`RT3.lng` 1702), whether a computer may sit there, one byte more, and the cash.

- **Who is there:** the computers whose seat is not optional. An optional seat is empty unless the person adds a computer player on the setup screen (1966). That screen begins with the number the map gives (byte 946 of a file; `0x0047be50`, `0x005022f5`), which on all 40 maps of version 9701 is one person and every seat that is not optional: none is added. **Observed:** *Sir John Forrest* of *British Isles* is optional. He is in use on the map and in neither new game.
- **With what:** the cash of the seat, not that of the player's record. **Observed:** *Isambard Kingdom Brunel* has $100,000 on the map and $150,000 in both games, his seat's.
- **As whom** (2026-12-28): by the character of the seat, whose name is string 2730 and that number of `RT3.lng` (*Unassigned* is nought); so it is for each of the 26 players with a character in ten saves of the original. A seat without a character is filled at random from those the map's maker checked (strings 1073 and 1710 say so). **Read, from the maps:** which are checked stands in a byte for each character, from 81 bytes before the seats (byte 721 of a file is character nought). On all 40 maps each is 0 or 1 and nothing else stands there, and the lists fit the places: the Europeans on *France*, the Asians on *Eastern China*. **Observed:** the player of a new game of *France*, whose seat has none, is *Gerson Von Bleichroder*, who is checked. Not observed: another chairman that was drawn, and how the draw goes. Here the window draws the name alone, by the number of the game; no rule hangs on it, and the character of such a chairman stays none.
- **The draw is chance with a fixed beginning** (2026-12-28, observed). Its result stands in the seat table of each save. The first game after the program starts always has the same: *Coast to Coast* 25 | 20 17 4 four times and *Mississippi Valley* 25 | 20 17 4 27 26 7 5 three times, whatever the time spent in the menu; *France* 2 | 30 13 3 6 twice. The first is the person's. **The second game of the same run of the program has others:** *Coast to Coast* 18 | 27 16 11. No two seats have the same one. So a list by map would be wrong.
- **Their traits differ from nobody's.** A character is seven numbers from 20 to 200 %, and one without a character has 100 in each, whom no game of the original has. **11 maps leave a computer's seat open.** In a game begun with the setup as it is that matters on five: *Mississippi Valley*, *Poland*, *Texas Tea*, *Third Republic* and *Orient Express*; on *Coast to Coast*, *France*, *Germany*, *Russia*, *South East USA* and *Tex-Mex* where the person adds computers.
- **`rivals` 12** draws them by the game's seed from the checked ones that sit in no seat, no two the same. New games have it.
- **Each draws a new wait** of 45 to 270 days. **Observed:** 118 days on the map, 62 and 93 in the games; the third, who is not seated, keeps the map's 178.

**Of the 40 maps of version 9701, 13 have optional seats,** and on 9 of them no other is a computer's: *Coast to Coast*, *East of Mississippi*, *Eastern China*, *France*, *Germany*, *Orient Express*, *Russia*, *South East USA* and *Tex-Mex*. There a game begun with the setup as it is has no other chairman, but for *Orient Express*, a campaign map.

**On a campaign map every seat is filled,** an optional one with the map's own character (`0x004374ba`, `0x0043753d`). A byte of the file says which maps those are (0x28), 16 of them; *Orient Express* alone of them has optional seats. So **8 maps** begin without other chairmen. What else differs there: [#529](https://github.com/diegoami/rt3engine/issues/529).

### Before there is a company

- **The wait is the player's** and is not shortened when their company is wound up: only `0x004073a0` and the seating were found to write it.
- **A chairman without a company has no rights** (`0x00404f8d`): a town in a territory that restricts access is worth nothing for the first line, whatever an event grants a company once it has started. A map can lift that: *AI Ignore Territories At Startup* (`+0x4b07`, `RT3.lng` 3920), as
  *Coast to Coast*, *Mexico*, *New Beginnings* and *Poland* do.
- So on *British Isles* 8 of 44 towns are left, in Wales and Ireland, and 13 pairs of them lie at a right distance.

### The first line (`0x00404ce0`)

- **What a town is worth:** the loads its buildings made and used this year and an eighth of a load for each size of them, over 30, times $400,000 (`0x00420d40`, `0x004010f0`). Less where it has stations: by 1.5 / (1.5 + stations), and times 1.6 where one of them is
  another company's that no person runs. Nothing in a country the company has no rights in.
- **Which two:** those without any joined station, with the largest product of both over the square of the way, each by 70 to 130 % by chance, up to a quarter more in the middle of the map. The two are 19 to 99 cells apart, and 120 at most along the axes. A way under 37 cells counts as 26 to 31.
- **Up to 20 pairs** are tried until three can be laid. The one with most of that for its price is built. After each try one of its two towns is left out.
- **How:** one track, wood for bridges, tunnels and bridges over valleys on *Average*, overpasses on. A station with its own track at either end, a straight line between them bent at the flattest place near its middle, and service towers and sheds along it (`0x00402cb0`).

### How a founder pays for the first line

Read on 2026-12-26 for [#538](https://github.com/diegoami/rt3engine/issues/538), in the order of the program. All of it happens at one month's turn, in the turn of the chairman (`0x004073a0`), which ends with the company's own first turn (`0x004019e0`).

1. **The company gets** the chairman's cash, cut to whole thousands, and from others what is missing to $1,500,000, at most nine times as much. No bond is taken for it.
2. **The line is chosen without a look at the price.** Of up to three that can be laid the one with most worth for its price is built, whatever it costs (`0x00404ce0`). The one place that asks for cash turns a company away with under $350,000 that is also paid less than 0.7 times (`0x00404ed0`), which is no founder.
3. **Two trains** are bought at once, at any price (`0x00409950`).
4. **Then it borrows** (`0x00401c50`): bonds of $500,000 for 30 years, one after the other, until cash is no longer below -$30,000. That bound holds in a turn in which the company **laid a line** (`0x0040458f` sets `+0xd56`) as in one in which it bought a train. In others it is -$250,000. No rating is asked.
5. **What is left stays with the company.** With nothing to build it may repay a bond later, or buy back shares over $800,000.

**Before `rivals` 7 the engine differed in two of these.** It looked only among lines that the founder's cash pays for (`lay_a_first_line` in `session/builders.rs`), and it knew the bound of -$30,000 for trains alone. Neither is why its founders need no bond: see [below](#what-came-of-it).

#### Declared before the saves of the first year were opened

The game is g1 of `research/original-rivals-2026-12-25`: *Germantown*, 1.05, four chairmen, a save at each month's turn. Known from #538: after the first year the four have $1.52M in cash and $2.50M of bonds together, one of them $476,773 and two bonds of $500,000. Not known: what each paid, borrowed and had left in the month it was founded.

In the first save that has the company, for each of the four:

- **a.** its shares brought ten times the chairman's cash, cut to whole thousands, and at most $1,500,000;
- **b.** every bond is of $500,000, and if it has any, its cash is at least -$30,000 and would be below that with one bond less;
- **c.** it has no bond only if what it spent left it at -$30,000 or more;
- **d.** cash is what the shares and bonds brought, less the line, the stations, the trains and the bonds' fee, to within $1,000: nothing else is paid at the founding.

**Any of the four that does not fit refutes its point.** And if no founder of the four spent more than its shares brought, the engine's bound does no harm in this game, and is not the reason for the missing bonds.

#### What came of it

2026-12-26, from g1. In the month of its founding, in dollars:

| Company | Shares brought | Stations and what serves them | Track | Two trains | Bonds of $500,000 | Cash left |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| *Saginaw Western* (April) | 1,000,000 | 280,000 | 771,934 | 90,000 | 1 | 347,858 |
| *Madison & Dubuque* (June) | 1,000,000 | 330,000 | 914,635 | 90,000 | 1 | 155,157 |
| *Indianapolis & Lafayette* (August) | 1,020,000 | 280,000 | 876,193 | 90,000 | 1 | 263,599 |
| *Toledo & Lansing* (September) | 1,020,000 | 360,000 | 1,148,538 | 90,000 | 2 | 401,254 |

- **a is refuted for two of four:** they brought $1,000,000 and not $1,010,000. A share costs its price cut to whole dollars, $50 for $50.50 (`0x00428420`). The engine does that already; the declaration forgot it.
- **b holds four times of four,** and so does **c**, for which there was no case.
- **d holds to the dollar** with that price, $10,000 of fee for each bond and $208 of the trains' first upkeep.
- **Each of the four lines cost more than the shares brought.** But the engine's bound is not why its founders need no bond: with it lifted, all 32 first lines of eight games stay the same. They cost $296,511 to $619,088, $385,934 in the middle, where the original's cost $1,051,934 to $1,508,538. **The line itself is too cheap.**

*Mount Pleasant* to *Saginaw* was built in both: $280,000 and $771,934 in the original, $100,000 and $320,354 in the engine.

**Stations.** The original builds a small, medium or large station by the sizes of the town's houses (`0x00401000`), and a maintenance shed and service towers along the line. The four accounts give $50,000 for a small one, $100,000 for a medium one, $100,000 for a shed and $30,000 for a tower, if a small one costs what the engine takes for it. The engine builds two small ones and nothing else.

### What a rival is charged for a line

Read on 2026-12-26. **A rival pays for most of its line more than once.** It lays a first line in four parts within one job (`0x00402cb0`): a stub out of the first town, one out of the second, from the first stub to the bend, and from there to the second. As each part is done the program adds up what the pieces cost, and takes **all pieces laid
since the job began** (`0x0049af50`: from the job's first serial number on, `+0x88`), not those of the part. That sum goes to the books (`0x0049ae00`). So the first stub is charged four times, the second three times, the first half twice and the last part once. A person lays a line in one part and pays once.
What the piece itself keeps as paid (`+0x230`) is written once.

**Declared before the parts were looked at in a save:** the pieces of each of the four first lines of g1, in the order of their serial numbers (`+0x240`), fall into four runs that lie apart from each other or turn back, and 4, 3, 2 and 1 times what the runs' pieces keep as paid come to the track in the company's books, to 3 %. Known: the
books have 1.74 to 2.13 times what the pieces keep, and a check of the same kind on #538 explained 99.2 %. **A line that is further off refutes the reading for it.**

**What came of it, the same day: it holds for all four.** Each line falls into four runs, in the order that was read.

| Company | What the pieces of the runs keep as paid | 4, 3, 2 and 1 times | In the books | Off by |
| --- | --- | ---: | ---: | ---: |
| *Saginaw Western* | 75,425; 27,028; 71,848; 232,922 | 759,402 | 771,934 | -1.6 % |
| *Madison & Dubuque* | 81,739; 30,539; 174,155; 149,083 | 915,966 | 914,635 | +0.1 % |
| *Indianapolis & Lafayette* | 52,643; 54,524; 197,420; 107,443 | 876,427 | 876,193 | +0.03 % |
| *Toledo & Lansing* | 96,180; 25,178; 148,001; 389,572 | 1,145,828 | 1,148,538 | -0.2 % |

**The upkeep follows:** track and stations each cost 5 % of what the books have for them in a year, so a line that is charged twice is kept for twice as much.

**How much it weighs,** measured in a copy of the engine and not built: track at 1.95 times its price for rivals, $106,000 more for each of their stations, no bound of cash for a founder, and a laid line as a reason to borrow. These are round means of the four lines and no rule. *Germantown*, 32 games, trains of all others:

| Months | Original | Engine | With these costs | And the *Normal* fare factor (#567) |
| ---: | ---: | ---: | ---: | ---: |
| 36 | 8 | 10.1 | 8.6 | 8.4, not refuted |
| 60 | 8 | 20.6 | 11.9 | 11.0, not refuted |
| 84 | 9 | 37.0 | 19.2 | 17.0, not refuted |
| 120 | 13 | 77.5 | 37.0 | 30.3, refuted |

### The running accounts on one railway

2026-12-26. The engine began from g1's save of January 1851 and ran a year in which no rival may lay a line (a copy of the engine, seeds 100 to 103), beside the save of January 1852. The four companies together, in dollars:

| | Original | Engine | Ratio |
| --- | ---: | ---: | ---: |
| Upkeep of track; of stations; overhead; salaries | 185,565; 62,500; 25,502; 39,000 | the same to the dollar, in each company | 1.00 |
| Upkeep of trains | 43,264 | 40,560 | 0.94 |
| Fuel | 38,557 | 40,189 | 1.04 |
| Interest | 232,419 | 275,307 | 1.18 |
| Freight | 410,886 | 534,721 | **1.30** |
| Passengers and mail | 34,783 | 56,771 | **1.63** |

- **The upkeep is right.** That new games had half of the original's comes from the price of the lines alone.
- **What is earned is wrong by the fare factor and by nothing else that shows.** With 1.13 for *Normal* in place of 1.37 (#567), over 32 seeds, the original's $445,669 lies within the engine's $373,289 to $566,265, the mean $469,832, and its 45.0 loads within 35.0 to 46.9. A load brought $9,906 there and $10,078 to $12,388 here; the mix of cargo was not looked at.
- **Interest** differs by what is repaid and exchanged: *Toledo & Lansing* repaid one of its two bonds in the original, and in no more than one of these four games. The comment of 2026-12-26 on #538 has the gate.

### What makes rivals grow too fast, in order of weight

Each cause alone and then all, in a copy of the engine with round numbers (see [above](#what-a-rival-is-charged-for-a-line)); trains of others in *Germantown*, the mean of 32 games. **A measure of weight and no rule.**

| Cause | 36 months | 60 | 84 | 120 |
| --- | ---: | ---: | ---: | ---: |
| The engine as it is | 10.1 | 20.6 | 37.0 | 77.5 |
| 1. A line is charged by its parts | 8.9 | 14.2 | 23.8 | 46.7 |
| 2. Stations by the town, shed and towers | 9.8 | 17.8 | 32.2 | 64.6 |
| 3. The *Normal* fare | 9.8 | 18.2 | 32.3 | 66.9 |
| 4. No bound of cash for a founder; a laid line is a reason to borrow | 10.1 | 20.9 | 37.2 | 78.9 |
| All four | 8.4 | 11.0 | 17.0 | 30.3 |
| **The original**, one game | 8 | 8 | 9 | 13 |

| | Rule | Read in | A test at its boundary | Whose |
| --- | --- | --- | --- | --- |
| 1 | After each part of a line the books take the price of all pieces laid since the job began. The line it is judged by counts each piece once | `0x00402cb0`, `0x0049af50`, `0x0049ae00` | four parts of prices a, b, c, d are charged 4a + 3b + 2c + d; a person's line once | `rivals` |
| 2 | A town with 5 or less of (`+0x30e`) gets a small station, up to 13 a medium one, over that a large one; a shed and towers along the line | `0x00401000`; `0x00402cb0`, its end | 5 and just over; 13 and just over. Sheds and towers by the length: 207 and 208 pieces | `rivals` |
| 3 | 1.13 on *Normal* in place of 1.37 | `0x005f3cf8` ff. | #567 | #567 |
| 4 | As said | `0x00404ce0`, `0x0040458f` | a founder with $1,000,000 before a line of $1,100,000; cash of -$30,000 and one dollar less after a line | `rivals` |

**A later line** is laid by the same function (`0x004046a0` calls `0x00402cb0`), so it is charged by its parts too: a stub out of the new town, the way from there to the bend, and the way from the old track to the bend. A fourth part, a stub at the old track, comes only where that lies within 0.8 of the reach of a town and has a free end. **One such line was looked at** and has three: *Madison & Dubuque* laid 142 pieces between the ninth and the tenth year of g1. The parts keep 73,798, 116,140 and 134,683 as paid. 3, 2 and 1 times that is $588,357, and the books grew by $586,679 (0.3 %). It was looked at before anything was declared for it, so it is a finding and no test.

**Sheds and towers,** at the end of `0x00402cb0`: with n pieces between the ends of the line, there are n / 2.8 / 47 sheds, and n / 2.8 / 37 towers before 1950 and n / 2.8 / 30 from then on, each cut to a whole number and one at least. The lines of g1 fit: 120, 172 and 126 pieces have one of each, 212 pieces have one shed and two towers. They are spread along the line, each in equal steps, moved a little where there are as many of one as of the other, and looked for within 100 pieces of that place. *Not settled:* the later line above got a tower, and no second shed was seen in the save.

**Not explained:** with all four, 30.3 trains after ten years and not 13. And the same line, *Mount Pleasant* to *Saginaw*, has 120 pieces at $3,394 in the original, by what they keep, and 144 at $2,225 in the engine. Since explained in part: [the level and the way](#why-the-bank-lends-here).

#### Declared for `rivals` 7 before it was measured

2026-12-26, with the rule built and its games not yet run over years. *Germantown*, 32 games as above, means of the trains of all others. The copy with round numbers gave 8.6, 11.9, 19.2 and 37.0 at 36, 60, 84 and 120 months, and with the *Normal* fare 8.4, 11.0, 17.0 and 30.3.

- **The rule gives the same means to 25 %** at each of these months, in both columns. A mean further off says that the round numbers measured something else than the rule.
- **After ten years the original's 13 trains lie outside the middle 99 % still**, with the *Normal* fare too.
- **In *British Isles* there are fewer trains** with the rule than without it. By how much was not estimated.

**What came of it, the same day: two of the three are refuted.** *Germantown*, 32 games, means of the trains of all others, with the range of the games:

| Months | Original | `rivals` 6 | `rivals` 7 | `rivals` 7 with the *Normal* fare | Declared |
| ---: | ---: | ---: | ---: | ---: | --- |
| 12 | 8 | 8.1 | 8.1 | 8.0 | |
| 36 | 8 | 10.1 | 10.0 (8 to 16) | 9.5 (8 to 15) | 8.6 and 8.4: holds |
| 60 | 8 | 20.6 | 17.8 (10 to 31) | 14.5 (9 to 29) | 11.9 and 11.0: **refuted**, +50 and +32 % |
| 84 | 9 | 37.0 | 33.4 (14 to 62) | 26.0 (10 to 59) | 19.2 and 17.0: **refuted**, +74 and +53 % |
| 120 | 13 | 77.5 | 69.9 (28 to 130) | 54.1 (29 to 110) | 37.0 and 30.3: **refuted**, +89 and +78 % |

- **The means are not those of the copy, because larger stations reach further.** The copy took money for them and left them small. A medium station reaches 1.6 times as far as a small one and a large one 2.4 times ([standing-railways-v1.md](standing-railways-v1.md)), so a rival now finds more to carry. With the reach of a small one and all else of the rule the means are 8.8, 13.5, 23.1 and 46.5, and with the *Normal* fare 8.5, 11.2, 18.9 and 36.3: within 25 % of the declared ones but for 120 months without the *Normal* fare (+26 %).
- **The reach is kept.** It was in the year [on one railway](#the-running-accounts-on-one-railway) above, whose stations came from the original's save, and there the original's loads and revenue lie within the engine's games with the *Normal* fare.
- **The original lies outside the middle 99 % from 60 months on,** in both columns. So the price of a line and the fare together are not enough: what is left is how often a rival lays a line and buys a train. In the 48 months of the original that were read one by one, in two games, nobody laid a second line, and in the 24 months after January 1852 nobody bought a train ([rivals-observed-v1.md](rivals-observed-v1.md)).
- **In *British Isles* there are more trains, not fewer: refuted.** The mean of 32 games is 2.0, 2.2, 2.7, 3.2 and 4.0 at 12, 36, 60, 84 and 120 months, and was 2.0, 2.2, 2.3, 2.5 and 2.8. With the *Normal* fare it is 2.0, 2.1, 2.3, 2.7 and 3.6. One company in every game, as before.

#### Declared for the founder's search before it was measured

2026-12-26. Track C watched the original search ([rival-line-refused-v1.md](rival-line-refused-v1.md)). Two rules come from it into `rivals` 7, after the charges above and measured one after the other on the same 32 games of *Germantown* and of *British Isles*:

1. **Three lines or none.** A founder tries up to 20 pairs until three can be laid, and has none where the pairs run out first (`0x00405208`). The engine tried five pairs at most and took one line of one.
2. **Two searches.** The chairman asks whether there is a line, and the company he founds searches again with new draws. If only the second finds nothing, the company stands without a line and looks again at its next turn.

- **In *Germantown* each of them changes the means at 36, 60, 84 and 120 months by less than 15 %.** There are towns enough.
- **In *British Isles* the first makes fewer companies: under 32 in 32 games after 120 months.** All 32 as before refute that it does anything there. The engine finds ways that the original's straight stubs do not, so nobody at all is not expected.
- **The second makes no more of them** and, if anything, fewer lines.
- **A third change, ten towns for a later line** where the engine tried four, was ordered the same day and is measured last. It gives *Germantown* **more** trains at 120 months, by less than 25 %: a company then finds a line where it found none.

Two more of Track C's finds were in the engine before, and have a test each now: the money less $100,000 where the bank would not lend, and an exchange that repays before it asks the new rate.

**What came of it, the same day.** Means of the trains of all others, 32 games each, each step with those before it:

| | *Germantown* at 36, 60, 84 and 120 months | *British Isles* |
| --- | --- | --- |
| Charged by parts, stations by the town | 10.0, 17.8, 33.4, 69.9 | 2.2, 2.7, 3.2, 4.0 |
| Three lines or none, of 20 pairs | the same in every figure | the same in every figure |
| A second search by the company | 10.5, 18.5, 34.4, 70.6 | 2.2, 2.6, 3.1, 4.1 |
| Ten towns for a later line | the same in every figure | the same in every figure |

- **"Three or none" does nothing on *British Isles*: refuted.** All 32 games have a company, as before. The engine can lay the first three pairs that it tries, where the original's stubs, bends and places for stations fail for most. So the rule is the original's and has no weight here until the ways are.
- **The second search** changes *Germantown* by 5 % at the most: holds. *British Isles* has as many companies, as declared, but a tenth of a train more after 120 months, where fewer lines had been guessed.
- **Ten towns bring no more trains: refuted.** No look in *Germantown* tried more than four.
- **None of it costs time.** 32 games of ten years take 51 to 54 seconds on *Germantown* and 19 to 20 on *British Isles* in each step, 0.16 and 0.06 seconds a year.
- A company without a line of its own did not come up in 80 foundings on the two maps. A test has a country where it does.

**What the looks for a later line end in,** 32 games of *Germantown* with the whole rule, counted by a copy that writes it down, beside the twelve looks of the original ([rival-line-refused-v1.md](rival-line-refused-v1.md)):

| | Looks | For want of money | No town worth it | The way or its price | Laid |
| --- | ---: | ---: | ---: | ---: | ---: |
| The original, first four years | 12 | 10 | 0 | 2 | **0** |
| The engine, first four years | 456 | 266 | 67 | 13 | **110** |
| The engine, years five to seven | 446 | 143 | 108 | 32 | 163 |
| The engine, years eight to ten | 442 | 99 | 104 | 41 | 198 |

- **Of the 110 lines of the first four years 55 were laid with less than $400,000 of cash,** on what the bank would add. In the original the bank's part was nothing in all twelve looks: with $1,000,000 more owed the rating of companies of that size is under 0. Here it was 5 and more, with the point for few stations, in up to 74 of the 110. Why they have the better rating: [below](#why-the-bank-lends-here).
- **The way refuses 13 of the 123 looks that had a town to try, and 2 of 2 in the original.**

#### Why the bank lends here

2026-12-26, asked after the looks were counted. **No rule and no line of the books is wrong: most of the engine's companies owe nothing, because their first line is too cheap.**

- **The formula is the same** in `credit_rating` and in Track C's `tools/line-refused.py`, term by term. It takes the $1,000,000 more *off* the debt where it works out the interest. So a company with one bond of $500,000 has nothing that covers its interest and rates under 0. **One without a bond has no interest at all, and that counts as covered in full.**
- **All eight companies of the original's two games had a bond** at their first look. Of the engine's 128, with the *Normal* fare, 71 had none. By bonds, all looks of the first four years with two stations:

| Bonds | Looks | Rated 4 or more with $1,000,000 more | Laid | Track and stations in the books |
| ---: | ---: | ---: | ---: | ---: |
| 0 | 227 | 57 | 47 | $916,000 |
| 1 | 159 | **0** | 9 | $1,218,000 |
| 2 | 5 | 0 | 0 | $1,655,000 |

- **With a bond the engine agrees with the original:** the bank adds nothing, 164 looks of 164 and 12 of 12. The original's five first lines stand at $1,052,000 to $1,509,000.

**Why the line is cheaper: the level and the way.** The original's four first lines were priced again on their own points by the engine's formula. All 16 stretches come out lower and evenly so, $1,692,000 against the $1,914,000 that was paid, 0.88 times.

- **The level explains 0.90 of it.** The engine charges track as *Easy* does a person; a rival pays 1.0 in *Easy* and *Normal*. That is [#577](https://github.com/diegoami/rt3engine/issues/577). It leaves 2 %. So the class of track is not it.
- **The way is the rest.** *Mount Pleasant* to *Saginaw*, each piece once: 120 pieces and $407,000 in the original, 144 pieces and $320,000 here, $356,000 at the rival's price. The engine looks for the cheapest way and goes around hills. The original lays straight stubs and one bend, over whatever is there: its rails lie 4 to 15 units off the ground.

**How much it weighs,** by a copy in which rivals pay so many times more for track, with the *Normal* fare; 32 games of *Germantown*. A measure of weight and no rule:

| Track | 36 months | 60 | 84 | 120 | Lines laid in four years | Companies without a bond |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| As it is | 9.6 | 14.7 | 25.8 | 55.6 (24 to 113) | 86 | 71 of 128 |
| 1.11 times: the level | 9.3 | 12.8 | 22.2 | 47.6 (17 to 87) | 75 | 51 |
| 1.25 times: the level and the way | 9.2 | 12.5 | 19.2 | 37.8 (11 to 56) | 55 | 22 |
| 1.4 times | 8.9 | 11.2 | 16.7 | 29.6 (9 to 65) | 42 | 10 |
| **The original**, one game | 8 | 8 | 9 | 13 | 0 in twelve looks | 0 of 8 |

With the level and the way together the original's 13 lies within the games for the first time. The mean is still three times as high.

**The second lead is therefore the way** and not built. It would take: the two stubs and the bend as they were read [above](#what-a-rival-is-charged-for-a-line), laid as straight stretches and priced by the formula that is there; the engine's own refusals along them (water, buildings, grade); and the two tests of a station's place that Track C saw refuse,
where something is in the way (190) and where the ground cannot be made flat (191, `0x00418610`). **Not read yet:** what stops `0x004a01a0` on its way to the bend, and the test of the flat ground. It also brings the rule of three lines to life, and with it *British Isles*.

#### The figures with the levels

2026-12-26, on main with `trains` 4 and the levels (#567, #577), both columns on *Normal*, where a rival pays the whole price of track. Means of the trains of all others in 32 games, with their range:

| Months | *Germantown*, original | `rivals` 6 | `rivals` 7 | *British Isles*, 6 | 7 |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 12 | 8 | 8.1 | 8.2 (8 to 10) | 2.0 | 2.0 |
| 36 | 8 | 9.9 | 9.5 (8 to 17) | 2.1 | 2.1 |
| 60 | 8 | 17.7 | 15.0 (8 to 28) | 2.3 | 2.2 |
| 84 | 9 | 32.4 | 27.0 (8 to 54) | 2.4 | 2.6 |
| 120 | 13 | 65.8 | **53.2** (20 to 102) | 2.9 | 3.1 |

- **The copy with track 1.11 times as dear had 47.6 at 120 months.** That was no declaration; the rule gives 53.2.
- **The original's 8 and 9 trains after 60 and 84 months lie within the games' range for the first time,** at its very end. After 120 months its 13 lies outside.

**Two scripted games** went otherwise by it:

- ***Ireland*** needs 50 loads of clothing. The script's one train brought 45.3 with seed 7, where 101.4 came before. In its last twelve years it now has two trains. Seeds 1 to 8:

| | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `rivals` 6, one train | no clothing | 82.7 | 53.6 | 94.1 | 173.7 | 63.6 | 101.4 | no clothing |
| `rivals` 7, one train | no clothing | 85.6 | **36.8** | 83.2 | 170.6 | 61.3 | **45.3** | no clothing |
| `rivals` 7, two trains | no clothing | 130.5 | 50.1 | 115.6 | 180.1 | 88.4 | 89.7 | no clothing |

- ***Britain*** with seed 7 is won in gold by buying both others in October 1842, before in November 1841. Seeds 8, 9 and 10: November 1842, February 1843 and June 1843, before July, November and December 1842.
### The original's way (`rivals` 8)

Read on 2026-12-26, in vanilla 1.05. A line is laid where a straight one falls. Nothing looks for a cheap or a level way, and what cannot be laid is given up.

**The parts** (`0x00402cb0`). Lengths are in cells of 92 units.

| Part | Rule | Where |
| --- | --- | --- |
| **The axis** of a new town's stub | East or west, or north or south: whichever of the two is further to the other end. North or south where they are the same | `0x00402cb0` |
| **The station's middle** | On that axis through the town's marker, 1.4375 to one side of it. Which side: by the quarters of a cell before the marker, columns and rows added, in fours | `0x00401300` |
| **The stub** | Straight along the axis, from 6.4, 7.4, 8.4 or 9.4 out of the marker to 1 behind the station's middle. It is laid towards the town | `0x00401070` |
| **The bend, over 20 between the stubs' ends** | One of nine places from 30 to 70 % of the way: the one whose ground is nearest to the straight line between the two ends' heights, with up to 20 units of favour for the middle, dearer by the third power of 1 and its slope, never in water or on a slope of more than 0.52 rad | `0x00402cb0` |
| **The bend, from 12 to 20** | By the two angles, a quarter to three quarters of the way, between points up to 3 on from the stubs' ends. The program holds a mirrored angle against the way's, so a stub that runs north or south is followed backwards | the same |
| **Under 12** | No bend: from one stub to the other at once | the same |
| **The order** | From the lower end to the bend, then from the other end to it. Under 15 between the ends, or with 7 or less on a side, from the end that is nearer to the bend | the same |

**What stops a part** (`0x004a01a0`, `0x0049d380`):

- Its start or its end is in water or in a cell that a building holds (`0x00449980`).
- **Something in the way.** It goes straight unless a quarter cell on it is taken; then it goes around by a corner beside it, up to 24.5 off (`0x0049cc40`). A piece that comes upon one all the same ends it.
- **Water that no bridge crosses:** open water before 1895, no far bank before the part's end, or none of the three plain pieces a bridge wants before it.
- **Ground steeper than 0.8 rad** between the middles of a piece's two ends.
- The edge of the map, and land the company may not use.
- **A join that is too tight:** arcs of 3.62 cells, then of 1.81; and none that is longer than twice the way.

**It turns** by 0.1 rad a piece, or by more where the way that is left needs it. A computer has bridges and tunnels at *Average* and overpasses on.

**What refuses a station,** after all track was laid (`0x004197e0`):

- **190:** a building, water or track in its way; also a bridge, a tunnel or a ramp in the cells about it (`0x00494240`).
- **191, the ground cannot be made flat** (`0x00418610`, `0x00415020`): only the corners of cells that **another building holds already** are asked. Where one of those lies more than 40 from the mean of them, the station is refused. A slope that nothing stands on is made flat, whatever it is. An industry is judged by all its corners.

#### Declared before any of it was run

2026-12-26. What is known from the original: the four first lines of g1, and the pairs that Track C watched on both maps ([rival-line-refused-v1.md](rival-line-refused-v1.md)).

1. **Where the parts lie.** For each of the four first lines of g1 the pieces of the two stubs lie on the axis that is read, end within half a cell of the reach, and the third part ends within a cell of the bend. One that does not refutes the reading of that part.
2. **How long they are.** Each of the four has the original's number of pieces (120, 172, 126 and 212) to 5 %, and its track costs what the pieces keep as paid to 10 %.
3. **The pairs that failed.** *Holyhead*'s stub fails to all three towns; *Dublin* has ground that cannot be made flat; *Cardiff* has something in the way to *Newton*. *Belfast* to *Dundalk* and *Wexford* to *Dundalk* can be laid. In *Germantown* a stub fails for *Rochester* to *Minneapolis* and for *Detroit* to *Toledo*.
4. ***British Isles:*** in the original nobody founds a company in twelve games. Here in at most 3 of 32.
5. ***Germantown* at 120 months, with the *Normal* fare:** a mean under 47.6, which is what the level alone gave, and the original's 13 within the games.

#### What came of the way

The same day. *Germantown* and *British Isles* with seed 100; the original's pieces are those of g1's saves.

**1. Where the parts lie: holds four times of four.** All eight stubs end within 0.05 cells of the reach that was read. All four bends lie within 0.35 of the third part's end, and all four lines are begun at the end that was read. **But the side of the station was read wrongly at first:** by whole cells five of eight fitted. The instructions multiply
the marker by 4 before they cut it (`0x0040130c`), which the decompiler does not show. By quarters all eight fit.

**2. How long and how dear:**

| Line | Pieces, original | Engine | What the pieces keep as paid | Engine, at a rival's price |
| --- | ---: | ---: | ---: | ---: |
| *Mount Pleasant* to *Saginaw* | 120 | 124 | 407,223 | 407,761 |
| *Dubuque* to *Madison* | 172 | 176 | 435,516 | 431,974 |
| *Indianapolis* to *Lafayette* | 126 | 131 | 412,030 | 412,071 |
| *Lansing* to *Toledo* | 212 | 216 | 658,931 | 663,090 |

The pieces are four or five too many each, since a station of the engine brings 120 units of track on either side. **The prices are within 0.9 %.** The engine charged 0.9 of the last column as it was run, the price of *Easy* for a person (#577); as declared, to 10 %, it holds for three and *Dubuque* is off by 10.7 %.

**3. The pairs:**

| Pair | Original | Engine |
| --- | --- | --- |
| *Holyhead* to *Newton*, *Pembroke*, *Dundalk* | a stub fails | water at the station |
| *Dublin* to *Dundalk*, *Wexford* | ground that cannot be made flat | the same |
| *Dublin* to *Belfast* | the way to the bend fails | ground that cannot be made flat |
| *Cardiff* to *Newton*, *Pembroke* | something in the way of the station; the end in water or on something | water at the station |
| *Belfast* to *Dundalk* | laid, $588,542 | laid, $618,065 |
| *Wexford* to *Dundalk* | laid, $2.85 million | **refuted:** ground of 47° where 45.8° is the most |
| *Rochester* to *Minneapolis*, *Detroit* to *Toledo* | a stub fails | **refuted:** laid |

**The two of *Germantown* were known to fail at a stub, and nothing in the engine stands there.** The likely reason is a building of that start. The engine draws its towns otherwise and does not know of the strips that the original keeps free, so its houses stood on every one of the eight places above. They are therefore not in the way of
a rival's stub or station (declared); the levels under them count. In the original a building barred 2 of 176 places.

**4. *British Isles:* nobody founds a company in 32 games of 32, in ten years, before the levels and with them. Holds,** as in the original's twelve. Before there was one in every game.

**5. *Germantown*** on *Normal*, 32 games with the levels: **the mean holds, the range is refuted.**

| Months | Original | `rivals` 7 | `rivals` 8 |
| ---: | ---: | ---: | ---: |
| 12 | 8 | 8.2 | 8.1 (8 to 9) |
| 36 | 8 | 9.5 | 9.3 (8 to 14) |
| 60 | 8 | 15.0 | 13.1 (8 to 22) |
| 84 | 9 | 27.0 | 20.6 (11 to 34) |
| 120 | 13 | 53.2 | **41.3** (16 to 71) |

41.3 is under the 47.6 that was declared. The original's 13 lies under all 32 games, though it was to lie among them, and so does its 9 after 84 months. Before the levels came, at the price of *Easy*, the mean was 53.0 after 120 months, and 68.3 with `rivals` 7.

Both columns came out the same to the train on main at b9aa528, with `rules` 10 and `events` 2. There *British Isles* has 2.0, 2.1, 2.2, 2.6 and 3.1 trains with `rivals` 7 and none with 8.

**Two scripted games** went otherwise by it. ***Britain*** is won in gold with each of the seeds 7 to 10: in July 1843, April 1842, November 1842 and May 1842, and with `rivals` 7 in May, January, December and March 1842. ***Texas Tea*** (seed 7) had its $600,000 for the line to *San Antonio* four years sooner,
and could then not pay $180,000 for the locomotive on sale in 1893. The script now waits for $750,000.

**A rival's line counts as track that was placed** (trigger 6 of a map's events, `0x00404564`), as [scenario-rules-v1.md](scenario-rules-v1.md#when-a-build-is-judged) has it: at once, since nothing takes it back. Declared before it was run: a game in which the player places nothing sees such an event with `rivals` 8 and not with 7. It does
(`a_rivals_line_counts_as_track_that_was_placed`).

**Not as in the original:** bridges over a gorge, for which the track of the other companies lies on the ground here (the player's goes over since 2026-12-28); a line bends around nothing that stands in its way, and is given up; a stub at the old railway of a later line is not laid.

### What is left in *Germantown* after `rivals` 8

#### Declared before the engine's games were taken apart

2026-12-26. With `rivals` 8 the others have 41.3 trains after 120 months, the original 13. Known of the original: four companies, one line each until the ninth year and five lines after it, 8 trains until the fifth year (g1); what each earned in 1851, 1852 and 1853 (g1, k1); twelve looks for a line, ten of them with too little money. **Not looked at in the engine:** lines, trains a line, and what a company earns, of 32 games with `rivals` 8, seeds 100 to 131, each January.

- **How it is parted.** Trains are companies times lines a company times trains a line. A line is a station after the first. For January 1853, 1855, 1857 and 1860 the logarithm of engine over original is shared out among the three. The largest share is the largest difference.
- **What feeds it.** For companies that still have their first line alone: the year's revenue, its costs, interest and what is left, in 1851, 1852 and 1853, beside the original's four. And their cash each January.
- **Guessed:** (a) lines have more than half of the share in 1855 and in 1860. (b) The engine's first lines bring more than the original's $147,000 a company in 1852 and $88,000 in 1853, by over 25 % in the two years together. (c) In 1851 they do not, to 25 %, since on one railway the two agreed.
- **The first cause to take up** is what separates the two in the earliest January in which cash differs by more than $100,000 a company, not the largest number after ten years, which is its interest.

#### Declared before the rivers were looked at

The same day, after the parting above had been counted. The engine's first lines are most often *Detroit* to *Toledo* (25 of 128) and *Rochester* to *Minneapolis* (14): the two pairs at which the original failed at a stub, both times it was watched. A part of a line may not begin or end in water (`0x00449980`), and for the original a river
above sea level is water; for the engine it is none ([bridges-v1.md](bridges-v1.md)).

- **In both pairs a stub begins or ends in a cell that the map's own table calls water and the engine does not.** If in neither, rivers are not why.
- **None of the eight stubs that g1's lines have does.** One that does refutes the reading.

#### What came of it

The same day. 32 games of *Germantown* with `rivals` 8; the original is g1, one game. **It is the lines, and they come from what the first line earns.**

| January | Lines, original | Engine | Trains a line, original | Engine | Share of the lines |
| --- | ---: | ---: | ---: | ---: | ---: |
| 1853 | 4 | 5.0 | 2.0 | 1.9 | all |
| 1855 | 4 | 6.9 | 2.0 | 1.9 | all |
| 1857 | 4 | 9.0 | 2.25 | 2.3 | 98 % |
| 1860 | 5 | 12.7 | 2.6 | 3.3 | 81 % |

What a company brought in and had, in thousands of dollars; the engine's with one line alone, which are fewer and the poorer each year (all of them in brackets):

| | Original, passengers and mail | Freight | Engine, passengers and mail | Freight | Cash the January after, original | Engine |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1851 | **9** | 103 | **68** (73) | 138 (167) | 201 | 223 (216) |
| 1852 | 30 | 141 | 69 (89) | 88 (171) | 206 | 218 (228) |
| 1853 | 24 | 96 | 62 (104) | 115 (251) | 96 | 194 (252) |
| 1854 | 20 | 55 | 62 (140) | 103 (325) | 25 | 159 (232) |

- **(a) holds:** lines have 110 % of the share in 1855 and 81 % in 1860.
- **(b) holds against the numbers it named, k1's, with 42 % more, and not against g1's own two years, with 15 %.** So it says little.
- **(c) is refuted:** in 1851 the engine's companies earn $240,000 and the original's $112,000. On the original's own railway the engine earned the original's sum. So **its railways lie elsewhere**.
- **The rule for the first cause failed as it was put.** The earliest January with $100,000 between them is 1851, and there the original has more: it had 1.25 bonds a company and the engine 0.87. From 1854 on the engine has more.

**Where they lie.** 39 of the 128 first lines are *Detroit* to *Toledo* or *Rochester* to *Minneapolis*, which the original cannot lay. The original's own four and *Rochester* to *Mason City* of g2 are 11 of 128.

**Both declared points about the rivers hold.** *Minneapolis* has its stub's end in water by the map's table, towards *Rochester*, and *Detroit* towards *Toledo*, with a reach up to 8.4; the engine sees none there. None of the eight stubs of g1 touches water, whatever the reach. By the same table *Cleveland* to *Akron*, *Memphis* to *Jackson* and *St. Louis* to *Springfield* fail, looked at afterwards. With them it is 64 of the 128.

**How much it weighs,** by a copy in which the ends of the parts and the station's place go by the map's table. A measure of weight and no rule yet:

| Months | Original | `rivals` 8 | With the rivers |
| ---: | ---: | ---: | ---: |
| 12 | 8 | 8.1 | 8.0 (8 to 9) |
| 36 | 8 | 9.3 | 8.8 (8 to 11) |
| 60 | 8 | 13.1 | 10.6 (8 to 18) |
| 84 | 9 | 20.6 | 14.3 (8 to 22) |
| 120 | 13 | 41.3 | **23.4** (8 to 46) |

**The original lies within the games at every month, for the first time.** The original's five first lines are 30 of the 128 now. The companies earn $190,000 in 1851, $53,000 of it from passengers and mail: still 1.7 times the original's, and that is the next thing to ask.

**To take up first: rivers above sea level are water for a rival's line.** `rt3_kit::cellstate` reads the table already; the session has to be given it. Not measured: bridges over these rivers along the way, which the copy does not charge for, and *British Isles*.

### Rivers above sea level (`rivals` 9)

**The rule.** For a rival's line water is what the map's own table calls so (`0x00449980`): a shore class, or the flag of a river, at whatever height, beside what the heights show. By that

- no stub and no bend begins or ends in such a cell;
- a bridge carries the line over one on its way, and is paid for; one with the shore class of open water waits for 1895;
- no station stands with a shore class in the cells about it (`0x004499c0`, where the flag alone does not count), or with its own track over a river, where a bridge would stand beside it (`0x00494240`).

The player's track, and that of older games, goes by the heights as before.

#### Declared before it was measured

2026-12-26, with the rule built and no game run. Known: the copy above, which had no bridges and only the ends and the station's cells.

1. ***Germantown:*** the mean at 120 months is within 25 % of the copy's 23.4, and the original's figure lies within the 32 games at each of the five times.
2. ***British Isles:*** still nobody founds a company, in 32 of 32.
3. **The four first lines of g1** are laid at the same places with the same number of pieces. Their price may grow by bridges: by less than 2 %, since they came within 0.9 % of what the original's pieces keep.
4. **The two pairs of *Germantown* that failed for Track C** are refused.

#### What came of the rivers

The same day, *Normal*, 32 games each. **All four hold.**

| Months | *Germantown*, original | `rivals` 8 | `rivals` 9 |
| ---: | ---: | ---: | ---: |
| 12 | 8 | 8.1 | 8.0 (8 to 9) |
| 36 | 8 | 9.3 | 8.7 (8 to 11) |
| 60 | 8 | 13.1 | 10.6 (8 to 18) |
| 84 | 9 | 20.6 | 15.2 (8 to 28) |
| 120 | 13 | 41.3 | **23.4** (8 to 41) |

1. ***Germantown* has 23.4 trains after 120 months,** as the copy had, and the original lies within the games at each time. One game of the original is little to hold 32 against: that it is not refuted does not show that the mean is right.
2. ***British Isles:*** nobody, in 32 of 32.
3. **The four lines of g1** have the pieces they had, 124, 176, 131 and 216, and no bridge. In the copy that asks for them alone, at a rival's price, their track costs $407,819, $432,068, $412,144 and $663,203: within 0.9 % of what the original's pieces keep.
4. ***Rochester* to *Minneapolis* and *Detroit* to *Toledo* are refused,** and so are *Cleveland* to *Akron*, *Memphis* to *Jackson* and *St. Louis* to *Springfield*.

**It is more than rivers.** The table's water above sea level has lakes too: 25,452 cells of the Great Lakes on *Germantown*, flat at heights 168 to 175, which the engine took for land. A rival's line keeps off them now. The player's does not yet: [#613](https://github.com/diegoami/rt3engine/issues/613).

#### The next lead: passengers and mail

Not taken up yet. In 1851 g1's four companies took $9,000 each from passengers and mail, and the engine's, with the rivers in the copy, $53,000. Freight was $103,000 and $138,000. On the original's own railway the engine's express was 1.6 times the original's ([above](#the-running-accounts-on-one-railway)), so the rest is in which towns are joined, how many houses those have as a new game opens, and how large the stations are.
Four of the original's five first lines are 30 of the engine's 128, so where a line runs is not all of it.

**The $9,000 is a mean that misleads.** By company and year, from the books in g1's January saves:

| | *Saginaw Western* | *Madison & Dubuque* | *Indianapolis & Lafayette* | *Toledo & Lansing* | The engine's 128, `rivals` 8: mean | With none at all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1850 | 24,320 | 0 | 16,033 | 0 | 40,683 | 46 |
| 1851 | 0 | 0 | 34,783 | 0 | 73,108 | 24 |
| 1852 | 58,871 | 43,732 | 16,843 | 0 | 88,908 | 9 |
| 1853 | 14,316 | 44,650 | 35,049 | 0 | 104,268 | 13 |
| 1854 | 17,625 | 17,852 | 46,239 | 0 | 139,759 | 5 |

So the first question is why a train of the original so often carries no passengers and no mail: eight of the twenty years above have none, five of them *Toledo & Lansing*'s. Track C reads the original's side; which trains and cars the engine's rivals run is still to be counted.

#### Declared before the towns were counted

2026-12-26. Track C set the engine on g1's own railway for four years: $361,000 of passengers and mail for the original's $330,000. So pay and crowds are right, and the cause lies in the new game: in which towns are joined, in how large they are as it opens, or in the stations. Known here: by `rivals` 8 the engine took $97,000 and $98,000 in 1851 on *Mount Pleasant* to *Saginaw* and *Dubuque* to *Madison*, three games each, where the original's took nothing in that year and up to $59,000 later.

Counted in January 1852 of 32 games with `rivals` 9, and in g1's save of the same month: for the towns of g1's four lines the buildings that send out passengers, by number and by size, in the town and within the reach of its station; the size of the station; and for all first lines the way in cells and the express of 1851.

- **If the choice of towns is the cause,** the pairs that the original has too bring under $35,000 a year here, 1851 to 1854, as there ($20,600 is its mean).
- **If the towns are the cause,** g1's eight towns have over 25 % more houses, by size, in the engine's new games than in the save.
- **If the stations are,** the same towns have a larger one here in more than half of the cases.
- More than one can hold. My guess is the second.

#### Declared before founders chose in the original's own opening

The same day, after the count (which is below). *Chicago* to *Milwaukee* is the engine's first line 17 times of 128, more than any other, and in neither of the original's two games. The engine starts from g1's saves of its first months, before a chairman founds, with the original's buildings and loads; 32 seeds, a year.

- **If *Chicago* to *Milwaukee* comes in 4 or fewer of the 128 companies there,** the engine's opening is why: what stands in the towns, or what they handled in the year before.
- **If in 12 or more,** it is not the opening, and the search or the laying of that line differs from the original's.

**The test above was not a fair one.** *Chicago* to *Milwaukee* came 0 times of 128, but nor did *Mount Pleasant* to *Saginaw* or *Dubuque* to *Madison*. A game begun from a save of the first year takes the loads of the year before from the buildings' counters, which are empty then. The original has the sums in its towns' records (`+0x306`, `+0x30a`, `+0x30e`), and by them *Minneapolis*, *Detroit*, *St. Louis*, *Memphis*, *Mount Pleasant*, *Madison*, *Saginaw* and *Indianapolis* lead, in this order.

**Declared before it was run with those sums,** in a copy that takes them from g1's start: *Mount Pleasant* to *Saginaw*, *Dubuque* to *Madison*, *Indianapolis* to *Lafayette* and *Toledo* to *Lansing* are together at least 32 of the 128 first lines, a quarter; they are 18 in the engine's own openings. Under 32, and the search differs from the original's by more than the opening.

#### What came of it: the opening is the cause

The same day. **Neither the towns' size nor the stations are why; what the towns make as a new game opens is.**

- **The towns are as large:** the houses of g1's eight towns come to 66 in its save and to 67.1 in the engine's games. *Refuted, and it was my guess.*
- **The stations are the same** on the same pairs, but in one game of 18.
- **On the same pairs the express is near:** *Indianapolis* to *Lafayette* $29,400 a year (28 years) for the original's $33,200, *Dubuque* to *Madison* $27,100 (23) for $26,600; *Mount Pleasant* to *Saginaw* $71,800 (11) for $22,700. All three together $36,100, just over the $35,000 that was declared, so by that line choice is not proven the only cause.
- **All first lines** of `rivals` 9 bring $40,600 of express a year with one line, where the original's bring $20,600. *Chicago* to *Milwaukee*, 17 of the 128, brings $100,200.

**Given the original's own sums, the founders choose as its founders do:** *Dubuque* to *Madison* 32, *Mount Pleasant* to *Saginaw* 30, *Indianapolis* to *Lafayette* 29 and *Lansing* to *Toledo* 15 of 128: **106, where 32 were declared.** With *Mason City* to *Rochester* of g2 it is 119. So the search, the worth of a town, the pairs and the way are right on this map.

**The project's runs of the original share their openings.** Buildings of the saves of new games just begun, by model and place:

| Map | Games | What is the same |
| --- | --- | --- |
| *British Isles* | n1, n3, n5; n2, n4 | 513 of 513 in the first three, 520 of 520 in the other two, none between the two kinds. The control save has 472 of its 530 with the second kind |
| *Germantown* | g1 (1.05) and h1 (1.06) | 831 of 999 and 989 |

**First read as "the original's openings hardly vary": that was wrong.** Track C read the generator the same evening ([#616](https://github.com/diegoami/rt3engine/issues/616)): an opening is one number from 100 to 5,000, and the project's script came to 314 (g1, g2, h1, n1, n3, n5) or 1620 (n2, n4) each time. A player gets any of 4,901. I had taken a habit of the runs for a rule of the game.

What stands: **g1, g2 and h1 are one draw,** and 32 games of the engine are 32. To hold many of ours beside it is right, but the original's side of every comparison on *Germantown* has been that single opening, and it has towns unlike most of the engine's: over 32 seeds *Mount Pleasant* is worth 0.4 to 9.6 loads and in g1 11.1, *Minneapolis* 3.1 to 23.1 and 22.8, *Milwaukee* 1.3 to 13.4 and 1.6. The sum of all towns agrees, 196 to 287 for 226. So a part of the difference in trains may be the luck of that opening, and no fault of the rules.

**Ten years from g1's opening,** in a copy that begins from g1's save of month 3 and takes the towns' sums of the first year from it; 32 games with `rivals` 9. Fewer than 23.4 at 120 months had been guessed:

| Months | Original, g1 | The engine from its opening | The engine's own openings |
| ---: | ---: | ---: | ---: |
| 12 | 8 | 6.2 (2 to 8) | 8.0 |
| 36 | 8 | 8.6 (8 to 11) | 8.7 |
| 60 | 8 | 9.9 (8 to 13) | 10.6 |
| 84 | 9 | 13.2 (8 to 21) | 15.2 |
| 120 | 13 | **18.6** (11 to 29) | 23.4 |

After 12 months there are fewer than the original's 8: some chairmen found later than theirs did. Why was not looked at. The original has one game, so its 13 being below the middle of 18 may be chance or not.

**Next:** to begin the engine's games from the towns of number 314, which Track C builds as an option. That sets like beside like.

**A fault found on the way:** a game begun from a save of the first year reads the towns' worth from counters that are empty then. The save has the sums (`+0x306` and the two after it).

### The next line (`0x004019e0`, `0x00406050`)

| What | Where |
| --- | --- |
| **When:** 180 to 360 days after the last look, times (300 less how readily they extend, in percent) / 200, or twice that for a company nobody runs. 90 days later where none was found | `0x004019e0` |
| **How large:** no more with 25, 21 or 16 joined stations. The map has one of the three (`+0x4c78`) | `0x00406050` |
| **What it can spend:** its cash, times (200 plus how readily they spend) / 300. With fewer than four stations also what the bank would give: $400,000 to $2,000,000 by its rating with $1,000,000 more. $400,000 is the least | `0x00406050` |
| **And overdraw:** $150,000; $350,000 for one that earned over $80,000 in each of two years, $500,000 with fewer than four stations; 1.7 times that over $250,000 a year; 1.35, 1 or 0.8 times by the map's setting. $100,000 less than it has where the bank gives nothing | `0x00406050` |
| **Which town:** what it is worth to the company, by 80 to 120 % by chance, times 30 / (way to its nearest station + 13); less from 50 cells on and nothing from 121. Nothing for a town it serves | `0x00406050` |
| **What a line may cost:** that number times 17, more with much cash and with few stations, less with many. A town for which that is under $500,000 is left out | `0x00406050` |
| **Up to ten towns** are tried until two can be reached; the one worth most for its price is built. Those that failed are passed over the next time | `0x00406050`, `0x004046a0` |
| It leaves its railway where that is nearest to the town | `0x004046a0` |
| **It pays first and borrows after:** a bond in the next month where that leaves it too far below nothing ([rivals-v1.md](rivals-v1.md)) | `0x00401c50` |
| Only a company that found nothing to build, or has over $1,000,000 left, buys back shares and repays bonds under 10 % | `+0xd18` |
| **Bars of a map:** no trains, no track, no stations: each keeps it from building at all | `+0x4aa3`, `+0x4aa7`, `+0x4ab3` |

### A second track and industry

| What | Where |
| --- | --- |
| **In November**, with $100,000: a second track beside every piece that more than 300 trains a year pass, and the pieces by the stations there | `0x004059e0` |
| **In November or December**, one look a year ([rival-industry-v1.md](rival-industry-v1.md) has all of it), with $300,000 and two stations: the industry on the map that earns most for its price, by the last five years with the latest counting most. It has to stand for three years and earn $5,000, and to bring more than 9 % (6 to 11.4 % by how readily they buy) and 1 % more than its dearest bond. One with a station of the company in its cell counts for 1.1, any other for 0.85 | `0x004014b0` |

### What weighs in

- **Character:** of the seven numbers of each of the 41 characters four are used here, from 20 to 200 % each: how readily they found (the first), spend (the fifth), extend (the sixth) and buy industry (the seventh). Table `0x005f2d2b`, 39 bytes each.
- **Difficulty** plays no part in founding, or in where and when a line is laid. It is in the price of a computer's track and in what its trains are paid (`0x005f3d08`, `+0xd31`).
- **Unknown:** what sets the map's three steps apart in the editor's own words, and whether a computer ever buys the right to a country.

## In the engine

A game with `boot.rivals` 1 runs the trains of the companies the map starts with. Version 2 adds
founding and building. Version 3 adds share deals and mergers. Without a rivals version the
other companies stand idle. Kept games of *East Coast, USA* (`1`) and *Louisiana* (none) are
pinned with their digests.

[#523](https://github.com/diegoami/rt3engine/issues/523) starts new games with `rivals` 4. The table
seats required computer players, fills the optional seats on campaign maps, and gives each seated
chairman the cash from their seat. On other maps, **Computer Players** adds optional seats in
table order. The launcher offers the count above **New**. The command-line equivalent is
`rt3ctl sim session init --map <name> --costs --computer-players <n>` with the usual checkpoint,
log and horizon options. A positive count is written to the boot and log header as
`computer_players`. An absent count means zero added seats. Sandboxes have no company finances.

A chairman whose company ends keeps their original minimum wait. The startup territory flag
lets a founder plan and lay its first line through restricted territories. Any extensions use
the company's own access. The version-3 *British Isles* pair in `tools/fixtures/session-rivals-3`
was made at `730caff` with seed 7, a 24-month horizon, 60 ticks and an order to extend the horizon
to 36 months. Its replay checks the saved digest and the early company the older rule founded.

- **By the player's laws.** A rival is seated in the place of the player's company and builds by the same steps as an order: the same checks of ground, water, buildings, rights, year and the map's limit to track, and the same
  price. It sees the player's track and stations and those of all others as in its way. It ends on none, runs along none for more than 100 units, and crosses them.
- **No order is written.** All of it follows from the seed and the player's orders, so a replay has the same lines to the bit. A rival's stations, trains and paths have numbers of their own: what the player's orders name stays what it was.
- **A railway a rival built is as one that stood on the map** for everybody else: drawn, crossed, refused as an end, counted, destroyed by events, idle after its company's end.
- **One look for a line in a tick.** Each company and each chairman has a tick of the month for it. A search has bounds.
- **The same on Linux and Windows.** What a rival lays is worked out anew on each. Lengths were taken with the system's `hypot`, in which the two differ in one of eight; the engine now has the steps of
  glibc 2.39 for it (`engine::exact`), so no older game made there changes. Newer releases of glibc round some lengths otherwise too, as the project's own checks on Ubuntu 26.04 showed. The bends' points lie on a grid of a thirty-second of a unit, since sines differ too. Five maps played for ten years gave the same digest in each year on Linux and under Wine 9. With each system's own `hypot` two years of twenty did not.

**In the window** a paper says who founds a company and where its first line runs, and the clock waits. A line that is opened later is said in the corner and kept in the news. All else is as for the companies a map starts with: the list, the page, *Go there*, the words by the pointer.

### What a line costs, since `rivals` 7

A new game has it. Kept games go on by the rule they began with; `tools/fixtures/session-rivals-6` is a *Germantown* of 20 months from before it, with four first lines, made by the program of `989f966`.

- **By its parts.** The engine finds one way between two stations and lays it as one line, as before. For the price it cuts the way where the original's parts meet: the stub of a new station reaches as far from the town's marker as the original's does (6.4 to 9.4 cells, by how many buildings the town has), and the rest is cut in the middle. The track under a station belongs to its stub. A first line has four parts, a later one three. The half at the lower end is laid first.
- **Stations** are small, medium or large by the houses of their town, at $50,000, $100,000 and $200,000 in the original's files, times what the map's events do to that price.
- **A larger station reaches further,** 1.6 and 2.4 times as far as a small one, as those that stood on the map do. It is drawn in its size, but stands in the way as a small one does.
- **A shed is $100,000 and a tower $30,000.** The original's files say so (`Maintenance Facility.bca`, `Service Tower.bca`), and with them the station sums of g1's four companies come out.
- **Sheds and towers are in the books and the upkeep only.** They stand with the last new station of the line under *Stations*. **The window draws none, nothing can destroy them alone, and every station still does their work.**
- **A line is judged by the price of its pieces once and its stations.** Sheds, towers and the repeated charge are not in it, as in the original.
- **A founder builds the best of its lines at any price.** A laid line is then a reason to borrow until the account is above -$30,000, as a bought train is.
- **A person's line stays one part,** with a small station and no shed.

**Assumed:** the cut in the middle (the original's bend lies at 30 to 70 % of the way, at the flattest place); three parts for every later line, though a stub at the old track is possible; that the lower end is the one a line goes on from, where the original compares the ground at the ends of the stubs (three of g1's four lines go on from the lower stub). The place of sheds and towers has no use yet and is not worked out.

## Medals

| What is asked | Now |
| --- | --- |
| Highest net worth of all players: *Third Republic*, gold | **judged**, by cash and shares of their own companies. The scripted player wins it |
| Number of companies is one: *Britain* and *Germantown*, gold | **judged, and hardly to be won** before #433, by which the player buys them up ([mergers-v1.md](mergers-v1.md)): it takes that no other company is left. In this version the others have to fail by themselves: in the play of *Britain* with seed 7 both still ran at its end. The briefing says so |

What was missing for the second was **merging**.

## Declared

- **A town is worth** the loads its registered buildings made and used in the previous full year, plus 0.12 loads per unit of house size, since `rivals` 5. The same value enters the first-line and extension searches, at `0x00404d90` and `0x00406280` in vanilla 1.05. The annual pass at `0x00422378` calls `0x00420d40` to collect the building counters. Every partial year leaves the previous total in use. The three-year warm-up supplies the first valuation. In older games, or without the town records, a builder estimates loads from the building types within four cells of the town.
- **The way** is looked for by the engine's own search, as the *Route* button does, not laid straight. It costs what the ground costs, keeps off other lines and may cost up to half more than the cheapest: that takes much less time. No tunnel and no overpass is planned, and other lines are crossed on the level.
- **Fewer tries** before `rivals` 7: five pairs for a first line, four towns for the next one. Since then 20 and 10, as the original.
- A first line costs no more than the company has, before `rivals` 7.
- The name of a company: the two towns of its first line. The original has a list of names.
- It pays the player's price of track, without the computer's factor.
- Towers and sheds stand along a line since `rivals` 10. Since `rivals` 7 they were paid for and kept up, and every station did their work.
- It buys its first trains as it opens the line.
- **A later line never ends in a town that another company serves,** nor leaves from the company's own end at a station, since `rivals` 11. In the original such a line goes round in circles and fails wherever it was seen; by luck one might succeed ([watched](#watched-why-a-later-line-fails)).
- The right to a country is never bought.
- What a map says for the moment track is laid is not asked for a rival's line; its months, weeks and years are.
- A chairman's dealings in other companies' shares are not there, so their worth is their cash and their own company's shares. They are there since #433 ([mergers-v1.md](mergers-v1.md)).

For `rivals` 5, a building's activity belongs to its registered town. Production or consumption
during a partial year must not change the stored value. A house adds its size allowance at the
rollover. A resumed calculation must retain both the completed-year town totals and the running
building counters. A kept `rivals` 4 *Germantown* game must retain its digest after 14 months,
including the route choices made during that time.

## Not built

- **A second track** by rivals: the engine does not count the trains that pass a piece.
- **Industry bought by rivals:** an industry here has no owner but the player.
- *(Built since #433: [mergers-v1.md](mergers-v1.md))* **Shares of other companies and mergers**, the next step, with the end of the player's own bad company ([rivals-v1.md](rivals-v1.md#not-built)).

## How they fare

With a player that does nothing (`rivals_alone`, seed 7, release build). It shows that they build and live, not that they do as in the original.

| Map | After | Founded | Lines opened later | What there is |
| --- | --- | ---: | ---: | --- |
| *Britain* | 25 years | 2 | 31 | 17 and 18 stations, some 1,100 miles and 20 trains each |
| *Third Republic* | 25 | 3 | 54 | 19 to 21 stations each, 18 to 21 trains |
| *Germantown* | 25 | 4 | 17 | 5 to 7 stations each |
| *Mississippi Valley* | 25 | 7 | 84 | 4 to 22 stations, 3 to 37 trains |
| *Coast to Coast* | 20 | 3 | 65 | 23 or 24 stations, 83 to 100 trains |
| *East Coast, USA* | 20 | none | 18 | the two of the map have 14 and 10 stations, from 3 each |
| *Eastern China* | 25 | 3 | 46 | two with 25 stations; one with two stations owes $10M, and the map lets nobody be wound up |
| *Tex-Mex*, *East of Mississippi* | 25, 20 | 3 each | 19 each | one company each was wound up |
| *Japan Trembles* | 20 | none | none | the map limits track, and its other company has too little for a line |

**On 11 of the 32 offered maps nobody else ever comes:** *Argentina Opens Up*, *California Island*, *Central Pacific*, *Crossing the Alps*, *Dutchlantis*, *Eastern Canada*, *Italy*, *Pacific NW*, *Rhodes Unfinished*, *South East Australia* and *Spanish Mainline*.

### Declared for a run of the original

2026-12-25. Since towns gain buildings ([#494](https://github.com/diegoami/rt3engine/issues/494)) other companies grow faster, and nothing says which is right: none of this was ever held against the original. `rivals_spread` gives how many trains all others have together, over 32 new games
(seeds 100 to 131) in which the player does nothing and every question gets its first answer:

| Map | After | Trains, before #494 | Trains now | Companies now |
| --- | --- | --- | --- | --- |
| *Germantown* | 3 years | 9 to 19, mean 13.1 | 8 to 19, mean 12.4 | 4 |
| | 5 | 14 to 39, 24.2 | 10 to 43, 25.2 | 4 |
| | 7 | 25 to 66, 38.9 | 19 to 72, 48.7 | 4 |
| | 10 | 34 to 121, 65.0 | 51 to 140, 104.2 | 4 |
| *British Isles* | 1 month | not run | 2 in every game | 1 |
| | 6 | not run | 2 to 4, 3.1 | 1 or 2 |
| | 12 | not run | 4 in every game | 2 |

**First, what is there already:** the seven quiet years of *British Isles* ([town-change-v1.md](town-change-v1.md)) hold the other companies too. To be counted in the saves of the 1st, 6th and 12th month of each: the companies beside the player's that are not wound up, and their trains.
What was known when this was written: that in three runs of two months nobody had founded one ([fidelity-first-difference-v1.md](fidelity-first-difference-v1.md#a-new-game-beside-it)). Nothing of the later months was looked at. Those runs start from a save and not from a new game,
which may matter for who founds when.

**Then, new games:** *Germantown*, 1.05, the player does nothing and gives each question its first answer, at least three games and better five, ten years each, saved as each year begins. To be counted after 3, 5, 7 and 10 years: the same two numbers.

**The rule, for each map and moment:** the engine is refuted if the mean of the original's trains lies outside the middle 99 % of 10,000 means of as many of the engine's 32 games, as `rivals_spread` works it out. No run is left out for its figures. If the original's games were begun at another
difficulty or with other settings than the engine's, that is said and not repaired.

#### What came of the quiet years

2026-12-25, counted by Track C. **The engine is refuted at every moment.** After 1, 6 and 12 months each of the seven years has no other company, no train and no station of one. The engine has 2, 2 to 4 and 4 trains. The seven are one start loaded seven times, but that start is a new game saved at once.

In all seven the chairman's wait stands at 62 days until 1 March, and from 1 April on at 62 + 1,680 (Track C). That is what the reading says of one who looked for a first line and found none. In the twelfth month he has 1,000 shares of a company: he deals in shares from then on, as one who gave up
(`+0x29e`).

**Why the engine has them.** Two faults and one open question:

1. **Its first company, on the sixth day, is a fault.** The map winds up two companies as the game begins, and the engine lets the chairman of a wound-up one found another at once: it sets his wait to nothing. He should keep it.
2. **Its second, in September, is another.** Its chairman sits in an optional seat and should not be there. The engine takes everybody the map has in use, with the cash of their records.
3. **Open: why the original finds no line** where the engine finds *Cardiff* to *Newton* and *Dublin* to *Wexford*. With both faults mended the engine's one chairman would still found a company after his wait. Two reasons were declared and refuted: the towns' sums and the place of the station, both below.

`crates/rt3ctl/tests/rivals_start.rs` checks both faults in new games. Why the number of trains
in *Germantown* grows so quickly is tracked in [#538](https://github.com/diegoami/rt3engine/issues/538).

#### Declared to test the seating and the wait

Not one of these games was looked at. New games of 1.05 with the setup screen as it opens, saved at once; none has to be played:

| Map | In use beside the person | Cash |
| --- | --- | --- |
| *Louisiana* | player 2 alone, of 3 | $100,000 |
| *Mississippi Valley* | 2 and 3 alone, of 7 | $100,000 |
| *Third Republic* | 2, 3 and 4 | $200,000, where the records have $100,000 |
| *East Coast, USA* | 2 and 3 | $300,000, where the records have $31,700 and $8,240 |
| *Coast to Coast*, *France* | nobody | |

And each in use has a wait of whole days from 45 to 270 that is not the map's, but by chance (1 in 226). **One row that is otherwise refutes the seating.** *East Coast* holds only if no event of its start moves their money; if one does, that is said and the row is not counted.

**What came of it:** The five original vanilla 1.05 saves in `rivals-saves.tar.xz` were checked
again for #523. *Louisiana* seats player 2 with $100,000 and a 161-day wait. *Mississippi Valley*
seats players 2 and 3 with $100,000 each and waits of 259 and 66 days. *East Coast, USA* seats
players 2 and 3 with $300,000 each and waits of 45 and 142 days. *Coast to Coast* and *France*
seat only the person. Those five rows hold against the declaration.

***Third Republic* is as declared too** ([rivals-observed-v1.md](rivals-observed-v1.md#third-republic-played)), played on
2026-12-26 after a first try had failed. That first try: its installed map seats three mandatory
computer players with $200,000 each. Both archived alternate starts identify *Alternate USA*
in their saved metadata. A new locked vanilla 1.05 capture opened the staged *Third Republic*
map with only its campaign flag cleared. Wine 9 under 32-bit emulation reached
`Loading Color Map...` with both WineD3D and DXVK and stalled before the briefing or a save.
The installation verified unchanged after both runs. The capture is tracked in
[#551](https://github.com/diegoami/rt3engine/issues/551).

Of new games of *British Isles* that are played: no company of another before the chairman's wait is over, in any. If one founds a company at all, both its towns are in Wales or Ireland. *Mexico* restricts every town and lifts the rights: if in three games neither of its two
chairmen founds a company in the first three years, the reading of `+0x4b07` is refuted.

#### Declared before the towns' sums were looked at

2026-12-25. What a town is worth for a line is worked out from three sums in its record (`+0x306`, `+0x30a`, `+0x30e`; `0x004010f0`). **They are written at one place in a game, `0x00420d40`, and that is called from one, the yearly step of the towns (`0x00422378`).** The engine counts the loads at the moment it
looks. In the original's first year a town would so be worth what the map file says, whatever it makes.

What was known: seven quiet years of *British Isles* in which the chairman looked for a line in March and found none. Not looked at: these sums in any map or save, and Track C's five new games.

1. **In a new game of *British Isles* no two of the 8 open towns have a sum above nothing and lie at a right distance.** If two do, this is not why no line is found, and the reading is refuted as the cause.
2. The sums of a new game are those of its map, for every town, in the two control saves. If they differ, they are written at a place that was not found.
3. After the first turn of a year the sums of towns that make something are above nothing, in Track C's quiet runs.
4. In Track C's five games no chairman founds a company in the first year, whatever his wait. **One that does refutes it**.

**What came of it, the same day: 1 and 2 are refuted.** The sums are nothing in 40 of 41 maps, but not in a new game: in both control saves all 44 towns of *British Isles* have some, *Dublin* 10.2, 7.6 and 15, *Cardiff* 0.08, 0.43 and 7. The opening fills them. **So this is not why no line is found,** and 4
is withdrawn with it. What stays of the reading is that the sums change once a year only, where the engine counts the loads of the moment.

#### Declared: one place for a station

2026-12-25, read in `0x00402cb0`, `0x00401300`, `0x00404ce0` and `0x004197e0`. **A town has one place for the station of a first line, for each of the four ways its track may leave.** The way is the axis along which the other town lies further. The track runs through the town's marker and ends 6.4 to 9.4
cells from it, by the town (`+0x296`). The station stands beside it, 1.44 cells from the marker, on the side where the town keeps two strips free as it grows. If something stands against it at either end, the pair is given up: no other place is tried, and one of the two towns is left out by chance.
The engine looks for any place within the reach of a station, and nearly always finds one.

At the opening a town's buildings may stand on those strips and streets ([town-change-v1.md](town-change-v1.md#the-ground-of-a-building)). So a new game's own buildings can bar the first line.

`building_ground_against_saves --founder` asks this of a save: for each town and way whether a building's body, water beside it, or ground levelled to another height (over 40 from the mean) stands against the station, or a building against its track; then 10,000 looks of up to 20 pairs. The line between the two ends is not tried, so it can only find too
much. **It was run on no save before this was committed.** What was known: that the original founds no company in *British Isles* in the seven quiet years, which are one start.

1. **In the control save of *British Isles* a look finds a free pair in under 1 of 10 cases.** That is the start the seven years come from. If it finds one in over half, the places are not why no line is found. Between the two nothing is said.
2. Of Track C's five new games: one whose own start has no pair that is free at both ends founds no company in its first year. **One that does refutes this.** A game with free pairs says nothing by founding none, as the way between was not tried.

**What came of it, the same day: the places are not the reason.** In the control save of 1.05 a look finds a free pair in 10,000 of 10,000 cases, where under 1,000 was declared and over 5,000 refutes. 7 of the 13 pairs are free at both ends, and 129 of all 176 places. Two other saves of a start give 7,234 and 7,722. What bars a place
is water (36) and height (10), and only twice a building.

**So why the original finds no line is still open.** Looked at afterwards, which tests nothing: *Dublin* to *Dundalk* is 23 cells of dry land between the ends of the two towns' tracks, with no slope over 15 % along four cells, and both places are free. *Dublin* to *Wexford* is 47 dry cells. A reason that holds for these is hardly one of
the ground. How the program lays the pieces of a trial line (`0x0049d380`) was read in part: a founder's rights are not asked for along it.

No page here records that the original founded a company in the first year of any map. **The next thing to ask is that:** a quiet year of *Germantown*, which has four chairmen and no territories. If none founds there either, the reason is general and not in this map. **It does found there** (Track C, 2026-12-25): four of four, each at the first turn of a month past the wait. So the search works, and the reason lies in *British Isles*.

#### What came of five new games

2026-12-25, played by Track C: new games of *British Isles* on *Normal*, a year each, quiet. No other company, train or station in any month of any.

| The chairman's wait, days | 195 | 213 | 210 | 77 | 141 |
| --- | ---: | ---: | ---: | ---: | ---: |
| Set back by 1,680 days on day | 196 | 224 | 224 | 84 | 168 |

- **The wait holds:** each looks at the first turn of a month past it and not before, once, and no company comes sooner.
- **He looks and finds nothing, five times of five,** and once more in the start the seven quiet years share. So it is no chance of one start.
- **The places for stations cannot be why.** Track C ran `--founder`, unchanged at `8c87372`: every start has pairs of towns free at both ends, 7 of 13 in two and 4 of 13 in three, and a look finds one in 10,000 and about 7,300 of 10,000 cases. No start is without one, so the declared rule was not tried by any.
- **In all of them he has $111,715 after twelve months,** whenever he gave up, and 1,000 shares of the player's company. The rules give that number. A month before he has $154,170 and no share. A month's interest at 3 % is $385, and 1,000 shares at $42 with the broker's 2 % are $42,840: **$111,715** are left. Looked at with
  the number in hand, so it tests the money and not the choice. The price was $55 a month before and $42 after. That he bought at the turn of the year, when the price had fallen, and never at $55 fits a rule that asks for a share worth more than it costs (`0x00406d00`); what a share was worth to him was not worked out.

#### What it can tell

Before the fifth year the towns make no difference: a refutation there is about when companies are founded and lay lines, whatever towns do. After ten years the two versions of the engine are some 39 trains apart, and the mean of five games scatters by some 10. Runs of
less than seven years cannot decide between them.

**Times**, one game alone on a cloud machine of four cores, 20 years:

| Map | A month in the first year | The slowest year's month | The longest tick |
| --- | ---: | ---: | ---: |
| *Mississippi Valley*, seven companies | 20 ms | 103 ms | **215 ms** |
| *Coast to Coast*, three with up to 100 trains | 26 | 127 | 131 |
| *Russia*, 641 × 641 cells | 15 | 81 | 77 |
| *Chicago to New York* | 14 | 48 | 136 |
| *East Coast, USA* | 4 | 23 | 115 |

A month has 30 ticks, so one takes 4 ms at most on the mean. The longest are those in which a company looks for a line, for each company two or three times a year at most. A first version took up to 1.3 s: each look at whether a way runs along
another's track went through all of it. That is quicker now for the player's track too. **Opening a saved game replays it**, rivals and all: the script's *Britain* of 25 years opens in 16 s. *Mississippi Valley* after ten years without a player's railway opens in 5.5 s in the development build.

What the scripted player reached beside them is in [scenario-plays-v1.md](scenario-plays-v1.md#rivals-build).

## Germantown with annual town loads (#538)

The engine counts each building's production and consumption in its registered town. Both the first-line search and the
extension search read the previous year's total, including the house-size allowance. The saved original building counters
reproduced 482 of 483 town totals within 0.01 loads. The engine's recorded loads come from its own game.

The same 32 seeds (100–131) were measured against `main` at `03e7821`, with seating and towns 2. All four rivals survived
in every game. Figures in parentheses give the engine's declared middle 99% interval for one original observation.

| Months | Original trains | Rivals 4 | Rivals 5 |
| ---: | ---: | ---: | ---: |
| 12 | 8 | 8.1 (8–9) | 8.1 (8–9) |
| 36 | 8 | 12.8 (9–20) | 12.2 (9–20) |
| 60 | 8 | 26.7 (14–49) | 23.5 (13–35) |
| 84 | 9 | 51.1 (32–77) | 44.0 (28–73) |
| 120 | 13 | 106.5 (54–159) | 88.8 (50–145) |

The original is still outside the interval from year three onward. In the archived game the first extension took place
between months 108 and 120. Three separate probes tested opening track billing, station approaches and operating cash.
Repeated billing explains 99.2% of the original's difference between the opening piece payments and the track ledger.
Applying that ordering to the engine's paths closed 14.5% of the year-ten train gap. Changing the approach geometry
closed 0.9%. Substituting historical cash flows helped isolate the size of the financial difference. The remaining work is
to account for original first-line affordability and pre-extension cash with rules that use each game's own routes and
operating results. [Baseline and account comparison](https://github.com/diegoami/rt3engine/issues/538#issuecomment-8078580583)

Drew retired $500,000 of principal during 1851 in the original. The voluntary repayment gate for that bond was cash
above $515,000. In six engine runs that opened at the original towns and kept only their first line through 1851,
Drew's peak cash at that gate was $357,388–$435,075. Charging the $510,000 retirement early in 32 controlled replays
with the original's pre-extension rail cash flow reduced the year-ten mean from 40.7 to 34.7 trains. That closed 22%
of the remaining gap in those replays, and every run still extended before month 108. The original saves bound the
retirement to the year without showing the cash or date at that turn.

In the seed-7 *Ireland* clothing playthrough, rivals 5 opened Ballina–Castlebar where rivals 4 opened Belfast–Ballymena.
Keeping the Firefly on Londonderry–Coleraine for twelve years led to the board dismissing the player in December 1871.
Replacing it with the Fairlie after five years preserved the original test's requirement of at least 50 loads of Clothing
and a bronze medal in December 1890, including a save and reopen during play.

The seed-7 scripted player still won *Britain* by acquiring both rivals, in August 1841 instead of June. It earned gold
in *East Coast, USA* in October 1837 instead of February 1838, with industry profit above $1 million and more than ten
industries owned. The *Central Pacific* gold and *War Effort* loss kept their previous dates.

## In the real program

The Linux program was run on *Britain* at 800 × 600 with pointer events alone, 2026-12-24, by a script that is not kept: the clock ran into September 1840, the paper told of the first company and held the clock, and the list, the page and *Go there* led to its
station and its line. The pictures were looked at by eye. There was no journey with checks. On Windows only the engine ran, under Wine, for the digests above.

**Older saves open.** 32 pairs that the versions of 2026-12-23 and 2026-12-24 made in the real program, 15 of them by the Windows build under Wine 9, were opened with this version on Linux and under Wine: each came to one and the
same digest on both, and those of the [automated proof](m10-play-acceptance.md#automated-proof-2026-12-23) to the ones recorded there. They are *Go West!* and *Eastern Canada*, without rivals.

The journeys that have a plan were replayed too, and every check passed: *Eastern Canada* 69 of 69 on Linux and under Wine, *Go West!* 53 of 53 with costs on Linux and 43 of 43 as a sandbox under Wine.
Private: `rt3drive:rt3engine/evidence/ui-rivals-building-2026-12-24-01/`.

## Checks and commands

`crates/engine/src/builders.rs` (each rule and its numbers), `crates/engine/tests/rivals_building.rs` (an authored country: founding with money and price, the next line, bars, foreign land, water, the player's track, the limit, destruction, replay),
`crates/engine/src/exact.rs`, `crates/rt3-kit/src/rivals.rs` and `companies/rival.rs`, `crates/rt3play/tests/window_rivals.rs` (by mouse at 800 × 600, *Britain* with its own art, and the three medals),
`crates/rt3ctl/tests/playthrough_eastern_canada.rs` (a pair saved and resumed; two games of the version before with their digests).

```sh
cargo run --release -p rt3ctl --example rivals_alone -- "$RT3_HOME" 25 7 Britain
```

## Towers and sheds of the rivals (`rivals` 10)

2026-12-26, after [service-buildings-v1.md](service-buildings-v1.md). Since `rivals` 7 they pay for sheds and towers with each line, and until now those did not stand: every station served their trains, which ran 36 to 59 % farther a year for it than the original's do.

**Where the original puts them** (`0x00402cb0`, its end; read, and it fits): with n pieces between the ends of the line and k of a kind, one goes to each (i + 1) / (k + 1) of the way. Where there are as many sheds as towers and more than 35 pieces, a shed goes to 0.85 of that and a tower to 1.05. From there the first place is taken where one can stand, two pieces at a time to either side; nothing else goes within four pieces of one. Sheds come first. In g1 and h1, by the piece:

| Line | Pieces | Shed | Towers |
| --- | ---: | --- | --- |
| *Mount Pleasant* to *Saginaw* | 120 | 0.425 | 0.525 |
| *Dubuque* to *Madison* | 172 | 0.424 | 0.523 |
| *Indianapolis* to *Lafayette* | 126 | 0.421 | 0.524 |
| *Lansing* to *Toledo* | 212 | 0.500 | 0.330, 0.660 |
| h1's own | 113 | 0.416 | 0.513 |

**What the computer's trains have easier** (`0x004b0310`, `0x004afa10`): they gather speed 1.3 times as fast, and what they have less than half of they use 0.4 times as fast. A person's do neither.

**Declared before it was built:**

1. The four lines that g1's companies lay come out with their shed and towers within two pieces of the original's places, by the share of the way.
2. From g1's save of month 12, stops at towers within 10 % of the original's, and at sheds within 25 %.
3. *Germantown* on *Normal*, 32 games, has 13 to 19 trains of others after 120 months in place of 23.4. The original's one game has 13.
4. On *British Isles* nobody founds, as before, and the first lines are the same as with `rivals` 9: neither the choice nor the price of a line changes.

**What came of it,** with the engine of this branch:

1. **Holds.** The rule puts the shed and towers of the five lines within two pieces of the original's, and a line of 155 pieces that the engine laid has them at 0.423 and 0.520.
2. **Holds.** Stops a year from g1's save, 16 seeds: towers 4.72, 5.03 and 6.32 for the original's 4.56, 4.89 and 6.00 (3 to 5 % more), sheds 1.96, 2.02 and 2.07 for 2.00, 2.44 and 2.00 (17 % fewer at the most).
3. **Refuted.** *Germantown* on *Normal*, 32 games, trains of all others, on the engine with the towns of #616 (2026-12-27):

| After months | 12 | 36 | 60 | 84 | 120 |
| --- | ---: | ---: | ---: | ---: | ---: |
| `rivals` 9 | 8.0 | 8.6 | 10.0 | 13.4 | 19.8 |
| `rivals` 10 | 8.0 | 8.6 | 9.9 | 12.6 | 21.0 |
| The same two on g1's own towns | 8.0; 8.0 | 8.3; 8.6 | 9.6; 9.7 | 13.4; 13.0 | 24.0; 23.1 |
| Original, one game | 8 | 8 | 8 | 9 | 13 |

   No difference that chance would not make, and before those towns it was 21.6 and 25.6. So the free service of the rivals' trains was not why they grow. The original's game lies in the engine's range, 8 to 38, and at the lower end of it on its own towns, 13 to 39.
4. **Holds** as far as it was looked at: on *British Isles* none of 32 games has a company of others after ten years, before and after the change; the original had none in 12.

**Found on the way:** a later line often overdraws the company's account, and the first draft then built it no tower at all. As the original's, and as `rivals` 7 charged, they are built and paid for all the same.

**For the scripted player** on *Britain*, which buys two of them, seeds 7 to 14, `rivals` 9 and 10 (2026-12-27): gold in 8 of 8 and in 6 of 8, the other two silver and bronze; five of the six earlier than before.

**The buildings are the company's:** the window shows them, an event of the map can destroy them, and who buys the company gets them. **Games begun before** keep their rivals' trains served at the stations (`tools/fixtures/session-rivals-9`).

## Where the rivals' money goes, by year (#538)

2026-12-27. Asked: what did g1's companies do with their money that ours put into trains? Nothing was declared; this is a search, and no test. Measured in a copy of the engine on the openings of [#616](https://github.com/diegoami/rt3engine/issues/616) (`77a688f4`, `rivals` 9), with one fault mended (below). Both sides are read from the same ten-year ledger of the company's record. *Germantown*, *Normal*, 32 games each.

**From g1's own railways they spend as the original's do.** Begun from its save of January 1851; the four companies together, 1851 to 1859, in $1,000:

| | Original | Engine |
| --- | ---: | ---: |
| Passengers and mail; freight; industry | 1,232; 5,434; 352 | 1,522; 4,563; 354 |
| Running costs; interest | 4,003; 1,759 | 4,060; 2,292 |
| Put into stations; track; trains; industry | 230; 587; 205; 1,060 | 160; 609; 110; 1,159 |
| Bonds taken less repaid | -500 | 359 |
| In from shares, less dividends | 709 | 643 |
| Trains, January of 1852 to 1860 | 8, 8, 8, 8, 9, 9, 9, 11, 13 | 8.0, 8.0, 8.1, 8.1, 8.3, 8.8, 9.2, 10.2, 10.9 |

By company the revenue is within a quarter too, and the one that extends its railway in the original, *Madison & Dubuque*, is the only one that ever does here.

**So the surplus comes in the first year of a new game.** Trains of others in January 1860:

| Begun from | Mean | Least, middle, most | Games with 13 or fewer |
| --- | ---: | --- | ---: |
| g1's save of January 1851 | 10.9 | 8, 10, 18 | 25 of 32 |
| g1's first save, nobody founded | 17.5 | 9, 17, 30 | 10 of 32 |
| A new game on the same towns (number 314) | 24.0 | 10, 25, 39 | 2 of 32 |
| The original, one game | 13 | | |

**What is alike in the new game,** and so is not the cause: the towns and the goods lying about (999 buildings and 1,882 loads for 1,883 at the opening; 1,355 and 6,173 for 1,398 and 6,183 after ten years, one game of ours); the state of the economy; the founders' lines, their stations to 0.15 of a cell, their two engines of four cars; what a line earns with them (*Mount Pleasant* to *Saginaw* in 1852 $103,000 for $139,000); the bond of $500,000 at 15 % and the $365,000 left after it, for $347,858; and that it is exchanged for a cheaper one within the first year.

**What differs is who gets to a second line.** It asks for $400,000, counted with what the bank would lend, and offers more to a company that earned well for two years. Companies that repay their bond early, or have a good second year, lay one, earn by it and go on. g1's just miss it: company 2 had $484,492 with $500,000 owed, and never owed less. Small luck in the first two years is large after ten. *Mount Pleasant & Saginaw* has 2 trains in g1, 2.2 here from its save, and 10 in our new games, with 3.6 times the track.

**Refuted on the way:** that they spend otherwise; that the country is richer; that the founders of *Chicago* are why (24.4 trains with one, 23.3 without); that the chairman is (the same four, in all three).

**Open:**

- Whether 24 is too many. The original's 13 is among the lowest 2 of 32, and it is one game. A second ten years of the original from another opening would say more than any further reading.
- Why a game from the first save has fewer than a new one on the same towns. It lays no line in 1851. A save's industries come without the books of the years before, and none is enlarged in the first year for it; whether that is all was not tried.
- Twice g1 and g2 had over $400,000 at a look for a line and laid none.

**Again on the engine as it is with `rivals` 10, `save_state` 2 and all of main** (2026-12-27, 32 games each), begun from g1's save of January 1851. Trains of others, January of 1852 to 1860:

| | 1852 | 1853 | 1854 | 1855 | 1856 | 1857 | 1858 | 1859 | 1860 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Original | 8 | 8 | 8 | 8 | 9 | 9 | 9 | 11 | 13 |
| Engine | 8.0 | 8.0 | 8.1 | 8.3 | 8.7 | 9.2 | 10.4 | 11.4 | **13.0** |

In $1,000 over the nine years, original and engine: running costs 4,003 and 4,068, industry 1,060 and 1,059, trains 205 and 192, stations 230 and 252, track 587 and 908, shares less dividends 709 and 738, interest 1,759 and 2,479. The engine's companies owe more: $22.4M for $17.5M, summed over the nine New Years. From g1's first save it is 18.2 trains.

### Declared before two more ten years of the original

2026-12-27, before either was begun. *Germantown*, *Normal*, 1.05, nothing done by the player, from two opening numbers other than 314, whichever the menu gives. As soon as a number is known from the start save, and before the game has run a year, the engine plays it 32 times (`rivals_spread --opening N`, main with `rivals` 10); its trains of others after 120 months are written here then.

- **The engine's rivals grow too much** if both games end below the lowest tenth of the engine's games of their number (at most the third lowest of 32). By chance that is about one in a hundred. g1 is there too, but it raised the question and does not count.
- **They do not** if either ends at or above the engine's middle.
- Between the two it stays open, and is said so.

### A fault of continued saves, found with it

**Towns grow too little in a game begun from a save of the original.** The scenario record has the density of the map twice: at `+0xbe2` as the map gave it, and at `+0xbde` as it is now. The importer reads the first. In g1 the second is 1.09273 at the start, which is 1.03³, 1.12551 a year later, and 1.42576 and 1.46141 at the last two New Years: 3 % a year, and 2.5 % from the eleventh on. That is the rule of [town-change-v1.md](town-change-v1.md), seen now over ten years. After ten years from g1's first save there are 1,269 buildings (1,232 to 1,315 in 16 games) where new games have 1,359 and the original 1,398. With the right field there are 1,357. Four maps differ in the two fields as they are shipped (*War Effort*, *California Island*, *Rhodes Unfinished*, *Poland*); which one a new game takes is not read, so new games stay as they are. **Mended with `save_state` 2** ([save-state-import-v1.md](save-state-import-v1.md)); games kept before go on as they were.

## How the original looks for a later line (`rivals` 11)

2026-12-27. Read in `0x00406050`, the choice at `0x004064c0` to `0x004065a0` in the machine code and not only decompiled. Until `rivals` 10 the engine took the towns by what they are worth by the way, best first. **The original does not:**

- It goes through the towns in the order of the map's list and keeps the one so far best. But it sets a town's **worth** against the best one's worth **by the way** (`+0x350` of the stack against `+0x990`), which is always less from 17 cells on. So a town farther down the list takes the place of a better one, however far it lies.
- **At a town that was tried already in this look, or that failed in the last one, the going through ends,** where that town would have been the best so far (`je 0x406598`, `je 0x406594`: out of the loop, and not to its next turn). What stands farther down the list is not looked at. If nothing was found so, it goes through once more without minding those of the last look.
- A town for which a line may cost no more than $500,000 is tried too, in this sense.
- So up to ten times, or until two lines can be laid.

That is most likely a slip of the original's, and it makes most looks end with nothing: twelve looks were seen in g1, g2 and k1 and no line, two of them with over $400,000.

**Declared before it was built,** *Germantown*, *Normal*, 32 games on each opening, `rivals` 11 beside 10:

1. Of 128 companies fewer than 32 lay a later line in ten years on 1620, and on 314 (61 and 58 with `rivals` 10; 0 and 1 of four in the original).
2. After 120 months the middle on 1620 is 18 trains or fewer (25 now), and the original's 14 lies above the lowest tenth.
3. The game of the original that runs now, whose opening is not known here yet, ends within the middle 90 % of the engine's.
4. From g1's save of January 1851 there are 9 to 13 trains after nine years (13.0 now).

**What came of the search alone: 1 and 2 are refuted.** 56 of 128 lay a later line on 1620 and 60 on 314, and the middle after 120 months is 23 and 21 trains. 4 holds, 12.9. So the order of the search is as the original's now, and it is not why they build too much.

**Where a line may leave the railway** (`0x004046a0`, `0x0048e3f0`, `0x0048f290`; the machine code). Found by a comparison within the engine: *Mount Pleasant & Saginaw* lays a later line in 28 of 29 new games, and never when it is taken over from g1's save, on nearly the same track. There a line to *Detroit* could not be laid at any price, for the engine tries one place on each stretch of track, the nearest. The original goes through the pieces:

- The three nearest to the town by the square of the way, each more than 6 cells from those before along one axis. This the engine had.
- A free end of the track always, and by the rule for ends that the engine had too.
- Any other piece only if it lies **6.4 cells or more from every town's marker** (`0x005cfdd4` is 40.96, a square), and neither it nor the piece beside it has a branch, a bridge, a tunnel or a crossing. This the engine did not have: it left from right beside a station.

**Declared before it was built:** the same four as above, for the two together.

**What came of both: 1 and 2 are refuted again.** 56 and 57 of 128 lay a later line; after 120 months the middle on 1620 is 20 trains and on 314 19 (10 to 40 and 12 to 33), where the original has 14 and 13: seven of 32 have no more than 14 on 1620, and four no more than 13 on 314. So the original lies higher among ours than before, by the choice of the place and the town, and the number of companies that build is as it was. 4 holds nearly: 13.5.

**Where the two part now,** by the looks of *Mount Pleasant & Saginaw* in five new games: until 1856 its books read as the original's do, one bond of $500,000, 20,000 shares, $350,000 to $480,000 lying idle and no line at look after look. Between 1856 and 1859 it has $440,000 to $710,000 at some look, or a rating that lends it as much, and builds. The original's company put $740,000 into industry in those years and had $63,000 to $224,000 at each New Year. Whether that is a rule or luck, eight companies of the original cannot say.

### Watched: why a later line fails

2026-12-27, vanilla 1.05, under the debugger as [the first lines were](rival-line-refused-v1.md), with three more places watched: `0x004046a0`, `0x00404b1b`, `0x00406747`.

**Three games of ten years are at hand now,** *Germantown*, *Normal*: g1 and `r2` on opening 314, `r1` on 1620. Trains of others in January 1860: 13, 13 and 14. Of twelve companies two lay a later line: *Madison & Dubuque* to *Rockford* in 1859 (g1), and *Saginaw & Mount Pleasant* to *Lansing* in 1852 (`r2`). By `rivals` 11 as it stands, asked in the state of each January save: 67 of the 80 company-years of g1 and `r1` have not the money; the lines of 1859 and 1852 are chosen, the second to the very town. **One company is wrong:** *Chicago Northern* in `r1` would build from *Rockford* to *Madison* in each year from 1857 on, and never does. Its record has *Madison* and *Dubuque* as failed at the look of 1858.

**That look was watched,** from the save of January 1858. Each town is tried from three places, and all six tries fail:

- **In a town that has a station with track, whose ever, the company lays no stub and builds no station of its own.** It takes the track that is there for the end of its line (`0x00420280`, and the piece at `+8` of what that gives). *Madison* has *Madison & Dubuque*'s, whose free end lies half a cell from the marker. The new track goes on from that end, in its direction, turns a circle to come back, and does not arrive.
- **From its own free end at a station it fares no better.** An end within 0.8 of the reach of a town gets a stub first, which is sent back along the line that it ends: from 251.9 to 259.5 at *Rockford*, a circle again.

So lines leave from the open country: the two that were laid leave 13 and 18 cells from the nearest town, and none of them from an end.

**Built as this, declared:** a later line to a town that another company serves cannot be laid, and neither can one from a free end within 0.8 of a town's reach; such an end is one of the three places all the same. In the original one of these could come out by luck; none is seen.

**Declared before it was built,** 32 games on each opening:

1. Of 128 companies at most 32 lay a later line in ten years, on 314 and on 1620 (2 of 12 in the original).
2. The middle after 120 months is 16 trains or fewer on both, and the original's 13, 13 and 14 lie within the middle 80 %.
3. From g1's save of January 1851 there are 9 to 13 trains after nine years.
4. In the state of `r1`'s saves no company builds; in g1's *Madison & Dubuque* still does in 1859, and in `r2`'s *Saginaw & Mount Pleasant* to *Lansing* in 1851 or 1852.

**What came of it.** Trains of all others, 32 games on each opening, player idle:

| After months | 36 | 60 | 84 | 120 | Least, middle, most | Original |
| --- | ---: | ---: | ---: | ---: | --- | --- |
| 314, `rivals` 10 | 8.6 | 9.7 | 13.0 | 23.1 | 13, 23, 39 | 13, 13 |
| 314, `rivals` 11 | 8.4 | 9.2 | 11.2 | **16.9** | 12, 15, 29 | |
| 1620, `rivals` 10 | 8.2 | 10.2 | 13.8 | 25.6 | 12, 25, 44 | 14 |
| 1620, `rivals` 11 | 8.1 | 8.8 | 10.6 | **13.3** | 8, 12, 27 | |
| Any opening, `rivals` 11 | 8.3 | 9.2 | 11.4 | 16.8 | 7, 16, 35 | |

1. **Holds on 1620, refuted on 314:** 27 and 43 of 128 lay a later line (61 and 58 before). *Mount Pleasant & Saginaw* does in 25 of 29 games; of the original's two it does in one.
2. **Holds.** The middle is 12 and 15. The 14 has 20 of 32 below it, and the 13 six.
3. **Holds:** 12.6.
4. **Holds as far as it can be asked:** in the state of `r1`'s saves nobody builds in any of ten years, 8 draws each. In `r2`'s of January 1851 and 1852 *Saginaw* to *Lansing* is laid in 8 of 8, and that is the line of 1852. In g1's *Madison & Dubuque* has not the money in January 1859, so its year cannot be asked.

The scripted player on *Britain*, which buys two of them, won gold with all of the seeds 7 to 14 again (6 of 8 with `rivals` 10); with `trains` 6 and `freight` 3 see the end of the page. On *British Isles* nobody founds in 32 games of ten years, as before.

**Again with `trains` 6 and `freight` 3** (2026-12-27, 32 games each), trains of all others after 120 months, `rivals` 10 and 11: on 314 22.9 and **16.8** (9 to 35, the middle 16), on 1620 25.2 and **13.4** (8 to 24, the middle 12), on any opening 15.6 with `rivals` 11. 39 and 30 of 128 companies lay a later line. From g1's save of January 1851 11.5 trains. *Britain* by the script, seeds 7 to 14: 6 of 8 gold with either, 9 and 13 bronze; five of the six earlier with `rivals` 11 and one as before.

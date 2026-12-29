# Passengers, mail and troops (v1)

2026-12-23 · [#399](https://github.com/diegoami/rt3engine/issues/399) · step 10b-3 of the
[capability matrix](../scenario-capability-matrix.md). Implemented in `engine::freight` (`express.rs`),
`engine::carriage` and `engine::session`; the window's part in `rt3play::chrome` (`cargo.rs`) and
`rt3play::host` (`cargo.rs`); a save's groups are read by `rt3_kit::express`.

Claim levels, given for each rule below:

- **corroborated**: read in the original 1.05 program by static analysis, *and* found in saves or maps of the
  original, or stated in its manual;
- **read**: read in the program alone. It is inferred that it does in play what it says there;
- **unknown**: not found.

No original game was run. Addresses are the image's (base `0x00400000`). Saves and pictures are private.

**2026-12-27, `freight` 3:** service towers and maintenance sheds count as large stations where a group chooses its goal ([income-of-a-line-v1.md](income-of-a-line-v1.md#a-tower-is-a-large-station-to-those-who-travel)).

## In short

A house sends out **groups**, a fifth of a load each, with a building somewhere else to go to. They set out
whether there is a railway or not, and give up after a year or two. A train takes a group that comes nearer by
it. What a group pays is settled as it sets out: so much for each terrain cell of the straight way, less the
faster the trains of the time are. Where it changes trains, each train is paid for its part of the way. So
unlike goods they have no price at a place, and unlike goods a load of them pays by distance.

## Where they come from

| Rule | Level | Where |
| --- | --- | --- |
| Every building has six weights: how much it invites passengers, mail and troops, and how many of each set out from it (`.bca` words from 102). They count houses, shops and works; troops come from barracks and a few others | corroborated: the sums in four saves | `0x0040f6d0` |
| Each building has its turn once a month. It sends out *weight × 0.25* groups of passengers, *× 0.12* of mail, *× 1.3* of troops; what is left of a whole one is a chance | corroborated: [below](#against-the-original) | `0x004101e0`, `0x005f3424` |
| All of that times 0.5 with fewer than 150 pieces of track on the map, 0.6 from 150, 0.7 from 300, 0.8 from 600, 0.86 from 900, 0.92 from 1,200, and slowly down again from 1,900. *More railway, more travel* | corroborated for 0.5, in five openings | `0x004101e0` |
| Passengers × 0.666 from 1920 and × 0.4436 from 1958 | read | `0x004101e0` |
| Effects of events on the output of all, of farms and of the cargo itself multiply it. The state of the economy does not | read | `0x00436590` |
| The size of the town counts only by its buildings | read | |

**Where they go** (`0x0040fef0`, read; the distances and the numbers it gives are corroborated). The group looks at the
buildings from one at random on. It passes over any within 15 terrain cells, east-west and north-south added up, and
any beyond what it cares to travel: 50 to 400 cells by a draw, one in ten any distance, less where there is
little track. Each invites it by its weight times 1 to 20 by chance, times 1.8 where a station is near. The first
that comes to 40 is taken, or the best of about a tenth of them. A place that a station near the house serves too is
no journey, and the group does not set out.

## What they pay

`0x00467f50`, `0x00433bd0`; corroborated.

```text
fare  = (cells × rate + $1,000) × kind        cells: whole terrain cells of the straight way
rate  = (50 / v × 0.7 + 0.3) × $75            v = speed of the time × 0.9, 1.05 or 0.7
kind  = 1 for passengers, 1.3 for mail, 0.6 for troops
```

The *speed of the time* is a table by year: 25 mph in 1830, 38 in 1840, 45 in 1850, 60 in 1880, 80 in 1920, 65 in
1930 (a dip, kept as it is), 95 in 1950 and 123 from 2000. A passenger's rate for a cell is $139 in 1830, $76 in 1870 and
$56 in 1939. **All 8,581 groups in six saves have the fare this gives**, to the dollar.

A train is paid what a group has left of it, times

- **its part of the way**: the stations' straight distance over that and the distance from there to the last station;
  all of it where the train goes there (`0x004676a0`, corroborated by the cars of nine trains);
- **the locomotive's looks**, for passengers: 0.9, 1, 1.1 or 1.2 by the word at 55 of its `.lco`
  (`0x005f349c`). The manual's −15 to +30 % is the table of an earlier version, which the program still has and
  which the one save with a railway was made by (corroborated there);
- the level of difficulty and the age of both towns' railways, as for goods (`0x0041bb40`, corroborated);
- **what is kept of it on the way** (`0x0041bee0`, corroborated): each day a train is under way a passenger's
  fare loses *(v / 50 × 0.65 + 0.35) × 0.137 %*, half of that standing at a station. That is 0.09 % in 1830 and 0.14 % in
  1880, more than most goods. It is the only reward for speed.
- 1.2 for passengers with a dining car ([caboose-v1.md](caboose-v1.md)), and 1.2 on a train that has a name for a record (read; not in
  this version).

**What events do to the price of passengers, mail or troops has no effect** in the original: nothing that settles a
fare asks for it (read: no call of `0x00437d20` on that way). Nine effects in the shipped maps are of this kind.

## Waiting

A group waits 72 weeks for passengers, 62 for mail and 102 for troops, then it is gone (`0x004675a0`,
corroborated: in every save as many have one week left as have seventy). The fare does not fall while it waits. Aboard a train
it gets a week back a month (read). **A post office** within 7 terrain cells of the station lets mail lose only every other week
(read; the manual says the same).

**Hotels, taverns and restaurants** do nothing for the passengers (read, `0x00467a10`; the manual agrees). They earn when a group sets out, changes
or arrives at a station with one. Nothing builds them for a town; the player's company can since 2026-12-28 ([hotels-v1.md](hotels-v1.md)).

## Which train they take

- **Stations know the ways of the trains** (`0x004a89a0`, `0x004adf30`, `0x0047df70`; corroborated by the tables of seven
  stations in a save). When a train is given stops, each station guesses how long it takes to the next, by far
  too long. When a train arrives, the time it took goes in if it is shorter. Each month every known way grows a month
  older, and a station asks those it reaches how far they can get. There is a table for each of the three, and a
  train that takes no mail tells nothing about mail. So a way that is no longer served is slowly forgotten.
- **A group boards** if the known time from the train's next stop to where it goes is less than from here (`0x004676a0`).
- **It gets off at every stop**, as the cars are emptied there. If a station there serves its goal it has arrived;
  else it waits for the next train, or boards the same one again.

## What a train takes

At a stop the cars are put on one by one (`0x004ac6d0`, `0x0047f910`). For each the station weighs all that is there: for goods what a
load gains, for each of the three **what the five dearest groups that would board pay together**, before the terms of the game. The most wins; it
must pass $1,500, and three groups at least. So express and freight compete by money alone, and a mixed train is
filled with whatever pays (corroborated: the save's trains are all on this setting and carry both).

**The player's choice** (the original's cargo sheet, `0x0041e260`; corroborated by the private picture `48-cargo-rule`). For each stop:
any cargo, any freight, any express, or one cargo by name; the least and the most cars; a caboose and a dining car. A
*custom consist* gives each of the eight cars such a choice of its own.

**Car by car** (2026-12-28; the same function, `0x004ac7e1` to `0x004ac8f2`; read, and played below):

- Bit 6 of the byte at `+0x28` of a stop's order turns it on. The number of cars is the byte at `+0x00`, their choices the eight words from `+0x01`, and the least cars a byte of their own, `+0x21`. The most cars do not count then.
- **Whatever is aboard and loaded takes its place first:** the one that names its cargo, else one for freight or express, else one for any cargo.
- **Then the places still empty are gone through in their order,** and the first that finds something worth taking by the usual rule gets a car. Then again from the start. A place that finds nothing stays empty and holds up none behind it.
- So the train takes no more of a cargo than it has places for, even if another would pay more; and it never carries at a loss for being told to (in 1.06 it does, by the car).

**Here:** `{"choose-cargo": {"cargo": {"cars": ["Oil", "Oil", "any", "goods", "express"]}, "station": null, "train": 2}}`, up to eight, or none for a train that runs empty. In the window it is the button *Car by car* on the cargo's sheet: each click on a name adds a car, a click on a car takes it out. No rule number: a game without the order is what it was. *Declared:* the least cars are one number for both ways of choosing, and never more than the cars chosen. A save of the original with such a stop goes on so since `save_state` 11; before that it took any cargo there, and the window said so. No map of the installation has one. Tests: `each_car_can_be_chosen_by_itself` (`crates/engine/tests/express.rs`), `a_player_chooses_each_car_by_mouse` (`crates/rt3play/tests/window_express.rs`).

**Played:** a save of one line, wool from Azuaga to Badajoz and clothing back (January 1876, *Spanish Mainline*), changed in the two stops' orders alone: two cars of wool and at least 2 here, one of clothing there. The plain numbers beside them were set to *at least 8, at most 0*, which would have stopped the train for good had they counted. Written down before, from 16 games of ours: two cars of wool at each departure, in months 2, 11 and 20 or 21, one car of clothing on each way back, nothing else. Without the change the train brings 2 to 4 cars of clothing.

- **The rule held in all 46 saves of two games of 24 months:** never a second car of clothing, never a departure from Azuaga with fewer than two.
- **The second game is ours month by month,** wool within 0.1 of a load in every save.
- **In the first the third departure did not come** by month 24: the second car of wool did not fill. That was not foreseen, and why was not looked at.

## Against the original

**What waits at an opening.** `express_against_save` puts a save's buildings on the map, runs the three years before the game and on to
the save's day, with twelve seeds:

| Save | Passengers: groups | Model, mean and range | Mean fare | Model | Mail: groups | Model | Mean fare | Model |
| --- | ---: | --- | ---: | ---: | ---: | --- | ---: | ---: |
| *British Isles*, 520 buildings | 921 | 936 (899 to 971) | $10,584 | $10,385 | 344 | 356 (324 to 381) | $11,759 | $12,224 |
| 491 buildings, a day on | 806 | 808 (722 to 866) | $11,253 | $10,713 | 314 | 328 (291 to 354) | $12,241 | $12,384 |
| 543 buildings | 933 | 940 (889 to 975) | $10,835 | $10,958 | 376 | 376 (351 to 406) | $12,421 | $12,323 |
| 515 buildings, 40 days on | 876 | 890 (840 to 921) | $9,999 | $10,613 | 326 | 347 (326 to 357) | $11,491 | $12,238 |
| *Go West!*, 410 buildings | 707 | 698 (657 to 747) | $7,201 | $7,618 | 304 | 280 (253 to 310) | $8,834 | $8,816 |

The mean is off by 0 to 2 % for passengers and up to 8 % for mail, and **every count lies in the range of the seeds**. Mean fares are off by
0 to 7 %. How long the groups still wait is spread alike. A first reading took the number of *buildings*
for that of the pieces of track and gave 30 to 40 % too many: the saves showed it, and the program was read again.

### A railway of the original

**Corrected 2026-12-23 by [#411](https://github.com/diegoami/rt3engine/issues/411).** This record said that our freight earns 29 % too
little, and one company's 78 %. **The comparison was at fault, not the rules**: no rule was changed and nothing was fitted.

*Tutorial 2* is the one save with a railway that has run: twelve trains of two companies, seven stations, from 1871 to April 1879. Its
ledgers hold every year. The example `express_railway_against_save` now lets that railway grow as it did, and sets all years beside each other:

| $K a year | Company 1, express | Company 1, freight | Company 2, express | Company 2, freight |
| --- | ---: | ---: | ---: | ---: |
| 1871 | 0 / 35 | 73 / 144 | | |
| 1872 | 135 / 220 | 93 / 153 | 188 / 144 | 274 / 490 |
| 1873 | 157 / 176 | 69 / 90 | 191 / 196 | 81 / 124 |
| 1874 | 203 / 369 | 41 / 135 | 177 / 232 | 139 / 89 |
| 1875 | 545 / 607 | 257 / 169 | 216 / 240 | 253 / 224 |
| 1876 | 1,315 / 1,424 | 70 / 136 | 440 / 406 | 125 / 109 |
| 1877 | 1,262 / 1,484 | 206 / 279 | 180 / 358 | 23 / 86 |
| 1878 | 977 / 1,189 | 427 / 394 | 521 / 421 | 267 / 111 |
| **All years** | 4,594 / 5,504 | 1,236 / 1,500 | 1,913 / 1,997 | **1,162 / 1,233** |
| | +20 % | +21 % | +4 % | **+6 %** |

Ledger / model, the mean of 24 seeds. **Both companies' freight comes to +14 %, their express to +15 %.** 200 groups wait in the save where a line
can take them, and 132 in the model.

**What was wrong**, found one thing at a time:

| Hypothesis | Result |
| --- | --- |
| The ledger's line or its year is another | **No.** What the save holds of each train adds up to both lines of 1878, to the dollar |
| The trains carry other cars, or are told what to take | **No.** All twelve take *any cargo*, with at most 4 cars (company 1) and 5 (company 2), as assumed |
| The company's own industry counts as freight | **No.** It has a line of its own ($31K) |
| Different pay | **In part.** The computer's company is paid 1.104 times the fares and the player's 1.04 to 1.06 by the save's cars; 1.06 was taken for both. 4 % |
| The state of the economy | **No.** With a normal one in all years the sums move by 1 to 7 % |
| **What stood when** | **Yes.** Every building of 1879 stood from the first day. The save has the year of each: 141 of 750 came after the opening, among them **the steel mill, in 1879**. With all of them there company 1's freight is $511K a year and not $188K, where the ledger has $155K. That it agreed before (+1 %) was chance |
| **How long the railway had run** | **Yes.** It was opened in 1876 and its third year taken for the ledger's seventh. In ledger and model alike the first year of freight is good, for stocks have gathered, and the next are poor |
| **One year for the whole** | **Yes.** Company 2's freight was $23K in 1877 and $267K in 1878. One year says little |
| The trains' speeds | **In part.** Those of a single leg were taken, 10.8 to 24.4 mph. The ledger has each year's mean |

**How sure:** the sums over the years and the course of the lines agree, and the two faults named are shown by putting them back. Single years are
often off: of the 15 of freight eleven lie in the range of the seeds, and the first two are too good in the model. That all four sums are too high fits
what the example leaves out: trains that stand for others, for water and for repairs. The save does not show that. Company 2's trains have
been sent elsewhere at times, which the save does not keep either; all years are run with their stops of 1879.

What the example takes from the save: buildings, stations and trains with their years, the month a train was bought by its first upkeep, stops,
each company's mean speed and miles of track by year, terms and looks as the cars show. The economy of each year is that of
[money-and-shares-v1.md](money-and-shares-v1.md#what-was-chosen-for-credit-and-price). A line is 5 % longer than straight, as the pieces show that three trains had run over.

**Since #413** `--moved` lets those trains run by the original's rules in place of the ledger's speeds, with their stops for water: express comes to +1 % and 0 %, freight to +6 % and +8 %
([train-movement-v1.md](train-movement-v1.md#years-of-a-railway)).

**A load** of express paid $17K in the mean in that game. In the scripted plays a kind's
mean load pays $10K (*Japan Trembles*) to $53K (*South East USA*), on the easy level ([scenario-plays-v1.md](scenario-plays-v1.md)).

## In this engine

- **New games beside *Go West!*** have it: the checkpoint has `express: 1` and `rules: 7`. Games without the field carry goods alone and keep
  their digests; one of the version before, in three games, is pinned in `playthrough_eastern_canada.rs`.
- **The groups draw from a stream of random numbers of their own**, so the goods of a map open as before.
- **They are part of the state**: who waits, who is aboard, and what stations know of the ways; so of the digest.
- **`choose-cargo`** is an order: a train, a station or all of its stops, and `any`, `goods`, `express` or a list of names. It holds from the next
  loading. Refused with `GoodsAlone` (an older game), `UnknownTrain`, `NoStop`, `NothingNamed` or `NotTraded`.
- **Rules** of version 7 count passengers, mail and troops, by name and among all loads, by company and by territory. All medals of
  *Russia*, *Alternate USA* and *Central Pacific* can be judged with that.
- **Events** that make more or fewer of them set out do so.

**In the window**, by mouse:

- a station's table begins with who waits, how many loads, what a load would pay for the whole way, and where to, if track of the company's leads
  there; a sentence says how many want to go elsewhere, and where most of them;
- the last button under the train window's stops, where the original has it, opens the cargo's sheet; *Cargo* in a train's pane does too. It has
  the original's arrows from stop to stop, its three general choices and every cargo of the map. Since #416 what waits at the
  stop, or at any stop of the train, is bright and the rest dark, as the original has it (`48-cargo-rule`);
- a train's table says what it carries, passengers and mail too, and what its last trip was paid for each;
- the original's ledger button shows what each year's cargo brought, by kind;
- tables longer than their room scroll by arrow and wheel.

## Declared

- The looks' table is that of version 1.05. Terms and level are those of goods: *Easy*'s 1.37.
- A train can be told **several cargoes at a stop**, and any car takes the best of them; the original gives each car one, and so can a player here, car by car. The most cars
  are not offered; the least are, since `trains` 9 ([least-cars-v1.md](least-cars-v1.md)).
- The pieces of track are counted as the length of all lines over 33 units. Every station the player builds is small; one that a map starts with has its size (#420).
- Who waits at a station that is taken away stays where it was. Who is aboard a train that is retired or gets new stops is lost with its goods.
- Between groups that pay the same, who came first boards first.
- The sheet stands on the original's dialog frame with lettered buttons; the art of the original's own sheet is not identified. The ledger shows the trains'
  earnings only.
- A town's name stands for the building a group goes to. A region without a name of its own is called as the map calls it.

## Missing

- Named trains.
- The fares of *Go West!* stay as they are until the owner decides.
- What the original counts of speeds, for express and freight apart, came with
  [speeds-and-lines-v1.md](speeds-and-lines-v1.md).

## Checks and commands

`crates/engine/tests/express.rs` (authored maps: each rule above, change of trains, choice, refusals, resuming and replay with passengers aboard, rules),
`crates/rt3play/tests/window_express.rs` (by clicks at 800 × 600, and *Ireland* with the installation's art), unit tests in the modules
(the rates held by five maps), `crates/rt3-kit/src/express.rs`.

```sh
export RT3_HOME=...           # the installation
cargo test -p engine --test express
cargo test -p rt3play --test window_express
cargo run --release -p rt3ctl --example express_against_save -- \
  "$RT3_HOME" "$RT3_HOME/maps/British Isles.gmp" "$RT3_CONTROL_SAVE" 12
cargo run --release -p rt3ctl --example express_railway_against_save -- \
  "$RT3_HOME" "$RT3_HOME/Data/Tutorial/Tutorial_2.gmp" 24
```

## Who waits as a game begins

2026-12-27, `freight` 4. Two faults, found by setting *Poland* beside the original:

- **On a map with a railway** half as many waited. Those who wait have gathered in the three years before the game, and more track sends more on their way: half as many with none as the rule gives, 0.92 of it from 1,200 pieces. Those years were run as if there were no track. Now the map's track, stations, towers and sheds stand in them too.
- **A game taken over from a save** began with nobody waiting at all. Now those of the save wait on, each with its goal, patience and fare.

The parties that wait in the first minute:

| Map | Track as it begins | The original | Here before | Here, three seeds |
|---|---:|---:|---|---|
| *Poland* | 1,666 pieces | **4,347** | 2,273 to 2,459 | **4,172 to 4,471** |
| *Japan Trembles* | 1,533 | **1,590** | not counted | **1,551 to 1,596** |
| *Greenland Growing* | 5,626 | 0 | 0 | 0 |
| *Coast to Coast* | none | 5,503 | 5,409 to 5,978 | the same |
| *Spanish Mainline* | none | 2,656 | 2,567 to 2,755 | the same |
| *Eastern China* | none | 4,174 | 4,272 to 4,391 | the same |
| At a station of *Poland*'s | | 251 | 126, one seed | 215 to 262 |
| of them for another station | | 48 | not counted | 36 to 40 |
| the same in *Japan Trembles* | | 383, 107 | | 326 to 343, 63 to 87 |

**From *Poland*'s own first save** the first train loads what the original's does: a load of mail, 0.6 of passengers and 0.86 of milk (0.85 there). The second takes a load of passengers, fertilizer and lumber, where the original's takes 1.6 of passengers, one of mail and the fertilizer.

- *Not taken over:* the ways that stations know. They are told the lines as the game begins, and who has to change twice waits until they pass it on at the month's end. That is the second train's mail.
- *Open:* fewer go from one station to another than in the original, on both maps by a fifth to a third.
- *Open, and no part of this:* on *Japan Trembles* the player's two trains stand still through January 1964 in the original. Here they set out. No event halts them: the one that tells of a halt has no effect. The word `+0xd8` of a train's record is 0 for these two and 2 for every other train of the 32 maps, for a new one and for all that run (*inferred:* its throttle).

```sh
cargo test --release -p rt3ctl --test travellers_at_the_start
```

## Where a new building stands in the list

2026-12-27, `freight` 5. Found by a short line between two towns that brought two fifths more here than in the original ([income-of-a-line-v1.md](income-of-a-line-v1.md#the-short-line-is-too-rich)).

**Who sets out begins at a random place in the list of all buildings and goes on from there** until one invites (`0x0040fef0`). So how many want to go to a building depends on who stands before it. Behind a long row of others that are too far away, it takes all who passed those by.

**The original gives a new building the lowest slot that is free** (`0x00518900`): that of one that was torn down, among the buildings of any town. Its saves show it: of 185 new ones after two years on *Coast to Coast* some fifty stand between the old. And the draw counts only those that stand (`0x00517cf0`, `0x00518380`). Here a new one came last, behind the new ones of all other towns, and those that were gone still had their places.

Who waits to go to a building, on the whole map after two years, six games of the original and twelve here:

| | The original | `freight` 4 | `freight` 5 |
|---|---:|---:|---:|
| A new house: groups of passengers | **6.03** | 4.46 | **5.97** |
| of mail | **2.46** | 1.97 | **2.46** |
| An old shop: passengers | **4.99** | 6.21 | **5.38** |
| of mail | **6.88** | 7.50 | **7.15** |
| An old church: passengers | **15.28** | 16.08 | **15.29** |

What it does is seen in one town. One new house in Philadelphia drew 57 groups of passengers in one of eight games here; in the original's six the most was 22.

**On a line as many new groups form as in the original.** *Coast to Coast*, Philadelphia and New York, 23 months, by monthly looks: 8 in the one game of the original looked at so, 8.8 here in the mean of 16 (4 to 18). On *Crossing the Alps* 2.5 passengers' groups and 2.8 of mail wait between Milan and Bergamo after a year in four games of the original, 2.1 and 2.3 here. And they get on alike: a car is added as the third group waits for the same way. A line between two near towns lives by a handful of groups, so its single games lie far apart, there as here.

The cells that each station, tower and shed serves were read from the running original's memory and are ours: 9 for a medium station, 21 for a tower or a shed.

- *Declared:* a station, a tower or a shed that a company builds takes a slot too in the original. It takes none here.
- *Open:* on that map, and not on *Crossing the Alps*, 3 % more passengers and 6 % more mail wait in all than in the original, evenly over the weeks that they still wait.
- A game that began before keeps its list.

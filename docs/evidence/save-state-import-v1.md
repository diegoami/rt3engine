# Starting a session from the state in a 9701 save

For [#488](https://github.com/diegoami/rt3engine/issues/488) and the
[time-zero comparison](fidelity-first-difference-v1.md).

## Declared before the run

Use the explicit `sim session init --save FILE --import-state` choice. A normal map start and the
older single-train save entry keep their existing boot and replay. Import starts from the saved
minute, placed buildings, cell prices, demands and stocks, the active and liquidated companies,
and the first player's own signed cash. It accepts a world with no track. It must report the
sections it cannot continue exactly, including any omissions or approximations in railway and
train restoration. An unsupported or unproven save must fail before publishing a pair.

| Witness | What would refute the import |
| --- | --- |
| `RT3_CONTROL_SAVE_105` from *British Isles* | A minute other than 884,943,360, personal cash other than −$10,000, other than 530 placed buildings or three company records, or any invented railway |
| The populated `RT3_TRACK_SAVE` from the same map | A minute other than 885,001,140, personal cash other than −$9,220, or a fresh map's buildings or company books |
| The 1.05 paired original runs for #438 | A time-zero place missing or added, or prices, demands or stocks outside the original storage tolerances in the existing comparator |
| The new pair and the kept 1.05 baseline | A different digest after reopening new imported state, or any change to a previously recorded map or save start |

The saved cell and building comparisons concern the state at import. Later changes are observations
about the simulation and use the same tolerances as #438. No original save is checked into the repository.

## Result

The no-track save reopened at minute 884,943,360 with 530 buildings, three companies including
two already liquidated, $1,100,000 in the active company's books and −$10,000 in the player's
purse. The populated save reopened at minute 885,001,140 with 515 buildings, the active company's
$776,427.25, the player's −$9,220, 61 track pieces and one train. Its two operating stations and
service tower took their separate places. The first clock boundary was tick 18. Both checkpoints
reopened with identical digests.

In the [paired report](save-state-import-105-v1.json), the three seeds all start with the original's
530 building locations and no extras. Each of the 419,840 price, demand and stock values is within
the previously declared tolerance at time zero. The first observed difference is in cell prices
after one month. The example recorded at cell 152 for cargo 12 was $11,792 in the original and
$11,792, $11,792 and $11,696 in the three engine starts. The comparison still passes its
monthly-charges row. These observations leave the subsequent trade and building changes open.

Train geometry and routes use the standing railway reader. Vehicle models and cargo in transit,
pending scenario choices, event effects, saved town production totals, and the original's random
streams are outside this import. The command's report lists omitted state. It keeps whole dollars
for personal money, as the engine does in map starts.

```sh
rt3ctl sim session init --checkpoint start.json --log orders.jsonl \
  --save "$RT3_CONTROL_SAVE_105" --import-state --months 2
python3 tools/fidelity-compare.py "$RT3_CONTROL_SAVE_105" --runs "$RT3_BASELINE_RUNS" --import-state
```

## Which rules such a game is played by

Its checkpoint names them all since [#454](https://github.com/diegoami/rt3engine/issues/454), and one that names none is of the versions of the first imports:
[save-formats-v1.md](save-formats-v1.md#a-session-from-the-state), which also has the saves of 9801 and 9901.

## What it goes on counting from

2026-12-26, [#605](https://github.com/diegoami/rt3engine/issues/605). Until now such a game had no territories, and what medals ask for began at nothing: loads, what industry earned, average speeds. Now each company goes on from its own record in the save. A checkpoint
names it as `boot.counts` 1; **one that does not is played as before**, to its old states.

| What | In the company's record | Level |
| --- | --- | --- |
| Loads of each cargo, this year and before | `+0x24f`, `+0x17b`, by the cargo's slot | the reader's, since [company-finance-v1.md](company-finance-v1.md) |
| By territory, to and from: loads, of each cargo, and their pay | `+0x1d9f + 0x38d × n` | the same |
| Speeds of this year: miles and miles × speed, of all, express and freight | `+0x327`, `+0x32b`; `+0x333`, `+0x337`; `+0x33f`, `+0x343` | static, `0x0042a2e0` |
| Speeds since the founding | lines 38 to 40 of the sums | static, and in line with the ten years of `g1`: a mean of the finished years |
| What industry earned | line 3, this year's column, and its sum | **corroborated:** in `g1` the sum of a line of money **has the running year in it**, that of a line of loads has not |
| The right to each territory | the first byte of the account | static |

**Checked** (`crates/rt3ctl/tests/counts_of_saves.rs`) on saves of `g1` from December 1850 and January 1860. The four other companies begin with their own loads, equal to a thousandth. **No save at hand has a company of the player's that hauled**, so a copy of the save gets a rival's
counters written into the player's record: every number above is then what the engine answers, the year ends as it should, and the start can be come back to.

**The counts of a territory for everybody** are here the sum over the companies, those that were wound up among them. In the original they are counters of the territory's own (`+0x45`, `+0x1fd`, `+0x49`, `+0x201`). In three saves with hauls (`g1` at December 1850 and January 1860, `h1` at November 1850) both are the same: 16.8,
626.02 and 19.56 loads. No save at hand with hauls has a company that is gone, so that case was not compared.

**What the towns made and used,** since `counts` 2. A rival values a town for a line by what its buildings did in the last full year. An imported game did not have that and took an estimate from what stood there, for as long as it was played (found by Track A).

| What | Where |
| --- | --- |
| A town's last year: made, used, and the size of its houses, which counts 0.12 | the town's record, `+0x306`, `+0x30a`, `+0x30e` |
| A building's ten years, the running one first: used, made | the building's record, `+0x2c0`, `+0x2e8` (`0x0040ca70`, `0x0040ca80`) |

**Corroborated:** in every save from just after a New Year (*Germantown* at 1850, 1851, 1852, *British Isles* at 1829 and 1830) each town's two sums are those of its buildings' last year, to a thousandth, for all 93 and 68 towns; in January 1860 to 0.13. **Beside the original:** from `g1`'s save of December 1850 the engine plays over New Year, and
the towns' new sums are 0.1 loads from those of the original's save of January 1851, all 93 together, of 1,054. A game with `counts` 1 goes on with the estimate, to the states of its own program.

## Its towns go on as dense as they are

Since `save_state` 2 (2026-12-27). A map's scenario has a density at `+0xbe2`, and at `+0xbde` what the years have made of it. The first version took the map's, so towns lost all the growth of the years before the save and of the three that a game runs before it opens: after ten years from g1's first save 1,269 buildings stood where the original has 1,398, and with this 1,357 ([why and how much](rivals-building-v1.md#a-fault-of-continued-saves-found-with-it)). *British Isles* after three years has 0.93833, which is 0.9 × 1.014³. Games kept with version 1 go on as they were.

## Its industries keep their upgrades

Since `save_state` 6 (2026-12-27). A building's record has at `+0x246` whether it was upgraded (any word but 0, `0x004101e0`), and at `+0x296` and `+0x29a` how well it has done towards that, by its profit and by what it gets. **Of an industry's record only:** other buildings keep other things there.

**Corroborated** on every readable save of *Germantown*'s game `g1`, of `n3` to `n5` and of the seats: both scores lie within −6 and 36 and are halves, as the engine's own steps make them.

**Beside the original** (2026-12-28, #699): from `g1`'s first save the engine plays ten years with seeds 1 to 20, each question with its first answer. The original is one run. Industries upgraded by January of

| | 1851 | 1852 | 1853 | 1854 | 1855 | 1856 | 1857 | 1858 | 1859 | 1860 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| the original | 0 | 2 | 4 | 3 | 5 | 7 | 9 | 10 | 11 | 15 |
| here, fewest | 0 | 0 | 1 | 2 | 6 | 6 | 8 | 8 | 10 | 10 |
| here, median | 1 | 2.5 | 5 | 6.5 | 8 | 10 | 11 | 13 | 14 | 16 |
| here, most | 2 | 4 | 5 | 9 | 10 | 13 | 15 | 18 | 20 | 21 |
| runs of 20 with no more than the original | 9 | 10 | 7 | 1 | 0 | 4 | 3 | 2 | 3 | 8 |

After ten years the original is in the middle of what comes here. In between it has fewer than most runs, and in January 1855 fewer than all. The years of one run hang together, so that is one hint and not nine, and one game of the original cannot say whether there is a cause. **Nothing is tuned.** An earlier note of 3, 3, 5, 12 and 21 was seed 0 alone. By `cargo run --release -p rt3ctl --example upgrades_after_a_save -- <the save> 1 20`.

A game kept with `save_state` 1 to 5 goes on without them, to its own states. New games have what stands upgraded on their map since `map_upgrades` 1 ([industry-ownership-v1.md](industry-ownership-v1.md#upgraded-on-the-map)).

## The scenario goes on

2026-12-26, the second half of #605. A game from a save has **the map's goals, news and questions**, from where the save has them ([events-in-saves-v1.md](events-in-saves-v1.md) says where that is). A checkpoint names it as `boot.rules` 10; one that does not has none, as before.

| What | Becomes |
| --- | --- |
| Events that are done | done. The events of the start do not come a second time |
| The variables, and every standing effect of the game, a company, a player or a territory | the same here |
| An event that ends an effect | the end of that effect; it comes after a medal too, as in the original. There it is done then and stays in the list |
| The outcome and its date | the game's outcome. A game that was won stays won, and nothing more is judged |
| The limit to track | the company's |

**Refused by name as a new game is to begin,** all three told from the save and not from its file's name. A kept game of one is opened as before.

| | Told by |
| --- | --- |
| The player has no company, later than the game's first minute. No order founds one here | the player's record names none, and the date is not that of the start |
| A sandbox, in which the original looks at no event | the settings' byte `+0x82` |
| Several persons | more than one player with the mark `+0x1e1`; **static**, no such save is at hand |

**A save from the first minute, before a company is founded,** is taken: the company is founded as a new game of the map does it, with what the original's window proposes, and the events of the founding come. On six maps its number, cash, shares, rights, limit to track and what a first station costs are those of a new game.
Until now such a game began, with the player's own money and no company, and nothing could be done in it. In *France* the question of the start is lost, as above: the save was made over it.

**What a number names.** The tables have a cargo or a locomotive by a number alone. Cargoes count from 1 by their files. Locomotives do not: 1.05 goes over their folder twice and leaves eight files for the second time (`0x00461f10`: *242 A1*, *Class 460*, *A1*, *P8*, *QJ*, *GP 35*, *U1*,
*Zephyr*), so those count after the other 58. **Corroborated:** all 254 effects of the installed maps that name one have its number so. By the files' order alone a save's *Firefly* would have been another locomotive.

**Beside the original** (`crates/rt3ctl/tests/scenario_of_saves.rs`): from `g1`'s save of January 1852 the engine plays a year and gives the question of December the answer it had there. The events that are done, and all three effects that stand, are then **those of the original's own save of January
1853**. From January 1860 the war of April 1861 comes, with its two prices.

**No save has them, so they are written into copies of one,** where the program keeps them: the end of an effect, with and without a medal before it; an outcome; a limit; a sandbox and a second person, for the refusals.

**A question that was open as the game was saved** is lost, and it is lost in the original too: it does not ask again (Track C's run).

**Not carried over:** the half-year's drive of the economy; and which event changed an object last, which matters on the same day alone. The books' own part of what events do to a share's price is taken out, for it stands
with the rest now and would count twice.

**A medal beside the original:** in a save of *Germantown* of January 1851 the event that loses the game is made into *bronze as March begins*. The original gave it on 1 March 1851 at 0:00, had the event done, and looked at no other from then on ([short-starts-v1.md](short-starts-v1.md), 6). The engine gives it from the
same case as March begins, not a tick before, and nothing comes after. The case is made anew from `g1`'s save here; the file that the original played is another one, made alike. A medal that hangs on a long play, by loads or fortune, was not compared.

## Buildings in the way (`save_state` 7)

Since 2026-12-28 the buildings of the save stop track, stations and works, each by the body of its type and turned as it stands, and those that the towns get later do so as in a new game. Nobody's can be taken down. A game kept with an earlier version goes on without. What it was held against: [track-laying-rules-v1.md](track-laying-rules-v1.md).

## The chairman's warning

Since `save_state` 10 (2026-12-28). A company's record has at `+0x357` the year in which its shareholders warned the chairman last (`0x00429623`, compared at `0x00429591`): 1879 in a save of *Poland* of 1 January 1880, in which the original had just shown the warning. **It stands in a game that goes on from the save, and so do the years before it.** Until now ours began with no warning and judged the player by the years since the save alone, so it dismissed them a year later than the original, or not at all.

| Save | The original dismissed at the end of | Ours before | Since |
|---|---|---|---|
| *Poland*, 1880, two games | 1880 | 1881 | 1880 |
| *Poland*, 1879 | 1880 | 1880 | 1880 |
| *Britain*, 1854 | 1854 | 1855 | 1854 |
| *Britain*, 1850 | 1850 | later or never | 1850 with 6 of 12 seeds |

Two seeds each, but for the last. **There the year itself decides:** the shareholders leave the chairman be where a share earns a dollar. It earned from −$2.50 to $2.20 with ten of the seeds; the original lost $4.13, after −$2.74 and $0.26 in the two years before.

With the two other seeds it earned $7 and $10, by one train of livestock that was paid three times over. **That comes from a slip of the original that is kept here.** *Britain* has a famine, which raises prices by half. Where trains can fetch more for a cargo than it costs, a station's cell takes a part of the difference (`0x0042cc50`): the program reads the price with the famine's half more, and writes it back as the price without. So the half counts twice in that one cell, till it wears off.

## The saves of *Italy*

They were refused as "not a supported version-9701 save", for two reasons. The map's list of building types is shorter than that of others, so the map's name does not stand at the usual place, and it is written with its folder, `..\maps\Italy.gmp`. Both are read since 2026-12-28. A save whose list is longer than 1.05's is still refused.

Three of them, of 1 January 1946 with one line from Rome to Naples, were gone on with for five years with three seeds each: $832,000 of revenue on average, from 673 to 1,066. The original took $642,000, $895,000 and $892,000.

## Famous trains, which are not known here yet

2026-12-31, [#763](https://github.com/diegoami/rt3engine/issues/763). A train that sets a speed record gets a name from the player and a star, and its passengers pay a fifth more. rt3engine has no such rule, so a game from a save loses all three. **The page before such a game now names each of these trains, the player's first, and says what it loses.** Other companies have them too.

| What | In a train's record | Level |
| --- | --- | --- |
| Its name | `+0x69`; the name of every other train is *Train* and a number. A name that was typed can end in `\|`, the mark of the original's text field, which the page leaves out | seen in the saves and in the original's list |
| It is famous | the byte `+0x1a1` | static: the window of the record sets it (`0x0051284c`), and the fare is multiplied by 1.2 where it is set (`0x004679b6`). **Corroborated:** in 24 saves of four maps it is 1 in all 6 trains with such a name, and 0 in the 307 others |

Tests: `the_longest_page_has_room`, `the_page_names_what_this_save_loses` and `each_famous_train_is_named`, on a save of *Germantown* in which a train of another company is famous and one of *British Isles*.

**A train that is taken over between two stops** said *Waiting for the track to clear* until the clock ran, whatever was before it: whether its line is free is looked at in the first tick. It says nothing until then. After that the words stand where a train does wait, as in the original (`RT3.lng` 903): in a save of *Britain* of July 1845, 3 of 21 trains after the first tick and 1 after ten; before, 17 at the start.

## What else a save holds that is not taken over

Read from what the import takes against what the records have, 2026-12-31. **The page before the game names each of them:** the first two and the last two for every save, the others where the save has them.

| What | What the player meets | Known by |
| --- | --- | --- |
| Where passengers on their way would change trains | they find their way anew | [express-v1.md](express-v1.md) |
| A question that was open | it is not asked again; nor is it in the original | played |
| **A margin call** that was open, the player's `+0x296` | it is forgotten; a new one comes if the debt stays | static |
| The player's worth in past years | what they were worth as last year ended is not told until a year has ended | seen: ten years in the save, none here |
| Stops at a bare point of the track, locomotives that the game does not know, and the like | the train goes without the stop, or is not there. The first card says it too | counted by the import |
| The chairman's name | it is *The Chairman* | static |
| The newspapers of before | the log begins with the save | static |

## What holds a train

Since `save_state` 12 (2026-12-31). A train keeps its priority, and one that the player had stopped stays where it is. One that has broken down stands for the time it has left. Until now all went by normal priority and all ran.

| What | In a train's record | Level |
| --- | --- | --- |
| Its priority | `+0xd8`: 0 stopped, 1 low, 2 normal, 3 high ([train-priority-v1.md](train-priority-v1.md)) | read and seen |
| A breakdown | `+0xe8`: 17 it runs out, then 11 it stands; 18 and 12 the same before it is gone, 13 it is gone | static, `0x004a71d0`, `0x004ad922`, `0x004adb82`, `0x004b1b16`, `0x004b1c32` |
| The minutes left of that | `+0xec`, from 18,720 to run out and from 23,040 to stand | static. **Corroborated:** 5,659, 16,815 and 18,292 in three trains that stand, all with a speed of 0; 16,537 in one that runs out before a crash, still at 9.6 miles an hour |

These are the numbers that the engine has for its own breakdowns ([train-movement-v1.md](train-movement-v1.md#breakdowns)). Test: `what_holds_a_train_of_a_save_holds_it_here`. A game kept with an earlier version goes on without, to its own states.

**Games of a map are as they were.** Two trains of *Japan Trembles* are stopped on the map itself; here they run.

## A stop where each car is chosen by itself

Since `save_state` 11 (2026-12-28). The cars that a stop's order names one by one, and their own least number, are taken over ([express-v1.md](express-v1.md#what-a-train-takes)). A game kept with an earlier version goes on with any cargo at such stops, as it did. Test: `a_saves_choice_for_each_car_is_taken_over`, on a save of the original in which two stops were changed.

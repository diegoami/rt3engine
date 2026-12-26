# What a save knows of its scenario's events (v1)

For step B of [#603](https://github.com/diegoami/rt3engine/issues/603): a session begun from a save of the original has no goal, no medal and no news, since the map's events are not carried over. This page reads what a save has of
them, where it lies, and what the engine would need to take it over. **No rule and no code of the engine is changed by it.** What an event is, and how it is looked at, is in [scenario-events-v1.md](scenario-events-v1.md).

**Claim level: static**, from the 1.05 program (base `0x00400000`), except where a save is named.

## Where it lies

**An event** is a record of 2,191 bytes, the same in a map and in a save (`0x00433130`). Three words of it move in play (`0x004323a0`):

| At | What | Moves |
| --- | --- | --- |
| `+0x81f` | done | set as its conditions hold, if it is one of those that happen once. A done event is passed over |
| `+0x823` | how often it was looked at | by 1 for each time its trigger comes while it is not done, whatever its conditions say, once for all companies, players and territories together |
| `+0x827` | how often it happened | by 1 for each company, player or territory for which its conditions hold, **before** its question is asked and its effects are applied |

**All standing effects are in one kind of table**, and so are **the variables**. Game, company, player and territory have one each, of 614 whole numbers, a number for each kind of effect. An effect *adds* to its number or *sets* it
(`0x004315d0`); whoever asks later reads it there (`0x00436590`, `0x00436710`). Behind each table is one word more, for effects that may change an object once per event.

| Whose | Table | The word behind | Written by |
| --- | --- | --- | --- |
| the game, in the scenario object | `+0x8a` | `+0xa22` | `0x00434000` |
| a company | `+0x35b` | `+0xcf3` | `0x00424050` |
| a player | `+0x2ab` | `+0xc43` | `0x004760a0` |
| a territory | `+0x3b5` | `+0xd4d` | `0x00487730` |

So the four variables of the game are the kinds 39 to 42 of its table, a company's 43 to 46 (at `+0x407`, where the reader of the books has them), a player's 47 to 50, a territory's 51 to 54.

**The rest:**

| What | Where | Read at |
| --- | --- | --- |
| **The outcome**: 0 none, 1 lost, 2 bronze, 3 silver, 4 gold | scenario object `+0x4a73`; the minute it came at `+0x4c88` | `0x00431b20` |
| **An effect that lasts for a time** is no entry of its own: its end is **an event of its own**, made as it begins. It has `+0x82b` set, trigger 2 or 3, the conditions *year = y* and *month = m*, and the effect with the sign turned | in the list of events | `0x00430b50` |
| **Rights**: whether a company may build in a territory | the company's account of the territory, `+0x1d9f + 0x38d × n` | `0x00424030` |
| **The limit to track** | the company's `+0x7680` | `0x00431b20`, effect 16 |
| **A sandbox**: a byte that is not 0. Then **no event is ever looked at** | settings `+0x82` | `0x00432f40` |

**A question that is open** has no place of its own in a save. It is asked in a window that the routine waits for (`0x004317c0`, `0x004c98a0`), in the middle of its walk through the events. Read at first as *so none can be open in a save*;
[one save says otherwise](#a-save-made-over-an-open-question). Dialogs and papers that wait to be shown were not looked for.

## Declared before any save was looked at for it

2026-12-26. **Known before:** which events the maps have, and that the starts of `g1` and `h1` (*Germantown*, 1.05 and 1.06) had their question answered with the first answer, and `g1` the one at the end of 1852 too
([rivals-observed-v1.md](rivals-observed-v1.md)). That the byte `+0x82` of the settings is 0 in the thirteen saves at hand was seen while the level was read. The three words, the tables and the outcome were not looked at in any save.

1. **The events are the map's.** In every save the list has the map's events, by number and in their order, and no other. Their name, trigger, conditions and effects are equal. No event with `+0x82b` is there: in none of these games did an effect
   for a time begin.
2. **`g1`, ten years.** Done from the start on: 6 (*Setting UP*) and 10 (*The American*). 11 (*Cable Opperators*, two years on, at a year's end) is **not** done in `month-24` and is in `month-36`. No other is ever done.
3. **How often looked at, `g1`:** 8 (*War*, as a month begins) and 9 (as a month ends) go up by exactly 1 a month from save to save, for a year between yearly saves by 12. 1, 2 and 3 (as a year ends) and 4, 12 and 13 (as a year begins) by 1 a year.
   11 stands at 3 from `month-36` on, for it was looked at at the ends of 1850, 1851 and 1852. 6 and 10 stand still.
4. **The tables, `g1`:** the player's company has 1 at kind 286 (*Firefly*, the first answer) from the start on; and from `month-36` on 20 at 67 and −20 at 97. No other company has any of the three. The game's table, every player's and
   every territory's are 0 throughout.
5. **`h1`** is as `g1` in 2 to 4 for as long as it goes, but for the number of the locomotive, which 1.06 counts otherwise.
6. **Starts of other maps.** *Coast to Coast*: the player's variable 1 (kind 47) is 1, and the player's company has no right in three territories, by events 22 to 24, which are done. *Alternate USA*: variable 2 of a territory (kind 52) is 1 in the
   territories 6, 8, 11 and 13 and in no other. *East Coast, USA*: the game has −25 at kind 60, and its event 6 is done.
7. **_British Isles_, 1829** (the cargo trip, the starts, the railways): event 35 is done and no other of a single player's; all four tables are 0.
8. **The outcome** is 0 in every save.

**What refutes the reading:** an event done that is not named here, or one named that is not; a count that goes up by another number; a table with an entry that no done event gives, or without one that a done event gives. A single one of
these is said, and not explained away. **What these saves cannot show:** an effect for a time and its end, a medal, a loss, a sandbox.

## What came of it

The same day, by `tools/events-in-saves.py`: 61 saves of 1.05 and 1.06, [events-in-saves-105-v1.json](events-in-saves-105-v1.json): `g1`, `h1` and a year of `n1`, the seven starts of other maps, and eight saves of *British Isles* and *Eastern China*.

**The reading holds.** Every table has the entries that the done events give, and no other; every count that was foretold is met to the last one. Of `g1` over ten years:

| | From the start | `month-12` | `month-24` | `month-36` | `month-120` |
| --- | ---: | ---: | ---: | ---: | ---: |
| Done | 6, 10 | 6, 10 | 6, 10 | 6, 10, **11** | 6, 10, 11 |
| *War* (8), looked at | 0 | 12 | 24 | 36 | 120 |
| The medals (1 to 3), looked at | 0 | 1 | 2 | 3 | 10 |
| *Cable Opperators* (11), looked at | 0 | 1 | 2 | **3** | **3** |
| The player's company, table | 286: 1 | the same | the same | and **67: 20, 97: −20** | the same |

A test that was not declared, and is stronger: the railway of *Eastern China* (9801). Its events 31 and 32 are done. The company has **seven entries, 70, 74, 78, 265, 291, 455 and 456, and the player one, 56**: each effect of the two events with its value, and nothing else. A kind of locomotive
that is switched *off* stands as −1, as `0x004315d0` says.

**Where the declaration was wrong:**

- **1, the events are the map's:** in their order, conditions, effects and all fields, yes, in 61 of 61. But **a question that was asked has lost the last blank or line break of its texts** (events 10 and 11 of *Germantown*): the original trims them in place. And in a game of 1.06 the
  *Firefly* is 288 where the map has 286, in the list of effects as in the table: 1.06 writes its own numbers.
- **6, *Coast to Coast*:** the save is of a moment before the company is founded, so its events 6 and 22 to 24 had not come. I had taken it to be later. So **a right that an event takes away was seen in no save.** *Alternate USA* and *East Coast, USA* are as declared.
- **7, *British Isles*:** event 37 is done beside 35. It is the second of a pair that ends the map's two old companies; I had overlooked it in the map's list. All tables are 0.
- **Not foreseen:** the counts do not begin at 0. A map has some of its own from its maker's trials, which a new game goes on from: 172 for the status line of *Germantown*, in every save.

### A save made over an open question

*France* asks *steam or electricity?* as the scenario starts (event 12). In `seat-france-start` the event has happened once, and **the answer has left no trace**: the player's variable 1 is 0, where the first answer gives 1 and the second 2. The run's stage file presses the keys of the quick save four
seconds after the briefing, and nothing answers a question. So the save was made while it was asked. **Inferred;** no picture of that moment is at hand. What the original does when it loads such a save is not known: the event is one that can happen again, but its moment, the start, does not.

### Seen on the way

**A computer that founds a company raises the trigger *track or station placed* about five times** (*News of Connection*, event 7 of *Germantown*: 5, 5, 5 and 6 in `g1`, 20 for four in `h1`). It agrees with what was read for
[#576](scenario-rules-v1.md#when-a-build-is-judged): in the original a line of another company is looked at too, and here it is not.

## What no save at hand shows

An effect that lasts for a time and the event that ends it; a right taken away; a limit to track (−1, none, in all); an outcome; a sandbox. These are read in the program alone.

## What the engine has, and what it would need

**It has a place for nearly all of it.** `rules::State` keeps the events that are done, the variables, what is to be taken back, and the last change of an object; `effects::Standing` the sums; `Territories` the rights; the session its limit to track and its outcome. A new game fills them by starting its
rules. A game from a save would fill them from the save, and **not** run the events of the start once more.

| To be carried over | From | Into | Hard? |
| --- | --- | --- | --- |
| Done events | `+0x81f` | `State::done` | no |
| Variables, and all other sums | the four tables | `State::variables`, `Standing`, the market's `Effects` | the numbers of cargoes and locomotives go by the installation, and differ in 1.06; the readers of effects do that already |
| Effects that end | events with `+0x82b` | `State::undo` | no; never seen in a save |
| The outcome | `+0x4a73`, `+0x4c88` | `Outcome` | no; a won or lost game goes on without its rules, as in the original |
| Rights and the limit to track | the company | `Land::access`, `track_left` | the territories have to come into an imported game first; they are not there now |
| An open question | nothing says so | | **the player is told**, or such a save is refused where it can be recognised |
| Moments a week, month and year into | the date | the session's calendar | no, it has the saved date |

**The facts that medals ask for.** Of the 32 offered scenarios with goods, with the variables followed back:

| Asked for by | Fact | In an imported game today |
| ---: | --- | --- |
| 21, 16, 3 | years since the start, the year, the month | there; the start year is the save's own |
| 19, 3, 3 | towns joined, towns to a territory, how many joined | there for towns; territories are not there |
| 14, 4 | loads hauled, of a cargo or in all, by territory for some | **begins at 0.** The save has them, by cargo, territory and year, in the company's record |
| 11 | what industry earned, ever | **begins at 0.** In the books' line of ten years and before |
| 10, 9, 3, 2, 1 | net worth, book value, cash, profit, revenue | there, from the books |
| 5 | average speed | **begins at 0.** This year's counters are in the company's record, `+0x323` to `+0x343`, which `0x00425bc0` clears each year; which of them is which was not followed |
| 4 | number of companies | there |
| 1 | miles of track | there |
| 1 | a number at random | drawn anew, as after every load in the original |

25 of the 32 have effects for a time and 23 ask questions, so both come up in most games that are some years old.

**So the work is** ([#605](https://github.com/diegoami/rt3engine/issues/605)) a reader in `rt3-kit` for the words and tables; a start of the rules from a state in the engine; the territories, the hauls, the industry's profit and the speeds in the import; and `boot.rules` in an imported game, whose absence means none, as now. No rule of the simulation changes and kept games
stay as they are.

**What should be seen in the original first,** in three short runs:

1. a game with an effect for a time in force, saved, and saved again after its end;
2. `seat-france-start` loaded: is the question asked again?
3. a save some weeks before a medal is due, played to the medal, so that the engine can be held against it from the same save.

```sh
python3 tools/events-in-saves.py g1=<folder of saves> h1=<folder> ... --maps "$RT3_HOME/maps" --check docs/evidence/events-in-saves-105-v1.json
python3 tools/events-in-saves-test.py
```

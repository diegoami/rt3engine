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
| `+0x827` | how often it happened | read as *times fired*; where it is counted up was not followed |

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

**No question can be open in a save.** It is asked in a window that the routine waits for (`0x004317c0`, `0x004c98a0`), in the middle of its walk through the events, and nothing can be saved until it is answered. **Inferred.** Dialogs and papers
that are waiting to be shown are not looked for here.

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

# The start of a game: its year, and what a sandbox asks (#764)

Looked up in the original 1.05 on 2026-12-31, in the program and in five games of *Coast to Coast*. [What is built of it](#here) stands at the end. The saves are private.

## The year of a scenario

| What | How it is known |
|---|---|
| A map has three years: the least, the most and the proposed one. 28 of the 41 shipped maps have one year three times, 13 leave a choice | read from the maps |
| The year stands in the panel where the map is chosen, not on the setup before *Start* | seen |
| The arrows go by 5 years and stop at the least and the most (`0x004f10d2`, `0x004f1108`): *Coast to Coast* 1895, 1900, then 1910, and down to 1880 | read and seen |
| **Medals and losses count the years since the start** in all 13. *Tex-Mex* asks for the start year itself too, 1960 or later | read from the maps' events |
| **Nothing of the calendar has happened before the first day.** The lead-in years look at no event (`+0x46c38`, `0x00432f66`). News of a date asks for *equal*, so what is past never comes. Two maps have *from* a date on (*Mississippi Valley* 1917, *New Beginnings* 1991 and 2002): that would be true at the first look | read. A game begun in 1910 has looked at two of the 67 events on its first day, 6 and 53, neither of them news of an earlier date: seen in its save |
| The buildings of the start follow the year. With the year set to 1910 in a copy of the map, rt3engine places 2,508 as the original does, 2,500 of them alike. **The other 8 are not explained** | compared with a save |

## A sandbox

| What | How it is known |
|---|---|
| **It proposes 1930 on every map** (`0x00503732`), and again whenever the panel opens. Another map keeps the year that was set | read and seen |
| The arrows go by 5 from **1805 to 2100** (`0x00503ae4`, `0x00503bbb`); the map's three years do not matter | read and seen, both ends |
| It begins at once: no briefing, no company to found. There is one with money already, and the time of day stands where the cash does | seen |
| **No event of the map is ever looked at** (`0x00432f72`), so there are no medals and no loss | read; and in a save of November 1932, 34 months on, the count of looks of all 67 events is as the map has it |
| The buildings of the start are those of the year: 2,755 of 2,755 and 2,495 of 2,495 as rt3engine places them for 1930 | compared with two saves |
| Its saves end in `.gmx` | seen |

**Three boxes, all empty at first:**

| Box | What it does | Where |
|---|---|---|
| *Allow locomotives from any time period* | the test whether a locomotive is on sale says yes before it looks at a year | `+0x247`, `0x0041d5a8` |
| *Allow breakdown/crash for locomotives* | **without it no train breaks down** in a sandbox | `+0x243`, not 0 where the box is empty, `0x004ad7eb`, `0x004ada4b` |
| *Disable building/city generation* | the monthly change of towns and buildings is left out | `+0x24b`, `0x0040a7e3` |

**Seen at work** in one game run twice: a save of *Germantown* of March 1861 with 16 trains, made a sandbox in a copy (the settings' byte `+0x82`, and byte 60 of the file, by which the list of sandbox saves goes).

| | All three boxes ticked | None ticked |
|---|---|---|
| on sale in March 1861 | from *DD 080-X* of 2015 down | *American 4-4-0* of 1855 and three older |
| buildings | 1,451 in each of 16 saves, to January 1867 | 1,474 in the first save, 1,587 in August 1864, 1,756 in May 1868 |
| trains | one stood broken down in one save, and one was gone between February and August 1864 | all 16 there, none broken down in 16 saves |

The two for the breakdowns are few; the program's own test stands behind them. That the lost train crashed is taken from there: nobody sold it. The third box does not change the start: with it and without, the buildings are those rt3engine places. The original lists electric locomotives without a wire; rt3engine offers them with one only, as [everywhere](locomotives-on-sale-v1.md).

**The three are settings of the program, not of the game** (`0x006cec74`, written to its settings by `0x00484910`): no save has them, a sandbox takes those that are set now, and boxes ticked in one run of the program were ticked in the next (seen). **They can be changed in the running game** (`0x005000cc`; the box's own help says so: *in the settings window*). A game here has to replay by itself, so it must hold them; that will differ from the original.

## Here

- **A year:** `sim session init --map <map> --costs --start-year <year>`, `Choices::start_year`. Any year from the least to the most, not in steps of 5 alone; another is refused with both named. The record of a game has `start_year` where it is not the proposed one, so that a game is the same whether the proposed year was named or not. The digest has the year of every game, as it always had (`scenario-start`). `map_start_years` says what a map leaves open, `StartYears::step` goes as the arrows do.
- **A sandbox:** `--sandbox`, with `--any-locomotive`, `--breakdowns` and `--no-growth`; `Choices::sandbox`, `Session::sandbox`. Rules `sandbox` 1: the year 1930 where none is named, no event looked at, no goal and no outcome. The record has the choices as the game began. **The order `set-sandbox` changes all three in the running game.**
- **Its company is there from the first day,** as in the original. It has no cash to show, for nothing costs anything.
- **What stays as it was:** *Go West!*, every kept game, and a map begun without `--costs` and without `--sandbox`, which has the map's goal and events. The window's *Play sandbox* begins the new one since 2026-12-31 ([start-screen-year-and-sandbox-v1.md](start-screen-year-and-sandbox-v1.md)), but on *Go West!*.
- **Declared:** a train that has broken down when breakdowns are switched off is repaired as usual. The hour and the weather cannot be held still.

# Six short starts of the original, for saves (v1)

For [#603](https://github.com/diegoami/rt3engine/issues/603) and [#605](https://github.com/diegoami/rt3engine/issues/605): what a save of the original is like where none was at hand. Declared, then played, on 2026-12-26. The saves are private.
**Claim level:** *played* for 1, 4, 6, 7 and 8, once each; *read from saves at hand* for 3 and 5; **2 could not be played here** and is static.

## In short

| | What a reader of saves can go by |
|---|---|
| **1. Sandbox** | **The byte `+0x82` of the settings is 1**, and the file is a **`.gmx`**, not a `.gms` |
| **2. Several persons** | **Not played: no such save can be made here.** By the program it is a `.gms` like any other, so only more than one player with the person's mark (`+0x1e1`) can tell it |
| **3. No company** | No company record, and each player's company is 0. Our import takes such a save today, with the person's own cash; whether the game then goes on as it should was not tried |
| **4. An old save in 1.06** | It loads, and is saved again as 9901 with nothing else changed |
| **5. An effect for a time** | Its end is one event more, marked `+0x82b`, which **stays in the list, done,** after it came |
| **6. A medal** | The outcome and its minute are in the save, and from then on events are looked at no more, also those later in the same list |
| **7. A question open in a save** | **It is lost.** The original does not ask it again |
| **8. A locomotive put on sale, 1.05's save in 1.06** | **The number stays and means another.** 1.06 renumbers the events' lists by their names, and not the tables of what stands |

## What came of it

1. **Sandbox**, *Britain*, begun in 1930 with the setup as it opens. `+0x82` is 1 in the save of the first minute and in that of 2 February. In both, all three words of all 20 events are the map's, every table is 0 and so is the outcome. **As declared.** *Not known before:* there are companies and their books are kept: $4,960,000 for the player's, whose interest and salaries of January are booked, and two others that the map has. The window shows no money, and no list of companies.
2. **Several persons.** Under *Multi Player*, *LAN*, *Host* and the host's name, the game dies: Wine 9.0 has no more than a stub for `IDirectPlay8Peer::Host`. **That is this machine's, not the game's.** In the program (`0x00445f9d`) the ending of a saved file is chosen so: from the editor `.gmp`, else with `+0x82` `.gmx`, else with `+0xc5` (the campaign) `.gmc`, else `.gms`. Nothing there asks whether several play.
3. **No company.** `seat-coast-start` (1 January 1895) has no company record at all and four players without one, and `seat-france-start` six. Not declared, since it was seen before the declaration was written. `sim session init --import-state` takes both: the $100,000 and $150,000 it shows are the first player's own in the save, and grow by interest. (The declaration below says that it *gives* that money. That was wrong.) What becomes of the company one has yet to found was not tried.
4. **`rt3c-bi-line-105.gms` in 1.06.** Saved at once it is of version 9901. All 135 fields that the reader has are equal, and so are the buildings, the prices, demands and stocks of every cell, and all 39 events with their words and order. The game goes on. **As declared, but that the save is of version 9701:** I had written 9801. A 9801 save was not tried.
5. **The event case's saves**, two months for each effect, in 1.05 and 1.06 alike. In the save of March there are three events more, 40 to 42, and in April a fourth, 43: `+0x82b` set, trigger 2, to happen once. Each is looked at once a month, and is **done** in the save of the month it ends in, having happened once. **It stays in the list to the last save.** The map's 39 stay as they were. As declared, of the two ways that were left open the second.
6. **Bronze**, by *Germantown*'s event 4 made into *bronze as March 1851 begins*. Outcome 0 on 28 February; 2 on 1 March, with the minute 895,668,480 at `+0x4c88`, **1 March, 0:00 sharp**. Event 4 is done. Event 8 (*War*), which has the same moment and comes later in the list, was looked at 13 times before and 13 after: it was passed over. **As declared.** The saves of January and 28 February are the test that #605 asks for: from either, the engine should give bronze on 1 March 1851.
7. ***France***, saved while it asked *steam or electricity?*. Loaded, it shows the map and *Start New Company* and no question; saved again, event 12 has still happened once, and the player's variable 1 is 0. **As declared.** So who saves there has lost the choice in the original too, and a program that takes such a save over does right to go on without it.

8. **`g1`'s `month-120` in 1.06**, asked for by the orchestrator after the others and declared by itself before the run. The company has 1 at kind 286 of its table, *Firefly* on sale, by the first answer of event 10. Saved at once and again eleven days on, **the table still has 286** and nothing at 288, while the same event's list of effects now says 288 beside the name. A game begun in 1.06 (`h1`) has 288 in both. **As declared.**
   So what stood for the *Firefly* stands for another locomotive. **Inferred:** the *F3*. The numbers go by the files' order: in 1.05 *ET-22* is 283 and *Firefly* 286, with *F3* and *Fairlie* between; in 1.06 *Firefly* is 288, and the two before it are again *Fairlie* and *F3*. Whether 1.06 then sells an *F3* in 1860 was not looked at.
   A first try was cut off by my own time limit before the game had loaded, and showed nothing.

## What it asks of the import

- Refuse by name: a sandbox (`+0x82`) and more than one person. One without a company of the person's: refuse it, or see that one can be founded.
- The kinds of locomotives in the tables of a 9901 save go by 1.06's numbers **only if the game was begun in 1.06**. One that came from 1.05 has 1.05's, and nothing seen here tells the two apart but the event that set them.
- An event with `+0x82b` that is done is nothing to do; one that is not is an effect still to be taken back.
- A question that stood open need not be asked. To tell the player is a kindness that the original does not have.

## Do it again

1: at the main menu *Single Player* (400, 238), *New Sandbox* (400, 408), the map (387, 205), *Start* (465, 481), by `tools/oracle/drive.py`; the quick save is `Quicksave.gmx`. 4, 6 and 7: `tools/oracle/play_stage.py` with the save and a stage file that saves at once (4, 7, 8), or saves on 28 February and 20 seconds later at speed 1 (6). The save of 6 is made by `author` of `tools/event-case.py` with the case `((4, 3, [(4, 1, 1, None)]),)` for 1851. They were read with `collection` of `tools/events-in-saves.py` and with `tools/oracle/save_state.py`.

## Declared before the runs

**Known before:** the reading of events-in-saves-v1.md. That `seat-coast-start.gms` holds no company at all, and that `sim session init --import-state` takes it and gives it $100,000 (seen today; so number 3 is no declaration). The event case of this morning (event-case-v1.md) set a variable for two months in both programs; its saves were read for the variables alone, not for the events.

1. **A sandbox** (1.05, new). The byte `+0x82` of the settings is not 0 (0 in every save so far). After a month played no event was looked at once more than in the map, none is done, all tables are 0, the outcome is 0. There is a company, and its cash and books are kept as in a scenario or not: **not known**.
2. **A game of several persons** (1.05, new, hosted by one alone, if the lobby lets one). Something in the save tells it from a single one. Which word: **not known**; the program asks `0x006cd8d8`, which is not in the save, so a save may tell it only by its players (more than one person at `+0x1e1`) or by its folder or ending.
3. **Without a company:** from the save at hand. No company record, no player with a company.
4. **An old save of 1.05 opened by 1.06** (`rt3c-bi-line-105.gms`, 9801, in community-106-full): it loads, and the game goes on. Saved again at once it is of version 9901, with the same date, pieces, stations, trains, cash and events. If it is refused or crashes, that is the finding.
5. **An effect for a time over its end:** from the saves of the event case, 1.05 and 1.06. In March and April the list has one event more for each effect that lasts, with `+0x82b` set, trigger 2 or 3 and the conditions year = 1829 and month of its end; in the save after the end it is gone, or is there and done. The map's own events stay as they are.
6. **A medal** (1.05): a save of January 1851 of *Germantown* in which event 4 is made into *bronze as March begins*. The outcome is 0 in the save of 28 February and **2 in one after 1 March**, with the minute of 1 March, 0:00 to the first minutes, at `+0x4c88`; event 4 is done; and events that come later in the list are looked at no more from then on.
7. **`seat-france-start` loaded:** the question is **not** asked again, since its moment is the start; the variable stays 0. (It is the least sure of all: a window that stood open may be made again.)
8. (Declared after the rest was played, before its own run.) The events' own lists have the name beside the number and are written with 288, but the company's table is copied as it is, so 1 stays at 286, which is then another locomotive to 1.06. If the table has it at 288, 1.06 translates tables too, and the reading is wrong.

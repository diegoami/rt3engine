# The scenario event record: conditions, effects and medal rules (v1)

Claim level, by part:

- the **layout** (the 2,191-byte record, the condition and effect lists after
  the collection, the evaluation order) is **read from the executable** and
  **measured over all 43 shipped maps**: 1,169 events, 2,036 conditions and
  1,487 effects, every byte accounted for up to the next section's tag;
- the **meaning of the kinds** is **read from the executable's two tables**,
  its evaluator and its event editor, with the labels the editor shows
  (`RT3.lng`);
- the **medal rules** below are **read from the maps**, and their thresholds
  agree with the briefings;
- **no original game was run**: when an event fires in play is what the code
  says, not an observation.

Established 2026-12-23, milestone 10b, issue
[#362](https://github.com/diegoami/rt3engine/issues/362). Implemented as
`rt3_kit::events::read_scenario` (`crates/rt3-kit/src/events/`). It changes no
session behaviour. It extends
[gmp-collections-v1.md](gmp-collections-v1.md), and it contradicts two declared
readings of [m10-objective-v1.md](m10-objective-v1.md) (*Go West!*, below).

## Method

`RT3.exe` was read as C from a Ghidra export, with the switch cases and the
list reader checked in the disassembly. Addresses are of the installed 1.05
executable.

| Address | What it does |
|---|---|
| `0x00433130` | loads the collection, then one pair of lists per event in slot order |
| `0x0042db20`, `0x00430d70` | read and write an event's lists |
| `0x00432f40` | evaluates every event of one trigger, in list order |
| `0x004323a0` | evaluates one event |
| `0x0042e580` | the current value of a condition's measure |
| `0x00432130`, `0x00431b20`, `0x004315d0` | apply an effect list, one effect, one modifier |
| `0x00430b50` | makes the event that later undoes an effect |
| `0x004815d0` | tests a connection |
| `0x004d8ea0`, `0x004d8d50` | the event editor stores its controls in the record |
| `0x005f3d98` | condition kinds: 901 rows of 129 bytes |
| `0x0061039c` | effect kinds: 614 rows of 110 bytes |

In a condition row, `+0x4c` is the class (0, 2, 3 for yes-or-no kinds), `+0x6c`
the object classes it reads (1 company, 2 player, 4 territory) and `+0x6d` the
label's number in `RT3.lng`. In an effect row, `+0x61` is the class mask (8 is
the whole game) and `+0x66` the label's number.

## The record

| Offset | Size | Field |
|---:|---:|---|
| `0x000` | 20 | list pointers in memory; meaningless in a file |
| `0x014` | 4 | event id; equals the slot in all 1,169 records |
| `0x018` | 200 | name |
| `0x0e0` | 801 | message text |
| `0x401` | 201 | second newspaper text |
| `0x4ca` | 4 × 201 | the four answers of a choice |
| `0x7ee` | 1 | display: 0 dialog, 1 choice, 2 newspaper, 3 game message, 4 status line |
| `0x7ef` | 1 | trigger, below |
| `0x7f0` | 4 | territory tested: an id, 0 all, 99 none |
| `0x7f4` | 1 | 0 single player, 1 multiplayer, 2 both |
| `0x7f5` | 4 | nonzero: stops after its conditions first hold |
| `0x7f9` | 1 | companies tested: 0 none, 1 all, 2 human, 3 computer, 99 the one at `0x82c` |
| `0x7fa` | 1 | players tested: the same, 99 the one at `0x830` |
| `0x7fb` | 4 × 1 | what each effect list applies to, below |
| `0x7ff` | 4 × 4 | per list: change each object only once per event |
| `0x80f` | 4 × 4 | per list: territory for target 5; 0 or less is all |
| `0x81f` | 3 × 4 | done flag, times evaluated, times fired; nonzero in 24 records, always with the done flag 0 |
| `0x82b` | 1 | made by the game to undo an effect; 0 in every map |
| `0x82c` | 8 | company and player ids for the value 99 |
| `0x834` | 91 | cleared by the constructor `0x0042d5a0`; zero in every map |

A text holds `[n]` for the current value of condition kind `n − 10000`, with an
optional `~~20000` to `~~20005` that picks a form (`0x0042d820`).

**Triggers.** The clock's routines give the order. A month has 28 days and a
week seven, so there are four weeks to a month.

| Value | Moment | Evaluated from |
|---:|---|---|
| 0 / 1 | beginning / end of a year | `0x0040a160` |
| 2 / 3 | beginning / end of a month | `0x0040a590` |
| 4 / 5 | beginning / end of a week | `0x0040a910` |
| 6 | track or station placed | `0x0040ef10`, `0x00427e20`, `0x004a3db0` |
| 7 | company started | `0x004073a0`, `0x0047d080`, `0x0047d320`, `0x0047d440` |
| 8 | scenario started | `0x00443a50` |
| 9 | status page drawn | `0x004e51f0` |
| 10 | after a choice | `0x00432f40` itself |

On the last day of a year the order is 5, 3, 1, **the date advances**, 0, 2, 4.
An end-of-period event therefore reads the old date and a beginning-of-period
event the new one.

**Targets of an effect list.** 0 what the conditions were tested against, 1 the
whole game, 2 all companies, 3 human companies, 4 computer companies, 5
territories, 6 all players, 7 human players, 8 computer players. The answer
picked in a choice selects the list; every other event uses the first.

## The lists after the collection

After the collection's end tag `0x4e9a`, for each active slot in slot order:

- a version, `0x526f` in 1,167 events and `0x526e` in two (the fields are the
  same; the older one's texts carry variable names in place of numbers), and
  the number of conditions;
- the conditions; the tag `0x4eb8`;
- four times a count and that many effects; the tag `0x4eb9`.

The section ends with the tag `0x4e9b`. `0x32e6` follows in every map.

| Condition, 22 bytes | |
|---|---|
| `i32` | kind; −1 always true, −2 never |
| `u8` | 0 `=`, 1 `≠`, 2 `>`, 3 `<`, 4 `≥`, 5 `≤`, 6 highest, 7 lowest among all objects of the class |
| `i32` | nonzero: the next word is an effect kind, and its current value on the object tested is the operand; 0 in every map |
| `i32` | operand |
| `u8` | join: 0 and, 1 or, 2 start again |
| `i32`, `i32` | the two places of a connection |
| 100 bytes | cargo name, only for kinds 131 to 862 |

| Effect, 45 bytes | |
|---|---|
| `i32` | kind |
| `i32` | value |
| `u8` | 1 flag, 2 add, 4 set, 8 build |
| `i32`, `i32` | years and months after which it is undone; −1, −1 when it stays |
| 4 × `u32` | building count (low byte), x, y, radius (low half-words); leftovers in other kinds |
| 12 bytes | not read by any function here; nonzero in 2 effects |
| 100 bytes | name of the cargo, locomotive or building, for the kinds that have one |

The kinds that name something store the name because the number depends on the
installation: on loading, the name is looked up and the number replaced.

**Order.** The collection's level 2 is a linked list of slots, the order of the
event editor's list, and `0x00432f40` walks it. Each level is a triple
(present, first, last) followed **at once**, when present, by its table of
(unused, previous, next) per slot. The list visits each active slot exactly
once in all 43 maps. (Until #369 `sparse.rs` took the tables to follow all four
triples. The total length is the same, so its records were right.)

## How an event is evaluated

Read from `0x004323a0`:

1. Nothing happens if the event is done, has another trigger, has no condition,
   or is for the other kind of game. Once the game has an outcome, only status
   lines (and undo events, and some multiplayer cases) are still evaluated.
2. The class masks of all conditions are joined. The event is tested for every
   combination of the territories, companies and players the masks call for,
   within the record's filters. The kinds 128 to 130 do nothing but call for a
   class.
3. **A compound condition is a flat list.** The conditions are folded left to
   right, with no precedence and no nesting; the first one's join is not used.
4. For a yes-or-no kind the stored comparison is ignored: the value must equal
   the operand.
5. When the result holds, the text is shown and the first or chosen effect list
   applied (a choice is asked before its effects, other texts are shown after
   them). A one-time event is then done, for all combinations.

The medals and the loss (effect kinds 4 to 7) set the outcome only while there
is none, so within one trigger the earlier event in the list wins. In a single
player game the effect does not look at which company met the conditions.

## How a connection is tested

`0x004815d0`, for the kinds 75 to 78, 863 and 864. It collects the stations
whose area of effect covers the first city's cell (or that lie in the first
territory), and the same for the second place. For a company kind, only that
company's stations count. Only small, medium and large stations count, not
service towers or maintenance sheds (in current game versions). The connection
holds when the route finder `0x004a6630` finds a way **over the track** between
a station of the first set and a different one of the second.

**No train, route or delivery is needed.** Kinds 863 and 864 take their two
cities from the two places, which are slots of the city collection.

## The medal rules of the three scenarios

All conditions are joined by "and". The cities are the slots' own labels.

### *Go West!* (starts 1840)

| Outcome | When | Conditions |
|---|---|---|
| Gold | end of month | company connects Boston and Buffalo; current year ≤ **1855** |
| Silver | end of month | the same; current year ≤ **1860** |
| Bronze | end of month | the same; current year ≤ **1865** |
| Loss | beginning of month | current year ≥ **1866** |

**The deadline excludes 1866.** The bronze is last tested on the last day of
December 1865, before the date advances, and the loss fires when January 1866
begins. In the same way gold ends with 1855 and silver with 1860. The two
"out of reach" messages agree: they come at the beginning of 1856 and 1861.

This contradicts [m10-objective-v1.md](m10-objective-v1.md), which declares the
medal years inclusive (1856, 1861, 1866) and asks for a train that runs between
the cities.

The filters are "all companies", so by the code any company's connection wins.
Whether a rival can exist here was not looked at.

### *Germantown* (starts 1850)

| Outcome | When | Conditions |
|---|---|---|
| Gold | end of year | years elapsed ≤ 30; company connects St. Louis and Cleveland; book value ≥ $40,000,000; industry profit to date ≥ $10,000,000; companies in the game = 1 |
| Silver | end of year | years elapsed ≥ 30; book value ≥ $25,000,000; company connects them; industry profit to date ≥ $5,000,000 |
| Bronze | end of year | the cities are connected, **by anyone**; years elapsed = 30; book value ≥ $10,000,000 |
| Loss | beginning of year | years elapsed > 30 |

"Years elapsed" is the current year minus the start year, so silver and bronze
are decided once, at the end of 1880. Gold can come at the end of any year.

### *Texas Tea* (starts 1888)

| Outcome | When | Conditions |
|---|---|---|
| Gold | end of week | company cash ≥ $15,000,000; oil hauled to date ≥ 50 loads; coffee hauled from Mexico to date ≥ 30 loads; player's net worth ≥ $15,000,000 |
| Silver | end of year | the same cash, oil and coffee; years elapsed ≥ 30 |
| Bronze | end of year | the same cash and oil; years elapsed ≥ 30 |
| Loss | beginning of year | years elapsed ≥ 31 |

Bronze and silver are decided at the end of 1918. Gold has no date of its own;
the loss at the beginning of 1919 ends it. The tests are against the human
company, and Mexico is the record's territory (id 2).

**The coffee is counted by origin only.** The kind is 558 + cargo, all loads
from the territory by any company. The briefing's destination is not tested.
The status line shows another number, the player's company's own loads (kind
802 + cargo).

## Survey of the condition kinds

The cargo kinds come in groups of 61 numbers; a group is listed by its first.
All kinds used by the maps are named. The names are this project's.

| Kind | Measure | Conditions | Scenarios |
|---:|---|---:|---:|
| -1 | `Always` | 119 | 43 |
| 2 | `Companies` | 4 | 4 |
| 3 | `PlayerControlsAnyCompany` | 11 | 9 |
| 5 | `YearsElapsed` | 129 | 29 |
| 6 | `StartYear` | 5 | 3 |
| 7 | `CurrentYear` | 156 | 26 |
| 8 | `CurrentMonth` | 41 | 7 |
| 9 | `Loads(Game, YearToDate)` | 1 | 1 |
| 13 | `EconomyState` | 1 | 1 |
| 14 | `CompanyCash` | 25 | 11 |
| 15 | `CompanyDebt` | 3 | 2 |
| 17 | `CompanyBookValue` | 32 | 12 |
| 18 | `CompanyRevenue(YearToDate)` | 1 | 1 |
| 19 | `CompanyRevenue(LifeToDate)` | 2 | 1 |
| 21 | `CompanyProfit(LifeToDate)` | 7 | 2 |
| 22 | `Loads(Company, YearToDate)` | 1 | 1 |
| 23 | `Loads(Company, LifeToDate)` | 15 | 5 |
| 24 | `CompanyTrackMiles` | 9 | 2 |
| 26 | `PlayerNetWorth` | 27 | 12 |
| 27 | `Variable(Game, 1)` | 85 | 19 |
| 28 | `Variable(Game, 2)` | 44 | 8 |
| 29 | `Variable(Game, 3)` | 9 | 4 |
| 30 | `Variable(Game, 4)` | 31 | 5 |
| 31 | `Variable(Company, 1)` | 85 | 24 |
| 32 | `Variable(Company, 2)` | 39 | 18 |
| 33 | `Variable(Company, 3)` | 40 | 14 |
| 34 | `Variable(Company, 4)` | 37 | 14 |
| 35 | `Variable(Player, 1)` | 61 | 10 |
| 36 | `Variable(Player, 2)` | 4 | 2 |
| 37 | `Variable(Player, 3)` | 4 | 3 |
| 38 | `Variable(Player, 4)` | 3 | 2 |
| 39 | `Variable(Territory, 1)` | 74 | 1 |
| 40 | `Variable(Territory, 2)` | 2 | 1 |
| 42 | `Variable(Territory, 4)` | 35 | 1 |
| 43 | `Random(100)` | 20 | 8 |
| 44 | `Random(10000)` | 4 | 2 |
| 45 | `CompanyId` | 19 | 5 |
| 46 | `PlayerId` | 11 | 3 |
| 47 | `TerritoryId` | 4 | 1 |
| 48 | `CompanyExists` | 5 | 1 |
| 51 | `CompanyIndustryProfit(YearToDate)` | 1 | 1 |
| 52 | `CompanyIndustryProfit(LifeToDate)` | 28 | 14 |
| 54 | `CompanySpeed(All, LifeToDate)` | 3 | 2 |
| 56 | `CompanySpeed(Express, LifeToDate)` | 6 | 3 |
| 57 | `CompanySpeed(Freight, YearToDate)` | 1 | 1 |
| 58 | `CompanySpeed(Freight, LifeToDate)` | 5 | 2 |
| 60 | `CurrentYearMonth` | 196 | 29 |
| 62 | `Loads(ToTerritory, LifeToDate)` | 2 | 1 |
| 66 | `Loads(ToTerritoryByCompany, YearToDate)` | 2 | 1 |
| 70 | `TerritoryRevenue(ToTerritoryByCompany, YearToDate)` | 2 | 1 |
| 74 | `CompanyHasAccess` | 21 | 2 |
| 75 | `TerritoryToTerritory { by_company: false }` | 3 | 3 |
| 76 | `TerritoryToCity { by_company: false }` | 3 | 1 |
| 77 | `TerritoryToTerritory { by_company: true }` | 6 | 4 |
| 78 | `TerritoryToCity { by_company: true }` | 18 | 7 |
| 122 | `StationsVisited` | 15 | 1 |
| 127 | `PlayerControlsThisCompany` | 7 | 3 |
| 128 | `ForceCompanies` | 101 | 28 |
| 129 | `ForcePlayers` | 33 | 14 |
| 130 | `ForceTerritories` | 57 | 16 |
| 192 | `CargoLoads(Game, LifeToDate)` | 5 | 2 |
| 253 | `CargoLoads(Company, YearToDate)` | 9 | 5 |
| 314 | `CargoLoads(Company, LifeToDate)` | 24 | 8 |
| 375 | `CargoLoads(ToTerritory, YearToDate)` | 2 | 1 |
| 436 | `CargoLoads(ToTerritory, LifeToDate)` | 9 | 3 |
| 497 | `CargoLoads(FromTerritory, YearToDate)` | 1 | 1 |
| 558 | `CargoLoads(FromTerritory, LifeToDate)` | 3 | 2 |
| 619 | `CargoLoads(ToTerritoryByCompany, YearToDate)` | 16 | 1 |
| 680 | `CargoLoads(ToTerritoryByCompany, LifeToDate)` | 24 | 6 |
| 741 | `CargoLoads(FromTerritoryByCompany, YearToDate)` | 3 | 2 |
| 802 | `CargoLoads(FromTerritoryByCompany, LifeToDate)` | 6 | 2 |
| 863 | `CityToCity { by_company: false }` | 41 | 7 |
| 864 | `CityToCity { by_company: true }` | 138 | 25 |
| 866 | `CompanyCitiesConnected` | 19 | 4 |
| 867 | `CompanyTerritoriesConnected` | 5 | 1 |
| 870 | `CompanyElectricity(YearToDate)` | 6 | 1 |
| 871 | `CompanyElectricity(LifeToDate)` | 7 | 1 |
| 872 | `SeededArea` | 3 | 1 |

The kinds each scenario uses:

| Scenario | Events | Conditions | Kinds |
|---|---:|---:|---|
| Alternate USA | 144 | 264 | -1, 6, 7, 8, 27, 28, 30, 34, 39, 40, 42, 43, 47, 70, 74, 128, 130, 375, 619, 741 |
| Argentina Opens Up | 14 | 25 | -1, 7, 31, 32, 43, 52, 75, 128, 130, 192, 314 |
| Britain | 20 | 45 | -1, 2, 3, 7, 27, 28, 31, 43, 54, 60, 128, 129, 864 |
| British Isles | 39 | 55 | -1, 7, 13, 14, 19, 23, 26, 45, 46, 60, 129, 130, 741, 802, 863 |
| California Island | 21 | 41 | -1, 3, 5, 26, 27, 31, 43, 77, 78, 128, 130, 864, 866 |
| Central Pacific | 18 | 32 | -1, 2, 5, 7, 17, 27, 28, 34, 60, 128, 192, 253, 864 |
| Chicago to New York | 34 | 58 | -1, 5, 7, 31, 32, 33, 34, 35, 36, 45, 52, 60, 128, 129, 130, 253, 314, 864 |
| Coast to Coast | 67 | 124 | -1, 5, 7, 8, 17, 21, 23, 27, 30, 31, 32, 33, 34, 35, 52, 54, 60, 77, 127, 128, 129, 130, 864, 866 |
| Crossing the Alps | 11 | 24 | -1, 7, 31, 32, 33, 34, 60, 436, 864 |
| Dutchlantis | 15 | 29 | -1, 3, 5, 7, 33, 76, 78, 128, 129, 130, 497, 680 |
| East Coast, USA | 16 | 29 | -1, 5, 17, 23, 45, 48, 52 |
| East of Mississippi | 24 | 40 | -1, 3, 5, 7, 17, 23, 26, 35, 37, 38, 58, 60, 128 |
| Eastern Canada | 22 | 34 | -1, 7, 60, 863, 864 |
| Eastern China | 32 | 46 | -1, 5, 7, 15, 17, 31, 32, 34, 60, 128, 130, 680, 802, 864 |
| France | 39 | 82 | -1, 5, 8, 31, 32, 35, 37, 52, 60, 128, 129, 253, 864, 870, 871 |
| Germantown | 14 | 24 | -1, 2, 3, 5, 6, 17, 52, 60, 128, 863, 864 |
| Germany | 39 | 77 | -1, 5, 24, 27, 33, 34, 52, 57, 58, 60, 66, 128, 129, 130, 866 |
| Go West! | 17 | 24 | -1, 5, 7, 14, 27, 60, 128, 864 |
| Greenland Growing | 36 | 54 | -1, 31, 60, 122, 128, 872 |
| Ireland | 10 | 17 | -1, 7, 52, 60, 314 |
| Italy | 22 | 41 | -1, 3, 5, 14, 17, 30, 31, 32, 33, 34, 43, 60, 128, 864 |
| Japan Trembles | 31 | 59 | -1, 5, 7, 27, 28, 30, 31, 32, 33, 34, 35, 43, 45, 60, 78, 128, 130, 680, 864 |
| Louisiana | 14 | 22 | -1, 7, 14, 60, 314, 864, 866 |
| Mexico | 18 | 28 | -1, 7, 27, 52, 60, 75, 128, 129, 863, 864 |
| Mississippi Valley | 25 | 37 | -1, 5, 8, 9, 14, 26, 31, 32, 33, 60, 864 |
| New Beginnings | 34 | 62 | -1, 5, 8, 14, 15, 23, 26, 27, 28, 35, 36, 37, 38, 56, 60, 128, 129, 130, 864 |
| Orient Express | 33 | 43 | -1, 3, 5, 7, 26, 29, 31, 32, 33, 34, 35, 56, 60, 78, 128, 436, 864 |
| Pacific Coastal | 14 | 25 | -1, 5, 27, 28, 29, 30, 128, 680, 863 |
| Pacific NW | 16 | 23 | -1, 7, 35, 60, 130, 436, 558 |
| Poland | 11 | 20 | -1, 3, 5, 14, 18, 21, 26, 27, 52, 128, 864 |
| Rhodes Unfinished | 28 | 41 | -1, 2, 5, 7, 17, 31, 32, 34, 60, 78, 130, 863, 864 |
| Russia | 27 | 46 | -1, 5, 7, 17, 31, 32, 33, 35, 44, 52, 60, 129, 253, 314, 864 |
| South East Australia | 15 | 32 | -1, 5, 17, 26, 27, 31, 32, 34, 43, 60, 128, 314 |
| South East USA | 23 | 40 | -1, 5, 7, 8, 24, 27, 28, 31, 32, 33, 51, 127, 128, 129, 314, 680, 864 |
| Southern Pacific | 60 | 80 | -1, 7, 14, 17, 27, 29, 31, 43, 60, 863, 864 |
| Spanish Mainline | 48 | 94 | -1, 5, 7, 14, 27, 28, 31, 52, 60, 128, 129, 864 |
| State of Germany | 29 | 56 | -1, 5, 26, 27, 29, 31, 32, 33, 45, 46, 52, 77, 253, 867 |
| Tex-Mex | 16 | 32 | -1, 5, 6, 26, 27, 31, 32, 33, 34, 56, 78, 864 |
| Texas Tea | 32 | 58 | -1, 5, 7, 8, 14, 26, 31, 44, 74, 75, 77, 78, 128, 130, 314, 558 |
| Third Republic | 15 | 27 | -1, 3, 5, 7, 14, 17, 22, 26, 31, 32, 52, 60, 127, 128, 129, 130 |
| War Effort | 24 | 44 | -1, 5, 27, 31, 32, 33, 34, 35, 46, 62, 128, 129, 130, 680 |
| Tutorial_1 | 1 | 1 | -1 |
| Tutorial_2 | 1 | 1 | -1 |

Of the 1,487 effects, 136 give a medal and 48 the loss. One effect has no
meaning here: kind 29, once. Its label (4310) is not in the installed
`RT3.lng`, and the code only fetches two texts for it. The reader returns it as
`Action::Unknown(29)`.

## Map corrections in the executable

`0x00442c30` changes named maps after loading, most of them only when the
loader's flag at `+0x66de` is set: byte `0x28` of the file, which marks the 16 campaign maps ([campaign-flag-v1.md](campaign-flag-v1.md),
[#529](https://github.com/diegoami/rt3engine/issues/529)). It finds the events by
name. For the three scenarios it alters two *Germantown* events that are not
medals and three number pairs outside the events of *Go West!*. Elsewhere it does change medal
events: *Dutchlantis* (the gold's trigger becomes the end of a week) and *New
Beginnings* (all three medals become human players only). The reader returns
what the file says and applies none of this.

## Open

- **Play.** No recorded original game confirms a medal date or a connection
  without a train.
- Part loads. A load is credited when its train arrives, by the train's previous
  stop and the arrival station, so a load carried on from an intermediate stop
  counts again from there
  ([company-finance-v1.md](company-finance-v1.md#territory-accounts)).
- What puts a station into the state the connection test asks for (`+0x3d4`
  equal to 1).
- The player-count and difficulty values.
- Effect kind 29; the 12 unread bytes of an effect.

The economy's states, the scales of the modifiers and the values in texts were read for #397:
[scenario-effects-v1.md](scenario-effects-v1.md).

## Checks

`crates/rt3-kit/src/events/scenario_tests.rs`: a synthetic section with every
field and with unknown kinds, truncation and framing, the fold and the
comparisons; and, with `RT3_HOME`, the counts above with exact accounting, the
rules of the three scenarios, and the classes of all 872 condition kinds
against the table in `RT3.exe`. The install-backed checks skip themselves
without `RT3_HOME`.

## Reproduce

```sh
cargo test -p rt3-kit events
cargo run --release -p rt3-kit --example scenario_events -- \
  --survey "$RT3_HOME"/maps/*.gmp "$RT3_HOME"/Data/Tutorial/*.gmp
cargo run --release -p rt3-kit --example scenario_events -- "$RT3_HOME/maps/Go West!.gmp"
```

The second form prints event names, which are original content: do not commit
its output.

# What the original corrects of its own maps (v1)

For [#604](https://github.com/diegoami/rt3engine/issues/604) and the part of [#529](https://github.com/diegoami/rt3engine/issues/529) that needs no decision, 2026-12-26. Read in vanilla 1.05 (image base `0x00400000`); the program of the community patch 1.06 has the same bytes there, and the six maps are the same files in both. **Read, not run**, but for *Chicago to New York*, which is held against a start save.

As a map is opened (called at `0x00444b50`), `0x00442c30` goes through a list of maps by name. Each correction asks whether the map still holds what it is to change, and does nothing where it does not.

## Whom a medal goes to (#604)

- **In a game of one person the verdict is the person's, whoever it was tested for.** The effects bronze, silver, gold and *lose* write the game's one result (`+0x4a73`, `0x00431c59`) and do not look at the subject. In a game of several persons they do, and the others lose (`0x00431b91`).
- **All companies and all players include the computers'** (`0x00432682`). The engine does both as the original.
- **So a rival can win a medal for the person where the map tests everybody.** As shipped, these maps test every company for one: *Central Pacific*, *Chicago to New York*, *Coast to Coast*, *Crossing the Alps*, *Dutchlantis*, *East Coast, USA*, *East of Mississippi*, *Germantown*, *Germany*, *Go West!*, *Mexico* (bronze), *Russia* and *War Effort*. Whether one ever does was not tried.
- ***New Beginnings* tested the player's worth for every player**, and the original corrects just that. The engine did not, and gave gold for a rival's $25 million.
- **By the subject** go the effects whose list is for *tested*: cash, rights, credit, variables and the standing sums, for the company first, then the player, the territory, the game ([scenario-effects-v1.md](scenario-effects-v1.md#how-the-original-applies-them)). Verdicts, the economy's state and new buildings do not ask for it.

## The corrections the engine has

A new game judged by the map's own rules has them since `rules` 11 (`rt3_kit::corrections`). One begun before keeps its map as it was: `tools/fixtures/session-rules-10`.

| Map | Where | What |
|---|---|---|
| *New Beginnings* | `0x0044388c` | gold, silver and bronze (events 1 to 3) are tested for the person, not for all players |
| *Germany* | `0x00442c30` | event 7, a neighbour opened, is tested for the person's company, not for all |
| *Germantown* | `0x0044362e` | the second answer of event 10 pays $170,000, as its text says, not $180,000 |
| *South East Australia* | `0x004437ff` | event 8 sets the company's variable 1 to 3, not 2 |
| *Chicago to New York* | `0x00443005` | Louisville moves from 214.7 to 197.0, and all towns have their coarse cells counted out anew (`0x00421730`) |
| *France* | `0x00443190` | territory 5 becomes territory 1 in 98 rows of cells along a border |

*Germany*, *South East Australia*, *Chicago to New York* and *France* only where the map is not marked as one of a campaign (its byte `0x28`); none of the four is.

**Held against the original:** on *Chicago to New York* the place of every town and the owner of every coarse cell are those of a new game's save, and so are the 1,071 buildings that are drawn ([new-game-openings-v1.md](new-game-openings-v1.md#how-it-was-tested)). The other five are tested against the shipped files alone: what is to change is there, it changes, and nothing else does.

## Not taken

- **Those of campaign maps** (*Go West!*, *Orient Express*, *Dutchlantis*, *Britain*, *State of Germany*, *Central Pacific*, *Labor* in *Germantown*) wait for the owner's decision in #529.
- ***Tex-Mex*:** a text of the game of several persons.
- **The price of a post office**, $40,000 for $25,000: nobody can buy one in the engine.
- ***Chicago to New York* moves something else too**, number 10 of another list than the towns' (`0x006ada80`), from 203, 194 to 185, 198. What it is was not looked into.
- **The height of Louisville's marker** follows the ground in the original's save. The engine leaves it; nothing is reckoned by it.

## A fault that the original does not correct

2026-12-28. ***Alternate USA* cannot be lost, nor won in silver or bronze, in the original either.** Its briefing promises a verdict *"at the end of 1950"*. Its gold (event 1) asks for the **current** year from 1950 on. Silver, bronze and the loss (events 90 to 92) ask for the **start** year from 1950 and 1951 on (kind 6), and the map starts in 1905.

- **Read:** kind 6 is the *Game Start Year* (`RT3.lng` 2220), and the program answers it with the year the game began (`0x0042e8f3`, word `+0x5`); the current year is kind 7 (`0x0042e904`, word `+0xd`). *Germantown* and *Tex-Mex* ask for the start year where they mean it.
- The program knows the map's name only from a list of the expansion's maps, and changes nothing in it.
- **So the map has one end: gold,** at the end of 1950 or of any later year, with *Excellent* relations with all nine countries. The engine does the same. It is no fault of ours that a game of it goes on for a century without a result.
- **Its status page** has a line for each country and no sum of money or loads: *New England: NEUTRAL*, and so for all nine on the first day (seen). The words stand for a number of the territory: *Excellent* from 10, *Good* from 3, *Neutral* from -2, *Strained* from -9.

## Do it again

```sh
cargo test --release -p rt3ctl --test named_maps
```

with `RT3_HOME`, and `RT3_RIVALS_RUNS` for the save.

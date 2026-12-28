# From what the original draws a new game's towns (v1)

For [#616](https://github.com/diegoami/rt3engine/issues/616), 2026-12-26: why new games of the original open on nearly the same towns, and how many openings there can be.
Read in vanilla 1.05 (image base `0x00400000`), watched in the running program by reading two words of its memory, and held against the saves at hand. New games of the engine draw their towns by these rules since [the opening's version 1](#in-the-engine). Saves are private.

## In short

**An opening is one number from 100 to 5,000**, and the number comes from how many draws a second generator has made since the program began, always from the same state. So there are at most 4,901 openings of a map by chance. Our scripted games reach the map after 7 or 8 such draws and have therefore only ever had two: **1620 and 314**. Older saves have five other numbers, most likely of games begun by hand.
From the number alone the sizes of all towns follow exactly: 44 of 44 and 69 of 69.

**And so do the buildings.** A copy of the rules gives twelve of fourteen start saves whole: every building in the same order, of the same kind and at the same place. Three of the twelve are of maps that were kept back until the rules were done; a fourth that was kept back needed a correction of the map first. The other two part at a building that is named [below](#where-it-parts).

## The number

| | Where | Level |
|---|---|---|
| The game's own generator: `s = s × 0x41c64e6d + (its upper 16 bits, signed) + 0x3039`; a draw from `lo` to `hi` is `lo + (s & 0x7fffffff) mod (hi − lo + 1)` | `0x00518be0`, state `0x0062431c` | read, corroborated by the draws below |
| **A second one**: `t = t × 0x19660d + 0x3c6ef35f`; a draw is `lo + (t & 0x7fff) mod (hi − lo + 1)` | `0x00518d70`, state `0x00624324` | read, observed |
| The second is set to **7** as the program begins | `0x00518d5a` | read, observed |
| **As a new game opens, the first is set to a draw from 100 to 5,000 of the second** | `0x004380c1` | read, observed 4 of 4 |

The numbers after so many draws from 7: 1199, 3051, 2033, 581, 3277, 3796, **1620**, **314**, 2162, 4750, 1817, 3479, 4513, 3575, 4311, 1511, 3967, 2976, 4491, 122 …

**Observed.** Four new games of *British Isles* by the script, two of them with 7 seconds more at each menu. Both states were read some 300,000 times a second and nothing was written. The second had made 5 draws by the main menu each time and 7 or 8 as the map opened, and the first was then set to just the number it gave:

| Run | Draws | Number | Buildings | The same as |
|---|---:|---:|---:|---|
| quick, twice | 8 | 314 | 513 | n1, n3, n5 of #616, all 513 |
| slow, twice | 7 | 1620 | 520 | n2, n4 of #616, all 520 |

An earlier quick run, whose watch failed, had the 520. So it is not the seconds as such: what steps the second generator on the way through the menu was **not read**.

## What is drawn, in order

1. **The size of each town that is no region**, one draw each, in the order of their list (`0x00438127`). `v = 22`, × 0.15 for a size over 450, × 0.35 over 400, × 0.65 over 300, × 0.8 over 200, × 1.3 under 50, at least 3; cut to a whole number; the size becomes `size × (100 + g) / 100` with `g` drawn from −v to v.
2. **The buildings, town by town and region by region** in the same list (`0x00421c20` with a whole year, then `0x004235c0`): industries, municipal ones, houses. How each is drawn and placed is in [town-change-v1.md](town-change-v1.md#the-month-static) and [freight-model-v1.md](freight-model-v1.md#where-the-buildings-come-from). `0x00422ee0` in part puts the first generator at 0xa7 and back again after.
3. **Three years alone** (`0x00437b20`), the first generator set anew each day as in [clock-and-order-v1.md](clock-and-order-v1.md).

**Step 1 is corroborated.** Of all 4,901 numbers exactly one gives the sizes of all towns in a start save, and the next best gives 6:

| Start saves | Number | Draws since 7 |
|---|---:|---:|
| *Germantown*: g1, g2, one more, and h1 of 1.06 | 314 | 8 |
| *Coast to Coast*, *Louisiana*, *Eastern China*, *Third Republic*; n1, n3, n5 | 314 | 8 |
| *France*, *Mississippi Valley*, *Coast to Coast*; n2, n4 and the control save | 1620 | 7 |
| Older saves of *British Isles*, three kinds | 966, 549, 4382 | 23, 24, 26 |
| *East Coast, USA* | 207 | 58 |
| One more of *British Isles* | 3156 | more than 100 |

The names of maps that share their towns are not told apart by this (*Alternate USA* reads as *Coast to Coast*). That the last five were longer in the menu, begun by hand, is inferred; how they were begun was not looked up.

`g2` has the same 999 buildings as `g1`: the answer to #616's open line. 1.06 begins from the same numbers, and its other rules make the 168 buildings that `h1` does not share.

## Two games of one number

- **The buildings are the same, all of them.** So are the draws of the three years, day for day, up to 12 June 1827 in one pair and 6 December 1827 in the other. On the next day compared one takes more draws than the other, and no day after it is shared. So towns' sums, stocks and prices differ as the game opens.
- **What parts them is not known.** It is neither generator: both had made the same draws until then, the second to the end.
- **The control save has the number 1620 and shares only 472 of its 530 buildings** with the others of that number. Its settings are the same, but its density is 0.93833 with other last bits. So it was reckoned with another rounding, on another machine or in another way, and I infer that a chance on the edge fell otherwise and moved all draws after it.

## The buildings

Read in `0x004235c0`, `0x00422ee0`, `0x00419860` and `0x004159e0`, and made whole by comparing with saves. What follows was not known, or was told otherwise, in our notes:

- **The map keeps streets of its own**: one bit for each quarter of a terrain cell, between the tags `0x2ee4` and `0x2ee5`. They count together with the cross of each town (`0x0041fb00`). **No building of an opening stands on either**, in a town or a region. A second block, `0x2ef4` to `0x2ef5`, has the ground taken by what stands on the map; it is empty where nothing does.
- **The ground under a building** is that of its type, 3 by 3 samples to a sixteenth of a cell, turned by whole degrees and cut to quarters. The original swaps the two pairs of rows in each block of four rows, so a building takes slightly other ground than its picture.
- **What the ground must be** is by the sample: 1 dry, free and no street; 2 water and free; 3 free; 4 nothing.
- **Level.** In a region every corner under a building may be 40 from the mean of those made even before, or else from the first corner; in a town only those made even count, within 4 of their mean. **No limit of steepness holds at the opening**: buildings stand on ground that differs by up to 392.
- **The ground is made even** after each building, and the next one meets the new heights.
- **A farm with a crop** draws one of twelve shapes of field, 8 by 8 cells, and takes the first that fits if that one does not. Its ground may differ by 150. Other buildings of a town keep off the fields.
- **Tries.** 15 looks at a kind; the thirteenth draws its model from a state of its own, `0xa7`. 35 places for each, 700 at a shore. In a region up to 120 coarse cells are drawn for one place, and then the building is given up.
- **The turn** is a draw of four, a quarter more with each try, and free from the 26th on.

### How it was tested

The rules were made from start saves of nine maps: *British Isles*, *Germantown*, *France*, *Louisiana*, *Mississippi Valley*, *Third Republic*, *Coast to Coast*, *Alternate USA* and *East Coast, USA*. **All of these were used in making them**, so their agreement shows only that the rules are whole. Then the program was frozen, its predictions for the other maps were written down with their hashes, and four new games were begun in the original: *Chicago to New York* by name, the others by their place in the list of maps. Expected was agreement in full on maps without standing track.

| Kept back | Number | Buildings | Equal |
|---|---:|---:|---|
| *Germany* | 314 | 1,830 | all |
| *Mexico* | 1620 | 1,589 | all |
| *Tex-Mex* | 314 | 894 | all |
| *Chicago to New York* | 1620 | 1,075 | **parts at the 14th** |

**Three of four held, and the expectation failed on the fourth.** The maps used:

| Used | Number | Buildings | Equal before the first that is not |
|---|---:|---:|---|
| *Germantown* | 314 | 999 | all |
| *British Isles* | 1620 | 520 | all |
| *France* | 1620 | 991 | all |
| *Louisiana* | 314 | 674 | all |
| *Mississippi Valley* | 1620 | 1,222 | all |
| *Coast to Coast* | 1620 | 2,763 | all |
| *Alternate USA* | 314, 1620 | 2,494, 2,810 | all, all |
| *British Isles* | 314 | 513 | 105 |
| *East Coast, USA* | 207 | 403 | 177, of them 8 that stand on the map |

*Third Republic* (314) agreed whole in the prototype, 1,014 of 1,014, and is not in the engine's test. So did *Germantown* of 1.06 (314), 989 of 989.

### Where it parts

- ***Chicago to New York*: the program corrects this map as it opens it** (`0x00443005`): it moves Louisville from 214.7 to 197.0, and with it 51 coarse cells change hands. With that put in by hand, and the cells taken from the save, all 1,071 buildings the rules draw agree; the original has four Barracks after them, whose origin was not looked into. This is a repair after the fact and no test. **The engine has the correction since `rules` 11** ([named-maps-v1.md](named-maps-v1.md)), and the 1,071 agree from the map's own file.
- ***British Isles* from 314**: the original puts a port down where one quarter of its dry part would lie in the water by our rule. **Explained since,** [below](#the-second-version-ports).
- ***East Coast, USA***: the one map tried with track and stations on it. **Explained in part,** [below](#the-second-version-ports).

## The second version: ports

2026-12-28. A comparison of money in *Italy* led here: of three starts of the original one had other towns than ours. **All that parted did so at a port,** for two things that the first version did not have. Both were read in the program.

- **How the ground is asked** (`0x00419b6e` to `0x00419f8b`). The original goes through the parts of a building in four passes: first those that ask nothing, then land, water, and free ground. It marks quarters of a cell, each once in a pass. A quarter that a part touches which asks nothing is not looked at again, and one with land in it is asked for land in the later passes too. **Behind a part that marks a new quarter the next one is passed over.** So a port can stand where a single part of its land would be in the water.
- **A port needs both** (`0x0041a740`): of the eight coarse cells around its own one at least is water and one at least is not.

**The test.** The first was found by two starts, and then 38 fresh ones of seven maps came that had no part in it. For 26 of them the number is known, by the sizes of all towns:

| Fresh starts | Whole by version 1 | With the first rule | With both |
|---|---:|---:|---:|
| *Italy*, 20 | 14 | 16 | 20 |
| *Germany*, 3 | 0 | 1 | 3 |
| *South East USA*, 3 | 2 | 3 | 3 |

The second rule was looked for because six of them still parted, so these are no test of it. The starts at hand before stay whole, 11 of 11, and *British Isles* from 314 is whole now, 513 of 513.

**Three more things came from what stands on a map before it opens.** *Pacific Coastal*, begun in the original for this, had parted at the 471st of 677 buildings, and *East Coast, USA* at the 178th of 403.

- **A turn can be negative.** One warehouse stands turned by −334 degrees. The original adds whole circles till the turn is none less than nothing (`0x004199d0`), which is 26 degrees; ours dropped the sign. *Pacific Coastal* is whole with it, 677 of 677.
- **Nothing is built near a bridge, a tunnel, an overpass or a ramp** (`0x004166dd`, `0x00494240`): one cell before the ground of a building and one after, by the cell in which the middle of a piece lies.
- **The ground is made even by the buildings alone** (`0x00414d44`), not by track that stands.

*East Coast, USA* now parts at the 320th building, and 395 of its 403 stand where the original's do; they were 192.

**The towns of a campaign map vary less** (`0x0043814f`). Sixteen of the 41 maps bear the campaign's mark, byte `0x28` of the file: *Argentina Opens Up*, *Britain*, *California Island*, *Central Pacific*, *Crossing the Alps*, *Dutchlantis*, *Germantown*, *Go West!*, *Greenland Growing*, *Japan Trembles*, *Orient Express*, *Rhodes Unfinished*, *State of Germany*, *Texas Tea*, *Third Republic* and *War Effort*. There the size of a town is drawn within 9.9 % of the map's instead of 22, with the same factors for large and small ones and 3 % at the least. The starts of *Germantown* above had the mark cleared to be begun as single scenarios, so they did not show it.

Twelve scripted starts of four such maps had fitted no number before; **with this all twelve are whole.** So are four of seven campaigns that were begun by hand, with the number 1620 each time but in the second game of a session. The other three part at the 3rd, the 29th and the 126th building, where a turn lies so near to a whole degree that the rounding decides. Reckoned in single precision one of them is whole, and another that was whole is not. **Inferred:** the campaign shows its rooms in 3D first, which puts the processor into single precision. It was not followed: such a start is as good as any other.

**In the engine** `opening: 2`, for new games. Kept ones open as they did.

## In the engine

New games have `opening: 1` in their boot since #616, and `opening: 2` since 2026-12-28. The number comes from the game's seed and may be any of the 4,901; `--opening <number>` names one, for tests and measurements, and is kept as `opening_number`. To take 314 or 1620 alone would copy our script and not a player. Games kept before open as they did, by the engine's own draws; so do *Go West!* and imported saves, which draw no towns.

- **Declared:** the ground that the original makes even is so only while the towns are drawn. The engine's map keeps the heights of the file.
- **Sine and cosine** are the engine's own (`crates/engine/src/exact.rs`), so that a game draws the same towns on every platform. In single precision they are those of the machine this was tested on, for every whole degree, each of the 1,001 angles of a farm, and 500,000 more.
- **The three years after** are the engine's own, as before. So stocks and prices at the opening are not the original's.
- The month's buildings (`town-change-v1.md`) are placed as before.

### What it changes for a player

**Towns spread wider.** The engine's own draws had put nearly all of a town within 3 cells of its marker; the original's reach 8, and so do these. Houses of a town, on the mean, within 3, 5 and 8 cells of its marker (16 seeds before and since, one save):

| | Before | Since | The original's save |
|---|---|---|---|
| *Germantown* | 6.0, 6.0, 6.0 | 2.3, 4.6, 5.7 | 2.2, 4.8, 6.0 |
| *Germany* | 9.4, 9.6, 9.6 | 2.7, 6.2, 8.9 | 2.8, 6.4, 8.9 |
| *Eastern Canada* | 13.5, 14.2, 14.2 | 3.0, 7.8, 12.3 | none at hand |

There are about as many buildings as before. **But a station at the marker gets less, and the scripted player, which was tuned on the crowded towns, does worse.** The same 16 seeds on *Normal*, with everything else at `main` of the day:

| | Before | The middle gold | Since | The middle gold |
|---|---|---:|---|---:|
| *Eastern Canada* | 16 gold | 1902 | 7 gold, 5 silver, 1 bronze, 3 lost | 1913 |
| *Britain* | 16 gold | 1842 | 14 gold, 1 silver, 1 lost | 1849 |
| *Central Pacific* | 14 gold, 2 silver | 1873 | 11 gold, 4 silver, 1 lost | 1874 |
| *East Coast, USA* | 16 gold | 1840 | 16 gold | 1849 |

**The spread takes a small station's freight, and a better place does not bring it back; a larger station does.** The size of the buildings in reach, houses and all others together, on *Eastern Canada* over the 16 seeds (`cargo run --release -p rt3ctl --example station_reach -- "$RT3_HOME" "Eastern Canada" Montreal Ottawa`); the best place is the best within the 4 cells in which a station serves its town, whether or not one can stand there:

| | Small: at the marker, at the best place | Medium | Large |
|---|---|---|---|
| *Montreal*, before | 38.5, 38.5 | 38.5, 38.5 | 38.5, 38.8 |
| *Montreal*, since | **7.2, 16.4** | 15.0, 22.6 | 35.7, 36.4 |
| *Ottawa*, before | 27.7, 27.7 | 27.8, 27.8 | 27.8, 28.2 |
| *Ottawa*, since | 16.0, 16.4 | 23.6, 23.7 | 26.0, 26.2 |
| Mean of all towns, before | 19.4, 19.5 | 19.9, 19.9 | 19.9, 20.1 |
| Mean of all towns, since | **9.2, 10.4** | 14.7, 15.9 | **19.2, 19.8** |

Before, a small station at the marker had 97 % of what a large one had, so size meant nothing. Since, it has 48 %, and at the best place 53 %. **A person's stations were all small in the engine**, and so were the scripted player's; the other companies build medium and large ones (`rivals` 7), and the original sells the person all three. So the choice of size was mended first, and it alone gave back the medals ([station-sizes-v1.md](station-sizes-v1.md)): both can build all three now. The plays on record that the launcher shows ([scenario-plays-v1.md](scenario-plays-v1.md)) are of games before this.

**The other companies** have somewhat fewer trains on *Germantown*, and on the towns of the original's own game as many as before. The mean of 32 games (`rivals` 9, bridges 2) after so many months in which the player does nothing, least and most in brackets:

| Months | Original, g1 | Before | Since, any number | Number 314 alone, g1's towns |
|---:|---:|---:|---:|---:|
| 12 | 8 | 8.0 | 8.0 (8 to 9) | 8.0 (8 to 8) |
| 36 | 8 | 8.7 | 8.6 (8 to 12) | 8.3 (8 to 11) |
| 60 | 8 | 10.6 | 9.9 (8 to 14) | 9.6 (8 to 14) |
| 84 | 9 | 15.2 | 13.0 (8 to 24) | 13.6 (8 to 20) |
| 120 | 13 | 23.4 | 20.4 (11 to 48) | **23.5** (11 to 40) |

So the luck of g1's towns does not explain why the original's have 13. That is one game, though, and within what ours do. *Before* is Track A's count, made before bridges 2. On *British Isles* nobody founds a company in ten years, before and since.

```sh
cargo run --release -p rt3ctl --example rivals_spread -- --opening 314 "$RT3_HOME" Germantown 12 36 60 84 120
```

## Declared, and wrong

- **That a map without standing track would agree in full**: *Chicago to New York* does not.
- Guesses made and dropped while the rules were found: cells of rivers as taken ground, a smoothing of towns, a rule about track in regions, which made *East Coast, USA* part at the 15th.
- **That the second generator begins at 15.** That is the word in the file; the program sets it to 7 as it starts. I had missed that.
- **That two saves of one map and version share all buildings or nearly none.** The control save shares most.

## Do it again

`cargo test --release -p rt3ctl --test openings` with `RT3_HOME` and `RT3_RIVALS_RUNS` compares the engine with fourteen saves.

```sh
cargo run --release -p rt3ctl --example opening_number -- "$RT3_HOME/maps/Germantown.gmp" START.gms
```

names the number a save was opened from, and by how much it beats the next. A year's end changes sizes, so it takes saves of a game's first year.

## What it does to the rivals

*Germantown*, the starts 7 to 38 on each of two openings, ten years, 128 companies of others on each; the original's three games of ten years are g1, `r2` (314) and `r1` (1620) of [rivals-building-v1.md](rivals-building-v1.md).

| Opening | Companies with a later line, `opening` 1 | `opening` 2 | Original | Trains of others, the middle, `opening` 1 | `opening` 2 | Original |
|---|---:|---:|---:|---:|---:|---:|
| 314 | 18 | 6 | 2 of 8 | 11 | 10 | 13, 13 |
| 1620 | 3 | 23 | 0 of 4 | 10 | 14 | 14 |
| both | 21 of 256 | 29 of 256 | 2 of 12 | | | |

**A later line has not become rarer; it moved from one opening to the other.** Three games of the original are too few to say which share is right.

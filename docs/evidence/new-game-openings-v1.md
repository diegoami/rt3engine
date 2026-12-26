# From what the original draws a new game's towns (v1)

For [#616](https://github.com/diegoami/rt3engine/issues/616), 2026-12-26: why new games of the original open on nearly the same towns, and how many openings there can be.
Read in vanilla 1.05 (image base `0x00400000`), watched in the running program by reading two words of its memory, and held against the saves at hand. **No rule of the engine is changed.** Saves are private.

## In short

**An opening is one number from 100 to 5,000**, and the number comes from how many draws a second generator has made since the program began, always from the same state. So there are at most 4,901 openings of a map by chance. Our scripted games reach the map after 7 or 8 such draws and have therefore only ever had two: **1620 and 314**. Older saves have five other numbers, most likely of games begun by hand.
From the number alone the sizes of all towns follow exactly: 44 of 44 and 69 of 69.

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

## For the engine

- A version of its own could open on the original's sizes of towns now: the rule is whole and tested.
- For the buildings every draw must be met, also those thrown away, and the chances rounded as the original does. The control save shows how little is enough to part them.
- The number of the game's seed may be any of 4,901. To take 314 or 1620 alone would copy our script and not a player.

## Declared, and wrong

- **That the second generator begins at 15.** That is the word in the file; the program sets it to 7 as it starts. I had missed that.
- **That two saves of one map and version share all buildings or nearly none.** The control save shares most.

## Do it again

```sh
cargo run --release -p rt3ctl --example opening_number -- "$RT3_HOME/maps/Germantown.gmp" START.gms
```

names the number a save was opened from, and by how much it beats the next. A year's end changes sizes, so it takes saves of a game's first year.

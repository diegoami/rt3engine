# The woods of a map: which tree stands where (v1)

2026-12-27 · Track D. `rt3_kit::trees::stands` and `rt3_kit::woods` read them, `raster3d::Grove` draws them, `rt3play` shows them in the 3D view.
Addresses are of 1.05, base `0x00400000`.

**Every tree has the kind, the place and the height it has in the original.** That is no estimate: the tables made here are equal, byte
for byte, to those read from the memory of the running program (a new game of *British Isles* under Wine): 75,264 kinds and 6,144 places. Their digests are pinned in the tests.

## The rule

| Step | Where |
| --- | --- |
| A map has for a cell eight bytes: four bits for its quarters that are bare, the number of trees (up to 6), the wood with its age, and a height for each tree, in steps of its 4 × 4 cells' own over their lowest | `0x00524780`, `0x0056b490` |
| There are 28 woods with their kinds and shares, eight of them crops: rubber, wheat, sugar, rice, cotton, corn, coffee, orange | `0x005ef3e0` |
| A wood has one of seven ages, and an age its shares of the seven sizes of tree; rocks have a table of their own | `0x005ef250`, `0x005ef318` |
| Which tree the *n*th of a cell is comes from a table for 8 × 8 cells, made at the start with the seed `0x7b` | `0x004539f0`, `0x004538c0` |
| Where it stands comes from one of four tables for 16 × 16 cells, made with the seed `0x11`: anywhere in the cell for wild woods, in rows for crops. A tree is thrown again while it is nearer than 20.24 units to another; the distance is lowered by 0.92 after every 32 throws | `0x004547b0` |

One slip of the program is kept: round the east edge of a block it moves the other tree north instead of east.

## What we draw

- A kind is drawn once for a view as a small picture with its depths, from the installation's own model and texture, and stamped wherever one stands.
- **Declared:** from 32 pixels a cell on, for far off the original shows none; the same light on the whole of a tree; none within 8 units of a
  building's wall, or in the water as we draw it, which is wider than the original's rivers.
- **Beside track** trees go by quarters of a cell, 46 units a side, as in the original: a quarter is bare whose middle is within 52 units of the track, east or west and north or
  south. Measured on *Poland*, whose map holds a railway: of 1,407 trees within 35 units of its track none stands, from 35 to 110 fewer and fewer are gone, and beyond 115 hardly any. By the quarter's
  middle, the farther of the two ways, all are gone up to 50 units and 29 % from 55 to 60; what is gone farther off has another reason, which was not looked for. Until 2026-12-28 we cleared 22 units.
- Trees stay display only. What track costs through a wood goes by the engine's own count, as before ([locomotives-on-sale-v1.md](locomotives-on-sale-v1.md)).
- A game from a save shows its map's trees, and not what was felled or grown in the save.

**Not done:** shadows; swaying; the program hides a share of far trees (`0x0062c258`), which is not read further.

## Cost

Release build, four-core cloud machine. When a game opens: 15 ms for *British Isles* (70,606 trees), 61 ms for *Coast to Coast* (556,500). A new view at 1920 × 1080: 67 to
85 ms with trees over London and Shanghai, where the ground without them took 64 to 75 over Shanghai. A view that stands still is kept.

## Checks

```sh
cargo test -p rt3-kit -- woods trees          # the tables' digests; the kinds need RT3_HOME
cargo test -p raster3d --test grove           # its place, its clear parts, a hill before it, cleared, from afar
cargo test -p rt3play --lib cleared           # track and houses
```

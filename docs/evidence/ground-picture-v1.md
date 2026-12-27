# The map's painted ground (v1)

2026-12-27 · Track D. `rt3_kit::ground` reads it, `raster3d::Painted` draws it, `rt3play` shows it in the 3D view.

## What is in the file

The original does not colour its ground by rules as it runs. **Each map carries a painted picture of its ground.** It is the last thing
in the file: a TGA of 1024 × 1024 pixels, 32 bits, blue first, not compressed, the north row at the top. All 41 maps of `maps/` have
it, and so have all 13 saves that were looked at. The map editor's *PaintTerrain* window reads a `GroundTerrain.tga` (`0x004f7ce0`).

**It covers the terrain from edge to edge.** Seven towns of *Eastern China* were marked in a picture of the original's whole map and
set against their places in the map file: one plane projection fits all seven within a pixel.

**The fourth channel is no water mask.** On *Britain* it looks like one (about 62 at sea, 128 on land), but over all maps a cut at 95
agrees with the map's own water table in 43 % of the cells. The program's shader text, `Data/Shaders/PShader1.g`, says what it is for: the
grain of the ground close by is mixed in at one less this value.

## How the original lights it

`VShader1.g` and `PShader1.g` are plain text in the installation. With `c` the picture, `d` the grain and `v` the light
at a vertex, a pixel is `(c + (2d − 1)(1 − a))·v·(2 − v) + v³`. Close to the camera four ground tiles (`GroundTile1` to `4`) are laid over it, a map's four
layer arrays saying how much of each is held back (`0x0052acd0`). **Neither the grain nor the tiles are drawn by us yet.**

## What we draw

The picture is lit and given its water once for a map, at four pixels a cell and at most 2048 a side, and the terrain is drawn from that.

| | |
| --- | --- |
| Strength | 243/256 of the picture and 10 more: chosen so that three places agree with the original's noon, the whole map far off, a street of *Shanghai* and the hills of *Taiyuan*. The last two lie within 4 of 255 on every channel. Near the ground the original has more contrast than far off, where haze lifts it |
| Sea and rivers | (49, 69, 96) and (71, 95, 72), measured at the same noon |
| Which water is a river | the map's own flag for a cell ([terrain-cell-state-v1.md](terrain-cell-state-v1.md)); the rest is sea or lake |
| Light | **declared**: from the south west, by the slope at each corner of a cell and smooth between them. The original's sun goes through the south; the view looks north, so a light from the north left every wall it sees in shade. The models have the same light, 18 of 32 parts without direction |
| Shore | **declared**: a cell's corners are cut where less than about 0.4 of the ground around is water. Which cells are water to the track does not change |
| Beyond the map | the colour of the original's sky at its horizon at noon, (205, 208, 222) |

A session without an installation, `--boxes`, the flat view and `rt3ctl render` draw as before. Nothing of this is in a digest, an order or a save.

## Mended

The first version (`5548a285`) read the rivers of a game begun from a save at the save's own place in the file, not the map's. Where the two differ, as in a save of
*Eastern China*, the rivers were drawn as sea.

## The original's day

Its light goes round as the game runs. Watched in a kept game of *Eastern China* from February 1953 on, one camera, the ground's strength and lift fitted to each picture:

| Game date | Light | Strength / 256, lift |
| --- | --- | --- |
| February 1953 | morning | 138, 18 |
| April | brighter | 156, 26 |
| summer | the brightest | 162, 30 |
| 19 November | sinking | 127, 18 |
| January 1954 | a red sky | not fitted |
| 1 July 1954 | **night**: stars, lit windows, the ground nearly black | not fitted |
| January 1955 | a red sky again | not fitted |
| 5 July 1955 | noon again | the close views above |

So a day of light lasts about two years of the game. Whether it hangs on the date or on the time played was not looked into, nor its rule read. We draw
noon always: the first version had its colours from a February, and was called almost black-green near towns.

## What still differs

Rivers are as wide as their cells, where the original draws a narrower band. A river's band runs a little way into the sea. There are no waves,
no grain, no hours of the day. A game begun from a save shows its map's picture and not the save's own, which may have been changed.

## Cost

Release build, four-core cloud machine: making it takes 61 ms for *British Isles* and 93 ms for *Coast to Coast*, once, when a game opens. A new
view at 1920 × 1080 over Shanghai takes 64 to 75 ms where it took 53 to 55 in the first version; it is faster since ([raster3d-v1.md](raster3d-v1.md#drawn-by-all-cores)). A train over a view that stands still costs what it did.

## Checks

```sh
cargo test -p rt3-kit ground             # the form; with RT3_HOME all 41 maps
cargo test -p raster3d --test ground     # which way up, water, shore, light, and the old view unchanged
```

Each of the four things drawn was broken once (upside down, a river as sea, whole cells at the shore, the light from the other
side), and each time the test made for it failed.

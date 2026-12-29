# The 3D view on the graphics card

Date: 2026-12-27. Issue #677, decision [0010](../decisions/0010-graphics-card.md). Code: `crates/gpu3d`,
`crates/raster3d/src/lens.rs`, `crates/rt3play/src/{on_card,drawing}.rs`.

`rt3play` draws the 3D view on the graphics card. The owner ran it on their Windows PC on 27 December 2026 ("It looks great") and wants it
to go by itself, which it does since then. It is display alone: no rule, order or digest of the simulation is touched, and the processor's
renderer and its golden pictures are as they were.

## For the player

- Where the computer has a graphics card, it draws. Else the processor does. A line on the console says which.
- `F8` changes over in a game, and the button *Graphics* in the launcher. That is remembered in `drawing.txt` beside the saved games.
- `--renderer cpu` or `gpu` holds for one start and is not remembered; `auto` is as if nothing were.
- A card that fails during a game is let go of, and the processor goes on. The window says so.
- A card whose pictures take over 100 ms in the middle of the last 30 is told of once, with the key. Nothing is changed for it.
- A driver can end the program. So `drawing-tried.txt` is there from the first call of the card to its first picture. A start that finds it takes the
  processor and says that `F8` tries the card again. A program that is closed in that moment by hand leaves it too.

`F9` shows and hides two lines in the upper right of the world, for example

    NVIDIA GeForce RTX 3060 (Dx12)  1920x780  world 6.1 ms  picture 11.4 ms  longest 14.0 ms
    lay out 0.4  tell 0.3  wait 4.2 (card 2.1, shadows 0.4, trees 0.3)  copy 0.8  names 0.4  panels 4.9  show 0.9

(the figures here are made up). First who draws: the card and the way to it, or `processor`. Then the size of the world's
picture. *World* is the 3D view with its names and tags. *Picture* is that with the window's panels. Each figure is the middle one of the last 60
pictures, and *longest* is the longest of them. 33 ms are 30 pictures a second.

The second line is where the time goes: *lay out*, the processor working out what stands and what moves; *tell*, giving it to the card; *wait*, until the
picture can be read, with the *card*'s own work in it by its own clock (`?` where it has none), and of that the *shadows* and the *trees*, where the card can tell them apart. The
shadows of the trees are with the shadows, and the sea is with neither, for it is drawn in one go with the ground. Software draws all at the end, and its figure for the trees says nothing; *copy*, taking the picture out; *names* and signs over it; the *panels*; and
*show*, putting it on the screen.

A program that only acts as a card (Mesa's llvmpipe, Microsoft's Basic Render Driver) is
not taken: it is slower than the processor's own way. `--renderer software` takes it all the same, for trials. No test takes a card
by itself but the one that asks whether only a real one is.

## The camera

| | value | basis |
| --- | --- | --- |
| Perspective, 80.3 degrees from top to bottom | focal length 1.1852 of half the height | the original's own projection matrix, read from its memory |
| Near plane | 8 units | the same |
| Distance and tilt | the original's path, from 36 to 33,700 units | [`camera-path-v1.md`](camera-path-v1.md) |
| Height it turns about | the mean of the ground round the middle, a sixth of the distance to each side | declared |
| Eye | at least 30 units over the ground | declared |

The camera is `raster3d::Camera3` with a lens. Picking, dragging, zooming, names and tags ask the same calls as before, and those
answer in perspective. So the pointer, the tools and the picture cannot disagree. Coins
of what is drawn at less than 0.3 of the middle's size are left out, for on the horizon they would stand one over the other.

**Town names** are as in the original's pictures: white, large near by, small farther off and from far out, and paler toward the horizon. Large from 0.75 of
the middle's size on (the objective's from 0.3), pale below 0.3, none below 0.05, and all small where a cell is under 12 pixels: by eye. A name that has no room is left out, but for
the objective's near ones; the original writes them one over the other. Its **stars** under a name are in [`town-stars-v1.md`](town-stars-v1.md).

## Which of the original's settings it is held beside

**Until 2026-12-28 the copy of the original here ran at *Visual Detail: Low*,** which was found only then (`F6`, *Graphics*). All pairs of pictures from before show that setting. At *Ultra High* the sea mirrors
the sky, trees stand much farther out, and fields of crops lie round the farms. From now on *Ultra High* is what this is held beside. The light and the worn earth had been measured at *Low*, and hold: the light month by month in
[`daylight-v1.md`](daylight-v1.md), and in the picture of the ground in a save of *Britain* made at *Ultra High* the earth has the same shape under 332 places, and the same 60 at the most in the fourth value. *Night Extra Brightness* stood at 0 %.

## What is drawn

| | how | basis |
| --- | --- | --- |
| Ground | every cell, the map's own painted picture, smooth normals, the light of `raster3d` at noon | [`ground-picture-v1.md`](ground-picture-v1.md) |
| Grain | the original's `GroundDetail`, as much as the picture's fourth value leaves | amount: the original's shader text. Size (184 units), strength (1.6, at the feet 0.6) and fading (1,500 to 6,000 units): by eye. The original lays it by the map's plane (`VShader.g`: `mul oT0.xy, v7, c[10].xy`), which draws it out in streaks on steep slopes; here a steep slope has it by the upright plane it is nearest to |
| Sea | the map's water table; see below. **Its bed is seen through it**, by 0.3; the rest is a blue of its own. It mirrors the sky, 0.6 of its colour far out and 0.15 from straight above; a faint unrest from the original's `OCEAN101` | table and bed: the map. Colours: held beside the original at Shanghai, Portsmouth and Fuji at *Ultra High*, 2026-12-28. The share of the bed was taken from the Channel by Portsmouth, where 0.2 to 0.35 fits, and the bay by Shizuoka, where 0.35 does; the rest by eye |
| Rivers | ribbons 94 units wide along the middle of the bands of cells the map marks (thinned to lines, then smoothed), with the original's own `RiverFlow`: eight pictures of water that flows. Where a band runs on into the sea it is sea; an end near the sea is led on to it. An installation without the art has the bands as water, as before | course: the map, and it lies on the original's at London, Oxford and Shanghai. Width, pace and lengths: by eye. The arms of a fork run into each other. The processor's view keeps the bands |
| Waves | the original's own `ShoreLine`: 64 pictures of a wave that rises, breaks and runs out. Two rows of them along every shore of the open sea, 260 units deep, a wave in 9 seconds. None on lakes (under 600 cells and not at the map's edge), on rivers or across their mouths | the art: the original's. That it is these 64 in turn, sea side up: read off the art and off its pictures. Sizes, time and the limit for a lake: by eye |
| Trees | the original's models at the original's places | [`woods-v1.md`](woods-v1.md). Drawn as far as 1.5 pixels high, and 1.28 times as light as their pictures: by eye beside the original at *Ultra High*. None stands in a stream. *Options* can hide them while the Track tool is in hand, as the original's *Auto-Hide Trees During Track Lay*; whether stumps are left there was not looked at, and here none are |
| Buildings, bridges, trains | the models and places of the processor's view | as there |
| Worn earth | brown painted into the map's picture under every building, as the original does it; see below | colour, strength and shape: measured in a save of the original. The box: the building's own and 10 units more, to the ten units or so that the picture can tell. Only on the graphics card |
| Smoke, steam, water, ore | puffs over the chimneys of buildings and engines, sparks, spouts of water, and coal and ore that fall, by the original's own kinds and its own law; see below | places, colours, sizes, paces, lives, numbers, density and pictures: the original's files, by the rules of its program. Lightness of grey smoke: by eye. What is built on to a building later has its own |
| Mishaps | a locomotive that crashed burns at three places under black smoke, and one that broke down smokes and steams at its middle, while its chimney is cold; see below | kinds and law: the original's. Places and size: by a picture of a crash in the original |
| Money | a green dollar sign rises over the locomotive for each $50,000 that a train of the player's is paid, one at the least, one after another; a red one over what was built, with dust; see below | kinds, numbers and places: the original's, by its program. That one red sign comes for any building, and how large the dust is: declared |
| Service towers | the arm swings over the track while a train is served there, and water runs from its three spouts; see below | the arm's quarter turn, the spouts and the water: the original's files. How fast it swings (1.5 seconds) and which tower serves a train (the nearest within 200 units of its head): declared |
| Shadows | of buildings, bridges, trains and trees, on the ground and on models; a picture of 2048 x 2048 from the sun, up to 5,700 units about the middle, faint at its edge | the original has a render target for shadows. The sun's place: [`daylight-v1.md`](daylight-v1.md). All sizes are declared. Hills and track throw none |
| Track | from 20 pixels a cell on, the original's own sheet (`TrackTexture`): a bank of gravel, sleepers on it and rails on those, on the ground through every bend; and its own buffer stop at an end that meets nothing (`TrackCapST_Cap`, for two tracks `TrackCapDT_Cap`, with the sheet of the bridges). The colours of grades and of owners show from afar, and on what is being laid | the bank's section: that model has it, level to 11.88 units on either side, down 2.15 to 15.38, and into the ground to 19.25. The scale of the sheet: its rails set 6 units apart as the wheels are, and the bank's 38.5 units across half of it. Held beside the original at Gloucester. The bank's top lies 1.4 units over the ground, and the rails 2, where the trains' wheels are: declared, and lower than the original's |
| Ramps to bridges | gravel on top, and steep walls: courses of stone from the sheet where the bank is over 8 units high, and gravel where it is lower. A pier of stone (`BallastCapST_Cap`, `BallastCapDT_Cap`) at both ends of a bridge of wood, steel or stone | held beside the original at Warsaw on *Poland*, 2026-12-28. The walls' slope: the section of the original's end of track. From what height on there are stones: by eye. The piers: what the original saves with such bridges ([`track-structures-v1.md`](track-structures-v1.md)) |
| Where tracks part | the strips of both run into each other | as the original at Warsaw. The picture of a switch on its sheet was not seen in use |
| Drafts, boxes, far track | the faces of the processor's view | as there |
| Borders | lines on the ground | as there |
| The map of a cargo | its colours in place of the picture, no trees, in a plain light at any hour | [`cargo-map-v1.md`](cargo-map-v1.md), from cell to cell without steps |
| The map's edge | the original's `CutEarth`, which is one slab: water, sand, earth, stone and glowing rock with a ragged lower edge. It hangs 400 units from the ground, with its strip of water only where the sea is cut | the art: the original's. Its size, and that the water is for the sea: by eye. The original's own edge was not looked at from near |
| Light and sky | by how long the game has run: dawn, noon, dusk and night in two years, with the sun's place, shadows, stars, lit windows, lamps, rain, lightning and the original's `Clouds` | [`daylight-v1.md`](daylight-v1.md) |
| Haze | from 9,000 units on, 55 % at the most | declared |

### What is still not as the original's

As of 2026-12-28, the most felt by one who plays first. The order is a judgement, not a measurement. Held beside the running original that night on *Eastern China*, 1953, at *Ultra High*.

| # | In the original | Here | How sure |
| --- | --- | --- | --- |
| 1 | It runs smoothly | On the owner's card a picture took 31 ms at 1707 x 651 before that was mended (*Why*, below). Since then **not known**; the aim is 30 pictures a second at 1920 x 1080 | waits for the owner's *F9* |
| 2 | **The land is mirrored in the sea:** hills, the larger buildings and trees near the shore, broken up by the waves | The sky alone | seen at Bo Hai, Qinhuangdao and Qingdao |
| 3 | A train at full speed draws its smoke behind it for some four lengths of its engine and more, and each puff stays where it was let out | No longer than 150 units (`LONGEST_TRAIL`), in a straight line behind | seen |
| 4 | Farms of a saved game, of the map itself, and later ones have fields | Only those that the game drew as it opened | sure |
| 5 | Trains of other companies have their money too, and a building one red sign for each $100,000 of its price | The player's trains alone, and one sign for a building | read in the program |
| 6 | The ground that track, towns or works changed keeps small slopes about it | Flat, with an edge; and what is gone leaves its ground flat until the window is opened again | sure |
| 7 | The track lies higher over the ground | 1.4 units for the bank and 2 for the rails | sure, by how much is not measured |
| 8 | Volcanoes, fireworks and mist, where a map or an event has them (`0x00474030`) | None | the kinds are in `emitters.dat`; not looked at |
| 9 | Rivers of their own width and pace, forks that join smoothly, trees along them | 94 units everywhere; arms run into each other; a stream's trees stand as the map's | course sure, width by eye |
| 10 | A line being laid may show its bridges as they will be | A sketch of a frame until it is laid | **not found out:** no line would cross the river in six tries. Buffer stops are there while one draws, in their own colours |
| 11 | Lamps may light the ground about them | They do not | not found out |

**Held beside the original that night, and alike:** a breakdown's one black column over the middle of the locomotive; the service tower's arm at rest beside the track and over the locomotive while it is served, with thin blue water; one red dollar sign
that rises out of the middle of what was built, while its dust can hardly be seen. Trees do not sway there either, and no hill was seen to throw a shadow.
**Drawn, but never held beside it:** the green signs over a paid train, falling coal and ore, welding sparks, the map's edge from near, and the haze.
**Ours alone:** coins over industries, names that do not cover each other, and the objective's town written larger.
**On the card only:** nearly all of this page. Without a card the plain view stays, with the map's picture and trees, and without perspective, sky, weather, shadows and smoke.
The sounds are in [`sound-v1.md`](sound-v1.md), and nobody has heard them on Windows yet. The panels of the window are not of this page.

### What moves on buildings

26 of the original's buildings have parts of their own, `<building>_Anim1.3dp` and so on: the sails of a windmill, the wheels over a mine, the pump of an oil well, a crane, birds over a port. Until 2026-12-28 none of them was drawn.

**Where a part turns** is the origin in its own header ([`three-dp-v1.md`](three-dp-v1.md)): for the windmill it is the hub, 135 up.

**How it moves** is in `<building>_anim.3dp` (`rt3_kit::motions`):

| At | What |
|---|---|
| 0 | the mark `0xbabe`, the bytes of a record (360), the records, the parts |
| 16 | three words for each part |
| then, in each record: 0 | the part, by a checksum of its entry's name |
| 4, 8, 12 | degrees it turns each time, about the axis along, up and across |
| 16, 20, 24 | degrees in all; nought where it has no end |
| 64 to 84 | the same for how far it goes |
| 124, 144 | the minutes of the game that a time takes, and in hundreds of them a rest at the end |
| 140 | flags: 1 it goes back the same way; 2 it waits until it is set going; 4 it goes once and then waits; 16 it hands on to its part's next step; 32 it sets others going |
| 152 to 164 | those others, four at most |

- **The checksum** is the CRC-32 of the name in capitals, begun at nought and mixed with `0x59bec6da`. It was found from the numbers alone.
- **The axes** were read from the shapes: a mine's wheel is thin across, the sails are thin along, and an oil well's rod goes up.
- **The rules** were read in the program (`0x0045a9c0`, `0x0045a0d0`, `0x00459d00`) and are worked out once for each kind of building, as a cycle for each group of parts that have to do with each other (`Works`). All parts of all 26 come round, among them the cranes of the steel mill and the four carts of the car factory; but for the service tower's arm, which goes with
  its trains (below).
- **They go by the game's minutes** (`+0x15` of the running game), so that a faster game has faster works, and by one step a picture at the most. In a pause they stand.
- **A rest** is over sooner than written, for all that has passed since it began is taken off it again in every picture.
- **Held beside the original** over the port by Brighton, 2026-12-28: four of the eight birds, in five pictures of a running game, fit the shape, its place and its size within 0.75 dots where they go *with* the clock from above, as here, and within 4.5 at best the other way. In a pause they stand still. The cranes were not looked at there.
- *Declared:* a picture has 22 minutes for the rests, and the works take no more than 1,800 minutes in a second; parts move evenly and not by steps; and no two buildings are at the same moment of it.

### What is built on later

An industry that is upgraded has more walls, `<building>_Upgrade1.3dp`, with their own chimneys, lamps and parts that move. They stand beside the first ones, not in their place: a port's second pier lies clear of the first, and none of 25 kinds has walls in each other. On the card only.

### Sparks

20 electric engines have a place `TsparksA` at the head of their pantograph: a yellow star of 7.7 units that is gone in a quarter of a second. **Held beside the original**, with a *Brenner E412* under way by Guildford, 2026-12-28: it sits where the pantograph meets the lower wire, there is one every 0.4 to 0.5 seconds while the train drives, none while it
stands in a station, and in a pause it stays as it is. The nuclear and the electric power plant have small ones, for welding, which were not looked at. The picture is
the original's: `Data/Other/Particles.dat` says where on the sheet each particle lies, by the CRC-32 of its name in capitals.

The colours of `emitters.dat` have blue first. They were read the other way round until 2026-12-28, which hardly showed in grey smoke.

Falling coal and ore, water and fire are under *Smoke* below.

### The fields of farms

A farm that the game drew as it opened has its field, in the shape that was drawn for it ([`town-change-v1.md`](town-change-v1.md#the-fields-of-farms)). Its plants are the original's: each crop is a wood of its own in the tables of
[`woods-v1.md`](woods-v1.md), six in a cell, in rows and full grown. Wild trees in the sown cells make room. Wheat and corn were held beside the original on *Britain*: wheat is a tenth lighter here. A farm of a save, of the map itself or a later
one has no field known, and shows none. On the card only.

The leaves of a plant have one side in its model and are seen from both; all of the corn's face north. Until 2026-12-28 half of the leaves of wild trees were missing from one side or another too.

### Tunnels, and electric track

Held beside the original in *Japan Trembles* by Fuji, 2026-12-28.

- **A tunnel** is the original's own pieces, a mouth at either end that opens outward and sections between them, all the way through: the hill hides those that are under it, and over the mouth a few show. They are of concrete from 1920
  on and of brick before. The original has both, and by what it chooses was not found: that is declared. By Fuji, 1964, it has concrete. The dashes over the hill between two mouths, which the processor's view has, are not on the card, nor in the original.
- **Electric track** has masts with an arm over the rails, `LCatenaryST` and its like, and a wire.
  - **On track that had its wire on the map** they stand where the map's file has them: each piece names its models (`track_masts`). *Japan Trembles* has 264, many more than the rule below gives, for a mast stays where the author's drags ended. Held beside the original by Fuji, mast for mast, 2026-12-28.
  - **Where a new one stands** was read in the program (`0x00493960`, `0x00491170`): on the first piece with a wire, on the last, and on every sixth piece between, by the piece's number; none in a station, at a switch or a crossing, on a bridge or in a tunnel. It stands on the right of the way from each piece to the next. *R* and *L* in the models' names are for the
    first piece, and for all others: the mast is at the one or the other end of its piece.
  - **On track that a player lays** it is on the left of the way it is drawn, seen with four drags, single and double, east and west: such pieces follow each other backwards. The masts and the wire are there while one draws.
  - **The wire** is a ribbon that stands over the middle of the track, with the picture for it on the original's sheet of track: the wire at its foot and the one it hangs from at its top, with eight droppers in a piece. Its height is measured on a line that was laid near Guildford in the original, 2026-12-28: the upper one goes where the masts' arms end, at 32.4,
    and the lower one is 5.2 below. It is not seen from far, and until that day this page said that there was none.
  - *Declared:* a player's pieces are counted from the line's end, for they have no numbers here; a mast is left out only on bridges and in tunnels. On the card only.
- **With the Track tool in hand** track is tinted, as in the original (`0x0048b660`, `0x0048a7f0`, `0x0051dfc0`; seen running by Cardiff, 2026-12-28). The sheet is multiplied by the tint and not lit.
  - **What is being drawn** is track at once, on its bank and with its buffers, each piece in the colour of its grade: dark green when level, bright green from 0.8 % as shown to the player, yellow at 3 %, no green from 5.2 %, dark red at 6 % and beyond ([track-laying-rules-v1.md](track-laying-rules-v1.md#grade)). The window's note goes by the same scale: *level* below 0.8 %, *gentle* below 3 %, *steep* below 6 %, *very steep* from there on, with the speed that the next train would keep up it. So do the three colours of the plain views and the grades in the window of the locomotives.
  - **What stands** is blue, others' is pink:

    | | single | double | electric | electric, double |
    |---|---|---|---|---|
    | the player's | `00005f` | `202888` | `5f5fdf` | `7f7fff` |
    | others' | `df6f6f` | `ef7f7f` | `ffbfbf` | `ffcfcf` |
  - Measured beside it: level draft 49 for 55 of green, laid track 27 to 35 for 31 to 37 of blue.
  - *Declared:* the map's own track counts as others'. A bridge being drawn has a sketch for its frame; whether the original has its model there already was not looked at. The original's setting that keeps the tint on with every tool is not there. On the card only.

### The shore

The bed of the sea is painted in the map's picture, by each map in its own way: sand and deep blue in *Britain*, a green in *Eastern China*, and in *Japan Trembles* white shores and emerald shallows, with ships and a whale in the deep. The original's water lets it be seen, and so each map has a sea of its own colour. The dark deep with a hard edge south of Portsmouth is painted so. In the original the water does not begin where the map's water cells do: from above *Britain* at noon (2026-12-28; south coast, Kent, the Severn's mouth) sand lies bare in the
corners of bays, a cell or three wide, at capes the water comes up to the land, and the edge is smooth. Here the sea at a cell goes by the share of water in the 7 by 7 cells about it, against the most that any near it has: it begins at 0.57 and is
whole at 0.95. That is by eye; the program was not read for it. Rivers keep their streams, and lakes have the same soft edge.

Waves break along the line where the water is plain to see, and none where the map's table of cells has the bit `0x10` in its third byte ([`terrain-cell-state-v1.md`](terrain-cell-state-v1.md)). Those blocks of 3 by 3 cells lie at bays and
the mouths of rivers, and there the original has no surf: seen at the Severn's mouth, at the Solent and by the Wash.

### The ground under buildings

A model stands on the ground at the middle of its building, and that ground is made flat (`level.rs`, 2026-12-28). Before that, ours stood on the lowest ground under it, and a large works on a slope was half in the hill.

- **Read** in `0x00415020`, `0x00418610` and `0x004159e0`, and **held against** the original's save of the first day of *British Isles* 1.05 beside its map: 530 buildings, and 869 corners of the ground that the original had changed.
- **How high a building stands:** of 295 in towns on ground that is not level, 216 are within 1 unit of the ground at their middle, and of 81 in the country 69. Over the lowest ground under them they are 9 to 10 units in the middle case, and 30 or more in a tenth.
- **Which corners become flat:** those that the building's body, by its type's grid, touches. That is right for 93 % of the corners about houses in towns, 93 % about works in the country and 79 % about works in towns. Farms with a field have all corners of their cells flat, 61 of 77.
- **How high they become:** a field as its middle corner (10 of 10); what else is in the country as the first corner of its cells, the south-west one here (66 of 85); in towns half way between the lowest and the highest corner (90 of 136). A neighbour's flat ground goes first.
- *Declared:* what is of the country is told by its model's name, farms, mines, logging camps and oil wells; stations are taken as buildings of a town. What stands in the water changes nothing. What is gone leaves its ground flat until the window is opened again. The original's own slopes about such ground (it lets some corners differ by a little) are not there.
- **For the picture only.** The game's own ground, by which trains climb and track is priced, stays as the map has it.

### Worn earth

A game that the original saved ends in the picture of its ground, as a map does. The picture in a save of *British Isles* (`b1.gms`, 515 buildings) was held
against the map's own, texel by texel (28.75 units each). The sea is painted anew. On land the picture differs under the buildings and hardly anywhere else: 3,470 texels
have another fourth value, all but 754 of them within eight texels of a building's place. Under a house it is a texel and the four beside it, under a lumber mill nine by five.

Across a box the fourth value grows by about 60 in the middle, falls as a parabola to half of that at the sides, and ends there; the two directions are multiplied.
Under a warehouse, along its middle row: 27, 39, 48, 52, 52, 51, 46, 39, 27. The colour goes over to one of about (88, 78, 41), 0.93 of the way in the middle. The original's earth
is a picture with a grain of its own; here it is that one colour. Some houses in the save have none, and why is not known; here every building has it.
The places that the map's maker built on have it in the map's picture already, and keep it, as in the original.

### Smoke

`Data/Other/emitters.dat` has 175 kinds of smoke, steam, fire, dust, water and ore (`rt3_kit::emitters`). The archive of models has a place for each chimney, named for the
model and the kind: `TextileMill_BsmokeLiteGreyE1.3dp` holds one point, 36, -14, 65. The law of what comes out there was read in the program on 2026-12-28
(`0x00474e20`, `0x004749d0`, `0x00555780`, `0x00555e50`, `0x005662a0`) and took the place of heights and paces by eye:

- a kind says how many seconds a puff lives, and how many there are from one puff to the next;
- a puff sets out across, along and up at speeds of its own, each with some chance, and its size and colour go from a first to a last;
- some go over to another speed from a share of their life on, some gather speed, and some are pulled down by 3.3 units a second in each second;
- they show wholly but for the last tenth of their life or, by the kind, the last three tenths; or come slowly, or come and go;
- a kind's ways turn with its building where it says so.

It gives 48 units for the mill's plume at Qingdao, which was measured as about 42 before the law was known, for a puff thins out before its end.
The pictures of puffs lie on one sheet, by `Data/Other/Particles.dat`. That iron ore is the red one of its two pictures of ore and bauxite the pale one is a guess by their colours.
A card draws no more than 64 puffs for one place. Sparks keep the pace they had. A train's smoke comes at the same rate however fast the game runs.

**A crash** (`0x0045cc90`, `0x004752d0`) lets out steam, *FlamespoutB* and *Crash_SmokeA* at three places along the locomotive, and **a breakdown** (`0x0045cf40`) *BrokenDown_Smoke*
and *BrokenDown_Steam* at one. How large they are goes by the size of the model. In a picture of the original's crash on *China* the three fires stood 37 hundredths of the
locomotive's length before and behind its middle, and that place and the size are taken from it. A breakdown is as in the original, seen on 2026-12-28.

**Money** (`0x004adf30`, `0x004a8720`): a train that arrives and is paid lets out *CargoMoney_DollarSign* over its locomotive: one sign for each $50,000, rounded, and one at the least. They come 1.2 seconds
apart, rise 4.6 units a second for 26 seconds and turn about, in 64 pictures, 35 a second. The sound of money goes by the same number, ten at the most. Here no train has more than 40.

**What is built** (`0x0040ef10`) raises dust, two puffs each of *Construct_Pos*, *_Left*, *_Right*, *_Forward* and *_Back* over its middle and its four corners, 46 units inside of them, and *SpendMoney_DollarSign* in red.
It is so for all that is put up while the game runs, houses that a town builds too. Its size is 0.007 of a number of the model's that is taken for half its diagonal: declared.

**The service tower**: `ServiceTower_Anim1.3dp` is the arm, and `ServiceTower_Anim.3dp` turns it by 90 degrees. `Servicetower_Anim2`, `3` and `4#water.3dp` hold a point each, which lie
under its three spouts once it is turned (`0x0040ef10`, `0x00475650`). Looked at in a game of ours, *Italy*, at two towers, and in the original on *Eastern China*, where it does the same.

The engine at Gloucester (`line.gms`, 2026-12-28, the game at its slowest) let out puff after puff while it stood at the end of its track, and they rose from where they were let out.
Here a puff stays behind in the same way, by the engine's speed in the last quarter of a second or so, and a trail is no longer than 150 units. The original's trail at full speed is much longer (above); not looked at was whether its smoke goes faster in a faster game; here it does not.

Smoke has a clock of its own, which stands while the game does, as in the original.

## Laying out

The sea moves in a paused game too, as the original's does: in the running original, paused, the waves at Qingdao changed from one picture to the next
while the date and the smoke of a chimney stood still (three pictures, 2 and 3 seconds apart, 2026-12-28). For the sea alone the window draws ten pictures a
second, thirty while it rains, and none while it is not in front.

A view that moves gives the card the camera and the trains, and nothing else. What stands still is laid out round a place as
far as it is 3 pixels large, trees as far as 1.5, and again when the view has left that place by half its distance from the ground (500 units at the
least), or when something is built or a month begins. The track with its bridges is laid out apart from the rest, so that a line being
drawn, or one that grows before a watcher, costs only itself.

The card has each model once, about its own origin, and is told where it stands, which way it faces and whether it is seen through. It turns it into its place itself.
Trains are given anew when a train moves, and only those that would be two pixels long.

### Why: the owner's first figures

2026-12-28, RTX 4090 laptop, Direct3D 12, a finished game of *Italy*, 1707 x 651: *world* 27.0 ms, *picture* 31.0, *longest* 86.8. Far too slow for that card. A finished
game of *Italy* of 1,242 orders on the cloud machine, the middle of 40 pictures over Rome, in ms:

| | lay out | tell | wait (software) | copy | names |
| --- | ---: | ---: | ---: | ---: | ---: |
| before, the game stands | 12.2 | 4.5 | 157.8 | 0.7 | 1.4 |
| now, the game stands | 0.0 | 0.4 | 122.9 | 0.7 | 1.4 |
| now, trains run | 1.4 | 0.3 | 123.5 | 0.7 | 1.4 |

The processor had put every corner of every vehicle of every train into its place for each picture, though nothing had moved. What the owner's PC takes now is **not known**: the
second line of *F9* will tell, *wait* and *card* above all.

**What the additions of 2026-12-28 cost** (from `c2db233e` on: masts and drafts, overviews, the law of smoke, water, coal, fires). The same game on the cloud machine, whose times
differ by a tenth from run to run; the middle of 40 pictures, of three runs by turns, in ms:

| | lay out | tell | wait (software) | copy | names | whole picture |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Rome, stands: before | 0.0 | 0.4 | 78.1 | 0.5 | 1.3 | 80.3 |
| Rome, stands: now | 0.0 | 0.4 | 77.6 | 0.5 | 1.5 | 79.9 |
| Rome, trains run: before | 1.8 | 0.3 | 76.9 | 0.5 | 1.4 | 81.2 |
| Rome, trains run: now | 1.9 | 0.3 | 67 to 76 | 0.6 | 1.5 | 72 to 80 |
| close to an engine's smoke: before | | | | | | 58.9 |
| close to an engine's smoke: now | | | | | | 65.8 |
| close to a service tower: before | | | | | | 57.2 |
| close to a service tower: now | | | | | | 61.5 |

Close to smoke it is dearer by some 5 ms in software, for the puffs are more and lie over each other. The row *trains run, now* is of two runs. A burning wreck, the overviews and a real card were not timed.

### What a picture is made of

Counted on 2026-12-28 in a storm in the sixth month over Rome, a finished game of *Italy* of 1,242 orders, 1024 x 768:

| | draws | triangles |
| --- | ---: | ---: |
| the ground | 1 | 344,064 |
| buildings and what else stands, 510 | 32 | 112,762 |
| bridges and buffer stops, 81 | 3 | 2,482 |
| vehicles, 256 | 6 | 32,964 |
| trees, 12,378 | 84 | 56,417 |
| rails and gravel | 1 | 25,982 |
| waves and streams | 2 | 47,162 |
| rain, 7,000 streaks; smoke, 172 places; lamps, 1,259 | 5 | about 20,000 |

Things and trees are drawn a second time for their shadows, into a picture of 2048 x 2048. From farther out, over Verona, there are 35,494 trees of 158,308 triangles. That is little for a real card. What costs is the dot: one of the ground
asked its textures 17 times, 9 of them for its shadow, 3 for the grain and 3 for the water's unrest and what it mirrors.

**Left out since, for nobody sees it:** at night and under full clouds no shadow is drawn or asked for, nor is one on the side of a thing away from the sun; the grain is looked at only where it shows, and once for three times on level ground; dry land asks
nothing of the water. In software a flight over Verona by night went from 89 ms a picture to 45, and Shanghai by day from 122 to 90. The grain's single dots differ a little by it, and nothing else does.

**What could be left out next**, the least to the eye first, when *F9* on a real card says that it must be:

1. Four looks for a shadow's edge instead of nine: a harder edge.
2. Shadows from a picture of 1024 x 1024: coarser ones far off.
3. No shadows of trees farther off than half of the shadows' reach.
4. Trees to 2.25 pixels for 1.5: about half as many far out.
5. Twice instead of four times smoothed edges.
6. Rain of half as many streaks.

### Without a card

The processor's own drawing was held against that of 2026-12-26 (`dbc184c8`, #687), 1280 x 720, the middle of 40 pictures while the view moves at 32 pixels a cell, in ms:

| | then | before this | now |
| --- | ---: | ---: | ---: |
| Shanghai, *Eastern China* | 8.5 | 13.1 | 7.5 |
| London, *British Isles* | 7.8 | 7.4 | 6.5 |
| Warsaw, *Poland* | 15.7 | 17.2 | 13.0 |

The card's drawing had cost it nothing. The real houses had: each new picture went through all buildings of the map, 2,051 in *Eastern China*, to draw some twenty. Those far beside the frame are left out first now, and 640 pictures of four games are the same dot for dot. A view that
stands still took 9 ms a picture then, and takes 0.3.

### Trees farther out

Trees go as far as they are 1.5 pixels high since 2026-12-28, and went to 3 before. In software that costs a tenth more for a picture: 214 and 250 ms over Warsaw on *Poland*, 143 and 159 over Shanghai on *Eastern China*
(1024 x 768, the middle of 40 pictures while the view moves). Laying them out anew takes 32 ms at Warsaw as before, once in a while. What it is on a real card *F9* will tell.

Until now the whole band that the map marks as a river was bare. A stream is drawn narrower than its band, and in the original's pictures of Shanghai trees stand close along both banks and none in the water.
So a tree is left out only within 45 units of a stream's middle, which is as wide as the stream is drawn: declared.

## Checks

| | |
| --- | --- |
| `crates/raster3d/tests/lens.rs` | what a pixel picks lies on that pixel and on the ground, and nothing stands before it, for 210 cameras over steep hills; the zoom's scale; a zoom keeps its point; what is behind the eye is not on the picture; track lies on the ground and is the same for every turn; its strips lie in their order over hills and through a bend, each on its place on the sheet, and free ends are found |
| `crates/gpu3d/src/shore.rs` | waves lie along the shore and come in from the sea, round an island too; none on a lake, in a river or across its mouth |
| `crates/gpu3d/src/river.rs` | a band becomes one stream along its middle that comes to the sea; as wide as said; rivers that meet stay joined; no rivers, no ribbons |
| `crates/gpu3d/tests/card.rs` | a thing is drawn where the camera says; near hides far; faces have one side; clear texture is seen through; the ground's picture lies north up; water, trees and lines are in their places; a thing, one that moves too, throws its shadow away from the sun, and none where its texture is clear; waves go by the clock; a lost card gives a reason. With one sample a pixel, and where things stand, models and trees with the four of a real card too |
| `crates/rt3play/tests/session_host_3d.rs` | track laid, a train bought and sent off by clicks in perspective, and the orders replay to the same digest; wheel and drag keep the ground under the pointer; with a lost card the picture is the processor's to the byte; the 2D view is the same |
| the same, and `launcher.rs` | who draws is changed by key and by button and remembered; by itself only a real card is taken; a try that never came to a picture is not made again; slowness is told once |
| `crates/rt3play/tests/window_on_card.rs` | over a map of the installation: a cargo's map colours the ground and leaves it as it was, and the game's digest stays |

The tests that need a card run on Mesa's software Vulkan. Where there is none they print `skipped:` and check nothing.
A picture differs from card to card, so no digest of one is kept.

## Times

Cloud machine with four cores, no graphics card: Mesa's llvmpipe draws, one sample a pixel. China, forty pictures of a moving view.

| | processor's view | llvmpipe |
| --- | --- | --- |
| Shanghai, 32 pixels a cell, 1920 x 1080 | 32 ms | 130 ms, slowest tenth 208 ms |
| the same, 320 x 200 | not measured | 46 to 52 ms, slowest tenth 66 to 79 ms |
| with the original's path of the camera, which sees more; without shadows and with them | not changed | 224 ms and 281 ms |
| a line being drawn there, the view at rest | 25 ms (1920 x 1080) | 24 ms (320 x 200) |

At 320 x 200 nearly all is work on corners, which a real card does itself, and laying out, which it does not.
**The time on a real card** is known from before the changes of 2026-12-28 alone: see *Why: the owner's first figures*.

## Known differences of the water

Trees keep off the whole band of a river, for the map calls it water; the original has some nearer to the stream. Picking, building and bridges go by the
map's table, so all of the band is a river to them, wherever the ribbon lies.

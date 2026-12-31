# The light of the original, from dawn to dawn

2026-12-28. Issue #677. Code: `crates/gpu3d/src/daylight.rs`, `SessionHost::light`. On the graphics card only; the processor's view is always at noon.

## In short

**One day of light lasts two years of the game, and it goes by how long the game has run, not by the date.** Every game begins at dawn. Its noon comes after half a year, dusk
after a year, and the first midnight after a year and a half.

## How it was seen

RT3 1.05 under Wine, 1024 x 768. *British Isles* from 1 January 1829, the view held on London, a picture as each month began for two years. In three of them a newspaper
covers the ground (October to December 1830); there the figures of the months that mirror them are taken. The game was not played: nobody built anything.

**That it is not the date:** at one and the same minute, 1 January 1830, 00:00, the sky's foot was (228, 183, 166) in the game that had begun in 1829, and (226, 185, 171) in
*East Coast, USA*, which begins there. That is to the value what *British Isles* had as it began in 1829, and *Poland* in 1993. Until then I had taken it for a matter of odd and
even years, for every game looked at before had begun in an odd one.

## Measured

A month's number is how many have passed. The ground's share is the middle of the grass and fields against July 1829; that of trees and water, and of a shop's wall, are
mean values of one place each.

| month | sky's foot | ground | trees, water | buildings | shadows |
| ---: | --- | ---: | ---: | ---: | --- |
| 0 | 226, 185, 171 | 0.63 | 0.69 | 0.87 | long, to the west, faint |
| 2 | 205, 206, 218 | 0.79 | 0.80 | 0.96 | to the west |
| 4 | 205, 208, 222 | 0.95 | 0.93 | 1 | |
| 6 | 205, 208, 222 | 1 | 1 | 1 | short, the sun nearly overhead |
| 9 | 205, 208, 222 | 0.87 | 0.86 | 1 | to the east |
| 11 | 217, 194, 192 | 0.69 | 0.75 | 0.91 | long, to the east, faint |
| 12 | 228, 183, 166 | 0.63 | 0.69 | 0.87 | hardly any |
| 13 | 241, 170, 138 | 0.55 | | | none |
| 14 | 191, 113, 99 | 0.48 | 0.60 | 0.79 | none |
| 15 | 103, 31, 56 | 0.39 | 0.48 | 0.67 | none |
| 16 | 29, 19, 28 | 0.31 | 0.36 | 0.64 | none |
| 18 | 2, 2, 15, a few stars | 0.25 | 0.32 | 0.63 | none |
| 20 | 48, 2, 28 | 0.31 | 0.37 | 0.67 | none |
| 21 | 129, 54, 68 | | | | none |
| 23 | 239, 172, 144 | | | | none |

The light has no colour of its own: red, green and blue of the ground fall alike. **Buildings stay far brighter than the ground**, which is how a night can be played.

The sun's height is from the length of a tower's shadow against its height on the screen: 33 degrees at dawn, 50 a month before noon, 70 and more at noon.
It is a rough measure. It stands a little to the south all day.

## At the highest detail

All of the above was taken at *Visual Detail: Low*, which was found only later. Held against it at *Ultra High*, Shanghai on *Eastern China*, July 1953 and July 1954: at midnight the grass has 0.24 and 0.29 of
its light at noon, trees 0.34, a river 0.30, and two buildings 0.55 and 0.72. So the light is the same there. The sea mirrors the sky ([`gpu3d-v1.md`](gpu3d-v1.md)) and is red or black with it.

## Windows and lamps

- **Windows** are in the textures. The fourth value of a building's or a vehicle's texture is 0 where there is a hole and 255 where there is wall; in a pane it lies between, and the less it is the brighter
  the pane is at night. We take a value from a half on for a pane, but beside a hole, where it is the soft edge of a railing. The colour of a lit pane, (237, 235, 168), is by eye.
- **Lamps** are models of their own beside the one they belong to, `TextileMill_Light1.3dp` and on, and for headlights `BigboyL_Truck1Light1.3dp`. Each has a place, a strength and a colour. One of the second
  kind has two angles and a place that it shines at: a cone. The angles are taken for the bright and the whole width in degrees, and the cone drawn as wide as their mean; how large and bright a glow is, is by eye.
  Lamps light nothing about them here; whether they do in the original was not looked at.
- **When:** in the original they burned in the 16th month and not in the 14th. Here they come up from the ground's 0.46 to its 0.34. That is declared.
- What is built on to a building later has its own lamps, as it has its own walls ([`gpu3d-v1.md`](gpu3d-v1.md#what-is-built-on-later)).

## The settings

The original's *Time Cycles* has *Normal day/night cycling* and *Frozen at* any full hour (`RT3.lng`, 1906 and 2694 to 2718), and *Brighter Nights* apart from it (3133). Here
*Esc*, *Options*, *Time cycles* has the same since 2026-12-31 ([#764](https://github.com/diegoami/rt3engine/issues/764), no. 9): *-* and *+* go an hour back and on, round the clock, and the button between them holds noon or lets the hours go by. It is for every game and not for a sandbox alone, and only the graphics card's picture has light and night. Looked at on Linux at 6am, noon, 6pm and midnight. An older program reads every hour but noon as cycling.

Its *Night Extra Brightness* goes from 0 % ("Darkest possible night") to 100 % in steps of 10 %, and ours does the same. Most of this note was measured at 0 %. *Brighter Nights*, a box beside it, was not looked at.

## Weather

Looked at on 2026-12-28 in a sandbox game on *Britain* from 1930, at *Ultra High*. There the original lets the hour and the weather be held, the weather at nine grades from *totally clear* to *storms* (`RT3.lng`, 2719 to 2728).
The same view south of London at each, at noon, as a share of the clear one:

| | clear | mostly clear | slightly overcast | semi-overcast | overcast | slightly rainy | rainy, and the two after |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| grass | 1.00 | 0.90 | 0.83 | 0.75 | 0.68 | 0.62 | 0.58 |
| a river | 1.00 | 0.91 | 0.83 | 0.75 | 0.69 | 0.63 | 0.58 |
| a wall in the sun | 1.00 | 0.88 | 0.79 | 0.72 | 0.64 | 0.58 | 0.52 |
| walls in the shade, level roofs | 1.00 | 1.00 | 1.00 | 1.00 | 1.00 | 1.00 | 1.00 |
| the sky's foot (red) | 205 | 188 | 169 | 148 | 124 | 99 | 72 |

It rains from *slightly rainy* on, more with each grade, and in *storms* there is lightning. From far out there is hardly any rain to be seen.

In storms at ten in the evening the grass has 0.26, 0.43 and 0.60 of its light at a clear noon with 0, 50 and 100 % of extra brightness, and the sky's foot is (30, 35, 34), (51, 60, 57) and (72, 85, 80): with 100 % as at noon.

**One law fits all of it.** The ground's light is the sky's, 0.595, and the sun's, 0.405. Clouds take the sun's away. At night the sun's is gone and the sky's falls to 0.42 of itself; the extra brightness gives that back, evenly.
It has 0.25 for a clear midnight and 0.42 with 50 %, as had been measured before. (Until this was found, half of the setting's share of all that lacks was taken, which is the same at 50 % and too much at 100 %.) For buildings half of the share stays: 1.15 times was measured at 50 %, and 1.29 is what it gives.

**When it comes.** With the weather left to itself and the hour held at noon, the sky was looked at every eight days or so from August 1930 to February 1935. It was clear but for two spells: from the middle of September to the first days of
November 1931, and the same in 1933. Clouds came up in two weeks, it rained as hard as in *storms* for a month, and they were gone two weeks later. The two are **24 months apart, as long as a day of light**. In the game of 1830 it rained in June, in the sixth month.
So a game has one spell in each round of 24 months or so. **The rule has been read since: [weather-v1.md](weather-v1.md).** A game with `weather` 1 goes by it. In all others its place in the round is the size of the map and the year that the game begins in, which is declared.

*Esc*, *Options*, *Weather cycles* has the original's ten choices. It is a picture only: in the original a train goes at 0.8 of its speed in bad weather ([weather-v1.md](weather-v1.md)), and here only in games with `weather` 1.
Nor is there a sound of it.

 Where the game leaps, as by a year for who watches a record, the light glides after it: half a day of light in a second.

## Declared, or by eye

- Between two months all is mixed evenly.
- The sky overhead: blue as long as there is light. Only its lower part is in these pictures.
- How dark shadows are, and the sun's way at night, when nothing shows it.
- Where the stars stand. There are few and they are small, as in the original, but not the same ones.
- Track has the light of trees.
- How many streaks the rain has, how long and how fine they are; the clouds' grey; where and how often lightning strikes, and its shape. It lights nothing about it, and the sky does not flash.
- A game from a save has its light by the time since its map's own year.

## Not done

- *Greenland Growing* and *War Effort*, whose days pass by the hour, were not looked at.
- The program's own rule was not read.

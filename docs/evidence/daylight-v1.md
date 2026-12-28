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

## The setting

The original's *Time Cycles* has *Normal day/night cycling* and *Frozen at* any full hour (`RT3.lng`, 1906 and 2694 to 2718), and *Brighter Nights* apart from it (3133). Here
*Esc*, *Options*, *Time cycles* has the first and *Frozen at noon*. Where the game leaps, as by a year for who watches a record, the light glides after it: half a day of light in a second.

## Declared, or by eye

- Between two months all is mixed evenly.
- The sky overhead: blue as long as there is light. Only its lower part is in these pictures.
- How dark shadows are, and the sun's way at night, when nothing shows it.
- Where the stars stand. There are few and they are small, as in the original, but not the same ones.
- Track has the light of trees.
- A game from a save has its light by the time since its map's own year.

## Not done

- **Rain:** in June 1830 it rained in the original, and the ground was a little darker (0.21 for 0.26).
- **Windows** are lit at night in the original; its models have places for the lights.
- *Greenland Growing* and *War Effort*, whose days pass by the hour, were not looked at.
- The program's own rule was not read.

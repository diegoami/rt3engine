# The small map: what the original shows, and ours (#702)

2026-12-28. The owner, watching a recorded game: "It is nice that the minimap shows the trains, I think, but it should show maybe in different colors all that I own."

## The original

Looked at in the running game of 1.05 at 800 × 600, clock stopped, enlarged six times: *War Effort* on its first day, where the player has all of a large railway with its stations and trains, and *Germantown* in January 1860 with four other companies.

| Shown | How |
|---|---|
| **The player's track** | a dark blue line of one pixel, about (0, 0, 111) |
| **Other companies' track** | a red line, about (206, 15, 15), the same for all of them |
| Towns | a white point |
| What the view sees | a lighter wedge with a pale line at its far edge, and a cross in its middle, about (228, 230, 172) |
| Rivers and seas | teal, as part of the picture |
| **Stations, industries, trains** | **not shown** |

**It has no choices.** The five overviews (F1 to F5: cargo, holdings, profits, slopes, traffic) change the world and the pane; with *Holdings*, *Profitability* and *Traffic* open the small map was the same to the pixel. A click on it moves the view (`RT3.lng` 1783). It says nothing of its colours.

## Ours

| | Colour | Mark |
|---|---|---|
| Own track | blue (72, 104, 255) | line |
| Own stations | amber | diamond |
| Own industries | violet | square |
| Own trains | turquoise | larger square, over all else |
| Another company's track, stations, industries | red, as the original's track | line, diamond, square |
| Its trains | pale red | larger square |
| Towns | white | point |
| For sale, while that list is open | green, as before | square |

- **The blue is brighter than the original's,** which could not be read on our map: that is darker, and its rivers are blue. The hue and the red are the original's.
- **Trains were red-orange before.** Beside the red of other companies that could not be told apart.
- **What the colours mean** is said on the help strip while the pointer is on the map, each word in its own colour.
- Lines and marks are thicker on a larger map.
- It is display alone: no order, no digest. Track, stations and industries are read again when something was built, by whomever, and as a month begins.

**Looked at** at 1024 × 768 and 1920 × 1080 with a line of two stations and an industry beside another company, and with *Japan Trembles*' railway; at 800 × 600 with a scripted game of *Britain* of 55 trains and 22 industries. **Not looked at** in the real program on Windows, and not with 50 trains at the two larger sizes. Tests: `crates/rt3play/tests/window_smallmap.rs`.

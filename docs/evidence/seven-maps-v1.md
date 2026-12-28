# The maps that the start screen did not offer (v1)

2026-12-28. The start screen offered 34 of the 41 maps. **What keeps each of the other seven away, and what became of it:**

| Map | What kept it away | Now |
|---|---|---|
| *Mexico* | nothing: every rule is here | **offered** |
| *Southern Pacific* | nothing. One effect of its events (kind 29) is unknown, and in the original's program it does nothing either: it has two texts fetched for it and no more | **offered** |
| *Alternate USA* | nothing of ours. By the map's own fault silver, bronze and the loss never come ([why](named-maps-v1.md#a-fault-that-the-original-does-not-correct)) | **offered,** and the start screen says so |
| *France* | the electricity that a company's power plants make is not counted (kinds 868 to 871), and every medal asks for it | not yet |
| *Greenland Growing* | the land that is seeded is not counted (kind 872), nor the stations a train has visited (kind 122) | not yet |
| *State of Germany* | the choice of a country: it gives the player one of three companies that stand on the map and ends the other two | not yet |
| *Pacific Coastal* | its file is of an older version, 9610, which the reader refuses | not yet |

## How the three were tried

Each was begun from the start screen with costs, given its first line and a train with the mouse, and run for four years; then the program was closed and the game went on where it was (`crates/rt3play/tests/window_more_maps.rs`).

| Map | How the line was laid | Trips | The best year |
|---|---|---:|---:|
| *Mexico* | two stations, then *Route* | 12 | $211,000 |
| *Southern Pacific* | dragged out of the station at Los Angeles that stands on the map, round what is in the way, and a station put on its end | 12 | $382,000 |
| *Alternate USA* | the same, out of a first station of one's own | 7 | $480,000 |

*Southern Pacific* and *Alternate USA* want **all track to join** what the company has, so a second station cannot stand by itself there. The game says so as it refuses one.

**The bot wins neither of the first two.** With seeds 7, 8 and 9 it lost *Mexico* in December 1890 and *Southern Pacific* in January 1881, all six games, with 12 to 35 industries bought. The start screen says that the test player won no medal. That was the reason why *Southern Pacific* had not been offered before ([mergers-v1.md](mergers-v1.md#not-built)); a map may be hard. *Alternate USA* was not played by the bot this time.

## What had to be mended for *Alternate USA*

- The briefing promised *Silver, Bronze, for less.* It says now that they never come, for the map asks for another year to begin in.
- Its gold asks for eleven kinds of deliveries, too many for the briefing and for the pane, where they ran into the buttons. The pane lists seven and says how many more, and the briefing points to the pane.
- A sandbox of *Southern Pacific* has no other companies, and its gold asks for the highest book value of all: the start screen says that no medal can be won in one.

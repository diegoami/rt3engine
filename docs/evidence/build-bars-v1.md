# What a map keeps the player's company from building

*Vanilla 1.05, read in the program and looked at in the running game on 2026-12-27.*

**On eleven maps all track must join what the company owns,** but for its first. **Two maps bar more:** *War Effort* new track, stations and trains, *Greenland Growing* stations and trains. The engine did not hold the player to any of it: a second line could begin anywhere.

## All track joins: where it stands

A condition of the map, a word at `+0x4aab` of the scenario's object. The original's own words for it (`RT3.lng` 2575): track must connect to existing track, except for the very first track a company lays. No event sets it; the editor alone does.

The word after it, `+0x4aaf`, is another condition: how much track may be laid. That one the engine had.

| Map | All track joins | Amount of track limited |
|---|---|---|
| *Alternate USA* | **yes** | no |
| *California Island* | **yes** | no |
| *Central Pacific* | **yes** | yes |
| *Chicago to New York* | **yes** | no |
| *Crossing the Alps* | **yes** | no |
| *Dutchlantis* | **yes** | no |
| *Go West!* | **yes** | no |
| *Rhodes Unfinished* | **yes** | no |
| *Southern Pacific* | **yes** | yes |
| *State of Germany* | **yes** | no |
| *War Effort* | **yes** | no |
| *Greenland Growing*, *Italy*, *Japan Trembles* | no | yes |
| the other 27 map files of the installation | no | no |

## What has to join what

| | The original | Read at |
|---|---|---|
| **When** | As soon as the company owns one piece of track | `0x00495660`, `0x0040ef10` |
| **Track** | must begin at the company's own. Drawn from open ground to its station it says *Connected* and lays nothing | `0x00495660`, `0x0049d4b6`; seen |
| **A station on open ground** | is refused, for it brings its own five pieces. Nothing is said, nothing is paid | `0x0040ef10`; seen |
| **A station on the company's track** | stands | `0x0040ef10`; seen |
| **Another company's track** | does not count, and neither may a station stand on it | `0x0040f003`, `0x0049d4d0` |
| **A company taken over** | its track counts as one's own: the count follows the owner of each piece | `0x0048e340` |
| **A station taken down** | leaves its track, and that still binds | seen, in a save |
| **When the last piece is gone** | the next one may lie anywhere again | seen |
| **Other companies** | are not asked: their builder lays its track past the test, and its stations stand on that track | `0x004a02b5`; [seen](#other-companies-on-the-eleven-maps) |

**In the running game:** *Crossing the Alps* and *State of Germany* took the first station and refused the second, and track in the open got the words "Track MUST connect to your existing track." *Coast to Coast*, without the condition, took three stations apart from each other.

## In this engine

- **`build_bars` 1**, in the checkpoint of a new game of a map that bars anything of this, and with `save_state` 5 in a game that begins from such a save. **Kept games stay as they were.**
- **Track that joins nothing was refused on every map before, and is.** The hole was the station: two on open ground and a line between them passed. Now a station off the company's track is refused with `StationMustJoin` once the company has a station or track.
- The way that is left is the original's: one station anywhere, track out of it, and each further station on that track.
- **The window says it from the first day,** in the briefing and in the track tool: "On this map every new track and station must join your own."
- *Declared:* a line may be drawn from either side, as long as it joins the company's own at one end; what stands afterwards is the same.
- *Declared:* a station whose own track nothing joins is taken down with that track here, so nothing is left that binds.
- **Other companies are not asked,** as in the original.
- *Declared:* *Go West!* asks for it in the original and does not here, where it keeps rules of its own. Nor does a sandbox.

## No track, no stations, no trains

| | Condition | Read at | Maps |
|---|---|---|---|
| **No track** | `+0x4aa7` | `0x00433aa0`: the track tool does not open | *War Effort* |
| **No stations, towers or sheds** | `+0x4ab3` | `0x00434e20`, `0x005093e5` | *War Effort*, *Greenland Growing* |
| **No new trains** | `+0x4aa3` | `0x00433b00`: the purchase does not open | *War Effort*, *Greenland Growing* |

The original says "That action is not allowed in this scenario." Other companies were held to these before ([rivals-v1.md](rivals-v1.md)). Now the player is, with `TrackBarred`, `StationBarred` and `TrainsBarred`; a second track counts as track and a larger station as a station (*declared*). **Seen in the running game:** all three tools on *War Effort*, station and train on *Greenland Growing*.

**No other locomotive for a train** (`+0x4a97`, `RT3.lng` 2570), **and no train retired** (`+0x4a9b`, `RT3.lng` 2571), are conditions of *War Effort* and *Greenland Growing* alone. The program asks each in two places: at the player's button (`0x00514cc7`, `0x00514daf`), and where a company of the computer's sees to its own trains (`0x0040930e`, `0x00409aa6`). Trains that an event takes are not asked for. Here both are held by **`build_bars` 2 for new games of those two maps**; every other game that has the rule stays at 1, and so do kept games of the two. A game that begins from a save does not hold it. `ReplaceLocomotive` is refused with `ReplacingBarred` and `RetireTrain` with `RetiringBarred`, and the buttons are not there. Not seen in the running game.

*War Effort* gives the player one locomotive, by a choice on the first day, and that is all there will be. Plays of it that were recorded before bought trains and built, which the original does not allow.

## Other companies on the eleven maps

**Declared on 2026-12-27, before it was run, and refuted.** I had read that on these maps a company of the computer's can lay no line at all: its builder (`0x00402cb0`) opens a job with an entry on the list at `+0x98`, and `0x00495660` refuses a free piece where that list is not empty. The test: *Southern Pacific* from its start in 1862, where five such companies stand. None of them was to have more after 48 months than at the start.

| Stations and miles in January | Chicago | Texas | Galveston | Atchison | Denver |
|---|---|---|---|---|---|
| 1862, the start | 5, 320 | 4, 216 | 3, 112 | 4, 206 | 3, 173 |
| 1863, the original | 5, 320 | 4, 216 | 3, 112 | 4, 206 | **4, 213** |
| 1866, the original | 5, 320 | **5, 310** | **4, 181** | 4, 206 | 4, 213 |
| 1866, here, 8 games | 5 to 7 | 4 or 5 | 4 to 9 | 4 or 5 | 3 |

**One built in the first year, three in four years:** 22 stations in all, for 22 to 29 here (since `obstacles` 1 for 19 to 24, [track-laying-rules-v1.md](track-laying-rules-v1.md)). What was wrong in the reading: the builder lays its pieces by `0x004a01a0`, which calls `0x00493cf0` straight (`0x004a02b5`) and never comes by the test. First the stubs and the way between them, then the stations, which stand on track that is joined by then and so pass theirs (`0x0040ef10`, called from `0x00403ef3` and `0x00404489`). The engine puts the two stations first and the track after them; what stands in the end is the same, and neither is asked.

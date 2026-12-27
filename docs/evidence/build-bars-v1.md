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
| **Other companies** | are asked the same as the player | the company is an argument of both |

**In the running game:** *Crossing the Alps* and *State of Germany* took the first station and refused the second, and track in the open got the words "Track MUST connect to your existing track." *Coast to Coast*, without the condition, took three stations apart from each other.

## In this engine

- **`build_bars` 1**, in the checkpoint of a new game of a map that bars anything of this, and with `save_state` 5 in a game that begins from such a save. **Kept games stay as they were.**
- **Track that joins nothing was refused on every map before, and is.** The hole was the station: two on open ground and a line between them passed. Now a station off the company's track is refused with `StationMustJoin` once the company has a station or track.
- The way that is left is the original's: one station anywhere, track out of it, and each further station on that track.
- **The window says it from the first day,** in the briefing and in the track tool: "On this map every new track and station must join your own."
- *Declared:* a line may be drawn from either side, as long as it joins the company's own at one end; what stands afterwards is the same.
- *Declared:* a station whose own track nothing joins is taken down with that track here, so nothing is left that binds.
- *Declared:* another company's builder puts both stations of a line before the track between them. It is not asked while it builds, and each of its later lines leaves its own railway anyway.
- *Go West!* keeps rules of its own in this engine, and does not have this one.

## No track, no stations, no trains

| | Condition | Read at | Maps |
|---|---|---|---|
| **No track** | `+0x4aa7` | `0x00433aa0`: the track tool does not open | *War Effort* |
| **No stations, towers or sheds** | `+0x4ab3` | `0x00434e20`, `0x005093e5` | *War Effort*, *Greenland Growing* |
| **No new trains** | `+0x4aa3` | `0x00433b00`: the purchase does not open | *War Effort*, *Greenland Growing* |

The original says "That action is not allowed in this scenario." Other companies were held to these before ([rivals-v1.md](rivals-v1.md)). Now the player is, with `TrackBarred`, `StationBarred` and `TrainsBarred`; a second track counts as track and a larger station as a station (*declared*). Read in the program, not tried in the running game.

## Other companies on the eleven maps: declared before it was run

2026-12-27. The computer's builder (`0x00402cb0`) begins a job (`0x00402e3a`), which puts an entry on the list at `+0x98` of the track's store. Then it lays a stub out of each new town, before any way between them (`0x00403111`). A stub on open ground begins with `0x00495660`, and that refuses where the map wants track to join **and either the company owns track or that list has an entry**. The list has one. So, read to its end, **on the eleven maps a company of the computer's can lay no line at all**, neither a first nor a later one: a later line begins with a stub out of the new town too.

- **The test:** *Southern Pacific* from its start in 1862, where five of the computer's companies stand with 5, 4, 3, 4 and 3 stations. Here they add some in every game: one in the first year and six in four, with seed 1. **In the original none of the five has more stations or track after 48 months than at the start.** One that has more refutes the reading.

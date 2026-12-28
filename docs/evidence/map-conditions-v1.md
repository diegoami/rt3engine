# The conditions a map can set, and which hold here

2026-12-27. The scenario's object has a word for each of the conditions that the original's editor offers (`RT3.lng` 2535 to 2563, explained in 2564 to 2590). They stand in the order of those texts from `+0x4a7f` on. Read in all 41 map files of the installation; the addresses are where the program reads them. Every word that has a text is named; five on two maps have none.

| Word | The original's condition | Maps | Here, for the player |
|---|---|---|---|
| `+0x4a7f` to `+0x4a93` | no trading in shares, none on margin, no issue of shares, of bonds, no bankruptcy, no change of the dividend | [money-and-shares-v1.md](money-and-shares-v1.md) | held |
| `+0x4a97`, `+0x4a9b` | locomotives not replaced, trains not retired | *Greenland Growing*, *War Effort* | held since `build_bars` 2 |
| `+0x4a9f` | what trains take on is locked | *Greenland Growing* | **not held** |
| `+0x4aa3` | no new trains | *Greenland Growing*, *War Effort* | held since `build_bars` 1 |
| `+0x4aa7` | no track | *War Effort* | held since `build_bars` 1 |
| `+0x4aab` | all track joins one's own | eleven, in [build-bars-v1.md](build-bars-v1.md) | held since `build_bars` 1 |
| `+0x4aaf` | a limited amount of track | five | held, `track_limit` |
| `+0x4ab3` | no stations | *Greenland Growing*, *War Effort* | held since `build_bars` 1 |
| `+0x4ab7`, `+0x4abb` | no hotels, taverns, post offices; no customs house | the same two; none | there are none to build |
| `+0x4abf`, `+0x4ac3` | no industry built, none bought | *Eastern China* and the same two | held |
| `+0x4ac7` | the chairman is not dismissed | seven | held |
| `+0x4acb` | the chairman may not resign | eleven | nobody can resign here |
| `+0x4acf` | nobody takes over another's chair | five | nobody can here, but by a merger |
| `+0x4ad3`, `+0x4ad7` | no company founded; no second one | six; 21 | held for others; the player has theirs from the start |
| `+0x4adb` | no mergers | six | held |
| `+0x4adf` | no bulldozer | *War Effort* | held |
| `+0x4ae3`, `+0x4ae7` | track, or stations, that a train visited are marked | none; *Greenland Growing* | **not shown** |
| `+0x4aeb` | the slow date: the game's days pass by the hour | *Greenland Growing*, *War Effort* | **not here**: only that their towns stand still |
| `+0x4aef` | nothing to do with money | the same two | **not here** |
| `+0x4af3` | no text: trains are filled up with cars that sow the land they pass | *Greenland Growing* | held since `rules` 12 ([how](seven-maps-v1.md#the-seeds-of-greenland-growing)) |
| `+0x4af7` to `+0x4b03` | no text; `+0x4af7` gives each building so many loads once, and no goods move by themselves | the same two | `+0x4af7` and `+0x4afb` since `first_loads` 1 ([how](standing-railways-v1.md)); on *Greenland Growing* no building has any loads |
| `+0x4b07` | others look at towns without rights as they begin | four | held |

**So every condition of the other 39 maps holds here,** or is about something this engine does not offer at all. What is missing is about *Greenland Growing* and *War Effort* alone. Those two are another kind of game: days that pass by the hour, no money, and one locomotive or a railway that stands. Both are offered now and were played to a medal with the mouse ([seven-maps-v1.md](seven-maps-v1.md#the-seeds-of-greenland-growing), [standing-railways-v1.md](standing-railways-v1.md)).

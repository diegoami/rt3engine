# Finding a town, ten views of one's own, and the next one by key (v1)

2026-12-31, for the gaps against the original ([#764](https://github.com/diegoami/rt3engine/issues/764), no. 7). Display alone: no rule, no order and no digest changed.

| Key | Original (`HotKeys/hotkeys.txt`) | Here |
|---|---|---|
| `F` | *Find City*: a window asks for the first few letters (seen, picture 14 of the comparison) | the same; the towns that fit are named while one writes, and *Enter* or *Go there* leads to the first |
| `Shift+0` to `9` | *Assign Camera View* | keeps the place, the zoom, the turn, the tilt, and whether it is the map or the 3D view |
| `0` to `9` | *Select Camera View* | goes back to it; one that was not kept says how to |
| `Page Down`, `Page Up` | *Next* and *Previous Train/Company/Station*, for what the lower pane is about | the same: the train looked at, the station in the list of stations, the company whose page is open |

**Declared**

- Letters that begin no town's name are looked for inside the names.
- In the train window the figures 1 to 9 are still its stops, so no view is called back there.
- The kept views are the game's: they stand in `<game>.views` beside it, and are there when it is opened again. Whether the original keeps them in its saves is not known. A game kept under another name begins without.
- One who watches a game has none of these.
- **`F` tilted the view until now.** `Home` and `End` do that, in place of `R` and `F`.

**Checked:** `window_find`, `keys` (its table, by which the menu lists the shortcuts); the window for the letters and the page of shortcuts looked at, at 640 x 480 (Track D's own session). In the real program, on Linux: a view kept, left, called back, and called back again after the program was closed and opened.

# Handover: fidelity (Track C)

2026-12-29. Branch `claude/track-c-fidelity`.

- **Green:** the whole suite on `6fd61338`: 2,168 passed, 0 failed, 3 ignored, baseline unchanged; 3 save-backed cases were not run. **The commits after it had no whole run:** `save_state` 11, the valley bridge as mended by play, `rivals` 13. Their own tests, clippy and fmt are clean.
- **Done and held against the original by play:** every building of a new game (`opening` 2), a bridge over a dry valley, a train chosen car by car. All 41 maps begin from the start screen.
- **Open, in this order:** 1. the whole suite on the head. 2. `rivals` 13 for new games, together with the next rule that moves them; it changed none of 32 games. 3. A drag that cannot cross should lay its track up to the edge, as the original's. 4. Whether *Poland* and *Italy* change with a wire (Track A). 5. Parts of buildings in campaigns begun by hand: 4 of 7 whole.
- **Rule numbers given out:** `rules` 12, `opening` 2, `money` 5, `save_state` 11, `rivals` 13 (new games have 12), `trains` 9, `freight` 5, `bridges` 3, `shared_track` 1, `weather` 1, `city_bonus` 1. **Free:** the next above each. `seats` was not used: *State of Germany* hangs on `rules` 12.
- **Trap:** `freight()` takes a lock; asked again inside a step while it is held, the game stands still.
- **Trap:** compare with the original from the same opening number, never by seeds: a seed here is not a seed there.
- **Trap:** a cargo's number in a save is its place in the list by name (Wool 41), not the `index` of its file, which is its picture.
- **Trap:** heights under track are taken in the middle of a piece, and slopes from the rails.
- **Trap:** a rule read in the program and not played can be off by one piece; two short runs showed it at once.

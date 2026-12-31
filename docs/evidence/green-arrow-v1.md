# The arrows beside a train's stops (v1)

2026-12-31, for the gaps against the original ([#764](https://github.com/diegoami/rt3engine/issues/764)). Display alone; the rule and what it costs are in [send-a-train-v1.md](send-a-train-v1.md).

- **As in the original** (seen, picture 02 of the comparison; `RT3.lng` 907): before each stop of the train that is looked at stands an arrow, green at the one it goes to and grey at the others (`TrainDetail.imb` 0 and 1). A click on a grey one sends the train there at once. Nothing is asked before.
- **Ours, and not the original's:** the help line says what it costs, that its goods lose worth and those aboard then pay nothing. At a stop where the train stands, or where it goes already, a click says so and does nothing.
- While a train stands at a stop the green arrow is at the next one. Until now the mark stood at the stop where it was.
- **The stops stand under the first line now.** Below the words about its speed and its cargo they had no room in the pane when there was much to say, and could not be seen. A long way shows five stops, the one it goes to among them.
- Where the game has one train alone, and for one who watches, the arrows only show the way.

**Checked:** `window_new` (a train on *Germantown* is sent back to the stop it came from, by its arrow), and the pictures looked at, at 640 x 480 and 1366 x 768 (Track D's own session). In the real program, on Linux: a running train of *Eastern Canada* sent back to Montreal by a click.

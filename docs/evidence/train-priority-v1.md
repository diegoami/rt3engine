# The priority of a train, a train that is stopped, and names (#693)

2026-12-28. What the original's list of trains can do and this game could not ([original-lists-v1.md](original-lists-v1.md)).

## The original

**Read** in the program 1.05, and what is marked so **seen** in the running game: *Spanish Mainline*, January to June 1876, four trains on one line.

| | |
|---|---|
| **Four priorities** | 0 stopped, 1 low, 2 normal, 3 high, at `+0xd8` of a train; a new one is normal (`0x004a74de`) |
| **A click on the button** | goes to the next, and from high to stopped (`0x004bfa71`; seen). The pictures are `TrainIcons.imb` 20, 22, 24 and 26: a stop sign, an orange triangle, a red one upside down, a green tree. After each comes the same pressed |
| **Who goes first** | the higher priority; then what is told in [several-trains-v1.md](several-trains-v1.md) (`0x004b2580`). A train on another company's track comes after all others whatever its own is |
| **Stopping one that runs** | it stands at once, where it is, with no way to brake (`0x004abdff`; seen). It holds no track, so others run through it (`0x004a7e10`) |
| **Stopping one at a station** | it unloads and loads to the end, and then stays (`0x004ab9f6`; seen) |
| **While it stands** | its upkeep goes on: four stopped trains and two stations took $82K down to $44K from January to May (seen). It keeps its goods |
| **Letting it go on** | from where it stands, from rest, when the track under it is free; with a low priority, for that comes next (seen) |
| **Other companies** | give all their trains the normal one (`0x00401997`, `0x004097aa`) |
| **The row** | says nothing of a stopped train but by the button. It does say *(Loading)*, *(Unloading)*, *(Servicing)*, *(Waiting for track to clear)*, *(Waiting for more cargo)* (`RT3.lng` 899 to 905) |

**Names.** Ctrl and a click on a row asks for one, of 30 characters at the most (`0x004accab`, `0x00506e08`). An empty one gives a train its number back. **A number alone moves the train to that place in the list** (`0x004ab730`). Read, not seen.

## Here

- `SetPriority {train, priority}`, `{"set-priority":{"priority":"stopped","train":2}}`: *stopped*, *low*, *normal* or *high*. Refused with `UnknownTrain`, and with `OneTrain` in a game of one train.
- `HeadFor {train, stop}` sends a train to another of its stops at once: [send-a-train-v1.md](send-a-train-v1.md).
- `NameTrain`, `NameStation`: `{"name-train":{"name":"The Flyer","train":2}}`. An empty name takes the name back. Refused: longer than 30 characters, with a character that cannot be written, and for a train a number alone, for its place in the list is not to be chosen here.
- **No rule asks for a name.** Rules, goals and digests go by the numbers, and by the names that stations get as they are built.
- **Games that nobody gave such an order are what they were:** nothing is written in the digest for a normal priority and no name, so no version was needed.
- **The window:** the original's button before each train of the list and in the train's own pane, with what it does on the help strip; *Unloading* and *Loading* as states of their own; a line in the log for each order. A stopped train says *Stopped*, which the original leaves to the button.
- **Rename** is a button in the pane of a train and at the foot of a station's sheet, where the original has Ctrl and a click. It opens a box in which the keys write, by the keyboard that the player has, and do nothing else until Enter, Esc or a button. What the player calls a train or a station is what the lists, the signs in the world and the log say from then on. In the row a name stands with a colon in place of the number and its bracket.
- *Declared:* unloading is the first part of a stand at a stop and loading the rest, each as long as its own work takes ([train-movement-v1.md](train-movement-v1.md)).
- **The lowest place for a train on another company's track has no case here** and is not made: no track of the player's or of another company may join another's (`Refusal::OthersTrack`), so no train ever runs on any. In the original tracks can be shared: [shared-track-v1.md](shared-track-v1.md).
- **Not made:** the place in the list; the famous trains' star.

Tests: `crates/engine/tests/train_priority.rs`, `crates/rt3play/tests/window_priority.rs`.

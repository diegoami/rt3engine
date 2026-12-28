# Caboose and dining car (v1)

2026-12-28, the third of the [things that were missing](manual-against-engine-v1.md). **A train can take a caboose and a dining car along, told stop by stop, as in the original.** Each takes the place of a loaded car.

**Seen** in the running original 1.05, *Germantown*, August 1860 to January 1861, on the one train of the player's. **Read** in the program where an address stands.

## The original

| Question | Answer | How it is known |
|---|---|---|
| **Where is it said?** | On the page of a train's cargo, a box each, for the stop the page is about or for all. Bits 5 and 4 of byte `+0x28` of the train's order for the stop | seen; both bits were in the save after both boxes were ticked for all stops |
| **What place do they take?** | Eight cars are the most a train has. With one box the most goes from 8 to 7, with both to 6, and the least with it | seen, `0x004bbed0` |
| **When are they on the train?** | They are put on as it leaves a stop, as that stop says, and taken off at the next with the other cars. A train under way that is told so has neither until it leaves its next stop | read (`0x004acaf0`, `0x004adde0`), seen: none in the save made at once, both in the one after the next stop, behind the goods: *tank car, dining car, caboose* |
| **What does the caboose do?** | The danger of a breakdown is halved | read (`0x004ac6ad`), and the game says so (`RT3.lng` 1457) |
| **What does the dining car do?** | Passengers pay 1.2 times as much on arrival, and nobody else. Who gets on does not ask for it | read (`0x0041bf90`, `0x0041cc3f`), and the game says so (1458). **Not measured:** no passengers travelled in the two games that were let run for it |
| **What do they weigh?** | 7 tons, 13 from 1850, 27 from 1900 and 53 from 1950: more than an empty boxcar of the time (5, 10, 20, 40) and twice as much as a passenger car | the last word of each `.car` |
| **What do they cost?** | Nothing but their weight and the place | read: no price is asked |
| **Do the other companies use them?** | **None.** In 1,695 saves and on all maps no train of anybody has either | counted |

**So the caboose is no gift.** It weighs, and a light train is slower with it and burns more.

## As built

- **`add-cars`** is an order: `{"add-cars": {"caboose": true, "dining": false, "station": null, "train": 3}}`, for one of the train's stations, or with `null` for all, which takes back what single ones were told. No number in a game's record: a game without the order is what it was.
- **The most and the least** go down with them, and up again when they go. What a train has loaded already stays aboard, and the two are put on behind it, as the program does.
- **What the passengers will bring** is shown with the fifth more as soon as they are aboard.
- **A save that is taken over** keeps what its trains were told, and what they have with them (`save_state` 9). Kept games that began from a save on 8 or older go on without.
- **The window** has the row *Takes along* with *Caboose* and *Dining car* below the numbers of cars. The words of the train's pane name them.
- *Not here:* the two cars are not drawn behind the train, neither in the world nor in the list. The bot does not use them.

## Checks

`crates/engine/tests/pull.rs` (weights by the year, the danger halved, six cars for eight, both ways and one, replay), `crates/engine/tests/express.rs` (a fifth more for passengers alone, in two games that are the same otherwise), `crates/rt3play/tests/window_express.rs` (by mouse), and the order's text in `session_cmd.rs`.

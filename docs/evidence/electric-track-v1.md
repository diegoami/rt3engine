# Electric track (v1)

2026-12-28, the first of the [things that are missing](manual-against-engine-v1.md). **Track can be laid with a wire, and a wire can be hung over track that stands.** Electric locomotives go only where it hangs all the way; that rule was here before, for the wire that some maps have.

**Seen** in the running original 1.05: a save of *Germantown* whose date was set to August 1910, with 164 pieces of track of the player's. **Read** in the program where an address stands.

## The original

| Question | Answer | How it is known |
|---|---|---|
| **Since when?** | **1904.** Before it the track pane has neither the switch nor the button. The first electric locomotive, *2-D-2*, is of the same year | read (`0x0050dc46`), seen: absent in 1860, there in 1910 |
| **How is it laid?** | A switch in the pane, *Electric Track: Off* or *On* (`RT3.lng` 2046). New track has the wire then, single or double | seen |
| **And over track that stands?** | With the switch on, a drag along one's own line; or the button with the lightning, *Electrify all non-electric track* (3114), which asks first (3837) | seen, both |
| **What does it cost with new track?** | $600 a piece more on one track, $999.60 on two, whatever carries it, times the level's part and the events' effect on all track. The effect *electric track cost* changes nothing | read (`0x0048abf0`), corroborated by what maps record ([track-laying-rules-v1.md](track-laying-rules-v1.md)) |
| **And later?** | 1.5 times the difference | **seen**, to the dollar: all 164 pieces **$162,360**, 17 of them by a drag **$16,830**: $990 each, which is 600 × 1.1 × 1.5 on that level |
| **What does it cost to keep?** | It counts among what the track stands at, of which 5 % a year is upkeep. No bill of its own | read (`0x0049ae00`) |
| **Can it be undone?** | The drag can, and gives all of the money back. The button's work cannot | seen |
| **What gets it?** | A bridge or a tunnel as a whole, wooden ones too. Track that has it is left out | read (`0x004915e0`) |
| **Which locomotives are on sale?** | The electric ones too, from their year. Bought for a route with a gap in the wire they are refused (3087) | seen with a wire; the refusal read |
| **Do the other companies lay it?** | **Only if nothing but electric locomotives is on sale** (`0x004078a0`, `0x00402d5f`): the search for the best one leaves electric ones out while it finds another. **That happens on none of 40 maps** in the first 60 years, by their own terms | read, and counted here |

## As built

Two orders, and no number in a game's record: a game without them is what it was.

- **`lay-track` with `electric: true`,** and **`electrify`** with the stretches of the company's own track that get a wire. `Session::check_wire` says before what it comes to, `Session::all_track` names all of it.
- **Price, book value, upkeep, the count of electric pieces** for a map's goals, taking down, selling and merging, and the undo go by the same code as a second track. The two sums seen above come out here on the original's own save: 164 pieces, $162,360, and after its drag 147 left for $145,530.
- **An undo is refused** while an electric train runs under what it would take away.
- **The window:** *Electric* with *On* and *Off* in the track pane from 1904 on, and beside it *All*. A click on a line of one's own, or a drag along it, asks first, as for a second track. With *Double* on too the second track comes first, and the wire with the next click. The masts and the wire stand along it where the graphics card draws, held beside the original with drags both ways, on double track and at a joint ([gpu3d-v1.md](gpu3d-v1.md#tunnels-and-electric-track)).
- *Declared:* what the button hangs can be undone here, like everything that was built last.
- *Declared:* electric locomotives are on sale once the company has any wire, as before. The original shows them always.
- *Declared:* only in games with the original's prices of track. *Go West!* ends long before 1904.
- *Not here:* the other companies never lay any, and the program would not on any map either. The bot does not know of it yet.

## Checks

`crates/engine/tests/structures.rs` (price at once and later, 1904, bridges, books, taking down, undo, replay), `crates/engine/tests/standing.rs` (a train that is refused, sent, and kept from an undo), `crates/engine/src/pieces.rs` ($990), `crates/rt3play/tests/window_structures.rs` (all of it by mouse), and the order's text in `session_cmd.rs`.

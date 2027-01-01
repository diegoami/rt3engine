# Sending a train to another of its stops at once

2026-12-31, for [#764](https://github.com/diegoami/rt3engine/issues/764). Read in the program of 1.05 and **measured in the running original**, by clicks and saves before and after.

Beside each stop of a train is an arrow, green at the one it goes to. "Click on a gray arrow to force the train to change its path immediately and head to that station" (`RT3.lng` 907). It costs a good part of what is aboard.

## What the original does

| | How it is known |
| --- | --- |
| **The train goes there at once,** and from there on through its stops as they stand. The click sets the stop and looks for the way (`0x00514aa0`, `0x004b2f00`, `0x004ad260`) | measured |
| **It turns where it stands,** on the open line, and keeps its speed: 12.2 miles an hour before, 12.7 twenty hours later, the other way | measured, and seen |
| **Each car keeps 0.91 of what it had left,** with every click that changes the stop (`0x0041b9e0`) | measured: 0.98344, 0.89493, 0.81438 |
| **Goods are priced anew for the new stop:** the price there times the loads, less what they were worth where they were loaded. The terms of the level and of the towns, which are in the first price, are not in this one | measured: clothing worth $12,457.5 at first is worth $8,256.0 when it is sent back and on again |
| **Where it came from they bring nothing** | measured |
| **Passengers, mail and troops bring nothing any more,** wherever the train goes, not even at the stop they boarded for | measured for passengers: $25,049 to 0, and 0 still when it is sent to their stop again. Mail and troops go by the same test |
| A train that stands loading leaves at once with what it has | measured |
| The stop that the train goes to already: a click does nothing | measured |

**The numbers** are from two saves. *British Isles*, February 1829: a train with clothing from Bath, on its way to Gloucester; sent to Bath, and to Gloucester again. *Italy*, spring of 1946: a train with passengers, livestock, goods and plastic from Naples to Rome; sent to Naples, and to Rome again. The saves are private.

## In rt3engine

An order, `{"head-for":{"stop":1,"train":2}}`: the stop by its place among the train's stops, from 0. It is in every game, kept ones too, for no rule changes before it is given.

- **As above:** the way from where the train is, turning there; the speed; the 0.91; the new price; nothing for passengers, mail and troops, and nothing where goods came from. A train that stands at a stop leaves it at once.
- **Refused:** no such train or stop, a train without stops, the stop it goes to already, the one where it stands, and one that no way leads to from there. For an electric train that is also a way without a wire.
- A train that the player has stopped takes the order and goes there once it may run.
- **For a client:** `Session::bound_for` says which arrow is green, `check_head_for` whether an order would be taken. **The arrows are not in the window yet.**
- **Not followed:** what the original does at a click on the stop where the train stands. Here it is refused.

Tests: `a_train_sent_to_another_stop_turns_and_its_load_loses`, on the first of the two saves with the original's numbers; `a_train_goes_on_from_the_stop_it_is_sent_to`, with three stops. **Tried beside them:** in *Britain* of 1851 and *Crossing the Alps* of 1896 trains were sent about at random for 260 days, 148 and 237 times. A replay came to the same state.

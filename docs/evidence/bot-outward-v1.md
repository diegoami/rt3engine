# Version 15 of the bot: all places of a town by one search

**Status: on trial. It is not in use.** The condition below was written and pushed before the first of its games.

## What was wrong

Before it lays a line the bot compares up to six places for a station at the one town with up to six at the other. Versions up to 14 look at each pair by itself, in haste, and give up after 40,000 states. Every twelfth of the looks that gave up was let go on without its bound (version 14, seed 465): **on *Chicago to New York* 455 of 512 find a way, on *Dutchlantis* 182 of 262, on *Rhodes Unfinished* 11 of 14** ([#783](https://github.com/diegoami/rt3engine/issues/783)). So the bot leaves out lines that it could lay, most of all from its greatest cities, and pays for it with the longest waits of a game: 38 s for one proposal on *Chicago to New York*.

Two reasons thought of before were measured and refuted: houses do not shut the ends in, and water does not cut them off.

## What version 15 does

It searches outward from one place to all places of the other town at once, with no bound to the states (`route::find_routes_to`, `Session::ways_to_places`, `Player::cheapest_outward`). Once a way to one is found, the search goes on only for as much more as it would cost to cross the town. Where a town has one place alone, its station, the search starts there. Everything else is version 14.

**What was seen while it was built,** on seed 465, which therefore judges nothing: on *Chicago to New York* the comparisons took 234 s in all with version 14 and 10 s with version 15, and 176 of 243 found nothing where 15 of 55 do now. A first form went on for half as much again as the first way cost; that was slow on *Dutchlantis* and was changed before any trial. The medals of five such games were seen: silver, silver, gold, silver, and gold with the first form.

## The trial

*Written before any game of it was played.* Commit `0548e214c8d8af3a171af245e3c1bd8ba48d9be9`, version 14 by `objective` against `objective-15`, 34 maps, seeds 469 to 472: 136 pairs ([the list](bot-trials/outward-games.txt)). Nothing is looked at before all of them are played.

**The medals bear it if all of this holds:** worse in no more than two pairs more than better; points (gold 3, silver 2, bronze 1) no more than 3 % fewer; no more than one company more lost.

**The time bears it if** the longest wait for a first choice, over the 34 maps with seed 473, each game alone on one core, is no more than a third of version 14's. The aim is 3 s at the worst; it is told whether that is reached. Where a question falls differs between the versions, since the games do.

**It comes into use if both hold.** If one alone does, both are told and it is not chosen here.

Told beside it: how many lines a game gets, and how long a whole game takes to think.

Version 14 is to play on as it was: its 34 games with seed 465 have to end in the same digests as before the search was changed.

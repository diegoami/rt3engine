# The bot where the map binds track together (v1)

2026-12-27, #554. The original binds the company's track together on 11 of its maps (Track C, `build_bars`): once the company owns
a piece, new track begins at its own, and a station on open ground is refused. The bot used to build both stations of a line first
and the track between them, and to look at a town by building there and taking it back. Both are refused there now.

## How it builds there

- One station on open ground, once. Every line begins at a station or a line of its own and ends open, past the place of the next station, which
  is then put on it (`Session::way_to_stretch`, `BuildStationOnTrack`). A line that came out too dear is taken back with its stations.
- Lines that join nothing of its own are not reckoned. A line the goal asks for that lies apart is led to first, to the end that is cheaper to come to.
- It looks at towns from afar: the houses a station would reach, as its preview shows them, and the price and the amount of each cargo there, as the original's
  map of cargo gives them (`Session::goods_round`).

## What is measured, and how it is judged

*Written before any of the games compared here was played.* Played before this was written, to see that it works, and used for no figure: seed 7 on
six of the maps, and *Crossing the Alps* and *Germantown* without the rule.

- **On the ten maps with the rule here** (*Go West!* has rules of its own in this project, which the bot does not play): seeds 7 to 10, the bot of `main` on `main`, against the
  new one on Track C's rule. **A measurement, not a condition:** it is the original's rule, and the old way is refused there.
- **On the other maps of the bot's list** the same seeds, with the old way against the new one (switch `RT3_BOT_JOINED`), both on Track C's branch. The new way takes the old one's place
  everywhere if, by medals (gold 3, silver 2, bronze 1), it is worse in no more games than it is better in, and no more than one company more is lost. Otherwise it is used on the
  maps with the rule alone.

**Stopped and begun again, 2026-12-27, 20:21.** 27 games of the new bot on the ten maps were played when Track C found a second rule of the original that this project did not hold: no plain track where the ground along
a piece is steeper than 0.8 rad. It comes with the same change, and lines in the mountains go otherwise under it. So the games of the new bot begin again on the engine with both rules, and those 27 decide nothing. They were
looked at: 26 points, against 20 of `main`'s bot in the same games, nobody lost. The games of `main`'s bot stand, for nothing changes in them. The condition for the other maps stays as it is; none of their games had been played.

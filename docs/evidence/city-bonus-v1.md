# The bonus of a city that wants to be connected (v1)

2026-12-28. The original has it on every map. **It is built here as `city_bonus` 1, and no new game has it yet:** it is to come with the other changes of the rules for new games. It came up while looking at what counts as connected ([shared-track-v1.md](shared-track-v1.md)).

**What a player sees.** Now and then a city offers money to the first railroad that connects it: *"%1 has offered a %2 bonus to the first railroad to connect to it!"* (`RT3.lng` 264). The sum stands behind its name on the main map from then on, as in *Terre Haute ($100K)*. Whoever connects it first gets it (340), a rival too. A player can switch the message off, not the bonus (1931).

| What | How it is known |
|---|---|
| **When:** as a month is worked off, but not in February, March, August and December; not before July of the first year; never on a map with the slow date | read (`0x0040a6d0`, `0x00422100`) |
| **How likely:** in 10,000, (50 − the years from 1860, either way) × (95,000 / the map's width in terrain cells) / 70, all in whole numbers. So most in 1860, and none before 1811 or after 1909 | read (`0x00422140`; the width is `+0x2155`, set at `0x00448484`) |
| **Which city:** any with the same chance, of those that are no region, offer nothing, have paid none before, and are connected to no other yet | read (`0x00422196`) |
| **How much:** a whole number of $100,000, by the city's size: 1 to 3 up to a size of 80, 2 to 4 up to 100, 3 to 5 up to 130, 4 to 6 above | read (`0x00422283`) |
| **Who gets it:** when track or a station is there to stay, each city that offers something is looked at. It is paid where a station that covers it hangs together by track with one that covers another city. Both may be anybody's, and so may the track; the company of the station that covers the city is paid | read (`0x004358d0`, `0x00420030`, `0x00420280`) |
| **Where it goes in the books:** *misc. revenue* | read (`0x0042a080`, line 4); text 2847 says the same |
| **A city pays once** and offers nothing again | read (`+0x302`) |
| **A station alone is not enough:** the player is told that it must be connected to another city (2921) | read |
| **Paid the moment the station stands:** $100,000 for *Terre Haute* | seen, *Germantown*, February 1860 |

**What it is worth.** $100,000 to $600,000 a time, to a company that often has less than that in its first years. By the rule 0.21 offers a year in 1860 on a map 256 cells wide, 0.09 on one of 576, and 0.05 on the widest, of 1,024.

**Counted in the original.** It ran *Ireland* (256 wide, from 1865) without orders:

| Until | Open offers |
|---|---|
| May 1868 | none |
| January 1869 | *Londonderry* (size 66) $300,000, *Lifford* (25) $300,000 |
| January 1872 | those and *Monaghan* (47) $200,000 |

Three in the seven years to 1872, where the rule expects 1.2; one run is too few to tell more. The sums are within 1 to 3. *Germantown* (576 wide) had two open after ten years, $100,000 each, at sizes 29 and 18.

## As built

`engine/src/session/bonus.rs`, field `city_bonus` 1 in a game's record.

- **The offers** come right after the map's events of the month's end. They have a stream of numbers of their own, from the game's seed, so that no other draw of the game moves. Twelve games of twenty years on *Ireland* made 49; the same draws reckoned apart from the engine give 49 too, and 35 on the average of many seeds.
- **The payment** is looked at in the first tick after track or a station was placed, before the map's own events look, and after any other company built. From then on no undo reaches the track. Player and others are paid alike, in cash and *misc. revenue*. In the first three years of a *Germantown* where every city was made to offer something, each first line of the four others was paid for at both its ends.
- **With shared track** (`shared_track` 1) a way over another's line counts, as in the original. Without it no line is joined to another's.
- **The window** has the sum behind the city's name, *Terre Haute ($100K)*, and tells of an offer, of a payment to anybody and of a station that is not enough, in the original's words where the installation has them. The log keeps them as it does all news.
- **A save's offers are taken over,** and which cities have paid, in a game begun by `save_state` 8 (not in use yet): *Springfield* and *Terre Haute* in a save of *Germantown*. Which cities the player was told about is not: that message may come once more.
- *Declared:* the messages lie in the corner and do not stop the game, and there is no switch for them.
- *Not built:* the bot does not look for such cities (`Session::city_offers` has them).

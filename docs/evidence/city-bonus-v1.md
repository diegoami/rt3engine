# The bonus of a city that wants to be connected (v1)

2026-12-28. **The original has it on every map, and this game does not have it at all.** It came up while looking at what counts as connected ([shared-track-v1.md](shared-track-v1.md)). Nothing is built.

**What a player sees.** Now and then a city offers money to the first railroad that connects it: *"%1 has offered a %2 bonus to the first railroad to connect to it!"* (`RT3.lng` 264). The sum stands behind its name on the main map from then on, as in *Terre Haute ($100K)*. Whoever connects it first gets it (340), a rival too. A player can switch the message off, not the bonus (1931).

| What | How it is known |
|---|---|
| **When:** as a month is worked off, but not in February, March, August and December; not before July of the first year; never on a map with the slow date | read (`0x0040a6d0`, `0x00422100`) |
| **How likely:** in 10,000, (50 − the years from 1860, either way) × (95,000 / a size of the map) / 70. So most in 1860, and none before 1810 or after 1910 | read (`0x00422140`). The size is the word at `+0x2155` of the map; **which it is is not settled**, its columns of terrain are likely |
| **Which city:** any with the same chance, of those that are no region, offer nothing, have paid none before, and are connected to no other yet | read (`0x00422196`) |
| **How much:** a whole number of $100,000, by the city's size: 1 to 3 up to a size of 80, 2 to 4 up to 100, 3 to 5 up to 130, 4 to 6 above | read (`0x00422283`) |
| **Who gets it:** when track or a station is there to stay, each city that offers something is looked at. It is paid where a station that covers it hangs together by track with one that covers another city. Both may be anybody's, and so may the track; the company of the station that covers the city is paid | read (`0x004358d0`, `0x00420030`, `0x00420280`) |
| **Where it goes in the books:** *misc. revenue* | read (`0x0042a080`, line 4); text 2847 says the same |
| **A city pays once** and offers nothing again | read (`+0x302`) |
| **A station alone is not enough:** the player is told that it must be connected to another city (2921) | read |
| **Paid the moment the station stands:** $100,000 for *Terre Haute* | seen, *Germantown*, February 1860 |

**What it is worth.** $100,000 to $600,000 a time, to a company that often has less than that in its first years. *Germantown* had two such offers open after ten years, *Springfield* and *Terre Haute*, $100,000 each. How many come in a game is not counted: the saves at hand would tell it.

**What it touches here:** the player's and the rivals' money on every map, the words at a city's name, one message and one line in the log, and the bot, which could go for such a city. It would need a number of its own.

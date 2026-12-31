# Famous trains: what the original does

2026-12-31, for [#764](https://github.com/diegoami/rt3engine/issues/764). Read in the program of 1.05 and held against saves of it. **Not played yet, and rt3engine does not have the rule.**

A train that beats its company's record of speed gets a name and a star, and passengers who board it pay a fifth more from then on.

## When a train becomes famous

It is looked at as a train comes to a station that is its stop, not to a service tower or a shed (`0x004ae250`, from `0x004ae62c`). All of this has to hold:

| | Where |
| --- | --- |
| It is not famous yet | the train's `+0x1a1` |
| **Its mean speed since the last such look is above its company's record.** The mean is over every step in which it moved, each counted the same: time, not distance | the train's `+0x199`, with the count of steps at `+0x19d` (`0x004b1065`); the company's `+0x347` |
| **It beats the record by more than 5 miles an hour,** or by more than 10 where the record stands at 100 or above | `0x004ae6b3` to `0x004ae6f9` |
| It has at least one car with cargo of the express kind (passengers, mail, troops) | the train's `+0xfb`, counted as cars are coupled (`0x004a9cfe`) |
| The map does not have the slow date | the scenario's `+0x4aeb` |

Then its mean speed becomes the record. **One that is above the record, and not by enough, changes nothing.** The mean begins anew after each look.

## Whose record

**Each company has its own.** A new company begins with half the top speed of the fastest locomotive on sale on that day, and 10 at the least (`0x00428634` to `0x004286f7`). It is never lowered, and new locomotives do not raise it. A company that stands on a map as the game begins has the record that the map's file holds.

Other companies' trains become famous by the same rule. Nobody is told of theirs: the window comes for the player's company alone (`0x004ae719`).

## The name

`0x004a90d0` makes it of the nearest town that is not gone and one of five words by chance: *Bullet, Zephyr, Rocket, Cannonball, Flyer* (`RT3.lng` 281 to 285). A train that the player had given a name before keeps that (`+0x1ce`, bit 1). The window (255) offers the name to be changed. A switch in the settings keeps the window away; the train is famous all the same (1929, 1930).

## What it brings, and for how long

**Passengers that board pay 1.2 times the fare** (`0x004679b6`), settled as they board; mail and freight pay as before. The dining car's fifth is reckoned as they are paid (`0x0041bf90`), so a famous train with one brings 1.44 times.

**It lasts as long as the train.** Three places write the mark: a new train begins without it (`0x004a767b`), the rule sets it (`0x004a90e3`), and the window for buying a train can hand it on with the name (`0x0051284c`). No place takes it away. So another locomotive in the same train, or another owner after a merger, should leave it. That is read, not tried.

## Against saves of the original

| Save | Records of the companies |
| --- | --- |
| *Germantown*, `g1`, January 1851 to January 1859 | 20.00 for all five in each of the nine saves. On their way some trains had means of up to 24.0, which is not enough |
| The same, January 1860 | 20.00 for four, and **25.20 for the one with a famous train** |
| *Crossing the Alps*, 1884, 1890, 1896 | 37.50, no famous train |
| *Britain*, July 1845 | 31.72 with two famous trains, 28.74 with one, 26.17 with one |
| *South East USA*, after ten years | 93.00 for the three companies of the map, 17.85 for one founded in the game; no famous train |

The record of 25.20 is 5.20 above 20.00, as the rule asks for. **Not seen in any save:** a famous train in a company whose record is still the first one, which would refute the rule.

## Open

- The purchase window that hands a name on: when it does.
- What a player sees when the locomotive of a famous train is changed.
- Whether a mean is kept over a stop at a tower. By the reading it is.

## Reproduce

The addresses are those of `RT3.exe` 1.05; `objdump -d -M intel` shows each place. The fields of a save are read at the offsets above, with `rt3_kit::save::from_bytes_or_why`.

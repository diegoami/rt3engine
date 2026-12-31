# Famous trains: what the original does

2026-12-31, for [#764](https://github.com/diegoami/rt3engine/issues/764). Read in the program of 1.05 and held against saves of it. rt3engine has the rule since `trains` 11 ([below](#in-rt3engine)). **Not played in the original yet.**

A train that beats its company's record of speed gets a name and a star, and passengers who board it pay a fifth more from then on.

## When a train becomes famous

It is looked at as a train comes to a station that is its stop, not to a service tower or a shed (`0x004ae250`, from `0x004ae62c`). All of this has to hold:

| | Where |
| --- | --- |
| It is not famous yet | the train's `+0x1a1` |
| **Its mean speed since the last such look is above its company's record.** The mean goes by time, not by distance: its speed is added after every step, and a step is a slice of time, of 40 minutes at the most above 180 miles an hour, 50 above 150, 70 above 100 and 85 above 70 (`0x004b1213`) | the train's `+0x199`, with the count of steps at `+0x19d` (`0x004b1065`); the company's `+0x347` |
| **It beats the record by more than 5 miles an hour,** or by more than 10 where the record stands at 100 or above | `0x004ae6b3` to `0x004ae6f9` |
| It has at least one car with cargo of the express kind (passengers, mail, troops) | the train's `+0xfb`, counted as cars are coupled (`0x004a9cfe`) |
| The map does not have the slow date | the scenario's `+0x4aeb` |

Then its mean speed becomes the record. **One that is above the record, and not by enough, changes nothing.** The mean begins anew after each look, and goes on over a stop at a tower (measured in *Italy*: 23.5 over 1,285 steps before one, 22.2 over 1,365 after it).

## Whose record

**Each company has its own.** A new company begins with half the top speed of the fastest locomotive of that day, and 10 at the least (`0x00428634` to `0x004286f7`). One that an event of the scenario puts on sale does not count: *Germantown* begins with 20, of the *Baldwin*'s 40, though its *Firefly* makes 58. It is never lowered, and new locomotives do not raise it. A company that stands on a map as the game begins has the record that the map's file holds.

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
| *South East USA*, after ten years | 93.00 for the three companies of the map. 17.85 for the one founded in 1835, which began with 12.50 (of 25): 5.35 more, by a train that is gone since |
| 387 other saves, most of *British Isles* and *Germantown* | 12.50 for 962 companies, of the *Planet*'s 25, and 20.00 for 107. **All 13 companies with a famous train are above such a beginning:** at 17.63, 25.20 (the same train in 11 saves) and 27.33 |

The record of 25.20 is 5.20 above 20.00, as the rule asks for. **Not seen in any save:** a famous train in a company whose record is still the first one, which would refute the rule.

## In rt3engine

Since `trains` 11 (2026-12-31), for new games of maps and of saves; a game kept with an earlier version goes on without. `crates/engine/src/session/famous.rs`.

- **As above:** the record of each company, by how much it is beaten, the express car, the slow date, the name, the fifth more for those who board. The name is the train's until the player gives another, by the same order as ever. A merger brings the train with its name.
- **From a save** come the record of the company, the famous trains with their names, and the mean speed of those on their way. So the page before such a game no longer names them as lost.
- **Declared:** the mean is over our ticks, without the last one, in which the train arrives. Time in which it stands does not count. The word of the name is drawn from the game's seed, the tick and the train.
- **Not taken over:** the record of another company that has no railway in the save. It begins with that of the day.
- **For a client:** `TrainStatus::famous`, `Session::train_name`, `Session::fames` (which train, when, how fast) and `Session::speed_record`. **No window and no star are drawn yet;** the name stands in the lists.

**How often, beside the original:** from *Germantown*'s save of February 1850, ten years with twelve seeds. Nothing was tuned.

| | Famous trains in ten years | Records then |
| --- | --- | --- |
| the original, one game | 1 | 25.20 |
| here, twelve games | 12: none in five, one in three, two in three, three in one | 25.1 to 28.0 |

Test: `a_record_makes_a_train_famous_and_its_passengers_pay_more`, on a save of *Britain* with 32 trains.

## Open

- The purchase window that hands a name on: when it does.
- What a player sees when the locomotive of a famous train is changed.

## Reproduce

The addresses are those of `RT3.exe` 1.05; `objdump -d -M intel` shows each place. The fields of a save are read at the offsets above, with `rt3_kit::save::from_bytes_or_why`.

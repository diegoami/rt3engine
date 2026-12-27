# A page for the window's help: how long things last and what they cost (proposal)

2026-12-27, [#556](https://github.com/diegoami/rt3engine/issues/556). The bot reckons with these numbers and the window tells them to nobody ([fair-play-v1.md](../evidence/fair-play-v1.md), the
third point). So that a person at the window knows what the bot knows, the help should have them. Proposed text first; then where each number is from, and what the original's own manual tells. Nothing
of the window is changed by this page.

## The text

> **How long things last**
>
> **Passengers** wait at a station for 72 weeks, **mail** for 62 and **troops** for 102. A year here has 48 weeks. Then they give up. *(Mail waits longer where there is a post office.)*
>
> **Goods** that nobody fetches spoil. For most of them it is about 3 in 10 in a year at the start of a game, and slowly more from its sixth year on. Milk and the like go faster.
>
> **An old locomotive costs more.** Each year adds to its upkeep: after 5 years it costs 1.4 times what it did when new, after 10 years 2 times, after 20 years 3.2 times. Without oil it costs three times that.
>
> **At a stop** a train of eight cars takes about 22 days to load and 28 to unload in 1850, and a third of that from 2000 on. Shorter trains are quicker. One that comes empty has nothing to unload.
>
> **What a load brings** goes by the level you chose: the difference in price between the two places, times 1.37 on *Easy*, 1.13 on *Normal*, 1.03 on *Hard* and 0.93 on *Expert*.

## Where each number is from

| Number | From | How sure |
| --- | --- | --- |
| 72, 62 and 102 weeks; the post office | [express-v1.md](../evidence/express-v1.md#waiting) | the weeks corroborated in saves, the post office read |
| 48 weeks a year | four a month, as the engine counts them | as the engine has it |
| 0.3 of a pile a year, to 0.6 from the twentieth year on; over a factor each cargo has | `waste_rate`, `crates/engine/src/freight/cells.rs` | read; what the factor is for each cargo has to be looked at before *milk and the like* is said |
| Upkeep times (1 + 0.04 × age)², three times that without oil | `older`, `crates/engine/src/pull.rs` (`0x004aead0`) | read; the four years of upkeep in the books of *Poland*'s map have steps that fit it |
| Loading 5.6 days for the first car and 2.4 for each further, unloading 2.4 days and 3.2 a load, times 1 in 1850, 0.78 in 1900, 0.33 from 2000 | `at_the_station` and `quicker`, the same file (`0x004adf30`, `0x004ac6d0`, `0x00434130`) | read; the original varies the unloading by a quarter either way |
| 1.37, 1.13, 1.03, 0.93 | [difficulty-v1.md](../evidence/difficulty-v1.md) | read, and corroborated on *Normal* |

## What the original's manual tells

Looked for in its 48 pages (`manual.pdf` in the installation), by its text. It tells all of this **in words and nearly none of it in numbers**: that a passenger goes home after some time and is then less
willing to travel; that a post office lets mail wait longer; that milk and produce spoil quickly and coal, iron and lumber do not mind; that a locomotive costs more to keep as it gets older. The one number
it gives is that a load brings 10 % less on *Hard* and 20 % less on *Expert*; the table above comes to 9 and 18 % less than *Normal*. It says too that a town's customers pay up to 10 % less once its station is 20 years old.

So a person who has the manual knows that these things are so, and not how much. The page would make both players equal by telling, as the orchestrator prefers it. The other way is to have the bot learn them from its own
stations and trains.

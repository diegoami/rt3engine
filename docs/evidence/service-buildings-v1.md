# Service towers and maintenance sheds (v1)

2026-12-26. Implemented in `engine::services`, `engine::session::services`, `rt3play::host::services` and `rt3ctl::player::services`.
Claim levels: *text* is the manual or `RT3.lng`; *read* is the program, vanilla 1.05, not run for this; *measured* is counted in the saves of a game of the original, g1 of [rivals-observed-v1.md](rivals-observed-v1.md).

**2026-12-27:** a tower or a shed also counts as a large station for those who choose where to travel, and ends the travel between two stations that it both reaches ([income-of-a-line-v1.md](income-of-a-line-v1.md#a-tower-is-a-large-station-to-those-who-travel)). The guide and the scripted player place it with that in mind.

## In the original

| | Level | Where |
| --- | --- | --- |
| **A station gives a train nothing.** Trains that pass a tower or a shed stop at it by themselves when they are low | text | manual, *Support buildings* |
| A tower gives water and sand, a shed oil | text, read | `RT3.lng` 3764 to 3767; `0x004b10d0` |
| Below 0.6 of water or sand a train looks up to 14 pieces of track ahead for a tower, below 0.6 of oil for a shed; not past a junction | read | `0x004b0310`, `0x004a7a30` |
| **At a tower** it halts 4,320 minutes, fills water and sand together, up to 14,400 by the lower of the two, and halts 4,320 again. The halts come on top of the braking | read | `0x004acf90`, `0x004b10d0` |
| **At a shed** it halts 7,200 minutes, fills up to 18,720, and goes on at once. *Corrected: this said 4,320 before and after, as at a tower* | read | `0x004ad020`, `0x004b10d0` |
| The filling, not the halts, takes less in later years | read before | [train-movement-v1.md](train-movement-v1.md) |
| **$30,000 and $100,000**, and 5 % of that a year with the stations | the installation's `.bca`; text 1307 and 1317 | |
| It stands on plain track of the company's: no bridge or tunnel, and no building and no junction on that piece or the ones beside it | read | `0x00417b40` |
| A tower needs track of at most 5.5 % as the game shows it, and ground about it from 42 under the rails to 12 over them. **A shed does not, nor a station** | read | `0x004197e0` |
| A tower or a shed can be a stop of a train's route, with Ctrl | text 2989 | |
| Dry, a steam train runs at half speed; without sand a climb counts twice; without oil it breaks down three times as often and costs three times as much to keep | read before | [train-movement-v1.md](train-movement-v1.md) |

**Correction.** [track-laying-rules-v1.md](track-laying-rules-v1.md) had the 5.5 % for any station on track that is there. It is asked of kind 3 alone, the tower.

**How the computer's companies use them** (measured, in the saves of months 12, 36, 60, 84, 108 and 120 of g1). The four first lines, of 120 to 212 pieces, have one shed each and one tower, the longest two. A fifth line has one of each more. No train has less than 0.41 of its water or 0.48 of its oil in any of them.

## In this engine

New games but *Go West!*, and games begun from an original save, have `boot.services: 1`:

- **Stations serve nobody.** Towers and sheds do, those of the map or the save and those that are built. An original save gives each train its water, sand and oil, and they are taken as they are.
- **The order** `build-service` names which of the two, a place on the track, and the side. It is paid for, kept, undone, taken down, destroyed by the map's events, and bought with a company, as a station is.
- **The window:** the drop and the wrench of the station pane, closed until now. The building follows the track under the pointer. The guide asks for a tower and then for a shed while a train at work finds none on its way. The train's pane says that it is out of water, and that no tower stands on its way. The original has no news line for it, only its gauges.
- **Where the next belongs** (`Session::next_service`, declared): nowhere on its way to its last stop and back should a train run so far from one tower or shed to the next that less than 0.12 is left of what was 0.6. That is 218 pieces of track for a steam train on fair ground, less where steep track takes more sand than the way takes water, and 585 for oil. The first goes into the middle of the line; a longer line is cut into as many parts as it needs of them, and the first goes into the middle of the first part.
- **The guide and the scripted player go by the same.** The guide names the train and what it runs short of; with the button the view goes to the place, and a ring marks it. The scripted player looks each month at every train, so at each new line and train, and builds while a quarter's upkeep stays in hand. In a game without `services` it gives the orders it gave.

Games made before keep their stations that serve; `tools/fixtures/session-services-0` is one.

**Declared:**

- **The rivals' trains** are served at towers and sheds of their own since `rivals` 10 ([rivals-building-v1.md](rivals-building-v1.md)).
- A train sees what it lacks as far ahead as its next stop, and past junctions. It stops at the first place on its way that has it, so the 14 pieces make no difference to where it stops.
- The events that change what a station costs change these too.
- A tower as a stop of a route is not offered.
- Buildings are placed on track that is there. The original can also put one down with track of its own.

## Stops, one for one

**The program counts them.** A tower's and a shed's record has the stops made at it this year (`+0x564`), in each of the nine years before, and ever (`0x004acf90`, `0x004ad020`; in a save at the same place, and `+0x4c0` for all). The save of month 120 of g1 so has nine finished years, 1851 to 1859, of lines whose trains are known:

| Company, its line, trains | At its towers, by the year from 1851 | At its shed |
| --- | --- | --- |
| 2, *Mount Pleasant* to *Saginaw*, 2 all the time | 5, 5, 5, 4, 5, 5, 4, 4, 4: 4.6 a year | 2 each year |
| 4, *Indianapolis* to *Lafayette*, 2 | 5, 6, 4, 6, 5, 5, 4, 4, 5: 4.9 | 2, 3, 3, 2, 3, 2, 3, 2, 2: 2.4 |
| 5, *Lansing* to *Toledo*, 2, two towers | 8, 4, 6, 8, 4, 8, 6, 4, 6: 6.0 | 2 each year |
| 3, *Dubuque* to *Madison*, 2 to 5 | 4, 3, 3, 4, 4, 6, 5, 7, 5 | 2, 2, 2, 1, 3, 2, 3, 3, 3 |

**Declared before our side was looked at** (b65ddd36): begun from the save of month 12, with the rivals' trains served at their own towers and sheds, the engine makes as many stops a year with companies 2, 4 and 5 within a quarter. Means of the years with two trains, 16 seeds, in a copy whose rivals are served so:

| Company | Towers: original | Here | Sheds: original | Here |
| --- | ---: | ---: | ---: | ---: |
| 2 | 4.56 | 4.74 | 2.00 | 1.97 |
| 4 | 4.89 | 4.95 | 2.44 | 1.99 |
| 5 | 6.00 | 6.28 | 2.00 | 2.02 |

**It holds, within 5 % at the towers and 18 % at the sheds.** These trains gather speed 1.3 times as fast, as the computer's do in the original (`0x004b0310`) and a person's do not. Without that the towers have 5 to 8 % too few and the sheds up to 25 %. The first run had been further off, and two faults of ours came out of it:

- the halt at the shed, above;
- **a train could pass a tower that it needed:** when it had to wait for another as it got there, or when a day ended less than a unit before the place. With stations that serve this was there too, and older games keep it.

**So the time that trains lose at towers is the original's.** With stations that serve, as every game had until now, the same trains run 1,513, 1,648 and 2,056 pieces a year where with their towers they run 1,089, 1,208 and 1,294: **36 to 59 % too far.**

## What else was declared before it was measured

1. *With one tower and one shed on a line like g1's, no train falls below 0.4 of anything.* **Held** in the engine's own test of 25 years, and in the original's six saves above.
2. *Mean speed changes by less than a tenth.* **Refuted.** I had not reckoned that a train was filled while it stood at its stations anyway:

| Scripted play, seed 7, *Normal*; the speed is the last year's | Before | With towers and sheds |
| --- | --- | --- |
| *Central Pacific* | gold in December 1873, 13.5 mph | lost in January 1876, 11.0 mph |
| *Crossing the Alps* | silver in December 1910, 18.6 mph | silver in December 1910, 14.3 mph |
| *Eastern Canada* | gold in December 1904, 22.1 mph | gold in November 1910, 15.6 mph |
| *Italy* | gold in March 1969, 24.1 mph | silver in December 1970, 21.8 mph |
| *Louisiana* | gold in April 1894, 21.2 mph | gold in March 1896, 14.7 mph |
| *Rhodes Unfinished* | gold in August 1923, 16.3 mph | lost in January 1933, 11.7 mph |

The script has these buildings to pay for as well, so it plays another game, and one seed says little.

3. *As many as the original's companies build* was the first rule of the script. That count is by the miles of each line, one tower for 37 and one shed for 47, and on *Eastern Canada*'s long lines it is about twice what the trains need.

**Dry trains in the scripted plays:** 28 train-months of 53,995 without water, in eight scenarios (the six above, *Britain*, *Germantown*), 22 of them on *Rhodes Unfinished*, and none without oil. Before the two faults were found it was about one month in a hundred.

***Central Pacific* with seed 7 was lost** when towers came: the script bought three towers and a shed for $190,000 just before its last line, found the line too dear by what was left, and never tried it again, with $6M in hand for two years. A fault of the script, not of a rule. Seeds 8, 9 and 10 won gold. Since 2026-12-27 the script tries a goal's line again that was only too dear, in the last nine years, when there is money for it. Before the sizes of stations that turned one loss to silver and brought one gold a year forward. Since the script chooses sizes, all of the seeds 7 to 14 win gold with it and without it, and it moves one of them by a month.

## What it cannot say

- No original game was run for this; the saves of one are read. They have the computer's trains alone. That a person's trains stop alike is what the program says: in the parts read, nothing about a stop asks whose the train is.
- The number of stops was compared, and not how long one lasts.

## Checked

`crates/engine/tests/services.rs`, `crates/rt3ctl/tests/services_start.rs` (the kept game, the order through the log, a map with towers, g1), `crates/rt3play/tests/window_pull.rs`.

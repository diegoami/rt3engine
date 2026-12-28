# The least number of cars at a stop

A player of the original sets for every stop how many cars a train must have before it leaves, 0 to 8 and 0 at first. The engine has it since `trains` 9.

## The rule

Read in the program of 1.05, `0x004ac6d0` and `0x004aee44`.

- **Where it is kept:** byte `+0x22` of a train's order for a stop, beside the most cars at `+0x23`. Where the player chooses a cargo for each car, bit 6 of `+0x28`, byte `+0x21` holds it.
- **What counts:** every car that has something in it, passengers and mail like goods, however full.
- **As long as it lacks cars** the train stands, and with every step looks again: it fills the cars it has and adds others by the usual rule. Cars it adds take their time to load, 3,456 minutes each and 8,064 for the first, times the year's factor. Once it has enough and has loaded, it leaves.
- **No limit of time was found.** A train that waits for what never comes stands there until it is told otherwise.
- **The window** keeps the least at or below the most: whoever raises the least above the most raises both, whoever lowers the most below the least lowers both.
- **Other companies' trains** have 0 in 1.05, and in 1.06 a 1 at their first stop ([rival-orders-v1.md](rival-orders-v1.md)). The engine had that already.

## In this engine

- **`wait-for-cars`** is an order: `{"wait-for-cars": {"cars": 2, "station": null, "train": 3}}`, for one of the train's stations, or with `null` for all, which takes back what single ones were told. It holds at once, also for a train that stands.
- Refused with `NoWaiting` (a game begun on `trains` 8 or older), `UnknownTrain`, `NoStop` or `TooFewCars` (more than the train takes).
- A train that is taken over from a save keeps its numbers, none above its cars.
- **Older games** know no such order and go on to the same digest.
- **The most cars** are an order as well since 2026-12-28: `{"take-cars": {"cars": 0, "station": 1000004, "train": 3}}`, 0 to 8, for one stop or with `null` for all. Until a train is told, they are as many as it was bought with, or 4 for one that stood without stops, as in the original. It holds from the next loading on. No version was needed: a game without the order is what it was.
- A train never waits for more than it takes. *Declared:* the least number stays as it was given, and counts again when the most is raised; the original's pointers push each other.
- *Not here:* the most cars of single stops in a save. The largest of them goes for all.

## In the window

The original has it on the page of a train's cargo, for the stop the page is about, as a row of cars from 0 to 8 with one pointer for the least and one for the most (capture `48` of [the screens](../ui/README.md)). Here:

- **The same page has the row *Leaves with at least*, 0 to the train's cars, 8 at the most.** The arrows choose the stop, *at every stop* comes first and takes back what single stops were told. A game on `trains` 8 or older has no such row.
- **The page says that the train may wait for ever**, as soon as a number above 0 is chosen.
- A train that waits says so in the list and in its pane, with how many loaded cars it has and wants (*Waiting for cars at Bath, 1 of 2*), and on its plate on the map.
- **Above it is the row *Takes at most*,** 0 to 8.
- *Declared:* buttons in place of the two pointers.

## Declared before the original ran

Written on 2026-12-27, before either game. Two saves of the original, each with one line and one train of four cars that has just been bought: Philadelphia to New York (*Coast to Coast*), and wool to Badajoz, `wl`, both of [income-of-a-line-v1.md](income-of-a-line-v1.md). In each the least number was set to **2** at both stops, two bytes of the save and nothing else. Both are played for 24 months, with a save as each month begins.

- **Refuted, if** in any save a train that has left a stop since it was bought is between its stops with fewer than 2 cars that hold something.
- **Refuted, if** a train that stands with fewer than 2 leaves in the end without them: there is no limit of time.
- **The engine, by the same saves, two games each:** the train stands and waits for 80 % to 87 % of the time at *Philadelphia* and for 62 % on `wl`. Without the number it hardly leaves with two cars there: 12 to 16 departures in two years, 1 with more than one car; with it 4 or 5.

**And before two more games of `wl`** (after the first, in which a clothing mill at the far stop was torn down in the sixth month): if both mills stand to the end, the train leaves in the months 3, 4, 12, 14 and 21 or 22, as in 60 of 60 games here, in some a sixth time in month 23; and freight brings $156,900 to $234,200, in 57 of 60 more than $187,000.

## What came

**The rule held in every one of the 92 saves of four games.** No train was between its stops with fewer than two cars. Those that waited stood, filled what they had (0.6, 0.9 and then 1.0 of a load, month by month), and left with the second car.

| | The original | Here |
|---|---|---|
| *Philadelphia to New York*, 24 months | stands 13 months at New York, eight of them without a car; leaves its stops 3 times | leaves them 2 to 6 times in 12 games, and waits 78 % to 92 % of the time |
| its goods, passengers and mail | $28,552 and $43,650 | $27,520 to $56,241 and $15,250 to $68,699 |
| **Wool to Badajoz, both mills standing** | **leaves in the months 3, 4, 12, 14 and 21**, both games | **the same months**, in 58 of 60 games; in 6 a sixth time in 23 |
| what its goods bring | **$209,960** and **$200,195** | mean $205,300, middle $206,700 |

**The game that came out otherwise.** In the first game of *Wool to Badajoz* the train stood at the far stop from month 13 to the end with one car, and brought $148,417. Until month 12 all was as here, to a few hundredths of a load. But in the sixth month one of the two clothing mills there was torn down, so less than half a load was left after the first car. Over the map the original loses 1.9 industries in two years (eight games) and this engine 1.7 (40 games), out of 125.

*Corrected 2026-12-27.* This page said that neither mill of that town ever went here. That was a fault of the count, which looked for one of the two in the wrong cell. Counted again, one of them went in 2 of 80 games. The rule read in the program gives the same: the town has two mills and wants 2.5, so 0.12 % go a month, 2.8 % in two years. The original lost one in 2 of 8 games on this map. That has a chance of 2 % by the rule, for a town that was picked out because it had happened there; no second cause was found or is needed.


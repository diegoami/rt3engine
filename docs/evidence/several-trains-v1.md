# Several trains (v1)

2026-12-23 · [#383](https://github.com/diegoami/rt3engine/issues/383), after
[#381](train-cargo-v1.md). Implemented in `engine::session::fleet`; the window's part in
`rt3play::host`, `rt3play::chrome` and `rt3play::clock`.

Claim level: who waits where two trains meet, and what a retired train leaves in the
books, are **read from the executable**. No original game was run. What the engine
chooses for itself is under [Declared](#declared).

## In short

- Each purchase adds a train with its own stops, cargo and earnings. A build, or new stops
  for one, leaves the others running.
- Where two trains come to the same track, one stops, holds nothing and is seen through
  while the other goes by. Then it starts again from rest. No two trains ever wait for
  each other.
- A train can be retired. Nothing is paid back for it.
- The window draws every train between the session's ticks.

A new game has this where `boot.trains` is there: on every map judged by its own rules.
It is `4` since #567, `3` for a day before, `2` from #387 on. **In 4 a train brakes over the last three pieces of track before its stop**, as the original's does, and no longer over five ([one-way-timed-v1.md](one-way-timed-v1.md)). **From 3 on a train is billed as each week ends**, for its fuel and a 48th of
its year's upkeep, after the date has turned and a new month's other charges are paid (`0x0040a910`, `0x004aead0`); before, upkeep came with the
month's. The bill for a year's last week is therefore in the next year's books, at the train's next age. **And a train
that is put at a stop, not come to it, has nothing to unload there** (`0x004ac6d0`; `0x004adf30` runs on arrival alone): it stands for its cars, 8,064 minutes for
the first, where it stood 3,456 more. In version 1 a build could take a train that stood at a stop for one
just past it, by the last bits of its way's length. The train was then set back to its first
stop without its goods, or an undo was refused for it. Games started with `1` keep that and
replay to their digests.
*Go West!* keeps its one train until the owner decides, and older games replay to their
digests.

## Where two trains meet (the original)

The manual (pp. 34 and 55) gives the rule in words, the executable the numbers. Every piece
of track, some 33 world units long, keeps the number of the train on it, one for each
line of rails (`0x0048a620`, `0x0048a660`).

- **Coming to a piece** (`0x004afeb0`, `0x004ab2d0`). A running train enters its next
  piece if no other holds it. A train that stands at a station, or is stopped for any
  other reason, holds nothing (`0x004a7e10`).
- **Who goes first** (`0x004b2580`). In this order:
  1. the higher priority of the two (`+0xd8`, 2 at purchase); a train on another
     company's track has the lowest;
  2. the cargo that is worth more at this moment (`0x004a88e0`), if the difference is
     over **$1,000**;
  3. the faster; at the same speed the one that comes.
- **The other stops at once** (`0x004ad170`): state 7, "waiting for track to clear".
  It lets go of its track, stands still and is drawn a quarter solid. The first runs
  through it.
- **Going on** (`0x004a7e90`). When no running train is on the track from its head to its
  tail, it takes that track again and gathers speed from rest.

This is the same head-on and from behind, so a faster train overtakes a slower one that
carries no more. A setting of the original (`+0x1b3`) turns all of it off. Double track,
where both run on, stands on some maps since #420 and is used so
([standing-railways-v1.md](standing-railways-v1.md)); since #427 the player builds it too ([building-structures-v1.md](building-structures-v1.md)). Crossings are read but not used.

**In the engine** the stretch of line under a train stands for its pieces: 28 units for
the locomotive and for each car. A tick is watched in 16 steps, so a train stops within
about 8 units of the other. Every train has the same priority, and there is one company.

## Retiring a train (the original)

`0x004acda0` takes the price of the locomotive from the value of the trains and books the
same sum under miscellaneous expenses. **No cash changes hands**; `RT3.lng` 1313 calls it a
write-off. Replacing the locomotive does the same with the old one (`0x004aefb0`). The
engine takes the price from the book value. It is not in the costs that a map's rules
count as the company's profit.

## Another locomotive, and a train like another (the original)

Read in the program of 1.05, 2026-12-28; not played there.

- **Another locomotive** (manual, page 53; `0x004aefb0`, for the rivals called by `0x00409300`): the new one costs its **whole price**, taken from the cash and put among the trains' value. **The old one brings nothing:** what it stood for in the books goes to *misc. costs*. It is bought in this year, and water, sand and oil are full (`+0xd4`, `+0xdc` to `+0xe4`). Stops, cars and cargo are not touched, and the function asks nothing about where the train is.
- **Not while it is broken down** or crashed (`0x004a71d0` in the window's handler at `0x00514d50`, `RT3.lng` 594). A map may bar it (`+0x4a97`, `RT3.lng` 2570): *Greenland Growing* and *War Effort* do ([build-bars-v1.md](build-bars-v1.md)).
- **A copy** (`0x00436820`) opens the window for a new train with the same locomotive, stops, cargo and priority filled in; the player buys it there. For a crashed train the same window comes behind *Would you like to replace this train?* (`RT3.lng` 342).
- *Not read:* whether the purchase of the new locomotive is refused where the cash falls short. Here it is, as every train is.

## In a session

**Orders.** `BuyTrain` and `AssignSchedule` keep their form; the second now takes the
number of any train the company has. One is new:

| Order | Log form | Refused |
|---|---|---|
| `RetireTrain {train}` | `{"retire-train":{"train":2}}` | `UnknownTrain`; `OneTrain` in a game without the field. The command line says `RetireRefused` |
| `ReplaceLocomotive {train, locomotive}` | `{"replace-locomotive":{"locomotive":"Planet Loco","train":2}}` | `OneTrain`, `UnknownTrain`, `ReplacingBarred`, `BrokenDown`, then what a purchase is refused for (`NotOnSale`, `NoPrice`, `TrainTooExpensive`), then `NoElectricTrack`: declared, where not all of the train's way has a wire. The command line says `ReplaceRefused` |

A number is never given twice.

**Stops are a ring.** The original goes from the last stop back to the first
(`(stop + 1) mod stops`). So does a train here: two stops are a line there and back. With
one train at a time it began again at its first stop, wherever that was.

**New stops for a running train.** It goes on from where it is to the first new stop,
turning at the next point of the line if it must. If no track leads there it is set on
that stop. What it carried is lost, as before.

**A build** takes nothing away, so every train runs on. Its way is found again on the new
track. The leg it is on stays; from its next stop it takes a new line that is shorter.
Trains keep their goods.

**Undo** asks each train for its way without the last thing built. A train on it, or one
that needs it to reach a stop, refuses the undo with `TrainOnTrack` and its number, and
nothing changes. Otherwise all run on over what is left. One that has track under it but
would have to turn on the spot is sent anew, as by new stops: it loses its goods.

> Mended 2026-12-30: two branches may leave a line over the same first piece, and then two points of
> the track lie on one place. A train's way was looked up by the place alone, which gave the other
> branch's point, and the train was taken for one without track. While it was there **no undo at all
> went**, not even of a station that no track leads to (*British Isles*, seed 446, by `objective-11` at
> dbd84e91, train 16, tick 4,320). An undo now looks over all points of a place. Kept games replay as
> before: an undo that was refused is in no log, and one that went finds the same ways.
>
> **Since version 10 of `trains`** a build finds the way in the same manner. Before, whoever laid track
> while a train was on such a place saw it jump back to its first stop: kept games have that in them
> and keep the number they began with. Taking down track, a merger and a train that is sent elsewhere
> look the way up in the same place of the code and are mended with it. What draws a train or its way,
> and what is served or wired along it, goes by the ground itself and was never wrong.

**Money.** Every train has its price in the books, its upkeep and its receipts, which now
name the train. Trip costs are each train's own. The loads hauled are counted for the
company together.

**Digest.** Each train adds what it is, its stops, its state, its trip and its cargo.

## Drawn between the ticks

The session says how far each train came in its last tick, along the way it is on. The
window draws it that far back, less the part of the tick that has passed. So it is
always on the line, through bends, stops, bridges and turns, and one tick behind the
session. The way of a new trip begins with the line behind the train, so nothing jumps where
a round ends. This is only drawing: nothing goes back to the session, and a game watched
at any speed has the digest of one that was not.

- **Paused**, everything stands where it is, between two ticks too. Running again goes on
  from there.
- **Following**, the view moves with the train in every frame.
- **Older games** and *Go West!* move as smoothly. Their train still goes back to its first
  stop in one step if its route ends elsewhere.
- **A frame is drawn again** only when a train near the view has moved a quarter of a
  pixel, or something else changed. Ground, track and buildings stay as they were drawn,
  and only the trains are drawn over them.

## In the window

- The **trains' list** has a row for each: number, next stop or state, load, and what the
  last trip earned. A click opens that train's pane and moves the view to it.
- **The pane** finds and follows it, gives it new stops, retires it after one more
  question, and leads back to the list.
- **The train hammer** offers another train, made like the one the pane was about. One that
  was bought and has no stops is taken up again, and the guide's *Next* names it.
- A train that waits or stands at a stop is drawn on every other pixel.

**A train's pane has two more buttons.** *New locomotive* opens the train window with what is on sale, says how old the present one is and that nothing is paid for it, and *Replace* does it. *Copy train* asks once, with the price and the stops, and then gives the orders one by one (`BuyTrain`, `AssignSchedule`, and what cargo, how many cars and which priority the other was told): no order of its own.

## How fast

Release build, cloud session of 4 virtual cores at 2.1 GHz, *Germantown*, ten trains of
four cars on one line of 6,850 units from St. Louis to Springfield:

| A frame, controls included: mean, worst | 800 × 600 | 1280 × 960 |
|---|---:|---:|
| The view stands | 4, 18 ms | 9, 32 ms |
| It follows a train | 18, 30 ms | 26, 44 ms |
| It follows at the highest speed | 16, 32 ms | 25, 45 ms |
| From above, at the highest speed | 15, 25 ms | 28, 42 ms |

**Thirty years with ten trains run in 5.1 s and open in 6.2 s.** One train took about 5 s.

On that one line the ten trains made 247 trips in thirty years, and 48 each, at the
7.5 months a round takes one alone, would be 480. They wait for each other often, and each starts again from rest.

## Checks

- `crates/engine/tests/several_trains.rs`: two trains earn apart; one is sent elsewhere,
  retired, or given a shorter way while the other runs; meeting head-on, overtaking and
  falling in behind; ten trains on one line for twenty years, never two running trains on
  the same stretch; replay after a save in the moment one waits. Leaving out the meeting,
  turning either rule round, leaving out the ring or the line behind a train makes it fail.
- `crates/engine/tests/carriage.rs` and `playthrough_eastern_canada.rs` pin four digests of
  the version before this one. The second also keeps two trains in a pair of files, order
  by order, on *Italy*.
- `crates/rt3play/tests/window_trains.rs`: all of the window's part by mouse at 800 × 600;
  at all five speeds no train moves more in a frame than its speed allows; a paused window
  keeps its picture to the pixel.
- `a_build_elsewhere_moves_no_train` and `an_older_game_still_loses_a_trains_way` in the
  first, and `a_game_made_with_the_first_several_trains_keeps_its_digests`, hold the two
  versions apart.
- `crates/raster3d/tests/track.rs`: trains drawn over the rest give the picture of the whole.

```sh
cargo run --release -p rt3play --example several_trains -- \
  Germantown "St. Louis" Springfield --out <a private directory>
```

measures the table and writes pictures. They show the original's art: keep them private.

## What `trains` 4 moves

2026-12-26, [#567](https://github.com/diegoami/rt3engine/issues/567). Trains arrive sooner by some days at every stop, so whatever hangs on their earnings moves in new games. Of all tests these changed:

| Test | With 3 | With 4 |
| --- | --- | --- |
| *Eastern Canada*, seed 7, the scripted player | gold in November 1896 | October 1896 |
| its second tracks; its works | 6; 5 | 9; 7 |
| *Central Pacific*, seed 7 | silver in December 1875 | gold in April 1874 |
| an authored company's stock after two years (`mergers.rs`) | not split | split two for one: its price passes $100 as the year turns |

*Central Pacific* with seed 8, *East Coast, USA*, *Britain* and *War Effort* end as they did in what the tests ask of them. The plays of all scenarios on record, and what the first screen says of them, are of `trains` 3 until they are played again.

## What `trains` 5 mends

2026-12-26, a fault of the engine and no rule of the original. A train that is given other stops loses its goods, but it was not weighed again until it next left a stop. So a train under way dragged on what it had lost, and **a new one that had not left a stop yet had no weight at all**: the mean of the bridges under its vehicles was taken over none and came to the least there is, a tenth, and it crept to its first stop at 4.5 miles an hour for 45. Seen in *Texas Tea*, where two trains took 14 months for their first way.

Now it is weighed as it is sent, by what it has aboard: nothing, so the locomotive and its tender alone, as any train here that runs empty. A game that began before goes on as it did (`tools/fixtures/session-trains-4`).

**Who met it:** a person who corrects the stops of a new train. The scripted player did not once in 385,000 days of trains (*Britain* and *Louisiana*, seed 7), for it gives a train its stops once.

```sh
cargo test --release -p rt3ctl --test trains_sent_elsewhere
```

## What `trains` 7 takes over

2026-12-27, [#454](https://github.com/diegoami/rt3engine/issues/454). A train that is there as a game begins, in a save of the original or on a map, was put down empty and at rest, and one that stood at a stop as if it still came to it. So **a save made beside a loaded train lost its first trip**. On a line for milk (*Coast to Coast*, [income-of-a-line-v1.md](income-of-a-line-v1.md)) that was some $100,000 of the $596,000 of two years.

**The original's words**, in 82 saves of games with one train, most of them a month apart:

- The train is bound for the stop it **stands** at (`speed 0`, train `+0xcc`) until it leaves; the pieces it has run since its last stop (`+0x39`) are still the whole leg.
- A car there is empty once it is unloaded, and holds what goes on to the next stop as soon as it is loaded.
- A car holds its cargo (`+0x38c`, counted from 1), its loads (`+0x398`), what it pays, settled where it was loaded (`+0x39c`), and the part of that it still pays (`+0x3a0`). So the distance and the age are in it.

- **A station remembers** what trains could have taken there ([train-cargo-v1.md](train-cargo-v1.md), *Memory*), in five tables of its record, 53 words each with the cargo counted from 1: the loads asked for (`+0x3e`), what they fetch (`+0x112`), the minute a train last asked (`+0x1e6`), the station one was last sent to (`+0x2ba`) and the minute (`+0x38e`). Without it the price at the makers stayed too low, and with the goods alone the line for milk brought $688,000.

Now a train keeps its goods, its speed and its place at a stop, and a station what it remembers. **The line for milk brings $587,700 from the save with the train in it, and as much with the train bought here** (8 games, two years; the original $582,100 and $602,700). The pay of the first trip after a save:

| Save | Here | The original, in its next saves |
| --- | ---: | ---: |
| *Coast to Coast*, November 1899, on its way with milk | $73,637 | $73,637 |
| March 1900, with cheese | $40,831 | $40,751 |
| July 1899, at its first station with milk | $112,615 | $112,412 |
| Another line, April 1895, four cargoes | $34,547 | $34,486 |
| March 1900, with cheese, another game | $28,418 | $28,251 |

What is left is a day more or less on the way.

- **Not taken over:** where those aboard would change trains. They pay their fare at the next stop and are gone. Nor how long a train has stood already: it stands again as long as its cars take.
- One that is not on the way this engine takes to its stop begins at its first, as before, and keeps its goods only if it was bound for the second. One of *Poland*'s three is so.
- No map has goods in its trains. Those of *Poland*, *Japan Trembles* and *Greenland Growing* that move go on at their speed.
- **Two of *Poland*'s trains beside the original's**, in terrain cells, from the same first minute. The third is the one that begins at its first stop here.

  | 1993 | Second train, the original | Here | Third train, the original | Here |
  |---|---|---|---|---|
  | 10 January | 309.0, 70.5, at its stop | 309.0, 72.3 | 307.7, 173.9 | 307.8, 173.8 |
  | 1 February | 308.8, 99.6 | 308.8, 99.4 | 291.9, 182.1 | 292.8, 181.0 |

  By then the original's second train had taken four cars at its stop, and ours none, for too few travelled on such a map here; `freight` 4 mends that ([express-v1.md](express-v1.md#who-waits-as-a-game-begins)). It parts them after that. *Greenland Growing*'s one train is at 47.6, 92.8 there after a month and at 45.0, 101.9 here.
- A game that began before goes on as it did (`tools/fixtures/session-trains-6`).

```sh
cargo test --release -p rt3ctl --test trains_taken_over
```

## What `trains` 8 mends

2026-12-27. **A train that comes in empty has nothing to unload, and takes no time for it.** Read: the original works out (3 + 4 × loads) × 1,152 minutes, a quarter more or less, and then sets it to 0 where no load was put down (`0x004ae0cc`). Here such a train stood the first 3,456 minutes, 2.4 days, at every stop, and one day at the least where it had nothing to do.

Seen by following one empty train in both games from the same save, Philadelphia to New York and back in summer 1895, a save every two days: under way the two are at the same places on the same days, and part at the stops.

| | The original | `trains` 7 | `trains` 8 |
|---|---:|---:|---:|
| A round trip, days | 27 | 32 | 28 |
| Milk asked for at New York after a year, by the station's own record | 22.4 to 22.8 in six games | 18.8 | 21.0 |

Now it goes on with the next tick.

**A train that is low stands at a tower as it comes onto its piece of track,** and does not creep on to the middle at a mile an hour, as it does at a station. The same train, day by day in both games from the save of 20 August 1895:

| | The original | `trains` 7 | `trains` 8 |
|---|---|---|---|
| Speed as it comes, mph, day by day | 9.5, 4.7, 2.3 | 11, 3, 2, 1, 1 | 11, 3 |
| Stands, days after 20 August | 3.1 | 5.6 | 2.8 |
| Sets off again | 12.7 | 15.9 | 13 |
| Days behind the original once it runs | | 2.8 | 0.4 |

The stand itself was right: 4,320 minutes, the filling (0.44 of its water in 3.7 days) and 4,320 more give the hour at which the original's leaves. It then gathers speed from rest, in both alike: 5 mph after a day and a half, 12 after three and a half, 16 after five and a half, 29 after seven and a half. So most of what a train loses at a tower is the original's own.

**What four lines earn with both** ([income-of-a-line-v1.md](income-of-a-line-v1.md)), ten games each and 32 of the last:

| | The original, mean | `trains` 7 | `trains` 8 |
|---|---:|---:|---:|
| Milk to Columbus, two years | $592,400 | $587,700 | **$593,000** |
| Wool to Badajoz, two years | $237,200 | $252,500 | **$248,800** |
| Albacete and Valencia, two years | $61,900 | $57,100 | **$60,900** |
| Philadelphia and New York, 23 months | $65,600 | $92,200 | $92,600; [settled since](income-of-a-line-v1.md#the-short-line-is-too-rich) |

*Not looked at:* how long the original stands with nothing to do to the hour, and a shed, which is taken to be as a tower. **Missing here:** the original's player can set for each stop how many cars a train must have at the least before it leaves, 0 to 8 and 0 at first, beside how many at the most. Here a train has the second and not the first, so none of a player's waits for a load. A game that began before goes on as it did (`tools/fixtures/session-trains-7`).

## Declared

- No train runs on another company's track, so none has to come last for that. (The priority itself is there since 2026-12-28, [train-priority-v1.md](train-priority-v1.md).)
- 28 units of line for each vehicle, and 16 steps in a tick.
- A waiting train is drawn on half of its pixels. The original draws it a quarter solid.
- A train turns round at a stop by running back through its own cars, as before.
- New stops lose the goods aboard; the original's rule was not looked for.
- At the first departure the cars come out of the station one by one.

## Missing

- What the original does with trains that cross or meet at a junction. Here trains on two
  branches do not see each other before they are on the same line.
- Breakdowns, fuel and age came with #413 ([train-movement-v1.md](train-movement-v1.md)). Nobody gets past a train that has broken down.

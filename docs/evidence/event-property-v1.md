# Events that destroy, hand over and shake (v1)

For [#585](https://github.com/diegoami/rt3engine/issues/585), [#588](https://github.com/diegoami/rt3engine/issues/588), [#575](https://github.com/diegoami/rt3engine/issues/575) and [#586](https://github.com/diegoami/rt3engine/issues/586): what the original does for four kinds of effects that this engine says it did not apply. **Claim level: static**, read in the 1.05 program (base `0x00400000`), but where a text of the game or of a map is quoted, and **played** in 1.05, once each, for earthquake, confiscate and destroy (*Played*, below; [event-property-105-v1.json](event-property-105-v1.json), [event-everything-105-v1.json](event-everything-105-v1.json)).
What an event is and whom it finds: [scenario-events-v1.md](scenario-events-v1.md). The dispatcher is `0x00431b20`; it is given the effect with the territory, the company and the player that the event stands for, any of which may be nobody.

## In short

| Effect | Kinds | What it does | Here now |
|---|---|---|---|
| *Electric track cost* | 63 | **nothing** | the same, and no longer reported as left out |
| *Earthquake*, light to severe | 25 to 28 | **harms nothing.** The picture shakes, and dust rises from towns | nothing, and no longer reported as left out; it is not shown |
| *Destroy* all, track, trains, stations, buildings | 17 to 21 | takes them away: of one company or, where none is named, of all, and then houses and industries too; in one territory or everywhere | since `events` 2 as in the original; before, only where the event names a company that is another's |
| *Confiscate* all, track, stations, buildings, trains | 9 to 12, 23 | **the company that is named gets them**, whoever had them, in one territory or everywhere | since `events` 3 for trains, and for track with its stations, which is all the maps ask for |

## Electric track cost (#586)

The price of a piece (`0x0048abf0`) asks for the five effects on track, 61 to 65. The answer to 63 is taken off the stack at once (`0x0048ad6d`, `0x0048ad72`: `fstp st(0)`). No other place asks for it. So electric track costs the same with it and without. Three maps have it: *Dutchlantis* (-30), *Poland* and *Tex-Mex* (-25 each).
**The engine's price is right,** and the effect counts as done.

## Earthquake (#585, #588)

`0x0043bc00`, on the camera (`0x0062be68`), with a strength of 0.25, 0.55, 1 or 1.6. It sets how the picture shakes; one that comes while another runs goes on with the stronger of the two. Then, for each town with more than 15 buildings, each of the buildings gets a cloud of dust by its size and the strength (`0x0040cf00`, `0x00475ed0`). Nothing is taken away, damaged or paid.
**The game says so itself** (`RT3.lng` 3190): *The earthquake does no physical damage (you can use the 'destroy' effects to create that.)* The maps do that: *Destroy* stands beside each earthquake in the same event.

## Destroy (`0x0042fc90`)

Whose: the event's company, or everybody's where it names none. Where: the event's territory, or everywhere. In this order:

1. **Buildings:** stations, towers and sheds for *stations*, all others for *buildings*, both for *all*. By the territory they stand in. **Where no company is named these are all buildings that stand there, houses and industries too.** (Until 2026-12-26 this page said *that belong to a railway*. The byte that is asked, `+0x3d4`, is 1 in each of the 1,058 buildings of a save of the run below, houses too; it tells a building from the picture of one about to be placed.)
2. **Trains**, for *trains* and *all*: those of which either end, the first vehicle or the last (`+0x41`, `+0x45`), is in the territory.
3. **Track**, for *track* and *all*: each piece whose middle is in the territory. With a piece of a bridge or a tunnel goes the whole of it (`0x004937f0`).
4. Then, for each piece that went: **a station that stands within two pieces of it goes too**, whosever it is (`0x0047f250`), and so does **a train on it or within two pieces** (`0x0041c010`): the same two questions that keep a player from taking track down there.

No cash is paid and nothing is drawn by chance. **What the thing cost leaves its owner's books,** as when a player takes it down ([taking-down-v1.md](taking-down-v1.md)): seen in the run.

## Confiscate (`0x00430040`)

It needs a company, else it does nothing. **That company becomes the owner** of every railway building (`+0x276`), train (`+0x51`) and piece of track (`+0x22e`) of the kind asked for, in the territory or everywhere, whoever owned them, also those nobody owned.

- Territories as for *Destroy*; for trains again either end.
- Track goes over piece by piece, and the two companies' counts of pieces with it (`0x0048e340`, `0x00426c20`).
- **Trains run on:** their orders, cars and loads are not touched, so what they bring is paid to the new owner.
- **No line of any ledger is written,** no share moves and no right of access is given. So the value of the track and the stations, **and their upkeep, which goes by that value, stay with the company that had them.** Trains cost their new owner upkeep and fuel at once. The maps give access by an effect of its own.

**The maps mean it so.** *Chicago to New York* asks in 1917 whether to lend the railway to the government. After *I trust them, let them have my railroad for a while* the event that confiscates (17) names **the computer's company**, and gives it $5,000,000 and access. In March 1920 one with the name *Take Back Now* (32) confiscates for **the person's**. *War Effort* hands the player new trains that way.

## 1.06

`0x0042fc90`, `0x00430040`, `0x0043bc00`, `0x0040cf00`, `0x0048abf0`, `0x0048e340` and `0x004937f0` are the same bytes. The dispatcher differs, by what [rules-106-v1.md](rules-106-v1.md) has.

## Played

2026-12-26, one run in 1.05, not failed and not made again, the installation unchanged after it. Each row compares the save of a month's last day with that of the next month's first.

| Month's turn | Seen | Against what was declared |
|---|---|---|
| Earthquake | 630 pieces, 17 stations and 8 trains, all there. Two houses fewer and five new | **holds**. Other turns take a building or none and add three, so two is the towns' own as far as this can tell; the books have the month's charges alone |
| Confiscate | all 630 pieces, 17 stations and 8 trains are the person's; vehicles and stops the same | **holds**. No value moved between ledgers. One train had delivered before the turn ($29,128 to its old owner); the loads of the other seven are the same |
| Destroy trains | none left, no cash paid | **holds, and more was seen than declared:** $360,000, the price of the eight, is a miscellaneous cost that takes no cash, and the person's *Trains* stand at **-$360,000**, since their value had never come over |
| Destroy track | **172 pieces, 4 stations and 2 trains stand** | ***no piece is left* is refuted as it was worded.** The person's went, all of it: $1,913,700 for track and $1,250,000 for 17 stations left the books. What stands was bought new in the same turn by a computer's company, which borrowed $1,500,000 for it |

What else the run shows:

- **The new owner has the income.** In March the trains brought the person $100,558, and cost $2,704 upkeep and $2,925 fuel.
- **The old owners go on paying for what they lost:** track and station upkeep of all four are the same to a cent or two from February to May, also after everything was destroyed. The person paid none.
- **A computer's company without a railway founds one again.** *Indianapolis* did, two months after it had lost its own.
- The four companies' books had $3,711,300 for track, the pieces themselves say $1,913,700, and the latter is what is written off. The reading of how rivals build (for `rivals` 7, on its own page) gives the reason: a line is charged in parts, and each part takes all pieces laid so far. **So the same track has two sums,** the book's and the pieces', and a write-off or a confiscation has to keep them apart.

### The second run: *all* without a company

2026-12-26, one run in 1.05, not made again. **It holds.** Of 1,050 buildings, the 17 stations among them, **none is left**: churches, breweries and houses went with the railways. The 12 that stand a day later are new, none at the place of one of the same type before. All 630 pieces and 8 trains are gone. Each company's loss is written off its own books: the four lost $1,250,000 of stations and $2,278,000 of track and trains.

## Declared: a second run, for *all* without a company

2026-12-26, before it is played. The same save of January 1851, with one event made into *Destroy all* for the whole game as February begins (`--everything` of the tool). **By the reading** none of its 630 pieces, 8 trains and 17 stations is left, **and none of its 1,050 other buildings and stations: no house, no industry.** What stands after it was put up after it. A building of the same type at the same place in the saves before and after refutes it, unless the towns put it there again.

(A first try took *East Coast, USA*, which has such an event as the scenario starts. Its houses and railways stood in the first minute, and that says nothing: the event is for games of several people alone, which I had not looked at. No save was made.)

## Declared: one short run

2026-12-26, before it is authored or played. An authored save, as in [event-case-v1.md](event-case-v1.md): *Germantown*, 1.05, from `g1`'s save of January 1851, where the person's company has no track and four others have eight trains. Its events are made into these, one a month, each saved before and after:

| Month's turn | Effect | Company | Declared |
|---|---|---|---|
| February | *Earthquake*, severe | none | every building, station, piece and train is there after it. **One gone that the towns' own turn does not take refutes *harms nothing*** |
| March | *Confiscate* trains, track and stations | the person's | all pieces, stations and trains of the four are the person's. Each train keeps its orders and loads. Cash, and the lines *Stations*, *Track* and *Trains* of all five ledgers, are as the month's charges leave them. **An amount moved between ledgers refutes that nothing is written** |
| April | *Destroy* trains | the person's | none is left, and nothing is paid for them |
| May | *Destroy* track | the person's | no piece is left, **and no station**, by step 4 |

**Before the run that counts:** a first save was refused by the game, which crashed on loading it: an event was rewritten that names a cargo and is longer. The tool now refuses such an event, and another one is used. Nothing was seen of the case.

Made before the run was played: `tools/event-property.py` writes the save from `g1`'s `month-12.gms`, five events in place, and a save is kept on the last day of each month and on the first of the next. The four are handed over and taken by effects whose list applies to *human companies*. May's event has a second effect, *Destroy* buildings, since its slot has two; the person's company has none.

What it cannot tell: a territory, since *Germantown* has none; bridges, if no line has one.

## Proposed for the engine

New versions of the events for new games; those of 1 stay as they are.

1. *Electric track cost* and *Earthquake* are **done with nothing to do**, and no longer counted as left out. This changes no state, so it needs no version. **Built.**
2. *Destroy* for the player's own company and for all companies, by the routine that rivals have (`destroy_of`), with the write-off that taking down has. **Built, as `events` 2** (*In the engine*, below).
3. *Confiscate*: owners change between the player and the rivals, as in a merger (`mergers.rs`) without its payments, and the value and the upkeep stay in the books of who had the thing. **Built, as `events` 3** (*In the engine*, below).
4. A rival that lost its railway may found a line again.
5. News: the original gives none of its own, the map's text is all there is.

## In the engine: `events` 2

`session/destroy.rs`. New games, and games begun from a save, have it; a kept game goes on by the number it was kept with.

- **Whose:** the company the event names, the player's too. Where it names none, everybody's, also what a company that was wound up left standing.
- **What:** *track*, *stations* (with towers and sheds) and *trains* as above. *Buildings* are the industries a company owns, and for nobody's company all houses and industries there. *All* is all of it. By the first version *buildings* took a rival's stations.
- **A train** is in a territory if its head or its last car is.
- **The books:** no cash. Track and trains are a miscellaneous cost, a station is one of its upkeep, an industry a loss of the year's industry profits (`0x0040e1e7`, `0x0040e21f`: lines 12, 6 and 3).
- **What a player will notice:** the disasters of the maps now strike them. In *Japan Trembles* and *California Island* track and trains in a region go, with the stations at the track, and what they cost is a loss of the year. In *Eastern China*, July 1976, a region loses every building. In ***Texas Tea*** *Mexicans Destroy Rail Lines!* (event 26) takes all track in Mexico, once in a game: at each week's end, while the player's company has a line between the two countries, a number from 1 to 10,000 is drawn (`0x0042ef96`), and 9,987 or more does it. That is 14 weeks in 10,000: 29 % within 5 years of such a line, 49 % within 10, 87 % within 30. In the scripted game of `playthrough_loads.rs` it came in August 1890 and took 119 of 288 pieces, $186,000 in the books, and Monterrey's station, $50,000; the trains, Laredo and the cash were left. The line was built again for some $520,000, and the 30 loads of coffee that silver asks for were there in the tenth year.
- **Not as in the original:** a train that was on its way to a station that goes, and is itself not destroyed, waits or starts again, as when a player takes the station down.

Tests: `crates/engine/tests/destroy.rs` and `events.rs`. Left alone from start to end of their events, *Eastern China*, *California Island*, *Japan Trembles*, *Argentina Opens Up* and *Rhodes Unfinished* run through; *Confiscate* was all that was still left out in them then.

## In the engine: `events` 3

`session/confiscate.rs`. Kept games go on by the number they were kept with.

- **What:** *trains*, and *track* with *stations*, as the maps have it; what one event names goes over at once. Stations or track alone, *buildings* and *all* are asked for by no map, and are still left out and said to be: the engine cannot part a station from its track.
- **Where:** in a territory the line is cut at the border. A station goes by where it stands, and the pieces its trains stop at go with it; a bridge or a tunnel goes as a whole, where the original goes by each piece.
- **Trains** run on where they are, with what they carry, if their way is the new owner's too. Else they wait for stops, and lose what they carry.
- **The books:** no line moves. What a company lost still stands in its books and is kept up by it, and what it got stands at nothing (`Aside`). A thing that is destroyed or taken down later leaves the books of who has it, which can go below nothing, as the original's trains did in the run. A merger brings the other's along.
- **A train that waits for stops** is found where it stands, by *Destroy* too. **`events` 2 did not find one,** and so *War Effort* left the player both of the two locomotives of which its first question takes one. Mended here and not in 2, so that games kept with 2 stay what they are.
- **What a player will notice:** in ***Chicago to New York*** the government takes the railway in 1917 if it is let, with its trains and what they earn, while the player goes on paying the upkeep of the track; in March 1920 all of it comes back, **with what the government has built beside it,** whose upkeep stays the government's. In ***War Effort*** the locomotives of the depots are won. In *Japan Trembles* the other company is given what trains are in Niigata.

Seen with the maps: *Chicago to New York* from 1905 to 1922 with a line from Chicago to Milwaukee, lent and given back; *War Effort*'s first question, which takes one of the two, and the *GG1* of its second depot, which the player gets for nothing (`crates/rt3ctl/tests/war_effort.rs`: the map's own events, but that the 35 loads at the port which event 23 asks for are none); *Japan Trembles* to 1970, where nothing is left out any more.

Tests: `crates/engine/tests/confiscate.rs`, `destroy.rs` and `mergers.rs`.

## Do it again

```sh
python3 tools/event-property.py author G1/month-12.gms case.gms
python3 tools/event-property.py stage > case.txt
python3 tools/oracle/play_stage.py vanilla-105 case.gms case.txt ev1
python3 tools/event-property.py read RUN --check docs/evidence/event-property-105-v1.json
```

For the second run `--everything` is added to each of the tool's commands, and the artifact is `event-everything-105-v1.json`.

The saves are private: `<name>-b2.gms` to `<name>-a5.gms` are moved from the staged copy to `RUN/b2.gms` to `RUN/a5.gms`.

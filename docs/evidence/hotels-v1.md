# Hotels, taverns, restaurants and post offices (v1)

2026-12-28, the fourth of the [things that were missing](manual-against-engine-v1.md). **A company can put them up by a station, and they earn by the passengers there, whoever's trains bring them.**

**Seen** in the running original 1.05, *Germantown*, June 1861 to May 1862, with two of each of the first three at Madison. **Read** in the program where an address stands.

## The original

| | Hotel | Tavern | Restaurant | Post office |
|---|---:|---:|---:|---:|
| **Costs** | $100,000 | $50,000 | $50,000 | $25,000 |
| **To run, a month** | $250 | $125 | $125 | $62.50 |
| **A group leaves** | $1,800 | $300 | $600 | nothing |
| **Chance as a group sets out** | 10 % | 40 % | 30 % | |
| **as it gets off to go on** | 40 % | 20 % | 30 % | |
| **as it arrives** | 30 % | 30 % | 30 % | |
| **From** | 1830 | 1800 | always | 1800 |

A group is a fifth of a load of passengers. The prices and what the first three cost to run and take were **seen**; the chances are read (`0x005f2ae8`).

- **Who may serve a station:** those within 7 cells of it (`0x0047fef0`). *Seen:* of two hotels the one 7.08 cells off took nothing in eleven months, the other $7,200.
- **One draw for a group** says at which kind it leaves its money, if at any (`0x00467a10`). So the three do not take from each other.
- **Two of a kind share.** Each draws, the near one with better luck: its distance and 3 more, times 1 to 1,000, and the least wins if it is under 5,000. So one that stands alone gets all up to 2 cells off, and half at 7. The game says it too: *Multiple hotels will cannibalize each other's sales* (`RT3.lng` 885).
- **Whose train it is does not matter.** *Seen:* most trains at Madison are another company's.
- **The money** is the owner's at once, as profit of industry, and so it counts for the goals that ask for that. *Seen:* the game's own page said $1,500 in March 1862, which is what the six took less what they cost.
- **A hotel sends out passengers and draws some**, as a large house does (its file).
- **A post office** has the mail near it wait twice as long ([express-v1.md](express-v1.md)). It earns nothing.
- **Bought again and sold** as any industry: half of the price comes back.
- **The list** has them on top, in yellow (*seen*). Two maps bar them, *War Effort* and *Greenland Growing* (`RT3.lng` 2549, `+0x4ab7`). No map lets a customs house be built that way.
- **Events** can change what they take: *Orient Express* alone, by 15 %.
- **The other companies never build one.** None stands in 1,937 maps and saves, but for ours.

## As built

- **The question before one is built says how many passengers it needs:** some 2 loads a year for a hotel or a tavern and 3 for a restaurant, to pay what it costs to run, beside what the company's trains carried last year. *Declared:* reckoned from the table above, five groups to a load, half of them coming and half going. In *Italy* a hotel at a station with one load a year lost $3,000 a year.
- **The order is that for an industry:** `{"build-industry": {"kind": "Hotel", "at": [x, z], "heading": 0.0}}`, and *Restaurant*, *Saloon* (the tavern) and *PostOffice*, the names of the files. Only in games with passengers.
- **No number in a game's record.** A game without one is what it was, and draws nothing more. The effects of events on them are in no digest: they show in the money.
- **In the window** they lead the list of the other buildings. While one is placed the pane says which stations it would serve, and that it is no use where there is none.
- *Not here:* the little signs on a station's page for what it has, and the colour in the list. The bot builds none.

## The same game in both

From the original's save of June 1861 to May 1862. The original was played once, this program twelve times.

| At Madison | Original | Here, mean of twelve |
|---|---:|---:|
| Hotel, 2 cells off | $7,200 | $9,600 |
| Two restaurants together | $3,600 | $4,300 |
| Tavern, 2.4 cells off | $2,400 | $2,475 |
| Hotel and tavern beyond 7 cells | $0 | $0 |
| To run, a hotel and a tavern | $2,750, $1,375 | $2,750, $1,375 |

Four stays at the hotel against five and a third are within the luck of so few. **The six of them took $13,200 and cost $11,125 to run:** at a station of this size the three near ones take more than thirty years to have their price back. They want a busy station.

## Checks

`crates/engine/tests/express.rs`: the shares of the three over six games against the chances, the books to the dollar, the distance, the bar, the sale, the event, replay. `crates/rt3play/tests/window_express.rs`: one bought by mouse.

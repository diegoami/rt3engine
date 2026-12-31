# The original's lists of trains, stations, companies and cargoes (v1)

2026-12-27, [#693](https://github.com/diegoami/rt3engine/issues/693). **Looked at in the running original 1.05,** at 800 x 600, in the bot's railway of *Britain* of January and February 1851, which has more than 34 trains. The pointer was rested on every part of a row
and what the game then says was read; rows, headings and buttons were clicked. The pictures are private. Claim level: seen, unless something else is said.

## The list of trains (`T`)

Four rows, or fifteen when it is made tall. **The rows stand by the train's number; nothing sorts or filters them.** A row has two lines and is 35 pixels high.

| Where | What | What the pointer says there |
|---|---|---|
| Left, over both lines | **A button for the priority:** a red triangle for *Normal*, a green tree for *High*, a stop sign for a train that the player has stopped. A click goes to the next; the words name a *Low* too | what the priority does, and what a click makes of it |
| First line | **The number and the next stop:** *2) Guildford*, with what it is doing in brackets: *Servicing*, *Unloading*, *Can't reach next station*. A famous train has a yellow star and its name in place of the number | how many stops it has, and the stop after this one. The star: that passengers pay 20 % more |
| Second line | **The train from its side:** its own locomotive and then every car, each with the picture of the kind of car its cargo has. An empty train is a locomotive alone | the locomotive: its name, top speed and age, *click to get more details on this locomotive*. **A car: its cargo, how full it is and what it will bring** (*Livestock. This car is 100% full, with a delivery value of $18K*) |
| Right, first line | **Coins** beside each other, one for about $10,000, the last one cut | *Delivery Profit : $99K* |
| Right, second line | **A gauge** with a needle | *Current Speed : 5 m.p.h.* |
| Under the row | **A line that grows from the right end to the left** as the train comes nearer to its stop: whole when it is there. Red for a train that stands or crawls, orange at 7 miles an hour, yellow at 12 to 14 | nothing of its own |

Anywhere else in a row: *Double-click for details on this train. Shift-click to lock the camera onto this train. Ctrl-click to rename this train.* One click alone marks the row and greys its words, and moves nothing. **A double click goes to the train** and opens its own window: stops, map, age, gauges for oil,
water and sand, and revenue, upkeep, fuel and profit of this year, the last and altogether, with the row itself at the foot between two arrows for the train before and after.

## The list of stations (`S`)

One line a station: a small picture of a station whose roof tells its size (seen: red, in two widths), **its name, *Freight: 19.3* and *Express: 9.6*,** the loads that can be hauled. In the order they were built, as far as was seen. The pointer says the same as a sentence, and: *Double-click for details. Shift-click to center.
Ctrl-click to rename.* One click marks the row. A double click goes there and opens the station's own window: the year it was built, and for each cargo its picture with the loads and the price, bright where something lies and grey where not.

## The list of companies (`C`)

The company's emblem, its name, and in the second line *Cash*, *Revenue* and *Profits*. One's own has a bright frame.

## The ledger's lists (`L`)

The ledger has four more, a page of nine rows each. **Every heading is underlined: a click sorts by it, the largest first, and another click turns that round.** Arrows at the foot go to the next page and back.

| List | Columns |
|---|---|
| **Trains** | the locomotive's picture; years old; oil, water and sand in per cent; speed; **profit of this year, of the last, and altogether** |
| **Stations** | name; year built; cargo out and in; revenue out and in |
| **Industries** | type; year built; purchase price; profit; loads consumed and generated. The company's own |
| **Cargoes** | the cargo's picture; its name; loads there are; new loads; loads used; average price |

A click on a row of the trains goes to that train and opens its window beside the book.

## The map of a cargo

The panel of the overview has five tabs at its left (cargo; holdings by company; profitability; grade of the track; traffic). On the first the names stand on the felt: **all cargoes alone in the middle of the first row, then five beside each other in the order of the alphabet, each with its picture after the name.** The chosen one is greyed in a pale frame.

## Where the pictures are in the installation

| What | Bag |
|---|---|
| Cargoes | `CargoIcons.imb`, in the order of the last number of each `CargoTypes/*.cty`, which counts from one; `AnyCargo.imb` for all of them |
| Locomotives and cars from the side | `CarSideView_1.imb` and `CarSideView_2.imb` |
| Gauge, needle, coin and the priority's buttons | `TrainIcons.imb` |
| Stations | `StationIcons.imb`: six in three sizes |

## What our window has of it

- **The cargoes' pictures**, on the map of a cargo as above, on the sheet of a station and of a train, in the choice of what a train takes on, in the ledger, in the lists of industries (what each makes) and beside the loads a goal asks for. One function draws them: `Skin::cargo`.
- **The list of trains** (`chrome/rows.rs`): number, next stop and what the train is doing; the locomotive and each car from the side, each body's own file naming its picture (`EngineTypes/*.car`: the bag at 192, the place at 252), the car being the one the rules load that cargo into in that year;
  coins; gauge; the line of the way. The pointer says on each part what the original says there, as far as this game knows it.
- **The list of stations:** picture by its size, name, freight and express. What lies there is read anew every ten ticks while the list is open. The pointer adds the towns it serves.
- *Declared:* a coin is $10,000, as counted. The needle lies flat at 60 miles an hour, or at the locomotive's top speed if that is more; in the original it stood about a fifth round at 14. The line is red at 0, yellow at 14 and green from 28 on, by the colours seen up to 14.
- **More than the original has, and kept:** figures in columns under headings that sort, and our button to find and sort trains (next section).

- **The ledger** (`chrome/ledger.rs`), since 2026-12-28 on the original's own book (`Ledger_Inside.imb`, its ribbon from `Ledger_Extra.imb`): the accounts by the year as before, **the list of trains and that of stations with the original's columns.**
  A click on a heading sorts by it, the largest first, and another turns that round. A click on a row goes to the train or station, and the book stays open beside it.
  *Declared:* the pages are chosen by their names at the head of the page; names are sorted from A on first; what is not known is a dash and stands last. *Cargo* and *revenue* are those of the last twelve months, this one among them: in the original they stood at a year's worth in
  February, but which year's was not seen. What left a station counts when it is paid. *Profit in all* is without the price of the train, and begins anew for a train that came with a company that was bought.
- **The upkeep on a train's own sheet** is that train's since 2026-12-28. Before, the whole railway's stood there under one train's name.

**Since 2026-12-28** ([train-priority-v1.md](train-priority-v1.md)): the button for the priority, and with it a train that the player stops; *Unloading* and *Loading* as states of their own; orders that name trains and stations.
**Missing:** the famous trains and their star; the page before a game from a save says which it loses ([save-state-import-v1.md](save-state-import-v1.md#famous-trains-which-are-not-known-here-yet)).
**Otherwise:** one click goes to the train or the station here, where the original asks for a double click. The list of companies has no emblem, and tells trains, stations, miles of track and the price of a share where the original has cash, revenue and profit. The ledger has no list of industries and none of cargoes: what they tell is in the list of industries for sale and one's own, and on the map of a cargo.

## One way for all lists

2026-12-29, on the owner's wish that the lists be less dull, the list of industry first. Code: `chrome/lists.rs`, `chrome/bars.rs`, `chrome/rows.rs`, `chrome/ledger.rs`.

- **On felt in the bar, on paper in the ledger,** as in the original. A picture at the left, two lines of words at the most, figures that end below each other at the right, one look for the row under the pointer and one for the chosen. Colour means something: green for what was earned, red for a loss or for what stands in the way.
- **Every heading sorts,** the largest first and names from A on; another click turns that round; what is not known stands last. The original does so in its ledger alone.
- **Industry,** which the original has in its ledger alone: its own painting of each building (`2D<model>.imb`, 393 x 171), name and town, what it takes in and makes as cargo pictures, up to nine full years as bars, the last year's figure, price or worth, and in how many years like the last it earns that back.
  Four pages: one's own, what one can pay, what is for sale, and all with their owners. Where there is little room the painting is cut at its sides, and the years are fewer.
- **Trains:** the original's row; its load, last trip, this year and speed in columns. *Declared:* a coin is $10,000 until the richest train of the list would have more than ten; then it is a tenth of that one's load.
  **More of a train than the original's row tells, for the owner wished to see it there** (2026-12-30; all of it ours, declared): under each car a bar for how full it is, which the original says under the pointer alone; gauges for oil, water and sand, in a game that has towers and sheds (headed *Stores*, or *Oil, water, sand* where the window is wide enough), in the colours of the original's window about a train, and with a red rim under a fifth;
  and beside the speed a mark that points up while the train gathers speed, down while it loses it, and is not there while it holds it: how far it came in the last tick against how fast it is at the end. A diesel or an electric locomotive has no gauge for water. A long train is drawn smaller where the row is narrow, so that all its cars show.
- **A train's own sheet,** part by part against the original's window (`TrainDetail.win`): its stops, its cargo and the buttons were there; now also its age, the three gauges, and revenue, upkeep, fuel and profit of this year, of the last (the original has none of that) and of all the years whose accounts the session keeps, which are five. Where it ran for longer, a line below has its profit of all its years.
  The arrows to the train before and after are the original's (`TrainDetail.imb` 143 to 146), under the button for the priority, and go round. In place of the original's own small map of the way, ours of the whole country has it in yellow while the train is looked at.
- **Stations:** what waits there as pictures, what there is most of first; the loads; and how many of the company's trains stop there, in red where a load or more waits and none comes.
- **What can be built** (the station pane's *other buildings*): painting, name and what it does, its cargoes and its price, grey where it is more than the company has.
- **Companies:** emblem, trains, stations, miles and the price of a share.
- **The ledger** has the cargoes' pictures as the original, and besides those the paintings and the emblems. A loss is red. The original has portraits on its list of players; ours has none, for which one a chairman has was not looked for.
- *Declared:* **which emblem is whose.** The player has the first of `CompanyLogo.imb`, and the others go by their numbers.

**The scrollbar** is the original's art (`GameWindow.imb`: arrows 50 to 53, plate 54, shaft 67; the smaller one 110 to 114 and 122). The plate can be dragged, a click beside it goes a page on, and at an end the arrow there is dim and cannot be clicked. Where all fits there is none. *Declared:* the original's plate has one length;
ours says by its length how much shows. A list is where it was when it is opened again, and keeps its first row while others come and go. The saved and recorded games of the start screen have the same bar.

To look at any of it without a screen: `cargo run --release -p rt3play --example window -- <recorded> 1707x960 <folder> list="List(Industry),Expand(true)"`.

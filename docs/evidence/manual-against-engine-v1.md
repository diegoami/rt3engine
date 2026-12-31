# What the original's game has and this one has not (v1)

2026-12-28. **The original's manual, read from cover to cover** (`manual.pdf`, 97 numbered pages on 48 sheets), each thing it lets a player do or tells them looked for in this program at `6259f9bd`. It is the list to work from.

**How it is known.** *Not here* means that no order and no control does it: the 30 kinds of order (`SessionOrder`), the 12 deals (`Deal`) and the window's controls were read, and the words searched for in the code. It was not played through in the window for this page. What the manual says of numbers was compared with the original's program where a page of ours says so, and is not settled here again. Where the manual and the program differ, the program counts.

**Weight** is for a player: **A** changes what can be won or how one plays; **B** is felt in most games; **C** is seldom missed. **Size** is a guess: small, middle, large.

## In short

**The game as such is here:** track, stations, trains, the economy, companies, shares, rivals, medals. What is missing comes in four heaps:

1. **Things to build and buy:** *all here since 2026-12-28:* electric track, hotels and post offices, cabooses and dining cars, a new locomotive for an old train.
2. *(done)* **Things to see:** four of the five overviews, and half of the ledger.
3. **Sound:** the music plays ([sound-v1.md](sound-v1.md), 2026-12-28); window, trains, buildings, weather and nature sound.
4. **What is around the game:** campaign, tutorial, high scores, multiplayer, map editor.

## What to do first

| | What | Weight | Size | Why here |
|---|---|---|---|---|
| 1 | *(done, [electric-track-v1.md](electric-track-v1.md))* **Electric track,** laid new or put over old, and with it the electric locomotives | A | middle | On **nine maps that begin in 1946 or later** 3 to 9 types of locomotive are electric, three tenths to two thirds of all that are sold there in the first 30 years: *New Beginnings* 8 of 12, *Poland* 9 of 14, *Italy* 9 of 15, *Dutchlantis* 4 of 7, *Eastern China* 7 of 14. Here they can be bought only for wire that the map has, as in *Japan Trembles*, and on no line laid since. The rules of running on it are there (`NoElectricTrack`), since maps have such track |
| 2 | *(done, [several-trains-v1.md](several-trains-v1.md))* **Another locomotive for a train,** and **a train like this one** | B | small | Here a train is retired, bought and given its stops again. The manual advises it every 20 to 30 years, so it comes in every long game, once for each train |
| 3 | *(done, [caboose-v1.md](caboose-v1.md))* **Caboose and dining car** | A | small | A caboose halves the danger of a breakdown, a dining car brings 20 % more from passengers; each takes one of 8 places. Both are choices in every train |
| 4 | *(done, [hotels-v1.md](hotels-v1.md))* **Hotels, taverns, restaurants, post offices** | A | middle | They earn by the travellers of a station, another company's too, and many goals ask for industry profit or own money. The rule of the post office is in the engine already; nobody can build one |
| 5 | *(done, [overviews-v1.md](overviews-v1.md))* **The other overviews:** profitability, grade, traffic, and what each company holds | B | middle | Traffic says where a second track is worth it; grade why a train crawls. Neither is told otherwise |
| 6 | *(done, [ledger-v1.md](ledger-v1.md))* **The ledger's other half:** the balance sheet, the industries, the cargoes, the players, the price of a share as a curve | B | middle | Ours has the accounts by the year with what each cargo brought, the trains and the stations |
| 7 | *(done, [sound-v1.md](sound-v1.md))* **Sound** | B | large | Heard in every minute of the original. Needs a program part to play sound and MP3, the first such dependency, so the owner decides |
| 8 | **The campaign:** 16 scenarios in order, with its own three levels | B | middle | The maps are here and can be played one by one. How a campaign's map plays is open ([#529](https://github.com/diegoami/rt3engine/issues/529)) |

**My advice is that order.** 2 and 3 are the cheapest gain, and 1 the greatest.

## Chapter by chapter

### 2 to 3: beginning (pages 10 to 21)

| The manual | Here | Weight |
|---|---|---|
| Tutorial | not here. The words above the map say what to do next | C |
| Campaign | not here, see above | B |
| New scenario, level, computer players | here, for **38 of the 41 maps** ([seven-maps-v1.md](seven-maps-v1.md)). The start screen does not offer *Greenland Growing*, *Pacific Coastal*, *State of Germany* | A for *State of Germany*, *France* and *Greenland Growing*, whose rules are missing |
| Another date to begin at, where a map allows one | not here: a game begins at the map's own | C |
| Sandbox: building is free | here | |
| Sandbox: shape the ground, plant, paint; all locomotives of all times; no towns that grow; breakdowns on or off | not here | C |
| Loading, saving | here, in our own way: each game is one game that keeps itself. **No second saved state of the same game** under a name of its own; one can go back by watching it and taking over | B |
| Loading a save of the original | here. Writing one: not | C |
| High scores | not here | C |

### 4: the window (pages 21 to 30)

| The manual | Here | Weight |
|---|---|---|
| Radar, nine buttons, clock with six speeds, help under the pointer, date and cash | here | |
| The view moves when the pointer is at the edge | only while track is dragged; else by keys, by dragging and by the radar | B |
| Overview: cargo | here ([cargo-map-v1.md](cargo-map-v1.md)) | |
| Overview: holdings, profitability, grade, traffic | here since 2026-12-28 ([overviews-v1.md](overviews-v1.md)) | |
| Settings of hot keys, scrolling, camera, dialogs | the options have some; keys cannot be changed | C |

### 5: track (pages 30 to 37)

| The manual | Here | Weight |
|---|---|---|
| Laying by dragging, obstacles, connections, double track, wood, stone and steel, tunnels, overpasses, long bridges over water from 1895, undo of several | here | |
| **Electric track** | here since 2026-12-28 ([electric-track-v1.md](electric-track-v1.md)) | |
| A bridge over a dry valley, and how often | here since 2026-12-28, with the original's four settings ([building-structures-v1.md](building-structures-v1.md)) | B |
| Branches from a bridge, a ramp or a tunnel | not here | C |
| Joining another company's line | here since today ([shared-track-v1.md](shared-track-v1.md)) | |
| Bulldozing track and buildings | here | |

### 6: stations and buildings (pages 37 to 42)

| The manual | Here | Weight |
|---|---|---|
| Three sizes, making one larger, towers and maintenance, *Flexible* and *Locked* | here | |
| Hotels, taverns, restaurants, post offices | here since 2026-12-28 ([hotels-v1.md](hotels-v1.md)) | |
| Building, buying, selling and upgrading industry | here | |
| Choosing the style of a station | not here | C |

### 7: trains (pages 42 to 56)

| The manual | Here | Weight |
|---|---|---|
| Choosing a locomotive by its figures, a route on the map or from the list, another's stations | here | |
| What a train takes: anything, express, freight, single cargoes; the least and the most cars at each stop | here | |
| **Every car by itself** (*Custom Consist*: say 3 of oil, 2 of coal) | here since 2026-12-28 ([express-v1.md](express-v1.md#what-a-train-takes)) | B |
| A stop at a tower or at maintenance as part of the route | not here; trains go there when they are low, as the original's do | C |
| **Caboose, dining car** | here since 2026-12-28 ([caboose-v1.md](caboose-v1.md)) | |
| **Replacing the locomotive, copying the train** | here since 2026-12-28 ([several-trains-v1.md](several-trains-v1.md)) | |
| Following a train, retiring it, its gauges, its priority, its money | here | |

### 8: companies and players (pages 56 to 62)

| The manual | Here | Weight |
|---|---|---|
| **Starting a company with as much of one's own money as one wants** | not here: the company stands when the game begins, with all of the player's money that goes in | B |
| Bonds, bankruptcy, shares, dividend, merger, rights in territories | here | |
| **Resigning without a new chair; another company after one's own is lost** | the second since `money` 6 ([without-a-company-v1.md](without-a-company-v1.md)). The first not here, on purpose (2026-12-28): the whole window, the orders and the bot take a company for given, and what becomes of a player who was dismissed would change in every game. The manual itself advises against it. Becoming chairman of another company by one's shares is [here](mergers-v1.md#a-vote-for-a-chair) | A in games of money, rare in play |
| Ledger: income statement, balance sheet | here, the balance sheet since 2026-12-28 ([ledger-v1.md](ledger-v1.md)) | |
| Ledger: stock, industries, cargoes, companies, players and what they are like | here since 2026-12-28 ([ledger-v1.md](ledger-v1.md)), but for what the players are like; the companies in a list of their own | C |
| The ledger opens at the end of each year | not here | C |

### 9: the stock market (pages 63 to 69)

| The manual | Here | Weight |
|---|---|---|
| Buying and selling, on margin, the broker's call, selling short | here; the rivals do it too | |
| The other players' holdings, by their portraits | in the ledger since 2026-12-28, without portraits | |
| The curves of price, book value, revenue, earnings and dividend | in the ledger since 2026-12-28 | |

### 10: cargo (pages 69 to 78)

| The manual | Here | Weight |
|---|---|---|
| Travellers with a place to go to, who change trains; goods that move without rails, by river, by sea, over mountains; factories; prices; the age of a station; the level | here, and held against the original on many pages | |
| **Power plants that sell electricity** (not in the manual, but in the game) | here; what they make is counted since 2026-12-28 ([seven-maps-v1.md](seven-maps-v1.md#the-electricity-of-france)) | |

### 11 and 12: multiplayer and the map editor (pages 78 to 93)

Neither is here, and neither is promised. **C** for somebody who plays alone, and each larger than everything above together. Maps made by others are not looked at on this page.

## Different, and not missing

- **The other companies** lay 17 % more track than the original's in five years of *Germantown*, 7 % more in ten, and 3 % less in four of *Southern Pacific*; one game of the original each ([city-bonus-v1.md](city-bonus-v1.md)). They lay no second track.
- **Two trains that meet at a crossing or a junction** do not see each other before they are on one line ([several-trains-v1.md](several-trains-v1.md)).
- *(done, `money` 5, 2026-12-28)* **A train that is retired is a loss:** what was paid for its locomotive goes under *misc. costs* (`0x004acda0`), as where a locomotive is replaced or a train is destroyed. No cash is paid. It holds for the other companies too, in new games. The original takes the price of the day; here it is what was paid, as at a replacement.
- ***Go West!*** has rules of its own by the owner's decision, and no locomotives of the date.
- **What this window has and the original has not:** the words that say what to do next, *Route*, the log of all that happened, games that can be watched again and filmed, and the bot.
- **Not looked at here:** whether what is there also looks and feels as in the original. That is [#677](https://github.com/diegoami/rt3engine/issues/677) for the world and [#693](https://github.com/diegoami/rt3engine/issues/693) for the lists.

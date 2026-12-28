# The ledger's pages

2026-12-28. The original's ledger has a page for each of these (manual, pages 59 to 61; `RT3.lng` 1185 to 1337). Ours had the accounts by the year, the trains and the stations ([original-lists-v1.md](original-lists-v1.md)). **Its layout was not looked at again in the running game for this page.**

| The original's | Here | Of whom |
|---|---|---|
| Income statement, haulage report | *Accounts* | the player's company |
| Balance sheet | *Balance*: cash, track, stations, trains, industry, bonds and what is left, now and at the end of ten years | every company: a further click on the name goes to the next |
| Stock report | *Shares*: price, book value, revenue, profit and dividend of one share, by the year, as numbers and as curves | every company, the same way |
| Train list, station list | *Trains*, *Stations* | the player's company |
| Industry list | *Industry*: type, town, year, what it earned this year and last, what it stands for; a click goes there | the player's company |
| Cargo list | *Cargo*: the loads that lie on the map, what a load is worth in the mean and at most, and near which town, and what was hauled this year | the map |
| Player list | *Players*: cash, shares, and both together | everybody who deals in shares |

- **Nothing new is kept.** The year's values of a share are lines 28 to 32 of a company's books, which the engine has kept as the original does; they are read by `Finance::a_share_in`. What everybody has is `Session::everybody`. Looking changes nothing.
- A heading sorts, as in the other lists. The curves run over the years that are over, at most ten, over one scale; each has the colour of its heading.
- *Declared:* the original's *New Loads* and *Loads Used* of a cargo are not counted here, and have no column; the town of the highest price stands in their place, which the original does not say. The page of the cargoes is worked out once a month.
- *Not here:* the loads by miles of the haulage report; that the ledger opens by itself at the end of a year; what the players are like.

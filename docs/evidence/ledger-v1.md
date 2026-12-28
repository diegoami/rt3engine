# The ledger's pages

2026-12-28. The original's ledger has a page for each of these (manual, pages 59 to 61; `RT3.lng` 1185 to 1337). Ours had the accounts by the year, the trains and the stations ([original-lists-v1.md](original-lists-v1.md)). What it says was held against the running game [below](#beside-the-running-original).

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

## Beside the running original

2026-12-28: one save of *Britain*, July 1845, 21 trains and 13 stations, opened in both. What was wrong here and is mended:

- **What trains and stations did before a game was taken over** was nothing. A save has it: a train's accounts of ten years and their sums (`+0x109`, `+0x131`, `+0x159`, `+0xfd` to `+0x105`; `0x004a7270`), a station's loads and pay, in and out, by the year (`+0x4c4`, `+0x4ec`, `+0x514`, `+0x53c`; `0x0047d7c0`), how much ran over each piece of track (`+0x22a`; `0x0048dfe0`), and the company's loads by the year (lines 22 to 27 of its books). They are taken over now. The first trains agree with the original to the last figure shown, and so do the accounts of 1845 and 1844. **No rule and no kept game changes: these are views, in no digest.**
- *Accounts* has what came in before by kind only, as the save does: passengers and mail, and goods.
- **A train's speed** in the list is a mean, to which the end of each month adds a tenth of its speed then (`+0x18e`, `0x004a8ec0`). Ours was the speed of the moment.
- Figures in per cent and speeds are cut, as there, and not rounded.
- A town's bakery, which nobody can buy, had a colour in the *Profit* overview.

**What a load is worth: ours is right.** The original shows a third. It adds the prices of every third cell and divides by the number of all cells (`0x0041e2b0`), and leaves out the thousands: its $66 for alcohol is our $206K.

*Declared:* the stations' page has the last twelve months, the original's the last full year. What a save has by the year is spread evenly over its months.

*Still missing:* the first page, the haulage report, the largest holders, the list of the companies, and the loads made and used of a cargo.

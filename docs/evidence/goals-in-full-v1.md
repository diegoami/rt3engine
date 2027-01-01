# What the maps ask for, told in full (#754)

2026-12-31. All 41 maps' events of a game alone were gone through for two things: a medal that hangs on something the window did not say, and a way to lose that is more than a year. The events were read. One thing was played in the original: [the medals of *Southern Pacific*](#what-was-told-too-shortly).

## What was told too shortly

| Map | What the map does | What was said | Now |
|---|---|---|---|
| *Alternate USA* | **Points with nine countries.** As each year ends, enough loads of that year add a point with a country and too few take one, from when the company may build there. Gold is for 10 points or more with all nine at the same year's end, from 1950. The world war and an election move points too | a list of loads, as if each were hauled once | medal, hint, the nine standings, and every country's yearly sums as data |
| *Japan Trembles* | Gold only if no more than 5 years from 1967 on ended with one of its lines missing | nothing | in the medal and as a step |
| *Mexico* | The industry profit has to be there by 1890, and the line to Chihuahua. **Without them it is lost as 1890 ends** | "Gold from 1895, industry profit $7,500K" | "by 1890", and the loss |
| *Southern Pacific* | **Lost as 1881 begins** without Los Angeles to El Paso. Lost as 1885 begins without a medal. Silver and bronze are given at a year's end from 1885 on, so **they never come** | "Silver from 1885; Bronze from 1885", and no loss | that they never come, and both losses |
| *Germany* | Lost as 1902 ends with fewer than 50 towns joined. A medal of the same day comes first | no loss | the loss |
| *Spanish Mainline* | Lost the 6th time that a year from 1881 on begins with less than $150K in cash | nothing | the loss, and how often it was so |
| *California Island*, *Dutchlantis*, *Italy* (from 1948), *Orient Express* (from 1881), *Poland*, *Third Republic* (from 1876) | Lost where the player runs no company | nothing | the loss |
| *Central Pacific*, *Rhodes Unfinished* | Lost where no company is left | nothing | the loss |

The other 27 say all that they ask, by this reading. *Mexico*'s bronze is for the line alone in 1890, and is given before the loss is looked at.

**That *Southern Pacific*'s two medals never come was seen in the original 1.05** on 2026-12-31. The end of a year is looked at before the date advances ([scenario-events-v1.md](scenario-events-v1.md)), so a medal "from 1885" at a year's end first asks as 1885 ends, and the map loses as it begins. Two copies of the map that begin in 1884, with one number changed so that bronze asks for the line to Wichita to be *missing*: nothing but the date stood in its way.

| Bronze from | January 1885 |
|---|---|
| 1885, as the map has it | "You've lost." |
| 1884, to try the copy | bronze |

Silver has the same date and moment by the map's events; it was not tried apart. The map's own page says "until the end of 1884".

## As data

`goal::goal` (`crates/rt3ctl/src/goal.rs`) has beside what it had:

- `relations`: the points and the number of countries asked, and for each country its name and territory, its points, whether years count there yet, and what a year's end gives or takes: the loads or dollars, this year's so far, and the years it holds in. Arizona's 35 loads of milk and Pacifica's 35 of livestock count from 1937 to 1944 alone.
- `losses`: in words, with the first year, and how often it came near where the map counts that.
- `medals`, `steps`, `wants`, `objective` and `unjudged` go by the standing where a map asks for one.

The scripted player has the loads as before (`goal_to_play`), so its games are the same.

## In the window

The briefing says each way to lose, after the medals. In a game of `money` 5 or less, as in `v0.12.0`, **not the eight whose loss is to run no company or that none is left:** whoever loses their company has lost the scenario at once there, on every map. From `money` 6 on the scenario goes on ([without-a-company-v1.md](without-a-company-v1.md)), and these eight are said too. Who has lost their company on one of the six maps that ask for one is told when the scenario is lost by it.

**On *Alternate USA* a click on a country in the pane** opens its page: its points, whether years count there yet, what a year's loads give and take and how many there are so far, *Find it*, and the way to the next one. Eight places have room in the pane; the last one, *and 2 more*, opens the eighth country. It needs a game with costs. `window_countries` goes through all nine at three sizes.

**Not told:** in the window, how often it came near on *Spanish Mainline*. The data has those; it does not have which events of *Alternate USA* move points beside the hauls. Nothing of the maps for several players.

`crates/rt3ctl/tests/goal_in_full.rs` holds the words of all 41 maps, and a year of *Alternate USA* in which Louisiana is opened and gets nothing: one point less there, none elsewhere.

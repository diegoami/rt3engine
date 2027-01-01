# Gaps between the original (as OpenRT3 Lab runs it) and rt3engine (v1)

2026-12-31. rt3engine at `128d3b1c`; the Lab as our fork builds it. The same saved games of *South East USA* (December 1844, December 1845, January 1850) were opened in both, and their windows laid side by side: 15 pictures, private, on Drive under `rt3engine/graphics-reference/gaps-2026-12-31/`.

**This page keeps the clean room.** It was written by the one who may read the Lab's source, and says only what a player sees and does. Nothing here tells how the Lab does it.

**The measure is the original 1.05.** The Lab is that program with its parts rewritten one by one; it lists no part as a stub. I met no window in which it departs from the original, but I did not look for that window by window. What the Lab has is therefore what the original has.

## Ten first choices

1. **Famous trains.** A train that sets a new speed record gets a name from the player and a yellow star, and its passengers pay 20 % more from then on. It is the only *rule* found missing that brings money in an ordinary game, and it came up in two of our own games. rt3engine has neither the record, the name nor the extra fare, and a saved game that has such a train loses it on loading, without a word.
2. **Send a running train to another stop at once,** by a click on the arrow beside the stop. Here one can only give it new stops.
3. **Found the company yourself:** how much of your own money goes in, how much from outsiders, its name and its emblem. Here it stands ready made.
4. **The ledger opens by itself at New Year,** with the year on its cover. The book is here; it only has to open, with a switch to stop it.
5. **A window for a new locomotive,** with a button to look at it. Here it is one line in the corner that is easily missed, and it decides when to renew trains.
6. **Buy and sell 5,000 shares at a click** with Shift. Here a holding of 50,000 takes fifty clicks.
7. **Find a town by typing its first letters** (F), and **ten views of one's own** to come back to by key.
8. **The newspaper as a newspaper,** with arrows to older issues. Here all news stands on the same green sheet.
9. **The start of a game:** another year to begin in; in a sandbox all locomotives, breakdowns on or off, towns that do not grow.
10. **Portraits:** of the chairmen, in the ledger and at the stock market.

1, 2 and 3 change how one plays. 4 to 7 are small and felt often. 8 to 10 are for the look.

## How to read the table

**Kind:** A missing here; B incomplete here; C here, and missing or incomplete there. **Weight:** A changes how one plays or what can be won; B felt in most games; C seldom missed. **Size** is a guess. **Known by:** *seen* in a picture of 2026-12-31; *played*, done by mouse and key that day; *docs*, our own pages or the original's manual; *text*, the words the original has for it; *source*, a search of rt3engine's. A thing known by *text* alone was not seen at work.

## Missing here (A)

| What | Where one meets it | How the original has it | Weight | Size | Known by |
|---|---|---|---|---|---|
| Speed records and famous trains | a window as the record falls; star and name in the list and on the train's sheet | the player names it; passengers pay 20 % more to ride; the window can be switched off, the bonus stays | A | middle | star and name seen (picture 1, 2); premium and window by text; lists page says the star is missing |
| Founding a company | list of companies, *Start New Company* | own money, outside investment, name, emblem | A | middle | entry seen; the window itself by manual and text |
| Ten views to store and recall | keys | one key stores, another returns | B | small | text; no key for it here (seen, 12) |
| Find a town by name | F | type the first letters | B | small | played (14) |
| 5,000 shares at a click | stock market | Shift with *Buy* or *Sell* | B | small | played: 18,000 to 13,000 in one click (8) |
| Ledger opens each New Year | by itself | the cover with the year, then the book; can be switched off | B | small | seen (3) |
| Switches for single windows | settings, *Dialogs* | ledger, locomotive, industry, record, city bonus, economy | C | small | seen (13) |
| Another year to begin in | choosing a map | arrows beside the date, where the map allows it | C | middle | seen (6) |
| Sandbox: all locomotives, breakdowns, no growing towns | start of a sandbox | three boxes | C | middle | seen (6); not here by docs |
| Sandbox: shape land, plant trees, paint | buttons in place of the company's | seen as buttons, not used | C | large | seen (7); not here by docs |
| Style of a station | arrows under its picture | *Auto*, or one chosen | C | small | seen (11) |
| A tower or shed as a stop of the route | the train's stops | can be put in the route | C | middle | docs |
| Waypoints on the track | the train's stops | a route can be led over a chosen line. rt3engine keeps those of a loaded game, and lets nobody set one | B | middle | docs |
| Keys of one's own choice | settings, *Hot Keys* | each can be changed | C | middle | seen (12) |
| Pointer, wheel and arrow speeds; camera kinds | settings, *Scrolling*, *Camera Controls* | three rates, three choices | C | small | seen |
| Full screen and picture size by key | keys, settings | F9, F11 and others | C | small | seen; no such key by source |
| Portraits, and what the chairmen are like | ledger, stock market, company | a face and a life story each | C | middle | faces seen (8, 15); stories by manual |
| Company's emblem to choose | ledger, *Change* | arrows beside the emblem | C | small | seen (3 onward) |
| Emblems over trains | settings, *Gameplay* | none, foreign ones, all | C | small | seen as a setting |
| Airplanes in the sky; reflections in water | the world | | C | middle | text and data; no word of either in the source here |
| Opening film and campaign films | start, campaign | | C | middle | setting seen; docs |

## Incomplete here (B)

| What | Where one meets it | How the original has it | Weight | Size | Known by |
|---|---|---|---|---|---|
| A running train sent to another stop at once | arrows beside a train's stops | a click on a grey arrow turns it. Here *New stops* gives a new route | A | small | arrows seen (2), what they do by text |
| New locomotive | window with a look at it | here a line in the corner and in the log | B | small | text; source |
| New kind of industry; factories that take in something else from a year on | windows | the recipes do change here by the year ([industry-recipes-v1.md](industry-recipes-v1.md)); nobody is told | B | small | text; no such words by source |
| Newspaper | a paper with a headline, arrows to older ones | here the common sheet; all of it can be read again | C | small | seen (4) |
| Stock market | row for each company with *Buy*, *Sell*, *View*; the curve and the largest holders open above it | here a sheet with the player's money, and the curve in the ledger. Largest holders are missing | B | middle | seen (8); ledger page |
| Ledger, first page | emblem, mean speed, change of the salary | here three years side by side, without mean speed and without how much the board raised or cut the salary | C | small | seen on the same day: all other figures and the investors' words are the same |
| Accounts | income over all the years (*Lifetime*) | here the last years | C | small | seen; not compared line by line |
| A station's sheet | *To* and *From* | here what lies there and where it pays best, which is more use; what came and went is not told | C | small | seen (10) |
| Next and last train, station, company by key | Page Up, Page Down | here arrows on the train's sheet only | C | small | text, seen |
| Grid and grade while track is laid | settings, *Gameplay* | here the grade up to the pointer; no grid | C | small | seen as settings; source |
| Branch from a bridge, ramp or tunnel | laying track | allowed | C | middle | docs |

## Here, and missing or incomplete there (C)

| What | Weight for a player | Known by |
|---|---|---|
| Words above the map that say what to do next | B | seen |
| *Route*: track between two stations by itself | A | seen as a button; docs |
| A bot that plays, and can take over or be watched | B | seen; docs |
| Every game can be watched again, and filmed | B | docs |
| Every order is kept as it is given, so nothing is lost at a crash. The original saves by itself once a year, as set | B | docs; setting seen |
| Log of all that happened | B | seen as a button |
| Trains: load in dollars, last trip, this year, gauges in the list; every column sorts; find and filter | B | seen (1) |
| Stations: what waits, and how many trains stop there | B | seen (10) |
| A station's price for each cargo beside the best price elsewhere | A | seen (10) |
| Industry: a list for buying, with bars for its years | B | docs |
| Panels that grow with the screen | C | seen as an option |
| 1.05 and 1.06 in one program, chosen at the start | C | seen |
| Runs without a window, by command | C | docs |

Our fork's nine open issues ask for these very things: runs without a window, comparison, replay, a diary, a walkthrough.

## Looked for, and no gap

- **The investors' mood** differed in the first pictures, which were a week apart over New Year. On the same day both say *fed up*, and a salary of $12,000.
- **Shares go by 1,000** at a plain click in both.
- **Low priority** for a train is here.
- **Brighter nights, light and weather held, trees hidden while track is laid, the view moved at the window's edge, renaming, undo** are here.

## Out of date in [manual-against-engine-v1.md](manual-against-engine-v1.md)

The campaign, sound and *Save as* are here now; the view moves at the edge; and the start screen lists all 41 maps, *Greenland Growing*, *Pacific Coastal* and *State of Germany* among them.

## Not known

- **The world itself was not compared.** rt3engine drew it without a graphics card, the Lab at its lowest detail. [#677](https://github.com/diegoami/rt3engine/issues/677) is the place for that. Sound was not listened to.
- The window as a record falls, the one for a new locomotive and that for founding a company were not seen: they need a game in the right moment.
- Bonds, dividend, mergers, territories and the campaign's screens were not opened in the Lab. For these, our pages were trusted.
- Left out as known: tutorial, high scores, multiplayer, map editor, writing the original's saves, the goal of *Alternate USA* (#754), a second company after losing one.

# The maps that the start screen did not offer (v1)

2026-12-28. The start screen offered 34 of the 41 maps; **it offers all 41 now.** **What keeps each of the other seven away, and what became of it:**

| Map | What kept it away | Now |
|---|---|---|
| *Mexico* | nothing: every rule is here | **offered** |
| *Southern Pacific* | nothing. One effect of its events (kind 29) is unknown, and in the original's program it does nothing either: it has two texts fetched for it and no more | **offered** |
| *Alternate USA* | nothing of ours. By the map's own fault silver, bronze and the loss never come ([why](named-maps-v1.md#a-fault-that-the-original-does-not-correct)) | **offered,** and the start screen says so |
| *France* | the electricity that a company's power plants make was not counted (kinds 868 to 871), and every medal asks for it | **offered:** it is counted since `rules` 12, [below](#the-electricity-of-france) |
| *Greenland Growing* | the land that is seeded was not counted (kind 872), nor the stations a train has visited (kind 122) | **offered:** both are counted since `rules` 12, [below](#the-seeds-of-greenland-growing) |
| *State of Germany* | the choice of a country: it gives the player one of three companies that stand on the map and ends the other two | **offered:** the choice is here since `rules` 12, [below](#the-choice-in-state-of-germany) |
| *Pacific Coastal* | its file is of an older version, 9610, which the reader refused | **offered:** [it is laid out alike](#the-older-file-of-pacific-coastal) |

## How they were tried

Each was begun from the start screen with costs, given its first line and a train with the mouse, and run for four years; then the program was closed and the game went on where it was (`crates/rt3play/tests/window_more_maps.rs`).

| Map | How the line was laid | Trips | The best year |
|---|---|---:|---:|
| *Mexico* | two stations, then *Route* | 12 | $211,000 |
| *Southern Pacific* | dragged out of the station at Los Angeles that stands on the map, round what is in the way, and a station put on its end | 12 | $382,000 |
| *Alternate USA* | the same, out of a first station of one's own | 7 | $480,000 |
| *France* | two stations, then *Route* | 10 | $489,000 |
| *Pacific Coastal* | two stations, then *Route* | 17 | $632,000 |
| *State of Germany*, as Hannover | dragged out of a first station at Hannover to Bremen | 7 | $218,000 |

*Greenland Growing* is another kind of game and was played to its end: [below](#the-seeds-of-greenland-growing).

*Southern Pacific*, *Alternate USA* and *State of Germany* want **all track to join** what the company has, so a second station cannot stand by itself there. The game says so as it refuses one.

**The bot wins neither of the first two,** and did not play *Alternate USA*, *France*, *Greenland Growing*, *Pacific Coastal* and *State of Germany*. With seeds 7, 8 and 9 it lost *Mexico* in December 1890 and *Southern Pacific* in January 1881, all six games, with 12 to 35 industries bought. The start screen says that the test player won no medal. That was the reason why *Southern Pacific* had not been offered before ([mergers-v1.md](mergers-v1.md#not-built)); a map may be hard.

## The electricity of *France*

Read in the original's program, and found in its saves.

- **A load of fuel makes 20 gigawatt-hours** in an electric plant and 120 in a nuclear one (`0x00411399`), counted by whole ones.
- **Two fuels are worth more than one.** A plant goes through its ways to work one after another, and at the second the loads of the first count again, in the money as in the electricity. One that burns coal and oil in like parts has 30 for each load.
- **By the saves:** 757 years of electric plants in saves of the original. 433 have 20.0 made for each load used, the others lie between that and 31, and none is under 20.
- **It counts for who has the plant** as it burns the fuel, and for the whole map (`0x0041144f`, `0x00411470`), this year and in all. What a plant made stays with the company that sells it.
- **It pays** as before: that rule was here already.

**A plant without fuel makes nothing.** One that was bought in 1950 for $850,000 in a trial, and to which no train went, lost $138,000 a year and had made 50 gigawatt-hours in twelve years. Bronze asks for 1,000 and gold for 8,500, so the map is about bringing coal and oil to the plants.

**As built:** `rules` 12, for new games of maps that ask for electricity and for no others. A kept game of *France* with `rules` 11 goes on without. The goal's pane has a line for it, *Electricity 0 of 8,500 GWh*. A save of the original that is gone on with begins its count at nothing.

*Not here:* the original adds the electricity to what a building made in the year, by which a town that shrinks chooses what to close. Here only the loads count for that.

## The seeds of *Greenland Growing*

A railway of two parts stands there with one train. No station, train or locomotive can be bought, nothing is hauled, and 250 pieces of track are left to lay. **The train sows the land it passes,** and the medals go by its square miles: 10,000 for bronze, 18,000 for silver and 23,000 for gold, all by June 2053.

**The rule,** read in the original's program and then looked at in it:

- **Every train is filled up to eight cars** with a car that holds nothing and weighs 80 tons, the *Bio-Accelerator* (`0x004acb56`).
- **Each of these sows as it moves** (`0x0044e7d0`): every cell of land whose middle is nearer than three and a half cells, once. No open water (`0x0044c570`). A cell counts for two square miles.
- **Where a train turns round,** its cars stand beyond the station, on the rest of the track there, and sow that land too.
- **A sown cell grows** to a wood in 30 steps: conifers above a height of 80, else mixed.

**Held against the original:** after the first way of its train, from Fiskenaesset to Avigaat, its status page says 1,100 square miles, and its save has 550 sown cells. **The engine sows the same 550,** not one more and not one less. The length of a car with its coupling, 54 world units, is fitted to them.

**Played with the mouse from the start screen to bronze** (`window_more_maps.rs`): one drag of 18 pieces joins the two parts near *Research Station - Bravo*, and the train is sent round to 14 stations. In June 2053 it has sown 14,220 square miles. Silver and gold need more ways than one, for much of the track lies off the shortest way between stations; they were not tried.

**As built:** `rules` 12, for this map alone. The window draws the eight cars and the woods that come up behind them, full grown at the month's end: the steps of growing are left out. The Train tool opens on the train there is, for none can be bought. A save of the original that is gone on with begins its count at nothing.

*Not here:* the days that pass by the hour. The original shows 1 January 2050 and an hour of the day, and a month here is a month there.

## The older file of *Pacific Coastal*

**The original treats it as the newer ones.** As it reads a map it asks for the version at ten places, and the highest number among them is 9608 (`0x00443e3c`). So 9609 and 9610 are read as 9701 is. One tag is another, that before the terrain (`0x2ee1` for `0x2ee2`), which the reader here has known for long.

**Held against the original,** where the map was begun for it: the same date, the same $2,200,000 and the same question, whether the company runs on diesel or on steam; all 46 towns of the sizes that the number 314 gives; the prices, the demand and what lies in all 16,640 cells within 2 % and nearly all alike; and all 677 buildings at their places ([what that took](new-game-openings-v1.md#the-second-version-ports)).

**Gold asks for 20 loads of coal *or* 10 of uranium.** The goal said *and*; it says *or* now, and one of the two fills both circles. No other map has such a choice in its goal.

Maps that others made with the program before 1.05 are read since too, if they have one of the two versions. The two maps of the original's tutorial are, and are not offered: their lessons are not here.

## The choice in *State of Germany*

Three companies stand on the map, the *Prussian*, the *Hannover* and the *Bavarian National Railway*, each with a chairman, 20,000 shares and $1,100,000, and none with a mile of track. As the game begins the map asks for a country. Its events then hand one company to the player and end the two others.

**What sets them apart** was read from their records, of 11,000 bytes each: the number, the name, the colour, the chairman, and **the one country in which the company may build**, its own. All other rights have to be bought. The rest of the difference is the map's, by events that were here already: 30 % more overhead for Prussia, stations 15 % dearer for Hannover, a better credit rating for Bavaria, and another task for each. *(The map's words give the last two the other way round. Its events do so in the original too.)*

**Held against the original,** begun once for each answer: the same company is left, with the same cash and the right in the same country, and the two others are *Liquidated*. All 1,873, 1,856 and 1,873 buildings stand where ours do.

**As built:** `rules` 12. The player keeps the company they have, which is number 1 whatever they choose, and gets the seat's right of way; all else is alike but for name, colour and chairman. The two others end at the choice, as they had built nothing. No other map of the installation has this effect (kind 24), so no other game is touched. Its name is not shown, as that of no company of the player's is.

## What had to be mended for *Alternate USA*

- The briefing promised *Silver, Bronze, for less.* It says now that they never come, for the map asks for another year to begin in.
- Its gold asks for eleven kinds of deliveries, too many for the briefing and for the pane, where they ran into the buttons. The pane lists seven and says how many more, and the briefing points to the pane.
- A sandbox of *Southern Pacific* has no other companies, and its gold asks for the highest book value of all: the start screen says that no medal can be won in one.

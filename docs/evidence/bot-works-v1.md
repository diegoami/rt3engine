# Industry as a business: what is there, and what is meant to be done (v1)

*The owner, 2026-12-30: "connecting industries and bringing wares out where they might be needed, or supplying them with raw materials, especially the ones we own to make them more profitable."*

**Nothing of this is built.** This page is what was counted before, and the plan. All of it is version 10 in rt3engine, seed 441, 34 maps, which are used up for looking by that.

> **Corrected on 2026-12-31.** Loads were counted here from the receipts of trips as if each were of one way. A receipt is of the whole round and names its first stop alone, so loads went to the wrong station or to none. They are counted by station and cargo in the engine now (`Session::hauls`), and a test holds the sum to all that was hauled. What was wrong is struck through below, beside what is right. Nothing else on the page rests on it.

## In short

- **The bot is an owner of farms and mines far from its railway.** Over all games it had them for 18,741 years, one counted for each industry and year. In ~~1.2 %~~ 1.4 % of these a station reached them (the second is of version 11, on the same maps), and of what they sold its trains took ~~half of one per cent~~ 0.7 % at the most.
- **A line laid for one industry does not pay.** One more station on track that is there does.
- **What pays is the freight.** The works themselves earn a little more for being served, whoever has them: some 4 % of their price a year where our trains call often, and 1.4 % for one train on a line of its own. The hope that a train makes our own works much more profitable is not borne out, but for some coal mines and cattle ranches.

## What was measured

| Question | How | Answer |
| --- | --- | --- |
| Do its trains serve its own industry? | the books and every trip of 34 games (`works_and_trains`) | Farms and mines: no (above). Of the few works it has that take in others' goods, 484 years, two thirds were by a station; at most ~~29 %~~ 40 % of their material came and ~~32 %~~ 46 % of their goods left by its trains |
| Does a line laid for one industry pay? | 122 lines on the first day of a game, two stations, one train, four years, against the same game without (`works_line`, [table](bot-trials/works-lines-441.tsv)) | 25 took in more than they cost to run. **4 came to 12 % a year,** with what the works gained counted in. Few loads are there when a train comes, for goods move off by themselves |
| What do the works gain by it? | the same | $36,000 in four years in the middle, 1.4 % of their price a year. Cattle ranches 8 %, coal mines 19 % and those only because they stood at a loss; meat plants and logging camps next to nothing |
| Do works that trains serve earn more than others of their kind on the map? | every industry and year of 34 games (`works_beside`) | ~~7.6 %~~ 8.2 % of their price a year more, on ~~28~~ 29 of 29 maps. ~~**Most of that is no gain by the train:** where a station begins to serve one it earns 2.1 % more than before, and the others in the same span 0.6 %.~~ **About half of that comes with the train:** where one begins to serve them they earn 4.9 % of their price a year more than before (532 cases, 2.7 % in the middle), and the others in the same span 0.6 %. The other half is that stations stand where trade is good |
| **Does one more station pay, on track that is there, by works that none reaches?** | 47 of them on 14 maps after twelve years: a small station on the line, one train to where its own railway has the best price, or from where it has what the works take; three years, against the same game without (`works_station`, [table](bot-trials/works-stations-441.tsv)) | The train took in, less its fuel and upkeep, **20 % a year** of what station and train cost, in the middle; 64 % of them over 12 %; 19 % at a loss. Cattle 58 %, cotton 63 % (3 cases), grain 17 %, fruit a loss. The upkeep of the station and the wear of the train are not in it |
| How many such places are there? | after 18 years, 28 games still going | Of 9,580 industries that can be bought a station reaches 761. **291 more lie within nine cells of its track, and at 146 of them a small station fits: five a game.** Of the 813 it owns: 21, 59 and 32: one a game |

**What it would take to serve our own that lie near our track:** at 32 of 59 a small station and a train, some $190,000 each. It would bring what the others bring, the freight; seven of the 47 were our own, in the middle 18 % a year. The other 730 lie farther off, and a line for them alone is what does not pay.

*Limits:* one seed; one train of six cars; the pick of the best by price and by last year's sales; the bot did not play on beside them, so nothing was built that would have used the money better, and no second train came.

## The plan: version 12

**One rule: an industry by its own track is a place for a station, as a town is.** Most of what a line needs is there already: the bot reads what lies at a station and what a load brings elsewhere, by the station's own list.

1. **Which.** Every industry within nine cells of its own track that no station of its own reaches, and at which a small station fits on that track. Twice a year, for that takes some looking.
2. **What it is worth.** As with a town the bot builds the station to look, and takes it back: then it knows the loads and the prices there. It weighs a train between it and each station of the same railway, in both directions, goods out to where they are dear and material in from where it is cheap, by the reckoning that lines have. Station and train have to bring 12 % a year, as a new line has, and it takes its turn among lines and industry for sale by what they bring for the dollar.
3. **Its cars.** Trains load what gains most by themselves. Only where the works are ours and wait for material does the train take that alone on its way there.
4. **Ours first where equal.** Of two that bring about as much, within a tenth, the industry of its own.
5. **Before it buys an industry:** one by its track is judged with what a train of ours would bring there. That is little by what was measured, so it decides between two that are nearly alike and buys nothing for itself.
6. **New stations of lines** are put, of the places that serve a town about as well, where they reach works too that trade in what the other end has or wants.
7. **What the watcher reads:** *Brings cattle from the ranch near Dodge City to the meat plant at Kansas City. A station by our own line, $60K.*

**Not in it:** lines laid for one industry alone, since they do not pay; buying what our trains serve for that reason, since that is no gain by the train; car by car for each stop.

**In two steps, each a version of its own,** for 6 changes every new line and the rest only adds: 12 is 1 to 5 and 7, 13 is 6.

**The trial of 12**, seeds 447 to 450 against the version that is then in use. Its condition is written on a page of its own before its first game. What it is to be: the guard, as for every version; and that the loads a year that its trains take from works or bring to them rise by a quarter at least over all games. **What I expect:** five stations a game at some 20 % are $30,000 to $40,000 a year each. That is seen on the map, and moves few medals.

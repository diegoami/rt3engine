# What the bot sees and does, and where a person sees it (v1)

2026-12-27, [#556](https://github.com/diegoami/rt3engine/issues/556), its first criterion. Read from the source of `objective`
(`crates/rt3ctl/src/player.rs`, `player/*.rs`, `goal.rs`, `goal/*.rs`). It takes the place of the audit
of 820c0f4, which was made before the bot bought mines first, judged trains by their account, and built towers, sheds and larger stations.

**What it compares with** is the window of this project, and in the last column the original's own, as far as Track C has looked at it
([what-the-original-shows-v1.md](what-the-original-shows-v1.md)). An empty field there says that nobody looked, not that it is the same.

**Since the bot's version 2** `objective` does without the first two of the three things below: it reckons travellers from the houses and the way, and time and fuel from the tables and its own trains
(`player/sight.rs`, [bot-blinkers-v1.md](bot-blinkers-v1.md)). The bot this page was first written of is played as `objective-1`, for comparison and not for wins. The third is still with both.

**The short of it, as it was found of version 1.** The bot gives all its orders as a person does, through the same checks. It reads **no event to come, no locomotive to come, nothing of the random
numbers, and nothing of another company that its page does not show**. But three things that weigh in its plans no person can read in the window:

| | What the bot has | What a person has | Fair in its place |
| --- | --- | --- | --- |
| 1 | who wants to travel from a town **to every other town**, with loads and fares, before a line is laid | one sum, and the names of three towns | let the window show the list for a station without a line, if the original does; else give the bot the sum and the three names |
| 2 | the minutes and the fuel of **every locomotive over every line that could be laid** | the speed each can hold, by cars and slope | reckon the time from that table and the length of the line, and the fuel from its own trains' accounts; or show an estimate for a line in the window |
| 3 | **how the world works in numbers**: that passengers wait 72 weeks, mail 62 and troops 102, that 0.3 of a pile of goods spoils in a year, that upkeep grows by (1 + 0.04 × age)², how long loading takes, what the level pays | nothing of it in the window; it was read from the original's program | what a year brings and costs, learned from its own stations and trains; or a page of help that tells everybody |

Without the first two together 40 golds of 48 stay, on 128 starts ([bot-blinkers-v1.md](bot-blinkers-v1.md)); what the third is worth is not measured. The third are not calls but numbers in `player.rs` (`comes_a_year`) and in functions it borrows from the engine (`older`, `mean_age`).

**Looking by building.** The bot sees a town's lists by putting a station there, reading and taking it back, at up to every open town in one day. The orders are in its log, a person can give the
same with the clock stopped, and the money comes back in full, as the original's tutorial says of *Undo*. The cash has to be there for each. So it is **the same right, used more
patiently than anybody would**: 46 towns on the first day of *Texas Tea*, and again at the end of a year in which nothing was built. It does make the first point heavier, for it is these stations whose travellers are read.

**Where the map binds track together** ([bot-joined-v1.md](bot-joined-v1.md)) no station can be built to look once the company owns track. There the bot looks from afar, as the original's map of cargo and its preview of a station let a person do.

**Finer than shown:** loads are read in full where the window gives a tenth; prices and profits are the same. The bot weighs a cargo from half a load on, so this moves little.

**All at once:** it compares every pair of towns, every industry and every price of an offer in one day. That is patience and not sight, and is not counted against it here.

## Every call

`shown`: a person reads the same in the window. `partly`: something of it, or by a way round. `none`: not at all, or far less. `no sight`: tells nothing of the map or decides nothing.
A test (`crates/rt3ctl/tests/fair_play.rs`) fails when the bot calls something of the session that has no row here, or a row has no call.
Since 2026-12-31 (#761) it goes by the names of the session's own methods too, whatever they are called on: until then it looked for the word `session`, and a review showed that a new question asked of the same game under another name passed. **No such question was found in the bot:** all it asks was in the table. It is a reading of the source and no lock of the compiler's: what a listed call returns can hold more than its row tells, and is looked at by a person.

| Call | What the bot takes from it | Where a person has it in our window | | In the original |
| --- | --- | --- | --- | --- |
| `all_track` | all of the company's own track, to name it in an order | the button *All* beside *Electric* | shown | the same |
| `any_station` | where the stops of its own trains are, to know the trains again | the train's stops, and the stations on the map | shown | only for its memory |
| `apply` | gives every order it plays by | the same orders as the window, checked by the same rules | shown |  |
| `asked` | the question a map asks and its answers | the question itself | shown |  |
| `assets` | what the company owns, for the yearly record and whether anything was built this year | the company page | shown |  |
| `bars` | whether the map forbids buying companies | the company page says so | shown |  |
| `books` | its own profit of last year, its debt and the rate of its bonds | the company page | shown |  |
| `build_bars` | whether the map binds the company's track together | the track tool says so when a line begins elsewhere | shown | the briefing; the preview of a station does nothing at a click, and the track tool says *Track MUST connect to your existing track.* |
| `building_at` | what stands at a place, and what it costs to take it down | the bulldozer's words where the pointer is | shown | the same |
| `building_ground` | what kind of building it is | the same words | shown | the same |
| `built_industries` | the works it built itself | the map and the list of works | shown |  |
| `built_stations` | its own stations | the list of stations | shown |  |
| `calendar_minute` | the date, to know how long ago it wrote its memory | the date in the bar | shown | only for its memory |
| `can_judge` | whether this engine can judge a medal | the goal pane says which it cannot | shown |  |
| `check_build_industry` | whether works can stand at a place | the preview at the pointer, tried place by place | shown |  |
| `check_double` | what a second track over a stretch costs | the quote before a second track is laid | shown |  |
| `check_station_on_track` | on which side of a line just laid a station can stand | the preview at the pointer | shown | the preview of a station |
| `check_take_down` | what taking something down gives and saves | the quote before it is taken down | shown |  |
| `check_trackside_station` | whether a station can stand at a place, on a grid of 23 units round a town | the preview at the pointer, tried place by place | shown | the preview of a station |
| `check_wire` | what a wire over it costs, and what the railway costs to keep then | the question before it is hung | shown | the same |
| `cities_connected` | how many towns are joined | the goal pane, *n of m towns joined* | shown |  |
| `clone` | tries several bonds one after another on a copy of the game before a company is bought | the window quotes the next bond alone; a bond cannot be undone | partly |  |
| `company_lost` | that the company is lost | the news | shown |  |
| `company_lost_on` | the day it was lost, for the line that says how a play ended | the news | shown |  |
| `cools_for` | how long no new offer can be made | the bank pane | shown |  |
| `date` | the date | the clock | shown |  |
| `deals_in_others` | whether shares of others are dealt in | the bank pane | shown |  |
| `finished` | whether the game is over | the end | shown |  |
| `freight_pays` | the factor of the level between a gain in price and what is paid | the level is chosen by name; its number stands nowhere in the window | partly |  |
| `goods` | loads and price of each cargo at a station of its own, also one built to look and taken back | the table of the station, loads to a tenth | shown | the same without any line: loads in reach and price of each cargo; the map of a cargo gives both at every place from the first day |
| `goods_at` | where a cargo of the goal lies, for the window; the player does not call it | the goal pane | shown |  |
| `goods_round` | where the map binds track together: the loads and the price of each cargo that a station at a town would have, without building it | a station built to look and taken back, which is refused there once it owns track; there is no map of cargo here yet | partly | the map of a cargo gives price and amount at every place from the first day; the reach is the preview's |
| `has_events` | which rules the game has | no sight of the map | no sight |  |
| `has_express` | which rules the game has | no sight of the map | no sight |  |
| `has_freight` | which rules the game has | no sight of the map | no sight |  |
| `has_obstacles` | whether houses stand in the way of track in this game | the preview of track goes round them | shown | the same |
| `has_pull` | which rules the game has | no sight of the map | no sight |  |
| `has_services` | which rules the game has | no sight of the map | no sight |  |
| `has_several_trains` | which rules the game has | no sight of the map | no sight |  |
| `hauled` | loads hauled, for the yearly record alone | decides nothing | no sight |  |
| `industries` | every industry of the map: place, price, what it makes, profit of the last two years | the list of works for sale and the card of each, with three years | shown | three years of revenue, material, labour and profit, the price, on a click, whoever has it |
| `industries_to_build` | the works on sale to build | the list of works to build | shown |  |
| `industry` | one of them | its card | shown | the same |
| `industry_cost` | what new works cost | the list of works to build | shown |  |
| `hauls` | what each of its stations sent and got of each cargo, for the record of a game alone | decides nothing | no sight |  |
| `industry_profit` | for the yearly record alone | decides nothing | no sight |  |
| `industry_rules` | whether the map forbids owning or building works | the pane of works says so | shown |  |
| `is_express` | for the yearly record alone | decides nothing | no sight |  |
| `is_shut` | which way to a medal an answer has closed | the goal pane is made by the same code | shown |  |
| `is_wired` | whether a way of its own has a wire | its own track | shown |  |
| `last_vote` | how a vote went | the news and the bank pane | shown |  |
| `lot_to_buy` | how many shares go at once | the button | shown |  |
| `lot_to_buy_of` | the same of another company | the button | shown |  |
| `market` | whether locomotives are on sale by the year | which rules the game has; the models to come are not read | no sight |  |
| `may_take_down` | whether a house may be taken down, and for how much | the quote before it is taken down | shown | the same |
| `month` | the month | the clock | shown |  |
| `most_dividend` | the most the board allows | the bank pane | shown |  |
| `net_worth` | the player's fortune | the bank pane | shown |  |
| `network` | how much track it has | the map and the company page | shown |  |
| `next_service` | where the next tower or shed for a train belongs | the window proposes the same place | shown |  |
| `objective` | the one goal of an older kind of map | the goal pane | shown |  |
| `on_sale` | the locomotives on sale today with price, upkeep and top speed; until when they are sold is there and is not read | the list of locomotives | shown | price, yearly upkeep, speeds; economy, acceleration and reliability in words |
| `on_sale_with` | the electric locomotives on sale, before there is any wire | the original's list shows them always; the window here only once there is a wire | partly | the same |
| `order_for` | makes the order of a way that was found | no sight of the map | no sight |  |
| `orders` | how many orders it gave, for its trace | decides nothing | no sight |  |
| `outcome` | won, lost or open | the goal pane | shown |  |
| `outlook` | for an offer for a company: who is sure to vote for it and how the public may; tried for every price | the same words at the price that is set, price by price | shown |  |
| `own_standing` | where its own towers and sheds of the railway it began with stand, to know them again in another session | they stand on the map | shown | only for its memory (`player/kept.rs`) |
| `personal_standings` | whether there are other players | the list of players | shown |  |
| `piece_stood` | which of its track was there at the start | the map on the first day | shown |  |
| `pieces` | its own track in pieces | the map; the tool that takes track down | shown |  |
| `pieces_held` | which piece a station holds | the refusal of that tool | shown |  |
| `pieces_in_use` | which of its track no train uses | the ways of its trains, one by one | shown |  |
| `places` | the towns and where they are | the map | shown |  |
| `player` | its own cash, revenue and costs | the top bar and the company page | shown |  |
| `prices` | the price list: locomotives, their upkeep, what a building costs to keep | the panes that sell them | shown | price and yearly upkeep of a locomotive; 5 % a year for track and stations |
| `purse` | the player's own cash and shares | the bank pane | shown |  |
| `quote` | what a deal in bonds or shares comes to | the quote before the deal | shown |  |
| `railways` | what stood on the map at the start | the map on the first day | shown |  |
| `recipe_of` | what works make and take in, and how much a year | the list of works to build and the card | shown |  |
| `richest` | for the window; the player does not call it | the goal pane | shown |  |
| `rights` | which territories are closed and what the rights cost | the map of territories and the refusal | shown |  |
| `rivals` | the other companies: share price, shares, profit of last year | the page of each company | shown |  |
| `rules` | the length of a month and of the game | no sight of the map | no sight |  |
| `scenario_rules` | the map's medals; where the game is lost is read too and shown nowhere, but `objective` does not use it | the goal pane is made by the same code | shown |  |
| `scenario_start` | the year of the start | the clock on the first day | shown |  |
| `sensible` | the locomotive that is cheapest to run over a usual line, for its first idea of a train | the window describes the locomotives; the bot weighs all on sale itself afterwards | partly |  |
| `service_price` | what a tower or a shed costs | the pane that builds them | shown |  |
| `services` | the towers and sheds that stood at the start | the map | shown |  |
| `share_price` | the price of its own share | the bank pane | shown |  |
| `size_for_town` | the size of station the original's companies would give a town, by its houses | the preview counts the houses a station reaches; the rule for the size stands nowhere | partly |  |
| `slopes_over` | `objective-1` and `scripted` alone: slopes and bends over every line between two towns that is not laid | the preview of track shows them for one line at a time, once it has something to start from | partly | the grade of track that is laid |
| `speed` | for the yearly record; the goal pane for a medal | the goal pane | shown |  |
| `standing` | how each condition of a medal stands; that of the loss is read by `scripted` alone | the goal pane is made by the same code | shown |  |
| `standing_of` | the points with countries and the losses that a map's events name (#754), for the goal in words; the player does not decide by them | the goal pane shows the points, and the briefing the losses | shown |  |
| `state_digest` | beside a person (`player/together.rs`): whether its own copy still is the game that is played | nobody needs it: it tells nothing of the map and decides nothing | no sight |  |
| `station_places` | which of its stations hang together | the map | shown |  |
| `station_price` | what a station of a size costs | the pane that builds them | shown | the preview gives the cost |
| `station_reach` | how many houses a station at a place would reach | the preview of a station counts them | shown | the preview shows the reach and the buildings in it |
| `step_ticks` | lets time run | the clock | shown |  |
| `stood` | whether a station was there at the start | the map on the first day | shown |  |
| `takings` | for the yearly record alone | decides nothing | no sight |  |
| `territories` | where the territories lie | the map of territories | shown |  |
| `tick` | the day | the clock | shown |  |
| `track_cost_for` | what the track of a way that was found would cost, before anything is built | the preview of track gives the price of a stretch | shown | the preview of track |
| `track_left` | how much track the map still lets it lay | the pane that lays track | shown |  |
| `track_per_unit` | about what level track costs | the preview of track gives the price of a stretch | shown |  |
| `track_pieces` | miles of its track | the goal pane and the company page | shown |  |
| `track_world` | water and land, and whether bridges over open water can be built this year | the map; the preview refuses | shown |  |
| `trains` | its own trains: age, account of the year, whether they wait | the list of trains and the sheet of each | shown | revenue, upkeep, fuel and profit of the year and since it was bought, its age |
| `trains_leave_at_once` | which rules the game has | no sight of the map | no sight |  |
| `travellers` | `objective`: those whom track of its own takes where they want to go, as the sheet of the station does. `objective-1` and `scripted`: at a station, **also one built to look at a town and taken back**, who waits for every town: loads and fare of each | for a town that a line of its own leads to: the same. For all others the window gives **one sum of loads and the names of the three towns** most go to, no fare and no amounts | **none** | **until a railway joins both places nothing**, a sum over the whole map apart; then the other stations by name, the mean profit of a load to each and how many would go |
| `trip_receipts` | what each trip brought; in games since `trains` 6 it decides nothing by itself | the last trip and the account of the train | shown | **nothing per trip and no travel time**; `objective` learns the speed of its trains from it once a year, as somebody can who watches them with the calendar |
| `usual_cars` | what a car of goods weighs on the average | behind the table of speeds of a locomotive, not named there | partly |  |
| `way_between_by` | the way between two stations of its own | the preview of track from one to the other | shown | the preview of track |
| `way_between_stretches` | the way between the places of two stations that are not there yet | a station is put down as a preview and track drawn from its end; both at once has no preview, so somebody builds one and takes it back | partly | the same |
| `way_over_own` | the way of a line that leaves its own track at any place, its price, and how far a train then goes | the preview of track, drawn from a place on its own line; how far it is, on the map | shown | the preview of track |
| `way_to_stretch` | the way of a line from its own track to the place of a station that is not there yet | the preview of track from its own end to the pointer | shown | the preview of track |
| `wire_is_known` | whether electric track can be laid yet | the switch *Electric* is there from 1904 on | shown | the same |
| `with_prices` | for research, another price of track; refused in games with the prices of the original | not used by `objective` | no sight |  |
| `work_at_a_stop` | the minutes a train stands to load and unload | nowhere; seen by watching a train | **none** | nowhere |
| `world` | land and water | the map | shown |  |
| `worth_by_piece` | what each piece of its track stands at and costs to keep | the quote of the tool that takes it down, piece by piece | shown |  |
| `would_reach` | the speed a locomotive holds with so many cars, on the level, in whole miles an hour | the table of each locomotive | shown | top speed in numbers for 1 to 8 cars on 0, 2, 4 and 6 % |
| `would_run` | `objective-1` and `scripted` alone: **the minutes and the fuel of every locomotive on sale, with 4, 6 and 8 cars, five years old, over every line between two towns** that is laid or not | a table for each locomotive: the speed it can hold with 2, 4, 6 and 8 cars on the level and on slopes. No time, no speeding up, no fuel | **none** | **no time and no fuel of a route, before or after**; to be worked out from speeds and grades |
| `yearly_upkeep` | what the railway costs to keep in a year | the company page | shown |  |

78 shown, 6 partly, 3 none, 15 no sight.

## Where the bot looks on a copy

Where a town has no place left for a station but where houses stand, the bot tries on a copy of
the game what somebody asks with the pointer before they pay: whether there is a place once a
house is gone, whether the draft of the line goes through, and what both cost
(`lay_where_houses_go`). **No day passes on the copy**, so it cannot say what time brings; the bot
stops if one did, and a test holds the date. It keeps the copy only where the line is laid, and
then the game holds the same orders as if they had been given there.

**Beside a person** ([together-v1.md](together-v1.md)) the bot does each step of its month on a copy before it proposes it, and what it proposes beside that too. No day passes there either, so nobody learns what comes: what a line costs and what its stations would show, a person finds out by building it and taking it back on the same day. **What a person cannot take back is not told:** how the vote on an offer for another company would end is left out, and a question that the map asks because of a step is shown only after the step was taken.

## Functions that are handed the whole game

| Function | What for |
| --- | --- |
| `first_train` | the first idea of a train; see `sensible` |
| `goal_to_play` | the goal pane is made by the same function; where a map asks for points with countries (#754, *Alternate USA*), this one has the loads that raise them for all countries at once, those that hold for some years alone among them. A click on a country in the pane opens its page, which tells them all with their years (`crates/rt3play/src/host/countries.rs`). In v0.12.0 there is no such page: there the pane has the points, and the loads of one country at a time, and what is said of it here was too much (#778) |
| `house` | the house that stands in the way of a station, and its price; on the copy of the section above too |
| `look` | its own trains: the locomotive and the stops of each, to know them again; for its memory |
| `offers` | the lines for which the map has promised a right or money, from the day on which both towns stood in a text that was shown; what it gives, from the event that gives it |
| `prices` | what the ways between several places for a station would cost; see `way_between_stretches` |
| `regions` | the territories by name and place, on the map |
| `route_order` | the way of a new line; the shortcut of the window for a route lays it by the same function |
| `services` | its own towers and sheds by place; for its memory |
| `stations` | its own stations by place; for its memory |
| `taken_over` | its own stations and trains |
| `to_the_month` | how many days the month still has |
| `told` | the diary at the end; decides nothing |
| `told_of_trips` | the trips of its own trains; none in a game of a save |
| `works` | the industries by place, to know its own again; for its memory |
| `reaches` | whether a station of a size would reach an industry; see `station_reach` |
| `replace` | puts the copy of the game on which a station is tried in the place of the game, and back; nothing is read by it |

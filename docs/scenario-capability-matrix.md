# What the original scenarios need of the engine

2026-12-23 · [#365](https://github.com/diegoami/rt3engine/issues/365) · by owner
direction. It says which general capabilities make more of the 41 shipped
scenarios playable, and how far each one is. **It changes no release claim**:
everything not in milestone 10 is proposed for 10b and waits for the owner to
open it.

The needs are read from the scenarios' own events
([scenario-events-v1.md](evidence/scenario-events-v1.md)): what the events that
give a medal test, and what sets the variables they test. Money, territories,
recipes and freight are in
[company-finance-v1.md](evidence/company-finance-v1.md),
[territories-v1.md](evidence/territories-v1.md),
[industry-recipes-v1.md](evidence/industry-recipes-v1.md) and
[freight-movement-v1.md](evidence/freight-movement-v1.md).

## Levels

**P** the format is parsed · **L** the engine loads it · **S** it is simulated ·
**K** it is kept in a save and replayed · **O** it can be observed · **G** it can
be worked in the window · **V** checked against the original in play · **H** a
person accepted it. A level in *italics* is reached with a declared rule that is
not the original's. No row has V for its whole behaviour, and none has H: C9 is
open.

## The three reference scenarios

| | *Go West!* | *Germantown* | *Texas Tea* |
| --- | --- | --- | --- |
| Start | 1840 | 1850 | 1888 |
| Connection | Boston, Buffalo | St. Louis, Cleveland | none |
| Dates | before 1856, 1861, 1866 | gold by the end of 1880; silver and bronze decided then | gold any week; silver and bronze decided at the end of 1918 |
| Money | none | book value $10M, $25M, $40M | company cash $15M; gold also net worth $15M |
| Industry | none | profit to date $5M, $10M | none |
| Freight | none | none | 50 loads of oil; silver and gold 30 of coffee from Mexico |
| Others | none | gold: the only company left | Mexico is restricted, $1M to enter |

## Capabilities

*Needed by* counts the scenarios whose medals test it, of 41. Held against the code on 2026-12-26, with `events` 3, `rules` 10, `rivals` 9, `trains` 4 and `towns` 2.

| Capability | Needed by | Reached | What is missing | Code | Proposed |
| --- | ---: | --- | --- | --- | --- |
| Calendar and deadlines | 41 | P L S K O G | older games of *Go West!* keep its declared, inclusive years | `engine::rules`, `engine::session` | 10b-1 |
| Medal rules from the map's events | 41 | P L S K O G | used by every map, *Go West!* too since #388 ([scenario-rules-v1.md](evidence/scenario-rules-v1.md)); a medal that needs a row below without S is named as not judged | `rt3_kit::events`, `engine::rules`, `rt3play::goal` | 10b-1 |
| Cities connected | 26 | P L S K O G | what a station covers is declared. The player's railway that a map starts with counts since #420 ([standing-railways-v1.md](evidence/standing-railways-v1.md)) | `engine::session` | 10b-1 |
| Scenario variables | 17 | P L S K O G | nothing known | `engine::rules` | 10b-1 |
| Choices, news, status lines and effects | 41 | P L S K O G | human control, which is a choice of company; the revenue of hotels, taverns and restaurants, which are not sold; *confiscate* of all, of buildings, and of track or stations alone, for which no map asks; and one kind, 29, nobody knows. What an event destroys is destroyed, whoever has it, since `events` 2, and trains and track with its stations are handed over since `events` 3 ([event-property-v1.md](evidence/event-property-v1.md)). An earthquake and the cost of electric track change nothing in the original either. All is shown and asked, and effects on cash, the player's too, shares, credit, interest, overhead, prices, output, costs, speed, power, reliability and what trains use up, sale, rights, variables and new buildings are applied ([scenario-effects-v1.md](evidence/scenario-effects-v1.md)) | `engine::effects`, `engine::rules`, `rt3play::news` | 10b-1 |
| Book value, cash, accounts | 14 | P L S K O G | nothing known. Fuel and upkeep by age are charged since #413 ([train-movement-v1.md](evidence/train-movement-v1.md)). The ledger shows what each year's cargo brought and each line of costs, and bonds count (#399, #403). Industry counts since #393 ([company-accounts-v1.md](evidence/company-accounts-v1.md)) | `engine::session::Assets`, `engine::prices` | 10b-2 |
| Loads hauled, by cargo | 13 | P L S K O G | nothing known. Passengers, mail and troops travel since #399 ([express-v1.md](evidence/express-v1.md)). A train takes on, carries and is paid for freight by the original's rules, and its loads are counted ([train-cargo-v1.md](evidence/train-cargo-v1.md)); *Go West!* keeps its fares. The company owns several trains that wait for each other ([several-trains-v1.md](evidence/several-trains-v1.md)) | `engine::carriage`, `engine::session`, `engine::freight`, `rt3_kit::recipes`, `trade` | 10b-3 |
| Average speed | 5 | P L S K O G | nothing known of the counting ([speeds-and-lines-v1.md](evidence/speeds-and-lines-v1.md), #411). Trains move by the original's rules since #413: pull, slopes, bends, breakdowns ([train-movement-v1.md](evidence/train-movement-v1.md)); weather is missing. Service towers and sheds are built, and trains served there alone, in new games ([service-buildings-v1.md](evidence/service-buildings-v1.md)). Double track is there since #427 | `engine::carriage`, `engine::pull` | 10b-3 |
| Territories and access | 12 | P L S K O G | **unknown** whether another company ever buys a right. Others have rights of their own, which events give and take, since #429. Miles of track, pieces by territory and joined territories are counted since #411. Rights are asked for, bought and given by events, and loads are counted by territory ([territory-rules-v1.md](evidence/territory-rules-v1.md)) | `engine::territory`, `rt3_kit::territories` | 10b-4 |
| Industry ownership and profit | 12 | P L S K O G | upgrades for money, hotels, taverns, post offices and customs houses. In towns buildings come and go since #494, and their sizes change by the year since `towns` 2 ([town-change-v1.md](evidence/town-change-v1.md)). Industry is bought, built and sold, and earns and is judged ([industry-ownership-v1.md](evidence/industry-ownership-v1.md)) | `engine::industry`, `engine::session`, `engine::freight`, `rt3_kit::recipes`, `trade` | 10b-5 |
| Personal net worth and shares | 12 | P L S K O G | control of another company by a vote without buying it. Shares can be sold short since `money` 3. *Highest of all players* is judged since #431. Shares of every company, mergers and the end of the player's bad company are there since #433 ([mergers-v1.md](evidence/mergers-v1.md)). All of it works in new games with costs beside *Go West!* ([money-and-shares-v1.md](evidence/money-and-shares-v1.md)) | `engine::money`, `rt3_kit::companies`, `rt3_kit::money` | 10b-6 |
| Other companies and control | 4 | P L S K O G | a choice of company; a second track laid by rivals. They look for an industry to buy since `rivals` 6. Since #429 those a map starts with run their trains, have books, and end ([rivals-v1.md](evidence/rivals-v1.md)); since #431 chairmen found companies, and all of them lay lines ([rivals-building-v1.md](evidence/rivals-building-v1.md)); since #433 the player's company can buy them ([mergers-v1.md](evidence/mergers-v1.md)) | `engine::rivals`, `engine::builders`, `rt3_kit::rivals`, `rt3_kit::companies` | 10b-7 |
| Levels of difficulty | not a medal test | P L S K O G | how freight, track, upkeep and rivals go by *Easy*, *Normal*, *Hard* and *Expert* since #577; which part of a level was seen in the original and which is read is in [difficulty-v1.md](evidence/difficulty-v1.md) | `engine::level` | done (#577) |
| A saved game of the original | not a medal test | P L S K O G | a game goes on from one, with its goals, news, companies and rights since #605, and from the window since #603 ([save-state-import-v1.md](evidence/save-state-import-v1.md), [for players](original-saves.md)). Not taken over: goods and passengers on their way, upgrades under way. Refused: a sandbox, a game of several people, one without a company later than its first minute | `rt3_kit::save`, `rt3_kit::events::progress`, `engine::session`, `rt3play::originals` | done (#605, #603), but for a try by hand |
| Bridges and tunnels | not a medal test | P L S K O G | bridges over water are built, priced and drawn ([bridges-v1.md](evidence/bridges-v1.md)). Stone and steel bridges, double track, tunnels and overpasses are built since #427, and a map's limit to track is kept ([building-structures-v1.md](evidence/building-structures-v1.md)). All of it can be taken down (#425, [taking-down-v1.md](evidence/taking-down-v1.md)). Nothing is built over dry valleys. Rivers and lakes above sea level are water to other companies since `rivals` 9 and to the player since `bridges` 2 ([rules](evidence/track-laying-rules-v1.md), [structures](evidence/track-structures-v1.md)) | `engine::bridge`, `rt3_kit::rail` | done for water (#377) and for tunnels, overpasses and double track (#427); valleys and electric track are the owner's choice |

"Needed by" 14 is any of book value, cash, revenue, profit, debt or track miles;
12 for territories is any test that names one.

## What was reached in play

**By a script, not by a person** ([scenario-plays-v1.md](evidence/scenario-plays-v1.md#with-industry-393), #387
and #393): in the games of that version, with costs, 25 of the 26 offered scenarios that had
goods ended with a medal.

| Came to | Scenarios |
| --- | --- |
| gold | Eastern Canada, Italy, Rhodes Unfinished, Louisiana, Crossing the Alps, Eastern China, Ireland, Argentina Opens Up, Spanish Mainline, Dutchlantis |
| silver, the best there is in this version | Central Pacific, South East USA, **Germantown**, **Texas Tea** |
| bronze, the best there is in this version | Britain, British Isles, Germany, Mississippi Valley, Orient Express, Tex-Mex |
| less than the best | Chicago to New York, East Coast USA (silver), Japan Trembles, Pacific NW, South East Australia (bronze) |
| nothing | War Effort: its map forbids building of any kind and gives its goods in a mode of its own ([the list](evidence/standing-railways-v1.md#what-war-effort-still-lacks)) |

**Since #394** these games also have the original's track price and locomotives. The table above is of industry
alone; now 22 of 25 end with a medal: *Spanish Mainline* and *East Coast USA* come one medal lower, and
*Pacific NW*, *Orient Express* and *South East Australia* are lost with seed 7
([that version](evidence/scenario-plays-v1.md#industry-and-the-originals-prices)).

**Since #397** the maps' choices are answered and their effects applied: 22 of 26 end with a medal.
*Coast to Coast* is offered again and won with gold; *South East Australia* gets its locomotives and
won bronze, or silver with other seeds. *Spanish Mainline*, *Japan Trembles*, *Pacific NW* and *Orient Express*
are lost with seed 7 ([that version](evidence/scenario-plays-v1.md#news-choices-and-what-events-do)).

**Since #399** passengers, mail and troops travel: 24 of 27 end with a medal, fourteen with gold. *Russia* is offered
and won with gold, as are *Central Pacific*, *East Coast USA*, *Italy* and *Spanish Mainline*. *Pacific NW*,
*Japan Trembles* and *South East Australia* are lost with seed 7
([that version](evidence/scenario-plays-v1.md#passengers-mail-and-troops)). They were 42 to 77 % of
what trains earned in two railways of the original, and are 13 to 92 % here.

**Since #403** there are bonds, shares and the player's own money, each map starts with its own founding, and overhead
and a salary are charged: 25 of 28 end with a medal, seventeen with gold. *Texas Tea*, *British Isles* and *Mississippi
Valley* are won with gold, *Third Republic* is offered and won with silver, and the same three as before are lost
([that version](evidence/scenario-plays-v1.md#bonds-shares-and-the-players-own-money)).

**Since #411** average speed, miles of track and joined territories are judged, and two faults of the script and its way with money are mended. 28 of 31
end with a medal, eighteen with gold: *South East USA* is won with gold, *Japan Trembles* with bronze, and *California Island*, *New Beginnings* and *Poland* are offered.
*Pacific NW*, *South East Australia* and *Poland* are lost with seed 7
([that version](evidence/scenario-plays-v1.md#speeds-miles-of-track-and-joined-territories)).

**Since #413** locomotives differ in pull, slopes slow a train, and trains break down, age and burn fuel, by the original's rules. 25 of 32 end with a medal, fifteen with gold: *Germany*, *Britain* and the new
*East of Mississippi* win silver, which asks for a speed; *Texas Tea*, *Orient Express*, *California Island* and *New Beginnings* are lost with seed 7, for a railway that has stopped growing costs more each year
([that version](evidence/scenario-plays-v1.md#pull-slopes-breakdowns-and-fuel)).

**Since #420** the player takes over the railway a map has for them. *Japan Trembles* wins a medal with seeds 7, 8 and 9, silver with one, where it won one of three. *Poland* is still lost,
*Rhodes Unfinished* has bronze with seed 7 in place of gold, and *Dutchlantis* bronze in place of silver
([that version](evidence/scenario-plays-v1.md#the-railway-a-map-starts-with)).

**Since #425** track and stations can be taken down, and the scripted player gives up what it took over and does not use. *Poland* is still lost with three seeds, by less. With seed 7 *Japan Trembles* and
*Rhodes Unfinished* are won with gold ([that version](evidence/scenario-plays-v1.md#idle-track-is-given-up)).

**Since #427** double track, stone and steel bridges, tunnels and overpasses are built, and three maps limit how much track is laid. That costs the scripted player: *Japan Trembles* is lost with seeds 7, 8 and 9, and *Italy* and
*Central Pacific* win silver in most plays. Second tracks change little elsewhere: with seed 7 *Germany* wins gold in place of silver
([that version](evidence/scenario-plays-v1.md#second-tracks-and-a-maps-limit-to-track)).

**Since #429** the companies a map starts with do business. No medal changed: the gold of *East Coast, USA* comes two to four months later
([that version](evidence/scenario-plays-v1.md#other-companies-do-business)).

**Since #431** chairmen found companies and all of them lay lines; others are on 21 of the 32 offered maps. *Third Republic* wins the gold that could not be judged before, with three seeds. *Britain* and *Germantown* can be judged and stay at silver: their gold takes mergers. Of the
60 plays that moved four win a better medal and ten a worse; with seed 7 *Eastern China* and *Mississippi Valley* are lost ([that version](evidence/scenario-plays-v1.md#rivals-build)).

**Since #433** the player can buy the shares of others and whole companies, and can lose their own. *Britain* and *Germantown* are won with gold, with seeds 7, 8 and 9. *Dutchlantis*, and with seed 7 *East of Mississippi*, are lost where they had bronze: the shareholders
dismiss a player whose railway loses money for years ([the present version](evidence/scenario-plays-v1.md#the-present-version-shares-and-mergers)).

**Since then** many rules have changed: towns by their year, weekly bills, levels, rivals 5 to 9, and what events destroy and hand over. **The 47 plays were last made with `trains` 3** ([*Trains 3*](evidence/scenario-plays-v1.md#trains-3-weekly-bills)); 320 plays of a script are in [experiments-campaign.md](experiments-campaign.md), of a program with `rules` 9
and `trains` 2, before there were levels. **None of these is of the rules as they are now,** and games start on *Normal* now, which is harder than what those were played on.

What would open most now:

- **A choice of company at the start**, for *State of Germany*, and *War Effort*'s own mode of goods.

## An order that opens scenarios

Each step makes the medals of these scenarios testable once those before it are
done. It says nothing of how well they play: a rival, a river without a bridge or
an event's effect can still be in the way.

| Step | Adds | Scenarios it completes | Sum |
| --- | --- | --- | ---: |
| 10b-1 | rules from events, connections, variables | Eastern Canada, *Go West!*, Greenland Growing | 3 |
| 10b-2 | company accounts | Italy, Rhodes Unfinished, Southern Pacific | 6 |
| 10b-3 | freight, loads hauled, speed | Central Pacific, Louisiana, Russia | 9 |
| | *so far (#381):* freight | *Louisiana. The other two count troops* | *7* |
| | *so far (#399):* passengers, mail and troops | *Central Pacific, Russia, and Alternate USA of the next step* | *10* |
| 10b-4 | territories | Alternate USA, Crossing the Alps, Dutchlantis, Eastern China, Japan Trembles, Pacific Coastal, Pacific NW, South East USA, War Effort | 18 |
| | *so far (#385):* territories | *Crossing the Alps, Dutchlantis, Eastern China, Japan Trembles, Pacific NW, War Effort. Pacific Coastal does not start; Alternate USA and South East USA (gold) ask for more* | *13* |
| 10b-5 | industry | Argentina Opens Up, Chicago to New York, East Coast USA, France, Germany, Ireland, Mexico, Spanish Mainline | 26 |
| | *so far (#393):* industry | *Argentina Opens Up, Chicago to New York, East Coast USA, Ireland, Spanish Mainline; Mexico can be judged and is not offered. France and Germany ask for more* | *19* |
| 10b-6 | personal money and shares | California Island, East of Mississippi, Mississippi Valley, New Beginnings, Orient Express, Poland, South East Australia, State of Germany, Tex-Mex, **Texas Tea**, Third Republic | 37 |
| | *so far (#403):* bonds, shares and own money | *California Island, Mississippi Valley, New Beginnings, Poland, South East Australia, Texas Tea, and British Isles of the last step. The other five ask for more: average speed, territories joined, the highest of all players* | *26* |
| | *so far (#411):* speed, miles, joined territories | *East of Mississippi, Germany, Orient Express, South East USA, State of Germany and Tex-Mex can be judged; how far each is from play is in the record* | *32* |
| 10b-7 | rivals | Britain, British Isles, Coast to Coast, **Germantown** | 41 |
| | *so far (#429):* the companies a map starts with | *Southern Pacific can be judged. The gold of Britain, Germantown and Third Republic waits for companies founded on the way* | *33* |
| | *so far (#431):* companies founded on the way, and lines | *Britain, Germantown and Third Republic can be judged. The gold of the first two asks for no other company left, which takes a merger to win* | *36* |
| | *so far (#433):* mergers | *Britain and Germantown are won in gold. Southern Pacific can be judged, and no play has won it* | *36* |

## Proposed first tasks

For the owner to approve when 10b opens. Each keeps the *Go West!* tests and old
saves passing.

1. **Evaluate a map's rules.** A pure function of a scenario's events and a table of
   facts gives the medal, the loss and each condition's progress. An unknown or
   unsupported measure makes the rule *not answerable*, never false, and the window
   says so. Accept when: the three reference scenarios give the table above from
   authored facts at each boundary (the last week of 1855, 1880 with 30 years
   elapsed, 49 and 50 loads), and *Go West!* keeps its present result through the old
   objective until the owner decides on its years.
2. **Start any version-9701 map** with that evaluator, its status lines and "what this
   version cannot answer yet". Accept when: *Eastern Canada* reaches its medal by
   script and through the window.
3. **Keep the ledger's lines.** Construction books assets, trains and upkeep book
   their lines, and book value follows. Accept when: high book value with low cash,
   and the reverse, give different answers in the same rule.
4. **Freight without a railway.** The grid of prices, demands and stocks of the
   freight record, headless. Accept when: a surplus moves along a river further than
   over a ridge, with no train, and the run replays bit for bit. Then cargo on
   trains, credited on arrival once, also across a save. *Done with #379 and #381.*

## Tests the freight and territory steps need

- A domestic load, one across a border each way, one carried on from an
  intermediate stop, an empty train, and a load saved in mid-journey: each credited
  as the original does (on arrival, from the train's previous stop, again for each
  leg) and never twice for one arrival.
- A river that is no border, and a border with no river.
- Building refused for want of access, for water, and for a footprint, each with its
  own reason.

## Open for the owner

- **Whether *Go West!* gets the freight** of the other scenarios. Its milestone 10 result
  rests on the declared fare. With goods a line earns a fifth to an eighth of that for a
  trip and about half for a year.
- Decided 2026-12-26: a new game starts on *Normal*, as in the original, with a choice of the four levels
  (#577); see [difficulty-v1.md](evidence/difficulty-v1.md).

- Decided 2026-12-23: *Go West!*'s years and its connection are the original's (#388); see
  [m10-objective-v1.md](evidence/m10-objective-v1.md).
- Decided 2026-12-23, "Use original numbers": track has the original's price and the window sells
  the locomotives of the date, in new games beside *Go West!* (#394); see
  [locomotives-on-sale-v1.md](evidence/locomotives-on-sale-v1.md).
- Whether known slips of the original's price tables are copied
  ([freight-movement-v1.md](evidence/freight-movement-v1.md)).

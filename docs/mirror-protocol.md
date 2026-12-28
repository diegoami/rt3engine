# The mirror: orders and answers between two games (v1)

2026-12-28, [#737](https://github.com/diegoami/rt3engine/issues/737), part of #678. **Our bot plays another game that is the truth.** That game saves; this engine takes the save over; the bot thinks here, with all its tries; what it wants done goes across in a player's words; the other game runs on and saves again.

Written from this engine's own orders and from the original's saves alone. Whoever carries the orders out (*the adapter*) needs nothing else of ours, and we need nothing of the adapter but its answers. **What is marked *open* is not settled:** say what suits, by message.

## A turn

1. The other game stands still (paused, no question open, no window) and is saved: `turn-1.gms`.
2. `rt3ctl mirror next --save turn-1.gms --memory bot.json [--answers turn-0.answers.jsonl] > turn-1.orders.jsonl`
3. The adapter carries the orders out one after another, **while the game still stands**, and writes `turn-1.answers.jsonl`, one line for each.
4. The game runs to the date in the first line's `until`, stands still, and is saved: `turn-2.gms`.
5. `rt3ctl mirror check --save turn-2.gms --orders turn-1.orders.jsonl --answers turn-1.answers.jsonl` says what stands there.
6. The next turn begins with `turn-2.gms` and the answers of this one.

The first proof is one turn: *Crossing the Alps*, 1.05, *Normal*. Should a step between 3 and 4 need the clock to run (a game that builds only while it runs), say so in the answers' `date`.

## Files

Text in UTF-8, one JSON object a line. A name that is not in this page may be added by either side and is left alone by the other. The same save, memory and answers give the same orders, byte for byte. The command writes nothing but its output and the memory file.

## Places

- **A place is `[x, z]` in the units of the original's save:** 92 to a cell of the map's ground. `x / 92` is the column and `z / 92` the row, with fractions; a piece of track has its corners as x, height, z in the same units. Heights are never sent.
- **`heading`** is in radians, as the save has a building's turn. The building's long side, along which its track runs, points to `(cos h, −sin h)` in `(x, z)`, and its track lies on the side of `(sin h, cos h)`: for a small clapboard station 49.87 units from its middle.
- **How near is near enough.** A building: within 46 units (half a cell) and 5 degrees. Track: anywhere within 92 units of the line that was asked for, **if it joins what it was to join**. What landed elsewhere is `done` all the same, with where it landed. Farther away it is `refused`.

## What things are called

No number of ours crosses. A thing is named by its place, so that both games find it, and with what helps to be sure of it:

| Thing | Is named |
| --- | --- |
| a station | `{"at": [x, z], "stop": [x, z], "name": "Zurich"}`: the building's middle, where trains stop on its track, and the name it has or would get. `at` decides |
| a train that the save has | `{"slot": 3, "locomotive": "Consolidation", "at": [x, z], "stops": ["Zurich", "Milan"]}`: its slot in the save, and by what it is known on the screen |
| a train bought in this turn | `{"made_by": 12}`: the number of the order that bought it |
| an industry, another building | `{"at": [x, z], "kind": "Steel Mill", "slot": 214}`: the slot is the save's; of one that was built this turn there is `made_by` in its place |
| a company | `{"id": 2, "name": "…"}` as the save has them |
| a territory | `{"id": 4, "name": "Switzerland"}` |
| a bond | `{"rate": 9, "due": 1895}`: of several that are alike any will do |

A locomotive, a cargo and a type of building have the name the game shows in English, with the installation's file name beside it as `file` where the two differ.

## The first line

```json
{"mirror":1,"map":"Crossing the Alps","rules":"1.05","save_sha256":"…","bot":8,"company":{"id":1,"name":"…"},"date":{"year":1875,"month":1,"day":1},"until":{"year":1875,"month":2,"day":1},"cash":1100000,"orders":14}
```

`orders` is how many lines follow. With none the bot wants nothing done this month: run on to `until`.

## Orders

Every order has

- `order`: its number, from 1, in the order they are to be done. The numbers begin again each turn;
- `do`: what;
- `date`: when the bot did it. It thinks at the beginning of its month, so nearly all have the date of the save. A later one may be done at once;
- `needs`: the numbers of the orders without which it makes no sense (a line needs its stations, a train its line). **If one of those was refused, this one is not tried** but answered `skipped`;
- `cost`: what it cost here, in dollars. Only to compare;
- `why`: in words, for a reader.

**Only what is to stand is sent.** The bot tries things and takes them back; those never cross, and there is no order to undo.

### Building

| `do` | Has | In a player's words |
| --- | --- | --- |
| `build-station` | `station` (`at`, `stop`, `name`), `heading`, `size`: `small`, `medium` or `large`, `track`: three places, the ends and the middle of the track it brings along | Build a station of this size here, turned so. The style is the adapter's to choose |
| the same with `on_track` | `station`, `size`, `on_track`: the place on the line where trains are to stop, `side`: `[x, z]`, a place on the side of the line where the house is to be | Put a station beside track that is there |
| `lay-track` | `points`: places, from the start to the end; `ends`: what each of the two joins; `double`, `electric`: true or false; `bridge`: `wood`, `stone` or `steel`; `tunnels`: `never`, `rare`, `average` or `common`; `overpasses`: true or false | Lay track along here. The points are the line's corners and bends, with straight track between |
| `double-track` | `stretches`: each a list of places along track that is there | Lay a second track beside these |
| `hang-wire` | `stretches`, or `all`: true | Make this track electric |
| `build-service` | `what`: `tower` (water and sand) or `shed` (oil), `on_track`, `side` | Put a service tower or a maintenance facility beside the line here |
| `take-down-building` | `building` | Bulldoze this house: the next order needs its ground |

**An end** in `ends` is one of `"free"`, `{"station": {…}}`, `{"track": [x, z]}` for a place on the company's own line, or `{"track_of": {company}, "at": [x, z]}`. **That it joins is what matters**, more than the way between. `bridge` is the one to choose where a bridge is needed at all.

### Trains

| `do` | Has | In a player's words |
| --- | --- | --- |
| `buy-train` | `locomotive`, `cars`: the most it takes, 1 to 8, `stops`: stations in their order, `takes` | Buy this train and send it over these stops |
| `send-train` | `train`, `stops` | Give this train other stops |
| `train-takes` | `train`, `takes`, and `station` if it is for that stop alone | Say what it loads |
| `retire-train` | `train` | Retire it |

**`takes`** is `"any"` (whatever pays most, the game's own setting), `"goods"`, `"express"`, or a list of cargoes: `["Steel"]`. In `buy-train` it is a list of `{"station": {…}, "takes": …}` for the stops that are not on `any`, and is left out where all are.

A train goes round its stops and begins again. It waits for no number of cars, and has the normal priority, unless a later version says otherwise.

### Industry

| `do` | Has |
| --- | --- |
| `buy-industry` | `industry` |
| `build-industry` | `kind`, `at`, `heading` |
| `sell-industry` | `industry` |

### Money and rights

| `do` | Has | In a player's words |
| --- | --- | --- |
| `issue-bond` | nothing more | Issue one bond of $500,000 at the rate that is offered |
| `repay-bond` | `bond` | Repay this one |
| `set-dividend` | `cents`: a share and year | Set the dividend |
| `issue-shares`, `buy-back-shares` | nothing more | The company issues, or buys back, one lot of its own shares |
| `buy-shares`, `sell-shares` | `shares`, `of`: a company | **The player** buys or sells shares with their own money |
| `offer-merger` | `company`, `price`: dollars a share | Offer this for the other company |
| `buy-access` | `territory` | Buy the right to build there |
| `declare-bankruptcy` | nothing more | |

### Questions of the scenario

`answer-question` has `answer`, the number of the choice from 1 as listed, and `question`, how it begins. **A question that is open as the game is saved is lost in the save.** So a turn ends without one: if one comes while the game runs, the adapter answers it with the first choice, and tells it in a line of its own (below). *Open:* whether the bot is to choose; that needs the question's words across, and a turn within the turn.

## Answers

One line for each order, in the order they were done, with

- `order`: its number;
- `answer`:
  - `done`: it stands;
  - `refused`: the game said no, or it cannot be done; nothing of it was left behind;
  - `part`: some of it stands and could not be taken back, with what in `landed`;
  - `skipped`: an order it needs was not done;
- `why`, for all but `done`: one word of the list below; and `said`, the game's own words;
- `cost`: what the company's cash, or the player's, went down by, in dollars (negative if it went up);
- `cash`: the company's after it;
- `landed`: where it is, in the words of the order: `station` with `at`, `stop` and `heading`; for track `points` and `pieces`; for a train its `slot`, if that is known; for an industry `at`. If it cannot be read off, leave it out: the next save tells;
- `date`: the game's.

| `why` | The game said |
| --- | --- |
| `money` | too little cash, or no credit |
| `water`, `ground`, `building`, `edge` | what lies in the way: water; too steep or uneven; a house or an industry (say which in `said`); the map's edge |
| `track` | it cannot join, cross or lie there |
| `rights` | no right to that territory, or the scenario forbids it |
| `not-there` | what the order names was not found |
| `not-yet` | it is not sold or allowed at that date |
| `limit` | no more track, bonds or trains are allowed |
| `adapter` | the game was not asked: the adapter cannot do it |
| `other` | anything else, with `said` |

What happened without an order is a line with `order` 0 and `event`: `{"order":0,"event":"question","question":"…","answered":1,"date":{…}}`. Events worth a line: a question, the end of the game, a window that had to be closed.

**What is refused is not asked again.** The bot's memory keeps it: the same station, line, building or purchase is left alone for a year of the game, and what was refused for `money` for a month. A house in the way that this engine did not know of is learned as ground that is taken.

## The check

`mirror check` takes over the later save and prints a line for each order: its number, `stands`, `elsewhere` (with how far), `missing`, `not-asked` (refused or skipped, and rightly absent), or `cannot-tell` for what leaves nothing behind in a save; then the company's cash, stations, pieces of track, trains and industries as the save has them, beside what this engine came to when it went on alone. It ends with 0 if nothing is missing.

## An example

```json
{"mirror":1,"map":"Crossing the Alps","rules":"1.05","save_sha256":"…","bot":8,"company":{"id":1,"name":"Alpine Railway"},"date":{"year":1875,"month":1,"day":1},"until":{"year":1875,"month":2,"day":1},"cash":1100000,"orders":4}
{"order":1,"do":"build-station","station":{"at":[30406.4,21298.7],"stop":[30406.4,21348.6],"name":"Zurich"},"heading":0.0,"size":"medium","track":[[30286.4,21348.6],[30406.4,21348.6],[30526.4,21348.6]],"date":{"year":1875,"month":1,"day":1},"needs":[],"cost":100000,"why":"for the line Zurich to Lucerne"}
{"order":2,"do":"build-station","station":{"at":[27110.0,24012.0],"stop":[27159.9,24012.0],"name":"Lucerne"},"heading":1.5707963,"size":"small","track":[[27159.9,24132.0],[27159.9,24012.0],[27159.9,23892.0]],"date":{"year":1875,"month":1,"day":1},"needs":[],"cost":50000,"why":"for the line Zurich to Lucerne"}
{"order":3,"do":"lay-track","points":[[30286.4,21348.6],[29100.0,21348.6],[27159.9,23290.0],[27159.9,23892.0]],"ends":[{"station":{"at":[30406.4,21298.7],"name":"Zurich"}},{"station":{"at":[27110.0,24012.0],"name":"Lucerne"}}],"double":false,"electric":false,"bridge":"wood","tunnels":"never","overpasses":false,"date":{"year":1875,"month":1,"day":1},"needs":[1,2],"cost":391000,"why":"It should earn about $90K a year"}
{"order":4,"do":"buy-train","locomotive":{"name":"Consolidation"},"cars":6,"stops":[{"at":[30406.4,21298.7],"name":"Zurich"},{"at":[27110.0,24012.0],"name":"Lucerne"}],"date":{"year":1875,"month":1,"day":1},"needs":[3],"cost":30000,"why":"for the line Zurich to Lucerne"}
```

```json
{"order":1,"answer":"done","cost":100000,"cash":1000000,"landed":{"station":{"at":[30406.4,21298.7],"stop":[30406.4,21348.6],"heading":0.0}},"date":{"year":1875,"month":1,"day":1}}
{"order":2,"answer":"refused","why":"building","said":"…","cost":0,"cash":1000000,"date":{"year":1875,"month":1,"day":1}}
{"order":3,"answer":"skipped"}
{"order":4,"answer":"skipped"}
```

The places and prices of the example are made up.

## What is open

1. Can the adapter place a station by `at` and `heading` to a unit, or only to a grid or a cell? Then how near is near enough has to be said anew.
2. Can it lay track along given points, or only from one end to the other by the game's own way? If the latter, `points` are to be taken in stretches, and it says how long one may be.
3. Is a train's slot of the save known to it?
4. Which kinds of order can it not do at all? They are answered `refused` with `adapter`, and the bot can be told beforehand not to plan with them.

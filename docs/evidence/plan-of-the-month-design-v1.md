# The plan of the month: how a player meets the bot (design, v1)

2027-01-01, for stage 2 of [#776](https://github.com/diegoami/rt3engine/issues/776). **The bot itself is behind it** ([together-v1.md](together-v1.md)): `together.rs` has it think on a thread of its own and carries orders and answers; `chrome/plan.rs` is the panel and `host/planned.rs` the map. `window_plan` plays with it, and with a partner that a test makes up for what has to come at a certain time.

## Who plays: three buttons in one place

Where *Let the bot play* stands in the bar: **I play | Together | Bot plays**, and the one in force is down.

| | In a few words | The bar shows |
|---|---|---|
| **I play** | You do everything, and the bot is silent | the game as it is today |
| **Together** | The bot asks before the large things and does the small ones. You can build too | the same, and the panel when it asks |
| **Bot plays** | It does everything, and you watch | the recorder's keys, as today |

Below 1,000 pixels, or where the bar has no room, *Play together with the bot* and *Play alone* are in the menu (`Esc`). Where the bot cannot play the two buttons are not there. While the bot plays alone its bar has *Together* and *Take over*.

## When it asks

- **The clock stops on the first of the month, and only if there is something to decide.** News and questions of the map come first; then the panel opens. After the last answer the clock goes on as it went before.
- **One decision at a time.** After an answer the next one of this month comes, weighed anew. The head counts them from the second on.
- **The view moves once,** so that all options lie beside the panel and over the small map. Then it is the player's.

## The panel

At the right of the world, where the log opens; the log waits while it is there. From above:

1. *The bot asks, January 1829*, and **Look at the map**, which makes it a small button at the edge, *January 1829: 1 to decide*. Nothing is decided by that, and the clock waits.
2. What is asked, and the money there is.
3. **The options as rows, and their figures under each other:** costs, a year, paid in. So four are compared at a glance, at 640 x 480 too, where four cards beside each other have no room. The bot's own choice has a star and is in hand at first.
4. **The one in hand as a card:** its train as the list of trains draws it, or the painting of the building; what it does for the medal; why, in one sentence or two; **Take it**, **Change**, **I do it myself**. Waiting is an option like the others, with *Wait*.
5. **None of these**, and **Take all this month**. Nobody has seen yet what the later decisions cost, so that one is asked for twice: the button then says *Yes, all: up to $1,100K*, which is the money there is.

*A year* is a forecast: the head says *hopes a year* where the names leave room. Years until it is paid back are red beyond 15, or beyond the year in which the game is decided.

**On the map** the option in hand is yellow, with its stations and what they reach; the others are thin and white. Each has its number there as in the list. The one under the pointer is shown as if it were in hand, without a click.

**Change** opens the knobs in the card's place: locomotive, cars, what they carry, trains, stations, tracks, each with *-* and *+*. That option then stands alone, for the knobs need the room. Its figures follow, as soon as the bot has tried it, and the line over them says what they were *as the bot had it*. An industry has no knobs and no such button.

**I do it myself** puts the right tool in hand with the towns set, and the panel gives way to *You build Birmingham - Nottingham. The bot waits.* with **Go on** and **Back to the plan**. On *Go on* the bot looks at the railway again. Whoever builds something else while the panel is open plays, and the same two buttons stand there.

## While it thinks, and what it did by itself

- It thinks on a thread of its own, and the window answers: *The bot thinks...* at the right, and *reckoning...* in the card while a change is worked out. The clock waits for it.
- **What it did by itself this month** is one line at the foot of the panel, and alone at the right where nothing is asked: *By itself the bot did 2 things this month*, with **Show**. It lists the six newest; the log has all. It goes with the month.
- **A question of the map** comes in the same panel: its text, the answers as rows, the bot's with its star, and for the one in hand what it does for the medal and why. *Answer so* in place of *Take it*, and no *None of these*.

## The option

*Options*, *Windows that open by themselves*, **While the bot asks, the game: Stops | Goes on.** It stops at first. Where it goes on, the plan comes as the small button, and one that the game has overtaken goes by itself as the new month is looked at.

## Keys

| Key | ToTEngine | Here |
|---|---|---|
| Enter | do it | **Take it, but only once an option was chosen** by a click or a figure. Before that the first Enter only puts a frame around *Take it*, for a player may be pressing it for something else as the panel opens |
| 1 to 4 | pace | the option; the kept views wait while the panel is open, as they do in the train window |
| X | N | None of these. N is the next piece of music here |
| C | - | Change |
| O | - | I do it myself |
| J | J | Go on |
| Esc | I play | Look at the map: folds the panel, and a second time the menu |
| Take all this month | - | no key: it can cost much |

## What it needs from the bot's side

- **Of an option:** a short name (*Birmingham - Northampton*), its kind, price, yearly earnings, years; one sentence for the medal and one or two for the reason; the train by the catalogue's name, its cargoes by car, and how many trains; the building and its type; the track as points, the stations as points and sizes; its orders.
- **Of a knob:** its name, its value in words, whether there is one before and one after. An answer with the changed option in about a fifth of a second, or the row says *reckoning*.
- **Of a proposal:** the question in one sentence, its area (line, industry, money), and which option the bot would take.
- **That none of them is refused today.** If one is refused all the same, the panel stays and says the game's reason.

## Open, to be decided

1. Whether *I play* keeps the trains that the bot looked after: *Mine* and the division of work are stage 3.

Looked at in the processor's view and the graphics card's (drawn by llvmpipe) at 640 x 480 and 1366 x 768, and at 2560 x 1440. The card's camera is raised to 55 degrees for a plan, for from its usual height the lines lie on each other at the horizon. By mouse and keys in `window_plan`: a line changed, refused a change, taken and built; folded, done by oneself, refused; a plan that waits while two months pass; and **the first five years of *British Isles* with the bot,** 26 questions, each answered by the mouse, every panel whole at 640 x 480, 800 x 600 and 1366 x 768. Two to four years of *Germany*, *France* and *Dutchlantis* went the same way. In the program itself (Linux, Xvfb): *Together*, a line taken by keys, *I play*.

What was learned from real proposals: a row names a line by its two towns and a purchase by what is bought, and the card says the rest where the row is too short; money that comes in has a plus; a yearly loss is red; choices that lie too far from each other for one view stand with their numbers at the edge of its free part, each with a tip that points there, and the view goes to the one that is taken in hand; a name that is too long for its row has a second line; news of the map lies over the panel and is read first.

**Closed and opened again:** a game that is played together comes back with the bot beside it and to the same question, in mid-month too. What the bot knows stands beside the game in `<name>.together`; *I play* and *Bot plays* take the file away. What was changed on a card and not taken is forgotten. From watching the bot, *Together* stands beside *Take over*. Both were tried in the program.

**None of these** says until when: *Not again before March 1832*.

**Several things in one choice** stand line by line in its card, with a bar where they are many. **No line among the choices:** where money could go into one, a muted line says that the bot found none that this money can pay for. That is what the bot found, not a proof: it tries only the best few.

**Won together:** *South East USA*, game 301, gold in August 1846, every click by the mouse (`a_scenario_is_won_together_with_the_bot` in `crates/rt3play/tests/window_plan.rs`, 2027-01-02). On the way, once each: a line built by hand from *I do it myself*, the game closed and opened at a question, a choice taken that was not the bot's, a train changed, and *None of these*; all else as the bot said, and it asked about everything. It was the first game tried, and it is one game: how often one wins together is not measured. It asked 246 times in eleven years and eight months. Each state of the bot plays another game, so the test asks for a medal, whichever. With *the large things* the same game was played once to silver, in January 1850, with 36 questions; there a No did not come about, and the other answers fell on other days.

**The bot's own choice comes at once,** the others one by one. They have their room in the list from the start, waiting stands last and is number 0, and none changes its number. When the last has come the list closes up; for half a second after that *Take it*, *None of these* and *Take all this month* do nothing, for the click was meant for what stood there.

**All that is said of a choice** is one text with a bar, so that nothing is broken off; where that has fewer than four lines the picture gives way.

**The record** (`crates/rt3ctl/src/whose.rs`): beside a game that is played together stands `<name>.record`, a line of JSON for each turn of the bot and each answer, only ever added to. It says who gave each order (the player, the bot's proposal that they took, the bot by itself), and what was offered, at which price and forecast, and answered. The log, the film, the list and the campaign read it. `cargo run -p rt3ctl --example record -- <game>.json` counts the answers and lists where somebody took another way than the bot's.

**The day it asks on:** where a newspaper lay over the first of a month, the clock could run a day or two between closing it and the bot's look; so a game went otherwise by how fast the machine was. No day goes by now before the bot has looked. Three runs side by side came to the same record, line for line. `a_paper_over_the_first_of_a_month_costs_no_day` holds it by itself at three speeds of a machine; without the mend the bot looks on the 3rd there.

**Open:** whether a game of the campaign still counts when it is played together. It does now; `counts_for_the_campaign` in `crates/rt3play/src/launch/campaign.rs` is the one place that says so.

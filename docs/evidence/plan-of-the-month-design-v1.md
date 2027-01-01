# The plan of the month: how a player meets the bot (design, v1)

2027-01-01, for stage 2 of [#776](https://github.com/diegoami/rt3engine/issues/776). **The bot itself is not behind it yet.** The panel, the map and the way of an answer are there (`chrome/plan.rs`, `host/planned.rs`, `together.rs`), with the types that `rt3ctl::player::together` is going to have. Who proposes is made up by a test (`window_plan`). Its lines and their prices are the game's own, its earnings are invented. The pictures show the original's art, so they are not in Git.

## Who plays: three buttons in one place

Where *Let the bot play* stands in the bar: **I play | Together | Bot plays**, and the one in force is down.

| | In a few words | The bar shows |
|---|---|---|
| **I play** | You do everything, and the bot is silent | the game as it is today |
| **Together** | The bot asks before the large things and does the small ones. You can build too | the same, and the panel when it asks |
| **Bot plays** | It does everything, and you watch | the recorder's keys, as today |

*Take over* becomes *I play*, *Let the bot play* becomes *Bot plays*. Below 1,000 pixels the bar has no room, as today: there the three are in the menu (`Esc`), and the panel's head says *The bot asks*. Where the bot cannot play, the two are closed, and the button says why.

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

**Change** opens the knobs in the card's place: locomotive, cars, what they carry, trains, stations, tracks, each with *-* and *+*. The figures of the row follow at once, and the line over them says what they were *as the bot had it*. An industry has no knobs and no such button.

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

Looked at in the processor's view and the graphics card's (drawn by llvmpipe) at 640 x 480 and 1366 x 768, and at 2560 x 1440. The card's camera is raised to 55 degrees for a plan, for from its usual height the lines lie on each other at the horizon. By mouse and keys in `window_plan`: a line changed, refused a change, taken and built; folded, done by oneself, refused; and a plan that waits while two months pass. **Not there yet:** the three buttons do nothing; a question of the map still opens its own window; a game that is closed comes back without the bot beside it.

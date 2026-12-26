# Finding and sorting trains in the list (v1)

2026-12-24 · [#485](https://github.com/diegoami/rt3engine/issues/485). The model is `client_core::roster`; the window's part is in
`rt3play::chrome` and `rt3play::host`. This version's own: the original narrows only its list of trains to upgrade.

## In the window

- A small button stands beside the trains' list, between its two arrows. **Nothing else of the list has changed**, and while nothing is
  chosen it has every train, by number.
- The button opens a page in the list's own rows, at its full height. Each row is something to choose by. A click shows
  what there is to choose, with how many trains each would leave beside what else is chosen; a click there chooses it.
- Choices go together. The list then begins with a row such as *44 of 60 trains: Running, Freight of any kind, Most revenue
  first*. A click on that row lists every train again.
- The choice holds until it is taken back or the window closes. It is in no file.

## What each figure is

The help strip describes the figure for the row under the pointer.

| Row | What it reads |
| --- | --- |
| What it is doing | Running, at a stop, waiting for the track, broken down, or without stops; and *bought this year*, where the game keeps the year |
| What it carries, or carried last | What is aboard now. If nothing is, what the last finished trip brought. *Nothing aboard now* is by what is aboard alone, so an empty train that brought coal is in both |
| A station it stops at | Any of its stops, not only the next |
| The revenue of its last trip | What the train was paid across all stops of its latest completed trip |
| Its profit this year | Fares paid to the train this game year, less its billed fuel and locomotive maintenance. Choose profitable, unprofitable or break-even trains |
| The same stops as other trains | The trains that stop at all of the stations named and at no other, in any order. A set of stops that one train alone has is not offered |
| Its locomotive | Steam, diesel or electric, and by type. What drives a type is the original's own field, `.lco` at 67 ([locomotives-on-sale-v1.md](locomotives-on-sale-v1.md)); it is not offered in a game that does not tell locomotives apart |
| How many cars it has | The cars behind its locomotive, full or empty |
| Its number | Ten numbers at a time: *60 to 69*. The window has no field to type in |
| Which comes first | By number, profit this year, revenue of the last trip, year bought, or current loads per car. Trains without the figure come last. Ties stay by number |

The list offers the choices supported by the game. A profit choice shows the year's operating profit in each train row.
Clearing the choice brings back the usual last-trip figure.

## What happens when

- **A train whose pane is open does not fit the choice:** its pane stays, and so does following it. It is only missing from the list
  behind it.
- **A train stops fitting while the clock runs:** it leaves the list, and comes back when it fits again.
- **A train is retired:** it is gone from the list and from the count, and the choice holds for the others.
- **A station that was chosen is taken down:** no train stops there, so the list is empty but for its first row, which names the station
  and leads back. The choice is not dropped in silence.

## Left out

- **Use over time, load factor and cost per mile.** The session keeps no such sums.
- **Search by name.** Trains have numbers alone.
- **A route line** as a thing of its own. The game has none; *the same stops* is what the trains' stops say.

## Lists at their full height

The pane's close button stands over the felt of a list at its full height, and lay on a row of it: in every such list, of stations, trains,
industries and companies. The rows now pass over its strip and go on where the low pane begins. At 800 × 600 with the original's art that
leaves room for 12 rows, where there were 14. The low list is as it was.

## Checks

- `cargo test -p rt3play --lib nothing_lies_on_the_rows_of_a_list`: every list, low and at its full height, in three window sizes, plain and with the installation's
  layout: no button and no tab lies on a row, and the page of choices shows all its rows without scrolling. It failed on the
  close button before the rows passed over it. The part with the installation's layout skips itself without `RT3_HOME`.

- `cargo test -p client-core roster`: every choice and every order over made-up trains, choices together, and what is offered.
- `cargo test -p rt3play --test window_roster`: by mouse at 800 × 600, over a made-up map. The trains listed for each choice; the list back
  to the pixel after it is taken back; the four cases above; and that the session's tick, orders and digest, and the saves and the orders kept, are as
  they were after a choice in every field.
- Once, by hand, for the first version of this (#497): the 60 trains of a whole *Germantown* with the original's art at 800 × 600, by this build and by the one before
  (`db0b560`). The two pictures of the list differ in the button's 21 × 24 pixels and nowhere else. The game's two files were the same after eight clicks
  in the page.

## Operating profit by train

**Declared scope.** The roster uses fares credited this game year less fuel and
locomotive maintenance charged to that train. The first interval begins at the
session start or import. The account clears when the company closes its year,
and a former owner's charges stay with the former owner's books. Train purchases,
station and track costs and company overhead are outside this figure.

Every receipt and bill still posts at its existing time and amount. A difference
in a kept game's digest or company ledger refutes the claim that the account is
only a view. For two trains on the same ledger, a moving train must receive its
own paid fares and weekly fuel. A train without orders must incur its locomotive
upkeep with zero fares and fuel. Both accounts must come back exactly on replay.

The filter has profitable, unprofitable and break-even choices. The two profit
sorts use the same amount, with trains that lack a figure last. Filtering, sorting
and reset must leave the session tick, state digest and order log alone. With the
choice cleared the ordinary train list must come back in purchase order.

On the archived Bath–Gloucester railway, the two train accounts matched the
company's fare, fuel and locomotive maintenance line changes within a cent.
The scheduled train earned fare and paid fuel. The train without orders
recorded $1,000 in locomotive maintenance through the two month charges.
Replaying the opening and scheduled orders reproduced both accounts. The
window tests exercised the profit choices, restored the full roster and
checked the session and its files before and after the choices.

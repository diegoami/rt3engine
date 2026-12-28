# Taking down track and stations (v1)

2026-12-24 · [#425](https://github.com/diegoami/rt3engine/issues/425). Implemented as
`engine::track` (`takedown.rs`: the network in pieces, and without some of them), `engine::session`
(`takedown.rs`: what refuses it, what it costs, what follows) and `rt3play::host` (`takedown.rs`: the window).

Claim levels: **corroborated** where two independent records agree, **inferred** where the
code reads so and nothing contradicts it, **unknown** where neither helps. Addresses are of the
executable, base `0x00400000`; `RT3.lng` numbers are the strings a function shows. **No original game was run.** What the engine does
instead is under [*Declared*](#declared).

## What the original does

One function decides, prices and does it: `0x0044b160`. The track pane's third button turns it on (`0x0050e5c0`, control 39008, whose picture
the window already had).

| What | Level | Where |
| --- | --- | --- |
| **What can go:** track, stations, service towers and maintenance sheds of the company's, and buildings that nobody owns | corroborated by the manual | `0x0044b160` |
| A round brush of half a cell. What it would cost is shown while it is moved, and it takes down for as long as the button is held. **Nothing is asked first** | inferred | `0x0050d740`, `RT3.lng` 622 |
| **A piece of track costs $500**, whatever it is and whatever it cost. An own station, tower or shed costs **$5,000** | inferred | `0x005ca06c`, `0x005c85b0` |
| It is paid in cash and is a miscellaneous cost of the year. A company without the cash is refused | inferred | `0x0044b160`, 420 |
| **Nothing is paid back.** What was paid for the thing leaves the books, as a cost of the year that takes no cash: of track with the miscellaneous costs | corroborated by the manual and the ledger's help (1313, 1318) | `0x00490bf0` |
| Of a station that loss stands with the *upkeep of stations*. The ledger's help says miscellaneous | inferred | `0x0040e1f2` |
| **A bridge, an overpass or a tunnel goes as a whole**, with its ramps | inferred | `0x004937f0` |
| **Refused:** another company's track and buildings; track within two pieces of a train's vehicle; track within two pieces of a station's own piece, unless the station goes in the same moment | inferred | 421, 422, 423, 424; `0x0041c010`, `0x0047f250` |
| **A station that goes leaves its track.** It is taken from the stops of every train. A train with none left stands still | inferred | `0x004b2820`, `0x004af610` |
| When track goes each train looks for its way again. One that finds none **stands where it is and keeps its stops** | inferred | `0x004ad260` |
| The bulldozer makes all track laid before it permanent. Undo is a thing of laying alone | inferred, and corroborated by the manual for leaving the pane | `0x0050d740`, `0x004a3db0` |
| A scenario can forbid the bulldozer. Of the 41 maps *War Effort* alone does | inferred; the word is named by the editor's list and read by the button | `+0x4adf`, 2559, 2588 |
| What becomes of goods that wait at a station that goes | unknown | |
| The effect that changes the price of bulldozing (`bulldoze-cost`, 101) is asked for buildings that nobody owns alone | inferred | `0x0044b160` |

**A building that nobody owns costs what it would cost to buy** (`0x0040d540`, in `0x0044b817` to `0x0044b8d0`), a house times its size, times the map's `bulldoze-cost`. The price doubles where another company's track is near, and doubles again where that is nearer than one's own (the distances are read but not checked in a game). **Seen 2026-12-27** in the running original at Badajoz, January 1876: a house of size 1 took $20,000 of the cash and a textile mill $750,000, each at one press and without a question.

**What was paid for each piece is in the map's records**, and adds up to the dollar to what the ledger has of track: $4,909,187 in *Poland* and
$11,035,386 in *Japan Trembles*, and for the stations $1,100,000 and $1,980,000. So *less any track you've bulldozed* (1318) is each piece's own price
(**corroborated**). In *War Effort* the pieces add up to $39.8M and the ledger has $33.5M.

## In the engine

Three orders: `take-down-track` with stretches of pieces, `take-down-station`, `take-down-service` (a tower or a shed). They are kept, replayed and resumed like all others. **They need
no version of their own**: a game whose log has none keeps its digests, and any game can be given one, older ones and *Go West!* too.

- **Pieces.** A line that stood on the map has the map's own. One the player laid is cut in equal pieces of the original's length or a little less, as its price and its miles count it.
- **The price, the loss and what refuses** are the original's, as above. In a sandbox it is free. `Session::check_take_down` says all that would follow: price, loss, upkeep and
  miles before and after, each train that does not just run on, towns that are no longer joined to another, and territories.
- **Double track** goes with its piece, both tracks at one price; tunnels, overpasses and bridges the player built go as a whole (#427, [building-structures-v1.md](building-structures-v1.md)).
- **What is left** of a line is a line on either side of the gap, with a free end that can be laid on again. A branch hangs on what is left of the line it left, or has a free end.
- **A train** whose stops still hang together runs on, if it can from where it is. If it would have to turn round, or one of its stops is gone, it loses its cargo and starts again at its first
  stop. With no way, or fewer than two stops, it loses its cargo and **waits for new stops**: it is in the list as *Has no stops yet*, and is never gone.
- **Books, upkeep, miles, joined towns and territories** follow at once. So do service towers: a train no longer stops where one stood.
- **Undo** does not bring back what was taken down, nor reach anything built before it. What is built afterwards can be undone.
- A station that is taken down keeps its number for itself; no other gets it.

## In the window

**Bulldoze** is the original's button in the track pane; *Single* goes back to laying. By mouse alone, at 800 × 600:

- The pointer lights up the piece, the whole bridge or the building it is on, and says why something stays.
- **A click** chooses a piece or a building, **a drag along track** the stretch between two places, and **Whole line** all of it to the next junction or station either way. A drag past a station
  leaves the track the station holds.
- **Then it asks**, on the half of the world that does not show the thing: what it costs and what cash is left, what leaves the books, what the railway costs to keep before and after, which trains lose what, and which
  towns lose their line. *Take down* does it. Nothing goes before that.
- Another company's track is named as theirs, and a click on it asks nothing.

## Declared

- The question before it is done, and the click, the drag and *Whole line* in place of the brush.
- A train without a way leaves the line and waits for stops, where the original's stands on the track with the stops it had. One that has to start again does so without its cargo.
- A station's own track that nothing joins goes with it, at no further price: a station put in the wrong place leaves nothing behind.
- What a stretch of the player's own line was paid is its share of the line's price, by length, with bridges as many times as dear as the price list has them.
- The pieces near a train are those within two of the ground from its head to its last car, by the engine's own lengths.
- Its town stays as old to the company as it was, so a station that is torn down and built again is paid no better.
- No event of the map is judged because something was taken down. The month's end sees it.
- Towers and sheds that stand off the track can go too. Since `obstacles` 1 buildings that nobody owns can too, `take-down-building`, at the original's price: our formula gives the $20,000 and the $750,000 that were seen. The window names the building, shows its price and asks first, as for track; the original asks nothing. No undo reaches it or what was built before it. A house in this engine is its kind's name with its size as a factor; the doubling near another company's track is read and not seen.
- *War Effort*'s ban holds in games with money. In a sandbox it does not, as the map's other bans on deals.

## The scripted player

What it gives up of the railway it took over follows one rule for all maps (`rt3play::player`, `idle.rs`): what no train uses now or used a quarter or more ago, where the upkeep it saves is 12 % of its price a year, as a
new line should bring, and twice the price in the years that are left; never what a train needs or the goal counts; and with a quarter's upkeep left in hand.

***Poland* is still lost** with seeds 7, 8 and 9, by $2.5M to $3.5M less in book value; the medal asks for $20M of the player's own. *Japan Trembles* and *Rhodes Unfinished* do better with two seeds of three each, and one of theirs
is worse; *Eastern Canada* keeps its gold. The figures are in [scenario-plays-v1.md](scenario-plays-v1.md#idle-track-is-given-up).

## Times

On a machine of 4 virtual cores: the pieces of *Poland*'s railway are found in 0.7 ms and of *War Effort*'s in 29 ms. A question takes 5 to 10 ms in *Poland* and 13 in *Japan Trembles*; on the largest railway,
*War Effort*'s, it took 66 ms before the ban was read. It is worked out once for each tick of the clock while it is open.

## Checks and commands

`crates/engine/tests/takedown.rs` (each rule on a made-up railway and on built track, with replay), `crates/rt3ctl/tests/standing_railways.rs` (the prices against the ledgers; three maps taken down line by line in an order drawn
at random, with replay; a pair saved and resumed), `crates/rt3play/tests/window_takedown.rs` (by mouse at 800 × 600, and *Poland* with the original's art),
`crates/rt3ctl/tests/playthrough_eastern_canada.rs` (two games of the version before with their digests).

```sh
cargo run --release -p rt3ctl --example taking_down -- "$RT3_HOME" Poland "Japan Trembles"
```

**In the real program** on Linux (Xvfb, 800 × 600, 2026-12-24) a line and a dragged stretch of *Poland* were taken down with pointer events alone, by a script that is not kept: the window asked, the two
orders were in the log, and the clock ran on. That is no replayed journey: the plans of `tools/x11-journey.py` have no step for the bulldozer yet. Nothing ran on Windows.

The journeys that have a plan were replayed with this version, and every check passed: *Eastern Canada* 69 of 69 on Linux and under Wine 9, *Go West!* 53 of 53 with costs on Linux and 43 of 43 as a
sandbox under Wine. None of them takes anything down. Private: captures, plans and programs are in `rt3drive:rt3engine/evidence/ui-takedown-2026-12-24-01/`.

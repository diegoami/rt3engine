# Running on another company's track (v1)

2026-12-28. Asked because no company in this game can join its track to another's (`Refusal::OthersTrack`). **In the original anybody can.** This page says what it does there and what it takes here. **Steps 1 to 6 are built, and every new game has them** (`shared_track` 1; [below](#in-which-order)).

**Seen** in the running original 1.05: *Germantown*, January to August 1860, a game of 120 months in which four other companies have lines and the player has a company without track. **Read** in the program where an address stands. **It also counts for a scenario's goal** ([below](#does-it-count-for-a-scenarios-goal)).

## The original

| Question | Answer | How it is known |
|---|---|---|
| **May I join another company's track?** | Yes, at its middle, by a drag like any other. No question, no message, no fee. The other track is red while track is laid | seen: 48 pieces from the line of *Madison & Dubuque* for $133K, the price of the track |
| **May my train run on it?** | Yes. Two stations of mine that only their track joins made a valid route, and the train ran it | seen |
| **May it stop at their station?** | Yes, at any, for nothing. The list of stations for a route has everybody's, with nothing said of whose they are. The train takes on what waits there and is worth more elsewhere, as at one's own ([below](#at-anothers-station)) | seen |
| **May I put a station on their track?** | No (`RT3.lng` 2903), nor bulldoze it (422) | read |
| **What does it cost?** | A share of what each trip brings, by how much of the way was theirs. Nothing for building, no rent by the month | read (`0x004abf00`), seen |
| **How is the share counted?** | Every vehicle of the train adds its way to the owner of the piece it is on (`0x004b0f47`, `0x004a6e70`), for three owners at the most. On arrival each gets revenue × their way / all the way, and the train's company the rest | read |
| **Does it come out so?** | One trip brought $12,522.53. *Madison & Dubuque* got $3,677.25 of it, under *misc. revenue*: **29.37 %**. By the length of the pieces between the two stations 1,224 of 4,189 units are theirs: **29.23 %** | seen |
| **Who gives way?** | The train that is not on its own company's track, whatever its priority is (`0x004b2580`) | read; the manual says so |
| **Breakdowns** | on the track of another company half as likely, and none on that of another human player (`0x004afdb0`) | read |
| **Do the other companies do it?** | **Never seen.** In 127 saves with track of two companies or more, and on the four maps that have such, no piece is joined to another company's, no train stands on another's track and none has another's station among its stops | counted; the same count finds the two joints made here |

**So it does not explain Germantown after five years,** where the companies here build more than the original's: there too no line is shared, at any month.

## At another's station

**Seen,** in the same game: a train between *Madison Crossing*, which is the player's, and *Dubuque*, which is *Madison & Dubuque*'s. Nobody asks for leave or for money, at the station or in the books.

- It came to *Dubuque* in January 1861 and left with four cars, three full and one at three quarters.
- It brought them in May. They made $62,967. $49,494 of it went to *Madison & Dubuque* as *misc. revenue*, for the way over its track, and $13,473 to the player: **21.4 %** kept.

**The same save, played here on the same route:** it leaves *Dubuque* in January 1861 with three cars of corn and one of livestock at 0.81, and brings them in June: $54,973, of which $43,376 goes to the owner and $11,597 stays, **21.1 %**. The months and the sums are not made to agree by anything: the two games draw their own weather and prices.

## Does it count for a scenario's goal?

**Yes, seen: two cities are connected for a goal when only another company's track joins them.** For [#711](https://github.com/diegoami/rt3engine/issues/711).

**The trial.** *Germantown* asks for *St. Louis* and *Cleveland*. The save above was given $40,000,000 of cash, and two branches were laid from the line of *Indianapolis & Lafayette* between *Lafayette* and *Indianapolis*, one to the west and one to the east. To save the long ends, the pair of cities in the scenario's four conditions was changed in a copy of the save. Nothing else of the rules was changed; the texts still say *St. Louis* and *Cleveland*.

| Pair asked for | The player's stations there | Joined by own track | Joined by all track | The original says |
|---|---|---|---|---|
| *Danville*, *Lima* | the one at *Danville* stood on a scrap of track of its own | no | no | no newspaper; *Unconnected*, also after some days |
| *Terre Haute*, *Lima* | both on their branch | **no** | **yes** | the newspaper *come together*, and *Connected* on the status page |

What hangs together was counted in the saves, not judged by the picture.

- **The status page of this map lags.** It shows a variable that the newspaper's event sets, and that event came only when the station pane was closed. Before that the page said *Unconnected* with the way complete. A trial that looks too early reads the wrong answer; this one nearly did.
- **A station must cover the city's cell.** Cells are 4 units wide, and a large station covers 5 by 5 of them. The first try missed *Danville* by one cell, and *Danville* and *Lima* was not ticked then either.

**Whose stations count (read; not tried).**

| Asked by | At the first city | At the second | Track between |
|---|---|---|---|
| *Company connects A and B* (condition 864, `0x004815d0`) | **the company's own** | **the company's own** | anybody's |
| *A and B are connected* (863) | anybody's | anybody's | anybody's |
| *Cities connected*, a number (866, `0x00422850`, `0x00420030`) | the company's own | **anybody's**, if it serves some other city and not this one | anybody's |
| The bonus for connecting a city (`0x00435930`) | anybody's | anybody's, the same | anybody's |

So one station and a short branch to a stranger's line would do for the bonus and for *cities connected*. The bonus of $100,000 for *Terre Haute* was paid the moment the station stood. That fits, but does not prove it: *Lima* was on the same track.

## What becomes of a joint when the other company goes

From the save of the trial above, with two joints to *Indianapolis & Lafayette* (126 pieces, 4 stations).

| | What the original does | How it is known |
|---|---|---|
| **The player buys it** | Every piece, station and train of it is the player's; the two joints are ordinary track of the player's own. Nothing is taken up | seen: 745 pieces became 871, joints between companies 2 became 0. Read (`0x00427e20`) |
| **It is ruined** | It is *(Liquidated)*, and its trains are gone. **Its track and stations stand, under its number, and both joints hold** | seen: given $20,000,000 of debt in a copy of the save, it was wound up within four years; 126 pieces, 4 stations, 0 trains, 2 joints. Read (`0x00426d60`) |
| **Is its share still taken then?** | Yes: the share goes to the books of a company that is no more, and the guest does not have it | **seen**: *Madison & Dubuque*, given $20,000,000 of debts, was wound up in 1863 and its trains were gone; the player's train ran on over its line. From January to May 1864 its *misc. revenue* grew by $67,225 and its cash by the same $67,225. Its books are not turned over with the year any more, so that the line keeps growing. Read (`0x004abf00`) |
| **It takes its own piece up** | No case. Track is taken up by a person, by an event of the map, and where a station is set or goes. A computer's company only takes back what it has just laid and could not finish | read: the callers of what removes a piece, as far as they were found |

So a joint ends in three ways: the player takes it up, an event destroys track on either side, or both sides become one company's.

## What it would take here

Every company here has a network of its own, and trains of two companies never meet. That is what would change.

1. **Laying.** `check_others` lets an end lie on another's track. The joint belongs to both networks: a piece of theirs gets a branch. Undo, the bulldozer and a company's end have to heed it.
2. **Ways.** A train's way is looked for over all track that hangs together, with the owner of each stretch.
3. **Meeting.** All companies' trains on one stretch are weighed against each other, with the last place for one that is a guest (this was to be `trains` 10).
4. **Money.** The share as above, on a line of the books that is there already (*misc. revenue*), and rule B of [rules-106-v1.md](rules-106-v1.md) with it.
5. **Another's stations as stops.** What is loaded there, and who has its passengers, was not looked at in the original.
6. **What hangs on it:** mergers and bankruptcy, rights in territories, `standing.rs` where a save has such joints (`JointWithAnother` drops them now), goals that ask for a connection (another's track counts, see above), kept games by a version of their own.
7. **The window:** a drag may begin and end on red track; the route's map shows it; the ledger tells what others were paid and paid.
8. **The bot** could reach a town over a stranger's line for the price of two short branches. That is the largest effect on play that is to be expected, and it would change every scripted win.
9. **The other companies** need nothing: they do not do it. They would only be paid.

It is a change of the kind that several trains was, through engine, window and bot. Points 1 to 4 belong together; 5 and 8 can follow.

## In which order

One number of its own, a boot field (`shared_track` 1). **No new game got it before step 5,** so no game was ever kept with half of it.

| Step | What | Where | Shown by |
|---|---|---|---|
| **1. The joint** | A path may begin or end on another's track, at its middle or its end. A joint names the other company and its path. Undo takes it away. What hangs together is asked over all companies' track | `track.rs` (`check_others`, `Join`), `Rails::chains` in `fleet.rs` | the two branches of the trial above, laid here; the price is that of the track alone |
| **2. Ways and meeting** | A train's way runs over all track that hangs together, and each stretch knows its owner. Trains of all companies meet; the guest gives way whatever its priority, and breaks down half as often there | `fleet.rs` (`route_on`, `meetings`), the fleets in `rivals.rs` | the trip of the first trial; two trains of two companies on one line |
| **3. The share** | On arrival each owner gets revenue × its way / all the way, three owners at the most, in *misc. revenue* | the books | $3,677 of $12,523, as seen (29.37 %; by length 29.23 %) |
| **4. Goals, saves, and on** | The table of stations above for the four kinds of question. `standing.rs` takes such joints from a save instead of leaving them out. New games get the number | `session.rs` (`CityToCity`), `Rails::connected`, `standing.rs` | *Terre Haute* and *Lima* ticked, *Danville* and *Lima* not |
| **5. The window** | A drag may start and end on another's track, red while laying. The route's map shows it. The ledger and the train's pane tell what a trip pays to others | `rt3play` | in the running program |
| **6. Another's stations as stops** | | | **to be looked at in the original first:** what is loaded there, and who has its passengers |
| **7. The bot** | A trial of its own, by the round of all maps | Track A | medals before and after |

**Step 1, as built** (`shared_track` 1; `track/shared.rs`, `session/shared.rs`, tests in `crates/engine/tests/shared_track.rs`):

- A path's end names the other company (`Join::Another`), not the other's path: those get other numbers as the company builds. The other's line does not change, not even by a point.
- It costs what the same track costs elsewhere, and leaves the line as a branch off one's own does. An undo takes it back.
- *Company connects A and B* looks at all track that hangs together. The other questions of the table came with step 4.
- Bought, the joint is a branch off one's own track. Wound up, it holds. Where an event destroys the track it is on, a free end is left, and no undo reaches past that.
- *Declared:* no joint where the other's rails are off the ground, as with one's own.

**Step 2, as built** (`session/shared.rs`, `session/fleet.rs`):

- **Ways.** Where the company has a joint, its trains look for their ways over its network and those it leads to made into one, each joint a branch, by the same code that makes two networks one in a merger. Slopes, bridges, wires and double track of the other's line are felt as one's own are.
- **Meeting.** A guest stops where a running train of the company whose line it is on comes to it or is on it, whatever its own priority is, and holds nothing while it stands; the other passes it. **The other company's trains do not look at guests at all,** which is the same thing said from their side. Guests among themselves go by the usual order.
- **Breakdowns** are half as likely while the head of the train is on another's track.
- **When the other company builds, or loses track,** the trains look for their ways anew. One without a way stands and waits for stops, as after track of one's own is taken down. When the company is bought, they run on.
- *Declared:* a guest whose cars are still on the other's line gives way as well.
- **Water, sand and oil: a guest takes them at the owner's towers and sheds.** Read: a train that is low looks along its way for a building of the kind (`0x004a7a30`) that is finished and near enough (`0x004a7970`), and neither asks whose it is. Not seen in play.

**Step 3, as built:**

- **The way is counted from stop to stop** (`0x004a6e70`; it begins anew as a train goes for its next stop, `0x004ab830`), over whose line it lies, for three owners at the most in the order the train comes on their lines. A fourth has nothing.
- **At the stop what the goods bring is split:** each owner has the whole × its way / all the way in cash and under *misc. revenue*, and the company that runs the train the rest, under express and freight. The train's own account has the rest as well. A test has one trip after another split to nine places by the way.
- **A company that was wound up has its part as well,** as the original gives it to it.
- By the rules of 1.06 a load can bring a loss ([rules-106-v1.md](rules-106-v1.md), rule B). Then the owners bear their part of it: 1.06 has dropped the test there too. Read, not seen.
- *Declared:* the way is that of the head of the train, not the sum of its vehicles' ways. Between two stations both come to the same, but for a part of a train's length.

**Step 4, as built:**

- **Whose stations count** goes by the table above, for the player's company and for the others' alike, for cities and for territories.
- **A save's joints are taken over** (`save_state` 8): where a piece of the player's is linked to one of another company's. The pieces meet only about there, so a joint may lie up to half a unit beside the other's line.
- **It agrees with the original on its own saves.** Four of the trials above, taken over: *Terre Haute* and *Lima* are joined in the save in which the original says *Connected*, and still are after the other company was ruined, and *Danville* and *Lima* are in none. In the save before the station of *Terre Haute* stood on the line neither pair is joined. Without the rule none is, but for the save in which the other company was bought.
- **What another company built since the game began counts like what the map gave it.** Its stations and towers are at the line beside them. At first they were at none, so that nothing was connected over them and no guest took water there; found with the first bonus that should have been paid to another company.
- **The bonus for connecting a city** goes by the same: [city-bonus-v1.md](city-bonus-v1.md).

**Step 5, the window, as built:**

- **A drag begins and ends on another's line as on one's own:** within the same few pixels, where that line is nearer than one's own, and it leaves or meets it along the way it runs. A free end or a station that is near goes first. What the pointer says is *a branch off another company's track*. In a game without shared track the same drag is refused, as before.
- **The stations that hang together over another's line** are offered as stops for one train, and count as joined for travellers, for the next step that the window names and in the lists. The route's map shows the others' lines already.
- **The last trip** says what of it went to those whose track it used; the lists have what the company kept. What others pay the company is *misc. revenue* in the ledger.
- **Before a train is sent** the train window says whose each station is and how much of a trip goes to others, from the way it will take (`Session::share_of_others`), and in red where a trip between two stops brings its owner nothing: two stations of another company over its line alone. In the ledger what others got stands under what the trains brought, and what others pay stands with the cities' bonuses.
- ***Route* joins two stations over another company's line** where a line of one's own cannot be paid or found (`Session::way_over_others`): it lays track from either station to the best of the nearest places on that line, says whose it is and what one's own would cost, and two clicks on *Undo* take it back. While one's own can be paid it is laid as before, since the other's part of every trip is for ever. Declared: the original has no *Route*.
- **Territories joined** (*State of Germany*) go by all track as well, and the other station lies in another territory: [speeds-and-lines-v1.md](speeds-and-lines-v1.md).
- *Not here:* the clicks of the shortcuts that lay a whole line between two stations, and the bot's, do not think of another's line. They still find ways of the company's own.

**Step 6, as built** (`Session::stations_of_others`, `Session::stops`):

- **A company whose track joins another's can send its trains to that one's stations** as to its own, and nothing is paid for it. All that waits at a place waits for whoever comes, as before.
- **The train window offers them** by name and on the route's map, after the company's own stations. *Declared:* only those that hang together with the company's track; the original lists everybody's and refuses the route.
- **The stops stay** when the owner is wound up, and when the player buys it: the stations are the player's then. When an earthquake takes one, that stop alone goes, as with one's own.
- What wholly runs over the owner's line brings the guest nothing: all of it is the owner's.
- *Not here:* the ledger of stations and the guide have the company's own stations alone.

**Steps 1 and 2 carry the risk.** Every company's track is a network of its own today, and the way of a train is worked out within one. Step 1 should therefore come with a run of all kept games: without the number, not one digest may move.

**To look up in the original:** a goal with a rival's station at one end, which the table has from reading alone.

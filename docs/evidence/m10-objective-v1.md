# The objective and the outcome of *Go West!* (v1)

Claim level: the **structure** (the medal and lose events, the event that
names the two cities, the bronze year of the briefing) is **read from the
map's own event collection**; the **connection rule**, the **silver and gold
years** and the **date** are **declared**, each on the basis given; the
rule's fidelity to the original is **open** (an oracle session would settle
it). Established 2026-12-17, milestone 10 claim C7, issue
[#284](https://github.com/diegoami/rt3engine/issues/284). Implemented in
`crates/engine/src/session.rs` (`Objective`, `Outcome`, `Medal`,
`ScenarioDate`, the checks), `crates/rt3ctl/src/boot_cmd.rs`
(`map_objective`, which reads the events) and `crates/rt3play/src/host.rs`
(the status line). The checks are `engine/tests/objective.rs`,
`rt3play/tests/station_3d.rs` and the install-backed
`rt3ctl/tests/playthrough_go_west.rs`. Nothing here claims that the original
evaluates the scenario this way.

**Later evidence (2026-12-23, [#362](https://github.com/diegoami/rt3engine/issues/362)).**
The event conditions are now read ([scenario-events-v1.md](scenario-events-v1.md)),
and they differ from two declared rules below. The original's medals end with
1855, 1860 and 1865, and it loses at the beginning of 1866, one year earlier than
the years here. Its connection needs a station at each city and track between
them, and no train. **Owner decision,
2026-12-23 ([#388](https://github.com/diegoami/rt3engine/issues/388)): a new game of
*Go West!* follows the original in both.** The rules below hold only for games started
before, which keep them and their digests.

## What the map's events say

The map's event collection (`rt3_kit::events`, 2,191-byte records, the event
name at record offset 24) of *Go West!* names these events (read
2026-12-17):

| Event name | Reading |
|---|---|
| `SP - Gold`, `SP - Silver`, `SP - Bronze` | the three medals, each with a dialog |
| `SP - Lose` | the loss, with a dialog |
| `Boston/Buffalo` | the connection event: named for the two cities, with a dialog that names the company |
| `Ny & Boston` | a second connection event, New York to Boston (not an objective here) |
| `No Gold for J00`, `No Silver for J00` | the two passed-deadline events: their texts say the gold is out of reach with five years left for the silver, and that the silver is out of reach and the bronze remains |
| `Gold Rush News`, `Gold Rush Story` | story events |

The briefing event's text carries "until 1866 for Bronze" next to the
current year. Event texts are original content and are not copied here; the
reader looks for that phrase in the record (`bronze_year`). Three maps carry
all four medal events (*Central Pacific*, *Go West!* and *Russia*); only
*Go West!* also has an event named for two of its own cities and the bronze
year, so only it gets an objective in this release (the other two need
cargo counts or several connections).

## The declared objective and its rule

`Objective { cities: [Boston, Buffalo], gold: 1856, silver: 1861, bronze: 1866 }`,
a boot input of the session (in the boot digest), built by `map_objective`:

- the **cities** are the two names of the connection event, both names of the
  map's places;
- the **bronze year** is read from the briefing, 1866;
- the **silver** and **gold** years are five years apart before it, 1861 and
  1856. Basis: the scenario guide (Zoogz, 2007: bronze by 1866, silver by 1861,
  gold by 1856) and the "no gold" event's own text (five years remain for the
  silver).

**The connection rule (declared, open).** The player is connected when a
schedule the player's train **runs**, assigned by `AssignSchedule`, **calls at
a built station serving Boston and at one serving Buffalo** (a station serves
the cities within its catchment, [m10-stations-v1.md](m10-stations-v1.md)),
whatever the order. Stations alone, or track alone, are not a connection.
Basis: the events show a connection trigger, not its rule; the guide and play
say a route is needed. **Open:** whether the original wants a train that has
*delivered* between the cities, or track and stations alone; an oracle session
(a recorded native game of this scenario) can settle it.

**The outcome.** The medal of the year the connection is made in: gold up to
and including 1856, silver up to 1861, bronze up to 1866. The date passing
the end of 1866 (January 1867) without a connection loses the scenario. The
first connection is the only one that counts: the best outcome is kept, and a
later connection (or a later schedule) changes nothing, also after a loss.
The outcome is in the session digest (`outcome ...`, only for a session with
an objective), replays with the log and resets with the session.

**The scenario's end.** The session finishes at the end of the bronze year:
the clock stops at January 1867 (324 months from January 1840) whatever
horizon was given, a `SetHorizon` cannot carry it further, and the economy
stops there with it.

**The date.** The start year's January plus the session's completed months,
shown as `March 1850`. The year is the map's start year (declared,
[m10-scenario-start-v1.md](m10-scenario-start-v1.md)); the month and day are
not read from the map.

## In the client and the CLI

The window's title shows the date first, then the objective ("connect Boston
and Buffalo: gold by 1856, silver by 1861, bronze by 1866") and the outcome
("pending", "gold in March 1850", "lost in January 1867") last.
`rt3ctl sim session` reports `date` and `outcome` in its one-line JSON for a
session with an objective.

## *Go West!* played by script

`playthrough_go_west.rs`, through the pair's log, from the scenario's start:
two stations (the first legal points around Boston's and Buffalo's markers),
the C6 route between their connection points ([m10-grade-v1.md](m10-grade-v1.md)),
a `BuyTrain` of `Planet Loco` with two `Boxcar` (catalogue names, so the
models are the original's), and an `AssignSchedule` between the stations. The
outcome is **gold in January 1840**, kept to the scenario's end: the session
steps to tick 9,720, finishes at January 1867 and resumes to the same digest.

## Not in this release

Revenue from carried cargo toward a medal; a deadline by cargo count; a
second connection (*New York to Boston*); the events' dialogs and news; the
original's date within a month; other scenarios (milestone 10b).

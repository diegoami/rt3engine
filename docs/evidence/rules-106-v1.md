# What 1.06 does differently, read in both programs (#455, step 1)

Every function the community patch changed was read in the 1.05 and in the 1.06
executable, and each difference that a player's game can meet is called shared,
changed, driven by data, or open. **All but E are built** ([below](#what-is-built)).

**Claim level: static.** Both programs were decompiled and the changed
instructions read; neither was run for it. What a run has to show stands with
each rule. The patch's notes were not used. The programs are those of
[executable-identity-v1.md](executable-identity-v1.md) (`accb099b…`,
`1993c46d…`); the 118 changed functions and the 28 changed ranges outside any
function are those of `community-106-exe-functions-v1.json`.

This settles what [version-cases-v1.md](version-cases-v1.md) left open where the
code alone can answer it. That page's runs stay open.

## In short

On the maps that are shipped (40 of version 9701; three older ones are not played), six
rules differ:

| | Rule | 1.05 | 1.06 |
| --- | --- | --- | --- |
| A | A station's price is held to where its cargo last went | for 24 months | **never** |
| B | Goods that gain nothing are paid | nothing | **what they lost**, taken from the company |
| C | A temporary "set" of an event's variable ends | at 0 | **at the value before** |
| D | A rival's train at its first stop | may leave empty | **waits for one car** |
| E | A rival looks for an industry to buy | in November or December, 168 days after its last look | **every month** |
| G | An event that sets the economy below 0 | is passed over | **brings a depression** |

G is met once: in January 1999 on *New Beginnings*. A seventh, **F**, needs a player's
hand: a car told to carry one cargo by name takes it below the usual gain of $1,500, and
at a loss.

The minimal and the full patch have one executable, so both have the same rules.
What sets them apart is data.

## The changed rules

### A. No price is held

- **1.05** (`0x0042cb30`, with `0x0042c110`): for 24 months after a train took a cargo
  from a station, its price is no higher than where the cargo went, the latter
  counted as $4,000 at least.
- **1.06:** the test at `0x0042cb3c` became a jump to the end (`je` to `jmp`). Nothing
  is held. The two callers (`0x0042d599`, `0x00450133`) are unchanged.
- **Touches:** `Stops::hold` in `freight/stops.rs`, and through the price the choice of
  cargo, the pay, the drift of goods and an industry's earnings.
- **Boundary:** a station at $20,000 whose cargo went to a place at $10,000. 1.05 gives
  $10,000, 1.06 $20,000. With the place at $20,000 or more both give the same.
- **A run that could refute it:** one 1.05 save with a train under way, played for two
  months in each program: the price at the origin and at the destination.

### B. A loss is paid

- **1.05** (`0x0041bb40`): what a load gains, `price there × loads − cost here`, counts as
  0 where it is less.
- **1.06:** the test at `0x0041bcd2` is jumped over, so the loss is kept in the car's value.
  The same test is gone where owners of the track share the pay (`0x004abf00`,
  at `0x004ac01f`) and where the car's window shows it (`0x0041c1d0`).
- **It is booked as it is:** on arrival value × kept goes to the company's cash with no test
  (`0x0041cbc0`, `0x0042a080`, the same in both). But each filling begins by making
  a negative value 0 (`0x0041bb40`, in both), so only the last filling's loss stands.
- **When it happens:** a first car is taken only for a gain above $1,500. A car that is
  topped up later, while the train stands, is valued at the prices of that moment.
- **Touches:** `value` in `carriage.rs`, and the share for others' track.
- **Boundary:** a car with half a load worth $5,000, topped up with half a load where the
  price there is $2,000 below the cost: 1.05 leaves the value, 1.06 lowers it.
- **Run:** with F, which brings a loss about at will: the car's value in the train window.

### C. A temporary effect goes back to what was there

Shipped maps have 203 effects that last for a time: 184 add, 19 set a variable and none
switches.

- **1.05** (`0x00430b50`): an added value is taken off again; a set one becomes 0; a
  switched one stays.
- **1.06** (`0x00430d16`, `0x004d61cc` to `0x004d6282`): an added value is taken off again;
  a set or switched one gets **the value it had**.
- **Also:** 1.05 makes the undoing event for each object the effect was meant for, even
  where the effect itself was held back because it applies once. 1.06 makes it
  only where something was changed (`0x004d60da`). 20 of the lasting effects, on
  eight maps, are of the kind that applies once.
- **Touches:** `Undo` in `rules.rs`, which keeps the two slips of 1.05 on purpose.
- **Boundary:** a variable at 5 is set to 9 for two months. After them 1.05 has 0 and
  1.06 has 5. Set again while it is still 9, 1.06 goes back to 9 and stays there.
- **Run:** a map with that event and a message that shows the variable, in each program.
- **Maps:** *California Island, East of Mississippi, Eastern China, France, Italy, Japan
  Trembles, Mississippi Valley, Rhodes Unfinished, Russia, Third Republic* set one for a
  time. Whether a medal turns on it was not looked at.

### D. A rival's train waits for a car

- **1.05** (`0x00408380`): the order a rival gives has 0 in the byte at `+0x22`. That byte is
  the least number of cars at a stop on automatic loading (`0x004ac6d0`).
- **1.06** (`0x00408daf` to `0x00408de8`): 1 in the first order of a new train and 0 in
  the second; when orders are renewed, 1 in the one that comes round to the first
  place and 0 in the other. So the first stop waits for a car, and the way back
  may be empty.
- **Touches:** a rival's schedule in `rivals.rs`, and leaving a stop, which has no least
  number of cars today.
- **Boundary:** a rival's first stop with 0.4 loads of everything. 1.05 leaves at once,
  1.06 stands until some cargo has half a load that gains more than $1,500.
- **Run:** none is needed for the byte: a save of each program after a rival bought a
  train has it. That the train then waits is the same code in both.

### E. A rival buys industry the year round

- **1.05** (`0x004019e0`): from month 11, and when the clock is past its last look (`+0xd29`) by
  `0x3b100` minutes, 168 days. A look counts whether it bought or not, so there is one a year.
- **1.06:** the jump at `0x00401bde` leads to the next instruction, and the wait at
  `0x00401bed` is 0. The rest is unchanged: $300,000, two stations, the scenario's bans and
  the choice itself (`0x004014b0`).
- **Touches:** `community` 5 changes the timing of the existing
  [rival industry rule](rival-industry-v1.md). Eligible rivals can look on every
  month's turn. The search can also run when a new rival opens its first line, so
  the last-look date prevents a second look in the same month.
- **Boundary:** on 1 June a rival with $300,001 and two stations can look in 1.06
  and at its next turn. The same rival cannot look on either turn in 1.05.
- **Run:** one save in June with such a rival, for two months in each.

#### Engine acceptance for community 5

Use the two funded companies of *East Coast, USA* and the same seed as the
[annual engine check](rival-industry-v1.md#engine-acceptance-for-rivals-6). Start a new game under
each named 1.06 profile. A new game's clock starts in January. Record the last-look mark at every
monthly turn from February through December, the interval covered by the
[original runs](rival-industry-played-v1.md). A missing or stale mark for either company at one of
these turns refutes the timing rule. A company with no joined station or a ban on buying still
cannot look. A second check in the same month is ineligible. A company may look without buying.

Check both profiles' kept `community` 4 pairs alongside the new games. They were made from the same
funded maps at seed 7 with `rivals` 6 before the monthly rule. If the kept pairs' December digests
or November last-look marks move, compatibility is refuted. Keep the 1.05 baseline and the annual
funded check as further controls. The price, profit hurdle, purchase permission, company cash and
station thresholds still belong to the common buying rule. These runs compare timing and do not
require the engine to select the original's industries.

Set `RT3_INDUSTRY_106_HOME` and `RT3_INDUSTRY_106_FULL_HOME` to scratch copies of the respective
installations. In each, use `author()` from `tools/rival-industry.py` to prepare a private copy of
`maps/East Coast, USA.gmp`. It changes only the two opening cash balances to $3,000,000. The
[kept engine pairs](../../tools/fixtures/session-community-4-industry) were saved at tick 330 on
`f143690`. Each opens only with its matching effective content. The code check runs with
`cargo test --release -p rt3ctl --test session_identity the_funded_community_rivals_look_each_month`.

Both funded companies had a fresh mark in all eleven months from February through December
in each profile. The December digest was identical with monthly checkpoints and with one
uninterrupted advance to tick 330. The two version-4 pairs still open at that tick with their
original digests and November marks.

| New 1.06 profile | Atlantic & Southern assets in February → December | Roanoke Railroad assets in February → December |
| --- | ---: | ---: |
| Core | $172,500 → $1,830,000 | $232,500 → $1,470,000 |
| Full | $135,000 → $1,627,500 | $195,000 → $1,590,000 |

### F. One cargo by name, at any price

- **Both** (`0x0047f910`): of what waits, the cargo with the largest gain above $1,500.
- **1.06** (`0x0047fd45`): for a train whose cars were chosen one by one (`0x40` in the order's byte
  at `+0x28`), a car that names a cargo takes it whatever it gains. A car
  for any cargo, any freight or any express does not.
- **Touches:** `CargoChoice::Named`. It stands for several cargoes and has no cars of its own, so
  what 1.06's rule means for it is declared ([below](#what-is-built)).
- **Boundary:** a load that gains $1,000: left in 1.05, taken in 1.06; one that loses $1,000 too, and
  then B counts the loss.
- **Run:** a train with one car for a named cargo, sent where it is cheaper.

### G. An economy below nothing

- **1.05** (`0x00431b20`, kind 8): a value set below 0 is passed over.
- **1.06** (`0x00431d81` to `0x00431db2`): no such test. The mask at `0x00431daf` takes the low
  byte alone, so -1 stays below 0, and `0x004339b0` makes 0 of it, a depression.
- **Touches:** the economy in `session/events.rs`. The number counts states: 0 is the worst.
- **Boundary:** the economy at 2, set to -1: 1.05 keeps 2, 1.06 has 0.
- **Run:** the event *Euro - 1999* of *New Beginnings*, or an authored map with -1 in its first month.

## Driven by data

The code differs, and nothing shipped with either patch reaches it. A map or a
component made for 1.06 can.

| What | Where | Why no shipped game meets it |
| --- | --- | --- |
| Event effects that subtract, multiply, divide, take the smaller or larger, work on bits, or read their value from a variable | `0x00431b20`, `0x004d60be`, `0x004d6288` | shipped maps only switch, add, set and build |
| Subtracting money, an economy that is locked (byte `+0x39` of the scenario), weather, any game speed | `0x00431b20`, `0x00434aa0`, `0x00435603` | the same; the lock is cleared for a 9701 file (`0x00437175`, `0x0044404b`) |
| A track allowance below 0 | `0x00431e7b` | no shipped effect takes pieces away |
| Condition 0, which gives the difficulty | `0x0042f905` | no shipped condition has it |
| The scenario's list of buildings counts for every type, not for industries alone | `0x00412c10`, `0x0041f998` | filled for an older file (`0x00437737`) so that its industries are as they were. The other types' marks are read by two windows alone |
| A recipe before or after the upgrade alone: **the byte `+0x24` means the opposite of 1.05's word**, and `+0x25` is the other one | `0x00412560` | both are 0 in all 99 and 159 rules |
| A recipe that takes or makes passengers, mail or troops | `0x00411ee0`, `0x0042cab0` | no rule does |
| A rule of the *Recycling Plant* that only consumes makes nothing | `0x004114de` | none in 1.05. **The full patch's plant has one**, for machinery, and 1.05's code would let it make something on the harder levels. This engine never did |
| Locomotives 101 to 129, another numbering of their effects | `0x00442a40`, `0x00461f10`, `0x0041d550`, `0x004619c0` | 66 and 85 locomotives; a file's names are matched on loading |
| Building by an event chooses among the looks for the region, with one draw more | `0x00430270`, `0x00412880` | **reached on six shipped maps**; what the building does is the same, its look and the ground it takes may differ |
| Ports with the same cargo in and out | `0x0043573a` | none on the shipped maps |

## Shared, though the code changed

- **Events that are read, copied, tested and shown** (`0x0042e050`, `0x004317c0`, `0x004323a0`): room for the
  new marks and texts; an event of a 9701 file goes the same way.
- **Track and train crashes** (`0x0048e140` to `0x0048e1a0`, `0x00494fb0`, `0x004950f0`, `0x004a45f0`,
  `0x004a4ce0`, `0x004a5280`, `0x004a5fc0`, `0x004b2580`, `0x00518140`): each now asks whether a piece exists before
  it reads it. Where it does, the same instructions follow. This answers what
  `F0c-track-removal` asked of the code: they are guards, not a rule.
- **Counting track** (`0x00426c20`, `0x00487960`): one helper for the three copies, the same
  classes. It also counts electric track, which this engine does not have.
- **The industries a town or a map gets** (`0x004235c0`, `0x0041eac0`, `0x0041f940`, `0x0041f9b0`): the same test
  through a helper.
- **What a car brings** (`0x0041cbc0`): passengers, mail and troops now join the cell's stock as goods
  do. **Open** whether anything reads that; nothing in the functions read here does.
- **A company's emblem** (`0x00428420`): drawn again where it was replaced by the first. One draw more.

## Not in the simulation

Windows, the editor, news, keys, saving and what is drawn: 56 functions. The list below has them.

## Every changed function

| Class | Functions |
| --- | --- |
| A to G, 11 | `0x42cb30` `0x41bb40` `0x41c1d0` `0x4abf00` `0x430b50` `0x4315d0` `0x432130` `0x408380` `0x4019e0` `0x47f910` `0x431b20` |
| Driven by data, 25 | `0x40fb70` `0x4101e0` `0x411ee0` `0x412560` `0x412880` `0x412c10` `0x412d70` `0x412fb0` `0x41d550` `0x424050` `0x42cab0` `0x42db20` `0x42e580` `0x430270` `0x430d70` `0x434000` `0x434aa0` `0x4354a0` `0x435630` `0x436d10` `0x442a40` `0x4619c0` `0x461f10` `0x4760a0` `0x487730` |
| Shared, 26 | `0x42e050` `0x4317c0` `0x4323a0` `0x41cbc0` `0x41eac0` `0x41f940` `0x41f9b0` `0x4235c0` `0x426c20` `0x428420` `0x42b3b0` `0x437d20` `0x487960` `0x48e140` `0x48e160` `0x48e180` `0x48e1a0` `0x494fb0` `0x4950f0` `0x496070` `0x4a45f0` `0x4a4ce0` `0x4a5280` `0x4a5fc0` `0x4b2580` `0x518140` |
| Not in the simulation, 56 | `0x434680` `0x437220` `0x437d70` `0x4384d0` `0x439140` `0x43e2c0` `0x442400` `0x443a50` `0x444dd0` `0x45f140` `0x45f250` `0x45f9e0` `0x464170` `0x464410` `0x473ce0` `0x473d70` `0x476140` `0x4840e0` `0x4ae250` `0x4b3fe0` `0x4b71b0` `0x4c98a0` `0x4cc980` `0x4cdbd0` `0x4cf430` `0x4cf910` `0x4d2430` `0x4d3600` `0x4d4850` `0x4d57c0` `0x4d5f50` `0x4d6090` `0x4d67f0` `0x4d88f0` `0x4d8d50` `0x4d8ea0` `0x4d9dc0` `0x4d9f50` `0x4da9a0` `0x4e2c10` `0x4e51f0` `0x4ea060` `0x4f2ea0` `0x4f3d90` `0x501f20` `0x509d80` `0x50a730` `0x50ae50` `0x50fa00` `0x51c920` `0x521060` `0x538e00` `0x53b9e0` `0x53cb60` `0x558a10` `0x55dbf0` |

The 28 changed ranges outside any function are helpers of the above, tables of jumps, or
filling: `0x0042fa68` and `0x004320e8` belong to conditions and effects, `0x00435603`, `0x00437737` and
`0x00444dc5` to weather, the list of buildings and the version, `0x0047fd45` to F, and the rest to
windows and dialogs.

## The runs that would settle the most

For Track C, in this order. The first three need no new save format.

1. **C and G:** an authored map: variable 1 at 5, an event that sets it to 9 for two months, one that
   sets the economy to -1, and one that shows both each month. The variable: 9, 9, 0 in
   1.05 and 9, 9, 5 in 1.06. The economy: as it was, and 0.
2. **E:** a 1.05 save on 1 June with a rival of two stations and more than $300,000, for two
   months in both. A purchase before November refutes 1.05's rule, none in 1.06 refutes the other.
3. **F and B:** the player's train with one car for a named cargo, to a station where it is cheaper. 1.05
   takes nothing, 1.06 takes it and shows a negative value.
4. **A and D:** the end of run 2 saved in both: the price at each rival's first station against where
   its cargo went, and the byte `+0x22` of its trains' orders. This one needs a populated 9901 save to be
   read ([#454](https://github.com/diegoami/rt3engine/issues/454)).

## What is built

**A and B**, for new games of a community profile, as `community` 1, and **C and G** with
them as `community` 2, **D** as `community` 3, and **F** as `community` 4 (2026-12-25).
**E** follows as `community` 5. A game keeps the number it was begun with.

| | Where | Its boundary is held by |
| --- | --- | --- |
| A | `Stops::hold` | `by_the_rules_of_1_06_no_price_is_held`: $20,000 here, and $10,000, $20,000 and $24,000 there |
| B | `value` and `fill_car` in `carriage.rs` | `by_the_rules_of_1_06_a_loss_is_taken_from_the_cars_value` (the case above) and `…_a_top_up_can_cost_what_the_car_was_worth` (a trip that ends in a loss, booked once) |
| C | `carry_out` and `keep` in `rules.rs` | `events_go_as_both_programs_played_them` and, for what was held back, `what_was_held_back_is_not_taken_back_in_1_06` |
| G | `Economy::set` | the first of these, and `a_depression_comes_to_new_beginnings_in_1_06` on the map itself |
| D | `wait_for_a_car` in `session/fleet.rs` | `by_the_rules_of_1_06_a_rivals_train_waits_for_a_car`: with 0.4 loads there 1.05 leaves and 1.06 stands; with 0.6 one train has its car and leaves |
| F | `choose` in `carriage.rs`, `CargoChoice::only` | `by_the_rules_of_1_06_one_cargo_by_name_is_taken_at_a_loss`: a loss, and a gain under $1,500; and `a_loss_is_told_before_and_after_it_happens` in the window |

- **F for a train, declared:** in the original one *car* names one cargo. Here a train's choice does, and may
  name several. **It takes a cargo at a loss only where it names exactly one.** With several named the
  $1,500 stays for all of them, as for any cargo, any freight and any express. So a player who names one
  cargo can lose money by it, and who adds a second does not. This was put to the owner and goes by the
  orchestrator's recommendation until they say otherwise.
- **A is as the originals played it** (corroborated, [rival-orders-v1.md](rival-orders-v1.md#rule-a-tested-by-the-stations-own-marks)): no price
  above within the 24 months in 1.05, some in 1.06.
- **F and B are as the originals played them** (corroborated, `named-car-v1.md`): the same train goes back
  empty in 1.05, and in 1.06 takes clothing that is worth $4,064 less at Bath. The car's value of -$6,073.34 is a
  test here (`a_car_that_loses_is_worth_what_the_patched_programs_save_says`).
- **What the player sees:** as they choose, what a load will cost and where, by the prices of that moment;
  while it is aboard, the sum below nothing; and after it, what the last trip was paid.
- **D is static: no original game has shown it.** It rests on `0x00408daf` to `0x00408dec`, where 1.06
  marks the order (`+0x22`), on `0x004ac6d0`, which tells whether the cars are at least that
  many, and on `0x004aee44`, which leaves only then. The last two are the same in both programs.
  **What would refute it:** a 1.06 save in which a rival has bought a train or a train of its has
  arrived somewhere, with 0 at `+0x22` of the order in the first place, or a 1.05 save with 1
  there. A 1.06 save with such a train on the way to its second stop without a car would too.
- **How D goes here:** a train that has no car when it would leave looks again each tick, and
  stands for the loading once it has one. The original looks all the while (**declared**). The trains a map
  starts with wait from their second round on, since the map gave them their first stops.
- **What D does:** on *British Isles*, by the end of the first year both companies have more cash with it: $354,469 against
  $342,482 and $948,234 against $946,435. In later years it goes either way.

- **C and G are as both original programs played them** (corroborated): the test has the rows
  of the case that Track C declared, played twice in each program, and gives them all, month by
  month, in both columns. What was held back was not played; it rests on the code.
- **Declared:** an effect for a time that *sets* anything but a variable goes back as in 1.05. No
  shipped map has one: all 19 that set, set a variable, and the 184 others add.

- **B's share for others' track** is built with that track (`shared_track` 1, [shared-track-v1.md](shared-track-v1.md)), which no game has yet.
- **Declared:** a load for a station that has gone meanwhile gives nothing and costs nothing.
- **How much it matters:** on *British Isles*, two stations, a train and a year, the player
  has $619 under the core patch, where the same game by 1.05's rules has $535. A top-up at a loss is rare: near stations' prices
  even out.
- **What did not move:** the 1.05 baseline, for games begun by this version and by the one
  before; and five games of 1.06 kept by earlier versions, two without the member and one each with
  1, 2 and 3, ten months on.

## In what order to build

1. **A and B**, one change: both are a line in the freight, reach every game, and need no new state.
2. **C and G**: small, and alone in how events are carried out.
3. **D**: a least number of cars at a stop, which players could have too.
4. **F**: after it is decided what it means for a choice of several cargoes.
5. **E**: only after rivals buy industry by 1.05's rule.
6. What data drives: when a map or a component that uses it is there.

**One member in `boot`:** `community`, a number like those of the other features, absent in every game of
today. Absent means 1.05's rules, whatever the profile. A new game of a community
profile gets the newest number, a vanilla one never gets any, and a kept one keeps its own:
1 for step 1, 2 with step 2 added, and so on. `profile.rules` says which game it is, `community`
which of that game's rules it is played by, and `rules_applied` in the reports is made from it. The state's version and every
digest of 1.05 stay as they are, since a game without the member runs the present code.

## How it was read

Ghidra 12.2 on the two research projects (`tools/ghidra/headless.sh` names the set-up), each of
the 118 functions decompiled in both and compared, then the changed ranges disassembled side by
side with `objdump`. The shipped maps were surveyed with `rt3_kit::events::scenario` and
`rt3_kit::trade`, the recipes of the full patch from their files.

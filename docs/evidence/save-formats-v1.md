# Maps and saves by their version, version 1 (#454)

Which versions of the original's maps and saves this program reads, how far,
and what that rests on. The table that applies is in
[compatibility-profiles.md](../compatibility-profiles.md), *Which files a
profile reads*; `rt3_kit::formats` holds it.

**Claim level: structure, and the fields named here.** The layout is **read
from both executables** and **checked on files the original wrote**: two starts and a played save of
9901, a map of 9901 beside its 9701 twin, and one save of 9801
([original-railway-files-v1.md](original-railway-files-v1.md)). **No original game was run for this page.**
A map of 9901 is played, by a run of 1.06, if it has nothing in it that 1.05 has no meaning for. Since 2026-12-26 a session
[begins from the state](#a-session-from-the-state) of a 9801 save in a run of 1.05, and of a 9901 one in a run of 1.06.

```sh
cargo test -p rt3-kit --test formats        # the private saves, where they are
cargo test -p rt3ctl --test save_formats    # RT3_RAILWAY_FILES, else .cache/research/original-railway-files-2026-12-24
rt3ctl save inspect --path <save> --json
```

Artifacts:
[controlled-save-inventory-106-v1.json](controlled-save-inventory-106-v1.json)
and
[controlled-save-inventory-106-full-v1.json](controlled-save-inventory-106-full-v1.json),
the listings of `rt3c-bi-1829-106.gms` and `rt3c-bi-1829-106-full.gms`. How the
two were made is in [research-runs-v1.md](research-runs-v1.md).

## What the two programs write and open

Read as disassembly of each root's `RT3.exe`, 1.05 `accb099b…` and 1.06
`1993c46d…`.

| | 1.05 | 1.06 |
| --- | --- | --- |
| Writes (`0x00444dd0`) | 9701, or 9801 if a train has one of eight locomotives (`0x00442a40`) | 9901, always |
| Opens (`0x004332e8`) | 9603 to 9800; to 9900 if `u1t_body.3dp` opens (`0x004841fd`) | 9603 to 10000 |

- That model is in `rt3_Expansion.PK4` and in no other archive of `Data/3D`. All
  three roots have it. So 1.05 opens its own 9801 with the expansion there, and
  9901 never.
- **9701 and 9801 are laid out alike.** One function writes both, and picks the
  word at its beginning. In 1.05 no comparison with a file's version tells the
  two apart: the highest is with 9608. 1.06 adds one, with 9901
  (`0x0043773c`), for the list below.
- **1.06 changed 5 of the 90 functions** that read or write these files:
  `0x0042db20`, `0x00430d70` (an event), `0x00442400` (the head),
  `0x00443a50` (loading) and `0x00444dd0` (writing). Each has as many reads,
  writes and tags as before. This counts direct calls of the four stream
  functions (`0x00531150`, `0x00531030`, `0x00531360`, `0x00531340`), which are
  the same in both.

## What differs in a file of version 9901

| What | Where it comes from | Seen in both starts |
| --- | --- | --- |
| The scenario's list of building types has those that are no industry too: 22 more with the minimal patch, 24 with the full one | `0x00437737` fills it for older files | 89 and 91 entries, where 1.05 leaves 67 |
| So all behind the list lies further on, by 34 bytes an entry | the list's own length | the terrain is 751 and 819 bytes further than in the 1.05 start |
| The scenario's word at `+0x39` is 0 | cleared on loading (`0x00444a8c`); a byte of it now stops the economy changing by itself (`0x00434af0`) | 0, where 1.05 leaves other bytes |
| An event's effect that puts a locomotive on sale is numbered from 241 and from 457, not from 251; one on its price from 352, as before, and from 475 | `0x00442a40` to `0x00442ac2` | none of the 39 events has such an effect |

**The source map's name** was looked for at `0x73d0`. It is 17 bytes into a
block of 264 behind the tag `0x3714`, which follows that list (written at
`0x004450a9`). In a 9901 save it is found from the list's end. For 9701 the
fixed place stays, and in all five private 9701 saves both ways lead to it.

*Corrected 2026-12-28:* a map can have a shorter list. In every save of *Italy* the name is 819
bytes earlier, and they were all refused. It is looked for behind the list in 9701 too now, and at
the fixed place where the list does not read; never behind that place, so that a 9901 save that
calls itself 9701 is still refused. The field has **the file the game was opened from**: with its
path where the map was named to the program (`..\maps\Italy.gmp`), and where a save was opened and
the game saved again, **that save's name** (`plan.gms`). Then the field of 51 bytes behind it says
which map it is: in 634 of 635 saves at hand it is the map's file name without its ending, and the
one other has none. Such saves were refused on every map.

## What was compared

Three starts of one scenario, *British Isles*, January 1829, one by each
installation's program. Between 1.05's and each of 1.06's these are equal: the
source map, the three companies with their founding years and cash (Great
Republic's $1,100,000 is what the screen showed), the players and their
characters, the 68 towns' places and how many building types each lists, the
calendar, the economy, the density, the twelve ports' recipes, and all 39
events with their conditions, effects and texts. The buildings' second record
repeats each place, in 9901 as in 9701.

What a new game draws differs, as between two starts of 1.05: which buildings
stand, and the ground levelled under them. The full patch's start has a
*Construction Firm*, which only its catalogue knows.

**The patched program loaded the shipped 9701 map** to make both, so a 9701 map
under 1.06 is observed. A 9701 *save* under 1.06 is read from the code alone.

**A railway in 9901** (2026-12-25): *British Isles* with one line, laid by the same clicks in 1.05 and in the full
1.06. Of both saves the reader gives the same stations by name, number and track, vehicles, train and route, 33 pieces of
track with their owner, neighbours and structure, and four track lines; each record has the same width. In both
the company's books add up: $1,100,000, this year's income and costs, and what stations, track and the train cost, come to its
cash within a dollar. The two are not one game, so prices and heights differ.

**A map of 9901**: *British Isles* opened in 1.06's editor and saved unchanged, beside the shipped map. **All that a game is made of
is equal**: terrain, tiles, cells, trees, buildings, towns, companies' books, players, ports, events, money, rivals, railways,
passengers, locomotives and territories. What differs, and why:

| What differs | |
| --- | --- |
| 24 more types on the scenario's list, all no industry | as in the saves |
| The present date, 1829 where the shipped map has 1830 | the editor had opened it. A game starts by the start year, which is equal |
| Words in the records of towns, and bytes behind their names | addresses of the program's memory |
| Three words at the end of the companies' records | not read |

**A game on it is the game on the shipped map**: *British Isles* with costs under the full 1.06, thirteen months with
rivals and freight, the same state at each month's end.

**A save of 9801**: *Eastern China* from 1.05 with a Class A1. Every section and every field read here reads, the
train is a `ClassA1L` with its tender, and nothing had to be changed for it. It has no twin, and its train no car.

## What is read

- **`save inspect` and `save diff`** list saves of 9701, 9801 and 9901, a railway included. Two of different
  versions are not compared.
- **No trip is made of a 9801 or 9901 save.** `save::from_bytes` takes 9701 alone, as before,
  and with it `sim`, `boot`, `observe` and `session init --save` without `--import-state`. With it a session
  [begins from the state](#a-session-from-the-state).
- **A 9901 map is played by a run of 1.06**, and refused by one of 1.05, as the original does. `map markers`, `map
  buildings`, `map terrain` and `map list` list it for anybody.
- **Not if it has something new.** `formats::new_in_1_06` looks for what
  [rules-106-v1.md](rules-106-v1.md#driven-by-data) names as driven by data, and the run says which it found: a locked economy, a
  weather or a speed; an event about a locomotive past the hundredth, one that subtracts, multiplies or reckons otherwise, a
  condition, an effect or a kind 1.05 has not, or one that takes track away; a recipe before or after an upgrade. **No file with any of these is at
  hand, so none is played.**
- **What a 9901 file means is told on the same terms.** The readers of trade, money, rivals, shares, standing railways,
  passengers, locomotives, territories, trees and events each ask first. A 9801 one they read as 9701.
- **A damaged file:** of another version, or without the name of its map where that belongs, it is
  hardly a save and gets the message it always got, which the 1.05 baseline has frozen: *not a
  supported version-9701 save with all proven sections*. Where the name is there, the same
  words go on since #526 with the first section that fails: *…: its buildings cannot be read*.

## How many of a kind a file can hold

The original has no limit (`0x00518680` reads the count, and `0x00517f90` makes room for it).
This reader has one for each section, so that a damaged count is refused.

- **Buildings: 65,536 slots, by the format.** A building's number is kept in 16 bits in the
  records: a town has that of its first (`+0x383`, read at `0x0041f813`), a building that of the
  next one of its town (`+0x270`, `0x0041f87e`).
- Until 2026-12-25 it was 1,024, a guess from the shipped maps, whose buildings the game has not put up yet
  (2,450 slots in all 43). A new game has more: 2,830 and 2,510 on *Alternate USA*, 2,770 on *Coast to
  Coast*, 1,230 on *Mississippi Valley* ([#526](https://github.com/diegoami/rt3engine/issues/526)). Those saves were refused, and are read now.
- A count within the limit still has to fit what follows it: the mask, each record and the closing tag.
- **Stations: 65,536 slots, by the format.** A cell has the number of its first in 16 bits (`+0xd4`,
  `0x0042bc24`), and an order of a train that of its stop (`+0x29`, `0x00408db4`).
- **Trains, cars, track and track lines: as many as the file has room for.** No reference to a car or a piece
  of track that was read is narrower than 32 bits. The limits were 64, 1,024, 6,500 and 128 slots until
  2026-12-25 ([#533](https://github.com/diegoami/rt3engine/issues/533)).
- **What follows a section's records** is looked for up to its closing tag, over 64 KiB and 1 KiB more for each
  record. The fixed 64 KiB of before would have ended at about 210 cars or 170 stations: behind a car
  up to 312 bytes were seen, behind a station 389, behind a piece of track 25. The guard is **declared**.
- **Guesses still**: 1,024 slots of events and of cities, 64 of companies and of players. The
  player's railway does not make them grow.

## What a save names

`formats::unknown_to` holds a save against a catalogue: cargo numbers past the
last, buildings, listed building types and vehicles that are not there. Each
start has none against its own installation. The full patch's has three against
the other two. **It is a one-way test:** the minimal start fits the full
catalogue as well. A command that names its profile refuses such a save ([#457](https://github.com/diegoami/rt3engine/issues/457)).

## What #454 asks, and what is met

| Line | State |
| --- | --- |
| Audit of version assumptions | met |
| 9701, 9801 and 9901 apart, for maps and saves | met, but for a 9801 **map**, of which there is none |
| A supported map and a populated save per profile | met for maps, 9701 on all three roots and 9901 on 1.06's; and for saves: 9701 and 9801 on 1.05's, 9701 and 9901 on 1.06's |
| Missing locomotive, invalid cargo number, malformed, truncated, wrong profile | met on the saves at hand, as library checks, and as refused loads where a profile is named (#457) |
| A directional table, no silent downgrade, no writing back | met |

**Open:** a 9801 **save** in a run of 1.06, which 1.06's code opens and nobody has seen it do; and a file with something new in it, from an edited map of 1.06, to play those.

## A session from the state

2026-12-26. `rt3ctl sim session init --save <file> --import-state` ([save-state-import-v1.md](save-state-import-v1.md)) takes a 9801 save in a run of 1.05, and in a run of a community profile a 9901 one that
has nothing new in it. **Claim level: compared with the save's own bytes at the start; what comes after was not set beside an original.**

The guards were opened first, in a private copy, to see what stops these files. Nothing in their layout did. What was in the way:

| What | Now |
| --- | --- |
| `save::from_bytes`, `formats::reading`, `formats::meaning` and the map reader inside the saved goods took 9701 alone, by the rules of 1.05 | `save::state_from_bytes` asks `formats::reading` with the run's rules |
| **A save without any other company was refused**, of any version: *the saved rival companies do not read*. *Eastern China* has none | it has none, and the game goes on without |
| 1.06's own rules were not applied to a game from a save, and its checkpoint could not say so | a run of a community profile plays it by `community` 5, as a map |

**At the first tick, against the file** (`crates/rt3ctl/tests/state_of_saves.rs`): for the 9801 railway of *Eastern China*, both 9901 starts and the 9901 railway of *British Isles*:

- the price, demand and stock of **every cargo in every cell is equal**, with no tolerance;
- the number of buildings, the date, the level of difficulty; thirteen lines of the company's books for three years, to the cent; its shares;
- the pieces of track (99, 0, 0 and 33), the trains, and the companies that are no more.

The Class A1 of the 9801 save, for whose sake 1.05 writes that number, has its way, burns fuel and is kept. All five saves at hand (these and one more start) play a year and resume to the same state. One kept game
of either kind is in `tools/fixtures/session-state-9801` and `-9901`, without the save.

**Refused, with a sentence that says what to do:** a 9901 save in a run of 1.05, as the original does; a 9801 one in a run of 1.06; one with something that only 1.06 knows; one that names what the
installation has not; a damaged one, with the section that does not read.

**A 9701 save in a run of 1.06** is played since 2026-12-26. 1.06 was seen to open one and to write it again as 9901 with the same 135 fields, buildings, cells and events (Track C's run). Here the 9701 railway of *British Isles* begins under both contents of 1.06 with
the file's own cells, books, track and trains, and plays by 1.06's rules (`community` 5). **One thing changes for the player, as in the original:** where an event of 1.05 has put a locomotive on sale, or changed its
price, for good, the save has it by its number, and 1.06 counts locomotives otherwise. It leaves the number (Track C's run: 286 stays 286), and so it stands for another one: *Germantown*'s *Firefly* becomes the *F3*. 1.05 has 251 for a sale and 352 for a price, and the number in
[its own order](save-state-import-v1.md#the-scenario-goes-on); 1.06 has 240 and 351, and the files' order (`0x00442a85`, `0x00442aac`). With 288 for the *Firefly*, the 48th file, a save of 1.06 says the same, and since these numbers are read **a file of 1.06 with such an event is played** too (*Germantown* of `h1`), where it was refused before.

**Which rules it is played by** its checkpoint now names, all of them: `trains`, `towns`, `money`, `rivals`, `level`, `community`, and the eight that have had one version so far. A game that names none is of the first imports
([#566](https://github.com/diegoami/rt3engine/pull/566)): trains 2, towns 2, money 2, rivals 6, the others 1, no level. It gives the state of the program of that time. Whoever makes a second version of one of the
eight is stopped by the compiler until the imported games are told apart.

# What the train record's fields are (Ghidra plus two saves, #140)

Status: static reading of `RT3.exe` (2026-12-13; runner `tools/ghidra/headless.sh`,
[environment.md](../environment.md); addresses are the image's, base
`0x00400000`), checked against the 473-byte train record of two saves: the
fixture `b1.gms` (a train that has run) and the owner's `1.gms` (a new train,
never run). It answers part of G6 ([m9-gaps.md](../m9-gaps.md)): which record
offsets are run state and what they hold. The record offsets are the object's:
the initializer writes the destination count at `+0x04` and the current
index at `+0x08`, as [rail-v1.md](rail-v1.md) measured. Nothing is written to
or taken from original bytes in the repository; the values below are read
from the owner's files and quoted, not stored.

## The initializer and its one caller

`FUN_004a7410` is the train initializer; its only caller is `FUN_004b23d0`
(called from `FUN_004b2140`), which allocates a record and passes one id
(`param_2`) that the initializer stores at **`+0x0d` and `+0x25`** (both
fixtures hold `1`), and a second (`param_3`) stored at **`+0x51`**
(both fixtures `3`; `FUN_004aead0` resolves it through a database and reads
its field `+0x3b`, so it is a database slot, very probably the locomotive
type). It also formats a name from the id (where the string lands was not
traced) and sets the game year (`ushort` at
`[0x006cec78 + 0xd]`) into **`+0xd0` and `+0xd4`**: both fixtures hold `1829`
(`0x725`) in both.

Initial values, then, by offset: `+0x41` and `+0x49`, `+0x4d` `-1` (car
chain, a link slot each), `+0x45` `0`, `+0x8c` `-1.0`, `+0xdc`, `+0xe0`,
`+0xe4` `1.0`, `+0xd8` `2`, `+0xe8` `15`, `+0x181`, `+0x185`, `+0x1ba`,
`+0x1ca`, `+0x1cf` `-1`, and `0` for the run accumulators below.

## Run state: what the accounting code reads and writes

| offset | type | what | where it is read |
|---|---|---|---|
| `+0x39` | float | pieces of track run since it left its last station (`b1.gms`: 33.0; `1.gms`: 0). *Corrected 2026-12-23 by #411*; this said amounts delivered, and so the rows below: `+0x65` is the same since the last week's end, `+0x1ac` to `+0x1b8` the other companies whose track it ran on and how many pieces ([speeds-and-lines-v1.md](speeds-and-lines-v1.md)) | added to by `FUN_004a6e70(amount, cargo)` |
| `+0x65` | float | the same amounts in the current accounting period (`b1.gms`: 11.0) | `FUN_004a6e70`, cleared by `FUN_004aead0` |
| `+0x61` | float | the period amount times the factor at `+0xb4` (`b1.gms`: 385 = 11 × 35.0) | `FUN_004a6e70`, `FUN_004aead0`, cleared there |
| `+0xb4` | float | that factor (35.0 in `b1.gms`) | `FUN_004a6e70` |
| `+0x1ac`, `+0x1b2`, `+0x1b8` | three `u16` cargo types, three `i16` amounts, a `u8` count (at most 3) | the cargo kinds delivered in the period, with amounts | `FUN_004a6e70` |
| `+0x3d` | float | a running figure, `b1.gms`: 6.33, blended at each period close as `(old × ticks beyond 0x2760 + new × ticks up to 0x2760) / ticks` with the value at `+0xcc` | `FUN_004aead0` |
| `+0xd4` | int | the year the train was bought: age = current year − `+0xd4` | `FUN_004aead0` |

`FUN_004aead0` is the periodic close of a train's books: it charges two costs
(`FUN_004ac3f0`, `FUN_004ac250`), both scaled by the squared age
`((age × 4 + 100) / const)²`, the locomotive type's cost fields and, for the
second, `3.0` or `1.0` by a test on `+0xdc` (a condition factor near `1.0`:
`0.97` in `b1.gms`). It returns early when the game-wide flag at
`[0x006cec78 + 0x46c38]` is set, or the train has no first car.

## Position and speed (second pass: the car initializer and the speed code)

`FUN_0041cd60` is the car initializer (980-byte record; its only caller
`FUN_0041d340`). It stores the placement arguments `param_5` and `param_6`
at **`+0x362` and `+0x366`** and passes the same pair to `FUN_0045d4b0`, the
placement of the car's model. `FUN_004b0310` (the train's per-tick speed
code, which reads the locomotive's database entry) accelerates the float at
**`+0xcc`** towards a limit it computes (`local_24`) and clamps it to that
limit, and `FUN_004aead0` blends **`+0x3d`** with `+0xcc` at each period
close, so `+0xcc` is the train's **current speed** and `+0x3d` a running
average of it. The same function caches the limit at **`+0x55`** together
with the position where it was evaluated at **`+0x59`, `+0x5d`**: it keeps
the cached limit while the train is within a fixed distance of that spot.

The values in the two saves agree with the code, and the positions are in
**terrain cells** (the units of the placement check,
[bty-loader-v1.md](bty-loader-v1.md)); a position on the track is a
`(x, z)` pair, and the anchor of a track piece divided by 92 gives the same
units ([track-piece-accessors-v1.md](track-piece-accessors-v1.md)):

| field | `b1.gms` (a train that has run) | the owner's `1.gms` (a new train) |
|---|---|---|
| train `+0xc4` (x), `+0xc0` (z) | `172.6955`, `90.1877` | `172.7865`, `89.4652` |
| nearest track piece anchor to that point | piece 2, **0.000** cells | piece 2, **0.000** cells |
| lead car `+0x362`, `+0x366` | `175.28`, `101.57` (stale, equal in all four cars) | `172.79`, `89.465` (equal to the train's; the other four cars hold unplaced garbage) |
| `+0xcc` (speed) | `13.79` | `0` |
| `+0x55` (cached limit); `+0x59`, `+0x5d` (its spot) | `24.44`; `175.26`, `101.49` (0.067 cells from piece 39) | all `0` (never evaluated) |
| `+0x3d` (average speed) | `6.33` | `0` |

So **the saved train's position is the pair `(+0xc4, +0xc0)` in terrain
cells**, and it lies exactly on a track piece's anchor in both saves (the
piece's anchor is its centre, so the train is read at a piece, not between
two); the **current speed is `+0xcc`**. The cars' own `+0x362`/`+0x366` are
the position where each car was last placed and are not the live position of
a moving train (all four cars of `b1.gms` carry one identical stale pair).

`rt3_kit::rail::train_run` decodes these fields (position, speed, average
speed, the cached limit); with `RT3_TRACK_SAVE` set, run
`cargo test -p rt3-kit rail::tests::the_populated_trains_stand_on_a_track_piece`,
which checks that every saved train stands within 0.2 cells of a piece anchor
(it holds on both saves above, at 0.000).

Not settled: the units of the speed (`35.0` at `+0xb4` and `+0xf5` in `b1.gms`
looks like the locomotive's top speed in the game's speed unit, mph by the
Planet's period; unconfirmed); which end of the train `(+0xc4, +0xc0)` is
(the lead car, by the owner's save: its loco car's placed position equals
it); the heading and the fraction along the piece (the train is at the
anchor in both saves, so a moving train's fraction is unobserved here: a
controlled save of a moving train settles it); per-car load, loading settings
and the train name's storage.

### Controlled correction to the position reading

The [Bath–Gloucester capture](train-position-capture-v1.md) found that the
train's `+0xc4/+0xc0` pair stayed at Bath while its lead car travelled to
Gloucester and departed. The lead car's `+0x362/+0x366` position moved
along the saved track centreline, including between two points on one
piece. Treat the position interpretation above as the earlier inference
from two snapshots. The capture supplies the live placement evidence.

## Current speed display units

The 2026-12-16 follow-up resolves the display-unit question from the
preceding pass. The original current-speed line displays the saved `+0xcc` float in
**miles per hour**. In the display routine containing `0x4befbb`, the code
resolves the selected train at `0x4bef41`, then loads its four-byte
`+0xcc` field at `0x4bef6d`. The float goes onto the x87 stack at
`0x4bef89` and through the integer conversion at `0x4bef91`
(`FISTP` inside the helper at `0x5a10df`). The result is formatted at
`0x4befb5`. The same branch loads language ID 914 (`0x392`) at
`0x4befbb` and substitutes the number at `0x4befce`. The shipped
`Data/Language/RT3.lng` entry 914 labels the value in mph. The branch
has no scaling operation between loading the float and converting it.

The [REA pilot](../rea-pilot-267.md) found the branch in a project-backed
session and retrieved its instructions. Independent `objdump -d -Mintel`
of the same hashed PE confirmed the load, conversion, and label lookup.
Reading the framed train records directly reproduced speeds of 13.79149
and 0 in the respective `b1.gms` and `1.gms` fixtures on private Drive.
The files' SHA-256 values are
`2a8f6e723fffcdd7cf9d82fbcc5e9f5b309918108687f8ae985093803830a27a`
and `ba3f150c0cfb20a2e9b2bf47feee238354c8b1662c7667a94f263928de336fec`.
The two independently generated scenario-start saves contain no train
records. The fixture readbacks establish the persisted values. They do
not measure motion over time or capture the original UI. Position within a
track piece and the other open #140 fields remain unresolved.

## What the first pass settles

Where a train's **delivered amounts and period accounting** live, that
`+0xd4` is the year its age is counted from, and that `+0xdc`, `+0xe0` and
`+0xe4` start at `1.0` and have moved in the used train (`0.97`, `0.93`,
`0.99` in `b1.gms`, against `0.9992`, `0.9978`, `0.9989` in the never-run
train of `1.gms`: observed, their meaning is not read). The new train of
`1.gms` has all accumulators at zero, which fits the table above.

## Reproduce

```sh
sh tools/ghidra/headless.sh Decomp.java 0x004a7410 0x004b23d0 0x004a6e70 0x004aead0 0x0041cd60 0x0041d340 0x004b0310
sh tools/ghidra/headless.sh Callers.java 0x004a7410
sh tools/ghidra/headless.sh FieldRefs.java 0x39 0x3d 0x55 0x59 0x5d 0x61 0x65
```

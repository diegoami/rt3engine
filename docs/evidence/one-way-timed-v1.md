# One way, timed: why the engine's train takes a tenth longer (v1)

For [#567](https://github.com/diegoami/rt3engine/issues/567), its last line. From Bath to Gloucester the original's train is some 40,300 minutes on the way ([cargo-trip-v1.md](cargo-trip-v1.md)), the engine's 44,352, from the same save and with the same departure. Read and measured only: no rule is changed here.

## Declared before the two were laid side by side

2026-12-26. **The original:** runs `a` and `b`, a save every six hours or each day; and `x3` and `x0`, the same way at two other levels ([difficulty-played-v1.md](difficulty-played-v1.md)), of which two saves lie in the time. Of the train's record in each: the speed (`+0xcc`), what it could reach where that was asked last (`+0x55`), the
pieces run since it left (`+0x39`), its place (`+0xc4`, `+0xc0`). **The engine:** `cargo_trip_trace` with `trains` 3, tick by tick.

**What was known:** the two times; that both leave after 8,064 minutes; that the rule for gathering speed (`0x004b0310`: for a *Planet* all it can reach in 57 days) gave three pairs of saves of another trip within 0.002 mph ([train-movement-v1.md](train-movement-v1.md)). The speeds of `a` and `b` on this way were not looked at as a course.

Each term is asked by itself, and is **the cause** if it alone makes up most of the 4,050 minutes:

| Term | How it is told | It is not the cause if |
|---|---|---|
| **The length of the way** | pieces run in the original at arrival × 33.3 units, beside the engine's length | they agree to 1 % |
| **What it can reach** (weight, slope, bend, bridge) | `+0x55` along the way, beside the engine's limit at the same place | they agree to 2 % over the way |
| **Gathering** | the speed gained between two saves for what it could reach | the original gains 1/57 of it a day, to 2 % |
| **Speed to way** | the pieces run between two saves for the mean speed | `mph / 24,000` cells a minute, to 2 % |
| **The approach** | the last five pieces: the time from there to arrival | the engine needs as long, to six hours |
| **Ticks** | the engine moves by 1,344 minutes and arrives at the end of one | it makes at most one tick, 1,344 minutes |

If no term makes up most, the sum of them is given, with what is left over.

## What came of it

The same day, by `tools/one-way.py` as it was at `299734a`, with an engine of `trains` 2, whose way is that of 3. **It is one term, the approach: the original brakes over three pieces of track, the engine over five.**

| | Original, `a` and `b` | Engine | |
|---|---:|---:|---|
| Left, minutes after the purchase | 8,086, 8,085 | 8,064 with `trains` 3 | the same |
| What it can reach | 24.99 to 25.00 mph all the way | | not in question, as both gather alike |
| Gathered, 10 to 20 days after leaving | 0.5304 mph a day | 0.5319 | the same to 0.3 %. It is 25 / 47 |
| Braked, minutes after leaving | 32,981, 32,983 | 31,394 | |
| Quickest | 12.48 mph | 11.70 | follows from that |
| **The braking way, by how the speed falls** | **101.0 units**, both | **163.8** | three pieces are 99.9, five 166.5 |
| **From there to the stop** | 7,181 to 7,533 min (`b`) | 11,614 to 12,958 | |
| The way, all of it | 900 units, 27 pieces | 869 | the engine's is 3.5 % shorter |

- **By how much.** From the engine's own state at its braking, the rule over five pieces needs 12,839 minutes to the stop, over three 8,913: **3,926 sooner**, of the 4,050 to be explained. The way would take it 39,082 to 40,426 minutes, where `b` takes 40,164 to 40,516.
- **Why so much:** in both the speed falls with the way that is left, and is 1 mph at the least. The last twelfth of the braking way is crept at that pace: 8 units and a day and a half in the original, 14 units and two and a half days in the engine.
- **The length differs, against what was declared to clear it** (1 %): the original counts 27 pieces, the engine's way from station to station is 26.1. That makes the engine *quicker* by some 650 minutes and so hides a part of the difference. It is a piece at the start or the end, and which was not looked into.
- **Ticks** make at most one, 1,344 minutes, as was said; the bounds above have it.
- `x3` and `x0` ran alike: 8.96 and 8.98 mph at the moment at which `b` has 8.98, and 25 pieces.
- **My declaration gave the time to gather all it can reach as 57 days for a *Planet*. It is 47,** in the original and in the engine: the class is 2. The slip was in the declaration alone.

## Where the program has it

`0x004aa590`, called at each step of a train (`0x004b0cda`). It looks for the piece where the train will stop (`+0x94`) among **five pieces of its way, the one it is on being the first** (`0x004a78d0`). So the stop is seen when it is **four** pieces on. At that step it keeps the speed (`+0x8c`) and the train's **next** piece
(`+0x49`, into `+0x1ca`). From then on

```text
speed = speed kept x (1 - part), at least 1 mph
part  = how far the locomotive is from the middle of the kept piece to the middle of the stop's, 0 to 1
```

While it has not come to the middle of the kept piece the part is below 0 and nothing is slowed (`0x004aa8b5`). From the middle of the next piece to that of the fourth on are **three pieces**. [train-movement-v1.md](train-movement-v1.md) has *over the last five pieces*, which is how far it looks and not how far it brakes.

There is a second form of the rule (`0x004aa694`), for a game of several persons with a program up to 1.04. It was not looked into.

## The change that was proposed, and what came of it

For `trains` 4: in `crates/engine/src/pull.rs` three pieces instead of five, the formula as it is. **Its test was written before it was built:** this same way; *refuted* if the time on it is still more than one tick, 1,344 minutes, from the original's 40,164 to 40,516.

**Built the same day, and it holds:** 40,320 minutes ([one-way-105-v1.json](one-way-105-v1.json), which is of `trains` 4). That is inside the original's range and not merely near it; but the engine's times are whole ticks, so 38,976 or 41,664 would have been its only other answers near by.

| | Original | `trains` 2 and 3 | `trains` 4 |
|---|---:|---:|---:|
| Braked, minutes after leaving | 32,981 | 31,394 | 32,852 |
| Quickest | 12.48 mph | 11.70 | 12.25 |
| The braking way | 101.0 units | 163.8 | 97.8 |
| On the way | 40,164 to 40,516 min | 44,352 | **40,320** |

What it does to the whole trip is in [cargo-trip-engine-v1.md](cargo-trip-engine-v1.md#a-third-time-with-the-shorter-braking): the part kept and the pay agree with the original's to a tenth of a cent.

- **Games kept before** brake over five pieces as they did: those of `trains` 1 to 3, and states imported before the field was there, which play by 2. A game of *Germantown* and an imported state, both with `trains` 3, go on to the digests of the program before (`rivals_start.rs`, `sim_session.rs`), and so does every game of the frozen baseline.
- **Left out, as was said it may be:** the original keeps the speed of the moment at which the stop comes to be four pieces on, up to a piece before the braking begins; the engine that at which the braking begins. In `a` and `b` that is 0.14 mph of 12.5.
- **Still open:** the way itself, 869 units for the original's 900. The engine is a piece short, which made up for some 650 minutes before and does so now.
- **Trains of *Tutorial 2*** in [train-movement-v1.md](train-movement-v1.md#years-of-a-railway) were reckoned with five pieces. They were said to be too fast there, and are now a little faster; the table was not made again.

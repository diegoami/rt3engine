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

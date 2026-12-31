# The same game on every machine (v1)

2026-12-31, [#757](https://github.com/diegoami/rt3engine/issues/757): on native Windows the recording `medals-version-11/pacific-coastal` came to another state at its first order (`32fd34b0...` for `3d8b6767...`), and six digests of *Go West!* in the 1.05 baseline differed.

## The cause

The four operations and square roots are the same everywhere. Sines, angles and powers are what the system's library makes of them, and it may miss the nearest number by one last digit.

**Pacific Coastal.** Its opening asks such a function at one place alone: the sine and cosine of a building's heading, for its ground plan (`rectangle`, `crates/engine/src/site.rs`), with five different headings. Each of the ten results was set wrong by one last digit, up and down, one at a time. With the sine of 2.6179916858673096 one digit lower (`3fe00003fb36c954` for `...955`) the game comes to `32fd34b0dfda...` on Linux too: the digest of Windows. **Seen on Windows since:** a run of the test below with the MSVC toolchain gives `3fe00003fb36c954` for that sine.

**Go West!** in the baseline: its orders replay alike. Its track is *found* by `sim session route`, whose rounded corners (`curve.rs`) take an arc tangent, sines, cosines and a tangent. One last digit there moves the digest of the track order, and so the two after it and the three month ends.

**It is not Windows alone.** glibc 2.39 gives other last digits when it is told not to use the processor's FMA (`GLIBC_TUNABLES=glibc.cpu.hwcaps=-FMA,-AVX2`), so two Linux machines could part as well.

## Now

`crates/engine/src/exact/rounded.rs` has sine, cosine, tangent, their inverses, the angle of a point and whole powers of our own. They are summed in two parts, some 32 digits, and rounded once: the result is the number nearest to the true value, which can only be one. They use the four operations and square roots and no FMA. Nothing is taken from another library; the constants are from a calculation with 400 bits.

| Held against 200-bit arithmetic, 40,000 arguments each | Ours not the nearest | glibc 2.39 |
|---|---|---|
| sine, cosine | 0, 0 | 38, 38 |
| tangent | 0 | 71 |
| arc tangent, arc sine | 0, 0 | 33, 71 |
| angle of a point | 0 | 9 |
| 24th power | 0 | 35 |

**New games have `angles` 1** in their record, *Go West!* and games taken over from saves too. It stands in no digest: where glibc gives the nearest number, which is nearly always, the digests are those of before. **A game without it goes on by the platform's functions,** as when it was begun. Kept games need that: glibc's misses are among what the recordings asked for. It also keeps the games that were begun on Windows. So an old game that differs between two systems, as Pacific Coastal of version 11, still does, and has to be recorded anew.

In 200,000 results each MSVC's functions had another last digit than ours in 4,345 sines, 5,354 cosines, 6,367 tangents, 6,326 arc tangents, 12,985 arc sines, 238 angles of a point and 102 powers; glibc's in 222, 155, 370, 176, 332, 63 and 166.

**Whole powers** (`powi`) are the compiler's own multiplications on Linux, but on Windows the library answers where the power is no constant. The one power in a game's decisions is a constant 3, in how rivals lay lines, and an old game keeps that very expression. The others are of the map of traffic, which is only drawn, and of the bot.

The turn between two pieces of track needs no number: it is held against 45 and 90 degrees alone.

## How it is held

- `crates/engine/tests/same_everywhere.rs`, which needs no installation: 200,000 results of each function by the sum of their bits; the 148 questions of the two games above against results from 400 bits; and no call of the platform's functions in the engine, the formats, the client's orders and the bot, but for the old way itself. With `--nocapture` it tells what the platform gives.
- **A false library** put under the program (`LD_PRELOAD`), in which every sine, angle, power, logarithm and length is wrong by one last digit: the bot's games of ten years on 39 maps, seed 9, end in the same state with it and without. Of the program before, 31 of the 39 went another way.
- The 53 recordings of rt3engine-lab at 8937350 resume to their digest: 53 of 53, 30 of version 11 of the bot and 23 older ones. New games of the bot on the 39 maps come to the digests they had before, too.
- On native Windows with MSVC `same_everywhere` passes, 4 of 4. **Not covered:** the recordings and a game there, which need the installation. The programs that ran under Wine were built for `x86_64-pc-windows-gnu`, whose functions are not those of MSVC; they could not show this fault.

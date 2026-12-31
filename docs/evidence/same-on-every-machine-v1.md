# The same game on every machine (v1)

2026-12-31, [#757](https://github.com/diegoami/rt3engine/issues/757): on native Windows the recording `medals-version-11/pacific-coastal` came to another state at its first order (`32fd34b0...` for `3d8b6767...`), and six digests of *Go West!* in the 1.05 baseline differed.

## The cause

The four operations and square roots are the same everywhere. Sines, angles and powers are what the system's library makes of them, and it may miss the nearest number by one last digit.

**Pacific Coastal.** Its opening asks such a function at one place alone: the sine and cosine of a building's heading, for its ground plan (`rectangle`, `crates/engine/src/site.rs`), with five different headings. Each of the ten results was set wrong by one last digit, up and down, one at a time. With the sine of 2.6179916858673096 one digit lower (`3fe00003fb36c954` for `...955`) the game comes to `32fd34b0dfda...` on Linux too: the digest of Windows. That the library of MSVC gives this value is inferred from that and was not seen here.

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

The turn between two pieces of track needs no number: it is held against 45 and 90 degrees alone.

## How it is held

- `crates/engine/tests/same_everywhere.rs`, which needs no installation: 200,000 results of each function by the sum of their bits; the 148 questions of the two games above against results from 400 bits; and no call of the platform's functions in the engine, the formats, the client's orders and the bot, but for the old way itself. With `--nocapture` it tells what the platform gives.
- **A false library** put under the program (`LD_PRELOAD`), in which every sine, angle, power, logarithm and length is wrong by one last digit: the bot's games of ten years on 39 maps, seed 9, end in the same state with it and without. Of the program before, 31 of the 39 went another way.
- The 53 recordings of rt3engine-lab at 8937350 resume to their digest: 53 of 53, 30 of version 11 of the bot and 23 older ones. New games of the bot on the 39 maps come to the digests they had before, too.
- **Not covered here:** native Windows. The programs that ran under Wine were built for `x86_64-pc-windows-gnu`, whose functions are not those of MSVC; they could not show this fault.

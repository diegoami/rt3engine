# What building costs, and the sandbox (v1)

The owner asked on 2026-12-22 for building costs that can be turned off, so that
both the economy and the game's mechanics can be tested, as the original's sandbox
mode allows ([#356](https://github.com/diegoami/rt3engine/issues/356)). Implemented in
`crates/engine/src/prices.rs` and `session.rs`; the installation's prices are read
in `crates/rt3ctl/src/boot_cmd.rs`.

A new game is one of two kinds, chosen at its start and kept in its checkpoint:

- **with costs**: `rt3ctl sim session init --map ... --costs`, or **New Go West!** in
  the launcher;
- **a sandbox**, where building is free: `init --map ...` without the option, or
  **New sandbox**. Every game made before this change is one, and replays to
  the same digests. Unlike the original's, it keeps the scenario's medals.

**Since 2026-12-23 (#381)** trains carry the map's goods in new games of every scenario
but *Go West!*, and a trip is paid what the goods gain, by the original's rules
([train-cargo-v1.md](train-cargo-v1.md)). The fare below is for *Go West!* and for older
games. All other prices hold for both.

**Later evidence (2026-12-23, #142):** the original's own price of track, bridges and
tunnels is read ([track-laying-rules-v1.md](track-laying-rules-v1.md)). Flat single
track is $30 a unit there, and slopes cost more. The $70 below stayed the engine's
declared price until the owner's decision of the same day, below.

**Since 2026-12-23 (#394, owner decision of that day: "Use original numbers")** new games of
every scenario but *Go West!* pay the original's price of track, by piece, climb, bridge and trees,
and are sold the locomotives of the date
([locomotives-on-sale-v1.md](locomotives-on-sale-v1.md)). **The $70 below is for *Go West!* and for
games made before.** So is a *Planet* in every year.

## The prices

| What | Value | Claim and basis |
|---|---|---|
| small station | $50,000 | **read**: the cost field of `Small Station.bca`. The original showed `$50K` (capture 72) |
| a locomotive's price | per type; Planet $10,000 | **read**: the word at offset 63 of its `.lco`, as a float. The original's buy screen shows Planet at `$10K` (capture 46), and the recorded play's cash falls by $40K at a purchase in 1840, the value of both the American and the Norris |
| a locomotive's upkeep | per type; Planet $6,000 a year | **read**: the word at offset 75, likewise; the same screen shows `$6K` |
| upkeep of track and stations | 5% a year of what they cost | **original's text**: `RT3.lng` 1306 and 1307 ("normally runs 5% per year") |
| starting cash | $2,720,000 | **declared**: what *Go West!* on Easy shows once the company is founded with all the investment offered (captures 69, 70). Since #403 a new game with costs of another map starts with what its own founding gives ([money-and-shares-v1.md](money-and-shares-v1.md#founding)) |
| single track | $70 a world unit | **declared estimate**, below |
| a bridge, in place of the track | wood $150, suspension $601 a unit of water | **read**: the original's $5,000 and $20,000 a piece ([bridges-v1.md](bridges-v1.md)); not in games made before 2026-12-23 |
| what a car earns, in *Go West!* and in games made before 2026-12-23 | $20 a world unit | **declared for play**. Elsewhere the goods are paid for ([train-cargo-v1.md](train-cargo-v1.md)) |

**Track.** In the recorded play the cash is $2,520K after Boston's station and
$2,282K before Lowell's, so about $238K went into the line between them. The towns'
markers are 3,212 units apart, which gives $74 a unit if the line is straight
and nothing else was bought. The first stub of another run cost $16K. Neither length
was measured. The original's price also depends on grade and on difficulty
(`RT3.lng` 2372 to 2374, the manual's *Skill level*); here it does not, but in the new games since #394.

## The rules

- A build or a purchase the company cannot pay for is refused after every
  other rule (`TooExpensive`, `StationTooExpensive`, `TrainTooExpensive`), and
  changes nothing. Previews apply the same check.
- `RemoveLastBuild` pays back all of what the build cost.
- A trip earns by its cars and its distance when it arrives, or with freight what its
  goods gained, at every stop. Upkeep is taken at
  each month's end and can take the cash below zero. Nothing else follows from a
  debt: there are no bonds, no bankruptcy and no interest.
- The prices are in the boot digest. A checkpoint names the version of the
  declared rates (`"costs": 1`), so that a game is never resumed under other ones.

## Can Go West! be won?

The whole line by the declared route search is 45,897 units: $3.2 million, more
than the company has. A line from Boston to a near town earns the rest. With one
Planet and two boxcars, always running, and the rest of the line laid as soon as
it can be paid for (engine runs, seed 7):

| First line | Gold in |
|---|---|
| Boston to Lowell | April 1845 |
| Boston to Worcester | August 1845 |
| Boston to Providence | October 1845 |
| Boston to Springfield | September 1847 |

The gold year is 1856. After that the company is in debt for years, since the
train's one trip across the map takes over ten years and pays only when it
arrives.

The checks are `engine/tests/prices.rs`, `rt3play/tests/mouse_journey.rs` (with the
mouse, over the installation) and `rt3play/tests/launcher.rs`.

## Private evidence

`rt3drive:rt3engine/evidence/ui-costs-2026-12-22-01/` holds the Windows files of
this change (`windows/`, cross-compiled and not run) and pictures of the start
screen and of the journey with costs (`screens/`). They show the original's art.

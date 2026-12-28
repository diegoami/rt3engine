# Average speed, miles of track and territories joined (v1)

2026-12-23 · [#411](https://github.com/diegoami/rt3engine/issues/411) · toward steps 10b-3 and 10b-4 of the
[capability matrix](../scenario-capability-matrix.md). Implemented in `engine::carriage` and `engine::session`; the goal's lines in
`rt3play::goal`.

Claim levels, given for each rule:

- **corroborated**: read in the original 1.05 program by static analysis *and* found in saves or maps of the original;
- **inferred**: read in the program alone. That it does in play what it says there was not seen.

No original game was run and no number was fitted. Addresses are the image's (base `0x00400000`). Saves are private.

## In short

A company's average speed is not that of its trains but that of its **loads**: how fast each train went on the leg, weighed by what it carried and how
far. "Since the founding" is a mean of the finished **years**; the running one does not count until it is over. Two pieces of
track are a mile. A territory is joined when the company has a station in it that hangs together with another of its stations, wherever that is.

## Average speed

| Rule | Level | Where |
| --- | --- | --- |
| **A leg.** As a train leaves a station its count of pieces and its mean start at nothing. At the end of each week its speed on the gauge joins the mean, weighed by the time it stands for. What it does within the week is not seen, and a leg between two such days has a mean of nothing | corroborated in part: in *Tutorial 2* two trains that have just left have a mean of 0 while they run, and the others 10.8 to 24.4 mph | `0x004ab830`, `0x004aead0`, `0x0040a910` |
| **On arrival** each car adds its loads × half the pieces run to the *load-miles*, and those × the mean speed to a second sum: of all, and of express or of freight | inferred | `0x0041cbc0`, `0x00423ef0` |
| **This year:** the second sum over the first, and over 1 where that is less | inferred | `0x0042a2e0` |
| **Since the founding:** once a year, after its end was judged, `(n × old + year) / (n + 1)`, with `n` the years since the founding and at least 1. The first year that has a speed is taken whole, one under 0.1 mph changes nothing | **corroborated: 6 of 6** sums of *Tutorial 2*'s two companies, over eight and seven years, to four decimals | `0x00425bc0` |
| **A rule cuts it to whole miles an hour**: 19.99 is 19 | corroborated for the cut in general, inferred here | `0x0042e580`, kinds 53 to 58; `0x005a10d0` |

So a medal of *20 mph since the founding* that is decided as 1913 ends looks at the years to 1912. That is how the original's code reads. The goal's
line says *in past years*.

## Track

| Rule | Level | Where |
| --- | --- | --- |
| **Miles of track:** the company's pieces that are built, a double one twice, by 0.5, cut to whole ones. A piece is some 33 units | **corroborated:** 531 and 301 single pieces and 265.5 and 150.5 miles in *Tutorial 2* | `0x0042a250`, kind 24 |
| **Pieces**, by single, double, in between, wire, bridge, tunnel and overpass, of a company | **corroborated:** what stands on the maps is what 18 of 19 companies with track hold, some 12,400 pieces, to the piece. In *War Effort* one is 27 off of 6,296 | `0x00426c20`, kinds 79 to 98 |
| **By territory:** a piece counts where its middle lies, by the cell's own territory | inferred. The accounts of the maps name territories that were drawn anew after the track was laid; their sums agree | `0x00426c20`, kinds 99 to 118 |

No shipped map asks for pieces, by territory or in all. One medal asks for miles: gold of *South East USA*, 5,000.

## Territories joined

`0x00488110`, `0x00487a60`; **inferred**, for no save has a railway over several territories.

- For each territory: a station of the company whose cell is the territory's own, and *another* of its stations anywhere, joined to it by
  track. Towers and sheds are none.
- **That other station lies in another territory** (`0x00487b31` passes over those of the same one, by what each is drawn as). This was read wrongly at first: here one of the same territory does as well. It is right in games where companies share track (`shared_track` 1), which count by all track that hangs together, as the original does. Of the maps only *State of Germany* asks for it, for 7, 10 and 13 states.
- A region without a border of its own counts as the one it is drawn as, once for all.
- Rights and trains play no part.

## In this engine

- **Rules version 9**, in new games beside *Go West!*. Older games keep their version and digests: *Germany* with costs and *South East USA* as a
  sandbox of version 8 are pinned in `playthrough_eastern_canada.rs`.
- **State:** pieces and mean of each leg, the sums of the year and the means since the founding, all in the digest.
- **Judged:** `CompanySpeed` of the three kinds, this year and since the founding; `CompanyTrackMiles`; `TrackPieces` but bridges and
  *ordinary* ones; `CompanyTerritoriesConnected`. They also open and shut the maps' other events, as the bonuses for 5 and 8 states in *State of
  Germany*, and stand in the news and on the status page.
- **The goal** says *Average speed of freight 13 of 20 mph in past years*, *4,916 of 5,000 miles of track*, *3 of 13 territories joined*.

### What is still not judged

Over all 41 maps, by the measure and the medals it blocks:

| Measure | Medals | Why not |
| --- | ---: | --- |
| Number of companies | 2: *Britain* and *Germantown*, gold (and the loss of *Central Pacific* and *Rhodes Unfinished*) | The gold is judged since #431 ([rivals-building-v1.md](rivals-building-v1.md)). The two losses are not: nobody else is on those maps, and a game without others does not count companies |
| Highest of all | 1: *Third Republic*, gold. *Southern Pacific*, all, is judged since #429 | Judged since #431 |
| Electricity | 3: *France* | counted since `rules` 12 |
| Seeded land | 3: *Greenland Growing* | not built |

With this version 14 medals more can be judged: gold and silver of *Germany*, *Orient Express* and *Tex-Mex*, silver of *Britain*, gold of
*South East USA*, all of *East of Mississippi* and *State of Germany*.

## Our trains are slower

**No longer so in new games, since [#413](train-movement-v1.md):** both parts named below are there, all together, and the script's means are 14 to 47 mph, by the year and
the line. What follows is of the version before, with `boot.pull` absent.

In *Tutorial 2* freight and express went 14 to 32 mph a year in the 1870s, on locomotives whose best is 50 and 75. In the script's plays the means
are 10 to 14 mph, and no better in 2015. **Medals for speed are therefore harder here than in the original.** The reason is read, and is a part that is
missing, not one that is wrong:

- The original's train gains each day a part of what it can reach: all of it in 57 to 22 days by the locomotive's class (`0x004b0310`,
  `0x005f345c`). So a train that can do 100 mph is at 100 as soon as another at 25.
- Ours gains the same 2 units a tick each tick ([movement-v1.md](movement-v1.md)), which is right for a *Planet*: its 25 mph take two months. One that
  can do 100 needs eight.
- What a train can reach falls in the original with its weight, its fuel and water and the slope (`0x004aaee0`), which ours does not know. To take one of the two
  alone would make trains too fast, so neither was taken.

## Declared

- A train's pieces are its way over 33.3 units, to the nearest whole one. The track of a line is cut into as many pieces as cover it.
- A train stands with speed 0 where it waits for another.
- As a week ends the speed is looked at before the stops that a train comes to in that tick.

## Checks and commands

`crates/engine/tests/speeds.rs` (authored ground: the mean beside one worked out by hand, no speed before a year is over, a save in the middle of a leg, a
reset, 15 and 16 miles, pieces on both sides of a border, territories, the version before); `rt3_kit::companies::deals` (*Tutorial 2*'s
speeds, the track of all maps); `crates/rt3play/tests/window_goals.rs` (the goal's lines).

```sh
export RT3_HOME=...           # the installation
cargo test -p engine --test speeds
cargo test -p rt3-kit --lib deals
cargo test -p rt3play --test window_goals
```

## Against the original on four lines

2026-12-27, `trains` 8 and `freight` 5. The company's mean speed since the founding as the medals read it, in miles an hour, from the original's saves of the first January after and the second; ours is the mean of 6 to 8 games from the same start.

| One train | The original, first January | Here | The original, second | Here |
|---|---|---:|---|---:|
| Philadelphia and New York, *Eight Wheeler*, 1895 | 7.5 to 8.3, mean **7.8** (8 games) | **7.8** | 10.1 to 22.7, mean **16.8** | **16.2** |
| Milk to Columbus, 1895 | 27.0, 23.2 | **24.8** | 22.5, 20.5 | **21.2** |
| Albacete and Valencia, 1876 | 20.2, 17.6 | **16.6** | 18.5, 18.2 | **18.6** |
| Wool to Badajoz, 1876 | 18.8, 18.9 | **19.4** | 19.1, 20.9 | **18.2** |

So a medal for speed is as hard here as there on such lines, water stops and all. The single games lie far apart where a train is paid for few loads.

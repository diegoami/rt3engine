# Branches (v1)

[#360](https://github.com/diegoami/rt3engine/issues/360): track that joins a line in
its middle, and trains that find their way over it. Before this every line was
one string of stations.

## What the original's own track shows

`crates/rt3ctl/examples/track_junctions.rs` looks for points where three track
pieces end together, in the shipped maps and two saves, and measures the angle
between the two pieces that lie closest: the branch and the line beside it.

| Map | Pieces | Branches | Least | Median | Most |
|---|---:|---:|---:|---:|---:|
| `East Coast, USA` | 555 | 2 | 5.9° | 17.7° | 17.7° |
| `Greenland Growing` | 5,626 | 58 | 1.3° | 22.7° | 38.9° |
| `Japan Trembles` | 1,533 | 7 | 0.0° | 0.0° | 10.9° |
| `Poland` | 1,666 | 5 | 10.9° | 16.8° | 19.2° |
| `Rhodes Unfinished` | 75 | 1 | 10.9° | 10.9° | 10.9° |
| `Southern Pacific` | 2,055 | 3 | 16.2° | 22.5° | 25.7° |
| `War Effort` | 6,269 | 71 | 1.3° | 20.0° | 38.3° |
| all | | 147 | 0.0° | 20.0° | 38.9° |

- Every branch starts where a piece of the line ends. No piece end lies on the
  middle of another piece.
- It leaves nearly along the line. None is over the 45° this engine allows.
- 17 more points have four or more ends.

This is geometry. How the original's trains choose a way over a branch, and
whether they turn round at one, was not looked at. The rules below are declared.

```sh
cargo run -p rt3ctl --example track_junctions -- "$RT3_HOME"/maps/*.gmp
```

## Laying a branch

- In the Track tool any point of the player's own track is now a place to start
  or end, by drag or by clicks. Free ends and stations within the snap radius
  still come first.
- A branch leaves the line along it, to whichever side makes the shorter bend,
  and bends as other track does. The order is refused as too sharp if the first
  leg turns more than 45° from the line.
- A station's own track stays clear. Beside a station the branch leaves where
  that track ends and the line goes on.
- Track may close a loop.
- A branch or a loop may not lie along track that is there for more than 100
  units: "There is track there already".
- Route also considers the point where a line comes nearest to the other
  station, and takes the nearest pair of ends or branches.
- Undo takes a branch back with the point it gave the line.

## Trains

A train runs the shortest way between two stops. It may turn round where a
branch leaves the line, which costs it 1,000 units in that choice, so it
takes a way round that is not longer than that. Turning takes no time.

Track that crosses other track without joining it, as was possible before, stays
unjoined. Trains do not change lines there.

## The order

`build-track-path` has a new join, `{"branch":{"path":P}}`: the end of the new
path lies on the line of the `P`-th path. The point is the path's own end. The
old joins mean what they did, so older logs replay to the same digests. One old
refusal is gone: a path that joins two ends of one line (`LoopUnsupported`) is
accepted. That name is left for a station joined to itself.

## Checked

- `engine/tests/branches.rs`: the ways of the trains, a loop, the shorter of two
  ways, undo, the refusals, replay.
- `client-core/tests/track_tool.rs`, `session_orders.rs`: the tool and the session
  agree on every branch.
- `rt3play/tests/window_drag.rs`: a branch by drag, a third station joined to the
  middle of a line by drag and by Route, and a train sent to it.
- The real program under Xvfb with real pointer events. It was not run on Windows.

## Not here

Branches off track that came with a save, bridges and overpasses, double track.

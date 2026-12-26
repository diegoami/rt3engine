# Laying track with a drag, and curves (v1)

[#353](https://github.com/diegoami/rt3engine/issues/353), P7. The original's manual
(*Laying track*, *Connections*): hold the left button, drag, let go to lay the
track, `Esc` to cancel; and "track needs a reasonable distance to turn (the
'turning radius')". The gesture follows it. The rest is declared.

## The drag

- In the Track tool a press within the snap radius of a free end of track, or
  anywhere on a station's own track, and a move of more than 8 pixels begin a
  stretch. A drag that begins on open ground still moves the map.
- The stretch is drawn to the pointer, with its cost (in a game with costs) and
  its steepest grade beside it. A refusal is said there instead.
- Letting go lays it, or says why not. Near another end it joins that.
- Over water it ends at the shore, since [#613](https://github.com/diegoami/rt3engine/issues/613),
  as in the original ([water-track-played-v1.md](water-track-played-v1.md)). Before, it was refused.
- `Esc`, the right button, and letting go over the window's controls or off the map
  give it up.
- At the edge of the view (28 pixels) the map moves on under the drag.
- A press and release without a move is a click. Clicked points and Finish work
  as before.

## Curves

`crates/engine/src/curve.rs`, a drafting aid like the route search. Orders hold
points as before, so the log form and every older log are unchanged.

- A dragged stretch leaves an end the way the track there runs, and meets
  another end along its track: an arc, a straight and an arc. The widest radius of
  276, 184, 138, 92 and 60 units that gets there within half a turn is taken. If
  none does, the turn is refused as too sharp.
- An arc turns at most 10 degrees a vertex. Trains run along the same points.
- The corners of clicked paths and of Route's lines are rounded where the
  ground allows. The clicked points themselves then lie just outside the line.
- Joins at a station without its own track (games from before those) stay as
  they were.

Route's search takes about 0.19 s for Boston to Buffalo, from 0.34 s (one release
build, one loaded machine), and finds the same lattice line.

## Checked

`engine/src/curve.rs` (unit tests), `client-core/tests/track_tool.rs`,
`rt3play/tests/window_drag.rs`: the laid line equals the previewed one, a join of
two stations, the ways to give up, the shore, the edge, and that a click
and a map drag are what they were. The real program was driven with real pointer
events under Xvfb: two stretches from Boston, the second past the edge of the view.
It was not run on Windows.

## Not here

No crossing, no bridge or tunnel, no double track. Stations on track and branches came
after this: [m10-stations-v1.md](m10-stations-v1.md), *Stations on track*, and
[track-branches-v1.md](track-branches-v1.md).

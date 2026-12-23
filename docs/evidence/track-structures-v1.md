# Bridges, tunnels, overpasses and double track in the track pieces (v1)

Claim level: **field positions read from the executable and measured over the
corpus**. Established 2026-12-23,
[#139](https://github.com/diegoami/rt3engine/issues/139) (gap G5). Implemented by
`rt3_kit::rail::track_state` and `track_models`; the rules by which the
original lays and prices these pieces are in
[track-laying-rules-v1.md](track-laying-rules-v1.md). Addresses are the image's,
base `0x00400000`. Nothing was run in the original.

Each statement below is one of: **read** (from `RT3.exe`), **measured** (over
the ten shipped maps and two saves that hold track, 18,828 pieces),
**stated** (the game's own text) or **inferred**.

## The record

A track record is the piece object as it stands in memory: the offsets the
code uses are the offsets in the file (measured: every field below holds only
the values listed, in every piece). It extends the footprint of
[rail-v1.md](rail-v1.md#measured-track-footprint-correction).

| Offset | Type | Meaning | Basis |
|---|---|---|---|
| `+0x44` | byte | electric; 0 is plain track. The value follows the layout: 1 single, 2 transition, 3 double | `0x0048abf0`; measured |
| `+0x1ed`, `+0x1f1` | f32 | rail height at the edge of corners 2–3 and at the edge of corners 0–1 | `0x0048a020`; measured within 0.01 in every piece |
| `+0x202` | i32 | the piece's own slot | measured |
| `+0x206`, `+0x20a` | i32 | the pieces joined at its two ends, or −1 | `0x00490850`; measured, every link is occupied |
| `+0x20e` | i32 | the third piece at a junction, or −1 | as above |
| `+0x217` | byte | the layout last paid for; 128 in pieces never priced | `0x0049ae00`; measured |
| `+0x218` | byte | **layout**: 1 single, 2 transition, 4 double | `0x00487960` |
| `+0x219` | i8 | **bridge kind**: 0 steel, 1 stone, 2 suspension, 3 wood; −1 off a bridge | `0x0048a340`; table `0x00621a44` |
| `+0x226` | i32 | **structure**, below | `0x00490960` |
| `+0x22e` | u16 | the owning company | `0x0049d380`, `0x0048f4c0` |
| `+0x230` | i32 | **what was paid for the piece**, upgrades added | `0x0049ae00` |
| `+0x24c` | bits | bit 4: electric when last paid for | `0x0049ae00` |
| `+0x251` | i8 | tunnel lining: 0 brick, 1 concrete; −1 off a tunnel | `0x0048a340`, `0x004a1550` |
| `+0x252` | byte | which part of a suspension bridge the piece carries: 10 to 18 | `0x004a1df0` |

| Structure | Meaning | Pieces in the nine shipped maps |
|---:|---|---:|
| 0 | on the ground | 14,961 |
| 1 | bridge | 1,188: 819 steel, 250 wood, 88 suspension, 31 stone |
| 2 | tunnel | 668: 98 brick, 570 concrete |
| 3 | overpass | 17 |
| 12 | the foot of a ramp, where the rail meets the ground | 154 |
| 13 | a ramp down from a bridge or an overpass | 877 |

`0x0048abf0` also has cases for 10 and 11, which cost nothing; no piece holds
them. Types 12 and 13 are set by `0x0048a380` and `0x0048a3c0` as the ramps are
graded. The territory counters of [territories-v1.md](territories-v1.md) count
pieces by exactly these fields.

There is no separate deck, span or pier record. A bridge is a run of pieces
of type 1 whose corners stand at the deck's height. A wooden bridge
piece cannot be double (stated, `RT3.lng` 3838; measured: none): `0x0048f4c0`
refuses the change, and `0x00490960` turns a double piece single when it becomes
a wooden bridge.

## The models

The trailer of the track collection ([rail-v1.md](rail-v1.md#track-capacity-correction))
holds one entry per piece in record order (read, `0x00493be0`, `0x0048dcf0`;
measured: this layout consumes the trailer to the last byte in all twelve
files):

1. four bytes at the start of the whole trailer, not decoded;
2. per piece a `u16` count of models and an `i8` index, −1 or the model that is
   the overhead line;
3. per model: tag `0x55f1`, a `u16`, the model's name and the group's name
   (each a length byte and a NUL-terminated string), tag `0x55f2` and 30 bytes,
   not decoded.

Which models a piece carries (measured):

| Piece | Models |
|---|---|
| an end of the line | `TrackCapST_Cap`, double `TrackCapDT_Cap` |
| first and last piece of a steel bridge | `BridgeSTSteel_Cap` and `BallastCapST_Cap` |
| first and last piece of a wood or stone bridge | `Bridge..Wood_Section` or `Stone_Section` and the ballast cap; these have no cap of their own |
| every second piece between | `BridgeST<kind>_Section` |
| suspension bridge | a `Section` every tenth piece, and end parts `CapR10`, `CapL10`, `Cap12` to `Cap18` by what is left over |
| first and last piece of a tunnel | `TunnelSTBrick_Cap` or `TunnelSTConcrete_Cap` |
| in a tunnel | `Tunnel.._Section` where the ground is less than 60 above the rail (`0x004a1820`), else nothing |
| overpass | `OverpassST_section` on every piece |
| electric track | `LCatenaryST_body` or `RCatenaryST_body` every few pieces |

Double track has the same names with `DT`. So one bridge model spans two
pieces, 66.6 units.

## Geometry

A piece is **33.30 units** long (0.362 of a cell; measured median, all types).
No bridge, tunnel or overpass piece differs from that by a whole unit; ground
pieces that close a gap run from 1 to 59.

| | Measured |
|---|---|
| Deck | level: slope 0 in all but 20 of the 1,229 bridge pieces |
| Deck over the ground below | over a river usually exactly 40 for steel and wood and 50 for stone; 120 and 150 for the two suspension bridges; up to 269 over a valley |
| Bridge runs, except suspension | always an **odd** number of pieces, 7 to 39 |
| Suspension runs | 34 and 54 pieces, over open water |
| Overpass runs | 2 or 3 pieces, 35 to 49 over the ground |
| Ramps | fall by 5 a piece (0.15) unless a steeper one was needed |
| Tunnel | straight, one constant slope from portal to portal; 21 to 156 pieces; up to 926 under the ground |
| Track on water | bridge and tunnel pieces only. **No ordinary, ramp or overpass piece lies on a water cell in any file** |

The tunnels explain an open point of
[track-limits-corpus-v1.md](track-limits-corpus-v1.md): on *Dutchlantis*,
*Japan Trembles* and *War Effort* the elevation seemed not to match the terrain
because the pieces far below it are tunnels. Their elevations are sound.

## Open

- The 30 bytes after a model's names (a pose, inferred), and the leading four
  bytes of the trailer.
- `+0x201`, `+0x216` (2 in every saved piece) and the other bits of `+0x24c`.
- Which end `+0x206` and `+0x20a` stand for. The code treats them as the two
  ends; the byte `+0x201` bit 1 tells the end at which a branch joins.
- The track-line collection, which none of this needs.
- Signals and depots, the other half of #139: not looked at.

## Reproduce

With `RT3_HOME` set:

```sh
cargo test -p rt3-kit track_
cargo run --release -p rt3-kit --example track_structures -- "$RT3_HOME"/maps/*.gmp "$RT3_HOME"/Data/Tutorial/*.gmp "$RT3_TRACK_SAVE"
```

`decodes_track_structures_in_shipped_maps` pins the counts above, the rail
heights, and that every bridge, tunnel and overpass model stands on a piece of
its own kind.

# Track graph (v1 — declared connectivity)

Claim level: **declared track graph**. The connectivity rule is a declared
model, not a recovered game semantic. Established 2026-11-27, milestone 6,
from the rail readers landed in PR #63 and the field decode in
[#62](https://github.com/diegoami/rt3engine/issues/62).

[The 2026-11-30 correction](#measured-track-footprint-correction) revises
the original record below.
[The track capacity correction](#track-capacity-correction) lifts the
track reader’s slot and trailer bounds.

## Proven layout

Each track record is a sparse blob of **599 bytes**. The first 12 bytes are a
three-word id header; the next three little-endian f32 values at `+12` are the
piece origin. The per-record reader is `RT3.exe FUN_0048dcf0`; the section and
its inner tag are documented in [gmc-save-v1.md](gmc-save-v1.md).

On the private populated fixture (British Isles, SHA-256 `2a8f6e72…`, one month
after company start, one Planet 2-2-0 with four cars, 61 track pieces, no
bridge or tunnel), the 61 origins form three contiguous runs in record order:

| Records | Run | y range |
|---|---|---|
| 0–4 | Bath-end pieces | 8,230.7 → 8,363.0 |
| 5–9 | Gloucester-end pieces | 10,052.5 → 10,185.8 |
| 10–60 | main line | 8,394.2 → 10,019.4 |

## Declared rule

1. Split runs where consecutive origins are more than **100 units** apart.
2. `piece_length` is the median consecutive-origin step within the runs.
3. Join the ends of any two runs whose origins are within one `piece_length`.

On the fixture the median step, and therefore `piece_length`, is **34.234776**
(≈ 34.2; the join check asserts the range `30.0..36.0` and the join set, not
this printed value). It yields two joins — piece 4 ↔ 10 at 32.241863 and
60 ↔ 5 at 33.210583, both within one `piece_length` — and **60 edges over 61
pieces**: a single path from the Bath end to the Gloucester end. That is a
declared reading of the measured origins; the owner's ground truth (one line,
no branch) agrees, but the game's own connectivity is not claimed.

## Open in the original v1 record

The 2026-11-30 correction supersedes the first two bullets about blob
layout. See [remaining questions](#remaining-questions) for the current
status of those fields and the station link.

- The axis order and meaning of the three origin components.
- The piece orientation/endpoint fields at `+24` … `+60` and the `-131072`
  sentinel.
- Station positions. The track trailer holds 3D model names
  (`…CapST.3dp`, bridges, tunnels), not coordinates; the path-to-station link
  is not claimed.

## Reproduce

```sh
export RT3_HOME="${RT3_HOME:?set RT3_HOME to the installation root}"
export RT3_TRACK_SAVE="review-tmp/saves/b1.gms"
cargo test -p rt3-kit rail
```

## Measured track footprint correction

Correction dated 2026-11-30. The original layout grouped `+20` with
`+12/+16` as an origin triple. Measurements for [#62](https://github.com/diegoami/rt3engine/issues/62)
identify the following little-endian f32 fields at offsets inside each blob.

| Offsets | Measured role |
| --- | --- |
| `+12/+16` | Two-component anchor |
| `+20/+32/+44/+56` | Starts of four three-component corners |

The anchor matches the centroid of corner components 0 and 2. In all 61
599-byte records of the populated save, the distance from the anchor to
that centroid is below **0.002 units** (maximum observed **0.001092**).
Matching the edge at `+20/+32` to the reversed edge at `+56/+44` on other
pieces yields 60 exact matches, including **4→10** and
**60→5** between the runs above. Pieces 0 and 9 each have degree 1. The
other 59 pieces each have degree 2.

The executable confirms where the base records end. The section reader
`0x493be0` calls the generic collection reader `0x518680` at `0x493c10`
before seeking `0x38a6`. It calls `0x48dcf0` at `0x493c7e` within the
per-piece trailer loop before seeking `0x38a7`. The original description
attributed the base record read to the trailer routine. Separately,
`0x489e90` calls `0x5394b0`, which copies four triples from in-memory
offsets `0x14/0x20/0x2c/0x38`. Those offsets coincide with the serialized
positions measured in the fixtures. The measurements establish the blob
layout independently of the in-memory copy.

### Shipped-map corroboration

The same offsets fit 1,548 track pieces from five shipped maps. The midpoint
of the four corners in components 0 and 2 is within 0.003 units of the
`+12/+16` pair in every record. The `RT3_HOME` fixture check verifies the
observed blob sizes and counts.

| Shipped map | Version | Records | Bytes per record | Edges shared by three pieces |
| --- | ---: | ---: | ---: | ---: |
| Dutchlantis | 9701 | 50 | 599 | 0 |
| East Coast, USA | 9701 | 555 | 599 | 2 |
| Eastern Canada | 9701 | 36 | 599 | 0 |
| Rhodes Unfinished | 9701 | 75 | 600 | 1 |
| Tutorial_2 | 9609 | 832 | 599 | 2 |

A shared edge has two identical three-component endpoints, in either order.
Edges shared by three pieces require further evidence to determine original
junction routing. The map results corroborate the geometry seen in the save.

At the time of the footprint check, the reader accepted the five map
fixtures in the table. Five other shipped version-9701 maps include track collections with capacities
of 2,000–6,500, above the reader’s former 1,024-slot limit. See the
[track capacity correction](#track-capacity-correction) for the current bounds.

### Remaining questions

- The corner triples occupy `+20` through `+64`. Their fixture geometry
  establishes the horizontal anchor and shared edges. The exact axis
  semantics, any separate orientation field, and the purpose of the
  `-131072` sentinel observed at `+68` remain open.
- The original junction routing, station positions, and station-to-path
  links remain open.

The engine's declared graph uses the values at `+12/+16/+20`. The first
two form the anchor and the third is the first corner's first component.
The footprint check lives in the rail test module.

### Reproduce the correction

Set `RT3_HOME` to the original installation and run this from the checkout.

```sh
export RT3_TRACK_SAVE=review-tmp/saves/b1.gms
cargo test -p rt3-kit rail::tests -- --nocapture
objdump -d --no-show-raw-insn --start-address=0x493be0 --stop-address=0x493ce0 "$RT3_HOME/RT3.exe"
objdump -d --no-show-raw-insn --start-address=0x489e90 --stop-address=0x489f33 "$RT3_HOME/RT3.exe"
objdump -d --no-show-raw-insn --start-address=0x5394b0 --stop-address=0x539521 "$RT3_HOME/RT3.exe"
```

The save and shipped-map checks require `RT3_TRACK_SAVE` and `RT3_HOME`,
respectively.

— Implementer (zai-coding-plan/glm-5.3), with shipped-map verification by Codex

## Track capacity correction

Correction dated 2026-11-30. The track reader accepts up to **6,500 slots**
and **112,280 trailer bytes**, the largest values measured in the shipped
maps. War Effort reaches both limits. The trailer search includes the
four-byte ending tag beyond the trailer payload. Other sparse collections
use the 1,024-slot limit and 64 KiB search window.

The five previously rejected collections now parse to the measured end
and trailer tags.

| Shipped map | Capacity | Active records | Trailer bytes |
| --- | ---: | ---: | ---: |
| Japan Trembles | 2,000 | 1,533 | 37,575 |
| Poland | 2,000 | 1,666 | 9,648 |
| Southern Pacific | 2,500 | 2,055 | 13,910 |
| Greenland Growing | 6,000 | 5,626 | 49,331 |
| War Effort | 6,500 | 6,269 | 112,280 |

With `RT3_HOME` set, run `cargo test -p rt3-kit rail::tests`. The fixture
test checks every row of the table. The synthetic regression accepts a
collection at both limits and rejects either limit exceeded by one.
The existing sparse-reader test covers the default slot limit.

— Implementer (zai-coding-plan/glm-5.3), with bounded-reader refinement by Codex

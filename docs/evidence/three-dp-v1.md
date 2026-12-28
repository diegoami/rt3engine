# `.3dp` model format (v1)

Claim level: **parse** (read side), by corpus analysis. Established
2026-12-16, milestone 10 claim C3, issue
[#280](https://github.com/diegoami/rt3engine/issues/280). Implemented in
`rt3_kit::three_dp` (`crates/rt3-kit/src/three_dp.rs`); aggregate evidence in
[three-dp-corpus-v1.json](three-dp-corpus-v1.json).

## Where the models are

Three archives of `Data/3D` hold `.3dp` entries:

| Archive | `.3dp` entries | Models | Other | Meshes | Vertices | Faces | Lights (kind 1 + 2) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `rt3_3DPF.PK4` | 2,834 | 2,808 | 26 | 4,240 | 277,895 | 240,434 | 620 (354 + 266) |
| `rt3_3DPW.PK4` | 401 | 401 | 0 | 782 | 22,574 | 16,517 | 10 (9 + 1) |
| `rt3_Expansion.PK4` | 224 | 224 | 0 | 278 | 12,142 | 11,630 | 27 (12 + 15) |
| **Total** | **3,459** | **3,433** | **26** | **5,300** | **312,611** | **268,581** | **657 (375 + 282)** |

(`rt3_Expansion.PK4` holds 64 more entries, all textures.) The 26 entries
that are not models are all named `*_anim.3dp`, all in `rt3_3DPF.PK4`, and
open with `be ba 00 00`: another container, for animation, which this
release does not read.

The models' textures are DXT3 files in `rt3_DDSF.PK4` (1,464),
`rt3_DDSW.PK4` (295) and `rt3_Expansion.PK4` (64), every one of the shipped
form that [ui-assets-v1.md](ui-assets-v1.md) reads: a 128-byte header, one
image, no mip levels.

## Layout

```text
header (28 bytes):   "3DPF"  u16 version = 4  u16 word = 1  "3DMD"  u32 chunk_count
                     f32 origin[3]
chunks:              chunk_count × (1 to 9), the last ending at the entry's last byte:

  INST (a mesh):     "INST"  u32 vertices  u32 faces              12 + 12 V + 76 F bytes
                       vertices × f32 position[3]
                       faces × 76 bytes:
                         u32 corner[3]        indices into the positions, each below `vertices`
                         f32 normal[3][3]     one a corner
                         f32 uv[3][2]         one a corner
                         u32 last word

  LGHT (a light):    "LGHT"  u32 kind (1 or 2)  u32 = 0
                     f32 values[6]  f32 position[3]               kind 1: 48 bytes
                     f32 trailing[3]                            kind 2: 60 bytes
```

## Method

No disassembly and no oracle session: every line above is read from the
shipped bytes and checked over the whole corpus.

1. **The header.** The smallest entries (52, 76 and 88 bytes) account for
   it exactly: 28 bytes, then chunks that end at the entry's last byte.
   `version` is 4 and `word` is 1 in all 3,433 models.
2. **The size of a mesh.** Over the 1,557 entries that hold one mesh, a
   law `12 + a·V + b·F + c` was searched for `a`, `b` and `c` up to 96:
   exactly one holds for every entry, `(12, 76, 0)`.
3. **Inside a face.** The three `u32` come first: in all 268,581 faces each
   is below the mesh's vertex count. The next 36 bytes, read as three
   `f32 × 3`, have length 0 or 1 — the greatest over the corpus is 1.00009 —
   so they are the normals, which fixes the order. The next 24 bytes, read
   as three `f32 × 2`, run from −5.10 to 23.93 and from −7.92 to 42.42: they
   are not unit vectors and not limited to 0 to 1, and are read as the
   texture coordinates. Four bytes remain, one `u32`.
4. **A light.** An entry with one light comes in two lengths, 76 and 88
   bytes, and its first word tells which: 1 gives 48 bytes of chunk, 2
   gives 60. The second word is 0 in all 657.
5. **The walk.** Reading every entry chunk by chunk with these layouts ends
   at the entry's last byte for all 3,433 models; no other chunk tag occurs
   at a chunk's start.

## What the corpus says

- **Lights are alone.** No entry holds a light and anything else, and every
  light's `position` equals its entry's `origin`.
- **563 models are points only:** every mesh is one vertex and no face. The
  `*_LengthPoint.3dp` and `*_TrackPoint.3dp` entries hold two such chunks.
- **Several meshes in one entry** (1,219 models, 2 to 9 chunks) are read as
  levels of detail of one shape, which the files do not establish:
  - In 1,204 of them no mesh holds more vertices than the one before; the
    other 15 are listed in the artifact (`vertex_count_rises_in`).
  - Of the 2,218 meshes after a first one, 1,509 lie in a box that moves
    from the first mesh's box by more than 1 % of its longest side, 993 by
    more than 5 % and 294 by more than 25 %.
- **A face's last word** is a small whole number, 0 to 81 over the corpus.
  `PlanetL_body` uses 0 to 5, `boxA_body` 0, 1, 2, 3 and 5,
  `ClpbrdStationSml_body` 0 and 2 to 5, and each bogie only 0.
- **Names.** Models are named by family and part: `PlanetL` has
  `PlanetL_body.3dp`, `PlanetL_bogie1.3dp` to `_bogie4.3dp`, a light, a
  smoke emitter and two points. Station families are
  `<Style>Station<Lrg|Med|Sml>`.
- **Textures are named by family and level**: `<Family>_A.dds` is the
  largest image and each later letter a quarter of it (half a side), one
  image a file. `PlanetL_A` to `_G` run from 1024 × 1024 to 16 × 16,
  `boxA_A` to `_F` from 512 × 512. Other texture families are named by
  architectural style instead — `ClpbrdStations_A` to `_G`,
  `ClpbrdHouses_A` to `_G`, and likewise for Kyoto, Persian, Tudor and
  Victorian (`SoWestStation`, `SoWestHouses`) — so a station's texture is
  not named after its model.

### The models milestone 10 draws

First mesh of each; the box is in thousandths of the model's own units.

| Entry | Vertices / faces | x | y | z |
| --- | ---: | --- | --- | --- |
| `PlanetL_body.3dp` | 375 / 406 | −4.250 to 4.250 | −9.594 to 8.380 | 1.183 to 17.605 |
| `PlanetL_bogie1.3dp`, `_bogie2` | 16 / 8 | −3.241 to −2.921, 2.921 to 3.241 | −6.953 to −1.478 | −0.821 to 4.654 |
| `PlanetL_bogie3.3dp`, `_bogie4` | 16 / 8 | −3.241 to −2.921, 2.921 to 3.241 | −2.315 to 6.610 | −1.295 to 7.630 |
| `boxA_body.3dp` | 50 / 46 | −4.688 to 4.688 | −6.339 to 8.053 | 1.686 to 11.086 |
| `ClpbrdStationSml_body.3dp` | 128 / 108 | −31.577 to 31.475 | −25.771 to 25.778 | 0 to 39.691 |

Each body holds five meshes whose vertex counts fall — 375, 184, 112, 67
and 35 for `PlanetL_body`. A bogie is a thin plate a third of a unit across:
`bogie1` and `bogie2` are mirror images either side of the centre line, as
are `bogie3` and `bogie4`, a larger set.

## Checks

```sh
cargo test -p rt3-kit --lib three_dp     # 8 on synthetic bytes; the 9th needs RT3_HOME
make evidence-check                      # includes three-dp-corpus-v1.json
```

`every_shipped_model_entry_reads_to_its_last_byte` offers every `.3dp`
entry of the three archives to `three_dp::Survey` and compares the whole
survey with one literal: the counts above, the 15 entries whose vertex count
rises, the light and point rules, the normal lengths, the coordinate ranges
and the last word's range, and the five meshes of the named models. In
`dds`, `the_shipped_textures_are_dxt3_without_mip_levels` reads the
`Data/3D` texture archives too: 1,823 files of the shipped form.

**Made to fail first.** With a face read as 72 bytes instead of 76, six of
the nine tests fail, that one among them.

## Open

- **A face's last word.** Assumed to name a material; nothing in an entry
  says what it indexes. A locomotive body has six values and one texture.
- **Levels of detail.** That the meshes of one entry are levels of one shape
  is a reading (above), not something the files establish.
- **Units and axes.** Positions are in the model's own units with `z` up
  (a station spans `z` 0 to 39.691, a locomotive body 1.183 to 17.605) and
  `y` along it. A model unit is a world unit to within about a tenth in the
  middle, measured over 182 building types since this was first written:
  [m10-assets-v1.md](m10-assets-v1.md). The original's reader makes every
  vertex relative to the header's `origin` and swaps `y` and `z` on load, so
  that in memory `y` is up ([rt3-exe-assets-v1.md](rt3-exe-assets-v1.md)).
- **Which texture a model uses, and how its parts are named**, is written in
  no archive: the 18 archives hold entries of six extensions only — `dds`,
  `3dp`, `imb`, `tga`, `wav` and `win` (`rt3ctl pk4 list --archive <file>`
  lists an archive's entries). It is read from the executable since
  2026-12-17: a vehicle type's parts are named from its `.car` record's
  `id` and the texture's family chosen from its `short` and `id`; a
  building type's from its `.bty` record
  ([rt3-exe-assets-v1.md](rt3-exe-assets-v1.md)).
- **A light's six values and trailing three** and the header's `word`
  (always 1) are read and not understood; the `origin` is where a part is
  placed and what it turns about (every body model's is 0).
- **Texture coordinates** run far outside 0 to 1, so textures tile. The
  vertical coordinate runs down the image, as stored, as it does for the
  original's renderer: a wheel quad's coordinates land on the wheel
  ([m10-assets-v1.md](m10-assets-v1.md)).
- **The `*_anim.3dp` container** says how the parts of a building move. It is read since
  2026-12-28 ([gpu3d-v1.md](gpu3d-v1.md#what-moves-on-buildings)).

## Reproduce

```sh
export RT3_HOME="/mnt/c/Program Files/GOG Galaxy/Games/Railroad Tycoon 3"
make evidence-check                 # includes three-dp-corpus-v1.json
cargo test -p rt3-kit --lib three_dp
cargo run -q -p rt3ctl -- models corpus --path "$RT3_HOME"
cargo run -q -p rt3ctl -- pk4 list --archive "$RT3_HOME/Data/3D/rt3_DDSF.PK4" | grep PlanetL
```

— Implementer (zai-coding-plan/glm-5.4)

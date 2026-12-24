# Milestone 9 — decompilation and data gaps register

Prepared 2026-12-02 for issue
[#134](https://github.com/diegoami/rt3engine/issues/134), with the interface
design [`m9-client-ui.md`](m9-client-ui.md). This register lists what that
interface needs and the repository does not have, and how to get each item.
**It claims no decode.** Where it reports a measurement made while scoping,
the measurement is labelled **probe**: a throw-away program outside the
repository, written so that the gap's issue can turn it into a reader, a test
and an evidence entry. A probe is not evidence, and none of its numbers may be
cited as a claim until its issue lands them.

Blocking levels refer to milestone 9's claims
([`milestones.md`](milestones.md)):

- **blocks** — the claim cannot be met without it;
- **declared fallback** — the claim can be met with a `declared` label, but the
  label stays visible to the player until the gap closes;
- **none** — not needed for M9, recorded for later milestones.

Effort: **S** about one reviewed change, **M** two to four changes or one
editor/oracle session, **L** a multi-change program. All estimates are
*unverified*.

## Summary

| ID | Gap | Blocks | Effort | Issue |
|---|---|---|---|---|
| G1 | Building heading: front (full 2π) and model origin | C4 and C5 use declared orientation; independent corroboration deferred | M | [#135](https://github.com/diegoami/rt3engine/issues/135) |
| G2 | Station placement: station → building → marker join, side of track (**joined and measured**, #136) | none | S | [#136](https://github.com/diegoami/rt3engine/issues/136) |
| G3 | Per-type footprint extent (`.bty` grid) | C4 and C5 declared fallback (extent) | M | [#137](https://github.com/diegoami/rt3engine/issues/137) |
| G4 | Track piece geometry: axes, grade, curves, `+68` sentinel, junctions | none (C4 draws decoded quads as measured) | M | [#138](https://github.com/diegoami/rt3engine/issues/138) |
| G5 | Track infrastructure: bridges, tunnels, overpasses, double track, track-line DB; depots and signals (status) | none | M | [#139](https://github.com/diegoami/rt3engine/issues/139) |
| G6 | Train and car run state: position, speed, loads, loading settings | none (the session's declared movement drives C4) | M | [#140](https://github.com/diegoami/rt3engine/issues/140) |
| G7 | Station, industry and city economy state for info panels | none (panels show the declared economy) | L | [#141](https://github.com/diegoami/rt3engine/issues/141) |
| G8 | Original track-laying rules: grade, curvature, cost, snapping, station auto-orientation | none (the declared model is the M9 promise) | L | [#142](https://github.com/diegoami/rt3engine/issues/142) |
| G9 | UI asset formats: `.win`, `.imb`, DDS, the 2D building sprites | none (M9 draws its own) | M–L | [#143](https://github.com/diegoami/rt3engine/issues/143) |
| G10 | `RT3.lng` string-ID map for client messages (closed, #144) | none (own strings work) | S | [#144](https://github.com/diegoami/rt3engine/issues/144) |
| G11 | Terrain surface: water, per-cell arrays, trees, ground types | none (C4 shades by height; water by the declared rule) | M | [#145](https://github.com/diegoami/rt3engine/issues/145) |
| G12 | Session digest coverage: the client's orders (AI schedule, PR #150; one horizon, order ticks and the hashed order list; **done**, session version 3) | none (met) | S | [#147](https://github.com/diegoami/rt3engine/issues/147) |

**A session with the original game** (what to run and how to bring it back):
[handover-windows-session.md](handover-windows-session.md).

G2 landed the station–track relation as a test. G1 and G3 remain fidelity work
for a later release. The [milestone plan](milestones.md) records the current
release gate.

## G1 — building heading: front and model origin

- **Needed for:** drawing a building facing the right way (S2)
  and the `CrossesFootprint` refusal as soon as footprints are not symmetric.
- **Current state:**
  - *Decoded:* the stored rotation block of every building marker. In the
    checked corpus (the 2,044 markers of the 18 non-empty shipped
    collections) the X and Z components are zero, so only a heading about Y
    is observed
    ([building markers](evidence/gmp-building-markers-v1.md)). The client
    keeps all three decoded components, and treats a non-zero X or Z as
    unsupported rather than dropping it.
  - *Static, cities only:* the transform convention traced through `RT3.exe`
    for city markers. The second angle turns about Y, and a positive quarter
    turn takes +Z to +X in row-vector form
    ([rotation axis follow-up](evidence/gmp-cities-v1.md#rotation-axis-and-application-order)).
    The trace was not repeated for buildings.
  - *Probe, 2026-12-02:* each station building was joined to its attached
    track piece (G2). Under the traced convention a building's local +X axis
    is `(cos h, −sin h)` in world `(x, z)`, and the piece direction runs from
    the midpoint of corners 0–1 to the midpoint of corners 3–2. Over the
    eight shipped version-9701 maps that have stations, plus the populated
    save, **202 of 205** stations have their local X axis parallel to the
    attached piece within 0.01 rad, modulo π; the other three are 0.011, 0.015
    and 0.107 rad off. The opposite turning sense fits only 2 of 205. 103 of
    the 205 agree modulo 2π, about half, so the probe **does not determine the
    front**. Tutorial_2's 20 stations (a legacy map outside `maps/`) were not
    probed.
  - *Measured, 2026-12-02 (G2, [#136](https://github.com/diegoami/rt3engine/issues/136)):*
    the probe is now a reader-level test over all 225 joined stations,
    Tutorial_2 included, with the three outliers named. In each building's
    frame the track lies on a **fixed side per type**, outliers included:
    local `+Z` for every station and service tower, local `−Z` for every
    maintenance building; off the outliers the distance is near-constant per
    type. A half-turn would reverse that side, so under the assumed
    transform the stored headings make one consistent choice modulo 2π in
    this sample. The visual front and the building transform are still open
    ([station buildings](evidence/rail-v1.md#station-buildings)).
- **Still open:** which way heading 0 *faces* along its axis (the model's front);
  where a model's own origin sits relative to its footprint; whether buildings
  share the city transform path.
- **How to obtain:**
  1. *Headless (S), done (#136):* the probe is a reader-level test over the
     shipped maps and `RT3_TRACK_SAVE`, with the three outliers named.
     Whether their pieces are curved is G4.
  2. *Editor correlation (M), deferred:* the Windows maps supplied station and
     house placements and confirmed the 11.25° rotation step. The captures
     still need front points for both series. Resume from the saved maps and
     use the [editor protocol](evidence/c1-heading-protocol.md) and
     `rt3ctl map heading-fit` to evaluate the visual evidence.
  3. *Static, ruled out:* the four DDS textures of a `2D<Name>` building
     were thought to be per-heading views. They are one picture at four sizes
     (its mip levels), and each `2D<Name>` bag lists one image: the original's
     2D art has no heading variants
     ([ui-assets-v1](evidence/ui-assets-v1.md)). Sprites cannot give the front.
- **Release assumption:** C4 and C5 use the city transform described above
  for buildings and label their orientation `declared`.

## G2 — station placement relative to track

- **Needed for:** drawing stations at their building, highlighting the attached
  piece (S5), and stating "parallel to track" for existing stations.
- **Current state:**
  - *Decoded:* station record → building slot (`+0x04`) and attached track slot
    (`+0x08`), and the reverse link on the track record (`+0x222`)
    ([station database links](evidence/rail-v1.md#station-database-links)).
  - *Decoded and joined, 2026-12-02
    ([#136](https://github.com/diegoami/rt3engine/issues/136)):*
    `rail::station_buildings` joins each station to its building marker and
    its attached piece's measured footprint (`rail::track_footprint`). The
    join is total on the nine shipped maps with stations and the populated
    save (225 stations). The save's joins are station 1 → building 511
    `VictorianStationMed` (Bath) → piece 3, station 2 → 512 (Gloucester) →
    piece 8, and station 3 → 513 `ServiceTower` → piece 23.
  - *Measured:* every building is within 96.43 units of its piece's anchor;
    the track is on a fixed side of the building per type; off three named
    outliers its distance is near-constant per type (for example 57.48–57.53
    units for `VictorianStationMed`)
    ([station buildings](evidence/rail-v1.md#station-buildings)).
- **Still open:** the station record's own coordinate field (bounded at
  `0x4a8` in the name reader); whether the outliers' pieces are curved (G4).
- **How it closed (S):** the join and its tests landed with #136. The
  per-type side and distance are measured, not decoded, until the heading
  convention is traced for buildings (G1).
- **Blocks:** nothing. The join lets the client draw each station at its
  building marker and highlight its attached piece; no client code uses it
  yet. Station orientation stays `declared` until G1 closes (the G1
  fallback in the design, section 2).

## G3 — per-type footprint extent

- **Needed for:** footprint polygons in S2, and the extent of the
  `CrossesFootprint` refusal (C5).
- **In use meanwhile:** a session booted from a save carries, for each
  building, the rectangle of its own `.bty` grid at a **declared scale** of
  92 / 48 world units per sample (`engine::site`; owner's decision,
  2026-12-09, after the bound below contradicted the old square table of
  46 and 92 half units, which remains the fallback;
  [track-orders-v1](evidence/track-orders-v1.md), *The site of a save
  session*), every footprint tagged `declared`. It is a design choice, not a
  measurement, and this gap replaces it.
- **Current state:**
  - *Decoded layout:* every one of the 190 `BuildingTypes/*.bty` files carries
    `dims = (6, 6, 48)` and a blob of `w·h·t·t/2` = 41,472 bytes
    ([typed formats](evidence/typed-formats-v1.md)). The loader
    `0x00414490` allocates four `dim_w·dim_h·0x20` cell planes. Field meaning
    is open.
  - *Probe:* read as 6×6 tiles of 48×48 four-bit samples in file order (the
    four-bit reading is the probe's, not decoded), the
    non-zero samples form a **centred** footprint whose size follows the
    building. A Tudor house and a church each fill a 2×2 block of tiles, a
    small Victorian station a row of four tiles with two more beside it, a
    large one a 4×3 block, and the port spans most of the grid. Across all
    190 types the non-zero values split cleanly: **value 4 occurs in exactly
    20 types, every one of them track-attached** (the station families,
    `ServiceTower`, `Maintenance`), and in those it forms a straight band
    along the long axis; values 2 and 3 occur only in `Port`; 161 types use
    value 1 alone; 8 types (rulers, smoke) are empty. Hypothesis: an
    occupancy mask, with value 4 marking the track lane a station sits on.
  - *Measured, 2026-12-02 ([#137](https://github.com/diegoami/rt3engine/issues/137)):*
    `BuildingType::grid` exposes the samples, **high nibble first**, the
    order under which the grids are spatially coherent (the probe's
    low-first reading was wrong). Tests pin the value sets and the 20
    track-attached types. In each, the 4s form one lane along the columns.
    So, under the assumed heading convention, columns follow local X
    (direction open). Taking the grid's centre as the marker's origin, rows
    follow local −Z, by the side on which the joined saves put each type's
    track (14 types compared; G2)
    ([footprint grid](evidence/typed-formats-v1.md#building-footprint-grid)).
- **Bound, 2026-12-08:** the shipped placements allow at most about 1.8 to
  2.3 world units per sample, and contradict the declared extents:
  94 pairs of shipped houses stand closer than the 92 units a declared house
  is wide, and 16 pairs of works closer than the 184 of a declared works ([building-extent-bound](evidence/building-extent-bound-v1.md)).
- **Ghidra, 2026-12-13 ([bty-loader-v1](evidence/bty-loader-v1.md)):** the
  loader reduces the grid to four bit planes (values 1–4) of 3 × 3-sample
  cells, 16 × 16 per tile, and the placement check reads them from the
  **grid's centre**, four cells to a fine cell and four fine cells to a tile.
  A second pass over the callers confirmed both links (the placement grid is
  four fine cells per terrain cell, and the callers' position is in terrain
  cells), so for the placement check a tile is one terrain cell and a sample
  is 92 / 48 units, the declared scale; only the saved markers' unit
  conversion into that path is unread.
- **Still open:** the size of a sample in world units (read from the binary
  only up to those inferences). A per-type fit of
  track distance against the lane's row gives about 2.19 units per sample
  with residuals up to 17.9 units, so no single affine map fits and no
  scale is claimed. Also open: where the model's origin sits in the grid,
  the direction of local X along the columns, the meaning of each value
  and the four planes (four rotations?).
- **How to obtain (M):**
  1. Static RE of the loader's consumers, in particular the placement-validity
     path behind the original's refusal strings (`RT3.lng` 190, 191, 2905,
     2906). Two load-progress strings name per-cell blocking data (400,
     415), and a placement refusal says an object occupies the position
     (741). Together they suggest a per-cell blocking map built from these
     masks, and finding its builder is the entry point.
  2. Corroborate against the corpus: with the extent hypothesis applied at
     each marker's heading, no two shipped buildings may overlap (an owner
     rule; the original refuses with 190). For stations, the value-4 band
     lies along the attached piece and on its side (G2; measured for the
     axis and the relative side, under the grid-centre origin assumption;
     the spatial alignment and the scale, which this check needs, stay
     open).
- **Blocks:** nothing outright. Extent is labelled `declared` separately from
  orientation (proposal 2 in the design doc).

## G4 — track piece geometry

- **Needed for:** drawing save track faithfully (S2), grade colours on existing
  track, junction display.
- **Current state:** the four corner triples starting at `+20`, `+32`, `+44`
  and `+56` (spanning `+20…+64`) and the anchor at
  `+12/+16` are measured and shared edges matched
  ([footprint correction](evidence/rail-v1.md#measured-track-footprint-correction)).
  In the populated save the corner pairs differ in the middle component (for
  example 95.86 against 88.43 on one piece), which is consistent with that
  component being elevation, so a piece stores its own grade. Not verified.
  Ghidra, 2026-12-13 ([track-piece-accessors](evidence/track-piece-accessors-v1.md)):
  the original's own accessors read the middle component as elevation and the
  other two as the horizontal plane, pair the corners as T1–T2 and T3–T4 end
  edges, divide positions by 92 to get terrain cells, derive the heading from
  T1 and T4, and compute the grade as the rise between the mean edge
  elevations over the distance of the edge midpoints, which is what the corpus
  check measures.
- **Still open:** the `-131072` sentinel at `+68`, whether a curve is a chain
  of straight quads or a curved piece, junction routing where three pieces
  share an edge.
- **How to obtain (M):** an editor or oracle session laying one straight run,
  one curve and one junction on flat and on sloped ground, with a save after
  each, followed by a save diff (the method of `controlled-save-diff-v1.md`).
  Then static RE of the users of `0x5394b0`, the in-memory corner copy.
- **Blocks:** none. C4 draws decoded quads as measured. Player track is
  declared anyway.

## G5 — track infrastructure

- **Needed for:** drawing bridges, tunnels and overpasses distinctly, and
  double track; later milestones' building tools.
- **Current state:** the track trailer holds 3D model names (`…CapST.3dp`,
  bridges, tunnels), not coordinates ([rail evidence](evidence/rail-v1.md)).
  `gpdTrackLineDB` (`0x32d3`) is framed (inner tag `0x396d`, fixed 36-byte
  records, [rail infrastructure sections](evidence/gmc-save-v1.md#rail-infrastructure-sections-structural))
  but its meaning is open; [#62](https://github.com/diegoami/rt3engine/issues/62)
  keeps the investigation history. The original has
  single and double track, three bridge types, tunnels and overpasses
  (`RT3.lng` 2054/2055, 3838–3840, 2047–2050).
- **Signals, status open.** The installed string table has no entry
  containing "signal" or "semaphore". That search result **suggests**, and
  does not establish, that the original has no player-placed signals; a
  feature can exist without a string of its own.
- **Depots, status open.** The word occurs only in a one-word label
  (`RT3.lng` 580, context unknown) and in the display name of an industry,
  string 3319, which corresponds to the building type key `MilitaryDepot`. Train servicing in the shipped
  data is done by the track-attached `ServiceTower` and `Maintenance`
  buildings (G2, G3). Whether a separate depot object exists is not known.
- **How to obtain (M):** an editor session per kind, saved and diffed; link the
  trailer model names to pieces. For signals and depots: read the manual's
  track and station chapters, and find where string 580 is referenced in
  `RT3.exe` (its users name the window that shows it); record either a found
  object or a reasoned absence.
- **Blocks:** none. M9's fixture has no bridge or tunnel.

## G6 — train and car run state

- **Needed for:** S6 (train panel) showing the saved, rather than declared,
  position, speed and loads.
- **Current state:** decoded consists (car chains, type keys), routes and the
  current destination index ([saved consists](evidence/rail-v1.md#saved-consists),
  [train destinations](evidence/rail-v1.md#train-destinations),
  [resolved train destinations](evidence/rail-v1.md#resolved-train-destinations)).
  Movement is the declared model. The train's `+0xcc` current speed feeds
  the original mph display. On the controlled Bath–Gloucester run, the
  train's `+0xc4/+0xc0` pair retained the Bath anchor. Its lead car's
  `+0x362/+0x366` fields followed the centreline and supplied a fraction
  along one straight piece. See [the capture](evidence/train-position-capture-v1.md)
  and [the train record](evidence/train-record-fields-v1.md). New
  `--saved-position` boots use the lead-car coordinates with an anchor fallback.
  Existing checkpoints keep the original anchor calculation
  ([save-entry](evidence/save-entry-v1.md)). Per-car loads, loading settings,
  the train name and position interpretation at curves and junctions are open.
- **How to obtain (M):** trace the relevant original car and train
  readers and corroborate them with controlled captures.
- **Blocks:** none. C4 draws the session's trains, mapped onto the saved
  pieces' world geometry (design section 2, item 7;
  [#149](https://github.com/diegoami/rt3engine/issues/149)).

## G7 — station, industry and city economy state

- **Needed for:** S5, S7 and S8 showing original cargo waiting, demand,
  production and population, rather than the declared economy.
- **Current state:** the station trailer groups are framed and their payloads
  open ([station trailer framing](evidence/rail-v1.md#station-trailer-framing));
  `.bca` behaviour subrecords are partly mapped
  ([typed formats](evidence/typed-formats-v1.md)); city population and
  industries are open
  ([cities evidence](evidence/gmp-cities-v1.md#open-in-the-original-city-collection-record)).
- **How to obtain (L):** save diffs across a month boundary at a station with
  traffic; static RE of the station trailer reader `0x47d8e0` consumers.
- **Blocks:** none. Panels label economy values `declared`.

## G8 — original track-laying rules

- **Needed for:** replacing the declared laying model (section 4 of the design)
  with the original's: grade limits and colour thresholds, minimum curvature,
  costs, snapping, and the auto-orientation of stations to track (`RT3.lng`
  2207).
- **Current state:** the track tool's own controls are listed by `tracklay.win`
  ([ui-assets-v1](evidence/ui-assets-v1.md)): undo, electrify, single or double
  track, bulldoze, toggles for electric track, overpass usage, tunnel and
  bridge frequency, and a bridge material choice. The features are known to
  exist from the string table (the bulldozer works since #425, [taking-down-v1](evidence/taking-down-v1.md), and
  double track, tunnels, overpasses and the choice of bridge since #427, [building-structures-v1](evidence/building-structures-v1.md));
  no rule is recovered. M9 promises the declared model. The original's own
  track contradicts the declared 5 % grade (it follows slopes steeper than
  that) and not the 45° turn:
  [track-limits-corpus-v1.md](evidence/track-limits-corpus-v1.md). The track tool's own messages
  (`FUN_0049b180`) refuse for water, rights, blocked, off-map and overpass
  cases, with no message for grade or curvature, so the 5 % refusal looks
  invented: [track-refusals-v1.md](evidence/track-refusals-v1.md); dropping it
  is an owner decision. **2026-12-16:** milestone 10's plan applies the
  recommended default of that decision — the 5 % refusal is removed and the
  grade stays shown and banded
  ([milestones.md](milestones.md), M10 C6), because the chosen scenario has
  no route under it. **2026-12-17, done:** `TooSteep` is gone; the
  player-visible consequence is that steep track can be built, trains do not
  slow on a grade and track costs nothing, all still gap G8
  ([m10-grade-v1.md](evidence/m10-grade-v1.md)).
- **How to obtain (L):** static RE of the track-lay tool (the `tracklay.win`
  handler and its refusal sites, `RT3.lng` 736, 737, 746–748, 2904, 2905),
  checked by oracle sessions.
- **Blocks:** none for M9.

## G9 — UI asset formats

- **Needed for:** a faithful original look in a later 2D or isometric view.
  (It was thought to help G1 through sprite variants; it does not, below.)
- **Current state ([ui-assets-v1](evidence/ui-assets-v1.md), 2026-12-14):**
  - `.imb` is a plain-text image-bag format and is decoded
    (`rt3_kit::imb`, all 608 shipped bags parse).
  - The 2,010 DDS are all DXT3 with no mip maps in the file, and are decoded
    (`rt3_kit::dds`). The `_A…_F` files of a texture are **its mip levels**
    (full size, then halves), not headings: **corrects** the earlier
    hypothesis that a 2D building's four textures are per-heading views.
  - Each of the 111 `2D<Name>` bags lists one image: **the original's 2D
    building art has a single view**, so sprites cannot corroborate heading
    (G1).
  - `.win` is binary and its container is decoded from the window loader
    (`rt3_kit::win`: all 46 files parse exactly; 1,891 widgets in nine kinds,
    each with a control id, a rectangle as fractions of its window, a tooltip
    blob and the name of its `.imb` bag, all of which resolve). The
    kind-specific fields are open.
- **Decision for M9:** draw our own schematic glyphs (decision 0005). Original
  images never enter Git.
- **How to obtain what is left (M):** static RE of the nine widget
  constructors for the `.win` kind fields; the `ImageWHWithRef` reference point and the scaled
  coordinate space from the draw code.
- **Blocks:** none.

## G10 — `RT3.lng` string-ID map

- **Needed for:** the message table (design section 6): which refusal or label
  uses which original string ID.
- **Current state:** the file parses (`rt3_kit::typed::LanguageFile`, 3,868
  strings, [typed formats](evidence/typed-formats-v1.md)). No ID-to-meaning
  map exists. The design doc cites candidate IDs (335, 423, 737, 1783,
  1803/1804, 2044, 2207/2208, 2857, 3451).
- **How to obtain (S):** a committed table of `reason → string ID`, holding IDs
  only, with an install-backed test that every ID exists and has the
  placeholder count (`%1`, `%2`, …) the client supplies. Existence alone would
  miss an ID whose arguments the client cannot fill. Not RE in
  the strict sense; labelled `re` because it reads original data.
- **Blocks:** none. Own strings are the fallback.
- **Closed (#144):** `client_core::messages::TABLE` maps each engine refusal,
  the client's `NoCompany` and the labels the design cites to an `RT3.lng`
  string id or to the client's own English
  ([client-core evidence](evidence/client-core-v1.md#the-message-table-144)).
  The install-backed test checks that every id exists with the placeholder
  count the table expects. The host's message area still shows the `Debug`
  form of a reason until it reads the table.

## G11 — terrain surface

- **Needed for:** S2's ground (water, trees, ground types), and `InWater`
  done by the original's rule rather than the declared height-zero rule.
- **Current state:** heightfield decoded; water drawn by the declared rule
  (height 0 or NaN, using the oracle's colour); four per-cell byte arrays and
  per-tile 53-value records walked with their meaning open
  ([terrain evidence](evidence/gmp-terrain-v1.md#open)); `TreeTypes` typed
  (268 rows) but tree placement on the map not located.
  Ghidra, 2026-12-14 ([terrain-cell-state](evidence/terrain-cell-state-v1.md)):
  the four per-cell arrays are layer intensities (0 to 255, 255 untouched),
  and the original's water test is a lookup in a three-byte-per-cell state
  word (shore class in the low three bits, plus a flag), not a height test;
  the word is stored in the map after the heights (`rt3_kit::cellstate`), and
  against it the declared height-zero rule agrees on 90.5 % of cells (it misses
  rivers and counts sea-level land as water); replacing it is an owner
  decision.
- **How to obtain (M):** editor correlation in the manner of the region
  experiment ([cities evidence](evidence/gmp-cities-v1.md#editor-region-label-and-industry-weight)):
  paint one terrain type, add and remove trees (`ChangeTrees`), raise water,
  save after each step and diff.
- **Blocks:** none.

## G12 — resume state outside the session digest

- **Needed for:** C3's bit-for-bit resume and the client's resume toast.
- **How it closed (S):** the session digest, `Session::state_line`, now
  covers every field resume needs, and the evidence is in
  [session-digest-v1.md](evidence/session-digest-v1.md) (field by field,
  session version 3):
  - the AI trip schedule (`player_next_start`, `competitor_next_start`;
    PR #150; `session_digest_covers_the_ai_schedule`);
  - the one horizon in months, and every applied session order with its
    `at_tick`: `SetHorizon`, and since C5 the client's `BuildTrackPath`,
    `AssignSchedule`, `RemoveLastBuild` and `BuyTrain`, so the paths, the
    consists and the schedules are hashed through the order list. Each order
    has a test that two sessions differing only in that accepted order at one
    tick have different digests, and that a replay whose log drops or alters
    it is refused (`the_digest_covers_the_path_and_replay_revalidates_it`,
    `…_the_schedule_…`, `…_the_undo_…`, `…_the_purchase_…`, and
    `session_digest_covers_the_applied_orders`);
  - C3's perturbation check: after a checkpoint, a change to the economy,
    a company, the AI schedule or a train's movement alone changes the
    digest, and the four digests differ from each other
    (`session_digest_covers_each_part_after_a_checkpoint`);
  - the CLI's joined checkpoint and log carry `at_tick` on disk; resume
    replays each line at its tick and compares every digest, with the writes
    transactional (#112, #161; `rt3ctl sim session`,
    [session-checkpoint-v1.md](evidence/session-checkpoint-v1.md)).
- **Tracking:** [#147](https://github.com/diegoami/rt3engine/issues/147)
  (part 1, the AI counters, is PR #150), labelled `re` as #134 requires for
  every gap and `p1` because C3 depended on it; closed with the evidence
  above. It was engine work on our own declared state rather than reverse
  engineering.
- View state (pan, zoom, selection, tool) stays deliberately **outside** the
  digest (design section 5).

## Reproducing the probes

The probes ran against the local installation and the private populated save
on 2026-12-02. Their source and exact method are in the bodies of issues
#135 (G1), #136 (G2) and #137 (G3), so the change that closes each issue starts
from the same measurement. They read original bytes locally and commit none.

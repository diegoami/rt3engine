# Milestones

Owner-approved ladder, 2026-11-21. [Mission](mission.md) ·
[Delivery plan](plan.md) · [Backlog](../BACKLOG.md). Versions attach when a
milestone's scope freezes; no calendar claims. A milestone closes only on its
gate — including owner acceptance where named — plus the release process in
`PRINCIPLES.md` for tagged releases.

| Milestone | Theme | Key tasks | Gate |
| --- | --- | --- | --- |
| 0 | **Bootstrap and environment** | Harness adoption; workspace skeleton (`rt3-kit`, `engine`, `rt3ctl`); `rt3ctl inventory` + evidence v1; planning docs; CI | Gates green; owner accepts structure |
| 1 | **PK4 asset archives** | Ghidra-assisted format RE on `RT3.exe` file IO; Rust reader/list/extract for `Data/{2D,3D,Sound}/*.PK4`; DDS/TGA identification inside packs | Every shipped PK4 listed and entries verifiable; evidence artifact; no assets committed |
| 2 | **Game data tables and text** | Typed model for `.cty/.bty/.bca/.car/.lco` and txt tables; `RT3.lng`; `Configuration/*.cfg` decode | Typed data loads from the real installation; cross-check against the manual |
| 3 | **Maps — prelude and inventory** | `.gmp` prelude decode (version ladder, record, scenario text, aux records); map inventory CLI + evidence. Re-scoped by owner decision 2026-11-23 (was terrain+render) | Landed: PR #10, merge 942aab5 |
| 3b | **Terrain decode and render** | `.gmp` terrain encoding (quadtree/LOD class) via static RE + Wine-oracle dynamic calibration; objects/cities; 2D render | Every shipped v9701 map renders with recognizable geography |
| 4 | **Save-game decode** | Wine oracle produces saves at known dates; save-diff structure walk; read-only loader; section inventory | Save set loads; field provenance documented |
| 5 | **Headless economy kernel** | Fixed-tick loop; cargo supply/demand/prices on loaded maps; seeded determinism; month-by-month dumps; oracle comparisons where measurable | Deterministic multi-year run on ≥2 maps; divergence documented |
| 6 | **Trains, track and commands** | Track graph; movement/physics; consists and schedules; headless player commands with order log and checkpoints; AI competitor v0 | Scripted company reaches cash flow; replay exact |
| 7 | **Observer** | Browser observer over live headless runs: map, trains, economy panels; run controls | Owner watches a full campaign run |
| 8 | **Original-save entry** | Boot a bounded original `.sav` into the native sim; capability/gaps report | Bounded save continues; differences visible and documented |
| 9 | **Playable client, first slice** | Route decided: 2D first, native Windows, 3D later (decision 0005); declared building orientation; client core; interactive track laying and trains on an original map; checkpoint save/resume | Owner plays and saves/resumes on the native Windows client |
| 10 | **Campaign breadth** | Stations/buildings; industry upgrades; stock market; competitor depth; campaign objectives | One shipped scenario playable end-to-end |
| 11 | **MCP stage 1 — headless read-only** | `rt3ctl mcp`: installation/map/save inspection, headless campaign runs, observer queries; bounded roots; read-only filesystem; byte-identical to CLI | An external assistant inspects and runs a campaign via MCP |
| 12 | **MCP stages 2–3** | Client-attached advisory (filtered view, pending decisions); headless experimental agent play (validated, recorded orders) | Advisory survives reconnect; agent runs replay without the agent |
| 13 | **Original save write** | Export `.sav` from native state | Original (oracle) loads/re-saves our output; differential evidence retained |
| 14 | **Enhanced playing package** | Opt-in QoL: overlays (cargo flow, profitability), schedule aids, presentation/settings, recording/annotations | Owner acceptance; faithful defaults preserved |
| 15+ | **Authoring and beyond** | Map/scenario inspection → lint/dry-run → editing; AI plugins/tournaments; original-fidelity program | scoped per package when opened |

## Milestone 5 — headless economy kernel (scope fixed 2026-11-25)

**Promise:** a headless economy kernel over loaded original maps — a fixed-tick,
seeded simulation of cities, placed buildings and cargo supply, demand and
prices under a declared industry model, with monthly dumps, deterministic
replay, and divergence from measurable original state documented.

Claims, each naming the check that proves it:

- **C1 — Map-grounded world.** The kernel loads two shipped maps with their
  city records, placed building records, the typed cargo catalogue and the
  coarse terrain heightfield, reporting counts identical to the structural
  parsers. Check: `cargo test -p engine` with `RT3_HOME` on `British Isles.gmp`
  and `California Island.gmp`, asserting the loaded city and building record
  counts against `rt3-kit`'s collections, the 41-type cargo catalogue against
  `typed-tables-v1.json` (including a named type such as `Alcohol`), and the
  terrain dimensions and height range against `terrain-scan-v1.json`. Building
  and city *semantics* (industry types, production, demand links) are not
  claimed here; only parser-proven structural records.
- **C2 — Fixed-tick supply, demand and prices.** One simulated month is a
  declared tick count; each tick applies documented production, consumption and
  price rules, with the stock accounting identity and documented bounds
  asserted. Check: engine unit tests on a committed synthetic scenario for the
  identity, bounds and a golden monthly dump hash, plus the rule table in
  `docs/evidence/economy-v1.md`.
- **C3 — Seeded determinism.** The same map, seed, configuration and tick count
  produce byte-identical monthly dumps, and a different seed changes them.
  Check: the engine golden-hash replay test asserts both the identical-dump and
  changed-seed cases; `rt3ctl sim run` twice on a shipped map with the same
  inputs is compared by SHA-256, and a changed seed changes the digest.
- **C4 — Multi-year runs on two maps.** `rt3ctl sim run` completes at least one
  in-game decade on two shipped maps, emitting one JSON line per month and an
  explicit stop reason. Check: install-backed integration runs of a decade on
  both maps, each run repeated and the two dumps compared byte-for-byte, with
  the dump schema validated and the stop reason asserted.
- **C5 — Measurable divergence documented.** The kernel's British Isles start
  state is compared with the controlled original save at January 1829 (city
  collection, placed building collection, cargo catalogue); every difference,
  and every economy rule without original-constant provenance, is listed in
  `docs/evidence/economy-v1.md`. Check: `rt3ctl sim compare` reproduces the
  comparison, and the evidence doc enumerates each divergence with its cause.

**Not in this release:** track, trains, consists and schedules (milestone 6);
player or AI company operations, company finance beyond a starting balance and
maintenance; observer (milestone 7); original-save entry (milestone 8); client
(milestone 9); buildable stations and buildings, industry upgrades, stock
market, bonds, competitor depth and campaign objectives (milestone 10); MCP
surfaces (milestones 11–12); original save writing (milestone 13); bit-exact
original fidelity; original economy constants that reverse engineering has not
recovered.

**Gate:** C1–C5 met on the candidate, including the deterministic multi-year
run on two maps and the documented divergence.

## Milestone 6 — trains, track and commands (scope fixed 2026-11-27; opened by the owner 2026-11-27)

**Promise:** a headless rail layer over loaded original maps — the decoded
track and consist structures feed a declared planar track graph; a consist
moves on fixed ticks under a documented movement model; stations, consists and
schedules are executed; headless player commands carry an order log and
checkpoints; a scripted company reaches positive cash flow while a declared
AI competitor v0 operates on the same scenario; replay is byte-identical and
every declared rule and divergence is documented.

Claims, each naming the check that proves it:

- **C1 — Track graph decoder.** Over the five rail readers landed as prior
  baseline (PR #63, not claimed here), decode the track piece-origin field and
  build a planar graph with a declared connectivity rule: split where the
  origin step exceeds 100 units, then join run ends within one piece length.
  The claim is the graph decoder and its measured origin field; it does **not**
  claim a station-to-path link, and matching the path ends to station records
  remains open in #62. Check: graph tests on `RT3_TRACK_SAVE` and a committed
  synthetic graph, with the measured origins and the declared rule in
  `docs/evidence/rail-v1.md`. Connectivity is a declared model, not a
  recovered game semantic; the piece orientation/endpoint fields remain open.
- **C2 — Consist movement on the graph.** A consist moves along the graph at a
  documented speed and acceleration model on fixed ticks, with positions
  bounded by the path and a golden state hash. The same inputs replay
  byte-identically, and a different seed changes the state only where the
  model declares randomness. Check: engine tests on a committed synthetic
  graph and a private-fixture run that emits one state line per tick.
- **C3 — Stations, consists and schedules.** A consist is assembled from the
  typed engine and car catalogue, a schedule is built between two station-DB
  records, and the run stops at each station in order. Check: engine tests on
  the synthetic graph for stop order and a golden schedule dump, plus the
  fixture run from C2.
- **C4 — Headless commands, order log and checkpoints.** `rt3ctl sim` gains
  commands to build a declared track between two station records, buy a train
  and assign a schedule. Every command is recorded in an order log with
  checkpoints, and replaying the log reproduces a byte-identical state. Check:
  CLI integration tests for the command path, the order log and checkpoint
  resume, and a replay comparison by SHA-256.
- **C5 — Scripted company cash flow.** On the private fixture's decoded track
  (not a claimed station link), a scripted company runs the installation
  catalogue's `PlanetL` consist (the first four typed car records) under the
  declared economy, earns revenue and pays operating costs, and reaches
  positive cash flow within a bounded run. The revenue and cost rules and
  every divergence from measurable original state are listed in
  `docs/evidence/rail-economy-v1.md`. Check: an install-backed scripted run
  whose `rt3ctl` output names the consist, plus the cash figures and the
  evidence table. Corrected 2026-11-28: the earlier wording said the fixture's
  Planet 2-2-0 consist; the fixture's car-to-type assignment is not decoded,
  so the run uses the declared catalogue consist.
- **C6 — AI competitor v0.** One declared competitor company operates in the
  C5 scenario under a fixed scripted policy (the declared v0 rule), with
  deterministic behavior and no recovered original AI. Check: the joint C5
  run with the competitor active, a replay hash, and the declared policy and
  its divergences in `docs/evidence/rail-economy-v1.md`.

**Not in this release:** original track geometry and physics constants,
original train performance or schedule data, AI competitor behavior beyond the
declared v0 policy, signalling, company finance beyond the scripted model,
buildable stations or industry changes, the observer (milestone 7),
original-save entry (milestone 8), the client (milestone 9), MCP surfaces
(milestones 11–12), original save writing (milestone 13), campaign breadth,
bit-exact original fidelity, and any original constant reverse engineering has
not recovered.

**Gate:** C1–C6 met on the candidate, including the scripted company's positive
cash flow in the joint run with the AI competitor v0 active, and byte-identical
command-log replay.

## Milestone 7 — observer (scope fixed 2026-11-28; opened by the owner 2026-11-28)

**Promise:** a local browser observer over a live headless session — one joined
fixed-tick state advances the declared economy and the rail company; the
observer serves the map, train and economy state over loopback, with documented
run controls; a scripted control sequence replays to the same state hashes; the
owner watches the bounded campaign run and the session is recorded.

Claims, each naming the check that proves it:

- **C1 — Observer server and client.** `rt3ctl observe <map> --track-save
  <save>` serves a static browser client and read-only endpoints over loopback
  only, including the loaded world's terrain PNG and the save's declared track
  scenario; the save's source map must match the loaded map. It never writes to
  the installation and adds no runtime web-server dependency to the shipped
  binary. Check: CLI integration tests that start the server on an ephemeral
  loopback port and fetch the client and the PNG, plus bind, mismatched-map and
  malformed-request tests.
- **C2 — Joined live session.** A new `engine::session` advances one fixed tick:
  the M5 economy steps on its declared month boundary, the M6 rail scenario
  (path, schedule, typed-catalogue consist, player and competitor v0) advances
  on the movement model, and completed trips credit revenue and costs. The
  observer's state endpoint returns the month, tick, cargo prices, train
  positions, company cash and a canonical hash. Check: engine tests on a
  synthetic scenario and the private fixture, plus an HTTP snapshot-schema test.
- **C3 — Run controls and deterministic replay.** Start, pause, step, reset and a
  speed setting are the declared controls; speed changes wall-clock pacing only,
  state-reading requests never mutate the session, and a scripted control
  sequence plus the seeded scenario reproduces byte-identical snapshot hashes.
  Check: engine and HTTP integration tests that apply the control sequence and
  compare the hashes, including a read-only request interleaved with the
  sequence.
- **C4 — Browser panels and owner acceptance.** The client renders the map, train
  and economy panels and the run controls. The owner watches a full bounded
  campaign run: British Isles with the private populated save, the typed
  `PlanetL` consist and default dwell, seed 0, 24 simulated months (720 ticks at
  the declared 30 ticks/month), competitor v0 at its default policy. The
  session, endpoints, snapshot schema and acceptance are recorded in
  `docs/evidence/observer-v1.md`. Check: a static-asset smoke test, the recorded
  owner session and the replay hash.

**Not in this release:** the 3D client and rendering-route decision (milestone
9), player build/command surfaces (milestone 9), original-save entry (milestone
8), campaign objectives and breadth (milestone 10), MCP surfaces (milestones
11–12), original observer UI fidelity, authentication or multi-user access,
recording/export, original AI beyond the declared v0 policy, and any original
constant reverse engineering has not recovered.

**Gate:** C1–C4 met on the candidate, including the owner's watched bounded run
and byte-identical control replay.

## Milestone 8 — original-save entry (scope fixed 2026-11-29; opened by the owner 2026-11-29)

**Promise:** an original version-9701 save boots the native headless
simulation — the run's world and rail scenario come from the save's own proven
sections, the declared economy and companies advance from that state, and the
command reports exactly which state it took from the save, which it declared
and which it could not recover, so that a bounded continuation of the original
save is visible and its gaps are documented. The ladder row names an original
`.sav`; the game writes version-9701 `.gms` saves (the supplied fixture is a
`.gmc`), and all three are the same container.

Claims, each naming the check that proves it:

- **C1 — Save entry and refused inputs.** `rt3ctl sim boot --save <file>
  [--path <install-root>] --months <n> [--seed <n>] [--json]` loads a
  version-9701 original save through `rt3-kit::save`
  (`crates/rt3-kit/src/save.rs:61-97`) and resolves the save's `source_map`
  basename under `<install-root>/maps`. It refuses, with a named reason: a save
  of another version or with an unproven section; a source map absent from the
  installation or not a readable version-9701 map; a save whose track section
  yields no path (the two control saves carry none); a save whose car and train
  records do not match the declared consist (the consist is declared, not
  decoded); and a zero-month horizon.
  It never writes to the installation or the save. Check: CLI integration tests
  over the private populated save and the two control saves, and CLI cases
  for a version-9701 save whose source map names
  a map absent from the installation; a version-9701 save whose source map names
  a present file that is not a readable version-9701 map; a save whose container
  version is not 9701; a truncated copy of the private save; and a zero-month
  horizon. Each refusal asserts its named reason. The engine test covers the
  mismatched car count and missing train. The CLI run compares the save file's
  SHA-256 before and after.
  Corrected 2026-11-29, post-tag, issues
  [#89](https://github.com/diegoami/rt3engine/issues/89) and
  [#90](https://github.com/diegoami/rt3engine/issues/90), the claim was wrong
  in two places. As shipped in v0.9.0, the check covered only the first
  control save; explicit `RT3_CONTROL_SAVE_2` coverage — both control saves
  run under `--json`, each refused with the named reason and an empty
  stdout — is added in the post-tag change. The earlier refusal list named
  four refusals where the candidate refused five: it omitted the
  consist-count refusal the shipped command implements and the engine tests
  (`save_start_refuses_a_consist_the_save_does_not_carry`), now named in the
  list above. — Implementer (zai-coding-plan/glm-5.3)
- **C2 — World and scenario from the save.** A new session entry builds the
  run from the `SaveGame`: the world's terrain and city and building counts
  come from the save's own collections, the cargo catalogue from the
  installation (`crates/engine/src/world.rs:53-64`, `:97-129`), the path from
  the save's track graph (`TrackGraph::from_collection`,
  `crates/rt3-kit/src/rail.rs:135`; `Path::from_graph`,
  `crates/engine/src/movement.rs:46`), the two-stop schedule from the save's
  station records (`Schedule::between`, `crates/engine/src/schedule.rs:110-137`)
  and the consist from the declared `PlanetL` locomotive and four catalogue
  cars, cross-checked by count against the save's car and train records.
  Station slots, labels and the station-to-path link, the consist types, the
  economy seed, the companies' cash and the competitor policy are declared,
  not decoded. The session exposes a canonical start digest and a per-field
  origin report. Check: an engine test over the private fixture asserting
  cities, buildings, stations, track pieces, cars and trains against
  `rt3-kit`'s own parsers, a golden start digest, and a synthetic save built in
  the test for a second count set.
- **C3 — Bounded continuation and determinism.** The session advances the
  declared number of months from the save's start state: the economy steps on
  its month boundary, the player and competitor trips credit revenue and costs,
  and the command emits one line per month plus the final state digest, stopping
  at the horizon with an explicit reason. Two runs of the same save and seed
  emit byte-identical output, a changed seed changes the economy's monthly
  output, and the input save is unchanged. Check: a CLI replay test comparing
  the two outputs byte for byte, a seed-change case, the horizon stop, and the
  save's SHA-256 before and after.
- **C4 — Capability and gaps report.** The `--json` report is a stable schema:
  `source_map` and the save's SHA-256; `used`, naming each field taken from the
  save with its count or value; `declared`, naming each field the command
  declares and why; `missing`, naming each field the save carries but the
  engine cannot yet read, with its cause and open issue; and the start and end
  digests. `docs/evidence/save-entry-v1.md` records one bounded run of the
  private fixture and lists every gap with its cause, including that the
  save-specific calendar date, company finance and cargo/economy state are not
  decoded, and that the rail record fields remain open
  ([#62](https://github.com/diegoami/rt3engine/issues/62)). Check: a report
  schema test over the fixture — a control save is refused before any report
  is produced, so only the populated fixture yields the schema — and the
  evidence doc's figures reproduced by the command under `make evidence-check`.
  Corrected 2026-11-29, post-tag, issue
  [#89](https://github.com/diegoami/rt3engine/issues/89), the claim was wrong:
  the earlier check named a report schema test over the fixture and a control
  save, but only the populated fixture produces a report, because the command
  refuses a control save at the no-path check before a report exists; the
  control saves' refusal under `--json` (named reason, empty stdout) is
  asserted in the C1 tests instead. — Implementer (zai-coding-plan/glm-5.3)

**Not in this release:** the client and rendering-route decision (milestone 9),
player build and command surfaces (milestone 9), campaign objectives and
breadth (milestone 10), MCP surfaces (milestones 11–12), original save writing
(milestone 13), serving a booted save through the observer, decodable
save-specific date, finance, cargo and campaign state, the rail record fields
and station-to-path link open in #62, original AI beyond the declared v0
policy, bit-exact original fidelity, and any constant reverse engineering has
not recovered.

**Gate:** C1–C4 met on the candidate — the bounded continuation of the private
original save runs to its declared horizon twice with byte-identical output
while the input save and the installation stay unmodified, and the capability
and gaps report and the evidence doc name every field not taken from the save.

## Milestone 9 — playable client, first slice (scope fixed 2026-12-02; opened by the owner 2026-12-02; route decided in decision [0005](decisions/0005-m9-render-route.md))

**Promise:** the owner plays a native Windows 2D client on an original map —
lays track interactively, runs a train, saves, quits and resumes — where every
orientation the client draws is either corroborated by independent evidence or
labelled declared, and the session state resumes bit-for-bit. The 2D view is a
product view; 3D (isometric preset first) is a later layer and not claimed
here. Track geometry laid by the player is the engine's *declared* model, not
the original's (#62), and the client says so.

Claims, each naming the check that proves it:

- **C1 — Independent building heading corroboration. Deferred by owner
  decision, 2026-12-15.** The original claim required independently verifying
  the zero direction and turning sense of building markers. The Windows
  editor saves measured an 11.25° step per right-bracket press. The captures
  left the reference fronts unresolved. The owner chose to continue with the
  existing declared convention for the first playable client and prioritize
  release progress. The convention and remaining work are tracked in
  [G1](m9-gaps.md#g1--building-heading-front-and-model-origin) and
  [#135](https://github.com/diegoami/rt3engine/issues/135). C4 and C5 retain
  the declared orientation and provenance checks.
- **C2 — Client core.** A presentation-free crate holds world picking, the
  tool state machine and view state, with no graphics or window dependency.
  Check: unit tests over a synthetic scenario (input sequence → exact order
  list, refusals with named reasons) and `cargo tree -p <crate>` showing no
  graphics or window crate.
- **C3 — Joined, resumable session.** A boot from an original save and the
  order log drive one session; its checkpoint covers the joined state: the economy, company and AI
  state that the M6 `OrderState` checkpoint excludes (`orders-v1.md`, *Open*)
  are part of it, with none left as a declared gap. The session digest
  covers the AI schedule (`player_next_start`, `competitor_next_start`) as of
  session version 2 (changed 2026-12-02: the digest previously omitted it, so
  a changed AI trip schedule could not be told apart; coverage is documented in
  [session-digest-v1.md](evidence/session-digest-v1.md));
  version 4 uses exact floating-point state and hashes the economy inputs
  (changed 2026-12-15 because rounding and omitted cargo factors could admit
  different states, #251 and #252);
  version 5 binds the boot terrain, track site, route and consist and includes
  the active train's schedule progress (changed 2026-12-15 because different
  boot footprints and consists could admit incompatible resumes, #261);
  order-log and checkpoint writes are transactional (#112). The compared hash
  is the session snapshot digest (the canonical text of `Session`, surfaced as
  `state_sha256` by the observer), not the order-state digest, which excludes
  economy, company and AI state. Check: engine and CLI tests that resume from
  a mid-run checkpoint and match the uninterrupted run's session digest, and a
  test that changes each of economy, company, the AI's trip schedule and train
  movement after the checkpoint and shows the digest differs each time; fault-injection tests for interrupted writes; corrupt or
  mismatched checkpoints refused with named reasons.
- **C4 — 2D view.** The client renders shaded terrain, oriented building
  footprints, track and trains from the session; unverified orientation is
  drawn with the `declared` tag. A deterministic offscreen render path exists
  for gates: a CPU rasteriser using integer arithmetic only, so its output is
  bit-identical on every platform; the live window may use another backend
  and is not hash-checked. The milestone includes a committed synthetic
  scenario file (declared text format) holding a small heightfield, at least
  two oriented footprints (one at a non-multiple of 90°), a track and a
  train. Check: a frame-hash test over that scenario against a committed
  golden hash, which also moves a footprint, the track and the train in turn
  and asserts the hash changes each time (so a missing element fails); the
  test needs no private fixtures and cannot skip. A private-fixture scenario
  test may also run, reported as skipped without the fixtures, and is never
  counted as C4 evidence. On the owner's native Windows host the same
  offscreen command runs and its hash must equal the Linux golden hash, and
  a screenshot of the live window is recorded; command, build output, hash
  and screenshot go to `docs/evidence/m9-windows-run.md`.
- **C5 — Interactive build and dispatch.** Input in the client produces
  validated build and dispatch orders in the log; no building footprint may
  be crossed by laid track; the crossing refusal is asserted against footprints
  whose orientation is the one C1 corroborates (or carries the `declared` tag
  until it is). Check: client-core tests (C2) for the order list and the
  crossing refusal; replay of the logged session reproduces the session digest.
- **C6 — Owner play acceptance.** The owner plays one session on the native
  Windows client: lays track, runs a train, saves, quits, resumes. Check: the
  owner's recorded session in an evidence doc (human acceptance, not
  automatable).

**Not in this release:** 3D rendering, `.3dp` and DDS decoding, stations or
buildings as buildable objects, industry upgrades, stock market, competitors
beyond v0, campaign objectives (milestone 10), MCP, original save write,
browser play (a non-gating stretch), and any claim that rendering matches the
original.

**Gate:** C2–C5 met on the candidate and the owner's C6 session recorded.

**Released as `v0.10.0`** on `42d8184b5c28772d50d8f0670e7151cf4ac310f6`
after [round 3 AGREE](https://github.com/diegoami/rt3engine/pull/249#issuecomment-7742418944).

## Selection and completion rules

1. Work proceeds milestone by milestone in the order above unless the owner
   re-orders; a milestone opens only when its predecessor's gate is met or
   the owner waives it explicitly.
2. Versions are assigned when a milestone's scope freezes; the tag points at
   the exact reviewed SHA. The owner launches every milestone review.
3. Milestone 9's rendering-route decision (native 3D vs 2D-first; browser
   play as stretch) was recorded as decision 0005 (2D first); slice code
   starts only after the claims above are merged and the owner opens the
   milestone.
4. MCP stage 1 (milestone 11) may be pulled earlier by owner decision; until
   then it stays after campaign breadth so tools expose real runs.
5. Enhancements (14+) never block or replace faithful-baseline work, and are
   always opt-in.
6. Umbrella programs (authoring, fidelity) stay open across slices; a
   bounded story closes on its own evidence.

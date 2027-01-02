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
| 10 | **Native 3D play and one shipped scenario** (3D-first by owner direction, 2026-12-16, decision [0007](decisions/0007-m10-native-3d-first.md); the row was *Campaign breadth*) | 3D view with real assets over the M9 loop; scenario start from a map; stations; one scenario's objective | One shipped scenario played end-to-end in 3D |
| 10b | **Campaign breadth** (moved out of 10 by decision 0007; scope fixed 2026-12-30, [below](#milestone-10b--v0120-many-scenarios-a-whole-economy-and-a-bot-that-plays-scope-fixed-2026-12-30)) | 41 scenarios with money, freight, industry, shares and rivals; the bot; sound; the graphics card | C1 to C12 met on the candidate; milestone review |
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

## Milestone 10 — native 3D play and one shipped scenario (scope fixed 2026-12-16; 3D-first by owner direction, decision [0007](decisions/0007-m10-native-3d-first.md))

**Promise:** the owner plays one shipped scenario, *Go West!*, on the
native Windows client in a 3D view at game zoom — starts it from the map
with no save, builds stations, lays track, runs a train, reaches the
scenario's objective, and saves and resumes on the way. The 3D view draws
terrain relief, track, stations and moving trains, a small set of them from
real installation assets; the 2D view stays over the same session for
overview and diagnostics; every orientation and rule is either corroborated
or labelled `declared`; and the session resumes bit-for-bit. Track geometry
and the laying rules remain the engine's declared model, and the client
says so.

**The scenario.** *Go West!* (`maps/Go West!.gmp`, version 9701) is the
first campaign scenario: connect Boston to Buffalo from 1840 — bronze by
1866, silver by 1861, gold by 1856 (Zoogz's scenario guide, 2007). Its own
event collection carries the matching structure — the medal and lose
events, a Boston/Buffalo event and two passed-deadline events — and its
briefing asks for a railway linking the Midwest to the east coast. Both
were read locally on 2026-12-16 by a probe, which is a probe: the issue
that lands the reader turns them into evidence. It is chosen because it is
the one shipped scenario whose objective needs only mechanics this release
builds; every other candidate read also needs cargo hauled by count or
several connections. Boston (column 340.4, row 99.0) and Buffalo (column
6.3, row 148.9) are city records of the map.

To complete it the player must be able to:

1. start the scenario from the map — 1840, the player's company, no
   track, station or train (C4);
2. build a station serving Boston and one serving Buffalo (C5);
3. lay a line of track between them, every path connected to the network
   or to a station (C5), over ground that reaches about 20 % grade under
   the declared sampler (C6);
4. buy a train and dispatch a route that calls at both stations (C2, C5);
5. read the date, the objective and the outcome (C7);
6. save at any point, quit and resume (C2).

Claims, each naming the check that proves it:

- **C1 — 3D view.** An orthographic 3D view renders the scene the 2D view
  draws — terrain relief, saved and player track, station and building
  volumes, trains — with an isometric default preset, zoom from overview to
  street level (the 2D view's four levels and two closer ones, 128 and 256
  pixels per cell), pan, and rotation in declared yaw and pitch steps.
  Picking is a ray cast against the heightfield and is the inverse of the
  projection. The renderer is a new presentation crate (`raster3d`) and
  adds no runtime dependency. Its projection, rasterisation and depth path
  uses integer arithmetic; scene and mesh construction and flat shading use
  IEEE `f64` basic operations, and its frame hash is the same on every
  platform. *(Corrected 2026-12-20: the claim said "integer arithmetic
  only". The milestone review of v0.11.0, round 1, found `f64` in mesh
  construction and flat shading (#326), as `docs/evidence/raster3d-v1.md`
  already recorded; the cross-platform hash and its check are unchanged.)*
  Check: tests over
  the committed synthetic scenario — a 3D golden frame hash at the default
  preset; moving the terrain, a footprint, the track and the train in turn,
  and turning the camera, each changes the hash; a picking round trip over
  the heightfield at every yaw and pitch step; `cargo tree -p raster3d`
  naming no crate outside the workspace; and the M9 golden hash unchanged.
  On the owner's native Windows host `rt3ctl render --3d` prints the same
  hash, recorded in `docs/evidence/m10-windows-run.md`.
- **C2 — The loop in the 3D client.** Driven through the real window host
  by pixel input in the 3D view, with no display: the player lays track
  from a station's connection point, buys and dispatches a train, runs
  time, saves, exits, reopens the pair and continues. Check: `rt3play`
  integration tests — the order log holds exactly `BuildTrackPath`,
  `BuyTrain` and `AssignSchedule`; at sampled ticks the locomotive is drawn
  at the pixel the 3D projection gives it, and the frame hash changes as it
  moves; after the reopen the session digest equals the uninterrupted run's
  and the 3D frame at equal ticks is bit-identical to the one before the
  exit; and the pair passes `rt3ctl sim session resume`.
- **C3 — Real assets in the 3D client.** A small set of real installation
  assets is decoded and drawn in the 3D view: `.3dp` models — the `PlanetL`
  locomotive with its bogies, one car type and one station building — with
  their DXT3 textures, over the map's own terrain relief. Each decoder
  lands with evidence over the whole corpus: every `.3dp` entry of the
  three `Data/3D` archives parses with exact byte accounting, and the tag
  and record layouts are recorded with their method. Graphics dependencies
  stay at the presentation boundary, each is justified in its change, and
  `engine` and `rt3-kit` stay dependency-free. Check: install-backed tests
  that self-skip without `RT3_HOME` — the corpus parse, the chosen models
  and their textures decoding, the models drawn on an original map; a
  fixture-free test on a committed synthetic model in the decoded layout,
  with a golden frame hash; `cargo tree` of the crates touched; and
  `docs/evidence/three-dp-v1.md` and `docs/evidence/m10-assets-v1.md`.
- **C4 — Scenario start from a map.** A session starts from a shipped map
  with no save: the world (terrain, cities, buildings, cargo catalogue)
  and the economy come from the map as the M5 kernel loads them; the
  calendar starts at the scenario's start year, read from the map record's
  year words; the player's company exists with a declared starting cash;
  and there is no track, station or train. The start state is in the
  session digest, and the order log and the checkpoint behave as in M9 C3.
  Check: engine tests on a synthetic map — the digest, a replay from an
  empty log, the first order at tick 0; install-backed tests on *Go West!*
  — the year words 1840, Boston and Buffalo present, no company, four
  players; and `rt3ctl sim session init --map` producing a pair the client
  opens.
- **C5 — Stations and the first connection.** A `BuildStation` order places
  a station at a picked point with a chosen heading. It is refused outside
  the map, in water (the declared point rule) and where its footprint
  would overlap a building or another station, and it costs nothing
  (declared). The station has a building footprint at the declared extent
  of its type, the two connection points of the design on its axis, and a
  declared catchment: it serves a city or industry whose marker lies within
  a declared radius. Track may start from a connection point, the station
  is offered as a stop once it is on a chain, and a train can be dispatched
  between two built stations. Check: engine tests for the order, each
  refusal, the digest and replay; `client-core` and `rt3play` tests that
  pixel input in the 3D view produces `BuildStation` and then a path from
  its connection point; and an install-backed test that builds a station
  serving Boston and one serving Buffalo on *Go West!*.
- **C6 — No grade refusal.** *Owner decision; the recommended default is
  applied until the owner says otherwise (2026-12-16).* The declared 5 %
  grade refusal is removed: a draft is never refused for its grade, and
  the grade is still measured, shown as a percentage and banded green,
  yellow or red. Basis: the original's track tool refuses for water,
  rights, blocked, off-map and overpass cases and has no message for grade
  ([track-refusals](evidence/track-refusals-v1.md)); its own track exceeds
  5 % on every measured file
  ([track-limits-corpus](evidence/track-limits-corpus-v1.md)); and under
  the declared sampler no route from Boston to Buffalo exists below about
  20 % (probe, 2026-12-16). Player-visible consequence: steep track can be
  built, and trains do not yet slow on a grade nor does track cost anything
  (gap G8). Check: a test that a path over ground steeper than 5 % is
  accepted and banded red where M9's tests refused it, the other refusals
  unchanged; and a declared route search on *Go West!* that finds a
  connected path from Boston to Buffalo (install-backed).
- **C7 — Objective and outcome.** The engine evaluates the scenario's
  objective and keeps the outcome as session state. Under a declared
  connection rule — a player train's running schedule calls at a station
  serving Boston and at a station serving Buffalo — a connection made in
  or before 1856, 1861 and 1866 earns the gold, silver and bronze medal,
  and the date passing the end of 1866 without one loses the scenario; the
  best outcome is kept and the session finishes at the scenario's end. The
  deadlines' structure is read from the map's events; the connection rule
  is declared, with its basis and an oracle check recorded as open. The
  date shown is the scenario's start date plus the session's months. Check:
  engine tests for each outcome and each boundary — a connection in 1856,
  1857, 1861, 1862 and 1866, the loss in January 1867, and a later
  connection changing nothing; the digest covering the outcome, with replay
  and resume; an install-backed scripted playthrough of *Go West!* — two
  stations, the C6 route, a train and a schedule — that ends with a medal;
  and the client showing the date, the objective and the outcome.
  *Owner decision, 2026-12-23 ("Fix years and train", [#388](https://github.com/diegoami/rt3engine/issues/388)):*
  the scenario is judged by the map's own rule, read since from its events
  ([scenario-events](evidence/scenario-events-v1.md)). At the end of a month
  gold is earned with 1855, silver with 1860 and bronze with 1865, and the
  scenario is lost as January 1866 begins. The connection is a station serving
  each city on track that hangs together; no train is needed. A game started
  before keeps the rule above. Check, in place of the boundary years above:
  `engine/tests/rules.rs` for every boundary and
  `rt3ctl/tests/playthrough_go_west.rs` for bronze in December 1865, the loss
  in January 1866 and an older game's digest. The session no longer finishes
  at the scenario's end: it can be played on.
- **C8 — The 2D view stays.** The 2D view remains in the same client as a
  toggle over the same session and view state. Check: the M9 golden hash
  tests pass unchanged, and a `rt3play` test that switching views keeps
  the session digest, the orders, and the view's centre and zoom.
- **C9 — Owner play acceptance.** The owner plays *Go West!* on the native
  Windows client in the 3D view from the scenario's start to a medal,
  saving, quitting and resuming on the way. Check: the owner's recorded
  session in an evidence doc (human acceptance, not automatable).
  Owner verdict (2026-12-17): “we are far from playability”. The automated
  3D playthrough reached gold, and the hands-on check remains open. See
  [the play record](evidence/m10-play-acceptance.md) and
  [#286](https://github.com/diegoami/rt3engine/issues/286).
  Owner direction (2026-12-17): hands-on acceptance waits until the native
  client has an interface comparable to the original game. The interface
  work is tracked in [#306](https://github.com/diegoami/rt3engine/issues/306).

  *Owner decision, 2026-12-23: "Automated proof only".* The owner does not play
  the scenario through ("I am not playing end to end toget a medal, that is too
  time intensive"), and was offered a short check on Windows instead. **C9 is now an automated play, not an
  owner's acceptance.** Check: `tools/x11-journey.py` plays *Go West!* in the real
  program from the launcher to a medal, with the system's pointer alone, quits
  before the train is bought, resumes in a second process and again in a third;
  with costs and as a sandbox; in the Linux program and in `rt3play.exe` under
  Wine. The runs are recorded in the [play record](evidence/m10-play-acceptance.md#automated-proof-2026-12-23).
  **What this does not show:** that the game runs, draws or feels right on real
  Windows, or that a person finds it playable. No release text may say so.

**Decisions recorded with this scope.** Each has a recommended default that
the work follows until the owner decides otherwise; none is signed by the
owner.

| Decision | Default applied | Reason | Mark |
|---|---|---|---|
| Renderer route for the 3D view | An integer CPU rasteriser in a new crate, no runtime dependency; a GPU backend is a later opt-in | The M9 gates depend on a bit-identical offscreen frame on Linux and Windows; a GPU route adds a large dependency tree and has no GPU on CI; under an orthographic camera affine texturing is exact, so real models do not force it | owner decision, pending |
| The declared grade refusal | Removed; grade shown and banded (C6) | C6's basis: the original has no grade refusal, and the chosen scenario is uncompletable with one | owner decision, pending |
| The player's starting cash | 250 000, the scenario's private capital per the guide; no investor capital, as there is no stock market | The map does not decode a start cash; building costs nothing in this release, so cash does not block the objective | owner decision, pending |
| What "connected" means (**decided 2026-12-23**: stations and track, as the original; see C7) | One player train's schedule calls at a station serving each city | The map's events show a connection trigger, not its rule; the guide and play experience say a route is needed; an oracle session can settle it | owner decision, pending |

**Not in this release:** costs for track, stations and trains, and revenue
from carried cargo (the declared fare per trip stays); the stock market,
bonds and investor capital; industry upgrades and placement; competitor
behaviour beyond an idle competitor on a scenario start; bridges, tunnels
and overpasses; ground-type textures and trees; TGA assets; animation and
articulation of model parts beyond static placement; a perspective camera
and a GPU backend; the original's track-laying rules (beds, curvature,
snapping) and its exact connection rule; other scenarios and wider campaign
coverage (milestone 10b); MCP (milestones 11–12); original save write
(milestone 13); and any claim that rendering matches the original.

**What the candidate holds beside this scope (note of 2026-12-23).** The list above says
what this release does not *claim*. By owner direction after the scope was fixed, `main` has
gone further, and the candidate holds some of it:

- *Go West!* can be played with costs or as a sandbox, where building is free (#356). C5's
  "it costs nothing" and C6's "nor does track cost anything" are true of the sandbox and of
  every older game. *Go West!* also has bridges over open water (#377).
- Other scenarios are offered, with cargo, several trains, territories, industry, the
  original's prices and locomotives, news and choices, passengers and mail: the proposed steps of 10b in
  [`BACKLOG.md`](../BACKLOG.md). *Go West!* has none of these.

No claim of this milestone is widened or weakened by it, no release text may promise it, and
a fault in it counts against this release only where it breaks a claim above. The promise's
"the owner plays" is met as C9 now says: by an automated play, not by the owner.

**Found while building C3 (2026-12-17).** Two things bear on C9 that no
claim names; the claims stay as fixed above.

- **A bought train's names are free labels.** The engine's `BuyTrain` takes
  any clean name and the Train tool offers none, so a player has to know a
  catalogue name (`PlanetL` or `Planet Loco`, `Boxcar`) for a train to get
  the original's models; a train named otherwise keeps the declared boxes
  ([rt3play-v1.md](evidence/rt3play-v1.md)).
- **The closest zoom is 256 pixels a cell**, the design's last step, which
  is 2.8 pixels a model unit: a `Planet` with its tender is 32.5 units long,
  a `BoxA` car 13.8 and a small station 63. "Normal zoom" for the owner's
  play is not a claim yet.

**Gate:** C1-C8 met on the candidate and C9's automated runs recorded (owner
decision of 2026-12-23; before it, the owner's own C9 session).

**Released as `v0.11.0`** on `f032621b6b2db3735776ec59b875f54ad3acc872`
after [round 4 AGREE](https://github.com/diegoami/rt3engine/pull/322#issuecomment-8013460971).
C2-C9 are met; C1 is partly met, graded non-blocking (#418). #418 and #422
are fixed on `main` after the tagged commit. The release has no recorded run
on native Windows (#349) and no person's playthrough (C9, owner decision of
2026-12-23).

## Milestone 10b — `v0.12.0`: many scenarios, a whole economy, and a bot that plays (scope fixed 2026-12-30)

*Opened and agreed by the owner on 2026-12-30, in conversation, on the proposal in [#750](https://github.com/diegoami/rt3engine/issues/750): "Agree to the scope". The claims are fixed by the merge that brings this section.*

> **Written after the work, not before it.** `PRINCIPLES.md` asks that a release's claims are fixed before its work starts. Milestone 10b was never opened; the work since `v0.11.0` (24 December 2026) went by the owner's directions, one after the other. These claims were written on 30 December over work that was there. A reviewer cannot take them as a promise that was kept, only as statements to be tested, and should ask what was left out of them. The next milestone's claims are to be fixed first.

**Promise.** From your own copy of *Railroad Tycoon 3* 1.05 you can start any of 41 of its scenarios and play it to the medal or the loss that the map's own rules give; 40 of them with money, freight, industry, shares and rivals, as far as the map lets you build, and *Go West!* by the simpler rules it was released with in `v0.11.0`. It looks and sounds like the original, drawn by the graphics card where there is one. You can hand your game to a bot and take it back, or watch the bot from the start. What you play is kept, and goes on the same after an update.

### Claims

| | Claim | Check |
|---|---|---|
| **C1** | **41 scenarios start** from the start screen, with their date, money, goals and briefing. What a map asks and this version cannot judge is said there | `other_scenarios::every_offered_scenario_starts_and_says_what_it_cannot_judge`; `…every_scenario_starts_with_costs_as_the_table_has_it…` against `docs/evidence/scenario-starts-v1.tsv` |
| **C2** | **Medals are given by each map's own events,** and so is every loss but one, which is ours: whoever loses their company, to the shareholders or the creditors, has lost the scenario. News is shown and choices are asked | `scenario_start`, `goal_dates`, `war_effort_gold`; the medals of rt3engine-lab's recordings against the years that the maps' events name; `docs/evidence/scenario-rules-v1.md` |
| **C3** | **A person can win with the mouse alone:** *Eastern Canada* with costs, by what the window says next, and *Go West!* with costs and as a sandbox, closed and opened again on the way | `eastern_canada_is_won_with_the_mouse…`, `mouse_journey`, `rehearsal` |
| **C4** | **A kept game goes on the same after an update.** Games kept by older versions, and every recording in [rt3engine-lab](https://github.com/diegoami/rt3engine-lab), come to the state they were recorded with | `kept_rules`, `rivals_start`, `trains_sent_elsewhere`, `trains_taken_over`, `session_identity`, `tools/profile-baseline.py --check`; games begun with the released `v0.11.0` go on in the candidate to the same state; all recordings replayed on the candidate, with the list |
| **C5** | **The same orders give the same game,** on Linux and on Windows | replay tests; `same_everywhere`, on Linux and in the `windows` job; one recording of each medal and *Pacific Coastal* replayed on native Windows, with their digests |
| **C6** | **A game can begin from a save of the original** 1.05, which is only read; the page before it says what is carried over and what is not | `window_originals`, `state_of_saves` |
| **C7** | **Version 1.05 is the default, and nothing takes its place unasked.** The community's 1.06 can be chosen; a game is never opened under another version than its own | `profiles`, `profile_matrix`, `profile_option` |
| **C8** | **It runs on native Windows,** drawn by a real graphics card: it is built, started, a bot's game is watched for two minutes and a game is played, with no crash and nothing that covers something else | a run on the owner's PC, recorded in `docs/evidence/`, with card, driver and milliseconds a picture. `tools/windows-play.ps1` plays *Go West!* there with the system's pointer and leaves a picture of each click (`docs/windows-play.md`). Watched by the reviewers of rounds 1 and 2 (26.5 and 24.8 ms a picture), played on the owner's PC on 2026-12-31: `docs/windows-play.md` |
| **C9** | **The window is whole at every size** from 640x480 to 2560x1440: every button's words have room and no two buttons overlap, with and without an installation | `window_buttons`, `launcher`, which measure places and words and leave out no size; the pictures looked at one by one: `docs/evidence/window-looked-at-v1.md` |
| **C10** | **The bot plays by a player's orders alone.** It wins a medal in at least 25 of the 41 scenarios in recorded games that anybody can replay; what it knows that a player is not shown is listed | the recordings and `results/scoreboard.tsv` of rt3engine-lab; `fair_play`; how to check it: `docs/evidence/bot-claims-check-v1.md`; `docs/evidence/fair-play-v1.md`, `docs/experiments-fair-play.md` |
| **C11** | **A game goes to the bot and back** as often as one likes, stays one kept game, and replays to the same state | `handed_to_the_bot`, `handed_over` |
| **C12** | **No file, picture, sound, map or text file of the original is in the repository or in a release,** and the installation is never written to. What was read out of the original's program, the numbers and tables of its rules, stands in our source with the address it came from, and so do some of its short labels, as the names of its options and campaign cases; pages quote single sentences and name its maps, towns, cargoes and locomotives | a search of the whole history since `v0.11.0` for the original's formats and bytes; `own_words`; `install_root` |

*Corrected 2026-12-30, before the candidate; three claims were wrong as first written, found by testing them. **The promise and C1** said that any of the 41 is played with money, freight, industry, shares and rivals: *Go West!* has one train, its own fares and none of the rest. **C2** said that no loss is ours. **C12** said that nothing of the original is in the repository: no file of it is, but tables and numbers of its rules are, read out of `RT3.exe`, and so are quotations.*

### Not in this release

- **That a win here is a win in the original.** Two scenarios, *Crossing the Alps* and *Britain*, were won there by a script that followed the bot's plan, in a few starts. The bot itself has won no game there.
- **That it plays like the original in every number.** What was measured, and what is *declared* instead, stands in `docs/evidence/`.
- To go on without a company, and found another, after losing one: the original allows it, here the scenario is lost.
- For *Alternate USA*, what each of its nine countries gives a point for and takes one for: the window says how it is counted, that gold asks ten points with all nine, and how the player stands with each. *(Changed 2026-12-31, by the owner's decision: that its goal is not told in full stood here. It is told now, and so is what five more maps asked without a word, [goals-in-full-v1.md](evidence/goals-in-full-v1.md), #754.)*
- *Go West!* with the whole economy: it keeps the rules of `v0.11.0`.
- That a bot can win every scenario: it cannot play *Go West!* and *War Effort*, and has no medal yet on nine others.
- That its pictures equal the original's.
- That sounds and music were judged by ear; they are tested by measure alone.
- Smooth drawing without a graphics card.
- Tutorial, high scores, multiplayer, map editor, a save written for the original, MCP.
- Stations that the bot builds at industries (its version 12).

### What goes in before the candidate, and nothing else

1. The bot's version 11 (it reuses its own track; judged better in 27 and worse in 7 of 136 pairs) with `trains` 10 (a train no longer jumps back when track is laid).
2. The list of wins made anew with that bot.
3. What the run on Windows (C8) shows to be broken.
4. Pages that are out of date: the README's status, the backlog's 10b.

### The review

- By the project's rules the **owner starts it**, with a model of a family that built none of the range. The range is Claude's, and parts of it were taken over from a Codex session.
- 1,600 commits are much for one sitting. Three parts, one verdict: **(A)** the rules and kept games: C1, C2, C4, C5, C7; **(B)** the window and Windows: C3, C6, C8, C9, C12; **(C)** the bot and its claims: C10, C11, and the list *Not in this release*.
- Many checks need the game's files and skip themselves without them; the reviewer has to have an installation, or say *could not test*.

**Released as `v0.12.0`** on `12a0ba53c534c09c702d1abebc99161bdd425aab`
after [round 3 AGREE](https://github.com/diegoami/rt3engine/pull/756#issuecomment-8294713679)
by MiniMax-M4; the three rounds are in [`reviews/`](../reviews/).
C1-C6, C8, C9, C11 and C12 are met; C7 and C10 are partly met, graded
non-blocking: no reviewer had the community 1.06 installations at hand (C7),
and the fair-play list was wrong in one row (C10, #778). #778 and #779 are
mended after the tagged commit, for `v0.13.0`.

*Two things the reviewer saw, set right here on 2027-01-02.* The correction of
2026-12-30 above says that the promise and C1 were wrong; only the promise was,
C1's row never said it. And C12 says that pages quote single sentences: one
page quotes a tooltip of three sentences
([original-lists-v1.md](evidence/original-lists-v1.md)) and one a note of two
([standing-railways-v1.md](evidence/standing-railways-v1.md)).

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
7. Milestone 10 takes the 3D-first direction of decision
   [0007](decisions/0007-m10-native-3d-first.md) (owner, 2026-12-16). The
   campaign-breadth work it moved out of milestone 10 is milestone 10b and
   is scoped when the owner opens it.

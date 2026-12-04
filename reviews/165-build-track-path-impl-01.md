# PR #165 implementation review, round 1

Revision covered is `2467ae9eccf0a3a78e5c48c9c0dd5d94bf191838` on
`engine/164-build-track-path`. Both `gh pr view 165 --json headRefOid,files`
and `git rev-parse HEAD` returned this SHA. `git merge-base origin/main HEAD`
returned `773f5ec1e88ea7083e5a015116e698e881959c1d`. The pull request
file list and `git diff --name-only 773f5ec1e88ea7083e5a015116e698e881959c1d..HEAD`
returned the same 15 paths.

- `Cargo.lock`
- `crates/client-core/Cargo.toml`
- `crates/client-core/src/lib.rs`
- `crates/client-core/src/track.rs`
- `crates/client-core/src/view.rs`
- `crates/client-core/tests/session_orders.rs`
- `crates/engine/src/lib.rs`
- `crates/engine/src/session.rs`
- `crates/engine/src/track.rs`
- `crates/engine/tests/track_orders.rs`
- `crates/rt3ctl/src/session_cmd.rs`
- `docs/evidence/README.md`
- `docs/evidence/client-core-v1.md`
- `docs/evidence/session-digest-v1.md`
- `docs/evidence/track-orders-v1.md`

Reviewer is GPT-6.2 Sol (`gpt-6.2-sol)), run through Codex as an
external process in a fresh context. Mode is Claude Code, implementation
review, `design: none`. PR #165 lists #164 as its closing issue. I reviewed
the first slice of milestone 9 claim C5 against #164's scope and done-when,
sections 2, 4, 5 and 9 of the client design, and the changed evidence.
[PR #165](https://github.com/diegoami/rt3engine/pull/165),
[issue #164](https://github.com/diegoami/rt3engine/issues/164).

## Findings

1. **Blocking. Saved-route boot takes build targets from the train's
   itinerary.** The save constructor first builds the full graph path,
   then replaces it with the train's station-to-station itinerary in
   saved-route mode. `Session::new` snapshots that itinerary as the physical
   chain, and the track world marks its first and last entries as chain ends.
   On the supplied save, the graph has 61 pieces and ends at graph indices
   0 and 9. The saved-route session exposes 57 targets and calls indices
   2 and 7 chain ends. The true ends are absent. With the decoded terrain
   flattened in memory to isolate topology, `Session::apply` accepted an
   extension from piece 2, an interior piece of the saved graph. Preserve
   the full graph chain for build validation at both save entry points and
   cover the saved-route case with distinct itinerary and graph endpoints.
   (`crates/engine/src/session.rs:347`, `crates/engine/src/session.rs:468`,
   `crates/engine/src/session.rs:507`, `crates/engine/src/session.rs:952`,
   `crates/engine/src/track.rs:543`, `docs/evidence/track-orders-v1.md:34`.)

2. **Blocking. A free endpoint can hide an exact junction.** `check_order`
   skips candidate lookup when an order declares `None`. In a scratch
   client/session probe I extended piece 3 from `[1090, 2000]` to
   `[1300, 2200]`, then tried a straight path from piece 0 at
   `[1000, 2000]` to `[1195, 2100]`, the exact midpoint of the extension.
   The client refused `JunctionUnsupported`. The same points with piece 0
   joined and the midpoint declared free returned `Ok(())` from
   `Session::apply`. The evidence explicitly permits free ends near track
   because the client snap radius is in pixels. Section 4 still requires
   refusal for an end that lands on an interior piece. Enforce that
   contact rule for a declared free end and exercise it through apply
   and replay.
   (`crates/engine/src/track.rs:316`, `crates/engine/src/track.rs:342`,
   `crates/client-core/src/track.rs:132`, `crates/client-core/src/track.rs:215`,
   `docs/evidence/track-orders-v1.md:56`.)

3. **Blocking. Join tolerance lets a path avoid validation at the point it
   joins.** The session checks distance to the target and then validates
   the supplied coordinates. In the engine test grid I declared a station
   point at `[275.9999995, 800]` on water. A click at `[276, 800]` in the
   client snapped to the station and refused `InWater { point: 0 }`.
   The engine accepted a path from the dry click coordinate to `[400, 800]`
   with that station join. The two endpoints are within the tolerance but
   lie on opposite sides of the water boundary. The documented canonical
   form round-trips the exact coordinates, so a client-drafted join needs
   no tolerance. Require the exact target or validate and record the
   snapped geometry consistently.
   (`crates/engine/src/track.rs:23`, `crates/engine/src/track.rs:347`,
   `crates/engine/src/track.rs:372`, `crates/client-core/src/track.rs:142`,
   `docs/evidence/track-orders-v1.md:46`, `docs/evidence/track-orders-v1.md:72`.)

4. **Blocking. A recognized interior contact preempts the shared refusal
   order.** The saved interior piece at `[1030, 2000]` and an off-map point
   at `[-10, 2000]` gave `OutsideMap { point: 1 }` in whole-draft
   validation with the start classified as interior. The equivalent
   session order naming piece 1 gave `JunctionUnsupported`. The early
   return also bypasses the shared `Unconnected` rule when the other end
   is free. Section 4 and #164 require the table order for the shared
   rules. Pass a recognized interior contact to whole-path validation so
   it can apply that ordering, and cover a path that fails two rules.
   (`crates/engine/src/track.rs:356`, `crates/engine/src/track.rs:375`,
   `docs/evidence/client-core-v1.md:90`, `docs/evidence/track-orders-v1.md:59`.)

5. **Blocking. The version requirement in #164 remains open.** The PR
   records the deviation from the issue's explicit request to raise the
   session version, and the implementation and evidence keep it at 3.
   The compatibility rationale holds for existing persisted sessions.
   `SetHorizon` keeps its exact representation, and the CLI still writes
   and reads only that existing order. Bumping the version would change
   old digests and cause the CLI to reject old checkpoints at its version
   check. The round-trip coordinate format also fulfills the digest's
   exactness requirement, including differences ordinary fixed decimal
   precision could lose. Resolve the scope with the owner before closing
   #164. The default I recommend is to record retention of version 3 and
   the exact coordinate format in the issue's scope.
   (`crates/engine/src/session.rs:24`, `crates/engine/src/session.rs:240`,
   `crates/rt3ctl/src/session_cmd.rs:529`, `crates/rt3ctl/src/session_cmd.rs:660`,
   `docs/evidence/session-digest-v1.md:124`.)
   [Issue #164](https://github.com/diegoami/rt3engine/issues/164).

6. **Non-blocking. The tests leave two documented boundary cases
   unpinned.** Rounding each coordinate to three decimals before formatting
   passed all seven track-order tests. On the reviewed revision, moving the
   accepted path's middle coordinate from `1150.0` to its next larger
   representable value and replaying at the same tick changed the digest.
   Removing the NaN corner condition passed the engine library and
   track-order tests. The terrain fixture's only water corner is zero and
   the existing NaN assertion is for an input coordinate. An adjacent-float
   digest comparison and a NaN terrain corner would pin the respective
   guarantees.
   (`crates/engine/tests/track_orders.rs:418`, `crates/engine/src/track.rs:567`,
   `crates/engine/src/track.rs:753`, `crates/engine/src/track.rs:779`,
   `docs/evidence/track-orders-v1.md:31`, `docs/evidence/track-orders-v1.md:72`.)

## Verification

- Compared the client extraction with `origin/main`, which is the merge
  base. The geometric rules, thresholds, whole-draft validator and topology
  updates match after accounting for visibility and indentation. The
  extracted candidate enumeration preserves ordering, and the client keeps
  the same distance formula, pixel radius, nearest-target selection and
  gesture flow. The refusal enum adds `JoinMismatch` for submitted orders.
  When client and session start with the same network and world, a path
  emitted by the client names exact legal targets. The session resolves
  those joins to the same ends and uses the same whole-path geometry
  rules. Findings 2–4 exercise additional orders presented directly to
  the session.
  The original 27 track-tool tests are unchanged and passed. Cargo's client
  dependency tree has only `engine` and `rt3-kit`.
  (`crates/client-core/src/track.rs:75`, `crates/client-core/src/track.rs:215`,
  `crates/engine/src/track.rs:273`, `crates/engine/src/track.rs:377`,
  `crates/engine/src/track.rs:438`, `crates/engine/src/track.rs:600`.)
- The terrain adapter matches the local sampler evidence and city corpus
  reference implementation. The first horizontal value selects the column
  and the second selects the row at 92 units per cell. Bounds require a
  cell with all corners available. The height interpolation uses the same
  diagonal and `u >= v` tie, and the water predicate uses zero or NaN from
  those same three corners. The record's first two origin values are
  `+12/+16`, the design's `(x, z)` anchor. The axis mapping is right
  independently of which pieces the session selects in finding 1.
  (`crates/rt3-kit/src/cities.rs:484`, `crates/rt3-kit/src/rail.rs:534`,
  `crates/engine/src/session.rs:265`, `crates/engine/src/track.rs:521`,
  `crates/engine/src/track.rs:567`, `docs/m9-client-ui.md:228`.)
- Every `Session::apply` refusal returns before any mutation. The track
  refusal tests compare the canonical text and the full network, which is
  stronger than digest equality alone. The 30° and 0° footprint tests
  exercise both accept/refuse outcomes. Each accepted order is encoded by
  point count, ordered finite round-trip coordinates, two tagged join
  fields and the application tick. Given the same boot inputs, that order
  history determines the built network. Replay advances to each tick and
  uses `apply`. It returns an error for an invalid path. A dropped or
  altered-but-valid order returns a session whose digest the caller can
  compare with the expected digest. The slice's in-memory replay and the
  CLI's horizon-only persistence match the evidence on this point.
  (`crates/engine/src/session.rs:245`, `crates/engine/src/session.rs:630`,
  `crates/engine/src/session.rs:662`, `crates/engine/src/session.rs:870`,
  `crates/engine/tests/track_orders.rs:230`, `crates/engine/tests/track_orders.rs:385`,
  `docs/evidence/session-digest-v1.md:88`, `docs/evidence/track-orders-v1.md:103`.)
- The installed-save engine and client-core test run passed all 106 tests,
  including six doctests. Formatting, workspace Clippy with warnings denied,
  the whitespace check, the install-backed evidence check with the track
  save, and its skip regression passed. The optional save inventory and
  controlled-save comparisons skipped for lack of their separate inputs.
  In a scratch copy, omitting joins from the digest failed the digest
  test, taking the third coordinate for the track anchor failed the client
  extension test, and recording a replayed build without validation failed
  the altered-log assertion. The hosted `check` passed on the reviewed head.
  [GitHub Actions check](https://github.com/diegoami/rt3engine/actions/runs/47293248120/job/144906476938).
- The installation and save were read-only. Scratch sources, probes and
  private build outputs were removed. No emulator or oracle was started.

— GPT-6.2 Sol (gpt-6.2-sol), reviewer
Blocking findings remain.

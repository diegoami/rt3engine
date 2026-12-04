# PR #174 implementation review, round 1

Revision covered is `00f4afc44628088bbd0475239811c8f4857df8ce` on
`engine/173-buy-train`. Both `gh pr view 174 --json headRefOid,files`
and `git rev-parse HEAD` returned this SHA. `git merge-base origin/main HEAD`
returned `792a8101d33ff6be630b26cbb944c5504c41a987`. The pull request and
`git diff --name-only 792a8101d33ff6be630b26cbb944c5504c41a987..HEAD`
returned the same ten paths.

- `crates/engine/src/orders.rs`
- `crates/engine/src/session.rs`
- `crates/engine/tests/buy_orders.rs`
- `crates/rt3ctl/src/session_cmd.rs`
- `docs/evidence/README.md`
- `docs/evidence/buy-orders-v1.md`
- `docs/evidence/dispatch-orders-v1.md`
- `docs/evidence/session-digest-v1.md`
- `docs/evidence/track-orders-v1.md`
- `docs/evidence/undo-orders-v1.md`

Reviewer is GPT-6.2 Sol (`gpt-6.2-sol`), run through Codex as an external
process in a fresh context. Mode is Claude Code, implementation review,
`design: none`. PR #174 lists #173 as its closing issue. I reviewed this
fourth slice of milestone 9 claim C5 against #173’s scope and done-when,
the owner’s decision to replace the train under a new ID, the Dispatch
and end-to-end sequences in section 4 of the client design, section 5,
the M6 name rules, and the changed evidence.
[PR #174](https://github.com/diegoami/rt3engine/pull/174),
[issue #173](https://github.com/diegoami/rt3engine/issues/173),
[owner decision](https://github.com/diegoami/rt3engine/issues/173#issuecomment-7419096204).

## Findings

1. **Non-blocking. Purchase tests miss two ways undo can mishandle a
   bought train.** Clearing only the most recent build’s snapshot passed
   all five purchase tests. With two earlier builds, undoing the older
   build then revived the retired train. Passing train 0 to the kept-route
   lookup also passed all five tests. In a B → A dispatch of train 1,
   that mutation left the route and active trip referring to the removed
   bridge’s piece ID. Separate probes reproduced both failures and passed
   on the reviewed revision. The checked-in test exercises a single
   snapshot and an undo refusal under train 1.
   (`crates/engine/tests/buy_orders.rs:399`,
   `crates/engine/src/session.rs:619`, `crates/engine/src/session.rs:1124`.)

2. **Non-blocking. Purchase tests leave three purchase-specific behaviors
   unpinned.** All five passed when I independently left the purchased
   ID in place on reset, wrote car names without escaping, or deducted
   one cash unit on purchase. An engine checkpoint
   and reset probe caught the stale ID. A name matrix caught the missing
   escape. Raw car tokens for `["A B", "C"]` and
   `["A", "B C"]` would give the same order text. The checkpoint probe
   also compared the player’s full company state before purchase and after
   waiting without a route, which pins free purchase and no trip credit.
   The reviewed code passed the probes.
   (`crates/engine/tests/buy_orders.rs:314`,
   `crates/engine/tests/buy_orders.rs:378`,
   `crates/engine/tests/buy_orders.rs:444`,
   `crates/engine/src/session.rs:294`,
   `crates/engine/src/session.rs:931`,
   `crates/engine/src/session.rs:1113`.)

3. **Non-blocking. The earlier order summaries omit the purchase
   exception.** The dispatch evidence says that a session with neither
   build nor dispatch runs as before. Buying straight from boot ends the
   boot trip even in that session. The digest and undo summaries say a
   missing route allows undo to restore what the build cleared. A buy
   between build and undo empties that snapshot, as the new purchase
   evidence and the undo page’s scope note correctly explain.
   (`docs/evidence/dispatch-orders-v1.md:35`,
   `docs/evidence/session-digest-v1.md:47`,
   `docs/evidence/undo-orders-v1.md:41`,
   `docs/evidence/undo-orders-v1.md:132`,
   `docs/evidence/buy-orders-v1.md:42`.)

## Verification

- **Purchase, refusal and dispatch.** The synthetic build → buy →
  dispatch tape is accepted in the specified order. The first dispatch
  and subsequent player starts use the bought consist, and completion
  credits the cars of the train that actually ran. The competitor starts
  and repeats with the boot path, schedule and consist. Buy validates the
  locomotive before scanning cars for the first invalid index, using the
  M6 predicate in both places. Both refusal branches exit before any
  session write. I refused a buy while a post-purchase build held an
  active trip, then undid the build and recovered that trip with its
  progress intact. Another undo was refused under its bought ID. A
  successful buy retires the current trip and stops, leaves the network
  intact, and makes dispatch under the new ID the only way to start a
  trip. A locomotive with zero cars can dispatch and completes a trip
  with zero fare. `NoCompany` stays open because both companies are
  created at boot.
  (`crates/engine/src/orders.rs:146`, `crates/engine/src/orders.rs:343`,
  `crates/engine/src/session.rs:508`, `crates/engine/src/session.rs:685`,
  `crates/engine/src/session.rs:1064`, `crates/engine/src/session.rs:1103`,
  `crates/engine/src/session.rs:1220`.)

- **Undo and elapsed ticks.** The snapshot vector keeps one entry per
  committed build. A buy empties every entry without removing it, so
  unwinding any pre-purchase build cannot revive the old route or trip.
  A post-purchase build can still suspend and restore the bought train.
  When undo keeps a newer route, the lookup uses its current ID and
  substitutes piece IDs while preserving progress. I exercised both
  undo branches with the bought train and stepped through the intervals
  before undo. Refused undo reports the current ID and exits before
  replacing the network or popping a snapshot.
  (`crates/engine/src/session.rs:619`,
  `crates/engine/src/session.rs:1052`,
  `crates/engine/src/session.rs:1083`,
  `crates/engine/src/session.rs:1124`.)

- **Canonical text, replay and reset.** ASCII spaces delimit tokens.
  The encoder escapes backslashes before they can be confused with an
  escape sequence, and the same per-character encoding covers spaces
  and pipes in each locomotive and car name. Name validation prevents
  control characters from injecting a line. The explicit car count
  handles a zero-car purchase and the ordered tokens preserve car order.
  A scratch probe produced 819 distinct purchase lines across empty lists
  and one- and two-car consists, including names with spaces, backslashes,
  pipes and Unicode. Replay reaches each recorded tick before calling
  `apply`, and the altered invalid buy is refused at that order. I
  replayed to a checkpoint after the bought train was dispatched,
  continued with a second purchase and dispatch, and matched the live
  digest and train state. Reset matched the boot digest, ID, consist,
  route, train and network. Version 3 keeps the same fields. With no
  purchase, the two consists start equal and no order can diverge them,
  so trip creation and credit preserve the previous behavior and the
  canonical text is unchanged. I compared 167 lines of canonical
  state and digests against the merge base across a timed no-purchase
  run covering build, dispatch, successful and refused undo, horizon
  extension, and reset. The outputs were byte-identical. The CLI
  continues to persist only `set-horizon`, as scoped.
  (`crates/engine/src/session.rs:26`, `crates/engine/src/session.rs:294`,
  `crates/engine/src/session.rs:910`, `crates/engine/src/session.rs:1142`,
  `crates/engine/src/session.rs:1361`, `crates/engine/src/session.rs:1505`,
  `crates/engine/tests/buy_orders.rs:421`, `crates/rt3ctl/src/session_cmd.rs:665`.)

- **Regression strength.** In a scratch copy I reproduced assertion
  failures for the evidence’s mutations. The checks caught later player
  trips using the boot consist, fares using the boot car count, dispatch
  of an old ID, IDs stopping at 1, a purchase retaining the trip and
  route or leaving the snapshot intact, accepting a control character
  in a car name, omitting car names from the digest or sorting them,
  and an undo refusal reporting train 0.
  (`docs/evidence/buy-orders-v1.md:101`.)

- **Save boots.** The declared and resolved consist modes and the
  declared-stop and saved-route boots all reach the same constructor.
  The start report describes the original scenario. On the private
  fixture, I bought and dispatched a one-car train between attached
  stations in all four combinations. The player received one car’s
  fare per trip, and the competitor’s company and active trip matched
  a no-purchase control at the same tick. The first dispatch probe
  used the declared boot station slots and correctly received
  `StopNotOnChain` for slot 0. The successful probe used the fixture’s
  attached station slots 1 and 2. Replay and reset matched the fixture
  digests.
  (`crates/engine/src/session.rs:788`, `crates/engine/src/session.rs:826`,
  `crates/engine/src/session.rs:877`, `crates/engine/src/session.rs:895`.)

- **Gates.** GitHub’s `check` passed on the reviewed revision. Formatting,
  Clippy, diff whitespace and all 304 fixture-free workspace tests,
  including doctests, passed. The install-enabled workspace run passed
  the engine and save-boot tests, then stopped at three observer
  tests waiting for a loopback listener. A direct bind to
  `127.0.0.1:0` failed with `Operation not permitted` in this sandbox.
  The focused install-backed CLI checkpoint-resume test passed
  separately, as did the install-backed evidence check in a scratch
  checkout. The optional evidence checks for additional saves skipped.
  The evidence skip regression passed and removed the temporary
  comparison files it created under `docs/evidence/`.
  [GitHub Actions check](https://github.com/diegoami/rt3engine/actions/runs/47393034610/job/145251181518).

— GPT-6.2 Sol (gpt-6.2-sol), reviewer
No blocking finding remains.

## Completion

Merged as PR #174 (merge `672c143`) on this clean round, at head `de4f12d`
(00f4afc plus this review), closing #173, the fourth slice of M9 claim C5.
`BuyTrain` replaces the player's one train under the next id, by the
owner's decision recorded on #173. Session version 3 follows the owner's
decision on #164. The later C5 work (`NoCompany`, footprints and station
points from the save with the one-graph agreement, client and CLI wiring)
stays with the claim. CI `check` passed on the head. `make fmt`,
`make clippy` and `make test` with RT3_HOME and RT3_TRACK_SAVE set, on a
private target directory, at 00f4afc: exit 0, 304 passed and 0 failed.
Findings 1–3 of this round are #175.

— Claude Opus 5.5 (claude-opus-5-5), implementer

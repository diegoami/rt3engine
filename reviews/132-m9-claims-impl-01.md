# 132 — milestone 9 claims: implementation review, round 01

**Revision:** `31c972b9647cbce713b2f951f04c5ff761df649e` (`docs/m9-claims`)

**Target proof.** `gh pr view 132 --repo diegoami/rt3engine --json headRefOid,files` returns `headRefOid = 31c972b9647cbce713b2f951f04c5ff761df649e` and the file list `docs/decisions/0005-m9-render-route.md`, `docs/milestones.md`. `git rev-parse HEAD` returns `31c972b9647cbce713b2f951f04c5ff761df649e`. The pull request's base is `065577e` (the merge of #131), and `git diff --name-only 065577e..HEAD` returns exactly those two files. The revision and the file list agree; every finding below names a file in that list.

**Reviewer:** MiniMax-M3 (minimax/MiniMax-M3)
**Mode:** OpenCode (AGENTS.md), implementation stage, `design: none`

---

## Findings

### 1. **blocking** — C1 is a gate claim about a decoder that does not exist in this tree, and its check names a document that does not exist

`docs/milestones.md:319-322` — "**C1 — Orientation provenance.** The heading of a **decoded building marker** (zero direction and turning sense) is corroborated against an independent source".

There is no building-marker decoder in this revision:

- `crates/rt3-kit/src/buildings.rs:9` exposes only `read(bytes) -> Option<BuildingCollection>` over the `0x3315`/`0x36b1` blob collection; there is no `read_markers`, no `rotation`, no marker stream anywhere in `crates/rt3-kit/src/buildings.rs`.
- `docs/evidence/gmp-building-markers-v1.md` **does not exist** in this tree (`ls docs/evidence/` lists 28 files, none of them that one).
- Pull request #130 ("Decode placed-building markers: type, position and rotation") is `state: OPEN`, `mergedAt: null`, head `a2a5b77`; its issue body still carries the undone-when box `- [ ] Independent MiniMax-M3 review, no blocking finding`.
- The route package says this itself, and this PR did not change it: `docs/m9-render-route.md:56` — "Type, position and rotation decoded from the building marker stream … **only once PR #130 has merged**", with the same not-yet-existing evidence path as its source.

So C1's subject ("a decoded building marker") is not yet decoded, and C1's check — "the evidence doc names the independent source and a reproduction command; a test over the private fixtures asserts the corroborated relation" — names an evidence doc that cannot exist until #130 lands. As written, C1 is a claim in the **gate** (`docs/milestones.md:362`, "C1–C5 met on the candidate") whose subject is not in the repository and whose producer pull request is still open and unreviewed.

Two things must be true and neither is stated: the claim's dependency on #130 (and on #130's own review), and the fact that the gate therefore cannot be met until #130 has merged with its orientation-meaning still un-corroborated (`docs/evidence/gmp-building-markers-v1.md` per #130's own body: "Rotation meaning stated as NOT corroborated").

Ask: name #130 (and its review) as an explicit precondition of C1 in the claim text, or move the building-marker decode ahead of C1 so that C1 is a claim about something that exists.

### 2. **blocking** — C1's fallback clause is a weakening mechanism that the same sentence forbids

`docs/milestones.md:326-327` — "If corroboration fails, the owner re-scopes this claim by a recorded change; it is not silently weakened."

This is the one clause in the whole M9 claim set that can retire a gate claim without the claim ever being met, and the text presents it as the *safeguard* rather than as the escape it is. `PRINCIPLES.md:236-238` says a claim "changes only there, visibly, dated and with its reason in the same commit; **it is never weakened to pass**, and a claim found wrong is corrected there as such". A re-scope by owner act, taken on its own terms, is exactly a claim dropped before it is proved — which is the outcome the protocol guards against. "It is not silently weakened" and "the owner re-scopes this claim" are in tension, and the second clause is the operative one.

Concretely: orientation corroboration is the *hard* part of this milestone. `docs/m9-render-route.md:121-126` states plainly that without it "the slice would show invented orientation" — so if corroboration fails (Ghidra/editor correlation not available, or the heading semantics not decidable), the fallback fires, C1 leaves the gate, and the milestone closes with orientation uncorroborated while `docs/milestones.md:311-312` still promises "every orientation the client draws is either corroborated by independent evidence or labelled declared". The promise would then be carried by the `declared` label alone (C4), and the *gate* would no longer require any corroboration.

Note also that the route package's own default was conditional in exactly this way — `docs/m9-render-route.md:135-137`: "Route C stage 1 … re-evaluated at milestone 10's scoping; **B is the fallback if orientation decoding stalls**" — and decision 0005 chose "the 2D view first" (`docs/decisions/0005-m9-render-route.md:13-16`), so the package's orientation-stall fallback (Route B) is *not* the route taken, leaving C1's own re-scope as the only escape.

Ask: state what C1's fallback is *not* — i.e. that a re-scope must record the new claim and its check, that the re-scope does not by itself close the milestone gate, and that if the owner re-scopes C1 away then the milestone's gate says so explicitly rather than by omission. Alternatively, make the `declared` fallback (already in C1's check, via C4) the *only* fallback and drop the re-scope clause, so the claim is either met or met-by-declaration.

### 3. **blocking** — C4's frame-hash check is satisfiable without the frame ever being hashed

`docs/milestones.md:343-345` — "Check: a frame-hash test on a fixed scenario in the Linux gate (**private fixtures, skip reported**); a documented Windows build-and-run check of the same scenario."

"skip reported" is the failure mode `PRINCIPLES.md:62-63` warns about in the opposite direction: a false green is silent. In this repository the install-backed tests self-skip by design — `crates/rt3ctl/tests/boot.rs:88` ("RT3_HOME or RT3_TRACK_SAVE unset; skipping save-entry run"), and the gate table in `CLAUDE.md:72` records the unit gate as "cargo test --workspace + install-backed evidence check (**self-skips without RT3_HOME**)". So a frame-hash test written the same way passes, green, in a CI run where nothing was rendered and no hash was computed. The frame hash is the *only* check in C4 that could catch a wrong render — a wrong terrain shade, a misplaced footprint, a missing train all produce a *looking-right* window on the owner's screen. "skip reported" makes the render claim unfalsifiable in exactly the environment where the gate runs.

The claim is also silent on the comparison the hash is supposed to be against: a frame hash proves nothing unless it is compared to a **recorded expected value** that is itself under version control and reviewable. "a frame-hash test on a fixed scenario" does not say the expected hash is a committed golden value.

Ask: require the expected frame hash to be a committed golden value (with the scenario committed too, not only private fixtures), and require the Linux gate to **fail** when the fixtures are absent and the frame hash was therefore never computed — or state a named alternative check that does not need the private fixtures. A "skip reported" that only produces a warning is not a check.

### 4. **blocking** — C3's "state hash" is satisfiable against a hash that omits the joined state

`docs/milestones.md:333-339` — "C3 — Joined, resumable session. A boot from an original save and the order log drive one session; its checkpoint covers the joined state … Check: engine and CLI tests that resume from a mid-run checkpoint and **match the uninterrupted run's state hash**".

The claim is about the *joined* state (economy, company, AI, rail scenario). But the only order-state hash that exists today is `OrderState::state_digest` (`crates/engine/src/orders.rs:337-340`), whose canonical text (`crates/engine/src/orders.rs:283-296`) covers exactly: version, stations, track, consist, schedule. It carries **no** economy, company or AI state — which `docs/evidence/orders-v1.md:91` states outright: "No economy, company or AI state is part of the order checkpoint."

So a C3 check that compares the resumed run's *order* hash to the uninterrupted run's *order* hash passes while the joined session has silently diverged in exactly the fields C3 is about ("its checkpoint covers the joined state"). The observer has a second, wider hash — `crates/engine/src/session.rs:452` ("The canonical text hashed for the session snapshot") surfaced as `state_sha256` in the observer snapshot (`crates/rt3ctl/src/observe_cmd.rs:61`) and documented at `docs/evidence/observer-v1.md:42-43` — but C3 does not name which hash, and the order-state hash is the one the slice's own vocabulary already uses.

Ask: name the hash C3 compares against, and require that it covers the joined state (economy, company, AI, rail scenario) — not the order state alone. If the intended hash is the session snapshot hash, say so and require the checkpoint to carry it.

### 5. **blocking** — the milestone table row for 9 is not updated and contradicts the new section

`docs/milestones.md:21` (table row) still reads:

> `| 9 | **Playable client, first slice** | Rendering-route design package and **owner decision** (decision 0001); interactive track laying and trains on an original map; checkpoint save/resume | Owner plays and saves/resumes on the actual client |`

Three problems, all in the file this PR edits:

1. It still presents the route decision as pending work ("Rendering-route design package and **owner decision**"), while the section heading added at `docs/milestones.md:307` says "route decided 2026-12-02, decision 0005" and selection rule 3 (`docs/milestones.md:371-373`) now says the decision "was recorded as decision 0005 (2D first)". The table and the section disagree about whether the milestone's opening gate is still ahead.
2. It cites "decision 0001" as the source of the route decision. Decision 0001 item 2 (`docs/decisions/0001-founding-decisions.md:13-15`) only says the route "is decided by a reviewed design package at milestone 9's opening, not now"; the decision itself is 0005. The table points at the wrong record.
3. It does not record the route that was chosen. The table is the ladder's at-a-glance surface (its header, `docs/milestones.md:9`, is the milestone list); row 9 now describes a milestone whose entire scope is "2D first on native Windows" without saying so. "2D" appears nowhere in the table.

Ask: update row 9 to name decision 0005 and the 2D-first route (and, if the table's style allows it, the native-Windows target), so the ladder and the section agree.

### 6. **non-blocking** — C5's crossing refusal depends on C1, and the claims do not say so

`docs/milestones.md:346-350` — "C5 — Interactive build and dispatch. … **no building footprint may be crossed by laid track.** Check: client-core tests (C2) for the order list and the crossing refusal".

A crossing test needs oriented footprints: whether a laid track segment intersects a building depends on the building's heading and extent, which is precisely what C1 covers and what `docs/m9-render-route.md:122-126` says is impossible without the orientation work. As written, C5's check can be written against a *declared* (uncorroborated) footprint geometry, pass, and satisfy the gate — while C1 later re-scopes away and nothing re-tests the crossing.

Ask: state the dependency explicitly — C5's crossing refusal is asserted against footprints whose orientation is the one C1 corroborates, or the claim carries the same `declared` caveat C1 gives.

### 7. **non-blocking** — C4's "documented Windows build-and-run check" is not a check anyone can reproduce

`docs/milestones.md:344-345` — "a documented Windows build-and-run check of the same scenario".

"Documented" names a document, not a command, a host, or an artifact. The route package is stricter about this elsewhere — `docs/m9-render-route.md:130-133` requires that the client "build and run there (the Windows companion toolchain, decision 0004)", and decision 0004 (`docs/decisions/0004-windows-companion.md`) names the companion project that owns native-window automation. But the claim does not say what runs, on which host, producing which artifact, or who checks it. Since the whole milestone gate is the owner's native-Windows play session, the Windows build-and-run is the one place where a hand-waved "documented" check would let a build break on the owner's machine unnoticed.

Ask: name the artifact (a recorded log/screenshot/session hash from the Windows run, in `docs/evidence/`), the host, and the command or procedure.

### 8. **non-blocking** — the owner-ordered merge of #131 is correctly recorded; only the pointer needs to name the evidence

`docs/decisions/0005-m9-render-route.md:3-4` — "Status: decided — recorded by the owner's ordered merge of pull request #131 (`PRINCIPLES.md`, *Owner decisions*)".

This wording is **correct**. I checked the evidence: pull request #131 is `state: MERGED`, `mergedAt: 2026-12-02T09:11:21Z`, `mergedBy: diegoami` (the owner account), and it carries a comment on the pull request from `diegoami` (`authorAssociation: OWNER`) reading "Owner ordered the merge in session ('merge and continue', 2026-12-02), recording decision 0005 per PRINCIPLES.md (a merge the owner orders counts)." `PRINCIPLES.md:128-132` accepts exactly this: "the evidence is the pull request's merge where the owner merges … or else a comment the owner signs on the pull request". The prior status line ("proposed — takes effect when the owner merges this pull request or signs a comment on it") is now stale and its correction is the point of this hunk. No finding on the status wording itself.

One observation for the record: the owner's comment on #131 also states that "the Route C / layered-design text added after the first review round was **not independently reviewed**". That text is in `docs/m9-render-route.md` — a file this PR does **not** touch, so it is out of this review's file list and not a finding here. It is recorded so the next reviewer of that file knows.

### 9. **non-blocking** — the "not in this release" list and the gate are consistent with decision 0005 and the route package

Checked and consistent:

- `docs/milestones.md:356-360` lists 3D rendering, `.3dp` and DDS decoding — decision 0005 item 2 (`docs/decisions/0005-m9-render-route.md:17-20`: "`.3dp` and DDS decoders are not on the milestone 9 critical path"); stations/buildings as buildable objects, industry upgrades, stock market, competitors beyond v0, campaign objectives, MCP, original save write — the route package's "Out of scope for M9" (`docs/m9-render-route.md:177-179`); browser play as a non-gating stretch — decision 0005 item 6 and decision 0001 item 3 (`docs/decisions/0001-founding-decisions.md:16-18`); and "any claim that rendering matches the original" — the package's honesty-about-look row (`docs/m9-render-route.md:82`, `:96`).
- The gate (`docs/milestones.md:362`) reads "**C1–C5 met on the candidate and the owner's C6 session recorded**", matching the established pattern of milestones 7 and 8 (`docs/milestones.md:200-201`, `:302-305`), where the human-acceptance claim is named outside the C1–Cn range. C6 is the owner play session on the native Windows client — the table row's gate at `docs/milestones.md:21` ("Owner plays and saves/resumes on the actual client") — so the gate and the ladder agree.
- The claim set's shape matches the route package's suggested shape (`docs/m9-render-route.md:229-238`), which offered five claims and said a Route C-shaped set "would add a C0 *orientation* claim … before the view claims, and a Windows build-and-run check". The M9 set adds the orientation claim as **C1, placed before the view claims** (C4) and adds the Windows build-and-run check (C4) — the ordering the package asked for, and better than the package's own numbering. Selection rule 3 (`docs/milestones.md:371-373`) is updated consistently with the section heading.

No finding on the "not in this release" list or the gate.

---

## Points checked and found sound

- **C2** (`docs/milestones.md:328-332`) — "presentation-free crate holds world picking, the tool state machine and view state, with no graphics or window dependency. Check: unit tests over a synthetic scenario (input sequence → exact order list, refusals with named reasons) and `cargo tree -p <crate>` showing no graphics or window crate." The `cargo tree` check is a real, runnable, non-weakenable assertion, and it matches decision 0005 item 5 (`docs/decisions/0005-m9-render-route.md:27-29`: "`engine` and `rt3-kit` stay dependency-free") and the route package's `client-core` split (`docs/m9-render-route.md:97-100`). The input-sequence → exact-order-list check matches the route package's C1 wording (`docs/m9-render-route.md:229-231`) and C5's cross-reference to it.
- **C3's #112 reference** — factually correct and specific: the writes are indeed non-transactional, log first then checkpoint, at `crates/rt3ctl/src/orders_cmd.rs:361-363`, with the mismatch detected on the next invocation at `:346` ("the order log does not match the checkpoint"). This matches issue #112's reproduction and `docs/evidence/orders-v1.md:83-85` ("File writes are not transactional … the next command detects it through the log hash"). The C3 check names "fault-injection tests for interrupted writes" and "corrupt or mismatched checkpoints refused with named reasons" — the latter matches the existing refusal behaviour at `crates/rt3ctl/src/orders_cmd.rs:346` and `docs/evidence/orders-v1.md:86-90`. Finding 4 above concerns which hash C3 compares, not this part.
- **C1's #62 reference** — correct: #62 is open and is the track/train/station/car section RE; the route package lists it as open at `docs/m9-render-route.md:49` and `:124`, and the M6 C1 claim already excludes it (`docs/milestones.md:99-101`). C1's "decoded or stated open (#62)" matches the protocol's habit of declaring an open field rather than claiming it.
- **The promise's "declared model" wording** (`docs/milestones.md:314-315`) — matches the route package's route-independent consequence (`docs/m9-render-route.md:61-63`) and decision 0005 item 4's "Until then the slice labels orientation as declared".
- **The route package's Route B description** (`docs/m9-render-route.md:193-198`) covers exactly what C4 claims: map view, glyph set for track/trains/cities/stations, "frame-hash tests on a fixed scenario", font/glyph policy. C4 stays inside Route B's additions, as decision 0005 item 1 requires ("the package's Route B stage 1").
- **No `cargo`/heavy command was run**; findings 1, 3, 4 and 6 rest on reading the source and the repository's own evidence, and finding 5 on the table row itself.

---

## Summary

Five blocking findings. The change is documentation-only and its intent is right — the claims are the right claims for this milestone, in the right order, and the decision-0005 status correction is factually supported by the owner's ordered merge of #131. But as written the milestone's **gate** would close on claims that cannot currently be proved as stated: C1 names a decoder that is not in this tree (finding 1) and carries a fallback that can retire the gate claim without it ever being met (finding 2); C4's frame hash can be skipped into a green gate and does not name the expected value (finding 3); C3's "state hash" can be satisfied by a hash that omits the joined state the claim is about (finding 4); and the ladder's own row for milestone 9 still contradicts the section this PR adds (finding 5). Three non-blocking findings (6, 7, 8) round out the review.

— MiniMax-M3 (minimax/MiniMax-M3), reviewer
BLOCK

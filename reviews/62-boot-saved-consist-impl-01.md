# Review — PR #115, boot with a saved consist on request (#62), round 1

- **Revision reviewed:** `966fac881578c25e177443751e646c3019d0b2e0` —
  "Boot with a saved consist on request (#62)", the head of pull request #115
  (`feat/62-boot-saved-consist`, base `main`).
- **Files checked** — the pull request's file list, from
  `gh pr view 115 --repo diegoami/rt3engine --json headRefOid,files`, matched
  the local diff from the merge base exactly:
  - `crates/engine/src/session.rs`
  - `crates/rt3-kit/src/typed.rs`
  - `crates/rt3ctl/src/boot_cmd.rs`
  - `crates/rt3ctl/src/company_cmd.rs`
  - `crates/rt3ctl/src/main.rs`
  - `crates/rt3ctl/tests/boot.rs`
  - `docs/evidence/save-entry-v1.md`
  - `docs/evidence/typed-formats-v1.md`
- **How the target was shown.** `gh pr view 115 --repo diegoami/rt3engine --json
  headRefOid,files` reported `headRefOid =
  966fac881578c25e177443751e646c3019d0b2e0` and exactly the eight files above.
  The detached worktree's `HEAD` is that same sha (`git rev-parse HEAD` →
  `966fac881578c25e177443751e646c3019d0b2e0`), and `git diff --name-only
  0f7bc6775e4e88ae0015963a981df36cae54f494..HEAD` printed the same eight files
  in the same order. The revision held equals the named target and the file list
  equals the change's file list, so this is the right tree.
- **Reviewer:** MiniMax-M3 — display name **MiniMax-M3**, model id
  **`minimax/MiniMax-M3`**.
- **Tool that ran me:** OpenCode (this session, `minimax/MiniMax-M3`).
- **Mode:** OpenCode change review; the project slot records `design: none`, so
  the implementation review alone decides. Round 1 of the implementation stage.
- **Reviewer substitution (owner-directed).** `AGENTS.md:14` and `CLAUDE.md:47`
  name `opencode-go/gpt-6-luna#high` as the reviewer of each change. The owner
  directed this review to MiniMax-M3. The substitution is recorded here as the
  protocol requires (*Fallback*, `PRINCIPLES.md`); the assignment table in
  `AGENTS.md` is unchanged by this review, because amending a harness file is
  its own change and takes its own review. The invariant the table protects
  still holds: the implementer is `zai-coding-plan/glm-5.3` (GLM family) and
  this reviewer is of a different family. I took no part in the implementation
  and hold no context from it.

## What the change does

The opt-in `--saved-consist` mode for `rt3ctl sim boot`:

- `crates/rt3ctl/src/boot_cmd.rs` — the `--saved-consist` flag; the
  `load_saved_consist` resolution of the save's ordered vehicle chain against
  the installed catalogue; the kind constants; the text block; the JSON
  `consist` object; and the `add_saved_consist` report rewrite.
- `crates/engine/src/session.rs` — the new public
  `Session::from_save_with_resolved_consist`, and the extraction of the shared
  `start_from_save` helper out of `from_save`.
- `crates/rt3-kit/src/typed.rs` — the corrected `CarType::flag` doc comment,
  and the new catalogue-binding assertion in
  `parses_every_shipped_typed_file`.
- `crates/rt3ctl/src/company_cmd.rs` — `load_consist_catalogue`, split out of
  `catalogue_consist` so both the declared and the saved path read the same
  catalogue.
- `crates/rt3ctl/src/main.rs` — the flag named in the usage line.
- `crates/rt3ctl/tests/boot.rs` — the new CLI test
  `boot_uses_the_saved_consist_on_request`.
- `docs/evidence/save-entry-v1.md`, `docs/evidence/typed-formats-v1.md` — the
  new "Optional saved consist" section and the corrected `.car` kind note.

## What I verified

**The target.** The remote head, the detached local `HEAD` and the eight-file
diff agree, as recorded above. The working tree is clean against that sha.

**The catalogue binding, including the measured flag correction.** The change
corrects `docs/evidence/typed-formats-v1.md`, which had attributed the `.lco`
reference in a `.car` record to stored `flag == 1`. I did not take the
document's word for it; I parsed the 145 installed `Data/EngineTypes/*.car`
files myself, reading `version` at 0, `flag` at 4, `display_name` at 12,
`lco_ref` at 72 and `id_name` at 132, and compared each `lco_ref` against the
stem of every installed `.lco` filename. The measurement:

- 145 `.car` files, every one version 1002; 66 installed `.lco` files.
- Exactly **66** `.car` records have an `lco_ref` that resolves to an
  installed `.lco` filename stem, and **all 66 store kind 2**.
- The other **79** records have no resolvable `.lco` reference; their kinds
  are 1 (37), 3 (33), 0 (4), 4 (4) and 5 (1).
- The old claim `resolves == (flag == 1)` holds for **0** records and is
  violated by **103**. The new claim `resolves == (flag == 2)` holds for
  **145 of 145** with **0** violations.

So the correction is right in substance and in both of its numbers (66 and 79),
and the new assertion in `typed.rs` is the same measurement written as a test.
It is a two-directional check, so it would catch a `.car` whose kind drifted
away from its reference as well as a reference that stopped resolving. The
doc's "48 further files (`.cgo`, `.cct`, …)" is also exact: 259 files in the
directory, 145 `.car`, 66 `.lco`, and 48 others (37 `.cgo`, 11 `.cct`).

The correction is dated and attributed to the record it amends ("Correction
dated 2026-12-01"), as a corrected record should be. The `CarType::flag` doc
comment now says what the field is ("Catalogue kind. Shipped locomotive
descriptors use 2 and reference an installed `.lco` file.") instead of the
false claim that 1 means the record references a `.lco`.

**The saved chain.** I read the fixture's saved vehicle chain with the
repository's own pre-existing decoder — `rt3ctl save inspect --consist --json`,
a path this pull request does not touch — so the ground truth is independent of
the new code. It gives exactly one train with four vehicles in order
`PlanetL`, `PlanetT`, `FlatA`, `BoxA`, four car records and one train record.
I also confirmed the chain's structure in the raw bytes: the train record's
first-car link at `+0x41` points at slot 1, each car record's next-vehicle
link at `+0x352` runs 1 → 2 → 3 → 4, and the last link is `0xFFFF`. The
report's `vehicle_type_ids` order and the engine's use of that order are
therefore the save's own front-to-back order.

**The engine's use of the saved ordinary car count.** The tender is accounted
for separately and does not become an ordinary car. `load_saved_consist`
(`crates/rt3ctl/src/boot_cmd.rs:425-436`) strips a leading kind-3 tender from
the trailing vehicles and keeps only kind-1 records as cars; `Consist::cars`
therefore holds `["Flatbed", "Boxcar"]` and `Consist::car_count()` is 2. The
fare rule is `rules.fare_per_car_trip * consist.car_count()`
(`crates/engine/src/company.rs:242` and `crates/engine/src/session.rs:369`),
so the saved-consist run charges 2 × 250 = 500 per trip where the declared
four-car run charges 4 × 250 = 1000. I confirmed the count arithmetic against
the engine's own API rather than by reading it alone. The reported
`locomotive` is `PlanetL`, resolved by matching the lead `.car` record's
`lco_ref` ("Planet Loco") against the installed `.lco` filename stem and
reading the name from that `.lco` header — the same string the save's own type
key carries.

**The declared default compatibility.** I built the merge base
`0f7bc6775e4e88ae0015963a981df36cae54f494` in a separate worktree and
compared its `rt3ctl sim boot` output against the candidate's on the same
fixture, for all four default flag combinations. Every stdout and stderr pair
is byte-identical: text (2877 bytes), `--calendar` text (3524), `--json`
(6299) and `--calendar --json` (7331). The default path still routes through
`catalogue_consist` and `Session::from_save` with the `save_matches_consist`
count check intact (`boot_cmd.rs:217`, `boot_cmd.rs:226`); only the opt-in
branch is new. The candidate's declared end digest is
`f29f3e81312fd560abf3fb07ba5fc3ff2c5e5e25472310a1454bdb0cd18e2bea`, the same
value the earlier save-entry review pinned and the merge base produces today.

**The opt-in report is honest.** With `--saved-consist --json` the report
carries a `consist` object with `source: "save"`, the locomotive, the ordinary
cars, the ordered vehicle type ids and the tender id; the `declared` object
no longer carries `locomotive` or `cars`; and the `consist_types` gap is
dropped, while every other gap is retained unchanged. The text mode prints
`saved consist PlanetL [Flatbed, Boxcar] vehicles [PlanetL, PlanetT, FlatA,
BoxA]`, which matches what I read from the save. The flag composes with
`--calendar`, and the two compose in one run. Nothing in the opt-in output
claims more than the run does: the divergence list in `save-entry-v1.md` is
explicit that the default run still uses declared cash, relative time, cargo
state and train composition.

**The refusals.** The opt-in path refuses before any report is printed. I
rebuilt a copy of the fixture with a vehicle's saved type key corrupted and
confirmed the refusal directly: exit 1, empty stdout, stderr
`rt3ctl: unknown or ambiguous saved vehicle type "XlanetL"`, while the same
damaged save still boots under the default rule with exit 0. The
`invalid saved train consist` refusal for a broken train link, and the
"exactly one train" and "every vehicle must belong to the train" refusals,
follow the same shape: the resolution sits ahead of the report in
`load_saved_consist`, and the error path returns before the text and JSON
prints. The count rule is enforced twice over — `from_save_with_resolved_consist`
requires `cars + 1 + tender == car records` with exactly one train
(`crates/engine/src/session.rs:218-223`), which is the saved-path equivalent of
the declared path's `save_matches_consist`.

**The two required tests**, run with the inherited `RT3_HOME` and
`RT3_TRACK_SAVE`:

- `cargo test -p rt3ctl --test boot boot_uses_the_saved_consist_on_request` →
  `ok` (1 passed, 0 failed, 9 filtered out).
- `cargo test -p rt3-kit parses_every_shipped_typed_file` → `ok`
  (`typed::tests::parses_every_shipped_typed_file ... ok`).

The full `crates/rt3ctl` boot suite passes (10 tests), as do `engine` and
`rt3-kit` (82 tests in `rt3-kit`). `cargo fmt --all -- --check` is clean and
`cargo clippy -p rt3ctl -p engine -p rt3-kit --all-targets -- -D warnings` is
clean.

**The red-test control, and where it falls short.** The pull request claims
that "Forcing the old four-car fare count makes the assertion fail", with the
evidence `assertion 'left != right' failed`. I reproduced the mutation
family against the candidate, each on a clean tree with its own target
directory, and confirmed each mutation actually took effect before trusting
its result:

| mutation | what it changes | result |
|---|---|---|
| saved path charges four vehicles as ordinary cars | the reported car names | **red** at `boot.rs:364` |
| saved path uses the declared four-car catalogue consist | the reported car names and the fare | **red** at `boot.rs:364` |
| tender counted as an ordinary car | the composition | **red** at `boot.rs:364` |
| saved path charges the old four-car fare count, names unchanged | **the fare only** | **green** |
| saved path's fare per car doubled, names unchanged | **the fare only** | **green** |

The last two are the finding below. The other three are caught, because a
wrong *composition* shows up in the reported `consist` object, which the test
asserts exactly.

## Findings

### 1. `crates/rt3ctl/tests/boot.rs:393-396` — blocking: the fare the saved consist charges is never pinned, so a regression to the old four-car count passes the test

The new test asserts that the opt-in run and the declared run differ:

```rust
assert_ne!(
    report["end"]["state_sha256"],
    declared["end"]["state_sha256"]
);
```

That is a *relative* assertion between two runs. Nothing in the change pins
the saved-consist run's own digest, and the report exposes no cash, revenue
or trip count that would pin the fare directly — I enumerated every numeric
field of the opt-in report and the fare is observable only through
`end.state_sha256` (`crates/engine/src/session.rs:405-433` puts the companies'
cash, revenue, costs and trips into the hashed state line).

Because the assertion is relative, mutating the fare on *both* paths keeps the
two runs different and leaves the test green. I built that mutation: in
`Session::from_save_with_resolved_consist` the fare per car is doubled, so the
saved path charges four cars' worth while still reporting two ordinary cars.
The test passes. The mutation is not invisible — the saved-consist end digest
moves from `51d0cabe382bcbbbf30bf93d1291814af8db46eb37314387f0c7432343978248`
to `91fca456ebf2fc6c18ccbdf7d0f6abec71397f07ad9aeeafcc5686063c5299fc` — but
no assertion reads that value.

The sharper form of the same gap: mutating the fare so the saved path charges
the old four-car count makes its digest
`f29f3e81312fd560abf3fb07ba5fc3ff2c5e5e25472310a1454bdb0cd18e2bea`, which is
*exactly* the declared run's digest on the pristine tree. The mutated saved
run is then indistinguishable from the old four-car behaviour by digest alone,
and the test still passes.

The engine's own suite does not cover this either. `from_save_with_resolved_consist`
is a new public API with no test in `crates/engine/tests/`; the only coverage
is the CLI test above, whose fare-bearing assertion is relative. The engine's
existing golden digests pin the *declared* path
(`crates/engine/tests/session.rs:391`, `:398`), so a mutation of the declared
path is caught, but the saved path is not covered by any absolute assertion.

Why this is blocking rather than a preference: the change's whole point is
that the saved consist, and specifically its ordinary-car count, is what the
run charges. The code does that today — I verified it, and the engine's
behaviour is correct — but the change's own verification does not hold it.
The pull request's done-when item asserts "Forcing the old four-car fare count
makes the assertion fail", and that claim is not true of the fare: the
mutation that reproduces the old four-car fare count is green. A reviewer
cannot confirm the central claim from the change's evidence, and a later
regression to the old count would merge green.

The fix is small and belongs to this change: pin the opt-in run's end digest
to the value the saved consist produces
(`51d0cabe382bcbbbf30bf93d1291814af8db46eb37314387f0c7432343978248` for the
populated fixture at 24 months with the fixture's stations), and keep the
relative `assert_ne!` as well. An absolute digest pins the fare, the costs,
the trips and the movement rules together, which is exactly the strength the
prior save-entry review relied on when it pinned the declared digests
(`reviews/85-save-entry-impl-02.md`). A `crates/engine/tests/` case for
`from_save_with_resolved_consist` that pins its own start and end digests
would cover the new API directly, where the CLI test cannot see it.

### 2. `crates/rt3ctl/tests/boot.rs:405-417` — non-blocking: the broken-link refusal is asserted only for one of the two damaged saves' modes

The test damages the fixture's train link by zeroing the four bytes at the
train record's `+0x41` first-car link, then asserts that `--saved-consist
--json` exits 1 with empty stdout and the message "invalid saved train
consist", and that the default `--json` run on the same damaged save still
succeeds. That is the right control and it holds — I confirmed the default run
on the damaged save still boots with exit 0.

It is worth noting for the record that this is a *link* damage, not a
*type-key* damage: the damaged save still decodes as a chain, so the
"unknown or ambiguous saved vehicle type" refusal is not exercised by this
test at all. I exercised that refusal separately by corrupting a vehicle's
saved type key, and it behaves correctly (exit 1, empty stdout, a message
naming the unknown key), but the change's own test does not cover it. This is
not blocking — the refusal exists, is reachable and is correct — but a
type-key case would make the opt-in refusal surface complete in the test
rather than only in my notes.

## Scope discipline

The change is confined to the pull request's file list. It adds no runtime
dependency, touches no original game bytes, and reads the save and the
installed catalogue read-only. The catalogue is read through the same
`load_consist_catalogue` helper the declared path already used, split out
rather than duplicated. The change reuses the existing decoded chain
(`rt3_kit::rail::train_consists`) rather than decoding the vehicles a second
time.

— MiniMax-M3 (minimax/MiniMax-M3), reviewer
BLOCK

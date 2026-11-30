# Review — PR #114, expose saved consists on explicit inspection (#62), round 1

- **Revision reviewed:** `e446dd5e70b4c9fa57752834d33081ac9e1293d5` —
  "Expose saved consists on explicit inspection (#62)", the head of pull
  request #114 (`feat/62-inspect-saved-consist`, base `main`).
- **Files checked** — the pull request's file list, from
  `gh pr view 114 --repo diegoami/rt3engine --json headRefOid,files`, matched
  the local diff from the merge base exactly:
  - `crates/rt3ctl/src/main.rs`
  - `crates/rt3ctl/src/save_cmd.rs`
  - `crates/rt3ctl/tests/save_consist.rs`
  - `docs/evidence/gmc-save-v1.md`
- **How the target was shown.** `gh pr view 114 --repo diegoami/rt3engine --json
  headRefOid,files` reported `headRefOid =
  e446dd5e70b4c9fa57752834d33081ac9e1293d5` and exactly the four files above
  (175 additions, 4 deletions). The detached worktree's `HEAD` is that same
  sha (`git rev-parse HEAD`), and `git diff --name-only
  2a56885b3dafb45f220dfbb5d702c67478256f8f..HEAD` printed the same four files.
  `git merge-base 2a56885b3dafb45f220dfbb5d702c67478256f8f HEAD` is that same
  base — it is an ancestor of `HEAD`, and the range holds exactly one commit,
  `e446dd5`. The revision held equals the named target and the file list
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

The CLI exposure of the saved vehicle chains that #113 already decoded in the
library:

- `crates/rt3ctl/src/main.rs` — a new `--consist` flag on `save inspect`,
  parsed alongside `--calendar` and `--json`, and named in the usage line.
- `crates/rt3ctl/src/save_cmd.rs` — the `consist` flag on `SaveInspect`; the
  consist decode; the text block; the `consists` array in the JSON render; and
  the two unit-test call sites updated for the new `render_json` parameter.
- `crates/rt3ctl/tests/save_consist.rs` — a new CLI test covering the opt-in
  behavior, the exact vehicle list, the empty-list save, and the invalid-link
  refusal.
- `docs/evidence/gmc-save-v1.md` — a new "Optional consist inspection"
  section, prose only.

## What I verified

**The opt-in behavior.** Without the flag, the JSON carries no `consists` key
at all and the text output carries no consist block; the default inventory is
untouched. With the flag, both modes report the chains. The flag is a plain
boolean in the parser (`main.rs:204`, `main.rs:215`), so it is off unless
asked for. An unknown option is still refused — `--consists` exits 2 with
"unknown option --consists" — so the new flag does not loosen the parser.

**The default inventory is unchanged, byte for byte.** I built the merge base
`2a56885` in a separate worktree and compared its `rt3ctl save inspect` output
against the candidate's on both fixtures, for all four flag combinations
(`""`, `--json`, `--calendar`, `--calendar --json`). All eight outputs hash
identically. The default text and JSON therefore still match the merge base
exactly, which is the change's central promise.

**Order.** `train_consists` pushes one consist per train in `trains.records`
order (`crates/rt3-kit/src/rail.rs:199-233`), and the CLI labels the same
sequence with `consists.iter().enumerate()` (`save_cmd.rs:89`), so "consist N"
is the zero-based position in the active train records. Within a consist, the
decoder walks the `next` link from the train's `+0x41` first car, so the
vehicles are listed front to back, as the new section states. The populated
save yields exactly one consist of four vehicles in the order `PlanetL`,
`PlanetT`, `FlatA`, `BoxA` with stored type slots 107, 108, 71 and 20 — the
order and values `docs/evidence/rail-v1.md` records for that fixture.

**Invalid links are refused before any inventory output.** The consist decode
sits at `save_cmd.rs:46-57`, ahead of the text print at `save_cmd.rs:58` and
the JSON render, and returns exit 1 with a message on stderr. I rebuilt the
scratch fixture the test builds (zeroing the train record's `+0x41` first-car
link) and confirmed it directly: for `--consist`, `--consist --json`,
`--consist --calendar` and `--consist --calendar --json`, the exit status is
1, stdout is empty and stderr reads "invalid train consist links or type key".
Ordinary inspection of that same file still succeeds, so the refusal is scoped
to the opt-in view. The three invalid-key cases the new section names are each
real: a zeroed 30-byte type-key field and a 30-byte field with no terminator
both exit 1, and a key carrying invalid UTF-8 is reported with replacement
characters (`Pl��etL`) in both modes, as documented.

**Empty lists.** The control save has no active trains. The text mode prints
"no train consists" and exits 0; the JSON mode emits `"consists": []`. The
other two available saves — the second controlled save and the owner's `.gmc`
— also hold no trains and behave the same way.

**The flag composes with `--calendar`.** `--consist --calendar` prints the
calendar line and the consist block in one run, and the JSON carries both
`calendar` and `consists`. The consist view reads only the save.

**The test.** `cargo test -p rt3ctl --test save_consist`, run with the
inherited `RT3_TRACK_SAVE` and `RT3_CONTROL_SAVE`, passes both tests:
`consist_inspection_is_opt_in ... ok`,
`consist_inspection_handles_a_save_without_trains ... ok` (2 passed, 0
failed). The test skips cleanly when either variable is unset, so it cannot
pass vacuously in an unfixtured environment.

**The negative control holds.** I copied the new test onto the merge-base
tree and ran it there: both tests fail against the old CLI, which reports
"unknown option --consist". The assertion therefore distinguishes the
candidate from the base.

**The evidence prose matches the program.** Every claim in the new
"Optional consist inspection" section — the `car_slot`/`type_id`/
`stored_type_slot` fields, the zero-based consist labelling, the front-to-back
vehicle order, the replacement characters, the empty array, the exit-1
refusal for invalid links and malformed keys before inventory output, the
`--calendar` combination, and the unchanged v1 default schema — is what the
binary does. The section's link `rail-v1.md#saved-consists` resolves to the
"Saved consists" heading in that file. The change adds prose only; no
generated artifact under `docs/evidence/` changed, so the evidence gate is
untouched by it.

**The gates.** `cargo fmt --check` and `cargo clippy -p rt3ctl --all-targets`
are clean, and the full workspace suite passes on this revision.

## Findings

None. The opt-in behavior, the ordering, the refusal of invalid links before
any inventory output, the empty-list handling and the unchanged default
inventory are all as the change and its documentation describe, and the new
CLI test distinguishes the candidate from the merge base.

## Scope discipline

The change is confined to the pull request's file list. It adds no runtime
dependency, touches no original game bytes, and reads the save only. The
library decoder it exposes was reviewed separately in #113; this change does
not alter it.

— MiniMax-M3 (minimax/MiniMax-M3), reviewer
AGREE

## Completion

- PR #114 received MiniMax-M3's round-1 AGREE on
  `e446dd5e70b4c9fa57752834d33081ac9e1293d5`. The posted comment
  matched the completed signed review byte for byte. The only later
  PR commit added the review record.
- The populated save displays the four saved vehicles in order in
  text and JSON. The CLI test verifies the exact identifiers and slots,
  composition with `--calendar`, an empty control save, and exit 1 with
  empty stdout for a broken link. The test fails against the old CLI.
- The default text and JSON matched the merge base byte for byte.
  `make fmt clippy test` passed with all five fixture variables set
  and `RUST_TEST_THREADS=1`. All 160 Rust tests passed, the default
  evidence reproduced, and the shell regression printed
  `evidence skip regression passed`.

- The final pull-request head passed the [workspace check](https://github.com/diegoami/rt3engine/actions/runs/46534596958)
  and GitGuardian before the merge at `5feaca53beb34e1428ae0aa678abae08393b3cc2`.

— Codex, completion coordinator

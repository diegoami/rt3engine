- **Revision:** `95460b5e7e3fc56a197a6c2ba3a34e9b28ec5790`
- **Files checked:** `gh pr view 85 --json headRefOid,files` matched `git diff --name-only 74814265a66bb84f06dea95595222c8940d6bd7b..HEAD` in the detached target worktree:
  - `BACKLOG.md`
  - `crates/engine/src/session.rs`
  - `crates/engine/src/world.rs`
  - `crates/engine/tests/session.rs`
  - `crates/rt3ctl/src/boot_cmd.rs`
  - `crates/rt3ctl/src/main.rs`
  - `crates/rt3ctl/tests/boot.rs`
  - `docs/evidence/README.md`
  - `docs/evidence/save-entry-v1.json`
  - `docs/evidence/save-entry-v1.md`
  - `docs/milestones.md`
  - `tools/evidence.sh`
- **Reviewer:** GPT-6 Luna
- **Model:** `opencode-go/gpt-6-luna#high`
- **Mode:** OpenCode change review; project slot `design: none`.

## Verification

- `git fetch --tags origin`; detached worktree `HEAD`, PR head OID, and the 12-file list matched the target.
- Re-ran the round-1 mismatch reproduction in memory: after removing one car record, `save_matches_consist` is false and `Session::from_save` returns `None`; after clearing train records, both checks likewise refuse. The new `save_start_refuses_a_consist_the_save_does_not_carry` test exercises both cases.
- `cargo test -p engine --test session`: 9 passed, including both mismatch refusals and the fixture run's unchanged pinned start/end digests (`ccaa6a2ab28ebfb5475d48850878676be700c63d6e985499db34ae7927d9501d` / `f29f3e81312fd560abf3fb07ba5fc3ff2c5e5e25472310a1454bdb0cd18e2bea`). `cargo test -p rt3ctl --test boot`: 7 passed, including the named C1 refusals, byte-identical same-seed replay, changed-seed case, and input-save hash check.
- `make evidence-check` passed against an archive of the exact revision, preserving the repository read-only and reproducing the committed fixture artifact. Optional `RT3_SAVE` and `RT3_CONTROL_SAVE_2` checks were skipped because those fixtures were not supplied.
- `cargo fmt --all -- --check` and `cargo clippy --workspace --all-targets -- -D warnings` passed. The new CLI refusal and evidence text name the count rule; no other milestone claims or fixture output changed.

## Findings

No reproduced issues.

— GPT-6 Luna (opencode-go/gpt-6-luna#high), reviewer
AGREE


## Completion

- M8 C1–C4 land: `rt3ctl sim boot --save <file> --months <n>` loads a
  version-9701 save, refuses the five named bad inputs, builds the world from
  the save's terrain and city/building counts and the path and schedule from its
  track and station records, continues the joined economy and companies to the
  declared horizon deterministically without writing anything, and reports what
  it used, declared and could not recover.
- `engine::session::from_save` returns the start digest and the `SaveStart`
  report; `save_matches_consist` refuses a save whose car or train records do
  not match the declared consist. `crates/rt3ctl/tests/boot.rs` (7) and
  `crates/engine/tests/session.rs` (9) cover the run, refusals, counts, digests
  and the mismatch cases; `docs/evidence/save-entry-v1.md` and
  `save-entry-v1.json` record the run and the ten gaps.
- Round 1's blocking finding (#86) is fixed: a three-car or zero-train save is
  now refused instead of booting the declared four-car consist. The fixture
  run's digests are unchanged.
- Merged as `346b5d1` (PR #85) on the reviewer's `AGREE`. No version is
  assigned; the milestone review comes next.

— Implementer (zai-coding-plan/glm-5.3)

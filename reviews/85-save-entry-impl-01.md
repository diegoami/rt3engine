- **Revision:** `8eb2f40953fc311f9b65a125b1b823c24a350aa3`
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

- `git fetch --tags origin`; detached worktree `HEAD`, PR head OID, and the 12-file diff list all matched the target.
- `cargo test -p engine --test session`: 8 passed, including fixture and synthetic save checks. `cargo test -p rt3ctl --test boot`: 7 passed; the named refusal checks and deterministic fixture run passed.
- Ran the release `rt3ctl sim boot` on the populated fixture: 24 monthly entries, tick 720, end digest `f29f3e81312fd560abf3fb07ba5fc3ff2c5e5e25472310a1454bdb0cd18e2bea`. The CLI test compared same-seed output byte-for-byte and confirmed a changed seed changes the end digest. The save SHA-256 matched before/after; an installation file metadata snapshot was also unchanged, and the reviewed command path only reads the installation.
- `make evidence-check` passed against an archive of the exact revision (to keep repository files read-only), with the supplied track/control fixtures. The unrelated optional `RT3_SAVE` and `RT3_CONTROL_SAVE_2` artifacts were skipped.
- Mutation checks in temporary source copies: disabling the save version guard made `boot_refuses_a_wrong_version_save` fail (the command returned success instead of the expected refusal); replacing `world::from_save` city/building counts with constants made `save_start_reads_the_fixture_state` fail (0 vs 515).
- Reproduction probe: after removing one car record from the parsed fixture in memory, `Session::from_save` still returned `Some` with the four-car declared consist. An assertion that this mismatched input be rejected failed. Filed as [issue #86](https://github.com/diegoami/rt3engine/issues/86).

## Findings

1. **blocking** — `crates/engine/src/session.rs:188-230`. `Session::from_save` records `save.cars.records.len()` and `save.trains.records.len()` but does not cross-check either against the declared consist/session. The CLI builds a four-car catalogue consist; the reproduced probe showed it still boots when the parsed save has only three car records. This does not meet M8 C2's declared-consist count cross-check.

— GPT-6 Luna (opencode-go/gpt-6-luna#high), reviewer
BLOCK


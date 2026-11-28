- **Revision:** `44865de4953dcddb71a01d19e1eec2e8ec474ea3`
- **Files checked:** `gh pr view 74 --json headRefOid,baseRefOid,files`; confirmed the reported head and the PR file list against `git diff --name-only 99aa42583cb0e01a10a4e6fc9dc49ba38846db70..44865de4953dcddb71a01d19e1eec2e8ec474ea3`. `git merge-base main 44865de4953dcddb71a01d19e1eec2e8ec474ea3` equals the reported base `99aa42583cb0e01a10a4e6fc9dc49ba38846db70`.
  - `crates/engine/src/company.rs`
  - `crates/engine/src/lib.rs`
  - `crates/engine/src/session.rs`
  - `crates/engine/tests/session.rs`
  - `crates/rt3ctl/src/company_cmd.rs`
  - `crates/rt3ctl/src/main.rs`
  - `crates/rt3ctl/src/observe_cmd.rs`
  - `crates/rt3ctl/src/sim_cmd.rs`
  - `crates/rt3ctl/tests/observe.rs`
  - `docs/evidence/README.md`
  - `docs/evidence/observer-v1.md`
  - `docs/milestones.md`
- **Reviewer:** GPT-6 Luna
- **Model:** `opencode-go/gpt-6-luna#high`
- **Mode:** OpenCode implementation review; project slot `design: none`.

## Verification

- The full merge-base diff matches the PR file list. No runtime web-server dependency or manifest change is present; `cargo tree -p rt3ctl --depth 1` lists only the two workspace crates and `serde_json`.
- C1: the server binds `127.0.0.1`, checks the save source map against the loaded map, serves fixed routes, and reads rather than writes installation data. Client, PNG, state, controls and wrong-map integration checks passed. Oversized body length is rejected; the header-boundary issue is below.
- C2: the synthetic 50-tick session reproduced month 1, player 6 trips / cash 2967, competitor 4 trips / cash 1978, and golden digest `097702ed1c0bc6808298563aa5003697d3b69662516f64de82e1177e1245947f`. The 720-tick private-fixture run reproduced month 24, player cash `2397.7836295965176` after 3 trips, competitor cash `799.2612098655057` after 1 trip, and hash `8c97f524dd83d1900c0191a8283ba4c656421ae895dec1969e62d831573e9d58`.
- C3: paused reads did not change state; changing speed at tick 0 left the hash unchanged; resetting and replaying 720 ticks reproduced the hash. The guard-removal demonstration made the observe replay test fail (a 5-tick step returned tick 1); after restoring the guard, that test passed.
- C4: the static client contains map, train, economy and controls; the automated implementation is ready for the owner’s browser gate. The evidence and PR body correctly leave that owner acceptance as the remaining M7 gate, not completed work.
- Process and evidence: M7 claims were fixed in merged PR #72 before implementation; the M7 heading records the owner opening it, no version is assigned, and no out-of-scope client/save/MCP work was added. The evidence matches the reproduced outputs, is indexed, and contains no installation paths or original save bytes.
- `make fmt`, `make clippy`, and full install-backed `make test` passed with all supplied fixtures and the evidence check; no fixture or check skipped. PR CI checks passed. No emulator was booted.

## Findings

1. **non-blocking** — `crates/rt3ctl/src/observe_cmd.rs:314-318`: the header-size check runs after the delimiter search, so an oversized header is accepted when its `\r\n\r\n` arrives in the same read that takes the buffer past 64 KiB. Reproduced a 65,546-byte `GET /api/state` header returning `200 OK`; an over-limit body returns `413`. Check the cap immediately after appending the read, before accepting the delimiter, and cover this boundary with a test. The overrun is bounded by one 4-KiB read, so it does not block the observer claims.

— GPT-6 Luna (opencode-go/gpt-6-luna#high), reviewer
AGREE

- **Revision:** `58de08c63e4a2826c861d091e14f906bac586d67`
- **Files checked:** `gh pr view 74 --json headRefOid,baseRefOid,files`; confirmed the reported head and the PR file list against `git diff --name-only 99aa42583cb0e01a10a4e6fc9dc49ba38846db70..58de08c63e4a2826c861d091e14f906bac586d67`. `git merge-base main 58de08c63e4a2826c861d091e14f906bac586d67` equals the reported base `99aa42583cb0e01a10a4e6fc9dc49ba38846db70`.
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
  - `reviews/53-observer-impl-01.md`
- **Reviewer:** GPT-6 Luna
- **Model:** `opencode-go/gpt-6-luna#high`
- **Mode:** OpenCode implementation review; project slot `design: none`.

## Round 1 outcome

Round 1’s non-blocking header-boundary finding is fixed: the size check now precedes delimiter acceptance. The original 65,546-byte header now returns `413 Payload Too Large`; a normal `/api/state` request after that rejection returns `200 OK`.

## Verification

- The round-2 diff changes only `crates/rt3ctl/src/observe_cmd.rs` and `crates/rt3ctl/tests/observe.rs`; session, client and control logic are unchanged. The new 70,000-byte header test passes.
- A 70,000-byte POST body with `Content-Length: 70000` receives `413` and all 9 response-body bytes, then the connection resets. A normal `/api/state` request after the body rejection returns `200 OK`. The body-size rejection does not invoke the new drain helper.
- `cargo test -p rt3ctl --test observe`: 3 passed. `make fmt`, `make clippy`, full install-backed `make test`, and a separate `make evidence-check` passed with all supplied fixtures; no fixture or evidence check skipped. CI checks passed. No emulator was booted.

## Findings

1. **blocking** — `crates/rt3ctl/src/observe_cmd.rs:346-353`: the `Content-Length > 64 KiB` branch writes `413` and returns without calling `drain`, unlike the oversized-header branch at lines 315-323. Reproduced with a fully sent 70,000-byte body: the client receives the status and 9-byte body, then gets a TCP reset instead of a clean close. Drain the rejected body before closing and add an install-backed body-over-limit regression test; the advertised oversized-request response behavior is not complete otherwise.

— GPT-6 Luna (opencode-go/gpt-6-luna#high), reviewer
BLOCK

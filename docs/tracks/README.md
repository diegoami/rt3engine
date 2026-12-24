# Parallel tracks

How several Claude Code cloud sessions work on this repository at once
(owner direction, 2026-12-24). It is coordination only: what is to be built
stays in the issues, [`BACKLOG.md`](../../BACKLOG.md) and
[`milestones.md`](../milestones.md). Who does what now: [`STATUS.md`](STATUS.md).

- **The orchestrator** (one session) divides the work, writes the briefs,
  owns the shared files, checks each result against the branch itself and
  merges one pull request at a time. It starts no reviewer, makes no tag and
  publishes no release (decision 0006).
- **A child** is an independent session with its own checkout and one branch,
  `claude/track-<letter>-<slug>`. It implements one brief, opens a pull
  request against `main`, reports and stops. It never merges, never pushes to
  `main` and starts no session of its own.

## Rules for every child

1. Read `CLAUDE.md`, `PRINCIPLES.md`, your brief and its issues, with their
   comments. The brief wins over the "Claude merges itself" of `CLAUDE.md`.
2. Run `bash tools/cloud-setup.sh <selectors of the brief>` first, then
   `. .cache/env.sh`. Its exit code must be 0. **Begin every command that
   builds or tests with `. .cache/env.sh`**: a tool's shell does not keep the
   variables, and without them the install-backed checks skip themselves and
   the run still ends green.
3. Change only the files your brief owns. **Reserved for the orchestrator:**
   `BACKLOG.md`, `CLAUDE.md`, `AGENTS.md`, `PRINCIPLES.md`, `Makefile`,
   `Cargo.toml` of the workspace, `Cargo.lock`, `artifacts.json`,
   `tools/evidence.sh`, `tools/artifacts.py`, `tools/cloud-setup.sh`,
   `.github/`, `docs/tracks/`, `docs/milestones.md`,
   `docs/evidence/README.md` and `docs/cloud-continuation.md`. Write what they need (an index row,
   a make target, an evidence check) in the pull request under **Registry**;
   the orchestrator applies it at the merge. If you need another file that is
   not yours, ask first.
4. **Never regenerate an expected result to make a check pass.** A golden
   file, a digest or `profile-baseline-105-v1.json` that moves is a finding:
   stop and report it with the cause.
5. Gates before the pull request: `make fmt`, `make clippy`, `make test`
   with the restored fixtures. The install-backed play-throughs are slow in a
   debug build; the same tests with the same assertions and overflow checks
   run many times faster with
   `CARGO_PROFILE_DEV_OPT_LEVEL=2 CARGO_PROFILE_TEST_OPT_LEVEL=2`. Add
   `CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_INCREMENTAL=0`:
   with debug symbols, builds of three revisions took 39 GB and filled a
   container's disk. A test run counts only when the whole build succeeded and
   every test program ran, so count the programs too. State which
   build ran, how many tests passed, and every check that skipped itself.
6. Private files stay private: no original bytes, saves or captures in git,
   no secret in a log. The installations are read-only. Drive uploads go
   through the orchestrator.
7. Merge `origin/main` into your branch when told to; never force-push.

## Reporting

Send the orchestrator (session id in your first message) a message with
`send_message` at: a blocker or a question, each pull request opened, and the
end. Name the branch, the full commit SHA, the gates with their numbers, what
is left out, and the **Registry** text's place. The orchestrator verifies
against git and CI, so say plainly what did not pass or did not run.

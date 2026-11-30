# 96 — optional track evidence: implementation review, round 01

**Revision covered:** `b352f24077acec86d7cdf304e1b5824e0444f064` ("Skip evidence
for an unset optional track save"), the head of pull request #97.

**Target proof.** `gh pr view 97 --repo diegoami/rt3engine --json headRefOid,files`
reports head `b352f24077acec86d7cdf304e1b5824e0444f064` and the file list
`Makefile`, `tools/evidence-skip-test.sh`, `tools/evidence.sh`. The detached
checkout held here is at that same commit, and
`git diff --name-only $(git merge-base origin/main HEAD)..HEAD` gives exactly
those three files. The revision held equals the named target and the file list
equals the change's file list, so this is a review of the named change. Every
finding below names a file in that list.

**Reviewer:** MiniMax-M3 (`minimax/MiniMax-M3`), directed by the owner.

**Mode:** OpenCode (AGENTS.md), implementation stage; the project slot records
`design: none`, so this review alone decides the change.

## What the change does

`tools/evidence.sh` reads the optional fixture variables under `set -u`. Before
this change `RT3_TRACK_SAVE` was the only one of the four that was never
initialised, while the other three were (`tools/evidence.sh:16-18`). The
variable was nevertheless read at `tools/evidence.sh:222`, so an unset
`RT3_TRACK_SAVE` aborted the script with `parameter not set` instead of taking
the skip branch the message at `tools/evidence.sh:225` already promised. The
change adds the missing initialisation and an install-free regression.

The defect was already on the record as pre-existing, in
`reviews/08-numbered-city-behaviors-impl-01.md:242-246` and
`reviews/58-city-marker-evidence-impl-01.md:86-90`. This change is that fix.

## Findings

1. **non-blocking — the gate's composition is now described inexactly.**
   `Makefile:30` still reads "Full local suite: Rust workspace + evidence
   verification", and `Makefile:31` now makes `test` depend on
   `evidence-skip-test` as well. The comment no longer describes the target
   it heads. The same is true of the `make test` line in the repository
   README, which names only the workspace tests and the install-backed
   evidence check. Neither line changes behaviour, an assertion or the
   verification, so I do not hold the merge for it; the wording should name
   the install-free skip regression so a reader of the target knows it runs
   without an installation.

## What I verified, and how

**The one-line initialisation (`tools/evidence.sh:19`).**
`RT3_TRACK_SAVE="${RT3_TRACK_SAVE:-}"` matches the form of the three sibling
initialisations at `tools/evidence.sh:16-18` exactly, and `:-` (defaulting on
unset *and* empty) is the right choice: the variable's only use is the
`-n` test at `tools/evidence.sh:222`, which treats empty and unset alike.
I listed every variable reference in the script; all five external ones
(`CARGO`, `RT3_HOME`, `RT3_SAVE`, `RT3_CONTROL_SAVE`, `RT3_CONTROL_SAVE_2`,
`RT3_TRACK_SAVE`) are now initialised before use, and the rest are locals
assigned before they are read. The `TMPDIR` use at `tools/evidence.sh:94` and
`tools/evidence.sh:184`'s `$release` are both guarded or pre-assigned.

**The fix is load-bearing, on the real path.** With the real installation
behind `RT3_HOME` and the real `cargo`, and `RT3_TRACK_SAVE` unset, the
candidate's `tools/evidence.sh check` exits 0 and prints
`RT3_TRACK_SAVE unset; skipping optional save-entry-check`. The same command
on the merge-base script exits 2 with
`tools/evidence.sh: 221: RT3_TRACK_SAVE: parameter not set`. This is the
install-only run the brief tracks separately, and it is the one that decided
the outcome: the fix is not confined to the faked path.

**The fake producer (`tools/evidence-skip-test.sh:11-27`).** It intercepts
`cargo run … -- <args>` and replays the five checked-in install artifacts;
every other producer invocation hits the `*)` branch and exits 2. I confirmed
that branch is reachable and fatal: with `RT3_TRACK_SAVE` or `RT3_SAVE` set,
the run fails with `unexpected evidence producer: …` and exit 2. The fake
therefore cannot let an unexpected producer pass silently. Its argument
parsing (skip to `--`, then match the remainder) I checked against all five
producer shapes the script uses, including the `--release` variants, and it
separates them correctly. Its relative `cat` paths resolve against the
repository root because `tools/evidence.sh:28` `cd`s there before invoking
the producers, so the fake works from any working directory — I checked that
too. Safety of the fake in the wider sense:

- It runs no original installation content: `RT3_HOME` points at a
  temporary directory and every producer is faked, so no game bytes are
  read, copied or written.
- It creates nothing outside a temporary directory — the script only reads
  repository files and writes its fake into a `mktemp -d` work directory that
  the `trap` removes.
- It writes nothing into the repository. After running the script,
  `git status` on the tree shows no change under `docs/evidence/` and no
  stray `.tmp.` file beside the artifacts.
- It reads no secret and names no absolute machine path in the repository;
  the work directory is derived from `${TMPDIR:-/tmp}`.

**The regression is a real assertion, not a tautology.** `sh tools/evidence-skip-test.sh`
on the candidate prints `evidence skip regression passed` (exit 0). On the
merge-base script in an isolated copy it fails with
`expected a successful save-entry skip, got exit 2` — so the assertion is
made to fail before it is made to pass, and it fails on the revision the
change fixes. I then broke the candidate in three further ways and confirmed
each is caught:

- the initialisation changed to `"${RT3_TRACK_SAVE}"` (no defaulting) → the
  original `parameter not set` abort, exit 1;
- the initialisation defaulted to a non-empty path → the skip never happens,
  the fake rejects the producer, exit 1;
- the skip guard at `tools/evidence.sh:222` removed with the initialisation
  left in place → the producer runs, the fake rejects it, exit 1.

The assertion itself is exact: it uses `grep -Fxq` against the whole line
`RT3_TRACK_SAVE unset; skipping optional save-entry-check`, so the three
sibling skip messages in the same output cannot satisfy it. I changed the
message the script prints and the regression failed. I also confirmed the
test still notices a corrupted install artifact (`documented totals: cannot
read install totals …`, exit 1) and a drifted one (`evidence drift: …`,
exit 1), so the install artifacts are not bypassed by the fake.

**The `make test` wiring (`Makefile:1`, `Makefile:26-31`).** The new target
is `.PHONY`, its recipe is the script, and `test` depends on
`rust evidence-check evidence-skip-test`. The three are independent
prerequisites, so the new gate adds no dependency on the install-backed one
and runs in CI where `RT3_HOME` is unset: with the environment emptied the
script still passes, and the CI log for run 46383566613 on this exact head
shows `RT3_HOME unset; skipping evidence-check` followed by
`evidence skip regression passed`. The `check` job is green on the head, and
GitGuardian Security Checks pass. `make` is not on this box's `PATH`, so I
ran the Makefile's recipes directly — which is what `make` does — and
confirmed each one's exit status.

**Gates on the revision.** `cargo fmt --all -- --check` → exit 0.
`cargo clippy --workspace --all-targets -- -D warnings` → exit 0.
`cargo test --workspace` → exit 0, every suite green (rt3-kit 73; rt3ctl
unit 10; boot 8, economy 5, movement 5, observe 4, orders 7, schedule 7,
session 9, sim_company 1, sim_compare 1, sim_orders 7, sim_run 2, world 4).
The real install-backed `tools/evidence.sh check` with `RT3_TRACK_SAVE`
unset → exit 0. The script is POSIX-clean: it runs under `/bin/sh` (dash) and
under `env -i`.

**Scope and conventions.** The change is confined to the three files in the
pull request's file list. It is necessary to its stated aim: one
initialisation, one regression script, one gate wiring. No unrelated cleanup
was folded in, and no separate concern was folded in — the previous
`reviews/01-pk4-reader-impl-02.md:31` finding about masking an inventory
failure is not touched by this diff and was re-checked as still sound (a
producer failure still yields a non-zero status and every producer is still
attempted). `docs/evidence/` artifacts are generated by the commands named in
`docs/evidence/README.md`; this change neither edits nor hand-edits them, and
the candidate leaves the directory byte-identical. The target directory was
not cited or edited. No original game bytes appear anywhere in the change or
in this record. The change touches no display pipeline, so no emulator was
booted and no capture lock was needed, per the rule in `docs/environment.md`
that plain gates without an emulator boot require none.

The project slot records `design: none`, so the implementation review alone
decides the change. Finding 1 is non-blocking, so no blocking finding
remains.

— MiniMax-M3 (minimax/MiniMax-M3), reviewer
AGREE

## Completion

- The new `make evidence-skip-test` exercises the real evidence script
  with the install path present and the optional save variables unset.
  Applied to the prior script in scratch, it failed on the unset track
  variable. It passed on the reviewed candidate.
- The real install-only check exited 0 and reported the optional
  save-entry skip and the subsequent save-diff skip.
- All 147 Rust tests, the full evidence check and the install-free
  regression passed with the five fixture variables set. GitHub CI
  also ran the shell regression without an installation. The
  review-record head passed run `46385394869`.
- PR #97 merged as `5e9c3287536a469c6789aa6047ff77feba7a2c0f` after
  MiniMax-M3's first-round AGREE on `b352f24`.

— Codex, completion coordinator

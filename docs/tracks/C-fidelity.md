# Track C — a repeatable baseline of the original, and the scoreboard

- **Objective:** know what two runs of the original from one start differ in
  by themselves, and show for every mechanic what is implemented and what is
  proven.
- **Issues:** [#437](https://github.com/diegoami/rt3engine/issues/437) (F2a)
  and [#436](https://github.com/diegoami/rt3engine/issues/436) (F1), one pull
  request each. Both are done (#478, #479). #438 (F2b) followed (#484).
  Now: #439 (F3).
- **Depends on:** #435's findings, on `main` through #446 to #448. The
  original runs in a cloud container: [`environment.md`](../environment.md),
  *The original in a cloud container*, holds the packages and what was
  measured there.
- **Starting revision:** `main` after the merge of this brief.
- **Fixtures:** `bash tools/cloud-setup.sh profiles research`. The input of
  F2a is `RT3_CONTROL_SAVE_105` (British Isles, January 1829, Great Republic),
  the same file both times: two starts are not the same bytes
  ([`research-runs-v1.md`](../evidence/research-runs-v1.md)).
- **Owns:** `tools/oracle/`, `tools/oracle-profiles-test.py`, a new
  `tools/fidelity-scoreboard.py` and its test, new
  `docs/evidence/original-baseline-*` and `docs/evidence/fidelity-scoreboard-*`,
  `docs/evidence/research-runs-v1.md`. New tests go in files of their own.
- **Not yours:** everything under `crates/` (read it freely). If the save
  reader lacks a field, write down which.
- **Done when:** the three lines of #437 and the four of #436. F2a loads the
  one save twice in isolated working copies, runs it over the first two month
  boundaries and saves at each. If a boundary cannot be reached, record the
  exact reason and leave the line open.
- **First:** find which session variable keeps the game from starting
  (*Give the run a small environment* in `environment.md`), and let the
  driver see to it, so that a plain call works in a cloud session and on the
  owner's host as before.
- **Rules:** take the capture lock (the driver does); wait on conditions,
  never the clock; one game at a time; the sound off. A timeout, a missing
  tool or an unequal start is a non-passing result, never a pass. Units,
  observation points, fields and tolerances are declared before the runs are
  compared. OpenRT3 is a source of questions only.
- **Required tests:** the comparison and the scoreboard's check on synthetic
  inputs, with a failing row and a broken evidence reference that are caught;
  `make research-tools-test`.
- **Excluded:** changes to the simulation, to checkpoints or to replay; the
  Rust comparison itself (#438).
- **Deliver:** the pull requests, and a list of private captures and saves
  worth keeping, for the orchestrator to upload.

## Between the fidelity slices: three original files for #454

The owner's saves hold none of these, and the driver can make them, as it
made the starts of #449. After #439, before #440:

- a save of `community-106-full` with a small railway: two stations, track
  between them, one train with cars, bought and running, some weeks played;
- a save of vanilla-105 that carries version word 9801: the program writes it
  where a train has one of eight locomotives
  ([save-formats-v1.md](../evidence/save-formats-v1.md), with #491);
- a map written by the 1.06 editor, if the editor can be driven; else the
  reason it cannot.

Each with a sidecar like those of the starts, kept private, listed for the
upload. The upload to Drive is asked of the owner in the session.

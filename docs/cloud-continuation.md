# Cloud continuation

Handover for a fresh remote Claude Code session, 2026-12-24. It assumes no
prior conversation: read [`artifacts.md`](artifacts.md) and
[`environment.md`](environment.md) for the public/private split and the
toolchain. Nothing here contains original-game bytes, credentials or
machine-specific private paths.

**Main at handover:** `8a4e3846b4f93b1a0fd3b9fe6fa2e211164aacaa` (PR #475).
Work now runs as parallel cloud sessions: the rules, the briefs and who does
what are in [`tracks/`](tracks/README.md).

**Checked in a cloud container on 2026-12-24**, from an empty cache: the
three installations, the saves, the research parts and the OpenRT3 pin
restored and identified; `make fmt`, `make clippy`, `make evidence-check`
(no check skipped) and every test of the workspace with all fixtures set:
1,386 passed, 0 failed, 3 ignored, in 134 test programs built with
`opt-level` 2, debug assertions and overflow checks on.

## Recently completed work

- **Milestone 10 released as `v0.11.0`** (#469, tag on `main`): native 3D play
  and *Go West!*; the automated C9 proof is recorded in
  [`m10-play-acceptance.md`](evidence/m10-play-acceptance.md). Milestone 10b
  worked under owner direction and BACKLOG steps (rules, company accounts,
  freight, territories, industry, personal money/shares, rivals) landed
  through PR #471. No release claim is made for 10b yet; milestone 10b is not
  opened.
- **Compatibility and fidelity research landed** (#446, #447, #448, #449,
  #451, #452, #460, #461, #462, #464, #465, #466, #467, #470, #472, #473):
  three-profile contract and resolver (`rt3_kit::profile`), frozen 1.05
  baseline with its save-backed cases (#473 closed #451), version differences
  register, seven reported cases, three-root installation audit, isolated
  research launcher with per-profile staging and Wine prefix, corrected
  installation inventory. The 1.05/1.06 executable correspondence is
  measured, not established as one build: see
  [`executable-identity-v1.md`](evidence/executable-identity-v1.md).
- All merged implementation branches from the sessions before this handover.
  Two documentation pull requests remain open: **#355** (GermanTown/Texas Tea
  guide) and draft **#271** (REA comparison plan).
- **One start saved through each profile's own program** (#449), landed
  after this handover: `tools/oracle/save_start.sh` makes a British Isles
  controlled start with each profile's own program, the driver waits on
  conditions instead of the clock and ends its own runs
  ([`research-runs-v1.md`](evidence/research-runs-v1.md)). The saves are on
  Drive under `saves/` with sidecars — `rt3c-bi-1829-105.gms`
  (`RT3_CONTROL_SAVE_105`), `rt3c-bi-1829-106.gms`,
  `rt3c-bi-1829-106-full.gms`; the hand-driven `rt3c-bi-1829-03.gms` is kept
  for comparison only — and their run records under
  `research/start-saves-2026-12-24/`. The compatibility plan (#450) and
  fidelity plan (#434) remain the active epics.

## Active epics and open issues

| Epic / issue | State | Next step |
|---|---|---|
| [#450](https://github.com/diegoami/rt3engine/issues/450) compatibility plan (CP0–CP8) | Open; CP0 contracts and baseline (#451, closed by #464/#473) and CP1 resolver (#452) landed; CP2–CP8 open | Follow the issued order below |
| [#449](https://github.com/diegoami/rt3engine/issues/449) isolated research installations | Open; PRs #461 and #472 landed; menu boot of all three profiles passed on the owner's WSL host, and one controlled start is saved through each profile's own program | Bounded comparison of play: the 1.06 start saves exist, but the reader takes a 9701 save only (CP3, #454) |
| [#434](https://github.com/diegoami/rt3engine/issues/434) fidelity plan F0–F6 | Open; F0 lead qualification landed (#446/#447/#448) | Read the register and cases before starting F1+ |
| Milestone 10b / native play window | Scope open on owner decision; BACKLOG steps and UI tasks continue | Keep one session at a time on simulation rules (#450 owner comment) |

### Ready to start (no new private fixture required)

- **#453 (CP2)** — load minimal/full 1.06 resource catalogues through
  `rt3-kit` and engine world construction without changing vanilla data.
  Depends only on #452 (merged); the three roots are restored by
  `bash tools/cloud-setup.sh profiles`.
- **#456 (CP5)** — bind checkpoints, replays and cached state to profile and
  resource identity; start with legacy CP0 fixtures and synthetic sessions
  (real runs wait on CP2–CP4).
- **#457 (CP6)** — explicit profile selection in `rt3ctl` and observer
  identity. Depends on #452 and #456.
- **#458 (CP7)** — profile selection in native play, isolated saves/
  preferences/rendered assets. Depends on #452 and #456; can be built and
  tested synthetically without a GUI present.
- **#436 (F1)** — simulation coverage inventory / fidelity scoreboard from
  committed evidence, maps and saves (internal survey can start now).
- **#463** — decision on the two machine-dependent installer records
  (`Launch Railroad Tycoon 3.lnk`, `unins000.dat`) in the installation
  inventory; inspect `install-comparison-v1.md` and decide whether to hold
  them out or normalize them.

### Blocked or limited, with reasons

- **#454 (CP3)** — needs original 1.06-format maps/saves produced by each
  community profile: one controlled start of each is on Drive since
  2026-12-24 (`rt3c-bi-1829-106.gms`, `rt3c-bi-1829-106-full.gms`; version
  word 9901, which `rt3ctl save inspect` refuses today). No played 1.06 save
  exists, so the 1.06 cases beyond the start stay `not-run`.
- **#455 (CP4)** — depends on #453/#454 and needs matched 1.05/1.06 fixtures
  for rival-enabled, >100-locomotive, fixed-name save and authored-event
  cases (see `version-cases-v1.md` missing-fixture list).
- **#459 (CP8)** — depends on #453–#458 and all three profiles qualified;
  cannot pass until the 1.06 fixture gaps are filled.
- **#437–#445 (F2–F6)** — require original-game execution and/or private
  matches (British Isles quiet start, populated save, rival-enabled start,
  ledgers). They follow each other as the issues say; #437 and #436 are done. They no
  longer need the owner's host for want of Wine: in a cloud container the
  original has been started and has saved a game
  ([`environment.md`](environment.md), *The original in a cloud container*).
- **#135, #137, #139–#143, #145** (RE gaps) — static/Ghidra parts can
  continue; experiments needing the running original need the owner's host
  or a supplied fixture.
- **#291** — single observed flake under load, not reproduced.
- **#349** — Windows rehearsal; requires the native Windows environment.

## Private artifacts (Drive `rt3drive:rt3engine`)

Restored by `tools/cloud-setup.sh` into the git-ignored `.cache/`; checksums
and layout live in `artifacts.json`. The three `profiles/*.tar.gz` archives
are clean installation trees (no project tools, saves, screenshots or logs);
`RT3.tar.gz` is the earlier 2026-12-06 vanilla archive, kept usable but not
the default.

| Part | Status | Restores to | Used for |
|---|---|---|---|
| `profiles/vanilla-105.tar.gz` | Added 2026-12-24, checksum verified | `.cache/profiles/vanilla-105` | vanilla-105 (`RT3_HOME`, `RT3_HOME_105`); the clean archived root |
| `RT3.tar.gz` | Present, legacy 2026-12-06 archive, checksum verified | `.cache/RT3` only if pulled explicitly | kept usable for compatibility; superseded by `profiles/vanilla-105.tar.gz` |
| `profiles/community-106.tar.gz` | Added 2026-12-24, checksum verified | `.cache/profiles/community-106` | `RT3_HOME_106` (minimal 1.06) |
| `profiles/community-106-full.tar.gz` | Added 2026-12-24, checksum verified | `.cache/profiles/community-106-full` | `RT3_HOME_106_FULL` (full 1.06) |
| `saves/` | Present | `.cache/saves` | `RT3_SAVE`, `RT3_CONTROL_SAVE`, `RT3_CONTROL_SAVE_2`, `RT3_CONTROL_SAVE_105`, `RT3_TRACK_SAVE`, `RT3_MISMATCH_SAVE` (`saves/1.gms`), `RT3_C1_SAVES`; the community-106 and community-106-full controlled starts (no reader yet); a sidecar JSON per controlled start; acceptance runs under `saves/acceptance/` |
| `oracle/ui-reference/` | Present | `.cache/oracle/ui-reference` | original 1.05 interface reference (39 files) |
| `guides/` | Present | `.cache/guides` | private illustrated gameplay guides |
| `ghidra/rt3engine/` | Present | `.cache/ghidra/rt3engine` | vanilla 1.05 Ghidra project (`rt3.gpr`/`RT3.exe`) |
| `ghidra/rt3-105/`, `ghidra/rt3-106c/` | Added 2026-12-24 | `.cache/ghidra/...` | private analysis projects for the vanilla and community images (`RT3-105.exe`, `RT3-106c.exe`) |
| `research/analysis-2026-12-24/` | Added 2026-12-24 | `.cache/research/...` | function lists, patch ranges, anchor/decomp/caller/callee and survey inputs for #446–#448 |
| `research/research-runs-2026-12-24/` | Added 2026-12-24 | `.cache/research/...` | private menu captures, logs and run records of the three profile boots (#449/#472) |
| `research/start-saves-2026-12-24/` | Added 2026-12-24 | `.cache/research/...` | private captures, logs and run records of the controlled start saved through each profile's own program (#449) |
| `research/original-baseline-2026-12-24/` | Added 2026-12-24 | `.cache/research/...` | three runs of the original 1.05 from one save, with saves at the start and two month boundaries (`RT3_BASELINE_RUNS`, #437, #438) |
| `research/original-order-2026-12-24/` | Added 2026-12-25 | `.cache/research/...` | four watched runs of the original 1.05 (`RT3_ORDER_RUNS`, #439) |
| `research/original-railway-files-2026-12-24/` | Added 2026-12-25 | `.cache/research/...` | saves and a map with a railway, written by 1.05 and by 1.06 (#454) |
| `research/original-cargo-trip-2026-12-25/` | Added 2026-12-25 | `.cache/research/...` | four runs of one cargo (#440); `cargo-trip-saves.tar.xz` unpacks to 5 GB, whose folder is `RT3_TRIP_RUNS` |
| `research/original-towns-2026-12-25/` | Added 2026-12-25 | `.cache/research/...` | eleven runs of the original 1.05 saved by the month (`RT3_TOWN_RUNS`, #494); 1.2 GB |
| `wine-rt3.tar.gz` | Present | `.cache/wine-rt3` (+ `~/tools/wine-rt3` link) | oracle Wine prefix without the game copy |
| `ghidra_12.2_PUBLIC_20261016.zip` | Present | `.cache/ghidra_12.2_PUBLIC` | public Ghidra 12.2 distribution |
| `evidence/<run-id>/` | Present (large) | `.cache/evidence/<run-id>` | private native UI run captures/plans/Windows programs |

**Not on Drive by design:** the owner's OpenRT3 fork. `tools/cloud-setup.sh
research` (or `pull reference`) fetches
`https://github.com/diegoami/OpenRT3.git` at pinned revision
`2c8e817eb387c53b06eb85f1c861c19238fc8385` into `.cache/OpenRT3` and exports
`OPENRT3_REFERENCE`. It has no licence file and is a read-only research
reference, never vendored.

**Still missing (owner action):** matched rival-enabled 1.05 saves
before/in November; a save with >100 locomotive-effect slots or synthetic
full-catalogue fixture; matched empty-dispatch cargo saves; an authored
scenario/event fixture for #448/#455; and a digest of the reference image
needed to settle `executable-identity-v1` (the fork publishes none). These
limit the acceptance criteria of #454/#455/#459 and the remaining #449 play
comparison. British Isles controlled starts are present for all three
profiles — one each, a fresh start and nothing more — and the existing
acceptance sessions are present.

## Cloud setup and verification

```sh
# Lightweight: clean vanilla installation + save fixtures (what make test needs)
bash tools/cloud-setup.sh

# All three installation profiles + saves
bash tools/cloud-setup.sh profiles

# Selective additions
bash tools/cloud-setup.sh research
bash tools/cloud-setup.sh ghidra
bash tools/cloud-setup.sh wine
bash tools/cloud-setup.sh ui
bash tools/cloud-setup.sh evidence            # large; or a subpath e.g. evidence/ui-costs-2026-12-22-01

# Everything in artifacts.json plus the pinned OpenRT3 reference (large)
bash tools/cloud-setup.sh all

. .cache/env.sh                               # in every command of a tool's shell: without it the install-backed checks skip
python3 tools/artifacts.py verify             # markers, required files and profiles
python3 tools/artifacts.py verify-profiles    # content fingerprints + RT3.exe digests
python3 tools/artifacts.py verify-drive       # cached folders and Drive's archives, by checksum
```

Rclone must have the `rt3drive` remote, or the `RCLONE_CONFIG_RT3DRIVE_*`
session secrets (`docs/artifacts.md`). Without them `cloud-setup.sh` says so
and exits successfully, and install-backed checks self-skip — never report
those skips as passes.

With the restored fixtures and `OPENRT3_REFERENCE` set, the repository gates
and evidence checks are:

```sh
make fmt
make clippy
make test                    # cargo test --workspace + evidence-check + evidence-skip-test + journey-proof-test + research-tools-test
make evidence-check          # regenerates/compares every install-backed and research artifact
make baseline-check          # optional, minutes long; frozen 1.05 profile baseline
```

`make test` runs `cargo test --workspace`. With the fixtures set, the
play-throughs take very long in a debug build; the same tests, assertions
and overflow checks included, finish in minutes with
`CARGO_PROFILE_DEV_OPT_LEVEL=2 CARGO_PROFILE_TEST_OPT_LEVEL=2` (the build
itself took under six minutes on four cores, and its folder 19 GB). Tests needing a GUI, Wine, capture
lock or native Windows are not claimed by the headless run.

## Known environment limitations

- A cloud container starts **without Wine, xdotool or xwd** and has no GPU.
  Restoring `wine-rt3.tar.gz` restores the prefix's files only and proves no
  boot. The packages to add, and what was measured with them, are in
  [`environment.md`](environment.md), *The original in a cloud container*.
- The oracle uses the capture lock (`tools/oracle/capture_lock.py`) and needs
  a host with Wine 9/10, Xvfb/GLX and a software or hardware Vulkan/GL stack.
  The owner's WSL host boots all three profiles with Wine's built-in D3D8 on
  llvmpipe and no DLL override.
- Ghidra 12.2 needs JDK 25 (`openjdk-25-jdk-headless`); the project copies
  are read-only and `tools/ghidra/headless.sh` accounts for the leading-dot
  path and project owner quirks.
- Original game bytes, saves, captures and the Ghidra projects stay private;
  never commit them or paste a token/config contents into a log. The
  installation roots are read-only. Use `review-tmp/` or `/tmp` for working
  copies.
- OpenRT3 has no licence file; use only as a read-only lead source as
  `docs/evidence/executable-identity-v1.md` states.

## Parallel workstreams

The division of work, the order across tracks and the state of each session
are in [`tracks/STATUS.md`](tracks/STATUS.md). #459 and the further fixtures —
played 1.06 saves, rival-enabled, >100-locomotive — are in no track yet.
#349 needs native Windows.

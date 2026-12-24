# Cloud continuation

Handover for a fresh remote Claude Code session, 2026-12-24. It assumes no
prior conversation: read [`artifacts.md`](artifacts.md) and
[`environment.md`](environment.md) for the public/private split and the
toolchain. Nothing here contains original-game bytes, credentials or
machine-specific private paths.

**Main at handover:** `1b65c22b174efcd621bbc651ec64ce34fca21004` (PR #473
merged, closing #451). This infrastructure PR adds the missing private
artifacts and the cloud restore selectors described below; it changes no
gameplay, rendering, simulation or format behavior.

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
  guide) and draft **#271** (REA comparison plan). During this handover a
  parallel session started a local branch `opencode/449-original-saves` at
  `1b65c22` (changes to `tools/oracle/drive.py`,
  `tools/oracle/profiles.py`, `tools/oracle/launch.sh`,
  `tools/oracle-profiles-test.py` and a new `tools/oracle/save_start.sh`,
  not yet committed or pushed; it also added
  `saves/rt3c-bi-1829-03.gms` on Drive during the handover, which the
  `saves` part restores automatically). Do not assume it is finished. The
  compatibility plan (#450) and fidelity plan (#434) remain the active
  epics.

## Active epics and open issues

| Epic / issue | State | Next step |
|---|---|---|
| [#450](https://github.com/diegoami/rt3engine/issues/450) compatibility plan (CP0–CP8) | Open; CP0 contracts and baseline (#451, closed by #464/#473) and CP1 resolver (#452) landed; CP2–CP8 open | Follow the issued order below |
| [#449](https://github.com/diegoami/rt3engine/issues/449) isolated research installations | Open; PRs #461 and #472 landed; menu boot of all three profiles passed on the owner's WSL host | Remaining open item: bounded comparison of play (needs 1.06 save fixtures) |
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
  profile (none on Drive); can start with the British Isles 9701 control and
  add version guards, but the 1.06 save cases stay `not-run`.
- **#455 (CP4)** — depends on #453/#454 and needs matched 1.05/1.06 fixtures
  for rival-enabled, >100-locomotive, fixed-name save and authored-event
  cases (see `version-cases-v1.md` missing-fixture list).
- **#459 (CP8)** — depends on #453–#458 and all three profiles qualified;
  cannot pass until the 1.06 fixture gaps are filled.
- **#437–#445 (F2–F6)** — require original-game execution and/or private
  matches (British Isles quiet start, populated save, rival-enabled start,
  ledgers). They run on the owner's reference Windows/WSL host under the
  capture lock, not in a headless cloud container with no graphics/Wine.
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
| `saves/` | Present | `.cache/saves` | `RT3_SAVE`, `RT3_CONTROL_SAVE`, `RT3_CONTROL_SAVE_2`, `RT3_TRACK_SAVE`, `RT3_MISMATCH_SAVE` (`saves/1.gms`), `RT3_C1_SAVES`; acceptance runs under `saves/acceptance/` |
| `oracle/ui-reference/` | Present | `.cache/oracle/ui-reference` | original 1.05 interface reference (39 files) |
| `guides/` | Present | `.cache/guides` | private illustrated gameplay guides |
| `ghidra/rt3engine/` | Present | `.cache/ghidra/rt3engine` | vanilla 1.05 Ghidra project (`rt3.gpr`/`RT3.exe`) |
| `ghidra/rt3-105/`, `ghidra/rt3-106c/` | Added 2026-12-24 | `.cache/ghidra/...` | private analysis projects for the vanilla and community images (`RT3-105.exe`, `RT3-106c.exe`) |
| `research/analysis-2026-12-24/` | Added 2026-12-24 | `.cache/research/...` | function lists, patch ranges, anchor/decomp/caller/callee and survey inputs for #446–#448 |
| `research/research-runs-2026-12-24/` | Added 2026-12-24 | `.cache/research/...` | private menu captures, logs and run records of the three profile boots (#449/#472) |
| `wine-rt3.tar.gz` | Present | `.cache/wine-rt3` (+ `~/tools/wine-rt3` link) | oracle Wine prefix without the game copy |
| `ghidra_12.2_PUBLIC_20261016.zip` | Present | `.cache/ghidra_12.2_PUBLIC` | public Ghidra 12.2 distribution |
| `evidence/<run-id>/` | Present (large) | `.cache/evidence/<run-id>` | private native UI run captures/plans/Windows programs |

**Not on Drive by design:** the owner's OpenRT3 fork. `tools/cloud-setup.sh
research` (or `pull reference`) fetches
`https://github.com/diegoami/OpenRT3.git` at pinned revision
`2c8e817eb387c53b06eb85f1c861c19238fc8385` into `.cache/OpenRT3` and exports
`OPENRT3_REFERENCE`. It has no licence file and is a read-only research
reference, never vendored.

**Still missing (owner action):** original 1.06-format save fixtures produced
by each community profile; matched rival-enabled 1.05 saves before/in
November; a save with >100 locomotive-effect slots or synthetic
full-catalogue fixture; matched empty-dispatch cargo saves; an authored
scenario/event fixture for #448/#455; and a digest of the reference image
needed to settle `executable-identity-v1` (the fork publishes none). These
limit the acceptance criteria of #454/#455/#459 and the remaining #449 play
comparison. British Isles controlled starts and the existing acceptance
sessions are present.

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

. .cache/env.sh                               # in a plain shell; cloud sessions load it automatically
python3 tools/artifacts.py verify             # markers, required files and profiles
python3 tools/artifacts.py verify-profiles    # content fingerprints + RT3.exe digests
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

`make test` runs `cargo test --workspace`, which builds the workspace; budget
a few minutes on a fresh cloud checkout. Tests needing a GUI, Wine, capture
lock or native Windows are not claimed by the headless run.

## Known environment limitations

- A cloud container usually has **no display, GPU, Wine, Xvfb, xdotool, xwd or
  ImageMagick**. Restoring `wine-rt3.tar.gz` restores the prefix's files only;
  it does not prove that the original game boots or renders there. Packages
  and requirements are in `docs/environment.md`; never claim a boot from
  files alone.
- The oracle uses the capture lock (`tools/oracle/capture_lock.py`) and needs
  a host with Wine 9/10, Xvfb/GLX and a software or hardware Vulkan/GL stack.
  The owner's WSL host boots all three profiles with Wine's built-in D3D8 on
  llvmpipe and no DLL override; that is host-specific, not a cloud guarantee.
- Ghidra 12.2 needs JDK 25 (`openjdk-25-jdk-headless`); the project copies
  are read-only and `tools/ghidra/headless.sh` accounts for the leading-dot
  path and project owner quirks.
- Original game bytes, saves, captures and the Ghidra projects stay private;
  never commit them or paste a token/config contents into a log. The
  installation roots are read-only. Use `review-tmp/` or `/tmp` for working
  copies.
- OpenRT3 has no licence file; use only as a read-only lead source as
  `docs/evidence/executable-identity-v1.md` states.

## Recommended parallel workstreams

1. **Compatibility data and CLI** — #453 (CP2 catalogues) then #456/#457
   (CP5 identity, CP6 CLI) against the restored three roots; this is the
   critical path to #459.
2. **Native play profile plumbing** — #458 (CP7) using synthetic and restored
   roots, keeping saves/preferences isolated per profile; coordinate with
   #306/#349 owners.
3. **Fidelity scoreboard and inventory decision** — #436 (F1) plus #463,
   reading the committed register/cases; no original run needed.
4. **Owner-fixture dependent** — #454/#455/#459 and the #449 bounded play
   comparison wait on 1.06 save fixtures; if the owner authorizes generating
   them through the now-working research launcher, use the capture lock and
   keep them private under `saves/`.
5. **Original-machine fidelity runs** — #437–#445 and native Windows work
   stay on the owner's reference host; keep one session at a time on shared
   simulation rules (#450 direction).

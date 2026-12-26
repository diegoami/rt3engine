# Cloud continuation

How a fresh machine or cloud session gets what it needs: the private files, the
set-up and its limits. **Where the work stands and what is next is in
[`handoff-2026-12-25.md`](handoff-2026-12-25.md)**; the state of 2026-12-24 that
stood here is in this file's history. Read [`artifacts.md`](artifacts.md) and
[`environment.md`](environment.md) for the public/private split and the toolchain.
Nothing here contains original-game bytes, credentials or machine-specific private
paths.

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
| `research/original-rules-106-2026-12-25/` | Added 2026-12-25 | `.cache/research/...` | rules C, G, F, B and E of 1.06 played in both programs (#455); `rules-106-saves.tar.xz` unpacks to 5.2 GB, whose folder is `RT3_RULES_RUNS` and its `event-case` `RT3_EVENT_RUNS` |
| `research/original-rivals-2026-12-25/` | Added 2026-12-25 | `.cache/research/...` | other companies in new games of the original, *Germantown* for ten years among them (#494, #523, #538); `rivals-saves.tar.xz` unpacks to 1.4 GB, whose folder is `RT3_RIVALS_RUNS` |
| `research/original-rivals-money-2026-12-26/`, `research/original-levels-2026-12-26/` | Added 2026-12-26 | `.cache/research/...` | *Germantown* by the month and *Third Republic*'s start (#538, #551); *Expert* and *Easy* played (#577). Unpack `rivals-money-saves.tar.xz` and `levels-saves.tar.xz` into one folder, 1 GB together, which is `RT3_LEVEL_RUNS`; its checks need `RT3_RIVALS_RUNS` too |
| `wine-rt3.tar.gz` | Present | `.cache/wine-rt3` (+ `~/tools/wine-rt3` link) | oracle Wine prefix without the game copy |
| `ghidra_12.2_PUBLIC_20261016.zip` | Present | `.cache/ghidra_12.2_PUBLIC` | public Ghidra 12.2 distribution |
| `evidence/<run-id>/` | Present (large) | `.cache/evidence/<run-id>` | private native UI run captures/plans/Windows programs |

**Not on Drive by design:** the owner's OpenRT3 fork. `tools/cloud-setup.sh
research` (or `pull reference`) fetches
`https://github.com/diegoami/OpenRT3.git` at pinned revision
`2c8e817eb387c53b06eb85f1c861c19238fc8385` into `.cache/OpenRT3` and exports
`OPENRT3_REFERENCE`. It has no licence file and is a read-only research
reference, never vendored.

**Still missing (owner action):** a save with more than 100 locomotive-effect slots, and
a digest of the reference image needed to settle `executable-identity-v1` (the fork
publishes none). What the project's own runs of the original made since is listed above.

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

`bash tools/full-suite.sh` lists at its end which tests skipped themselves for want of a private file, since the numbers
count those as passed; the installations of the industry tests it makes itself (`tools/funded-homes.sh`). It runs every test program of the workspace with the same
assertions in about ten minutes on four cores, and counts the programs.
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

The rules for several sessions at once are in [`tracks/README.md`](tracks/README.md),
their state in [`tracks/STATUS.md`](tracks/STATUS.md). #349 needs native Windows.

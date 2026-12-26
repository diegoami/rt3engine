# Where artifacts live

[Decided by the owner, 2026-12-06, moving the project to cloud sessions; as
in goal2 and onenil] Everything the project needs is in the repository, so a
fresh clone (a cloud session included) has it, except the files that are
listed below. Those live in the folder **`rt3engine`** of the owner's
project Google Drive account (the account that also holds onenil's `1-0`
and goal2's folders), reached through the rclone remote `rt3drive` as
`rt3drive:rt3engine` (`artifacts.json`). They are pulled into the
git-ignored `.cache/`. The public OpenRT3 reference is fetched from GitHub at
its pinned revision, never duplicated on Drive.

The manifest `artifacts.json` is the source of truth for layout, SHA-256
digests of archives, unpack targets, environment exports and selectors.
`python3 tools/artifacts.py where` prints it; `verify` checks the cache. The
archive digests are also mirrored at `rt3drive:rt3engine/SHA256SUMS.txt` for
manual checks (`rclone cat rt3drive:rt3engine/SHA256SUMS.txt | sha256sum -c -`
beside downloaded archives).

| What | Drive part | Size (2026-12-24) | Local path / variables |
|---|---|---|---|
| Vanilla 1.05 installation (`RT3_HOME`) | `profiles/vanilla-105.tar.gz` | 1.30 GB archive, ~2.0 GB unpacked | `.cache/profiles/vanilla-105`; `RT3_HOME`, `RT3_HOME_105` |
| Earlier vanilla archive of 2026-12-06 | `RT3.tar.gz` | 1.30 GB archive | `.cache/RT3` if pulled explicitly; kept usable, not used by default (its installer records and mutable configuration predate the frozen evidence) |
| Minimal community 1.06 installation | `profiles/community-106.tar.gz` | 1.30 GB archive, ~2.0 GB unpacked | `.cache/profiles/community-106`; `RT3_HOME_106` |
| Full community 1.06 installation | `profiles/community-106-full.tar.gz` | 1.33 GB archive, ~2.0 GB unpacked | `.cache/profiles/community-106-full`; `RT3_HOME_106_FULL` |
| Save fixtures and acceptance sessions | `saves/` | ~666 MB | `.cache/saves`; `RT3_SAVE`, `RT3_CONTROL_SAVE`, `RT3_CONTROL_SAVE_2`, `RT3_CONTROL_SAVE_105`, `RT3_TRACK_SAVE`, `RT3_MISMATCH_SAVE`, `RT3_C1_SAVES` |
| Native UI evidence runs (private captures, plans, Windows programs) | `evidence/<run-id>/` | ~6.3 GB | `.cache/evidence/<run-id>` |
| Original interface captures of game 1.05: 37 screenshots, `index.html`, `SHA256SUMS.txt` | `oracle/ui-reference/rt3-1.05-2026-12-18/` | 18.5 MB | `.cache/oracle/ui-reference/`; the native play interface's reference |
| Private illustrated gameplay guides | `guides/<date>/` | 35 MB | `.cache/guides/` |
| Vanilla 1.05 Ghidra project | `ghidra/rt3engine/` | 38.5 MB | `.cache/ghidra/rt3engine/` |
| Research Ghidra projects (1.05 and community 1.06 images) | `ghidra/rt3-105/`, `ghidra/rt3-106c/` | ~37 MB each | `.cache/ghidra/rt3-105/`, `.cache/ghidra/rt3-106c/` |
| Private research analysis inputs and run records | `research/analysis-2026-12-24/`, `research/research-runs-2026-12-24/`, `research/start-saves-2026-12-24/`, `research/original-baseline-2026-12-24/`, `research/original-order-2026-12-24/`, `research/original-railway-files-2026-12-24/`, `research/original-cargo-trip-2026-12-25/`, `research/original-towns-2026-12-25/`, `research/original-rules-106-2026-12-25/`, `research/original-rivals-2026-12-25/`, `research/original-rivals-money-2026-12-26/`, `research/original-levels-2026-12-26/`, `research/rea-267-2026-12-16/` | 3 + 1.6 + 7 + 116 + 113 + 56 + 89 + 1,269 + 59 + 87 + 1 MB | `.cache/research/`; `RT3_BASELINE_RUNS`, `RT3_ORDER_RUNS`, `RT3_TOWN_RUNS`; three hold an archive to unpack by hand: the cargo trip (5 GB) for `RT3_TRIP_RUNS`, the rules of 1.06 (5.2 GB) for `RT3_RULES_RUNS` and, its folder `event-case`, `RT3_EVENT_RUNS`, the rivals (1.4 GB) for `RT3_RIVALS_RUNS` |
| Oracle Wine prefix, without its copy of the game | `wine-rt3.tar.gz` | 204 MB archive, ~0.6 GB unpacked | `.cache/wine-rt3/`; linked at `~/tools/wine-rt3` by the setup |
| Public Ghidra 12.2 distribution | `ghidra_12.2_PUBLIC_20261016.zip` | 570 MB | `.cache/ghidra_12.2_PUBLIC/` |

The save fixture variables name:
`RT3_SAVE` = `saves/Central west Pacific 1.gmc` (owner `.gmc`),
`RT3_CONTROL_SAVE` = `saves/rt3engine-bi-18290101-202.gms`,
`RT3_CONTROL_SAVE_2` = `saves/rt3c-bi-1829-02.gms`,
`RT3_TRACK_SAVE` = `saves/b1.gms` (populated British Isles save),
`RT3_MISMATCH_SAVE` = `saves/1.gms` (save whose consist differs from the
declared one), `RT3_C1_SAVES` = `saves/c1` (editor-session files). Native
play checkpoints and order logs live under `saves/acceptance/<run-id>/`.
The British Isles controlled-start fixtures are
`saves/rt3engine-bi-18290101-202.gms` and `saves/rt3c-bi-1829-02.gms`.
With them, since 2026-12-24, is one start made through each profile's own
program by `tools/oracle/save_start.sh`
([research-runs-v1.md](evidence/research-runs-v1.md)), each with a sidecar
`<name>.json` holding its digest and how it was made:
`saves/rt3c-bi-1829-105.gms` (`RT3_CONTROL_SAVE_105`, vanilla-105),
`saves/rt3c-bi-1829-106.gms` (community-106) and
`saves/rt3c-bi-1829-106-full.gms` (community-106-full). `rt3ctl save inspect` lists the
two community starts (`RT3_CONTROL_SAVE_106`, `RT3_CONTROL_SAVE_106_FULL`,
version 9901, #454); no game is started from them. `saves/rt3c-bi-1829-03.gms` is a hand-driven
vanilla-105 start of the same day, kept for comparison only.

The pinned public reference is `https://github.com/diegoami/OpenRT3.git` at
`2c8e817eb387c53b06eb85f1c861c19238fc8385`, restored into `.cache/OpenRT3`
and exported as `OPENRT3_REFERENCE` by `tools/artifacts.py`. It has no
licence file and is a read-only research reference: never copied,
translated, vendored or depended on. Ghidra, the JDK, Wine, rclone and Rust
are public downloads, listed in [`environment.md`](environment.md).

Commit evidence summaries, review records, and fixtures suitable for the
public repository. When a result depends on local files a later session or
reviewer needs, back up those files to the private project Drive while the
source machine is available and record where to retrieve them. Scratch
output in `review-tmp/` is disposable.

The game is copyrighted and the repository is public. Its bytes, and anything
embedding them (saves, captures, the prefix's copy of the game), never enter
git or a release; on Drive they stay private to the owner's account.

## The remote

Once per machine, the owner creates a remote `rt3drive` of type drive on
that account (its root is My Drive; the parts are under `rt3engine/`). It
needs a browser login:
`rclone config create rt3drive drive scope=drive`. rclone's shared Google
client_id is being retired during 2026, so the remote should get its own
`client_id` and `client_secret`
(https://rclone.org/drive/#making-your-own-client-id). As created on
2026-12-06 it has none and still uses the shared one (rclone warns of it
on each call); when that stops working, the owner adds their own and the
two variables below.

A `scope=drive` token can reach the whole account, not only `rt3engine/`.
The account holds only the owner's project files, and its token may be given
to the owner's own cloud sessions as a session secret (as onenil decided for
the same account on 2026-12-06). It is never committed. CI uses no
token: its install-backed checks self-skip without `RT3_HOME`.

## Uploading (the owner's machine)

`tools/artifacts.py push SRC PART` copies a local file or directory to a
Drive part, keeping its layout and its symbolic links. Run it from the
repository, with the shell setup of [`environment.md`](environment.md):

```sh
# The three installation profiles: each root's own directory, leaving out
# project tooling, user saves/screenshots/logs, installer downloads and
# temporary files. Each archive restores under .cache/profiles/<profile>/.
# (The 2026-12-06 RT3.tar.gz stays on Drive usable but is not the default.)
for profile in vanilla-105 community-106 community-106-full; do
  case "$profile" in
    vanilla-105) root="$RT3_HOME_105" ;;
    community-106) root="$RT3_HOME_106" ;;
    community-106-full) root="$RT3_HOME_106_FULL" ;;
  esac
  tar -C "$(dirname "$root")" \
    --exclude="${root##*/}/rt3ctl.exe" --exclude="${root##*/}/rt3play.exe" \
    --exclude="${root##*/}/play.cmd" --exclude="${root##*/}/goglog.ini" \
    --exclude="${root##*/}/drive-download-*" \
    --exclude="${root##*/}/Saved Games" --exclude="${root##*/}/Screenshots" \
    --transform "s,^${root##*/},profiles/$profile," \
    -cf - "$(basename "$root")" | gzip -1 > "review-tmp/$profile.tar.gz"
  python3 tools/artifacts.py push "review-tmp/$profile.tar.gz" \
    "profiles/$profile.tar.gz"
done

python3 tools/artifacts.py push review-tmp/saves saves
python3 tools/artifacts.py push ~/ghidra/rt3engine ghidra/rt3engine
for project in rt3-105 rt3-106c; do
  mkdir -p "review-tmp/ghidra-upload/$project"
  cp -a "review-tmp/ghidra/$project.gpr" "review-tmp/ghidra/$project.rep" \
    "review-tmp/ghidra-upload/$project/"
  python3 tools/artifacts.py push "review-tmp/ghidra-upload/$project" "ghidra/$project"
done
python3 tools/artifacts.py push review-tmp/research research/analysis-2026-12-24
tar -czf review-tmp/wine-rt3.tar.gz -C ~/tools --exclude=wine-rt3/drive_c/RT3 wine-rt3
python3 tools/artifacts.py push review-tmp/wine-rt3.tar.gz wine-rt3.tar.gz
```

The installation archives exclude what the game does not ship: the owner's
saves, screenshots and logs, this project's programs beside the game, and
installer downloads. Preserve each profile's recorded files (including
`RT3.exe.105` and the patch data) so the content fingerprint and archive
checksum stay reproducible; the recorded digests are in `artifacts.json`.
The prefix's `drive_c/RT3` is a copy of `RT3/`, so it is not uploaded twice.

Drive creates about one file a second, and the first, file-by-file upload of
the installation on 2026-12-06 also stalled resending its large files. Use
one archive per installation, uploaded in one resumable stream, with
`--transfers 2 --drive-chunk-size 64M` (rclone flags, after `push` too,
through `RCLONE_TRANSFERS=2` and `RCLONE_DRIVE_CHUNK_SIZE=64M`). Verify each
upload with `rclone check` or `rclone hashsum MD5` against the local file,
and record the local SHA-256 in `artifacts.json` `archives`.

When a new fixture is added, push it the same way and add it to
`artifacts.json`, under `env` if a test reads it through a variable and
under `required` if a part needs specific files to be complete.

### Native play evidence

When a play session is used as evidence, the person recording the result
backs up the closed session from the machine that ran it. Keep
`session.json` and `orders.jsonl` together in a fresh private Drive folder
under `saves/acceptance/`, preserving their relative paths. Reuse an existing
Drive copy of the input save if its SHA-256 matches. Otherwise include the
input save in the private run folder. Verify the uploaded files against the
local checksums and put the Drive-relative folder, input save and its hash,
and the client commit and session version in the evidence record.

For a pair in `.cache/m9-c6` with both files side by side, use a unique
run ID such as `m9-c6-2026-12-15-01`:

```powershell
Get-Item .cache/m9-c6/session.json,.cache/m9-c6/orders.jsonl -ErrorAction Stop | Out-Null
rclone copy .cache/m9-c6 rt3drive:rt3engine/saves/acceptance/m9-c6-2026-12-15-01 --include session.json --include orders.jsonl --immutable
rclone check .cache/m9-c6 rt3drive:rt3engine/saves/acceptance/m9-c6-2026-12-15-01 --include session.json --include orders.jsonl --one-way
```

The checkpoint carries the original absolute path and hash of its input
save. On another machine, restore the input save at that path and use a
client compatible with the recorded session version. The checkpoint and log
can move together. See [the checkpoint format](evidence/session-checkpoint-v1.md).

## Restoring (a cloud session or a new machine)

Preferred, with selectors handled by `tools/cloud-setup.sh`:

```sh
bash tools/cloud-setup.sh              # base: vanilla root + saves
bash tools/cloud-setup.sh profiles     # all three installation roots + saves
bash tools/cloud-setup.sh research     # private research outputs + pinned OpenRT3 checkout
bash tools/cloud-setup.sh ghidra       # Ghidra 12.2 zip + all three projects
bash tools/cloud-setup.sh wine         # oracle Wine prefix archive
bash tools/cloud-setup.sh ui           # original interface captures + guides
bash tools/cloud-setup.sh evidence     # private native UI evidence runs (large)
bash tools/cloud-setup.sh all          # every default part above, not the legacy RT3.tar.gz (large)
bash tools/cloud-setup.sh profiles ghidra wine   # selectors may be combined
```

`cloud-setup.sh` installs rclone into `~/.local/bin` if missing, expands the
selectors through `artifacts.json`, pulls each part, unpacks archives into
their own directories without overwriting another profile, verifies archive
SHA-256 before extraction, validates markers/required files and profile
content fingerprints, and writes `.cache/env.sh` exporting only variables
whose paths are actually present (after unsetting the managed `RT3_*` and
`OPENRT3_REFERENCE` variables, so a stale host variable cannot stand in for
an unrestored part). It is safe to run again. A marker from an
older manifest, a damaged installation or a missing required file is
invalidated and the part is pulled again; a corrupt archive is discarded
before extraction. A folder part (`saves`, `evidence`, …) is compared with
Drive on every run: what is missing or new there arrives, and a cached file
that differs is reported, never replaced, since it may be a session played on
in place. With `research` the setup also fetches the full history of a
shallow clone, which the address survey reads. In a cloud session (`CLAUDE_CODE_REMOTE=true`, or with
`SETUP_PROFILE=1`) it also adds a line to `~/.bashrc` that loads
`.cache/env.sh`. The environment's network access must reach
`downloads.rclone.org`, Google's APIs (`www.googleapis.com`,
`oauth2.googleapis.com`) and, for the research selector, `github.com`.

For the remote secret, give the cloud session the environment variables
`RCLONE_CONFIG_RT3DRIVE_TYPE=drive`, `RCLONE_CONFIG_RT3DRIVE_SCOPE=drive`
and `RCLONE_CONFIG_RT3DRIVE_TOKEN` (the whole token JSON, on one line). Once
the remote has its own client, add `RCLONE_CONFIG_RT3DRIVE_CLIENT_ID` and
`RCLONE_CONFIG_RT3DRIVE_CLIENT_SECRET`. The owner copies their values from
the `[rt3drive]` section of the local rclone config (`rclone config show
rt3drive`, run in their own terminal, not in an agent session whose output
is logged); the secret and the token are stored as session secrets.

Without the script, the underlying commands are:

1. `python3 tools/artifacts.py pull profiles` copies and unpacks the three
   clean installation archives into `.cache/profiles/...`, with saves;
   `pull research` includes the GitHub checkout; `pull all` takes every
   default part. The legacy
   `pull RT3.tar.gz` still restores the 2026-12-06 archive into `.cache/RT3`
   for compatibility. `pull oracle/ui-reference` adds the capture set under
   `.cache/oracle/ui-reference/`. A path under a layout part, such as
   `evidence/ui-costs-2026-12-22-01`, pulls just that piece.
2. `eval "$(python3 tools/artifacts.py env)"` points `RT3_HOME`,
   `RT3_HOME_105`, the profile roots and the save variables at the parts
   present in `.cache/`; `env --reset` (used by `.cache/env.sh`) first clears
   the managed variables so a stale host value cannot stand in for an
   unrestored part. Then `make test` runs the install-backed checks.
3. `python3 tools/artifacts.py verify` reports missing/stale markers,
   incomplete parts and wrong profile content; `verify-profiles [NAME...]`
   checks the `rt3-content/v1` fingerprint and `RT3.exe` SHA-256 of restored
   roots and names a wrong profile explicitly. `verify-drive [SELECTOR...]`
   compares cached folders with Drive file by file by checksum, and the
   archives on Drive with the SHA-256 recorded here, downloading nothing. It never substitutes vanilla
   for a requested 1.06 profile.
4. For the oracle, restore `wine` (the script links `~/tools/wine-rt3` and
   copies `.cache/profiles/vanilla-105` — or `.cache/RT3` if only the legacy
   archive was pulled — to `.cache/wine-rt3/drive_c/RT3` when present) and
   create the renamed Xvfb the scripts expect (`cp "$(command
   -v Xvfb)" ~/tools/bin/xvfb-rt3`). Wine and the display/capture packages
   are host dependencies ([`environment.md`](environment.md)). Take the
   capture lock before any boot. Files alone do not prove Wine or graphics
   work in a cloud container.
5. For Ghidra, restore `ghidra` (it unpacks
   `.cache/ghidra_12.2_PUBLIC_20261016.zip` there); JDK 25 from apt
   (`openjdk-25-jdk-headless`) is required. Open
   `.cache/ghidra/rt3engine/rt3.gpr` (vanilla program `RT3.exe`) or run the
   research projects `ghidra/rt3-105` (program `RT3-105.exe`) and
   `ghidra/rt3-106c` (program `RT3-106c.exe`) with `analyzeHeadless`;
   `tools/ghidra/headless.sh` covers the vanilla `rt3.gpr` project.

`cloud-setup.sh` and `artifacts.py` diagnose, with a non-zero exit where an
explicit request cannot be met: missing rclone/remote configuration (the
setup self-skips as documented), missing private artifacts, incomplete
downloads, corrupt archives, wrong profile/installation identity, stale
markers and insufficient disk space (needed bytes are recorded in
`artifacts.json`).

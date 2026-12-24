# Where artifacts live

[Decided by the owner, 2026-12-06, moving the project to cloud sessions; as
in goal2 and onenil] Everything the project needs is in the repository, so a
fresh clone (a cloud session included) has it, except the files that are
listed below. Those live in the folder **`rt3engine`** of the owner's
project Google Drive account (the account that also holds onenil's `1-0`
and goal2's folders), reached through the rclone remote `rt3drive` as
`rt3drive:rt3engine` (`artifacts.json`). They are pulled into the
git-ignored `.cache/`.

| What | Drive part | Size (2026-12-06) | Used by |
|---|---|---|---|
| The original installation (`RT3_HOME`), as one archive of the directory `RT3/` | `RT3.tar.gz` | 1.9 GB unpacked | every install-backed test and evidence check |
| The save fixtures | `saves/` | 38 MB | `RT3_SAVE`, `RT3_CONTROL_SAVE`, `RT3_CONTROL_SAVE_2`, `RT3_TRACK_SAVE` checks and evidence; the editor session's files go in `saves/c1/` (`RT3_C1_SAVES`, [c1-heading-protocol](evidence/c1-heading-protocol.md)) |
| Native play sessions used as evidence | `saves/acceptance/<run-id>/` | Varies | The checkpoint and order log needed to resume the owner's session |
| Native interface evidence that shows the original's art: installed frames, the real program's captures, its pair | `evidence/<run-id>/` | 112 MB (2026-12-22) | [`ui-first-playable-v1.md`](evidence/ui-first-playable-v1.md) |
| The original interface captures of game 1.05: 37 screenshots, `index.html` and `SHA256SUMS.txt` | `oracle/ui-reference/rt3-1.05-2026-12-18/` | 18.5 MB (2026-12-22) | the native play interface's reference; [`docs/evidence/original-ui-reference.md`](evidence/original-ui-reference.md) says what each capture shows |
| The Ghidra project of `RT3.exe` | `ghidra/rt3engine/` | 37 MB | decompilation work (`docs/evidence/pk4-format-v1.md`) |
| The oracle's Wine prefix, without its copy of the game, as one archive | `wine-rt3.tar.gz` | 0.6 GB unpacked | the oracle (`tools/oracle/`) |

Commit evidence summaries, review records, and fixtures suitable for the
public repository. When a result depends on local files a later session or
reviewer needs, back up those files to the private project Drive while the
source machine is available and record where to retrieve them. Scratch
output in `review-tmp/` is disposable.
Ghidra, the JDK, Wine, rclone and Rust are public downloads, listed in
[`environment.md`](environment.md).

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
tar -cf - -C "$RT3_HOME/.." "$(basename "$RT3_HOME")" --transform "s,^$(basename "$RT3_HOME"),RT3," | gzip -1 > review-tmp/RT3.tar.gz
python3 tools/artifacts.py push review-tmp/RT3.tar.gz RT3.tar.gz
python3 tools/artifacts.py push review-tmp/saves saves
python3 tools/artifacts.py push ~/ghidra/rt3engine ghidra/rt3engine
tar -czf review-tmp/wine-rt3.tar.gz -C ~/tools --exclude=wine-rt3/drive_c/RT3 wine-rt3
python3 tools/artifacts.py push review-tmp/wine-rt3.tar.gz wine-rt3.tar.gz
```

The prefix's `drive_c/RT3` is a copy of `RT3/`, so it is not uploaded twice.
The installation (1,177 files when it was archived; the inventory
`install-inventory-v1.json` counts what the game ships, not a user's saves
and logs, so it states fewer) and the prefix (over 900 files and its own
symbolic links, which `tar` keeps) go up as archives, and the saves and
the Ghidra project (a few files each) as directories. Drive creates about
one file a second, and the first, file-by-file upload of the installation
on 2026-12-06 also stalled resending its large files. A single archive
uploads in one resumable stream.

Use `--transfers 2 --drive-chunk-size 64M` for the large uploads (rclone
flags, after `push` too, through `RCLONE_TRANSFERS=2` and
`RCLONE_DRIVE_CHUNK_SIZE=64M`): with rclone's defaults the 2026-12-06
upload ran at about 140 KiB/s and resent files.

When a new fixture is added, push it the same way and add it to
`artifacts.json`, under `env` if a test reads it through a variable.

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

`bash tools/cloud-setup.sh` does steps 1 to 3 below: it installs rclone
into `~/.local/bin` if it is missing, pulls `RT3.tar.gz` and `saves`
(`all`: every part), deletes each archive once unpacked, and writes
`.cache/env.sh`. In a cloud session (`CLAUDE_CODE_REMOTE=true`, or with
`SETUP_PROFILE=1`) it also adds a line to `~/.bashrc` that loads that file,
so every later shell has `RT3_HOME` and the save variables. It can be the
cloud environment's setup script, or the agent's first command. The
environment's network access must reach `downloads.rclone.org` and Google's
APIs (`www.googleapis.com`, `oauth2.googleapis.com`).

1. Install rclone. In a cloud session, give it the remote from a secret
   rather than a config file: set the environment variables
   `RCLONE_CONFIG_RT3DRIVE_TYPE=drive`, `RCLONE_CONFIG_RT3DRIVE_SCOPE=drive`
   and `RCLONE_CONFIG_RT3DRIVE_TOKEN` (the whole token JSON, on one line).
   Once the remote has its own client, add
   `RCLONE_CONFIG_RT3DRIVE_CLIENT_ID` and `RCLONE_CONFIG_RT3DRIVE_CLIENT_SECRET`. The owner copies their values from the
   `[rt3drive]` section of the local rclone config (`rclone config show
   rt3drive`, run in their own terminal, not in an agent session whose
   output is logged); the secret and the token are stored as session
   secrets.
2. `python3 tools/artifacts.py pull` copies everything into `.cache/` and
   unpacks each `.tar.gz` part there (`.cache/RT3/`, `.cache/wine-rt3/`);
   `pull RT3.tar.gz saves` takes only the parts the tests need.
   `pull oracle/ui-reference` adds the original interface captures under
   `.cache/oracle/ui-reference/`.
3. `eval "$(python3 tools/artifacts.py env)"` points `RT3_HOME` and the
   save variables at `.cache/`. Then `make test` runs the install-backed
   checks.
4. For the oracle only: after the pull has unpacked the prefix, copy `.cache/RT3` to
   `.cache/wine-rt3/drive_c/RT3`, and make the prefix and the renamed Xvfb the oracle scripts expect
   (`ln -s "$PWD/.cache/wine-rt3" ~/tools/wine-rt3`;
   `cp "$(command -v Xvfb)" ~/tools/bin/xvfb-rt3`). Wine 9 is required
   ([`environment.md`](environment.md)). Take the capture lock before any
   boot, as there.
5. For Ghidra only: open `.cache/ghidra/rt3engine/rt3.gpr`.

`python3 tools/artifacts.py where` prints the remote, the parts and the local
directory.

# Headless orders, order log and checkpoints (v1 — declared model)

Claim level: **declared order model**. The order set, the built track geometry
and the checkpoint format are declared; original build costs, placement rules
and command semantics are not recovered. Established 2026-11-28, milestone 6,
claim C4.

## Declared rules

- **Station references.** `sim init` creates a checkpoint over station
  references: explicit `--station <slot>:<label>` entries, or the records of a
  save's station section (`--stations-from <save>`, label `station-<slot>` by
  default). Labels and the slot-to-station meaning are declared, not decoded.
- **Build track.** `sim build-track` builds a straight declared path between
  the two referenced station slots, with evenly spaced pieces at most 30 units
  apart and a declared length in `2.0 ..= 100_000.0` units. The from and to
  slots must exist and differ. This is not original geometry.
- **Buy train.** `sim buy-train` records a locomotive name and car names from
  the command line. No price, capacity or performance is inferred.
- **Assign schedule.** `sim assign-schedule` builds the two-stop schedule over
  the built path, with the declared dwell at the origin and no dwell at the
  destination, and validates it with the C3 run model.
- Building a track or buying a train clears any existing schedule; a schedule
  must be assigned after both.

## State, log and checkpoints

The canonical state text (`engine::orders::state_line`, fixed order and six
decimal places for distances) escapes spaces, `|`, backslashes and control
characters, so distinct names cannot produce the same text. It is hashed once
with SHA-256. The checkpoint is JSON:

```json
{"version":1,"seq":3,"log_sha256":"…","state_sha256":"…","state":{…}}
```

The order log is one JSON line per command:

```json
{"seq":1,"order":{"build-track":{"from":0,"to":1,"length":120.0}},"state_sha256":"…"}
```

Each command verifies the log against the checkpoint's `log_sha256`, applies
the order, appends the line with the new state hash and advances the
checkpoint. `sim replay` loads a checkpoint, verifies the log prefix against
`log_sha256`, re-applies every later line in sequence, and checks each line's
recorded `state_sha256`. A resumed replay and a replay from the initial
checkpoint therefore end byte-identically.

### Commit and recovery

Corrected 2026-12-02 for [#112](https://github.com/diegoami/rt3engine/issues/112).

**Writing a file.** A file is replaced through a new, exclusively created
temporary file with a short fixed-form name in the same directory. On Unix
the temporary file is created with mode `0600`, so it is private while the
data is written. It then takes the replaced file's permission bits, or for
a new file those an ordinary new file in that directory gets, is flushed,
and is renamed over the target. Only the permission bits carry over: the replaced file's
POSIX ACL and other extended attributes are never copied. The new file gets
whatever the directory's default ACL gives a new file, if any, so access can
change even when the numeric mode stays the same: a file-specific ACL entry
is lost, or replaced by an inherited one (a stated limit; the standard
library has no ACL interface, so copying needs a dependency or platform
calls; [#156](https://github.com/diegoami/rt3engine/issues/156)). Then, on Unix, the directory is synced. A
failure before the rename leaves the target as it was. A failed directory
sync after the rename is reported separately: the new contents are
visible, but they may not survive a power loss. `sim init` creates its
files by hard-linking the temporary file to the target, which fails instead
of replacing a file that appeared meanwhile; a file system without hard
links cannot initialize a pair.

**Not inside the installation (#163).** `sim init`, the three order commands
and `sim recover` refuse a checkpoint or log path inside the installation
root (`RT3_HOME`; these commands take no `--path`) before they lock or
create anything, with a plain error. The lock files sit beside the files, so
the two directories are what count; paths are compared as they resolve,
through links. The same rule for `sim session` is in
[session-checkpoint-v1.md](session-checkpoint-v1.md), *Links*; the
installation is read-only (`CLAUDE.md`). `sim replay` only reads and is not
asked.

**Windows.** The standard library has no directory flush, so that step is
skipped. There the ordering guarantees cover a process that stops, with
the files still visible afterwards; they do not cover a power loss. Files
are synced through handles with write access, which Windows requires. The
advice quotes paths with double quotes for `cmd.exe` and PowerShell.

**Order of writes.** The **log is the commit point**: an order is committed
when its line is in the log. An order command writes the log and syncs its
directory before it writes the checkpoint, so a durable checkpoint never
runs ahead of its log. Each failure says what happened:

| Failure | The order | Advice given |
|---|---|---|
| log not replaced | not committed; both files unchanged | it can be repeated |
| log replaced, directory not synced | in the log; the checkpoint not advanced | do not repeat it; run `sim recover` |
| checkpoint not replaced | committed; the checkpoint not updated | do not repeat it; run `sim recover` |
| checkpoint replaced, directory not synced | committed; the checkpoint updated | do not repeat it; run `sim recover` |

The advice prints the recovery command with each path quoted when it needs
quoting: single quotes for a POSIX shell, double quotes on Windows. A later order command facing a log that is
ahead of the checkpoint appends nothing. It names the committed sequence
numbers and the recovery command, and says to check the state with
`sim replay` before resubmitting an order whose result was not seen.

**Recovery.** `rt3ctl sim recover --checkpoint <file> --log <file>`
verifies the log the way `sim replay` does, and syncs the log and its
directory. Only then does it advance the checkpoint over the committed
lines. With nothing to roll forward it still syncs the checkpoint, so
running it again completes an interrupted recovery. Each order is applied
at most once. It prints `{"seq", "recovered", "state_sha256"}`.

**Verification.** Every line must end with LF, and the raw bytes of the
first `seq` lines must hash to the checkpoint's `log_sha256`. A line is
never re-serialized: the recovered checkpoint records the hash of the raw
bytes, so a number written with many digits verifies as written. Numbers
are read back exactly (`serde_json`'s `float_roundtrip`): a length reads as
the same `f64` the command parsed, so its geometry and state hash replay.
Without it, `2.0118345022201534` read one `f64` step away, crossed an `f32`
rounding boundary, and its committed order could not be recovered. Every
later line must hold no carriage return and be a JSON object with exactly
the fields the commands write, `seq`, `order` and `state_sha256`. Its
`seq` must follow in sequence, its order must parse, and it must replay to
its recorded `state_sha256`. Spacing and key order within a line are not
checked; the state hash covers the order's effect, not its spelling. Order
entry, `sim replay` and `sim recover` share this check and read a missing
log as empty at seq 0. So a log that one accepts, the others accept too,
and a recovered pair passes it again. CRLF terminators, an incomplete last
line, a changed prefix, an extra field and a line whose hash does not
replay are all refused, and the checkpoint is left as it was.

**One writer at a time.** `sim init`, the order commands and `sim recover`
take an exclusive operating-system lock for each file of the pair: a file
`.rt3ctl-<16 hex digits>.lock` beside it, named from a hash of its
lower-cased file name, so two spellings of one name on a case-insensitive
file system share it. Two commands that share either file are therefore
serialized, including two checkpoints naming one log. A second writer is
refused until the first finishes. The lock ends with the process, so a
crash leaves no stale lock; the lock files stay and are reused. The first
command on a pair needs write access to both directories to create them,
and says so when it cannot. `sim replay` only reads and takes no lock.

**Init protects histories.** `sim init` refuses when either file exists, or
when both arguments name the same file (compared with case-folded names).
It creates the checkpoint first and the log second, each without replacing
anything. A seq-0 checkpoint with no log is a usable pair, because a
missing log counts as empty at seq 0.

**Limit.** The format binds a checkpoint to its log by the prefix hash and
the replayable state, not by an identity. Two independent pairs with the
same stations and the same orders up to the checkpoint are
indistinguishable. Recovery against the other pair's log is accepted if its
later lines replay. Detection covers damaged and incompatible histories,
not compatible ones from another pair.

**Limits of the pair's paths** ([#156](https://github.com/diegoami/rt3engine/issues/156);
each is stated rather than fixed, with its reason):

- *The lock key is the case-folded file name.* On a case-sensitive file
  system, `sim init` therefore refuses two destinations that differ only in
  case (`data` and `DATA` in one directory): a false conflict, and a
  different file name avoids it. The key is not made case-sensitive because
  that would lose the protection on a case-insensitive file system (macOS,
  Windows), where `Data` and `DATA` are one file and two writers would not
  exclude each other; a false refusal is the safe side. The fold does not
  cover other aliases of one file, such as a Windows short name (`ORDERS~1`)
  for a long name, nor a hard link under another name; those are not
  detected. A test pins the fold: `lock_path_folds_case_in_the_name_only`.
- *Windows quoting in the recovery advice.* The advice double-quotes a path
  that needs quoting and does not escape it, so a valid path name that holds
  `$` or a backtick (PowerShell) or `%VAR%` (`cmd.exe`) can expand when the
  advice is pasted. No single form is literal in both shells, and the advice
  is meant to be pasted into either; a path of ordinary characters (letters,
  digits and `\/._-+=:,@`) is printed unquoted and is not affected. The
  command line still accepts each path literally if it is typed with the
  shell's own quoting.
- *Extended attributes* on a replaced file are not copied (see *Writing a
  file*): the standard library has no ACL interface, and copying would need
  a dependency or platform calls.

## Synthetic result

Two declared stations, a 120-unit track, `PlanetL` with cars `242 A1` and
`2D2`, dwell 2:

| Seq | Order | State SHA-256 |
|---|---|---|
| 0 | init | `0de50086fa86eaec311d60d5e634d54c47a31bf53d318607c14c50657527dbcd` |
| 1 | build-track | `10532b067a3673f7a7b2789ccff300256fab1c81aa84cb123ab0762d87ef82e3` |
| 2 | buy-train | `7bd417b98953f661eedaa54b01d9cf8af08289ee05bc396816353bce93de4762` |
| 3 | assign-schedule | `9c526411bf691fbedc5f756d9d302ff271489f6593c57caf2c7fb56f0829a23c` |

A replay from the seq-1 checkpoint and a replay from the seq-0 checkpoint print
identical output and the same final hash.

## Fixture result

The populated fixture's station section supplies 3 references; slots 0 and 1
are declared Bath and Gloucester, slot 2 is declared Tower. With the C3
fixture consist (`PlanetL` plus the first four typed car display names
`242 A1`, `242 A1`, `2-D-2`, `E-88`) and the default 5-tick origin dwell,
building a 2,054.776-unit track between slots 0 and 1 reaches final hash
`c53351cdb88921370785c32a2b9857f718c5147f15a3c9c3739cb0e5f463f857`. The
built path's measured length is `2054.77587890625` under f32 piece origins,
not the decoded C2 path length; the declared geometry is not the original
track.

## Open / divergences

- Original build rules, costs, station placement and command semantics are not
  recovered; the straight track and all labels are declared.
- The commands record and validate a schedule but do not run it; movement and
  the C5 cash flow are separate claims.
- File writes are atomic per file, a failure between the log and checkpoint
  writes is recovered by `sim recover`, and writers are serialized (see
  *Commit and recovery*). The joined session checkpoint of milestone 9 (C3)
  is a separate file and is not covered here.
- A checkpoint is rejected unless its state re-validates: non-empty station
  labels with unique slots, non-empty consist names, track endpoints that
  exist and differ, and schedule stops that reference existing stations and
  match the track endpoints. Duplicate station labels are allowed; the slot is
  the identity.
- No economy, company or AI state is part of the order checkpoint.

## Reproduce

```sh
export RT3_TRACK_SAVE="review-tmp/saves/b1.gms"
cargo test -p rt3ctl --test sim_orders
```

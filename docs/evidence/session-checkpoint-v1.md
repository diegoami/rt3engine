# Session checkpoint and timed log, version 1

`rt3ctl sim session` (`crates/rt3ctl/src/session_cmd.rs`, milestone 9 claim
C3, [#160](https://github.com/diegoami/rt3engine/issues/160)) keeps one
session from an original save as a **joined checkpoint** and a **timed order
log**, and resumes it in a later process. It is declared engine and CLI
behaviour, not a reading of any original file: the original save and
installation are read, never copied or written. The design is section 5 of
[m9-client-ui.md](../m9-client-ui.md). The digest the checks compare is the
session snapshot digest in [session-digest-v1.md](session-digest-v1.md).

## Commands

| Command | Effect | Writes |
|---|---|---|
| `init --save S --months N [--seed N] [--station slot:label]... [--saved-route] [--saved-consist]` | boots the session as `sim boot` does, at tick 0 | a new checkpoint, then a new empty log |
| `step --ticks N` | resumes and steps `N` ticks, stopping at the horizon | the checkpoint |
| `set-horizon --months M\|none` | resumes and applies `SetHorizon` at the current tick | a log line, then the checkpoint |
| `resume [--json]` | resumes and reports tick, month, horizon, order count and digest | nothing |
| `recover` | rolls the checkpoint forward over log lines committed after it | the checkpoint, after syncing the log |

Every command takes `--checkpoint`, `--log` and the installation root
(`--path`, else `RT3_HOME`). The boot inputs are recorded by `init` and are
not given again. The writing commands print a one-line JSON report:
`tick`, `month`, `horizon_months` (`null` is unbounded), `finished`,
`orders` and `state_sha256`, and `recover` adds `recovered`.

## The checkpoint

A pretty-printed JSON object with exactly these fields:

| Field | Meaning |
|---|---|
| `format` | `"rt3ctl-session-checkpoint"` |
| `version` | checkpoint format version, `1` |
| `session_version` | `SESSION_VERSION` of the engine that wrote it (3) |
| `boot` | `save` (absolute path), `save_sha256`, `months`, `seed`, `stations` (`[slot, label]` pairs), `saved_consist`, `saved_route` |
| `tick` | the session tick at save: time is part of the record |
| `month`, `horizon_months`, `finished` | the session's month, horizon in force and finished flag at that tick |
| `orders` | how many log lines the checkpoint covers |
| `log_sha256` | SHA-256 of those lines' bytes |
| `state_sha256` | the session snapshot digest at `tick` |

The checkpoint holds no copy of the session state: it is reproduced from the
save, the installation, the boot inputs and the log, and the recorded
digest is checked against it.

## The log

One JSON object per line, each ending in `\n`, with exactly the fields
`seq` (1, 2, …), `at_tick` (the session tick the order was applied at),
`order` (today only `{"set-horizon": {"months": M or null}}`) and
`state_sha256` (the digest just after the order). A missing log counts as
empty while the checkpoint covers no order.

## Resume

1. Read the checkpoint: the format name, then the format version and the
   session version, then every other field.
2. Check the log: every line complete and well formed, `seq` in sequence,
   and the covered lines' bytes hashing to `log_sha256`.
3. Boot: the installation root must exist, the save at `boot.save` must hash
   to `boot.save_sha256`, and the save's source map must be in the
   installation.
4. For each covered line: step to its `at_tick`, apply its order and compare
   the digest with the line's `state_sha256`. These lines already hash to
   `log_sha256`, so a failure here is the checkpoint's (`CheckpointCorrupt`):
   its inputs do not reproduce the log it recorded.
5. Step to the checkpoint's `tick`, then compare `state_sha256`, `month`,
   `horizon_months` and `finished`.
6. Replay any lines after the covered ones in the same way. Only `recover`
   accepts them; every other command refuses (below).

Every command replays from the boot, so the work grows with the tick. That
is enough for the CLI. The client keeps the session in memory and resumes
once.

## Commit order (#112)

Writes reuse the order commands' durable path, now shared in
`crates/rt3ctl/src/durable.rs` with no change in behaviour:

- **Replace.** Bytes go to a private temporary file in the same directory
  (mode `0600` on Unix), take the old file's permissions or the default,
  are flushed, renamed over the target, and the directory is synced.
- **Publish new.** `init` creates its files with a hard link, so it never
  replaces a file that appeared meanwhile.
- **Locks.** Each file of the pair has a lock file beside it, held for the
  whole command, so two writers on either file never interleave.

`set-horizon` commits the log first and syncs it before writing the
checkpoint, so a durable checkpoint never runs ahead of its log:

- **Log write fails** before the rename: nothing was committed, both files
  are unchanged, and the order can be repeated.
- **Checkpoint write fails** after the log committed: the command says the
  order is committed and not to repeat it. Every later command refuses with
  `LogMismatch`, naming the committed lines and `sim session recover`, which
  replays them once, checks their digests and advances the checkpoint.
- **Directory sync fails:** the command reports the write as not yet
  durable and names `recover`. That syncs the log, then advances or syncs
  the checkpoint, so a retry finishes an interrupted recovery.

`step` writes only the checkpoint. If that write fails, the checkpoint keeps
its earlier tick, and nothing is lost but the stepping.

`resume` only reads, and takes no lock, as `sim replay` does. Run while
`set-horizon` is between its two writes, it can see the new log line ahead of
the old checkpoint and refuse with `LogMismatch`. Repeated after the writer
finishes, it succeeds.

## Named refusals

A refused command writes nothing, so a corrupt or mismatched checkpoint is
never overwritten. Messages start `rt3ctl: <Name>: `.

| Refusal | When |
|---|---|
| `CheckpointCorrupt` | not JSON or not a session checkpoint; a field missing, extra or malformed; boot inputs that do not reproduce the log lines it covers; or a recorded tick, month, horizon, finished flag or digest that disagrees with what its inputs and log produce |
| `CheckpointVersion` | another checkpoint format version, or another session version (whose digests differ); read before the other fields |
| `LogMismatch` | an incomplete or malformed line, a `seq` out of order, covered lines that do not hash to `log_sha256`; after the checkpoint, a line before the session's tick or past its horizon, a refused order or a digest that does not match; or (the #112 case) committed lines after the checkpoint |
| `MapMismatch` | the recorded save is missing or hashes differently |
| `InstallMissing` | no installation root, or the save's source map is not in it |
| `BootFailed` | the recorded inputs no longer start a session (for example a changed catalogue) |
| `HorizonNotRaised` | `set-horizon` does not raise the horizon (the engine's refusal) |

## Checks

`crates/rt3ctl/tests/sim_session.rs`. The runs need `RT3_HOME` and
`RT3_TRACK_SAVE` and skip without them; the pre-boot refusals run
everywhere.

- `a_resumed_session_matches_the_uninterrupted_run`:
  - With no order, a session stepped 45 + 45 ticks and resumed in later
    processes has `sim boot --months 4`'s digest at month 3, and its end
    tick, month and digest.
  - A two-month session stops at tick 60 with `sim boot --months 2`'s end
    digest. `set-horizon --months 2` is refused, `--months 4` is logged at
    tick 60, and stepping 10 + 20 reaches tick 90, month 3.
  - The same order with steps of 60 and 30 reaches the same report.
  - One more tick changes the digest, and so does the same order at tick 30.
  - `none` raises a bounded horizon and is then refused.
- `a_failed_checkpoint_write_is_recovered_without_reapplying`: the
  checkpoint's directory is made read-only during `set-horizon`.
  - The error names the committed order and `recover`.
  - `step`, `set-horizon` and `resume` refuse with `LogMismatch` and change
    nothing.
  - `recover` rolls forward once (`recovered` 1, then 0), and the order is
    not applied twice: repeating it is refused as `HorizonNotRaised`.
- `a_failed_log_write_commits_nothing`: the log's directory is made
  read-only. Both files are unchanged, no temporary file is left, and the
  retry commits `seq` 1.
- `tampered_records_are_refused_by_name`:
  - `CheckpointCorrupt` for an edited tick, month, horizon, finished flag,
    digest or seed.
  - `LogMismatch` for an edited tick, order or digest, a cut line and a lost
    line.
  - `MapMismatch` for a changed or removed save.
  - `InstallMissing` for an installation without the map.
  - Each refused command leaves both files byte-identical, and the restored
    pair still resumes.
- `malformed_pairs_are_refused_before_booting`, without an installation:
  - `CheckpointCorrupt` for bad JSON, the order commands' format name, a
    missing or extra field, a bad station, a bad digest and zero months.
  - `CheckpointVersion` for format version 2, even with unknown fields, and
    for session version 2.
  - `LogMismatch` for a malformed extra line.
  - `MapMismatch` for a save digest that differs.
  - `InstallMissing` with no root.
- `init_protects_an_existing_session`: `init` replaces neither an existing
  checkpoint nor an existing log.
- Unit tests in `session_cmd.rs` cover option parsing per subcommand and the
  strict log-line form.
- Mutations, each caught by the tests above:
  - not comparing the checkpoint's month, horizon and finished flag
    (`tampered_records_are_refused_by_name`);
  - skipping the covered lines' `log_sha256` check (the same test);
  - accepting lines committed after the checkpoint without `recover`
    (`a_failed_checkpoint_write_is_recovered_without_reapplying`).

The engine's own tests cover the digest's response to the economy, the
companies, the AI counters and train movement, and replay of a
`SetHorizon` across the old bound
([session-digest-v1.md](session-digest-v1.md)).

## Not in this version

- The client's build, buy and dispatch orders as session orders (C5).
- The client's Save, Quit and Resume screens.
- View state beside the checkpoint.

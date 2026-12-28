# Session checkpoint and timed log, version 1

This page describes version 1, which names no installation profile. A game
begun under a named profile is of version 2:
[session-identity-v1.md](session-identity-v1.md) (#456).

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
| `init --save S --months N [--seed N] [--station slot:label]... [--saved-route] [--saved-consist] [--saved-position]` | boots the session as `sim boot` does, at tick 0 | a new log holding only its header, then a new checkpoint |
| `init --map NAME --months N [--seed N] [--costs]` | starts from a map of the installation with no save (M10 C4), as a sandbox or, with `--costs`, as a game where building costs money ([costs-v1.md](costs-v1.md)): [m10-scenario-start-v1.md](m10-scenario-start-v1.md) | a new log and a new checkpoint whose `boot` holds `map` and `map_sha256` in place of `save` and `save_sha256` |
| `step --ticks N` | resumes and steps `N` ticks, stopping at the horizon, or where the map asks something: it then says so and how to answer (#397) | the checkpoint |
| `set-horizon --months M\|none` | resumes and applies `SetHorizon` at the current tick | a log line, then the checkpoint |
| `route --from N --to N` | resumes, finds a path between the N-th and the M-th built station (numbered from 1 in build order) with the declared route search ([m10-grade-v1.md](m10-grade-v1.md)) from the nearest pair of their free connection points (for a trackside station, the free ends of its own track, and the next pair where the nearest has no route), and commits it as one `BuildTrackPath` order at the current tick; refused, writing nothing, with no such station, two stations already joined, a station with no free point, or no route | a log line, then the checkpoint |
| `order --order '<json>'` | resumes and applies any order, given in its log form (below), at the current tick (#181) | a log line, then the checkpoint |
| `resume [--json]` | resumes and reports tick, month, horizon, order count and digest | nothing |
| `recover` | rolls the checkpoint forward over log lines committed after it | the checkpoint, after syncing the log |

Every command takes `--checkpoint`, `--log` and the installation root
(`--path`, else `RT3_HOME`). The boot inputs are recorded by `init` and are
not given again. A command that advises `recover` prints it with the
pair's paths quoted for the shell, and with `--path` when the command was
given one, so it runs as printed. The writing commands print a one-line JSON report:
`tick`, `month`, `horizon_months` (`null` is unbounded), `finished`,
`orders` and `state_sha256`, and `recover` adds `recovered`. A game with the map's news
also has `asked` (event, text and answers) while something is asked, and `not_applied`, what events did that
this version has nothing for, by name, when there is any.

## The checkpoint

A JSON object with exactly these fields, in its canonical form: the bytes
must equal `serde_json`'s pretty rendering of the parsed object (keys sorted)
and a newline. This is checked first, before the versions are read. A file
that is not canonical is `CheckpointCorrupt`: a member given twice (which a
JSON reader would collapse to its last value, a `version` included),
reordered or reformatted.

| Field | Meaning |
|---|---|
| `format` | `"rt3ctl-session-checkpoint"` |
| `version` | checkpoint format version, `1` |
| `session_version` | `SESSION_VERSION` of the engine that wrote it (5) |
| `session_id` | 64 hex digits drawn once by `init` (SHA-256 over the system's random source where there is one, the clock, the process and the checkpoint path) and kept by every later write; not part of the session digest |
| `log` | the log's path relative to the checkpoint's directory, `/`-separated, computed by `init` from the two canonical directories; every later command refuses (`LogMismatch`) a `--log` that does not give the same relative path, before reading it |
| `boot` | `save` (absolute, canonical path; `init` refuses a path that is not UTF-8, and a reader refuses one that is not absolute), `save_sha256`, `months`, `seed`, `stations` (`[slot, label]` pairs), `saved_consist`, `saved_route`, and `saved_position` (written only when true; absent means false, as in checkpoints from before the flag), plus `saved_position_basis` (`lead_car` for new opted-in boots; absent preserves train-anchor placement); a reader accepts only inputs `init` accepts: stations on the slots 0 and 1, each once and with a label, and none with `saved_route`. A map start with costs also has `costs`, the version of the declared rates, `1`; absent means a sandbox. A map start judged by the map's own rules has `rules`, the version of the facts it is judged by, `1` to `6` ([scenario-rules-v1.md](scenario-rules-v1.md)); absent, as in every game made before 2026-12-23 and in *Go West!*, means none. A map start with bridges over water has `bridges`, the version of their rules, `1` ([bridges-v1.md](bridges-v1.md)); absent, as in every game made before them, track lies on the water. A map start whose trains carry the map's goods has `freight`, the version of those rules, `1` ([train-cargo-v1.md](train-cargo-v1.md)); absent, as in *Go West!* and in every game made before them, a trip earns the declared fare. A map start in which the company can own several trains has `trains`, `1` ([several-trains-v1.md](several-trains-v1.md)); absent, as in *Go West!* and in every game made before 2026-12-23, a purchase replaces the one train. A map start in which the company builds only where it has the rights has `territories`, `1` ([territory-rules-v1.md](territory-rules-v1.md)); absent, as in *Go West!* and in every game made before it, it builds anywhere. A map start with the original's price of track and the locomotives of the date has `market`, `1` ([locomotives-on-sale-v1.md](locomotives-on-sale-v1.md)); absent, as in *Go West!* and in every game made before it, track is $70 a unit and every type is sold. A map start whose news is told, whose choices are asked and whose effects are applied has `events`, `1` ([scenario-effects-v1.md](scenario-effects-v1.md)); absent, as in *Go West!* and in every game made before it, it is not. An open question is not stored either: it follows from the log, and a pair kept while one is open opens at it. The goods themselves are not stored: they follow from the map, the seed and the log |
| `tick` | the session tick at save: time is part of the record |
| `month`, `horizon_months`, `finished` | the session's month, horizon in force and finished flag at that tick |
| `orders` | how many order lines of the log the checkpoint covers |
| `log_sha256` | SHA-256 of the bytes of the log's header line and those order lines |
| `state_sha256` | the session snapshot digest at `tick` |

The checkpoint holds no copy of the session state: it is reproduced from the
save, the installation, the boot inputs and the log, and the recorded
digest is checked against it.

## The log

One JSON object per line, each ending in `\n` and in canonical compact form
(keys sorted, no spaces, no member twice). The first line is the header,
exactly `{"format":"rt3ctl-session-log","session_id":"<id>","version":1}`
with the checkpoint's `session_id`. A log is never optional: `init` creates
it, header included, before the checkpoint. A missing log, an empty one, or
one whose header names another session or format is `LogMismatch`, so no
other log is ever taken for a checkpoint's own, even at zero orders. A
copy of the log at another place has the right header and prefix, so the
checkpoint also names its log's place (`log`, above): a checkpoint is used
only with the log at that relative path. A pair may be moved, both files
together, keeping their relative places. (A byte-for-byte copy of a whole
pair is the same session: the CLI cannot tell copies apart and does not
try.)

**Links.** Every command first refuses a checkpoint or log path that is a
symbolic link (dangling or not), before it locks, reads or writes
anything. With a link, the file read, its lock, the directory synced and
the entry replaced could disagree. Directories on the way may be links:
the files' own names may not.

**The installation is not written to (#163).** Every `sim session` command
first refuses a checkpoint or log path inside the installation root (`--path`,
else `RT3_HOME`) as a plain error, before it locks, reads or writes anything:
the installation is read-only, and the lock files sit beside the files, so
the two directories are what count. Paths are compared as they resolve, with
the directories' links followed and a link in a file's own name followed to
its end, dangling or not, so a link into the installation is refused as the
directory itself is. With no root, or a root that does not exist, nothing is
refused. The order commands (`sim init`, `build-track`, `buy-train`,
`assign-schedule`, `recover`) refuse the same, with the root from `RT3_HOME`
alone (they have no `--path`); `sim replay` writes nothing and is not
asked ([orders-v1.md](orders-v1.md), *Writing a file*).

Each order line after the header has exactly the fields:

- `seq` (1, 2, …);
- `at_tick`, the session tick the order was applied at;
- `checkpoint_sha256`, the SHA-256 of the checkpoint file the line was
  appended against;
- `order`, the order in its log form (below);
- `state_sha256`, the digest just after the order.

Both digests must be 64 lower-case hex digits; that is checked before any
boot.

**Order forms** (#181). An order is an object with one member, named as the
order's canonical text names it, holding exactly the members below. Keys are
sorted, as everywhere in the log.

| Order | Form |
|---|---|
| `SetHorizon` | `{"set-horizon":{"months":M}}`, `M` a whole number or `null` (unbounded) |
| `BuildTrackPath` | `{"build-track-path":{"joins":[J,J],"points":[[x,z],…]}}` |
| `AssignSchedule` | `{"assign-schedule":{"dwell_ticks":D,"stops":[S,…],"train":T}}` |
| `BuyTrain` | `{"buy-train":{"cars":["…",…],"locomotive":"…"}}` |
| `RemoveLastBuild` | `{"remove-last-build":{}}` |
| `RetireTrain` | `{"retire-train":{"train":T}}`, in a game with several trains ([several-trains-v1.md](several-trains-v1.md), #383) |
| `ReplaceLocomotive` | `{"replace-locomotive":{"locomotive":"…","train":T}}`, in a game with several trains ([several-trains-v1.md](several-trains-v1.md)) |
| `AnswerChoice` | `{"answer-choice":{"answer":N,"event":E}}`, the answer from 1 of the event that is asked ([scenario-effects-v1.md](scenario-effects-v1.md), #397) |
| `BuyAccess` | `{"buy-access":{"territory":T}}`, `T` the territory's id in the map ([territory-rules-v1.md](territory-rules-v1.md), #385) |
| `BuildStation` | `{"build-station":{"at":[x,z],"heading":H}}`, the coordinates and the heading written as floats (M10 C5) |
| `BuildStationOnTrack` | `{"build-station-on-track":{"at":[x,z],"flipped":true,"path":P}}`: a point of the line of path `P`, counted from 0 in build order, and the side of it ([m10-stations-v1.md](m10-stations-v1.md), *Stations on track*, #353) |
| `BuildTracksideStation` | `{"build-trackside-station":{"at":[x,z],"heading":H}}`, as `BuildStation` ([m10-stations-v1.md](m10-stations-v1.md), *Trackside stations*, #353) |

A join `J` (start, then end) is `null` for a free end, or one of
`{"chain-end":{"chain":C,"piece":P}}`, `{"station":{"point":N,"station":S}}`
`{"committed-end":{"end":E,"path":P}}` and, since #360,
`{"branch":{"path":P}}`. A coordinate is a JSON number in
the serializer's canonical round-trip spelling (`serde_json` with
`float_roundtrip`): the exact text it writes for the `f64`, which reads back
to the same value and always has a fraction or an exponent (`1.0`, `-0.0`,
`1e+21`), so a path round-trips bit for bit. Another spelling of the same
value, even a shorter one such as `1e21`, is not that text. Since `--order` takes only the canonical text,
`[1e21,2.0]` is refused there, and the message gives `[1e+21,2.0]`. Each order has one form: an integer coordinate, a member
missing, extra or of another type, a whole number out of range (a station
point above 255), an unknown join kind or an unknown order is refused, in
the log as `LogMismatch` and as `--order` before anything is read or locked.
`--order` must be exactly the canonical text the log line will hold, so it
has one spelling too: the order read from it is written again and compared
with the argument. That also refuses what `serde_json` alone would accept as
another order or as a float: a member given twice (it keeps the last), a
bare `-0` and a whole number past `u64` (it reads both as floats), spaces and
other key orders. The refusal names the canonical text to write.

The log stays version 1. A log written before #181 holds only `set-horizon`
lines, which read as before. An older `rt3ctl` refuses a newer order as an
unknown order (`LogMismatch`) rather than misreading it. Order lines are numbered from 1 after the header, as their `seq`; a
message's "log line N" is order line N.

## Resume

0. Before anything is locked or read, every command but `init` checks that
   the log's directory exists: a log in a directory that is not there is
   `LogMismatch` (#162), not a plain error. (`init` has no checkpoint yet.)
1. Read the checkpoint: its canonical form, the format name, then the format
   version and the session version, then every other field.
2. Check the log's place: its path relative to the checkpoint's directory
   (both directories resolved) must equal the `log` the checkpoint records,
   so a copy of the log with the same name in another directory is
   `LogMismatch` (#162). Then check the log: this session's header, every
   line complete and well formed, `seq` in sequence, and the header and
   covered lines' bytes hashing to `log_sha256`.
3. Boot: the installation root must exist, the save at `boot.save` must hash
   to `boot.save_sha256`, and the save's source map must be in the
   installation. The boot derives the track site from the save's building
   markers ([track-orders-v1](track-orders-v1.md), *The site of a save
   session*), so a replay has the footprints the played session had.
4. For each covered line: step to its `at_tick`, apply its order and compare
   the digest with the line's `state_sha256`. These lines already hash to
   `log_sha256`, so a failure here is the checkpoint's (`CheckpointCorrupt`):
   its inputs do not reproduce the log it recorded.
5. Step to the checkpoint's `tick`, then compare `state_sha256`, `month`,
   `horizon_months` and `finished`.
6. A line after the covered ones can only be an interrupted commit: at most
   one line, whose `checkpoint_sha256` is this checkpoint file's SHA-256 and
   whose `at_tick` is its tick. Such a line is replayed and checked like the
   others; anything else is `LogMismatch`, so another session's log, even
   one that replays cleanly from the same boot, is never rolled forward:
   two sessions booted alike differ in `session_id`, so their checkpoint
   files differ even when their states are equal.
   Only `recover` accepts the line; every other command refuses (below).

Every command replays from the boot, so the work grows with the tick. That
is enough for the CLI. The client keeps the session in memory and resumes
once.
With freight the map's trade is worked out again too: the three years before the opening
in up to a second, and thirty years of a large map in about four
([measured](train-cargo-v1.md#speed-of-the-program)).

## Commit order (#112)

Writes reuse the order commands' durable path, now shared in
`crates/rt3ctl/src/durable.rs` with no change in behaviour:

- **Replace.** Bytes go to a private temporary file in the same directory
  (mode `0600` on Unix), take the old file's permissions or the default,
  are flushed, renamed over the target, and the directory is synced.
- **Publish new.** `init` creates its files with a hard link, so it never
  replaces a file that appeared meanwhile. It publishes the log first and
  the checkpoint second. If the checkpoint cannot be created, the log is
  left, belonging to no checkpoint, and the error says to remove it before
  running `init` again (which refuses an existing log).
- **Locks.** Each file of the pair has a lock file beside it, held for the
  whole command, so two writers on either file never interleave. The
  writing commands take the locks before reading anything, and refuse first
  a checkpoint or log path that is itself one of the two lock files' paths.
  A lock file is never reached through a symbolic link: an existing lock
  path that is not a regular file is refused, a new one is created
  exclusively (which does not follow a link), and the opened file must
  still be the regular file at the path. A refusal thus never creates a
  data file through its lock. (The order commands keep their own lock
  opening from #112, unchanged.) The first
  command on a pair creates the lock files and leaves them, even when it is
  refused. In a read-only directory with no lock file yet, a writing
  command fails at the lock, before it reads the checkpoint, and so reports
  that instead of a named refusal.
- **The window's hold (#314).** The store the play window keeps a pair
  with holds both locks for as long as it lives. The window's Reopen lets
  them go (`release_locks`), opens the pair again (`reopen`, with the
  same refusals as `resume`) and takes them back (`lock_again`) when the
  pair cannot be opened. A store whose locks were released and not taken
  back, or that lost them to another program, writes nothing more.

`set-horizon` first makes the checkpoint it loaded durable (the file and its
directory): an earlier `step` or order may have left it visible but unsynced,
and the new line is bound to that very file. If that sync fails, nothing is
committed and both files are unchanged. It then commits the log and syncs it
before writing the checkpoint, so a durable checkpoint never runs ahead of
its log, and a durable line never follows a checkpoint other than its own:

- **Log write fails** before the rename: nothing was committed, both files
  are unchanged, and the order can be repeated.
- **Checkpoint write fails** after the log committed: the command says the
  order is committed and not to repeat it. Every later command refuses with
  `LogMismatch`, naming the committed lines and `sim session recover`, which
  replays them once, checks their digests and advances the checkpoint.
- **Directory sync fails:** the command reports the write as not yet
  durable and names `recover`. That syncs the log, then advances or syncs
  the checkpoint, so a retry finishes an interrupted recovery. `recover`
  always syncs the log it read (file and directory) and leaves the
  checkpoint unchanged if that fails for any reason.

`step` writes only the checkpoint. If the write fails before the rename, the
checkpoint keeps its earlier tick, and nothing is lost but the stepping. If
only the directory sync fails, the new tick is already in place and the
command names `recover`, which makes it durable.

`resume` only reads, and takes no lock, as `sim replay` does. Run while
`set-horizon` is between its two writes, it can see the new log line ahead of
the old checkpoint and refuse with `LogMismatch`. Repeated after the writer
finishes, it succeeds.

## Named refusals

A named refusal writes neither file, so a corrupt or mismatched checkpoint
is never overwritten (only the lock files above may appear). Messages start
`rt3ctl: <Name>: `. Failures that are not about the pair's content, such as
a held lock, a file that cannot be written or synced, a pair path on a lock
file's path, a checkpoint or log path that is a symbolic link, one inside
the installation root (#163), or `init` finding a checkpoint or log already
there, are reported as plain errors without a name.

| Refusal | When |
|---|---|
| `CheckpointCorrupt` | not JSON, not canonical or not a session checkpoint; a field missing, extra or malformed (a save path that is not absolute, or boot inputs `init` refuses, included); boot inputs that do not reproduce the log lines it covers; or a recorded tick, month, horizon, finished flag or digest that disagrees with what its inputs and log produce |
| `CheckpointVersion` | another checkpoint format version, or another session version (whose digests differ); read before the other fields |
| `LogMismatch` | a log at another place than the checkpoint records (in another directory, or in a directory that is not there); a missing or empty log, or a header that is not this session's; an incomplete, malformed or non-canonical line, a malformed digest, a `seq` out of order, covered lines that do not hash to `log_sha256`; after the checkpoint, more than one line, a line not appended against this checkpoint file at its tick, a refused order or a digest that does not match; or (the #112 case) a committed line after the checkpoint, for every command but `recover` |
| `MapMismatch` | the recorded save is missing or hashes differently |
| `InstallMissing` | no installation root, or the save's source map is not in it |
| `BootFailed` | the recorded inputs no longer start a session (for example a changed catalogue) |
| `HorizonNotRaised` | `set-horizon`, or `order` with a `set-horizon` form, does not raise the horizon (the engine's refusal) |
| `TrackRefused` | the engine refuses an `order`'s `BuildTrackPath`; the detail is its `track::Refusal` (#181) |
| `DispatchRefused` | the engine refuses an `AssignSchedule`; the detail is its `DispatchRefusal` |
| `BuyRefused` | the engine refuses a `BuyTrain`; the detail is its `BuyRefusal` |
| `UndoRefused` | the engine refuses a `RemoveLastBuild`; the detail is its `UndoRefusal` |
| `RetireRefused` | the engine refuses a `RetireTrain`; the detail is its `RetireRefusal` |
| `ReplaceRefused` | the engine refuses a `ReplaceLocomotive`; the detail is its `ReplaceRefusal` |
| `AccessRefused` | the engine refuses a `BuyAccess`; the detail is its `AccessRefusal` |
| `ChoiceRefused` | the map asks something: the engine refuses any order but its answer or a longer horizon (`ChoiceOpen`), or the answer to what is not asked; the detail is its `ChoiceRefusal` (#397) |

A malformed `--order` (not JSON, or not an order's form) is an argument
error, reported before anything is read, locked or booted.

## Checks

`crates/rt3ctl/tests/sim_session.rs`. Every command runs with `RT3_HOME`
unset and the installation given by `--path`. The runs need `RT3_HOME` and
`RT3_TRACK_SAVE` to find the installation and the fixture and skip without
them; the pre-boot refusals run everywhere.

- `a_resumed_session_matches_the_uninterrupted_run`:
  - With no order, a session stepped 45 + 45 ticks and resumed in later
    processes has `sim boot --months 4`'s digest at month 3, and its end
    tick, month and digest.
  - A two-month session stops at tick 60 with `sim boot --months 2`'s end
    digest. `set-horizon --months 2` is refused, `--months 4` is logged at
    tick 60, and stepping 10 + 20 reaches tick 90, month 3.
  - The same order with steps of 60 and 30 reaches the same report, and so
    does a live in-memory session (`Session::from_save` with the same
    inputs, stepped to 60, extended, stepped 30) that never saved: the
    same tick, month, order count and digest.
  - One more tick changes the digest, and so does the same order at tick 30.
  - `none` raises a bounded horizon and is then refused.
- `a_failed_checkpoint_write_is_recovered_without_reapplying`: the
  checkpoint's directory, whose name has a space, is made read-only during
  `set-horizon`.
  - The error names the committed order and the recovery command.
  - `step`, `set-horizon` and `resume` refuse with `LogMismatch` and change
    nothing.
  - The committed line with a wrong digest is not rolled forward.
  - The advised command, run through the shell as printed with `RT3_HOME`
    unset, rolls forward once (`recovered` 1, then 0), and the order is not
    applied twice: repeating it is refused as `HorizonNotRaised`.
- `a_failed_log_write_commits_nothing`: the log's directory is made
  read-only. Both files are unchanged, no temporary file is left, and the
  retry commits `seq` 1.
- `an_order_waits_for_a_durable_checkpoint`: with the checkpoint and the log
  in separate directories and the checkpoint's directory unsyncable (mode
  `0300`), `step` reports tick 30 as saved but not durable, and
  `set-horizon` commits nothing. Once the directory can be synced, the order
  commits at tick 30.
- `recovery_refuses_a_log_from_another_checkpoint`: another session's log
  is refused by its header in `recover`, `step` and `resume`: a session at
  tick 30 given a log whose line was appended at tick 60, a session in the
  very same state (the same save bytes at another path), and a session
  initialized identically from the same save path, which differs only in
  `session_id`. The session's own log beside its own older checkpoint
  (tick 30) is refused by the line's binding. That line beside its own
  checkpoint recovers to the session's report. A second line after it is
  refused.
- `tampered_records_are_refused_by_name`:
  - `CheckpointCorrupt` for an edited tick, month, horizon, finished flag,
    digest or seed; for a covered line's digest changed together with
    `log_sha256`; for a member given twice; and for the same checkpoint
    reformatted.
  - `LogMismatch` for an edited tick, order or digest, a member given twice,
    a cut line and a lost line.
  - `MapMismatch` for a changed or removed save.
  - `InstallMissing` for an installation without the map.
  - Each refused command leaves both files byte-identical, and the restored
    pair still resumes.
- `malformed_pairs_are_refused_before_booting`, without an installation:
  - `CheckpointCorrupt` for bad JSON, the order commands' format name, a
    missing or extra field, a bad station, a bad digest, zero months, a
    relative save path, a short `session_id`, a `version` given twice
    (corrupt, not a version mismatch), three stations, two on one slot, an
    empty label, slot 2, the saved route with a declared station, and a
    `log` that is empty, absolute or not in the form `init` records.
  - `CheckpointVersion` for format version 2, even with unknown fields, and
    for session version 2.
  - `LogMismatch` for a malformed extra line, and for a log that is empty,
    missing (and not created) or another session's; and for a
    byte-identical copy of the log at another path.
  - `MapMismatch` for a save digest that differs.
  - `BootFailed` for a recorded save that hashes as recorded but is not a
    save the engine can start from.
  - `InstallMissing` with no root.
- `init_protects_an_existing_session`: `init` replaces neither an existing
  checkpoint nor an existing log.
- `a_committed_order_cannot_be_stranded_by_another_log`: after an order is
  committed and the checkpoint write fails, a retry pointed at an absent
  log, at another session's log, or at a stale copy of the session's own
  log taken before the order is `LogMismatch` and creates nothing. With
  the log's directory unsyncable, `recover` fails and leaves the
  checkpoint; then it rolls the order forward, and the pair, moved with
  both directories, still resumes.
- `a_data_path_link_is_refused` (Unix): a log path that is a link to the
  checkpoint's absent lock file, a log path linked to the real log, and a
  checkpoint path linked to the real checkpoint are each refused by
  `step`, `set-horizon`, `recover` and `resume`. Nothing is created
  through the link, and both files are unchanged.
- `a_partial_init_leaves_no_checkpoint`: with the checkpoint's directory
  read-only, `init` leaves the log, no checkpoint and advice to remove the
  log, and a second `init` refuses the leftover log.
- `a_lock_file_link_is_not_followed` (Unix): a lock file that is a link to
  the absent log is refused by `step`, `set-horizon` and `recover`, and the
  log is not created.
- `a_pair_path_on_a_lock_file_is_refused`: a log path that is the
  checkpoint's lock file is refused by `step` and `recover` without
  creating it.
- `init_refuses_a_save_path_it_cannot_record` (Unix): a save reached through
  a UTF-8 link whose real name is not UTF-8 is refused, and nothing is
  published.
- Unit tests in `session_cmd.rs` cover option parsing per subcommand, the
  required header (missing, absent from an order-only log, another
  session's, another version or format) and the strict, canonical log-line
  form (a member twice, reordered keys, spaces, short or upper-case
  digests), and the relative log path between directories (the same, a
  sibling, an ancestor, a descendant with a space, the root, and none
  without a shared root).
- `client_orders_are_logged_and_resumed` (C5, #181) runs on a
  `--saved-route` session, whose saved stations Bath and Gloucester are
  attached to the saved chain, so a dispatch can name them. One process per
  command:
  - `UndoRefused: NothingToRemove` before any build;
  - at tick 5, a spur from a chain end (the first a fixed search over chain
    ends, headings and lengths finds accepted, so the test holds no
    coordinate of the private map), then a purchase of the catalogue consist;
  - then an empty path, `TrackRefused` with the engine's reason, and a
    purchase with no locomotive name, `BuyRefused: BadLocomotiveName` (#183);
  - at tick 8, `DispatchRefused: StopNotOnChain { station: 99 }`, then the
    bought train 1 between Bath and Gloucester, dwell 5;
  - at tick 18, the undo, accepted while the train runs, because the spur is
    off its route.

  Each refusal leaves both files byte-identical. After 7 more ticks,
  `resume` replays the four lines against their digests and reports the
  tick and the digest of a live in-memory session that applied the same
  orders at the same ticks (`Session::from_save_with_saved_route` with the
  same inputs). The log holds exactly the four forms sent, at ticks 5, 5,
  8 and 18. A `TrainOnTrack` undo cannot be reached on the fixture: a path
  between two attached stations would join the chain inside, which is
  `JunctionUnsupported`. The engine's and the client core's tests cover it.
- `a_malformed_order_is_refused_before_booting`: `--order` that is not
  JSON, has an integer coordinate (`1`, `-0`, `18446744073709551616`), names
  an unknown order, repeats a member (inside the order's payload or inside a
  join; the top-level case is the unit test's) or has a space, and `order` without `--order`, are refused with no installation,
  and no file appears (not even a lock file).
- Unit tests `every_order_round_trips_through_its_log_form` (every order and
  join kind, coordinates such as `0.1 + 0.2`, `-0.0` and `1e21` bit for bit,
  canonical text) and `other_spellings_of_an_order_are_refused` (17 other
  spellings) cover the order forms. `the_log_forms_are_pinned` holds each
  form as literal text, every join kind included, in both directions, so a
  member renamed in the writer and the reader together fails.
  `the_order_argument_is_the_canonical_text` refuses repeated members (top
  level and nested), `-0`, a whole number past `u64`, another key order, a
  space and `1.50`.
- Mutations, each caught by the tests above:
  - accepting an integer coordinate, an extra member, or
    `{"remove-last-build":null}` (`other_spellings_of_an_order_are_refused`);
  - not comparing `--order` with its canonical text
    (`the_order_argument_is_the_canonical_text` and
    `a_malformed_order_is_refused_before_booting`);
  - renaming the station join's `point` in the writer and the reader
    (`the_log_forms_are_pinned`);
  - swapping a chain end's piece and chain, or a path's two joins
    (`every_order_round_trips_through_its_log_form`);
  - naming a dispatch refusal as another kind, or swapping the track and
    purchase names (`client_orders_are_logged_and_resumed`);
  - not comparing the checkpoint's month, horizon and finished flag
    (`tampered_records_are_refused_by_name`);
  - skipping the covered lines' `log_sha256` check (the same test);
  - accepting lines committed after the checkpoint without `recover`
    (`a_failed_checkpoint_write_is_recovered_without_reapplying`);
  - accepting a line after the checkpoint without checking that it was
    appended against this checkpoint (`checkpoint_sha256` and tick)
    (`recovery_refuses_a_log_from_another_checkpoint`). Within one session
    the header and the tick check already separate most cases, so the
    binding is a second guard; a case only it catches needs two
    checkpoints of one session at one tick with different bytes;
  - reading a checkpoint without the canonical-form check
    (`tampered_records_are_refused_by_name`);
  - committing an order without first syncing its checkpoint
    (`an_order_waits_for_a_durable_checkpoint`);
  - one identity for every session
    (`recovery_refuses_a_log_from_another_checkpoint`);
  - accepting a relative save path
    (`malformed_pairs_are_refused_before_booting`);
  - taking the locks without the lock-path check
    (`a_pair_path_on_a_lock_file_is_refused`);
  - opening session lock files through symbolic links, as the order
    commands do (`a_lock_file_link_is_not_followed`);
  - not checking the log's place (`a_committed_order_cannot_be_stranded_by_another_log`
    and `malformed_pairs_are_refused_before_booting`);
  - comparing only the log's file name and not its directory, and leaving a
    log in a missing directory a plain error
    (`a_log_in_another_or_a_missing_directory_is_a_log_mismatch`, #162; it
    needs no fault injection, so it runs as root too);
  - not refusing a pair inside the installation, for either command family
    or any of the writing commands, for only the checkpoint or only the log
    checked, or with links not followed (`tests/install_root.rs`, #163: no
    private fixture, cannot skip);
  - following data-path links (`a_data_path_link_is_refused`);
  - accepting station slot 2 (`malformed_pairs_are_refused_before_booting`);
  - accepting any header line (the unit test `log_lines_are_strict`; in the
    integration tests another session's header-only log is already refused
    by the `log_sha256` check, which covers the header).

The engine's unit test `session_digest_covers_each_part_after_a_checkpoint`
changes one part at a time after a session has run (a cargo price, the
player's cash, the competitor's next start, the player train's distance),
and each changes the digest. Replay of a `SetHorizon` across the old bound is
covered there too ([session-digest-v1.md](session-digest-v1.md)).

## The session store (a library, #197)

`rt3ctl` is a library and a binary: its modules are in `rt3ctl`'s `lib.rs`,
and the binary only parses arguments. The window host `rt3play` uses the
pair through `rt3ctl::session_cmd::SessionStore`, the same code the commands
run, not a copy of it:

- `SessionStore::open(checkpoint, log, path)` loads the pair as `resume`
  does (same refusals: a pair inside the installation, a link, a log in
  another directory, a corrupt checkpoint, a log that does not continue it,
  a save that changed, no installation, a committed order after the
  checkpoint) and **keeps both locks** until the store is dropped, so no
  other writer or window touches the pair. It returns the store, the session
  at the checkpoint, and the save's track collection (to draw its pieces).
- `store.save(&session)` writes the checkpoint at the session's tick if the
  file records another: time is part of the record. `store.commit(&session,
  &order)` writes an order the session has just applied: the log's line
  first (the commit point), then the checkpoint, with the CLI's own writers
  and their failure texts (#112). The store keeps the log and the file's
  SHA-256 it last wrote, so a commit does not replay the log again.
- **Save before the order.** A log line is appended against the checkpoint
  file at the order's own tick; that is what `recover` rolls forward from. So
  the host calls `save` at the current tick *before* applying an order;
  `commit` refuses, and writes nothing, if the checkpoint's tick is not the
  session's.
- **A failed write stops the store.** After any write that fails, the files
  may no longer be what the store last wrote (a line committed, a checkpoint
  not updated), and a checkpoint over a log it does not know would disagree
  with it. The store then writes nothing more and says so; the error that
  failed named the recovery command, and the pair is then reopened.

`crates/rt3ctl/tests/session_store.rs` (install-backed except the last; the
last runs everywhere):

| test | what it pins |
|---|---|
| `what_the_store_writes_the_cli_resumes` | a store saves at tick 12, commits two orders at it, saves at tick 17; `sim session resume --json` reports tick 17, 2 orders and the live session's digest; the second line is appended against the checkpoint the first commit wrote (`checkpoint_sha256`) at tick 12; a reopened store has the same digest and orders |
| `an_order_without_a_saved_tick_writes_nothing` | an order applied at a tick the checkpoint does not record is refused ("save the session") and both files are byte-identical afterwards |
| `an_open_store_holds_the_pair` | a second open and the CLI's `step` are refused while a store holds the pair; free after the drop |
| `a_failed_write_stops_the_store` | the log's place is a directory: the commit fails ("not committed"), and a later `save` and `commit` write nothing |
| `a_pair_inside_the_installation_is_refused` | `open` makes the CLI's #163 refusal |

Failure-first, each reverted: dropping the tick precondition (the second
test); making `save` never write (the first); keeping the old file hash
after a commit (the first); not taking the locks (the third); not stopping
after a failure (the fourth). The existing `sim_session.rs` and
`install_root.rs` suites, which run the CLI over the same writers, pass
unchanged.

## Not in this version

- The client's Save, Quit and Resume screens (the window's use of the store
  is #197's next slice).
- View state beside the checkpoint.

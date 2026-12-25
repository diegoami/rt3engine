# The `--profile` option (CP6, #457)

What each `rt3ctl` command does with a profile named and without, and how it was
checked. The contract is [compatibility-profiles.md](../compatibility-profiles.md).

## How to repeat it

```
cargo test -p rt3ctl --test profile_option --test observe --test session_identity
```

The three roots come from `RT3_HOME`, `RT3_HOME_106` and `RT3_HOME_106_FULL`,
the saves from `RT3_SAVE` and `RT3_TRACK_SAVE`. Without them the cases that need
them skip and say so; the option's own errors and the refusals of commands that
read no installation run everywhere.

## Without the option

The program was built from the commit before the change and its standard output
hashed, command by command. `profile_option.rs` holds those digests.

| Commands | Roots | Result |
| --- | --- | --- |
| 12 command lines that make a world: `inspect`, `run`, `freight`, `compare`, `boot`, `company`, text and JSON | vanilla, by `--path` and by `RT3_HOME` | equal |
| 11 that list: `inventory`, `pk4`, `models`, `typed`, `map list`, `map terrain` | each of the three | equal, but for `pk4 list` on the full patch |
| `render`, `map buildings`, `save inspect` | none | equal |
| the kept game of release v0.11.0, a step on it | vanilla | the same checkpoint as in #456 |

**`pk4 list` on the full patch** lists 37 archives where it listed 18: the
patch's 19 lie in `Data/PopTopExtraContent`, which was not looked at.
Vanilla and the core patch have none there, or in `Data/UserExtraContent`.

**Refused now:** the 12 command lines, `observe` and a new session on either
community root, by `--path` or by `RT3_HOME`. Exit code 1, nothing on standard
output, no file written.

**A kept game with no profile** goes on where it did. On a community root one
line on standard error says what the root is. The v0.11.0 game replays on the
core patch, and not on the full one, whose data differs; so it was before.

## With the option

- Each profile runs all 12 command lines on its own root. The JSON has
  `profile`; for vanilla it is otherwise equal to the report without the option.
- No output holds the root's path, except `map terrain`, which prints the map
  file it read, as before.
- A missing value, an unknown name, the option twice, no root for the profile
  and an option that does not apply are usage errors, exit code 2. A root of
  another profile is exit code 1, and no other root is tried.
- A save that names a building the root lacks is refused by `boot`, `compare`,
  `company` and `observe`. Without the option it is taken, as before.
- A session is begun, stepped, given a horizon, recovered and opened under its
  profile. Under another it is refused with the option to use, and neither file
  changes. The advice to run `recover` carries the option.
- Community runs that succeeded, failed and were killed leave no file, and the
  default run after them prints what the one before did.

## The observer

`/api/state` has `profile` where one was named, on each read. A control may say
the profile its page was loaded for; another than the server's is refused. A
client that sends none is served as before. Every answer is `no-store`.

The page was driven in Chromium on 2026-12-24, outside the tests. With the
server on a port replaced by one of the full patch, the open page loaded itself
again and showed the new profile at tick 0; a refresh kept it; a restart with
the same profile did not reload. The cargo table showed words (`Concrete`) for
the patch's `~4467Concrete`. JSON keeps the full names.

## What stays open

- The rules of 1.06 itself: #455. `rules_applied` was `1.05` throughout; a new game of 1.06 has some
  of them since, and says `1.05, community 3`.
- The play window's part is [play-profiles-v1.md](play-profiles-v1.md) (#458).
- A new game that names no profile carries none, for the reasons in
  [session-identity-v1.md](session-identity-v1.md).

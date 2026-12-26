# A kept game carries its profile, version 1 (#456)

How a checkpoint and its log say which profile and which data a game belongs
to, and what is refused. The contract is
[compatibility-profiles.md](../compatibility-profiles.md); the rest of the
format is in [session-checkpoint-v1.md](session-checkpoint-v1.md).

**This evidence concerns the engine's own behaviour.** The first checks played
the community profiles by 1.05's rules on their own data. The installed freight
checks below also exercise the current rules from
[#455](https://github.com/diegoami/rt3engine/issues/455).

```sh
cargo test -p rt3ctl --test session_identity    # by hand in CI; the real roots where set
```

## The two versions

| | Version 1 | Version 2 |
| --- | --- | --- |
| Written by | a run that names no profile | a run that names one, `vanilla-105` too |
| Carries | nothing of the installation | `profile`, in the checkpoint and in the log's header |
| Is | a vanilla game | a game of that profile |

```json
"profile": {"content": "rt3-content/v1:<64 digits>", "id": "community-106", "rules": "community-1.06"}
```

- **Both files of a pair have one version.** Neither version turns into the
  other: step, order, route, recover and the play window's store write what
  they read.
- **No path is in it.** A game begun from a save still has that save's absolute
  path in `boot.save`, as before.
- **Nothing of it enters a digest of the state**, and `SESSION_VERSION` stays 5.
  So the core patch, whose typed data is vanilla's, comes to vanilla's digests:
  only the profile tells the two apart. The log's own digest covers its header.
- **`--profile` names one** since
  [#457](https://github.com/diegoami/rt3engine/issues/457)
  ([profile-commands-v1.md](profile-commands-v1.md)). A new game of a run that names none is of
  version 1; the next section says why.
- **1.06's rules, when they come,** are to be numbers of their own in `boot`, as
  `freight` and `pull` are, absent in every game made before them.


## Why a game that names no profile carries none

A new game could carry `vanilla-105` without being asked. It was tried and left
(2026-12-25). Such a game would be tied to the very data it began with, so
someone who edits an installation of 1.05, which is meant to go on working,
could not open it again even where the edit changes nothing in it; today only a
replay that comes out otherwise refuses it. A softer rule, that only warns, needs
a second kind of version 2 and a mark to tell the two apart. Either way older
programs could not open new games. What would be won is small: a game without a
profile is read as vanilla's and is never offered to a run of 1.06. **So this is
how #456's first line is met:** a game carries its profile where one was named,
and one without is a vanilla game by the contract.

## What version 1 does not say

It names no content and does not prove any. Behind `--path` or `RT3_HOME` there
may have been a 1.06 installation, and it is not refused for that now. On the
core patch such a game replays to the same digests; on the full one it may not,
and is then refused as today, as a checkpoint that its inputs do not reproduce.

## What is refused, in this order

Nothing is written before the last of these has passed, but for the lock files
that a refused command leaves as before.

1. A pair inside the installation of the run, a link, no folder for the log.
2. The checkpoint: its form, format, versions and members. A profile or a scheme
   of content that is not known is `CheckpointVersion`; rules that are not the
   profile's, or a member missing or added, `CheckpointCorrupt`.
3. **The game's profile against the run's: `ProfileMismatch`**, which names both
   and how to open the game. No installation is looked at.
4. The log: its place, its header with the profile, its lines, their digest.
5. The installation of the run: missing or not whole is `InstallMissing`;
   another profile's, mixed or unrecorded is `ProfileMismatch`.
6. **The data against that of the game: `ProfileMismatch`**, with both
   fingerprints.
7. The map, the start, the replay and every digest, as before.

A run that names no profile is a vanilla run: it opens a version 2 game of
`vanilla-105`, with these checks, and is told how to open another.

**Beginning a game under a profile** also asks whether the installation's data
fits together (`Catalogue::of`) and, from a save, whether the save names a
building, a cargo or a vehicle that is not there. The second is one-way: a save
that names nothing strange may still be another installation's.

## Moved and changed installations

- **Another folder with the same data is the same installation.** So is one with
  another language, other pictures or no `RT3.exe`. A map is checked by a digest
  of its own.
- **Changed data under the same name is not.** For a community profile the
  resolver refuses it; for vanilla the fingerprints differ.
- **A vanilla installation that was altered before the game began** is taken.
  The game carries the fingerprint that was found, and a note names the folders
  that are not as recorded. It then opens on that data alone, not on the
  original and not after a further change.
- **What is hashed and what is read are one folder, looked up once, but not one
  reading.** The files are read again for the start. A file changed in that
  moment would pass the fingerprint; the replay's digests would show it only if
  it changes the state.

## What was checked

- **Version 1 is as it was.** The game kept by release v0.11.0, through resume,
  recover, step, set-horizon, order and step: the digests of both files were
  taken with the program before this change and are the same after it.
- **Every command that writes**, on games of the three profiles and on one that
  names none, over the kept game's five orders: version and profile stay in both
  files, and an order whose checkpoint was lost is recovered to the same bytes.
  `route` is not among them; it writes by the same function as `order`.
- **Kept, opened and played on** comes to the state of the game played without a
  stop, on each installation, in *Go West!* and in *Germantown* with its
  freight.
- **All pairings** of three kept games, four runs and three installations: 36,
  of which 4 open. The refused leave both files as they were.
- **By hand, in CI:** the order of the refusals, and each kind of damage.

## Kept beside a game

No state of a simulation is written anywhere else, and no catalogue is kept
between commands. The play window's notes hold the digest of the checkpoint, so
a note cannot pass for another game's; showing the profile there is
[#458](https://github.com/diegoami/rt3engine/issues/458).

**The time:** looking at an installation takes 26 to 48 ms here once its files
are in memory. It is done once a command, for version 2 alone.

## Checks with the current 1.06 rules

The installed pairing check starts Germantown with freight, costs and seed 7
on all three profiles, then keeps each game after its first month. A named
1.05 game must carry no `boot.community` rule. Both named 1.06 games must
carry the current rule revision. The checkpoint and log must agree on their
version and identity and contain no installation path.

Of the 36 combinations of kept game, selector and installation, exactly four
must open. The unnamed selector and the named 1.05 selector can both open the
1.05 pair on its own installation. The two 1.06 pairs require their own
selectors and installations. A refusal must leave both files byte-for-byte
unchanged and explain the mismatch. The same rules apply to commands that
write orders, advance the game or recover a log.

A Germantown game pauses for an opening choice. The test selects the Firefly,
the first answer, and checks the saved tick and month before opening the pair.

A live freight game that replays a timed order and resumes past a month end
must have the same digest and orders as a game played without a stop. A
relocated root must open that same game. An edited cargo record must cause a
refusal and putting it back must restore access. The existing v0.11.0 fixture
must replay to the frozen file digests and both 1.06 selectors must refuse it.

All three installed games reached the first month. Four pairings opened and
32 were refused with both files intact. All three interrupted games reached tick
45 with the same orders and state digest as the uninterrupted plays. Each
relocated copy reopened its game. Changing the coal record caused the expected
refusal, and restoring it allowed the game to reopen. The v0.11.0 fixture
matched the previously recorded digests. Both `community` 4 fixtures also kept
their annual industry marks beside the new monthly runs.

# Installation profiles: the contract

CP0 of the compatibility plan
([#450](https://github.com/diegoami/rt3engine/issues/450),
[#451](https://github.com/diegoami/rt3engine/issues/451)), under
[decision 0008](decisions/0008-three-installation-profiles.md). It says what
CP1 to CP8 build against. **Where a section describes code, that code exists
only once the issue named beside it has landed.** CP1
([#452](https://github.com/diegoami/rt3engine/issues/452)) has: the resolver
is `rt3_kit::profile`, recorded in
[profile-resolver-v1.md](evidence/profile-resolver-v1.md). CP2
([#453](https://github.com/diegoami/rt3engine/issues/453)) has:
`rt3_kit::catalogue` reads a resolved installation's typed data once, and the
engine makes its world from it, recorded in
[profile-catalogues-v1.md](evidence/profile-catalogues-v1.md). `rt3ctl` uses
both where a profile is named (CP6).

## Four things kept apart

| Axis | What it is | Fixed by |
| --- | --- | --- |
| Rules revision | Which mechanics the simulation applies | the profile |
| Installed resources | Cargoes, buildings, recipes, vehicles in the root | the content, measured |
| Original file format | The version word of a `.gmp`, `.gmc` or `.gms` | the file |
| Native schema | Our checkpoint, log and state versions | this program |

None is read off another. A version-9901 file does not make a run a 1.06
run, and a 1.06 run does not make a 9901 file readable.

## The profiles

| | `vanilla-105` | `community-106` | `community-106-full` |
| --- | --- | --- | --- |
| Rules revision | `1.05` | `community-1.06` | `community-1.06` |
| Chosen by | nothing, or its name | its name | its name |
| Root variable | `RT3_HOME` | `RT3_HOME_106` | `RT3_HOME_106_FULL` |
| `RT3.exe`, if there | `accb099b…` | `1993c46d…` | `1993c46d…` |
| Cargoes / recipes (`.bca`) / locomotives / car records | 41 / 67 / 66 / 145 | the same files | 51 / 77 / 85 / 178 |
| `Data/PopTopExtraContent` | empty | 4 files | 27 files |

Measured on the owner's three roots
([install-comparison-v1.md](evidence/install-comparison-v1.md)). The full
digests are in that record and its artifact.

### Installer components

Observed on the owner's roots, by the names in the patch's own script.

- **`community-106`** is two components: *boilerplate*, which the script does
  not let one leave out, and *Railroad Tycoon 3 patch 1.06*. Game data gains one changed executable, three window layouts and one
  sound.
- **`community-106-full`** adds every component with game data: new cargo
  types, new buildings, new cargo chains in existing buildings, the buildable
  Fertilizer Factory, the Department Store's growth, 13 European and 6
  American locomotives, and the patches to 19 existing ones. The patch's
  source code is also installed there and is not game data.
- **Coast to Coast is no component of the patch.** It is PopTop's own
  expansion: the vanilla root's `History.rtf` describes it, and that root
  holds `Data/2D/RT3_CoastToCoast.PK4` and the maps. The patch's notes only
  mention its locomotives. This settles what the audit had left pending.
- **Pending:** whether *Add Documentation to Menu* was chosen (it writes
  outside the root, so no root shows it); which parts of the full set change
  a rule rather than a resource
  ([#455](https://github.com/diegoami/rt3engine/issues/455): none was found, both have
  one executable); and any
  other selection of components, which is **not a profile** and is refused.

## Selecting a profile

1. The profile is the one named for this run, else `vanilla-105`.
2. An unknown name is an error that lists the three. Names are exact: no
   case folding, no alias, no prefix.
3. **Nothing else selects.** Not a variable, a remembered setting, the
   root's name or content, the only installation present, or a checkpoint.

So a 1.06 run leaves nothing behind that a later unqualified run could read.

## Finding the root

The first of these that is named is used:

1. the run's explicit folder (`--path`);
2. the profile's root variable, an empty one counting as unset;
3. in `rt3play` only, the folder remembered **for that profile**. Vanilla
   keeps `installation.txt`; the others get files of their own
   ([#458](https://github.com/diegoami/rt3engine/issues/458)).

- **The first that is named is final.** If it is wrong the run stops; the
  next one is not tried.
- **No profile reads another's variable.** `community-106` with only
  `RT3_HOME` set has no root.
- `RT3_HOME_105` belongs to the research tools. The product does not read it;
  if it is the only one set, the message says to use `RT3_HOME`.
- `--path` keeps its present meaning everywhere. In `save inspect` and
  `save diff` it names a file, and no profile is involved.

| Named | Result |
| --- | --- |
| no profile, `RT3_HOME` | vanilla, as today |
| no profile, `--path` and `RT3_HOME` | vanilla, `--path`, as today |
| no profile, only `RT3_HOME_106` | error: no vanilla root; names both remedies |
| no profile, a root holding 1.06 | error: names the profile found and how to choose it |
| `community-106`, only `RT3_HOME` | error: no root for it |
| `community-106`, the full root | error: that root is `community-106-full` |

## Checking the root

The check compares content with what was recorded for each profile. A folder's
name, a PE header field or a time stamp is never evidence.

| Finding | `vanilla-105` | A community profile |
| --- | --- | --- |
| Not a folder, unreadable, or a required folder missing or empty | error | error |
| Two files whose names differ only in case | error | error |
| Content recorded for another profile | error, naming it | error, naming it |
| Parts of two profiles together | error, naming the parts | error, naming the parts |
| Content nobody recorded | **admitted, marked `altered`** | error |
| `RT3.exe` absent | admitted, noted | admitted, noted |
| `RT3.exe` of another profile | error | error |
| `RT3.exe` nobody recorded | admitted, noted | error |

Required folders: `Data/CargoTypes`, `Data/BuildingTypes`,
`Data/EngineTypes` (each with at least one record) and `maps`.

- **Why vanilla is lenient.** Edited and localised 1.05 installations work
  today and must go on working. They are marked, so no evidence is taken from
  one unknowingly. A community profile has no such users, and an unknown
  selection of components is what must not pass as one of the two.
- **Why the executable may be absent.** It is no runtime dependency. Where it
  is present it must agree; where it is not, the content still tells the
  three apart.
- **A changed outcome, on purpose:** an unqualified run on a 1.06 root worked
  by accident. `rt3ctl` refuses it now
  ([#457](https://github.com/diegoami/rt3engine/issues/457)), and so does the
  play window's setup screen
  ([#458](https://github.com/diegoami/rt3engine/issues/458)). No valid 1.05
  run changes.
- **An unqualified `rt3ctl` run asks only that.** Any other finding (a partial
  root, names that differ in case) is left to the command, as before. A run
  that names `vanilla-105` gets the whole check.

## Which commands take `--profile`

`rt3ctl` takes the option anywhere in the line, once.
[profile-commands-v1.md](evidence/profile-commands-v1.md) has the tests.

| Commands | With a profile named | With none |
| --- | --- | --- |
| `sim inspect`, `run`, `freight`, `compare`, `boot`, `company`, `observe`, and `sim session init` | the checked root; the report gains `profile` | as before; a root of another profile, or of two, is refused |
| `sim session step`, `order`, `route`, `set-horizon`, `resume`, `recover` | the game's own profile and content | a game with no identity goes on anywhere, with a note on another profile's root |
| `inventory`, `typed list`, `map list`, `map terrain`, `pk4 list`, `models corpus` | the checked root, named on standard error | any folder, unchecked |
| `save`, `map markers`, `buildings`, `heading-fit`, `heading-draft`, `render`, the order pair, `pk4 list --archive` | **refused**: they read no installation | as before |

`models corpus` refuses `community-106-full`: that profile has models in
archives the corpus does not read.

A report's `profile` holds `id`, `rules`, `content` (the scheme and the
fingerprint) and `rules_applied`. A new game with 1.06's own rules reports
`1.05, community 5`. A community run describes the rules on standard error.

## The rules of 1.06

**`community` in a checkpoint's `boot` identifies the revision of 1.06's rules for that game.**
The revisions are described in [#455](https://github.com/diegoami/rt3engine/issues/455) and
[rules-106-v1.md](evidence/rules-106-v1.md).

| `community` | Beside the rules of 1.05 |
| --- | --- |
| absent | nothing |
| 1 | **A:** a station's price is not held to where its cargo last went. **B:** goods that lose cost the company what they lose |
| 2 | A and B. **C:** what an event sets for a time goes back to what it was, and only what was changed is taken back. **G:** an economy set below 0 is a depression |
| 3 | A, B, C and G. **D:** a train that another company gives stops waits for a car at the first of them |
| 4 | A, B, C, D and G. **F:** a train told to take one cargo alone, by its name, takes it whatever it gains or loses |
| 5 | A, B, C, D, F and G. **E:** rival companies can look for industry to buy every month |

- **Who has it:** a new game of either community profile, begun from a map whose freight
  runs. **Not** *Go West!*, whose game has neither freight nor events nor an economy here,
  so that none of the rules could act. A session begun from the state of a save has it too, of a 9901 one and, since 2026-12-26, of a 9701 one (#454); a trip of a save does not.
- **Vanilla never has it.** A checkpoint that says so without a community profile is
  damaged. A number this program does not know is a later version's.
- **A kept game keeps its number, or its lack of one**, and so its states.
- The state's digest begins with it, so a game with it is another game from the start.
- `sim run`, `freight`, `compare`, `boot`, `company` and `observe` play by 1.05's rules
  under every profile and say so.

## The content fingerprint

`rt3-content/v1`: SHA-256 of a text naming the scheme, then each part in the
order below with its file count, then each file's name and SHA-256.

| Part | Files |
| --- | --- |
| `cargo` | `Data/CargoTypes/*.cty` |
| `buildings` | `Data/BuildingTypes/*.bca`, `*.bty` |
| `vehicles` | `Data/EngineTypes/*.lco`, `*.car`, `*.cgo`, `*.cct` |
| `extra` | `Data/PopTopExtraContent/*` with the endings `pk4`, `win`, `wav`, `imb`, `dds`, `tga` |

Files are ordered as the game numbers them: by name, letters of either case
alike. The name is hashed as it is written, since some readers order by it.
The text is `rt3-content/v1`, then per part `part <name> <count>` and per file
its name, a NUL and its digest in hexadecimal, each ended by a newline.

Left out, and why:

| Left out | Reason |
| --- | --- |
| The root's path, time stamps, permissions | the machine's; a moved copy is the same content |
| Saves, screenshots, logs, this project's programs | the user's |
| `maps/` | a session records its own map's SHA-256; adding a map must not disown every game |
| `Data/Configuration/` | the original writes its settings there |
| `Data/Language/` | wording; a localised copy plays the same |
| `Data/2D`, `3D`, `Sound`, `Music`, `Movies`, … | what is drawn and heard; hundreds of megabytes, equal in all three roots |
| `RT3.exe` | recorded beside the fingerprint, as evidence for the rules |

**The extra folders do not reach the simulation**, so the scheme stays `v1`
(settled by [#453](https://github.com/diegoami/rt3engine/issues/453)). The
original reads `PopTopExtraContent` and then `UserExtraContent` after its own
folders: a loose file there is used in place of any other of its name, an
archive's entry only where no earlier archive has it. Typed records come from
their own three folders alone. `UserExtraContent` is empty in all three roots,
read by nothing here and not in the fingerprint; a file put there could change
what is seen and heard, not what is played.

The class of a file in the installation inventory is another question, owned
by `rt3_kit::install` ([#460](https://github.com/diegoami/rt3engine/issues/460))
and `tools/install-audit.py`. The fingerprint names its few folders itself and
takes nothing from those classes.

## The session's identity

Resolving gives one immutable value: the profile, its rules revision, the
fingerprint, whether the content is `recorded` or `altered`, and the root.
`Catalogue::of` reads the typed data of that value. A program that keeps a
catalogue keeps it by the portable identity, never by a folder's name; none does
yet.

- **Resolved once, before anything is created.** A session, its assets and
  its catalogue all take the same value. Nothing resolves a second time.
- **Frozen for the session's life.** Changing profile takes another session.
  A failed or cancelled start leaves the current game and every file alone.
- **The root is local.** Only the portable part (profile, rules, fingerprint)
  goes into files, observer output and reports. Two roots with equal content
  have equal identities.

## Which files a profile reads

`rt3_kit::formats` holds the table; the evidence is
[save-formats-v1.md](evidence/save-formats-v1.md)
([#454](https://github.com/diegoami/rt3engine/issues/454)).

| The file's version | `vanilla-105` | Both community profiles |
| --- | --- | --- |
| 9701, map or save | a world | a world |
| 9801, save | **a session begins from its state** | **listed only**: that 1.06 opens one was not seen |
| 9801, map | refused, none known | refused, none known |
| 9901, save | makes no world, as in the original; listed | **a session begins from its state, if it has nothing that is new in 1.06**; else refused, by name. An event about a locomotive is read since 2026-12-26 |
| 9901, map | refused, as the original does | a world, **if it has nothing that is new in 1.06**; else refused, by name |
| 9609 and 9610, map | listed only, as before | listed only, as before |

- **The version is the file's, never the profile's.** A 9701 save is not known
  to be a vanilla game, nor is a 9901 one known to be of the minimal or the full
  patch. `formats::unknown_to` tells what a save names that a catalogue has
  not; an empty answer proves nothing.
- **No profile chooses a reader.** `save inspect` and `save diff` name a
  file and list all three versions. `sim session init --save <file> --import-state` takes what the table says, and
  a 9701 save under every profile. What makes a trip of a save (`sim`, `boot`, `observe`, `session init --save` without `--import-state`) takes 9701 alone.
- **What such a session does not carry over**, of any version, is listed by the command (`save_import.not_imported`): a choice that is open, the random numbers, the upgrades of industry (before `save_state` 5), what is aboard a train and a stop under way (before `trains` 7), passengers under way,
  shares held before, and short positions before `money` 3. **The window** offers the saves of the profile's installation since #603 and says all this before a game begins ([original-saves.md](original-saves.md)).
- **Nothing is converted or written back.**

## The catalogue

- **A record is known by its name.** Its place holds within one catalogue
  only: the full patch puts ten industries between the old ones. Nothing that
  outlives a run may keep a place.
- **Data that does not fit together** (a recipe's unknown cargo, a building
  without its behaviour, a cargo without a car, a locomotive without its
  descriptor or body, two records of one name) refuses a community profile
  before any world is made, naming every fault. An altered vanilla root goes
  on as it does today and can be asked for its faults.
- **At most 52 cargoes**, in any profile: a map's cells have no room for more.
  The full patch has 51. The original's other limits (110 building types with
  the ports and warehouses, 129 locomotives for events) are not ours.
- **What a map does not list it does not offer**, though the root has it.

## Errors

Each is a typed value with a message of what was selected, what was found and
what to do. It names where the root came from (`--path`, a variable) and paths
inside the root, never the machine's path. The kinds: unknown profile, no
root, not a folder, unreadable, incomplete, ambiguous names, another profile's
content, mixed content, unrecorded content. Resolving writes nothing and never
retries with another profile. `rt3ctl inventory` and the listing commands stay
usable on a root the resolver refuses, since they are how one finds out why.

## What each part of the program has to change

| Where | Today | Changes in |
| --- | --- | --- |
| `rt3-kit` | no notion of a root's identity | CP1: the resolver. CP2: the catalogue, both done. CP3, in part: `formats`, and version guards in `map`, `save`, `calendar`, `trade`, `locomotives` |
| `engine::world`, `freight::load`, `industry`, `carriage` | each reads typed folders from a root it is handed | CP2, done: the same from a catalogue (`cargo_of`, `load_with`, `read_with`); no fixed 1.05 counts |
| `engine::pull`, `site`, and `rt3ctl::boot_cmd` (`load_prices`, `load_market`, `RailwayCatalogue`) | the same | CP6, done: `rt3ctl::profile::Source` hands them the catalogue where a profile is named |
| `engine::session` | no rules revision | CP4 uses versioned rules. New 1.06 games with freight record `community` 5 in `boot`. [Rules](evidence/rules-106-v1.md) |
| `rt3ctl::install_root`, and `typed`, `map` (twice), `pk4`, which read `RT3_HOME` themselves | `--path`, else `RT3_HOME` | CP6, done: the resolver where a profile is named, and to recognise another's root |
| `rt3ctl` `sim run`, `freight`, `compare`, `inspect`, `boot`, `company`, `session`, `observe`, `models` | use `install_root` | CP6, done: `rt3ctl::profile::Choice` |
| `rt3ctl` `sim init` … `recover` (the order pair) | the root only guards where files go | CP5 decides whether it carries an identity |
| `rt3play::launch` (`Shelf::installation`, notes, saves folder), `store`, `assets`, `skin` | one root, one saves folder, one remembered folder | CP7, done: each by profile ([play-profiles-v1.md](evidence/play-profiles-v1.md)) |
| `client-core`, `raster2d`, `raster3d` | no root | none; the profile's name may be shown |

### Files and outputs

| Format | Now | Plan |
| --- | --- | --- |
| Session checkpoint (`rt3ctl-session-checkpoint`) | 1, and 2 | **2** when it carries an identity (done, #456). A 1 is a legacy vanilla game and stays readable. An older program then says the version is unknown, not that the file is damaged |
| Session log (`rt3ctl-session-log`) | 1, and 2 | **2** with the identity in its header; 1 only beside a checkpoint 1 |
| Session state (`SESSION_VERSION`) | 5 | unchanged: the identity stands beside the digest, not in it, so no 1.05 digest moves |
| A game's facts (`rules`, `freight`, … in `boot`) | per feature | unchanged for 1.05; the rules revision is separate from them |
| Order pair (`ORDER_STATE_VERSION`) | 1 | unchanged unless CP5 finds it depends on content |
| `rt3play` note | 2 | unchanged: a profile's notes lie in its own folder |
| Observer snapshots, `--json` reports | unversioned | CP6 added `profile` where one is named; none was removed or renamed |
| Persistent caches | **none exist**: assets and catalogues are read into memory per process | a later one is keyed by scheme and fingerprint, and one of rendered assets also by its archives, which the fingerprint leaves out |

### Migration

Built by [#456](https://github.com/diegoami/rt3engine/issues/456), as
[session-identity-v1.md](evidence/session-identity-v1.md) records. **A new game
that names no profile is written as version 1** and stays so; the reasons are
there.

- **A checkpoint with no identity is a vanilla game.** It is read under the
  1.05 contract with its present checks, and never offered to a 1.06 run. It
  does not prove what installation it was made on.
- **A checkpoint with an identity** is opened only by a run of its profile,
  rules and fingerprint. A mismatch names both sides and how to open it, and
  changes no file. Another root with equal content is fine.
- **Nothing is converted**, in either direction.
- **Changing a digest.** The change says which cases of the baseline move and
  why, shows that the others do not, bumps the version that owns the digest,
  and keeps older games on their old rules, as `boot`'s versions do now. A
  baseline is never regenerated to make a check pass.

## Test matrix

"Synthetic" is a made-up installation, in CI. "Baseline" is
[profile-baseline-105-v1.md](evidence/profile-baseline-105-v1.md).

| Case | `vanilla-105` | `community-106` | `community-106-full` | Issue |
| --- | --- | --- | --- | --- |
| Selection, root precedence, no fallback | synthetic | synthetic | synthetic | #452 |
| Moved copy equal; changed recipe or locomotive not | synthetic | synthetic | synthetic | #452 |
| Wrong, partial, mixed, unreadable, ambiguous root | synthetic | synthetic | synthetic | #452 |
| Launches alternating between profiles | synthetic | synthetic | synthetic | #452 |
| Recognised on the owner's root | real root | real root | real root | #452 |
| Catalogue counts; a chain made and carried; what is not there | baseline, real root | real root | real root | #453 |
| Broken and reordered data | synthetic | synthetic | synthetic | #453 |
| Map read | baseline | real root | real root, and a 9901 map beside its 9701 twin | #454 |
| Original save, a trip of it | a 9701 railway runs | the same 9701 railway runs by 1.05 rules | the same 9701 railway runs by 1.05 rules | #454, #459 |
| Original saves, a session from their state | real root: from a 9701 and a 9801 one, against their bytes | real root: from a 9901 start and a 9701 railway, with `community` 5 | real root: from a 9901 start and railway, and a 9701 railway, with `community` 5 | #454 |
| Original saves in the window | real root: list, page, start, refusals | none | real root: a 9901 one, by changing the version | #603 |
| Orders, month ends, resume, replay | baseline | real root, including `community` 5 in new map games with freight | the same | #455, #456 |
| A legacy checkpoint | baseline | must be refused | must be refused | #456 |
| Every pair of different profiles, checkpoint against run | synthetic and installed freight game | the same, with `community` 5 | the same, with `community` 5 | #456 |
| CLI and observer | baseline, real root | real root | real root | #457 |
| Native play | real root; **by hand to do** | the same | the same, with a locomotive of its own | #458 |

[profile-qualification-v1.md](evidence/profile-qualification-v1.md) names the test of each
cell; `tools/profile-matrix.py` runs them (#459). It does not have the rows of 2026-12-26 yet: sessions from a save are tested in
`crates/rt3ctl/tests/state_of_saves.rs`, the window in `crates/rt3play/tests/window_originals.rs`.

A case that did not run is reported as not run. Reading an installation's
files never makes its profile playable.

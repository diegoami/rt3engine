# The three profiles together, version 1 (#459)

What is tested of vanilla 1.05, community 1.06 and its full patch side by side, by which
test, and what is not. The contract is
[compatibility-profiles.md](../compatibility-profiles.md), the player's guide
[playing-1.06.md](../playing-1.06.md).

**Claim level: this program's own behaviour, 1.06's data by six of its own rules and else 1.05's
([rules-106-v1.md](rules-106-v1.md)).** Nothing here
compares a game with the original's.

```sh
python3 tools/profile-matrix.py               # the cells without a game file
python3 tools/profile-matrix.py --installed   # and those of the real installations
python3 tools/profile-isolation.py --out docs/evidence/profile-isolation-v1.json
```

## State, by kind of claim

| | 1.05 | 1.06 | 1.06 full |
| --- | --- | --- | --- |
| Reading its data | yes | yes | yes |
| Loading its maps | yes | the shipped ones, and 9901 without anything new | the same |
| Starting from an original 9701 save | one plain railway | one plain railway by 1.05 rules | one plain railway by 1.05 rules |
| Listing original 9801 and 9901 saves | yes | yes | yes |
| Simulation | as the 1.05 baseline | runs, resumes, replays; **six of its rules, else 1.05's** | the same |
| Observer | yes | yes | yes |
| Native play | by a program's mouse | by a program's mouse | by a program's mouse |
| By a person's hands | the owner's | **not done** | **not done** |
| Like the original | see each evidence page | **not claimed** | **not claimed** |

## Without a game file, in CI

The installations are made up: valid data and a small map of our own
(`crates/rt3-kit/tests/made_up`). Until now CI resolved such roots but played nothing on
them. **`crates/rt3ctl/tests/profile_matrix.rs` is new and never skips.**

| Cell | Test |
| --- | --- |
| Selectors: the root taken, for the default and each name | `rt3-kit` `profile` (five tests) |
| Selectors: a railway built, run, kept, resumed, recovered, replayed | **new** `a_game_is_played_and_resumed_under_every_selector` |
| Selectors: the program itself, with the option, without it and with a missing root | **new** `the_program_takes_the_default_and_the_explicit_selector` |
| Selectors: the play window | `rt3play` `profiles` (`every_start_is_on_1_05_and_a_missing_profile_leads_back`) |
| Three valid roots: data, catalogue, a moved copy | `rt3-kit` `catalogue`, `profile` |
| Wrong profile: a root that is another's, partial, mixed, unreadable, ambiguous | `rt3-kit` `profile` (six tests) |
| Wrong profile: a game of each, against four selectors and three roots | **new** `a_game_opens_nowhere_else` |
| Stale content: another fingerprint | `rt3-kit` `profile` |
| Stale content: a game refused, and taken again once the recipe is back | **new** `a_game_waits_for_the_data_it_was_begun_with` |
| Legacy resume | **new** `a_legacy_game_is_vanillas_alone` |
| Unsupported formats: maps and saves of 9801 and 9901 | **new** `an_unproven_version_is_refused_under_every_selector` |
| Isolation: games in turn, no file or installation changed | **new** `the_profiles_keep_out_of_each_others_way` |

The made-up map has no towns, buildings or events. So these games have **no freight,
money, rivals or medal**; those are tried on the real installations alone.

The Linux qualification ran all 15 asset-free cells with no failures or skips.

**Made to fail.** Three changes to the program each turned one test red: opening another
profile's game (`a_game_opens_nowhere_else`), opening a legacy game as 1.06
(`a_legacy_game_is_vanillas_alone`), not comparing the content
(`a_game_waits_for_…`). The first went unseen at first, since the check of the content
refuses such a game too. The test now asks for the reason.

## On the installations

`tools/profile-matrix.py` runs each cell by itself and says *passed*, *FAILED* or
*skipped* with what was missing. **A test that skipped any part of itself counts as
skipped.** The Linux qualification passed all 13 installed cells with all three
installations and the private railway files present.

The play-window test for locating and remembering installations runs in the installed
matrix. The asset-free matrix exercises the default selector and missing installations.

The matrix finds the [railway fixtures](original-railway-files-v1.md) in the
research cache. Set `RT3_RAILWAY_FILES` to use another directory. With those fixtures it checks:

- The 9701, 9801 and 9901 saves with railways, including their listed consists, routes and station names.
- The 9701 *British Isles* railway runs for two months under each profile. The run uses the saved Bath–Gloucester route and consist and reports the calendar anchored at the saved date. All three profiles apply 1.05 rules in this save-entry mode.
- The 9901 *British Isles* editor map and its shipped twin produce equal session reports under `community-106-full`. A vanilla run refuses the 9901 map, and `community-106-full` refuses the map when it has a locked economy.

Removing `--saved-route` made the new 9701 test fail on the missing route report.

## 1.05 before and after 1.06

`tools/profile-isolation.py`, with all three roots named at once:

- **The 1.05 baseline with no profile named is the frozen one** before, between and after
  games of `community-106` and `community-106-full`.
- **No installation changed**: every one of its files was hashed before and after, 1,175,
  1,191 and 1,383.
- **No game changed another's file**, names another's profile or holds a path. Nothing was
  written in the home folder.

The same orders were given to all three, on *Go West!* and on *British Isles* with costs,
for three months:

| | Against 1.05 |
| --- | --- |
| 1.06, *Go West!* | **the same state throughout**: equal data, and none of 1.06's rules |
| 1.06, *British Isles* | another state from the start, since it has rules of its own; the player's money and medal the same, and a rival's cash another from the first month on, since its trains wait for a car (D) |
| 1.06 full | another state from the start, since its lists are longer and, on *British Isles*, for its rules; the player's money and medal the same |

**The first difference that data makes** is under the full patch at the end of the first
month of *British Isles*. A rival founds the *Dublin & Belfast Railway*, where with 1.05's
data it founds the *Cardiff & Newton Railway*. **Disposition: data, not a fault.** On
altered copies of 1.05 the new cargoes alone, the changed recipes alone and the new buildings
with their cargoes each leave Cardiff; changed recipes and new buildings together give Dublin.
That fits how a rival chooses: by what the towns make and use (**inferred**).

## Open

- **The rest of 1.06's rules** ([#455](https://github.com/diegoami/rt3engine/issues/455)): every
  1.06 cell is to be run again with them. It was, with the first six.
- **A game from a save of 9801 or 9901**
  ([#454](https://github.com/diegoami/rt3engine/issues/454)): both are listed only.
- An expanded economy of the full patch has run on an altered map only; no shipped map has one.
- Windows: no command of the guide was run there.
- Hands-on play of 1.06, and the release, are the owner's.
- Any other choice of the patch's components is refused, not tested.

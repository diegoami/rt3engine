# The 1.05 baseline of the profile plan, version 1 (#451)

What this engine answers on the vanilla installation **before** any profile
work, so that each change of the compatibility plan
([#450](https://github.com/diegoami/rt3engine/issues/450)) can show that 1.05
did not move. **Claim level: this program's own repeatability.** Nothing here
compares with the original game.

```sh
export RT3_HOME=...            # the vanilla root
make baseline-check            # builds rt3ctl in release, then compares
python3 tools/profile-baseline.py --out docs/evidence/profile-baseline-105-v1.json
```

Artifact: [profile-baseline-105-v1.json](profile-baseline-105-v1.json). It is
two to five minutes over the WSL mount, nearly all of it reading, so it is a
target of its own and no part of `make test`. Without `RT3_HOME` it skips and
says that this is no pass. The tool's own tests run in
`make research-tools-test`, with a stub for the program.

**Regenerating it is a decision, never a repair**: see *Changing a digest* in
[compatibility-profiles.md](../compatibility-profiles.md).

## Versions

| | |
| --- | --- |
| Engine | `main` at `ec48b70`, no Rust file changed since; release build, rustc 1.98.1 |
| Changed since | the *British Isles* game, by [#433](https://github.com/diegoami/rt3engine/issues/433), [#494](https://github.com/diegoami/rt3engine/issues/494) [#523](https://github.com/diegoami/rt3engine/issues/523), [#567](https://github.com/diegoami/rt3engine/issues/567) [#577](https://github.com/diegoami/rt3engine/issues/577) and [#576](https://github.com/diegoami/rt3engine/issues/576); see *What moved* |
| Installation | the vanilla root, `RT3.exe` `accb099b…` |
| Formats | checkpoint 1, session 5, log 1, order state 1 |
| Profile | none named: the unqualified run is what is frozen |

## What is held

| Case | Frozen |
| --- | --- |
| Map admission | 43 maps: 40 of version 9701 read; 2 of 9609 and 1 of 9610 listed as legacy |
| Refused versions | synthetic 9801 and 9901 files, as a save and as a map: refused, with the message |
| Catalogue | 41 cargoes, 190 building types, 67 behaviours, 66 locomotives, 145 car types; the whole listing's digest |
| Economy | `sim run` (3 months) and `sim freight` (2 months) on *British Isles* |
| *Go West!* | a sandbox: two stations, the found route, a train, its schedule; the state after each order and at three month ends |
| *British Isles* | the same with costs and the map's freight, with money and the list of rival companies at each month end |
| Resume | a moved copy of each pair resumes to the played state |
| Replay | the same orders give the same states again, and one step of 90 ticks the state of three of 30; the older order pair replays to its digest |
| A legacy game | kept by release v0.11.0 (`f032621`): resumes to its digest, and two months on to `556b1785…`, which is what v0.11.0 itself makes of them |

The legacy game is `tools/fixtures/session-v0.11.0/`, written by `rt3ctl`
built from that tag. It holds orders, digests and the map's name: no original
bytes and no path of a machine. Its checkpoint has no freight, money or rival
rules, as *Go West!* games of that release have none. Older rule sets on other
maps are held by the tests `playthrough_eastern_canada` and
`playthrough_go_west`, which need `RT3_HOME`.

## What moved

**2026-12-27, towers count for those who travel and trains leave when their work is done ([income-of-a-line-v1.md](income-of-a-line-v1.md)).**
Only `games[1]`, a new *British Isles* game: `boot.freight` goes from 2 to 3 and `boot.trains` from 5 to 6, and with them its order digests and month-end digests, for the state names the versions.
`tools/profile-baseline.py --begun-by <rt3ctl at 9b8efef> --check <the previous report>` gave the previous report with this program handling every command after `init`. The three save-backed cases were not run.

**2026-12-27, a train weighed again as it is sent elsewhere ([several-trains-v1.md](several-trains-v1.md#what-trains-5-mends)).**
Only `games[1]`, a new *British Isles* game: `boot.trains` goes from 4 to 5, and with it its six order digests and three month-end digests, for the state names the version. No sum and no date moved. The sizes of stations
([station-sizes-v1.md](station-sizes-v1.md)) move nothing: an order that names none is as it was. `tools/profile-baseline.py --begun-by <rt3ctl at bbc50bf> --check <the previous report>` gave the previous report with this
program handling every command after `init`. The three save-backed cases were not run.

**2026-12-26, maps corrected as the original corrects them ([#604](https://github.com/diegoami/rt3engine/issues/604), [named-maps-v1.md](named-maps-v1.md)).**
Only `games[1]`, a new *British Isles* game: `boot.rules` goes from 10 to 11, and with it its six order digests and three month-end digests, for the state names the version. That map has nothing to correct, and no sum
and no date moved. `tools/profile-baseline.py --begun-by <rt3ctl at 2cd552c> --check <the previous report>` gave the previous report with this program handling every command after `init`. The three save-backed cases
were not run.

**2026-12-26, towns drawn as the original draws them ([#616](https://github.com/diegoami/rt3engine/issues/616), [new-game-openings-v1.md](new-game-openings-v1.md#in-the-engine)).**
Only `games[1]`, a new *British Isles* game: it has `boot.opening` 1, and had no such field, and its six order digests and three month-end digests move, for it has other towns. No sum and no date
the report has moved. `tools/profile-baseline.py --begun-by <rt3ctl at 7051118> --check <the previous report>` gave the previous report with this program handling every command after `init`. The three
save-backed cases were not run.

**2026-12-26, when a build is judged ([#576](https://github.com/diegoami/rt3engine/issues/576), [scenario-rules-v1.md](scenario-rules-v1.md#when-a-build-is-judged)).**
Only `games[1]`, a new *British Isles* game: `boot.rules` goes from 9 to 10, and with it its six order digests and three month-end digests, for the state names the version. No sum, no date and
no outcome moved. `tools/profile-baseline.py --begun-by <rt3ctl at ba47be9> --check <the previous report>` gave the previous report with this program handling every command after `init`. The
three save-backed cases were not run.

**2026-12-26, the level of difficulty ([#577](https://github.com/diegoami/rt3engine/issues/577), [difficulty-v1.md](difficulty-v1.md#in-the-engine)).**
Only `games[1]`, a new *British Isles* game: it has `boot.level` 1, *Normal*, and so its six order digests and three month-end digests move. The sums the report has are the chairman's purse and
the shares, and none of them moved. (`boot.trains` went from 3 to 4 just before, by [#567](https://github.com/diegoami/rt3engine/issues/567): b72583d.) `tools/profile-baseline.py --begun-by <rt3ctl at 3a139ba> --check <the previous report>` gave the previous report with this program handling every command
after `init`. The three save-backed cases were not run.

**2026-12-26, trains billed by the week ([#567](https://github.com/diegoami/rt3engine/issues/567), [several-trains-v1.md](several-trains-v1.md)).**
Only `games[1]`, a new *British Isles* game: `boot.trains` goes from 2 to 3, and with it its six order digests and three month-end digests, for the state
names the version. No amount of money and no date moved: four weekly bills are a month's, and its train has brought nothing yet.
`tools/profile-baseline.py --begun-by <rt3ctl at fdc6e55> --check <the previous report>` gave the previous report with this program handling
every command after `init`. The three save-backed cases were not run.

**2026-12-25, rival seating and the chairman's wait ([#523](https://github.com/diegoami/rt3engine/issues/523)).**
Only `games[1]`, a new *British Isles* game, changes. Its `boot.rivals` goes from 3 to 4, its six
order digests and three month-end digests move, and its rival company list is empty at each of
the three month ends. The company that appeared in the old run began before the chairman's
wait expired.

`tools/profile-baseline.py --begun-by <rt3ctl at 730caff> --check <the previous report>` reproduced
the previous report with the new program handling every command after initialization. The
version-3 checkpoint and log in `tools/fixtures/session-rivals-3` also replay to their original
digest.

**2026-12-25, towns that gain and lose buildings ([#494](https://github.com/diegoami/rt3engine/issues/494), [town-change-v1.md](town-change-v1.md#what-the-engine-has-of-it)).** Only the
*British Isles* game again, `games[1]`: a new game of a map with freight now has `boot.towns` 1, and had no such field. Its nine state digests moved with it, of six order states and three
month ends, and no other figure: its dates, its money, its company's books and the other company's are the same.

Why each of the nine: the state of such a game says how dense the map is and where the towns' random numbers stand, from its first moment on; so the state before any order is another one already.

- **The other cases** did not move: `--check` against the file as it was named `games[1]` and nothing else. *Go West!* has no freight and gets no such towns.
- **Games kept before** have their old digests:
  - **The frozen game itself.** The whole report was made again with `sim session init` run by the program of `main` (`c16ef92`), so that the games are those it kept, and every other command by this change's.
    It is the frozen file, byte for byte. Since then the tool does it: `tools/profile-baseline.py --begun-by <main's rt3ctl> --check <main's report>`. The next change of rules needs the same proof.
  - **Every older set of versions**, back to a game without freight and *Go West!*: the tests of `playthrough_eastern_canada` that set `boot` back drop `towns` with the rest, and none of their digests was touched. New is
    `a_game_made_before_towns_changed_keeps_its_buildings_and_its_digests`: *East Coast, USA*, *Britain* and *Pacific NW*, with the digests that `main`'s own program gave.
  - **The game kept by v0.11.0** is the `legacy` case of this report and did not move.
  - **Three long games** of *Germantown*, of 1,119, 1,216 and 1,157 orders over 15 and 16 years, kept by earlier programs, open to the digests they were kept with. They are private to the session that made them and not kept here.

**2026-12-24, shares and mergers ([#433](https://github.com/diegoami/rt3engine/issues/433), [mergers-v1.md](mergers-v1.md)).** Only the
*British Isles* game, because a new game with costs and other companies now begins with
`boot.money` 2 (it was 1) and `boot.rivals` 3 (it was 2). Every state digest of that game
moved with them. The report also names each company's `id`, whether it was `bought`, and how
many of its shares are `yours`. Its money, dates and books are the same to the last figure.

- **The other cases** did not move: `--check` against the file as #451 froze it named
  `games[1]` and nothing else.
- **Games on the old versions** play on as they were. The same orders were played by this
  change's program with `boot` set back to the frozen one: the digests of all six order
  states and all three month ends were those #451 froze. That was one run of a script that
  is not kept. What stays in the tests is
  `a_game_made_before_mergers_keeps_its_companies_and_its_digests`, on three other maps.

## The save-backed cases

`tools/profile-baseline.py` does not run what needs the private save
(`RT3_TRACK_SAVE`): its artifact lists three cases as `not-run`, and is
`complete: false` for that reason. Other checks hold them, and those **ran on
2026-12-24**, after the save was restored from Drive
([artifacts.md](../artifacts.md)) with the SHA-256 that `save-entry-v1.json`
records (`2a8f6e72…`):

| Case | Check | `ec48b70`, before any profile code | `9079ed4`, with CP0 and CP1 | `412a144`, with #433 |
| --- | --- | --- | --- | --- |
| Save admission; the monthly digests of a boot from it | `make evidence-check`, against [save-entry-v1.json](save-entry-v1.json) | reproduced | reproduced | reproduced |
| A session from a save: orders, checkpoint, resume | `cargo test --release -p rt3ctl --test sim_session --test boot` | 36 passed | 36 passed | 36 passed |
| A company run and the observer over a save's track | `cargo test --release -p rt3ctl --test sim_company --test observe` | 7 passed | 7 passed | 7 passed |

No test skipped itself. The three other save artifacts (`save-inventory`,
`controlled-save-inventory`, `controlled-save-diff`) reproduced as well. The
one drift at `ec48b70` was the installation inventory's, which #460 has since
settled. On a machine without the save these cases are not run, and that is no
pass.

**Held elsewhere:** the installation's file totals, by
[install-inventory-v1.json](install-inventory-v1.json) and `make
evidence-check`. They were left out while
[#460](https://github.com/diegoami/rt3engine/issues/460) changed what is
counted; it has landed (1,175 files), and the check is clean on the vanilla
root. No result above depends on them.

# The queue for unattended work

> **Closed on 2026-12-26: the owner gave the work back to the Claude sessions.** All items are `done` or
> `parked`, and the parked one, [#538](https://github.com/diegoami/rt3engine/issues/538), is in work again there
> ([`tracks/STATUS.md`](tracks/STATUS.md)). **An unattended run that reads this does nothing and says so,** until this
> note is gone.

For Codex under `/goal`, or any tool that works for hours without the owner. The owner asked on
2026-12-25 that it need no babysitting. **The goal is reached when every item below is `done` or
`parked` in the table, and not before.** One finished item is no reason to stop: take the next.

Set-up, state and the rules that protect kept games: [`handoff-2026-12-25.md`](handoff-2026-12-25.md).

## The loop

1. `git fetch`, read this file on `origin/main`, take the first item that is `open` or `in work`.
2. Branch from `origin/main`. One item may be several pull requests; keep each small enough to test at once.
3. Build it, with tests at the boundary of each rule. Declare what would refute a claim before looking at a run.
4. Before a merge, on the branch with `origin/main` merged in: `make fmt clippy`, `bash tools/full-suite.sh`,
   `make evidence-check research-tools-test evidence-skip-test journey-proof-test baseline-check`; for a
   change of a rule also `tools/profile-baseline.py --begun-by`. A test that fails twice alone is a finding, not noise.
5. All green and CI green: **merge it yourself** with a merge commit (decisions
   [0003](decisions/0003-continuous-work.md) and [0006](decisions/0006-milestone-only-review.md)). Do not leave a
   finished pull request open for somebody to look at.
6. In the same pull request bring the table below up to date: the state, the pull request, one line of result.
7. Go to 1.

## When something is in the way

**Never wait for the owner, and never ask in the chat.** Do the first of these that fits:

- **A choice of design:** what the original does. Where that is unknown, the smallest assumption that is easy to undo; call
  it *declared* on the page. Add a line under *For the owner*, and go on.
- **A run of the original that will not play** (Wine, a frozen screen, a missing save): two honest tries. Then
  say "not verified" where the claim stands, file an issue for the run, and merge the rest. A missing witness is
  a limit to be written down, **not a gate**; a witness that contradicts the rule is a gate.
- **A test you cannot mend, or no progress after three different approaches:** park the item with what you know, what you tried and
  the next step, in its issue. Leave `main` green. Take the next item.
- **Waiting for CI or a long run:** prepare the next item's reading meanwhile.

Stop the whole goal only if `main` is broken and you cannot mend it, if the disk or the access to GitHub is gone, or if
the next step would do one of the things below.

**Not yours:** tags, releases, milestone reviews; deleting or overwriting anything on Drive; uploading (say what waits);
original game bytes in git; force-pushing `main`; making an expected result anew to turn a check green; a second change of
a simulation rule while one is unmerged.

## The items

| # | Item | State | Result |
| --- | --- | --- | --- |
| 1 | Finish and merge [#548](https://github.com/diegoami/rt3engine/pull/548), the seats (#523) | done | Optional seats preserve kept games and leave the launcher logo clear. The original *Third Republic* capture is tracked in [#551](https://github.com/diegoami/rt3engine/issues/551). |
| 2 | [#538](https://github.com/diegoami/rt3engine/issues/538): other companies grow as slowly as the original's | parked | [#552](https://github.com/diegoami/rt3engine/pull/552) uses annual town activity and takes the year-ten mean from 106.5 to 88.8. The original had 13. The unresolved opening and operating differences stay in #538. |
| 3 | Rivals buy industry by 1.05's rule | done | [#553](https://github.com/diegoami/rt3engine/pull/553) records ownership. [#563](https://github.com/diegoami/rt3engine/pull/563) adds the annual purchase and verifies both funded East Coast rivals look on 1 November. |
| 4 | Rule E of 1.06 ([#455](https://github.com/diegoami/rt3engine/issues/455)) | done | [#565](https://github.com/diegoami/rt3engine/pull/565) records all eleven monthly looks in both 1.06 profiles. Both `community` 4 fixtures replay with their November marks. |
| 5 | [#488](https://github.com/diegoami/rt3engine/issues/488): a run begins as its save | done | [#566](https://github.com/diegoami/rt3engine/pull/566) imports the 9701 clock, buildings, freight and company accounts. Both scoreboard rows pass at time zero. |
| 6 | The engine's side of [#440](https://github.com/diegoami/rt3engine/issues/440) | done | [#568](https://github.com/diegoami/rt3engine/pull/568) reconciles the load and cash and retains the differences in timing, pay and charges for [#567](https://github.com/diegoami/rt3engine/issues/567). |
| 7 | [#456](https://github.com/diegoami/rt3engine/issues/456): its pairings again with 1.06's rules | done | [#569](https://github.com/diegoami/rt3engine/pull/569) verifies all 36 installed pairings after a freight month, including `community` 5 on both 1.06 profiles. |
| 8 | [#485](https://github.com/diegoami/rt3engine/issues/485): profit by train | done | [#570](https://github.com/diegoami/rt3engine/pull/570) adds opt-in roster profit choices and reconciles each train's account with the company ledger on the saved Bath–Gloucester railway. |

**1. The seats.** The rule is right and reviewed: *Germantown*'s first year still agrees with the original (4 companies, 8
trains), *British Isles* has nobody in its first month and one company after a year, where the original has none (known, below).
Left to do:

- *Third Republic* is **no gate any more.** Two tries have failed to start it: write "not verified in the original", file an issue
  for the run, leave that line of #523 to it, and go on.
- At 800 × 600 the line *Computer Players* covers the foot of the game's logo. Give it a place where it covers nothing, and a test for that.
- Merge `origin/main`, run the gates on that, take the pull request out of draft, merge it.

**2. Other companies grow too fast.** The largest known difference in play. *Germantown* left alone: the original has 8 trains
after 1, 3 and 5 years, 9 after 7, 13 after 10; the engine 51 to 140 after 10. Nobody there opens a second line for nine years.

- First measure `rivals_spread` for *Germantown* after 12, 36, 60, 84 and 120 months on `main` with item 1 in, and write it into the issue.
- Then compare **money before building**: income, upkeep, interest and cash of each of the four in the original's yearly saves
  (`research/original-rivals-2026-12-25`, `germantown/g1`, by month in the first year) beside the engine's. A lead in the issue: a company
  needs $400,000 to extend at all, and three of the four never have it.
- Then what is read in the program: `rivals-building-v1.md`, *The next line* (`0x004019e0`, `0x00406050`, `0x004046a0`), and the differences
  that the comment on the issue names. Each cause found is a rule under one new version of `rivals`, with its test.
- **Done:** by the rule already declared on that page, 8, 8, 9 and 13 trains after 36, 60, 84 and 120 months are not refuted. If they
  still are after all causes you could find, merge what is proven right and nearer to the original, write what is left, and park the rest.
  Never set a number to fit these figures.
- Play the scripted player's scenarios again after it, and correct what the first screen says of them.

**3. Rivals buy industry.** Rule and tests: [`rival-industry-v1.md`](evidence/rival-industry-v1.md). Design in steps:
branch `claude/track-b-industry-design`, the same page. Step 1 (each building knows its owner) changes no game to the byte and
is a pull request of its own; it may go in while item 2 waits for a long run. The rule comes after item 2, under the next free version of `rivals`.
**Done:** its boundary table passes, and a new game of *East Coast, USA* with $3,000,000 for each company looks on 1 November and never else.

**4. Rule E:** the month and the wait alone, as `community` 5, for new games of 1.06. **Done:** a look at every month's turn, as in
[`rival-industry-played-v1.md`](evidence/rival-industry-played-v1.md); a game with `community` 4 plays on unchanged.

**5. A run begins as its save.** The issue has its lines. The save's own minute, cells, buildings, companies and cash; saves of 9701 first.

**6. One cargo in both ledgers:** the engine's trip beside [`cargo-trip-v1.md`](evidence/cargo-trip-v1.md), which lists the moments and figures
to compare. A difference is a finding with its cause, not a number to be fitted.

**7. and 8.** Their issues have the lines. For 8 the fuel has to be kept by train first; it changes no rule.

If all are `done` or `parked`: take the parked ones once more, since later work may have opened them. Then end the goal with a
report: what is merged, what is parked and why, and *For the owner*.

## Known, and no reason to stop

- *British Isles*: the original founds nobody in a year, in twelve games of twelve. Two reasons were refuted; dead ends are in a comment on #523.
- *Eastern China*'s company may run up a large overdraft: the map forbids bankruptcy ([`scenario-plays-v1.md`](evidence/scenario-plays-v1.md)).
- Windows, a real display and the owner's own play (#459) cannot be done unattended.

## For the owner

Added to as the work goes; none of it holds anything up.

- [#529](https://github.com/diegoami/rt3engine/issues/529): should the 16 campaign maps play as in the original's campaign? Until then: as single scenarios.
- [#485](https://github.com/diegoami/rt3engine/issues/485) uses the current game year for roster profit, matching the period of the company's accounts.

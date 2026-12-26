# Track status

**In work again since 2026-12-26.** Codex did the queue of [`../codex-goal.md`](../codex-goal.md) in between: the seats
(`rivals` 4), a town by its last year's loads (5), industry bought by rivals (6), rule E (`community` 5), a session begun
from a 9701 save, the paired cargo trip, the profiles' pairings and profit by train (#548 to #570).

| Now | Work |
| --- | --- |
| A | service towers and maintenance sheds: trains need them for water, sand and oil, and the player builds them; then those of rivals |
| B | shares sold short (`money` 3); then the scripted planner's own time ([#596](https://github.com/diegoami/rt3engine/issues/596), [#572](https://github.com/diegoami/rt3engine/issues/572)); then paid upgrades of an industry |
| C | a new game opens on towns and buildings drawn as the original draws them, from a number of 100 to 5,000 ([#616](https://github.com/diegoami/rt3engine/issues/616)); then whom an event's medal is for ([#604](https://github.com/diegoami/rt3engine/issues/604)) |
| next | after the towers and #616 one campaign on *Normal*, which gives the first screen's notes too ([#577](https://github.com/diegoami/rt3engine/issues/577), [#613](https://github.com/diegoami/rt3engine/issues/613), [#554](https://github.com/diegoami/rt3engine/issues/554)); a better player for *Pacific NW* ([#615](https://github.com/diegoami/rt3engine/issues/615)) and the rest of the fair-play check ([#556](https://github.com/diegoami/rt3engine/issues/556)); the owner's try of the original saves on Windows ([the list](../original-saves.md#to-try-by-hand-on-windows), [#603](https://github.com/diegoami/rt3engine/issues/603)) |

**Done on 2026-12-26:** new games are on *Normal*, with a choice of the level ([#577](https://github.com/diegoami/rt3engine/issues/577)); trains are billed by the week, leave their first loading at once and brake as late as the original's ([#567](https://github.com/diegoami/rt3engine/issues/567)): one known trip pays $12,211.140 for the original's $12,211.141. A line that is only tried counts for no medal any more (`rules` 10, [#576](https://github.com/diegoami/rt3engine/issues/576)). Events destroy what is the player's and everybody's (`events` 2). Games begin from saves of 9801 and of 1.06, in `rt3ctl` ([#454](https://github.com/diegoami/rt3engine/issues/454), which stays open for 1.05 saves under 1.06). Events hand railways over (`events` 3, #575, #588). A rival lays its line as the original does (`rivals` 8): 41 trains after ten years of *Germantown* where there were 78 in the morning and the original has 13, and nobody founds on *British Isles*. A game from an original save goes on with the scenario's goals and medals ([#605](https://github.com/diegoami/rt3engine/issues/605)). Rivers are water to rivals (`rivals` 9): 23 trains after ten years of *Germantown*. The window opens saved games of the original ([#603](https://github.com/diegoami/rt3engine/issues/603), [for players](../original-saves.md)). 1.06 opens saves of 1.05 but for its eight late locomotives ([#454](https://github.com/diegoami/rt3engine/issues/454)). Lakes and rivers are water to the player's track (`bridges` 2, [#613](https://github.com/diegoami/rt3engine/issues/613)). A kept game opens beside the window, with a bar and a way back ([#391](https://github.com/diegoami/rt3engine/issues/391)).

**The Codex session has stopped.** Since 2026-12-26 these sessions do its work too, the headless AI experiments
(#554 and what it filed): [`../experiments-backlog.md`](../experiments-backlog.md).

The table below is the record up to 2026-12-25.

Kept by the orchestrator. One row per child session; the rules are in
[`README.md`](README.md).

| Track | Issues | Session | Branch | Status | Merged as |
| --- | --- | --- | --- | --- | --- |
| [A gameplay](A-gameplay.md) | #391, #485, #494 | session_01DzM9LMw4pNVUHMkAarZPRw (Opus) | `claude/track-a-gameplay` | #391 and #485 merged in part and open: a busy machine, and profit by train; #494's monthly step merged and held against eleven long runs of the original, and so is the yearly change of a town's size (`towns` 2); the window follows the towns; the seats of other companies (#523) follow the original by the owner's decision and are the next change of rules; other companies grow far faster than the original's (*Germantown*, 104 trains against 13 after ten years), which comes after that; why the original finds no first line on *British Isles* is open | #482, #497, #501, #506, #512, #517, #525, #527, #536 |
| [B compatibility](B-compatibility.md) | #453, #454, #456, #457, #458, #455, #459 | session_01DzM9LNS4qNvjeBF7nEJshn (Opus) | `claude/track-b-compatibility` | #453 merged; #454 and #456 merged in part and open (files of the original, and a line of #456 on games that name no profile); #457 and #458 merged; what 1.06 does differently is read (#455, step 1), its rules A, B, C, G, D and F are built (`community` 4), E needs 1.05's rule first, which is read and designed (`claude/track-b-industry-design`); saves of large maps and railways are read (#526, #533); the rest of #454 is in, but for starting a game from a save of 9801 or 9901; the part of #459 that needs no rule is merged | #480, #491, #499, #503, #508, #510, #511, #516, #520, #528, #531, #532, #534, #535, #540, #543 |
| [C fidelity](C-fidelity.md) | #437, #436, #438, #439 | session_01DzM9LM7iVPVreBiEpnv3wg (Opus) | `claude/track-c-fidelity` | #437, #436, #438 and #439 merged; the original files #454 lacked are made; the towns' year for #494 is measured; the original's side of #440 merged, its engine side waits for #488; rules C and G of #455 confirmed in both programs; five new games of British Isles have no other company in their first year; F with B confirmed in both programs; ten years of *Germantown* refute the growth of other companies; D and E are played; four runs are declared and not played | #478, #479, #484, #493, #504, #513, #518, #522, #541 |
| wave-0 smoke | - | session_01DzM9LPpUzZfvRAqrZQXvG7 (Sonnet) | - | done: `profiles research` restored in 305 s, the three profiles identified, `rt3-kit`'s profile test 17 of 17 on the real roots | - |

**Order across tracks:** #456 may start (#482 is in); #453 before #454's
full content and #455; #494 (towns change) before #488 (a run that begins as its save), one at a time. Changes to simulation
rules, the checkpoint format or the frozen 1.05 baseline: one session at a
time (#450).

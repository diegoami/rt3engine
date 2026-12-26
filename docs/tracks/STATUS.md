# Track status

**In work again since 2026-12-26.** Codex did the queue of [`../codex-goal.md`](../codex-goal.md) in between: the seats
(`rivals` 4), a town by its last year's loads (5), industry bought by rivals (6), rule E (`community` 5), a session begun
from a 9701 save, the paired cargo trip, the profiles' pairings and profit by train (#548 to #570).

| Now | Work |
| --- | --- |
| A | [#538](https://github.com/diegoami/rt3engine/issues/538): `rivals` 7, everything the original was seen to do: a line charged in parts, stations by size with sheds and towers, three lines that can be laid or none, more places tried. The costs alone bring *Germantown* from 77.5 to 69.9 trains after ten years, where the original has 13 |
| B | [#577](https://github.com/diegoami/rt3engine/issues/577): new games on *Normal*, with a choice of the four levels, and a row of its own for the other companies. The factors are read twice and played ([difficulty-v1.md](../evidence/difficulty-v1.md)) |
| C | [#567](https://github.com/diegoami/rt3engine/issues/567), its last line: `trains` 4, braking over three pieces of track ([one-way-timed-v1.md](../evidence/one-way-timed-v1.md)) |
| next | one play of all scenarios for the first screen's notes, when B and C are in. Then what the experiments found left out: earthquakes, confiscation and destruction by events ([#575](https://github.com/diegoami/rt3engine/issues/575), [#585](https://github.com/diegoami/rt3engine/issues/585), [#588](https://github.com/diegoami/rt3engine/issues/588)), the price of electric track in *Dutchlantis* ([#586](https://github.com/diegoami/rt3engine/issues/586)), and *Eastern Canada*'s gold with a link missing ([#576](https://github.com/diegoami/rt3engine/issues/576)) |

**Beside these sessions Codex works on the headless AI experiments** (#554 to #562, #483): [`../work-split.md`](../work-split.md) says
whose is what. Their files are not ours, and the policy `scripted` stands still for both.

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

# The window, looked at (v1)

2026-12-30, for claim C9 of milestone 10b ("the window is whole at every size") and the part of C3 that a person sees. **By whom:** the Claude session that drew the lists and buttons of this window (track D), asked to refute the claim. So it is not an independent review: a reviewer should look anew. **On what:** first on main `c96c9ff9`, where the claim was false, and again on the state this page was committed with.

The claim's tests (`window_buttons`, `launcher`, `window_chrome`) measure places and words, and compare the frames of the sheets with the installation's picture. **They cannot see that something looks wrong.** This page says what was looked at as pictures.

## How

`examples/window.rs` with `wander:<clicks>` clicks through all that a game offers, what was clicked least first, and keeps the window after each new kind of control when `SHOTS` is set. It prints words that have no room or are cut, buttons on each other and sheets on each other. `examples/start.rs` does it for the start screen. Pictures that differed little were dropped, and the rest looked at, on contact sheets of 12 to 20, and closer where something seemed odd. All were drawn by the processor. The pictures show the original's art and are private.

| Game | State | Size | Pictures looked at |
|---|---|---|---|
| *Mississippi Valley*, 1.05 | begun, no train, rivals | 640 x 480 (before the mends) | 43 |
| *British Isles*, 1.05 | lost, 6 trains | 640 x 480 | 36 |
| *Britain*, 1.05 | 17 trains, much news, a bought company | 1366 x 768 | 48 |
| the same | the same | 2560 x 1440 | 20 |
| *Italy*, 1.05 | won with gold, 59 trains, 45 industries | 1024 x 768, 800 x 600 | 20 each |
| *Mississippi Valley*, 1.05 | begun | 1707 x 960 | 20 |
| *Mississippi Valley*, community 1.06 | begun | 1366 x 768 | 20 |
| *Germany*, community 1.06 in full | 2 trains, 2 rivals | 640 x 480 | 20 |
| Panels at the largest and the smallest size that fit | train window, ledger | 1366 x 768, 1707 x 960, 2560 x 1440 | 8 |
| Start screen | all medals of the campaign, its page, the scenarios, no installation | 640 x 480, 1366 x 768 | 10 |

By measure alone, without looking: *War Effort*, each of the games above at the other sizes, and both 1.06 at 1024 x 768 and 2560 x 1440. The kinds of sheet seen: briefing, bank with its pages and questions, ledger with its pages, cargo choice, industry, rights, a name, a train's questions, news and their list, outcome, folder, menu with its pages.

## What was found, and mended

1. **Every sheet had lost its wooden frame,** at every size: [original-buttons-v1.md](original-buttons-v1.md) has how.
2. Two sheets could stand on each other with their buttons, in seven pairs. Now the newest stands alone (the file menu too, which was forgotten here and stood over the outcome's sheet until round 2 of the review, #769), news and an outcome that come by themselves wait for it, and the answer to one's own deal is told at once.
3. The goal's headline was cut inside a word, and the hint in the bar lost its end at 1024 wide. The bot's button makes way for the hint; the menu has it too.
4. Cut as well: what a click on a stop does, long names on the cargo map, the second half of the bonds' advice, the last line of a long note.
5. The table of cargo at a station had arrows and no scrollbar.
6. Another locomotive: three bare plates in the train window, which are closed buttons now.
7. The log lay over the train window, and scraps of the goal stood beside that.
8. With large panels the train window's crest lay over the bar. It goes behind it.
9. In a window under 1,000 pixels wide nothing but `Esc` led to the menu. *Settings* on the folder's sheet does now, at every size.
10. In the full 1.06 a train whose locomotive has no picture from the side showed no cars either.
11. *Resign* on the folder's sheet said that this version has it not, while the menu had it in a game of the campaign. There it asks the same now, and elsewhere it says *Only in the campaign*.
12. **After the review's first round** ([#759](https://github.com/diegoami/rt3engine/issues/759)): without an installation, at 640 wide, second lines of the start screen's buttons ended in dots. This page had it as known, and the test skipped the case. The lines are shorter, and the test skips no size. It asks for cut words outside the buttons too, and so found one: what is said while the version changes lost its end.

## Known, and left

- On the small map the names of two near towns can touch (*St. Louis* and *Indianapolis*).
- Without an installation the square buttons of the game's panels have a word in place of their picture, and only as much of it as there is room for. The help says the rest.
- The banner that says for a moment what was done can lie over the notes in the upper left corner, when many come at once.
- The log lies over the right part of a train's or a station's sheet while both are open.

**Not looked at:** the game's window on a real graphics card or on Windows (claim C8; [windows-play.md](../windows-play.md) is how); a game that is watched, at sizes other than 1024 x 768; how it looks while it moves.

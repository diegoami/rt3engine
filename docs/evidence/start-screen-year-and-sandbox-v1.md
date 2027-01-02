# The year and the sandbox on the start screen (v1)

2026-12-31, for [#764](https://github.com/diegoami/rt3engine/issues/764), no. 9. What the original has and how it is known is in [start-of-a-game-v1.md](start-of-a-game-v1.md); this is what the window does with it.

**A scenario's year.** On the 13 maps that leave a choice a row stands over *Play*: *Earlier*, *Begins in 1877*, *Later*, by 5 years and no further than the map allows. Another map proposes its own year again. The bot's game begins in that year too. On the other maps nothing lies elsewhere than before.

**A sandbox.** *Play sandbox* begins one at once, as the original proposes it: 1930, none of the three boxes. *Year, rules* beside it opens a page with the year (1805 to 2100, by 5; *1930* and the map's own year are one click each), the three boxes, *Start* and *Back*. The page says that there is no medal.

- It begins without a briefing and without founding, with the clock paused, over the town nearest to the middle of the map (ours).
- The time of day stands where the cash does, from the light of the window, by ten minutes. The original has seconds.
- Towns have their names, industries their coins, and *Route* joins two stations, as in a scenario.
- The pane says that the map asks for nothing.
- *Esc*, *Options*, *The rules of this sandbox* changes the three in the running game. Each change is an order, so that the game replays by itself.
- The bot does not play it, and says so.

**Other than the original:** the three boxes are proposed empty each time and not remembered by the program. Its choices for the light and the weather are in the options, for every game.

**What stays as it was:** *Go West!* keeps the sandbox it was released with, which has its goal and its medal; so do all kept games. Three tests of `other_scenarios` begin that older kind by its name (`Shelf::create`): two win or lay a map's lines without costs and one holds the goals of all maps, and a sandbox has no goal.

**Checked:** `window_sandbox` (the 13 maps, a year chosen, a sandbox with a year and rules, changed, kept, gone on with and watched), `other_scenarios` (a sandbox of each of the offered maps begins in 1930 and runs), `window_pull` (a line laid and a train run in one), `window_buttons` (every button at 640 x 480 and 1920 x 1080). Pictures were looked at, at 640 x 480, 800 x 600 and 1024 x 768 (Track D's own session).

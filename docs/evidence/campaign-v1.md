# The campaign (#529)

What the original's campaign is, seen in the running 1.05 on 2026-12-28 (pictures on Drive, `rt3engine/graphics-reference/campaign-2026-12-28/`), and what is here.

| | In the original | Here |
|---|---|---|
| The way in | *New Campaign*: Easy, Normal, Hard; chosen once for all of it | *Campaign* on the start screen; the level can be another for each game |
| The screen | a museum with a case for each map in four rooms: American (5), European (5), World (3), Futuristic (3) | a page with the same rooms, order and names (`RT3.lng` 2959 to 2974, `0x00621cf0`) |
| What is open | all 16, from the start; the next one stands in the light | the same; the first map without a medal that can be played is chosen as the page opens |
| After a medal | it hangs on the case, and the next map is proposed | the medal beside the map |
| After a loss | a black ribbon, and the same map stays proposed | the same |
| Resigning | goes back to the museum and counts as a loss | the same, after a question; the game itself is kept |
| What is said of a map | four sentences by its result (2975 to 2978) | the same, from the installation |
| Between two maps | the 16 results alone: no money, no standing | the same |
| The spoken words | before a map, after a win, after a loss | the same, as in every game of these maps ([sound-v1.md](sound-v1.md)) |
| *New Scenario* | does not list the 16 | lists 15 of them |

**Declared:**

- A better result is never lost to a worse one. What the original does then was not seen.
- A game counts when it was begun on the page. A file `<game>.campaign` beside it says so, its states carry it on, and neither the checkpoint nor the log knows of it. The results are lines like `gold Go West!` in `campaign.txt` beside the saved games of each version of the game.

**Not here:** the museum as a picture, the films, the saves the original writes after each map, and the film after the whole campaign.

**A map that is shown and cannot be begun yet:** *State of Germany* asks which of three states the player runs. Its events then give the person the player of that state (`HumanControl`, effect 24) and end the two others. The engine does not know that effect. With Prussia, which the player has already, all is as it should be. With Hannover or Bavaria the player goes on with Prussia's company beside the one they chose, so the page has no way to begin it until the effect is there.

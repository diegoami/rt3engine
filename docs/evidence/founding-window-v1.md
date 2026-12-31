# The window in which one's company is founded (v1)

2026-12-31, for the gaps against the original ([#764](https://github.com/diegoami/rt3engine/issues/764), no. 2 and 3). Display alone; the rule is in [found-a-company-v1.md](found-a-company-v1.md).

| Of the original | Here |
|---|---|
| one's own money and the investors', each with a slider | the same, in 21 places of which each is a sum that is offered; with less of one's own the investors offer less too |
| a name, proposed out of forty, or typed | the same (`RT3.lng` 534 to 573); *Another* proposes the next one |
| one of 36 emblems | the same pictures (`CompanyLogo.imb`), all side by side |
| nothing about what comes of it | in a line below: the cash the company begins with, its shares, and the player's part |

**Where the name and the emblem then stand:** the company's page, the stock market, the list of companies, the ledger, the filter for who owns what, the messages of the towns and the texts of the maps that name the player's company. Without a name it is *Your company*, as before.

**Declared**

- **It does not open by itself, as the original's does.** The briefing has a button for it beside *Start*, and *Start* takes the company that is proposed, at one click. The company's page has the button too, for as long as nothing was done. So it can also open later in a game once a rule allows that.
- One who watches gets none.
- **Emblems of others:** they go by the companies' numbers, past the player's. Until now each was taken for two pictures of one emblem, and only half of the 36 were used. They are 36 different ones.
- A picture of one's own as emblem is left out.

**Mended with it:** at 2560 x 1440 the pane's line of medals on *British Isles* ended in "lost in 1".

**Checked:** `window_founding` (*British Isles*: the window at 640 x 480, 800 x 600, 1366 x 768 and 2560 x 1440, the sums, the name by the keys, the order given, and the same company after the game is opened again; *Eastern Canada*, which gives a company and has no button). The pictures were looked at (Track D's own session). In the real program, on Linux: a name typed by the keys, an emblem, a slider and Enter, and the order in the kept game.

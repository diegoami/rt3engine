# The weather: when it storms, and whom it slows (v1)

2026-12-28, RT3 1.05. **Found in the program and held against 1,647 saves. Built as `weather` 1, which every new game has.** How the sky looks in it is in [daylight-v1.md](daylight-v1.md#weather).

## The rule

**The sky is clear but for one spell of bad weather after another.** As a spell ends, the next one is drawn (`0x004351c0`):

| Kind | Chance | Strength, of 255 | Lasts | Begins at this hour of the light |
|---|---|---|---|---|
| Night storm | 40 % | 255 | 40 to 55 days | 22 to 2 o'clock |
| Morning | 30 % | 200 | 45 to 60 days | 8 to 10:30 |
| Noon | 30 % | 230 | 40 to 55 days | 12 to 16 o'clock |

- **The hour is that of the light, whose day lasts 24 months** ([daylight-v1.md](daylight-v1.md)), so an hour is a month. That is why two spells were seen 24 months apart.
- **The next such hour is meant.** In half of the draws a day of light, 24 months, is added; and once more 24 where it is then 12 months away or less. So 8 to 50 months lie between two spells, about 24 on average.
- **It comes up in the first 28 % of its days** and goes in the last 28 % (`0x004354a0`).
- **The hours are not even** (`0x00409d00`): from 20:26 in the evening until 4 in the morning the clock runs 2.2 times as fast, so that the night is short. Where the map's days pass by the hour they are even.
- **Before a new game** the weather has gone on through the three years that run ahead of it, one on *War Effort*. So a game may begin in the middle of a storm.

**What it does: every train of every company goes at 0.8 of its speed while the strength is above 128** (`0x00435460`, `0x004b0929`). For a night storm that is 72 % of its days, for a morning one 64 %. **Nothing else asks for it:** no breakdowns, no prices, no goods, no building.

- An event can start a storm at once (*Start Storm*), at the rising part of a new spell. None of the 41 maps does.
- A player can hold the weather in the original's settings, and that counts for the trains too.

## How it was held against the original

Every save has its spell, behind the scenario's own clock (`+0x51` to `+0x61`): when it begins, is at its full, fades and ends, and its strength.

| Asked | Found |
|---|---|
| Strengths | 80 different spells in 1,647 saves: 26 of 255, 24 of 200, 30 of 230, and no other |
| Days, and the parts of 28 and 72 % | all 80 as the table says |
| **The hour of the next spell**, from the end of the one before, in two saves of one game | **25 of 25 within their hours**, reckoned with the uneven clock |

**Seen in play: a train is slower in it, by just that.** One save of a train under way (Philadelphia to New York, 21 January 1829) was played on twice, once as it was and once with its spell moved to that day at strength 255. Over the same 6.7 days the train gained 0.534 miles an hour a day in clear weather and 0.427 in the storm, **0.80** of it: it gathers speed toward what it can reach, and that is what the storm lowers. (Eight saves each, `wxcalm` and `wxstorm`.)

## As built

`engine/src/weather.rs`, field `weather` 1 in a game's record.

- **Its draws are a stream of their own**, so that nothing else of a game moves by them. Until the first storm a game with weather is the same as one without (tested on *Ireland*).
- **The window shows the game's own weather** in place of the round that was declared before, unless the player holds another grade, which stays a picture. A train's pane says *a storm slows every train* where that is what holds it most, and says it beside any other reason. The log has when a storm comes and goes; in a kept game that is opened again up to a month late, as it is read by the month there.
- **A save's spell is taken over** in a game begun by `save_state` 8.
- *Declared:* what begins or ends within a tick, some 22 hours of the calendar, does so at its end.
- *Not here:* the event that starts a storm, and lightning or thunder in the rules, of which there is none.

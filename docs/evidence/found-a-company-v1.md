# Founding one's company

2026-12-31, for [#764](https://github.com/diegoami/rt3engine/issues/764). Read in the program of 1.05 and **measured in the running original** in the window *Start New Company* and by a save of the game's first minute. What becomes of the sums, the shares and the first price is in [money-and-shares-v1.md](money-and-shares-v1.md#founding).

## What the original's window offers

| | How it is known |
| --- | --- |
| **One's own money:** from $80,000 to all of it, by $10,000. With $1,000,000 or more from $100,000 by $100,000, with $10,000,000 or more from $1,000,000 by $1,000,000; $100,000,000 at the most | `0x0047c070`. Measured with $100,000: 100, 90, 80, and no less |
| **The investors' money** depends on it: at the most ten times as much, at least $50,000, or what is missing to $200,000 if that is more, and $4,000,000 at the most | `0x0047bea0`. Measured: 1,000, 900 and 800 for the three |
| At the least half of that, or what is missing to $500,000 if that is less; by $1,000 below $100,000, by $10,000 below $1,000,000, by $100,000 above | the same. Measured for $80,000: $400,000 |
| The ten times are for a founder nobody knows. A better or worse reputation changes them, and so do years as a chairman | `0x00476950`, read alone |
| **As the window opens all of both is chosen** | measured |
| **A name** is proposed, one of forty, and can be typed; one that another company has is refused (`RT3.lng` 2949) | read, and seen |
| **An emblem,** one of 36, or a picture of the player's own | `0x0047d14e`, and seen |
| Less than $80,000 to spend founds no company (271) | `0x00476d75` |

**One founding, compared:** *British Isles*, $80,000 of the player's $100,000 and $430,000 of the investors'. The original's save has 10,000 shares at $51, $510,000 in cash, 2,000 shares of the founder and −$2,000 in their purse: shares go by the thousand, so that they cost $102,000. rt3engine has the same five numbers.

## In rt3engine

**A game begins as before,** with a company that has all the money there is: nothing has to be done. Who wants it otherwise says so **before anything else**:

```json
{"found-company":{"emblem":5,"name":"Night Mail","outside":430000,"own":80000}}
```

- The game then begins once more with that company. What the scenario gives at the founding comes on top (*Germantown*, *Italy*), and a question that it asks at the start is open as before.
- On the 30 maps of the start screen where the player has no company, and in a save of such a map's first minute. **Not** where a map gives them one, and not in *Go West!*, which has no money of one's own.
- **Refused:** once anything was ordered or a day has passed; a sum that the window does not offer; a name of more than 30 letters, or one that another company has; an emblem beyond 35. An empty name is allowed, and the company is then *Your company*, as ever.
- No boot number: a kept game is what its orders say.
- **For a client:** `Session::may_found`, `own_money_to_found_with`, `rt3_kit::companies::Range::outside(own)`, `check_founding`, `company_name`, `emblem`. **There is no window yet, no emblem is drawn, and the name stands in the log alone.**

**Later in a game,** once one has none: [without-a-company-v1.md](without-a-company-v1.md), with the reputation.

**Not here:** a picture of one's own as emblem; the forty proposed names, whose numbers in `RT3.lng` stand in the program at `0x005f2c58`.

Tests: `crates/rt3ctl/tests/founding.rs`, with the original's numbers, and on every map.

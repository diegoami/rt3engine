# Two rules of events that 1.06 changes, played in both programs (v1)

For [#455](https://github.com/diegoami/rt3engine/issues/455): the first of the runs that [rules-106-v1.md](rules-106-v1.md) asks for, on its
rules **C** (what a temporary "set" goes back to) and **G** (an economy set below 0). Both were read from the programs; here they are played.

## Result

2026-12-25. Four runs, none failed or made again, both installations unchanged after each. Figures: [event-case-105-106-v1.json](event-case-105-106-v1.json).
**Both rules hold as they were read, in every month of every run**, and the two runs of a program agree in every figure.

| Saves of January to August | 1.05, twice | 1.06, twice |
|---|---|---|
| *set*: 9 for two months over 5 | 0 5 9 9 **0** 0 0 0 | 0 5 9 9 **5** 5 5 5 |
| *added*: 4 for two months to 5 | 0 5 9 9 5 5 5 5 | 0 5 9 9 5 5 5 5 |
| *set again* while it was still 9 | 0 5 9 9 **0** 0 0 0 | 0 5 9 9 5 **9** 9 9 |
| Economy, set to -1 in April | 2 2 2 **2** 2 2 2 2 | 2 2 2 **0** 0 0 0 0 |

- **C.** 1.05 leaves a variable at 0 when a temporary "set" ends, 1.06 at the value it had. Set twice at once, 1.06 ends at 9, the value the second one found: it stays there for good.
- **G.** 1.05 passes over an economy below 0. 1.06 makes a depression of it, which lasted to the last save, in August.
- The control, an added value, is taken off again in both.

That the two runs of a program agree is no surprise: nothing here is drawn. The second shows that the first was not disturbed.

## Do it again

```sh
python3 tools/event-case.py author "$RT3_CONTROL_SAVE_105" case.gms
python3 tools/event-case.py stage > case.txt
python3 tools/oracle/play_stage.py vanilla-105 case.gms case.txt 105-1         # community-106-full for 106-1
python3 tools/event-case.py read RUNS/105-1 RUNS/105-2 RUNS/106-1 RUNS/106-2 --check docs/evidence/event-case-105-106-v1.json
```

The saves are private. They are moved from the staged copy to `RUNS/<run>/m1.gms` to `m8.gms`.

## Declared before the runs

**The save.** `RT3_CONTROL_SAVE_105`, version 9701, which both programs load. `tools/event-case.py author` rewrites seven of its events in place,
86 bytes; every event has one condition, the month, and acts once on the whole game. Its private bytes stay private.

| As the month begins (1829) | Variable 1, *set* | Variable 2, *added* | Variable 3, *set again* | Economy |
|---|---|---|---|---|
| February | set to 5 | set to 5 | set to 5 | |
| March | set to 9 for two months | 4 added for two months | set to 9 for two months | |
| April | | | set to 9 for two months | set to -1 |

**The runs.** `105-1`, `105-2` in the original 1.05 and `106-1`, `106-2` in the full 1.06 (`1993c46d…`, the program of both patches), by
`tools/oracle/play_stage.py`; no order is given. A save as each month from January to August begins, in which the variables (scenario `+0x126`) and
the economy (`+0x2d`) are read.

**What each should show**, in the saves of January to August:

| | 1.05 | 1.06 |
|---|---|---|
| *set* | 0 5 9 9 **0** 0 0 0 | 0 5 9 9 **5** 5 5 5 |
| *added* | 0 5 9 9 5 5 5 5 | the same |
| *set again* | 0 5 9 9 **0** 0 0 0 | 0 5 9 9 5 **9** 9 9 |
| Economy, March and April | not 0 in April | 0 in April |

- Any other row refutes the rule for that program. *Added* is the control: both programs should agree on it.
- The economy can move by itself. In seven quiet years of 1.05 from this start it was 2 as each month began. If it is under 2 in March, April shows nothing: `not-seen`.
- One run of a program that differs from the other is given as it is, not outvoted.

**What this cannot test.** Effects on a company, player or territory; a switched effect; the effects that apply once to each object; an economy that is set while the scenario locks it.

# Starting a session from the state in a 9701 save

For [#488](https://github.com/diegoami/rt3engine/issues/488) and the
[time-zero comparison](fidelity-first-difference-v1.md).

## Declared before the run

Use the explicit `sim session init --save FILE --import-state` choice. A normal map start and the
older single-train save entry keep their existing boot and replay. Import starts from the saved
minute, placed buildings, cell prices, demands and stocks, the active and liquidated companies,
and the first player's own signed cash. It accepts a world with no track. It must report the
sections it cannot continue exactly, including any omissions or approximations in railway and
train restoration. An unsupported or unproven save must fail before publishing a pair.

| Witness | What would refute the import |
| --- | --- |
| `RT3_CONTROL_SAVE_105` from *British Isles* | A minute other than 884,943,360, personal cash other than −$10,000, other than 530 placed buildings or three company records, or any invented railway |
| The populated `RT3_TRACK_SAVE` from the same map | A minute other than 885,001,140, personal cash other than −$9,220, or a fresh map's buildings or company books |
| The 1.05 paired original runs for #438 | A time-zero place missing or added, or prices, demands or stocks outside the original storage tolerances in the existing comparator |
| The new pair and the kept 1.05 baseline | A different digest after reopening new imported state, or any change to a previously recorded map or save start |

The saved cell and building comparisons concern the state at import. Later changes are observations
about the simulation and use the same tolerances as #438. No original save is checked into the repository.

## Result

The no-track save reopened at minute 884,943,360 with 530 buildings, three companies including
two already liquidated, $1,100,000 in the active company's books and −$10,000 in the player's
purse. The populated save reopened at minute 885,001,140 with 515 buildings, the active company's
$776,427.25, the player's −$9,220, 61 track pieces and one train. Its two operating stations and
service tower took their separate places. The first clock boundary was tick 18. Both checkpoints
reopened with identical digests.

In the [paired report](save-state-import-105-v1.json), the three seeds all start with the original's
530 building locations and no extras. Each of the 419,840 price, demand and stock values is within
the previously declared tolerance at time zero. The first observed difference is in cell prices
after one month. The example recorded at cell 152 for cargo 12 was $11,792 in the original and
$11,792, $11,792 and $11,696 in the three engine starts. The comparison still passes its
monthly-charges row. These observations leave the subsequent trade and building changes open.

Train geometry and routes use the standing railway reader. Vehicle models and cargo in transit,
pending scenario choices, event effects, saved town production totals, and the original's random
streams are outside this import. The command's report lists omitted state. It keeps whole dollars
for personal money, as the engine does in map starts.

```sh
rt3ctl sim session init --checkpoint start.json --log orders.jsonl \
  --save "$RT3_CONTROL_SAVE_105" --import-state --months 2
python3 tools/fidelity-compare.py "$RT3_CONTROL_SAVE_105" --runs "$RT3_BASELINE_RUNS" --import-state
```

## Which rules such a game is played by

Since [#567](https://github.com/diegoami/rt3engine/issues/567) its checkpoint names the version of the trains' rules beside `save_state` (`boot.trains`). One without it was begun
before that, and is played by version 2, as it was: it gives the digests of the program of that time (`a_save_state_kept_without_trains_goes_on_as_it_was`). Since
[#538](https://github.com/diegoami/rt3engine/issues/538) it names the rules of the other companies too (`boot.rivals`), with 6 where there is none (`a_save_state_kept_without_rivals_goes_on_as_it_was`). The other versioned rules
it is given (towns, money and the rest) are the newest and are **not named yet**. Whoever raises one of them has to name it here too, with today's number where there is none.

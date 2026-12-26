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

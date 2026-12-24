# How towns gain and lose buildings in the original (v1)

2026-12-25 · [#494](https://github.com/diegoami/rt3engine/issues/494), step 1. Nothing in the engine was changed. 1.05 alone.

**Claim levels.** *Static*: read in the original program (`RT3.exe` `accb099b…`), by address, image base `0x00400000`. *Observed*: found in saves
that the original wrote as it ran. Every statement below is static unless it says otherwise.

## Declared before the saves were compared

What was known then: the reading of the program below, and from [#437](original-baseline-v1.md#unstable) the names and the number of the buildings that came and
went in the three runs: nine and one. Not looked at: in which towns, how many the rules would give, and whether each was allowed.

The runs are `RT3_BASELINE_RUNS` `a`, `b` and `c`: the start, 1 February and 1 March 1829, so six month's beginnings. `W` and `H` are worked
out from the save **before** the boundary.

| Rule | Says | Refuted by |
| --- | --- | --- |
| **came** | each building that came is a house, an industry or a municipal one; a municipal one is not in a region; an industry is in its town's own list, the scenario has it, its first year has come, and its town had fewer than the most of it; its look is one of the town's style; it stands in a cell of its own town | one that is not |
| **went** | each that went belonged to no company, was not put there in the editor, and was a house, an industry or a municipal one | one that did not |
| **record** | each that came has the year 1829 as its year, no owner, and is the first in its town's chain if none came there after it | one that is not |
| **gone** | the number that went in the six is inside the middle 99 % of a Poisson number with the mean the rules give | one outside |
| **new** | the number that came is not above the 99.5 % point of a Poisson number with the mean the rules give. A place is not always found, so fewer is no refutation | more |
| **size** | no town's size and not the scenario's density change over the two months | a change |
| **density** | in every save at hand that is years into its game, the density now is the map's at its start, times 1 + the growth of its decade once for each new year | one that is off by more than single precision leaves |


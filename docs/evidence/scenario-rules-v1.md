# Evaluating a map's own rules (v1)

2026-12-23 · [#372](https://github.com/diegoami/rt3engine/issues/372) · step 10b-1
of the [capability matrix](../scenario-capability-matrix.md). Implemented as
`engine::rules`. Claim level: the evaluation follows the original's evaluator as
read in [scenario-events-v1.md](scenario-events-v1.md); **no original game was
run**. *Go West!* keeps the declared objective of milestone 10
([m10-objective-v1.md](m10-objective-v1.md)).

## What it does

`Rules::evaluate` takes a moment (the end or the beginning of a week, month or
year, a build, the start), the session's `Facts` and the `State` of the rules. It
goes through the map's events in the original's order and

- tests each for every territory, company and player its measures and filters
  call for, companies last first, as `0x004323a0` does;
- folds the conditions from left to right;
- gives the first medal or the loss, sets variables, and marks one-time events;
- hands every other effect to the caller as a `Change`.

Dates, ids and variables are its own. Everything else is asked of the facts.

**A fact that is not known is not false.** A rule that hangs on it does not hold and
is listed in `State::unanswered`. An *and* with a false part, or an *or* with a true
one, is still answered. `Rules::needs` says beforehand which measures a medal hangs
on, through the variables too, so a scenario can be told apart that this version
cannot judge.

## Declared

- A choice is reported and none of its answers is applied.
- A variable that is set for a time, and `highest` and `lowest`, are not handled. No
  medal of the three scenarios below uses them.
- A comparison with a present value is unanswered. No shipped map has one.

## Checks

`crates/engine/tests/rules.rs`. Six tests use authored events and need nothing. Three
read the installation's maps and give authored facts:

| Scenario | Checked |
| --- | --- |
| *Go West!* | gold at the end of December 1855, silver at the end of 1856 and 1860, bronze at the end of 1861 and 1865, nothing at the end of 1866; the loss in January 1866 and not in January 1865 |
| *Germantown* | gold in 1872 with one company and not with two; silver and bronze only with 30 years elapsed; each threshold; gold unanswered when the number of companies is not known |
| *Texas Tea* | gold in any week; each of cash, 49 and 50 loads of oil, 29 and 30 of coffee, and net worth; silver and bronze only at the end of 1918; coffee from elsewhere does not count; the loss in January 1919 |

```sh
cargo test -p engine --test rules
```

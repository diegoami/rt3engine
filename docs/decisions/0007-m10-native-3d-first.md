# Decision 0007 — milestone 10 is native 3D first

Date: 2026-12-16. Owner: diegoami. Status: decided — owner direction given
in conversation on 2026-12-16 and recorded here by the implementer, who
signs nothing as the owner. The plan that applies it is
[`docs/milestones.md`](../milestones.md).

The owner set the priority for the next milestone after milestone 9 shipped
as `v0.10.0` and the lead-car fix of pull request #273 merged: "prioritize
native 3D for the next milestone, M10. I need to be able to play at normal
zoom in 3D. Keep the 2D view for overview and diagnostics. The long-term
goal is a complete, independently implemented native engine and client that
can play using assets from my own RT3 installation."

## Decisions

1. **Milestone 10 is native 3D play.** It re-evaluates item 2 of decision
   [0005](0005-m9-render-route.md) ("re-evaluated at milestone 10 scoping")
   in favour of the 3D scene layer. An isometric camera preset is an
   acceptable first mode, and temporary geometry is acceptable for proving
   interaction; the 2D view stays in the client for overview and
   diagnostics.
2. **One shipped scenario is played end to end.** The campaign-breadth
   items the ladder row listed for milestone 10 (industry upgrades, stock
   market, competitor depth) move to a later milestone, 10b. The mechanics
   are built in the order they block the chosen scenario.
3. **Real installation assets come from `RT3_HOME`**, a small set of them,
   after the existing PK4 and DDS support is inventoried; `.3dp`, textures
   and materials are investigated in the order the scenario needs them.
   Graphics dependencies stay at the presentation boundary and each addition
   is justified in its change.
4. **The acceptance gate is a human playthrough on native Windows**, from
   the scenario's start to its objective, with a save and resume on the way.
   A rendering demonstration alone does not satisfy it: the existing loop —
   lay track, dispatch a train, run time, save, exit, reopen, continue — is
   proven in the 3D client first.
5. **Reverse engineering serves the playable milestone.** Issue
   [#140](https://github.com/diegoami/rt3engine/issues/140) and the
   remaining gaps are supporting work when they serve it; REA tooling is
   optional research tooling.

## Standing rules the direction repeats

`RT3_HOME` is read-only; proprietary assets and saves never enter Git; the
original executable is a research reference and an oracle (behind the
capture lock), never a runtime requirement of the native client; fidelity
gaps and assumptions are recorded where they belong.

## Consequences

- The ladder row of milestone 10 is replaced and the claims of milestone 10
  are fixed in `docs/milestones.md` before any slice code
  (`PRINCIPLES.md`, *Milestones*). The release record of milestone 9 is
  untouched.
- The review follows decision [0006](0006-milestone-only-review.md): one
  review at the milestone, started by the owner.

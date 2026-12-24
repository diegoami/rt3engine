# Decision 0008 — three installation profiles, vanilla 1.05 by default

Date: 2026-12-24. Owner: diegoami. Status: decided — owner direction given
in issue [#450](https://github.com/diegoami/rt3engine/issues/450) and in the
assignment of #451 and #452, recorded here by the implementer, who signs
nothing as the owner. The contract that applies it is
[compatibility-profiles.md](../compatibility-profiles.md).

## Decisions of the owner

1. **Three profiles, by these names:** `vanilla-105`, `community-106` and
   `community-106-full`. There is no fourth.
2. **`vanilla-105` is the implicit default, permanently.** A run that names no
   profile is a vanilla run. Only a later owner decision changes that.
3. **1.06 is chosen explicitly, for one run.** No folder name, file, other
   installation, earlier launch or saved game switches a run to it.
4. **The minimal and the full community installation may share an executable
   and differ in content.** The executable alone never tells them apart.
5. **The external reference's (OpenRT3's) executable stays unverified.** It
   defines no profile, and its claims are leads
   ([executable-identity-v1.md](../evidence/executable-identity-v1.md)).

## Choices of the implementer

Made under these decisions, with their reasons in the contract. Each can be
changed by an ordinary change until CP5 writes one into a file format.

| Choice | In short |
| --- | --- |
| No environment variable selects a profile | A variable outlives the run it was set for, and would switch later unqualified runs |
| Each profile has its own root variable | `RT3_HOME`, `RT3_HOME_106`, `RT3_HOME_106_FULL`; a missing one is an error, never another profile's root |
| An altered vanilla installation is admitted and marked | It works today; a community one must match its recorded content |
| The fingerprint covers what decides a simulation | Typed data and the extra-content folder; not maps, settings, language, or art |
| A checkpoint is checked against the profile, and never selects it | Otherwise opening a file would be an implicit switch |

## Consequences

- One simulation serves all three. Rules, installed resources, the original
  file's format and the native checkpoint's schema are four separate things.
- The 1.05 behaviour is frozen before the change, in
  [profile-baseline-105-v1.md](../evidence/profile-baseline-105-v1.md), and
  each CP change is held against it.
- No release, tag or milestone claim follows from this decision.

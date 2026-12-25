# Track B — the 1.06 catalogues load beside vanilla's

- **Objective:** the engine builds its world from each profile's own
  cargoes, buildings, recipes and vehicles, and vanilla's results do not move.
- **Issue:** [#453](https://github.com/diegoami/rt3engine/issues/453) (CP2),
  done with #480. Second slice: #454, below. Then #456 (CP5) once Track A has
  landed.
- **Depends on:** #451 and #452, both on `main`. Contract:
  [`compatibility-profiles.md`](../compatibility-profiles.md), decision 0008;
  the resolver is `rt3_kit::profile`.
- **Starting revision:** `main` after the merge of this brief.
- **Fixtures:** `bash tools/cloud-setup.sh profiles research`.
- **Owns:** `crates/rt3-kit/src/` and its tests, `crates/engine/src/world.rs`,
  `industry.rs`, `carriage.rs`, `freight/`, `market.rs`, `prices.rs` and their
  tests, `docs/compatibility-profiles.md`, a new
  `docs/evidence/profile-catalogues-v1.md` and its derived artifact.
- **Not yours:** `crates/engine/src/session.rs` and `session/`,
  `crates/rt3ctl/src/session_cmd.rs`, `durable.rs`, `crates/rt3play/`
  (Track A); `tools/oracle/` (Track C). A signature they call must keep
  compiling for them: add beside it, or ask.
- **Done when:** the four lines of #453. Start with the audit of fixed 1.05
  assumptions (counts, positions, names) and report it before changing the
  engine.
- **Required tests:** a common cargo chain on all three roots, one full-only
  production chain, one optional locomotive; nothing of the full root visible
  from the minimal one; broken references and reordered lists on synthetic
  roots; tests on real roots skip themselves, saying so, without the
  variables. `make evidence-check` and `make baseline-check` unchanged.
- **Excluded:** rule differences (#455), reading 9901 files (#454), a
  `--profile` option (#457), checkpoint identity (#456), hard-coded expansion
  data, original names or bytes beyond derived metadata.
- **Deliver:** one or two pull requests (audit and loading; then lookups),
  the last closing #453.

## Second slice: 1.06 maps and saves are read by verified format

- **Issue:** [#454](https://github.com/diegoami/rt3engine/issues/454) (CP3).
  Branch `claude/track-b-454`, from `main` after #480.
- **Fixtures:** `RT3_CONTROL_SAVE_105` (9701) and, under `.cache/saves/`,
  `rt3c-bi-1829-106.gms` and `rt3c-bi-1829-106-full.gms` (9901), one fresh
  British Isles start each. No populated 1.06 save exists: what #454 asks of
  one stays open and is said so. `.cache/ghidra/rt3-106c` is the community
  program.
- **Owns, beside the first slice's `rt3-kit` files:** the version checks in
  `crates/rt3ctl/src/save_cmd.rs`, `save_diff.rs`, `map_cmd.rs` and
  `inventory.rs`, their tests, a new `docs/evidence/save-formats-v1.md`.
  `rt3_kit::save::sha256` and `Cargo.lock` are Track A's until #391 lands;
  `boot_cmd.rs` and the session store are not in this slice: list what they
  need.
- **Done when:** the four lines of #454 as far as the fixtures go. Audit
  first; 9701, 9801 and 9901 separately for maps and for saves; a guard is
  widened only where offsets, lengths, references and meaning were checked.
- **Required tests:** every present refusal stays as it is where support is
  unproven; truncated, malformed and wrong-profile inputs; the 9701 results
  byte for byte the same.
- **Excluded:** writing original formats, 1.06 rules (#455), checkpoint
  identity (#456), starting a game from a 9901 save.

## Third slice: checkpoints and logs carry their profile

- **Issue:** [#456](https://github.com/diegoami/rt3engine/issues/456) (CP5),
  after #454. Branch `claude/track-b-456`. It is the one session that changes
  the checkpoint format while it runs (#450).
- **Owns, for this slice:** `crates/engine/src/session.rs` where identity is
  held, `crates/rt3ctl/src/session_cmd.rs`, `durable.rs`,
  `crates/rt3play/src/store.rs` and `launch.rs`, their tests, a new
  `docs/evidence/session-identity-v1.md`.
- **Done when:** the four lines of #456, as far as the catalogues carry real
  runs; what waits for #455 is said so.
- **Required tests:** every kept game of an earlier version opens to the same
  digest; every pairing of profiles that does not match is refused before
  anything is written; the same content at another path is accepted; content
  altered under the same name is not. `make baseline-check` unchanged.
- **First:** a short design for the orchestrator before any format changes:
  the fields, the version numbers, what enters the digest and what does not.
- **Excluded:** a `--profile` option (#457), the launcher's choice (#458), a
  run that begins as its save (#488).

## Fourth slice: `--profile` in `rt3ctl`

- **Issue:** [#457](https://github.com/diegoami/rt3engine/issues/457) (CP6).
  Branch `claude/track-b-457`, from `main` after #499.
- **Owns:** `crates/rt3ctl/src/main.rs` and the command files, `observer.html`,
  their tests, a new `docs/evidence/profile-commands-v1.md`; `engine::pull`
  and `boot_cmd.rs` where they read the folder themselves (left by #453).
- **Done when:** the four lines of #457, one resolver for every entry point,
  the profile in reports and observer, the names of new cargoes as words.
- **Settled:** a new game that names no profile stays of version 1. Version 2
  for it was built and measured on a branch and not taken: older programs could
  not open such games, and an edit of the data files would shut them for good.
- **Excluded:** the window's choice (#458), 1.06's rules (#455).

## Fifth slice: the profile in the play window

- **Issue:** [#458](https://github.com/diegoami/rt3engine/issues/458) (CP7).
  Branch `claude/track-b-458`.
- **Owns:** `crates/rt3play/`, a new `docs/evidence/play-profiles-v1.md`. The
  `boot` members in `session_cmd.rs` are lent to Track A for #494.
- **Done when:** the four lines of #458; 1.05 always the default; kept 1.05
  games found where they are; what needs a person's hands listed apart.
- **Excluded:** 1.06's rules (#455), moving or converting kept games.

**Done with #508:** the choice of profile in the play window. What a person has
to try is listed in [play-profiles-v1.md](../evidence/play-profiles-v1.md).

## Sixth slice: what 1.06 does differently, before any rule changes

- **Issue:** [#455](https://github.com/diegoami/rt3engine/issues/455) (CP4),
  step 1. No simulation rule changes in it: #494 (Track A) is the one change in
  progress, and #455's own changes come after it.
- **To do:** each difference between the two programs that a player's game can
  meet, from the version register and the patched functions: read in both,
  with addresses, and called shared, changed, driven by data, or open. For
  each changed one: the rule in words, what of the engine it touches, the test
  at its boundary, and the run of the original that could refute it.
- **Owns:** a new `docs/evidence/rules-106-v1.md`, `docs/compatibility-profiles.md`.
- **Ends with:** a proposal of the order in which to build them and of the
  versioned members of `boot` they need.
- **Beside it, small:** the briefing of *Mississippi Valley* with costs is 31
  pixels too long at 800 x 600, in 1.05 too.

**Done with #510 and #511.** Accepted: the order of building (A and B; C and G;
D; F; E) and one member `community` in `boot`, whose absence means 1.05's rules.
A and B are in work since #512. F waits for the owner: whether a train told
to carry several named cargoes takes one at a loss.

## Seventh slice: the part of #459 that needs no rule

- **Issue:** [#459](https://github.com/diegoami/rt3engine/issues/459) (CP8).
- **To do:** the asset-free matrix of its first line, each cell mapped to the
  test that holds it and the missing ones written; 1.05 unnamed held against
  the baseline before and after a run of each 1.06 profile, with the
  installations' hashes; the player's guide for the three roots, which says
  that 1.06 is played by 1.05's rules today.
- **Leaves open:** what needs the rest of #454 or the rules of #455.

**Done with #516 and #520:** the part of #459 without rules, and rules A and B
of 1.06 as `community` 1.

## Eighth slice: rules C and G, as `community` 2

- **Issue:** [#455](https://github.com/diegoami/rt3engine/issues/455).
- **Tests:** the rows that Track C saw in both programs
  (`docs/evidence/event-case-v1.md`), both columns.
- **Kept:** games without the member and games with `community` 1, one of each
  as a fixture.
- **Then** the place for a rule change goes to Track A.

**Done with #528:** rules C and G, as `community` 2.

## Ninth slice: large maps, then rule D

- **First:** [#526](https://github.com/diegoami/rt3engine/issues/526), saves of
  version 9701 with more than 1,024 building slots; Track C has them.
- **Then** D of #455 as `community` 3, the one change of a rule in progress.
- **Then, static only:** how a rival buys industry in 1.05, which E needs.

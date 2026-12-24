# Track B — the 1.06 catalogues load beside vanilla's

- **Objective:** the engine builds its world from each profile's own
  cargoes, buildings, recipes and vehicles, and vanilla's results do not move.
- **Issue:** [#453](https://github.com/diegoami/rt3engine/issues/453) (CP2).
  Next in line: #454 (CP3, the 9901 start saves are on Drive), then #456 (CP5)
  once Track A has landed.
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

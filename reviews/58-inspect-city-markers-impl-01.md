## Where I reviewed

- **Candidate:** `2dab94fa06f9e30f973e14162095d399e0f5c1dc` (PR #124, "Inspect saved city marker groups (#58)", branch `feat/58-inspect-city-markers`, base `main`). This is a **new change** and this is **its own round 1** — there is no prior implementation verdict for it.
- **Target proof:** `gh pr view 124 --repo diegoami/rt3engine --json headRefOid,files` reports `headRefOid` = `2dab94fa06f9e30f973e14162095d399e0f5c1dc`, which equals the detached local `git rev-parse HEAD` in the reviewed tree. The local base `6c72fa0cfce74b1764484e9f3e3be7a03c2523b0` is the PR's merge base (`git log --oneline -1` → "Record completion of the city marker reader", the direct parent of the candidate).
- **File list:** obtained from **both** sources and they agree — the pull request's `files` (5 files) and the local diff `git diff --name-only 6c72fa0cfce74b1764484e9f3e3be7a03c2523b0..HEAD` (5 files, non-empty): `crates/rt3-kit/src/cities.rs`, `crates/rt3ctl/src/main.rs`, `crates/rt3ctl/src/map_cmd.rs`, `crates/rt3ctl/tests/map_markers.rs`, `docs/evidence/gmp-cities-v1.md`. I read the whole diff (`5 files changed, 238 insertions(+), 3 deletions(-)`) and followed it into `crates/rt3-kit/src/{cities,map}.rs`, `crates/rt3ctl/src/{main,map_cmd,sim_cmd}.rs`, `crates/rt3ctl/tests/map_markers.rs` and `docs/evidence/{gmp-cities-v1,gmp-format-v1}.md`.
- **Reviewer:** MiniMax-M3 (`minimax/MiniMax-M3`); tool: OpenCode (agent session, `opencode` CLI harness); mode: **implementation review, round 1** (owner-directed to MiniMax).
- **Environment:** `RT3_HOME` inherited from the coordinator and pointing at the installed game. No emulator was booted, so no capture lock was needed. All scratch artifacts stayed under a temporary directory, now deleted. The reviewed tree was **not** edited in the end state: every mutation below was applied to a scratch copy of the source and reverted, and `git diff HEAD` is empty.

## What I checked, and how

The four points the brief names, each verified against the real code and by mutation rather than by reading the description.

**Direct map input.** `rt3ctl map markers <map-file>` takes the map image as a **direct path argument**, not as a name resolved under `--path` (`crates/rt3ctl/src/main.rs:174-190`). I confirmed this at the command line: an absolute path, a relative path from the map directory, and a copy of the map outside the installation all produce the same 68-group report, and the last of those with `RT3_HOME` **unset** — the command has no dependency on an install root. The parser refuses `--path` (`map markers: unexpected argument --path`) and refuses an empty or flag-shaped positional, so the direct input is unambiguous. This matches the documented usage line `rt3ctl map markers <map-file> [--json]` (`crates/rt3ctl/src/main.rs:40`). It deliberately differs from the sibling `map terrain`, which resolves a *name* under `--path`; the difference follows from the input being a file rather than a name.

**Text and JSON field output.** Both modes carry the same data. The JSON report is `{"version": …, "city_markers": [...]}` with each group holding exactly `city_slot`, `fields`, `position`, `secondary`, `behaviors`, and each behavior holding exactly `slot`, `name`, `value` (`crates/rt3ctl/src/map_cmd.rs:63-99`). Every field is well-typed (`city_slot` and `slot` integers, the three coordinate arrays three floats, `fields` three strings, `value` a float), the 68 groups are in ascending unique city-slot order and the behaviors are in ascending nested-slot order, as the evidence doc claims (`docs/evidence/gmp-cities-v1.md:266-267`). The text mode (`crates/rt3ctl/src/map_cmd.rs:101-118`) prints the same content: I parsed all 618 text lines and matched **68 of 68** group lines and **549 of 549** behavior lines against the JSON report field by field — slot, position, secondary, name and value all agree (the only difference is float formatting: `{:?}` in text versus the JSON f64 expansion). The text header is `city markers 68` and the shape matches the doc's description of the command.

**Refusal before output.** Every refusal path was exercised on the built binary and the stdout/stderr split was measured separately. An unreadable file, an unsupported version, a truncated image, a non-finite marker float and a changed trailer word each give **exit status 1, zero bytes on stdout, and one diagnostic line on stderr** — in both text and `--json` mode. There is no partial output: the command parses the whole trailer into memory (`crates/rt3ctl/src/map_cmd.rs:43-63`) and prints only after every group has been read, so a malformed frame anywhere refuses the whole report. The diagnostics name only the file's base name (`file_label`, `crates/rt3ctl/src/sim_cmd.rs:209-214`), so no directory path is printed. The CLI integration test asserts the same three properties — status 1, empty stdout, and `invalid city marker trailer` on stderr (`crates/rt3ctl/tests/map_markers.rs:95-98`).

**Alignment of the three malformed marker regressions.** The three new regressions in `reads_grouped_city_markers_and_rejects_bad_frames` correspond one-to-one with the three distinct rejection conditions in the reader, and each pins **its own** guard. I confirmed this by mutation, applying each break to a scratch copy of `crates/rt3-kit/src/cities.rs` and checking that the test fails, then reverting:

| Regression (`crates/rt3-kit/src/cities.rs`) | Guard it targets | Mutation | Result |
|---|---|---|---|
| "extended marker string" (`:436-444`) | the `length >= 0x80` check on a length-prefixed field (`:164-166`) | remove the `length >= 0x80` early return | **FAILED** — "extended marker string" |
| "non-finite marker float" (`:446-452`) | the `!value.is_finite()` check on the six payload floats (`:178-180`) | remove the `is_finite` check | **FAILED** — "non-finite marker float" |
| "unexpected marker trailer word" (`:454-460`) | the `payload[24..26] != 1u16` trailer-word check (`:172`) | remove the trailer-word comparison | **FAILED** — "unexpected marker trailer word" |

Each mutation fails on **its own** assertion and leaves the other two green, so the three regressions are independent and each is load-bearing. The extended-string regression is the substantive fix in this diff: the previous form flipped the length byte to `0x84` without extending the frame, so the reader rejected the input for a *misalignment* reason rather than for the length rule. The new form splices 129 bytes so the frame stays aligned (`crates/rt3-kit/src/cities.rs:437-440`), which is why the mutation above now fails specifically on the length guard. The offsets are right: `payloads` is recorded immediately after the `0x55f2` tag, so `payloads[0] + 12` is the first secondary float and `payloads[0] + 24` is the trailer word — I recomputed the synthetic frame independently and both offsets land exactly on those words.

The CLI integration test is pinned to the same guards, not merely to "some failure". I re-derived the marker tag offset the way the test does — walking the three length-prefixed fields from `cities.end_offset` (`crates/rt3ctl/tests/map_markers.rs:78-83`) — and confirmed it lands on the real `0x55f2` tag; then I removed the trailer-word guard and the CLI test **FAILED** (`left: Some(0), right: Some(1)`), because the malformed scratch map was then accepted. The scratch file is written with `create_new(true)` under a process-id name and removed by a `Drop` guard (`crates/rt3ctl/tests/map_markers.rs:17-23, 86-92`).

**Gates I ran** (only the two the brief names, with the inherited `RT3_HOME`): `cargo test -p rt3-kit reads_grouped_city_markers_and_rejects_bad_frames` → **1 passed, 0 failed**; `cargo test -p rt3ctl --test map_markers` → **1 passed, 0 failed**. The coordinator is running the five-fixture workspace gates and reproduced each isolated guard mutation, so I did not repeat the workspace suites, the fixture searches or an emulator boot.

## Findings

1. **non-blocking — the map file must be the first argument, so `map markers --json <file>` is refused.** `crates/rt3ctl/src/main.rs:174-178` takes the positional path *before* it looks at any flag, so `rt3ctl map markers --json "British Isles.gmp"` fails with `map markers needs a map file`, while `rt3ctl map markers "British Isles.gmp" --json` works. Every other subcommand that takes flags (`sim inspect`, `map terrain`) accepts them in any order (`crates/rt3ctl/src/sim_cmd.rs:55-75`). This is not a defect in the shipped behaviour and the documented usage is positional-first, so the command is correct as specified; I record it because it is a real difference from the tool's own conventions and a user following `sim inspect`'s habits will hit it. **Smallest fix, if wanted:** parse the flag loop first and take the first non-flag argument as the path, as `sim inspect` does. Graded non-blocking because the usage line, the help text and the evidence doc all agree on the positional-first form, and no check or claim is affected.

2. **non-blocking — the evidence doc's version claim is broader than what the change exercises.** `docs/evidence/gmp-cities-v1.md:268-269` states the command "accepts versions 9609, 9610 and 9701 with the measured city framing". The version gate accepts all three words (`crates/rt3ctl/src/map_cmd.rs:47-51`, the same gate the calendar reader uses at `crates/rt3-kit/src/calendar.rs:76`), and I confirmed a shipped version-9610 map does parse with the measured city framing, so the claim is true. The check that backs it, though, is the British Isles map alone (`crates/rt3ctl/tests/map_markers.rs:31, 42`), i.e. one version-9701 image; the 43-map coverage lives in `reads_all_shipped_city_marker_streams` (`crates/rt3-kit/src/cities.rs:480-503`), which the coordinator's workspace gate runs but which this command's own test does not exercise. Not blocking: the claim is accurate and the wider coverage exists in the repository.

## Not checked, and why

- **The five-fixture workspace gates and the full 43-map marker scan.** The coordinator is running them, and the brief says no additional workspace suites or fixture searches are needed. I ran the two named commands and the guard mutations instead, and I confirmed the 43-map scan exists and is wired to the same reader.
- **Original game semantics of the marker fields.** The `secondary` floats and the raw string fields keep open meanings in the evidence doc; the command prints what the reader parses and claims nothing more.
- **An emulator/oracle session.** None was booted; no capture lock was needed and none was taken.
- **The other maps' text output in full.** I compared text against JSON exhaustively for the British Isles image and confirmed the shipped version-9610 map parses; I did not diff every map's two modes.

— MiniMax-M3 (minimax/MiniMax-M3), reviewer
AGREE

## Completion

- `rt3ctl map markers` reports all 68 British Isles marker groups and
  their 549 nested behaviors. The fixture check compares JSON with the
  parsed saved fields and checks that a malformed trailer leaves stdout
  empty. Direct CLI runs also read Tutorial_1 (9609, 65 groups) and
  Pacific Coastal (9610, 70 groups).
- Removing each parser guard independently failed its corresponding
  malformed-frame assertion. Format, Clippy, all 173 tests, and the
  default evidence check passed with all five fixture variables set.
- MiniMax-M3 returned AGREE on `2dab94fa06f9e30f973e14162095d399e0f5c1dc`.
  The [posted verdict](https://github.com/diegoami/rt3engine/pull/124#issuecomment-7316021669)
  matched the signed record byte for byte before this completion note.
  The [workspace check](https://github.com/diegoami/rt3engine/actions/runs/46679844787)
  and GitGuardian passed on `4e2ec8b`. PR #124 merged as
  `83c88799cf0a35940770b7448310362c9d5cf8de`.
- Issue #58 remains open for interpretation of the saved marker fields.

— Codex, completion coordinator

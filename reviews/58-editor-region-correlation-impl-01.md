# Implementation review — editor region label and industry weight correlation (round 1)

**Revision covered:** `0921921a4b9dca182426dc8a681dc8732a2075cd` ("Correlate city markers with the original editor region controls (#58)"), the local detached HEAD and the remote head of `diegoami/rt3engine` PR #128, verified identical with `gh pr view 128 --repo diegoami/rt3engine --json headRefOid,files` (returned `headRefOid` `0921921a4b9dca182426dc8a681dc8732a2075cd`).

**Files checked:** obtained from the pull request's file list and cross-checked against `git diff --name-only b2361d5423bc553e0eb61dec3c9424098749647a..HEAD`; both lists agree, one file:

- `docs/evidence/gmp-cities-v1.md` (modified, +65/-1)

**Reviewer:** MiniMax-M3 (`minimax/MiniMax-M3`). **Mode:** OpenCode, round 1 of this implementation stage.

**Method.** The narrow documentation claims were checked independently against the three private editor-generated maps held in the probe directory inherited by this session, using `cargo run --quiet --release -p rt3ctl -- map markers` as the document's own reproduction command prescribes. The three maps were compared whole-file with `cmp -l` for byte counts and offsets, and the parsed collections and marker trailers were read back independently to attribute each changed byte to its structure. The named executable addresses were cross-checked by disassembly only, from the shipped installation behind the inherited `RT3_HOME`; no emulator boot was needed, so the capture lock was not taken and none was required. The captured editor screenshots were read to confirm the UI steps the record describes. `sh tools/evidence.sh check` was run against the installation and passed. The candidate tree was left unmodified; nothing was posted or merged. No original bytes, no screenshot images and no machine-local paths appear in this record.

---

## Findings

### 1. non-blocking — the target is proven and the revision matches the pull request

`gh pr view 128 --repo diegoami/rt3engine --json headRefOid,files` returns `headRefOid` `0921921a4b9dca182426dc8a681dc8732a2075cd` and one file, `docs/evidence/gmp-cities-v1.md`. The local detached HEAD is `0921921a4b9dca182426dc8a681dc8732a2075cd`, and `git diff --name-only b2361d5423bc553e0eb61dec3c9424098749647a..HEAD` returns the same single path. The revision and the file list agree, so this is the right target; every finding below names a file in that list. The change is one documentation file, so no assertion, product behaviour or process rule moves; the conservative floor in `PRINCIPLES.md` treats a `docs/**` diff as non-trivial, and it has had its design stage and this review.

### 2. non-blocking — the three maps are the ones the record describes, and each is version 9701

`rt3ctl map markers` reports `version` 9701 for all three, matching the record's "All three version-9701 maps". Each reports 24 marker groups with `city_slot` values 1 through 24 and no gaps, matching "24 marker groups, both indexed by slots 1 through 24". The base collection was read independently with the published `LABEL_OFFSET`: capacity 30, 24 active records, slot identifiers 1 through 24, and base labels `Region 00` through `Region 23` in slot order — matching "24 base records" and "the labels are Region 00 through Region 23". The marker group count equals the base record count in every save.

### 3. non-blocking — the weighting claim is exact, and the changed float is the Bauxite Mine record's tail

The record's table row "Baseline → weighting | Three consecutive bytes from `0x2bcef8` | City slot 1, nested slot 14, Bauxite Mine, f32 0.20 → 0.21" reproduces exactly. `cmp -l` over the whole files gives **3** differing bytes for baseline against weighting, at offsets `0x2bcef8`, `0x2bcef9`, `0x2bcefa` — three consecutive bytes, starting at the documented offset, which `cmp` reports one-based and the document states zero-based. The three bytes are the low three bytes of the little-endian f32 whose fourth byte is unchanged, so the whole value moves from 0.20 to 0.21 and only that value moves.

`rt3ctl map markers` on the baseline reports city slot 1 with 17 nested entries; entry 14 is named `Bauxite Mine`, and every one of the 17 entries carries the value 0.20. In the weighting save the same entry carries 0.21 and the other 16 are unchanged. Reading the file bytes directly at the changed offset, the three changed bytes are the tail value of the 34-byte nested record whose 30-byte name field is `Bauxite Mine` — the record is `Bauxite Mine` followed by its float, and the float is at the documented offset. The whole nested record differs in exactly those three bytes.

The base collection region is byte-identical between the baseline and the weighting save, and every byte of the difference lies inside the marker trailer. This is exactly the record's claim that "The weighting edit changes only one nested float" and that the Bauxite Mine control "writes its fractional industry weighting to the nested marker record" — the write target is the nested marker record, not the base city blob.

### 4. non-blocking — the rename claim is exact, and it lands on the base label at blob offset 854

The table row "Weighting → rename | Twelve consecutive bytes from `0x2b7a61` | City slot 1, base label at blob offset 854, Region 00 → Probe Region" reproduces exactly. `cmp -l` over the whole files gives **12** differing bytes for weighting against rename, at consecutive offsets `0x2b7a61` through `0x2b7a6c` — twelve consecutive bytes starting at the documented offset.

The city collection was parsed independently and the label field was read at the published `LABEL_OFFSET` of 854. In the baseline and the weighting save, base record slot 1 carries the label `Region 00`; in the rename save the same slot carries `Probe Region`, while slots 2 through 24 keep `Region 01` through `Region 23` unchanged. The rename is confined to slot 1's base label, and the twelve changed bytes are exactly that label field's text. The library constant is `LABEL_OFFSET: usize = 854` in `crates/rt3-kit/src/cities.rs`, and `CityRecord::label_bytes` returns `data.get(LABEL_OFFSET..LABEL_OFFSET + LABEL_BYTES)` — so the record's closing sentence, "`CityRecord::label_bytes` identifies the second change in the fixed record", names the API that in fact locates it.

The twelve changed bytes all lie before the trailer start, and the trailer is byte-identical between the two saves. This confirms "After the rename the complete parsed trailer is identical to the weighting save", and the record's own reproduction command `cmp -s "$probe/ProbeW.json" "$probe/ProbeR.json"` returns success on the two independently regenerated marker reports.

### 5. non-blocking — the shared record's other quantitative claims reproduce

The remaining counts in the new section were each re-derived and hold: the counts are 24, 24 and 24 for the three saves; the first marker field is the nine-byte string `Marker09` including its NUL (the same value is reported by the shipped corpus maps, so it is not an artifact of the probe saves); the other two marker fields are empty; each marker has 17 nested entries, matching the editor form's "Industries Total: 17"; for slot `s` the saved position is `[368, 0, 92 * (2*s - 1)]` — slot 1 saves `[368, 0, 92]` and slot 24 saves `[368, 0, 4324]`, which is 92 × 47 — and all three saved rotation angles are zero in every group. The document's own reproduction block was run verbatim from the repository root and produced the documented output, including the byte counts of 3 and 12.

### 6. non-blocking — the executable addresses named in the section are correct

The section's addresses were checked by disassembly against the shipped executable, with no emulator boot and no original bytes recorded here.

- The initializer at `0x00421b60` sets a counter to 1, increments it by 2, compares it against `0x31` and loops while below it, and calls `0x00421660` with the f32 constant `0x40800000` — the value 4.0 — as the horizontal grid coordinate. The counter therefore runs 1, 3, …, 47, which is exactly the record's "calls `0x00421660` with horizontal grid coordinates 4 and 1, 3, …, 47".
- At `0x00421407` the code pushes `0x5c9ad4` and calls `0x00455b70`, confirming the record's "In the shared initializer, `0x00421407` supplies the model-name string at `0x005c9ad4` to `0x00455b70`". The claim is about the address chain only; the address lies in the executable's zero-initialized data tail, so the record asserts no string content, which is the correct level of claim.

The grid-coordinates sentence is a direct explanation of the measured `[368, 0, 92 * (2*s - 1)]` positions: 368 is 4 × 92 and the row term runs over the same 1, 3, …, 47 sequence. The measured values and the disassembly agree.

### 7. non-blocking — the captured editor steps are corroborated, and the record stays inside the evidence rules

The private captures show the flow the record describes: the start screen is the original version 1.05, matching "the original 1.05 editor"; the Extras panel offers Editor, matching "Extras → Editor"; the new-map panel offers From Scratch, matching "New Map → From Scratch"; the dimensions panel defaults to 320 by 320 with a total area of 102,400 cells, matching "accept the 320×320 dimensions" and the form's "approximately 102,400 cells"; the Paint Regions palette lists twenty-four regions named Region 00 through Region 23, matching the 24 base records; the region details form shows City ID #1, the current region `Region 00`, and a Bauxite Mine weighting of 20%, matching "The form shows City ID 1 and a Bauxite Mine weighting of 20%"; after one click on that weighting's right arrow the form shows 21% for Bauxite Mine alone with the other industries still at 20%, matching the documented step; and after the rename the form shows `Probe Region` with City ID #1 and the Bauxite Mine weighting still at 21%. The form's City ID #1 and the saved slot 1 are the same record, since the baseline save's slot 1 carries the label `Region 00` — the region the form was showing.

The record keeps the original bytes out of the repository: the committed artifact is the evidence record and its reproduction steps, the maps and screenshots stay private, and the added text contains only addresses, offsets and counts — no byte dumps, no strings lifted from the executable, and no machine-local paths. No artifact was added to `docs/evidence/README.md`, correctly, since the derived artifact here is the evidence record itself and the maps are not retained.

### 8. non-blocking — the scope is right: #58's scenario-setup evidence is complete and #8 stays open

The pull request closes issue #58 and only #58; `closingIssuesReferences` names #58 alone. Issue #58's own "Next steps" were to decode the container, decode the `0x55f3` payload, and then "Correlate with the original map editor's marker/waypoint feature and with the starting camera or scenario setup". The first two were delivered by the earlier #58 pull requests and are already recorded in this document's "Per-city marker stream correction", "Nested record names and tail floats" and "Numbered behavior names" sections. This change supplies the third: it correlates the Cities/Regions properties of the original 1.05 editor with the saved city collection and its marker trailer, which is the scenario-setup evidence #58 was waiting on. The issue's "Not claimed" list — the record field meanings, the object type, any gameplay role — is not claimed here either.

Issue #8, the wider ".gmp map format from RT3.exe" decode, remains open, and the record does not overstate the change as closing it: the pull-request body says "The wider map reverse-engineering work stays in #8", and the document still records the genuinely open items it had recorded before — the remaining marker fields, the flag-bit meaning, the elevation differences and the per-caller modes. The one sentence the change replaces, "The original editor interactions remain open", is correct to replace: the editor interactions are now correlated, not open. No other open statement in the document was disturbed.

### 9. non-blocking — the editor flow is described exactly enough to be repeated

The steps as written lead from a clean map to the three saves in the order given, name the three files that were actually produced, and state the two field changes to correlate. The rename step reopens "the same details" and saves as a third file, matching the capture sequence, and the weighting step is taken before the rename, which is the order the byte offsets require: the 3-byte difference is measured against the baseline and the 12-byte difference against the weighting save, and the baseline-to-rename difference is consequently 15 bytes, as the two measured comparisons imply. The reproduction block is self-contained and its `probe` variable is defined in the sentence above it.

---

## Summary

Every claim the new section makes is reproduced independently. The target is proven: the remote head, the local detached HEAD and the diff from the pull request's base all agree on one file, `docs/evidence/gmp-cities-v1.md`. The three private editor-generated maps yield 24 base records and 24 marker groups on slots 1 through 24 in all three saves, with the baseline labels `Region 00` through `Region 23`; the whole-file comparison gives exactly 3 differing bytes at `0x2bcef8` for the weighting edit and exactly 12 at `0x2b7a61` for the rename, and those bytes decode to the Bauxite Mine nested record's tail float moving from 0.20 to 0.21 and to base record slot 1's label field at blob offset 854 moving from `Region 00` to `Probe Region`. The base collection is untouched by the weighting edit, the trailer is byte-identical across the rename, and the document's own reproduction commands run verbatim and print what it says they print. The named executable addresses match by disassembly. The captured editor steps corroborate the described flow at the level the record claims.

The change is a documentation-only correlation that closes #58's remaining scenario-setup evidence without touching #8, which stays open, and without claiming the field meanings, object type or gameplay role that #58 explicitly left open. It records derived metadata only — addresses, offsets, counts — with no original bytes and no machine-local paths.

No blocking finding remains.

— MiniMax-M3 (minimax/MiniMax-M3), reviewer
AGREE

## Completion

- The original editor produced three version-9701 probe maps in a
  disposable Wine copy under the capture lock. The 24 default region
  records and marker groups occupy slots 1 through 24.
- The 20% to 21% Bauxite Mine change altered three consecutive bytes
  of the nested float. Renaming Region 00 changed twelve consecutive
  bytes in base slot 1's label. The parsed trailer is identical in
  the two saves after the weighting edit.
- Format, Clippy, 173 tests, and the evidence checks passed with all
  five fixtures set. The local fixture test profile used optimization
  level 1.
- [MiniMax's round-one AGREE](https://github.com/diegoami/rt3engine/pull/128#issuecomment-7328130997) covered
  `0921921a4b9dca182426dc8a681dc8732a2075cd`. The posted verdict matched
  the signed file byte for byte. [CI](https://github.com/diegoami/rt3engine/actions/runs/46761848297) and GitGuardian passed
  on the review-record head `1cd4986`. PR #128 merged as
  `cc66bc3d8e972f2ff8e0bab409adb7018982af86` and closed #58. Issue #8 is open.

— Codex, completion coordinator

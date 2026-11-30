# Review — PR #113, saved train consists (#62), round 1

- **Revision reviewed:** `57a7ea08c4a67bc4b1313d178c09ed4af879fa1a` — "Decode
  saved train consists (#62)", the head of pull request #113.
- **Files checked** — the pull request's file list, from
  `gh pr view 113 --repo diegoami/rt3engine --json headRefOid,files`, matched
  the local diff exactly:
  - `crates/rt3-kit/src/rail.rs`
  - `docs/evidence/gmc-save-v1.md`
  - `docs/evidence/rail-v1.md`
- **How the target was shown.** `gh pr view 113 --repo diegoami/rt3engine --json
  headRefOid,files` reported `headRefOid =
  57a7ea08c4a67bc4b1313d178c09ed4af879fa1a`, `state = OPEN`, and exactly the
  three files above (231 additions, 9 deletions). The detached worktree's
  `HEAD` is that same sha (`git rev-parse HEAD`), and
  `git diff --name-only 0edb687248e3870dff1cd80b5b50d7c9002c762d..HEAD`
  printed the same three files (the merge base of that revision and `HEAD` is
  `0edb687248e3870dff1cd80b5b50d7c9002c762d`, "Record completion of train
  destination decoding"). The revision held equals the named target and the
  file list equals the change's file list, so this is the right tree.
- **Reviewer:** MiniMax-M3 — display name **MiniMax-M3**, model id
  **`minimax/MiniMax-M3`**.
- **Tool that ran me:** OpenCode (this session, `minimax/MiniMax-M3`).
- **Mode:** OpenCode change review; project slot `design: none`, so the
  implementation review alone decides. Round 1 of the implementation stage.
- **Reviewer substitution (owner-directed).** `AGENTS.md:14` and `CLAUDE.md:47`
  name `opencode-go/gpt-6-luna#high` as the reviewer of each change. The owner
  selected `minimax/MiniMax-M3` through the direct MiniMax provider, replacing
  the configured Luna reviewer before its verdict. The substitution is recorded
  here as the protocol requires (*Fallback*, `PRINCIPLES.md`); the assignment
  table in `AGENTS.md` is unchanged by this review, because amending a harness
  file is its own change and takes its own review. The invariant the table
  protects still holds: the implementer is `zai-coding-plan/glm-5.3` (GLM
  family) and this reviewer is of a different family.

## What the change does

A library-level decoder for the vehicle chains saved in a game save:

- `crates/rt3-kit/src/rail.rs` — a new public `SavedVehicle<'a>` struct
  (`car_slot`, `type_id`, `stored_type_slot`) and a new public
  `train_consists(trains, cars)` that walks each train's car chain and
  returns its vehicles in front-to-back order. The decoder checks both
  endpoints, both links of every referenced vehicle, rejects missing slots,
  cycles and shared vehicles, and refuses truncated or malformed records.
  The existing shipped-map test is extended to decode consists, assert that
  every car is linked and that every saved type key resolves against the
  installed catalogue; the populated-fixture test pins the four exact slots,
  keys and stored catalogue slots.
- `docs/evidence/rail-v1.md` — a new "Saved consists" section recording the
  field offsets, the executable addresses that establish them, and the
  measured corpus results.
- `docs/evidence/gmc-save-v1.md` — a cross-reference to that section.

The simulation is untouched: the engine keeps using its separately declared
consist (`crates/engine/src/orders.rs`, `Consist`).

## Verification

### The executable establishes every field offset the decoder uses

I disassembled `RT3.exe` from the installation behind `RT3_HOME` and read the
anchors the evidence record cites. The `.text` section is identity-mapped at
file offset `0x1000`, so the file offsets below are the virtual addresses.

The chain walk, at the anchor range `0x4a8220`–`0x4a82d2`:

```text
4a824b: mov    eax,DWORD PTR [edi+0x41]      ; train's first car slot
4a825b: call   0x518140                      ; resolve it in the car database
4a82b5: mov    esi,DWORD PTR [esi+0x352]      ; the car's next slot
4a82bb: cmp    esi,0xffffffff
4a82be: je     0x4a82d2                       ; -1 ends the chain
4a82c0: mov    ecx,DWORD PTR ds:0x62ba84      ; the same car database
4a82c7: call   0x518140
```

So the train's first slot is at `+0x41`, the car's next slot is at `+0x352`,
and `-1` marks the end of a link — exactly as `train_consists` reads them.

Appending a car, at `0x4a9d04`–`0x4a9d2f`:

```text
4a9d04: mov    DWORD PTR [edi+0x352],0xffffffff  ; the new car's next
4a9d0e: mov    ecx,DWORD PTR [esi+0x45]          ; the train's old last slot
4a9d11: mov    DWORD PTR [edi+0x34e],ecx         ; the new car's previous
4a9d26: mov    DWORD PTR [eax+0x352],ebx         ; the old last car's next
4a9d2c: mov    DWORD PTR [esi+0x45],ebx          ; the train's last slot
```

This is where the record's `+0x45` (last slot) and `+0x34e` (previous link)
come from, and it confirms the chain is a doubly-linked list written
front-to-back.

The catalogue lookup, at `0x41ac60`–`0x41ace7`:

```text
41ac6c: mov    DWORD PTR [ebp+0x388],edi        ; clear the stored type slot
41ac72: mov    ecx,DWORD PTR ds:0x62ba88         ; the type catalogue
41ac83: lea    ebx,[ebp+0x36a]                  ; the car's type key
41aca8: add    eax,0x82                         ; the installed type's name
41acaf: call   0x5a57cf                         ; compare the two
41acbf: je     0x41accd                         ; match found
41acd5: mov    DWORD PTR [ebp+0x388],eax         ; store the matched slot
```

The per-car load routine `0x41cd10` calls it at `0x41cd45`, and the loader
that identifies the car database is at `0x444522`–`0x44452b`, immediately
after the section is opened with tag `0x332b` at `0x4444e1`:

```text
4444e1: mov    $0x332b,%edx
444522: mov    ecx,DWORD PTR ds:0x62ba84         ; the car database
44452b: call   0x41d3f0
```

The comparison at `0x5b0040` (reached from `0x5a57cf`) is a case-insensitive,
NUL-terminated string compare — the `sub al,0x41; cmp al,0x1a; sbb cl,cl;
and cl,0x20` idiom lowercases both sides. The comparison target is the
installed type's name at `+0x82`, and `0x41ce26`/`0x41ce50` show the car's
key field at `+0x36a` is a copy of that same name, so the key and the
installed type name are the same string by construction.

### The stored slot is a stale index and the key is authoritative

The evidence record says "The stored type slot records the save's catalogue
index. The type key is the value the loader uses to rebind it." The
executable confirms this precisely, and it is the one point where a reader
could take the record the wrong way, so I checked it directly. The per-car
load reads the stored slot first and then overwrites it with the key-matched
slot:

```text
41cd13: mov    eax,DWORD PTR [esi+0x388]      ; the stored slot from the save
41cd21: call   0x518140                       ; index the installed catalogue
41cd45: call   0x41ac60                       ; clear + rebind by key
```

So the stored value is an index into the catalogue *as it was when the save
was written*, and the key is what the loader uses to rebind it against the
current installation. I confirmed the distinction is real rather than
theoretical: against the currently installed catalogue, the save's stored slot
107 is `Orca NX462 Loco.car` (`WhaleL`) and 108 is `WhaleT`, while the save's
keys at those vehicles are `PlanetL` and `PlanetT` — `Planet Loco.car` and
`Planet Tender.car` now sit at catalogue indices 116 and 117. The record
does not claim the stored index still matches the installation, and it does
not need to: it names the key as the rebinding value and the slot as the
save's own index. The decoder exposes both without conflating them, which is
the correct reading.

### The measured corpus claims reproduce independently

I re-derived the record's numbers from the installation with a scratch crate
outside the candidate (a path dependency on `rt3-kit`, so the production
readers are used), walking the raw bytes myself rather than calling
`train_consists`:

```text
East Coast, USA        trains=4  cars=8   chained=8
Greenland Growing      trains=1  cars=9   chained=9
Japan Trembles         trains=4  cars=4   chained=4
Poland                 trains=3  cars=6   chained=6
Tutorial_2             trains=12 cars=75  chained=75
War Effort             trains=5  cars=8   chained=8
TOTAL                  trains=29 cars=110 chained=110
```

Every map's chained count equals its car-record count (no unreferenced cars),
all 110 chains have matching endpoints and previous links, and no chain
repeats a slot. The per-map numbers match the table the test pins exactly
(`crates/rt3-kit/src/rail.rs:888-895`). The record's "All 29 trains in the
shipped maps and the one train in the populated save have bounded chains with
matching endpoints and previous links" and "110 car records in the maps and
four in the save" are both true.

For the populated save my independent walk gives one train (473-byte record)
with first slot 1 and last slot 4, and the chain 1 → 2 → 3 → 4 with keys
`PlanetL`, `PlanetT`, `FlatA`, `BoxA` and stored slots 107, 108, 71, 20; the
first car's previous link is `-1` and the last car's next link is `-1`. That
matches the record's text and the fixture test's pinned values
(`crates/rt3-kit/src/rail.rs:635-660`).

### The type keys resolve against the installed catalogue, and to `id_name`

The record says the keys "match the installed `.car` identifiers exposed by
`CarType.id_name`". Across the 43 shipped maps and the populated save there
are 33 distinct keys; every one matches exactly one `CarType.id_name`, and
every match is exact in case as well as content. No key matches any
`display_name` (0 of 33), which is what makes the `id_name` claim specific
rather than merely "some name in the catalogue" — `display_name` holds
strings like `Planet 2-2-0` and `Boxcar`, which the keys are not. The
catalogue scan reports 145 records and no failures, as the test asserts
(`crates/rt3-kit/src/rail.rs:800-805`).

The record's "The two former keys are the Planet locomotive and tender" is
right: `PlanetL` is `Planet Loco.car` (display `Planet 2-2-0`, flag 2) and
`PlanetT` is `Planet Tender.car` (display `Planet`, flag 3); `FlatA` is
`Flatbed` and `BoxA` is `Boxcar`.

### The key field is a NUL-terminated prefix, not a padded string

The record says "A car's NUL-terminated type key occupies a 30-byte field at
`+0x36a`." Reading the raw bytes of the populated save's key fields shows
the bytes *after* the terminator are binary, not padding — for slot 1 the
field is `50 6c 61 6e 65 74 4c 00 | 00 03 00 00 00 4c e6 1a 00 ff ff ff
ff …`. The decoder therefore reads only up to the first NUL
(`crates/rt3-kit/src/rail.rs:216-224`), which is the correct reading of the
original's behaviour (the original's own copy loop at `0x41ce52` also stops
at the first NUL). The record's wording — "NUL-terminated type key occupies
a 30-byte field" — describes the field, and the decoder's use of the
terminated prefix is what the original does. No change is needed; I record
the observation because the field is not NUL-padded and a future reader
should not assume it is.

### Every offset in the implementation is load-bearing

I mutated a scratch copy of the candidate (outside the reviewed tree; the
reviewed tree is byte-identical to `HEAD` — `git status --porcelain` shows
only the untracked `.opencode/`) and confirmed that each offset the decoder
reads is caught by the new tests. Both `reads_consists_in_link_order_and_rejects_bad_links`
and `reads_all_track_sections_from_the_populated_fixture` fail for every one:

| mutation | synthetic test | fixture test |
|---|---|---|
| head slot `0x41` → `0x45` (use the last slot) | FAIL | FAIL |
| tail slot `0x45` → `0x49` | FAIL | FAIL |
| previous link `0x34e` → `0x34f` | FAIL | FAIL |
| next link `0x352` → `0x353` | FAIL | FAIL |
| key field `0x36a..0x388` → `0x36b..0x389` | passes | FAIL |
| stored slot `0x388` → `0x389` | FAIL | FAIL |

The head-slot mutation reproduces the pull request's own recorded output
("called `Option::unwrap()` on a `None` value", 0 passed / 1 failed), and the
key shift reproduces its recorded output too ("assertion `left == right`
failed" with the decoded `type_id` one byte off — `lanetL` against `PlanetL` —
in 4.77 s against the recorded 4.48 s).

The key shift is caught by the fixture test and, independently, by the
shipped-map test, which reports "East Coast, USA: unresolved car type in
slot 1" — the catalogue resolution check catches the shift on the corpus
alone, without the fixture. The synthetic test does not catch the key shift
on its own, because its helper writes the key at the same offset the
decoder reads; that is a property of a synthetic test with a shared constant,
not a gap in coverage, since the fixture and corpus tests both pin it.

### The refusal cases are real and match the documented contract

I exercised the decoder's edge cases through the public API with synthetic
collections (`crates/rt3-kit/src/rail.rs:187-235`): a first slot of `0`
(an invalid zero slot, the convention already used by `station_links` and
`track_station_slot` in the same file) is refused; `-1` for both endpoints
gives an empty consist; a first/last mismatch is refused; a shared vehicle
between two trains is refused; a cycle is refused; duplicate car slots in
the collection are refused; an unreferenced car is accepted, as the
doc-comment says; an empty key, a key with no terminator in the field, and a
29-byte key with the terminator in the last byte are handled as documented
(the last is accepted with a 29-byte `type_id`); and a record truncated
before the stored slot or before the next link is refused. The
doc-comment's promise — "Missing slots, cycles and shared vehicles fail
decoding. Unreferenced cars may remain in the collection." — holds on every
case I tried.

### Gates on this revision

- `cargo test -p rt3-kit reads_consists_in_link_order_and_rejects_bad_links`:
  **1 passed; 0 failed**.
- `cargo test -p rt3-kit reads_all_track_sections_from_the_populated_fixture`:
  **1 passed; 0 failed**.
- `cargo test -p rt3-kit rail::tests`: **16 passed; 0 failed; 0 ignored; 0
  measured; 66 filtered out** — including the extended
  `decodes_train_routes_and_consists_in_shipped_maps`.
- `cargo test -p rt3-kit`: **82 passed; 0 failed; 0 ignored; 0 measured**.
- `cargo fmt --all -- --check`: clean. `cargo clippy --workspace --all-targets
  -- -D warnings`: clean. `cargo build --workspace`: clean.
- `gh pr checks 113` on this head: `check` **pass** and GitGuardian **pass**.
- The fixture-backed workspace gates and the full five-fixture corpus run are
  tracked separately by the coordinator; I did not duplicate them.
- `RT3_HOME` was read only and never written to. No emulator or oracle was
  booted, so no capture lock was needed (`docs/environment.md`). No original
  game bytes appear in this record or in the change; the save and map paths
  are named through `RT3_HOME` and `RT3_TRACK_SAVE` only.

### Documentation

- `docs/evidence/rail-v1.md:334-371` — the new "Saved consists" section
  records the field offsets, the executable addresses that establish them,
  the measured corpus results and the reproduce command. Every address in it
  is one I read in the disassembly above, and every measured number in it is
  one I re-derived.
- The section's two sentences on the loader — "That lookup clears the stored
  type slot at `+0x388` (`0x41ac6c`), compares the key with the installed
  type (`0x41ac83`–`0x41acbf`), and stores the matched slot at `0x41acd5`" —
  match the instruction sequence at those addresses exactly.
- `docs/evidence/gmc-save-v1.md:154-155` adds the cross-reference; the
  anchor `rail-v1.md#saved-consists` resolves to the new heading, and the
  three pre-existing anchors in that file still resolve.
- The change edits only the two prose findings documents. It touches none of
  the generated JSON artifacts in `docs/evidence/README.md`, so the
  "regenerate, never hand-edit" rule is not engaged.

### Scope

The change is confined to the three files in the pull request's file list.
The new public API is a parse-level read; the simulation keeps its declared
consist, and `train_consists` / `SavedVehicle` are not wired into the engine
or the CLI, matching the pull request's "Scope" note. The original's
consist *execution* (how a saved chain is driven) remains open in #62, and
the evidence record does not claim otherwise.

## Findings

None.

The field offsets are established by the executable, not inferred. The
decoder's refusal behaviour matches its documented contract on every edge
case I exercised. Every offset it reads is load-bearing, and the new tests
fail when any of them is broken. The corpus and fixture numbers in the
evidence record reproduce exactly from the installation, and the type-key
catalogue binding is specific and correct: the keys match `CarType.id_name`
exactly, and the record correctly distinguishes the save's stale catalogue
index from the key the loader rebinds by.

— MiniMax-M3 (minimax/MiniMax-M3), reviewer
AGREE

## Completion

- PR #113 received MiniMax-M3's round-1 AGREE on
  `57a7ea08c4a67bc4b1313d178c09ed4af879fa1a`. The posted comment
  matched the final signed review byte for byte, and only the
  review record was added after the candidate.
- The executable establishes the endpoint slots, previous and next links,
  and catalogue lookup by type key. The 29 shipped-map consists account
  for 110 vehicles and the populated save yields the exact four slots,
  type keys and stored catalogue indices.
- The synthetic test covers link order and malformed chains. The wrong
  first-slot offset and shifted key both failed their assertions in
  scratch runs.
- `make fmt clippy test` passed with all five fixture variables and
  `RUST_TEST_THREADS=1` after the parallel run failed while reading a map
  fixture. All 158 Rust tests passed, the default evidence reproduced,
  and the shell regression printed `evidence skip regression passed`.

- The final pull-request head passed the [workspace check](https://github.com/diegoami/rt3engine/actions/runs/46523321678)
  and GitGuardian before the merge at `88a73d68dee920585ba397bf797a4f333853e8f6`.

— Codex, completion coordinator

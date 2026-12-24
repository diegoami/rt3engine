# Executable identity v1 (#446, #435)

Which executable our evidence was read from, how the external reference's
image corresponds to it, and what holds for three functions both name.
**Claim level: research provenance.** No gameplay is claimed or changed.

Revisions: this repository `076f56a5`; the reference (diegoami/OpenRT3, a
fork of FlorianFFF/OpenRT3) at `2c8e817eb387c53b06eb85f1c861c19238fc8385`,
the revision #435 names, checked out clean. The reference holds no licence
file: it is a read-only research reference here. Nothing of it is copied,
translated, vendored or depended on, and its function names are leads, never
authority.

## The images

| | Vanilla (GOG, called 1.05) | Community 1.06 |
| --- | --- | --- |
| `RT3.exe` SHA-256 | `accb099b0d8ebac8b50c539a5cc91a863bc9ae399ae70da382ff1c22301e38a2` | `1993c46deaac37f568535214ed4016bb9372d050fdee95a2f8a87164b8a7f1b6` |
| Length | 2,330,624 | 2,330,624 |
| Machine, linker | i386 (PE32), 7.0 | the same |
| Image base, entry point | `0x400000`, `0x1A313B` | the same |
| `SizeOfImage` | `0x9C9000` | the same |
| Link stamp | `1094653622` = 2004-09-08 14:27:02 UTC | the same |
| Numeric version resource | product `0.5.0.1`, file `1.0.0.1` | product `0.6.0.1`, file `1.0.0.1` |

The vanilla digest reproduces [environment.md](../environment.md). The
community image differs from the vanilla one in 8,689 bytes and in **no byte
of its header**: it is an in-place patch, not a build
([community-106-exe-diff-v1.json](community-106-exe-diff-v1.json)). Both 1.06
roots hold it. Neither image holds a patch-version string; the version
resource's string fields are the same in both and say nothing.

## Correspondence with the reference's image

- **Its test.** The reference recognises its image by three header fields:
  image base `0x400000`, entry point `0x1A313B`, image size `0x9C8260` (its
  `tools/pe.py`, `src/launcher/game_exe.h`). On our images the first two
  agree and the third does not (`0x9C9000`, our `.rsrc` end `0x9C8260`
  rounded up to the section alignment). By the reference's own test, **neither of our images is its
  image.** It publishes no digest of it.
- **Its stated build date** is 2004-09-08, the date of our link stamp.
- **Code layout.** Of the 5,509 function entries in the reference's own list
  (`docs/functions_all.txt`), **5,506 are function starts** in a fresh Ghidra
  analysis of our vanilla image: 2,536 of 2,536 below `0x520000`, 563 of 563
  in `0x52–0x53`, 2,407 of 2,410 in the library band. The other three
  (`0x5a76ee`, `0x5c7ed0`, `0x5c7ee0`) lie outside every function of that
  analysis. Our analysis has seven starts its list lacks.
  Artifact: [function-entries-v1.json](function-entries-v1.json).
- **Six byte spots** the reference publishes as its image's own, in the
  multiplayer code, hold the same bytes in both our images.
- **Logic at three sites**, read in our vanilla image and compared with what
  the reference publishes:

| Site | Our vanilla image (Ghidra) | The reference's code | Community image |
| --- | --- | --- | --- |
| `0x444dd0`, saving | calls `0x442a40`; version word = `9701`, or `9801` when that returns true | `AnyHasFixedName() ? 0x2649 : 0x25e5` | `9901`, unconditional |
| `0x4b0310`, a train's step | calls `0x4a7c10` at `0x4b05ea` and uses the result as a speed | calls it in its speed calculation | the same bytes |
| `0x4019e0`, a rival's turn | buys industry only from November, and only `0x3b100` clock units after the last purchase (`+0xd29` against the clock at `+0x15`) | the November check and the same `0x3b100` on the same fields | neither limit |

A shared function layout is evidence of one linked build. It is not a
byte-for-byte comparison, which cannot be made: the reference's image is not
here.

### Four hypotheses, and what the evidence says

| Hypothesis | Status | Evidence |
| --- | --- | --- |
| **H1.** The reference mislabels an official 1.05 executable as 1.06 | **Supported, not established** | 5,506 of 5,509 function entries shared; the entry point; vanilla logic at the three sites, constants and field offsets included; a link stamp on the date the owner found for the official 1.05 patch (2004-09-08), which the reference states for its image. Against: `SizeOfImage` differs and no digest is published. |
| **H2.** The community patch preserves the original PE time stamp | **Confirmed** | zero differing bytes in the header, the stamp included |
| **H3.** Internal executable and advertised patch versions differ | **Confirmed, narrowly** | no image names a patch; the vanilla image's own markers agree with 1.05 (numeric 5, file word 9701, the 1.05 patch date); the community image's markers say 6 and 9901 while its `History.rtf` still ends at 1.05. This says nothing about the reference's image. |
| **H4.** A genuinely distinct PopTop build exists | **No evidence here** | the only trace is the `SizeOfImage` in the reference's test, which a post-processed copy of one link output would also produce |

What would settle it: a digest of the reference's image published by its
author, compared with `accb099b…`; or the two files side by side. Until
then: **the correspondence is measured, the identity is unverified**, and a
difference from the reference alone is not a defect in our 1.05 findings.

## The address survey (#435, reproduced)

    python3 tools/address-survey.py --revision 076f56a5 --reference "$OPENRT3_REFERENCE" \
        --reference-revision 2c8e817eb387c53b06eb85f1c861c19238fc8385 \
        --out docs/evidence/address-survey-v1.json

Artifact: [address-survey-v1.json](address-survey-v1.json), with the manifest
of the 60 files, the rules as applied, every address with the files that cite
it and its catalogue row.

| | Count |
| --- | --- |
| Evidence files surveyed (of the index's links; `windows`, `ui-`, `m10`, `rt3play` names left out) | 60 |
| Addresses cited, `0x401000` to `0x517bff` | 478 |
| Aligned to 16 bytes | 368 |
| Aligned and an entry of the reference's catalogue | **352** |
| Aligned and no entry | 16 |
| Unaligned and an entry | 0 |

The measure is #435's: 352 of 478, 352 of 368 aligned (95.7 %). The 16
aligned misses are all addresses **inside** functions of our vanilla image,
`+0x10` to `+0x8a0` from their entries (for example `0x444fa0` in the saving
function, `0x423af0` in `0x4235c0`): references to an instruction, not entries
the catalogue lacks. And every cited address that **is** a function entry in
our image is in the catalogue: 348 of 348, none of them unaligned. The
catalogue holds four entries more among the citations (352) which a fresh
analysis of our image did not mark as function starts, and nine citations lie
in code no function of that analysis covers.

This measures navigation value only. No proportion of equal code follows, and
no behaviour.

## Three functions both name

Read in our vanilla image with `tools/ghidra/Callers.java` and
`Callees.java`; "changed" is from the diff against the community image
([community-106-exe-functions-v1.json](community-106-exe-functions-v1.json)).

| Address | In our evidence | Callers | Callees | Changed by the community patch |
| --- | --- | --- | --- | --- |
| `0x48abf0`, the price of a track piece | [track-laying-rules-v1.md](track-laying-rules-v1.md), [building-structures-v1.md](building-structures-v1.md), [track-structures-v1.md](track-structures-v1.md), [scenario-effects-v1.md](scenario-effects-v1.md) | 8 sites in 7 functions, 5 of them cited by our evidence; itself twice | 12 functions, 30 sites; 6 of them cited | not itself; no caller; one callee (below) |
| `0x4b0310`, a train's step | [train-movement-v1.md](train-movement-v1.md), [speeds-and-lines-v1.md](speeds-and-lines-v1.md), [track-laying-rules-v1.md](track-laying-rules-v1.md) | 3 sites, all in `0x4b10d0` | 33 functions, 79 sites; 14 of them cited | not itself; no caller; two callees, `0x4ae250` (the stop) and the one below |
| `0x404ce0`, a rival's first line | [rivals-building-v1.md](rivals-building-v1.md), [rivals-v1.md](rivals-v1.md) | `0x4013f0` and `0x4019e0`, a rival's turn | 22 functions, 38 sites; 7 of them cited | not itself; **one caller changed**: in `0x4019e0` the November gate at `0x401bde` and the waiting time at `0x401bed` are set to fall through |

- **Confidence.** The callers and callees are read from a fresh analysis of
  the vanilla image; their addresses are facts of that image. The
  attributions (a price, a step, a first line) are the reference's labels and
  our evidence's topics, and they agree.
- **`0x4a7c10`.** The reference names it a delivery payment and calls it in
  its speed calculation. Our vanilla image computes a speed there — a base
  value, the locomotive's age (`current year − year at +0x51`), `pow(0.98, …)`
  and a doubling flag — and `0x4b0310` uses the result as one. Our evidence
  had it so already ([train-movement-v1.md](train-movement-v1.md): "speed =
  top × 0.98^(over / fiftieth) … corroborated: 22 trains in saves"). The
  label is wrong for the 1.05 code; the use is right.
- **One callee of all three** is changed: `0x518140`, a bit test on a
  collection (`base[i >> 3]` and `1 << (i & 7)`), called at 17 sites of
  `0x4b0310`, 8 of `0x404ce0`, one of `0x48abf0`. The change inserts
  `test eax, eax` before `pop esi; ret 4`: the flags on return differ, the
  value returned does not. The three functions read the value, so their use
  of it is the same in both images. Confidence high; to be held against a
  run.
- **A contradiction to keep visible.** [rivals-v1.md](rivals-v1.md) and
  [industry-ownership-v1.md](industry-ownership-v1.md) record that a rival
  buys industry "in November and December" and "once in some years". The
  image has the second limit exactly: `last purchase + 0x3b100` against the
  clock at `+0x15`. What `0x3b100` clock units are in game time is **not**
  established here.
- **Next tests.** (1) the length of `0x3b100` in game time, from a save pair
  or the clock's unit; (2) `0x4ae250`, a train's stop, which the patch
  changes at `0x4ae95b` — what differs, against a train stopping in both
  images; (3) a run of `0x4019e0` in the community image with a rival that
  can buy in June (#448).

## What the community patch reaches

76 of the 478 cited addresses sit in 47 functions the community patch
changes; two of them lie in a changed range (`0x412f3b`, `0x4e51f0`).
Artifact: [community-106-cited-patch-v1.json](community-106-cited-patch-v1.json).
Of the 866 ranges, 263 lie in code: 235 held by 118 functions, 28 by none; 603 lie in data and resources:
[community-106-exe-diff-v1.json](community-106-exe-diff-v1.json). Four patch
hooks named in the patch's own sources (`0x408D3F`, `0x408DE4`, `0x4CDF30`,
`0x4B25EB`) are ranges of the diff. Which of these are rule changes and what
each does is the [version register](https://github.com/diegoami/rt3engine/issues/447)'s
question; a changed byte is not yet a changed rule.

## Without the external reference

    python3 tools/address-survey.py --revision 076f56a5
    # files=60 cited=478 aligned=368 status=incomplete: no external reference given; correspondence not measured   (exit 1)

The manifest and the addresses are recorded and the correspondence is not
measured: an incomplete result, never a pass. The same when the reference is
at another revision than the one asked for. The diff of two executables
(`tools/exe-diff.py`) and the Ghidra scripts need only a private copy of each
image; `make evidence-check` runs both the survey and the diff when
`OPENRT3_REFERENCE`, `RT3_HOME_105` and `RT3_HOME_106` are set, and says so
when they are not. A missing image is an explicit failure.

## Separation

Everything on this page is research: it lives under `docs/evidence/` and
`tools/` and no Rust code reads it. The Rust engine works from the
specifications under `docs/evidence/` and the installation; it has no
dependency on the reference or on its executable.

## Limits

- The function list of our image is one fresh automatic analysis (Ghidra
  12.2). Function bounds in library code are the analysis's, not read by hand.
- The reference's list is taken as published at the revision named.
- Nothing here observes either image running.

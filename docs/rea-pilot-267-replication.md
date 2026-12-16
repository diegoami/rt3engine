# REA and headless Ghidra, measured a second time (#267)

2026-12-16 - A second, independent measurement of the workflow question in
[#267](https://github.com/diegoami/rt3engine/issues/267), run in a cloud
session on a target that can be obtained lawfully, because the original
installation and the Ghidra project live on the owner's private Drive
([artifacts.md](artifacts.md)) and a cloud session reaches them only with the
`rt3drive` remote. The RT3 findings themselves are **not** re-verified here; the
workflow conclusions are.

Recommendation, unchanged in direction and now measured twice: **keep the
existing headless scripts as the default for a bounded question; use REA as an
optional companion for a long investigation, against the existing project.**
The persistent session is worth roughly two orders of magnitude on repeated
queries, and REA's project-backed mode keeps the human annotations the fresh
import loses.

## What this replicates, and what it cannot

The [REA pilot](rea-pilot-267.md) answered #267 on `RT3.exe` in the owner's
environment. This session cannot restore `RT3.exe`, the save fixtures or the
Ghidra project: `bash tools/cloud-setup.sh` reports that the `rt3drive`
remote is not configured, so the install-backed checks self-skip. What follows
therefore repeats the *experiment*, not the RT3 analysis:

- the same question, the same budget, two fresh agents, one with the existing
  headless scripts, one with REA's persistent MCP session;
- the same scoring discipline: a known-answer reference sealed before either
  agent ran, and both reports scored only after both were saved;
- the same measurements: correctness, elapsed time, CPU, peak memory, tool
  calls, extra scripting.

Three things are **not** replicated and are reported as such: the RT3-specific
findings; the agent-token accounting, which this harness does not expose; and
the agent client, which is not the OpenCode 2.4.4 session the pilot used.

## Toolchain

| Thing | Version and identity |
| --- | --- |
| Ghidra | 12.2, public release zip `ghidra_12.2_PUBLIC_20261016.zip`, SHA-256 `2c2cd776db3c1f6a097ba418922378ac3649cadd5e844a6f5f088ae628a7be67`, 569,712,708 bytes |
| JDK | Temurin 25.0.5.1+2 (`java -version`: `25.0.5.1`) |
| REA | 7.0.0, the owner's fork [diegoami/rea](https://github.com/diegoami/rea) at `051f4f5f2a6f66ebd53a8729994c55b5d3b1f1a2`, built from the lockfile with Node 24.22.1 (`npm ci --ignore-scripts`, `npm run build`, 2m02s) |
| Rust (repository gates only) | 1.100.1 stable |

The Ghidra hash is worth one line: it is **identical** to the hash the pilot
record gives for the private archive of the same release (`2c2cd776...`), so the
public zip and the owner's archived copy are the same bytes, and the pilot's
toolchain claim is independently confirmed.

Two further checks on REA's identity: the fork's head is exactly the commit
the pilot record pins, and upstream [morluto/rea](https://github.com/morluto/rea)
is **33 commits ahead** of the fork (`60f645d2c7`, still version 7.0.0). The
fork is a stale mirror; nothing in the fork is ahead of upstream.

## The target

A purpose-built 32-bit PE, written for this pilot in C and compiled with
`i686-w64-mingw32-gcc -O2 -mfpmath=387 -mno-sse -mno-sse2`. It mirrors the
*shape* of the accessor pattern our public RT3 evidence describes - a container
pointer, a count, a signed index, a fixed-stride indexed record, a flag byte
selecting between a u16 and a u32 payload, a framed reader/writer pair and an
x87 float-to-int helper - but every constant differs (81-byte stride, frame
tags `0xC0DE`/`0xDEAD`), so nothing about it can be answered by recalling the
original game's findings.

- Agent copy (stripped): `pilot_target.exe`, 45,582 bytes, SHA-256
  `0a073a1de3f7d323b4e8ebdced5f2737c0e0a2d3552dceb494a3f373ccf5ed11`.
- Reference copy (unstripped, never shown to either agent), SHA-256
  `536be55f81fd48d478c3162819fcbdb4e4cfeec325c4bd42b7aa7954a17c42fa`.

The target was imported and analysed into a Ghidra project (54.09 s) and then
annotated the way a long-lived project accumulates: one human rename
(`write_framed_route`), three human comments, one project data type
(`stop_rec_t`, 81 bytes) and one bookmark. **The function under investigation
was deliberately left with Ghidra's default name**, mirroring the state of our
own RT3 project at the investigated address, where no user-authored label
surfaces.

## Method

- One prompt for both arms: investigate the function at `0x004015e0`, describe
  inputs, accessed fields and widths, failure conditions, indexed record
  layout and any related serialization routines, cite instruction addresses,
  separate observations from inferences, and state what could not be
  established. Budget: 24 analysis calls and 12 minutes.
- Two fresh agents, each with its own empty working directory and only its
  assigned workflow. Neither agent saw the sealed reference, the other arm's
  report, any research note, or any earlier finding.
- Arm A: the six existing scripts from `tools/ghidra/` (`Decomp`, `Disasm`,
  `Callers`, `FieldRefs`, `ImmUses`, `ReadConst`), unmodified, on a disposable
  copy of the analysed project, through a runner with the same flags as
  `tools/ghidra/headless.sh` (`-noanalysis -readOnly`, a new JVM per call).
- Arm B: REA 7.0.0 over MCP, one server and one Ghidra provider held open
  across every call, with a private fresh import of the same binary - the
  asymmetry the RT3 pilot also measured.
- The known-answer reference was derived from the source, the unstripped
  disassembly and an independent Ghidra pass, and sealed before either agent
  ran. Both reports were written to disk before it was opened.
- Elapsed time, CPU and peak memory come from a 100 ms sampler over the
  analysis process family (Ghidra JVMs, the REA server), plus per-call
  timestamps from each workflow's own log.

## The comparison

| | Arm A - headless scripts | Arm B - REA, fresh import |
|---|---:|---:|
| Analysis calls | 24 (3 failed: two on a project-lock collision, one on a script-path quirk) | 17 executed, 2 rejected by input validation |
| Wall time across the calls | 491.4 s (last call ended 568 s after the first) | 428.5 s |
| CPU, analysis family, user + system | 356.69 s | 66.78 s |
| Peak summed RSS of the analysis family | 472 MiB | 1,620 MiB |
| Time in the analysis tool itself | 491 s of JVM startup, most of it | 54.08 s, of which 52.76 s was the first import + auto-analysis |
| Median latency of a repeated query | 16.8 s (15.3-19.4 s measured) | 18.4 ms (0.021-0.082 s measured) |
| Extra analysis scripts written | 0 (the six existing scripts were reused verbatim; one thin runner wrapper) | 0 (six helpers re-format REA's own JSON) |
| Tool surface exposed to the agent | ~4.7-5.5 kB of stdout per call, mostly Ghidra's banner | 179,677 B of tool list for the default 287-tool catalog |
| Project knowledge visible | the project's rename and comment, through the decompiler's output | none: the human rename does not resolve in a fresh import |

Coordinator controls on the same machine and target, outside the agents:

| | Fresh import | Existing project | Headless script |
|---|---:|---:|---:|
| Bind the target | 4.16 s | 3.41 s | - |
| First result | 54.19 s | 30.02 s | 15.3-19.4 s per call |
| Repeated query | 0.021-0.082 s | 0.039-0.180 s | 15.3-19.4 s |

Reading the table: the persistent session is the whole difference for repeated
queries - three orders of magnitude on latency, and about five times less CPU,
because one Ghidra JVM is paid for once instead of per call. The cold start is
REA's real cost: the fresh import pays ~54 s of import and auto-analysis
before the first answer, against ~30 s to open a project that was already
analysed. On this machine the headless workflow's per-call JVM startup
(15-19 s) is expensive enough that a single long investigation spends most of
its time starting Ghidra, not analysing.

## Scoring

Against the sealed reference, claim by claim:

| Claim | Arm A | Arm B |
|---|---|---|
| Indexed-record address resolver; argument read at `0x4015e0` | correct | correct |
| `+0x00` base pointer, read at `0x4015f1` | correct | correct |
| `+0x04` count never read by the function | correct | correct |
| `+0x08` signed index, read at `0x4015e4` | correct | correct |
| Negative index returns null (`0x4015f8`/`0x4015fa`) | correct | correct |
| No upper-bound check against the count | correct | correct |
| Stride 81 bytes (`0x51`) | correct, four independent sites | correct, four sites plus two instruction searches |
| Flag byte `+0x28`, u16 at `+0x29`, u32 at `+0x2b` | correct | correct |
| **Branch polarity in the second accessor** (`0x401620`) | **wrong**: reported "negative -> 0, otherwise -> u32"; the code branches to the u32 at `0x401630` when the flag is negative | correct |
| Writer `0x4016a0` with `0xC0DE`/`0xDEAD` framing | correct | correct |
| Reader `0x401770` validating both markers, null on mismatch | correct | correct |
| Allocator `0x401670` and the `FISTP` rounding helper `0x401640` | correct - the helper is a conversion, not an allocator | correct |
| Single call site `0x408464` | correct | correct |
| **A store of a non-negative index** (`0x4083de`) | **missed**, and turned into a blanket claim that nothing in the binary ever sets one | correct |
| Unknowns stated as unknowns | 10 items | 10 items |

Both arms reproduced the failure the RT3 pilot caught there: neither mistook
the x87 conversion helper for an allocator, the trap that cost both RT3
reports a claim.

Two findings are worth keeping beyond this pilot:

1. **The two workflows share a blind spot.** Both arms concluded that nothing
   sets a non-negative index, because the store is a `[esp+0x1c]` write on a
   stack-local descriptor and both workflows' cross-reference tools key on
   register-plus-displacement forms. Two different toolchains, the same
   mistake. A reviewer reading one report would not have caught it from the
   other.
2. **The correctness difference between the workflows is inside the noise.** A
   16.8 s versus 18.4 ms latency difference produced one substantive error in
   the slower arm and none in the faster one on this task; that is a single
   observation, not a ranking. Both reports were otherwise of the same
   quality: address-level, observation-tagged, and honest about their limits.

## The knowledge question the RT3 pilot left open

The pilot could not say whether REA loses the project's human analysis, because
the Ghidra provider refused its comment and bookmark tools. Measured here on an
annotated project:

| | Fresh import | Existing project, via REA |
|---|---|---|
| Human function rename | **lost** - `write_framed_route` does not resolve; REA answers "Unknown Ghidra procedure name or address" | **kept** - the name resolves |
| Human function comments | **lost** | **kept** - the plate comment appears above the decompiled function |
| Project data type (`stop_rec_t`) | **lost** | **not exposed** - the provider does not read the project's type back |
| Bookmark | **lost** | **not exposed** - `list_bookmarks` answers "The selected provider does not declare list_bookmarks" |

So the answer to the question the owner asked is precise: **REA's fresh import
loses every human annotation** - renames, comments, custom types, bookmarks -
and re-derives the code-level analysis from the bytes at the cost of the
import. Its project-backed route keeps the renames and the function comments,
but still cannot show bookmarks or the project's data types. For a project
whose value is in what a human wrote down, the fresh import is a regression,
and the existing project is what REA should be pointed at.

One sharp edge found on the way: REA's project-backed route opens the project
as the account that runs REA, and Ghidra only opens a project for its recorded
owner. Our own `tools/ghidra/headless.sh` works around the same quirk with
`-Duser.name`; REA does not inherit that workaround, and it reports the
refusal precisely, with a remediation that does not modify the project.

## What upstream already answers

The pilot proposed three contributions upstream. Checking them against
upstream `main` before proposing anything:

- *"a compact native Ghidra catalog and compact result projections"* -
  **already implemented**. REA ships `REA_MCP_INPUT_SCHEMA_PROFILE=compact`
  (the only input profile), `REA_MCP_OUTPUT_SCHEMA_PROFILE=off|compact`,
  `REA_MCP_TOOL_CATALOG_PROFILE=full|hot-cold` and `REA_MCP_TOOL_FAMILIES`.
  There is nothing to file here; the setting to use is the point. The default
  catalog this pilot exposed to its agent was 287 tools and 179,677 B - a
  client that advertises only the families it needs, or that refreshes on
  `notifications/tools/list_changed`, pays far less.
- *"first-query startup and auto-analysis timing, distinct from
  `open_binary`"* - still open. `open_binary` returned in 0.5 s and the import
  cost landed on the first analysis call, 52.76 s later. A provider that
  reported the import separately would let a client budget for it.
- *"read-only comments and annotation inventory"* - **partly implemented**:
  function comments do reach the client in the decompiled output, and
  `annotate_native_function` can write them. What is missing is the other
  half: an inventory of what the project already contains (bookmarks, the
  project's own data types), and a tool that reads a comment by itself.

Nothing here is filed upstream: the owner's approval comes first. The two
gaps worth raising, when approved, are the import-timing split and the
annotation inventory; the catalog question is a configuration matter, not a
change.

## Limitations

- The target is synthetic, small, single-threaded and has one caller; it
  cannot stand in for a 2.3 MB commercial executable with thousands of
  functions. The *absolute* numbers move; the ratios between the two workflows
  are what this measures.
- One model, one run per arm, one machine, one task. Nothing here is a
  statistical result.
- Agent tokens were **not measurable** in this harness, which exposes no
  per-step usage. The pilot's OpenCode numbers remain the only token
  measurement on record. The byte counts here (tool list, response sizes) are
  proxies for prompt growth, not token counts.
- The agent client is not the OpenCode 2.4.4 session of the original pilot.
- Both agents are the same model family as this record's author; no reviewer
  separation applies to the scoring, which is why the reference was sealed
  before either report was read.
- The RT3 findings are untouched by this replication: the speed-unit result
  recorded in [train-record-fields-v1.md](evidence/train-record-fields-v1.md)
  still rests on the owner's private artefacts and was not re-verified here.

## Reproduce

1. Unpack Ghidra 12.2 and JDK 25, as in [environment.md](environment.md).
2. Build the pinned REA checkout with its matching Node runtime
   (`npm ci --ignore-scripts`, `npm run build`), set `GHIDRA_INSTALL_DIR` and
   `JAVA_HOME`.
3. Compile the target with the flags above, strip the agent copy, import and
   analyse it into a Ghidra project, and add the annotations.
4. Start `node scripts/rea.mjs mcp` behind a socket adapter, one process for
   the whole arm; give arm A the six scripts from `tools/ghidra/` on a project
   copy.
5. Run the same prompt in two fresh agents with the same budget, save both
   reports, then score against the sealed reference.

The harness, the sealed reference, both raw reports, the call logs and the
sampler's output are outside the repository, in the session's working area.
This session could not back them up to the private Drive - the `rt3drive`
remote is not configured here - so they exist on that machine only. The
reference is derived from the target's own source and disassembly, and the
method above regenerates it.

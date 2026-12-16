# REA and headless Ghidra on RT3 (#267)

2026-12-16 · Recommendation: **keep the existing scripts as the default. Use
REA as an optional companion for long investigations on a read-only project
copy.** The persistent session made follow-up queries cheap. The fresh-import
agent took twice the time, used over five times the reported input and output
tokens, and made a material identification error on the known-answer task.

A second, independent measurement of the same workflow question, on a target that
can be obtained lawfully, is in
[REA and headless Ghidra, measured a second time](rea-pilot-267-replication.md).
It re-runs the comparison with fresh agents on a synthetic target, measures the
annotation loss the first pass could not measure, and checks the proposed upstream
contributions against upstream `main`.

## Setup and method

- RT3Engine revision `9271981ba1495a128ed6bd38c1797f7e66675f5e`. PE32 RT3.exe
  SHA-256 `accb099b0d8ebac8b50c539a5cc91a863bc9ae399ae70da382ff1c22301e38a2`.
- REA 7.0.0 from the owner's fork at
  [051f4f5f2a6f66ebd53a8729994c55b5d3b1f1a2](https://github.com/diegoami/rea/tree/051f4f5f2a6f66ebd53a8729994c55b5d3b1f1a2),
  built from the lockfile with Node 24.22.1. Compiler, runtime bundle and skill
  metadata build took 4m17s in the build runner. Dependency installation was
  outside that time.
- Ubuntu under WSL2. Ghidra 12.2 came from the documented private archive
  (SHA-256 `2c2cd776db3c1f6a097ba418922378ac3649cadd5e844a6f5f088ae628a7be67`).
  Local WSL had Ghidra 12.1.4 and JDK 21. JDK 25.0.5.1+2
  (Ubuntu build `25.0.5.1+2-1-26.04.1-Ubuntu`) was extracted from packages
  into scratch space, with package configuration symlinks resolved there.
  The original installation and archived project stayed outside the analysis
  sessions. The executable digest matched, and both working project copies
  were byte-identical to the restored source after the runs.
- Two fresh serial OpenCode 2.4.4 sessions, each
  `zai-coding-plan/glm-5.3#low`, with 24 analysis calls and 12 minutes
  allowed. The [issue prompt](https://github.com/diegoami/rt3engine/issues/267)
  was shared. Each agent had a separate empty working directory and its
  assigned tools. The saved reports were sealed before the coordinator opened
  the scoring reference. No agent was given research notes, earlier reports,
  or the other arm's results. The headless copy could expose already present
  project analysis. No user-authored label surfaced at the target.
- The headless arm used the existing six Java scripts behind one instrumented
  tool and launched Ghidra with `-noanalysis -readOnly`. The REA arm used a
  private default fresh import with 18 pinned read-only investigation schemas
  and a target opener bound to the local executable. It retained one REA
  process and one Ghidra provider. A local adapter cached the pinned catalog
  for fast OpenCode registration and negotiated upstream MCP 2024-11-05.
  Direct local REA MCP worked. The first OpenCode-to-REA registration failed
  before any target query. An earlier headless adapter discarded multiline
  output. A fresh session replaced each invalid attempt, with no report carryover.
- The temporary adapters, timing sampler and save reader were pilot infrastructure.
  Both scored agents used zero additional analysis scripts. The headless arm
  did require one rerun after simultaneous calls contended for the project lock.

## Known-answer findings

Scored against [Train destinations](evidence/rail-v1.md#train-destinations),
and checked cited instructions against the executable where a claim differed.

| Claim and reference | Headless | REA fresh import |
|---|---|---|
| Container pointer in ECX, 32-bit array pointer and signed index at `+0x00` and `+0x08` (`0x4b2bd0`, `0x4b2bd7`) | Correct. Calling-convention label stronger than the register evidence. | Correct. Flagged the decompiler's default signature. |
| Negative index returns null at `0x4b2bd5`/ `0x4b2bdf`; no local upper bound check | Correct. Overstated how widely callers enforce the invariant. | Correct. Distinguished caller-side checking. |
| 32-bit count at `+0x04` outside the accessor, indexed stride 51 at `0x4b2bd9` | Correct. | Correct. |
| Flag `+0x28` bit 7 and payloads `+0x29` u16, `+0x2b` u32 (`0x4a83c8`, `0x4a8402`, `0x4a83fa`) | Widths and branch correct. Tentatively identified station stops. Track waypoint and station-to-track resolution missing. | Widths and branch correct. Inferred a sound or trigger table and a sound/resource ID. The accepted meanings are station and track slots. |
| Reader `0x4b2700` → `0x4a84b0`; writer `0x4a7030`; 51-byte entries framed by `0x5dc1/0x5dc2`; 469/473-byte train records | Omitted. Flagged serialization as unresolved. | Omitted. Flagged serialization as unresolved. |

Both reports used the `0x4b298e` region to support an allocation
interpretation. The calls to `0x5a10d0` there take floating-point values
and perform numeric conversion, as shown by `FISTP` at `0x5a10df`; this
citation fails as independent allocator evidence. The accessor's stride
remains directly established. Detailed loading-field and tail guesses in
both reports fall outside the checked reference.

## Performance and retained analysis

| Scored run | Headless | REA fresh import |
|---|---:|---:|
| Agent wall time | 85.95 s | 169.04 s |
| Local runner CPU, user + system | 66.67 s | 162.60 s |
| Peak sampled analysis process-family RSS | 669 MiB | 1,511 MiB |
| Analysis calls, including errors and opener | 8 | 19 |
| Prompt input, uncached + cache read | 26,498 + 72,960 | 55,043 + 511,488 |
| Reported output | 2,507 | 2,356 |
| Reported reasoning, shown separately | 1,303 | 2,223 |
| Prompt + reported output | 101,965 | 568,887 |
| Tool catalog JSON | 887 B | 29,703 B |
| Additional scripts written by the agent | 0 | 0 |

Token totals sum OpenCode's per-step usage, including cached prompts and the
observed tool rerun. They cover transmitted tool schemas in aggregate. The
number of schema-only tokens and usage on any unreported provider retry were
unavailable. The reasoning counter may overlap output. CPU is GNU time for
the local runner tree. Peak memory is the maximum 100 ms sample of summed
RSS for the analysis subprocess family. It can miss short spikes and double
count shared pages. Runner-wide concurrent family peak was unavailable.

The REA server took 6.18 s to boot in the scored run, then 6.28 s for target
binding and 81.32 s for the first query with Ghidra import and analysis. The
17 warm calls took 1.68 s total, median 0.015 s. Eight separate headless tool
calls took 33.75 s total, median 4.33 s, including the lock error. REA's first
analysis dossier and later instruction search each returned over 100 KB of
MCP response JSON. The lightweight headless output and compact catalog help
explain the large prompt difference, alongside the additional calls.

A non-agent control queried references to `0x4b2bd0`, then `0x4b0310`, then
`0x4b2bd0` again. The scripts took 3.99/3.69/3.63 s with a new JVM per call.
REA fresh mode took 6.76 s to bind and 82.00 s for the first query including
import. REA existing-project mode took 7.26 s to bind and 7.11 s for the
first query. Both modes answered the two warm queries in 5–8 ms. The two
REA databases returned identical normalized results for the 19 and 3
reference rows at the two probes, respectively, and for the target's 14
caller rows, procedure information, nine instructions and pseudocode.
The project-backed route opens a read-only internal copy
using `REA_GHIDRA_PROJECT_PATH` and checks the imported program identity.
No fresh-import knowledge loss was demonstrated at these probes.
The Ghidra provider refused the comment and inline-comment tools, so this
control leaves annotation access unmeasured. Richly annotated projects,
manual types, and other executables need their own checks. The differing
agent conclusions cannot be attributed to missing project knowledge.

## #140 follow-up

REA on the archived-project copy resolved the original speed display and
retrieved instructions along the path from train field `+0xcc`. Independent
PE disassembly and the shipped language table establish that the current
speed is displayed in **mph**, after integer conversion and with no unit
scale in this display path. The path and fixture replay are recorded in
[Train-record fields](evidence/train-record-fields-v1.md#current-speed-display-units).
The two independent scenario-start control saves had zero train records.
The moving-history and newly placed fixtures checked the stored values,
with no controlled same-train motion or stop sequence in that pair. The
remaining #140 questions stay open.

## Reproduce and contribution candidates

Restore the Ghidra archive and project from [private artifacts](artifacts.md).
Verify the hashes above. Use a disposable project copy with
`GHIDRA_PROJECT_COPY` and `GHIDRA_HOME` for the
[headless scripts](../tools/ghidra/headless.sh). Build the pinned REA checkout
with its matching Node runtime using `npm ci --ignore-scripts` and
`npm run build`. Set `GHIDRA_INSTALL_DIR` and `JAVA_HOME`, and launch
`node scripts/rea.mjs mcp`. Use a fresh process for each mode and omit all
project and checkpoint settings for fresh import. For the project control
set `REA_GHIDRA_PROJECT_PATH` to a separate `.gpr` copy with its matching
`.rep`, and `REA_GHIDRA_PROGRAM_NAME=RT3.exe`. Run the same prompt and call
limits in empty agent directories. Record server startup, target binding,
the first backend query, and warm queries individually.

The owner's private artifact store holds the harness, sealed reports,
timings and selected tool evidence. The 62 files, including the SHA-256
manifest, matched the local record on readback.

Potential REA contributions:

- Offer a compact native Ghidra catalog and compact result projections. Return
  retained evidence references by default for large dossiers and instruction
  searches, with explicit paging and a way to avoid redundant result envelopes.
- Expose first-query startup and auto-analysis timing distinctly from
  `open_binary`, and test catalog startup against OpenCode 2.4.4 on WSL.
  The observed registration failure is a client/integration finding.
- Expose provider-scoped read-only comments and annotation inventory so
  teams can judge how much project knowledge an investigation can see.

The sample is one task, one model, one run per valid arm and one workstation.
Warm-query timings include both a distinct address and a repeated address.
The baseline measures complete workflows, including different tool
granularity and the fresh import. The local project-backed control measures
tool latency and agreement, without an additional agent productivity trial.

## Completion

- Recorded the executable digest and the exact tool versions; the installation
  and the Ghidra project stayed untouched. Evidence: *Setup and method* above,
  and the second pass independently confirms the Ghidra 12.2 archive by hash
  (`2c2cd776...`).
- Ran the two fresh sessions with the existing scripts and with persistent REA,
  and saved both reports before the scoring reference was opened. Evidence:
  *Known-answer findings* above, and the sealed reference in the second pass.
- Scored the accessor, the destination layout and the related serialization
  against the accepted findings. Evidence: *Known-answer findings*.
- Recorded wall time, CPU, sampled memory, tokens and call counts, with the
  setup cost separated and the measurement limits named. Evidence:
  *Performance and retained analysis*.
- Investigated a remaining speed question and cross-checked it against the
  original data and independent disassembly. Evidence: *#140 follow-up* and
  [train-record-fields-v1.md](evidence/train-record-fields-v1.md#current-speed-display-units).
- Recorded the recommendation and the upstream ideas on
  [#267](https://github.com/diegoami/rt3engine/issues/267#issuecomment-7757565526).

The pilot did not perform a controlled train-stop capture; #140 stays open for
its remaining field and movement questions. The second pass
([rea-pilot-267-replication.md](rea-pilot-267-replication.md)) repeats the
workflow comparison independently and adds the annotation-loss measurement.

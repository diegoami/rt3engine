# Does model choice change the value of REA for RT3?

Proposed follow-up to [#267](https://github.com/diegoami/rt3engine/issues/267).
The [RT3 pilot](rea-pilot-267.md) compared GLM-5.3 Low on the existing
headless project with REA on a fresh import. The [replication](rea-pilot-267-replication.md)
used a different target. Keep the current recommendation of headless scripts
for short questions and optional REA for longer sessions while testing this one.

Can Sol with REA recover the same supported facts as a heavier model with
the scripts, at lower cost? First measure what switching tools changes for
one model. Then decide whether a second pair would change the decision.

## Coordinator prompt

> Read AGENTS.md, CLAUDE.md, PRINCIPLES.md, docs/environment.md and the
> artifact rules. Run the first pair below on the RT3 research machine in
> independent sessions. Check model availability and quota first. Keep
> the scoring key and prior reports out of investigator context. Preserve
> both reports before scoring. Report the comparison, limitations and
> whether the second pair is worth running. Leave the game, shared Ghidra
> project, production dependencies and accepted findings unchanged.

## Comparison

| Pair | Model and effort | First workflow | Second workflow |
| --- | --- | --- | --- |
| Initial | Sol high, or Sonnet if unavailable | Headless scripts | Persistent REA MCP |
| Optional | Opus or Astra | Persistent REA MCP | Headless scripts |

Pick one exact model version and one supported effort setting per pair.
Record them. If quota runs out between sessions, resume with the same
configuration. Switching models midway invalidates that comparison.
Run the optional pair if missing facts or disputed interpretations could
change tool choice, or to test the cross-model cost question directly.
An independent review alone cannot answer that question.

1. Record the executable digest, project revision, REA version, Ghidra
   and JDK versions, host resources and client. Use separate read-only
   copies of the same analyzed project. Verify that REA opened the intended
   program and record which annotations each workflow exposes. If project
   mode is unavailable, report the limitation before comparing fresh imports.
2. Run sequentially. Start a fresh agent with only the assigned tool access,
   required safety instructions and the investigator prompt. Allow 24 tool
   calls and 12 minutes per session as in #267. Use the same token cap if
   supported. Record any accidental access to earlier answers. Keep a
   contaminated run separate.
3. Save each report privately. If a second pair is planned, keep all scoring
   private until its reports are sealed too. Do not send game files to
   external services or commit original bytes, private paths or raw dumps.

## Investigator prompt

> Investigate RT3.exe at 0x004b2bd0 using only the assigned workflow.
> What does the function do? Identify its inputs, accessed fields and
> widths, failure conditions, indexed record layout and any related
> serialization routines you can establish. Cite instruction addresses
> for each claim. Separate observations, inferences and unknowns. Do not
> consult previous reports, project research documents or other agents.

## Scoring and decision

Before running, the coordinator privately lists the accepted claims and
supporting locations from [rail-v1](evidence/rail-v1.md). Grade each claim
as supported, unsupported, contradicted or omitted. Record justified
uncertainty separately. Check novel claims independently. If a reviewer
is needed, hide the workflow labels and report review costs separately.

For each run record startup, first answer and total wall time, repeated
query latency, CPU time, sampled peak process-family RSS, calls, retries,
helper scripts and total agent tokens including tool schemas. Separate
cached input, uncached input and output where available. Use actual billed
cost when available. Mark estimates and missing measurements explicitly.

Compare supported coverage and false claims first. Prefer lower cost or
elapsed time only for comparable answers. Report each pair separately.
Without the second pair, leave the cross-model question open. A single
question gives evidence for this task only. Before changing the general
recommendation, repeat on a different accepted RT3 question with reversed
workflow order. Any new #140 interpretation still needs independent save
evidence under the project's capture rules.

#!/usr/bin/env python3
"""Controlled case checks for the seven reported 1.05/1.06 differences (#448).

Research inventory for #447 and #435. Reads the three installed roots and the
committed #446/#447 evidence, completes the static and data-pack checks the
available authorized inputs support, and records the exact local procedures and
open acceptance criteria for every case that needs original execution or a
missing private fixture. No gameplay, parser, profile or launcher change is
made; no original bytes, saves or captures enter the report.

    python3 tools/version-cases.py \
        --root vanilla-105="$RT3_HOME_105" \
        --root community-106="$RT3_HOME_106" \
        --root community-106-full="$RT3_HOME_106_FULL" \
        --out docs/evidence/version-cases-v1.json

A missing root, unrecognized executable digest or invalid case report is an
explicit incomplete result (exit 1), never a pass. `--check` compares a
generated report byte for byte.
"""
import argparse
import importlib.util
import json
import os
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = HERE.parent
SCHEMA = "version-cases/v1"
TOOL = "tools/version-cases.py"
BASELINE_REVISION = "076f56a52339a8432fe09bbcb7994ff5340d20ba"

spec = importlib.util.spec_from_file_location("version_register", HERE / "version-register.py")
vr = importlib.util.module_from_spec(spec)
spec.loader.exec_module(vr)


def load_register():
    path = REPO / "docs/evidence/version-differences-v1.json"
    if not path.is_file():
        raise vr.Incomplete("missing committed version-differences-v1.json (#447)")
    with open(path, encoding="utf-8") as f:
        return json.load(f)


def load_profile_baseline():
    path = REPO / "docs/evidence/profile-baseline-105-v1.json"
    if not path.is_file():
        return None
    with open(path, encoding="utf-8") as f:
        return json.load(f)


COMMON_PROCEDURE = [
    "Work only on isolated disposable copies under review-tmp/ or a temporary directory; RT3_HOME and the three profile roots stay read-only.",
    "Record the executable SHA-256, PE header fields, profile root components, map/save SHA-256 and scenario/date at each run.",
    "Before any original-game or emulator boot take the capture lock per docs/environment.md and keep original saves/captures private outside Git.",
    "Run the same input, seed, settings and controls on vanilla 1.05 and community 1.06; publish only small derived summaries and commands under docs/evidence/.",
]

EXPECTED_IDS = (
    "F0c-industry-timing",
    "F0c-empty-trains",
    "F0c-save-map-framing",
    "F0c-locomotive-effects",
    "F0c-hidden-recipes",
    "F0c-track-removal",
    "F0c-scenario-extensions",
)


def check(cid, method, result, source="static bytes/data"):
    if not result or not method:
        raise vr.Incomplete(f"case check {cid} has no result or method")
    return {"id": cid, "method": method, "result": result, "source": source, "status": "completed"}


def open_check(cid, needs, procedure, pass_criteria, status="open"):
    return {
        "id": cid, "needs": needs, "procedure": procedure,
        "pass_criteria": pass_criteria, "status": status,
    }


def order_change_count(old, new):
    old_sorted = sorted(old)
    new_sorted = sorted(new)
    changed = sum(1 for i, name in enumerate(old_sorted) if i < len(new_sorted) and name != new_sorted[i])
    return changed, old_sorted[:5], new_sorted[:5]


def build_report(roots):
    register = load_register()
    identities = {label: vr.profile_root_identity(label, roots[label]) for label in vr.PROFILE_ORDER}
    data, summaries = vr.data_report(identities)
    facts = vr.static_facts(identities)
    exec_report = vr.executable_report(identities)
    baseline = load_profile_baseline()
    if baseline is None:
        raise vr.Incomplete("profile-baseline-105-v1.json is needed for the unsupported-format refusal check (#451)")
    refusals = [
        {"version": r["version"], "command": r["command"], "exit": r["exit"]}
        for r in baseline.get("refused_versions", [])
    ]
    expected_refusals = {(9801, "save inspect"), (9801, "sim inspect"),
                         (9901, "save inspect"), (9901, "sim inspect")}
    got_refusals = {(r["version"], r["command"]): r["exit"] for r in
                    baseline.get("refused_versions", [])}
    if any(got_refusals.get(key) != 1 for key in expected_refusals):
        raise vr.Incomplete("profile-baseline-105-v1.json does not record the 9801/9901 parser refusals")
    save = facts["save_writer"]
    timing = facts["industry_timing"]
    dispatch = facts["empty_dispatch"]
    loco = facts["locomotive_effects"]
    hidden = facts["hidden_recipes"]
    track = facts["track_removal"]
    scenario = facts["scenario_extensions"]
    cty = data["families"]["cargo_types"]
    bca = data["families"]["building_behavior_bca"]
    engine = data["families"]["engine_types"]
    maps = data["families"]["maps"]
    lang = data["families"]["language"]
    hidden_summary = bca["hidden_rule_summary"]
    hidden_rules = summaries["community-106-full"]["hidden_rules"]
    hidden_all_demand_only = all(h["output"] == "{Demand Only}" for h in hidden_rules)
    hidden_wanted_loads = sorted({i["loads"] for h in hidden_rules for i in h["inputs"]})
    hidden_wanted_cargoes = sorted({i["cargo"] for h in hidden_rules for i in h["inputs"]})
    headers_equal = identities["vanilla-105"]["pe"] == identities["community-106"]["pe"]

    # Static order comparison for the locomotive catalogue (metadata names only).
    lco_old = list(summaries["vanilla-105"]["lco"])
    lco_full = list(summaries["community-106-full"]["lco"])
    order_changed, old_first, new_first = order_change_count(lco_old, lco_full)
    reg_by_id = {e["id"]: e for e in register["entries"]}

    def require_entry(eid):
        if eid not in reg_by_id:
            raise vr.Incomplete(f"case links missing register entry {eid}")
        return eid

    cases = []

    cases.append({
        "id": EXPECTED_IDS[0],
        "title": "Industry timing and eligible rival purchases",
        "issues": ["#448", "#443", "#444", "#447"],
        "register_entry": require_entry("industry-timing-rival-purchase"),
        "status": "static_only_open_execution",
        "claim_level": "research inventory; both builds read statically, no original execution",
        "inputs": "GOG 1.05 and community 1.06 RT3.exe plus unchanged typed/map data",
        "checks_completed": [
            check("timing_gate",
                  "compare 0x4019e0 month branch and cooldown immediate in both images",
                  f"vanilla month branch displacement 0x{timing['vanilla_month_branch_disp']:02x}; cooldown {timing['vanilla_cooldown_clock_units']} clock units; community displacement 0x{timing['community_month_branch_disp']:02x}; cooldown {timing['community_cooldown_clock_units']}"),
            check("alternate_purchase_paths",
                  "list relative call sites to 0x4014b0 in both images",
                  f"vanilla callers {timing['vanilla_callers_of_purchase']}; community callers {timing['community_callers_of_purchase']}; 0x4014b0 not in the changed-function list"),
            check("data_scope",
                  "compare typed data and map manifests",
                  f"minimal 1.06 cargo/building/map data equal to 1.05 ({cty['minimal_105_106_equal']}, {bca['minimal_105_106_equal']}, {maps['minimal_105_106_equal']}); timing change is executable-only"),
        ],
        "published_claim": "Community release notes say the AI may now purchase industry at any time; prior evidence recorded a November/December gate.",
        "controls": [
            "same rival-enabled scenario and seed", "same rival cash, stations and map position",
            "same recent-purchase/cooldown state", "same industry availability and government/territory rights",
            "record month and calendar date from the save, not from the host date",
            "distinguish industry purchase from second-track construction and ordinary station/train orders",
        ],
        "missing_fixtures": [
            "original 1.05 rival-enabled save before November and one in November/December, with an eligible rival and no recent purchase",
            "existing owner fixtures RT3_TRACK_SAVE/control saves are not present on this machine for this check",
        ],
        "acceptance_open": [
            open_check(
                "rival-industry-outside-november",
                "original 1.05 and 1.06 execution on a matched eligible-rival save pair",
                [
                    "Create or clone two 1.05 saves with the same rival-enabled scenario, seed, cash, two stations and industry state; save A before November, save B in November/December; record both SHA-256 hashes and the month field.",
                    "Verify rival eligibility and cooldown state in both saves (cash above $300,000, two stations, no purchase within the cooldown field at +0xd29 / clock at +0x15).",
                    "Run 1.05 from save A and save B separately; record whether the rival purchases industry (industry ownership/company cash/ledger), not only whether the AI turn ran.",
                    "Run 1.06 from the same two input saves; record purchase month/selection/cash; compare against 1.05.",
                    "If a difference appears, hold cooldown and candidate set constant and attribute it to the removed gate only after alternative purchase paths are excluded.",
                ],
                "1.05: no rival industry purchase in the matched pre-November month when ineligible by the month gate, and a purchase in the matched November/December case when otherwise eligible. 1.06: record whether a purchase occurs in the matched pre-November case. Any other difference is failure/unresolved; record selected industry and month.",
            )
        ],
        "links": ["docs/evidence/version-differences-v1.md#industry-timing-rival-purchase",
                  "docs/evidence/rivals-v1.md", "docs/evidence/rivals-building-v1.md",
                  "docs/evidence/industry-ownership-v1.md"],
    })

    cases.append({
        "id": EXPECTED_IDS[1],
        "title": "Empty trains and cargo waiting",
        "issues": ["#448", "#443", "#447"],
        "register_entry": require_entry("empty-train-dispatch"),
        "status": "static_only_open_execution",
        "claim_level": "research inventory; changed range and flag store read statically, no original run",
        "inputs": "both RT3.exe images and the 1.05 cargo/route evidence; no rival save present",
        "checks_completed": [
            check("order_branch_changes",
                  "compare 0x408380 changed ranges and flag-store patterns between images",
                  f"ranges {dispatch['ranges']}; vanilla zero-store matches {dispatch['vanilla_zero_order_flag_store']}; community conditional +0x22 stores {dispatch['community_set_order_flag_stores']}"),
            check("threshold_control_unchanged_at_1_05",
                  "compare 0x47f910 $1,500 threshold site and constant reference",
                  f"threshold constant reference at 0x47fa54 identical={facts['controls']['cargo_selection']['threshold_const_ref_same']}; selection tail differs={facts['controls']['cargo_selection']['selection_branch_differs']}"),
            check("data_scope",
                  "compare minimal 1.06 typed data to 1.05",
                  f"cargo and map data equal={cty['minimal_105_106_equal']}/{maps['minimal_105_106_equal']}"),
        ],
        "published_claim": "Community release notes say AI trains run empty less often; change notes say some AI trains wait for cargo.",
        "controls": [
            "same rival company and player company state", "same stations, route choices and available station cargo",
            "hold the ordinary $1,500 cargo selection threshold fixed in both builds",
            "same train consist/hire date and same random seed if available",
            "separate empty dispatch from route selection, cargo loading and ordinary AI purchase path",
        ],
        "missing_fixtures": [
            "original 1.05 rival train/save with a route that can dispatch empty and a matched case where cargo is available",
        ],
        "acceptance_open": [
            open_check(
                "empty-dispatch-controlled",
                "original 1.05 and 1.06 runs with fixed route, cargo and train state",
                [
                    "Prepare a matched pair of original saves with one rival train at a station, one route with no cargo at the station and one with a load above the $1,500 threshold; record train/route fields and cash.",
                    "Run 1.05 for the next dispatch decision and record whether the train departs empty, waits, or takes the other route; keep the ordinary cargo threshold constant.",
                    "Run 1.06 from identical input states and record the same fields.",
                    "Repeat with the route/cargo swapped so route selection is not confused with empty dispatch; exclude any difference explained by the $1,500 threshold control.",
                ],
                "1.05 baseline records its actual empty-dispatch/route choice. 1.06 passes this case only if the controlled outcome is recorded and any departure from 1.05 is tied to the changed wait flag rather than to cargo threshold or route selection; otherwise mark unresolved.",
            )
        ],
        "links": ["docs/evidence/version-differences-v1.md#empty-train-dispatch",
                  "docs/evidence/rivals-v1.md", "docs/evidence/train-cargo-v1.md"],
    })

    refusals_text = ", ".join(f"{r['command']} v{r['version']} exit {r['exit']}" for r in refusals) or "no profile baseline on this machine"
    cases.append({
        "id": EXPECTED_IDS[2],
        "title": "Save and map framing: 9701, 9801, 9901 and fixed-name condition",
        "issues": ["#448", "#8", "#62", "#447"],
        "register_entry": require_entry("save-map-version-markers"),
        "status": "partially_completed_open_fixture",
        "claim_level": "static both-image + existing parser refusal run; fixed-name save fixture open",
        "inputs": "both executables, 43 shipped maps, committed #449 map comparison and #451 parser refusal run",
        "checks_completed": [
            check("save_writer_words",
                  "read save writer immediate and fixed-name call in both images",
                  f"vanilla calls fixed-name helper={save['vanilla_calls_fixed_name']}, writes {save['vanilla_words']} (9701/9801); community calls helper={save['community_calls_fixed_name']}, writes {save['community_word']} (9901)"),
            check("fixed_name_trigger_static",
                  "count fixed-name comparison pushes in vanilla helper 0x442a40 and verify 1.06 repurposes that address",
                  f"vanilla helper compares {save['fixed_name_scan_vanilla_pushes']} fixed names; same bytes={save['fixed_name_scan_same_bytes']}; 0x442a40 in changed functions={save['patched_functions_include_0x442a40']}"),
            check("map_corpus",
                  "read all shipped map format words and compare metadata across the three roots",
                  f"{maps['total']} maps, versions {maps['versions']}; 9801 count {maps['version_9801_count']}, 9901 count {maps['version_9901_count']}; same shape={maps['all_three_roots_same_shape']}; full-byte source={maps['full_byte_equality_source']}"),
            check("unsupported_formats_refused",
                  "read the existing #451 profile-baseline run of rt3ctl save inspect / sim inspect on synthetic 9801 and 9901 files",
                  f"refused versions from profile baseline: {refusals_text}; neither a 1.05 nor 1.06 header makes a file accepted", "docs/evidence/profile-baseline-105-v1.json (#451)"),
            check("no_executable_version_inference",
                  "compare executable identity and map headers",
                  f"PE headers equal across both builds={headers_equal} (entry/image base/size/link stamp); only SHA-256 distinguishes the images; map version word 9701 does not identify the executable build"),
        ],
        "published_claim": "The community patch's release notes/changelog state new file versions; the patch's change notes describe the 9801/9901 markers. A header or version word is not an executable identity.",
        "controls": [
            "same scenario/date/company state for both saves",
            "one save whose active trains match a fixed name (9801 path) and one with no match (9701 path)",
            "same save filename/conditions if fixed-name behavior depends on the save path",
            "test 9801 and 9901 maps and saves as unsupported inputs without relaxing the parser",
        ],
        "missing_fixtures": [
            "original 1.05 save written through the fixed-name condition (9801 path) and its unmatched 9701 control",
            "1.05/1.06 save produced by the original game with the new components; no save fixture is on this machine",
        ],
        "acceptance_open": [
            open_check(
                "fixed-name-save-word-and-load",
                "original 1.05 execution plus a private save fixture; optional 1.06 load",
                [
                    "On an isolated 1.05 copy, prepare the condition that makes the 0x442a40 scan return true; read the eight fixed names privately from the 1.05 image (addresses in the register static facts) and do not commit their text.",
                    "Save the same game state twice: once with an active train matching one fixed name and once with no match; record both first 4 bytes and SHA-256.",
                    "Expected open check: unmatched save writes 9701, matched save writes 9801. Reopen both in 1.05 and record any load difference.",
                    "In community 1.06, write the same state and record first 4 bytes (expect 9901); attempt to reopen a copied 9701, 9801 and 9901 save and record acceptance/refusal.",
                    "Keep the Rust parser refusing unsupported 9801/9901 until a verified profile format contract exists (#451/#454).",
                ],
                "The matched 1.05 save records 9801 and the unmatched control records 9701; 1.06 writes 9901. Load/no-load outcomes are recorded per build; parser refusal of 9801/9901 remains the required behavior for this baseline. Any promotion of an unsupported format to pass fails the case.",
            ),
            open_check(
                "map-framing-without-header-inference",
                "no private map needed for refusal; optional 1.06-generated map if one exists",
                ["Do not modify shipped maps or relax the parser. If an original 1.06-generated 9801/9901 map becomes available, record its header, version word and refusal on 1.05 and in the Rust reader."],
                "The 43 shipped maps remain the 9701/legacy baseline; unsupported 9801/9901 maps stay rejected and never imply the executable version.",
            ),
        ],
        "links": ["docs/evidence/version-differences-v1.md#save-map-version-markers",
                  "docs/evidence/gmc-save-v1.md", "docs/evidence/gmp-format-v1.md",
                  "docs/evidence/profile-baseline-105-v1.md"],
    })

    cases.append({
        "id": EXPECTED_IDS[3],
        "title": "Locomotive effects, lookup order and actual 1.05 records",
        "issues": ["#448", "#440", "#442", "#447"],
        "register_entry": require_entry("locomotive-effect-limit-and-lookup"),
        "status": "static_only_open_execution",
        "claim_level": "static both-image + typed data corpus; no 1.06 full run or >100-slot fixture",
        "inputs": "both executables, all three EngineTypes sets, minimal/full component manifests",
        "checks_completed": [
            check("effect_limit",
                  "decode immediate compare at 0x4623f5 in both images",
                  f"vanilla limit {loco['vanilla_limit']} ({loco['vanilla_limit_compare_width']}); community limit {loco['community_limit']} ({loco['community_limit_compare_width']})"),
            check("effect_helper_repurposed",
                  "compare 0x442a40 in both images",
                  f"vanilla helper is {loco['vanilla_helper_at_442a40']}; community helper at 0x442a40 has ranges {loco['community_helper_at_442a40_ranges']} and bounds {loco['community_effect_range_bounds']}"),
            check("actual_1_05_records_and_components",
                  "parse .lco/.car from all roots",
                  f"1.05 and minimal 1.06 have the same {engine['lco_files']['vanilla-105']} .lco and {engine['car_files']['vanilla-105']} .car records (equal={engine['lco_minimal_105_106_equal']}/{engine['car_minimal_105_106_equal']}); full has {engine['lco_files']['community-106-full']} .lco/{engine['car_files']['community-106-full']} .car, removed {len(engine['full_lco_removed'])} .lco / {len(engine['full_car_removed'])} .car, added {len(engine['full_lco_added'])} .lco / {len(engine['full_car_added'])} .car"),
            check("lookup_order_static",
                  "compare filename-sorted .lco names between 1.05 and full",
                  f"case-sensitive filename order positions differing: {order_changed}; 1.05 first entries {old_first}; full first entries {new_first}"),
            check("hidden_recipes_in_1_05",
                  "count offset-40 value-2 rules in the 1.05 .bca corpus",
                  f"1.05 hidden rules {bca['rule_flags']['vanilla-105']['rules_with_offset_40_value_2']}; minimal 1.06 {bca['rule_flags']['community-106']['rules_with_offset_40_value_2']}; full {bca['rule_flags']['community-106-full']['rules_with_offset_40_value_2']}"),
        ],
        "published_claim": "Community release notes/source notes: eventable locomotive list expanded from 100 to 129; special Coast-to-Coast ordering removed; installing/uninstalling locomotive components can disrupt existing saves and list order.",
        "controls": [
            "same map, year and on-sale restrictions; distinguish executable effect-slot handling from component-installed .lco records",
            "compare minimum core 1.06 (identical data to 1.05) before full component install",
            "same save before and after installing/uninstalling a locomotive component in a disposable root",
            "keep hidden production flags in the separate recipe case",
        ],
        "missing_fixtures": [
            "a save with more than 100 locomotive-effect slots or a synthetic full-catalogue fixture",
            "original full-component run and a 1.05 save reused after component install",
        ],
        "acceptance_open": [
            open_check(
                "loco-effect-limit-and-order",
                "original 1.05 vs 1.06 execution with >100 effect entries and a 1.05 save before/after component install",
                [
                    "Read the actual 1.05 .lco/.car records and record the on-sale set and lookup order (filenames, display names and internal ids) before comparing.",
                    "On a disposable 106-full/custom fixture with more than 100 and up to 129 locomotive effect entries, record which entries survive and whether the Zephyr-like tail loses availability/cost effects; compare to the 1.05 100-entry limit.",
                    "Attempt to load a 1.05 save before and after installing/replacing the full component pack; record changed engine types, missing/extra rows and whether the game continues.",
                    "Publish only counts/identifiers/derived summary, not original component bytes or private saves.",
                ],
                "The 1.05 baseline keeps its 66 records and 100-slot rule; any 1.06 full-build effect beyond slot 100 is observed only on a disposable fixture. The case passes only when the 1.06 limit behavior and the save-disruption behavior are each recorded against the matching controls; otherwise the unresumed part stays open.",
            )
        ],
        "links": ["docs/evidence/version-differences-v1.md#locomotive-effect-limit-and-lookup",
                  "docs/evidence/locomotives-on-sale-v1.md", "docs/evidence/typed-formats-v1.md",
                  "docs/evidence/train-movement-v1.md"],
    })

    cases.append({
        "id": EXPECTED_IDS[4],
        "title": "Hidden production flags and recipes in actual 1.05/1.06 data",
        "issues": ["#448", "#440", "#393", "#447"],
        "register_entry": require_entry("hidden-production-recipes"),
        "status": "static_only_open_execution",
        "claim_level": "static both-image + all .bca records; UI/production meaning unrun",
        "inputs": "67 vanilla/minimal .bca and 77 full .bca records, plus both executables",
        "checks_completed": [
            check("hidden_flag_corpus",
                  "parse every .bca rule offset +0x24/+0x28 across roots",
                  f"vanilla {bca['rule_flags']['vanilla-105']['rules_with_offset_40_value_2']} offset-40=2 of {bca['rules']['vanilla-105']} rules; minimal 1.06 {bca['rule_flags']['community-106']['rules_with_offset_40_value_2']} of {bca['rules']['community-106']}; full {bca['rule_flags']['community-106-full']['rules_with_offset_40_value_2']} of {bca['rules']['community-106-full']}"),
            check("hidden_rule_shape",
                  "summarize every offset-40=2 rule",
                  f"{hidden_summary['count']} hidden rules in {len(hidden_summary['files'])} files; outputs {hidden_summary['outputs']}; input names {hidden_summary['input_names']}; all demand-only={hidden_all_demand_only}; wanted loads={hidden_wanted_loads}; wanted cargoes={hidden_wanted_cargoes}; present in vanilla/minimal={hidden_summary['present_in_105_or_minimal_106']}"),
            check("building_data_delta",
                  "compare .bca manifests 1.05->full",
                  f"changed files {len(bca['full_changed_files'])}, added files {len(bca['full_added_files'])}, changed files with new rules {len(bca['changed_files_with_new_rules'])}; 1.05/minimal equal={bca['minimal_105_106_equal']}"),
            check("predicate_change",
                  "compare 0x412560/0x40fb70 rule semantics bytes",
                  f"vanilla reads 32-bit flags 24/28={hidden['vanilla_predicate_reads_32bit_flags_24_28']}; community byte checks 24/25={hidden['community_predicate_uses_bytes_24_25']}; active-record test of offset 28={hidden['community_active_function_tests_offset_28']}"),
        ],
        "published_claim": "Community release notes: hidden production chains by setting offset 40 in a production record to 2; several existing buildings modified for new cargoes and new buildings added.",
        "controls": [
            "same building type, year, inputs and stock for compared runs",
            "compare vanilla 1.05 data/executable vs full 1.06 data/executable; minimal 1.06 keeps identical vanilla data",
            "test a synthetic copy of a .bca with offset 40 changed between 0 and 2 only in a disposable workspace",
            "separate menu/display visibility from demand and monthly production; hidden flag is not a 1.05 rule",
        ],
        "missing_fixtures": [
            "original 1.05 and 1.06 gameplay run with UI/menu observation for a building carrying offset-40=2",
            "existing save with one of the changed buildings under production (not present on this machine)",
        ],
        "acceptance_open": [
            open_check(
                "hidden-recipe-behaviour",
                "original 1.05 vs 1.06 execution and UI/menu observation, plus a synthetic offset-40=2 copy",
                [
                    "Pick a changed full-only building record with offset-40=2 (list in artifact, e.g. a mill demanding machinery) and one matched vanilla building without the flag; record file hashes and rule records.",
                    "In 1.05 start a game with the vanilla data and record menu/status visibility, monthly demand and output for that building over two months at fixed inputs/prices/year.",
                    "In 1.06 full (and minimal 1.06 control) record the same fields; then run a synthetic disposable .bca copy differing only at offset 40 (0 vs 2) to bracket the flag's effect.",
                    "Distinguish hidden from normal production: record whether the rule appears in UI, contributes demand, produces, or changes upgrade eligibility.",
                ],
                "The 1.05 baseline has 99 rules and zero offset-40=2 flags. The full 1.06 observation records the concrete visibility/demand/output effect of 2; if the effect cannot be observed or the run cannot isolate the flag, the case remains open rather than passed.",
            )
        ],
        "links": ["docs/evidence/version-differences-v1.md#hidden-production-recipes",
                  "docs/evidence/industry-recipes-v1.md", "docs/evidence/freight-movement-v1.md",
                  "docs/evidence/industry-ownership-v1.md"],
    })

    cases.append({
        "id": EXPECTED_IDS[5],
        "title": "Track removal: cleanup and resulting connectivity",
        "issues": ["#448", "#142", "#353", "#442", "#447"],
        "register_entry": require_entry("track-removal-crash-fixes"),
        "status": "static_only_open_execution",
        "claim_level": "static both-image changed-function/ranges; no disposable track fixture run",
        "inputs": "both executables, unchanged maps, changed track/route/train ranges; private track saves unavailable",
        "checks_completed": [
            check("track_functions_changed",
                  "compare selected track/route/train functions against the #446 diff",
                  f"{len(track['changed_functions'])} of 12 selected functions changed: {track['changed_functions']}"),
            check("guard_differences",
                  "compare 0x48e140, 0x494fcb, 0x4ae95b, 0x4b25eb",
                  f"vanilla 0x48e140 begins with test={track['vanilla_48e140_begins_with_test']}, reads field 0x206={track['vanilla_48e140_reads_field_206']}; community begins with test={track['community_48e140_begins_with_test']}; community adds helper call at 0x494fcb={track['community_494fb0_adds_helper_call']}; train stop text differs={track['train_stop_text_branch_differs']}; resolve clash differs={track['resolve_clash_differs']}"),
            check("maps_unchanged",
                  "compare map corpus across roots",
                  f"43 maps identical shape={maps['all_three_roots_same_shape']}; versions {maps['versions']}"),
        ],
        "published_claim": "Community release notes/changelog say several crashes when bulldozing or destroying track were fixed; some crashes remain in 1.05.",
        "controls": [
            "same map, save, rail geometry and coordinates for removal in both builds",
            "disposable copy of a save with a junction, bridge/tunnel and station; include at least one train nearby and one away",
            "record removal result, crash/survival, remaining pieces/components, station connectivity, train stops/cargo and ledger cost/loss",
            "do not reuse the installed RT3_HOME; keep original saves and raw captures private",
        ],
        "missing_fixtures": [
            "private populated track save (RT3_TRACK_SAVE/b1.gms or owner save) and a disposable copy with a junction/bridge/tunnel/station; none on this machine",
            "original 1.05 and 1.06 execution capability for the same fixture",
        ],
        "acceptance_open": [
            open_check(
                "track-removal-connectivity",
                "original 1.05/1.06 run on disposable copies of one populated save",
                [
                    "Copy a populated track save to review-tmp/, record SHA-256 and inspect the track graph/station links/consist with rt3ctl.",
                    "In 1.05 and 1.06 separately, remove the same piece, then the same stretch/whole line, using identical coordinates; include a bridge/tunnel/ramp and a station-adjacent piece.",
                    "After each removal record surviving track graph components/connectivity, station links, train stops, retained/lost cargo, ledger cost/loss and whether the program crashes or continues.",
                    "Repeat with a train whose route is cut and with a track-limit map; compare with the Rust take-down check on the same fixture.",
                ],
                "Both builds record the same fields for the same removal. The case distinguishes crash-only guards from a changed cleanup/connectivity result. Without the private save/original run, all cleanup/connectivity criteria stay open.",
            )
        ],
        "links": ["docs/evidence/version-differences-v1.md#track-removal-crash-fixes",
                  "docs/evidence/taking-down-v1.md", "docs/evidence/rail-v1.md",
                  "docs/evidence/track-structures-v1.md"],
    })

    cases.append({
        "id": EXPECTED_IDS[6],
        "title": "Scenario extensions: player metadata, report pages and newspaper overrides",
        "issues": ["#448", "#445", "#447"],
        "register_entry": require_entry("scenario-extensions-news-status-player"),
        "status": "static_only_open_execution",
        "claim_level": "static both-image ranges + unchanged map corpus; no authored scenario run",
        "inputs": "both executables, 43 unchanged shipped maps, 67/77 building and language manifests; no scenario extension fixture",
        "checks_completed": [
            check("map_corpus_scope",
                  "compare all shipped maps and versions",
                  f"{maps['total']} maps, versions {maps['versions']}; 9801/9901 maps={maps['version_9801_count']}/{maps['version_9901_count']}; all roots same shape={maps['all_three_roots_same_shape']}"),
            check("extension_functions",
                  "compare player/news/report/dialog/rules functions against #446 diff",
                  f"changed functions {scenario['changed_functions']} with ranges {scenario['ranges']}; cited 0x4e51f0 in changed range={scenario['report_cited_address_in_changed_range']}"),
            check("language_and_data_scope",
                  "compare language/typed data manifests",
                  f"minimal 1.06 language/cargo/building data equals 1.05 ({lang['minimal_105_106_equal']}, {cty['minimal_105_106_equal']}, {bca['minimal_105_106_equal']}); full adds {len(lang['full_added_ids'])} language ids and component data only"),
        ],
        "published_claim": "Community release notes/changelog claim newspaper tertiary headline/name/price/date overrides via choice fields, up to six status pages, editable/persisted player names, portraits and descriptions, scenario-accessible version, extended effect operators/variables/temporary durations, economy/weather controls and lightning magnitude.",
        "controls": [
            "author one scenario event fixture per extension and run the same fixture on 1.05 and 1.06 with fixed date/state",
            "separate event execution (conditions/effects/variables/ledger/objective) from presentation (news, report pages, dialogs, player metadata)",
            "record displayed text fields, saved fields and any state side effect separately",
            "keep the 9701 shipped-map corpus as the 1.05 baseline; never treat a 1.06-only override as a 1.05 regression",
        ],
        "missing_fixtures": [
            "authored disposable scenario/event fixture for newspaper overrides, six status pages and player metadata; not present",
            "original 1.05/1.06 scenario execution",
        ],
        "acceptance_open": [
            open_check(
                "player-metadata-extension",
                "original 1.05 and 1.06 scenario start/save/load with authored player metadata",
                [
                    "In a disposable scenario edit a pre-existing player name, portrait and description; save/start the scenario in 1.05 and record initial-select and in-game values.",
                    "Repeat in 1.06; record whether all metadata survive start, ledger display and save/reload, and whether any simulation field changes.",
                ],
                "Field-by-field record of name/portrait/description at start, in-game and save reload on both builds; no passing claim until both builds are observed. Any difference is labelled presentation/metadata unless it touches company/player rules.",
            ),
            open_check(
                "report-and-newspaper-overrides",
                "original 1.05/1.06 run with authored newspaper/status events",
                [
                    "Author an event of display Newspaper with choice fields for tertiary headline/name/price/date and a status event for pages 2-6; run on 1.05 and 1.06 with fixed date.",
                    "Record each displayed field and the queued newspaper/status history after the event; verify events after a choice still execute in order.",
                    "Separate whether fields are ignored (1.05 baseline), overridden only in display, or persisted in the save; record ledger/objective side effects separately from text.",
                ],
                "Both builds record the newspaper fields, number of status pages and event-execution state. 1.05 baseline is the control; extension pass requires the 1.06 fields and event execution both recorded, otherwise open.",
            ),
            open_check(
                "extended-effects-weather-economy",
                "original 1.05/1.06 run with authored event effects and controlled weather/economy state",
                [
                    "Author disposable events using variables/operators, temporary durations and economy/weather values claimed for 1.06; keep map/date/seed fixed.",
                    "Run 1.05 and 1.06, record condition evaluation, effect value/timing/decay, ledger and state; compare to the existing scenario-effects-v1 rules.",
                    "Do not infer event rules from 1.06-only effect support; keep unsupported effects named.",
                ],
                "Each effect is recorded separately on both builds; unsupported or unrun effects remain open, never counted as pass.",
            ),
        ],
        "links": ["docs/evidence/version-differences-v1.md#scenario-extensions-news-status-player",
                  "docs/evidence/scenario-events-v1.md", "docs/evidence/scenario-effects-v1.md",
                  "docs/evidence/scenario-rules-v1.md"],
    })

    report = {
        "schema": SCHEMA,
        "producer": TOOL,
        "baseline": {
            "repository_revision": BASELINE_REVISION,
            "version_policy": "GOG 1.05 is the fidelity target; no 1.06-only feature is a 1.05 regression",
            "executable_identity": {
                "vanilla-105": identities["vanilla-105"]["sha256"],
                "community-106": identities["community-106"]["sha256"],
                "community-106-full": identities["community-106-full"]["sha256"],
            },
            "profiles": {
                label: {
                    "sha256": identities[label]["sha256"],
                    "version_resource": identities[label]["version_resource"],
                    "markers": summaries[label]["markers"],
                } for label in vr.PROFILE_ORDER
            },
        },
        "common_procedure": COMMON_PROCEDURE,
        "case_count": len(cases),
        "cases": cases,
        "summary": {
            "cases": len(cases),
            "completed_checks": sum(len(c["checks_completed"]) for c in cases),
            "open_acceptance": sum(len(c["acceptance_open"]) for c in cases),
            "cases_with_open_acceptance": sum(1 for c in cases if c["acceptance_open"]),
            "behavioural_delta_confirmed": False,
            "original_execution_available": False,
            "private_fixtures_available": False,
            "parser_refusal_check_source": "docs/evidence/profile-baseline-105-v1.json" if refusals else "not on this machine",
        },
        "links": ["docs/evidence/version-differences-v1.md", "docs/evidence/profile-baseline-105-v1.md"],
    }
    errors = validate_cases(report, register)
    if errors:
        raise vr.Incomplete("generated case report failed validation: " + "; ".join(errors))
    return report


def validate_cases(report, register):
    errors = []
    if report.get("schema") != SCHEMA:
        errors.append(f"schema is not {SCHEMA}")
    if not report.get("producer"):
        errors.append("missing producer")
    profiles = report.get("baseline", {}).get("profiles", {})
    for required in vr.PROFILE_ORDER:
        p = profiles.get(required)
        if not p or not p.get("sha256"):
            errors.append(f"missing profile {required}")
        elif vr.KNOWN_BUILDS.get(p["sha256"]) != ("community-106" if required == "community-106-full" else required):
            errors.append(f"profile {required}: unrecognized or mislabeled digest")
    entries = {e.get("id") for e in register.get("entries", [])} if register else set()
    cases = report.get("cases", [])
    if len(cases) != len(EXPECTED_IDS):
        errors.append(f"expected {len(EXPECTED_IDS)} cases, found {len(cases)}")
    if report.get("case_count") != len(cases):
        errors.append("case_count does not match cases")
    seen = set()
    for c in cases:
        cid = c.get("id")
        if cid not in EXPECTED_IDS:
            errors.append(f"unknown case id {cid!r}")
        if cid in seen:
            errors.append(f"duplicate case id {cid}")
        seen.add(cid)
        for field in ("title", "status", "claim_level", "inputs", "published_claim",
                      "register_entry", "controls", "missing_fixtures", "links"):
            if not c.get(field):
                errors.append(f"{cid}: missing {field}")
        if not c.get("checks_completed"):
            errors.append(f"{cid}: no completed check")
        if not c.get("acceptance_open"):
            errors.append(f"{cid}: no open acceptance criteria")
        if c.get("register_entry") not in entries:
            errors.append(f"{cid}: register_entry not in version-differences-v1.json")
        for item in c.get("checks_completed", []):
            if item.get("status") != "completed":
                errors.append(f"{cid}: completed check has status {item.get('status')!r}")
            for field in ("id", "method", "result", "source"):
                if not item.get(field):
                    errors.append(f"{cid}: check missing {field}")
        runs = c.get("both_build_runs") or []
        run_profiles = {r.get("profile") for r in runs if isinstance(r, dict) and r.get("evidence")}
        for item in c.get("acceptance_open", []):
            if not item.get("procedure") or not item.get("pass_criteria") or not item.get("needs"):
                errors.append(f"{cid}: open criterion missing procedure/criteria/needs")
            if item.get("status") not in ("open", "passed"):
                errors.append(f"{cid}: invalid open status {item.get('status')!r}")
            if item.get("status") == "passed":
                if not {"vanilla-105", "community-106"} <= run_profiles:
                    errors.append(f"{cid}: open criterion marked passed without both-build runs")
        text = " ".join([c.get("published_claim", ""), c.get("claim_level", "")] +
                        [i.get("result", "") for i in c.get("checks_completed", [])])
        if vr.has_any(text, ("verified in play", "proven same behaviour", "proven same behavior",
                             "identical behaviour verified", "identical behavior verified")):
            if not {"vanilla-105", "community-106"} <= run_profiles:
                errors.append(f"{cid}: run-level equivalence wording without both-build runs")
    if set(EXPECTED_IDS) != seen:
        errors.append("case set is not the seven expected cases")
    if report.get("summary", {}).get("behavioural_delta_confirmed"):
        errors.append("report claims a behavioural delta without controlled runs")
    summary = report.get("summary", {})
    if summary.get("cases") != len(cases):
        errors.append("summary case count mismatch")
    if summary.get("completed_checks") != sum(len(c.get("checks_completed", [])) for c in cases):
        errors.append("summary completed_checks mismatch")
    if summary.get("open_acceptance") != sum(len(c.get("acceptance_open", [])) for c in cases):
        errors.append("summary open_acceptance mismatch")
    if not report.get("common_procedure"):
        errors.append("missing common procedure")
    return errors


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("--root", action="append", metavar="LABEL=PATH",
                    help="installation root (defaults: RT3_HOME_105, RT3_HOME_106, RT3_HOME_106_FULL)")
    ap.add_argument("--out", help="write the case report JSON here")
    ap.add_argument("--check", metavar="FILE", help="compare regenerated report with this file")
    args = ap.parse_args(argv)
    env = os.environ
    roots = {}
    if args.root:
        for item in args.root:
            if "=" not in item:
                ap.error(f"--root needs LABEL=PATH, got {item}")
            label, path = item.split("=", 1)
            if label in roots:
                ap.error(f"duplicate --root label {label}")
            roots[label] = path
    else:
        roots = {k: env.get(v) for k, v in (
            ("vanilla-105", "RT3_HOME_105"),
            ("community-106", "RT3_HOME_106"),
            ("community-106-full", "RT3_HOME_106_FULL"),
        ) if env.get(v)}
    missing = [p for p in vr.PROFILE_ORDER if p not in roots]
    if missing:
        print("version cases are incomplete: missing installation root(s): " + ", ".join(missing),
              file=sys.stderr)
        return 1
    unknown = sorted(set(roots) - set(vr.PROFILE_ORDER))
    if unknown:
        print("version cases are incomplete: unsupported profile id(s): " + ", ".join(unknown),
              file=sys.stderr)
        return 1
    try:
        report = build_report(roots)
    except (vr.Incomplete, OSError, KeyError, ValueError) as exc:
        print(f"version cases are incomplete: {exc}", file=sys.stderr)
        return 1
    text = json.dumps(report, indent=1, sort_keys=True, ensure_ascii=False) + "\n"
    if args.check:
        held = Path(args.check)
        if not held.is_file():
            print(f"version cases check: missing {args.check}", file=sys.stderr)
            return 1
        if held.read_text(encoding="utf-8") != text:
            print(f"version cases drift: {args.check} differs; run make evidence-regen", file=sys.stderr)
            return 1
    else:
        if args.out:
            Path(args.out).write_text(text, encoding="utf-8")
        else:
            sys.stdout.write(text)
    s = report["summary"]
    print(f"cases={s['cases']} completed_checks={s['completed_checks']} "
          f"open_acceptance={s['open_acceptance']} status=measured", file=sys.stderr)
    return 0


if __name__ == "__main__":
    sys.exit(main())

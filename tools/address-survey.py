#!/usr/bin/env python3
"""Address survey: how the addresses cited by this repository's evidence line
up with an external function catalogue.

Research tooling only (#435, #446). It measures navigation value — whether an
address our evidence names is an entry of the catalogue — and nothing about
code or behaviour. The catalogue's names are the reference's own
reconstruction; they are recorded as leads and are never authoritative here.

    python3 tools/address-survey.py --out survey.json \
        --revision 076f56a5 --reference ~/projects/OpenRT3 \
        --reference-revision 2c8e817eb387c53b06eb85f1c861c19238fc8385

Without --reference the survey still records the manifest and the addresses
and says the correspondence was not measured: a missing reference is an
incomplete result, never a pass.

Extraction rules, fixed here so the measurement can be repeated:
  1. Evidence files: the unique link targets that end in `.md` and hold no
     slash in docs/evidence/README.md at --revision, less names matching
     `windows|ui-|^m10|^rt3play`.
  2. Addresses: every whole `0x` token of 6 to 8 hexadecimal digits in those
     files at the same revision, read as numbers, deduplicated, kept from
     0x401000 inclusive to 0x517c00 exclusive (the executable's game code
     and library bands).
  3. Catalogue: the rows of the reference's docs/progress.md of the form
     `| 0x404ce0 | AI_PlanFirstRoute | src/game/AI.cpp |`.
  4. A citation is aligned when its address is a multiple of 16. Aligned and
     unaligned citations are counted apart: an entry point is aligned, a
     reference inside a function usually is not.

Two further measurements, each to a file of its own (the Ghidra input is
this repository's own work on a private copy of the executable, so neither
belongs to the artifact `tools/evidence.sh` reproduces):

  --function-list ours.txt [--catalogue-functions FILE] --function-entries-out
      Every function start of a Functions.java run on our image against the
      reference's own list of function entries (docs/functions_all.txt). A
      shared layout is evidence of one linked build, never of equal bytes.
  --patched functions.json --patched-out   (with --function-list)
      Which functions an executable diff found changed (tools/exe-diff.py,
      `--functions-out`) hold addresses our evidence cites. A cited address
      is taken to lie in the function whose extent (start to last address)
      holds it, and `differs_itself` says whether a changed range holds it.
"""
import argparse
import bisect
import json
import os
import re
import subprocess
import sys

SCHEMA = "address-survey/v1"
TOOL = "tools/address-survey.py"
INDEX = "docs/evidence/README.md"
LOW, HIGH = 0x401000, 0x517C00
LINK = re.compile(r"\]\(([^)#\s]+\.md)(?:#[^)\s]*)?\)")
EXCLUDE = re.compile(r"windows|ui-|^m10|^rt3play")
ADDRESS = re.compile(r"(?<![0-9A-Za-z_])0x([0-9A-Fa-f]{6,8})(?![0-9A-Za-z_])")
ROW = re.compile(r"^\|\s*(0x[0-9a-f]{6})\s*\|\s*(\w+)\s*\|\s*([^|]+?)\s*\|\s*$")


def git_show(repo, revision, path):
    try:
        return subprocess.run(["git", "-C", repo, "show", f"{revision}:{path}"],
                              capture_output=True, check=True).stdout.decode("utf-8")
    except (subprocess.CalledProcessError, FileNotFoundError):
        return None


def git_head(repo):
    try:
        return subprocess.run(["git", "-C", repo, "rev-parse", "HEAD"],
                              capture_output=True, check=True).stdout.decode().strip()
    except (subprocess.CalledProcessError, FileNotFoundError):
        return None


def evidence_files(repo, revision):
    index = git_show(repo, revision, INDEX)
    if index is None:
        raise SystemExit(f"cannot read {INDEX} at {revision}")
    names = sorted({m for m in LINK.findall(index) if "/" not in m and not EXCLUDE.search(m)})
    texts = {}
    for name in names:
        text = git_show(repo, revision, f"docs/evidence/{name}")
        if text is not None:
            texts[name] = text
    return names, texts


def cited_addresses(texts):
    found = {}
    for name, text in texts.items():
        for m in ADDRESS.finditer(text):
            value = int(m.group(1), 16)
            if LOW <= value < HIGH:
                found.setdefault(value, set()).add(name)
    return found


def catalogue(path):
    rows = {}
    with open(path, encoding="utf-8") as f:
        for line in f:
            m = ROW.match(line)
            if m:
                rows.setdefault(int(m.group(1), 16), {"name": m.group(2), "subsystem": m.group(3)})
    return rows


OUR_FUNCTION = re.compile(r"FN: ([0-9a-fA-F]{8}) \S+ body (\d+) to ([0-9a-fA-F]{8})")
CATALOGUE_ENTRY = re.compile(r"^([0-9a-fA-F]{8})\s+\S+")


def band(va):
    if va < 0x520000:
        return "0x40-0x51 (game code)"
    if va < 0x540000:
        return "0x52-0x53"
    if va < 0x5C8000:
        return "0x54-0x5c7 (libraries)"
    return "beyond .text"


def load_extents(path):
    """Functions.java output as `{function start: last address}`."""
    ours = {}
    with open(path, encoding="utf-8") as f:
        for line in f:
            m = OUR_FUNCTION.search(line)
            if m:
                ours[int(m.group(1), 16)] = int(m.group(3), 16)
    return ours


def function_entries(ours_path, catalogue_path):
    """Our image's function starts against the reference's list of entries."""
    ours = load_extents(ours_path)
    theirs = set()
    with open(catalogue_path, encoding="utf-8") as f:
        for line in f:
            m = CATALOGUE_ENTRY.match(line)
            if m:
                theirs.add(int(m.group(1), 16))
    starts = sorted(ours)
    extra, inside = [], 0
    for va in sorted(theirs - ours.keys()):
        extra.append(f"{va:#x}")
        i = bisect.bisect_right(starts, va) - 1
        if i >= 0 and va <= ours[starts[i]]:
            inside += 1
    by_band = {}
    for va in sorted(theirs):
        row = by_band.setdefault(band(va), {"catalogue": 0, "function_starts_of_ours": 0})
        row["catalogue"] += 1
        row["function_starts_of_ours"] += va in ours
    return {
        "schema": "function-entries/v1",
        "producer": TOOL,
        "ours": {"function_starts": len(ours), "not_in_catalogue": len(ours.keys() - theirs)},
        "catalogue": {"entries": len(theirs)},
        "common": len(ours.keys() & theirs),
        "catalogue_entries_not_function_starts_of_ours": extra,
        "of_which_inside_another_function_of_ours": inside,
        "by_band": by_band,
    }


def cited_in_patched(cited, number, catalogue, patched, extents):
    """The cited addresses that lie in functions another build changed.
    `cited` maps an address to the files naming it; `patched` is the
    `--functions-out` report of tools/exe-diff.py; `extents` maps each function
    start of our image to its last address (Functions.java)."""
    changed = {function["entry"]: function["ranges"] for function in patched["patched_functions"]}
    starts = sorted(extents)
    rows, total, differing = [], 0, 0
    for va in sorted(cited):
        i = bisect.bisect_right(starts, va) - 1
        entry = f"{starts[i]:#x}" if i >= 0 and va <= extents[starts[i]] else None
        if entry not in changed:
            continue
        total += 1
        itself = any(int(a, 16) <= va <= int(b, 16) for a, b in changed[entry])
        rows.append({"va": f"{va:#x}", "function": entry, "differs_itself": itself,
                     "cited_in": sorted(number[n] for n in cited[va]), "catalogue": catalogue.get(va)})
        differing += itself
    return {
        "schema": "cited-in-patched/v1",
        "producer": TOOL,
        "base": patched.get("base", {}).get("label"),
        "other_sha256": patched.get("other_sha256"),
        "patched_function_count": patched.get("patched_function_count"),
        "cited_total": len(cited),
        "cited_in_changed_functions": total,
        "of_which_in_a_changed_range": differing,
        "addresses": rows,
    }


def survey(repo, revision, reference, reference_revision, extra=None):
    names, texts = evidence_files(repo, revision)
    cited = cited_addresses(texts)
    addresses = sorted(cited)
    aligned = [a for a in addresses if a % 16 == 0]
    number = {name: i for i, name in enumerate(names)}       # a citation names its file by number
    cited_in = {a: sorted(number[n] for n in cited[a]) for a in addresses}
    report = {
        "schema": SCHEMA,
        "producer": TOOL,
        "evidence": {
            "repository_revision": revision,
            "index": INDEX,
            "linked_markdown_files": len(names),
            "files": names,                  # a citation's `cited_in` holds indexes into this list
            "unreadable_files": sorted(set(names) - set(texts)),
        },
        "rules": {
            "files": "unique .md link targets without a slash in the index, "
                     "excluding names matching windows|ui-|^m10|^rt3play",
            "addresses": "whole 0x tokens of 6-8 hexadecimal digits, deduplicated numerically, "
                         f"[{LOW:#x}, {HIGH:#x})",
            "catalogue": "rows `| 0x###### | name | source |` of the reference's docs/progress.md",
            "aligned": "address is a multiple of 16",
        },
        "cited": {
            "total": len(addresses),
            "aligned": len(aligned),
            "unaligned": len(addresses) - len(aligned),
        },
        "reference": {"path": None, "checked_out_revision": reference_revision,
                      "matches_requested": None, "catalogue_rows": None},
        "correspondence": None,
    }
    if reference is None:
        report["status"] = "incomplete: no external reference given; correspondence not measured"
        report["address_columns"] = ["va", "aligned", "cited_in"]
        report["addresses"] = [[f"{a:#x}", a % 16 == 0, cited_in[a]] for a in addresses]
        return report, None

    cat_path = os.path.join(reference, "docs", "progress.md")
    head = git_head(reference)
    rows = catalogue(cat_path) if os.path.isfile(cat_path) else None
    report["reference"] = {
        "path": "docs/progress.md of the external reference",
        "checked_out_revision": head,
        "requested_revision": reference_revision,
        "matches_requested": (head == reference_revision) if head and reference_revision else None,
        "catalogue_rows": len(rows) if rows else None,
    }
    if rows is None:
        report["status"] = "incomplete: the reference holds no catalogue; correspondence not measured"
        return report, None

    matched = [a for a in addresses if a in rows]
    per_subsystem = {}
    for a in matched:
        key = rows[a]["subsystem"]
        per_subsystem[key] = per_subsystem.get(key, 0) + 1
    blocks = {}
    for a in addresses:
        key = f"{a >> 16:#x}xxxx"
        blocks[key] = blocks.get(key, 0) + 1
    report["correspondence"] = {
        "matched": len(matched),
        "matched_aligned": sum(1 for a in matched if a % 16 == 0),
        "aligned_total": len(aligned),
        "aligned_unmatched": [f"{a:#x}" for a in aligned if a not in rows],
        "unaligned_matched": sum(1 for a in matched if a % 16 != 0),
        "by_subsystem": dict(sorted(per_subsystem.items())),
        "cited_by_64k_block": dict(sorted(blocks.items())),
    }
    report["address_columns"] = ["va", "aligned", "cited_in", "catalogue name", "catalogue source"]
    report["addresses"] = [[
        f"{a:#x}", a % 16 == 0, cited_in[a],
        rows[a]["name"] if a in rows else None, rows[a]["subsystem"] if a in rows else None,
    ] for a in addresses]
    report["status"] = "measured" if report["reference"]["matches_requested"] else \
        "measured on a reference revision other than the requested one"
    if extra and extra.get("function_list"):
        report["function_entries"] = function_entries(
            extra["function_list"], extra.get("catalogue_functions") or os.path.join(reference, "docs", "functions_all.txt"))
    if extra and extra.get("patched"):
        with open(extra["patched"], encoding="utf-8") as f:
                report["cited_in_patched"] = cited_in_patched(cited, number, rows, json.load(f),
                                                           load_extents(extra["function_list"]))
    return report, rows


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("--repo", default=".", help="this repository (default: the working directory)")
    ap.add_argument("--revision", default="HEAD", help="the revision whose evidence is surveyed")
    ap.add_argument("--reference", help="the external reference checkout (read-only)")
    ap.add_argument("--reference-revision", help="the revision the reference is expected to hold")
    ap.add_argument("--out", help="write the JSON report here (default: standard output)")
    ap.add_argument("--function-list", metavar="OURS",
                    help="Functions.java output for our image: measure function entries (needs --reference)")
    ap.add_argument("--catalogue-functions", metavar="FILE",
                    help="the reference's list of function entries (default: its docs/functions_all.txt)")
    ap.add_argument("--function-entries-out", metavar="FILE",
                    help="write the function-entry measurement here (default: into the report)")
    ap.add_argument("--patched", metavar="FUNCTIONS_JSON",
                    help="tools/exe-diff.py --functions-out report: join it with the citations")
    ap.add_argument("--patched-out", metavar="FILE",
                    help="write that join here (default: into the report)")
    args = ap.parse_args(argv)
    for path in (args.function_list, args.patched, args.catalogue_functions):
        if path and not os.path.isfile(path):
            ap.error(f"no such file: {os.path.basename(path)}")
    if (args.function_list or args.patched) and not args.reference:
        ap.error("--function-list and --patched need the reference's catalogue: give --reference")
    if args.patched and not (args.function_list and args.patched_out):
        ap.error("--patched needs --function-list (the functions' extents) and --patched-out")
    if args.patched_out and not args.patched:
        ap.error("--patched-out needs --patched")
    if args.function_entries_out and not args.function_list:
        ap.error("--function-entries-out needs --function-list")

    extra = {"function_list": args.function_list, "catalogue_functions": args.catalogue_functions,
             "patched": args.patched}
    report, _ = survey(args.repo, args.revision, args.reference, args.reference_revision, extra)
    if args.function_entries_out and "function_entries" in report:
        json.dump(report.pop("function_entries"), open(args.function_entries_out, "w", encoding="utf-8"),
                  indent=1, sort_keys=True, ensure_ascii=False)
    if args.patched_out and "cited_in_patched" in report:
        json.dump(report.pop("cited_in_patched"), open(args.patched_out, "w", encoding="utf-8"),
                  indent=1, sort_keys=True, ensure_ascii=False)
    text = json.dumps(report, indent=1, sort_keys=True, ensure_ascii=False) + "\n"
    if args.out:
        with open(args.out, "w", encoding="utf-8") as f:
            f.write(text)
    else:
        sys.stdout.write(text)
    c = report["correspondence"]
    print(f"files={report['evidence']['linked_markdown_files']} cited={report['cited']['total']} "
          f"aligned={report['cited']['aligned']} "
          + (f"matched={c['matched']} (aligned {c['matched_aligned']}/{c['aligned_total']}) "
             if c else "") + f"status={report['status']}", file=sys.stderr)
    return 0 if c and report["reference"]["matches_requested"] else 1


if __name__ == "__main__":
    sys.exit(main())

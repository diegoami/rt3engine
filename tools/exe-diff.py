#!/usr/bin/env python3
"""Executable diff: where two builds of one PE image differ, as addresses.

Compares a base executable with another byte by byte and reports the ranges
that differ, mapped to virtual addresses. Derived metadata only: no bytes of
either image enter the report.

    python3 tools/exe-diff.py --base RT3-105.exe --other RT3-106c.exe \
        --label vanilla-1.05 --label community-1.06 --out patch.json

Each range is `[first address, last address]`, grouped by the section that
holds it. A byte no section holds (one past the end of the shorter file) is
`unmapped` and has no address. The result is `complete` only when both files
were read whole and hold the same section table: a different layout makes
addresses incomparable and is reported, not patched over.

Which functions hold the `.text` ranges is Ghidra's to say, in two steps:

    python3 tools/exe-diff.py ... --boundaries review-tmp/patch
    # on a project of the base image, tools/ghidra/Contains.java on
    #   review-tmp/patch.starts.txt and review-tmp/patch.ends.txt
    python3 tools/exe-diff.py ... --contains review-tmp/patch.starts.fn \
        review-tmp/patch.ends.fn --functions-out functions.json

A `.text` range is held by the function of its first address, else of its
last; held by neither, it is listed apart: padding, a code cave, or code the
analysis did not split. The tool does not say what a change does. It says
where: an address to read.
"""
import argparse
import hashlib
import json
import os
import re
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import peutil

SCHEMA = "exe-diff/v1"
FUNCTIONS_SCHEMA = "exe-diff-functions/v1"
TOOL = "tools/exe-diff.py"
CONTAINED = re.compile(r"^\s*(?:INFO\s+\w+\.java>\s*)?((?:0x)?[0-9a-fA-F]{6,8})\s+(\S+)")
HEX = re.compile(r"^(?:0x)?[0-9a-fA-F]{6,8}$")


def diff_ranges(a, b, gap):
    """Byte offsets that differ, as `[start, end]`, merged when closer than
    `gap`. A byte past the end of the shorter file counts as differing."""
    ranges = []
    for i in range(max(len(a), len(b))):
        x = a[i] if i < len(a) else None
        y = b[i] if i < len(b) else None
        if x == y:
            continue
        if ranges and i - ranges[-1][1] <= gap:
            ranges[-1][1] = i
        else:
            ranges.append([i, i])
    return ranges


def locate(secs, off, image_base):
    """`(section name, virtual address)` of file offset `off`. The bytes
    before the first section are `header`; a byte no section holds is
    `unmapped` and has no address."""
    for s in secs:
        if s["raw_offset"] <= off < s["raw_offset"] + s["raw_bytes"]:
            return s["name"], image_base + s["virtual_address"] + (off - s["raw_offset"])
    if off < min(s["raw_offset"] for s in secs):
        return "header", image_base + off
    return "unmapped", None


def hexed(a):
    return None if a is None else f"{a:#x}"


def load_contains(path):
    """Contains.java's answer as `{address: entry or None}`."""
    out = {}
    with open(path, encoding="utf-8") as f:
        for line in f:
            m = CONTAINED.match(line)
            if m and HEX.match(m.group(2)):
                token = m.group(2)
                out[int(m.group(1), 16)] = None if token.upper() == "NONE" else int(token, 16)
    return out


def diff(base, other, labels, gap):
    """The ranges where `other` differs from `base`, by section."""
    ha, hb = peutil.header(base), peutil.header(other)
    if ha is None or hb is None:
        raise SystemExit("both inputs must be PE images")
    sa, sb = peutil.sections(base), peutil.sections(other)
    image_base = ha["image_base"]
    differing = sum(1 for x, y in zip(base, other) if x != y) + abs(len(base) - len(other))
    ranges = []
    for s, e in diff_ranges(base, other, gap):
        name, va = locate(sa, s, image_base)
        ranges.append((name, va, locate(sa, e, image_base)[1]))
    return sized({
        "schema": SCHEMA,
        "producer": TOOL,
        "gap": gap,
        "base": {"label": labels[0], "sha256": hashlib.sha256(base).hexdigest(), "bytes": len(base), "pe": ha},
        "other": {"label": labels[1], "sha256": hashlib.sha256(other).hexdigest(), "bytes": len(other), "pe": hb},
        "header_equal": ha == hb and sa == sb,
        "section_table_equal": sa == sb,
        "differing_bytes": differing,
        "ranges": {name: [[hexed(s), hexed(e)] for s, e in held] for name, held in grouped(ranges).items()},
        "complete": len(base) == len(other) and sa == sb,
    })


def grouped(ranges):
    """`[(section, first address, last address)]` in file order, by section."""
    out = {}
    for name, va, va_end in ranges:
        out.setdefault(name, []).append((va, va_end))
    return out


def sized(report):
    """Adds `by_section`: the ranges each section holds and the bytes they span."""
    report["by_section"] = {
        name: {"ranges": len(rows), "span_bytes": sum(e - s + 1 for s, e in rows if s is not None and e is not None)}
        for name, rows in grouped_rows(report).items()
    }
    return report


def grouped_rows(report):
    """The report's ranges as integers by section (`None` where there is no address)."""
    return {name: [(int(s, 16) if s else None, int(e, 16) if e else None) for s, e in rows]
            for name, rows in report["ranges"].items()}


def boundaries(report, prefix):
    """The first and last address of every `.text` range, for Contains.java."""
    text = report["ranges"].get(".text", [])
    Path(prefix + ".starts.txt").write_text("".join(va + "\n" for va, _ in text), encoding="utf-8")
    Path(prefix + ".ends.txt").write_text("".join(va_end + "\n" for _, va_end in text), encoding="utf-8")
    return len(text)


def functions(report, starts, ends):
    """Which functions hold the report's `.text` ranges, from Ghidra's answers."""
    patched, unheld = {}, []
    for va, va_end in report["ranges"].get(".text", []):
        first, last = int(va, 16), int(va_end, 16)
        entry = next((m[a] for m, a in ((starts, first), (ends, last)) if a in m and m[a] is not None), None)
        if entry is None:
            unheld.append([va, va_end])
        else:
            patched.setdefault(hexed(entry), []).append([va, va_end])
    return {
        "schema": FUNCTIONS_SCHEMA,
        "producer": TOOL,
        "base": report["base"],
        "other_sha256": report["other"]["sha256"],
        "gap": report["gap"],
        "text_ranges": len(report["ranges"].get(".text", [])),
        "patched_function_count": len(patched),
        "patched_functions": [{"entry": k, "ranges": v} for k, v in sorted(patched.items(), key=lambda kv: int(kv[0], 16))],
        "text_ranges_without_function": unheld,
    }


def write(path, report):
    text = json.dumps(report, indent=1, sort_keys=True) + "\n"
    if path:
        Path(path).write_text(text, encoding="utf-8")
    else:
        sys.stdout.write(text)


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("--base", required=True, help="the executable the addresses are read in")
    ap.add_argument("--other", required=True, help="the executable compared with it")
    ap.add_argument("--label", action="append", required=True, help="a name per input, in order (twice)")
    ap.add_argument("--gap", type=int, default=12, help="merge ranges closer than this (default 12)")
    ap.add_argument("--out", help="write the JSON report here (default: standard output)")
    ap.add_argument("--boundaries", metavar="PREFIX",
                    help="also write the `.text` boundaries to PREFIX.starts.txt and PREFIX.ends.txt")
    ap.add_argument("--contains", nargs=2, metavar=("STARTS", "ENDS"),
                    help="Contains.java output for the `.text` boundaries")
    ap.add_argument("--functions-out", metavar="FILE", help="write the function attribution here")
    args = ap.parse_args(argv)
    if len(args.label) != 2:
        ap.error("--label is given twice: base, then other")
    if bool(args.contains) != bool(args.functions_out):
        ap.error("--contains and --functions-out go together")
    for path in args.contains or ():
        if not os.path.isfile(path):
            ap.error(f"--contains: no Ghidra answer at {os.path.basename(path)}: run Contains.java on it first")

    base, other = Path(args.base).read_bytes(), Path(args.other).read_bytes()
    report = diff(base, other, args.label, args.gap)
    if args.boundaries:
        boundaries(report, args.boundaries)
    write(args.out, report)
    if args.contains:
        write(args.functions_out, functions(report, *(load_contains(p) for p in args.contains)))
    print(f"differing bytes {report['differing_bytes']}; ranges by section "
          + ", ".join(f"{k} {v['ranges']}" for k, v in report["by_section"].items())
          + "; " + ("complete" if report["complete"] else "INCOMPLETE: lengths or layouts differ"), file=sys.stderr)
    return 0 if report["complete"] else 1


if __name__ == "__main__":
    sys.exit(main())

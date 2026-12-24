#!/usr/bin/env python3
"""The fidelity scoreboard (#436): what of the original is built here, and
what of that is proven, kept apart.

    python3 tools/fidelity-scoreboard.py --check     the rows hold, and the page shows them
    python3 tools/fidelity-scoreboard.py --write     check, then write the page's tables anew

The rows are docs/evidence/fidelity-scoreboard-v1.json and are edited by hand.
The tables of docs/evidence/fidelity-scoreboard-v1.md, between its two marks,
are written from them. A row is refused when

- a file, a heading, a Rust item or an issue that it names is not there;
- it says more than it can show: a result without a comparison on the same
  input, a comparison without its declared fields, units and tolerance, or a
  result that the retained artifact does not itself state;
- it leaves out what is not known: a row without a result says `unmeasured`
  and names its next test.

Exits 0 when all holds, 1 with every reason when not. Only this repository is
read: no installation, no save, no network.
"""
import argparse
import json
import re
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
ROWS = "docs/evidence/fidelity-scoreboard-v1.json"
PAGE = "docs/evidence/fidelity-scoreboard-v1.md"
SCHEMA = "fidelity-scoreboard/v1"
BEGIN, END = "<!-- scoreboard: begin -->", "<!-- scoreboard: end -->"

IMPLEMENTATION = ("missing", "partial", "implemented", "intentional-divergence")
EVIDENCE = ("unknown", "static", "observed", "differentially-tested")
RESULTS = ("unmeasured", "pass", "mismatch", "unstable")
# When a difference in the row first shows in a run from a start, earliest first.
SHOWS = ("import", "first-day", "first-month", "first-build", "first-train", "first-delivery",
         "first-quarter", "first-year", "later")
AREAS = ("clock-rng", "cargo", "industries", "stations", "track", "trains", "weather", "rivals",
         "finance", "events", "objectives", "save-continuity")
OUTSIDE = ("rendering", "ui", "multiplayer")
# What #436 asks for by name.
SEEDED = ("building-surcharge", "weather-threshold", "rival-route-retries")
RECONCILED = (62, 137, 139, 140, 141, 142, 145, 353, 433)
# The work packages of #434 that measure: a gap with none of them is uncovered.
PACKAGES = range(438, 446)
DECLARED = ("rule", "observation", "fields", "units", "tolerance", "reason", "artifact", "states")
ROW = ("id", "area", "mechanic", "implementation", "entry_points", "gap", "evidence", "refs", "build",
       "fixture", "comparison", "result", "first_mismatch", "shows", "issues", "next_test")


def slug(heading):
    """The anchor GitHub gives a heading."""
    plain = re.sub(r"\[([^\]]*)\]\([^)]*\)", r"\1", heading).replace("`", "").strip().lower()
    return re.sub(r"[^\w\- ]", "", plain).replace(" ", "-")


def anchors(path):
    found, fenced = set(), False
    for line in path.read_text(encoding="utf-8").splitlines():
        if line.lstrip().startswith("```"):
            fenced = not fenced
        elif not fenced and re.match(r"#{1,6} ", line):
            base = name = slug(line.lstrip("#"))
            again = 0
            while name in found:
                again += 1
                name = f"{base}-{again}"
            found.add(name)
    return found


def inside(repo, name):
    """A file of the repository by its relative name, or None."""
    path = (repo / name).resolve()
    return path if path.is_relative_to(repo.resolve()) and path.is_file() else None


def reference(repo, ref):
    """What is wrong with a reference `file` or `file#heading`; None if nothing."""
    name, _, anchor = ref.partition("#")
    path = inside(repo, name)
    if path is None:
        return f"{ref}: no such file"
    if anchor and anchor not in anchors(path):
        return f"{ref}: the file has no such heading"
    return None


def entry_point(repo, point):
    """What is wrong with `path.rs::item`; None if the item is defined there."""
    name, _, item = point.partition("::")
    path = inside(repo, name)
    if path is None or not name.endswith(".rs"):
        return f"{point}: no such Rust file"
    defined = (r"^\s*(?:pub(?:\([^)]*\))?\s+)?(?:const\s+)?(?:fn|struct|enum|trait|type|const|static|mod)\s+"
               + re.escape(item) + r"\b")
    if not item or not re.search(defined, path.read_text(encoding="utf-8"), re.MULTILINE):
        return f"{point}: nothing of that name is defined there"
    return None


def stated(repo, comparison):
    """The result the retained artifact itself states: `states` is the path of
    keys to it. Raises ValueError with what is missing."""
    path = inside(repo, comparison["artifact"])
    if path is None:
        raise ValueError(f"{comparison['artifact']}: no such file")
    try:
        value = json.loads(path.read_text(encoding="utf-8"))
        for key in comparison["states"]:
            value = value[key]
    except (ValueError, KeyError, IndexError, TypeError) as exc:
        raise ValueError(f"{comparison['artifact']}: states no result at {comparison['states']}") from exc
    return value


def check_row(repo, row, board):
    if set(row) != set(ROW):
        missing, extra = sorted(set(ROW) - set(row)), sorted(set(row) - set(ROW))
        return [f"fields missing {missing}, unknown {extra}"]
    wrong = []
    for name, allowed in (("area", AREAS), ("implementation", IMPLEMENTATION), ("evidence", EVIDENCE),
                          ("result", RESULTS), ("shows", SHOWS)):
        if row[name] not in allowed:
            wrong.append(f"{name} {row[name]!r} is not one of {', '.join(allowed)}")
    if wrong:
        return wrong
    if not row["mechanic"].strip():
        wrong.append("no mechanic is named")

    wrong += filter(None, (entry_point(repo, point) for point in row["entry_points"]))
    if row["implementation"] != "missing" and not row["entry_points"]:
        wrong.append(f"{row['implementation']}, but no Rust entry point")
    if row["implementation"] != "implemented" and not row["gap"]:
        wrong.append(f"{row['implementation']}, but what is missing or different is not said")

    wrong += filter(None, (reference(repo, ref) for ref in row["refs"]))
    if row["evidence"] != "unknown" and not row["refs"]:
        wrong.append(f"evidence {row['evidence']}, but no reference")
    if row["evidence"] != "unknown" and row["build"] not in board["builds"]:
        wrong.append(f"build {row['build']!r} is not one of the builds")
    if row["evidence"] in ("observed", "differentially-tested") and not row["fixture"]:
        wrong.append(f"evidence {row['evidence']}, but no fixture")
    if row["fixture"] is not None:
        wrong += [f"fixture {name!r} is not one of the fixtures" for name in row["fixture"]
                  if name not in board["fixtures"]]

    wrong += check_result(repo, row)
    wrong += [f"issue #{number} is not in the list of issues" for number in row["issues"]
              if str(number) not in board["issues"]]
    if row["result"] != "pass" and not row["next_test"]:
        wrong.append("no next test")
    return wrong


def check_result(repo, row):
    """A result is what one comparison on the same input came to, and no more."""
    result, comparison = row["result"], row["comparison"]
    if row["evidence"] != "differentially-tested":
        wrong = []
        if result != "unmeasured":
            wrong.append(f"reported as {result}, but the evidence is {row['evidence']}: "
                         "only a comparison on the same input has a result")
        if comparison is not None or row["first_mismatch"] is not None:
            wrong.append("a comparison or a first mismatch, but it was not differentially tested")
        return wrong
    wrong = []
    if result == "unmeasured":
        wrong.append("differentially tested, but unmeasured")
    absent = [name for name in DECLARED if not (comparison or {}).get(name) and (comparison or {}).get(name) != 0]
    if absent:
        return wrong + [f"the comparison does not declare {', '.join(absent)}"]
    try:
        said = stated(repo, comparison)
        if said != result:
            wrong.append(f"reported as {result}, but {comparison['artifact']} states {said!r}")
    except ValueError as exc:
        wrong.append(str(exc))
    if (result == "mismatch") != (row["first_mismatch"] is not None):
        wrong.append(f"result {result}, first mismatch {row['first_mismatch']!r}")
    return wrong


def check(board, repo=REPO):
    """Everything that is wrong with the rows, each with its row's name."""
    if board.get("schema") != SCHEMA:
        return [f"schema {board.get('schema')!r}, not {SCHEMA}"]
    absent = [name for name in ("revision", "builds", "fixtures", "issues", "rows", "outside") if not board.get(name)]
    if absent:
        return [f"missing: {', '.join(absent)}"]
    wrong, seen = [], set()
    for row in board["rows"]:
        name = row.get("id", "a row without an id")
        if name in seen:
            wrong.append(f"{name}: twice")
        seen.add(name)
        wrong += [f"{name}: {what}" for what in check_row(repo, row, board)]
    wrong += [f"no row for the area {area}" for area in AREAS
              if area not in {row.get("area") for row in board["rows"]}]
    wrong += [f"the row {name} that #436 asks for is not there" for name in SEEDED if name not in seen]
    wrong += [f"{name}: not recorded as outside the first run" for name in OUTSIDE if not board["outside"].get(name)]
    used = {number for row in board["rows"] for number in row.get("issues", [])}
    for number, issue in board["issues"].items():
        if issue.get("state") not in ("open", "closed") or not issue.get("disposition"):
            wrong.append(f"issue #{number}: no state or no disposition")
        if int(number) not in used and not issue.get("no_row"):
            wrong.append(f"issue #{number}: no row, and no reason why")
    wrong += [f"issue #{number}: not reconciled" for number in RECONCILED if str(number) not in board["issues"]]
    return wrong


def gaps(board):
    """The rows without a result that would count, by when a difference in
    them first shows; among equals what is missing comes before what is there,
    then in the order of the rows."""
    order = {"missing": 0, "partial": 1, "intentional-divergence": 2, "implemented": 3}
    return sorted((row for row in board["rows"] if row["result"] != "pass"),
                  key=lambda row: (SHOWS.index(row["shows"]), order[row["implementation"]]))


def cell(text):
    return str(text).replace("|", "\\|").replace("\n", " ")


def issue_links(numbers):
    return " ".join(f"[#{n}](https://github.com/diegoami/rt3engine/issues/{n})" for n in numbers)


def ref_links(refs):
    links = []
    for ref in refs:
        name = ref.partition("#")[0]
        target = ref.removeprefix("docs/evidence/") if name.startswith("docs/evidence/") else "../../" + ref
        links.append(f"[{Path(name).stem}]({target})")
    return ", ".join(links)


def render(board):
    rows = board["rows"]
    count = lambda name, value: sum(row[name] == value for row in rows)
    measured = sum(row["evidence"] == "differentially-tested" for row in rows)
    out = [f"Denominator: the **{len(rows)} rows** below, one a mechanic. A row is not a share of the game, "
           "and rows are not of equal weight.", "",
           "| Implementation | Rows | | Evidence | Rows |", "| --- | ---: | --- | --- | ---: |"]
    for built, proven in zip(IMPLEMENTATION, EVIDENCE):
        out.append(f"| {built} | {count('implementation', built)} | | {proven} | {count('evidence', proven)} |")
    out += ["", f"Compared on the same input: **{measured} of {len(rows)}**. Of these: " +
            ", ".join(f"{count('result', name)} {name}" for name in RESULTS[1:]) +
            f". Unmeasured: {count('result', 'unmeasured')} of {len(rows)}.", ""]
    for area in AREAS:
        out += [f"### {area}", "", "| Row | Mechanic | Implementation | Evidence | Result | Issues |",
                "| --- | --- | --- | --- | --- | --- |"]
        for row in (row for row in rows if row["area"] == area):
            built = row["implementation"] + (f": {row['gap']}" if row["gap"] else "")
            points = "<br>".join(f"`{point.removeprefix('crates/')}`" for point in row["entry_points"])
            proof = row["evidence"] + (f" ({', '.join(row['fixture'])})" if row["fixture"] else "")
            if row["refs"]:
                proof += ": " + ref_links(row["refs"])
            result = row["result"] + (f": {row['first_mismatch']}" if row["first_mismatch"] else "")
            if row["comparison"]:
                result += f"; rule: {row['comparison']['rule']}"
            out.append("| " + " | ".join((f"`{row['id']}`", cell(row["mechanic"]) + (f"<br>{points}" if points else ""),
                                          cell(built), cell(proof), cell(result), issue_links(row["issues"]))) + " |")
        out.append("")
    out += ["### Gaps, by when a difference first shows", "",
            "| | First shows | Row | Implementation | Evidence | Covered by | Next test |",
            "| ---: | --- | --- | --- | --- | --- | --- |"]
    for place, row in enumerate(gaps(board), 1):
        covered = issue_links(n for n in row["issues"] if n in PACKAGES) or "**nothing**"
        out.append(f"| {place} | {row['shows']} | `{row['id']}` | {row['implementation']} | {row['evidence']} | "
                   f"{covered} | {cell(row['next_test'])} |")
    out += ["", "### Issues reconciled", "", "| Issue | State | What became of it here |", "| --- | --- | --- |"]
    for number, issue in sorted(board["issues"].items(), key=lambda item: int(item[0])):
        out.append(f"| {issue_links([number])} | {issue['state']} | {cell(issue['disposition'])} |")
    out += ["", "### Outside the first simulation run", "", "| | Why |", "| --- | --- |"]
    out += [f"| {name} | {cell(board['outside'][name])} |" for name in OUTSIDE]
    return "\n".join(out) + "\n"


def with_tables(page, tables):
    """The page with its tables replaced. Raises ValueError without its marks."""
    if page.count(BEGIN) != 1 or page.count(END) != 1 or page.index(BEGIN) > page.index(END):
        raise ValueError(f"the page needs {BEGIN} and {END}, once each")
    return page[:page.index(BEGIN) + len(BEGIN)] + "\n" + tables + page[page.index(END):]


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    what = ap.add_mutually_exclusive_group(required=True)
    what.add_argument("--check", action="store_true")
    what.add_argument("--write", action="store_true")
    ap.add_argument("--repo", type=Path, default=REPO, help=argparse.SUPPRESS)
    args = ap.parse_args(argv)
    try:
        board = json.loads((args.repo / ROWS).read_text(encoding="utf-8"))
        wrong = check(board, args.repo)
        if not wrong:
            page = (args.repo / PAGE).read_text(encoding="utf-8")
            fresh = with_tables(page, render(board))
            if args.write:
                (args.repo / PAGE).write_text(fresh, encoding="utf-8")
            elif page != fresh:
                wrong = [f"{PAGE} does not show the rows: run {Path(__file__).name} --write"]
    except (OSError, ValueError) as exc:
        wrong = [str(exc)]
    for what in wrong:
        print(f"fidelity-scoreboard: {what}", file=sys.stderr)
    if wrong:
        return 1
    print(f"fidelity-scoreboard: {len(board['rows'])} rows hold")
    return 0


if __name__ == "__main__":
    sys.exit(main())

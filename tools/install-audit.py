#!/usr/bin/env python3
"""Installation audit: what differs between game installations, file by file.

Compares two or more installation roots and writes a machine-readable report
of derived metadata only: relative paths, sizes, SHA-256 digests, a class per
file, the executable's PE header fields and numeric version resource, and the
pairwise differences. No file content, no absolute path and no time stamp of
this machine enters the report. A digest identifies a build; the header
fields never do (an in-place patch keeps every one of them).

    python3 tools/install-audit.py --out report.json \
        --root vanilla-105="$RT3_HOME_105" \
        --root community-106="$RT3_HOME_106" \
        --root community-106-full="$RT3_HOME_106_FULL"

Without --root the labels come from the environment (RT3_HOME_105,
RT3_HOME_106, RT3_HOME_106_FULL; RT3_HOME stands in for vanilla-105). A root
that is unset or missing is reported as absent; the report says so and never
treats an absent root as equal to anything.

Classes separate what a comparison has to keep apart:
  executable         RT3.exe and the libraries the game loads
  configuration      text and binary settings the game reads at run time
  map                shipped scenario files
  resource           art, sound, models, typed data: what the game renders
  patch-artefact     what an installer left beside the game (its own folder,
                     the files it replaced, a renamed older executable)
  project-tooling    this project's programs, copied into the game folder
  user-generated     saves, screenshots, logs
  installer-support  redistributables, uninstaller, manual, vendor extras
A file of the first four classes is game data: the manifest digest covers it.
"""
import argparse
import concurrent.futures
import hashlib
import json
import os
import re
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import peutil

SCHEMA = "install-audit/v1"
TOOL = "tools/install-audit.py"

# Executable identities met so far, by SHA-256 of RT3.exe. A digest that is
# not here is reported as unrecognized: headers never stand in for identity.
KNOWN_BUILDS = {
    "accb099b0d8ebac8b50c539a5cc91a863bc9ae399ae70da382ff1c22301e38a2":
        "vanilla-1.05",
    "1993c46deaac37f568535214ed4016bb9372d050fdee95a2f8a87164b8a7f1b6":
        "community-1.06",
}

GAME_DATA = ("executable", "configuration", "map", "resource")

# (class, regular expression on the installation-relative path). First match.
RULES = (
    ("project-tooling", r"(^|/)(rt3ctl|rt3play)\.exe$|(^|/)play\.cmd$"),
    ("patch-artefact", r"^(Patches|backup)/|^RT3\.exe\.|^uninst[0-9]+\.exe$"),
    ("installer-support", r"^drive-download-[^/]*/"),
    ("user-generated", r"^(Saved Games|Screenshots)/|^Data/(Saved Games|Screenshots)/|\.log$|^goglog\.ini$"),
    ("executable", r"^(RT3\.exe|[^/]*\.dll|CPUInfo\.exe)$"),
    ("configuration", r"^Data/(Configuration|Language|Shaders)/|^HotKeys/"),
    ("map", r"^maps/"),
    ("installer-support", r"^(__redist|__support|Support|_Extras)/|^unins000\.|^Support\.ico$|\.lnk$|"
                         r"^webcache\.zip$|^goggame|^manual\.pdf$|^(Readme|History)\.rtf$"),
    ("resource", r"^(Data|UserSkinningTools|Movies)/"),
)


def classify(rel):
    for cls, pattern in RULES:
        if re.search(pattern, rel):
            return cls
    return "unclassified"


def sha256_file(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def scan(root, cache):
    """Every file under `root`: path, class, size and digest. `cache` keeps
    digests of files whose size and modification time did not change."""
    files = {}
    with concurrent.futures.ThreadPoolExecutor(max_workers=8) as pool:
        pending = {}
        for dirpath, dirnames, filenames in os.walk(root):
            dirnames.sort()
            for name in sorted(filenames):
                path = Path(dirpath, name)
                rel = path.relative_to(root).as_posix()
                try:
                    st = path.stat()
                except OSError as exc:
                    files[rel] = {"path": rel, "class": classify(rel), "error": type(exc).__name__}
                    continue
                key = f"{rel}\0{st.st_size}\0{st.st_mtime_ns}"
                if cache is not None and key in cache:
                    files[rel] = {"path": rel, "class": classify(rel), "bytes": st.st_size, "sha256": cache[key]}
                else:
                    pending[pool.submit(sha256_file, path)] = (rel, st.st_size, key)
        for fut in concurrent.futures.as_completed(pending):
            rel, size, key = pending[fut]
            try:
                digest = fut.result()
            except OSError as exc:
                files[rel] = {"path": rel, "class": classify(rel), "bytes": size, "error": type(exc).__name__}
                continue
            if cache is not None:
                cache[key] = digest
            files[rel] = {"path": rel, "class": classify(rel), "bytes": size, "sha256": digest}
    return files


def manifest_digest(entries):
    """SHA-256 over the sorted game-data files' `path\0sha256\0` triples: an
    identity for what the game would read, independent of where it sits."""
    h = hashlib.sha256()
    for e in sorted((e for e in entries.values() if e["class"] in GAME_DATA), key=lambda e: e["path"]):
        h.update(e["path"].encode("utf-8") + b"\0" + e.get("sha256", "error").encode("ascii") + b"\0")
    return h.hexdigest()


def root_report(label, source, root, cache):
    report = {"label": label, "source": source}
    if root is None:
        return dict(report, present=False, reason="not selected (no --root and its variable is unset)")
    if not os.path.isdir(root):
        return dict(report, present=False, reason="selected root is not a directory")
    files = scan(root, cache)
    by_class = {}
    for e in files.values():
        c = by_class.setdefault(e["class"], {"files": 0, "bytes": 0})
        c["files"] += 1
        c["bytes"] += e.get("bytes", 0)
    exe = files.get("RT3.exe")
    executable = None
    if exe is not None and "sha256" in exe:
        try:
            data = Path(root, "RT3.exe").read_bytes()
            pe, version = peutil.header(data), peutil.version_info(data)
        except OSError:
            pe, version = None, None
        executable = {
            "path": "RT3.exe", "bytes": exe["bytes"], "sha256": exe["sha256"],
            "build": KNOWN_BUILDS.get(exe["sha256"], "unrecognized"),
            "pe": pe, "version_resource": version,
        }
    return {
        **report, "present": True, "files": len(files),
        "bytes": sum(e.get("bytes", 0) for e in files.values()),
        "by_class": by_class, "executable": executable,
        "manifest_sha256": manifest_digest(files),
        "_entries": files,
    }


def entry(report):
    """A root's report without the file table behind it."""
    return {k: v for k, v in report.items() if k != "_entries"}


def file_entry(e):
    """A file present on one side only: path, class and size, and a digest
    where that is identity (an executable). Every other file's digest is
    covered by its root's manifest digest."""
    keep = {"path", "class", "bytes"} | ({"sha256"} if e["class"] == "executable" else set())
    return {k: v for k, v in e.items() if k in keep}


def compare(a, b):
    ea, eb = a["_entries"], b["_entries"]
    changed, only_a, only_b, identical = [], [], [], {}
    for path in sorted(ea.keys() & eb.keys()):
        x, y = ea[path], eb[path]
        if x.get("sha256") is not None and x.get("sha256") == y.get("sha256"):
            top = path.split("/")[0] if "/" in path else "(root)"
            c = identical.setdefault(top, {"files": 0, "bytes": 0})
            c["files"] += 1
            c["bytes"] += x.get("bytes", 0)
        else:
            changed.append({
                "path": path, "class": x["class"],
                "a_bytes": x.get("bytes"), "b_bytes": y.get("bytes"),
                "a_sha256": x.get("sha256"), "b_sha256": y.get("sha256"),
            })
    for path in sorted(ea.keys() - eb.keys()):
        only_a.append(file_entry(ea[path]))
    for path in sorted(eb.keys() - ea.keys()):
        only_b.append(file_entry(eb[path]))

    def by_class(rows):
        out = {}
        for r in rows:
            c = out.setdefault(r["class"], {"files": 0, "bytes": 0})
            c["files"] += 1
            c["bytes"] += r.get("bytes") or 0
        return dict(sorted(out.items()))

    return {
        "a": a["label"], "b": b["label"],
        "equal_game_data": not any(r["class"] in GAME_DATA for r in changed + only_a + only_b),
        "identical": dict(sorted(identical.items())),
        "changed": changed, "only_a": only_a, "only_b": only_b,
        "by_class": {
            "changed": by_class(changed),
            "only_a": by_class(only_a),
            "only_b": by_class(only_b),
        },
    }


def default_roots(env):
    return [
        ("vanilla-105", "RT3_HOME_105", env.get("RT3_HOME_105") or env.get("RT3_HOME")),
        ("community-106", "RT3_HOME_106", env.get("RT3_HOME_106")),
        ("community-106-full", "RT3_HOME_106_FULL", env.get("RT3_HOME_106_FULL")),
    ]


def audit(roots, cache):
    reports = [root_report(label, source, path, cache) for label, source, path in roots]
    comparisons = []
    present = [r for r in reports if r["present"]]
    for i, a in enumerate(present):
        for b in present[i + 1:]:
            comparisons.append(compare(a, b))
    return {
        "schema": SCHEMA,
        "producer": TOOL,
        "roots": [entry(r) for r in reports],
        "comparisons": comparisons,
        "complete": len(present) == len(reports) and len(present) >= 2,
    }


def load_cache(path):
    if path and os.path.isfile(path):
        with open(path, encoding="utf-8") as f:
            return json.load(f)
    return {}


def save_cache(path, cache):
    if path:
        with open(path, "w", encoding="utf-8") as f:
            json.dump(cache, f, sort_keys=True)


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("--root", action="append", metavar="LABEL=PATH",
                    help="an installation to audit (repeatable); default: the environment")
    ap.add_argument("--out", help="write the JSON report here (default: standard output)")
    ap.add_argument("--cache", help="a file to keep digests between runs (never committed)")
    ap.add_argument("--check", metavar="REPORT",
                    help="compare the fresh report with this one and exit 1 on any difference")
    args = ap.parse_args(argv)

    if args.root:
        roots = []
        for spec in args.root:
            label, sep, path = spec.partition("=")
            if not sep or not label or not path:
                ap.error(f"--root expects LABEL=PATH, got {spec!r}")
            roots.append((label, "--root", path))
    else:
        roots = default_roots(os.environ)
    labels = [label for label, _, _ in roots]
    if len(set(labels)) != len(labels):
        ap.error("root labels must be unique")

    cache = load_cache(args.cache)
    report = audit(roots, cache)
    save_cache(args.cache, cache)
    text = json.dumps(report, indent=1, sort_keys=True, ensure_ascii=False) + "\n"
    if args.out:
        Path(args.out).write_text(text, encoding="utf-8")
    else:
        sys.stdout.write(text)

    status = 0
    if not report["complete"]:
        missing = [r["label"] for r in report["roots"] if not r["present"]]
        why = f"absent roots {missing}" if missing else \
            f"only {len(roots) - len(missing)} root selected; a comparison needs two"
        print(f"incomplete: {why}", file=sys.stderr)
        status = 1
    if args.check:
        with open(args.check, encoding="utf-8") as f:
            held = json.load(f)
        if held != report:
            print(f"drift: the audit differs from {args.check}", file=sys.stderr)
            status = 1
    return status


if __name__ == "__main__":
    sys.exit(main())

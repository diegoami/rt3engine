#!/usr/bin/env python3
"""Version differences register: what the published community 1.06 patch and
its component packs change beside the GOG 1.05 fidelity target.

Research inventory only (#447, #435, #436). It reads the three isolated
installation roots and the committed #446 executable comparison artifacts,
derives metadata from the images and typed data packs, and writes the versioned
register. No original bytes, saves or captures enter the report, and nothing
here is read by the Rust engine.

    python3 tools/version-register.py \
        --root vanilla-105="$RT3_HOME_105" \
        --root community-106="$RT3_HOME_106" \
        --root community-106-full="$RT3_HOME_106_FULL" \
        --out docs/evidence/version-differences-v1.json

A missing root, an unrecognized executable digest, or a committed comparison
artifact that disagrees with the images is an explicit incomplete result
(exit 1), never a pass. `--check` compares a generated report byte for byte.

The register separates:
  - confirmed observations of both installed builds (static bytes or data),
  - published 1.06 notes and claims,
  - external-reference interpretations (unverified labels, leads only),
  - the existing Rust implementation and evidence,
  - unresolved differences needing original execution or private fixtures.

`version_sensitivity` is a statement about the rule or installed artifact:
  shared          both builds observed behaviourally to agree
  likely_shared   relevant static rules/data/inputs agree, no behavioural run
  different       both builds' static rules/data differ, no behavioural run
  unresolved      changed or insufficient evidence for a rule conclusion
`behavioural_delta_confirmed` is true only when controlled observations of
both builds are recorded; a changed function or a matching address is never
enough. `cause` is tracked apart from sensitivity (executable, data,
save_map_format, configuration, unknown).
"""
import argparse
import collections
import hashlib
import json
import os
import re
import struct
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = HERE.parent
sys.path.insert(0, str(HERE))
import peutil  # noqa: E402

SCHEMA = "version-register/v1"
TOOL = "tools/version-register.py"
BASELINE_REVISION = "076f56a52339a8432fe09bbcb7994ff5340d20ba"
REFERENCE_REVISION = "2c8e817eb387c53b06eb85f1c861c19238fc8385"
KNOWN_BUILDS = {
    "accb099b0d8ebac8b50c539a5cc91a863bc9ae399ae70da382ff1c22301e38a2": "vanilla-105",
    "1993c46deaac37f568535214ed4016bb9372d050fdee95a2f8a87164b8a7f1b6": "community-106",
}
PROFILE_ORDER = ("vanilla-105", "community-106", "community-106-full")
CLASSES = (
    "confirmed_observation",
    "published_claim",
    "external_reference_interpretation",
    "existing_engine_implementation",
    "unresolved_difference",
)
SENSITIVITY = ("shared", "likely_shared", "different", "unresolved")
CAUSES = ("executable", "data", "save_map_format", "configuration", "unknown")


class Incomplete(Exception):
    pass


def sha256_bytes(data):
    return hashlib.sha256(data).hexdigest()


def sha256_file(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def at_va(data, va, size):
    off = peutil.va_to_offset(data, va)
    if off is None or off + size > len(data):
        raise Incomplete(f"address {va:#x} is outside the executable image")
    return data[off:off + size]


def u8(data, va):
    return at_va(data, va, 1)[0]


def u32(data, va):
    return struct.unpack("<I", at_va(data, va, 4))[0]


def diff_ranges(a, b, gap=12):
    """The same merge rule as tools/exe-diff.py, in memory."""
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


def load_json(rel):
    path = REPO / rel
    if not path.is_file():
        raise Incomplete(f"missing committed evidence artifact: {rel}")
    with open(path, encoding="utf-8") as f:
        return json.load(f)


def profile_root_identity(label, root):
    exe = Path(root) / "RT3.exe"
    if not exe.is_file():
        raise Incomplete(f"{label}: no RT3.exe under its root")
    data = exe.read_bytes()
    digest = sha256_bytes(data)
    expected_build = "community-106" if label == "community-106-full" else label
    if digest not in KNOWN_BUILDS or KNOWN_BUILDS[digest] != expected_build:
        raise Incomplete(
            f"{label}: unrecognized executable digest {digest}; "
            "this register names only the verified 1.05 and community 1.06 images"
        )
    return {
        "label": label,
        "executable": "RT3.exe",
        "sha256": digest,
        "bytes": len(data),
        "pe": peutil.header(data),
        "version_resource": peutil.version_info(data),
        "build": KNOWN_BUILDS[digest],
        "path": root,
        "_bytes": data,
    }


def read_dir_manifest(root, rel):
    base = Path(root) / rel
    if not base.is_dir():
        return {}
    out = {}
    for dirpath, dirnames, filenames in os.walk(base):
        dirnames.sort()
        for name in sorted(filenames):
            path = Path(dirpath, name)
            relpath = path.relative_to(root).as_posix()
            out[relpath] = {"bytes": path.stat().st_size, "sha256": sha256_file(path)}
    return out


def changed_files(a, b):
    def digest(value):
        if isinstance(value, str):
            return value
        if isinstance(value, dict):
            return value["sha256"]
        return "present"
    if isinstance(a, list):
        a = {name: "present" for name in a}
    if isinstance(b, list):
        b = {name: "present" for name in b}
    common = set(a) & set(b)
    changed = sorted(p for p in common if digest(a[p]) != digest(b[p]))
    added = sorted(set(b) - set(a))
    removed = sorted(set(a) - set(b))
    return changed, added, removed


# --- typed data readers (structure only; no game bytes are emitted) ---

def parse_cty(data):
    if len(data) < 62:
        raise Incomplete("truncated .cty")
    version = struct.unpack_from("<i", data, 0)[0]
    name = data[4:24].split(b"\0")[0].decode("ascii", "replace")
    price, factor = struct.unpack_from("<ff", data, 24)
    cutoff = struct.unpack_from("<I", data, 33)[0]
    return {"version": version, "name": name, "price": round(price, 4),
            "factor": round(factor, 4), "availability_cutoff": cutoff}


def parse_bca(data):
    if len(data) < 224:
        raise Incomplete("truncated .bca")
    version = struct.unpack_from("<i", data, 0)[0]
    name = data[4:34].split(b"\0")[0].decode("ascii", "replace")
    cost = struct.unpack_from("<I", data, 0x22)[0]
    first_year = struct.unpack_from("<h", data, 0x26)[0]
    capacity = struct.unpack_from("<f", data, 0x2a)[0]
    klass = data[0x32]
    count = struct.unpack_from("<I", data, 0x33)[0]
    expected = 55 + count * 188 + 169
    if len(data) != expected:
        raise Incomplete(f"{name}: .bca length {len(data)} != {expected}")
    rules = []
    for i in range(count):
        r = data[55 + i * 188:55 + (i + 1) * 188]
        kind, loads = struct.unpack_from("<If", r, 0)
        output = r[8:28].split(b"\0")[0].decode("ascii", "replace")
        y0, y1 = struct.unpack_from("<hh", r, 0x20)
        upgraded_only, before_upgrade = struct.unpack_from("<II", r, 0x24)
        input_count = struct.unpack_from("<i", r, 0x2c)[0]
        inputs = []
        for j in range(max(0, min(input_count, 5))):
            q = r[0x30 + j * 28:0x30 + (j + 1) * 28]
            cargo = q[:20].split(b"\0")[0].decode("ascii", "replace")
            cargo_loads = struct.unpack_from("<f", q, 24)[0]
            inputs.append({"cargo": cargo, "loads": round(cargo_loads, 4)})
        rules.append({
            "kind": kind,
            "loads": round(loads, 4),
            "output": output,
            "years": [y0, y1],
            "upgraded_only": upgraded_only,
            "before_upgrade_flag": before_upgrade,
            "inputs": inputs,
        })
    tail = data[55 + count * 188:]
    return {
        "version": version, "name": name, "cost": cost,
        "first_year": first_year, "capacity": round(capacity, 4),
        "class": klass, "rule_count": count,
        "rules": rules,
        "tail_sha256": sha256_bytes(tail),
        "can_build": struct.unpack_from("<I", tail, 0)[0] != 0,
        "can_buy": struct.unpack_from("<I", tail, 4)[0] != 0,
        "label": tail[20:81].split(b"\0")[0].decode("ascii", "replace"),
    }


def parse_lco(data):
    if len(data) != 91:
        raise Incomplete("unexpected .lco length")
    return {
        "version": struct.unpack_from("<i", data, 0)[0],
        "name": data[4:34].split(b"\0")[0].decode("ascii", "replace"),
        "floats": [round(v, 6) for v in struct.unpack_from("<4f", data, 34)],
        "power": struct.unpack_from("<I", data, 67)[0],
        "price": round(struct.unpack_from("<f", data, 63)[0], 4),
        "upkeep": round(struct.unpack_from("<f", data, 75)[0], 4),
        "regions": list(data[79:82]),
    }


def parse_car(data):
    if len(data) != 272:
        raise Incomplete("unexpected .car length")
    return {
        "version": struct.unpack_from("<i", data, 0)[0],
        "flag": struct.unpack_from("<I", data, 4)[0],
        "display": data[12:72].split(b"\0")[0].decode("ascii", "replace"),
        "lco_ref": data[72:132].split(b"\0")[0].decode("ascii", "replace"),
        "id": data[132:162].split(b"\0")[0].decode("ascii", "replace"),
        "years": list(struct.unpack_from("<II", data, 258)),
        "weight": round(struct.unpack_from("<f", data, 268)[0], 4),
    }


def read_family(root, subdir, ext, parser):
    base = Path(root) / "Data" / subdir
    out = {}
    if not base.is_dir():
        return out
    for path in sorted(base.iterdir()):
        if path.is_file() and path.name.lower().endswith(ext):
            raw = path.read_bytes()
            out[path.name] = {"sha256": sha256_bytes(raw), "parsed": parser(raw)}
    return out


def language_ids(raw):
    text = raw.decode("latin-1")
    ids = {}
    for line in text.splitlines():
        line = line.strip()
        if not line or line.startswith(";"):
            continue
        m = re.match(r"^(\d+)\s?(.*)$", line)
        if m:
            ids[int(m.group(1))] = sha256_bytes(m.group(2).encode("latin-1"))
    return ids


def map_versions(root):
    """Map paths, sizes and format words. Full byte equality is recorded in
    #449's installation comparison; this focused check stays quick on the
    mounted installation."""
    out = {}
    for rel in ("maps", "Data/Tutorial"):
        base = Path(root) / rel
        if not base.is_dir():
            continue
        for path in sorted(base.iterdir()):
            if path.is_file() and path.name.lower().endswith(".gmp"):
                with open(path, "rb") as f:
                    head = f.read(4)
                version = struct.unpack("<I", head)[0] if len(head) == 4 else None
                out[f"{rel}/{path.name}"] = {
                    "bytes": path.stat().st_size,
                    "version": version,
                }
    return out


def data_report(roots):
    summaries = {}
    for label in PROFILE_ORDER:
        root = roots[label]["path"]
        cty = read_family(root, "CargoTypes", ".cty", parse_cty)
        bca = read_family(root, "BuildingTypes", ".bca", parse_bca)
        lco = read_family(root, "EngineTypes", ".lco", parse_lco)
        car = read_family(root, "EngineTypes", ".car", parse_car)
        language_path = Path(root) / "Data/Language/RT3.lng"
        language_raw = language_path.read_bytes() if language_path.is_file() else b""
        language = language_ids(language_raw)
        maps = map_versions(root)
        hidden = []
        for filename, item in sorted(bca.items()):
            for index, rule in enumerate(item["parsed"]["rules"]):
                if rule["before_upgrade_flag"] == 2:
                    hidden.append({
                        "file": filename, "rule": index,
                        "output": rule["output"], "inputs": rule["inputs"],
                    })
        summaries[label] = {
            "cargo": cty,
            "bca": bca,
            "lco": lco,
            "car": car,
            "language": {"strings": len(language), "ids": language},
            "language_sha256": sha256_bytes(language_raw),
            "maps": maps,
            "pop_extra": {f"Data/PopTopExtraContent/{p.name}": {"bytes": p.stat().st_size}
                          for p in sorted((Path(root) / "Data/PopTopExtraContent").iterdir())
                          if p.is_file()} if (Path(root) / "Data/PopTopExtraContent").is_dir() else {},
            "configuration": read_dir_manifest(root, "Data/Configuration"),
            "engine_types_all": sorted(p.name for p in (Path(root) / "Data/EngineTypes").iterdir()
                                       if p.is_file()) if (Path(root) / "Data/EngineTypes").is_dir() else [],
            "building_types_all": sorted(p.name for p in (Path(root) / "Data/BuildingTypes").iterdir()
                                         if p.is_file()) if (Path(root) / "Data/BuildingTypes").is_dir() else [],
            "hidden_rules": hidden,
            "markers": {
                name: (Path(root) / name).exists()
                for name in ("RT3.exe.105", "Patches/rt3patch.nsi", "Patches/src",
                             "backup/RT3.lng", "Data/PopTopExtraContent")
            },
        }

    def family_summary(key, parser_name=None):
        a, b, c = (summaries[p][key] for p in PROFILE_ORDER)
        minimal_equal = set(a) == set(b) and all(a[k]["sha256"] == b[k]["sha256"] for k in a)
        ch_bc, add_bc, del_bc = changed_files(
            {k: v["sha256"] for k, v in b.items()} if parser_name in ("bca", "lco", "car") else b,
            {k: v["sha256"] for k, v in c.items()} if parser_name in ("bca", "lco", "car") else c,
        )
        return a, b, c, minimal_equal, ch_bc, add_bc, del_bc

    cargo_a, cargo_b, cargo_c = (summaries[p]["cargo"] for p in PROFILE_ORDER)
    cargo_equal = set(cargo_a) == set(cargo_b) and all(
        cargo_a[k]["sha256"] == cargo_b[k]["sha256"] for k in cargo_a)
    cargo_added = sorted(set(cargo_c) - set(cargo_a))
    cargo_names_added = sorted(cargo_c[k]["parsed"]["name"] for k in cargo_added)

    bca_a, bca_b, bca_c = (summaries[p]["bca"] for p in PROFILE_ORDER)
    bca_equal = set(bca_a) == set(bca_b) and all(
        bca_a[k]["sha256"] == bca_b[k]["sha256"] for k in bca_a)
    bca_changed, bca_added, bca_removed = changed_files(
        {k: v["sha256"] for k, v in bca_b.items()},
        {k: v["sha256"] for k, v in bca_c.items()},
    )
    rule_counts = {p: sum(v["parsed"]["rule_count"] for v in summaries[p]["bca"].values())
                   for p in PROFILE_ORDER}
    hidden_counts = {p: len(summaries[p]["hidden_rules"]) for p in PROFILE_ORDER}
    changed_with_new_rules = []
    for name in sorted(set(bca_b) & set(bca_c)):
        old_rules = bca_b[name]["parsed"]["rules"]
        new_rules = bca_c[name]["parsed"]["rules"]
        old_keys = {(r["kind"], r["output"], tuple((i["cargo"], i["loads"]) for i in r["inputs"]))
                    for r in old_rules}
        added_rules = [r for r in new_rules
                       if (r["kind"], r["output"], tuple((i["cargo"], i["loads"]) for i in r["inputs"]))
                       not in old_keys]
        if added_rules:
            changed_with_new_rules.append({
                "file": name, "added_rules": len(added_rules),
                "hidden_added": sum(1 for r in added_rules if r["before_upgrade_flag"] == 2),
            })

    lco_a, lco_b, lco_c = (summaries[p]["lco"] for p in PROFILE_ORDER)
    lco_equal = set(lco_a) == set(lco_b) and all(
        lco_a[k]["sha256"] == lco_b[k]["sha256"] for k in lco_a)
    lco_removed, lco_added = sorted(set(lco_b) - set(lco_c)), sorted(set(lco_c) - set(lco_b))
    lco_replaced = []
    for name in lco_added:
        new_name = lco_c[name]["parsed"]["name"].lower()
        old = next((old for old, item in lco_b.items()
                    if item["parsed"]["name"].lower() == new_name), None)
        if old:
            lco_replaced.append({
                "old": old, "new": name,
                "same_record": lco_b[old]["parsed"] == lco_c[name]["parsed"],
            })

    car_a, car_b, car_c = (summaries[p]["car"] for p in PROFILE_ORDER)
    car_equal = set(car_a) == set(car_b) and all(
        car_a[k]["sha256"] == car_b[k]["sha256"] for k in car_a)
    car_removed, car_added = sorted(set(car_b) - set(car_c)), sorted(set(car_c) - set(car_b))

    language_changed = summaries["vanilla-105"]["language_sha256"] != summaries["community-106-full"]["language_sha256"]
    ids_a = summaries["vanilla-105"]["language"]["ids"]
    ids_b = summaries["community-106"]["language"]["ids"]
    ids_c = summaries["community-106-full"]["language"]["ids"]

    maps_a, maps_b, maps_c = (summaries[p]["maps"] for p in PROFILE_ORDER)
    map_versions_count = collections.Counter(item["version"] for item in maps_a.values())
    all_maps_same_shape = (
        set(maps_a) == set(maps_b) == set(maps_c)
        and all(maps_a[k] == maps_b[k] == maps_c[k] for k in maps_a)
    )
    install_comparison = load_json("docs/evidence/install-comparison-v1.json")
    maps_identical_in_449 = any(
        {c["a"], c["b"]} == {"vanilla-105", "community-106"} and
        c.get("identical", {}).get("maps", {}).get("files") == len([k for k in maps_a if k.startswith("maps/")]) and
        not any(row["path"].startswith("maps/") for row in
                c.get("changed", []) + c.get("only_a", []) + c.get("only_b", []))
        for c in install_comparison.get("comparisons", [])
    )
    config_equal = all(
        summaries[p]["configuration"] == summaries["vanilla-105"]["configuration"]
        for p in PROFILE_ORDER)
    engine_all_changed, engine_all_added, engine_all_removed = changed_files(
        summaries["community-106"]["engine_types_all"], summaries["community-106-full"]["engine_types_all"])
    building_all_changed, building_all_added, building_all_removed = changed_files(
        summaries["community-106"]["building_types_all"], summaries["community-106-full"]["building_types_all"])
    pop_extra = {p: sorted(summaries[p]["pop_extra"]) for p in PROFILE_ORDER}

    return {
        "families": {
            "cargo_types": {
                "files": {p: len(summaries[p]["cargo"]) for p in PROFILE_ORDER},
                "minimal_105_106_equal": cargo_equal,
                "full_added": cargo_added,
                "full_added_names": cargo_names_added,
                "full_changed_existing": 0,
                "full_removed": [],
            },
            "building_behavior_bca": {
                "files": {p: len(summaries[p]["bca"]) for p in PROFILE_ORDER},
                "rules": rule_counts,
                "minimal_105_106_equal": bca_equal,
                "full_changed_files": bca_changed,
                "full_added_files": bca_added,
                "full_removed_files": bca_removed,
                "changed_files_with_new_rules": changed_with_new_rules,
                "rule_flags": {
                    p: {
                        "rules_with_upgraded_only_nonzero": sum(
                            1 for item in summaries[p]["bca"].values()
                            for r in item["parsed"]["rules"] if r["upgraded_only"] != 0),
                        "rules_with_offset_40_value_2": hidden_counts[p],
                        "rules_with_other_offset_40_value": sum(
                            1 for item in summaries[p]["bca"].values()
                            for r in item["parsed"]["rules"]
                            if r["before_upgrade_flag"] not in (0, 2)),
                    } for p in PROFILE_ORDER
                },
                "hidden_rule_summary": {
                    "count": hidden_counts["community-106-full"],
                    "files": sorted({h["file"] for h in summaries["community-106-full"]["hidden_rules"]}),
                    "outputs": sorted({h["output"] for h in summaries["community-106-full"]["hidden_rules"]}),
                    "input_names": sorted({i["cargo"] for h in summaries["community-106-full"]["hidden_rules"]
                                           for i in h["inputs"]}),
                    "all_value_2": all(h is not None for h in summaries["community-106-full"]["hidden_rules"]),
                    "present_in_105_or_minimal_106": hidden_counts["vanilla-105"] + hidden_counts["community-106"] > 0,
                },
            },
            "building_types_bty": {
                "files": {p: len([k for k in summaries[p]["building_types_all"] if k.endswith(".bty")])
                          for p in PROFILE_ORDER},
                "all_files_changed_106_to_full": building_all_changed,
                "all_files_added_106_to_full": building_all_added,
                "all_files_removed_106_to_full": building_all_removed,
                "note": "file names compared; byte hashes of the two roots are in #449 install-comparison-v1.json",
            },
            "engine_types": {
                "all_files": {p: len(summaries[p]["engine_types_all"]) for p in PROFILE_ORDER},
                "lco_files": {p: len(summaries[p]["lco"]) for p in PROFILE_ORDER},
                "car_files": {p: len(summaries[p]["car"]) for p in PROFILE_ORDER},
                "lco_minimal_105_106_equal": lco_equal,
                "car_minimal_105_106_equal": car_equal,
                "full_lco_removed": lco_removed,
                "full_lco_added": lco_added,
                "full_lco_replaced_count": len(lco_replaced),
                "full_lco_replaced": lco_replaced,
                "full_car_removed": car_removed,
                "full_car_added": car_added,
                "all_files_changed_106_to_full": engine_all_changed,
                "all_files_added_106_to_full": engine_all_added,
                "all_files_removed_106_to_full": engine_all_removed,
            },
            "language": {
                "strings": {p: summaries[p]["language"]["strings"] for p in PROFILE_ORDER},
                "minimal_105_106_equal": summaries["vanilla-105"]["language_sha256"] ==
                                         summaries["community-106"]["language_sha256"],
                "full_added_ids": sorted(set(ids_c) - set(ids_a)),
                "full_removed_ids": sorted(set(ids_a) - set(ids_c)),
                "full_changed_ids": sorted(i for i in set(ids_a) & set(ids_c) if ids_a[i] != ids_c[i]),
                "full_changed_existing": len([i for i in set(ids_a) & set(ids_c) if ids_a[i] != ids_c[i]]),
            },
            "maps": {
                "total": len(maps_a),
                "versions": {str(k): v for k, v in sorted(map_versions_count.items())},
                "minimal_105_106_equal": set(maps_a) == set(maps_b) and all(
                    maps_a[k] == maps_b[k] for k in maps_a),
                "all_three_roots_same_shape": all_maps_same_shape,
                "full_byte_equality_source": "#449 install-comparison-v1.json" if maps_identical_in_449 else "not confirmed",
                "version_9801_count": sum(1 for v in maps_a.values() if v["version"] == 9801),
                "version_9901_count": sum(1 for v in maps_a.values() if v["version"] == 9901),
            },
            "configuration": {
                "equal_all_roots": config_equal,
                "files": {p: len(summaries[p]["configuration"]) for p in PROFILE_ORDER},
            },
            "resources": {
                "pop_extra_files": pop_extra,
                "core_added": pop_extra["community-106"],
                "full_added_count": len(pop_extra["community-106-full"]) - len(pop_extra["community-106"]),
            },
        }
    }, summaries


def section_locate(secs, off, image_base):
    for s in secs:
        if s["raw_offset"] <= off < s["raw_offset"] + s["raw_bytes"]:
            return s["name"], image_base + s["virtual_address"] + (off - s["raw_offset"])
    if off < min(s["raw_offset"] for s in secs):
        return "header", image_base + off
    return "unmapped", None


def range_dictionary(base, other, gap=12):
    secs = peutil.sections(base)
    base_va = peutil.image_base(base)
    grouped = {}
    for s, e in diff_ranges(base, other, gap):
        name, va = section_locate(secs, s, base_va)
        _, va_end = section_locate(secs, e, base_va)
        grouped.setdefault(name, []).append([
            None if va is None else f"{va:#x}",
            None if va_end is None else f"{va_end:#x}",
        ])
    return grouped


def executable_report(roots):
    base = roots["vanilla-105"]["_bytes"]
    other = roots["community-106"]["_bytes"]
    full = roots["community-106-full"]["_bytes"]
    if base == full or other != full:
        raise Incomplete("community-106 and community-106-full do not hold the same executable")
    ranges_by_section = range_dictionary(base, other)
    ranges = [row for rows in ranges_by_section.values() for row in rows]
    committed_diff = load_json("docs/evidence/community-106-exe-diff-v1.json")
    if ranges_by_section != committed_diff["ranges"]:
        raise Incomplete("fresh executable diff does not match community-106-exe-diff-v1.json")
    functions = load_json("docs/evidence/community-106-exe-functions-v1.json")
    cited = load_json("docs/evidence/community-106-cited-patch-v1.json")
    survey = load_json("docs/evidence/address-survey-v1.json")
    if functions["base"]["sha256"] != roots["vanilla-105"]["sha256"] or \
            functions["other_sha256"] != roots["community-106"]["sha256"]:
        raise Incomplete("community-106-exe-functions-v1.json does not name these images")
    if cited["other_sha256"] != roots["community-106"]["sha256"] or \
            cited["cited_total"] != survey["cited"]["total"]:
        raise Incomplete("community-106-cited-patch-v1.json does not name these images/citations")
    patched_entries = {f["entry"] for f in functions["patched_functions"]}
    cited_rows = cited["addresses"]
    if len(cited_rows) != 76 or len({r["va"] for r in cited_rows}) != 76:
        raise Incomplete("cited-patch join does not hold 76 unique cited addresses")
    for row in cited_rows:
        if row["function"] not in patched_entries:
            raise Incomplete(f"cited address {row['va']} names a function outside the diff")
        differs = any(int(a, 16) <= int(row["va"], 16) <= int(b, 16)
                      for a, b in next(f["ranges"] for f in functions["patched_functions"]
                                       if f["entry"] == row["function"]))
        if differs != row["differs_itself"]:
            raise Incomplete(f"cited address {row['va']} differs_itself disagrees with the diff")
    return {
        "vanilla_105_sha256": roots["vanilla-105"]["sha256"],
        "community_106_sha256": roots["community-106"]["sha256"],
        "community_106_full_sha256": roots["community-106-full"]["sha256"],
        "header_equal": peutil.header(base) == peutil.header(other),
        "differing_bytes": sum(e - s + 1 for s, e in diff_ranges(base, other, 0)),
        "merged_ranges_gap_12": len(ranges),
        "by_section": committed_diff.get("by_section"),
        "text_ranges_without_function": len(functions["text_ranges_without_function"]),
        "patched_function_count": functions["patched_function_count"],
        "cited_addresses_total": survey["cited"]["total"],
        "cited_in_changed_functions": cited["cited_in_changed_functions"],
        "cited_differing_itself": cited["of_which_in_a_changed_range"],
        "cited_patched_functions": len({r["function"] for r in cited_rows}),
        "cited_rows": cited_rows,
        "evidence_files": survey["evidence"]["files"],
        "reference": survey.get("reference"),
        "address_survey_status": survey.get("status"),
        "_functions": functions,
        "_cited": cited,
    }


def static_facts(roots):
    """Small both-image facts read at known addresses. Values are derived
    metadata (constants and changed ranges), never image bytes."""
    a = roots["vanilla-105"]["_bytes"]
    b = roots["community-106"]["_bytes"]
    facts = {}

    # Save writer: format word and fixed-name scan.
    facts["save_writer"] = {
        "va": "0x444dd0",
        "call_fixed_name_at": "0x444de5",
        "vanilla_calls_fixed_name": at_va(a, 0x444de5, 1)[0] == 0xE8,
        "community_calls_fixed_name": at_va(b, 0x444de5, 1)[0] == 0xE8,
        "vanilla_immediate_va": "0x444df2",
        "community_immediate_va": "0x444df2",
        "vanilla_immediate": u32(a, 0x444DF2),
        "community_immediate": u32(b, 0x444DF2),
        "vanilla_branch_delta_byte": u8(a, 0x444DF0) & 0x64,
        "vanilla_words": [0x25E5, 0x25E5 + 0x64],
        "community_word": 0x26AD,
        "fixed_name_scan_va": "0x442a40",
        "fixed_name_scan_same_bytes": at_va(a, 0x442A40, 347) == at_va(b, 0x442A40, 347),
        "fixed_name_scan_vanilla_pushes": sum(
            1 for i in range(0x442A40, 0x442B99)
            if at_va(a, i, 5)[0] == 0x68 and
            0x5CA300 <= struct.unpack("<I", at_va(a, i + 1, 4))[0] <= 0x5CA400),
        "patched_functions_include_0x442a40": any(
            f["entry"] == "0x442a40" for f in load_json(
                "docs/evidence/community-106-exe-functions-v1.json")["patched_functions"]),
    }

    # AI industry timing gate.
    facts["industry_timing"] = {
        "function": "0x4019e0",
        "month_branch_va": "0x401bdf",
        "vanilla_month_branch_disp": at_va(a, 0x401BDF, 1)[0],
        "community_month_branch_disp": at_va(b, 0x401BDF, 1)[0],
        "cooldown_immediate_va": "0x401bef",
        "vanilla_cooldown_clock_units": u32(a, 0x401BEF),
        "community_cooldown_clock_units": u32(b, 0x401BEF),
        "purchase_callee": "0x4014b0",
        "vanilla_callers_of_purchase": [hex(x) for x in callers(a, 0x4014B0)],
        "community_callers_of_purchase": [hex(x) for x in callers(b, 0x4014B0)],
    }

    # AI empty-train/cargo-wait branch.
    facts["empty_dispatch"] = {
        "function": "0x408380",
        "ranges": next(f["ranges"] for f in load_json(
            "docs/evidence/community-106-exe-functions-v1.json")["patched_functions"]
            if f["entry"] == "0x408380"),
        "vanilla_zero_order_flag_store": pattern_count(
            a, 0x408380, 0x408F80, bytes.fromhex("c6422200")),
        "community_set_order_flag_stores": pattern_count(
            b, 0x408380, 0x408F80, bytes.fromhex("0f944222")) +
            pattern_count(b, 0x408380, 0x408F80, bytes.fromhex("0f954222")),
    }

    # Locomotive effect-slot limit and extra ranges.
    facts["locomotive_effects"] = {
        "limit_compare_va": "0x4623f5",
        "vanilla_limit_compare_width": "16-bit immediate compare" if at_va(a, 0x4623F5, 2) == b"\x83\xfd" else "other",
        "community_limit_compare_width": "32-bit immediate compare" if at_va(b, 0x4623F5, 2) == b"\x81\xfd" else "other",
        "vanilla_limit": at_va(a, 0x4623F5, 3)[2],
        "community_limit": struct.unpack("<I", at_va(b, 0x4623F7, 4))[0],
        "vanilla_helper_at_442a40": "fixed-name save scan",
        "community_helper_at_442a40_ranges": next(f["ranges"] for f in load_json(
            "docs/evidence/community-106-exe-functions-v1.json")["patched_functions"]
            if f["entry"] == "0x442a40"),
        "community_effect_range_bounds": [
            hex(u32(b, 0x442A42)), hex(u32(b, 0x442A49)),
            hex(u32(b, 0x442A50)), hex(u32(b, 0x442A57)),
        ],
    }

    # Hidden-production rule predicate and active-record visibility.
    facts["hidden_recipes"] = {
        "rule_predicate_va": "0x412560",
        "vanilla_predicate_reads_32bit_flags_24_28":
            at_va(a, 0x412599, 2) == b"\x8b\x41",
        "community_predicate_uses_bytes_24_25": (
            at_va(b, 0x41259D, 4) == b"\x85\xc0\x74\x06" and
            at_va(b, 0x4125A1, 4) == b"\x80\x79\x24\x00" and
            at_va(b, 0x4125A7, 4) == b"\x80\x79\x25\x00"),
        "active_record_function_va": "0x40fb70",
        "vanilla_active_function_returns_directly": at_va(a, 0x40FB92, 3) == b"\xc2\x04\x00",
        "community_active_function_tests_offset_28": at_va(b, 0x40FB9A, 3) == b"\x33\x42\x28",
        "changed_ranges": next(f["ranges"] for f in load_json(
            "docs/evidence/community-106-exe-functions-v1.json")["patched_functions"]
            if f["entry"] == "0x40fb70"),
    }

    # Track removal guards.
    track_functions = ("0x48e140", "0x48e160", "0x48e180", "0x48e1a0", "0x494fb0",
                       "0x4950f0", "0x4a45f0", "0x4a4ce0", "0x4a5280", "0x4a5fc0",
                       "0x4ae250", "0x4b2580")
    patched = {f["entry"]: f["ranges"] for f in load_json(
        "docs/evidence/community-106-exe-functions-v1.json")["patched_functions"]}
    facts["track_removal"] = {
        "changed_functions": [f for f in track_functions if f in patched],
        "ranges": {f: patched[f] for f in track_functions if f in patched},
        "vanilla_48e140_begins_with_test": at_va(a, 0x48E140, 2) == b"\x85\xc9",
        "community_48e140_begins_with_test": at_va(b, 0x48E140, 2) == b"\x85\xc9",
        "vanilla_48e140_reads_field_206": at_va(a, 0x48E140, 2) == b"\x8b\x81",
        "community_494fb0_adds_helper_call": at_va(b, 0x494FCB, 1)[0] == 0xE8
            and at_va(a, 0x494FCB, 1)[0] != 0xE8,
        "train_stop_text_branch_differs": at_va(a, 0x4AE95B, 16) != at_va(b, 0x4AE95B, 16),
        "resolve_clash_differs": at_va(a, 0x4B25EB, 16) != at_va(b, 0x4B25EB, 16),
    }

    # Scenario extensions: player metadata, report/news fields and dialogs.
    scenario_functions = ("0x437220", "0x473ce0", "0x476140", "0x4c98a0",
                          "0x4d8d50", "0x4d8ea0", "0x4e51f0", "0x4f2ea0")
    facts["scenario_extensions"] = {
        "changed_functions": [f for f in scenario_functions if f in patched],
        "ranges": {f: patched[f] for f in scenario_functions if f in patched},
        "report_cited_address_in_changed_range": any(
            int(row["va"], 16) == 0x4E51F0 for row in
            load_json("docs/evidence/community-106-cited-patch-v1.json")["addresses"]
            if row["differs_itself"]),
    }

    # Controls.
    cited_rows = load_json("docs/evidence/community-106-cited-patch-v1.json")["addresses"]
    cited_set = {row["va"] for row in cited_rows}
    facts["controls"] = {
        "train_speed": {
            "va": "0x4a7c10",
            "in_cited_changed_functions": "0x4a7c10" in cited_set,
            "identical_entry_16_bytes": at_va(a, 0x4A7C10, 16) == at_va(b, 0x4A7C10, 16),
            "reference_label": "Cargo_DeliveryPayment (lead only; contradicted by 1.05 speed use)",
        },
        "track_price": {
            "va": "0x48abf0",
            "in_cited_changed_functions": "0x48abf0" in cited_set,
            "identical_entry_16_bytes": at_va(a, 0x48ABF0, 16) == at_va(b, 0x48ABF0, 16),
        },
        "cargo_selection": {
            "va": "0x47f910",
            "in_cited_changed_functions": "0x47f910" in cited_set,
            "changed_range": next(f["ranges"] for f in load_json(
                "docs/evidence/community-106-exe-functions-v1.json")["patched_functions"]
                if f["entry"] == "0x47f910"),
            "threshold_const_ref_same": at_va(a, 0x47FA54, 6) == at_va(b, 0x47FA54, 6),
            "threshold_const_addr": "0x5c8628",
            "selection_branch_differs": at_va(a, 0x47FCE8, 8) != at_va(b, 0x47FCE8, 8),
            "community_adds_flag_test_after_comparison": (
                at_va(b, 0x47FCF1, 2) == b"\x75\x52" and at_va(a, 0x47FCF1, 2) == b"\x75\x12"),
        },
    }
    return facts


def callers(data, target):
    """Relative call sites in .text that name `target`."""
    out = []
    base = peutil.image_base(data)
    for sec in peutil.sections(data):
        if sec["name"] != ".text":
            continue
        blob = data[sec["raw_offset"]:sec["raw_offset"] + sec["raw_bytes"]]
        start = base + sec["virtual_address"]
        for i in range(len(blob) - 5):
            if blob[i] == 0xE8:
                rel = struct.unpack_from("<i", blob, i + 1)[0]
                if start + i + 5 + rel == target:
                    out.append(start + i)
    return out


def pattern_count(data, start_va, end_va, pattern):
    blob = b""
    off = peutil.va_to_offset(data, start_va)
    end = peutil.va_to_offset(data, end_va)
    if off is None or end is None:
        return 0
    blob = data[off:end]
    return sum(1 for i in range(len(blob) - len(pattern) + 1)
               if blob[i:i + len(pattern)] == pattern)


def address_groups(exec_report):
    """Group the 76 cited addresses into behavioural questions, once each."""
    survey = load_json("docs/evidence/address-survey-v1.json")
    files = survey["evidence"]["files"]
    rows = exec_report["cited_rows"]
    by_function = collections.defaultdict(list)
    for row in rows:
        by_function[row["function"]].append(row)
    group_functions = {
        "save-map-framing": ["0x443a50", "0x444dd0"],
        "rival-timing-dispatch": ["0x4019e0", "0x408380"],
        "production-recipes-timing": ["0x4101e0", "0x412560", "0x42cab0", "0x509d80"],
        "building-city-catalogue": ["0x412d70", "0x412fb0", "0x4235c0"],
        "freight-cargo-market": ["0x41bb40", "0x41cbc0", "0x41eac0", "0x42cb30",
                                 "0x437d20", "0x47f910", "0x4abf00"],
        "locomotive-catalogue-effects": ["0x41d550", "0x4619c0", "0x461f10"],
        "events-rules-effects": ["0x42db20", "0x42e580", "0x430270", "0x430b50", "0x430d70",
                                 "0x4315d0", "0x4317c0", "0x431b20", "0x432130",
                                 "0x4323a0", "0x434aa0", "0x4c98a0", "0x4d8d50",
                                 "0x4d8ea0", "0x4e51f0"],
        "track-removal-connectivity": ["0x426c20", "0x487960", "0x496070",
                                       "0x4a5280", "0x4ae250", "0x4b2580"],
        "company-rivals-territories": ["0x428420", "0x437220", "0x476140"],
        "engine-frame-misc": ["0x439140", "0x464410"],
    }
    group_meta = {
        "save-map-framing": (1, "How do saves and maps identify 9701/9801/9901, and does the fixed-name scan alter the written format word?",
                             "save-map-version-markers"),
        "rival-timing-dispatch": (1, "Do the November/cooldown gates and the cargo-wait branch change rival purchasing and empty dispatch?",
                                  "industry-timing-rival-purchase"),
        "production-recipes-timing": (2, "Do hidden production flags, recipe eligibility and monthly production change what buildings make?",
                                      "hidden-production-recipes"),
        "building-city-catalogue": (2, "Does the 1.06 catalogue/production predicate change city growth, building loading or port/warehouse rules?",
                                    "hidden-production-recipes"),
        "freight-cargo-market": (2, "Do cargo availability, station stocks, selection at $1,500 and loss-making shipment branches change trade?",
                                 "control-cargo-selection"),
        "locomotive-catalogue-effects": (2, "Does the 100-to-129 effect limit, effect lookup or locomotive catalogue alter what can run or be bought?",
                                        "locomotive-effect-limit-and-lookup"),
        "events-rules-effects": (3, "Do event storage, effect dispatch, variable lookup, dialogs and report pages change scenario execution?",
                                 "scenario-extensions-news-status-player"),
        "track-removal-connectivity": (2, "Do the added track-graph and train cleanup guards change what remains after track removal?",
                                       "track-removal-crash-fixes"),
        "company-rivals-territories": (3, "Does company setup, player metadata or territory/track counting change company and rival rules?",
                                       "scenario-extensions-news-status-player"),
        "engine-frame-misc": (4, "Does the main frame or another changed helper affect the simulation or only presentation/development tools?",
                              "scenario-extensions-news-status-player"),
    }
    assigned = set()
    groups = []
    for gid, funcs in group_functions.items():
        priority, question, entry = group_meta[gid]
        addresses = []
        for fn in funcs:
            for row in by_function.get(fn, []):
                if row["va"] in assigned:
                    raise Incomplete(f"address {row['va']} assigned twice")
                assigned.add(row["va"])
                addresses.append({
                    "va": row["va"],
                    "function": row["function"],
                    "function_in_changed_set": row["function"] in
                    {f["entry"] for f in load_json(
                        "docs/evidence/community-106-exe-functions-v1.json")["patched_functions"]},
                    "differs_itself": row["differs_itself"],
                    "catalogue_name": (row.get("catalogue") or {}).get("name"),
                    "catalogue_subsystem": (row.get("catalogue") or {}).get("subsystem"),
                    "cited_in": sorted(files[i] for i in row["cited_in"]),
                })
        if len(addresses) == 0:
            raise Incomplete(f"group {gid} has no cited addresses")
        groups.append({
            "id": gid,
            "priority": priority,
            "question": question,
            "register_entry": entry,
            "addresses": addresses,
            "address_count": len(addresses),
            "function_count": len(funcs),
            "evidence_files": sorted({f for a in addresses for f in a["cited_in"]}),
        })
    all_expected = {row["va"] for row in rows}
    if assigned != all_expected:
        missing = sorted(all_expected - assigned)
        extra = sorted(assigned - all_expected)
        raise Incomplete(f"address groups do not partition the 76 cited addresses; missing={missing} extra={extra}")
    groups.sort(key=lambda g: (g["priority"], g["id"]))
    return {"cited_total": len(all_expected), "grouped": len(assigned),
            "groups": groups, "unassigned": []}


def has_any(text, words):
    low = text.lower()
    return any(word in low for word in words)


def build_report(roots):
    exec_report = executable_report(roots)
    data, summaries = data_report(roots)
    facts = static_facts(roots)

    profiles = []
    for label in PROFILE_ORDER:
        r = roots[label]
        if label == "vanilla-105":
            role = "fidelity target (owner-confirmed GOG 1.05; version inferred from bundled markers, digest recorded)"
            components = ["vanilla 1.05 installation"]
        elif label == "community-106":
            role = "comparison (community 1.06 core patch only)"
            components = ["core patch executable",
                          "Data/PopTopExtraContent core files",
                          "installer leftovers; typed data/maps unchanged from vanilla"]
        else:
            role = "comparison (community 1.06 full components)"
            components = ["same executable/core as community-106",
                          "10 new cargo types, 30 changed + 10 added building files",
                          "changed locomotive catalogue and language file",
                          "added extra content resources"]
        profiles.append({
            "id": label, "role": role,
            "executable": r["executable"], "sha256": r["sha256"], "bytes": r["bytes"],
            "build": r["build"], "pe": r["pe"], "version_resource": r["version_resource"],
            "components": components,
            "markers": summaries[label]["markers"],
        })

    addr = address_groups(exec_report)

    def rec(cls, statement, source, confidence, basis=None):
        row = {"class": cls, "statement": statement, "source": source,
               "confidence": confidence}
        if basis:
            row["basis"] = basis
        return row

    address_function = {a["va"]: a["function"]
                        for g in addr["groups"] for a in g["addresses"]}

    def entry(eid, title, question, sensitivity, cause, observations, records,
              affected_addresses, rust_paths, links, next_tests, open_questions,
              observed_gog, published, observed_community, confidence, cases=None,
              input_desc="installed executable/data files, read statically; no original execution"):
        funcs = sorted({address_function[va] for va in affected_addresses
                        if va in address_function})
        return {
            "id": eid, "title": title, "question": question,
            "cases": cases or [],
            "version_sensitivity": sensitivity,
            "cause": cause,
            "behavioural_delta_confirmed": False,
            "both_build_observations": observations,
            "revision": BASELINE_REVISION,
            "executable_identity": {
                "vanilla-105": roots["vanilla-105"]["sha256"],
                "community-106": roots["community-106"]["sha256"],
                "community-106-full": roots["community-106-full"]["sha256"],
            },
            "components": {
                "vanilla-105": "vanilla",
                "community-106": "core patch",
                "community-106-full": "core patch + full components",
            },
            "input": input_desc,
            "observed_gog_105": observed_gog,
            "published_106_claim": published,
            "observed_community_106": observed_community,
            "observed_result": observed_gog + " | " + observed_community,
            "confidence": confidence,
            "records": records,
            "affected_addresses": affected_addresses,
            "affected_functions": funcs,
            "rust_paths": rust_paths,
            "links": links,
            "next_tests": next_tests,
            "open_questions": open_questions,
        }

    save = facts["save_writer"]
    timing = facts["industry_timing"]
    dispatch = facts["empty_dispatch"]
    loco = facts["locomotive_effects"]
    hidden = facts["hidden_recipes"]
    track = facts["track_removal"]
    scenario = facts["scenario_extensions"]
    controls = facts["controls"]
    cty_family = data["families"]["cargo_types"]
    bca_family = data["families"]["building_behavior_bca"]
    engine_family = data["families"]["engine_types"]
    lang_family = data["families"]["language"]
    map_family = data["families"]["maps"]

    def addresses_for(group_or_entry, function=None):
        out = []
        for g in addr["groups"]:
            for a in g["addresses"]:
                if g["id"] == group_or_entry and (function is None or a["function"] in function):
                    out.append(a)
        return out

    def flat(group, funcs=None):
        return [a["va"] for a in addresses_for(group, funcs)]

    entries = []

    entries.append(entry(
        "save-map-version-markers", "Save and map framing markers",
        "Which version word does 1.05/1.06 write, what selects 9801, and which formats do our readers reject?",
        "different", ["save_map_format", "executable"],
        [
            {"profile": "vanilla-105", "basis": "static_image",
             "result": f"save writer 0x444dd0 calls 0x442a40 and selects {save['vanilla_words'][0]} or {save['vanilla_words'][1]}; 41 current + 2 tutorial 9701 maps"},
            {"profile": "community-106", "basis": "static_image",
             "result": f"save writer writes constant {save['community_word']} (9901) and does not call 0x442a40; no map file changed"},
            {"profile": "community-106-full", "basis": "data_pack",
             "result": "same executable and maps; no 9801/9901 map or save fixture present"},
        ],
        [
            rec("confirmed_observation",
                f"Vanilla 0x444dd0 calls 0x442a40 at 0x444de5 and writes version word {save['vanilla_words'][0]} or {save['vanilla_words'][1]} (0x25e5 or +0x64); community-106 replaces the call with NOPs and writes constant {save['community_word']} (0x26ad).",
                "static bytes of both RT3.exe images; community-106-exe-diff-v1.json",
                "high", "both executable images, one known address each"),
            rec("confirmed_observation",
                f"The 1.05 helper at 0x442a40 scans a collection and compares names against {save['fixed_name_scan_vanilla_pushes']} fixed-name strings near 0x5ca300; in 1.06 that address region is a different effect-id helper and is listed among the 118 changed functions ({save['patched_functions_include_0x442a40']}).",
                "static bytes of both executables; community-106-exe-functions-v1.json",
                "high", "fixed-name count is a static pattern count; names not transcribed"),
            rec("confirmed_observation",
                f"All shipped maps are byte-identical across the three roots: {map_family['total']} maps, versions {map_family['versions']}; version 9801 count {map_family['version_9801_count']}, version 9901 count {map_family['version_9901_count']}.",
                "read-only installation roots; maps manifest",
                "high", "data corpus hashes"),
            rec("published_claim",
                "The community release notes say maps/saves with the new content may carry the new version markers, and installing locomotive components can disrupt existing saves (engines change type / list order).",
                "private installer release notes/changelog (paraphrase; not committed)",
                "published claim, not independently observed in play"),
            rec("external_reference_interpretation",
                "The reference names 0x444dd0 World_SaveGame, 0x442a40 AnyHasFixedName and describes 0x2649 when a fixed name is in use; its image identity is unverified (H1 supported, not established).",
                "OpenRT3 docs/progress.md labels via committed #446 artifacts",
                "lead only"),
            rec("existing_engine_implementation",
                "rt3-kit::save and rt3-kit::map accept only the documented formats (maps 9609/9610/9701; saves version 9701 with all proven sections); unsupported 9801/9901 inputs are refused. A header is never promoted to an executable identity.",
                "crates/rt3-kit/src/save.rs, crates/rt3-kit/src/map.rs, docs/evidence/gmc-save-v1.md, docs/evidence/gmp-format-v1.md",
                "declared parser contract"),
            rec("unresolved_difference",
                "No 1.05 save with a fixed name (9801 path) and no 9801/9901 save or map from either build is available here; the fixed-name trigger, save write/read outcome and whether 1.06 reads 9801/9901 saves are not executed.",
                "missing private fixtures / original execution",
                "unresolved"),
        ],
        flat("save-map-framing"),
        ["crates/rt3-kit/src/save.rs", "crates/rt3-kit/src/map.rs",
         "crates/rt3ctl/src/save_cmd.rs", "crates/rt3ctl/src/sim_cmd.rs"],
        ["#448", "#446", "#435", "#8", "#62",
         "docs/evidence/gmc-save-v1.md", "docs/evidence/gmp-format-v1.md"],
        ["Generate a 1.05 save on each side of the 0x442a40 fixed-name condition (same map/state; one active train matching a fixed name, one not) and record the first 4 save bytes and load result.",
         "Confirm 9801 on 1.05 and 9901 on 1.06; confirm our parser rejects each.",
         "Keep the check out of passing counts until both builds are observed."],
        ["Does 1.06 load an existing 9701/9801 save, and does 9801 reach the 9901 writer?",
         "Is the 0x442a40 fixed-name condition train name, route or city reference in 1.05?"],
        f"0x444dd0 writes 9701/9801 using 0x442a40; 0x442a40 scans fixed names (push-count {save['fixed_name_scan_vanilla_pushes']}).",
        "Release notes say 1.06 saves use the new markers; explicit fixed-name rule is not stated in the public patch notes.",
        f"0x444dd0 writes 9901 unconditionally; 0x442a40 is repurposed as an effect helper.",
        "high for static bytes; low for run-level save/load compatibility",
        cases=["F0c-save-map-framing"]))

    entries.append(entry(
        "industry-timing-rival-purchase", "Rival industry purchase timing",
        "Does removing the November gate and cooldown let an eligible rival buy industry outside Nov–Dec?",
        "different", ["executable"],
        [
            {"profile": "vanilla-105", "basis": "static_image",
             "result": f"AI_CompanyTurn 0x4019e0 gates 0x4014b0 with month branch displacement 0x{timing['vanilla_month_branch_disp']:02x} and cooldown {timing['vanilla_cooldown_clock_units']} (0x{timing['vanilla_cooldown_clock_units']:x})"},
            {"profile": "community-106", "basis": "static_image",
             "result": f"branch displacement 0x{timing['community_month_branch_disp']:02x} falls through; cooldown immediate {timing['community_cooldown_clock_units']}"},
            {"profile": "community-106-full", "basis": "static_image", "result": "same executable"},
        ],
        [
            rec("confirmed_observation",
                f"Both images have one call site to 0x4014b0 at {timing['vanilla_callers_of_purchase']}; vanilla guards it with a month branch at 0x401bdf (disp 0x{timing['vanilla_month_branch_disp']:02x}) and a {timing['vanilla_cooldown_clock_units']}-unit (0x{timing['vanilla_cooldown_clock_units']:x}) clock addition at 0x401bef.",
                "static disassembly of both RT3.exe images",
                "high", "same call site and byte differences in both images"),
            rec("confirmed_observation",
                "Community 1.06 changes only those guard bytes in 0x4019e0: the month branch displacement becomes 0 (falls through) and the cooldown addition becomes 0; the purchase call and the clock-save field remain.",
                "community-106-exe-functions-v1.json ranges 0x401bdf and 0x401bf0..0x401bf1; static disassembly",
                "high", "both images"),
            rec("published_claim",
                "Community release notes: the AI may now purchase industry at any time (not only November/December).",
                "private installer release notes (paraphrase)",
                "published claim"),
            rec("external_reference_interpretation",
                "Reference catalogue names 0x4019e0 AI_CompanyTurn and 0x4014b0 an industry purchase path; treated as navigation labels only.",
                "OpenRT3 docs/progress.md via committed #446 artifacts", "lead only"),
            rec("existing_engine_implementation",
                "Engine rivals currently buy industry only through the player-style rules and do not implement the rival industry purchase decision (state in rivals-v1.md / rivals-building-v1.md Not built).",
                "crates/engine/src/rivals.rs, crates/engine/src/session/rivals.rs, docs/evidence/rivals-v1.md",
                "declared repository gap"),
            rec("unresolved_difference",
                "No rival-enabled save or original execution is present to compare a June/July vs November month with cash, stations and cooldown held constant; alternate purchase paths callers were checked statically (only 0x401bf9 calls 0x4014b0 in both images), not in play.",
                "missing private save fixtures / original execution", "unresolved"),
        ],
        flat("rival-timing-dispatch", ["0x4019e0"]),
        ["crates/engine/src/rivals.rs", "crates/engine/src/session/rivals.rs",
         "crates/rt3-kit/src/companies/rival.rs", "crates/engine/src/industry.rs"],
        ["#448", "#443", "#444", "docs/evidence/rivals-v1.md",
         "docs/evidence/rivals-building-v1.md", "docs/evidence/industry-ownership-v1.md"],
        ["On an isolated 1.05 copy, start a rival-enabled scenario (e.g. Eastern Canada) with an eligible rival, cash >$300k, two stations, no recent purchase; save before November and mid-November with all other inputs equal; compare whether 0x4014b0 / industry ownership changes.",
         "Repeat on community-106 with the same input save; compare purchase month and resulting industry ownership.",
         "Record the first differing month, the selected industry and the ledger entries; do not attribute a difference to timing until cooldown and candidate set match."],
        ["What does 0x3b100 clock units equal in game months/days?",
         "Are there other AI purchase paths outside 0x4019e0 (events, scenario setup)?",
         "Does the November gate apply to industry only or also to the second-track branch?"],
        f"At 0x4019e0 the month branch at 0x401bdf has displacement 0x{timing['vanilla_month_branch_disp']:02x} and the 0x401bef addition is 0x{timing['vanilla_cooldown_clock_units']:x}; only 0x401bf9 calls 0x4014b0.",
        "AI may purchase industry at any time (release notes).",
        f"Month branch displacement 0x{timing['community_month_branch_disp']:02x} and cooldown addition {timing['community_cooldown_clock_units']}; call site unchanged.",
        "high static rule delta; unverified in play",
        cases=["F0c-industry-timing"]))

    entries.append(entry(
        "empty-train-dispatch", "Rival empty-train dispatch and cargo waiting",
        "Does the changed order-builder branch make some AI trains wait for cargo or reduce empty dispatch?",
        "unresolved", ["executable", "unknown"],
        [
            {"profile": "vanilla-105", "basis": "static_image",
             "result": f"0x408380 changed-range count {len(dispatch['ranges'])}; one zero store pattern c6422200 in range ({dispatch['vanilla_zero_order_flag_store']})"},
            {"profile": "community-106", "basis": "static_image",
             "result": f"same ranges; setcc stores to +0x22 count {dispatch['community_set_order_flag_stores']}"},
            {"profile": "community-106-full", "basis": "static_image", "result": "same executable"},
        ],
        [
            rec("confirmed_observation",
                f"Community changes 0x408380 Company_PickTrainOrder over {len(dispatch['ranges'])} ranges: {dispatch['ranges']}; both images keep the year-constant table and route selection around it.",
                "community-106-exe-functions-v1.json; static disassembly both images",
                "high for ranges; medium for field meaning"),
            rec("confirmed_observation",
                f"Within 0x408380 the vanilla image stores 0 to order field +0x22 ({dispatch['vanilla_zero_order_flag_store']} matching pattern(s)); the community image contains {dispatch['community_set_order_flag_stores']} conditional setcc store(s) to +0x22 instead, plus a branch on a caller/argument flag.",
                "static disassembly both images",
                "medium (field named by static offset, semantics inferred)"),
            rec("published_claim",
                "Community release notes: the AI will not run empty trains as often; the patch source comments say some AI trains wait for cargo.",
                "private installer release/change notes (paraphrase)",
                "published claim"),
            rec("external_reference_interpretation",
                "Reference names 0x408380 Company_PickTrainOrder and 0x408f70 etc. as AI train selection; labels only.",
                "OpenRT3 docs/progress.md via #446", "lead only"),
            rec("existing_engine_implementation",
                "Engine rivals choose trains and routes in engine::rivals / builders and do not implement a minimum-load wait branch; cargo loading threshold lives in carriage.rs.",
                "crates/engine/src/rivals.rs, crates/engine/src/carriage.rs, docs/evidence/train-cargo-v1.md",
                "declared repository implementation"),
            rec("unresolved_difference",
                "The static branch difference is confirmed, but whether and when it prevents an empty dispatch is not; the meaning of the source flag and +0x22 field is not fully established, and no original run is available.",
                "needs controlled 1.05/1.06 rival runs", "unresolved"),
        ],
        flat("rival-timing-dispatch", ["0x408380"]),
        ["crates/engine/src/rivals.rs", "crates/engine/src/builders.rs",
         "crates/engine/src/carriage.rs", "crates/engine/src/session/builders.rs"],
        ["#448", "#443", "#442", "docs/evidence/rivals-v1.md",
         "docs/evidence/rivals-building-v1.md", "docs/evidence/train-cargo-v1.md"],
        ["Trace one rival train-order decision in 1.05 with eligible cargo and in 1.06 with the same save/seed; record the selected route, cars, and whether an empty departure occurs.",
         "Separate empty dispatch from ordinary cargo threshold (keep the $1,500 cargo threshold control fixed) and route selection.",
         "Check alternate AI purchase/wait paths and the caller argument bit before attributing empty dispatch to one condition."],
        ["What are the meanings of order fields +0x22 and +0x23 in 1.05?",
         "Does the changed branch apply to human companies or only AI?",
         "Does the same save state on both builds dispatch the same train when cargo exists?"],
        f"One zero store to +0x22 at 0x408d4f; branch differences in 0x408380; year table present in both.",
        "AI trains do not run empty as often; some wait for cargo.",
        f"Conditional setcc stores to +0x22 ({dispatch['community_set_order_flag_stores']}); same year table and call structure.",
        "medium static difference; behavioural effect unverified",
        cases=["F0c-empty-trains"]))

    entries.append(entry(
        "locomotive-effect-limit-and-lookup", "Locomotive effect slots, lookup and catalogue changes",
        "Does the 100-to-129 limit or new effect lookup change which locomotives can be used/sold, separately from component data?",
        "different", ["executable", "data"],
        [
            {"profile": "vanilla-105", "basis": "static_image",
             "result": f"0x4623f5 compares against {loco['vanilla_limit']} ({loco['vanilla_limit_compare_width']}); 66 loco records; 0x442a40 is fixed-name scan"},
            {"profile": "community-106", "basis": "static_image",
             "result": f"compare against {loco['community_limit']} ({loco['community_limit_compare_width']}); same 66 loco records; 0x442a40 repurposed"},
            {"profile": "community-106-full", "basis": "data_pack",
             "result": f"85 .lco records ({len(engine_family['full_lco_removed'])} removed, {len(engine_family['full_lco_added'])} added; {engine_family['full_lco_replaced_count']} replaced names)"},
        ],
        [
            rec("confirmed_observation",
                f"The limit compare at 0x4623f5 is against {loco['vanilla_limit']} (0x{loco['vanilla_limit']:x}) in vanilla and {loco['community_limit']} (0x{loco['community_limit']:x}) in community; the changed range is 0x4623f5..0x4623fd.",
                "static disassembly both images; community-106-exe-functions-v1.json",
                "high", "both executable images"),
            rec("confirmed_observation",
                f"Community adds effect-id conversion helpers at 0x442a40 with range bounds {', '.join(loco['community_effect_range_bounds'])}, where vanilla had the fixed-name save scan.",
                "static disassembly both images; changed range 0x442a40..0x442b9a",
                "high for constants, medium for mapping to effect slots"),
            rec("confirmed_observation",
                f"Typed data: 1.05 and minimal 1.06 hold the same 66 .lco and 145 .car files byte for byte ({engine_family['lco_minimal_105_106_equal']}, {engine_family['car_minimal_105_106_equal']}); full adds 19 replacement locomotive sets and new records, 38 .lco added/19 removed, 52 .car added/19 removed. 1.05 records themselves do not use 1.06's hidden recipe flags.",
                "Data/EngineTypes manifests and parsed records",
                "high for file counts and equality; replacement semantics open"),
            rec("published_claim",
                "Community release notes/source changes: eventable locomotive limit raised from 100 to 129; special Coast-to-Coast ordering removed; installing/uninstalling locomotive components can disrupt existing saves (engines change type, list partly/randomly changes).",
                "private installer release notes/changelog (paraphrase)",
                "published claim; save disruption unverified"),
            rec("external_reference_interpretation",
                "Reference names 0x4619c0 Obj_EffectScale, 0x461f10 EngineTypes_Load, 0x41d550 CarType_Available; labels only and its build identity is unverified.",
                "OpenRT3 docs/progress.md via #446", "lead only"),
            rec("existing_engine_implementation",
                "rt3-kit::typed parses Locomotive/CarType and rules; engine::market applies sale years and prices; engine::pull uses engine attributes. Event variable/effect slots are not the same list as the 1.05/1.06 100/129 table and no merge/install profile is selected by engine code.",
                "crates/rt3-kit/src/typed.rs, crates/rt3-kit/src/locomotives.rs, crates/engine/src/market.rs, crates/engine/src/pull.rs",
                "declared implementation; no profile switch"),
            rec("unresolved_difference",
                "The 101st..129th locomotive effect-slot behaviour, lookup order and save disruption were not exercised; the 1.05 records remain the reference and the 1.06 full replacements are component data, not a new 1.05 rule.",
                "needs isolated full-component run and a save with >100 slots / 19 replaced types",
                "unresolved"),
        ],
        flat("locomotive-catalogue-effects"),
        ["crates/rt3-kit/src/typed.rs", "crates/rt3-kit/src/locomotives.rs",
         "crates/engine/src/market.rs", "crates/engine/src/pull.rs"],
        ["#448", "#440", "#442", "#444", "docs/evidence/locomotives-on-sale-v1.md",
         "docs/evidence/train-movement-v1.md", "docs/evidence/typed-formats-v1.md"],
        ["Compare the 1.05 66-loco table and the 1.06 full 85-loco table on the same save-free map start: on-sale set, lookup order by filename vs display name, effect 241..351 mapping, and first rejected type.",
         "Install >100 loco effect records synthetically/privately in a disposable 1.06 environment to test the 129 limit; never write into RT3_HOME.",
         "Trace a save created with 1.05 full 66-loco set then opened after the full component install; record type changes/random list."],
        ["Which lookup key (filename, internal ID, display name) decides order in 1.05 vs 1.06?",
         "Do the 19 replacement records change stats or only filename/case?",
         "What is the exact boundary under the 129 limit?"],
        f"Limit compare {loco['vanilla_limit']} at 0x4623f5; 66 .lco/145 .car; 0x442a40 is the fixed-name save scan.",
        "Effect limit 100 -> 129; Coast-to-Coast ordering mixed; component install can disrupt saves.",
        f"Limit compare {loco['community_limit']} at 0x4623f5; 0x442a40 effect helper; full has 85 .lco/178 .car with 19 old records removed and 38 added.",
        "high for static constants and data counts; medium for catalogue lookup",
        cases=["F0c-locomotive-effects"]))

    entries.append(entry(
        "hidden-production-recipes", "Hidden production flags and recipe records",
        "Does the 1.06 hidden-production flag (offset 40 = 2) change factory production, and is it a data extension or a 1.05 rule?",
        "different", ["data", "executable"],
        [
            {"profile": "vanilla-105", "basis": "data_pack",
             "result": f"67 .bca / {bca_family['rules']['vanilla-105']} rules; offset-40 value 2 count 0; offset-40 nonzero count 0"},
            {"profile": "community-106", "basis": "data_pack",
             "result": f"same 67 .bca / {bca_family['rules']['community-106']} rules as vanilla (byte-for-byte); offset-40 value 2 count 0"},
            {"profile": "community-106-full", "basis": "data_pack_and_static_image",
             "result": f"77 .bca / {bca_family['rules']['community-106-full']} rules; {bca_family['hidden_rule_summary']['count']} rules carry offset-40 value 2; predicate bytes +0x24/+0x25 checked"},
        ],
        [
            rec("confirmed_observation",
                f"1.05 and minimal 1.06 .bca data are identical: 67 files, {bca_family['rules']['vanilla-105']} rules, no nonzero rule flag at +0x24 or +0x28. Full adds 10 .bca files and changes 30, reaching {bca_family['rules']['community-106-full']} rules.",
                "Data/BuildingTypes manifests and parsed .bca records",
                "high", "data corpus all three roots"),
            rec("confirmed_observation",
                f"{bca_family['hidden_rule_summary']['count']} rules in full 1.06 carry value 2 at rule offset 40 (file +0x28) and no other nonzero value; all are demand-only inputs named {', '.join(bca_family['hidden_rule_summary']['input_names'])} (0.1/year) in {len(bca_family['hidden_rule_summary']['files'])} files; none exist in 1.05 or minimal 1.06.",
                "parsed .bca records; no original bytes emitted",
                "high", "both builds' data"),
            rec("confirmed_observation",
                f"In vanilla 0x412560 reads 32-bit flags +0x24 and +0x28; community changes the predicate window at 0x412599..0x4125ae to byte checks at +0x24/+0x25, and changes the active-record check at 0x40fb70 to test offset +0x28 (changed range {hidden['changed_ranges'][0]}).",
                "static disassembly both images; community-106-exe-functions-v1.json",
                "high for offsets/booleans; medium for the word hidden"),
            rec("published_claim",
                "Community release notes: buildings can now have hidden production chains by setting offset 40 in a production record to 2; several existing buildings gain new cargo recipes; some new building chains are placeholders.",
                "private installer release notes/changelog (paraphrase)",
                "published claim"),
            rec("external_reference_interpretation",
                "Reference calls 0x4101e0 Industry_Produce and 0x412560 Vehicle_Available (a label our evidence already treats cautiously); labels only.",
                "OpenRT3 docs/progress.md via #446", "lead only"),
            rec("existing_engine_implementation",
                "rt3-kit::recipes parses .bca rules (kind, loads, inputs, years, activities); engine::freight runs production/demand. Existing docs record the two upgrade-only flags as 0 in all 99 vanilla rules; hidden offset-40 rule is not modelled and no 1.06 profile is selected.",
                "crates/rt3-kit/src/recipes.rs, crates/engine/src/freight/works.rs, crates/rt3-kit/src/industry.rs, docs/evidence/industry-recipes-v1.md",
                "declared implementation"),
            rec("unresolved_difference",
                "Whether offset-40=2 hides a recipe from menus, skips it in production, marks it hidden only visually, or changes upgrade eligibility is not established at runtime; the 1.05 result is defined by 1.05 data/executable and must not use full 1.06 recipes.",
                "needs controlled 1.05/1.06 production run and original editor observation",
                "unresolved"),
        ],
        flat("production-recipes-timing") + flat("building-city-catalogue"),
        ["crates/rt3-kit/src/recipes.rs", "crates/rt3-kit/src/typed.rs",
         "crates/engine/src/freight/works.rs", "crates/engine/src/industry.rs"],
        ["#448", "#440", "#393", "docs/evidence/industry-recipes-v1.md",
         "docs/evidence/industry-ownership-v1.md", "docs/evidence/freight-movement-v1.md"],
        ["On 1.05 with vanilla 67 .bca files, confirm the 99-rule production table and that no rule has offset +0x28=2; on full 1.06 identify hidden recipes by comparing menu/status and production for one factory (e.g. a mill with a hidden machinery demand).",
         "Hold year, stock, inputs and building size fixed; compare demand/output with and without offset 40=2 in a synthetic fixture.",
         "Keep component-dependent .bca changes separate from executable rule changes."],
        ["What exactly does offset 40=2 mean in the original 1.06 UI vs simulation?",
         "Do the +0x24/+0x25 byte checks in 1.06 alter upgrade-only semantics for vanilla rules?",
         "Which 1.05 building files are changed vs added in full, and do any existing 1.05 recipes change?"],
        f"99 rules across 67 .bca; flags +0x24/+0x28 all zero; predicate reads 32-bit +0x24/+0x28.",
        "Hidden buildings' production chains by setting offset 40 in a production record to 2; several buildings modified for new cargoes.",
        f"{bca_family['rules']['community-106-full']} rules across 77 .bca; {bca_family['hidden_rule_summary']['count']} rules offset 40=2; predicate uses bytes +0x24/+0x25 and active check tests +0x28.",
        "high data/code difference; behavioural meaning unresolved",
        cases=["F0c-hidden-recipes"]))

    entries.append(entry(
        "track-removal-crash-fixes", "Track removal guards and resulting connectivity",
        "Do the community track-graph and train cleanup changes alter what remains after track removal, or only guard crashes?",
        "unresolved", ["executable", "unknown"],
        [
            {"profile": "vanilla-105", "basis": "static_image",
             "result": f"{len(track['changed_functions'])} of 12 track-removal-related functions changed; 1.05 lacks null check at 0x48e140 start"},
            {"profile": "community-106", "basis": "static_image",
             "result": "adds null tests/helper calls in 0x48e140/0x48e160/0x48e180/0x494fb0/0x4950f0/0x4a52... and train stop text branch"},
            {"profile": "community-106-full", "basis": "static_image", "result": "same executable; maps identical"},
        ],
        [
            rec("confirmed_observation",
                f"{len(track['changed_functions'])} of 12 selected track/route/train-removal functions are among the 118 changed functions with ranges {track['ranges']}.",
                "community-106-exe-functions-v1.json; static disassembly both images",
                "high for function/range list"),
            rec("confirmed_observation",
                f"At 0x48e140 vanilla lacks a leading input test and directly reads field 0x206 ({not track['vanilla_48e140_begins_with_test'] and track['vanilla_48e140_reads_field_206']}); community begins with a test that can return early ({track['community_48e140_begins_with_test']}). Similar guards appear in 0x48e160/0x48e180; at 0x494fcb community calls a helper where vanilla does not ({track['community_494fb0_adds_helper_call']}); Trains_ResolveClash 0x4b2580 and Train_ProcessStop 0x4ae250 also differ.",
                "static disassembly both images",
                "high for booleans; medium for purpose"),
            rec("published_claim",
                "Community release notes/changelog say several crashes when bulldozing/destroying track were fixed (including 'destroy track' coredump and crash when handling limited track amounts).",
                "private installer release notes/changelog (paraphrase)",
                "published claim"),
            rec("external_reference_interpretation",
                "Reference names 0x4b2580 Trains_ResolveClash, 0x4ae250 Train_ProcessStop, 0x4a5280 Route_Find and track node helpers; labels only.",
                "OpenRT3 docs/progress.md via #446", "lead only"),
            rec("existing_engine_implementation",
                "Engine implements take-down orders, connectivity/branch recomputation and train waiting in track/takedown.rs and session/takedown.rs; existing taking-down-v1.md declares the original keeps trains standing when no route remains and no event is judged on removal.",
                "crates/engine/src/track/takedown.rs, crates/engine/src/session/takedown.rs, crates/engine/src/session/ways.rs, docs/evidence/taking-down-v1.md",
                "declared implementation"),
            rec("unresolved_difference",
                "No disposable 1.05/1.06 save or original run is available here; whether the guards change connectivity/cleanup outcome or only avoid crashes, and whether the 1.05 crash path is reachable in normal play, is not established.",
                "needs disposable fixtures and original execution", "unresolved"),
        ],
        flat("track-removal-connectivity"),
        ["crates/engine/src/track/takedown.rs", "crates/engine/src/session/takedown.rs",
         "crates/engine/src/session/ways.rs", "crates/engine/src/track.rs",
         "crates/rt3ctl/examples/taking_down.rs"],
        ["#448", "#442", "#425", "#142", "#353", "docs/evidence/taking-down-v1.md",
         "docs/evidence/track-laying-rules-v1.md", "docs/evidence/track-structures-v1.md"],
        ["Create disposable copies of one 1.05 save with a junction/bridge/tunnel and one train each way; bulldoze a piece and a whole line with the same coordinates in 1.05 and 1.06.",
         "Record remaining track graph components, station links, train stops/state, goods and ledger; compare with the Rust take-down check on the same fixture.",
         "Repeat with a route-recomputation edge case (bridge ramp / station-adjacent piece) and with a track-limit map to probe crash paths; never write to RT3_HOME."],
        ["Which changed guard, if any, is reachable from ordinary bulldozing vs only crash recovery?",
         "Does a train with no remaining stop keep its stops in 1.05 and lose them in 1.06?",
         "Does removal alter connectivity/refund/ledger accounting or only crash survival?"],
        "0x48e140 begins with a direct field read (no input test) in 1.05; 0x4ae95b/track graph functions differ; no run.",
        "Several track-destruction/bulldoze crash fixes; 1.05 still has some crashes.",
        f"Null tests at 0x48e140/60/80 and helper calls at 0x494fb0/0x4950f0; {len(track['changed_functions'])} related changed functions.",
        "high static guards; low behavioural attribution",
        cases=["F0c-track-removal"]))

    entries.append(entry(
        "scenario-extensions-news-status-player", "Scenario extensions: player metadata, report pages and newspaper overrides",
        "Do 1.06's extended event/report fields and player metadata change scenario execution or only editor/UI presentation?",
        "unresolved", ["executable", "configuration", "unknown"],
        [
            {"profile": "vanilla-105", "basis": "static_image_and_data",
             "result": "0x4e51f0 EventPanel_Draw cited address lies inside a changed range; maps all 9701 byte-identical; no 9901 scenario map"},
            {"profile": "community-106", "basis": "static_image",
             "result": "changed player setup 0x437220/0x476140, news 0x473ce0, report/dialog 0x4e51f0/0x4c98a0/0x4d8d50/0x4d8ea0/0x4f2ea0; map corpus unchanged"},
            {"profile": "community-106-full", "basis": "data_pack",
             "result": "maps and configuration still unchanged; language adds 49 ids; no map uses 9901"},
        ],
        [
            rec("confirmed_observation",
                f"All {map_family['total']} shipped maps are byte-identical across roots and only versions {map_family['versions']} exist; no 9801/9901 scenario map exists. Of the selected extension functions, changed ranges are {scenario['ranges']}.",
                "map manifest; community-106-exe-functions-v1.json",
                "high", "both builds' data and bytes"),
            rec("confirmed_observation",
                f"The cited 0x4e51f0 address lies inside a changed byte range ({scenario['report_cited_address_in_changed_range']}); 0x4e51f0 EventPanel_Draw, 0x4f2ea0 Newspaper_Fill, 0x473ce0 News_Init, 0x4d8d50/0x4d8ea0 RulesDialog_Store/Rule, 0x4c98a0 Dialog_RunMessage and player setup 0x437220/0x476140 are changed functions.",
                "static diff and cited-patch join",
                "high for ranges; medium for UI vs simulation separation"),
            rec("published_claim",
                "Community release notes: override a newspaper's tertiary headline, title/name, price and/or date via event choice fields; extend status report to six pages; alter player names/portraits/descriptions; scenario-accessible version value; extended effects/operators/variables, temporary durations, economy/weather controls and lightning magnitude.",
                "private installer release/changelog notes (paraphrase)",
                "published claims; not all independently attributed per address"),
            rec("external_reference_interpretation",
                "Reference labels 0x4e51f0 EventPanel_Draw, 0x473ce0 News_Init, 0x4c98a0 Dialog_RunMessage, 0x4f2ea0 Newspaper_Fill, 0x4d8d50/0x4d8ea0 RulesDialog_Store/Rule, 0x437220 World_SetupPlayers, 0x476140 Player_Init; labels only.",
                "OpenRT3 docs/progress.md via #446", "lead only"),
            rec("existing_engine_implementation",
                "Engine implements scenario event conditions/effects and rules (engine::effects, engine::rules, rt3-kit::events, rt3-kit::players); scenario-effects-v1.md lists effects not yet applied and declares new games judged by own rules; no 1.06 scenario extension/profile is enabled.",
                "crates/engine/src/effects.rs, crates/engine/src/rules.rs, crates/engine/src/session/events.rs, crates/rt3-kit/src/events/, crates/rt3-kit/src/players.rs, docs/evidence/scenario-effects-v1.md",
                "declared implementation"),
            rec("unresolved_difference",
                "No shipped map exercises 1.06-only newspaper/status fields at 9901 and no controlled 1.05/1.06 scenario run is available; scenario extension semantics, save persistence and effect timing beyond the static changed ranges remain open.",
                "needs 1.05 vs 1.06 scenario run with authored event fixtures",
                "unresolved"),
        ],
        flat("events-rules-effects") + flat("company-rivals-territories") + flat("engine-frame-misc"),
        ["crates/engine/src/effects.rs", "crates/engine/src/rules.rs",
         "crates/engine/src/session/events.rs", "crates/rt3-kit/src/events/",
         "crates/rt3-kit/src/players.rs", "crates/rt3play/src/news.rs"],
        ["#448", "#445", "#397", "#362", "docs/evidence/scenario-effects-v1.md",
         "docs/evidence/scenario-events-v1.md", "docs/evidence/scenario-rules-v1.md"],
        ["Author a disposable event fixture exercising a newspaper override, a six-page status report and a player description/name edit; run on 1.05 and 1.06 with identical scenario/date and record displayed fields, saved fields and side effects.",
         "Separate event execution (conditions/effects) from presentation (reports/news/dialogs/player metadata); compare ledger/objective/game state and save round trip.",
         "Repeat on a shipped 9701 scenario to confirm no unintended behavior change from 1.05."],
        ["Which extended fields are actually stored in the event/newspaper/player objects in 1.05 vs 1.06?",
         "Do any shipped maps have nonempty choice fields that become overrides in 1.06?",
         "Does the 1.06 status-page extension affect simulation or only ledger drawing?"],
        f"All {map_family['total']} maps 9701/legacy identical; no 9901 map; changed ranges in reports/news/player/rules functions.",
        "Newspaper overrides, six status pages, player metadata, upcoming/extended effects and weather/economy controls.",
        f"{len(scenario['changed_functions'])} selected extension functions changed; 0x4e51f0 address itself in changed range; maps/config unchanged; language +{len(lang_family['full_added_ids'])} ids in full.",
        "medium static ranges; low for scenario semantics",
        cases=["F0c-scenario-extensions"]))

    # Controls.
    entries.append(entry(
        "control-train-speed", "Control: train speed and 0x4a7c10",
        "Is the speed formula at 0x4a7c10 shared between builds, and what is its external label?",
        "likely_shared", ["executable"],
        [
            {"profile": "vanilla-105", "basis": "static_image",
             "result": f"0x4a7c10 not in cited changed functions; entry 16 bytes identical={controls['train_speed']['identical_entry_16_bytes']}; existing evidence reads speed formula"},
            {"profile": "community-106", "basis": "static_image",
             "result": "same entry bytes; changed callees 0x4ae250/0x518140 noted by #446, so caller context not identical"},
        ],
        [
            rec("confirmed_observation",
                f"0x4a7c10 is not in the 76 cited addresses inside changed functions ({controls['train_speed']['in_cited_changed_functions']}); its first 16 bytes match across the two images ({controls['train_speed']['identical_entry_16_bytes']}). Matching bytes/address do not prove whole-function equivalence when callees/data differ.",
                "community-106-cited-patch-v1.json; static bytes both images",
                "high for the checked scope"),
            rec("confirmed_observation",
                "Existing 1.05 evidence reads 0x4a7c10 as speed = top * 0.98^(over/50) with age term and doubling flag, used by 0x4b0310 as a speed. #446 records changed callees 0x4ae250 (train stop) and 0x518140 (bit test flags only) on 0x4b0310.",
                "docs/evidence/train-movement-v1.md; docs/evidence/executable-identity-v1.md",
                "high static reading"),
            rec("external_reference_interpretation",
                "The reference labels 0x4a7c10 a cargo delivery payment and calls it in a speed calculation; the label contradicts 1.05 speed evidence and is wrong for the 1.05 code. Its image identity remains unverified.",
                "OpenRT3 docs/progress.md via #446", "lead only; rejected as a rule label"),
            rec("existing_engine_implementation",
                "Engine pull/speed implementation lives in engine::pull and session/pull.rs, using locomotive fields from rt3-kit and exact arithmetic; train-movement-v1.md is the rule specification.",
                "crates/engine/src/pull.rs, crates/engine/src/session/pull.rs, crates/engine/src/exact.rs, docs/evidence/train-movement-v1.md",
                "declared implementation"),
            rec("unresolved_difference",
                "No controlled train-speed run on both builds is available; callee/data differences could change inputs or outputs even where the formula bytes match.",
                "needs original run on straight/grade/bend fixtures", "unresolved"),
        ],
        ["0x4a7c10"],
        ["crates/engine/src/pull.rs", "crates/engine/src/session/pull.rs",
         "crates/rt3-kit/src/locomotives.rs", "crates/engine/src/exact.rs"],
        ["#448", "#442", "#446", "docs/evidence/train-movement-v1.md",
         "docs/evidence/executable-identity-v1.md"],
        ["On 1.05 and 1.06, run the same single-train fixture over a level straight, a grade and a bend; compare speed at declared times/positions.",
         "Hold locomotive record, consist, age, load and water fixed; separate formula agreement from changed stop/collection callees.",
         "Record the label mismatch as external-reference interpretation, not a 1.06 behavior change."],
        ["Do changed callees 0x4ae250/0x518140 alter speed observed on a route?",
         "Is the 0.98 exponent/age term identical in 1.05 and 1.06?"],
        "0x4a7c10 is a speed formula; not in changed functions; entry bytes match; existing evidence reads top*0.98^(over/50).",
        "No specific 1.06 train-speed claim in the tested release notes beyond component locomotive changes.",
        "Entry bytes match; #446 finds changed stop and bit-test callees; label in reference contradicted.",
        "high static control; medium for whole-route equivalence",
        cases=[]))

    entries.append(entry(
        "control-track-price", "Control: track price and 0x48abf0",
        "Is the track-price formula at 0x48abf0 shared between builds, and does the changed bit-test callee alter a price?",
        "likely_shared", ["executable", "data"],
        [
            {"profile": "vanilla-105", "basis": "static_image",
             "result": f"0x48abf0 not in cited changed functions; entry 16 bytes identical={controls['track_price']['identical_entry_16_bytes']}; maps/trees identical"},
            {"profile": "community-106", "basis": "static_image",
             "result": "same entry bytes; callee 0x518140 changed flags only per #446; maps/config unchanged"},
        ],
        [
            rec("confirmed_observation",
                f"0x48abf0 is not in the 76 cited addresses inside changed functions ({controls['track_price']['in_cited_changed_functions']}); first 16 bytes match ({controls['track_price']['identical_entry_16_bytes']}); all shipped maps and configuration are byte-identical across roots.",
                "cited-patch join; static bytes; map/config manifests",
                "high for checked scope"),
            rec("confirmed_observation",
                "Existing evidence reads 0x48abf0 as the only price of track (base, fill, grade, structures, double track, trees, electric, effects/economy/company/difficulty) and #446 records one changed callee 0x518140 whose return value is unchanged while flags differ.",
                "docs/evidence/track-laying-rules-v1.md; docs/evidence/executable-identity-v1.md",
                "high static reading"),
            rec("existing_engine_implementation",
                "Engine track pricing is implemented in engine::pieces, laying.rs and prices.rs, with trees in rt3-kit::trees; track-laying-rules-v1.md and locomotives-on-sale-v1.md are the rule specs.",
                "crates/engine/src/pieces.rs, crates/engine/src/laying.rs, crates/engine/src/prices.rs, crates/rt3-kit/src/trees.rs",
                "declared implementation"),
            rec("external_reference_interpretation",
                "Reference labels 0x48abf0 Track_BuildCost; consistent with 1.05 evidence, still a lead label only.",
                "OpenRT3 docs/progress.md via #446", "lead only"),
            rec("unresolved_difference",
                "No controlled quote/actual-debit comparison on both builds is available; changed callees or 1.06 component data could affect other parts of a line quote.",
                "needs original preview/debit fixture on same map/site", "unresolved"),
        ],
        ["0x48abf0"],
        ["crates/engine/src/pieces.rs", "crates/engine/src/laying.rs",
         "crates/engine/src/prices.rs", "crates/rt3-kit/src/trees.rs"],
        ["#448", "#441", "#446", "docs/evidence/track-laying-rules-v1.md",
         "docs/evidence/locomotives-on-sale-v1.md"],
        ["On 1.05 and 1.06 quote the same empty, wooded and occupied site with grade/structure/year/difficulty held constant; compare preview and debit.",
         "Keep the $2,000 building-grid branch unresolved unless reachable.",
         "Do not treat matching address/bytes as proof of whole-price equivalence."],
        ["Does the changed bit-test callee affect any branch in the price formula?",
         "Do full-component building footprints influence track quotes in 1.06?"],
        "0x48abf0 not in changed functions; entry bytes match; maps/trees/config identical; existing price formula documented.",
        "No 1.06 track-price rule claim in the tested release notes.",
        "Entry bytes match; callee 0x518140 changes flags only per #446; data roots differ only in full components.",
        "high static control; medium for whole-function equivalence",
        cases=[]))

    entries.append(entry(
        "control-cargo-selection", "Control: cargo selection, $1,500 threshold and ship-at-loss branch",
        "Does the changed cargo-selection branch alter the $1,500 station pick, and under what condition?",
        "different", ["executable"],
        [
            {"profile": "vanilla-105", "basis": "static_image",
             "result": f"0x47f910 in cited changed functions; threshold constant ref at 0x47fa54 same; selection tail differs={controls['cargo_selection']['selection_branch_differs']}"},
            {"profile": "community-106", "basis": "static_image",
             "result": f"changed range {controls['cargo_selection']['changed_range']}; selection branch differs; adds flag test after comparison={controls['cargo_selection']['community_adds_flag_test_after_comparison']}"},
        ],
        [
            rec("confirmed_observation",
                f"0x47f910 Station_PickCargo is among the 76 cited addresses in changed functions ({controls['cargo_selection']['in_cited_changed_functions']}); the changed range is {controls['cargo_selection']['changed_range']}, after the threshold comparison at 0x47fa54 where the constant reference 0x5c8628 is identical ({controls['cargo_selection']['threshold_const_ref_same']}).",
                "static disassembly both images; community-106-exe-functions-v1.json",
                "high for bytes; medium for semantic rule"),
            rec("confirmed_observation",
                f"The selection tail differs ({controls['cargo_selection']['selection_branch_differs']}); 1.06 adds a test of flag bits after the comparison ({controls['cargo_selection']['community_adds_flag_test_after_comparison']}), in the changed range {controls['cargo_selection']['changed_range']}.",
                "static disassembly both images",
                "high for branch difference; the custom-consist meaning is inferred/published"),
            rec("published_claim",
                "Community source comments describe permitting ship-at-a-loss for custom consists only and disabling station price transmission; release notes mention AI/trains changes and the optional new cargoes/components.",
                "private patch change notes (paraphrase)",
                "published claim"),
            rec("external_reference_interpretation",
                "Reference labels 0x47f910 Station_PickCargo; label only, image identity unverified.",
                "OpenRT3 docs/progress.md via #446", "lead only"),
            rec("existing_engine_implementation",
                "Engine cargo loading and selection is in engine::carriage / freight/load.rs and session/fleet.rs; train-cargo-v1.md documents the $1,500 threshold and station/car rules from 1.05.",
                "crates/engine/src/carriage.rs, crates/engine/src/freight/load.rs, crates/engine/src/session/fleet.rs, docs/evidence/train-cargo-v1.md",
                "declared implementation"),
            rec("unresolved_difference",
                "The default non-loss path may stay the same, but the condition and observed outcome for a loss-making/custom consist at 1.06 were not run; no save fixture at a loss-making stop is present.",
                "needs controlled 1.05/1.06 stop with loss-making cargo and custom consist flag",
                "unresolved"),
        ],
        ["0x47f910"],
        ["crates/engine/src/carriage.rs", "crates/engine/src/freight/load.rs",
         "crates/engine/src/session/fleet.rs", "crates/rt3-kit/src/express.rs"],
        ["#448", "#440", "#442", "#446", "docs/evidence/train-cargo-v1.md",
         "docs/evidence/express-v1.md"],
        ["On both builds, put the same loss-making cargo and a normal cargo at one station with fixed custom-consist setting; compare whether a car is selected at the $1,500 threshold boundary.",
         "Vary the custom-consist bit and station price transmission separately.",
         "Record the selected cargo, car count and pay; do not infer from the changed address alone."],
        ["Exactly which consists set the tested flag at [ebp+9]?",
         "Does station price transmission change prices in 1.06 or only selection?",
         "Does the default player consist see any difference at all?"],
        f"0x47f910 is changed in its tail; $1,500 constant ref at 0x47fa54 identical; selection tail differs={controls['cargo_selection']['selection_branch_differs']}.",
        "Ship-at-a-loss permitted for custom consists only; station price transmission disabled.",
        f"Selection tail differs={controls['cargo_selection']['selection_branch_differs']}; adds flag test={controls['cargo_selection']['community_adds_flag_test_after_comparison']} at changed range {controls['cargo_selection']['changed_range']}.",
        "high static branch delta; behavioural scope unverified",
        cases=[]))

    entries.append(entry(
        "component-data-packs", "Component and data-pack differences (cargoes, buildings, locomotives, language, resources)",
        "Which changes belong to installed 1.06 components rather than executable rules, and what does the 1.05 baseline keep?",
        "different", ["data", "configuration"],
        [
            {"profile": "vanilla-105", "basis": "data_pack",
             "result": f"{cty_family['files']['vanilla-105']} cargo, {bca_family['files']['vanilla-105']} .bca, {engine_family['lco_files']['vanilla-105']} .lco, {lang_family['strings']['vanilla-105']} language strings"},
            {"profile": "community-106", "basis": "data_pack",
             "result": "typed data, map and language files byte-identical to vanilla; only executable and 4 core PopTopExtraContent files added"},
            {"profile": "community-106-full", "basis": "data_pack",
             "result": f"{cty_family['files']['community-106-full']} cargo, {bca_family['files']['community-106-full']} .bca, {engine_family['lco_files']['community-106-full']} .lco, {lang_family['strings']['community-106-full']} language strings"},
        ],
        [
            rec("confirmed_observation",
                f"Minimal community-106 typed data equals vanilla 1.05 byte for byte: cargo={cty_family['minimal_105_106_equal']}, .bca={bca_family['minimal_105_106_equal']}, .lco={engine_family['lco_minimal_105_106_equal']}, maps={map_family['minimal_105_106_equal']}, configuration={data['families']['configuration']['equal_all_roots']}.",
                "read-only installation manifests of all three roots",
                "high", "data hashes both builds"),
            rec("confirmed_observation",
                f"Full adds {len(cty_family['full_added'])} cargo files ({len(cty_family['full_added_names'])} names), changes {len(bca_family['full_changed_files'])} and adds {len(bca_family['full_added_files'])} .bca, changes {len(bca_family['changed_files_with_new_rules'])} files with new rules, adds {len(engine_family['full_lco_added'])} .lco / {len(engine_family['full_car_added'])} .car (removing {len(engine_family['full_lco_removed'])} / {len(engine_family['full_car_removed'])}), adds {len(lang_family['full_added_ids'])} language ids, and adds {len(data['families']['resources']['core_added'])} core + {data['families']['resources']['full_added_count']} extra PopTopExtraContent files.",
                "typed manifests and parsers; install file manifests",
                "high for counts and hashes; medium for gameplay effect"),
            rec("published_claim",
                "Installer components: core patch plus new cargo types, new buildings and existing-building cargo chains, new locomotives and locomotive patches, added documentation/resources; release notes warn locomotive changes can disrupt saves and that new content is optional.",
                "private installer script/release notes (paraphrase)",
                "published claim"),
            rec("existing_engine_implementation",
                "rt3-kit typed readers load CargoTypes/BuildingTypes/EngineTypes from one selected RT3_HOME; engine knows vanilla maps and rules; no profile selection or component-specific data isolation is implemented here. #450/#451 own profile architecture, not this research change.",
                "crates/rt3-kit/src/typed.rs, crates/rt3-kit/src/recipes.rs, crates/rt3ctl/src/boot_cmd.rs, docs/evidence/install-comparison-v1.md",
                "declared implementation boundary"),
            rec("unresolved_difference",
                "Whether each added/changed typed record is reachable, referenced and behaviourally active under the 1.06 executable is not executed; the presence of files is not a behaviour claim, and no 1.05 rule may be inferred from 1.06-only component data.",
                "needs per-category 1.06 run and profile contract (#451/#453/#455)",
                "unresolved"),
        ],
        [],
        ["crates/rt3-kit/src/typed.rs", "crates/rt3-kit/src/recipes.rs",
         "crates/rt3-kit/src/locomotives.rs", "crates/rt3ctl/src/boot_cmd.rs"],
        ["#448", "#440", "#443", "#444", "#445", "#449", "#451",
         "docs/evidence/install-comparison-v1.md", "docs/evidence/typed-formats-v1.md"],
        ["Adopt one component manifest per profile; regression-check that vanilla 1.05 file hashes and loader counts stay fixed.",
         "For each added/changed typed family, exercise one representative record on full 1.06 in a disposable copy.",
         "Keep optional data out of the 1.05 baseline and never infer a 1.06-only feature as a 1.05 regression."],
        ["Which changed .bca records alter 1.05 building behaviour vs add new 1.06 content?",
         "Does the 1.06 full catalogue resolve every new model/texture reference?",
         "Which components belong to Coast-to-Costa/other names in the installer?"],
        f"Vanilla typed/maps/config baseline: {cty_family['files']['vanilla-105']} cargo, {bca_family['files']['vanilla-105']} .bca, {engine_family['lco_files']['vanilla-105']} .lco, {lang_family['strings']['vanilla-105']} language strings.",
        "Installer adds optional cargos, buildings, locomotives, resources; release notes warn of save disruption.",
        f"Minimal 106 data identical to 105; full: {cty_family['files']['community-106-full']} cargo, {bca_family['files']['community-106-full']} .bca, {engine_family['lco_files']['community-106-full']} .lco, {lang_family['strings']['community-106-full']} strings; components are data-scoped, not 1.05 rules.",
        "high for file/data facts; low for playable effect",
        cases=["F0c-locomotive-effects", "F0c-hidden-recipes"]))

    register = {
        "schema": SCHEMA,
        "producer": TOOL,
        "baseline": {
            "repository_revision": BASELINE_REVISION,
            "reference_revision": REFERENCE_REVISION,
            "reference_identity": "unverified; H1 supported not established (executable-identity-v1.md)",
            "version_policy": "GOG 1.05 is the fidelity target; a 1.06-only feature or difference is never a 1.05 regression",
        },
        "definitions": {
            "claim_classes": list(CLASSES),
            "version_sensitivity": {
                "shared": "both builds observed behaviourally to agree (requires controlled observations of both; none claimed here)",
                "likely_shared": "relevant static rules/data agree in both builds; no behavioural run",
                "different": "both builds' static rules/data differ; behaviour not run",
                "unresolved": "changed or insufficient evidence to conclude even the static rule",
            },
            "cause_classes": list(CAUSES),
            "behavioural_delta_rule": "behavioural_delta_confirmed is true only with controlled run observations on both builds; a changed function or matching address is not sufficient",
            "separation": "observed GOG 1.05, published 1.06 claims, external-reference interpretations, existing Rust implementation and unresolved differences are recorded in separate records; sensitivity is independent of cause",
        },
        "profiles": profiles,
        "data_differences": data,
        "executable_differences": {k: v for k, v in exec_report.items() if not k.startswith("_")},
        "static_facts": facts,
        "address_backlog": addr,
        "additional_evidence_addresses": [
            "0x4a7c10", "0x48abf0",
        ],
        "entries": entries,
    }
    errors = validate_register(register)
    if errors:
        raise Incomplete("generated register failed validation: " + "; ".join(errors))
    return register


def validate_register(report, cited_expected=None):
    """Review/check procedure for the register. Returns a list of problems:
    duplicate IDs, missing provenance, unsupported profiles, false equivalence
    or unsupported behavioural claims, and address-partition errors."""
    errors = []
    if report.get("schema") != SCHEMA:
        errors.append(f"schema is not {SCHEMA}")
    if not report.get("producer"):
        errors.append("missing producer")
    profiles = {p.get("id"): p for p in report.get("profiles", [])}
    if len(profiles) != len(report.get("profiles", [])):
        errors.append("duplicate profile id")
    for required in PROFILE_ORDER:
        p = profiles.get(required)
        if not p:
            errors.append(f"missing profile {required}")
            continue
        digest = p.get("sha256")
        if not isinstance(digest, str) or len(digest) != 64 or not all(c in "0123456789abcdef" for c in digest):
            errors.append(f"profile {required}: missing/short sha256")
        elif KNOWN_BUILDS.get(digest) != ("community-106" if required == "community-106-full" else required):
            errors.append(f"profile {required}: executable digest is unrecognized or mislabeled")
        for field in ("role", "components", "pe", "version_resource"):
            if not p.get(field):
                errors.append(f"profile {required}: missing {field}")

    entries = report.get("entries", [])
    ids = set()
    referenced_addresses = set()
    for e in entries:
        eid = e.get("id")
        if not eid:
            errors.append("entry without id")
            continue
        if eid in ids:
            errors.append(f"duplicate entry id {eid}")
        ids.add(eid)
        for field in ("title", "question", "input", "observed_result",
                      "observed_gog_105", "observed_community_106", "confidence",
                      "executable_identity", "components", "revision"):
            if not e.get(field):
                errors.append(f"{eid}: missing {field}")
        sens = e.get("version_sensitivity")
        if sens not in SENSITIVITY:
            errors.append(f"{eid}: invalid version_sensitivity {sens!r}")
        causes = e.get("cause")
        if not isinstance(causes, list) or not causes or any(c not in CAUSES for c in causes):
            errors.append(f"{eid}: invalid cause list")
        obs = e.get("both_build_observations") or []
        obs_profiles = {o.get("profile") for o in obs if isinstance(o, dict)}
        for p in obs_profiles:
            if p not in profiles:
                errors.append(f"{eid}: observation names unsupported profile {p}")
        if sens in ("likely_shared", "different", "shared"):
            if not {"vanilla-105", "community-106"} <= obs_profiles:
                errors.append(f"{eid}: {sens} requires observations of both vanilla-105 and community-106")
        run_profiles = {o.get("profile") for o in obs
                        if isinstance(o, dict) and o.get("basis") == "behavioural_run"}
        if e.get("behavioural_delta_confirmed"):
            if not {"vanilla-105", "community-106"} <= run_profiles:
                errors.append(f"{eid}: behavioural_delta_confirmed requires behavioural runs on both builds")
        elif sens == "shared":
            errors.append(f"{eid}: shared sensitivity requires a confirmed both-build behavioural observation")
        records = e.get("records") or []
        if not records:
            errors.append(f"{eid}: no records (missing provenance)")
        classes_seen = set()
        for r in records:
            cls = r.get("class")
            if cls not in CLASSES:
                errors.append(f"{eid}: invalid record class {cls!r}")
            else:
                classes_seen.add(cls)
            for field in ("statement", "source", "confidence"):
                if not r.get(field):
                    errors.append(f"{eid}: record {cls or '?'} missing {field}")
        if not ({"confirmed_observation", "published_claim", "existing_engine_implementation"} & classes_seen):
            errors.append(f"{eid}: no observation, published claim or engine record")
        # False equivalence: forbidden wording must not be asserted without both-build runs.
        claims = [e.get("observed_result", "")] + [r.get("statement", "") for r in records]
        if any(has_any(c, ("provably equivalent", "proves equivalence", "same behaviour confirmed",
                            "identical behaviour confirmed", "same behavior confirmed",
                            "identical behavior confirmed")) for c in claims):
            if not {"vanilla-105", "community-106"} <= run_profiles:
                errors.append(f"{eid}: false-equivalence wording without both-build observations")
        for path in e.get("rust_paths", []):
            if not isinstance(path, str) or not path:
                errors.append(f"{eid}: invalid rust path")
        if not e.get("rust_paths"):
            errors.append(f"{eid}: missing affected Rust path")
        if not e.get("next_tests"):
            errors.append(f"{eid}: missing next test")
        for va in e.get("affected_addresses", []):
            if not re.fullmatch(r"0x[0-9a-f]{6}", va):
                errors.append(f"{eid}: invalid address {va}")
            referenced_addresses.add(va)

    backlog = report.get("address_backlog") or {}
    groups = backlog.get("groups", [])
    seen = []
    for g in groups:
        if not g.get("question"):
            errors.append(f"address group {g.get('id')}: missing question")
        if g.get("register_entry") not in ids:
            errors.append(f"address group {g.get('id')}: missing register_entry")
        for a in g.get("addresses", []):
            va = a.get("va")
            if not re.fullmatch(r"0x[0-9a-f]{6}", va or ""):
                errors.append(f"address group {g.get('id')}: invalid address {va}")
            if va in seen:
                errors.append(f"duplicate address allocation {va}")
            seen.append(va)
        if g.get("address_count") != len(g.get("addresses", [])):
            errors.append(f"address group {g.get('id')}: address_count mismatch")
    if len(seen) != len(set(seen)):
        errors.append("duplicate addresses in backlog")
    if cited_expected is not None:
        expected = set(cited_expected)
        if set(seen) != expected:
            missing = sorted(expected - set(seen))
            extra = sorted(set(seen) - expected)
            errors.append(f"address backlog does not partition cited addresses (missing={missing[:5]}, extra={extra[:5]})")
    if backlog.get("unassigned"):
        errors.append("address backlog has unassigned addresses")
    allowed = set(seen) | set(report.get("additional_evidence_addresses", []))
    if referenced_addresses - allowed:
        errors.append("entries reference addresses outside the backlog")
    return errors


def write_report(report, out):
    text = json.dumps(report, indent=1, sort_keys=True, ensure_ascii=False) + "\n"
    if out:
        Path(out).write_text(text, encoding="utf-8")
    else:
        sys.stdout.write(text)
    return text


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("--root", action="append", metavar="LABEL=PATH",
                    help="installation root (defaults: RT3_HOME_105, RT3_HOME_106, RT3_HOME_106_FULL)")
    ap.add_argument("--out", help="write the register JSON here")
    ap.add_argument("--check", metavar="FILE", help="compare regenerated register with this file")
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
        defaults = {
            "vanilla-105": env.get("RT3_HOME_105") or env.get("RT3_HOME"),
            "community-106": env.get("RT3_HOME_106"),
            "community-106-full": env.get("RT3_HOME_106_FULL"),
        }
        roots = {k: v for k, v in defaults.items() if v}
    missing = [p for p in PROFILE_ORDER if p not in roots]
    if missing:
        print("version register is incomplete: missing installation root(s): " + ", ".join(missing),
              file=sys.stderr)
        return 1
    unknown = sorted(set(roots) - set(PROFILE_ORDER))
    if unknown:
        print("version register is incomplete: unsupported profile id(s): " + ", ".join(unknown),
              file=sys.stderr)
        return 1
    try:
        identities = {label: profile_root_identity(label, roots[label]) for label in PROFILE_ORDER}
        report = build_report(identities)
        # The committed cited addresses are the guard set for the address partition.
        cited = load_json("docs/evidence/community-106-cited-patch-v1.json")["addresses"]
        errors = validate_register(report, [r["va"] for r in cited])
        if errors:
            raise Incomplete("register validation: " + "; ".join(errors))
    except (Incomplete, OSError, KeyError, ValueError, struct.error) as exc:
        print(f"version register is incomplete: {exc}", file=sys.stderr)
        return 1
    if args.check:
        text = json.dumps(report, indent=1, sort_keys=True, ensure_ascii=False) + "\n"
        held_path = Path(args.check)
        if not held_path.is_file():
            print(f"version register check: missing {args.check}", file=sys.stderr)
            return 1
        held = held_path.read_text(encoding="utf-8")
        if held != text:
            print(f"version register drift: {args.check} differs; run make evidence-regen", file=sys.stderr)
            return 1
    else:
        write_report(report, args.out)
    entries = report["entries"]
    groups = report["address_backlog"]["groups"]
    print(f"entries={len(entries)} addresses={sum(g['address_count'] for g in groups)} "
          f"groups={len(groups)} changed_functions={report['executable_differences']['patched_function_count']} "
          f"status=measured", file=sys.stderr)
    return 0


if __name__ == "__main__":
    sys.exit(main())

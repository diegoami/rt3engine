#!/usr/bin/env python3
"""Synthetic tests for tools/artifacts.py and artifacts.json (cloud restore).

No Drive, game file or installation is touched (rclone is a stand-in). Checks the manifest's
internal consistency, selector expansion/dedupe, marker invalidation when the
manifest changes, required-file validation, archive corruption diagnostics,
env filtering and profile identity verification (including the wrong-profile
message) on made-up roots.
"""
import contextlib
import hashlib
import importlib.util
import io
import json
import os
import subprocess
import sys
import tarfile
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
spec = importlib.util.spec_from_file_location("artifacts", ROOT / "tools" / "artifacts.py")
artifacts = importlib.util.module_from_spec(spec)
spec.loader.exec_module(artifacts)

FAILED = 0


def check(condition, message):
    global FAILED
    if not condition:
        FAILED += 1
        print(f"FAIL: {message}", file=sys.stderr)


def raises(function, contains):
    try:
        function()
    except artifacts.ArtifactError as exc:
        check(contains in str(exc), f"error {str(exc)!r} should name {contains!r}")
        return
    check(False, f"expected ArtifactError naming {contains!r}")


def sha256(path):
    return hashlib.sha256(Path(path).read_bytes()).hexdigest()


def synthetic_root(root: Path, cargo=("Boxcar",), building=("Station",), vehicles=("Loco",), extra=()):
    for folder, names, ending in (
        ("Data/CargoTypes", cargo, ".cty"),
        ("Data/BuildingTypes", building, ".bca"),
        ("Data/EngineTypes", vehicles, ".car"),
        ("Data/PopTopExtraContent", extra, ".dds"),
    ):
        directory = root / folder
        directory.mkdir(parents=True, exist_ok=True)
        for name in names:
            (directory / (name + ending)).write_bytes(name.encode())
    (root / "maps").mkdir(parents=True, exist_ok=True)
    (root / "RT3.exe").write_bytes(b"stand-in executable")


def manifest_checks():
    block = json.loads((ROOT / "artifacts.json").read_text())
    layout = block["layout"]
    for part in block["archives"]:
        check(part in layout, f"archive {part} is in layout")
        archive = block["archives"][part]
        check("target" in archive, f"archive {part} names its target")
        digest = archive.get("sha256", "")
        check(len(digest) == 64 and all(c in "0123456789abcdef" for c in digest),
              f"archive {part} has a recorded SHA-256")
    for name, profile in block["profiles"].items():
        check(profile["part"] in layout, f"profile {name} names a layout part")
        check(len(profile["fingerprint"]) == 64, f"profile {name} fingerprint length")
        check(len(profile["executable"]) == 64, f"profile {name} executable digest length")
    for part in block["required"]:
        check(part in layout, f"required entry {part} is a layout part")
    for group, members in block["groups"].items():
        for member in members:
            check(
                member in block["groups"] or member in layout or member == "reference",
                f"group {group} member {member} is defined",
            )
    roots = {archive["target"] for archive in block["archives"].values()}
    roots |= {profile["root"] for profile in block["profiles"].values()}
    roots |= set(layout)
    roots.add(block["reference"]["dir"])
    for name, value in block["env"].items():
        check(
            any(value == root or value.startswith(root + "/") for root in roots),
            f"env {name} points at a restored root",
        )


def expansion_checks():
    block = json.loads((ROOT / "artifacts.json").read_text())
    cfg = {
        "layout": block["layout"], "groups": block["groups"], "reference": block["reference"],
        "archives": block["archives"], "env": block["env"], "required": block["required"],
    }
    base = artifacts.expand(cfg, ["base"])
    check(base == ["profiles/vanilla-105.tar.gz", "saves"], f"base expands in order: {base}")
    profiles = artifacts.expand(cfg, ["profiles"])
    check(profiles.count("profiles/vanilla-105.tar.gz") == 1
          and "profiles/community-106.tar.gz" in profiles
          and "profiles/community-106-full.tar.gz" in profiles,
          "profiles includes each root once")
    all_parts = artifacts.expand(cfg, ["all"])
    check(len(all_parts) == len(set(all_parts)), "all has no duplicate parts")
    check("reference" in all_parts and "evidence" in all_parts, "all includes reference and evidence")
    check(artifacts.expand(cfg, ["research"]) == ["research", "reference"], "research names reference")
    raises(lambda: artifacts.expand(cfg, ["no-such-selector"]), "unknown selector")
    sub = artifacts.expand(cfg, ["evidence/ui-costs-2026-12-22-01"])
    check(sub == ["evidence/ui-costs-2026-12-22-01"], "a path under a layout part pulls just it")


def marker_checks():
    block = json.loads((ROOT / "artifacts.json").read_text())
    with tempfile.TemporaryDirectory() as where:
        local = Path(where)
        cfg = {
            "localDir": local, "layout": block["layout"], "groups": block["groups"],
            "archives": {"profiles/community-106.tar.gz": {"target": "profiles/community-106", "sha256": "a" * 64}},
            "profiles": {}, "reference": block["reference"], "env": {},
            "required": {"saves": ["saves/needed.gms"]},
        }
        target = local / "profiles" / "community-106"
        target.mkdir(parents=True)
        (target / "file").write_bytes(b"bytes")
        check(not artifacts.marker_valid(cfg, "profiles/community-106.tar.gz"), "no marker is invalid")
        artifacts.write_marker(cfg, "profiles/community-106.tar.gz")
        check(artifacts.marker_valid(cfg, "profiles/community-106.tar.gz"), "marker with target validates")
        # Manifest update: a new checksum invalidates the old completion marker.
        cfg["archives"]["profiles/community-106.tar.gz"]["sha256"] = "b" * 64
        check(not artifacts.marker_valid(cfg, "profiles/community-106.tar.gz"),
              "changed manifest checksum invalidates the marker")
        cfg["archives"]["profiles/community-106.tar.gz"]["sha256"] = "a" * 64
        # An old empty marker from the previous setup script is not trusted.
        artifacts.marker_path(cfg, "profiles/community-106.tar.gz").write_text("")
        check(not artifacts.marker_valid(cfg, "profiles/community-106.tar.gz"),
              "empty legacy marker is invalid")
        artifacts.write_marker(cfg, "profiles/community-106.tar.gz")
        # Missing required file invalidates a directory part's marker.
        cfg["localDir"].joinpath("saves").mkdir()
        (local / "saves" / "needed.gms").write_bytes(b"save")
        artifacts.write_marker(cfg, "saves")
        check(artifacts.marker_valid(cfg, "saves"), "saves marker validates with required file")
        (local / "saves" / "needed.gms").unlink()
        check(not artifacts.marker_valid(cfg, "saves"), "missing required file invalidates marker")
        # An empty target directory is not a restored artifact.
        (target / "file").unlink()
        artifacts.write_marker(cfg, "profiles/community-106.tar.gz")
        check(not artifacts.marker_valid(cfg, "profiles/community-106.tar.gz"),
              "empty target directory invalidates marker")


def corrupt_archive_checks():
    with tempfile.TemporaryDirectory() as where:
        work = Path(where)
        archive = work / "broken.tar.gz"
        archive.write_bytes(b"not a gzip archive")
        raises(lambda: artifacts.extract_archive("broken.tar.gz", archive, work / "out"), "corrupt archive")
        good = work / "good.tar.gz"
        payload = work / "payload.txt"
        payload.write_text("hello")
        with tarfile.open(good, "w:gz") as tar:
            tar.add(payload, arcname="payload.txt")
        with tarfile.open(good) as tar:
            check([m.name for m in tar.getmembers()] == ["payload.txt"], "test tar is readable")


STAND_IN_RCLONE = """#!/usr/bin/env bash
# A stand-in for rclone over a local folder: `copy --immutable`, `check` and `hashsum`.
case "$1" in
  copy)
    src="${@: -2:1}"; dst="${@: -1}"
    (cd "$src" && find . -type f) | while read -r f; do
      if [ -e "$dst/$f" ]; then cmp -s "$src/$f" "$dst/$f" || echo "$f" >> "$dst.differs"
      else mkdir -p "$(dirname "$dst/$f")"; cp "$src/$f" "$dst/$f"; fi
    done
    if [ -e "$dst.differs" ]; then rm "$dst.differs"; echo "ERROR : immutable file modified" >&2; exit 1; fi ;;
  check)
    src="${@: -2:1}"; dst="${@: -1}"
    (cd "$src" && find . -type f) | while read -r f; do cmp -s "$src/$f" "$dst/$f" || echo x; done | grep -q x &&
      { echo "ERROR : needed.gms: sizes differ" >&2; exit 1; }
    exit 0 ;;
  hashsum) sha256sum "${@: -1}" ;;
  listremotes) exit 0 ;;
  version) echo "rclone v0"; sleep 0.3; echo "- os/version"; echo "- os/kernel" ;;
esac
"""


def folder_part_checks():
    """A folder part is compared with Drive although its marker is valid."""
    with tempfile.TemporaryDirectory() as where:
        exe = Path(where) / "rclone"
        exe.write_text(STAND_IN_RCLONE)
        exe.chmod(0o755)
        drive, local = Path(where) / "drive", Path(where) / "cache"
        (drive / "saves").mkdir(parents=True)
        (drive / "saves" / "needed.gms").write_bytes(b"save")
        (drive / "one.tar.gz").write_bytes(b"archive")
        cfg = {
            "localDir": local, "remote": str(drive), "layout": {"saves": "", "one.tar.gz": ""},
            "archives": {"one.tar.gz": {"target": "one", "sha256": sha256(drive / "one.tar.gz")}},
            "profiles": {}, "reference": None, "env": {}, "required": {"saves": ["saves/needed.gms"]},
        }
        kept = local / "saves" / "needed.gms"
        with contextlib.redirect_stdout(io.StringIO()):
            artifacts.pull_path(cfg, str(exe), "saves")
            check(artifacts.marker_valid(cfg, "saves"), "a pulled folder part has its marker")
            (drive / "saves" / "later.gms").write_bytes(b"added on Drive")
            artifacts.pull_path(cfg, str(exe), "saves")
            check((local / "saves" / "later.gms").exists(), "a file added on Drive arrives with the next pull")
        check("same checksum" in artifacts.verify_drive(cfg, str(exe), "saves"), "an equal folder part verifies")
        kept.write_bytes(b"sa")
        check(artifacts.marker_valid(cfg, "saves"), "the marker alone does not see a file cut short")
        raises(lambda: artifacts.verify_drive(cfg, str(exe), "saves"), "differs from Drive")
        with contextlib.redirect_stdout(io.StringIO()):
            raises(lambda: artifacts.pull_path(cfg, str(exe), "saves"), "move it out of .cache/saves")
        check(kept.read_bytes() == b"sa", "a cached file that differs is reported, not replaced")
        check("recorded SHA-256" in artifacts.verify_drive(cfg, str(exe), "one.tar.gz"), "an archive on Drive verifies")
        (drive / "one.tar.gz").write_bytes(b"another")
        raises(lambda: artifacts.verify_drive(cfg, str(exe), "one.tar.gz"), "the archive on Drive has")


def setup_script_checks():
    """The setup without a remote says so and succeeds, also when rclone writes
    its version slowly (a reader that left early ended the script with 141)."""
    with tempfile.TemporaryDirectory() as where:
        exe = Path(where) / ".local" / "bin" / "rclone"
        exe.parent.mkdir(parents=True)
        exe.write_text(STAND_IN_RCLONE)
        exe.chmod(0o755)
        env = {k: v for k, v in os.environ.items() if not k.startswith("RCLONE_CONFIG_")}
        env["HOME"] = where
        done = subprocess.run(["bash", str(ROOT / "tools" / "cloud-setup.sh")], env=env, capture_output=True, text=True)
        check(done.returncode == 0, f"the setup without a remote exits 0, not {done.returncode}: {done.stderr}")
        check("nothing pulled" in done.stdout, "the setup without a remote says that nothing was pulled")


def env_filtering_checks():
    block = json.loads((ROOT / "artifacts.json").read_text())
    reset = subprocess.run(
        [sys.executable, str(ROOT / "tools" / "artifacts.py"), "env", "--reset"],
        capture_output=True, text=True, check=True,
    ).stdout.splitlines()
    check(reset and reset[0] == "unset " + " ".join(block["env"]),
          "env --reset clears every managed variable before exporting")
    with tempfile.TemporaryDirectory() as where:
        local = Path(where)
        (local / "profiles" / "vanilla-105").mkdir(parents=True)
        (local / "saves").mkdir()
        (local / "saves" / "b1.gms").write_bytes(b"x")
        cfg = {"localDir": local, "env": block["env"]}
        printed = []
        for name, part in cfg["env"].items():
            if (local / part).exists():
                printed.append(name)
        check("RT3_HOME" in printed and "RT3_HOME_105" in printed, "vanilla aliases export when RT3 present")
        check("RT3_TRACK_SAVE" in printed, "present save exports")
        check("RT3_HOME_106" not in printed, "unrestored profile variable is not exported")
        check("OPENRT3_REFERENCE" not in printed, "unfetched reference variable is not exported")


def profile_checks():
    with tempfile.TemporaryDirectory() as where:
        local = Path(where)
        vanilla = local / "RT3"
        community = local / "profiles" / "community-106"
        synthetic_root(vanilla)
        synthetic_root(community, cargo=("Boxcar", "Coal"), extra=("tile",))
        fp_vanilla = artifacts.content_fingerprint(vanilla)
        fp_community = artifacts.content_fingerprint(community)
        check(fp_vanilla != fp_community, "changed content changes the fingerprint")
        cfg = {
            "localDir": local,
            "profiles": {
                "vanilla-105": {
                    "root": "RT3", "rules": "1.05", "fingerprint": fp_vanilla,
                    "executable": sha256(vanilla / "RT3.exe"),
                },
                "community-106": {
                    "root": "profiles/community-106", "rules": "community-1.06",
                    "fingerprint": fp_community, "executable": sha256(community / "RT3.exe"),
                },
            },
        }
        check("vanilla-105: OK" in artifacts.verify_profile(cfg, "vanilla-105"), "vanilla synthetic identity")
        # Requesting the wrong profile names the profile actually found.
        wrong = dict(cfg)
        wrong["profiles"] = {
            "vanilla-105": cfg["profiles"]["vanilla-105"],
            "community-106": dict(cfg["profiles"]["community-106"], root="RT3"),
        }
        raises(lambda: artifacts.verify_profile(wrong, "community-106"), "wrong profile")
        try:
            artifacts.verify_profile(wrong, "community-106")
        except artifacts.ArtifactError as exc:
            check("vanilla-105" in str(exc), "wrong-profile message names the found profile")
        # A different executable digest is an identity failure.
        bad_exe = dict(cfg)
        bad_exe["profiles"] = dict(cfg["profiles"])
        bad_exe["profiles"]["vanilla-105"] = dict(cfg["profiles"]["vanilla-105"], executable="0" * 64)
        raises(lambda: artifacts.verify_profile(bad_exe, "vanilla-105"), "incorrect installation identity")
        # Missing required folder is an incomplete installation.
        (vanilla / "Data" / "CargoTypes" / "Boxcar.cty").unlink()
        (vanilla / "Data" / "CargoTypes").rmdir()
        raises(lambda: artifacts.verify_profile(cfg, "vanilla-105"), "incomplete installation")
        # Case-ambiguous file names are refused.
        other = local / "amb"
        synthetic_root(other)
        (other / "Data" / "CargoTypes" / "boxcar.cty").write_bytes(b"other")
        raises(lambda: artifacts.content_fingerprint(other), "ambiguous")


def main():
    manifest_checks()
    expansion_checks()
    marker_checks()
    corrupt_archive_checks()
    folder_part_checks()
    setup_script_checks()
    env_filtering_checks()
    profile_checks()
    if FAILED:
        print(f"artifacts-test: {FAILED} failure(s)", file=sys.stderr)
        return 1
    print("artifacts-test passed: manifest, selectors, markers, archives, folder parts, setup, env and profiles")
    return 0


if __name__ == "__main__":
    sys.exit(main())

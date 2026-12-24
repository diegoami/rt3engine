#!/usr/bin/env python3
"""Files the project needs that are not in git live on the owner's dedicated
Google Drive (docs/artifacts.md, artifacts.json); never in this repository.

    python3 tools/artifacts.py where              the remote, the layout, groups and local directory
    python3 tools/artifacts.py parts [SELECTOR...] expand selectors to Drive part names
    python3 tools/artifacts.py pull [SELECTOR...] copy Drive parts into .cache/, unpacking archives,
                                                  verifying SHA-256 and skipping valid cached parts
    python3 tools/artifacts.py verify [SELECTOR...] validate cached parts, markers and profile identities
    python3 tools/artifacts.py verify-drive [SELECTOR...] compare with Drive by checksum: cached folders file
                                                  by file, archives on Drive against the recorded SHA-256
    python3 tools/artifacts.py verify-profiles [PROFILE...] check restored installations' content fingerprints
    python3 tools/artifacts.py push SRC PART      upload a local file or directory as PART, keeping its layout
    python3 tools/artifacts.py env                print exports for the artifacts actually present in .cache/

Selectors are layout parts (e.g. RT3.tar.gz, saves, profiles/community-106.tar.gz),
groups named in artifacts.json (base, profiles, research, ghidra, wine, ui,
evidence, all), the public reference (OpenRT3), or a path under a layout part.

Transfers use rclone (https://rclone.org) with the remote named in
artifacts.json. Symbolic links travel as rclone's links (`--links`), so the
Wine prefix keeps its own. Archives have a recorded SHA-256 and target
directory in artifacts.json; a corrupt download is refused before extraction
and a changed manifest invalidates the old completion marker. Standard
library only.
"""
import hashlib
import json
import os
import shlex
import shutil
import subprocess
import sys
import tarfile
import tempfile
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SCHEME = "rt3-content/v1"
FINGERPRINT_PARTS = (
    ("cargo", "Data/CargoTypes", ("cty",), True),
    ("buildings", "Data/BuildingTypes", ("bca", "bty"), True),
    ("vehicles", "Data/EngineTypes", ("lco", "car", "cgo", "cct"), True),
    ("extra", "Data/PopTopExtraContent", ("pk4", "win", "wav", "imb", "dds", "tga"), False),
)


class ArtifactError(RuntimeError):
    """A part is missing, corrupt, incomplete or does not have its identity."""


def settings() -> dict:
    block = json.loads((ROOT / "artifacts.json").read_text())
    return {
        "remote": block.get("drive", {}).get("rcloneRemote", ""),
        "localDir": ROOT / block.get("localDir", ".cache"),
        "layout": block.get("layout", {}),
        "env": block.get("env", {}),
        "archives": block.get("archives", {}),
        "groups": block.get("groups", {}),
        "profiles": block.get("profiles", {}),
        "reference": block.get("reference"),
        "required": block.get("required", {}),
    }


def join(remote: str, name: str) -> str:
    return f"{remote}{name}" if remote.endswith(":") else f"{remote}/{name}"


def rclone(cfg: dict) -> str:
    exe = shutil.which("rclone")
    if not exe or not cfg["remote"]:
        raise ArtifactError(
            "rclone and artifacts.json drive.rcloneRemote are needed for transfers "
            "(docs/artifacts.md)"
        )
    return exe


def human(size: float) -> str:
    for unit in ("B", "KiB", "MiB", "GiB", "TiB"):
        if size < 1024 or unit == "TiB":
            return f"{size:.1f} {unit}"
        size /= 1024
    return f"{size:.1f} TiB"


def sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            digest.update(chunk)
    return digest.hexdigest()


def marker_path(cfg: dict, part: str) -> Path:
    return cfg["localDir"] / (".pulled-" + part.replace("/", "_"))


def target_path(cfg: dict, part: str) -> Path:
    if part in cfg["archives"]:
        return cfg["localDir"] / cfg["archives"][part]["target"]
    if part == "reference" and cfg["reference"]:
        return cfg["localDir"] / cfg["reference"]["dir"]
    return cfg["localDir"] / part


def part_identity(cfg: dict, part: str) -> str:
    if part == "reference" and cfg["reference"]:
        ref = cfg["reference"]
        return f"reference:{ref['url']}@{ref['revision']}"
    if part in cfg["archives"]:
        archive = cfg["archives"][part]
        return f"sha256:{archive.get('sha256', '')}"
    entry = json.dumps(
        {"description": cfg["layout"].get(part, ""), "part": part}, sort_keys=True
    ).encode()
    return "manifest:" + hashlib.sha256(entry).hexdigest()


def expand(cfg: dict, names: list) -> list:
    """Expand groups recursively into layout part names (and `reference`).

    At the top level a group wins over a same-named layout part (so selecting
    `research` also fetches the reference); inside a group the layout part
    wins, which lets a group include the part it is named after.
    """
    if not names:
        names = ["all"] if "all" in cfg["groups"] else list(cfg["layout"])
    parts = []
    seen = set()

    def add(name: str, top: bool = False) -> None:
        if top and name in cfg["groups"]:
            for one in cfg["groups"][name]:
                add(one)
            return
        if name == "reference":
            if not cfg["reference"]:
                raise ArtifactError("artifacts.json has no reference entry")
        elif name in cfg["layout"] or any(
            name.startswith(key + "/") for key in cfg["layout"]
        ):
            pass
        elif name in cfg["groups"]:
            for one in cfg["groups"][name]:
                add(one)
            return
        else:
            known = ", ".join(
                list(cfg["groups"])
                + list(cfg["layout"])
                + (["reference"] if cfg["reference"] else [])
            )
            raise ArtifactError(f"unknown selector {name!r}; known: {known}")
        if name not in seen:
            seen.add(name)
            parts.append(name)

    for name in names:
        add(name, top=True)
    return parts


def required_paths(cfg: dict, part: str) -> list:
    """Paths (relative to .cache) a part must leave present after a pull."""
    found = []
    for value in cfg["env"].values():
        if value == part or value.startswith(part + "/"):
            found.append(value)
    for value in cfg["required"].get(part, []):
        if value not in found:
            found.append(value)
    return found


def missing_requirements(cfg: dict, part: str) -> list:
    local = cfg["localDir"]
    return [rel for rel in required_paths(cfg, part) if not (local / rel).exists()]


def marker_valid(cfg: dict, part: str) -> bool:
    marker = marker_path(cfg, part)
    try:
        recorded = marker.read_text().strip()
    except OSError:
        return False
    if recorded != part_identity(cfg, part):
        return False
    target = target_path(cfg, part)
    if not target.exists():
        return False
    if target.is_dir() and not any(target.iterdir()):
        return False
    return not missing_requirements(cfg, part)


def write_marker(cfg: dict, part: str) -> None:
    marker = marker_path(cfg, part)
    marker.parent.mkdir(parents=True, exist_ok=True)
    marker.write_text(part_identity(cfg, part) + "\n")


def remove_path(path: Path) -> None:
    if path.is_symlink() or path.is_file():
        path.unlink()
    elif path.is_dir():
        shutil.rmtree(path)


def require_space(cfg: dict, part: str) -> None:
    archive = cfg["archives"][part]
    needed = int(archive.get("bytes", 0)) + int(archive.get("unpackedBytes", 0))
    if needed == 0:
        return
    local = cfg["localDir"]
    local.mkdir(parents=True, exist_ok=True)
    free = shutil.disk_usage(local).free
    margin = 64 * 1024 * 1024
    if free < needed + margin:
        raise ArtifactError(
            f"insufficient disk space for {part}: need about {human(needed + margin)} "
            f"free for the archive and its unpacked files, found {human(free)}"
        )


def run_rclone(args: list, part: str) -> None:
    print("+", " ".join(shlex.quote(str(arg)) for arg in args), flush=True)
    done = subprocess.run(args)
    if done.returncode:
        raise ArtifactError(
            f"rclone failed for {part} (exit {done.returncode}); the private artifact "
            f"may be missing on Drive or the transfer was interrupted (docs/artifacts.md)"
        )


def pull_path(cfg: dict, exe: str, part: str) -> None:
    """Copy a folder part, always comparing it with Drive.

    A marker cannot tell that a cached file was cut short or that Drive has
    gained one, so a valid marker does not skip the comparison (a listing; only
    what is missing is transferred). `--immutable` refuses to replace a cached
    file that differs: it may be a session played on in place. The parts are
    many small files: 16 transfers carry about three times what rclone's 4 do,
    and 32 no more than 16 (measured on `evidence`, 2026-12-24).
    """
    cached = marker_valid(cfg, part)
    local = cfg["localDir"]
    target = local / part
    target.parent.mkdir(parents=True, exist_ok=True)
    try:
        run_rclone(
            [exe, "copy", "--links", "--immutable", "--transfers", "16", "--progress", join(cfg["remote"], part), str(target)],
            part,
        )
    except ArtifactError as exc:
        raise ArtifactError(
            f"{exc}; if rclone reported 'immutable file modified', the cached file differs "
            f"from Drive: move it out of .cache/{part} and pull again"
        ) from exc
    missing = missing_requirements(cfg, part)
    if missing:
        raise ArtifactError(
            f"incomplete download of {part}: missing {', '.join(missing)} "
            f"(expected under .cache/{part})"
        )
    write_marker(cfg, part)
    if cached:
        print(f"already present: {part} (compared with Drive)")


def verify_drive(cfg: dict, exe: str, part: str) -> str:
    """Compare a part with Drive by checksum; nothing is downloaded or changed."""
    source = join(cfg["remote"], part)
    if part in cfg["archives"]:
        done = subprocess.run([exe, "hashsum", "SHA256", source], capture_output=True, text=True)
        found = done.stdout.split()[0] if done.stdout.split() else ""
        expected = cfg["archives"][part].get("sha256", "")
        if done.returncode or found != expected:
            raise ArtifactError(
                f"the archive on Drive has SHA-256 {found or '(none: missing or unreadable)'}, "
                f"recorded {expected}"
            )
        return f"the archive on Drive has the recorded SHA-256 {found[:12]}…"
    target = target_path(cfg, part)
    if not target.exists():
        raise ArtifactError(f"not present at .cache/{part}")
    done = subprocess.run(
        [exe, "check", "--links", "--one-way", source, str(target)], capture_output=True, text=True
    )
    if done.returncode:
        detail = [line for line in done.stderr.splitlines() if "ERROR" in line][:5]
        raise ArtifactError("differs from Drive: " + ("; ".join(detail) or done.stderr.strip()[-300:]))
    return f"every file on Drive is in .cache/{part} with the same checksum"


def ascii_lower(name: str) -> str:
    return "".join(chr(ord(c) + 32) if "A" <= c <= "Z" else c for c in name)


def content_fingerprint(root: Path) -> str:
    """rt3-content/v1, the fingerprint of crates/rt3-kit/src/profile/content.rs."""
    digests = []
    texts = [f"{SCHEME}\n".encode()]
    for name, folder, endings, needed in FINGERPRINT_PARTS:
        directory = root / folder
        if directory.is_dir():
            names = []
            for entry in directory.iterdir():
                suffix = entry.suffix[1:] if entry.suffix.startswith(".") else entry.suffix
                if not any(ascii_lower(suffix) == ascii_lower(e) for e in endings):
                    continue
                if entry.is_dir():
                    continue
                names.append(entry.name)
        else:
            names = []
        if not names and needed:
            raise ArtifactError(f"incomplete installation: {folder} is missing or empty")
        names.sort(key=lambda n: (ascii_lower(n), n))
        for left, right in zip(names, names[1:]):
            if ascii_lower(left) == ascii_lower(right):
                raise ArtifactError(
                    f"ambiguous names in {folder}: {left!r} and {right!r} differ only in case"
                )
        text = bytearray(f"part {name} {len(names)}\n".encode())
        for one in names:
            digest = sha256_file(directory / one)
            text.extend(one.encode() + b"\0" + digest.encode() + b"\n")
        texts.append(bytes(text))
    return hashlib.sha256(b"".join(texts)).hexdigest()


def verify_profile(cfg: dict, profile: str) -> str:
    profiles = cfg["profiles"]
    if profile not in profiles:
        raise ArtifactError(
            f"unknown profile {profile!r}: known {', '.join(profiles)}"
        )
    info = profiles[profile]
    root = cfg["localDir"] / info["root"]
    if not root.is_dir():
        raise ArtifactError(
            f"profile {profile}: installation is missing at .cache/{info['root']}"
        )
    try:
        found = content_fingerprint(root)
    except ArtifactError as exc:
        raise ArtifactError(f"profile {profile}: {exc}") from exc
    expected = info["fingerprint"]
    if found != expected:
        other = next(
            (name for name, one in profiles.items() if one["fingerprint"] == found), None
        )
        if other and other != profile:
            raise ArtifactError(
                f"wrong profile: requested {profile}, but the content at "
                f".cache/{info['root']} is {other} (fingerprint {found})"
            )
        raise ArtifactError(
            f"incorrect installation identity for {profile}: content fingerprint "
            f"{found} does not match recorded {expected} at .cache/{info['root']}"
        )
    executable = root / "RT3.exe"
    if not executable.is_file():
        raise ArtifactError(
            f"profile {profile}: .cache/{info['root']}/RT3.exe is missing"
        )
    digest = sha256_file(executable)
    if digest != info["executable"]:
        other = next(
            (
                name
                for name, one in profiles.items()
                if one.get("executable") == digest
            ),
            None,
        )
        hint = f"; that executable is recorded for {other}" if other and other != profile else ""
        raise ArtifactError(
            f"incorrect installation identity for {profile}: RT3.exe SHA-256 {digest} "
            f"does not match recorded {info['executable']}{hint}"
        )
    return f"{profile}: OK ({SCHEME}:{found}, RT3.exe {digest[:8]}…, rules {info['rules']})"


def extract_archive(part: str, archive: Path, work: Path) -> None:
    try:
        if part.endswith(".zip"):
            with zipfile.ZipFile(archive) as zipped:
                for info in zipped.infolist():
                    zipped.extract(info, work)
                    mode = (info.external_attr >> 16) & 0o777
                    target = work / info.filename
                    if mode and target.exists() and not target.is_dir():
                        os.chmod(target, mode)
        else:
            with tarfile.open(archive) as tar:
                try:
                    tar.extractall(work, filter="tar")
                except TypeError:  # a Python without extraction filters
                    tar.extractall(work)
    except (tarfile.TarError, zipfile.BadZipFile, OSError, EOFError) as exc:
        raise ArtifactError(f"corrupt archive {part}: {exc}") from exc


def pull_archive(cfg: dict, exe: str, part: str) -> None:
    archive_info = cfg["archives"][part]
    expected = archive_info.get("sha256", "")
    target_rel = archive_info["target"]
    profile = archive_info.get("profile")
    if marker_valid(cfg, part):
        if profile:
            try:
                verify_profile(cfg, profile)
            except ArtifactError as exc:
                print(f"cached (part invalid): {exc}; pulling {part} again", flush=True)
            else:
                print(f"already present: {part}")
                return
        else:
            print(f"already present: {part}")
            return

    local = cfg["localDir"]
    require_space(cfg, part)
    download = local / ".downloads" / part
    download.parent.mkdir(parents=True, exist_ok=True)
    source = join(cfg["remote"], part)
    if download.is_file() and expected and sha256_file(download) == expected:
        print(f"reusing verified download {download}", flush=True)
    else:
        if download.exists():
            remove_path(download)
        run_rclone([exe, "copyto", "--progress", "--drive-chunk-size", "64M", source, str(download)], part)

    if expected:
        actual = sha256_file(download)
        if actual != expected:
            remove_path(download)
            raise ArtifactError(
                f"corrupt or changed archive {part}: expected SHA-256 {expected}, "
                f"got {actual}; the download was discarded"
            )

    work = Path(tempfile.mkdtemp(prefix=".unpack-", dir=local))
    try:
        extract_archive(part, download, work)
        extracted = work / target_rel
        if not extracted.exists():
            raise ArtifactError(
                f"malformed archive {part}: it does not contain {target_rel}/"
            )
        target = local / target_rel
        target.parent.mkdir(parents=True, exist_ok=True)
        backup = None
        if target.exists() or target.is_symlink():
            backup = target.parent / f".old-{target.name}-{os.getpid()}"
            if backup.exists():
                remove_path(backup)
            target.rename(backup)
        try:
            shutil.move(str(extracted), str(target))
        except OSError:
            if backup is not None and not target.exists():
                backup.rename(target)
            raise
        if backup is not None:
            remove_path(backup)
    finally:
        remove_path(work)

    try:
        if profile:
            print(f"unpacked {part}; {verify_profile(cfg, profile)}", flush=True)
        else:
            print(f"unpacked {part} to .cache/{target_rel}", flush=True)
        missing = missing_requirements(cfg, part)
        if missing:
            raise ArtifactError(
                f"incomplete archive {part}: missing {', '.join(missing)} "
                f"after unpacking .cache/{target_rel}"
            )
        write_marker(cfg, part)
        remove_path(download)
    except Exception:
        # Leave the verified download for inspection/a retry; no marker is written.
        raise


def git(args: list, cwd: Path = None) -> str:
    done = subprocess.run(
        ["git", *args],
        cwd=str(cwd) if cwd else None,
        capture_output=True,
        text=True,
    )
    if done.returncode:
        detail = (done.stderr or done.stdout).strip().splitlines()
        raise ArtifactError(
            f"git {' '.join(args)} failed: {detail[-1] if detail else 'exit ' + str(done.returncode)}"
        )
    return done.stdout.strip()


def reference_head(cfg: dict) -> str:
    ref = cfg["reference"]
    target = cfg["localDir"] / ref["dir"]
    if not (target / ".git").exists():
        return ""
    try:
        return git(["rev-parse", "HEAD"], target)
    except ArtifactError:
        return ""


def pull_reference(cfg: dict) -> None:
    ref = cfg["reference"]
    if not ref:
        raise ArtifactError("artifacts.json has no reference entry")
    if not shutil.which("git"):
        raise ArtifactError("git is needed to fetch the OpenRT3 reference at its pinned revision")
    local = cfg["localDir"]
    target = local / ref["dir"]
    revision, url = ref["revision"], ref["url"]
    if marker_valid(cfg, "reference") and reference_head(cfg) == revision:
        print(f"already present: {ref['dir']} @ {revision[:12]}")
        return
    local.mkdir(parents=True, exist_ok=True)
    try:
        if (target / ".git").exists():
            if reference_head(cfg) != revision:
                print(f"fetching {url} @ {revision}", flush=True)
                git(["fetch", "--depth", "1", "origin", revision], target)
                git(["checkout", "--detach", revision], target)
        elif target.exists() and any(target.iterdir()):
            raise ArtifactError(
                f"reference directory .cache/{ref['dir']} exists but is not a git checkout; "
                "move it aside"
            )
        else:
            if target.exists():
                target.rmdir()
            target.mkdir(parents=True)
            print(f"cloning {url} @ {revision}", flush=True)
            git(["init", "-q"], target)
            git(["remote", "add", "origin", url], target)
            git(["fetch", "--depth", "1", "origin", revision], target)
            git(["checkout", "--detach", "FETCH_HEAD"], target)
    except ArtifactError:
        raise
    head = reference_head(cfg)
    if head != revision:
        raise ArtifactError(
            f"reference revision mismatch: expected {revision}, found {head or '(none)'} "
            f"in .cache/{ref['dir']}"
        )
    write_marker(cfg, "reference")
    print(f"reference ready: {ref['dir']} @ {revision[:12]}", flush=True)


def pull_one(cfg: dict, exe: str, part: str) -> None:
    if part == "reference":
        pull_reference(cfg)
    elif part in cfg["archives"]:
        pull_archive(cfg, exe, part)
    else:
        pull_path(cfg, exe, part)


def verify_part(cfg: dict, part: str) -> str:
    if part == "reference":
        ref = cfg["reference"]
        head = reference_head(cfg)
        if head != ref["revision"]:
            raise ArtifactError(
                f"reference {ref['dir']} is at {head or '(missing)'}, expected {ref['revision']}"
            )
        if not marker_valid(cfg, "reference"):
            raise ArtifactError(f"reference {ref['dir']} has no valid completion marker")
        return f"reference @ {ref['revision'][:12]}"
    if not marker_valid(cfg, part):
        raise ArtifactError(
            f"{part} is not present or its completion marker is missing/stale; "
            "run `bash tools/cloud-setup.sh` or `python3 tools/artifacts.py pull "
            f"{part}`"
        )
    target = target_path(cfg, part)
    missing = missing_requirements(cfg, part)
    if missing:
        raise ArtifactError(f"{part}: incomplete, missing {', '.join(missing)}")
    if part in cfg["archives"]:
        profile = cfg["archives"][part].get("profile")
        if profile:
            return verify_profile(cfg, profile)
        return f"archive extracted at .cache/{cfg['archives'][part]['target']}"
    return f"present at .cache/{part}"


def main(argv: list) -> int:
    cfg = settings()
    commands = {
        "where",
        "parts",
        "pull",
        "verify",
        "verify-drive",
        "verify-profiles",
        "push",
        "env",
    }
    if not argv or argv[0] not in commands:
        print(__doc__)
        return 2
    command, names = argv[0], argv[1:]
    local = cfg["localDir"]
    try:
        if command == "where":
            print(f"rclone remote: {cfg['remote'] or '(not set)'}\nlocal: {local}")
            print("parts:")
            for part, what in cfg["layout"].items():
                extra = ""
                if part in cfg["archives"]:
                    extra = f" -> .cache/{cfg['archives'][part]['target']}"
                print(f"  {part}: {what}{extra}")
            print("groups:")
            for group, members in cfg["groups"].items():
                print(f"  {group}: {', '.join(members)}")
            if cfg["reference"]:
                ref = cfg["reference"]
                print(f"reference: {ref['url']} @ {ref['revision']} -> .cache/{ref['dir']}")
            return 0
        if command == "parts":
            for part in expand(cfg, names):
                print(part)
            return 0
        if command == "env":
            if "--reset" in names:
                print("unset " + " ".join(cfg["env"]))
            for name, part in cfg["env"].items():
                path = local / part
                if not path.exists() and part.startswith("profiles/vanilla-105") and (local / "RT3").exists():
                    path = local / "RT3"      # explicit legacy RT3.tar.gz restore
                if not path.exists():
                    continue
                if cfg["reference"] and part == cfg["reference"]["dir"]:
                    if reference_head(cfg) != cfg["reference"]["revision"]:
                        continue
                print(f"export {name}={shlex.quote(str(path))}")
            return 0
        if command == "verify-profiles":
            profiles = names or list(cfg["profiles"])
            failed = False
            for profile in profiles:
                try:
                    print("ok", verify_profile(cfg, profile))
                except ArtifactError as exc:
                    print("error", exc, file=sys.stderr)
                    failed = True
            return 1 if failed else 0
        if command == "pull":
            exe = rclone(cfg)
            local.mkdir(parents=True, exist_ok=True)
            for part in expand(cfg, names):
                pull_one(cfg, exe, part)
            return 0
        if command in ("verify", "verify-drive"):
            exe = rclone(cfg) if command == "verify-drive" else ""
            failed = False
            for part in expand(cfg, names):
                if exe and part == "reference":
                    continue      # from GitHub at a pinned revision, never on Drive
                try:
                    print("ok", part, "-", verify_drive(cfg, exe, part) if exe else verify_part(cfg, part),
                          flush=True)
                except ArtifactError as exc:
                    print("error", part, "-", exc, file=sys.stderr)
                    failed = True
            return 1 if failed else 0
        if command == "push":
            if len(names) != 2:
                raise ArtifactError("push needs SRC and PART")
            exe = rclone(cfg)
            source, part = Path(names[0]), names[1]
            if not any(part == key or part.startswith(key + "/") for key in cfg["layout"]):
                raise ArtifactError(
                    f"{part!r} is not under a part listed in artifacts.json layout"
                )
            copy = "copy" if source.is_dir() else "copyto"
            run_rclone(
                [exe, copy, "--links", "--progress", str(source), join(cfg["remote"], part)],
                part,
            )
            return 0
    except ArtifactError as exc:
        print(f"artifacts: error: {exc}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))

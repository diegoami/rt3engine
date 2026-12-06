#!/usr/bin/env python3
"""Files the project needs that are not in git live on the owner's dedicated
Google Drive (docs/artifacts.md, artifacts.json); never in this repository.

    python3 tools/artifacts.py where              the remote, the layout and the local directory
    python3 tools/artifacts.py pull [PART...]     copy the Drive (or its PARTs, e.g. RT3.tar.gz saves) into .cache/,
                                                  unpacking each .tar.gz part there
    python3 tools/artifacts.py push SRC PART      upload a local file or directory as PART, keeping its layout
    python3 tools/artifacts.py env                print the exports that point the tests at .cache/

Transfers use rclone (https://rclone.org) with the remote named in
artifacts.json. Symbolic links travel as rclone's link files (`--links`), so
the Wine prefix keeps its own. Standard library only.
"""
import json
import shlex
import tarfile
import shutil
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]


def settings() -> dict:
    block = json.loads((ROOT / "artifacts.json").read_text())
    return {
        "remote": block.get("drive", {}).get("rcloneRemote", ""),
        "localDir": ROOT / block.get("localDir", ".cache"),
        "layout": block.get("layout", {}),
        "env": block.get("env", {}),
    }


def join(remote: str, name: str) -> str:
    return f"{remote}{name}" if remote.endswith(":") else f"{remote}/{name}"


def rclone(cfg: dict) -> str:
    exe = shutil.which("rclone")
    if not exe or not cfg["remote"]:
        sys.exit(
            "rclone and artifacts.json drive.rcloneRemote are needed for transfers "
            "(docs/artifacts.md)"
        )
    return exe


def run(args: list) -> None:
    print("+", " ".join(shlex.quote(str(arg)) for arg in args), flush=True)
    subprocess.run(args, check=True)


def main(argv: list) -> int:
    cfg = settings()
    if not argv or argv[0] not in {"where", "pull", "push", "env"}:
        print(__doc__)
        return 2
    command, names = argv[0], argv[1:]
    local = cfg["localDir"]
    if command == "where":
        print(f"rclone remote: {cfg['remote'] or '(not set)'}\nlocal: {local}")
        for part, what in cfg["layout"].items():
            print(f"  {part}: {what}")
        return 0
    if command == "env":
        for name, part in cfg["env"].items():
            print(f"export {name}={shlex.quote(str(local / part))}")
        return 0
    exe = rclone(cfg)
    if command == "pull":
        local.mkdir(parents=True, exist_ok=True)
        for part in names or [""]:
            source = join(cfg["remote"], part) if part else cfg["remote"]
            if part.endswith(".tar.gz"):
                run([exe, "copyto", "--progress", source, str(local / part)])
            else:
                run([exe, "copy", "--links", "--progress", source, str(local / part)])
        for part in cfg["layout"]:
            archive = local / part
            if part.endswith(".tar.gz") and archive.is_file() and (not names or part in names):
                # The archive holds one top-level directory (RT3/, wine-rt3/),
                # its symbolic links included; it is unpacked over .cache/.
                print(f"unpacking {archive}", flush=True)
                with tarfile.open(archive) as tar:
                    try:
                        tar.extractall(local, filter="tar")
                    except TypeError:  # a Python without extraction filters
                        tar.extractall(local)
        return 0
    if len(names) != 2:
        sys.exit("push needs SRC and PART")
    source, part = Path(names[0]), names[1]
    if not any(part == key or part.startswith(key + "/") for key in cfg["layout"]):
        sys.exit(f"{part!r} is not under a part listed in artifacts.json layout")
    copy = "copy" if source.is_dir() else "copyto"
    run([exe, copy, "--links", "--progress", str(source), join(cfg["remote"], part)])
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))

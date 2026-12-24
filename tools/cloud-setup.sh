#!/usr/bin/env bash
# Prepare a cloud session (or a new machine) for install-backed work
# (docs/artifacts.md, docs/cloud-continuation.md): install rclone if it is
# missing, pull the private files from Drive into .cache/ with checksum and
# profile verification, and point the tests at what was actually restored.
#
#   bash tools/cloud-setup.sh                 vanilla installation and saves (what make test needs)
#   bash tools/cloud-setup.sh profiles        all three installation roots and saves
#   bash tools/cloud-setup.sh research         private research outputs and the pinned OpenRT3 reference
#   bash tools/cloud-setup.sh ghidra           Ghidra 12.2 and the 1.05/1.06 projects
#   bash tools/cloud-setup.sh wine             the oracle's Wine prefix archive
#   bash tools/cloud-setup.sh ui               original interface captures and guides
#   bash tools/cloud-setup.sh evidence         private native UI evidence runs (large)
#   bash tools/cloud-setup.sh all              every part above (large)
#   bash tools/cloud-setup.sh profiles ghidra  several selectors may be given
#
# Safe to run again: a part is skipped only after its completion marker,
# checksum/manifest identity and restored files (and profile fingerprint, for
# an installation) validate. A stale marker from an older manifest or a
# damaged installation is pulled again; a folder part (saves, evidence, ...) is
# compared with Drive on every run, and gets what is missing or new there.
# Without the RCLONE_CONFIG_RT3DRIVE_*
# secrets or an rt3drive remote it says so and stops with success, and the
# install-backed checks then self-skip. Never substitutes vanilla-105 for an
# explicitly requested community profile. In a cloud session
# (CLAUDE_CODE_REMOTE=true) or with SETUP_PROFILE=1 it also makes every new
# interactive shell load .cache/env.sh. A tool's shell (Claude's Bash) is not
# one: there each command that needs the files begins with `. .cache/env.sh`.
set -euo pipefail
cd "$(dirname "$0")/.."
repo="$PWD"
bin="$HOME/.local/bin"
export PATH="$bin:$PATH"

if [ "$#" -eq 0 ]; then
  set -- base
fi
# Validate selectors before doing anything; groups expand through artifacts.json.
parts_text="$(python3 tools/artifacts.py parts "$@")"
mapfile -t parts <<< "$parts_text"

if ! command -v rclone >/dev/null; then
  case "$(uname -m)" in
    x86_64) arch=amd64 ;;
    aarch64 | arm64) arch=arm64 ;;
    *) echo "cloud-setup: no rclone build for $(uname -m)" >&2; exit 1 ;;
  esac
  tmp="$(mktemp -d)"
  trap 'rm -rf "$tmp"' EXIT
  echo "cloud-setup: installing rclone into $bin"
  curl -fsSL "https://downloads.rclone.org/rclone-current-linux-$arch.zip" -o "$tmp/rclone.zip"
  python3 -m zipfile -e "$tmp/rclone.zip" "$tmp"
  mkdir -p "$bin"
  install -m 755 "$tmp"/rclone-*/rclone "$bin/rclone"
fi
# sed reads to the end: `head -1` closes the pipe early, and under pipefail
# rclone's SIGPIPE then ended the whole setup (exit 141) on a busy machine.
rclone version | sed -n 1p

if [ -z "${RCLONE_CONFIG_RT3DRIVE_TOKEN:-}" ] && ! grep -qx 'rt3drive:' <<< "$(rclone listremotes 2>/dev/null)"; then
  echo "cloud-setup: the remote rt3drive is not configured; set the RCLONE_CONFIG_RT3DRIVE_* variables (docs/artifacts.md)."
  echo "cloud-setup: nothing pulled; the install-backed checks will self-skip."
  exit 0
fi

# A cloud checkout is shallow, and the address survey reads this repository's
# evidence at an older revision (tools/evidence.sh): fetch the history then.
case " ${parts[*]} " in
  *" reference "*)
    if [ "$(git rev-parse --is-shallow-repository 2>/dev/null)" = true ]; then
      echo "cloud-setup: fetching the full history (the address survey reads an older revision)"
      git fetch --quiet --unshallow origin ||
        echo "cloud-setup: could not fetch the full history; address-survey-check may fail" >&2
    fi ;;
esac

mkdir -p .cache
for part in "${parts[@]}"; do
  echo "cloud-setup: part $part"
  if ! python3 tools/artifacts.py pull "$part"; then
    echo "cloud-setup: failed to restore $part (see the message above; docs/artifacts.md has diagnostics)." >&2
    exit 1
  fi
done

if ! python3 tools/artifacts.py verify "${parts[@]}"; then
  echo "cloud-setup: restored artifacts failed verification." >&2
  exit 1
fi

{
  echo "# Written by tools/cloud-setup.sh: rclone on PATH, the tests pointed at .cache/."
  echo "export PATH=\"\$HOME/.local/bin:\$PATH\""
  python3 tools/artifacts.py env --reset
} > .cache/env.sh

# Make the restored oracle layout usable when the prefix and the vanilla
# installation are both present; the host still needs Wine, Xvfb and the
# display tools (docs/environment.md). Never claim a boot from files alone.
if [ -d .cache/wine-rt3 ]; then
  mkdir -p "$HOME/tools"
  if [ ! -e "$HOME/tools/wine-rt3" ] && [ ! -L "$HOME/tools/wine-rt3" ]; then
    ln -s "$repo/.cache/wine-rt3" "$HOME/tools/wine-rt3"
    echo "cloud-setup: linked ~/tools/wine-rt3 -> .cache/wine-rt3"
  fi
  if [ -d .cache/profiles/vanilla-105 ] && [ ! -e .cache/wine-rt3/drive_c/RT3 ] && [ ! -L .cache/wine-rt3/drive_c/RT3 ]; then
    echo "cloud-setup: copying the vanilla installation into the Wine prefix (docs step 4)"
    cp -a .cache/profiles/vanilla-105 .cache/wine-rt3/drive_c/RT3
  elif [ -d .cache/RT3 ] && [ ! -e .cache/wine-rt3/drive_c/RT3 ] && [ ! -L .cache/wine-rt3/drive_c/RT3 ]; then
    echo "cloud-setup: copying the legacy vanilla installation into the Wine prefix (docs step 4)"
    cp -a .cache/RT3 .cache/wine-rt3/drive_c/RT3
  fi
fi

if [ "${CLAUDE_CODE_REMOTE:-}" = true ] || [ "${SETUP_PROFILE:-}" = 1 ]; then
  line="[ -f '$repo/.cache/env.sh' ] && . '$repo/.cache/env.sh'"
  grep -qxF "$line" "$HOME/.bashrc" 2>/dev/null || echo "$line" >> "$HOME/.bashrc"
  if [ -n "${CLAUDE_ENV_FILE:-}" ]; then
    cat .cache/env.sh >> "$CLAUDE_ENV_FILE"
  fi
  echo "cloud-setup: interactive shells load .cache/env.sh; a tool's shell does not: begin each command with '. .cache/env.sh', or the install-backed checks skip themselves"
else
  echo "cloud-setup: run '. .cache/env.sh' (or eval \"\$(python3 tools/artifacts.py env)\") before make test"
fi
echo "cloud-setup: done (restored: ${parts[*]})"

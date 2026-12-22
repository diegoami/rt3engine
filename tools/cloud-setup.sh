#!/usr/bin/env bash
# Prepare a cloud session (or a new machine) for install-backed work
# (docs/artifacts.md): install rclone if it is missing, pull the private files
# from Drive into .cache/, and point the tests at them.
#
#   bash tools/cloud-setup.sh        the installation and the saves (what make test needs)
#   bash tools/cloud-setup.sh all    every part, the Wine prefix and the Ghidra project included
#
# Safe to run again: a part already pulled is skipped. Without the
# RCLONE_CONFIG_RT3DRIVE_* secrets it says so and stops with success, and the
# install-backed checks then self-skip. In a cloud session
# (CLAUDE_CODE_REMOTE=true) or with SETUP_PROFILE=1 it also makes every new
# shell load .cache/env.sh, so later commands need no eval.
set -euo pipefail
cd "$(dirname "$0")/.."
repo="$PWD"
bin="$HOME/.local/bin"
export PATH="$bin:$PATH"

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
rclone version | head -1

if [ -z "${RCLONE_CONFIG_RT3DRIVE_TOKEN:-}" ] && ! rclone listremotes 2>/dev/null | grep -qx 'rt3drive:'; then
  echo "cloud-setup: the remote rt3drive is not configured; set the RCLONE_CONFIG_RT3DRIVE_* variables (docs/artifacts.md)."
  echo "cloud-setup: nothing pulled; the install-backed checks will self-skip."
  exit 0
fi

parts=(RT3.tar.gz saves)
if [ "${1:-}" = all ]; then
  parts+=(ghidra/rt3engine oracle/ui-reference wine-rt3.tar.gz)
fi
mkdir -p .cache
for part in "${parts[@]}"; do
  done_mark=".cache/.pulled-${part//\//_}"
  if [ -e "$done_mark" ]; then
    echo "cloud-setup: $part already pulled"
    continue
  fi
  python3 tools/artifacts.py pull "$part"
  # An archive is unpacked by the pull; the archive itself is no longer needed.
  case "$part" in *.tar.gz) rm -f ".cache/$part" ;; esac
  touch "$done_mark"
done

{
  echo "# Written by tools/cloud-setup.sh: rclone on PATH, the tests pointed at .cache/."
  echo "export PATH=\"\$HOME/.local/bin:\$PATH\""
  python3 tools/artifacts.py env
} > .cache/env.sh

if [ "${CLAUDE_CODE_REMOTE:-}" = true ] || [ "${SETUP_PROFILE:-}" = 1 ]; then
  line="[ -f '$repo/.cache/env.sh' ] && . '$repo/.cache/env.sh'"
  grep -qxF "$line" "$HOME/.bashrc" 2>/dev/null || echo "$line" >> "$HOME/.bashrc"
  if [ -n "${CLAUDE_ENV_FILE:-}" ]; then
    cat .cache/env.sh >> "$CLAUDE_ENV_FILE"
  fi
  echo "cloud-setup: new shells load .cache/env.sh"
else
  echo "cloud-setup: run '. .cache/env.sh' (or eval \"\$(python3 tools/artifacts.py env)\") before make test"
fi
echo "cloud-setup: done"

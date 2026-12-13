#!/bin/sh
# Run a Ghidra script headless on the RT3.exe project (cloud session or any
# Linux box). Usage: sh tools/ghidra/headless.sh <Script.java> [args...]
#   e.g. sh tools/ghidra/headless.sh Decomp.java 0x00414490
# Needs: the project pulled (python3 tools/artifacts.py pull ghidra/rt3engine),
# Ghidra 12.2 unpacked at .cache/ghidra_12.2_PUBLIC, and JDK 25 (apt:
# openjdk-25-jdk-headless). Read-only: it works on a copy of the project.
#
# Two quirks, both handled here: Ghidra refuses a project path with a
# directory starting with "." (so the copy lives outside .cache/), and the
# project is owned by its creator's user name (so the JVM user.name is set
# to it; the copy is ours, this changes nothing on the original).
set -eu
ROOT="$(CDPATH= cd -- "$(dirname -- "$0")/../.." && pwd)"
GHIDRA="${GHIDRA_HOME:-$ROOT/.cache/ghidra_12.2_PUBLIC}"
COPY="${GHIDRA_PROJECT_COPY:-$HOME/ghidra-rt3-project}"
OWNER="${GHIDRA_PROJECT_OWNER:-diego}"
SCRIPT="$1"; shift
[ -d "$COPY" ] || cp -r "$ROOT/.cache/ghidra/rt3engine" "$COPY"
JAVA_HOME="${JAVA_HOME:-/usr/lib/jvm/java-25-openjdk-amd64}"
export JAVA_HOME
export JAVA_TOOL_OPTIONS="${JAVA_TOOL_OPTIONS:-} -Duser.name=$OWNER"
exec "$GHIDRA/support/analyzeHeadless" "$COPY" rt3 -process RT3.exe -noanalysis -readOnly \
  -scriptPath "$ROOT/tools/ghidra" -postScript "$SCRIPT" "$@"

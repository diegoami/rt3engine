#!/usr/bin/env bash
# The installations that the tests of rivals' industry ask for: links to each restored one,
# with a copy of *East Coast, USA* in which both companies begin with $3,000,000
# (docs/evidence/rival-industry-v1.md). Private like what it links to.
#
#     bash tools/funded-homes.sh OUT     prints the exports
set -euo pipefail
cd "$(dirname "$0")/.."
out="${1:?a folder}"
mkdir -p "$out" && out="$(cd "$out" && pwd)"
for one in RT3_HOME_105:RT3_INDUSTRY_HOME RT3_HOME_106:RT3_INDUSTRY_106_HOME RT3_HOME_106_FULL:RT3_INDUSTRY_106_FULL_HOME; do
  from="${one%%:*}" name="${one##*:}"
  home="${!from:-}"
  [ -n "$home" ] && [ -d "$home" ] || continue
  map="$out/$name/maps/East Coast, USA.gmp"
  if [ ! -f "$map" ] || [ -L "$map" ]; then
    mkdir -p "$out/$name"
    cp -rsf "$(realpath "$home")/." "$out/$name/"
    original="$(realpath "$map")"
    python3 tools/rival-industry.py author "$original" "$out/$name.gmp" >&2
    # Over the link, and never through it to the installation.
    mv -f "$out/$name.gmp" "$map"
  fi
  echo "export $name='$out/$name'"
done

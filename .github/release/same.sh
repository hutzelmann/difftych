#!/usr/bin/env bash
# Holds what the program answered on each system (`cargo xtask answers`) against the others:
#
#   .github/release/same.sh FOLDER COUNT    # with a folder for each system in it, and how many there must be
set -euo pipefail
cd "$1"
systems=(*/)
[ "${#systems[@]}" -eq "$2" ] || { echo "same.sh: $1 holds ${#systems[@]} systems, not $2: ${systems[*]}" >&2; exit 1; }
first=${systems[0]}
differ=0
for other in "${systems[@]:1}"; do
  if diff --recursive --brief "$first" "$other"; then
    echo "$other gives the same $(find "$other" -type f | wc -l) files as $first"
  else
    differ=1
  fi
done
exit "$differ"

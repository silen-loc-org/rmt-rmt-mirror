#!/usr/bin/env bash
# Compile one Kotlin source tree with kotlinc (the oracle) and with rmt, then
# compare the outputs byte for byte.
#
# A `classpath` file in the source directory names jars, one per line, relative to the repository
# root, as `-classpath` for both compilers.
#
# usage: scripts/oracle.sh <source-dir> [work-dir]
set -euo pipefail

src=${1:?usage: scripts/oracle.sh <source-dir> [work-dir]}
work=${2:-target/oracle/$(basename "$src")}
rmt=${RMT:-target/release/rmt}

if [[ ! -x "$rmt" ]]; then
  echo "oracle: rmt binary not found at $rmt (run 'mise run build' first)" >&2
  exit 2
fi

sources=()
while IFS= read -r line; do sources+=("$line"); done < <(find "$src" -name '*.kt' -o -name '*.java' | sort)
if [[ ${#sources[@]} -eq 0 ]]; then
  echo "oracle: no .kt or .java files under $src" >&2
  exit 2
fi

rm -rf "$work"
mkdir -p "$work/kotlinc" "$work/rmt"

module_args=()
if [[ -f "$src/module-name" ]]; then
  module_args=(-module-name "$(tr -d '[:space:]' < "$src/module-name")")
fi

classpath_args=()
if [[ -f "$src/classpath" ]]; then
  classpath_args=(-classpath "$(grep -v '^[[:space:]]*$' "$src/classpath" | paste -sd: -)")
fi

kotlinc "${sources[@]}" ${module_args[@]+"${module_args[@]}"} ${classpath_args[@]+"${classpath_args[@]}"} -d "$work/kotlinc"
"$rmt" "${sources[@]}" ${module_args[@]+"${module_args[@]}"} ${classpath_args[@]+"${classpath_args[@]}"} -d "$work/rmt"

if diff -r "$work/kotlinc" "$work/rmt"; then
  echo "oracle: byte-identical ($(find "$work/kotlinc" -type f | wc -l) files)"
else
  echo "oracle: outputs differ" >&2
  exit 1
fi

#!/usr/bin/env bash
# Measure how far rmt is on a project fixture (step 15g): how many files parse, whether the module
# compiles, how many of kotlinc's class files rmt writes byte for byte (reported), and whether rmt's
# classes load and pass the JVM verifier where kotlinc's do (`scripts/runcheck/RunCheck.java`; the
# bar, CLAUDE.md "The bar"). The exit status is 1 when the module does not compile or the run check
# finds a class that fails to link.
#
# kotlinc's output is cached, keyed by a hash of the sources, the classpath and the module name, so
# a run after a change to rmt only runs rmt.
#
# usage: scripts/project-status.sh [project-dir] [work-dir]
set -euo pipefail
source "$(dirname "$0")/env.sh"

project=${1:-tests/projects/http4k-core}
work=${2:-target/project/$(basename "$project")}
rmt=${RMT:-target/release/rmt}

if [[ -z ${RMT:-} ]]; then
  if ! rmt=$(rmt_private_copy "$rmt"); then
    echo "project-status: rmt binary not found at target/release/rmt (run 'mise run build' first)" >&2
    exit 2
  fi
  trap 'rm -f "$rmt"' EXIT
fi
if [[ ! -x "$rmt" ]]; then
  echo "project-status: rmt binary not found at $rmt (run 'mise run build' first)" >&2
  exit 2
fi

sources=()
while IFS= read -r line; do sources+=("$line"); done < <(find "$project" -name '*.kt' | sort)
module_args=()
if [[ -f "$project/module-name" ]]; then
  module_args=(-module-name "$(tr -d '[:space:]' < "$project/module-name")")
fi
classpath_args=()
classpath_files=()
if [[ -f "$project/classpath" ]]; then
  classpath_files=()
  while IFS= read -r line; do classpath_files+=("$line"); done < <(grep -v '^[[:space:]]*$' "$project/classpath")
  classpath_args=(-classpath "$(printf '%s\n' ${classpath_files[@]+"${classpath_files[@]}"} | paste -sd: -)")
fi

mkdir -p "$work"
# The kotlinc version comes from the `build.txt` of its install (`kotlinc -version` starts a JVM and
# took 1.1 s of a 3 s fast run).
kotlinc_bin=$(command -v kotlinc)
kotlinc_build="$(dirname "$kotlinc_bin")/../build.txt"
if [[ -f $kotlinc_build ]]; then
  kotlinc_version=$(cat "$kotlinc_build")
else
  kotlinc_version=$(kotlinc -version 2>&1)
fi
key=$( { cat "${sources[@]}" "${classpath_files[@]}"; echo "${module_args[*]}"; echo "$kotlinc_version"; } | sha256sum | cut -d' ' -f1)
# kotlinc's output is shared by every worktree of the repository (each agent works in its own), in
# the git common directory, keyed by the hash above: a new worktree reuses it instead of running
# kotlinc again (about 20 s). `$work/kotlinc` is a link to the entry.
cache=${RMT_KOTLINC_CACHE:-$(git rev-parse --path-format=absolute --git-common-dir)/rmt-cache/kotlinc}
entry="$cache/$key"
if [[ ! -d $entry ]]; then
  mkdir -p "$cache"
  staging=$(mktemp -d "$cache/.staging.XXXXXX")
  kotlinc "${sources[@]}" "${module_args[@]}" "${classpath_args[@]}" -d "$staging/out" \
    > "$staging/kotlinc.log" 2>&1 || true
  # A concurrent run may have made the entry meanwhile; either copy is the same output.
  mv "$staging" "$entry" 2> /dev/null || rm -rf "$staging"
fi
rm -rf "$work/kotlinc" "$work/kotlinc.key"
ln -s "$entry/out" "$work/kotlinc"
cp "$entry/kotlinc.log" "$work/kotlinc.log"

# FAST=1 skips the parse, type, symbol and check passes and only compiles and compares (the edit
# loop); the full run is the measurement that goes into the roadmap.
fast=${FAST:-0}
if [[ $fast != 1 ]]; then
parse_log="$work/parse.log"
"$rmt" -Xrmt-parse-only "${sources[@]}" > "$parse_log" 2>&1 || true
parsed=$(grep -c '^ok ' "$parse_log" || true)

types_log="$work/types.log"
"$rmt" -Xrmt-resolve-types "${classpath_args[@]}" "${sources[@]}" > "$types_log" 2>&1 || true
unresolved=$(grep -c '^unresolved ' "$types_log" || true)

symbols_log="$work/symbols.log"
"$rmt" -Xrmt-load-symbols "${classpath_args[@]}" "${sources[@]}" > "$symbols_log" 2>&1 || true
symbol_problems=$(grep -cE '^(missing class|error|diagnostic) ' "$symbols_log" || true)

check_log="$work/check.log"
"$rmt" -Xrmt-check "${classpath_args[@]}" "${sources[@]}" > "$check_log" 2>&1 || true
checked=$(grep '^check:' "$check_log" | sed 's/^check: //')
check_errors=$(grep -c '^error ' "$check_log" || true)
fi

rm -rf "$work/rmt"
mkdir -p "$work/rmt"
compile_log="$work/rmt.log"
if "$rmt" "${sources[@]}" "${module_args[@]}" "${classpath_args[@]}" -d "$work/rmt" \
  > "$compile_log" 2>&1; then
  compiled=yes
else
  compiled=no
fi

# The identical classes, one per line, so that two runs can be compared. The previous run's list is
# kept as `identical.prev.txt`, and the classes gained and lost against it are printed. One
# `diff -rqs` instead of a `cmp` per class (528 processes, 0.6 s).
if [[ -f "$work/identical.txt" ]]; then
  mv "$work/identical.txt" "$work/identical.prev.txt"
fi
total=$(cd "$work/kotlinc" && find . -name '*.class' | wc -l | tr -d ' ')
(cd "$work" && diff -rqs kotlinc rmt 2> /dev/null || true) \
  | sed -n 's|^Files kotlinc/\(.*\.class\) and rmt/.* are identical$|./\1|p' \
  | LC_ALL=C sort > "$work/identical.txt"
identical=$(wc -l < "$work/identical.txt" | tr -d ' ')

if diff -r "$work/kotlinc" "$work/rmt" > /dev/null 2>&1; then
  module=yes
else
  module=no
fi

echo "project:  $project"
if [[ $fast != 1 ]]; then
echo "parse:    $parsed/${#sources[@]}"
echo "types:    $unresolved unresolved"
echo "check:    ${checked:-0/${#sources[@]}} files without errors ($check_errors errors)"
echo "symbols:  $symbol_problems problems ($(grep '^symbols:' "$symbols_log" | sed 's/^symbols: //'))"
fi
echo "compile:  $compiled$([[ $compiled == no ]] && echo " ($(head -n 1 "$compile_log"))")"
echo "classes:  $identical/$total"
if [[ -f "$work/identical.prev.txt" ]]; then
  gained=$(LC_ALL=C comm -13 "$work/identical.prev.txt" "$work/identical.txt")
  lost=$(LC_ALL=C comm -23 "$work/identical.prev.txt" "$work/identical.txt")
  if [[ -n $gained ]]; then
    echo "gained since last run:"
    sed 's/^/  + /' <<< "$gained"
  fi
  if [[ -n $lost ]]; then
    echo "LOST since last run:"
    sed 's/^/  - /' <<< "$lost"
  fi
fi
echo "module identical: $module"
# The `.kotlin_module` alone (`module identical` above is the whole output tree).
if diff -r "$work/kotlinc/META-INF" "$work/rmt/META-INF" > /dev/null 2>&1; then
  echo "kotlin_module identical: yes"
else
  echo "kotlin_module identical: no"
fi
# The bar: rmt's classes link (load and verify) wherever kotlinc's do.
if [[ $compiled == yes ]]; then
  stdlib="$(dirname "$kotlinc_bin")/../lib/kotlin-stdlib.jar"
  printf '%s\t%s\t%s\t%s\n' "$(basename "$project")" "$(cd "$work/kotlinc" && pwd -P)" "$(cd "$work/rmt" && pwd)" \
    "$(printf '%s\n' ${classpath_files[@]+"${classpath_files[@]}"} | sed "s|^[^/]|$PWD/&|" | paste -sd: -)" > "$work/runjobs"
  run=$(java "$(dirname "$0")/runcheck/RunCheck.java" "$stdlib" "$work/runjobs" 2>&1 | head -n 1)
  echo "run check: ${run#* }"
  [[ $run == *' ok-run' ]] || exit 1
else
  exit 1
fi

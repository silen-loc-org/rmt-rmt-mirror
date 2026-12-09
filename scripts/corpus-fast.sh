#!/usr/bin/env bash
# Fast corpus check for the edit loop: compile every fixture under tests/fixtures with rmt, in
# parallel, and compare the output with the committed kotlinc baseline in `expected/` (generated
# with the pinned kotlinc, never edited). It does not run kotlinc, so it takes seconds; the gate
# before a commit is still `mise run corpus`, which runs kotlinc live.
#
# usage: scripts/corpus-fast.sh [fixture-dir...]
set -uo pipefail
source "$(dirname "$0")/env.sh"

rmt=${RMT:-$PWD/target/release/rmt}
work=${WORK:-$PWD/target/corpus-fast}
if [[ -z ${RMT:-} ]]; then
  if ! rmt=$(rmt_private_copy "$rmt"); then
    echo "corpus-fast: rmt binary not found at $PWD/target/release/rmt (run 'mise run build' first)" >&2
    exit 2
  fi
  trap 'rm -f "$rmt"' EXIT
fi
if [[ ! -x "$rmt" ]]; then
  echo "corpus-fast: rmt binary not found at $rmt (run 'mise run build' first)" >&2
  exit 2
fi
if [[ $# -gt 0 ]]; then dirs=("$@"); else dirs=(tests/fixtures/*/); fi

one() {
  local dir=${1%/} name out
  name=$(basename "$dir")
  out="$work/$name"
  rm -rf "$out"
  mkdir -p "$out"
  local sources module_args=() classpath_args=()
  sources=()
  while IFS= read -r line; do sources+=("$line"); done < <(find "$dir" -path "$dir/expected" -prune -o \( -name '*.kt' -o -name '*.java' \) -print | sort)
  [[ -f "$dir/module-name" ]] && module_args=(-module-name "$(tr -d '[:space:]' < "$dir/module-name")")
  [[ -f "$dir/classpath" ]] && classpath_args=(-classpath "$(grep -v '^[[:space:]]*$' "$dir/classpath" | paste -sd: -)")
  if ! "$rmt" "${sources[@]}" "${module_args[@]}" "${classpath_args[@]}" -d "$out" > "$out.log" 2>&1; then
    echo "FAIL $name (rmt: $(head -n 1 "$out.log"))"
  elif ! diff -rq "$dir/expected" "$out" > "$out.diff" 2>&1; then
    echo "DIFF $name ($(wc -l < "$out.diff") files)"
  else
    echo "ok   $name"
  fi
}
export -f one
export rmt work
mkdir -p "$work"
results=$(printf '%s\n' "${dirs[@]}" | xargs -P "$(getconf _NPROCESSORS_ONLN)" -I{} bash -c 'one "$@"' _ {})
bad=$(grep -v '^ok ' <<< "$results" || true)
total=$(wc -l <<< "$results")
if [[ -n "$bad" ]]; then
  echo "$bad"
  echo "corpus-fast: $(grep -c '^ok ' <<< "$results")/$total identical"
  exit 1
fi
echo "corpus-fast: $total/$total identical"

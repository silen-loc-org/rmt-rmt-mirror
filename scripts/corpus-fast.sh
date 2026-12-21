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
# All fixtures are compiled in batch processes first (`rmt_batch`); a fixture that fails or differs
# there is compiled again on its own (`one`), and that result is the one reported, so the batch can
# only make the check faster, never change its verdict.
list="$work/.dirs"
for dir in "${dirs[@]}"; do printf '%s\n' "${dir%/}"; done > "$list"
(cd "$work" && sed 's|.*/||' "$list" | xargs rm -rf)
# One job per fixture: its sources in `sort` order, `-module-name`, `-classpath`, `-d`.
jobs="$work/.jobs"
tr '\n' '\0' < "$list" | xargs -0 sh -c 'find "$@" -path "*/expected" -prune -o \( -name "*.kt" -o -name "*.java" -o -name module-name -o -name classpath \) -print' _ |
  sort | awk -v work="$work" -v list="$list" '
  BEGIN { while ((getline dir < list) > 0) { order[++count] = dir; known[dir] = 1 } }
  {
    path = $0; dir = path
    do { sub(/\/[^\/]*$/, "", dir) } while (!(dir in known) && dir ~ /\//)
    if (!(dir in known)) next
    file = substr(path, length(dir) + 2)
    if (file == "module-name") {
      getline value < path; close(path); gsub(/[[:space:]]/, "", value); module[dir] = value
    } else if (file == "classpath") {
      value = ""
      while ((getline entry < path) > 0) if (entry ~ /[^[:space:]]/) value = value (value == "" ? "" : ":") entry
      close(path); classpath[dir] = value
    } else sources[dir] = sources[dir] path "\t"
  }
  END {
    for (i = 1; i <= count; i++) {
      dir = order[i]; name = dir; sub(/.*\//, "", name); line = sources[dir]
      if (dir in module) line = line "-module-name\t" module[dir] "\t"
      if (dir in classpath && classpath[dir] != "") line = line "-classpath\t" classpath[dir] "\t"
      print line "-d\t" work "/" name
    }
  }' > "$jobs"
rmt_batch "$rmt" "$jobs" | sed -n 's|^ok '"$work"'/||p' > "$work/.compiled"
# The fixtures that compiled are compared here; the others, and those that differ, are retried. The first file is
# told apart by name, not by `FNR == NR`, which is also true for the list when `.compiled` is empty (row 15r44c5f).
compared=$(awk 'FILENAME == ARGV[1] { good[$0] = 1; next } { name = $0; sub(/.*\//, "", name); print (name in good ? "cmp " : "retry ") $0 }' "$work/.compiled" "$list" |
  xargs -P "$(getconf _NPROCESSORS_ONLN)" -L 1 bash -c 'name=$(basename "$1"); if [[ $0 == cmp ]] && diff -rq "$1/expected" "$work/$name" > /dev/null 2>&1; then echo "ok   $name"; else echo "retry $1"; fi')
results=$(grep '^ok ' <<< "$compared")
retry=$(sed -n 's/^retry //p' <<< "$compared")
if [[ -n $retry ]]; then
  results=$(printf '%s\n%s\n' "$results" "$(xargs -P "$(getconf _NPROCESSORS_ONLN)" -I{} bash -c 'one "$@"' _ {} <<< "$retry")" | grep .)
fi
bad=$(grep -v '^ok ' <<< "$results" || true)
total=$(grep -c . <<< "$results" || true)
if [[ $total -ne $(grep -c . "$list") ]]; then
  echo "$bad"
  echo "corpus-fast: $total results for $(grep -c . "$list") fixtures"
  exit 1
fi
if [[ -n "$bad" ]]; then
  echo "$bad"
  echo "corpus-fast: $(grep -c '^ok ' <<< "$results")/$total identical"
  exit 1
fi
echo "corpus-fast: $total/$total identical"

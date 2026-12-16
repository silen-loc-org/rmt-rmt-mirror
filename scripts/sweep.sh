#!/usr/bin/env bash
# Run-time sweep: compile each program under tests/sweep (one file, a `main`) with rmt, RUN it on the
# JVM, and compare what it prints with kotlinc's build of the same file. Byte equality is the bar
# elsewhere (corpus-fast, project-fast); this check catches what those cannot see in a program that
# is not a fixture yet: a VerifyError, a NoSuchMethodError, a wrong result.
#
# Each line: `ok-identical` (bytes equal to kotlinc), `ok-run` (prints the same, bytes differ: a row),
# `refused` (rmt stops with an error: a row), `BAD` (runs differently or fails to load: wrong bytes,
# the worst kind). The exit status is 1 when any program is BAD.
#
# kotlinc's classes and output are cached in the git common directory, keyed by the source and the
# kotlinc version, so only rmt and the JVM run after the first time.
#
# usage: scripts/sweep.sh [file.kt...]
set -uo pipefail
source "$(dirname "$0")/env.sh"

rmt=${RMT:-$PWD/target/release/rmt}
if [[ -z ${RMT:-} ]]; then
  if ! rmt=$(rmt_private_copy "$rmt"); then
    echo "sweep: rmt binary not found at $PWD/target/release/rmt (run 'mise run build' first)" >&2
    exit 2
  fi
  trap 'rm -f "$rmt"' EXIT
fi
work=${WORK:-$PWD/target/sweep}
kotlinc_bin=$(command -v kotlinc)
stdlib="$(dirname "$kotlinc_bin")/../lib/kotlin-stdlib.jar"
kotlinc_version=$(cat "$(dirname "$kotlinc_bin")/../build.txt" 2> /dev/null || kotlinc -version 2>&1)
cache=${RMT_SWEEP_CACHE:-$(git rev-parse --path-format=absolute --git-common-dir)/rmt-cache/sweep}
# The JVM's output for rmt's classes of a program, keyed by those bytes and the JVM version.
run_cache=${RMT_SWEEP_RUN_CACHE:-$(git rev-parse --path-format=absolute --git-common-dir)/rmt-cache/sweep-rmt-run}
java_version=$(java -version 2>&1)
if [[ $# -gt 0 ]]; then files=("$@"); else files=(tests/sweep/*.kt); fi

# Upper-cases the first letter of a name, without a process (bash 3.2 has no `${name^}`).
capitalize() {
  local first=${1:0:1} lower=abcdefghijklmnopqrstuvwxyz upper=ABCDEFGHIJKLMNOPQRSTUVWXYZ rest
  rest=${lower%%"$first"*}
  if [[ ${#rest} -lt 26 ]]; then first=${upper:${#rest}:1}; fi
  printf '%s%s' "$first" "${1:1}"
}

one() {
  local file=$1 name key entry out staging main run
  name=${file##*/}
  name=${name%.kt}
  # The file facade that holds `main`: the file name with its first letter upper-cased, then `Kt`
  # (`s01.kt` is `S01Kt`).
  main="$(capitalize "$name")Kt"
  # The file name is part of the key: the classes are named after it (`s109.kt` is `S109Kt`).
  read -r key _ < <( { echo "$name"; cat "$file"; echo "$kotlinc_version"; } | sha256sum)
  entry="$cache/$key"
  if [[ ! -d $entry ]]; then
    mkdir -p "$cache"
    staging=$(mktemp -d "$cache/.staging.XXXXXX")
    kotlinc "$file" -d "$staging/classes" > "$staging/kotlinc.log" 2>&1 || true
    java -cp "$staging/classes:$stdlib" "$main" > "$staging/run.txt" 2>&1 || true
    mv "$staging" "$entry" 2> /dev/null || rm -rf "$staging"
  fi
  run=$(< "$entry/run.txt")
  if [[ $run == *'Could not find or load main class'* || $run == *'Error: Unable to initialize'* ]]; then
    echo "$name BAD: kotlinc's own build does not run ($(head -c 100 "$entry/run.txt" | tr '\n' '|')): fix the program"
    return
  fi
  out="$work/$name"
  # The batch compile (below) wrote the classes of the programs it compiled and marked them with
  # `.compiled`; the others are compiled again on their own, for rmt's message.
  if [[ ! -f $out/.compiled ]]; then
    rm -rf "$out"
    mkdir -p "$out/classes"
    if ! "$rmt" "$file" -d "$out/classes" > "$out/rmt.log" 2>&1; then
      echo "$name refused: $(grep -m1 . "$out/rmt.log" | cut -c1-120)"
      return
    fi
  fi
  # Classes byte-identical to kotlinc's run exactly as kotlinc's build did (its output is cached), so
  # the JVM is started only for classes that differ, and its output is cached too, keyed by the bytes
  # of rmt's classes and the JVM: an unchanged program is not run again.
  if diff -rq "$entry/classes" "$out/classes" > /dev/null 2>&1; then
    echo "$name ok-identical"
    return
  fi
  local run_key run_entry
  run_key=$( { echo "$name"; echo "$java_version"; (cd "$out/classes" && find . -type f | LC_ALL=C sort | xargs cat); } | sha256sum | cut -d' ' -f1)
  run_entry="$run_cache/$run_key"
  if [[ -f $run_entry ]]; then
    cp "$run_entry" "$out/run.txt"
  else
    java -cp "$out/classes:$stdlib" "$main" > "$out/run.txt" 2>&1
    mkdir -p "$run_cache"
    cp "$out/run.txt" "$run_entry.$$" && mv "$run_entry.$$" "$run_entry"
  fi
  if ! cmp -s "$out/run.txt" "$entry/run.txt"; then
    echo "$name BAD: rmt printed [$(head -c 120 "$out/run.txt" | tr '\n' '|')], kotlinc's build [$(head -c 80 "$entry/run.txt" | tr '\n' '|')]"
    return
  fi
  echo "$name ok-run (bytes differ)"
}
export -f one capitalize
export rmt work stdlib kotlinc_version cache run_cache java_version
mkdir -p "$work"
# Every program is compiled in batch processes first (`rmt_batch`); `one` then compares each, a few
# dozen to a shell.
for file in "${files[@]}"; do
  name=${file##*/}
  name=${name%.kt}
  printf '%s\t-d\t%s\n' "$file" "$work/$name/classes"
done > "$work/.jobs"
sed 's|.*\t||; s|/classes$||' "$work/.jobs" | xargs rm -rf
rmt_batch "$rmt" "$work/.jobs" | sed -n 's|^ok \(.*\)/classes$|\1/.compiled|p' | xargs touch
results=$(printf '%s\n' "${files[@]}" | xargs -P "$(getconf _NPROCESSORS_ONLN)" -n 25 bash -c 'for file; do one "$file"; done' _ | sort)
echo "$results"
total=$(wc -l <<< "$results")
for kind in ok-identical ok-run refused BAD; do
  printf 'sweep: %-12s %4d/%d\n' "$kind" "$(grep -c " $kind" <<< "$results")" "$total"
done
# A BAD program must be listed in tests/sweep/known-bad.txt with its row; a listed program that is
# no longer BAD must be removed from the list.
known=tests/sweep/known-bad.txt
status=0
while read -r name _; do
  if ! grep -q "^$name " "$known" 2> /dev/null; then
    echo "sweep: NEW BAD $name (not in $known)"
    status=1
  fi
done < <(grep ' BAD' <<< "$results")
if [[ $# -eq 0 ]]; then
  while read -r name row; do
    if ! grep -q "^$name BAD" <<< "$results"; then
      echo "sweep: $name is no longer BAD: remove it from $known (row $row)"
      status=1
    fi
  done < <(grep -v '^#' "$known" | grep .)
fi
exit $status

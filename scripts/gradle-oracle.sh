#!/usr/bin/env bash
# Build one Gradle project twice: with kotlinc (the Kotlin Gradle plugin, -Prmt.kotlinc) and with
# rmt (the rmt plugin, which replaces compileKotlin), then compare the class directories byte for byte.
#
# usage: scripts/gradle-oracle.sh <project-dir> [work-dir]
set -euo pipefail

project=${1:?usage: scripts/gradle-oracle.sh <project-dir> [work-dir]}
work=${2:-target/gradle-oracle/$(basename "$project")}
classes=build/classes/kotlin/main

rm -rf "$work"
mkdir -p "$work"

gradle -p "$project" --no-build-cache -Prmt.kotlinc=true clean classes >"$work/kotlinc.log" 2>&1 || {
  cat "$work/kotlinc.log" >&2
  exit 1
}
cp -r "$project/$classes" "$work/kotlinc"

gradle -p "$project" --no-build-cache clean classes >"$work/rmt.log" 2>&1 || {
  cat "$work/rmt.log" >&2
  exit 1
}
if ! grep -q '^> Task :rmtCompileKotlin' "$work/rmt.log"; then
  echo "gradle-oracle: the rmt route did not run rmtCompileKotlin" >&2
  exit 1
fi
cp -r "$project/$classes" "$work/rmt"

if diff -r "$work/kotlinc" "$work/rmt"; then
  echo "gradle-oracle: byte-identical ($(find "$work/kotlinc" -type f | wc -l) files)"
else
  echo "gradle-oracle: outputs differ" >&2
  exit 1
fi

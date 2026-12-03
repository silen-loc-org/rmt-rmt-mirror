#!/usr/bin/env bash
# Kotlin-level view of the `kotlin.Metadata` of the classes of two output directories: each class's
# functions and properties with their types (flexible types as `FLEX[lower .. upper]`), read with
# kotlin-metadata-jvm from the pinned kotlinc. The first directory is kotlinc's, the second rmt's;
# diff the two outputs to see what the metadata says differently. Classes are dotted names.
#
# usage: scripts/metadata-diff.sh <oracle-dir> <rmt-dir> <class-name>...
set -euo pipefail

oracle=${1:?usage: scripts/metadata-diff.sh <oracle-dir> <rmt-dir> <class-name>...}
rmt_dir=${2:?usage: scripts/metadata-diff.sh <oracle-dir> <rmt-dir> <class-name>...}
shift 2
root=$(cd "$(dirname "$0")/.." && pwd)
lib=$(dirname "$(command -v kotlinc)")/../lib
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

kotlinc "$root/scripts/metadata/dump.kt" \
  -cp "$lib/kotlin-metadata-jvm.jar" -d "$work/dump.jar" 2> /dev/null
cp_tool="$work/dump.jar:$lib/kotlin-metadata-jvm.jar:$lib/kotlin-stdlib.jar"
java -cp "$cp_tool" DumpKt "$oracle" "$@" > "$work/oracle.txt"
java -cp "$cp_tool" DumpKt "$rmt_dir" "$@" > "$work/rmt.txt"
echo "== kotlinc"
cat "$work/oracle.txt"
echo "== rmt"
cat "$work/rmt.txt"

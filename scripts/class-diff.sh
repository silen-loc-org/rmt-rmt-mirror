#!/usr/bin/env bash
# Diff one class file of two output directories as javap sees it: the code, the attributes and the
# resolved references (the constant indices are dropped), or the constant pool with `cp`. The
# first directory is kotlinc's (the oracle), the second rmt's.
#
# usage: scripts/class-diff.sh <oracle-dir> <rmt-dir> <class-path-under-dirs> [cp]
set -euo pipefail

oracle=${1:?usage: scripts/class-diff.sh <oracle-dir> <rmt-dir> <class> [cp]}
rmt_dir=${2:?usage: scripts/class-diff.sh <oracle-dir> <rmt-dir> <class> [cp]}
class=${3:?usage: scripts/class-diff.sh <oracle-dir> <rmt-dir> <class> [cp]}
mode=${4:-code}
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

javap -c -p -v "$oracle/$class" > "$work/k.txt" 2>&1 || true
javap -c -p -v "$rmt_dir/$class" > "$work/r.txt" 2>&1 || true
for side in k r; do
  if [[ $mode == cp ]]; then
    grep -E '^ +#[0-9]+ = ' "$work/$side.txt" | sed -E 's/ *\/\/.*//; s/^ +#[0-9]+ = //' > "$work/$side.norm"
  else
    grep -vE '^ +#[0-9]+ = |Last modified|SHA-256|^Classfile' "$work/$side.txt" | sed -E 's/#[0-9]+//g' > "$work/$side.norm"
  fi
done
diff "$work/k.norm" "$work/r.norm" || true

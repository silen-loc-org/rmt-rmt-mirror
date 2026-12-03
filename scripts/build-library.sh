#!/usr/bin/env bash
# Compile a library source directory with kotlinc 2.4.21 and pack its classes into a jar, which a
# fixture names in its `classpath` file.
#
# usage: scripts/build-library.sh <source-dir> <jar>
set -euo pipefail

src=${1:?usage: scripts/build-library.sh <source-dir> <jar>}
jar_path=${2:?usage: scripts/build-library.sh <source-dir> <jar>}
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

sources=()
while IFS= read -r line; do sources+=("$line"); done < <(find "$src" -name '*.kt' | sort)
kotlinc "${sources[@]}" -d "$work/classes"
jar --create --no-compress --file "$(realpath -m "$jar_path")" -C "$work/classes" .
echo "build-library: wrote $jar_path"
